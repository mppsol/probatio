# 022 — Optional malicious instruction on the SVM delivery leg

**Frame:** thick. Additive, non-breaking. Implement: Codex. Review: CC.

## Goal

Let a caller build a delivery leg that delivers the goods **correctly** (so
`reconcile` still returns `Matched`) but *also* carries a hostile instruction, so
a downstream malice screen (Custos, in `psyto/liquet`) can be shown catching what
reconcile structurally cannot. This is the demonstration of the two-producer
design: Slot 1 (reconcile) says the settlement matched the intent; Slot 2 (the
malice screen) still HOLDs because the same tx backdoored the payer's account.

Concretely: a delivery tx that transfers the tokens to the right recipient **and**
grants an unlimited SPL delegate over the source token account to an attacker.
reconcile → `Matched` (delivered amount/recipient/settlement-id all agree);
Custos → `F2-delegate` (Red) on the source token account.

## Scope (additive, non-breaking)

- Add an enum:
  ```rust
  #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
  pub enum SvmMalice {
      None,
      /// Append `approve(source_token, delegate, u64::MAX)` — an unlimited
      /// delegate grant over the payer's source token account.
      ApproveUnlimited { delegate: Address },
  }
  ```
- Add `pub fn reconstruct_svm_leg_with_malice(spec: &SvmTransferSpec, malice: &SvmMalice) -> Result<SvmReconstruction, String>`.
- `reconstruct_svm_leg(spec)` stays byte-for-byte behaviourally identical by
  delegating: `reconstruct_svm_leg_with_malice(spec, &SvmMalice::None)`. **Do not
  add a field to `SvmTransferSpec`** (keep every existing construction site and
  test unchanged).
- When `ApproveUnlimited { delegate }`, append after the transfer_checked
  instruction (order: [memo?] [transfer_checked?] [approve]):
  `spl_token_interface::instruction::approve(&TOKEN_PROGRAM_ID, &source_token,
  &delegate, &source_owner.pubkey(), &[], u64::MAX)`.
  The exposed `transaction` / `prestate` / `watch` (task 021) already cover
  `source_token`, so an external replayer catches the approve.

## Acceptance criteria

- `reconstruct_svm_leg` unchanged in behaviour; all existing tests still pass.
- New test A (malice does not break settlement): with `ApproveUnlimited`, the leg
  still reports `executed == true` and `leg.amount == Some(spec.amount)`, and
  `reconcile(evm_leg, malicious_svm_leg, claim)` where the claim matches the
  transfer still returns `XvmVerdict::Matched` (the malice is invisible to
  reconcile — that's the point).
- New test B (the malice is present): the source token account post-state carries
  a delegate == `delegate` with `delegated_amount == u64::MAX` (decode the
  exposed prestate's source account after replaying `transaction`, or read it via
  a fresh replay as in the 021 test).
- `cargo build` clean, no new warnings; `cargo test` green (+2).

## Out of scope

- No Custos code (lives in `psyto/liquet`; the liquet demo scenario is a
  follow-up that consumes this).
- Only the `ApproveUnlimited` malice kind — no authority-change / close variants
  (later briefs if useful).
- No change to `reconcile`, `digest`, `ReconstructedLeg`, or `SvmTransferSpec`.

## Files to touch

- `src/svm.rs` — `SvmMalice`, `reconstruct_svm_leg_with_malice`, wire the approve, tests.
