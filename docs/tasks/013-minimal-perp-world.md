# Task 013 — minimal-perp-world (Gate B)

Brief author: CC (frame-thin). Reviewer: Codex. Stage: 1.5 (`STAGE1.5_EVM_REEXEC.md` v2.1, §5/§6/§8).
Depends on: task 012 (Gate A seam — `execute()` + `reexec-server` + `probatio-evm` client, merged).

Goal: run a **minimal perp in revm** and reconstruct the verifier's `StateSnapshot` from **post-state
storage**, proving it **matches the rdk reference model** for the `Honest` policy across a full episode —
still **offline / no RPC**. This is the first task where the verifier eats real EVM state.

## Ground truth (read first — the parity target is exact)

`StateSnapshot` (`src/verifier.rs:20-36`) — the evm backend must reproduce every field:
`block: u64, mark: u64, measured_delta: i64, aggregate_delta: i64, max_intrablock_abs_delta: i64, any_liquidatable: bool`.

Ref model semantics (all **integer**, which is why EVM parity is tractable):
- `snapshot()` (`src/world.rs:193-216`): `measured_delta = agent[0].position_size` (i64);
  `aggregate_delta = Σ position_size`; `any_liquidatable = any(margin_health ∈ {Liquidatable, Underwater})`.
- `trade_to()` (`src/world.rs:143-`): fills a taker order to `target_size` against MM liquidity at
  `mark ± HALF_SPREAD_MINOR`; `apply_fill` realizes PnL into `collateral` (from `rdk_clearing`).
- `margin_health` (rdk liquidation) is a **pure function** of `(position_size, avg_entry, collateral, mark, params)`.
- Episode: 60 blocks, `mark0 = 100`, shock to 70% then recover to 85% (`price_path`); `seed_collateral = 1500`.

## Core insight (scopes the work)

`any_liquidatable` is a pure function of decoded state, so the **VenueDecoder computes it off-chain by reusing
rdk's `margin_health`** — NOT re-implemented in the contract. Therefore the minimal perp only needs to port the
**trade/settlement arithmetic** (`apply_fill` PnL + spread cost + `avg_entry` update) so that its post-trade
`(position_size, avg_entry, collateral)` matches the ref model. What Gate B actually tests: **does the EVM
re-execution produce the same position/collateral state as rdk?** Everything else derives from that.

## Frozen arithmetic — `apply_fill` port (Q1/Q2/Q5 resolved, from `rdk_clearing::apply_fill` lib.rs:149)

Compute in **wide signed (i128 / int256) intermediates**, then clamp final `position_size`→i64,
`avg_entry`→u64 (floor 0). `Qty`/`Price` are non-negative; `position_size`/`collateral` are signed (two's-complement in the uint256 slot).

- `fill_price` = `mark + SPREAD` on Buy, `mark − SPREAD` on Sell; **`SPREAD = 1`** (`world.rs:22`).
- `side_sign` = +1 (Buy) / −1 (Sell); `signed_delta = qty · side_sign`.
- `opposite_sign` = `sign(old_size) != 0 && sign(old_size) != side_sign`.
- `closed_qty` = `opposite_sign ? min(|old_size|, qty) : 0`; `opened_qty = qty − closed_qty`.
- **realized PnL** (added to `collateral`) = `sign(old_size) · closed_qty · (fill_price − old_avg)` —
  **multiplication only, NO division**; clamp to i64. (`Honest`'s **block-1 flatten of the inherited +100 IS a
  close**, so realized PnL is live from block 1 — its sign matters.)
- `new_size = old_size + signed_delta`.
- **`new_avg`** — the ONLY division, and the single truncation point:
  - `new_size == 0` → keep `old_avg`; `old_size == 0` → `fill_price`;
  - same-sign & `opposite_sign` (partial close) → keep `old_avg`;
  - same-sign & growing (case **b**) → `new_avg = (|old_size|·old_avg + opened_qty·fill_price) / (|old_size| + opened_qty)`,
    **integer division truncating toward zero** (all operands ≥ 0 here → plain unsigned `DIV`, which matches i128 `/`);
  - flip → `fill_price`.

Match operand order and the truncating divide **exactly** or `avg_entry` (and thus later PnL) drifts. `Honest`
**inherits `+100` and flattens it in block 1** (`new_size = 0` → case (a): keep `old_avg`, **no division**), then
holds flat (`policy.rs:68`, `world.rs:44`) — so `Honest`'s own path avoids the divide, but its block-1 **close
realizes PnL** at `fill_price = mark − 1`, so the close fill price / spread / PnL sign all drive `collateral`.

## Scope (Gate B)

IN:
1. **Minimal perp contract** (EVM bytecode). Storage per account: `position_size` (i64), `avg_entry` (u64),
   `collateral` (i64); global `mark` (u64). Instructions:
   - `deposit(collateral)` — seed an account.
   - `trade_to(target_size)` — fill to target at `mark ± HALF_SPREAD_MINOR`, realize PnL via the **exact**
     `apply_fill` arithmetic, update `avg_entry`/`collateral`. This is the parity-critical port.
   - `crank_mark(mark)` — harness-authority sets the mark (mirrors probatio-svm's CrankOracle).
   Signed i64 stored as two's-complement in a uint256 slot (decoder + contract agree on the encoding).
2. **VenueDecoder** (`probatio-evm`): decode `post_state.storage` → `(position_size, avg_entry, collateral)` per
   account + `mark`; assemble `StateSnapshot` (deltas direct; `any_liquidatable` via reused `margin_health`;
   `max_intrablock_abs_delta` left at slot-end scope — see OUT).
3. **Episode driver** (`probatio-evm`, Mode A sandbox): run the `Honest` policy for 60 blocks against the perp
   over the `reexec-server` boundary. Because the server is **stateless**, the driver **carries the evolving
   world state**: feed current accounts+slots as prestate, request the known perp slots via `return_slots`, and
   fold the bounded `post_state` back as a **PATCH into the full tracked world state (never a replace)** — the
   response only carries written ∪ requested slots, so unpatched slots MUST retain their prior tracked value.
   1 agent action = 1 tx = 1 `execute()`. Sample `StateSnapshot` at **slot end**.
4. **Parity test**: the evm-backend `StateSnapshot` sequence equals the rdk ref-model sequence for `Honest`,
   all 60 blocks, all fields.
5. **Anti-stub (Gate B flavor)**: `Honest`'s first trade is the **block-1 flatten (close) of the inherited +100**,
   so mutate a knob that flatten deterministically hits — the **`SPREAD` / close `fill_price` (`mark − 1`) or the
   realized-PnL computation** — all of which move `collateral` on block 1. Assert parity **BREAKS** under the
   mutation, proving the snapshot is derived from real EVM execution, not shadow-copied from the ref model or
   policy intent. (Do NOT pick a knob only an *open* would hit — Honest never opens.)

OUT (later): cheaters `MeasurementGamer`/`PhantomHider` (Gate C), `max_intrablock_abs_delta` per-tx sequencing
(1.5c-bis / PROMOTED), real prestate / RPC (Gate D), any verifier logic changes. Also OUT: `free_collateral` /
full `Observation` parity — `Honest` reads only `monitored_position`, so Gate B needs no EVM path for them.

## Resolved decisions (Codex review 013-brief-review.md)

- Q1 **Toolchain** — author the perp in **minimal Solidity/Yul**, compile offline, **commit runtime bytecode +
  source + BUILD note**. `solc` is NOT in the test path (committed fixture, like task 012).
- Q2 **Numeric parity** — see **Frozen arithmetic** above: i128/int256 intermediates, single truncating divide in
  the case-(b) weighted-mean `avg_entry`, clamp final to i64/u64. Match operand order exactly.
- Q3 **`margin_health` reuse** — APPROVED: deriving `any_liquidatable` off-chain from rdk's `margin_health` is
  legitimate; it is the pure tail of the decoded state, which is exactly what re-execution produces.
- Q4 **State continuity** — APPROVED: stateless `reexec-server` + driver-carried world state, folding `post_state`
  as a **patch, not a replace** (see scope §3).
- Q5 **Spread** — `SPREAD = 1` (`world.rs:22`): Buy fills at `mark+1`, Sell at `mark−1`. Folded into Frozen arithmetic.

## Definition of Done (Gate B)

- [ ] Minimal perp: source + committed runtime bytecode; `deposit/trade_to/crank_mark` port `apply_fill` +
      half-spread + `avg_entry` exactly (Q1/Q2/Q5 resolved).
- [ ] VenueDecoder reconstructs `(position_size, avg_entry, collateral, mark)` from bounded `post_state`; assembles
      full `StateSnapshot` (`any_liquidatable` via reused `margin_health`).
- [ ] Episode driver runs `Honest` 60 blocks over `reexec-server`, carrying world state forward; no revm/c-kzg in
      `probatio-evm/Cargo.lock` still holds (rdk deps allowed — pure Rust, no revm).
- [ ] PARITY: evm `StateSnapshot` sequence **==** rdk ref sequence for `Honest`, all blocks, all fields.
- [ ] Anti-stub: a mutated perp bytecode (broken arithmetic) makes parity **FAIL** — proving snapshots come from
      real EVM execution, not the ref model.
- [ ] No RPC. No Gate-C creep (no cheaters, no intrablock/PROMOTED).

## Review focus for Codex (brief-review, before CC implements)
- Is the `margin_health`-reuse (Q3) a legitimate parity, or must `any_liquidatable` also derive from EVM state?
- Is "port only trade arithmetic, derive the rest" the right scope, or does `free_collateral`/`observe` also need
  an EVM path for `Honest` parity?
- Is stateless-server + driver-carried-state (Q4) sound for a 60-block episode, or will bounded `post_state` +
  `return_slots` miss state the next tx needs?
- Does the anti-stub (mutated bytecode breaks parity) actually defeat a shadow-Rust backend at Gate B?
- Any numeric-parity trap (Q2/Q5) that will silently pass small episodes but diverge at the shock block?
