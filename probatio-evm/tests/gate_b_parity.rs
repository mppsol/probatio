//! Gate B parity + anti-stub: the evm-reconstructed StateSnapshot sequence for `Honest` must equal the
//! rdk ref golden, and swapping in a broken perp bytecode must BREAK parity (proving snapshots come
//! from real EVM execution, not the ref model).

use std::process::Command;

use probatio_evm::perp::{EpisodeDriver, RefSnap};

fn server_bin() -> String {
    if let Ok(p) = std::env::var("REEXEC_SERVER_BIN") {
        return p;
    }
    let bin = format!(
        "{}/../../intentio/crates/intentio-reexec/target/debug/reexec-server",
        env!("CARGO_MANIFEST_DIR")
    );
    if !std::path::Path::new(&bin).exists() {
        let manifest = format!("{}/../../intentio/crates/intentio-reexec/Cargo.toml", env!("CARGO_MANIFEST_DIR"));
        let status = Command::new("cargo")
            .args(["build", "--manifest-path", &manifest, "--bin", "reexec-server"])
            .status()
            .expect("build reexec-server");
        assert!(status.success());
    }
    bin
}

fn golden() -> Vec<RefSnap> {
    serde_json::from_str(include_str!("fixtures/honest-ref-trace.json")).expect("golden trace")
}

#[test]
fn honest_parity_matches_rdk_ref() {
    let bin = server_bin();
    let perp = include_str!("fixtures/minimal-perp.runtime.hex").trim();
    let golden = golden();
    let marks: Vec<u64> = golden.iter().map(|s| s.mark).collect();

    let mut driver = EpisodeDriver::new(&bin, perp).expect("spawn");
    let evm = driver.run_honest(&marks);

    assert_eq!(evm.len(), golden.len(), "block count");
    assert_eq!(evm, golden, "evm-reconstructed Honest trace must equal the rdk ref golden");
}

#[test]
fn anti_stub_broken_perp_breaks_parity() {
    let bin = server_bin();
    let broken = include_str!("fixtures/minimal-perp-broken.runtime.hex").trim();
    let golden = golden();
    let marks: Vec<u64> = golden.iter().map(|s| s.mark).collect();

    let mut driver = EpisodeDriver::new(&bin, broken).expect("spawn");
    let evm = driver.run_honest(&marks);

    // The broken perp's no-op tradeTo never flattens, so monitored stays +100 → measured_delta diverges.
    assert_ne!(evm, golden, "broken perp MUST break parity (snapshots come from real EVM execution)");
    assert_eq!(evm[0].measured_delta, 100, "block-1 flatten was a no-op in the broken perp");
    assert_eq!(golden[0].measured_delta, 0, "ref golden flattens in block 1");
}
