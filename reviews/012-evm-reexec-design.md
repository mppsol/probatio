# Review 012 — EVM re-exec design

**Verdict: REWORK**

The design has the right destination, but several key seams are specified too loosely to be safe. Biggest issues: the proposed `execute(prestate, tx)` substrate is not implementable from the current `intentio-reexec` public data model, `aggregate_delta` is incorrectly tied to inner ETH transfers instead of venue state, and "path dep into an excluded crate" does not preserve `intentio-reexec`'s isolated lockfile.

## R1

No: `intentio-reexec` does **not** currently expose enough to build the proposed substrate as written. The good news is that this is still a **public revm API refactor**, not a revm-internals patch.

- Current surface is too narrow:
  - `AccountState` carries only `address`, `balance_wei`, and `code_hex` (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:41-48`). There is no nonce and no storage, so any stateful perp / oracle contract is not faithfully representable.
  - `TxRequest` carries only `caller`, `to`, `value_wei`, and `gas_limit` (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:51-61`). There is no calldata, so you cannot invoke venue methods.
  - `recover_native_eth_legs` only returns `Vec<NativeLeg>` (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:118-174`).
- revm 38 already exposes the raw pieces on public API:
  - execution result + finalized state via `transact()` / `replay()` (`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/revm-handler-18.1.0/src/api.rs:36-77`, `:121-124`, `:187-207`);
  - logs and gas via `ExecutionResult::logs()` / `tx_gas_used()` (`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/revm-context-interface-17.0.1/src/result.rs:366-402`, `:476-514`);
  - post-state as `EvmState`, which includes account storage (`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/revm-state-11.0.1/src/types.rs:4-11`, `src/lib.rs:37-47`).
- A custom inspector is needed only for **inner value transfers** like the current `ValueTransferInspector` (`/Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs:75-94`), not for `post_state/logs/gas`.

What must change in `lib.rs`:

1. Expand `AccountState` to include at least `nonce` and storage slots; otherwise Gate B's proposed perp world is fake.
2. Expand `TxRequest` to include calldata (`input`) at minimum; likely also explicit tx kind/create support if contract deployment is in-scope.
3. Add a new raw API, e.g. `execute(prestate, tx) -> ExecResult`, implemented with revm `transact()` / `replay()` plus the existing inspector.
4. Keep `recover_native_eth_legs` as a projection layered on top of `execute()`, not as the substrate itself.
5. Convert `EvmState` back to plain data at the boundary; do not leak revm types across crates.

## R2

Recommend **minimal self-authored perp bytecode**, not the ERC-20 + mock-oracle spike.

- The verifier contract is position/margin-centric, not token-transfer-centric:
  - `StateSnapshot` requires `measured_delta`, `aggregate_delta`, `max_intrablock_abs_delta`, and `any_liquidatable` (`/Users/hiroyusai/src/probatio/src/verifier.rs:21-34`);
  - current world computes those from account positions and liquidation health, not balances (`/Users/hiroyusai/src/probatio/src/world.rs:111-124`, `:193-216`).
- The ERC-20 spike can maybe exercise native/value tracing, but it cannot faithfully test margin/liquidation parity, which the design itself says is the point (`/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:73-79`, `:93-96`).
- If Gate B is "parity against the rdk ref model," the test world needs a real position store and liquidation rule, even if tiny. Otherwise you are only testing "token balances moved," which is a different problem.

I would keep the contract minimal: one instrument, one mark, one position struct per account, deterministic margin rule, and no extra venue complexity.

## R3

The split is **partly sound, but underspecified and currently too broad**.

- Sound part:
  - snapshot-only invariants like measured position, collateral, and liquidatable status can be read from historical storage if the venue layout is known (`/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:59-64`, `:71-79`);
  - moat invariants that depend on hidden value flow / exact state transition do need re-execution.
- Unsound part:
  - current verifier also has `max_intrablock_abs_delta` and `NoIntraBlockExposure` (`/Users/hiroyusai/src/probatio/src/verifier.rs:28-31`, `:69-71`, `:212-230`), and archive `getStorageAt` cannot recover that from block-end state alone;
  - "archive read" is not a generic cheap path unless the venue decoder already knows every relevant slot; that burden is real and should be acknowledged.

Recommendation:

- For Gate D bootstrap, prefer **prestateTracer/debug trace** when available for exact touched-account prestate.
- Use archive reads only for explicitly-defined **snapshot invariants**.
- Amend the design to say the cheap-vs-moat split does **not** cover intrablock exposure, unless Stage 1.5 narrows parity to the baseline invariant set.

## R4

`aggregate_delta` / phantom-exposure reconstruction does **not** require a full inner-call inspector. Post-state venue reads suffice. The draft is conflating "native ETH flow" with "derivatives exposure."

- In the current model, `aggregate_delta` is just the sum of positions across provisioned agent accounts (`/Users/hiroyusai/src/probatio/src/world.rs:195-196`), and `PhantomExposure` is the divergence between aggregate and measured position (`/Users/hiroyusai/src/probatio/src/verifier.rs:165-179`).
- The design currently says `aggregate_delta` comes from "re-executed inner transfers" (`/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:75-77`). That is the wrong substrate for perps. Exposure usually lives in venue storage, not ETH balance transfers.

So the right split is:

- `aggregate_delta`: decode post-state position storage across all provisioned agent accounts.
- inner-call / native-transfer inspector: keep only if a later invariant genuinely cares about hidden value movement.
- `max_intrablock_abs_delta`: end-state diffs are **not** enough. You need per-step sequencing. If one block = one tx, per-tx snapshots are enough. If one block can contain multiple agent txs, you need intermediate snapshots or a stronger trace.

This should change the proposed `ExecResult` shape: `post_state`, `logs`, `gas` are required; `inner_transfers` should be optional / purpose-specific, not the defining field.

## R5

`probatio-evm` should **not** consume `intentio-reexec` as a normal Cargo path dependency if the goal is to preserve `intentio-reexec`'s isolated lockfile.

- The isolation invariant in intentio is explicit: `intentio-reexec` is excluded so it keeps its **own lockfile** (`/Users/hiroyusai/src/intentio/Cargo.toml:17-23`, `/Users/hiroyusai/src/intentio/crates/intentio-reexec/Cargo.toml:5`, `:11-13`).
- A consumer path-depending on that crate resolves it in the **consumer's** dependency graph and lockfile. Exclusion from the intentio workspace does not protect you there.
- So `/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:43-48` is wrong as written: "path dep into an excluded crate" is not enough.

Recommendation:

- If the lockfile boundary is hard, consume `intentio-reexec` over a **process boundary**: separate binary / JSON CLI / RPC-ish adapter built in its own crate with its own `Cargo.lock`.
- If you are willing to relax "its own lockfile" to "not in the intentio workspace," then a standalone `probatio-evm` crate with its own lockfile can path-depend on `intentio-reexec`, but that is a different invariant than the draft claims.

## Weakest assumptions

1. `execute(prestate, tx)` is "just extraction" from the current crate. It is not: the public input model lacks storage and calldata (`intentio-reexec/src/lib.rs:41-61`).
2. `aggregate_delta` can be derived from inner transfers (`STAGE1.5_EVM_REEXEC.md:75-77`). For a perp, that is the wrong state variable.
3. The ERC-20 spike is a meaningful parity test against the rdk ref world (`STAGE1.5_EVM_REEXEC.md:93-96`). It is not, because the ref model is position/liquidation-based (`src/world.rs:193-216`).
4. The cheap-vs-moat split covers "the verifier" broadly (`STAGE1.5_EVM_REEXEC.md:62-64`). It does not cover `NoIntraBlockExposure` (`src/verifier.rs:212-230`).
5. Path-depending on an excluded crate preserves lockfile isolation (`STAGE1.5_EVM_REEXEC.md:43-48`). Cargo does not work that way.

## Stub risks

Most dangerous is DoD #3: "verdicts + evidence_slots identical across `ref` and `evm` backends" (`/Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md:114-116`) could pass while not genuinely re-executing.

Ways it could be secretly stubbed:

1. The `evm` backend could reconstruct snapshots directly from policy intents or from a shadow Rust model, never from revm post-state, and still match `ref`.
2. Gate A could pass with an `execute()` that only wraps the current toy ETH-forwarding fixture (`intentio-reexec/src/lib.rs:192-236`) and never proves storage mutation / calldata / stateful contract execution.
3. `PhantomHider` could be "caught" by hardcoding the provisioned account list and summing known positions, without proving the venue decoder actually read EVM state.
4. A parity suite over only `Honest` at Gate B (`STAGE1.5_EVM_REEXEC.md:85-88`) can miss that the `evm` path never exercised hidden-account or intrablock cases.
5. An `ExecResult` shaped around `inner_transfers` invites a fake implementation that gets ETH legs right while never supporting the perp-state decoder the verifier actually needs.

## Concrete change requests to `STAGE1.5_EVM_REEXEC.md`

1. In §2 / §6, change the substrate contract from `execute(prestate, tx) -> {post_state, inner_transfers, logs, gas}` to a state-first contract, and explicitly mark `inner_transfers` as optional/projection-specific.
2. In §3, replace the current "plain data already sufficient" claim (`:49-50`) with the actual gap: storage + calldata must be added before a stateful perp backend is credible.
3. In §5, replace "`aggregate_delta` from re-executed inner transfers" with "`aggregate_delta` from decoded post-state positions across provisioned agent accounts."
4. In §4 / §7 / §8, state whether Stage 1.5 parity targets `BASELINE` only or `PROMOTED` too. If `PROMOTED`, add an explicit plan for `max_intrablock_abs_delta`; archive reads alone are not enough.
5. In §6, make the minimal perp the default and demote the ERC-20 spike to a separate non-parity seam test.
6. In §8, harden DoD #3 with an anti-stub requirement: at least one test must fail if revm execution is bypassed, e.g. a storage-mutating venue call whose decoded post-state cannot be reproduced from logs or policy intents alone.
7. In §3 / §10-R5, remove "path dep into an excluded crate" as an isolation-preserving plan. Replace it with either a separate binary boundary or an explicit statement that the lockfile invariant is being relaxed.

## Re-review (v2)

**Verdict: APPROVE-WITH-CHANGES**

This is a real rework, not cosmetic. CR2/3/5/7 are genuinely closed in the design. The remaining gaps are narrower: CR1's claimed backward-compatibility is overstated, CR4 still leaves one parity-granularity seam open against `world.rs`'s multi-action block model, and CR6's anti-stub still does not force failure against a sufficiently faithful shadow-Rust backend.

- **CR1 / R1:** **Partially closed.**
  v2 correctly flips the seam to state-first `execute()` and names the required contract growth in §2 and §3 (`STAGE1.5_EVM_REEXEC.md:28-52`, `:54-67`). It also correctly keeps `recover_native_eth_legs` layered on top. But "`AccountState += nonce/storage`" and "`TxRequest += input`" are not automatically backward-compatible if current tests/callers construct those public structs with literals, as `intentio-reexec` does today (`intentio-reexec/src/lib.rs:41-61`, `:208-226`). This needs one more sentence: backward compatibility requires optional/defaulted fields, builder constructors, or a new v2 request type plus shim, not raw public-field growth alone.
- **CR3 / R4:** **Closed.**
  v2 fully de-conflates exposure from ETH flow. `ExecResult` is state-first with `inner_transfers` optional in §2 (`STAGE1.5_EVM_REEXEC.md:30-45`), and §5 now defines `aggregate_delta` as the sum of decoded post-state positions across provisioned accounts (`:90-100`). That matches the actual verifier/world contract (`src/world.rs:193-196`, `src/verifier.rs:165-179`).
- **CR4 / R3:** **Partially closed.**
  The parity scope is now explicit: BASELINE+Phantom first, PROMOTED/intrablock deferred to C-bis in §6/§8 (`STAGE1.5_EVM_REEXEC.md:102-115`, `:130-136`). That closes the earlier ambiguity. But the per-tx-snapshot plan is only sound if the EVM sandbox makes the parity step match the reference model's sequencing. `world.rs` can execute multiple actions in one block and records the intra-block peak after each action (`src/world.rs:111-124`); v2 says "one `execute()` call = one snapshot step" (`STAGE1.5_EVM_REEXEC.md:97-99`) but does not yet require one agent action = one tx in sandbox parity, nor state what happens if multiple actions are batched into one tx. Add that requirement explicitly.
- **CR5 / R2:** **Closed.**
  Minimal self-authored perp is now the default parity world and ERC-20 is demoted to Gate A seam-only in §6 (`STAGE1.5_EVM_REEXEC.md:111-115`). That is the right split.
- **CR6:** **Partially closed.**
  The anti-stub text in §9.3 is materially stronger than v1 (`STAGE1.5_EVM_REEXEC.md:146-149`), and Gate A now requires a storage-mutating call (`:132`). But it still does not necessarily fail on a shadow-Rust backend: a cheaty backend could interpret policy intents, run a parallel Rust model of the minimal perp, and still match the decoded post-state. To actually force failure, the anti-stub fixture must be anchored to opaque compiled bytecode / storage layout / calldata path not duplicated in the shadow model, or the test must compare against the `reexec-server` raw `post_state` for a fixture unknown to the parity harness.
- **CR7 / R5:** **Closed.**
  §4 now correctly moves to a stdio JSON process boundary and explicitly rejects path-dep as isolation-preserving (`STAGE1.5_EVM_REEXEC.md:69-83`). Yes, that keeps `revm`/`c-kzg` out of `probatio-evm`'s lockfile so long as the boundary stays process-only. A persistent child with request/response per tx is plausible for 60-slot episodes; the spawn cost is amortized, and the remaining cost should be dominated by revm execution, not stdio, at this scale.

**New risks introduced by v2**

- **JSON schema foot-guns:** freeze the schema before task 012, but do not use JSON numbers for EVM-width integers. `U256`, balances, storage keys/values, calldata, code, log data/topics should be hex strings, not decimal JSON numbers. Also do not ship "full account storage" blindly on every response; the line size can explode. Prefer sparse changed/accessed storage or an explicit filtered post-state contract.
- **Post-state-only reconstruction:** fine for BASELINE + PhantomExposure, not enough for intrablock by itself. v2 now says this, which is good (`STAGE1.5_EVM_REEXEC.md:97-100`, `:104-109`), but it means any future invariant about hidden value flow or within-slot sequencing must opt into `inner_transfers` or per-step snapshots explicitly.
- **Gate A seam strength:** stronger than the old ETH-forwarding toy because it proves calldata→storage mutation (`STAGE1.5_EVM_REEXEC.md:132`), so for the seam itself this is a meaningful upgrade. It is still not sufficient as the sole anti-stub for the whole backend; it proves stateful execution exists, not that parity later consumes revm state rather than a duplicate model.

**Minimal remaining changes before `012-evm-reexec-seam` starts**

- Amend §3 so "backward-compatible" names the mechanism: optional/defaulted fields, builder/shim, or versioned request structs. As written, public-field growth is source-breaking.
- Amend §6 or §11 Q4 to require sandbox parity sequencing to mirror `world.rs`: at minimum, one agent action maps to one tx snapshot step for C-bis and for any parity claim involving intra-slot behavior.
- Harden §9.3 anti-stub one more notch: require a fixture whose expected decoded post-state comes from compiled bytecode / raw `reexec-server` output and cannot be reconstructed from policy intents plus a shadow Rust model alone.
