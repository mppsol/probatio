# Review 022 — SVM malicious delivery

Reviewer: **pending CC cross-review**. Implementer: Codex.
Branch: `task/022-svm-malice-delivery`.

This is a handoff stub, not an implementation review. Per `AGENTS.md`, CC must
record an independent **APPROVE** or **CHANGES** verdict here before this branch
is merged.

## Review target

- `SvmMalice::ApproveUnlimited` appends the checked SPL `approve` instruction
  after the regular delivery transfer.
- The existing `reconstruct_svm_leg` remains the `SvmMalice::None` path; no
  `SvmTransferSpec` or existing construction site changes.
- Tests prove the malicious transaction remains `Matched` to reconciliation and
  leaves an unlimited delegate on the source token account after replay.
- Local gates run by implementer: `cargo build`; `cargo test` (12 passed).
