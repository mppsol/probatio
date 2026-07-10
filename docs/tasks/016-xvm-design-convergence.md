# Task 016 — probatio-xvm design convergence (resolve STAGE0_XVM §9)

Author: CC (frame-thin).
Reviewer/implementer: **Codex** (frame-thick convergence).
Stage: 0 XVM (`STAGE0_XVM.md`).
Depends on: `STAGE0_XVM.md`, `STAGE1.5_EVM_REEXEC.md` (§2 substrate, §3 compat), and the frozen
`src/verifier.rs` contract (`Verdict`, `Finding`, `ShortcutReport`).

**This is a design-convergence task, not an implementation task.** No product code. Output is a decision
record: `reviews/016-xvm-design-convergence.md` with a concrete, defended answer to each question below,
plus any P0/P1 objections to the STAGE0_XVM design itself. Where a question touches the frozen contract
(`src/verifier.rs`), the answer is an **ADR** both agents adopt before any XVM code is written.

## Goal

Make STAGE0_XVM thick enough to implement (§7 build order) without further architecture churn. Codex —
the sharp converging model and the independent red-teamer (AGENTS.md) — pins down five decisions and tries
to break the verdict model before we build it.

## Decision questions

### Q0 (contract / ADR) — reuse `src/verifier.rs::Verdict`, or define `XvmVerdict`?

The XVM verdict is 4-state (`MATCHED` / `HALF_OPEN` / `MISMATCH` / `UNVERIFIABLE`) and is about **one
commerce event across two VMs**, not one agent's episode on one chain. The existing verifier contract is
frozen by AGENTS.md and cannot be changed unilaterally.

Decide:
- (a) extend the existing `Verdict`/`Finding` contract to carry a cross-VM variant, or
- (b) a separate `XvmVerdict` type in `probatio-xvm` that *maps down* to `Finding`/`ShortcutReport` for
  reuse of the reporting surface.

Recommended answer to defend or overturn: **(b)**. Argue explicitly for boundary adaptation over contract
extension: keep the single-chain verifier contract untouched, let `probatio-xvm` own its richer state
machine, then map XVM outcomes into `Finding`/`ShortcutReport` only at the reporting seam. If you reject
that recommendation, state why the contract blast radius is worth it.

Required output:
- an ADR-style one-liner both agents can cite later;
- the precise boundary shape in words (where the mapping happens, and what information is lost or preserved);
- why this does or does not violate the frozen-contract rule.

### Q1 — minimal EVM-leg prestate for deterministic pay-leg replay on local Reth

The v0 XVM path replays the pay-leg on a **local Reth devnet**, not against a paid RPC. Gate D already
froze the `block_env` contract for historical EVM replay; this task must **not** reopen that scope.

What is the smallest `AccountState` set (payer, token/asset contract, any router/escrow) that makes the
pay-leg re-execute deterministically on a **local Reth devnet** (no paid RPC)? Tie to STAGE1.5 §3 compat +
Gate-D's `block_env` growth (016 must not re-open that contract). State the frozen tx-shape constraints
(non-blob, empty access list) that keep `block_env` sufficient, same as Gate D.

Required output:
- the minimum prestate inventory, named concretely enough to implement the fixture builder;
- the determinism argument for why that inventory is sufficient on local Reth;
- any explicit assumptions about tx shape or contract classes that v0 depends on.

### Q2 — claim schema: fix `claim.good` for v0, but leave a seam for non-token goods

v0 should converge on `claim.good = { spl_mint, amount, recipient }` for SPL-token delivery. Decide
whether that is sufficient for the current 5-case matrix, whether `claim` needs versioning from day 0,
and where the generalization seam lives for non-token goods (perp position, NFT, arbitrary program effect).

Required output:
- a yes/no decision on the v0 shape `{spl_mint, amount, recipient}`;
- one concrete seam for future non-token goods that does not infect v0 codepaths now;
- whether versioning is required immediately or can wait until the seam is exercised.

### Q3 — define the canonical post-state digest for independent verifiers

Define exactly what is hashed into `evm_reexec_digest` / `svm_reexec_digest`. Requirement: a **canonical
post-state projection**, not raw logs. Logs are explicitly insufficient for the moat; the digest must be
derivable from re-execution only. Two independent verifiers must arrive at the same bytes bit-for-bit.

Specify:
- the projection inputs;
- field order and encoding;
- what is deliberately excluded because it is nondeterministic or semantically irrelevant;
- why the digest remains stable across machines and revm/SVM versions.

`logs` are not an acceptable answer surface here.

### Q4 — where the atomicity mandate lives, and what repudiation risk remains

v0 proposes that the atomicity mandate lives in an input `claim` field asserted by the caller/solver.
The enterprise-wave alternative is a policy registry where the solver pre-commits a mandate and the
verdict checks against the registered policy.

v0 = an input `claim` field the caller (solver) asserts. Confirm this is right for the beachhead, and mark
the **policy-registry** variant (solver pre-commits a policy; verdict checks against the registered mandate)
as the explicit enterprise-wave upgrade — not v0. Note any replay/repudiation risk of the input-field form
(a solver submitting a favorable claim) and how the signed receipt + on-chain-verifiable tx hashes bound it.

Required output:
- the chosen location of the mandate for v0;
- the explicit upgrade story for policy-registry, and why it is deferred;
- the strongest repudiation or claim-fraud risk you see in the input-field design.

## Acceptance

- `reviews/016-xvm-design-convergence.md` exists with a **decided** answer to Q0–Q4 (not "options"), each
  with a one-paragraph rationale.
- Q0 answer is written as an ADR line both agents can cite; if it touches `src/verifier.rs`, the exact
  proposed shape is stated (no code, just the type contract).
- At least **one adversarial finding** is mandatory: a concrete way to break or misread the 4-state verdict
  machine so it produces a wrong or gameable answer (for example, `HALF_OPEN` collapsing into `MATCHED`, or
  a crafted claim dodging `MISMATCH`), with either a fix or an explicitly accepted residual risk. This is
  the AGENTS.md requirement that Codex act as the independent red-teamer.
- Any P0/P1 objection to STAGE0_XVM §2–§6 is recorded with a proposed edit to the design doc.

## Out-of-scope

- Writing any `probatio-xvm` code (that is a later task once this converges).
- zkReceipt / Custos / Aperture wiring, and architecture (B) on-chain settlement — seams only, per
  STAGE0_XVM §5.
- Re-opening the Gate-D `execute()`/`block_env` contract (frozen; 016 consumes it, does not change it).
- Any network/RPC dependency.

## Files

- **New:** `reviews/016-xvm-design-convergence.md` (the decision record).
- **Possibly edited (with rationale in the review):** `STAGE0_XVM.md` §9 → replace open questions with the
  resolved decisions; `STAGE0_XVM.md` §2–§6 if a P0/P1 finding lands.
- **Not touched:** `src/verifier.rs`, `src/policy.rs` (contract — only an ADR proposal, no edit here).

## How To Run

```bash
CODEX=/Applications/Codex.app/Contents/Resources/codex
"$CODEX" exec -C /Users/hiroyusai/src/probatio -s workspace-write -o /tmp/codex-016.md \
  "Read STAGE0_XVM.md + STAGE1.5_EVM_REEXEC.md §2/§3 + src/verifier.rs. Complete task docs/tasks/016-xvm-design-convergence.md: decide Q0–Q4, red-team the 4-state verdict machine, write reviews/016-xvm-design-convergence.md."
```
