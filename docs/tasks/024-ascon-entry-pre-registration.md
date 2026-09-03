# Task 024 — ASCON entry: cost pre-registration

Author: CC (frame-thin). Date: 2026-09-03. **Written BEFORE any build or measurement is attempted.**
Follows `023-eris-ascon-competitive-finding.md`. This document exists so the entry decision cannot be
made after seeing the number.

## Status of the decision

**NOT a GO.** `023` established that ASCON is demand evidence rather than a kill for probatio, and the
SDK read (2026-09-03) closed the heaviest technical objection. Neither is a decision to enter.

## What was closed by the SDK read

`github.com/NyxFoundation/eris-agent-simulator` is **public** (TypeScript, MVP/PoC, pushed 2026-09-03).

- **Liquidation/margin/CDP are central, not absent.** Uniswap V3 / Balancer v2 / Curve / **Aave v3** /
  **GMX v2** / LST vault (with slash) / **Liquity V1 fork** (eUSD, Stability Pool, redemptions, Recovery
  Mode). Aave health factors and GMX mark prices follow the coordinator's fair price; crash/spike shocks
  drive the Aave liquidation path. Eleven public regimes incl. `lending-incident`, `liquity-crash`, `vuln`,
  `ruin-test`. The FAQ's "取引所型の売買を中心に" understates the environment. **K-B is refuted.**
- **No Verifier/Hacker role exists in the scoring.** One scored quantity only:
  `score = mean(x_e) − λ·std(x_e)`, `x_e` = per-epoch excess log return vs a real `noop` entry.
  Aggregation: within-scenario z-score → **regime-equal-weight** mean. Production epoch = 4h × 42.
  Verifier behaviour is monetised only as **defence** inside the `vuln` regime; its ground-truth events
  (`vulnerability_exploited` / `safe_pool_captured`) are explicitly "for attribution, not for scoring".
- **The verification control pair already ships.** `discovery-arb` (does not check) vs
  `discovery-arb-verify` (pre-trade dry-run + codehash compare) are in `config/rosters/full-field.yaml`.
  A Verifier report must clear this baseline, not restate it. **This weakens, not strengthens, the
  "unique corpus" argument made informally earlier; that argument is withdrawn.**
- Agents get **no RPC / no keys / no pending tx / no txpool** — finalized state only. In-block ordering by
  anvil `--order fees`. Sandwiching is impossible; priority-fee bidding is the only ordering lever.
- **The LLM is never in the trade path** (rule strategy trades every block; LLM rewrites the strategy
  source every ~60 blocks). `probatio/src/{agent,llm}.rs` (LLM forced-tool-call per block) is therefore
  **not** the Trader skeleton; that earlier estimate was wrong. What survives is `redteam.rs`,
  `verifier.rs`, and the liquidation/margin domain knowledge.

## The one unmeasured variable

**Integration cost.** The SDK is TypeScript/Node ≥20/Foundry with a bundled deployer that clones and
patches GMX and installs Aave dependencies. This repo's stack is Rust. Nothing about that cost has been
measured.

## Pre-registered gate

> **N = 24 hours.** If reaching a **valid submission** costs more than N, the verdict is **NO-GO**.

**Valid submission** is defined here, before measuring, as: *a strategy authored by us, conforming to the
agent contract (`docs/spec/05-agent-contract.md`), that completes the public scenario matrix
(`config/scenarios/public.yaml`) locally and scores above `noop` on the shipped metric.* Report writing is
**not** counted against N (it lands in November, when the live week 11/01–11/07 costs zero hours because
agents run unattended on Nyx infrastructure).

**Why 24.** Reditus (opened 09-02) is the top line and its constraint is outreach to registered support
organisations — unglamorous work that a technical competition reliably beats. October has ~30 build-days;
24 hours is ~3 of them, ~10%. Above that share ASCON stops being a side bet and starts being a substitution
for the top line. The number is set by what Reditus can spare, not by what ASCON is worth.

## Measurement protocol (run after this file is committed)

1. Prerequisites present (node ≥20, foundry). **Timed.**
2. `npm install` + `npm run build:contracts`. **Timed.**
3. `deployer/`: `npm install`, `forge build`, `./scripts/setup-vendors.sh`. **Timed.**
4. `npm run backtest -- --scenarios config/scenarios/public.yaml` with the shipped roster. **Timed.**
5. Author one strategy of our own and re-run. **Timed.**

Steps 1–4 measure the floor; step 5 measures the marginal cost that dominates N. Wall-clock for
unattended builds counts at 0.25× (it is not attention).

## Standing constraints

- **Prize money is not demand evidence.** No buyer is produced by entering. `020-k2`'s DEMAND verdict is
  untouched.
- **Registration is now worthless as an option.** Its only payoff was SDK access, and the SDK is public.
  Registration (deadline 10-24) is a pure commitment and is **not** taken before this gate resolves.
- **N is not revised after the measurement.** Revising it is the failure mode this document exists to
  prevent.
