Verdict: APPROVE

This converges the Stage-0 XVM slice enough to implement without reopening the frozen verifier contract. The one material design correction is that the claim must bind the two legs as the *same* commerce event; without that, the current 4-state machine can be gamed into false `MATCHED` results by pairing unrelated but numerically compatible txs.

## Q0 — ADR / contract boundary

**ADR-016/Q0:** `probatio-xvm` owns a native `XvmVerdict`/`XvmReceipt`; the frozen `probatio::verifier::{Verdict, Finding, FindingKind, ShortcutReport}` contract remains unchanged, and any legacy-report reuse happens only through a lossy adapter at the outer reporting seam.

Boundary shape: the EVM and SVM adapters each produce a plain-data reconstructed leg outcome plus a canonical witness digest; the XVM core reconciles those into `XvmReceipt { verdict, reasons, evm_reexec_digest, svm_reexec_digest, claim_hash, tx_hashes, settlement_id }`. If some existing consumer insists on the legacy report envelope, an adapter outside the XVM core may map `MATCHED` to `Verdict::Pass` and every non-matched XVM outcome to `Verdict::ShortcutDetected`, serializing the XVM-specific reason into `Finding.detail`. Preserved in the native receipt: the 4-state verdict, per-leg outcome, dual digests, claim/tx binding. Lost in the legacy adapter: the distinction between `HALF_OPEN`/`MISMATCH`/`UNVERIFIABLE` as first-class types, and any dual-chain evidence structure beyond text. This does not violate the frozen-contract rule because `src/verifier.rs` and `src/policy.rs` stay untouched; only a new boundary type is introduced in `probatio-xvm`.

## Q1 — minimal EVM-leg prestate

The minimum deterministic prestate is the **touched-account closure** of the pay-leg transaction, concretized for v0 as: the payer EOA; the top-level settlement/escrow/router callee; every transitively called token/proxy/implementation contract; and any native-value recipient or callback target whose account state affects control flow. For each captured account, the fixture must carry `nonce`, `balance`, `code`, and only the bounded storage read-set needed by the pay-leg decoder plus any storage slots the transaction can mutate (for example ERC-20 balance/allowance slots, escrow accounting slots, release-condition slots). That is the smallest implementable `AccountState` inventory consistent with the Stage 1.5 state-first `execute()` contract.

Determinism argument: under the already-frozen Gate-D `block_env`, revm/Reth execution is a pure function of `(tx, block_env, touched-account closure)`. No paid RPC is needed once those inputs are committed into the fixture. v0 should explicitly constrain the tx shape to the Gate-D-safe subset already named in `probatio-evm`: non-blob type `0/1/2`, empty access list, no CREATE/SELFDESTRUCT, and no contract classes that depend on unavailable environment data or off-path callbacks. That keeps the `block_env` scope closed while still allowing direct transfer, ERC-20, and simple escrow/router pay paths on a local Reth devnet.

## Q2 — claim schema

Yes: for the Stage-0 five-case matrix, `claim.good = { spl_mint, amount, recipient }` is sufficient and should be frozen as the only public v0 goods shape. It covers the current detection surface: non-delivery, empty pay, mint substitution, recipient substitution, and amount tamper.

The future seam should live at the reconciliation boundary as a tagged internal descriptor, conceptually `ObservedGood`, whose first variant is `SplFungible { spl_mint, amount, recipient }`. That leaves the v0 external claim flat while giving a single place to add later variants such as NFT, perp-position, or arbitrary-program-effect goods. A separate top-level claim-version field is not required on day 0; introduce explicit public versioning only when a second public goods variant exists. Until then, the schema can be identified by the receipt domain/version used in `claim_hash`.

## Q3 — canonical post-state digest

The digest should be `SHA-256` over a **schema-versioned canonical byte encoding**, not JSON text and not logs. The byte stream should begin with a domain separator such as `probatio-xvm-leg/v1` plus a VM tag (`evm` or `svm`), then encode the reconstructed leg outcome in fixed order: success byte, payer/source identity, recipient identity, asset identifier, amount, and settlement/binding identifier if present. After that, append a canonical witness-state vector sorted by raw key bytes.

For EVM, each witness entry is sorted by 20-byte address and encodes: address, nonce, balance, code hash, and a storage vector sorted by 32-byte slot where each tuple is `(slot, value)`. For SVM, each witness entry is sorted by 32-byte pubkey and encodes: pubkey, owner program id, lamports, executable flag, rent epoch, account-data hash, and any decoded token-account or mint fields the goods decoder actually relied on. Scalars are fixed-width big-endian; addresses/pubkeys are raw bytes; variable-length byte strings are length-prefixed. Deliberately excluded: logs, gas used, touched-account enumeration order from the runtime, unused storage/accounts, block hashes, and any engine-specific debug output. Stability comes from hashing only plain-data post-state witnesses selected by the decoder spec and ordering them explicitly, so two independent verifiers do not depend on serde ordering or revm/LiteSVM internal iteration order.

## Q4 — atomicity mandate location

For v0, the atomicity mandate should live in the submitted `claim`, not in a registry. That keeps the beachhead API honest about what it proves: “these two txs satisfy this submitted mandate,” signed by the attestor. The enterprise-wave upgrade is a policy registry where the solver pre-commits a mandate or quote policy and the XVM receipt proves conformance to that registered policy; that is worth deferring because it adds identity, registration, and lifecycle machinery that the Stage-0 solver API does not need to demonstrate the moat.

The strongest residual risk in the v0 input-field design is **claim laundering / repudiation**: a solver can submit a narrower or post-hoc-favorable claim that makes unrelated or partially favorable legs look valid, then present the signed receipt as if it reflected the original commercial mandate. The signed receipt plus on-chain tx hashes do bind the attestor to one exact `(evm_tx, svm_tx, claim)` tuple and prevent later tampering with that tuple, but they do **not** prove that the tuple was the ex-ante deal. v0 should therefore state this limit plainly and require a stable `settlement_id`/intent binding in the claim so the attested tuple is at least one uniquely named commerce event.

## Adversarial finding

**P1 — false `MATCHED` by pairing unrelated legs.** As written in `STAGE0_XVM.md`, the claim only names payer/asset/amount/good. A broker can take one unrelated EVM payment tx and one unrelated SPL delivery tx that happen to line up on amount and recipient, present them as one commerce event, and receive `MATCHED` even though no atomic settlement occurred. This is the most important gameable hole because it attacks the moat directly: the system would be certifying correlation, not atomicity.

Fix: require a cross-leg binding key in v0, e.g. `settlement_id` or a solver-signed quote/intent hash, and include it in the receipt hash domain. The verdict machine should refuse `MATCHED` unless both reconstructed legs and the submitted claim bind to the same settlement identifier.

## Additional design correction

**P1 — verdict precedence is underspecified.** The current state list names the four outcomes but does not define what happens when failure modes overlap, especially `UNVERIFIABLE` plus an apparent one-leg execution. Without an explicit precedence rule, one implementation can emit `HALF_OPEN` while another emits `UNVERIFIABLE` for the same witness gap.

Fix: freeze the precedence as `UNVERIFIABLE` first (if any required witness set for either leg is missing or nondeterministic), then `HALF_OPEN` (exactly one leg executed), then `MISMATCH` (both executed but claim terms or binding diverge), else `MATCHED`. That removes a real cross-implementation fork risk before code exists.

## Proposed `STAGE0_XVM.md` edits

- Replace §9 open questions with the resolved decisions above.
- In §2 / §4, extend the claim shape in words to include a stable `settlement_id` plus the v0 atomicity mandate field.
- In §3, add the verdict precedence rule so `UNVERIFIABLE` dominates partial evidence and `MATCHED` requires settlement binding, not only field equality.

---

# CC cross-review (2026-07-10) — verdict: APPROVE with one residual P1

AGENTS.md cross-pass: Codex authored the convergence, so CC reviews it. Concur with ADR-016/Q0–Q4 and both
Codex P1 fixes (settlement binding + frozen precedence). All fold correctly into `STAGE0_XVM.md` §2/§3/§9.
One residual survives and is moat-critical — flagged now so it is not discovered during implementation.

## P1 (residual) — settlement binding must be a RE-EXECUTED observation, not a claim assertion

The Q0/adversarial fix requires `MATCHED` only when "both legs and the claim bind to the same
`settlement_id`." But as written, `settlement_id` is carried in the off-chain `claim`. If the id is only
asserted there, the original false-`MATCHED` hole reopens verbatim: a broker pairs two unrelated txs and
simply writes the same `settlement_id` into the claim. The binding has force **only if the id is recovered
from each leg's reconstructed state**, then cross-checked against the claim — never taken from the claim
alone.

Fix (before any XVM code):
1. **§3 MATCHED condition** — restate as: "same `settlement_id` **recovered from both legs' re-execution**;
   the claim's `settlement_id` is only cross-checked against the two recovered values, never the source of
   truth."
2. **Q1 prestate closure** — the EVM slot/calldata carrying the id (escrow accounting slot or the
   settlement-id argument in calldata) must be inside the touched-account read-set, else it is
   unrecoverable.
3. **Q3 SVM witness** — the instruction-data / memo / escrow-account field carrying the id must be among the
   "decoded fields the goods decoder relied on," else it is not in the digest and not recoverable.
4. **Fallback** — if a leg carries no recoverable binding id, the verdict caps at `MISMATCH` (unbindable);
   it must never reach `MATCHED`. This is a stricter form of the frozen precedence, not a new state.

Rationale: this attacks the moat directly — without on-chain-recovered binding the system certifies
*correlation of two numerically compatible txs*, not *atomic settlement of one commerce event*. The
Codex fix names the right invariant; this makes it verifiable rather than assertable.

## Everything else: concur

- Q1 touched-account closure, Q2 flat SPL `good` + internal `ObservedGood` seam, Q3 canonical
  witness-state hash (logs/gas/iteration-order excluded), Q4 claim-borne mandate + disclosed
  laundering/repudiation limit — all sound and implementable within the Gate-D `block_env` freeze.
- No `src/verifier.rs` / `src/policy.rs` contract change: confirmed clean.

## Recommendation

Apply the four sub-fixes above to `STAGE0_XVM.md` §3 + the Q1/Q3 decision text, then this design is
implementation-ready. The residual is a spec tightening, not an architecture change — no re-convergence
needed.
