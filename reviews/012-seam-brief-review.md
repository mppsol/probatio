**Verdict: CHANGES-NEEDED**

## Part 1 — v2.1 design re-check

- **CR1:** **Closed.** §3 now correctly retreats from "source-compatible" to "behavior-preserving" and names the actual migration mechanism: `#[non_exhaustive]`, defaults, builders, and internal call-site migration (`/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:60-84`). That is the right story for the current literal-construction surface in `intentio-reexec` (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:41-61`, `:208-226`). Remaining source break is intentional and explicitly absorbed by owned call-site edits.
- **CR4:** **Closed.** §6 now makes the slot/tx correspondence unambiguous: `1 agent action = 1 tx = 1 execute() call = 1 snapshot step`, slot-end sampling for BASELINE, per-action sampling for `1.5c-bis`, and an explicit ban on batching multiple agent actions into one tx (`/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:127-137`). That is parity-testable against `world.rs`'s deterministic action loop (`/Users/hiroyusai/src/probatio/src/world.rs:111-124`).
- **CR6:** **Mostly closed.** §9.3 is materially stronger: compiled bytecode, golden raw `reexec-server` JSON, a keccak-derived slot/value, and a required bypass-mutant-red check (`/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:173-183`). That genuinely closes the earlier "intent-derived backend" loophole. A fully independent shadow-Rust EVM could still reproduce it in principle, but that is no longer a realistic seam-level stub; it would amount to re-implementing the execution semantics, not bypassing them.

## Part 2 — task 012 brief review

- **Scope tightness:** good. The brief stays at Gate A seam work: contract growth, raw `execute()`, `recover_native_eth_legs` as projection, stdio server/client, and one seam anti-stub test; it explicitly excludes perp world, verifier parity, intrablock work, and RPC (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:8-29`).
- **JSON schema:** **not quite complete / foot-gun-free yet.**
  - Good: EVM-width integers are `0x` hex, `call|create` is explicit, logs have address/topics/data, and `inner_transfers` is optional (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:31-45`).
  - Missing: there is no bound/filter on `post_state.storage`; as written, full storage dumps can balloon unpredictably. Freeze either "changed slots only" or an explicit returned-slot subset for Gate A.
  - Missing: `code_hex` should be nullable/optional in the response schema too, not implied bare `code_hex`, to preserve EOA vs contract shape cleanly.
  - Missing: `inner_transfers.value_wei` is shown without the same explicit `0x`-hex rule applied to the rest of the schema.
- **Seam anti-stub:** strong enough at the seam, provided the fixture uses checked-in compiled bytecode and compares the **raw server JSON** post-state, not a higher-level decoded helper. The keccak-derived slot defeats intent-only or log-only fakes because the relevant storage address/value is not visible in logs or policy declarations (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:23-26`).
- **Isolation assertion:** the intent is right, but the check should be sharper. "no revm/c-kzg in probatio-evm's Cargo.lock" is the right invariant for the process boundary, but "`grep` of the lockfile" is underspecified (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:52-53`). The brief should name the exact lockfile being checked and assert absence of `revm`, `revm-*`, and `c-kzg` package names there.
- **Stub-pass risk:** DoD "`probatio-evm client drives the child and decodes a storage slot`" can still pass with a canned fixture replay instead of a real child call (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:51-54`). The anti-stub mutant helps, but only if it is defined as "client path bypasses child I/O entirely" and the green path proves a live request/response exchange, not merely parsing a checked-in JSON blob.

## Minimal changes before CC starts task 012

- In Q1, freeze `post_state.storage` as either changed-slots-only or an explicit filtered subset; do not leave full-storage return unbounded.
- In Q1, make response nullability/encoding explicit for `code_hex` and `inner_transfers.value_wei`.
- In DoD #4, replace vague "`grep` of the lockfile" with an explicit absence check against the new `probatio-evm` lockfile for `revm`, `revm-*`, and `c-kzg`.
- In DoD / anti-stub wording, require the green path to prove a **live** child stdio round-trip, not just successful decoding of a golden fixture.

## Brief re-review (v2)

**Verdict: READY-TO-IMPLEMENT**

- **1. bounded `post_state.storage`: Closed.**
  Q1 now freezes `post_state.storage` to `written(dirty) ∪ return_slots`, explicitly banning full dumps (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:45-47`, `:71-73`). This is sound and implementable on revm 38: changed slots are directly enumerable from account state (`revm-state-11.0.1/src/lib.rs:247-252`), and caller-requested `return_slots` can be added on top as an explicit read-set.
- **2. `code_hex` / `inner_transfers.value_wei` schema: Closed.**
  Q1 now makes both explicit: `code_hex` is runtime bytecode, `"0x"` for EOAs, and post-state only when changed; `inner_transfers[].value_wei` is a `0x`-hex string (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:42-44`, `:57-64`).
- **3. isolation assertion grep: Closed.**
  The DoD now names a concrete check against `probatio-evm/Cargo.lock`: `grep -E '^name = "(revm|revm-.*|c-kzg)"' ...` must return nothing (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:74-76`). For Cargo.lock package-name coverage, this is the right invariant at this seam: it catches `revm`, split `revm-*` crates, and `c-kzg` entering the client graph.
- **4. anti-stub live round-trip proof: Closed.**
  Item 6 / DoD now require both captured live child stdout equality to golden and a second request whose expected value tracks test-chosen `(caller, nonce)` (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:23-33`, `:76-77`). Together with the bypass mutant, this is enough to prove the green path did a live stdio request/response, not merely read a golden file.

**Residual risks**

- `req_id` correlation is now present (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:48-49`, `:57`); that closes the main persistent-child multiplexing foot-gun for Gate A.
- Line-delimited JSON with bounded storage is acceptable at Gate A, but very large single-line payloads could still become awkward later; not a blocker at this task scope.
- `call|create` is explicit in Q1 (`/Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md:53-55`), so seam support for future perp deployment is not silently underspecified.
