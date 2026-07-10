# Review 019 — probatio-xvm attestation API + signing

Reviewer: CC (cross-pass; Codex implemented). Branch: `task/019-xvm-attestation-api` @ `f2d7262`.
Verdict: **CHANGES** — one P2 (trust semantics of `verify()`), one P3. `cargo test --offline` green
(9 tests: 4 attest + 5 xvm) confirmed independently.

## What is correct (concur)

- **Canonical signing payload over binding fields only** (`receipt_payload`): domain sep
  `"probatio-xvm-receipt/v1"`, verdict discriminant byte, then **length-prefixed** `evm_reexec_digest`,
  `svm_reexec_digest`, `claim_hash`, `settlement_id`. Free-text `reasons` excluded. Len-prefixing rules out
  concatenation-boundary collisions. ✓
- **`verify()` is a real independent recomputation** — it rebuilds the payload from `signed.receipt` (not a
  stored blob) and checks with `verify_strict` (rejects malleable / small-order sigs). Tamper tests mutate
  verdict / both digests / claim_hash / settlement_id → all fail. ✓
- **`attest()`** reconstructs both legs → `reconcile()` → signs. **Cheat tuple → signed `HALF_OPEN` that
  still verifies** = the sales artifact. ✓
- **`attestd`**: no key committed; missing key → explicit error documenting "dev only; not production key
  management"; clean 404/400 handling; not exercised by unit tests (no network in tests). ✓
- **Contract frozen:** the only `evm.rs`/`svm.rs` edits are additive `Serialize/Deserialize` derives on the
  specs (for JSON I/O) — no semantic change; `verifier.rs`/`policy.rs`/`reconcile`/`verdict`/`leg`/`claim`
  untouched. ✓

## P2 — `verify()` proves signature self-consistency, NOT attestor identity

`verify(signed)` checks the signature against the pubkey **embedded in the receipt**. So an attacker who
**self-signs a fraudulent receipt with their own key and sets `attestor_pubkey` to their own key** obtains
`verify() == true`. Concretely: take the cheat tuple, force `receipt.verdict = Matched`, sign with
`signing_key(99)`, set `attestor_pubkey` to key 99's pubkey → `verify()` returns true. The product's entire
value is *"an independent, trusted attestor re-executed both legs"*; a consumer that treats `verify()`'s
bool as "this receipt is trustworthy" is exploitable.

The existing `wrong_attestor_pubkey_fails_verification` test **masks this**: it swaps only the pubkey (while
leaving the original signer's signature), so it exercises "valid sig, mismatched key" — not the real attack
"attacker re-signs AND swaps the key together." The test name implies attestor-wrongness is caught; it isn't.

This is the security kernel of the beachhead, so it should not ship ambiguous. Fix (small):
1. Add a **pinning** verification API — `verify_as(signed, expected_attestor_pubkey_hex) -> bool` — that
   returns false unless `signed.attestor_pubkey == expected` **and** the signature checks out. Make this the
   documented public verification path for consumers.
2. Keep the raw self-consistency check but **rename** it to say what it is (e.g.
   `signature_is_self_consistent`) with a doc-comment that it does NOT establish attestor trust.
3. Add a test for the real attack: a receipt re-signed by a foreign key with a matching embedded pubkey →
   `signature_is_self_consistent` is true, but `verify_as(expected = real attestor)` is **false**.

(If you prefer to keep the name `verify`, then `verify` itself must take the expected pubkey — the point is
that the trust-establishing call must pin the attestor, and no public call should invite "just check the
bool".)

## P3 (non-blocking) — `reasons` travels in the receipt but is unsigned

The signed payload deliberately excludes `reasons` (correct — it is non-canonical free text). But `reasons`
is still a field of `SignedReceipt.receipt`, so a relay can alter the human-readable explanation while the
signed binding fields stay intact. Low severity (the trustworthy fields — verdict, digests, binding — are
signed), but document at the type/site that **only the binding fields are attested; `reasons` is advisory
and unauthenticated**, so no reader anchors trust on it. (Alternatively fold `hash(reasons)` into the
payload; documentation is enough for v0.)

## Recommendation

Close P2 (pinning verify + honest test), optionally address P3, then CC re-reviews. Everything else is
APPROVE-ready; do not merge until the trust boundary of `verify()` is unambiguous — it is the one property
a "verified settlement" product cannot get wrong.
