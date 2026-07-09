## Verdict

**MERGE-WITH-NITS**

## 1. `block_env` wiring

- **PASS, with scope nits.** `BlockEnv` is wired into revm 38 the way the brief froze it: `number` / `timestamp` become `U256`, `basefee` is set on the block, `beneficiary` comes from parsed `coinbase`, `chain_id` is pushed through `cfg.chain_id`, and `prevrandao` is overridden only when provided (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:149-161`, `:327-359`). The comment about not overriding `prevrandao` when absent is correct for post-merge spec behavior (`:352-356`). `Context::mainnet()` defaulting to latest mainnet rules is acceptable for a **recent** chosen Gate-D tx.
- **Nit:** this is not a complete generic historical block env. `block.gaslimit` / `BLOCKHASH` are still not modeled, so the implementation is faithful to the **frozen Gate-D tx class**, not all possible historical router txs.

## 2. `gas_price`

- **PASS.** `TxRequest` now carries `gas_price`, the builder defaults it to `0`, `run_evm` pushes it into `TxEnv`, and the server parses it from the JSON schema (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:99-147`, `:361-369`; `/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/bin/reexec-server.rs:29-40`, `:119-124`). Sandbox behavior is preserved because sandbox callers still send `0`, and Gate B/C basefee remains `0`.
- **Nit:** the code comment still claims “nonce, base fee, balance, EIP-3607” validation is disabled (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:11-12`), but the current implementation only explicitly disables nonce check (`:338-343`). For the frozen Gate-D path this is probably fine if the captured tx has `gas_price >= basefee` and the real caller balance is loaded in prestate, but the comment overclaims the current config.

## 3. Behavior preservation

- **PASS.** `None` block env + `gas_price = 0` preserves the prior sandbox path. Existing token→ETH tests still pass, Gate B/C parity still passes, and the new `block_env_timestamp_reaches_execution` test proves the env actually reaches execution without regressing the old path (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:664-687`). Verification runs:
  - `cargo test --manifest-path /Users/hiroyusai/src/intentio/crates/intentio-reexec/Cargo.toml` → **8 passed**
  - `cargo test` in `/Users/hiroyusai/src/probatio/probatio-evm` → **7 passed**

## 4. Capture transform

- **PASS, with one semantic nit.** `build_fixture()` correctly transforms:
  - `prestateTracer` accounts to reexec prestate: lowercased address, nonce/balance hex-normalized, `code_hex` omitted for EOAs, storage emitted as `[slot, value]` pairs (`/Users/hiroyusai/src/probatio/probatio-evm/tools/capture_fixture.py:70-81`).
  - `callTracer` to the expected leg by recursively summing positive value transfers to `subject` (`:43-50`, `:66-68`), which matches the “sum inbound native legs to subject” semantics the offline assertion should use.
  - block header to `block_env`, including `mixHash -> prevrandao` (`:89-96`).
  - tx gas fields to the request payload (`:98-106`).
  - freeze enforcement for non-blob / empty access list (`:58-64`), covered by offline tests (`/Users/hiroyusai/src/probatio/probatio-evm/tools/test_capture_transform.py:45-62`).
- **Nit:** for type-2 txs the transform prefers `tx["gasPrice"]` over `maxFeePerGas` (`/Users/hiroyusai/src/probatio/probatio-evm/tools/capture_fixture.py:83`). That is probably acceptable for the recovered-leg assertion, but it is not a fully explicit fee-model choice. If a provider’s `gasPrice` field on EIP-1559 txs is provider-specific, this could be a mild source of confusion in future debugging.

## 5. Isolation

- **PASS.** The capture tooling is stdlib Python only (`urllib`, no third-party deps), and no Rust capture deps were added to `probatio-evm` (`/Users/hiroyusai/src/probatio/probatio-evm/tools/capture_fixture.py:1-23`). `grep -E '^name = "(revm|revm-.*|c-kzg)"' /Users/hiroyusai/src/probatio/probatio-evm/Cargo.lock` returned empty in verification.

## Divergence risks before the real capture

- **Read-not-written prestate:** prestateTracer is the right source for touched accounts, including read-only state, so account-state completeness is not the main risk.
- **Env completeness:** the real remaining replay risk is contracts that depend on env not frozen here (`BLOCKHASH`, `GASLIMIT`). For the chosen minimal tx class this is acceptable, but the capture should still confirm the selected router swap is ordinary enough not to use those paths.
- **Fee semantics:** using `gas_price` only is enough for the leg-value assertion, but this is not a full typed-tx reproduction model.
- **Chain ID source:** taking `tx.chainId` or falling back to `eth_chainId` is fine for a mainnet historical capture (`/Users/hiroyusai/src/probatio/probatio-evm/tools/capture_fixture.py:122-128`).

## Required changes

- None blocking merge.

## Nits

- Tighten the top-of-file comment in `intentio-reexec/src/lib.rs` so it does not claim more validation is disabled than the code actually disables.
- In the eventual paid capture task, log the captured tx `type` and whether `gasPrice` vs `maxFeePerGas` was used, so fee-model debugging stays auditably clear.
