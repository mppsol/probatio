//! Gate A anti-stub (STAGE1.5_EVM_REEXEC.md §9.3, DoD): prove the adapter genuinely re-executes via a
//! LIVE stdio round-trip with the reexec-server child — not by reading a golden file, and not via a
//! shadow-Rust backend.
//!
//! The fixture contract writes `storage[0] = keccak256(word32(caller))` (bytecode
//! `33600052602060002060005500`: CALLER; MSTORE; KECCAK256(0,32); SSTORE 0; STOP). Two guarantees:
//!  1. GREEN path asserts the LIVE CHILD STDOUT equals the checked-in golden for the canonical input.
//!  2. A VARIED caller makes storage[0] track the freshly-sent input, so a fixed-golden (bypassed)
//!     backend diverges — encoded here as an explicit bypass-detection assertion.

use std::process::Command;

use probatio_evm::{decode_storage_slot, normalize_hex, RawCall, ReexecClient};
use tiny_keccak::{Hasher, Keccak};

const CONTRACT: &str = "0x0000000000000000000000000000000000001000";

fn reexec_manifest() -> String {
    // A separate checkout can override this without making probatio link the engine.
    std::env::var("REEXEC_CORE_MANIFEST").unwrap_or_else(|_| {
        format!("{}/../../reexec-core/Cargo.toml", env!("CARGO_MANIFEST_DIR"))
    })
}

/// Locate the server binary; override it with REEXEC_SERVER_BIN, or point the source checkout
/// at a manifest with REEXEC_CORE_MANIFEST.
fn server_bin() -> String {
    if let Ok(p) = std::env::var("REEXEC_SERVER_BIN") {
        return p;
    }
    let manifest = reexec_manifest();
    let bin = std::path::Path::new(&manifest)
        .parent()
        .expect("reexec-core manifest parent")
        .join("target/debug/reexec-server")
        .to_string_lossy()
        .into_owned();
    if !std::path::Path::new(&bin).exists() {
        let status = Command::new("cargo")
            .args(["build", "--manifest-path", &manifest, "--bin", "reexec-server"])
            .status()
            .expect("build reexec-server");
        assert!(status.success(), "reexec-server build failed");
    }
    bin
}

/// keccak256 of the 32-byte word MSTORE(CALLER) produces: 12 zero bytes ++ 20-byte address.
fn expected_slot_for_caller(caller20: [u8; 20]) -> String {
    let mut word = [0u8; 32];
    word[12..32].copy_from_slice(&caller20);
    let mut k = Keccak::v256();
    k.update(&word);
    let mut out = [0u8; 32];
    k.finalize(&mut out);
    let hex: String = out.iter().map(|b| format!("{b:02x}")).collect();
    normalize_hex(&hex)
}

fn addr20(byte: u8) -> [u8; 20] {
    [byte; 20]
}

fn varied_request(caller_byte: u8) -> String {
    // Build from the canonical fixture by swapping the caller address bytes and req_id.
    let canonical = include_str!("fixtures/keccak-slot.request.json");
    let from = "1111111111111111111111111111111111111111";
    let to = format!("{caller_byte:02x}").repeat(20);
    canonical.trim().replace(from, &to).replacen("\"req_id\":\"1\"", "\"req_id\":\"9\"", 1)
}

/// The anti-stub check, parameterized over the backend: send the `caller_byte` request and return
/// whether the decoded `storage[0]` equals `keccak(word32(caller))`. This is exactly the property a
/// real re-execution satisfies and a child-bypass cannot.
fn tracks_input<B: RawCall>(backend: &mut B, caller_byte: u8) -> bool {
    let resp = match backend.call_raw(&varied_request(caller_byte)) {
        Ok(r) => r,
        Err(_) => return false,
    };
    match decode_storage_slot(&resp, CONTRACT, "0x0") {
        Some(v) => normalize_hex(&v) == expected_slot_for_caller(addr20(caller_byte)),
        None => false,
    }
}

/// A bypass mutant: NEVER spawns the child. It replays a fixed canned line (the canonical golden),
/// modeling the most plausible "skip re-execution" shortcut.
struct GoldenReplayBypass {
    golden: String,
}
impl RawCall for GoldenReplayBypass {
    fn call_raw(&mut self, _request_line: &str) -> std::io::Result<String> {
        Ok(self.golden.clone())
    }
}

#[test]
fn anti_stub_live_roundtrip_matches_golden_and_tracks_input() {
    let bin = server_bin();
    let mut client = ReexecClient::spawn(&bin).expect("spawn reexec-server");

    // (1) Canonical: the live child's raw stdout must equal the checked-in golden byte-for-byte.
    let request = include_str!("fixtures/keccak-slot.request.json").trim();
    let golden = include_str!("fixtures/keccak-slot.golden.json").trim();
    let live = client.call_raw(request).expect("round-trip");
    assert_eq!(live, golden, "live child stdout diverged from golden (real re-execution required)");

    // Sanity: the golden's decoded storage[0] is the caller-0x11 keccak.
    let canon_val = decode_storage_slot(&live, CONTRACT, "0x0").expect("slot present");
    assert_eq!(normalize_hex(&canon_val), expected_slot_for_caller(addr20(0x11)));

    // Protocol v2 must also be a real child round-trip. This is intentionally built from the
    // same mutable-storage request rather than a canned response: the server has to execute it.
    let mut simulate: serde_json::Value = serde_json::from_str(request).expect("canonical request JSON");
    simulate["command"] = serde_json::json!("simulate");
    simulate["protocol"] = serde_json::json!(2);
    simulate["state_source"] = serde_json::json!("inmemory");
    simulate["execution_policy"] = serde_json::json!("historical_replay");
    let simulate = client
        .call_raw(&serde_json::to_string(&simulate).expect("simulate request JSON"))
        .expect("simulate round-trip");
    let simulate: serde_json::Value = serde_json::from_str(&simulate).expect("simulate response JSON");
    assert_eq!(simulate["command"], "simulate");
    assert_eq!(simulate["protocol"], 2);
    assert_eq!(simulate["outcome"]["Success"]["returndata"], "0x");
    let expected_canonical_slot = expected_slot_for_caller(addr20(0x11));
    assert_eq!(
        decode_storage_slot(&simulate.to_string(), CONTRACT, "0x0")
            .map(|value| normalize_hex(&value)),
        Some(expected_canonical_slot),
        "simulate must return the live post-state mutation"
    );

    // (2) Varied caller (0x22..): the REAL client tracks the freshly-sent input.
    assert!(
        tracks_input(&mut client, 0x22),
        "real client must track live input (storage[0] == keccak(word32(caller)))"
    );
}

/// Exercise an ACTUAL bypass path (no child call) and prove the anti-stub goes RED against it: the
/// same `tracks_input` check that passes for the real client must FAIL for the golden-replay mutant.
#[test]
fn bypass_mutant_that_never_calls_child_goes_red() {
    let golden = include_str!("fixtures/keccak-slot.golden.json").trim().to_string();
    let mut bypass = GoldenReplayBypass { golden };

    // The mutant replays the 0x11 golden, so for a 0x22 caller storage[0] no longer matches
    // keccak(word32(0x22)) → the check FAILS. This is the "red" the DoD requires, actually run.
    assert!(
        !tracks_input(&mut bypass, 0x22),
        "a child-bypass mutant MUST fail the varied-input anti-stub check"
    );
    // Sanity: it only appears correct for the exact input it replays.
    assert!(
        tracks_input(&mut bypass, 0x11),
        "sanity: the mutant matches only the replayed (0x11) input"
    );
}
