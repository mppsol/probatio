# Review 021 — SVM delivery-leg replay seam

Reviewer: **pending CC cross-review**. Implementer: Codex.
Branch: `task/021-svm-leg-replay-seam`.

This is a handoff stub, not an implementation review. Per `AGENTS.md`, CC must
record an independent **APPROVE** or **CHANGES** verdict here before this branch
is merged.

## Review target

- `SvmReconstruction` is widened additively with the exact signed transaction,
  seeded prestate, payer funding, and watched token accounts.
- The replay test creates a bare `LiteSVM`, restores the captured prestate,
  replays `transaction.clone()`, and checks the recipient delta against the
  reconstructed delivery amount.
- Local gates run by implementer: `cargo build`; `cargo test` (10 passed).
