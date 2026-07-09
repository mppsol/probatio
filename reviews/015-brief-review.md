## Verdict

**CHANGES-NEEDED**

## Q1–Q5

- **Q1 Chain + RPC:** **Ethereum mainnet + one trace-capable hosted RPC** is the right cheapest Gate-D path for a single capture. The repo already has mainnet swap fixtures/candidates, and Geth-compatible `prestateTracer` is the exact primitive Gate D wants (`/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:20-31`; [Geth built-in tracers](https://geth.ethereum.org/docs/developers/evm-tracing/built-in-tracers)). Alchemy’s public pricing page shows `Debug API` / `Trace API` unavailable on Free and available on Pay-As-You-Go; PAYG is priced as low as `$0.40–0.45 / 1M CU`, so one trace is effectively negligible spend ([Alchemy pricing](https://www.alchemy.com/pricing)). QuickNode has an obvious monthly floor (`Build` starts at `$49/mo`) even before overages, so it is worse for a one-off ([QuickNode pricing](https://www.quicknode.com/pricing)). Self-hosted archive/debug infra is not rational for one capture: Geth recommends `2TB SSD` for a full node and says a full archive needs `>12TB`, plus sync/ops overhead ([Geth hardware requirements](https://geth.ethereum.org/docs/getting-started/hardware-requirements)). Recommendation: freeze **Ethereum mainnet + one hosted trace-capable endpoint**, not Tempo/Reth, for Gate D.
- **Q2 Concrete tx:** Use the repo’s already-known real token→ETH abstain case: `0xadbce4aba030a2a4df2f076f55900bbe0647089219b94ac19a8978d4f74450bc` on Ethereum mainnet, block `25356900`. Intentio already records it as “subject sent one ERC-20 leg, received native ETH” and specifically uses it to justify the trace-gated token→ETH tier (`/Users/hiroyusai/src/intentio/docs/decisions/2026-06-20-trace-coverage-gated-on-paid-rpc.md:42-51`; `/Users/hiroyusai/src/intentio/web/lib/example-data.ts:90-103`). If this tx later proves unsuitable, the selection criteria should be: known router, one subject-touching ERC-20 out-leg, no subject ETH-in log, and trace evidence of WETH unwrap/internal ETH call to the subject.
- **Q3 prestateTracer completeness:** **Account-state wise, yes; replay-wise, not by itself.** Geth says prestate mode returns “the accounts necessary to execute a given transaction” and tracks “every part of state that is touched,” including balance / nonce / code / storage, i.e. read-not-written state too ([Geth built-in tracers](https://geth.ethereum.org/docs/developers/evm-tracing/built-in-tracers)). But the current `intentio-reexec` substrate does **not** take block environment in its input: it only loads account prestate, then builds `Context::mainnet()` and a `TxEnv` with `gas_price(0)` and `nonce(0)` (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:261-314`). That means a real tx that depends on `BASEFEE`, `NUMBER`, `TIMESTAMP`, `PREVRANDAO`, `COINBASE`, etc. can still diverge even with perfect account prestate. Gate D therefore needs one of:
  - add `block_env` to the committed fixture and plumb it into replay, or
  - explicitly constrain the chosen tx to one whose ETH-leg path does not depend on block-env opcodes.
  As written, the brief overstates prestate completeness.
- **Q4 expected subject ETH delta source:** The brief’s fallback is too loose. `receipt + getBalance@block/@block-1` is **not** per-tx authoritative if the subject has any other tx in the same block. The authoritative source for `expected_subject_eth_delta` should be **per-tx** state change: `prestateTracer` **diff mode** on the subject balance, or the internal-call value from the trace itself; use block-level `getBalance` only as a sanity check or when same-block uniqueness is proven (`/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:27-30`, `:65-66`; [Geth built-in tracers](https://geth.ethereum.org/docs/developers/evm-tracing/built-in-tracers)).
- **Q5 offline test / isolation:** Yes, keep the capture path outside `probatio-evm`’s lib/test graph. The brief is directionally right here: a shell+jq script or a separate crate/dir with its **own** lockfile preserves the revm/c-kzg-free invariant in `probatio-evm` (`/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:45-47`, `:67-68`). Do **not** add capture deps to `probatio-evm` itself.

## Judgment

- **Native-leg-on-real-tx is the right minimal Gate D.** It reuses the already-proven `recover_native_eth_legs` / `execute(..., capture_inner=true)` substrate instead of dragging in venue-specific real-perp decode too early (`/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:10-16`, `/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:1-5`, `:201-213`).
- **The one-time-capture / offline-test split is honest** and matches Stage 1.5’s Mode-B gate: capture once with paid RPC, commit fixture, keep CI/test offline (`/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:150-166`; `/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:24-37`, `:70-75`).
- **Anti-stub is only half-right as written.** Dropping router/executor code is a real red. But “zero the router’s balance” is not reliable for a token→ETH unwrap path: the native ETH can be produced intra-tx from WETH withdrawal, so pre-zeroing ETH balance may not change the leg at all. That mutant is too weak to freeze into DoD.
- **No major scope creep leaked in.** The brief stays off the real-perp `StateSnapshot` path and off any live audit service. That boundary is good.

## Minimal changes

- Add a **block-env requirement** to the fixture/design, or explicitly narrow Gate D to a tx whose ETH-leg path is block-env-independent. Current `execute()` input shape is not sufficient for generic historical replay.
- Tighten Q4 / DoD: `expected_subject_eth_delta` must come from **per-tx** trace state (`prestateTracer diff` or traced internal call), not block-level `getBalance` except as a secondary cross-check.
- Strengthen anti-stub wording: freeze **drop router/executor code** (or mutate the actual WETH/unwrap path state), and remove `zero router balance` as an approved mutant unless the chosen tx specifically proves it is causally relevant.
- Freeze the concrete candidate tx in the brief now: `0xadbce4aba030a2a4df2f076f55900bbe0647089219b94ac19a8978d4f74450bc` on Ethereum mainnet, unless Hiro wants a different known-router example.

## Brief re-review (v2)

**Verdict: CHANGES-NEEDED**

- **1. `block_env` extension:** **Mostly closed, but not fully frozen yet.** The brief now correctly introduces `block_env` plus real tx gas/type fields as Gate-D sub-task 0 and records them in the fixture (`/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:24-31`, `:35-45`, `:56-64`, `:95-99`). That fixes the major hole from v1. The residual is that the brief still does not say what happens with **access lists** or blob-era fields. For a token→ETH swap this is probably fine if the chosen tx is explicitly non-blob and has no access list, but that assumption should be frozen in the brief rather than left implicit.
- **2. Expected-leg source via `callTracer`:** **Closed.** The brief now uses `debug_traceTransaction` `callTracer` internal value-transfer to `subject` as the per-tx, log-invisible ground truth, and explicitly rejects `getBalance@block` as authoritative (`/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:35-46`, `:80-82`, `:98-99`). For this Gate-D target, that is the right authority and matches the semantic output of `recover_native_eth_legs` (native call-frame value legs).
- **3. Anti-stub mutation:** **Closed.** The brief no longer relies on zeroing router ETH balance and instead requires mutating a swap-relevant prestate storage slot so the recovered leg diverges or replay reverts (`/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:48-52`, `:64`, `:100`). That is a real red for the claimed capability.

**Residual before implementation**

- RPC gating still looks honest: the paid capture remains explicitly behind Hiro’s go/no-go (`/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:86-91`).
- The one remaining blocker is to freeze the tx-class assumption for sub-task 0: either “chosen tx must be non-blob and access-list-empty” or “schema also carries access list / blob fee fields when present.”

## Brief re-review (v3)

**Verdict: READY-TO-IMPLEMENT**

- **`block_env` frozen scope:** **Closed.** The brief now explicitly freezes Gate D to a **non-blob type 0/1/2 tx with an empty access list** and states why the six `block_env` fields are sufficient for that class: blob-specific fields are excluded by selection, and access-list effects are limited to warm/cold gas accounting, while Gate D asserts on recovered **leg value**, not `gas_used` (`/Users/hiroyusai/src/probatio/docs/tasks/015-gate-d-real-prestate.md:33-39`, `:83-85`). Given the same section already carries the real tx gas/type fields (`:29-31`, `:46`, `:65-66`), I do not see another execution-affecting field that must be added for this narrowly frozen router-swap class. This is not a claim of fully generic historical replay, but it is a sound freeze for the selected Gate-D target.
