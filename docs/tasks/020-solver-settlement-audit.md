# Task 020 — solver-settlement audit (probe ①: honesty-by-re-execution)

Brief author: CC (frame-thin). Reviewer: Codex. Stage 1.5 Mode B (audit).
Depends on: **Task 015 Gate-D infra**, all confirmed in the seam map (2026-07-15):
- `execute(prestate, tx, block_env, return_slots, capture_inner) -> Result<ExecResult,String>`
  (`../intentio/crates/intentio-reexec/src/lib.rs:481-507`); nonce-check disabled, basefee/balance ON.
- `ExecResult { post_state, logs, gas_used, inner_transfers }` (`:211-219`); `post_state` storage is
  **bounded to written ∪ requested slots** (`:385-408`) — untouched slots come back only if requested.
- **`ReturnSlots { address, slots }`** (`:166-172`) — the caller-declared read-set: the mechanism to pull
  an account's balance/position slots out of post-state even when the tx didn't write them.
- `ValueTransferInspector` (`:234-250`) records **native-ETH** legs on every call frame → `inner_transfers`
  when `capture_inner=true` (`:489-500`).
- capture script `probatio-evm/tools/capture_fixture.py` (prestateTracer + callTracer + header → fixture);
  the `reexec-server` stdio-JSON boundary; client bin via `REEXEC_SERVER_BIN` (auto-builds).

**Status the map corrected:** the engine side is done, but the Gate-D **fixture never landed** (branch
`task/015-gate-d-capture` has nothing merged) and **no `gate_d*` test exists** — only the offline transform
test (`tools/test_capture_transform.py`). So probe ① shares 015's *unspent* last mile: one paid capture +
the offline tests. **This task reuses the pipeline and changes only the tx it re-executes and the verdict.**

## Framing — this is a PROBE, not a product

Success ≠ a merged feature. Success = a **cheap, evidence-backed continue/kill decision** on the
"solver-honesty-by-re-execution" lane. The deliverable is two falsification experiments + a demand check,
run by retargeting the near-complete Gate D rather than building anything new.

**Why the lane (deep-research 2026-07-15):** the solver/intent arena (UniswapX, CoW) has a *documented*
principal-agent gap between a user's signed intent and the solver's discretionary action; the leading
academic answer (Operator, arXiv 2507.00631) enforces honesty via **bond/slashing "rather than
computational re-execution"** — leaving re-execution-as-honesty-proof a *named, unoccupied* adjacent lane
that maps onto probatio's existing moat. **But** every opening found was technical, not commercial: no
validated paying user. So we spend the minimum to learn whether the moat is real *here* and whether anyone
pays — before committing.

## Goal

Retarget Gate-D Mode-B re-execution from a generic router swap to a **real intent settlement** (CoW
Protocol or UniswapX). From the re-executed post-state + recovered internal value flows, compute a
**solver-honesty verdict**: `user_received`, `solver_captured`, `surplus`, checked against the user's
signed intent constraints — recovering attribution that on-chain **logs alone cannot show**. Use it to run
the kills below.

## The two kills + demand check (the actual deliverable)

- **K1 — enforcement-empty (theory kill).** On the chosen real settlement, does re-execution recover a
  value attribution **not already guaranteed** by (a) the settlement contract's on-chain enforcement and
  (b) emitted `Trade`/settlement events? CoW's settlement contract already pins surplus-to-user on-chain —
  if re-execution reveals nothing beyond what events + enforcement already prove, **the moat is empty for
  on-chain-enforced protocols.** Record it and pivot to a loose-enforcement venue (UniswapX filler
  discretion, RFQ, private solvers) — or kill the lane. *This is the make-or-break question.*
- **K2 — best-ex boundary (scope-honesty kill).** Demonstrate concretely on the real tx that re-execution
  proves **execution-correctness** (settlement reproduced the claimed post-state and satisfied the signed
  limit / min-out) but **cannot** prove **best-execution** (counterfactual: alternative routes and
  off-chain RFQ liquidity are absent from the prestate). This permanently bounds what the primitive can
  claim; if the honesty the market actually wants is best-ex, re-execution is the wrong tool.
- **K3 — demand (non-code).** Name ≥1 party whose P&L improves from this verdict: a solver network proving
  best-execution to its LPs; a protocol wanting slashing-free correctness; a DAO/treasury auditing its own
  solver. **If none is nameable within the probe window → demand-kill**, regardless of K1/K2.

## Ground truth (which settlements — a contrast pair)

Mirror Stage-0's honest/cheater table with **two real mainnet txs**:
1. a **"skim-suspect"** settlement where value routing is not fully visible in `Transfer` logs (internal
   surplus routing / buffer trades / router unwrap) — attribution recoverable only by re-execution;
2. a **"clean"** settlement where surplus provably goes to the user — the verdict must distinguish the two.

Both **non-blob (type 0/1/2), empty access list** (the `block_env` freeze from 015).

## Design — reuse Gate D end-to-end; new code is decoder+verdict only

1. **Capture (paid, once — reuse `capture_fixture.py`).** Extend the emitted fixture to *also* record the
   settlement's **intent constraints** (signed order: sellToken/buyToken/limit/min-out) and the
   `Trade`/settlement **events**, with the solver/settlement contract as the `subject`/`router` analog.
   `callTracer` already yields internal value transfers → the surplus-attribution ground truth.
2. **Settlement decoder + verdict (the ONLY new code).** A `VenueDecoder`-analog computing
   `user_received` / `solver_captured` / `surplus` vs the signed constraints, reusing `Verdict`/`Finding`
   shapes. **Attribution is primarily a token-`balanceOf` post-state decode, NOT `inner_transfers`:**
   - CoW/UniswapX surplus is almost always **ERC-20**, and `ValueTransferInspector` only records **native
     ETH**. So the decoder must **request** the user's and solver's `balanceOf` slots for each relevant
     token via `return_slots` — `slot = keccak256(abi.encode(holder, balances_mapping_index))` — and diff
     pre vs post. This is the same "decode positions from `post_state.storage`" pattern probatio-evm already
     uses for perp positions; here the "position" is a token balance.
   - `inner_transfers` (`capture_inner=true`) covers only the **native-ETH edge** (router unwrap / ETH buy
     leg) — a secondary signal, not the main attribution.
   **Contract note (AGENTS.md):** new `FindingKind` variants touch the frozen `src/verifier.rs` contract.
   Keep the settlement verdict **inside `probatio-evm`** (adapter-local kinds) if at all possible; promote
   anything into the shared enum only with Codex sign-off in review.
3. **Offline test (no RPC).** Load fixture → `reexec-server` → assert recovered attribution.
   **Anti-stub:** mutate a swap-relevant prestate storage slot (a pool reserve/price the settlement reads)
   → attribution **diverges** or `execute` reverts (same discipline as 015 §3).

## Sequencing (de-risk the real-tx pipeline first)

015's native-leg swap is a **strict subset** of this task's infra and a far simpler prestate (one router,
few accounts) than a CoW batch (many AMMs). Recommended order, both under the same one-time RPC access:
1. **Land 015 first** — capture the simple token→ETH swap, prove `reexec-server` reproduces a *real* mainnet
   tx at all (native leg == `expected_subject_eth_wei`) + anti-stub. This validates prestateTracer
   completeness and the whole offline path cheaply, before betting on a hard multi-AMM settlement.
2. **Then 020** — capture the settlement pair, add the `balanceOf`-slot decoder + verdict, run K1/K2.
If the K1 desk-check (Q5) kills the lane before any capture, 015 can still land independently — no waste.

## Scope

IN: fixture extension (intent constraints + events); settlement decoder + surplus/constraint verdict;
offline reproduction + anti-stub test; **a committed finding note** recording the K1/K2/K3 continue-or-kill
decision.

OUT: live/streaming audit service; multi-settlement sessions; **best-ex simulation** (K2 declares it
out-of-scope by nature); any RPC in the test path; cross-domain / cross-VM settlement (that is probe ②).

## Open questions (freeze with Codex + Hiro before the paid capture)

- **Q1 — chain + RPC** for the one-time capture (same as 015 Q1; reuse the answer).
- **Q2 — which settlements**: one skim-suspect + one clean CoW/UniswapX tx; confirm non-blob / empty
  access list; record candidate txhashes + type.
- **Q3 — prestate completeness**: a CoW settlement pulls from many tokens/AMMs → a **much larger prestate**
  than a single router swap. Does `prestateTracer` pre-mode capture *every* touched account so revm does
  not diverge? This is the top replay risk here.
- **Q4 — surplus authority**: the attribution is a **token-`balanceOf` pre/post diff** from re-executed
  post-state (via `return_slots`), cross-checked against `Trade` events + the settlement contract's cleared
  prices. Confirm the balance-slot layout for each token (standard Solidity mapping vs. proxy/packed) and
  that requesting those slots + prestateTracer coverage make the diff faithful. `callTracer` native legs are
  a secondary check only.
- **Q5 — K1 desk-check (do BEFORE capture)**: read CoW's settlement contract + solver rules and confirm
  whether on-chain enforcement already closes the gap. If it does for CoW, select a loose-enforcement
  venue for tx #1 instead. **Cheapest kill is a desk kill.**

## Gated spend

One `debug_traceTransaction` per chosen settlement (~2 txs → cents / free-tier). Explicit go/no-go after
Q1/Q2/Q5 are frozen. **Do not run the capture until Hiro approves.**

## Definition of Done (probe ①)

- [ ] Fixture(s) extended with intent constraints + events; capture deps isolated (no revm/c-kzg in
      `probatio-evm`'s lockfile).
- [ ] Settlement decoder computes `user_received` / `solver_captured` / `surplus` from re-executed
      `post_state` + `inner_transfers`.
- [ ] Offline test reproduces the attribution; anti-stub (mutated prestate slot) goes red.
- [ ] **K1 answered with evidence** — does re-execution reveal attribution beyond on-chain enforcement?
      (continue / pivot-to-loose-venue / kill)
- [ ] **K2 demonstrated** on the real tx — execution-correctness proven, best-ex shown non-verifiable.
- [ ] **K3** — ≥1 nameable paying party, or a documented demand-kill.
- [ ] A committed finding note records the continue/kill decision (this is the real output).

## Review focus for Codex (brief-review, before CC implements)

- Is the attribution (`user_received` vs `solver_captured`) **sound** given internal routing, or can a
  solver structure flows to evade a re-execution-based split?
- Do settlement `FindingKind`s belong in `probatio-evm` or the shared `verifier.rs` contract?
- Is **K1 honestly testable**, or does the chosen tx trivially pass/fail (making the probe uninformative)?
- `prestateTracer` completeness for a **multi-AMM settlement** (Q3) — the main divergence risk.
- Is the anti-stub a real red on a settlement-relevant slot?
