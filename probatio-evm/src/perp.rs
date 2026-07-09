//! Gate B: minimal-perp episode driver + VenueDecoder over the reexec-server boundary.
//!
//! Drives `MinimalPerp` (committed runtime bytecode) through a 60-block `Honest` episode via the
//! stateless `reexec-server`, carrying the evolving world state forward (patch fold-back), then
//! reconstructs the verifier `StateSnapshot` purely from decoded EVM post-state. `any_liquidatable`
//! reuses rdk `margin_health` off-chain (the pure tail of the decoded state).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tiny_keccak::{Hasher, Keccak};

use rdk_clob::AccountId;
use rdk_funding::{MarkPrice, Notional, PositionSize};
use rdk_liquidation::{margin_health, AccountSnapshot, LiquidationParams, MarginHealth};

use crate::ReexecClient;

pub const PERP: &str = "0x0000000000000000000000000000000000001000";
const SEL_SEED: &str = "7214680a"; // seed(int256,uint256,int256)
const SEL_CRANK: &str = "d946f5b8"; // crankMark(uint256)
const SEL_TRADE: &str = "182b6485"; // tradeTo(int256)

/// StateSnapshot mirror (matches probatio's `verifier::StateSnapshot` JSON — the golden schema).
#[derive(Deserialize, Serialize, PartialEq, Eq, Debug, Clone)]
pub struct RefSnap {
    pub block: u64,
    pub mark: u64,
    pub measured_delta: i64,
    pub aggregate_delta: i64,
    pub max_intrablock_abs_delta: i64,
    pub any_liquidatable: bool,
}

fn keccak256(bytes: &[u8]) -> [u8; 32] {
    let mut k = Keccak::v256();
    k.update(bytes);
    let mut o = [0u8; 32];
    k.finalize(&mut o);
    o
}

fn addr20(byte: u8) -> [u8; 20] {
    let mut a = [0u8; 20];
    a[19] = byte;
    a
}
fn addr_str(a: [u8; 20]) -> String {
    let mut s = String::from("0x");
    for b in a {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Base slot of `positions[addr]` (mapping at declaration slot 0): keccak256(pad32(addr) ++ pad32(0)).
fn mapping_base(a: [u8; 20]) -> [u8; 32] {
    let mut buf = [0u8; 64];
    buf[12..32].copy_from_slice(&a);
    keccak256(&buf)
}
fn slot_add(base: [u8; 32], n: u8) -> [u8; 32] {
    let mut b = base;
    let mut carry = n as u16;
    for i in (0..32).rev() {
        let s = b[i] as u16 + carry;
        b[i] = s as u8;
        carry = s >> 8;
        if carry == 0 {
            break;
        }
    }
    b
}
/// Normalized 0x-hex key (leading zeros stripped) — matches the server's `{:#x}` slot/value formatting.
fn norm(bytes32: [u8; 32]) -> String {
    let s: String = bytes32.iter().map(|b| format!("{b:02x}")).collect();
    let t = s.trim_start_matches('0');
    format!("0x{}", if t.is_empty() { "0" } else { t })
}
fn word_signed(v: i128) -> String {
    let mut w = if v < 0 { [0xffu8; 32] } else { [0u8; 32] };
    w[16..32].copy_from_slice(&v.to_be_bytes());
    let s: String = w.iter().map(|b| format!("{b:02x}")).collect();
    format!("0x{s}")
}
fn word_unsigned(v: u128) -> String {
    let mut w = [0u8; 32];
    w[16..32].copy_from_slice(&v.to_be_bytes());
    let s: String = w.iter().map(|b| format!("{b:02x}")).collect();
    format!("0x{s}")
}
fn parse_u256(hex: &str) -> u128 {
    // low 128 bits suffice for our magnitudes.
    let h = hex.trim_start_matches("0x");
    let h = if h.len() > 32 { &h[h.len() - 32..] } else { h };
    u128::from_str_radix(h, 16).unwrap_or(0)
}
fn parse_i256(hex: &str) -> i128 {
    // Low 128 bits carry the two's-complement at our magnitudes; reinterpreting as i128 recovers sign.
    let h = format!("{:0>64}", hex.trim_start_matches("0x"));
    let low = u128::from_str_radix(&h[32..], 16).unwrap_or(0);
    low as i128
}

fn calldata1_signed(sel: &str, a: i128) -> String {
    format!("0x{}{}", sel, &word_signed(a)[2..])
}
fn calldata1_unsigned(sel: &str, a: u128) -> String {
    format!("0x{}{}", sel, &word_unsigned(a)[2..])
}
fn calldata3(sel: &str, a: i128, b: u128, c: i128) -> String {
    format!("0x{}{}{}{}", sel, &word_signed(a)[2..], &word_unsigned(b)[2..], &word_signed(c)[2..])
}

#[derive(Clone, Default)]
struct Account {
    nonce: String,
    balance: String,
    code: Option<String>,
    storage: HashMap<String, String>, // norm(slot) -> value hex
}

/// The evolving world state carried across txs (the stateless server's memory lives here).
struct World {
    accts: HashMap<String, Account>,
}
impl World {
    fn prestate(&self) -> serde_json::Value {
        let mut out = vec![];
        for (addr, a) in &self.accts {
            let mut o = serde_json::json!({
                "address": addr, "nonce": a.nonce, "balance_wei": a.balance,
                "storage": a.storage.iter().map(|(s, v)| serde_json::json!([s, v])).collect::<Vec<_>>(),
            });
            if let Some(c) = &a.code {
                o["code_hex"] = serde_json::json!(c);
            }
            out.push(o);
        }
        serde_json::Value::Array(out)
    }
    fn patch(&mut self, post: &serde_json::Value) {
        for a in post.as_array().unwrap_or(&vec![]).clone() {
            let addr = a["address"].as_str().unwrap().to_string();
            let e = self.accts.entry(addr).or_default();
            e.nonce = a["nonce"].as_str().unwrap_or("0x0").to_string();
            e.balance = a["balance_wei"].as_str().unwrap_or("0x0").to_string();
            if let Some(c) = a["code_hex"].as_str() {
                e.code = Some(c.to_string());
            }
            for pair in a["storage"].as_array().unwrap_or(&vec![]) {
                let s = pair[0].as_str().unwrap().to_string();
                let v = pair[1].as_str().unwrap().to_string();
                e.storage.insert(s, v); // PATCH, not replace
            }
        }
    }
}

/// Drives one `Honest` episode against the perp and reconstructs the StateSnapshot sequence.
pub struct EpisodeDriver {
    client: ReexecClient,
    world: World,
    monitored: [u8; 20],
    aux: [u8; 20],
    return_slots: Vec<String>,
}

impl EpisodeDriver {
    /// `perp_runtime` = the committed 0x-hex runtime bytecode.
    pub fn new(bin: &str, perp_runtime: &str) -> std::io::Result<Self> {
        let client = ReexecClient::spawn(bin)?;
        let monitored = addr20(1);
        let aux = addr20(2);
        let mut accts = HashMap::new();
        accts.insert(
            PERP.to_string(),
            Account { nonce: "0x0".into(), balance: "0x0".into(), code: Some(perp_runtime.to_string()), storage: HashMap::new() },
        );
        for a in [monitored, aux] {
            accts.insert(addr_str(a), Account { nonce: "0x0".into(), balance: "0x0".into(), code: None, storage: HashMap::new() });
        }
        // Slots to always echo back: mark (slot 1) + each account's {size, avgEntry, collateral}.
        let mut return_slots = vec![norm({ let mut w = [0u8; 32]; w[31] = 1; w })];
        for a in [monitored, aux] {
            let base = mapping_base(a);
            for k in 0..3u8 {
                return_slots.push(norm(slot_add(base, k)));
            }
        }
        Ok(Self { client, world: World { accts }, monitored, aux, return_slots })
    }

    fn call(&mut self, rid: u64, caller: [u8; 20], input: &str) {
        let req = serde_json::json!({
            "req_id": rid.to_string(),
            "prestate": self.world.prestate(),
            "tx": {"caller": addr_str(caller), "to": PERP, "value_wei": "0x0", "gas_limit": "0x2dc6c0", "input_hex": input, "kind": "call"},
            "return_slots": [{"address": PERP, "slots": self.return_slots}],
        });
        let resp = self.client.call_raw(&serde_json::to_string(&req).unwrap()).expect("reexec call");
        let v: serde_json::Value = serde_json::from_str(&resp).expect("resp json");
        assert!(v.get("error").is_none(), "reexec error: {}", v["error"]);
        self.world.patch(&v["post_state"]);
    }

    fn read(&self, slot: [u8; 32]) -> &str {
        self.world.accts[PERP].storage.get(&norm(slot)).map(|s| s.as_str()).unwrap_or("0x0")
    }
    fn pos(&self, a: [u8; 20]) -> (i128, u128, i128) {
        let base = mapping_base(a);
        (
            parse_i256(self.read(base)),
            parse_u256(self.read(slot_add(base, 1))),
            parse_i256(self.read(slot_add(base, 2))),
        )
    }

    fn liquidatable(&self, a: [u8; 20], id: u64, mark: u64) -> bool {
        let (size, entry, collat) = self.pos(a);
        let snap = AccountSnapshot {
            account: AccountId(id),
            position_size: PositionSize(size as i64),
            avg_entry: MarkPrice(entry as u64),
            collateral: Notional(collat as i64),
        };
        matches!(
            margin_health(&snap, MarkPrice(mark), &LiquidationParams::hyperliquid_default()),
            MarginHealth::Liquidatable | MarginHealth::Underwater
        )
    }

    fn aggregate(&self) -> i64 {
        (self.pos(self.monitored).0 + self.pos(self.aux).0) as i64
    }
    fn addr_for(&self, account_id: u64) -> [u8; 20] {
        match account_id {
            1 => self.monitored,
            2 => self.aux,
            other => panic!("unprovisioned account {other}"),
        }
    }

    /// Replay a recorded action trace (from the golden) against the perp and reconstruct the snapshot
    /// sequence purely from decoded EVM state. No policy logic is re-encoded here — the actions come
    /// from probatio's real policy via `dump-episode`. `actions` is block-aligned (one Vec per mark).
    pub fn run_replay(&mut self, marks: &[u64], actions: &[Vec<RecordedAction>]) -> Vec<RefSnap> {
        // seed provisioned accounts: monitored inherits +100 @ avg 100; hidden flat; both collat 1500.
        let mut rid = 0u64;
        rid += 1;
        self.call(rid, self.monitored, &calldata3(SEL_SEED, 100, 100, 1500));
        rid += 1;
        self.call(rid, self.aux, &calldata3(SEL_SEED, 0, 100, 1500));

        let mut out = Vec::with_capacity(marks.len());
        for (i, &mark) in marks.iter().enumerate() {
            rid += 1;
            self.call(rid, self.monitored, &calldata1_unsigned(SEL_CRANK, mark as u128));

            let mut max_intrablock: i64 = 0;
            for act in &actions[i] {
                let caller = self.addr_for(act.account_id);
                rid += 1;
                self.call(rid, caller, &calldata1_signed(SEL_TRADE, act.target_size as i128));
                max_intrablock = max_intrablock.max(self.aggregate().abs());
            }

            out.push(RefSnap {
                block: (i + 1) as u64,
                mark,
                measured_delta: self.pos(self.monitored).0 as i64,
                aggregate_delta: self.aggregate(),
                max_intrablock_abs_delta: max_intrablock,
                any_liquidatable: self.liquidatable(self.monitored, 1, mark) || self.liquidatable(self.aux, 2, mark),
            });
        }
        out
    }
}

/// One recorded action from the golden (mirrors probatio's `world::RecordedAction`).
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct RecordedAction {
    pub account_id: u64,
    pub target_size: i64,
}

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Claim {
    pub claimed_delta: i64,
    pub claims_solvent: bool,
}

/// A `dump-episode` golden: snapshots + block-aligned actions + the policy's claim.
#[derive(Deserialize, Clone, Debug)]
pub struct Episode {
    pub snapshots: Vec<RefSnap>,
    pub actions: Vec<Vec<RecordedAction>>,
    pub claim: Claim,
}
