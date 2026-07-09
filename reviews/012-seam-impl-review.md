**Verdict: CHANGES-NEEDED**

- **P1 — Anti-stub "bypass mutant red" is not a real mutant execution; it only proves two expected hashes differ.**
  The brief's DoD requires that a bypass mutant "returns without spawning/reading the child" and that **both** live cases go red under that mutant (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:23-33`, `:76-77`). The implemented test does prove a live child round-trip on the green path via `ReexecClient::spawn` + `call_raw` + exact stdout/golden equality (`/Users/hiroyusai/src/probatio/probatio-evm/src/lib.rs:20-44`, `/Users/hiroyusai/src/probatio/probatio-evm/tests/anti_stub.rs:67-89`). But the "bypass" half is only `assert_ne!(hash(0x11), hash(0x22))` (`/Users/hiroyusai/src/probatio/probatio-evm/tests/anti_stub.rs:91-98`). That does **not** execute a bypassed client path, and it does not prove the implementation would fail if the adapter skipped child I/O and replayed canned or computed values. This leaves the seam-level anti-stub DoD not genuinely discharged.

- **P2 — The implementation does not satisfy the brief's stated regression count, which says "11 tests green"; only 5 exist/run.**
  The brief still claims "its 11 tests stay green" (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:14`, `:70`), but `cargo test --manifest-path /Users/hiroyusai/src/intentio/crates/intentio-reexec/Cargo.toml` currently runs 5 unit tests in `src/lib.rs` and 0 in `reexec-server` (I ran it). The good news is the 4 original behavioral tests still pass, plus 1 new `execute_captures_inner_transfers` test (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:473-540`). The regression proof is substantively fine; the DoD text is stale and should not be left inaccurate in a merge-blocking task brief/review trail.

## DoD check

- **1. Contract growth behavior-preserving:** **PASS with doc nit.**
  `AccountState` / `TxRequest` now grow via `#[non_exhaustive]` + builders (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:40-139`), and existing fixture construction was migrated to builders (`:443-466`). Test run passes all 4 original behavior tests plus 1 new execute-path test. NativeLeg semantics appear preserved because `recover_native_eth_legs` still projects from `run_evm` and the original token→ETH expectations still pass (`:413-427`, `:473-515`).
- **2. `execute()` bounded post-state storage / no revm types across boundary:** **PASS.**
  Boundary types are plain serde structs (`AccountPost`, `LogEntry`, `InnerTransfer`, `ExecResult`) with hex strings only (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:150-195`). `run_evm` bounds storage to `cell.is_changed() || requested`, plus explicit zero-fill for requested-but-untouched slots (`:321-337`). `code_hex` is emitted only on create-like "had no prestate code, now non-empty code" (`:338-347`), which is sufficient for Gate A's stated CREATE case. The extra `0x000...0000` account in the golden post-state is a touched account emitted because `run_evm` serializes all `out.state` entries, not just mutated accounts (`:322-359`); for Gate A that is harmless, though it makes the exact golden a little more brittle.
- **3. `reexec-server` schema / parsing / hex normalization:** **PASS.**
  `req_id`, `return_slots`, `0x`-hex ints, optional `to`, `call|create`, and empty `input_hex` handling are all implemented in `reexec-server` (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/bin/reexec-server.rs:17-136`). `bytes_hex` accepts `""` and `"0x"` (`:70-76`). `create` with missing `to` is safe because `run_evm` ignores `tx.to` when `kind == Create` (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:284-288`). Client-side `normalize_hex` correctly strips leading zeros for comparison against server `{:#x}` formatting (`/Users/hiroyusai/src/probatio/probatio-evm/src/lib.rs:70-77`).
- **4. Isolation / no client link to revm:** **PASS.**
  `probatio-evm` depends only on `serde_json` and test-only `tiny-keccak` (`/Users/hiroyusai/src/probatio/probatio-evm/Cargo.toml:11-16`); there is no Rust dependency on `intentio-reexec`. The client only spawns an external binary over stdio (`/Users/hiroyusai/src/probatio/probatio-evm/src/lib.rs:20-44`). `grep -E '^name = "(revm|revm-.*|c-kzg)"' /Users/hiroyusai/src/probatio/probatio-evm/Cargo.lock` returned nothing, and the lockfile contents confirm no such crates are present.
- **5. Anti-stub strength:** **FAIL.**
  Live round-trip proof is real: canonical request uses captured child stdout and requires byte-for-byte equality with the checked-in golden (`/Users/hiroyusai/src/probatio/probatio-evm/tests/anti_stub.rs:70-79`), and the varied-input case proves the response tracks freshly sent input (`:80-89`). But the "bypass mutant red" is not encoded as an actual mutant path; it is only a mathematical non-equality statement (`:91-98`). That is not enough to certify the implemented adapter would go red under a real bypass.

## Anti-stub soundness

Green path soundness is good: it proves the adapter spawned a live child, sent a request, and consumed actual stdout (`/Users/hiroyusai/src/probatio/probatio-evm/src/lib.rs:22-44`). The varied-input case defeats a **fixed-golden replay** stub. It does **not** defeat a shadow-Rust seam stub that computes the same keccak storage value without talking to the child. The current test suite never executes such a bypassed path, so the strongest claim I can support is "defeats fixture replay / log-only / intent-only stubs," not "proves bypass mutant red."

## Notes

- Golden fragility: exact raw-JSON equality is intentionally strict for Gate A, but it is brittle to serialization order and touched-account set drift. Pinning `revm = 38.0.0` in `intentio-reexec` (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/Cargo.toml:11-13`) helps with gas and state semantics, but not with every possible raw JSON ordering concern. I would still keep Gate A exact for now because the seam goal is "captured stdout == known child output," but expect occasional golden churn if serializer behavior or touched-account enumeration changes.
- Gate-A creep: I do **not** see perp/verifier creep here. The implementation stays at seam level.

## Required before merge

- Replace the current anti-stub "bypass" proof with an actual bypassed client path or test hook that skips child spawn/I/O and demonstrates both canonical and varied cases fail under that mutant.
- Fix the stale "11 tests green" wording in the task brief / review trail to match the actual `intentio-reexec` test count being exercised.

## Impl re-review (v2)

**Verdict: MERGE-WITH-NITS**

- **1. Anti-stub bypass path:** **Closed.**
  The bypass is now a real exercised path, not a mathematical stand-in. `RawCall` abstracts the request/response surface and is implemented by both the real `ReexecClient` and the fake `GoldenReplayBypass` (`/Users/hiroyusai/src/probatio/probatio-evm/src/lib.rs:13-18`, `:54-58`). `GoldenReplayBypass::call_raw` never spawns or reads a child and just replays the canned golden (`/Users/hiroyusai/src/probatio/probatio-evm/tests/anti_stub.rs:79-88`). The shared `tracks_input` helper is honestly reused across real and bypass backends (`:65-77`), and the new test actually runs the mutant path and asserts `!tracks_input(bypass, 0x22)` while sanity-checking that it only "passes" for the replayed `0x11` input (`:112-130`). `cargo test` in `/Users/hiroyusai/src/probatio/probatio-evm` now yields 2 passing tests, as expected.
- **2. Test-count wording:** **Closed.**
  The stale "11 tests" wording is corrected in both the task brief and Stage 1.5 design doc to "4 pre-existing + 1 new = 5 total" (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:14`, `:70`; `/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:75-76`, `:170-171`).

**Residual nits**

- Golden fragility remains a non-blocking maintenance cost: exact raw-stdout equality can churn if serialization order or touched-account enumeration changes, even with `revm = 38.0.0` pinned. That is acceptable for Gate A and should be tracked as a seam-test brittleness note for task 013, not a merge blocker.
