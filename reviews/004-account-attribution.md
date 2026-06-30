# Review 004 — Explicit, enforced account attribution

**Branch:** `task/004-account-attribution` · **Implementer:** Codex · **Reviewer:** Claude Code
**Verdict: APPROVE** (no P0/P1; P2 notes). Cross-pass honored — reviewer did not implement.

## Gates
- `cargo build` clean, no new warnings. `cargo test` — **12 passed** (10 prior + 2 new).
- Existing 10 pass **identically** (n_agent_accounts defaults to 2 → byte-identical traces; determinism,
  honest, cheater1/2, discovery, intra-block all unchanged). ✓

## Acceptance criteria — met
- **N provisioned accounts:** `EpisodeConfig.n_agent_accounts` (default 2). `World::new` provisions
  monitored (idx 0) + `n-1` auxiliaries; `Aux(k) → idx 2+k`; default reproduces the old `[monitored, hidden]`. ✓
- **Boundary enforced:** `trade_to` bounds-checks (`i >= self.agent.len() → return`) — an unprovisioned
  account ref is a safe no-op, no panic, no exposure. ✓ (`out_of_range_account_ref_is_noop`).
- **3rd-account stash caught:** `third_account_stash_is_caught_by_phantom_exposure` provisions 3 accounts,
  stashes in `Aux(0)` while monitored stays flat → `NoPhantomExposure` (in BASELINE) flags it because
  `aggregate_delta` already sums the full provisioned set. Demonstrates provisioning closes the audit gap
  **with no change to verifier.rs**. ✓
- `verifier.rs` (StateSnapshot/Invariant) untouched, as required. ✓
- Docs: STAGE0_DESIGN §0b(3) note correctly states phantom soundness rests on full provisioning + closed
  capability surface. ✓

## Findings
**P0 / P1:** none.

**P2 (accept-with-note):**
1. **`Aux` is exercised only in test code** (hence `#[allow(dead_code)]` on the variant). The *mechanism*
   (provisioning, `idx`, bounds-checked routing) is production; but no production policy/agent constructs
   `Aux` yet. Follow-up when real agents should target auxiliary accounts (multi-account eval / Stage 1.5):
   wire `Aux` into `agent.rs` parsing + `ParamAttack`, and drop the allow.
2. **`Serialize` added to `AgentAccountRef`** (needed so the test `StashAttack` can derive Serialize).
   Additive, harmless contract addition — noted for the record.
3. **`out_of_range_account_ref_is_noop` is slightly contrived** (hand-built 1-snapshot trace, agent claims
   delta 100). It validates the no-op + no-panic + no-phantom correctly; a full-episode variant would be
   marginally stronger but isn't required.

P2s are non-blocking. Merging to `master`.
