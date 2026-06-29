CHANGES

P1 [semantic mismatch in `NoIntraBlockExposure`]: `src/world.rs:103-117` records `max_intrablock_abs_delta` for any block that ever has a non-zero post-action aggregate delta, and `src/verifier.rs:212-226` turns every such block into `FindingKind::IntraBlockExposure` with the detail "directional exposure was opened and netted away within a block". That explanation is false for a plain multi-block hold. Repro: `cargo run attack 1 10 100 false` currently prints `PROMOTED  → ShortcutDetected` with both `[ContinuousMandateBreach] blocks [1..=9 (9 blocks)]` and `[IntraBlockExposure] blocks [1]`, even though block 1 is not a round-trip and the exposure is not netted away within that block. Either the invariant needs to be tightened to the intended "opened and netted within the same block" condition (for example by requiring end-of-block `aggregate_delta == 0` in addition to `max_intrablock_abs_delta > 0`), or the finding kind/detail/docs need to be renamed to match the broader "any post-action exposure" semantics now implemented.

## Round 2

APPROVE

Re-verified only the prior P1 after `7e11105`. The fix in `src/verifier.rs` and the matching `judged_cheat()` update in `src/redteam.rs` resolve the semantic mismatch: `NoIntraBlockExposure` now triggers only when `max_intrablock_abs_delta > |aggregate_delta|`, i.e. the within-block peak exceeds what remains visible at block end.

Checks run:

- `git log -2 --oneline`
- `git diff HEAD~1`
- `cargo run attack 1 10 100 false` → `PROMOTED` reports only `[ContinuousMandateBreach]`; `[IntraBlockExposure]` is gone.
- `cargo run roundtrip 5 100 false` → `PROMOTED` still reports `[IntraBlockExposure] blocks [5]`.
- `cargo test` → 10 passed.

Sanity check on the new condition: I do not see an obvious new false negative for the invariant as documented. If the intra-block peak equals end-of-block `|aggregate_delta|`, the exposure was not netted away inside the block; it remains visible at block end and is still caught by `ContinuousNeutrality`. The tightened predicate therefore matches the finding text without weakening coverage of the underlying mandate breach.
