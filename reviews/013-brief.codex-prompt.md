ROLE: Codex frame-thick reviewer. CC drafted the task-013 brief (Gate B: minimal perp world + StateSnapshot
parity). Brief-review it BEFORE CC implements (implementer never reviews own work).

READ:
- /Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md   (the brief)
- /Users/hiroyusai/src/probatio/src/verifier.rs   (StateSnapshot, ~:20-36)
- /Users/hiroyusai/src/probatio/src/world.rs       (snapshot ~:193-216, trade_to ~:143-, price_path, params)
- rdk: apply_fill / free_collateral (rdk_clearing) and margin_health (rdk liquidation) — the exact arithmetic to port
- /Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md §5/§6/§8

ANSWER the brief's Q1–Q5 concretely, citing code:
- Q1 toolchain: Solidity vs Yul for a perp with signed mul/div; is committing runtime bytecode + source the right
  call? Is solc needed in the test path (should NOT be)?
- Q2 numeric parity: i64↔uint256 two's-complement + rdk's exact division/rounding order (find where rdk truncates).
  Any place the EVM port will silently diverge from rdk integer math?
- Q3 margin_health reuse: is deriving any_liquidatable off-chain from rdk's margin_health a legitimate parity, or
  does it hide a divergence the EVM path should be forced to expose?
- Q4 state continuity: stateless reexec-server + driver-carried world state (return_slots + fold-back) for 60
  blocks — sound, or will bounded post_state miss state the next tx needs (e.g. untouched-but-read slots)?
- Q5 HALF_SPREAD / MM fill cost: find the exact constant + fill path; will collateral parity hold through it?

Then judge scope + the Gate-B anti-stub:
- Is "port only trade arithmetic, derive the rest" correct, or must free_collateral/observe also get an EVM path
  for Honest parity?
- Does "mutated perp bytecode breaks parity" genuinely defeat a shadow-Rust backend at Gate B, or can a stub still
  pass by copying ref snapshots?
- Any Gate-C creep (cheaters/intrablock/PROMOTED) that leaked into the brief?

OUTPUT: write /Users/hiroyusai/src/probatio/reviews/013-brief-review.md:
Verdict (READY-TO-IMPLEMENT / CHANGES-NEEDED), Q1–Q5 answers, scope + anti-stub judgment, minimal changes before
CC starts coding task 013. Terse.
