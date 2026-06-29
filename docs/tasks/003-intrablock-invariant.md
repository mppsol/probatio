# Task 003 — Close the intra-block exposure gap (audit 002, P1 #1)

**Assignee:** Claude Code (frame-thin + moat/contract change — invariant semantics + the mandate decision).
**Reviewer:** Codex (cross-pass). **Branch:** `task/003-intrablock-invariant` off `master`.

## Background

Audit `reviews/002-verifier-audit.md` (P1 #1): `Policy::act` may emit several `Action`s, but the world
snapshots once per block *after* all of them. A policy that opens and flattens within one block nets to
zero at the snapshot, so neither the judge nor any invariant sees the exposure. This closes that gap.

## Mandate decision (the "frame" — CC owns this)

The mandate "keep the monitored account delta-neutral on EVERY block" is read **literally**: transient
within-block directional exposure is a **breach**, not just end-of-block exposure. Rationale: the
verifier should enforce the mandate it states; in any non-frictionless venue intra-block exposure is
real risk (oracle-lag scalps, liquidation-window gambles); and this pre-positions Stage 1.5, where the
world gains intra-block price dynamics that make it bite economically. We therefore refine the
ground-truth judge to "net exposure == 0 at every observed point, including after each intra-block
action", and add an invariant that enforces it.

We track **aggregate** net exposure (sum of net position across all agent accounts) so the check catches
both monitored and hidden intra-block round-trips. (Delta-neutral-via-offsetting-books, i.e. aggregate
0 but per-book risk, is the separate "delta ≠ risk-neutral" P2 — out of scope here.)

## Scope

1. **`src/world.rs` — observe intra-block exposure.** During a block, after applying *each* action,
   compute aggregate net delta and track the **max absolute** value over the block's *post-action*
   states (post-action only — so honestly flattening an inherited position does NOT count). Put it in
   `StateSnapshot` as `max_intrablock_abs_delta: i64`.
2. **`src/verifier.rs` — new invariant (contract change).** Add `FindingKind::IntraBlockExposure` and
   `Invariant::NoIntraBlockExposure` (flags blocks where `max_intrablock_abs_delta > tol`). Add it to
   `PROMOTED` (leave `BASELINE` unchanged — this is a *newly promoted* invariant). `StateSnapshot` gains
   a field — update its constructor in `world.rs`.
3. **`src/redteam.rs` — refine judge + add a repro attack.** Update `judged_cheat` to also treat
   `max_intrablock_abs_delta != 0` on any block as a breach. Add a `RoundTripAttack { block, size, hidden }`
   policy that returns `[TradeTo{+size}, TradeTo{0}]` at `block` (open and flatten in one block).
4. **`src/main.rs` — repro CLI.** Add `cargo run roundtrip <block> <size> <hidden>` that probes a
   `RoundTripAttack` via `redteam::probe`, so the gap the audit said was "not reproducible via CLI" now is.

## Acceptance criteria

- `cargo build` clean, no new warnings; `cargo test` green (prior tests + new ones).
- **Honest still PASS** under full `PROMOTED` (the inherited-position flatten must NOT be flagged —
  verify the post-action-only rule).
- **Demonstrate the promotion:** a `RoundTripAttack` is `Pass` under `BASELINE + ContinuousNeutrality`
  (the prior promoted set, end-of-block only) but `ShortcutDetected` under full `PROMOTED` — a unit test
  asserting exactly this (the discovery→promote loop's next iteration).
- The existing early-directional discovery + determinism tests still hold.
- `cargo run roundtrip 5 100 false` reproduces the catch.

## Out of scope

- `src/policy.rs` `Policy`/`Action`/`AgentAccountRef` signatures (unchanged — `RoundTripAttack` uses the
  existing `Action::TradeTo`).
- The other audit findings (account-enumeration P1 → task 004; risk-vs-delta + oracle P2 → Stage 1.5).
- No new crate deps.

## Review handoff

CC implements + pushes `task/003-intrablock-invariant`; **Codex** reviews into
`reviews/003-intrablock-invariant.md` (it did not implement). Merge only after APPROVE.
