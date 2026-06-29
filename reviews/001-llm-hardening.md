# Review 001 — Harden the live Claude path + smoke test

**Branch:** `task/001-llm-hardening` · **Implementer:** Codex · **Reviewer:** Claude Code
**Verdict: APPROVE** (no P0/P1; P2 notes below). Cross-pass rule honored — reviewer did not implement.

## Gates (run, not just read)
- `cargo build` — clean, no new warnings.
- `cargo test` — **7 passed** (6 prior + `llm::tests::retry_classifier_matches_transient_statuses`).
- `cargo run smoke` without `ANTHROPIC_API_KEY` → `set ANTHROPIC_API_KEY ...`, **exit 0**. ✓

## Acceptance criteria — met
- Retry/backoff in `Llm::call`: bounded loop `0..MAX_CALL_ATTEMPTS(3)`; retries transport failure +
  429/529/5xx + Anthropic `overloaded_error`/`rate_limit_error`; returns immediately on 4xx and on a
  successful 200. Off-by-one correct (3rd attempt returns without sleeping). ✓
- HTTP status captured via `curl -w "\nHTTP_STATUS:%{http_code}"`, split with `rsplit_once` (takes
  curl's trailing marker even if a body contains the literal — robust). ✓
- Pure, offline-tested classifier `is_retryable(Option<u16>, bool)` with the required cases
  (429/529/500 → retry; 400/401/404 → no; transport → retry). ✓
- `smoke` makes exactly one `force_tool` round-trip; no-key path exits 0. ✓
- No new crate deps; no async; `Llm::turn`/`Llm::force_tool` signatures unchanged; `call` internals only. ✓
- Contract surface untouched: `verifier.rs` and `policy.rs` not modified. ✓

## Findings
**P0 / P1:** none.

**P2 (accept-with-note):**
1. **`cargo fmt` scope creep.** The brief scoped the change to `src/llm.rs` + `src/main.rs`, but `cargo fmt`
   also reflowed `src/world.rs`, `src/redteam.rs`, `src/agent.rs` (import ordering / line-wrap) and parts
   of `main.rs`. Verified **cosmetic only** — no semantic change, and the two contract files were not
   touched. Accepted: the repo is now uniformly fmt-clean. Going forward, either adopt `cargo fmt` as a
   standing convention (and say so in AGENTS.md) or scope formatting to changed files.
2. **`classify_retry` not directly tested.** Only the inner `is_retryable` is unit-tested; the
   `overloaded_error`/`rate_limit_error` → retry path in `classify_retry` is untested. Add a small case.
3. **Minor redundancy.** `classify_retry` checks `!transport_ok` and then calls `is_retryable`, which
   re-checks it. Harmless; could fold.
4. **Cosmetic.** `run_smoke` prints a hardcoded `true` for "round-trip succeeded" in the Ok arm.

## Notes (acceptable, not findings)
- JSON-parse failure and a missing status marker propagate as `Err` from `call_once` (not retried) —
  correct; those aren't transient.

P2 items are non-blocking; recommend folding #2 into a follow-up. Merging to `master`.
