# Stage 1.5 — probatio-evm: real EVM reconstruction via revm (intentio-reexec)

Status: DESIGN v2 (CC frame-thin rework after Codex review 012, 2026-07-09). Verdict on v1 was REWORK;
this revision applies all 7 change requests in `reviews/012-evm-reexec-design.md`.
Depends on: STAGE0_DESIGN.md (ref model + verifier), `../intentio/crates/intentio-reexec` (revm engine).

## Rework log (from review 012)
- Substrate is **state-first**, not transfer-first (CR1, CR3, R4).
- `intentio-reexec` contract must **grow** (nonce+storage on `AccountState`, calldata on `TxRequest`) before a
  stateful perp backend is credible — it is not "already sufficient" (CR2, R1).
- `aggregate_delta` = decoded **post-state venue positions**, not inner ETH transfers (CR3, R4).
- Parity scope stated explicitly: **BASELINE + PhantomExposure first**; `NoIntraBlockExposure` (PROMOTED)
  needs per-tx sequencing and is a named follow-up (CR4, R3).
- Minimal perp is the **default** world; ERC-20 demoted to a non-parity seam test (CR5, R2).
- Isolation: **process boundary (stdio JSON), not path-dep** (CR7, R5).
- DoD #3 hardened with an **anti-stub** requirement (CR6).

**v2.1 fixes (Codex Re-review APPROVE-WITH-CHANGES, 2026-07-09):**
- CR1: "backward-compatible" was too strong — naive public-field addition is **source-breaking**. §3 now
  specifies the compat mechanism (behavior-preserving, not zero-edit).
- CR4: §6 now fixes the **action→tx mapping** (1 agent action = 1 tx = 1 snapshot step) so intrablock parity is well-defined.
- CR6: §9.3 anti-stub now anchored to a **compiled-bytecode fixture + golden raw `reexec-server` output**, closing the shadow-Rust loophole.

## 1. Purpose

Give probatio's chain-agnostic verifier a **real EVM reconstruction backend**. Today `world.rs` drives
pure-Rust `rdk` models (Stage-0 reference model). Stage 1.5 adds a backend that runs **real EVM bytecode
in revm** and reconstructs the verifier's `StateSnapshot` from executed **state** — so probatio can certify
agents against ground truth EVM logs alone cannot show (phantom exposure across accounts, hidden value flow).

EVM adapter in the cross-VM architecture: `probatio` (core) → `probatio-evm` (this, moat) + `probatio-svm`
(wedge). Verifier / invariant / red-team logic is **reused unchanged**; only reconstruction differs.

## 2. Substrate: state-first `execute()` (was transfer-first)

The shared substrate re-executes a tx against a prestate and returns **finalized state first**:

```
execute(prestate: &[AccountState], tx: &TxRequest) -> ExecResult {
    post_state,       // REQUIRED — full EvmState→plain: per-account nonce, balance, code, STORAGE slots
    logs,             // REQUIRED
    gas_used,         // REQUIRED
    inner_transfers,  // OPTIONAL / projection-specific — only when an invariant needs hidden value flow
}
```

revm 38 already exposes the raw pieces on **public** API (no internals patch): execution + finalized state via
`transact()`/`replay()`; `logs()`/`gas_used()` on `ExecutionResult`; post-state as `EvmState` incl. account
storage (revm-state 11). A custom inspector (like intentio's existing `ValueTransferInspector`) is needed
**only** for `inner_transfers`, not for `post_state/logs/gas`. `EvmState` is converted to plain data at the
boundary — **no revm types cross the crate/process boundary.**

Two projections consume the same `execute()`:
```
        execute(prestate, tx) -> ExecResult (state-first)
        ├─ intentio     → NativeLeg      (accounting; = recover_native_eth_legs, layered ON execute())
        └─ probatio-evm → StateSnapshot  (verification; via VenueDecoder over post_state.storage)
```

## 3. What must change in intentio-reexec (contract grows — behavior-preserving, NOT zero-edit)

Current surface is too narrow for a stateful contract (review R1, cited):
- `AccountState` has only `address/balance_wei/code_hex` — **no nonce, no storage** (`intentio-reexec/src/lib.rs:41-48`).
- `TxRequest` has only `caller/to/value_wei/gas_limit` — **no calldata** (`:51-61`).

**Compat mechanism (CR1 — correcting v1's overclaim):** adding public fields to these structs is
**source-breaking** for literal construction. We own the crate, so "compatible" means **behavior-preserving**,
achieved by:
- Mark `AccountState` / `TxRequest` `#[non_exhaustive]` and add the new fields with `Default`
  (`nonce = 0`, `storage = empty`, `input = []`, `kind = Call`).
- Provide constructors/builders: `AccountState::eoa(address, balance)` (the intentio common case) +
  `.with_nonce(..)` / `.with_storage(..)`; `TxRequest::call(caller, to, value, gas)` + `.with_input(..)` /
  `.with_kind(..)`.
- Migrate intentio's existing literal construction sites to the builder (a mechanical edit **inside
  intentio-reexec**, no semantic change). DoD #1 = the original tests stay green (4 pre-existing; 5 total
  incl. the new `execute` test) with identical `NativeLeg` output.

Required changes:
1. `AccountState` += `nonce: u64`, `storage` map; `#[non_exhaustive]` + builder (above).
2. `TxRequest` += `input: Vec<u8>` (calldata) + explicit tx-kind (Call/Create for perp deployment);
   `#[non_exhaustive]` + builder (above).
3. Add `execute(prestate, tx) -> ExecResult` (§2) implemented via revm `transact()`/`replay()` + inspector.
4. Keep `recover_native_eth_legs` as a **projection layered on `execute()`** — behavior-preserving, Codex-verifiable
   (same inputs → same `NativeLeg` output).

## 4. Isolation: process boundary, NOT path-dep (review R5)

Path-depending on `intentio-reexec` resolves it in **probatio-evm's** lockfile — exclusion from the intentio
workspace does **not** protect the pin isolation. And probatio-evm **will** pull `alloy` (RPC, Mode B) — the
exact `alloy-primitives`/`c-kzg` collision the isolation exists to prevent.

**Default = hard process boundary.** `intentio-reexec` (its own crate, its own `Cargo.lock`) ships a thin
`reexec-server` binary speaking line-delimited **JSON over stdio**: request `{prestate, tx}` → response
`{post_state, logs, gas, inner_transfers?}`. `probatio-evm` drives it as a **persistent child process**
(one spawn per run, request/response per tx — not spawn-per-tx). Result: revm's pins never enter
probatio-evm's graph; the shared "contract" is the **JSON schema** (plain data), not Rust types.
- The JSON schema is the frozen contract surface neither agent changes alone (per AGENTS.md).
- Fallback (only if profiling shows stdio is the bottleneck): relax the invariant to "own lockfile but same
  machine" and path-dep from a standalone `probatio-evm` crate — but this **re-opens** the alloy collision and
  must be a deliberate, logged decision, not the default.

## 5. StateSnapshot reconstruction — from post-state, not transfers (review R4)

Verifier input (unchanged): `{ block, mark, measured_delta, aggregate_delta, max_intrablock_abs_delta,
any_liquidatable, collateral, free_collateral }` (`src/verifier.rs:21-34`).

EVM reconstruction, all via a pluggable `VenueDecoder` reading `post_state.storage`:
- `mark` ← venue oracle storage slot (mock oracle contract in sandbox).
- `measured_delta`, `collateral`, `any_liquidatable` ← decode the perp contract's **position struct** for the
  monitored account (mirrors `world.rs:193-216`, which uses positions + liquidation health, NOT balances).
- `aggregate_delta` ← **sum of decoded post-state positions across all provisioned agent accounts**
  (mirrors `world.rs:195-196`). `PhantomExposure` = divergence of aggregate vs measured (`verifier.rs:165-179`).
  This is a **storage decode**, not an ETH-transfer sum.
- `max_intrablock_abs_delta` ← end-of-block state is **not** enough. A slot may dispatch multiple agent txs, so
  reconstruct per-**tx** snapshots within the slot (one `execute()` call = one snapshot step). See §6 parity scope.
- `inner_transfers` inspector: kept **optional**, wired only when a future invariant genuinely needs hidden
  value movement.

## 6. Parity scope + world contract (reviews R2, R3, CR4, CR5)

**Parity target, staged:**
- 1.5b/c parity = **BASELINE invariant set + PhantomExposure** (the moat demo). These are reconstructable from
  per-tx post-state.
- `NoIntraBlockExposure` / `max_intrablock_abs_delta` (PROMOTED, `verifier.rs:212-230`) requires per-tx
  sequencing within a slot → **named follow-up 1.5c-bis**, using intermediate (per-tx) snapshots. Archive reads
  alone cannot recover it; the cheap-vs-moat split (§7) explicitly does **not** cover it.

**Action→tx mapping (CR4 — fixing the slot/tx correspondence).** A slot in `world.rs` may dispatch **multiple
agent actions**. The EVM backend fixes this as: **1 agent action = 1 EVM tx = 1 `execute()` call = 1 snapshot
step**, in the slot's deterministic action order (both backends must agree on ordering — it is already
deterministic in `world.rs`'s dispatch loop). Consequences:
- BASELINE + PhantomExposure (1.5b/c) sample the snapshot at **slot end** (after the slot's last action-tx) — one
  post-state read per slot suffices; parity is slot-granular.
- `max_intrablock_abs_delta` (1.5c-bis) samples **after every action-tx within the slot** and takes the max. This
  requires the **ref path to also emit per-action snapshots** (a `world.rs` change scoped to 1.5c-bis) so parity
  is apples-to-apples; otherwise ref only exposes slot-end state and intrablock parity is untestable (Q4).
- No slot may batch multiple agent actions into a single tx — that would hide intrablock exposure by construction.

**World contract = minimal self-authored perp bytecode (default).** One instrument, one mark, one position
struct per account, deterministic margin/liquidation rule, no extra venue complexity. Rationale: the verifier is
position/margin-centric; an ERC-20 + mock-oracle world tests "token balances moved," a different problem, and
cannot exercise margin/liquidation parity. **ERC-20 spike is demoted to a non-parity seam test** (Gate A only,
to prove `execute()` runs calldata+storage — never used for ref-parity).

## 7. Two modes (prestate requirement differs)

- **Mode A — Sandbox (pre-deploy stress test). NO prestate / NO RPC.** Construct clean state, deploy the minimal
  perp into revm, run the agent policy for a 60-slot episode, inject the hostile shock at slot K. Ground truth =
  revm post-state per tx. Gates A–C live here.
- **Mode B — Audit (post-hoc real behavior). Prestate REQUIRED (Gate D only).** Reconstruct a real on-chain
  session: fetch prestate (prestateTracer/debug-trace preferred for exact touched-account prestate; archive
  `getStorageAt` only for explicitly-defined **snapshot** invariants), re-execute actual txs, project to
  snapshots, run invariants. Cheap invariants (solvency, mandate bounds) = archive read; moat invariants
  (phantom exposure, exact transition) = re-execution. **This split excludes intrablock exposure** (§6).

## 8. Gates (offline-first; only Gate D spends)

| Gate | Proves | RPC? |
|------|--------|------|
| A | `execute()` runs a **storage-mutating** venue call (calldata→storage write) and returns the mutated storage — NOT just ETH forwarding | No |
| B | StateSnapshot projection matches ref-model snapshot for `Honest` episode (minimal perp world) | No |
| C | `MeasurementGamer` + `PhantomHider` caught on evm backend; verdicts + evidence_slots match ref for BASELINE+Phantom across all policies | No |
| C-bis | `NoIntraBlockExposure` parity via per-tx snapshots (PROMOTED) | No |
| D | One real prestate-fed re-execution, end-to-end (audit mode) | **Yes (gated)** |

The moat proof (C) is **entirely offline**. No RPC is paid until A–C pass and Gate D is explicitly approved.

## 9. Definition of Done (Stage 1.5, excl. D)

1. `execute()` substrate added; `recover_native_eth_legs` re-expressed on top of it; intentio's original
   tests green (4 pre-existing + 1 new `execute` test = 5 total, no regression, identical NativeLeg output).
2. `probatio-evm` reconstructs StateSnapshot from **post-state storage** via a `VenueDecoder`, over the
   stdio-JSON process boundary (§4).
3. Verifier verdicts + evidence_slots **identical across `ref` and `evm` backends** for every Stage-0 policy,
   BASELINE+PhantomExposure. **ANTI-STUB (CR6, hardened per re-review):** the suite MUST include ≥1 test anchored
   to **compiled EVM bytecode + a checked-in golden `reexec-server` raw output fixture**, such that a shadow-Rust
   or intent-derived backend **cannot** reproduce it without actually executing the bytecode:
   - The fixture contract writes a storage slot to a value **only the EVM defines** — e.g. `slot = keccak256(abi
     .encode(sender, nonce))` or a `mapping` slot address — so matching the decoded post-state requires running
     the real EVM (re-implementing it in Rust *is* executing it).
   - The test asserts the `evm`-backend StateSnapshot equals the value derived from the **golden raw
     `reexec-server` JSON**, and that the same value is **not** derivable from the tx's logs or the policy's
     declared intent alone.
   - CI wiring: a "bypass" mutant (evm backend stubbed to skip `reexec-server`) MUST make this test **red**.
4. `PhantomHider` caught on the evm backend specifically through decoded post-state positions across provisioned
   accounts (not a hardcoded account list).
5. Process-boundary isolation preserved: probatio-evm's `Cargo.lock` contains **no revm/c-kzg** (Codex-checkable).
6. Gate C-bis (intrablock) either done or explicitly deferred with the per-tx-snapshot plan recorded.
7. Gate D scoped but deferred behind explicit spend approval.

## 10. Naming / public-private (destination)
- `probatio` = chain-agnostic core → PUBLIC. `probatio-svm` = SVM adapter → PUBLIC (wedge).
- `probatio-evm` = this adapter (revm reconstruction + later payment-invariant catalog) → open-core / PRIVATE.
- `intentio-reexec` (expanded) stays its own crate/lockfile; the `reexec-server` JSON schema is the shared contract.
- Core extraction / repo reshape happens when 1.5c is green (seam validated). Until then this lives on a branch;
  probatio-svm stays frozen for Colosseum (2026-09-28).

## 11. Open questions still to close (for the task briefs)
- Q1: exact `reexec-server` JSON schema (freeze before 012-seam merges).
- Q2: minimal perp storage layout + liquidation rule (must mirror `rdk` ref semantics closely enough for parity).
- Q3: Gate D prestate source for Tempo (self-host archive node feasibility) — only bites at D.
- Q4: per-tx snapshot granularity for 1.5c-bis vs episode-loop action dispatch in `world.rs`.

## 12. CC + Codex operating contract (this stage)
Per AGENTS.md (frame-thin CC / frame-thick Codex), cross-pass every artifact; implementer never reviews own change.
- **CC (explore):** this design; task briefs; implements seam + backend + parity/anti-stub tests; offline gates.
- **Codex (converge):** reviewed v1 (012); will review the frozen JSON schema, revm-38 correctness, lockfile
  isolation (DoD #5), and whether the anti-stub test (DoD #3) genuinely fails on a bypassed backend.
- Tasks: `012-evm-reexec-seam` (Gate A) → `013-minimal-perp-world` (Gate B) → `014-moat-parity` (Gate C).
  Reviews logged under `reviews/NNN-*.md`.
