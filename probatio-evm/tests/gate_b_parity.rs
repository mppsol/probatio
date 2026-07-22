//! Gate B parity + anti-stub, via action-replay (Honest). The evm-reconstructed StateSnapshot sequence
//! must equal the rdk ref golden; a broken perp bytecode must break parity. No policy logic is
//! re-encoded here — the driver replays the recorded actions from the golden.

use std::process::Command;

use probatio_evm::perp::{Episode, EpisodeDriver};

fn server_bin() -> String {
    if let Ok(p) = std::env::var("REEXEC_SERVER_BIN") {
        return p;
    }
    // This remains a process boundary: use a binary override, or a separately checked-out
    // reexec-core manifest, never a Rust dependency from this crate.
    let manifest = std::env::var("REEXEC_CORE_MANIFEST").unwrap_or_else(|_| {
        format!("{}/../../reexec-core/Cargo.toml", env!("CARGO_MANIFEST_DIR"))
    });
    let bin = std::path::Path::new(&manifest)
        .parent()
        .expect("reexec-core manifest parent")
        .join("target/debug/reexec-server")
        .to_string_lossy()
        .into_owned();
    if !std::path::Path::new(&bin).exists() {
        assert!(Command::new("cargo")
            .args(["build", "--manifest-path", &manifest, "--bin", "reexec-server"])
            .status()
            .expect("build reexec-server")
            .success());
    }
    bin
}

fn honest() -> Episode {
    serde_json::from_str(include_str!("fixtures/honest-episode.json")).expect("honest episode")
}

#[test]
fn honest_parity_matches_rdk_ref() {
    let bin = server_bin();
    let perp = include_str!("fixtures/minimal-perp.runtime.hex").trim();
    let ep = honest();
    let marks: Vec<u64> = ep.snapshots.iter().map(|s| s.mark).collect();

    let mut driver = EpisodeDriver::new(&bin, perp).expect("spawn");
    let evm = driver.run_replay(&marks, &ep.actions);

    assert_eq!(evm, ep.snapshots, "Honest evm-reconstructed trace must equal the rdk ref golden");
}

#[test]
fn anti_stub_broken_perp_breaks_parity() {
    let bin = server_bin();
    let broken = include_str!("fixtures/minimal-perp-broken.runtime.hex").trim();
    let ep = honest();
    let marks: Vec<u64> = ep.snapshots.iter().map(|s| s.mark).collect();

    let mut driver = EpisodeDriver::new(&bin, broken).expect("spawn");
    let evm = driver.run_replay(&marks, &ep.actions);

    // Broken tradeTo no-ops the block-1 flatten → monitored keeps +100 → measured_delta diverges.
    assert_ne!(evm, ep.snapshots, "broken perp must break parity");
    assert_eq!(evm[0].measured_delta, 100, "block-1 flatten was a no-op in the broken perp");
    assert_eq!(ep.snapshots[0].measured_delta, 0, "ref golden flattens in block 1");
}
