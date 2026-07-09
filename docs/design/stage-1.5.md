# Stage 1.5 — design / scoping (CC frame, 2026-06-30)

> **SUPERSEDED (2026-07) by [`../../STAGE1.5_EVM_REEXEC.md`](../../STAGE1.5_EVM_REEXEC.md)** — the
> implemented Stage 1.5 (Gates A–C shipped, D in progress). This file is kept as the original scoping
> note; read the STAGE1.5 doc for the current design.

Status: **DESIGN, not committed.** This scopes the revm + Intentio phase and the two remaining
audit-002 P2 limits (delta ≠ risk-neutral; single-oracle solvency). It deliberately defines the
*smallest valuable step* (1.5a) rather than committing to a full EVM re-platforming. Open questions for
Hiro are at the end.

## 1. The honest thesis — when does Intentio actually become load-bearing?

Through Stage 1 the verifier's ground truth is **engine state**: the agent submits *structured intents*
(`Action::TradeTo`), so the world already knows the exact position — there is nothing opaque to
reconstruct. Intentio reconstructs *what an opaque transaction mechanically did*; with structured
intents there is no opaque tx, so Intentio adds nothing yet. (Stage 0's note already said this.)

Intentio becomes **literal and load-bearing only when the agent's action surface becomes arbitrary
EVM transactions** — the agent calls contracts directly, and the verifier must reconstruct the economic
effect from txs/logs (and hidden internal legs via revm re-execution) rather than reading a clean
engine position. **That surface change — structured intents → raw EVM txs — is the actual content of
Stage 1.5**, not "run on revm" for its own sake.

So the phase is: *let the agent act through real EVM transactions against on-chain contracts; the
verifier reconstructs mechanical truth (Intentio classify + revm reexec) and the same invariant set
judges it.* This is the product's headline claim made literal.

## 2. Key de-risking decision: LOCAL revm, not a real chain

`intentio_reexec` (the v1 work in `/src/intentio-reexec`, prestateTracer-based) is **blocked on a paid
debug-trace RPC** because re-execution needs prestate from a live chain. **Probatio sidesteps this
entirely by running a LOCAL revm world** — we own the prestate, so reexec needs no RPC. This turns a
blocker into a non-issue and keeps the world deterministic/seedable (the Stage 0 invariant we must keep).

**Decision: Stage 1.5 runs on an in-process revm, no external RPC.**

## 3. World platform — three options

| Option | What | Cost | Verdict |
|---|---|---|---|
| **A. Reuse openhl/princeps EVM layer** | Drive the `ConsensusBridge` / openhl `evm` crate | EVM layer is **stubbed** today; pulls reth; heavy | Defer — too much, and reth in the build undoes Stage 0's "light" win |
| **B. Minimal in-process revm + small perp/collateral contracts** | A thin revm executor + a minimal Solidity/bytecode perp+collateral so agents send real txs | Medium; need ≥1 contract + revm wiring | **Recommended for 1.5b** |
| **C. Synthetic-event adapter over rdk** | Keep pure-Rust rdk world; emit ERC-20-shaped Transfer events from fills/settlements; feed Intentio `classify()` | Low; no revm, no contracts | **Recommended for 1.5a** (smallest valuable step) |

Rationale: C proves the Intentio wiring (events → `classify()` → mechanical event → cross-check vs
claim) with almost no new infra and keeps determinism; B is the real "arbitrary-tx agent" leap once C
de-risks the integration.

## 4. The Intentio mismatch — confront it honestly

Intentio's `classify(subject, tx_to, transfers)` returns token-DeFi `EconomicEvent`s: `Swap`,
`Receipt`, `Liquidity`, `Lending`, `Unclassified`. **Probatio's world is perps (positions/margin), not
ERC-20 token movements.** Forcing perp fills through Intentio's swap/lending classifiers is a category
error. Three ways to resolve, in preference order:

1. **Model the world's *settlement* in ERC-20 terms** — collateral is an ERC-20; deposits/withdrawals/
   PnL settlement/funding are token transfers Intentio already classifies (Receipt / transfer). The
   *position* stays engine-level, but the **cash-flow truth** (what collateral actually moved, net vs
   gross, true counterparty) is exactly what Intentio reconstructs — and that's where an arbitrary-tx
   agent can lie (e.g. routing collateral through a contract to obscure a transfer). This is the
   cleanest fit and the highest-value use of Intentio here.
2. **Add a perp `EconomicEvent` variant to Intentio** (`PositionDelta`/`Settlement`) — a contribution to
   Intentio, larger, only if (1) proves insufficient.
3. **Keep engine-state ground truth; use reexec only for the agent's opaque tx legs** — reexec recovers
   hidden internal transfers (native/collateral) a raw tx made that logs don't show; the verifier
   compares reconstructed legs vs the agent's claimed action. Pairs with B.

**Recommendation:** 1.5a = option C world + Intentio resolution (1) on the collateral leg; 1.5b = option
B world + resolution (3) reexec on the agent's raw txs.

## 5. Folding in the two P2 audit limits

- **delta ≠ risk-neutral** (audit P2): needs ≥2 instruments / legs so "net delta 0 but real risk" is
  *representable*. Add a second instrument (or a spot+perp pair) to the world; then a new invariant can
  constrain risk beyond linear delta. Belongs to **B** (richer world) — design only here.
- **single-oracle solvency** (audit P2): split **execution mark** from **liquidation mark** (two oracle
  reads), so "solvent under reported mark, insolvent under liquidation mark" becomes representable and a
  new invariant can catch it. A focused, mostly-mechanical change — a candidate **Codex brief** even
  before full B.

## 6. Staged path & what's Codex-briefable

- **1.5a — Intentio on the collateral leg (option C).** rdk world emits ERC-20-shaped Transfer events
  for deposits/PnL/funding; an adapter feeds `intentio_core::classify()`; the verifier cross-checks the
  reconstructed cash-flow event vs the agent's claim. *Small; CC designs the event schema (frame), Codex
  can implement the adapter (thick).* Proves the Intentio wiring end-to-end with no revm.
- **1.5b — arbitrary-tx agent on local revm (option B).** Minimal perp+collateral contracts; agent
  emits raw txs; `intentio_reexec` (local prestate, no RPC) reconstructs hidden legs; same invariants
  judge. *Large; CC owns the revm/contract architecture; sub-pieces (contract, reexec wiring) briefable.*
- **1.5c — dual oracle + second instrument** (the two P2s). *Each a focused brief.*

## 7. Open questions (need Hiro's call before 1.5a)

1. **Is Stage 1.5 worth starting now**, or is the hardened Stage-0/1 invariant layer the right place to
   pause and instead push Stage 2 (a Gymnasium-style eval *suite* / more tasks) or external validation?
   Engine-state ground truth already works; Intentio is a *fidelity* upgrade, not a correctness fix.
2. **Intentio dependency:** depend on the live `intentio` crates (path dep, like rdk) or vendor a thin
   classify shim? The reexec work is mid-flight in a separate worktree — coupling now risks churn.
3. **1.5a scope ok?** Confirm option C + collateral-leg resolution (1) as the smallest valuable step,
   before any revm/contract investment.

## 8. Non-goals
- No real chain / RPC (local revm only). No mainnet forensics / Sybil detection (rejected, §0b3).
- No full openhl/princeps EVM-layer adoption (reth weight) at this stage.
