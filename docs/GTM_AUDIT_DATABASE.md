# GTM — Unsolicited agent-audit database (probatio-evm)

Status: strategy note (CC, 2026-07-10). The go-to-market for the probatio-evm mandate-audit line, before
any customer asks for an audit. Companion to `STAGE1.5_EVM_REEXEC.md` (the engine) and the Gate D brief
(`docs/tasks/015-*`). Demand thesis + timing recorded in memory `project_probatio_cross_vm`.

## The model — targeted-unsolicited cohort audit → public database

We do NOT wait for customers to request audits. We audit autonomous agents **unsolicited**, from **public
on-chain data + their public claims**, verify claim-vs-reality, and build a **public database** of verdicts.
This is the **credit-rating / short-seller-research analog**: Moody's doesn't ask the issuer's permission;
Hindenburg doesn't ask the company. It works for a solo dev precisely because the fuel is all public — no
counterparty cooperation, no ability to "force claims" required.

Two sharpenings of the naive version:
- **Targeted, not random.** Random wastes money. We pick agents that (a) make a **checkable public claim**,
  (b) have **meaningful capital / attention at stake**, (c) live on a **venue we can reconstruct**.
- **The database is the asset.** A growing ledger of `{agent, claimed, on-chain reality, verdict, evidence}`
  builds reputation and creates **inbound pull**: agents want the green stamp; allocators consult the ratings.
  The database — not any single audit — is what eventually converts to revenue (ratings feed / self-cert / the
  operators becoming paying customers).

## Cost — controllable, and NON-linear in the number of agents

Naive (re-execute every tx of every agent) is expensive. Two structural controls keep it bounded:

**1. Two-layer funnel — cheap screen, expensive verify only on flags.**
- **Cheap invariants** (solvency, mandate bounds, position from storage) → **archive `eth_getStorageAt`/
  `getBalance` only** (no trace; near-free eth_ calls).
- **Moat invariants** (phantom exposure, hidden value flow) → **re-execution, but only on what the cheap
  layer flags.** "Cheap net → expensive scrutiny on the suspicious few," not "everything audited expensively."

**2. Self-host at volume.**
- PAYG RPC is per-call; a **self-hosted Reth archive node (~$150–300/mo server)** makes the marginal cost of a
  trace ≈ 0. Tempo (new, small chain) is especially cheap to self-host. → **cost becomes ~fixed, not
  proportional to agent count.**

**3. Incremental + cache.** Reconstruct once, cache state, update on the delta. Never re-audit from genesis.

| Phase | Targets | Monthly cost |
|---|---|---|
| Early (PAYG, few) | 5–20 marquee agents | **$10–100** |
| Scale (self-host node) | hundreds–thousands | **~$150–300 fixed** |

**Honest framing:** this is a **marketing / R&D cost with no direct revenue** — the database is a reputation
asset. So **start tiny.** Audit a handful deeply, prove the database drives inbound, then scale. Do NOT build a
large database on spec.

## Selecting which agents to audit

1. **Has a checkable public claim** — "delta-neutral", "≤N× leverage", "spend ≤ $X", "non-custodial mandate".
   No checkable claim ⇒ "makes no verifiable claim" is itself the finding.
2. **Meaningful capital / attention** — rating a $50 vault is noise; a $50M vault or a named agent is signal.
   **The rating's value = the capital at stake.**
3. **Reconstruction feasible on a supported venue** — where we already have the decoder + RPC/node. Start with one.
4. **Claim-reality tension** — ambitious claim × volatile period (a "DN" vault through a shock); a breach would
   be newsworthy. Verification adds the most information here.
5. **Cohort, not scattered singles (decisive)** — audit a whole cohort ("every DN vault on venue X", "top-20
   agent-run vaults by TVL"). A cohort yields a **comparison table** — the killer feature of a ratings DB — and
   is more defensible. Bias the cohort to contain **future paying customers** (they self-certify once rated).

## Sequencing

> **One venue we can decode × one cohort, audited whole → publish the comparison table** = the MVP database.
> Cheap, narrow, high-signal. Add venues/decoders → expand cohorts.

This staircases directly off the technical work: **Gate D (one real on-chain reconstruction) → one-cohort audit
→ public comparison table.** Gate D is the first step of this GTM, not a separate track.

## Why now vs later (timing) + risks

- **Timing:** demand is regulation-driven and lands **2027–2028** (EU AI Act high-risk Dec 2027 / Aug 2028;
  agents intermediating ~$15T B2B by 2028; only ~47% of agents monitored today). So 2026 is for **proving the
  moat cheaply and seeding the database**, not for a heavy live service. Don't carry fixed cost before the pull.
- **Risks:** no direct revenue until pull forms (keep it cheap/small); incumbents (Blowfish/Blockaid, forensics
  vendors, AI-governance platforms, the payment networks themselves) may absorb the function — the wedge must be
  the **reconstruction moat (revm skill) + open/self-host**, not head-on competition; protocol-level attestation
  (MPP/AP2) is a disintermediation risk. The database + the reconstruction others can't do are the defenses.

## One-line summary

Unsolicited, targeted, **cohort** audits from public data → a public **comparison-table database** that seeds
reputation and inbound pull; cost held down by a **cheap-screen → expensive-verify funnel** and **self-hosting**,
kept **small until pull is proven**; first cohort staircases off **Gate D**.
