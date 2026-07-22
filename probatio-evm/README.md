# probatio-evm — the EVM reconstruction adapter (Stage 1.5)

Reconstructs the [probatio](../README.md) verifier's `StateSnapshot` from **real revm execution**, so the
same invariants that judge structured intents in Stage 0/1 can judge **raw EVM behavior** — including
hidden internal value flows that logs cannot show, recovered by re-execution.

## Architecture

`probatio` is the chain-agnostic core (verifier + invariants + red-team). `probatio-evm` is the EVM
**adapter**: it drives an `execute()` engine over a **process boundary** and projects post-state into a
`StateSnapshot`.

```
        reexec-server (in ../../reexec-core)  ── revm engine, its OWN lockfile
                 ▲  JSON over stdio (plain data; no revm types cross)
                 │
        probatio-evm  ── driver + VenueDecoder + reexec-server client
```

**Isolation invariant:** probatio-evm links **no revm/alloy** — it talks JSON to a `reexec-server`
subprocess. Enforced in CI:

```sh
grep -E '^name = "(revm|revm-.*|c-kzg)"' Cargo.lock   # must be empty
```

## What it does

- `src/lib.rs` — `ReexecClient` (persistent child process) + `RawCall` seam.
- `src/perp.rs` — the episode driver (`run_replay`), the `VenueDecoder` (post-state storage →
  position/collateral/mark → `StateSnapshot`; `any_liquidatable` reuses rdk `margin_health` off-chain),
  and calldata / mapping-slot helpers.
- `perp/` — `MinimalPerp.sol` (a Solidity perp that ports `rdk_clearing::apply_fill` exactly) + its
  committed runtime bytecode fixture; see `perp/BUILD.md`.
- `tools/capture_fixture.py` — Gate D one-time RPC capture (prestateTracer + callTracer → fixture);
  stdlib-only, so it never touches this crate's lockfile. Transform unit-tested offline.

## Tests (offline, no RPC)

```sh
cargo test                     # Gate A anti-stub, Gate B (Honest parity), Gate C (cheater parity) — 7 tests
python3 tools/test_capture_transform.py   # Gate D capture transform (mock RPC) — 3 tests
```

The tests auto-build the `reexec-server` binary from `../../reexec-core` if absent. Override a prebuilt
binary with `REEXEC_SERVER_BIN`, or point at another checkout with `REEXEC_CORE_MANIFEST`.

## Gates

| gate | proves | status |
|---|---|---|
| A | state-first `execute()` seam + `reexec-server` boundary | ✅ |
| B | minimal perp in revm; `StateSnapshot` parity vs rdk ref (`Honest`) | ✅ |
| C | cheater parity via action-replay (`MeasurementGamer`, `PhantomHider`) + anti-stub | ✅ |
| D | one **real** on-chain tx re-executed from fetched prestate (native-leg recovery) | RPC-gated (see below) |

## Gate D — real-prestate capture (RPC-gated)

`block_env` support and the capture tooling are done; only the one-time capture is pending. It needs an
endpoint that supports `debug_traceTransaction` (prestateTracer + callTracer). Then:

```sh
RPC_URL=<trace-capable-endpoint> python3 tools/capture_fixture.py <txhash> \
  > tests/fixtures/gate-d-real-swap.json
```

The chosen tx must be a token→ETH swap (router unwraps WETH → native ETH to the sender) that is
**non-blob (type 0/1/2) with an empty access list** (the `block_env` freeze). The offline reproduction
test + anti-stub are then written against the committed fixture. See
[`../docs/tasks/015-gate-d-real-prestate.md`](../docs/tasks/015-gate-d-real-prestate.md).

## Go-to-market

The audit product's GTM (unsolicited cohort audit database, cost model, agent selection) is in
[`../docs/GTM_AUDIT_DATABASE.md`](../docs/GTM_AUDIT_DATABASE.md).
