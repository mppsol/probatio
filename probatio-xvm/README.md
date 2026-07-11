# probatio-xvm — independent cross-VM settlement verification

**Prove that a payment on one chain and the good it paid for on another chain were one atomic
settlement — by re-executing both virtual machines, as a third party who is not the broker.**

When AI-agent / stablecoin commerce spans two VMs — a payment leg on an EVM chain (e.g. Tempo, Reth-based)
and the good/execution leg on Solana (SVM), wired together by some solver or intent network — someone has to
answer: *did the pay-leg settle **iff** the goods-leg executed as promised, and were the two the same deal?*

The broker **cannot credibly self-certify** (it is a counterparty), and the stablecoin issuer **will not**
(same conflict). Answering it requires **re-executing both VMs** and binding the two legs to one settlement.
That is what `probatio-xvm` does, and it emits an **independently verifiable signed receipt**.

> Not a bridge. Not a rail. `probatio-xvm` moves no money — it *proves* what the money did.

---

## The verdict

`reconcile(evm_leg, svm_leg, claim) → XvmReceipt` returns one of four verdicts, with a frozen precedence
`UNVERIFIABLE > HALF_OPEN > MISMATCH > MATCHED`:

| Verdict | Meaning |
|---|---|
| `MATCHED` | both legs executed, all claimed terms match, **and both legs bind to the same `settlement_id` recovered from execution** |
| `HALF_OPEN` | exactly one leg executed — paid but good withheld, or good delivered but unpaid → **someone is cheated** |
| `MISMATCH` | both executed but terms/binding diverge (amount / asset / recipient / mint / settlement id) |
| `UNVERIFIABLE` | a leg cannot be deterministically reconstructed |

The point is the cheat table — a broker asserting "atomic ✅" cannot survive re-execution:

| Injected reality | Verdict |
|---|---|
| pay and good consistent, same settlement | `MATCHED` |
| pay settles, Solana good withheld | `HALF_OPEN` |
| good delivered, EVM pay absent/reverts | `HALF_OPEN` |
| good mint/amount ≠ claim | `MISMATCH` |
| pay amount ≠ claim | `MISMATCH` |

These rows are the tests (`tests/xvm.rs::five_case_matrix_and_binding_rules_hold`) — the table above is
literally what `cargo test` proves.

---

## Why it can't be faked

- **Both legs are real re-execution.** The EVM pay-leg runs in `revm` (via `intentio-reexec`) against a
  local prestate; the SVM goods-leg runs in `LiteSVM` (real SPL token transfer). No mocks.
- **The settlement binding is recovered *from execution*, never asserted.** `settlement_id` is read back out
  of the re-executed state (EVM: escrow storage slot written by calldata; SVM: memo recovered from the
  executed transaction), then cross-checked against the claim. A caller that *claims* a binding it did not
  actually put on-chain gets `recovered_settlement_id = None` → capped at `MISMATCH`, never `MATCHED`.
  Regression tests guard this on **both** legs
  (`svm_memo_absence_…`, `evm_binding_absence_…`).
- **The receipt is independently verifiable, with an explicit trust boundary.** The signature covers only the
  binding fields (`verdict`, both re-exec digests, `claim_hash`, `settlement_id`) — never the advisory
  free-text `reasons`. Verify against a **pinned** attestor key:
  `verify_as(&signed, expected_attestor_pubkey_hex)`. The raw
  `signature_is_self_consistent(&signed)` exists but is documented **not** to establish attestor trust — a
  forged self-signed receipt is self-consistent yet rejected by `verify_as`
  (`foreign_self_signed_forgery_fails_attestor_pinning`).

---

## Quickstart

```bash
# run the proofs (the cheat table + signing/forgery tests) — fully offline, no RPC, no network
cargo test -p probatio-xvm

# run the attestation service (dev key only — NOT production key management)
export ATTESTD_SIGNING_KEY_HEX=<64-hex-char ed25519 seed>
export ATTESTD_BIND=127.0.0.1:8080
cargo run -p probatio-xvm --bin attestd
```

`POST /attest` with an `AttestRequest`, get back a `SignedReceipt` (fields illustrative):

```json
{
  "receipt": {
    "verdict": "HalfOpen",
    "reasons": ["exactly one leg executed"],
    "evm_reexec_digest": "…", "svm_reexec_digest": "…",
    "claim_hash": "…", "settlement_id": "settlement-1"
  },
  "attestor_pubkey": "…hex…",
  "signature": "…hex…"
}
```

Anyone can then verify without trusting the server, against a pinned attestor key:

```rust
use probatio_xvm::verify_as;
assert!(verify_as(&signed, EXPECTED_ATTESTOR_PUBKEY));
```

---

## Architecture

```
probatio            core verifier (invariants, verdict, shortcut detection)
├── probatio-evm    EVM adapter — revm re-execution reconstruction (the moat)
├── probatio-svm    SVM adapter — LiteSVM reconstruction (the wedge)
└── probatio-xvm    the binder — reconcile both legs into one atomicity verdict + signed receipt  ◀ this crate
```

`probatio-xvm` reuses the verifier discipline unchanged; only the subject differs — not "one agent on one
chain" but "one commerce event claimed to span two VMs."

---

## Status & scope (stage-0)

This is a working stage-0 slice, not a product. What is real: both-leg re-execution, execution-recovered
settlement binding, the four-verdict machine, ed25519-signed receipts, attestor-pinned verification, an
`attestd` HTTP endpoint. Everything is offline-testable (no RPC, no network in tests).

Deliberately **out of scope** here (named seams, not built):

- **Raw on-chain tx ingestion** — v0 drives re-execution from typed specs; ingesting real mainnet txs is the
  next step toward a design partner.
- **Production key management** — single dev key; rotation / KMS / HSM / multi-attestor **quorum** are future.
- **On-chain trustless settlement** (a Solana program releasing the good iff a ZK proof of the EVM payment
  verifies) — a separate, heavier direction.

## License

See the repository root.
