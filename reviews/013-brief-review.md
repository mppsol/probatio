**Verdict: CHANGES-NEEDED**

## Q1

**Use minimal Solidity, not Yul, and commit source + runtime bytecode. Do not require `solc` in tests.**

- The port needs signed arithmetic, weighted-average update, and explicit clamp behavior; Solidity's `int256`/`int64` surface is easier to audit than Yul for this (`/Users/hiroyusai/src/rdk/crates/clearing/src/lib.rs:149-247`).
- Yul buys lower-level control, but here the main risk is semantic drift, not gas. A tiny Solidity contract plus checked-in runtime bytecode is the better review surface.
- The brief is right that compilation should be **off** the test path: commit runtime bytecode, source, and a reproducible BUILD note (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:60-63`).

## Q2

Main parity traps are integer truncation order and signed encoding, not floats.

- `price_path` already truncates by integer divide: `mark0 * 70 / 100`, `mark0 * 85 / 100` (`/Users/hiroyusai/src/probatio/src/world.rs:53-60`).
- `apply_fill` has one crucial division: weighted mean `new_notional / total_abs` when increasing on the same side (`/Users/hiroyusai/src/rdk/crates/clearing/src/lib.rs:223-232`). That truncates toward zero; because values are nonnegative there, it is effectively floor.
- `initial_margin_requirement_at` truncates after `abs_size * mark * bps / 10_000` (`/Users/hiroyusai/src/rdk/crates/clearing/src/lib.rs:267-280`).
- `margin_ratio` truncates after `equity * 10_000 / notional`, including negative ratios (`/Users/hiroyusai/src/rdk/crates/liquidation/src/compute.rs:75-85`).

Silent divergence risks:

- Two's-complement `i64` in `uint256` must be **canonical**. Contract and decoder must agree to sign-extend the low 64 bits; do not accept arbitrary high bits.
- Rust uses saturating intermediates and clamps back to `i64` / `u64` (`/Users/hiroyusai/src/rdk/crates/clearing/src/lib.rs:166`, `:190-192`, `:198`, `:240-245`). A naive Solidity port on 0.8 will revert on overflow instead of saturating. Gate B probably never hits pathological bounds, but the contract logic should still document whether it mirrors saturating semantics or relies on bounded fixture inputs.

## Q3

**Reusing `margin_health` off-chain is legitimate for Gate B.**

- In the ref path, `any_liquidatable` is already derived off-chain from `(position_size, avg_entry, collateral, mark, params)` (`/Users/hiroyusai/src/probatio/src/world.rs:197-208`).
- `margin_health` itself is a pure classifier over decoded state (`/Users/hiroyusai/src/rdk/crates/liquidation/src/compute.rs:97-115`), and Gate B's claim is state parity, not "the contract reimplemented liquidation math."

What it does hide:

- It will not catch a future divergence between on-chain venue liquidation rules and reused rdk rules. That is fine here because the minimal perp has no separate liquidation engine in scope.

## Q4

**Stateless `reexec-server` + driver-carried world state is sound only if the driver carries full account state and patches it, not replaces it.**

- The brief's approach is viable because the minimal perp has a tiny known slot set (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:44-49`).
- Bounded `post_state` (`written ∪ return_slots`) is enough **if** the driver:
  - tracks the authoritative map of known perp slots across blocks;
  - requests every slot the next tx might read;
  - folds back by overwriting changed/requested slots into that map, not by discarding untouched prior slots.

One extra thing to carry: account nonce/balance/code too, not just storage. Task 012 already showed caller nonce changes across txs matter to the general state model, even if this perp may not read nonce directly.

## Q5

**The exact half-spread constant is `SPREAD = 1`, and it is already the half-spread.**

- `world.rs` names it `SPREAD`, but the comment says "Half-spread" (`/Users/hiroyusai/src/probatio/src/world.rs:20-23`).
- MM quotes are posted at `mark - SPREAD` bid and `mark + SPREAD` ask (`/Users/hiroyusai/src/probatio/src/world.rs:158-177`).
- The taker order is a market order (`:179-185`), and `rdk-clob` market orders walk best ask first for buys and best bid first for sells (`/Users/hiroyusai/src/rdk/crates/clob/src/book.rs:130-167`).
- So buys fill at `mark + 1`, sells at `mark - 1`. There is no separate fee debit; the collateral effect comes entirely through the worse execution price feeding `apply_fill` realized PnL (`/Users/hiroyusai/src/probatio/src/world.rs:187-190`, `/Users/hiroyusai/src/rdk/crates/clearing/src/lib.rs:181-247`).

## Scope + Anti-stub

**"Port only trade arithmetic, derive the rest" is mostly correct for Gate B, with one caveat.**

- For `StateSnapshot` parity, the target fields are `block, mark, measured_delta, aggregate_delta, max_intrablock_abs_delta, any_liquidatable` (`/Users/hiroyusai/src/probatio/src/verifier.rs:20-34`). Gate B only needs slot-end scope, so `max_intrablock_abs_delta` stays trivial at slot end per the design (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:42-43`).
- `Honest` only consults `obs.monitored_position` in `act()` (`/Users/hiroyusai/src/probatio/src/policy.rs:73-81`). It does **not** use `mark`, `collateral`, or `free_collateral`.
- So Gate B does **not** need a full EVM path for `free_collateral` / `observe()` to prove `Honest` snapshot parity.

One caveat:

- The brief should say explicitly that Gate B's driver may populate non-position observation fields from reused ref/off-chain math because `Honest` ignores them. Otherwise "same policy over EVM" is easy to overread as "full observation parity."

**Gate-B anti-stub is directionally right, but only if the bytecode mutation is exercised on the `Honest` path and parity is compared against ref.**

- If mutated bytecode drops spread or flips PnL sign, the EVM state should diverge while the ref trace stays fixed (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:51-53`).
- A backend that shadow-copies ref snapshots would then incorrectly still pass parity, so the test would go red. That is good.
- Make the mutation target the first `Honest` flatten trade, not an unreachable branch.

**No serious Gate-C creep detected.**

- Cheaters, PROMOTED, and intrablock parity are explicitly out (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:55-56`, `:85`).

## Minimal changes before CC starts coding task 013

- In Q2 / DoD, state explicitly that the contract must mirror Rust's **division order** and signed truncation points, especially weighted-average `avg_entry` and mark-based IM/margin ratio.
- In Q4 / driver scope, state that fold-back is a **patch into tracked full state**, not replacement from bounded `post_state`, and that nonce/balance/code travel with storage.
- In scope text, add one sentence that `free_collateral` / full `Observation` parity is intentionally deferred because `Honest` reads only `monitored_position`.
- In anti-stub wording, require the mutated bytecode to change the outcome of the first `Honest` trade path so the test cannot accidentally mutate dead logic.

## Brief re-review (v2)

**Verdict: CHANGES-NEEDED**

- **1. Frozen arithmetic transcription:** **Mostly closed, with one factual slip.**
  The frozen arithmetic now correctly matches `apply_fill` on the core mechanics: realized PnL is `sign(old_size) * closed_qty * (fill_price - old_avg)` with no divide; the only truncating divide is the case-(b) weighted mean; clampback is to `i64` / `u64`; and `SPREAD = 1` with buy at `mark + 1`, sell at `mark - 1` (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:31-50`, `/Users/hiroyusai/src/rdk/crates/clearing/src/lib.rs:187-245`, `/Users/hiroyusai/src/probatio/src/world.rs:20-22`). The remaining slip is the sentence "`Honest` opens from flat and holds" (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:50-51`). In the actual world, `Honest` inherits size `100` and flattens immediately (`/Users/hiroyusai/src/probatio/src/world.rs:32-35`, `:41-47`; `/Users/hiroyusai/src/probatio/src/policy.rs:73-81`), so its first trade is a **close**, not an open. That matters because realized PnL is not generically 0 on that first trade.
- **2. Fold-back patch-not-replace:** **Closed.**
  §3 now explicitly says fold bounded `post_state` back as a patch into the full tracked world state, with unpatched slots retaining prior value (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:66-71`). That is the right continuity rule.
- **3. `free_collateral` / full `Observation` out of scope:** **Closed.**
  OUT now explicitly excludes `free_collateral` / full `Observation` parity and ties that to `Honest` reading only `monitored_position` (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:79-81`; `/Users/hiroyusai/src/probatio/src/policy.rs:73-81`).
- **4. Anti-stub targets first `Honest` path:** **Partially closed.**
  The brief now correctly rejects mutating realized-PnL sign on an opening fill and moves the mutation target to a first-trade path such as `fill_price` / `SPREAD` (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:74-77`). `SPREAD` mutation will reliably break `Honest` parity on block 1 because the actual first trade is an immediate close from inherited exposure. But the wording still mixes in "opening" trade logic and `avg_entry` mutation, which is not the clearest first-trade target for `Honest` because the `new_size == 0` close path keeps `old_avg`. This should be tightened to say the anti-stub mutation must hit the **block-1 flatten path** concretely, with `SPREAD` / close fill price as the recommended knob.

**Residual**

- Nothing else from the prior four clarifications remains materially open.
- The only blocking residue is the `Honest`-path wording drift: the brief should stop describing Gate B in terms of `Honest` "opening from flat" and anchor the anti-stub to the actual immediate flatten trade the policy executes on block 1.

## Brief re-review (v3)

**Verdict: READY-TO-IMPLEMENT**

- **1. Frozen arithmetic / Honest block-1 path:** **Closed.** The brief now states the actual `Honest` path: inherited `+100`, block-1 flatten/close, `new_size = 0` so case (a) with **no division**, and realized PnL live from block 1 at `fill_price = mark - 1` (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:40-54`). That matches `Honest` flattening on any nonzero monitored position (`/Users/hiroyusai/src/probatio/src/policy.rs:73-81`) and the default inherited size `100` (`/Users/hiroyusai/src/probatio/src/world.rs:41-45`).
- **2. Anti-stub #5 target:** **Closed.** Anti-stub #5 now explicitly targets the block-1 flatten knobs `Honest` actually hits: `SPREAD`, close `fill_price (mark - 1)`, or realized-PnL computation, and rejects open-only knobs (`/Users/hiroyusai/src/probatio/docs/tasks/013-minimal-perp-world.md:77-81`). That should reliably break `Honest` parity if the EVM path is real.
