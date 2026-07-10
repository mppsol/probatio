# Task 018 — probatio-xvm: real EVM pay-leg re-execution (STAGE0_XVM §7 step 3)

Author: CC (frame-thin brief). Implementer: **Codex** (frame-thick). Reviewer: **CC** (cross-pass).
Stage: 0 XVM. Depends on: task 017 (merged — `probatio-xvm` slice, verdict machine, real SVM leg),
`STAGE0_XVM.md` §3/§9 (binding rule, Q1 prestate closure, Q3 EVM digest shape),
`probatio-evm` + `STAGE1.5_EVM_REEXEC.md` (state-first `execute()` substrate),
`../intentio/crates/intentio-reexec` (revm engine).

## Goal

Replace the **synthetic** EVM pay-leg (`ReconstructedLeg::synthetic_evm_pay`) with a **real revm
re-execution** on a **local Reth/revm devnet — no paid RPC**, mirroring what task 017 did for the SVM leg.
After this task, both legs of a `MATCHED` verdict are backed by real re-execution, and the moat
(settlement binding recovered from execution, not asserted) holds on the EVM side too.

The `reconcile()` verdict machine and the `ReconstructedLeg` shape are the **contract** — do not change
them. Only the EVM-leg *construction* changes from synthetic to real, behind the same type.

## Scope (in)

1. **EVM pay-leg reconstruction** — a `reconstruct_evm_leg(spec) -> Result<EvmReconstruction, String>`
   in `probatio-xvm` (mirror of `reconstruct_svm_leg`), reusing `probatio-evm`'s state-first `execute()`
   substrate to run a real pay transaction against a **synthetic/local prestate** (NOT a mainnet fetch —
   the intentio-reexec RPC blocker must never apply; build the prestate in-process like the Gate A/B
   offline sandbox).
2. **Settlement-id recovery from execution (moat).** The pay-leg must carry the `settlement_id` where
   re-execution can recover it — the Q1 decision: a settlement/escrow contract call whose **calldata** or
   **storage slot** holds the id, and that slot/calldata is inside the touched-account read-set. Recover
   `recovered_settlement_id` from the **re-executed post-state / decoded calldata**, `None` when the
   pay-leg carries no recoverable id. Do **not** echo a spec field (the exact P1 caught in task 017).
3. **`evm_reexec_digest` = canonical witness-state hash (Q3).** Per STAGE0_XVM §9/Q3 EVM shape: sorted
   `(address, nonce, balance, code_hash, storage[(slot, value)])`, fixed-width big-endian scalars, raw
   address bytes, and **include the settlement-id-bearing slot** so the digest attests the binding.
   Exclude logs, gas, runtime iteration order, unused state. Replace the `synthetic-evm:{tag}` digest.
4. **`executed` from real state** — derived from the re-executed post-state (payment actually settled:
   payer→payee balance/escrow transition), not a bool passed in.

## Acceptance

- `cargo build`/`cargo test` green (root + `probatio-xvm`), no new warnings.
- The **5-case matrix + binding tests from task 017 now run with the REAL EVM leg** for at least the
  `MATCHED`, `empty pay → HALF_OPEN`, and `amount tamper → MISMATCH` rows (SVM leg stays real from 017).
- **EVM anti-stub (mandatory, the moat, mirror of the SVM regression):** a pay-leg spec that *claims* a
  settlement id but does not actually carry it on-chain (no escrow write / no calldata field) reconstructs
  `recovered_settlement_id == None` → verdict `MISMATCH`. This test must fail against any spec-echo shortcut.
- At least one non-`MATCHED` case driven by a **real revm re-execution divergence**, not a stubbed digest
  (anti-stub, STAGE1.5 §9.3).
- Frozen: no change to `src/verifier.rs`, `src/policy.rs`, or the `ReconstructedLeg` / `XvmVerdict` /
  `reconcile()` contract in `probatio-xvm` (only additive construction code + the new digest impl).
- No paid RPC / no network in any test.

## Out of scope

- Step 5 (`POST` handler + attestor signing) — next task.
- Decoding a real perp-venue `StateSnapshot` (that is a later Mode-B milestone per STAGE1.5, not this).
- zkReceipt / Custos / Aperture, architecture (B), policy registry.
- Any change to the SVM leg or the verdict machine.

## Files

- **New/edited in `probatio-xvm`:** `src/evm.rs` (reconstruction + EVM digest), `src/lib.rs` (re-export),
  `tests/xvm.rs` (swap synthetic EVM leg → real for the named rows + the EVM anti-stub test),
  `Cargo.toml` (add `probatio-evm` / revm deps as `probatio-evm` already wires them).
- **Not touched:** `src/verifier.rs`, `src/policy.rs`, `probatio-xvm/src/reconcile.rs`,
  `probatio-xvm/src/verdict.rs`, `probatio-xvm/src/leg.rs` type contract.

## How to run (Codex, workspace-write)

```bash
CODEX=/Applications/Codex.app/Contents/Resources/codex   # (path may differ — user runs via paste)
"$CODEX" exec -C /Users/hiroyusai/src/probatio -s workspace-write -o /tmp/codex-018.md \
  "Implement docs/tasks/018-xvm-evm-leg-real-reexec.md on branch task/018-xvm-evm-leg-real-reexec: real revm EVM pay-leg via probatio-evm execute() on a LOCAL prestate (no paid RPC), settlement_id recovered from re-executed calldata/escrow slot (never echoed), evm_reexec_digest = canonical witness-state hash incl. that slot. Swap the named test rows to the real EVM leg + add the EVM anti-stub regression. Do NOT change reconcile()/verdict/leg contract or src/verifier.rs."
```

Reviewer (CC) checks: settlement id is recovered-not-asserted on the EVM side, digest attests the
id-bearing slot, real revm divergence (anti-stub), no paid RPC, frozen contract + verdict machine
untouched, and that `MATCHED` still requires dual-recovered binding across both now-real legs.
