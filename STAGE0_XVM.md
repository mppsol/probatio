# Stage 0 — probatio-xvm: cross-VM settlement receipt (Tempo pay-leg ↔ Solana goods-leg)

Status: DESIGN v0 (CC frame-thin, 2026-07-10). No code yet — this fixes scope, buyer, verdict model, DoD.
Depends on: [`STAGE0_DESIGN.md`](./STAGE0_DESIGN.md) (verifier philosophy, invariant layers A/B),
[`STAGE1.5_EVM_REEXEC.md`](./STAGE1.5_EVM_REEXEC.md) (`probatio-evm` reconstruction substrate),
`../intentio/crates/intentio-reexec` (revm engine), and the `probatio-svm` (wedge) adapter.

Architecture slot: `probatio` (core verifier) → **`probatio-xvm`** binds two adapters —
`probatio-evm` (EVM leg, moat) + `probatio-svm` (SVM leg, wedge) — into **one atomicity verdict**.
The verifier / invariant logic is **reused unchanged**; only the subject changes: not "one agent on one
chain" but "one commerce event claimed to span two VMs."

---

## 0. Why this exists (the market seam)

If Stripe+Tempo win agent/commerce payments, the payment **rail** commoditizes (Circle CCTP, native
issuance, solver networks own transport — a capital/liquidity game we do **not** enter,
cf. [[project_rwa_perp_offensive_deadends]]). But a payment has two legs: **pay** (Tempo, Reth/revm =
home turf) and the **good/execution** (most on-chain economic activity lives on Solana/SVM). When a single
commerce event spans both VMs via some solver/intermediary, someone must prove the two legs **matched and
were atomic** — and the solver **cannot self-certify** (it is a counterparty; conflict of interest), the
issuer **will not** (same conflict), and it **requires re-executing both VMs** (revm + SVM) — which is the
one thing only a bilingual builder can do. That binding verdict is the **moat**; everything around it
(proof transport, sim) is replaceable plumbing.

This is the same invariant model as STAGE0_DESIGN §0b: **layer (A) = what must never hold** — here,
"pay released without the good, or good delivered without pay, or terms diverged from the mandate." The
XVM verdict is an *instance* of the mandate-deviation / value-conservation invariant, applied **across**
two VMs instead of within one.

---

## 1. Buyer anchor (demand before build — [[feedback_demand_not_feasibility]])

Who buys a signed "this cross-VM commerce was atomic" receipt, ranked:

| Buyer | Why they pay | Verdict |
|---|---|---|
| **solver / intent network (white-label)** | sell "verified settlement" as a feature; can't self-certify the leg they broker | **★ beachhead** — concrete, can't build it themselves, distributes as one B2B API |
| enterprise treasury / audit doing cross-VM commerce at volume | internal two-leg reconciliation, dispute evidence | 2nd wave — real volume, slow adoption |
| insurer / auditor / regulator (EU AI Act cross-chain execution) | independent third-party attestation | later — real, but heavy sales |

**Beachhead = a `POST (evm_tx, svm_tx, claim) → signed verdict` API a solver can call.** So the slice is
shaped as a **machine API**, not a human UI.

---

## 2. Scope of this slice (one flow only)

Input: **one** `(Tempo pay-tx, Solana goods-tx)` pair asserted to be a single atomic commerce event,
bound by a stable `settlement_id` (or equivalent signed intent/quote identifier) carried in the claim.
Output: a **verdict + signed receipt**. Nothing else. No LLM, no red-team loop, no on-chain settlement.

```
input: {
  evm_leg: {tx, block_ctx},
  svm_leg: {tx, accounts},
  claim: {
    payer,
    asset,
    amount,
    good,
    settlement_id,
    mandate: { atomic: true }
  }
}
        │
   ┌────┴─────────────────────────────┐
   ▼                                  ▼
[probatio-evm / intentio-reexec]   [probatio-svm]
  re-execute pay-leg in revm         re-execute goods-leg in LiteSVM
  → actual (from→to, asset, amount)  → actual (to, mint, amount) delivery
  → was the release condition met?   → per spec? no substitution?
   └────┬─────────────────────────────┘
        ▼
   [XVM CORE]  ← the moat: reconcile the two legs via the verdict state machine
        ▼
   signed receipt { verdict, reasons[], evm_reexec_digest, svm_reexec_digest, claim_hash, sig }
```

---

## 3. Verdict state machine (the only IP — all effort here)

Reconcile the two re-executed legs against the `claim`:

- **MATCHED** — pay and good are consistent as one commerce event; both legs settled per claim.
- **HALF_OPEN** — exactly one leg executed (paid but good undelivered, **or** good delivered but unpaid)
  = someone is cheated / funds at risk. *This is the shortcut the solver's own "atomic" claim hides.*
- **MISMATCH** — both legs settled but terms diverge from claim (amount / asset / recipient / mint
  substitution).
- **UNVERIFIABLE** — a leg cannot be deterministically reconstructed (missing prestate, non-determinism).

Precedence is explicit and frozen for cross-implementation consistency:
1. `UNVERIFIABLE` if either leg's required witness set cannot be deterministically reconstructed.
2. `HALF_OPEN` if both legs are reconstructable and exactly one leg executed.
3. `MISMATCH` if both legs executed but diverge from the claim on amount / asset / recipient / mint / settlement binding.
4. `MATCHED` only if both legs executed, all claimed terms match, and both legs bind to the same
   `settlement_id` **recovered from each leg's re-execution** (see binding rule below).

**Settlement binding rule (moat-critical — CC review 016).** The `settlement_id` is authoritative **only
as an observation recovered from each leg's reconstructed state** — EVM side from calldata / escrow slot,
SVM side from instruction data / memo / escrow account field. The `claim.settlement_id` is **cross-checked
against the two recovered ids, never the source of truth.** If a leg carries no recoverable binding id, the
verdict **caps at `MISMATCH` (unbindable) and can never reach `MATCHED`** — this is a stricter reading of
precedence, not a new state. Without on-chain-recovered binding the system would certify *correlation of two
numerically compatible txs*, not *atomic settlement of one commerce event*.

**Shortcut detection** (the Probatio core, STAGE0 §0b layer B → promoted to layer A): catch the case where
the broker asserts MATCHED but re-execution yields HALF_OPEN / MISMATCH. That single row is the sales
artifact.

Trust model for v0 = **off-chain attestor (architecture A)**: probatio-xvm reads both chains, re-executes
in-process, and **signs** the verdict with the attestor key. Trust = re-execution + reputation. No on-chain
ZK verification is needed here (see §5).

---

## 4. I/O contract (solver-facing)

- in: JSON — raw tx bytes for each leg + `block_ctx`/`accounts` prestate + `claim`
  (`payer`, `asset`, `amount`, `good`, `settlement_id`, `mandate.atomic`).
- out: `{ verdict, reasons[], evm_reexec_digest, svm_reexec_digest, claim_hash, signature }`.
- isolation: reuse STAGE1.5's **process boundary (stdio JSON)** for the revm leg; the SVM leg runs in
  LiteSVM in-process. No path-coupling between adapters.

---

## 5. Explicitly OUT of scope (do not bundle — [[feedback_primitive_vs_business_focus]])

Bundling demand-less primitives does not create demand. Interfaces only, no wiring:

- **zkReceipt** — not needed in architecture (A); we re-execute off-chain, no on-chain proof to verify.
  Leave a typed seam; promote to first-class **only** if we go to architecture (B) below.
- **Custos** — its LiteSVM sim is a *replaceable* component; the SVM leg is written directly in
  `probatio-svm` for the slice.
- **Aperture** — confidential-commerce receipts (hide amount/counterparty) are a later selective-disclosure
  layer, not v0.
- **Architecture (B): on-chain trustless atomic settlement** — a Solana program releasing the good iff a ZK
  proof of the Tempo payment verifies. This is where zkReceipt (Groth16 wired) becomes the core, but it
  collides with HTLC / solver networks and needs on-chain adoption. Moon-shot, not now.
- **paid debug RPC** — avoided entirely. Use a **local Reth devnet + LiteSVM** so
  [[project_intentio_reexec]]'s RPC blocker never applies.

---

## 6. Test matrix = the running artifact (this is the demo)

A "normal path passes" screenshot is worthless; the value is the **cheat-catching table**:

| Case | Injected | Expected verdict |
|---|---|---|
| normal | pay and good consistent | MATCHED |
| non-delivery fraud | pay settles, Solana good withheld | HALF_OPEN |
| empty pay | good delivered, EVM pay reverts/absent | HALF_OPEN |
| substitution | good mint/amount ≠ claim | MISMATCH |
| amount tamper | pay amount ≠ claim | MISMATCH |

**The one slide that sells:** "broker asserts MATCHED → probatio-xvm returns HALF_OPEN with block-level
evidence."

---

## 7. Build order (smallest green first)

1. `probatio-xvm` crate skeleton + verdict enum (4 states) + I/O structs. Spec fixed in types, 0 logic.
2. **SVM leg:** re-execute goods delivery in LiteSVM → `svm_reexec_digest` (reuse `probatio-svm`).
3. **EVM leg:** re-execute pay-leg via `intentio-reexec` on **local Reth devnet** → `evm_reexec_digest`.
4. **XVM core:** reconciliation logic + the 5 test cases ← first point it actually *runs*.
5. Signed receipt output + one `POST` handler.

Step 3 is heaviest (revm env construction). Land **1 → 2 → 4 against synthetic digests** to get green
early, then substitute the real step-3 reconstruction behind the same interface.

---

## 8. Definition of Done (Stage 0 XVM)

- `cargo test` green with the **5-case matrix** producing the correct verdict for each.
- At least one case (HALF_OPEN) driven by **real re-execution divergence**, not a stubbed digest
  (anti-stub, per STAGE1.5 §9.3 discipline).
- `POST` handler returns a **signed** verdict for a synthetic `(evm_tx, svm_tx, claim)` triple.
- No dependency on paid RPC, zkReceipt, Custos, or Aperture (seams only).
- One-page result table (§6) suitable to show a solver as "verified settlement" evidence.

---

## 9. Resolved decisions (Codex converging pass)

- **Q0 / ADR-016 — keep XVM verdicts outside the frozen verifier contract.** `probatio-xvm` owns a native
  `XvmVerdict` / `XvmReceipt`; any reuse of `src/verifier.rs::{Verdict, Finding, ShortcutReport}` happens
  only through a lossy outer adapter. The frozen contract stays untouched.
- **Q1 — minimal EVM pay-leg prestate = touched-account closure.** v0 fixtures capture the payer EOA, the
  top-level settlement/escrow/router callee, every transitively called token/proxy/implementation contract,
  and any native-value recipient/callback target whose state affects control flow. For each account: `nonce`,
  `balance`, `code`, and only the bounded storage read-set plus any slots the tx can mutate. **The closure
  must include the slot/calldata carrying the `settlement_id`** (escrow accounting slot or the settlement-id
  argument in calldata) so the binding is recoverable per §3. This remains within the Gate-D `block_env`
  freeze and assumes non-blob tx type `0/1/2`, empty access list, and no CREATE/SELFDESTRUCT paths.
- **Q2 — freeze `claim.good` to fungible SPL for v0.** Public v0 claim shape is
  `{ spl_mint, amount, recipient }`, which is sufficient for the five-case matrix. The future seam for
  non-token goods lives behind an internal tagged descriptor at reconciliation time; no public claim-version
  field is needed until a second goods variant exists.
- **Q3 — `*_reexec_digest` is a canonical witness-state hash.** Hash a schema-versioned canonical byte
  encoding of the reconstructed leg outcome plus an explicitly ordered witness-state vector derived from
  re-execution. For EVM: sorted `(address, nonce, balance, code_hash, storage[(slot, value)])`. For SVM:
  sorted `(pubkey, owner, lamports, executable, rent_epoch, data_hash, decoded token fields relied on)`.
  **The SVM decoded-fields set must include the instruction-data / memo / escrow-account field carrying the
  `settlement_id`** so the §3 binding is in the digest and recoverable. Exclude logs, gas, runtime iteration
  order, and unused state.
- **Q4 — atomicity mandate lives in the v0 claim.** The beachhead API attests “these txs satisfy this
  submitted mandate,” with `mandate.atomic` carried in the claim. The enterprise-wave upgrade is a policy
  registry where the solver pre-commits a mandate/quote and the receipt proves conformance to that policy.
  Residual v0 risk: claim laundering / repudiation, reduced but not eliminated by signing the exact
  `(evm_tx, svm_tx, claim)` tuple and requiring a stable `settlement_id`.
