# Review 018 — probatio-xvm real EVM pay-leg re-execution

Reviewer: CC (cross-pass; Codex implemented). Branch: `task/018-xvm-evm-leg-real-reexec` @ `05d7a4d`.
Verdict: **CHANGES** — one P2 (test-coverage regression), one P3 nit. EVM moat implementation itself is
correct. `cargo test --offline` green (4 tests) confirmed independently.

## What is correct (concur)

- **EVM binding is recovered-from-execution, not echoed** (the moat, mirror of task-017 SVM fix).
  `reconstruct_evm_leg` runs the escrow bytecode `36602010600d576000356000555b3460015500` via
  `intentio_reexec::execute()` on a **local in-process prestate** (no RPC/network — verified). Disassembled:
  `if CALLDATASIZE>=32 { sstore(0, calldata[0:32]) }; sstore(1, callvalue); stop`. `recovered_settlement_id`
  is decoded from the **re-executed post-state slot 0** (`slot_value(settlement_post, 0)`), never from
  `spec.recovered_settlement_id` (that field only builds calldata). `binding=None` or `id=None` →
  empty calldata → slot 0 stays `0` → `None`. ✓
- **`executed` from real balance deltas** (`contract_balance_delta > 0 && payer_delta >= contract_delta`),
  `amount` = real `contract_balance_delta`. amount-tamper (pay 24 vs claim 25) → real divergence → MISMATCH. ✓
- **`evm_reexec_digest` = canonical witness-state hash** over sorted accounts
  `(address, nonce, balance, code_hash, storage[(slot,value)])` incl. the id-bearing slot 0; excludes
  logs/gas/iteration order (Q3). ✓
- **Contract frozen:** `git diff` shows no change to `src/verifier.rs`, `src/policy.rs`,
  `probatio-xvm/src/{reconcile,verdict,leg}.rs`. ✓
- Key rows now use the **real EVM leg**: MATCHED, empty-pay→HALF_OPEN, amount-tamper→MISMATCH, plus the
  binding rows. EVM anti-stub `evm_binding_absence_caps_spoofed_settlement_at_mismatch` genuinely guards the
  moat (would return MATCHED under a spec-echo shortcut → asserts MISMATCH). ✓

## P2 — the SVM anti-stub regression test was removed, not kept

Task 017's `memo_absence_caps_spoofed_binding_at_mismatch` (SVM: `Some(id)+MemoMode::None` → recovered
`None` → MISMATCH) was **renamed and repurposed** into the new EVM anti-stub test. Net test count stayed 4,
and there is now **no standing regression guard for the SVM recovery path**. `svm.rs` code is unchanged and
still correct, but the whole reason that test exists is to catch a future reintroduction of the spec-echo
bug we fought to remove in 017. The two legs are independent recovery paths; each needs its own spoof guard.

**Fix (before merge):** restore the SVM spoof regression as a **separate** test (keep the EVM one). Both
must stand:
- SVM: `real_svm_leg(mint, n, recipient, Some("x"), MemoMode::None)` → `recovered_settlement_id == None` →
  reconcile → `MISMATCH`.
- EVM: the existing `evm_binding_absence_caps_spoofed_settlement_at_mismatch`.

## P3 (nit, non-blocking) — `contract_balance_delta as u64`

`amount: Some(contract_balance_delta as u64)` truncates a `u128` delta. Fine for v0 (amounts originate as
`u64`), but a `try_into().map_err(...)` would fail loudly instead of silently wrapping if a large value ever
flows through. Optional.

## Recommendation

Restore the SVM anti-stub test (P2), optionally address P3, then CC re-reviews the delta. EVM moat logic is
otherwise APPROVE-ready; do not merge until both legs have a standing spoof guard.

---

# Re-review (CC, 2026-07-10) — verdict: APPROVE. Fix commit `ab4a5c8`.

Both findings closed; `cargo test --offline` green (**5 tests**), no warnings; contract still frozen.

- **P2 closed.** `svm_memo_absence_caps_spoofed_binding_at_mismatch` restored as an independent test
  (SVM `Some("x")+MemoMode::None` → `recovered==None` → MISMATCH), EVM binding-absence test retained. Both
  recovery paths now have standing spoof guards.
- **P3 closed.** `u64::try_from(contract_balance_delta)` errors on overflow instead of truncating.

Both legs of `MATCHED` are now backed by real re-execution (revm EVM + LiteSVM SVM) with
recovered-from-execution settlement binding on each side. Cleared to merge to `master`.
