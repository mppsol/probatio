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

use probatio_evm::{decode_storage_slot, normalize_hex, ReexecClient};
use tiny_keccak::{Hasher, Keccak};

const CONTRACT: &str = "0x0000000000000000000000000000000000001000";

fn reexec_manifest() -> String {
    format!("{}/../../intentio/crates/intentio-reexec/Cargo.toml", env!("CARGO_MANIFEST_DIR"))
}

/// Locate the server binary; build it if missing. Overridable via REEXEC_SERVER_BIN.
fn server_bin() -> String {
    if let Ok(p) = std::env::var("REEXEC_SERVER_BIN") {
        return p;
    }
    let bin = format!(
        "{}/../../intentio/crates/intentio-reexec/target/debug/reexec-server",
        env!("CARGO_MANIFEST_DIR")
    );
    if !std::path::Path::new(&bin).exists() {
        let status = Command::new("cargo")
            .args(["build", "--manifest-path", &reexec_manifest(), "--bin", "reexec-server"])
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

    // (2) Varied caller (0x22..): storage[0] must track the freshly-sent input.
    let varied = varied_request(0x22);
    let live2 = client.call_raw(&varied).expect("round-trip varied");
    let varied_val = decode_storage_slot(&live2, CONTRACT, "0x0").expect("slot present (varied)");
    let expected_varied = expected_slot_for_caller(addr20(0x22));
    assert_eq!(
        normalize_hex(&varied_val),
        expected_varied,
        "varied-caller storage[0] must equal keccak(word32(caller)) from the LIVE execution"
    );

    // (3) Bypass detection: a backend that replays the fixed canonical golden value would return the
    // 0x11 hash for the 0x22 caller — i.e. it FAILS the varied check. Assert the two differ, proving
    // the anti-stub goes red under a golden-replay bypass.
    assert_ne!(
        expected_slot_for_caller(addr20(0x11)),
        expected_varied,
        "a fixed-golden bypass must diverge on varied input (anti-stub would be toothless otherwise)"
    );
}
