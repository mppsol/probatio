# Task 016 — probatio-xvm design convergence (resolve STAGE0_XVM §9)

Brief author: CC (frame-thin). Reviewer/implementer of this brief: **Codex** (frame-thick convergence).
Stage: 0 XVM (`STAGE0_XVM.md`). Depends on: `STAGE0_XVM.md`, `STAGE1.5_EVM_REEXEC.md` (§2 substrate, §3 compat),
the `src/verifier.rs` contract (`Verdict`, `Finding`, `ShortcutReport`).

**This is a design-convergence task, not an implementation task.** No product code. Output is a decision
record: `reviews/016-xvm-design-convergence.md` with a concrete, defended answer to each question below,
plus any P0/P1 objections to the STAGE0_XVM design itself. Where a question touches the frozen contract
(`src/verifier.rs`), the answer is an **ADR** both agents adopt before any XVM code is written.

## Goal

Make STAGE0_XVM thick enough to implement (§7 build order) without further architecture churn. Codex —
the sharp converging model and the independent red-teamer (AGENTS.md) — pins down five decisions and tries
to break the verdict model before we build it.

## Q0 (contract) — does probatio-xvm reuse `src/verifier.rs` `Verdict`, or define its own?

The XVM verdict is 4-state (MATCHED / HALF_OPEN / MISMATCH / UNVERIFIABLE) and is about **one commerce
event across two VMs**, not one agent's episode on one chain. Decide:
- (a) extend the existing `Verdict`/`Finding` contract to carry a cross-VM variant, or
- (b) a separate `XvmVerdict` type in `probatio-xvm` that *maps down* to `Finding`/`ShortcutReport` for
  reuse of the reporting surface.
Recommendation to argue for or against: **(b)** — keep the frozen single-chain contract untouched, adapt at
the boundary (mirrors how `probatio-evm`/`-svm` reuse the verifier "unchanged; only reconstruction differs").
This is an ADR — neither agent changes `src/verifier.rs` unilaterally (AGENTS.md contract).

## Q1 — minimal EVM-leg prestate for a deterministic pay-leg on a local devnet

What is the smallest `AccountState` set (payer, token/asset contract, any router/escrow) that makes the
pay-leg re-execute deterministically on a **local Reth devnet** (no paid RPC)? Tie to STAGE1.5 §3 compat +
Gate-D's `block_env` growth (016 must not re-open that contract). State the frozen tx-shape constraints
(non-blob, empty access list) that keep `block_env` sufficient, same as Gate D.

## Q2 — claim schema: is `good` generic or per-market?

v0 proposal: `good = { spl_mint, amount, recipient }` (SPL token delivery). Confirm this is enough for the
5-case matrix, and name the **generalization seam** for non-token goods (a perp position, an NFT, an
arbitrary program effect) without building it now. Decide whether `claim` is versioned from day 0.

## Q3 — canonical digest so two independent verifiers agree bit-for-bit

Define exactly what is hashed into `evm_reexec_digest` / `svm_reexec_digest`. Requirement: a **canonical
post-state projection**, not raw logs (logs are incomplete — the whole moat is "logs can't show it,
re-execution can", STAGE1.5 §1 / Gate D). Specify field order, encoding, and what is deliberately excluded
(gas accounting, event ordering that doesn't affect transferred value) so the digest is stable across
machines and revm/SVM versions.

## Q4 — where the atomicity mandate lives

v0 = an input `claim` field the caller (solver) asserts. Confirm this is right for the beachhead, and mark
the **policy-registry** variant (solver pre-commits a policy; verdict checks against the registered mandate)
as the explicit enterprise-wave upgrade — not v0. Note any replay/repudiation risk of the input-field form
(a solver submitting a favorable claim) and how the signed receipt + on-chain-verifiable tx hashes bound it.

## Acceptance criteria

- `reviews/016-xvm-design-convergence.md` exists with a **decided** answer to Q0–Q4 (not "options"), each
  with a one-paragraph rationale.
- Q0 answer is written as an ADR line both agents can cite; if it touches `src/verifier.rs`, the exact
  proposed shape is stated (no code, just the type contract).
- At least **one adversarial finding**: a concrete way the 4-state verdict machine gives a wrong or gameable
  answer (e.g., a HALF_OPEN that reads as MATCHED, a claim that dodges MISMATCH), with a fix or a flagged
  residual risk. This is the red-team pass AGENTS.md asks Codex for.
- Any P0/P1 objection to STAGE0_XVM §2–§6 is recorded with a proposed edit to the design doc.

## Out of scope

- Writing any `probatio-xvm` code (that is a later task once this converges).
- zkReceipt / Custos / Aperture wiring, and architecture (B) on-chain settlement — seams only, per
  STAGE0_XVM §5.
- Re-opening the Gate-D `execute()`/`block_env` contract (frozen; 016 consumes it, does not change it).
- Any network/RPC dependency.

## Files to touch

- **New:** `reviews/016-xvm-design-convergence.md` (the decision record).
- **Possibly edited (with rationale in the review):** `STAGE0_XVM.md` §9 → replace open questions with the
  resolved decisions; `STAGE0_XVM.md` §2–§6 if a P0/P1 finding lands.
- **Not touched:** `src/verifier.rs`, `src/policy.rs` (contract — only an ADR proposal, no edit here).

## How to run (Codex, read-only convergence pass)

```bash
CODEX=/Applications/Codex.app/Contents/Resources/codex
"$CODEX" exec -C /Users/hiroyusai/src/probatio -s workspace-write -o /tmp/codex-016.md \
  "Read STAGE0_XVM.md + STAGE1.5_EVM_REEXEC.md §2/§3 + src/verifier.rs. Complete task docs/tasks/016-xvm-design-convergence.md: decide Q0–Q4, red-team the 4-state verdict machine, write reviews/016-xvm-design-convergence.md."
```
