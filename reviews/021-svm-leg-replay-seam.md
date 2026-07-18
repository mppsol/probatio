# Review 021 — SVM delivery-leg replay seam

Reviewer: **CC**. Implementer: Codex. Branch: `task/021-svm-leg-replay-seam`.

## Verdict: **APPROVE**

Additive, correct, tested, meets the brief. `cargo build` clean; `cargo test`
green (10). Existing consumers (`attest.rs`, `reconcile`, `tests/xvm.rs`) read
`.leg` and are unaffected; `derive(Clone, Debug, PartialEq, Eq)` holds
(`Transaction`, `Account` satisfy them).

Verified against acceptance criteria:
- `SvmReconstruction` exposes `transaction` / `prestate` / `payer` /
  `payer_airdrop_lamports` / `watch`, populated correctly.
- `prestate` is captured after the three `seed_*` calls and **before** the tx
  runs — a true prestate, not post-state.
- `tx.clone()` retains the exact signed transaction before `send_transaction`.
- `watch = [source_token, recipient_token]` — the user-owned token accounts.
- Replay test rebuilds a bare `LiteSVM`, restores prestate, airdrops the payer,
  replays the exact tx, and asserts recipient delta == `leg.amount`.

## Findings (all P2, non-blocking)

- **P2-1 — implicit genesis-blockhash coupling.** The captured `transaction` is
  signed against the original `svm.latest_blockhash()`, and the replay succeeds
  only because two fresh `LiteSVM::new()` instances share the same deterministic
  genesis blockhash. This is undocumented and load-bearing: the downstream
  consumer (`psyto/liquet` Custos replay) relies on the identical property. Add a
  short comment at the seam noting it; if a future LiteSVM randomizes the genesis
  blockhash, the exposed seam must also carry the blockhash (or the replayer must
  disable the blockhash check). Not blocking — empirically holds and the test
  guards it.
- **P2-2 — positional `watch[1]`.** The test indexes `watch[1]` for the recipient
  token account, coupling to `watch` ordering. A named binding (or asserting
  `watch.len() == 2`) would fail more loudly if ordering changes.
- **P2-3 — replay assertion depth (optional).** The test checks only the recipient
  delta. Asserting the source decrement (and/or recomputing `reexec_digest`) would
  make "byte-identical replay" a stronger guarantee. Acceptable per brief scope.

## Note
The brief's "6→7 tests" count was stale; the suite is now 10 → 11. No action.

Merging to `master` (fast-forward, no merge commit).
