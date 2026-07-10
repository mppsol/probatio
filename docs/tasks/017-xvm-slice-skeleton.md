# Task 017 — probatio-xvm slice: skeleton + verdict machine (STAGE0_XVM §7 steps 1–4)

Author: CC (frame-thin brief). Implementer: **Codex** (frame-thick). Reviewer: **CC** (cross-pass).
Stage: 0 XVM. Depends on: `STAGE0_XVM.md` (converged, incl. §3 settlement-binding rule),
`reviews/016-xvm-design-convergence.md` (ADR-016/Q0–Q4 + CC residual P1), `probatio-svm` (SVM leg),
`intentio-reexec` / `probatio-evm` (EVM leg — wired in a *later* task; step 3 stays stubbed here).

## Goal

Stand up the `probatio-xvm` crate and land the **verdict state machine green against the 5-case matrix**,
using synthetic reconstructed-leg inputs. This is STAGE0_XVM §7 steps **1, 2, 4** (skeleton, SVM leg,
XVM core). Step 3 (real EVM re-execution) and step 5 (`POST` handler) are **out of scope** — behind the
same interface, filled by follow-up tasks. Get the moat logic (reconciliation + settlement binding)
correct and tested before any real reconstruction is wired.

## Scope (in)

1. **Crate skeleton** — `probatio-xvm` with the native types from ADR-016/Q0: `XvmVerdict`
   (`Matched` / `HalfOpen` / `Mismatch` / `Unverifiable`), `XvmReceipt`, `Claim`
   (`payer, asset, amount, good, settlement_id, mandate.atomic`), `ReconstructedLeg`, `ObservedGood`
   (first variant `SplFungible { spl_mint, amount, recipient }`, per Q2). **No change to `src/verifier.rs`
   or `src/policy.rs`** (frozen contract — ADR-016/Q0).
2. **XVM core reconciliation** — `reconcile(evm_leg, svm_leg, claim) -> XvmReceipt` implementing the §3
   precedence **exactly**: `UNVERIFIABLE > HALF_OPEN > MISMATCH > MATCHED`.
3. **Settlement-binding rule (moat-critical — CC review 016 P1)** — `MATCHED` requires the `settlement_id`
   **recovered from each leg's `ReconstructedLeg`**, cross-checked against `claim.settlement_id`; the claim
   is never the source of truth. **A leg with no recoverable binding id caps the verdict at `MISMATCH`.**
   The `ReconstructedLeg` type therefore carries `recovered_settlement_id: Option<SettlementId>`.
4. **SVM leg (real)** — reuse `probatio-svm` to re-execute a goods delivery in LiteSVM → `ReconstructedLeg`
   incl. `svm_reexec_digest` and `recovered_settlement_id`. Fine for step 3's EVM leg to be a **typed
   synthetic** `ReconstructedLeg` in tests for now.
5. **Canonical digest (Q3)** — implement the witness-state hash for the SVM leg per §9/Q3, including the
   memo/escrow field carrying `settlement_id`. EVM digest may be stubbed behind the trait until step 3.

## Acceptance

- `cargo build` clean, no new warnings; `cargo test` green (existing 6 + new).
- **5-case matrix** (`STAGE0_XVM` §6) each asserts the correct `XvmVerdict`.
- **Binding tests (mandatory, the moat):**
  - two legs numerically consistent but with **different** recovered `settlement_id` → **not** `MATCHED`
    (`MISMATCH`);
  - a leg with `recovered_settlement_id = None` → capped at `MISMATCH`, never `MATCHED`, even when all
    other fields match;
  - `claim.settlement_id` disagreeing with the two (agreeing) recovered ids → `MISMATCH`.
- At least one non-`MATCHED` case driven by a **real `probatio-svm` re-execution divergence**, not a stubbed
  digest (anti-stub, STAGE1.5 §9.3).
- No dependency on paid RPC, zkReceipt, Custos, Aperture, or `src/verifier.rs` changes.

## Out of scope

- **Step 3** real EVM pay-leg via `intentio-reexec` on local Reth devnet — next task (EVM leg stays a typed
  synthetic here).
- **Step 5** `POST` handler + attestor signing — next task.
- Architecture (B) / on-chain settlement, and any registry-based mandate (Q4 enterprise wave).

## Files

- **New:** `probatio-xvm/` crate (`Cargo.toml`, `src/lib.rs`, `src/verdict.rs`, `src/reconcile.rs`,
  `src/claim.rs`, `src/leg.rs`, tests). Add to workspace `Cargo.toml`.
- **Not touched:** `src/verifier.rs`, `src/policy.rs` (frozen contract).

## How to run (Codex, workspace-write)

```bash
CODEX=/Applications/Codex.app/Contents/Resources/codex
"$CODEX" exec -C /Users/hiroyusai/src/probatio -s workspace-write -o /tmp/codex-017.md \
  "Implement docs/tasks/017-xvm-slice-skeleton.md on branch task/017-xvm-slice-skeleton: probatio-xvm crate + verdict machine + settlement binding, 5-case matrix + binding tests green. Do NOT touch src/verifier.rs or src/policy.rs. Leave step-3 EVM leg synthetic."
```

Reviewer (CC) checks: precedence correctness, the binding rule is recovered-not-asserted, anti-stub SVM
case, frozen-contract untouched, and that `MATCHED` is unreachable without dual-recovered binding.
