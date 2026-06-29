# Task 001 — Harden the live Claude path + add a smoke test

**Assignee:** Codex (frame-thick: convergent, clear acceptance criteria).
**Reviewer:** Claude Code (cross-pass rule — implementer ≠ reviewer).
**Branch:** `task/001-llm-hardening` off `master`.

## Goal

Make the live Anthropic Messages API path in `src/llm.rs` robust to transient failures, and add a
cheap `smoke` subcommand that proves end-to-end connectivity in one API call. This fills the live path
left untested in Stage 1 (the deterministic core — world/verifier/redteam — is already covered).

## Scope

1. **Retry with exponential backoff in `Llm::call`** (`src/llm.rs`).
   - Retry on **transient** failures only: a `curl` transport failure (non-zero exit), and HTTP status
     `429`, `529`, or any `5xx`. To see the status, capture it from `curl` (e.g. append
     `-w "\nHTTP_STATUS:%{http_code}"` and split it off stdout, or another clean approach you prefer) —
     the current code never inspects the HTTP status, so add that.
   - Do **NOT** retry on `400`, `401`, `403`, `404`, or a successful 200 that carries an
     `{"type":"error", ...}` body whose `error.type` is non-transient — return those immediately.
     (Anthropic also signals overload as `error.type` `overloaded_error` / `rate_limit_error`; treat
     those as transient.)
   - Max **3** attempts total. Backoff schedule e.g. ~0.5s, 1s, 2s with small jitter; sleep via
     `std::thread::sleep` (the client is synchronous — that's fine).
   - On final failure, return the existing `Err(String)` with a clear message including the last status.

2. **`smoke` subcommand** (`src/main.rs`).
   - `cargo run smoke`: build `Llm::from_env()`; if `None`, print a friendly "set ANTHROPIC_API_KEY"
     message and exit `0` (not an error). Otherwise make **exactly one** forced-tool round-trip
     (reuse `Llm::force_tool` with a trivial tool + a one-line prompt) and print whether the round-trip
     + tool-input parse succeeded, plus the model used. One API call, nothing more.
   - Wire it into the existing `match which.as_str()` dispatch in `main`.

## Acceptance criteria

- `cargo build` clean, **no new warnings**.
- `cargo test` still **6 green** (no test hits the network).
- The retry decision is factored into a **pure, unit-tested function** (e.g.
  `fn is_retryable(http_status: Option<u16>, transport_ok: bool) -> bool`, or a small enum classifier)
  with a `#[cfg(test)]` test covering: 429/529/500 → retry; 400/401/404 → no retry; transport failure
  → retry. This must not require a network or an API key.
- `cargo run smoke` **without** `ANTHROPIC_API_KEY` → friendly message, exit code 0.
- Backoff is bounded (≤3 attempts) — no unbounded loop.

## Out of scope (do NOT touch)

- `src/verifier.rs`, `src/redteam.rs`, `src/world.rs`, `src/policy.rs` — the moat + the contract.
- The `Policy` / `StateSnapshot` / `Invariant` contract surface (see `AGENTS.md`).
- No new crate dependencies — stay on the `curl`-based client. No async runtime.
- Don't change the public signatures of `Llm::turn` / `Llm::force_tool` (callers depend on them);
  `Llm::call` is private, so its internals are free to change.

## Files expected to change

- `src/llm.rs` (retry + status capture + unit test).
- `src/main.rs` (`smoke` subcommand + dispatch arm; update the usage doc-comment).

## Review handoff

When green and pushed, request review; CC writes `reviews/001-llm-hardening.md` (APPROVE / CHANGES with
P0/P1/P2). Merge to `master` only after APPROVE.
