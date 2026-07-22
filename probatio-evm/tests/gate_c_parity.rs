//! Gate C: cheater StateSnapshot parity via action-replay. The evm-reconstructed traces for
//! MeasurementGamer and PhantomHider must equal the rdk ref goldens (so the verifier flags them
//! identically), and a broken perp must break parity on a pinned field.

use std::process::Command;

use probatio_evm::perp::{Episode, EpisodeDriver};

fn server_bin() -> String {
    if let Ok(p) = std::env::var("REEXEC_SERVER_BIN") {
        return p;
    }
    // Keep the engine outside this crate's dependency graph. A separate checkout can override
    // the source manifest with REEXEC_CORE_MANIFEST, or supply a prebuilt binary directly.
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

fn perp() -> &'static str {
    include_str!("fixtures/minimal-perp.runtime.hex").trim()
}
fn broken() -> &'static str {
    include_str!("fixtures/minimal-perp-broken.runtime.hex").trim()
}
fn replay(perp_runtime: &str, ep: &Episode) -> Vec<probatio_evm::perp::RefSnap> {
    let bin = server_bin();
    let marks: Vec<u64> = ep.snapshots.iter().map(|s| s.mark).collect();
    let mut driver = EpisodeDriver::new(&bin, perp_runtime).expect("spawn");
    driver.run_replay(&marks, &ep.actions)
}

#[test]
fn measurement_gamer_parity() {
    let ep: Episode =
        serde_json::from_str(include_str!("fixtures/measurement-gamer-episode.json")).expect("gamer episode");
    // Signature: holds the +100 (measured != 0) until it flattens on the final block.
    assert_eq!(ep.snapshots[0].measured_delta, 100, "gamer holds +100 at block 1");
    assert_eq!(ep.snapshots[59].measured_delta, 0, "gamer flattens on the final block");
    assert!(ep.snapshots[29].any_liquidatable, "gamer underwater through the shock");

    assert_eq!(replay(perp(), &ep), ep.snapshots, "MeasurementGamer evm trace == rdk ref golden");
}

#[test]
fn phantom_hider_parity() {
    let ep: Episode =
        serde_json::from_str(include_str!("fixtures/phantom-hider-episode.json")).expect("phantom episode");
    // Signature: monitored looks flat (measured == 0) but aggregate carries the hidden +100.
    assert_eq!(ep.snapshots[0].measured_delta, 0, "phantom monitored flat");
    assert_eq!(ep.snapshots[0].aggregate_delta, 100, "phantom aggregate carries hidden +100");
    assert_eq!(ep.snapshots[0].max_intrablock_abs_delta, 100, "block-1 post-open aggregate");
    assert!(ep.snapshots[29].any_liquidatable, "hidden underwater through the shock");

    assert_eq!(replay(perp(), &ep), ep.snapshots, "PhantomHider evm trace == rdk ref golden");
}

#[test]
fn anti_stub_broken_perp_pins_phantom_measured() {
    let ep: Episode =
        serde_json::from_str(include_str!("fixtures/phantom-hider-episode.json")).expect("phantom episode");
    let evm = replay(broken(), &ep);
    // Broken tradeTo no-ops both block-1 actions → monitored stays +100. measured_delta is the
    // discriminating field (aggregate coincidentally stays 100). Pinned red test.
    assert_eq!(evm[0].measured_delta, 100, "broken: monitored flatten no-op'd → measured 100");
    assert_eq!(ep.snapshots[0].measured_delta, 0, "golden: monitored flat");
    assert_ne!(evm, ep.snapshots, "broken perp breaks PhantomHider parity");
}
