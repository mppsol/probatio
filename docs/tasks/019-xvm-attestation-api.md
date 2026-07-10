# Task 019 — probatio-xvm: attestation API + signing (STAGE0_XVM §7 step 5)

Author: CC (frame-thin brief). Implementer: **Codex** (frame-thick). Reviewer: **CC** (cross-pass).
Stage: 0 XVM (final step). Depends on: tasks 017/018 (merged — `probatio-xvm` slice, both legs real
re-execution, `reconcile()`), `STAGE0_XVM.md` §3/§4 (verdict + solver-facing I/O contract).

## Goal

Turn the reconcile() core into a **callable, signed attestation** — the solver-facing beachhead artifact.
A pure `attest()` that reconstructs both legs, runs `reconcile()`, and returns an **`XvmReceipt` bound by an
attestor signature**, plus an `verify()` anyone can run independently, plus a thin HTTP binary. This makes
the §6 cheat-catching table a *signed API a solver can call* — "broker asserts MATCHED → probatio-xvm
returns a **signed** HALF_OPEN with block-level evidence."

The attestor's signature is the product claim: *"I re-executed both legs and this is the verdict — verify it
yourself."* Independence is the moat (a solver cannot sign this about its own leg).

## Scope (in)

1. **`attest.rs`** — pure, offline, fully testable (no network):
   - `AttestRequest { evm: EvmPaySpec, svm: SvmTransferSpec, claim: Claim }` (v0 uses the specs that drive
     local re-execution, consistent with 017/018; raw-tx ingestion is a later seam — note it, don't build).
   - `fn attest(req: &AttestRequest, signing_key: &SigningKey) -> Result<SignedReceipt, String>`:
     reconstruct EVM + SVM legs, `reconcile()`, then sign.
   - `SignedReceipt { receipt: XvmReceipt, attestor_pubkey: String /*hex*/, signature: String /*hex*/ }`.
   - `fn verify(signed: &SignedReceipt) -> bool`: recompute the signing payload from `signed.receipt`,
     verify the ed25519 signature against `attestor_pubkey`.
2. **Canonical signing payload (what is signed).** A domain-separated byte encoding — NOT JSON, NOT the
   free-text `reasons` (non-canonical) — over the *binding* fields only:
   `"probatio-xvm-receipt/v1"` ‖ verdict-discriminant byte ‖ len-prefixed `evm_reexec_digest` ‖
   len-prefixed `svm_reexec_digest` ‖ len-prefixed `claim_hash` ‖ len-prefixed `settlement_id`.
   Same discipline as the existing `claim_hash` / leg digests (reuse `put_bytes`/`hex_string` style).
3. **Signature scheme = ed25519** (`ed25519-dalek` v2, pure-Rust, offline). Attestor `SigningKey`;
   `attestor_pubkey` (verifying key) travels in the receipt so verification needs no shared secret.
4. **HTTP binary `src/bin/attestd.rs`** (`tiny_http`, sync, light): `POST /attest` reads an `AttestRequest`
   JSON, returns `SignedReceipt` JSON; bad JSON → 400. The key is loaded from an env var / file path (a
   dev-only fixed test key is fine for v0 — document it is NOT production key management). The binary is thin
   glue over `attest()`; it is **not** exercised by unit tests (no network in tests).

## Acceptance

- `cargo build`/`cargo test` green (root + `probatio-xvm`), no new warnings.
- `attest()` over a **MATCHED** tuple → `verify()` returns true.
- **Tamper test:** mutating any signed field of the returned `SignedReceipt` (verdict, either digest,
  `claim_hash`, `settlement_id`) → `verify()` returns false.
- **Wrong-key test:** `verify()` with a receipt whose `attestor_pubkey` is swapped for another key → false.
- **The sales artifact:** `attest()` over a cheat tuple (EVM pay real + SVM good withheld, i.e. the broker
  would assert atomic) → `SignedReceipt` carrying `HALF_OPEN`, and `verify()` true (the signature is over a
  *correct* non-matched verdict). Assert both.
- No network / no RPC in any test; the HTTP binary compiles.
- Frozen: no change to `src/verifier.rs`, `src/policy.rs`, or `probatio-xvm` `reconcile()`/`XvmVerdict`/
  `ReconstructedLeg`/`Claim` contract (attest builds ON them; additive only).

## Out of scope (seams only — do not build)

- Raw on-chain tx ingestion / decoding (v0 uses specs). Note the `AttestRequest` seam for it.
- Production key management: rotation, HSM/KMS, per-attestor identity, multi-attestor **quorum**
  (that is the zkReceipt/enterprise direction — a later task). v0 = single dev key.
- TLS / auth / rate-limiting on the HTTP endpoint.
- zkReceipt / Custos / Aperture, architecture (B) on-chain settlement, policy registry.

## Files

- **New in `probatio-xvm`:** `src/attest.rs`, `src/bin/attestd.rs`, tests in `tests/xvm.rs` (or
  `tests/attest.rs`), `Cargo.toml` (+`ed25519-dalek` v2, +`tiny_http`), `src/lib.rs` re-exports.
- **Not touched:** `src/verifier.rs`, `src/policy.rs`, `probatio-xvm/src/{reconcile,verdict,leg,claim}.rs`
  type contract.

## How to run (Codex, workspace-write)

```bash
CODEX=<your codex path>
"$CODEX" exec -C /Users/hiroyusai/src/probatio -s workspace-write -o /tmp/codex-019.md \
  "Create branch task/019-xvm-attestation-api from master and implement docs/tasks/019-xvm-attestation-api.md: pure attest()/verify() (ed25519-dalek) over a canonical domain-separated receipt payload (binding fields only, not reasons), SignedReceipt with hex pubkey+sig, plus a thin tiny_http attestd binary. Tests: MATCHED verifies; tamper→false; wrong-key→false; cheat tuple→signed HALF_OPEN verifies. No network in tests. Do NOT change reconcile()/verdict/leg/claim contract or src/verifier.rs."
```

Reviewer (CC) checks: signature is over the *binding* fields (verdict+both digests+claim_hash+settlement_id,
not reasons), `verify()` is a real independent recomputation (not trusting a stored payload), tamper +
wrong-key negatives actually fail, the cheat tuple yields a signed non-MATCHED verdict, no network in tests,
contract frozen.
