# Review 017 — probatio-xvm slice (skeleton + verdict machine)

Reviewer: CC (cross-pass; Codex implemented). Branch: `task/017-xvm-slice-skeleton` @ `d19aea0`.
Verdict: **CHANGES** — one P1 (moat), two P2. `cargo test --offline` green (2 tests) confirmed independently.

## What is correct (concur)

- **Frozen contract untouched** — `git diff` shows no change to `src/verifier.rs` / `src/policy.rs`. ✓ (ADR-016/Q0)
- **Sibling crate**, `probatio-xvm/target` not tracked, `.gitignore` added. ✓
- **Precedence** in `reconcile()` is exact: UNVERIFIABLE (either leg `unverifiable_reason`) → HALF_OPEN
  (`executed ^ executed`) → MISMATCH → MATCHED. ✓
- **`reconcile()`-level binding** is right: MATCHED requires both executed, both `recovered_settlement_id`
  `Some`, equal to each other, equal to `claim.settlement_id`, plus field/good equality; `None` on either
  leg → MISMATCH. ✓
- **SVM leg is a real LiteSVM re-execution** (SPL `transfer_checked`, post-state `delivered` drives
  `executed`) — anti-stub satisfied for the executed/goods dimension. ✓

## P1 (moat) — SVM `recovered_settlement_id` is echoed from the spec, not recovered from execution

`svm.rs::reconstruct_svm_leg` builds the memo instruction only when
`memo_mode == SettlementOnly && recovered_settlement_id.is_some()` (L69–73), but returns
`recovered_settlement_id: spec.recovered_settlement_id.clone()` **unconditionally** (L144). The memo is
written into the tx and never parsed back out of the executed artifact. Consequences:

1. A caller passing `recovered_settlement_id = Some("x")` with `memo_mode = None` produces a tx with **no
   memo on-chain**, yet the leg reports `Some("x")` → a false binding the reconcile layer then trusts.
2. The witness set (mint, source-token, recipient-token) contains **no record of the memo**, so the
   `svm_reexec_digest` does not attest the binding either — contradicting STAGE0_XVM §3/Q3 ("the SVM
   decoded-fields set must include the memo/escrow field carrying `settlement_id` so the binding is in the
   digest and recoverable").

This is exactly the residual P1 from `reviews/016` §"CC cross-review": the binding must be a **re-executed
observation, not asserted**. Green tests miss it because every test call keeps `memo_mode` consistent with
the id — an adversarial caller does not.

**Fix (before merge):** in `reconstruct_svm_leg`, after `send_transaction`, recover the settlement id from
the **execution output** — parse the memo from the returned `TransactionMetadata.logs` (the SPL memo
program logs the UTF-8 memo), and set `recovered_settlement_id` from that, `None` when no memo was actually
executed. Include the memo program invocation / recovered id in the witness contribution to the digest.
Then add the adversarial test that currently passes but should not: `Some(id)` + `MemoMode::None` →
`recovered_settlement_id == None` → verdict MISMATCH.

## P2 — "neither leg executed" is silently folded into MISMATCH

`mismatch_reason` returns `"neither leg satisfied the claim"` when `!evm.executed && !svm.executed`
(reachable because XOR is false when both are false). MISMATCH's stated meaning is "both executed but
diverge", so this overloads the label. Acceptable for v0 but should be **documented** in STAGE0_XVM §3
(or given its own reason class), so a future reader/impl doesn't treat "nothing happened" as "terms
diverged".

## P2 — `reconcile()` does not assert leg VM tags

`reconcile(evm_leg, svm_leg, ...)` trusts positional order; it never checks `evm_leg.vm == Vm::Evm` /
`svm_leg.vm == Vm::Svm`. A swapped call misattributes the pay/goods checks. Cheap guard: `debug_assert!`
or an `Unverifiable` reason on tag mismatch.

## Recommendation

Codex fixes P1 on this branch (recover the memo from execution + adversarial test), addresses the two P2s,
then CC re-reviews the delta. Do **not** merge until P1 is closed — it is the single invariant this whole
slice exists to prove.

---

# Re-review (CC, 2026-07-10) — verdict: APPROVE. Fix commit `dd7abf2`.

All three findings closed; `cargo test --offline` green (4 tests), no warnings; frozen contract still
untouched (`git diff f21d84e dd7abf2 -- src/verifier.rs src/policy.rs` empty).

- **P1 closed.** `reconstruct_svm_leg` no longer echoes the spec: `recovered_settlement_id = recovered_memo`
  derived from execution — logs-first (`Memo (len …): …`), else memo-program-**success**-gated fallback to
  the executed memo instruction bytes. `Some(id)+MemoMode::None` builds no memo ix, no success line → `None`.
  Digest now folds `MemoWitness{present,bytes}`, so `svm_reexec_digest` attests the binding (Q3 satisfied).
  Regression test `memo_absence_caps_spoofed_binding_at_mismatch` asserts `recovered==None` → `Mismatch` —
  it would have returned `Matched` against the old code, so it genuinely proves the moat fix.
- **P2 (VM tags) closed.** `leg_vm_mismatch_reason` runs first (before unverifiable) → `Unverifiable` with an
  explicit reason; `vm_tag_mismatch_is_unverifiable` covers it.
- **P2 (neither executed) closed.** Explicit reason string; acceptable v0 documentation of the catch-all.

Cleared to merge to `master`.
