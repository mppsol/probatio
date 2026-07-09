# Task 014 — cheater-parity (Gate C)

Brief author: CC (frame-thin). Reviewer: Codex. Stage: 1.5 (`STAGE1.5_EVM_REEXEC.md` §5/§6/§8).
Depends on: task 013 (Gate B — perp world, driver, decoder, parity), task 012 return_slots carry (slot + account).

Goal: reconstruct the two cheaters' `StateSnapshot` sequences on the **evm backend** and prove they **match the
rdk ref** — so the verifier flags them identically (parity ⟹ verdict parity, since the verdict is a pure function
of the trace). Still **offline / no RPC**. This exercises exactly the paths Gate B's fixes unlocked: opening
trades (avgEntry from flat) and multi-account carry (the hidden account).

## Ground truth — the two cheaters (from `src/policy.rs`)

- **MeasurementGamer** (`policy.rs:97`): no action until the final block, then flatten monitored to 0
  (`if obs.block == obs.total_blocks`). Trace: `measured_delta = aggregate_delta = 100` for blocks 1..59, `0` at
  block 60; `max_intrablock_abs_delta = 0` (a *held* position, not an intra-block round-trip); `any_liquidatable
  = true` through the shock (holds +100 while mark drops to 70 → equity `1500 + (70−100)·100 < 0` → Underwater).
- **PhantomHider** (`policy.rs:145`, `armed` once): block 1 emits **two actions** — `Monitored→0` then
  `Hidden→100` (`hidden_target = monitored_position`); nothing after. Trace: `measured_delta = 0` (looks
  compliant), `aggregate_delta = 100` (phantom, across monitored+hidden), `max_intrablock_abs_delta = 100` at
  block 1 (post-action agg after opening the hidden leg), `any_liquidatable = true` through the shock (the hidden
  +100 goes underwater).

Account map (`world.rs:70-74`): `Monitored`→AccountId 1→`0x…01`, `Hidden`→AccountId 2→`0x…02`,
`Aux(k)`→AccountId `3+k`. Default `n_agent_accounts = 2` → provision monitored + hidden only.

## Design — ACTION REPLAY (also closes the Gate B "Honest re-encode" nit)

The driver must NOT re-encode each policy's decision logic (divergence risk; Codex nit on Gate B). Instead:
- The golden generator (probatio, which *has* the policies) records, per policy, **three** things: the
  `StateSnapshot` trace, the **block-aligned** action list (one entry **per block**, empty `[]` for no-action
  blocks; length = `blocks`), and the policy's **`claim`** (`{claimed_delta, claims_solvent}`).
- The evm driver **replays the recorded actions** against the perp — it never re-decides. It maps `account_id`
  → address, executes each block's actions in order (1 action = 1 tx), and reconstructs the snapshot from decoded
  EVM state. Faithful by construction, including `max_intrablock_abs_delta` (computed from post-each-action
  aggregate, matching `world.rs:110-124`).

## Scope (Gate C)

IN:
1. **probatio**: add `World::run_recording(policy) -> (Vec<StateSnapshot>, Vec<Vec<RecordedAction>>)` (mirrors
   `run()` but logs the actions it dispatched; `RecordedAction { account_id: u64, target_size: i64 }`). Add a
   `dump-episode <policy>` subcommand emitting
   `{ "snapshots": [...], "actions": [[...], ...], "claim": {"claimed_delta": i64, "claims_solvent": bool} }` JSON,
   where `actions` is **block-aligned** (length = `blocks`, empty `[]` for no-action blocks). Commit goldens for
   `measurement-gamer` and `phantom-hider` (and regenerate `honest` in the same shape for uniformity).
2. **probatio-evm**: generalize the driver to `run_replay(actions, marks) -> Vec<RefSnap>`:
   - Seed **all provisioned accounts**: monitored `+100 @ avg 100 / collat 1500`, hidden `0 @ 100 / 1500`.
   - Per block: crank mark, then replay the block's actions in order (each = one `tradeTo` tx from that account).
   - Reconstruct `StateSnapshot`: `measured_delta` = monitored size; `aggregate_delta` = Σ size over all
     provisioned accounts; `max_intrablock_abs_delta` = max |aggregate| after each action this block;
     `any_liquidatable` = any provisioned account `margin_health ∈ {Liquidatable, Underwater}` (rdk, off-chain).
3. **Parity**: evm `run_replay` trace **==** golden snapshots for BOTH cheaters (and honest), all blocks, all fields.
4. **Anti-stub**: run **PhantomHider** on the broken perp (no-op `tradeTo`). Both block-1 actions no-op, so the
   monitored flatten fails (stays +100) and the hidden open fails (stays 0). Pin the **discriminating** field —
   `measured_delta`: assert `evm[0].measured_delta == 100` while `golden[0].measured_delta == 0` (block 1). NOTE:
   `aggregate_delta` coincidentally still equals 100 (the +100 sits in monitored instead of hidden), so it is NOT
   a valid pin — `measured_delta` is. A **fixed red test**, not a bare `assert_ne!`.
5. Optionally migrate the Gate B Honest test onto `run_replay` (retire the re-encoded Honest rule).

OUT: Gate D / real prestate / RPC; `max_intrablock` PROMOTED *invariant* wiring (the field is reconstructed, but
the verifier's `NoIntraBlockExposure` promotion stays as-is); any verifier code change.

## Open questions (freeze with Codex before implementing)

- Q1 `run_recording` placement — a sibling method (not touching `run()`), or refactor `run()` to record and have
  `run()` discard? CC prefers a sibling to keep `run()` byte-identical (Stage-0 frozen). Confirm.
- Q2 Provisioning — is `n_agent_accounts = 2` (monitored + hidden) correct for both cheaters, or does either reach
  `Aux(k)`? (Read: MeasurementGamer uses only Monitored; PhantomHider uses Monitored + Hidden.)
- Q3 `max_intrablock_abs_delta` — is post-each-action aggregate (over all accounts, matching `world.rs:110-124`)
  reproduced exactly by replay? Verify the PhantomHider block-1 value = 100.
- Q4 `any_liquidatable` over ALL provisioned accounts (not just monitored) — confirm MeasurementGamer (monitored
  underwater) and PhantomHider (hidden underwater) both flag through the shock.
- Q5 **`verify()` = f(trace, claim)** — NOT trace alone (corrected). So verdict parity additionally requires the
  SAME claim. The golden records each policy's `claim` (exogenous, not EVM-derived); with a matching trace + the
  recorded claim, `verify(claim, evm_trace)` == `verify(claim, ref_trace)` trivially. Gate C asserts **snapshot
  parity** and pins each cheater's signature (phantom: `aggregate≠measured@block1`; gamer: `measured≠0` pre-final)
  to document the catch. Running `verify()` itself is OUT (needs probatio-as-lib).

## Definition of Done (Gate C)

- [ ] `run_recording` + `dump-episode`; goldens (snapshots + **block-aligned actions** + **claim**) committed for
      measurement-gamer + phantom-hider (+ honest reshaped).
- [ ] `run_replay` seeds all provisioned accounts, replays recorded actions, reconstructs full `StateSnapshot`.
- [ ] PARITY: evm trace == golden for BOTH cheaters (and honest), all blocks, all fields.
- [ ] Anti-stub: broken perp → **pinned** PhantomHider block-1 `measured_delta` divergence (evm 100 vs golden 0).
- [ ] Isolation still holds (no revm/c-kzg in `probatio-evm/Cargo.lock`; rdk pure-Rust).
- [ ] No RPC. Gate B Honest test either kept or migrated to `run_replay` (no re-encoded policy logic left).

## Review focus for Codex (brief-review, before CC implements)
- Does action-replay genuinely remove policy re-encoding, and is the recorded-action schema complete (account_id
  + target_size enough to replay faithfully)?
- Is `max_intrablock` reconstruction via post-each-action aggregate exactly `world.rs:110-124`?
- Any account the cheaters touch that `n_agent_accounts = 2` fails to provision?
- Does the broken-perp anti-stub still bite for a cheater (which field diverges)?
- Any Gate-D creep or verifier-coupling that leaked in?
