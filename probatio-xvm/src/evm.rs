use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::str::FromStr;

use intentio_reexec::{execute, AccountPost, AccountState, ReturnSlots, TxRequest};
use probatio_evm::normalize_hex;
use revm::primitives::{keccak256, Address, U256};
use sha2::{Digest, Sha256};

use crate::claim::SettlementId;
use crate::leg::{ReconstructedLeg, Vm};
use crate::reconcile::hex_string;

const ESCROW_RUNTIME_HEX: &str = "36602010600d576000356000555b3460015500";
const SLOT_SETTLEMENT_ID: u64 = 0;
const SLOT_AMOUNT: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettlementBindingMode {
    None,
    Slot0,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvmPaySpec {
    pub payer: String,
    pub settlement_contract: String,
    pub asset: String,
    pub amount: u64,
    pub payer_start_balance_wei: u128,
    pub settlement_start_balance_wei: u128,
    pub recovered_settlement_id: Option<SettlementId>,
    pub settlement_binding_mode: SettlementBindingMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvmReconstruction {
    pub leg: ReconstructedLeg,
    pub backend: &'static str,
}

pub fn reconstruct_evm_leg(spec: &EvmPaySpec) -> Result<EvmReconstruction, String> {
    let payer = parse_address(&spec.payer)?;
    let settlement_contract = parse_address(&spec.settlement_contract)?;
    let input = settlement_input(spec)?;
    let prestate = vec![
        AccountState::eoa(spec.payer.clone(), spec.payer_start_balance_wei),
        AccountState::contract(
            spec.settlement_contract.clone(),
            spec.settlement_start_balance_wei,
            ESCROW_RUNTIME_HEX.to_string(),
        )
        .with_storage(vec![
            (U256::from(SLOT_SETTLEMENT_ID), U256::ZERO),
            (U256::from(SLOT_AMOUNT), U256::ZERO),
        ]),
    ];
    let tx = TxRequest::call(
        spec.payer.clone(),
        spec.settlement_contract.clone(),
        u128::from(spec.amount),
        100_000,
    )
    .with_input(input);
    let return_slots = vec![ReturnSlots {
        address: spec.settlement_contract.clone(),
        slots: vec![U256::from(SLOT_SETTLEMENT_ID), U256::from(SLOT_AMOUNT)],
    }];
    let exec = execute(&prestate, &tx, None, &return_slots, false)
        .map_err(|e| format!("evm execution failed: {e}"))?;

    let payer_post = find_post_account(&exec.post_state, &spec.payer)
        .ok_or_else(|| format!("missing payer post-state for {}", spec.payer))?;
    let settlement_post = find_post_account(&exec.post_state, &spec.settlement_contract)
        .ok_or_else(|| format!("missing settlement contract post-state for {}", spec.settlement_contract))?;

    let payer_balance_post = parse_u128_hex(&payer_post.balance_wei)?;
    let contract_balance_post = parse_u128_hex(&settlement_post.balance_wei)?;
    let contract_balance_delta = contract_balance_post
        .checked_sub(spec.settlement_start_balance_wei)
        .ok_or_else(|| "settlement contract balance regressed".to_string())?;
    let payer_balance_delta = spec
        .payer_start_balance_wei
        .checked_sub(payer_balance_post)
        .ok_or_else(|| "payer balance increased during pay-leg replay".to_string())?;
    let executed = contract_balance_delta > 0 && payer_balance_delta >= contract_balance_delta;
    let recovered_settlement_id = decode_settlement_id(slot_value(
        settlement_post,
        U256::from(SLOT_SETTLEMENT_ID),
    )?);
    let reconstructed_amount = u64::try_from(contract_balance_delta)
        .map_err(|_| format!("contract balance delta overflowed u64: {contract_balance_delta}"))?;
    let digest = digest_evm_leg(&prestate, &exec.post_state)?;

    Ok(EvmReconstruction {
        leg: ReconstructedLeg {
            vm: Vm::Evm,
            executed,
            reexec_digest: digest,
            recovered_settlement_id,
            payer_or_source: Some(format!("{payer:#x}")),
            asset: Some(spec.asset.clone()),
            amount: Some(reconstructed_amount),
            recipient: Some(format!("{settlement_contract:#x}")),
            observed_good: None,
            unverifiable_reason: None,
        },
        backend: "evm",
    })
}

fn settlement_input(spec: &EvmPaySpec) -> Result<Vec<u8>, String> {
    match (spec.settlement_binding_mode, spec.recovered_settlement_id.as_deref()) {
        (SettlementBindingMode::None, _) | (_, None) => Ok(Vec::new()),
        (SettlementBindingMode::Slot0, Some(id)) => encode_settlement_id(id),
    }
}

fn encode_settlement_id(id: &str) -> Result<Vec<u8>, String> {
    if id.as_bytes().len() > 32 {
        return Err(format!("settlement_id too long for bytes32: {id}"));
    }
    let mut word = [0u8; 32];
    word[..id.len()].copy_from_slice(id.as_bytes());
    Ok(word.to_vec())
}

fn decode_settlement_id(word: U256) -> Option<SettlementId> {
    if word == U256::ZERO {
        return None;
    }
    let mut buf = [0u8; 32];
    word.to_be_bytes::<32>().into_iter().enumerate().for_each(|(i, byte)| buf[i] = byte);
    let len = buf.iter().position(|byte| *byte == 0).unwrap_or(buf.len());
    std::str::from_utf8(&buf[..len]).ok().map(ToOwned::to_owned)
}

fn digest_evm_leg(prestate: &[AccountState], post_state: &[AccountPost]) -> Result<String, String> {
    let pre_by_address: BTreeMap<String, &AccountState> = prestate
        .iter()
        .map(|account| (account.address.to_lowercase(), account))
        .collect();
    let mut witness_accounts = Vec::with_capacity(post_state.len());

    for post in post_state {
        let pre = pre_by_address.get(&post.address.to_lowercase()).copied();
        let address = parse_address(&post.address)?;
        let nonce = parse_u64_hex(&post.nonce)?;
        let balance = parse_u256_hex(&post.balance_wei)?;
        let code_bytes = decode_hex(
            post.code_hex
                .as_deref()
                .or_else(|| pre.and_then(|account| account.code_hex.as_deref()))
                .unwrap_or(""),
        )?;
        let mut storage = Vec::with_capacity(post.storage.len());
        for [slot, value] in &post.storage {
            storage.push((parse_u256_hex(slot)?, parse_u256_hex(value)?));
        }
        storage.sort_by(|a, b| a.0.cmp(&b.0));
        witness_accounts.push(WitnessAccount {
            address,
            nonce,
            balance,
            code_hash: keccak256(&code_bytes).0,
            storage,
        });
    }

    witness_accounts.sort_by(|a, b| a.address.as_slice().cmp(b.address.as_slice()));

    let mut hasher = Sha256::new();
    put_bytes(&mut hasher, b"probatio-xvm-leg/v1");
    put_bytes(&mut hasher, b"evm");
    for account in witness_accounts {
        hasher.update(account.address.as_slice());
        hasher.update(account.nonce.to_be_bytes());
        hasher.update(account.balance.to_be_bytes::<32>());
        hasher.update(account.code_hash);
        hasher.update((account.storage.len() as u32).to_be_bytes());
        for (slot, value) in account.storage {
            hasher.update(slot.to_be_bytes::<32>());
            hasher.update(value.to_be_bytes::<32>());
        }
    }
    Ok(hex_string(&hasher.finalize()))
}

struct WitnessAccount {
    address: Address,
    nonce: u64,
    balance: U256,
    code_hash: [u8; 32],
    storage: Vec<(U256, U256)>,
}

fn find_post_account<'a>(post_state: &'a [AccountPost], address: &str) -> Option<&'a AccountPost> {
    post_state
        .iter()
        .find(|account| account.address.eq_ignore_ascii_case(address))
}

fn slot_value(account: &AccountPost, slot: U256) -> Result<U256, String> {
    let slot_key = normalize_hex(&format!("{slot:#x}"));
    account
        .storage
        .iter()
        .find(|pair| normalize_hex(&pair[0]) == slot_key)
        .map(|pair| parse_u256_hex(&pair[1]))
        .transpose()?
        .ok_or_else(|| format!("missing storage slot {slot:#x} for {}", account.address))
}

fn parse_address(value: &str) -> Result<Address, String> {
    Address::from_str(value).map_err(|e| format!("bad address {value}: {e}"))
}

fn parse_u128_hex(value: &str) -> Result<u128, String> {
    u128::from_str_radix(value.trim_start_matches("0x"), 16)
        .map_err(|e| format!("bad u128 hex {value}: {e}"))
}

fn parse_u64_hex(value: &str) -> Result<u64, String> {
    u64::from_str_radix(value.trim_start_matches("0x"), 16)
        .map_err(|e| format!("bad u64 hex {value}: {e}"))
}

fn parse_u256_hex(value: &str) -> Result<U256, String> {
    U256::from_str_radix(value.trim_start_matches("0x"), 16)
        .map_err(|e| format!("bad u256 hex {value}: {e}"))
}

fn decode_hex(value: &str) -> Result<Vec<u8>, String> {
    let value = value.trim_start_matches("0x");
    if value.is_empty() {
        return Ok(Vec::new());
    }
    if value.len() % 2 != 0 {
        return Err(format!("hex string had odd length: {value}"));
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    let chars = value.as_bytes();
    for i in (0..chars.len()).step_by(2) {
        let pair = std::str::from_utf8(&chars[i..i + 2]).map_err(|e| format!("invalid hex utf8: {e}"))?;
        let byte = u8::from_str_radix(pair, 16).map_err(|e| format!("invalid hex byte {pair}: {e}"))?;
        bytes.push(byte);
    }
    Ok(bytes)
}

fn put_bytes(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u32).to_be_bytes());
    hasher.update(bytes);
}
