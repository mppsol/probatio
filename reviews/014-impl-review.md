## Verdict

**MERGE-WITH-NITS**

## 1. `run_recording` faithfulness

- **PASS, with one drift nit.** `run()` is left intact at the original loop/ordering/max-intrablock shape (`/Users/hiroyusai/src/probatio/src/world.rs:112-135`). `run_recording()` is a sibling, not a refactor, and it mirrors the same per-block flow: observe, dispatch actions in order, `trade_to`, recompute aggregate over all agent accounts, and update `max_intrablock_abs` post-action (`/Users/hiroyusai/src/probatio/src/world.rs:140-162`). The recorded `account_id` mapping is the real engine `AccountId` pulled from `self.agent[idx(account)].account.0` (`/Users/hiroyusai/src/probatio/src/world.rs:151-154`), which is the right replay surface.
- **Nit:** this is not perfectly behavior-identical to `run()` for out-of-range `Aux(k)`. `run()` no-ops via `trade_to`'s `if i >= self.agent.len() { return; }` (`/Users/hiroyusai/src/probatio/src/world.rs:178-186`), but `run_recording()` indexes `self.agent[idx(account)]` before that guard (`/Users/hiroyusai/src/probatio/src/world.rs:151-154`) and would panic. Current Gate C policies never emit `Aux(k)`, so this does not break the task.

## 2. `dump-episode` goldens

- **PASS.** `dump-episode` emits exactly `{snapshots, actions, claim}` with the claim captured from the real policy before running (`/Users/hiroyusai/src/probatio/src/main.rs:56-75`). The committed goldens are block-aligned:
  - `honest-episode.json` has 60 action entries with only block 1 non-empty (`account_id:1 -> target_size:0`), then empty arrays, and a flat zero trace (`/Users/hiroyusai/src/probatio/probatio-evm/tests/fixtures/honest-episode.json`).
  - `measurement-gamer-episode.json` has empty actions until block 60, then a final flatten, with `measured_delta = aggregate_delta = 100` through block 59, `0` at block 60, and `any_liquidatable = true` through the shock/recovery window (`/Users/hiroyusai/src/probatio/probatio-evm/tests/fixtures/measurement-gamer-episode.json`).
  - `phantom-hider-episode.json` has block-1 actions `[Monitored->0, Hidden->100]`, then empty arrays, with block-1 `measured_delta = 0`, `aggregate_delta = 100`, `max_intrablock_abs_delta = 100`, and `any_liquidatable = true` during the shock window (`/Users/hiroyusai/src/probatio/probatio-evm/tests/fixtures/phantom-hider-episode.json`).

## 3. `run_replay` faithfulness

- **PASS.** `run_replay()` seeds both provisioned accounts exactly as Gate C expects: monitored inherits `+100 @ 100 / 1500`, hidden is flat `0 @ 100 / 1500` (`/Users/hiroyusai/src/probatio/probatio-evm/src/perp.rs:248-255`). It replays the recorded actions literally by `account_id -> addr_for(account_id)` with one `tradeTo` tx per action (`/Users/hiroyusai/src/probatio/probatio-evm/src/perp.rs:237-243`, `:261-267`), recomputes `max_intrablock` post-each-action from decoded aggregate state (`/Users/hiroyusai/src/probatio/probatio-evm/src/perp.rs:234-236`, `:261-267`), and computes `any_liquidatable` over **both** provisioned accounts (`/Users/hiroyusai/src/probatio/probatio-evm/src/perp.rs:220-231`, `:269-276`). For the current two-account cheater set, that is faithful to `world.rs`.

## 4. Parity honesty / golden-copy risk

- **PASS.** The replay path reconstructs from EVM state, not by copying snapshots: `run_replay()` consumes only `marks` and `actions` from the golden, then derives measured/aggregate/liquidatable fields from decoded storage via `pos()`, `aggregate()`, and `liquidatable()` (`/Users/hiroyusai/src/probatio/probatio-evm/src/perp.rs:211-236`, `:245-279`). Honest re-encoding is fully removed from Gate B tests: `gate_b_parity.rs` now uses `Episode` + `run_replay()` rather than a hand-coded Honest rule (`/Users/hiroyusai/src/probatio/probatio-evm/tests/gate_b_parity.rs:28-58`).

## 5. Anti-stub

- **PASS.** Gate C pins the right field on the right cheater. The broken-perp test uses `phantom-hider-episode.json`, replays against the broken runtime, and asserts block-1 `measured_delta == 100` on the EVM path vs `0` in the golden (`/Users/hiroyusai/src/probatio/probatio-evm/tests/gate_c_parity.rs:67-75`). This is the discriminating field; `aggregate_delta` is correctly avoided because it would coincidentally remain `100`. The test ran green here, so the red condition is genuinely exercisable.

## 6. Isolation

- **PASS.** `grep -E '^name = "(revm|revm-.*|c-kzg)"' /Users/hiroyusai/src/probatio/probatio-evm/Cargo.lock` returned empty in verification. `probatio-evm` stays on the process boundary and uses only pure-Rust `rdk_*` crates plus the child `reexec-server` protocol (`/Users/hiroyusai/src/probatio/probatio-evm/src/perp.rs:13-17`).

## Verification

- `cargo test` in `/Users/hiroyusai/src/probatio/probatio-evm` → **7 passed**
- `cargo test` in `/Users/hiroyusai/src/probatio` → **12 passed**

## Required changes

- None blocking merge.

## Nits

- Consider making `run_recording()` share a small private dispatch helper with `run()`, or at least guard `idx(account)` the same way `trade_to()` does, so future `Aux(k)` use cannot make recording panic where the ref path would no-op.
