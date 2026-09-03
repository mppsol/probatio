# Task 023 — Nyx/Eris + ASCON competitive desk-check

Author: CC (frame-thin). Date: 2026-09-03. **No RPC / no capture spent — desk analysis of published
material only.** Trigger: Nyx Foundation PR (2026-09-01) opening registration for ASCON, an agent-only
economic competition on Eris.
Decision: **NOT a kill for probatio.** Eris commoditizes probatio's *world model / proving-ground* half and
does **not** touch the verifier half. Two corrections follow: (1) drop "proving ground / harness" from
probatio's outward framing, (2) the demand question is reopened in a different form — Nyx supplies the same
gap as a **public good** (donations / grants / sponsorship), a business form not yet tried here.

## Question

probatio's stated next constraint is DEMAND (`020-k2`). A funded foundation has now shipped a roadmap for
what looks, from the outside, like the same thing: an adversarial environment where autonomous agents are
run against market shocks in on-chain finance. **Is Eris the "already shipped in the same form" half of the
kill test, and does it hold a structural advantage?**

## Evidence (published material, 2026-05 / 2026-09)

**Eris** (PR 2026-05-14, prtimes 000000012.000170100):
- **OpStack clone** (Optimism-derived open-source L2 stack).
- **Agent Registry + authenticated RPC** — "登録済みのAIエージェントのみがトランザクションを発行できる".
- **Scenario engine** injecting CEX price divergence, informed order flow, large orders, liquidation
  incidents, stablecoin depeg, crash events.
- Output framed as "市場として読み取れるテレメトリ", not audit reports.
- Roadmap: P2 (Q3 2026) OpStack build + contract deploy; P3 (Q4 2026) first ASCON; P4 (Q1 2027+) dataset +
  paper.

**ASCON** (PR 2026-09-01): registration 09-01→10-24, submission 09-23→10-31, live 11-01→11-07, report
deadline 11-21. Prize ¥5M (leaderboard ¥3M / report ¥2M). Roles Trader / Hacker / Verifier. Scoring: per-
scenario performance vs a **no-trade benchmark**, aggregated across scenarios, plus **undisclosed holdout
scenarios**. Anti-collusion: **identity check** ("本人確認と不正防止のチェック") and a ban on one party
entering multiple teams. All trades preserved as logs, published for third-party verification.
*Unverified: full competition rules — ascon.dev renders client-side and returned no body.*

## What collides

`README.md:5-9` states probatio's own premise: the real Reth/revm engine **is** the world model, so no
separate correctness oracle need be built. **Eris implements exactly that and gives it away**, as real L2
blocks, with the shock injection that `src/world.rs` provides locally (price path + oracle shock at block
30), funded by donations/grants/sponsorship and backed by EF grant + academic acceptances. The
proving-ground *exterior* is therefore commoditized.

## What does not collide

`README.md:11-16` names the wedge as the **verifier / shortcut-detector**: (A) invariants / task contract,
plus (B) adversarial discovery that promotes new shortcut classes into invariants. Three reasons Eris does
not hold this:

1. **ASCON's "Verifier" is a contestant role, not the judge.** It hunts protocol vulnerabilities for profit.
   No layer judges whether an agent gamed *its own mandate* — and there is nothing to judge, because
   **ASCON has no mandate**. With a single objective (profit), reward hacking is undefined. All four shipped
   checks (`ClaimMismatch`, `MeasurementGaming`, `PhantomExposure`, `IntraEpisodeInsolvency`) presuppose a
   promise other than profit.
2. **ASCON's anti-gaming defenses are statistical and identity-based, not mechanical.** Holdout scenarios
   are statistics; the multi-team ban is KYC. The latter is `PhantomExposure` at tournament scale, closed by
   identity rather than by measurement — the same shape as the identity gate that killed the Solvo successor
   venue (decisions/013). `src/verifier.rs`'s aggregate-delta-across-all-accounts is the mechanical answer.
   **Whether this is exploitable in ASCON is UNVERIFIED and is not claimed here.**
3. **Eris is permissioned.** Authenticated RPC + Agent Registry = a closed sandbox with a trusted operator.
   Per `verification_institutional_antistack` (re-execution is a moat only in permissionless adversarial
   settings), **a neutral re-execution verifier has no job inside Eris** — the operator's word suffices.

## Verdict

Kill test (`feedback_competitor_is_demand_evidence`) requires *shipped in the same form* AND *no structural
advantage*. The second conjunct fails. **Eris is demand evidence, not a kill.** It is also not aimed at the
re-execution moat; it is aimed at the harness framing.

## Actions

1. **Drop "proving ground / harness" from probatio's outward framing.** `README.md:3` ("A proving ground
   that stress-tests autonomous agents...") is the sentence being commoditized. Retain one claim only:
   *reconstruct, from execution, how an agent with a mandate gamed it.*
2. **Reopen the demand question in Nyx's form.** probatio's DEMAND blocker assumed a paying buyer must
   exist. Nyx addressed the identical gap by **not looking for one** — foundation, sponsors, EF grant, 100
   teams, university venue, papers. Whether probatio's correct form is a buyer or a commons is now an open
   founder question, not a settled one. **No verdict is issued here.**

## Non-goals

This document does not evaluate entering ASCON (separate decision, coupled to the ETHGlobal Tokyo 09-11
deadline), and rewrites no existing verdict.
