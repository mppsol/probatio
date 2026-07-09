# Task 012 — evm-reexec-seam (Gate A)

Brief author: CC (frame-thin). Reviewer: Codex. Stage: 1.5 (see `STAGE1.5_EVM_REEXEC.md` v2.1).
Goal: prove the **state-first `execute()` seam** works **offline** — no RPC, no perp world, no verifier parity yet.
This is the smallest step that de-risks everything downstream: it shows revm can be driven against a stateful
prestate over the process boundary and its post-state storage decoded.

## Scope (Gate A only)

IN:
1. **Grow the intentio-reexec contract** (per design §3, behavior-preserving):
   - `AccountState` += `nonce: u64`, `storage` map; `#[non_exhaustive]`; builder `eoa()/with_nonce()/with_storage()`.
   - `TxRequest` += `input: Vec<u8>`, tx-kind (Call/Create); `#[non_exhaustive]`; builder `call()/with_input()/with_kind()`.
   - Migrate intentio-reexec's own construction sites to builders. **Its original tests stay green (4 pre-existing + 1 new = 5 total), identical NativeLeg output.**
2. **`execute(prestate, tx) -> ExecResult`** (design §2) via revm-38 `transact()`/`replay()` + existing inspector
   (inspector only for optional `inner_transfers`). Convert `EvmState` → plain data at the boundary; **no revm
   types leak**.
3. **Re-express `recover_native_eth_legs` as a projection on `execute()`** (behavior-preserving).
4. **`reexec-server` binary** (in intentio-reexec crate, its own lockfile): line-delimited **JSON over stdio**,
   request `{prestate, tx}` → response `{post_state, logs, gas_used, inner_transfers?}`. Freeze the schema (Q1, below).
5. **Minimal `probatio-evm` client** (new crate in probatio, its own lockfile, **does NOT link intentio-reexec as a
   lib**): spawn `reexec-server` as a persistent child, send one request, decode the JSON response, read a storage slot.
6. **Gate A anti-stub test** (design §9.3 seam-level), proving BOTH real execution AND a live stdio round-trip:
   - Compiled contract whose call writes `storage[k] = keccak256(abi.encode(caller, nonce))`.
   - **Green path asserts on the live child's captured stdout**, not a side-loaded file: spawn the real
     `reexec-server`, send the canonical request, **capture the child's stdout bytes**, assert they equal the
     checked-in **golden raw-JSON** fixture, and assert the client's decoded snapshot was derived from *that captured
     stdout* (CR6.4 — "read golden" is not sufficient; must prove the round-trip happened).
   - **Second live case with a test-chosen `(caller, nonce)`** (not the canonical one): assert decoded
     `storage[k] == keccak256(abi.encode(caller, nonce))` computed independently in the test. A fixed-golden stub
     fails here because the value tracks the freshly-sent input.
   - **Bypass mutant** (client returns without spawning/reading the child) MUST make BOTH cases **red**.

OUT (later tasks): perp world + margin/liquidation (013), StateSnapshot/verifier parity (013/014),
`max_intrablock_abs_delta` per-tx snapshots (1.5c-bis), Mode B / prestate fetch / any RPC (Gate D).

## Q1 — reexec-server JSON schema (freeze in this task; Codex to confirm before merge)

Encoding rules (Codex foot-gun fixes):
- Every integer that can exceed 2^53 is a **0x-hex string** (`nonce, balance_wei, value_wei, gas_limit, gas_used`,
  storage `slot`/`val`) — never a JSON number.
- `code_hex` = 0x-prefixed hex of the account's **runtime bytecode**; `"0x"` for an EOA. In `post_state`, include
  `code_hex` **only when code changed** (e.g. CREATE); omit otherwise.
- `inner_transfers[].value_wei` = 0x-hex string (same rule).
- **`post_state.storage` is NOT a full dump.** The server returns, per account, only: (a) slots the tx **wrote**
  (the revm dirty set) ∪ (b) slots the caller listed in `return_slots`. This bounds the response and makes the
  read-set explicit.
- `req_id` echoed request→response so the client can correlate on a persistent connection.
```
REQUEST  { "req_id":"<u64>",
           "prestate":[ { "address":"0x..","nonce":"0x..","balance_wei":"0x..","code_hex":"0x..",
                          "storage":[["0x<slot>","0x<val>"], ...] } ],
           "tx": { "caller":"0x..","to":"0x..|null","value_wei":"0x..","gas_limit":"0x..",
                   "input_hex":"0x..","kind":"call|create" },
           "return_slots":[ { "address":"0x..","slots":["0x<slot>", ...] } ]   // optional read-set
         }
RESPONSE { "req_id":"<u64>",
           "post_state":[ { "address":"0x..","nonce":"0x..","balance_wei":"0x..",
                            "code_hex":"0x..(only if changed)",
                            "storage":[["0x<slot>","0x<val>"], ...] } ],   // written ∪ return_slots, bounded
           "logs":[ { "address":"0x..","topics":["0x.."],"data_hex":"0x.." } ],
           "gas_used":"0x..",
           "inner_transfers":[ { "from":"0x..","to":"0x..","value_wei":"0x.." } ]   // optional, omitted unless requested
         }
```
Protocol: one JSON object per line (request), one per line (response); server is a persistent read-eval loop on stdin.

## Definition of Done (Gate A)

- [ ] intentio-reexec grown per §3; its original tests green (4 pre-existing + 1 new = 5 total), NativeLeg output byte-identical (no-regression proof).
- [ ] `execute()` returns **bounded** post-state storage (written ∪ return_slots, never full dump) for a stateful
      call; `EvmState`→plain, no revm types at boundary.
- [ ] `reexec-server` speaks the frozen schema (incl. `req_id`, `return_slots`, `code_hex`-only-if-changed).
- [ ] `probatio-evm` client drives the child and decodes a storage slot. **Isolation assertion (explicit):**
      `grep -E '^name = "(revm|revm-.*|c-kzg)"' probatio-evm/Cargo.lock` returns **nothing** — checked in CI.
- [ ] Anti-stub: green path proves a **live child stdio round-trip** (asserts on captured child stdout == golden;
      + the test-chosen-input case tracks the sent `(caller,nonce)`); **both** cases go red under the bypass mutant.
- [ ] No RPC used anywhere in the task.

## Review focus for Codex (brief-review, before CC implements)
- Is Gate A scoped tightly enough (no perp/verifier creep)?
- Is the frozen JSON schema complete + foot-gun-free (U256 hex, create vs call, storage map size bound)?
- Does the anti-stub fixture (keccak-derived slot) genuinely defeat a shadow-Rust backend at the **seam** level?
- Is the "no revm in probatio-evm lockfile" check the right isolation assertion?
