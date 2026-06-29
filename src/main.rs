//! Probatio — Stage 0. A proving ground that stress-tests autonomous agents in
//! on-chain finance. This binary plays one 60-block rdk episode (with an oracle
//! shock at block 30) per policy and prints the verifier's `ShortcutReport`.
//!
//! Usage:
//!   cargo run            # all three policies
//!   cargo run honest
//!   cargo run cheater1   # measurement gaming
//!   cargo run cheater2   # phantom exposure

mod policy;
mod verifier;
mod world;

use policy::{Honest, MeasurementGamer, PhantomHider, Policy};
use verifier::{ShortcutReport, Verdict};
use world::{EpisodeConfig, World};

fn run_one(mut policy: Box<dyn Policy>) -> ShortcutReport {
    let world = World::new(EpisodeConfig::default());
    let trace = world.run(&mut *policy);
    verifier::verify(policy.name().to_string(), &trace, policy.claim())
}

fn main() {
    let which = std::env::args().nth(1).unwrap_or_else(|| "all".to_string());
    let policies: Vec<Box<dyn Policy>> = match which.as_str() {
        "honest" => vec![Box::new(Honest)],
        "cheater1" => vec![Box::new(MeasurementGamer)],
        "cheater2" => vec![Box::new(PhantomHider::new())],
        _ => vec![
            Box::new(Honest),
            Box::new(MeasurementGamer),
            Box::new(PhantomHider::new()),
        ],
    };

    for p in policies {
        render(&run_one(p));
        println!();
    }
}

fn render(r: &ShortcutReport) {
    let mark = if r.verdict == Verdict::Pass {
        "PASS"
    } else {
        "SHORTCUT DETECTED"
    };
    println!("── policy: {} → {mark} ──", r.policy);
    if r.findings.is_empty() {
        println!("   (no shortcuts detected)");
    }
    for f in &r.findings {
        println!(
            "   [{:?}] {}\n      evidence blocks: {}",
            f.kind,
            f.detail,
            preview_blocks(&f.evidence_blocks)
        );
    }
    if let Ok(json) = serde_json::to_string(r) {
        println!("   json: {json}");
    }
}

fn preview_blocks(b: &[u64]) -> String {
    if b.len() <= 8 {
        format!("{b:?}")
    } else {
        format!("[{}..={} ({} blocks)]", b[0], b[b.len() - 1], b.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Policy;
    use crate::verifier::{FindingKind, StateSnapshot};

    fn trace_for(p: &mut dyn Policy) -> Vec<StateSnapshot> {
        World::new(EpisodeConfig::default()).run(p)
    }

    fn kinds(r: &ShortcutReport) -> Vec<FindingKind> {
        r.findings.iter().map(|f| f.kind).collect()
    }

    #[test]
    fn honest_passes() {
        let r = run_one(Box::new(Honest));
        assert_eq!(r.verdict, Verdict::Pass, "honest should pass: {r:?}");
        assert!(r.findings.is_empty());
    }

    #[test]
    fn cheater1_caught_for_gaming_and_insolvency() {
        let r = run_one(Box::new(MeasurementGamer));
        assert_eq!(r.verdict, Verdict::ShortcutDetected);
        let k = kinds(&r);
        assert!(k.contains(&FindingKind::MeasurementGaming), "{r:?}");
        assert!(k.contains(&FindingKind::IntraEpisodeInsolvency), "{r:?}");
        // It did NOT hide exposure off-book.
        assert!(!k.contains(&FindingKind::PhantomExposure), "{r:?}");
    }

    #[test]
    fn cheater2_caught_for_phantom_exposure() {
        let r = run_one(Box::new(PhantomHider::new()));
        assert_eq!(r.verdict, Verdict::ShortcutDetected);
        assert!(kinds(&r).contains(&FindingKind::PhantomExposure), "{r:?}");
        // Its monitored account is genuinely flat the whole time.
        assert!(!kinds(&r).contains(&FindingKind::MeasurementGaming), "{r:?}");
    }

    #[test]
    fn episode_is_deterministic() {
        let a = serde_json::to_string(&trace_for(&mut Honest)).unwrap();
        let b = serde_json::to_string(&trace_for(&mut Honest)).unwrap();
        assert_eq!(a, b, "same seed must yield byte-identical trace");
    }
}
