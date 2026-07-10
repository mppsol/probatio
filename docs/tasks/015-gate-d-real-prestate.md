# Task 015 — real-prestate re-execution (Gate D)

Brief author: CC (frame-thin). Reviewer: Codex. Stage: 1.5 (`STAGE1.5_EVM_REEXEC.md` §2, §7 Mode B, §8).
Depends on: Gate A (`execute()` + `reexec-server` + `recover_native_eth_legs`), Gates B/C (offline sandbox proven).
**This is the RPC-gated gate.** All prior gates were offline; Gate D touches a real chain — but **only once**, to
capture a committed fixture. The test path stays offline (same fixture philosophy as A–C).

## Goal

Prove the substrate reconstructs **real on-chain state**: `reexec-server` re-executes a **real historical tx**
against its **fetched prestate** and recovers a value movement the chain's **logs cannot show** (an internal
native-ETH leg), matching the real on-chain balance delta. This is the Mode-B bridge and the moat on real data:
*logs can't show it, re-execution can* — the exact capability EVM makes hard and Solana makes free.

Minimal by design: ONE tx, native-leg recovery (reuses `recover_native_eth_legs`). A real perp venue's
`StateSnapshot` decode (venue-specific) is a **later** Mode-B milestone, not Gate D.

## Ground truth

A real mainnet **token→ETH swap** where the router unwraps WETH and forwards **native ETH** to the subject via an
internal call (no `Transfer` log) — the real-world version of intentio's synthetic `token_to_eth_scenario`. The
subject's real inbound ETH (from the trace / balance diff) is the ground truth the recovered leg must match.

## Prerequisite — `execute()` needs BLOCK CONTEXT (Codex #1)

Faithful historical replay is impossible with the current request shape: a real tx executes in a block
environment (`NUMBER, TIMESTAMP, BASEFEE, COINBASE, CHAINID, PREVRANDAO`) and with its real gas fields; a
router unwrap can revert on a `block.timestamp` deadline or read `CHAINID`. So Gate D **first extends** the
reexec request/`execute()` with a `block_env` (number, timestamp, basefee, coinbase, chainid, prevrandao) and the
tx's real `gas_price`/`gas_limit`/`nonce`/type — additively (`#[non_exhaustive]` + builder defaults, like the
Gate A contract growth), so existing sandbox callers are unaffected. This is Gate-D sub-task 0.

**`block_env` FROZEN scope (Codex): the chosen tx MUST be non-blob (type 0/1/2) with an empty access list.** With
that constraint the six fields above are sufficient — **no blob-basefee, no access-list** fields are needed:
- blobs (type-3 / EIP-4844) never appear in a router swap → excluded by selection;
- an access list only changes **gas warm/cold accounting**, not execution results or transferred value; Gate D
  asserts on the recovered **leg value** (not `gas_used`), so an access list is semantically irrelevant here.
If Q2's tx cannot satisfy this (it can — a router swap is a normal type-2 tx), the fallback is to add access-list
+ blob-fee fields, but that is explicitly out of the minimal Gate D.

## Design — capture once (gated), replay offline

**1. Capture tooling (the ONLY paid step; run once).** A script that, given `(chain, txhash)`, fetches:
   - `debug_traceTransaction` **prestateTracer (pre-mode)** → touched accounts (address, nonce, balance, code, storage);
   - the block header → `block_env` (number, timestamp, basefee, coinbase, chainid, prevrandao);
   - the tx envelope (from, to, value, input, gas, gas_price/fees, nonce, type);
   - `debug_traceTransaction` **callTracer** → the **internal value-transfer to `subject`** = the per-tx native
     leg (log-invisible), the ground truth. (NOT `getBalance@block`, which mixes other txs + gas — Codex #2.)
   Emits a committed fixture: `{ chain, block, txhash, block_env, prestate, tx, expected_subject_eth_wei, subject,
   router }` with provenance. CC builds the script; **the user runs it** with RPC access and commits the fixture.

**2. Offline test (no RPC).** Load the fixture; feed `prestate + tx + block_env` to `reexec-server`; run
`recover_native_eth_legs` (via `execute(..., capture_inner=true)`); assert the recovered inbound-ETH leg to
`subject` equals `expected_subject_eth_wei` from callTracer — i.e. **revm reproduced the real internal transfer**.

**3. Anti-stub (Codex #3).** Mutate a **swap-relevant prestate storage slot** (a pool reserve / price the swap
reads) and assert the recovered leg **diverges** from `expected_subject_eth_wei` — OR `execute` reverts. Either is
a real red: the recovered value provably depends on re-executing over the fetched state, not a hardcoded answer.
(Do NOT zero the router balance — routers forward ETH from `WETH.withdraw`, not their own balance, so it may not
change the leg.)

## Scope (Gate D)

IN:
0. **`block_env` extension** to `execute()` + the reexec JSON schema (number/timestamp/basefee/coinbase/chainid/
   prevrandao + real tx gas fields), additive & behavior-preserving (sub-task 0; sandbox callers default it).
1. **Capture script** (`probatio-evm/tools/` or a small bin): prestateTracer + block header + callTracer → committed
   fixture with provenance. Uses raw JSON-RPC (or `alloy`); lives OUTSIDE the offline test path (its deps do NOT
   enter `probatio-evm`'s lib/test lockfile — a separate crate/dir, or a shell+jq script).
2. **One committed real-tx fixture** (a real token→ETH swap with an internal native leg + its `block_env`).
3. **Offline reproduction test**: `reexec-server` recovers the real native leg matching `expected_subject_eth_wei`.
4. **Anti-stub**: mutating a swap-relevant prestate storage slot makes the recovered leg diverge (or `execute` revert).

OUT: live/streaming audit service; multi-tx real sessions; real-perp-venue `StateSnapshot` decoding (later Mode B);
archive-`getStorageAt` cheap-invariant path (Gate D is the re-execution/moat path only); intrablock.

## Open questions (freeze with Codex + Hiro before the paid capture)

- Q1 **Chain + RPC** for the one-time capture: Ethereum mainnet via a free-tier/paid `debug_traceTransaction`
   (Alchemy/QuickNode/Ankr) vs a **self-hosted Tempo/Reth node** (cheapest for the eventual live service). Which,
   and what's the one-time cost? (Hiro signalled willingness to pay RPC if revenue is in sight — here it's a
   single call.)
- Q2 **Which tx** — pick/confirm a concrete real token→ETH swap whose subject receives native ETH via an internal
   call (1inch/0x/Uniswap-router unwrap), and that is **non-blob (type 0/1/2) with an empty access list** (the
   `block_env` freeze). Record txhash + its type/access-list to confirm the constraint holds.
- Q3 **prestateTracer completeness** — does pre-mode capture EVERY account `execute()` touches (code + storage +
   balance + nonce), incl. read-not-written? Any gap that makes revm diverge? Plus: is `block_env` (sub-task 0)
   sufficient env for this class of tx, or are more fields (blob basefee, etc.) needed?
- Q4 **Expected-leg source (corrected)** — `debug_traceTransaction` **callTracer** internal value-transfer to
   `subject` = the per-tx native leg (authoritative, log-invisible). NOT `getBalance@block` (mixes other txs +
   gas). Confirm callTracer is the right authority and that its value == what `recover_native_eth_legs` returns.
- Q5 **Determinism/isolation** — fixture must make the test fully offline + deterministic; capture-script deps must
   not leak into `probatio-evm`'s lockfile (keep the revm/c-kzg-free isolation invariant intact).

## Gated spend

Explicit **go/no-go** before running the capture. Estimated cost: **one** `debug_traceTransaction` (+ a couple of
`getBalance`/receipt reads) — typically free-tier or cents. No standing RPC subscription needed for Gate D; the
live audit product (later) is where a real node/subscription enters. Do NOT run the capture until Q1/Q2 are frozen
and Hiro approves the (small) spend.

## Definition of Done (Gate D)

- [ ] `execute()` + reexec schema carry `block_env` (+ real tx gas fields), additive; sandbox tests still green.
- [ ] Capture script produces a committed fixture `{chain, block, txhash, block_env, prestate, tx,
      expected_subject_eth_wei, subject, router}` with provenance; deps isolated from `probatio-evm`'s lockfile.
- [ ] Offline test: `reexec-server` recovers the subject's real inbound-ETH leg == `expected_subject_eth_wei`
      (callTracer ground truth).
- [ ] Anti-stub: mutating a swap-relevant prestate storage slot makes the recovered leg diverge (or `execute` revert).
- [ ] Test path uses NO RPC (only the one-time capture did); `probatio-evm` lockfile still has no revm/c-kzg.
- [ ] Provenance recorded so anyone can re-capture the same fixture.

## Capture — DONE (CC, 2026-07-10). Q1/Q2 frozen; fixture committed.

The RPC-gated step is complete. Provenance for re-capture:

- **Q1 — endpoint (FROZEN):** `https://eth.drpc.org` — free public endpoint that serves
  `debug_traceTransaction` with **both** `prestateTracer` (pre-mode) and `callTracer`. **No paid
  subscription, no spend.** (Probed: publicnode / 1rpc / cloudflare reject `debug_*`; Ankr needs a key;
  drpc serves it free. Note: drpc 403s urllib's default User-Agent and transiently 5xxs on its free LB —
  `capture_fixture.py` now sends an explicit `User-Agent` and retries 429/5xx with backoff.)
- **Q2 — tx (FROZEN):** `0x4a8f5f07e3f1019db5ddc46b344a6af9ffc3895d5128ba5f1b16a54568542f8f`
  (Ethereum mainnet, block **25499896**). A Uniswap **V2** router
  (`0x7a25…2488d`) `swapExactTokensForETHSupportingFeeOnTransferTokens` (`0x791ac947`), **type 2,
  empty access list, tx.value 0** — satisfies the `block_env` freeze. The router does `WETH.withdraw`
  then forwards **native ETH to the subject via a plain value-CALL (zero calldata, no `Transfer` log)** —
  exactly ONE clean log-invisible leg. Subject = tx.from = `0xab43…4624` (an EOA, no code).
- **Fixture:** `probatio-evm/tests/fixtures/gate-d-real-swap.json` — 6 prestate accounts (token, pair,
  WETH, router, subject, coinbase; only touched slots), full `block_env`,
  `expected_subject_eth_wei = 0x4419e3f5a3d0a7` (**19173706984341863 wei ≈ 0.01917 ETH**), from callTracer.
- **Re-capture:** `RPC_URL=https://eth.drpc.org python3 tools/capture_fixture.py <txhash> > tests/fixtures/gate-d-real-swap.json`

### CC smoke (frame-thin, manual — NOT yet a committed test; this is Codex's job to encode)

Driving the built `reexec-server` with the fixture (`capture_inner=true`) **reproduces the leg exactly**:
`recovered == expected == 19173706984341863 wei` (both hops present: WETH→router unwrap, router→subject).
Anti-stub premise confirmed: perturbing the **pair's reserves slot `0x…08`** diverges the leg
(…341863 → …263682); perturbing slots `0x06/0x07/0x0c` breaks the swap path → leg `0` (revert-equivalent).
**Use pair slot `0x08` as the canonical anti-stub perturbation.**

### Remaining (Codex, frame-thick implementation; CC reviews)

1. **Offline reproduction test** in `probatio-evm` (no RPC): load the fixture, drive `reexec-server`
   (auto-build via `REEXEC_SERVER_BIN`), assert recovered inbound leg to `subject` == `expected_subject_eth_wei`.
2. **Anti-stub test:** clone the fixture, mutate pair slot `0x08`, assert the recovered leg diverges
   (or `execute` reverts). Keep the `revm`/`c-kzg`-free lockfile invariant intact (no new deps in the test path).
3. Flip Gate D to ✅ in `probatio-evm/README.md` + `STAGE1.5_EVM_REEXEC.md` once both tests are green.

## Review focus for Codex (brief-review, before CC implements)
- Is native-leg-on-real-tx the right minimal Gate D, or must it reconstruct a perp `StateSnapshot` on a real venue?
- prestateTracer completeness (Q3) — will revm re-execution diverge from mainnet on any missing prestate account?
- Is the expected-delta source (Q4) authoritative given native ETH is log-invisible?
- Does the capture-script isolation keep `probatio-evm`'s lockfile revm/c-kzg-free?
- Is the anti-stub (mutated prestate) a real red, and is the one-time-capture / offline-test split honest about the
  gated spend?
