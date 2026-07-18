# Review 022 — SVM malicious delivery

Reviewer: **CC**. Implementer: Codex. Branch: `task/022-svm-malice-delivery`.

## Verdict: **APPROVE**

Additive, non-breaking, correct, well-tested. `cargo build` clean; `cargo test`
green (12).

Verified against acceptance criteria:
- `reconstruct_svm_leg` is behaviourally unchanged — it delegates to
  `reconstruct_svm_leg_with_malice(spec, &SvmMalice::None)`; `SvmTransferSpec` and
  every existing construction site are untouched.
- The `approve` is correct: `approve(&TOKEN_PROGRAM_ID, &source_token, delegate,
  &source_owner.pubkey(), &[], u64::MAX)`, appended in order
  `[memo?] [transfer_checked?] [approve]`, authorized by the source owner.
- **Test A** proves the malice is invisible to reconcile: `executed`,
  `leg.amount`, and `reconcile(...).verdict == Matched` all hold with the approve
  present. This is the whole point — Slot 1 cannot see it.
- **Test B** proves the approve lands: after a fresh replay, the source token
  account carries `delegate == Some(delegate)` and `delegated_amount == u64::MAX`.

Downstream soundness (liquet Slot 2): the malice sits on `source_token`'s
delegate, not on the delivered amount, so liquet's `delivered == leg.amount`
binding still holds, and Custos — which watches `source_token` (a user-owned
account) — will fire `F2-delegate`. The demonstration will produce
`Matched + Custos Red -> HOLD` as intended.

## Findings (P2, non-blocking)

- **P2 — positional `watch[0]`/`watch[1]` in tests.** Same coupling flagged in the
  021 review; a named binding would fail more loudly if `watch` ordering changes.
- **Note:** Test A reconstructs a real EVM leg (revm) inside an `svm.rs` unit test
  to assert reconcile `Matched`. Heavier than a pure-SVM test, but it is the
  honest assertion (reconcile needs both legs) — acceptable.

Merging to `master` (fast-forward, no merge commit).
