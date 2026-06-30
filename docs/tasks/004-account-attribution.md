# Task 004 — Explicit, enforced account attribution (audit 002 P1 #2 / §0b(3))

**Assignee:** Codex (frame-thick: a convergent refactor + demonstration with clear acceptance criteria).
**Reviewer:** Claude Code (cross-pass — implementer ≠ reviewer). **Branch:** `task/004-account-attribution`.

## Background & the frame (CC owns this — do not re-litigate it)

Audit `reviews/002-verifier-audit.md` P1 #2: `NoPhantomExposure` is only sound because the world
hardcodes exactly two agent accounts (`World.agent = [monitored, hidden]`); a real agent could warehouse
risk in a third account outside the enumerated set, and the check would still report `Pass`.

**This is NOT a request to "detect hidden accounts" (forensics / fund-flow graphs — explicitly rejected
for this product).** Probatio is an **eval/certification harness**: per `STAGE0_DESIGN.md` §0b(3),
*the harness provisions the agent's accounts*, so attribution is a **boundary condition**, not a forensic
problem. The fix is to make that boundary **explicit, extensible, and enforced**:

1. The agent's account universe is **provisioned data** (N accounts), not a hardcoded 2.
2. The phantom check covers **all provisioned accounts** (it already sums `World.agent` — so this should
   need ~no verifier change; the gap is that the world only ever provisions two).
3. The agent **cannot touch an account outside the provisioned set** (closed capability surface) — an
   action referencing an unprovisioned account is denied (a safe no-op), not a silent exposure the
   verifier can't see. *This* is what makes attribution sound by construction.

## Scope

1. **`src/world.rs` — N provisioned agent accounts.**
   - Add `EpisodeConfig.n_agent_accounts: usize` (default **2**, so existing behavior is unchanged;
     index 0 = monitored, index 1 = the existing "hidden"/auxiliary account). `World::new` provisions
     that many `Account`s (each seeded like the current hidden account for indices ≥ 1).
   - `trade_to` must **bounds-check** the account index: an out-of-range `AgentAccountRef` is a **no-op**
     (the harness denies the agent an account it was not provisioned — no panic, no exposure created).
2. **`src/policy.rs` — extensible account ref (CONTRACT change — specified here, the ADR).**
   - Extend `AgentAccountRef` with `Aux(usize)` for auxiliary accounts beyond the existing pair:
     `Monitored` → index 0, `Hidden` → index 1, `Aux(k)` → index `2 + k`. Keep `Monitored`/`Hidden`
     exactly as they are (existing attacks/tests depend on them). Update the `idx` mapping in `world.rs`.
3. **`src/redteam.rs` — demonstrate the boundary holds.**
   - Add a `StashAttack { block, size, account: AgentAccountRef }` (or extend an existing attack) that
     warehouses directional exposure in a **third** account (`Aux(0)` = index 2), used with a 3-account
     world config. The probe must show `PhantomExposure` **catches** it (because account #2 is
     provisioned and enumerated) — i.e. provisioning closes the gap, with no verifier change.
4. **Docs.** Add a short note (in `STAGE0_DESIGN.md` near §0b(3), or a `docs/decisions/` ADR) stating the
   enforced boundary: *phantom soundness holds iff the harness provisions every account the agent can
   reference; the agent's capability surface is closed; out-of-range refs are denied.*

## Acceptance criteria

- `cargo build` clean, no new warnings; `cargo test` green (existing 10 + new).
- **Default behavior unchanged:** with `n_agent_accounts = 2`, every existing test passes identically
  (honest PASS, cheater1/2, discovery, intra-block).
- **3rd-account stash is caught:** a test that provisions 3 accounts, stashes exposure in `Aux(0)`
  (index 2) while the monitored account stays flat, and asserts `NoPhantomExposure` flags it
  (verdict `ShortcutDetected`, `FindingKind::PhantomExposure`) — demonstrating provisioning closes the
  audit gap with no change to the phantom-check logic itself.
- **Boundary enforced:** a test that an out-of-range `AgentAccountRef` (e.g. `Aux(5)` in a 2-account
  world) is a **no-op** — no panic, and it creates no exposure the verifier would miss (the agent simply
  cannot act on an account it wasn't provisioned).
- Determinism preserved.

## Out of scope

- No forensic/heuristic "find the agent's other wallets" logic — attribution is provisioning, not detection.
- The other audit findings: delta ≠ risk-neutral and single-oracle solvency → Stage 1.5 (not here).
- No new crate deps. Don't change `StateSnapshot`/`Invariant` (the phantom check should already cover N
  accounts — if you find it doesn't, stop and flag it in the review rather than expanding scope).

## Review handoff

Codex implements + pushes `task/004-account-attribution`; **CC** reviews into
`reviews/004-account-attribution.md`. Iterate until APPROVE; merge only after APPROVE.
