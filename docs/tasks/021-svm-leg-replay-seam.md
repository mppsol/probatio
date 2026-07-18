# 021 — Expose the SVM delivery leg for independent replay

**Frame:** thick. Additive, tightly-specified API widening. Implement: Codex. Review: CC.

## Goal

Let an external malice-screen (Custos, consumed by `psyto/liquet`) re-run the
**exact** SVM delivery transaction that `reconstruct_svm_leg` already executes,
on a byte-identical prestate, so its verdict is bound to *this* leg's execution
rather than a lookalike. Today `SvmReconstruction` drops the transaction and the
seeded accounts (`src/svm.rs:43-47, 49-162`), so a consumer can only rebuild a
*similar* tx from the spec — not prove it screened the same execution.

## Scope (additive only)

Widen `SvmReconstruction` (`src/svm.rs:43-47`) to carry the execution it already
builds internally:

```rust
pub struct SvmReconstruction {
    pub leg: ReconstructedLeg,
    pub backend: &'static str,
    // --- added ---
    pub transaction: solana_transaction::Transaction, // clone BEFORE send_transaction (it moves tx, svm.rs:100-101)
    pub prestate: Vec<(Address, solana_account::Account)>, // the seeded mint + source_token + recipient_token, read AFTER seeding & BEFORE send
    pub payer: Address,                 // source_owner.pubkey()
    pub payer_airdrop_lamports: u64,    // the 1_000_000_000 airdrop (svm.rs:53) — so a replayer funds identically
    pub watch: Vec<Address>,            // [source_token, recipient_token] — the user-owned token accounts to judge
}
```

Implementation notes:
- Clone `tx` before `svm.send_transaction(tx)` (svm.rs:100) — `Transaction: Clone`.
- Capture `prestate` by `svm.get_account(&addr)` for `spec.mint`, `source_token`,
  `recipient_token` immediately after the three `seed_*` calls (svm.rs:59-67),
  before the tx runs. Store as `(Address, Account)`.
- `watch` = `[source_token, recipient_token]` (the accounts whose SPL-owner is a
  user; the mint is prestate context, not a judged account).
- Do NOT change `digest_svm_leg`, `ReconstructedLeg`, or reconcile — this is a
  pure widening. Existing consumers (`attest.rs`, `reconcile`, `tests/xvm.rs`)
  read `.leg` and are unaffected.

## Acceptance criteria

- `SvmReconstruction` carries `transaction`, `prestate`, `payer`,
  `payer_airdrop_lamports`, `watch`, populated as above.
- A new test asserts a byte-identical replay reproduces the leg: build a fresh
  `LiteSVM::new()`, `set_account` each `prestate` entry, `airdrop(payer,
  payer_airdrop_lamports)`, `send_transaction(transaction.clone())`, and confirm
  the recipient token-account delta equals `leg.amount` (i.e. an outside replayer
  lands on the same delivered amount). No network.
- `cargo build` clean (no new warnings); `cargo test` green (was 6; +1).
- `derive(Clone, Debug, PartialEq, Eq)` still holds on `SvmReconstruction`
  (`Transaction` and `Account` satisfy these).

## Out of scope

- No change to the EVM leg, reconcile, verdict, or digest.
- No Custos code here (that lives in `psyto/liquet`).
- No malicious-delivery scenario (probatio only builds clean `transfer_checked`;
  injecting a bad instruction is a separate future brief).

## Files to touch

- `src/svm.rs` — `SvmReconstruction` + `reconstruct_svm_leg` capture points + a replay test.
