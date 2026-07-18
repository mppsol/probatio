# Task 020 — K1 desk-check finding (probe ①)

Author: CC (frame-thin). Date: 2026-07-15. **No RPC spent — pure desk analysis of primary CoW docs.**
Decision: **KILL the single-chain CoW variant of probe ①; merge its surviving core into probe ② (cross-VM).**

## Question (K1)

On a real on-chain-enforced intent settlement, does re-execution recover a value attribution **not already
guaranteed** by the settlement contract's on-chain enforcement + emitted events? If not, the
"honesty-by-re-execution" moat is empty for this class and the paid capture (Task 015/020) would be wasted.

## Evidence (CoW Protocol, primary docs)

1. **Limit + quantity are enforced on-chain.** The settlement contract "verifies the signature of the
   user's intent and ensures that execution happens according to the limit price and quantity specified by
   the user." → "did the user get ≥ limit" is provable from the contract + `Trade` events; re-execution
   adds nothing. [solvers]
2. **Surplus goes to the user; the winning solver is the one maximising surplus**, and executed amounts are
   emitted as events → attribution is an event-indexing problem, not a re-execution one. [solvers,
   competition-rules]
3. **ERC-20 transfers always emit `Transfer` logs.** CoW settlements route value as token transfers, so
   who-received-what is fully reconstructable from logs. probatio's *unique* capability — "logs can't show
   it, re-execution can" — is specific to **native-ETH internal legs** (no log) and non-standard tokens; it
   **evaporates for single-chain ERC-20 settlements**. (This is exactly why Task 015's ground truth had to
   be a native-ETH leg, not a token leg.)
4. **Buffers / internalization are reconciled OFF-CHAIN.** Solvers may use the settlement contract's buffer
   balances to internalize (replace public AMM interactions); imbalances/slippage are settled by a **weekly
   off-chain accounting process** + solver slashing, not on-chain enforcement. But (a) buffer balance changes
   are themselves ERC-20 transfers = logged, and (b) whether an internalized price was *fair* is
   counterfactual (best-execution) — which K2 already establishes is **non-verifiable by re-execution**.
   So the buffer seam does not give re-execution a unique edge either. [competition-rules, accounting]

## Verdict

For the CoW class — **on-chain-enforced × ERC-20-logged × off-chain-reconciled** — re-execution has **no
unique moat**. The only residues where re-execution wins are native-ETH internal legs, fee-on-transfer /
rebasing tokens, and (decisively) **value that leaves the observed chain entirely**.

## Why this merges ① into ② (cross-VM)

Re-execution is uniquely valuable exactly when **value moves where the near chain's logs cannot see it** —
i.e. when one leg of a settlement executes on a **different VM/domain**. That is `probatio-xvm`'s existing
thesis verbatim: prove an EVM pay-leg + an SVM goods-leg were one atomic settlement, as a third party who
is not the broker — both legs re-executed for real (revm + LiteSVM), `settlement_id` recovered from
execution, ed25519-signed; a broker asserting "atomic ✅" over a pay-without-good gets a signed `HALF_OPEN`.

**Single-chain honesty is redundant with logs; cross-VM honesty is where the moat is real.** Probe ① and
probe ② are the same primitive — the defensible version is ②.

## Consequences

- **Do NOT run the 020 settlement capture.** (Task 015's simple native-leg capture may still land on its own
  merits as the Mode-B pipeline proof, but not as a solver-honesty demo.)
- **Refocus the offensive on probe ② (cross-VM settlement honesty), building on `probatio-xvm`.** The next
  question becomes ②'s demand kill: name a day-1 consumer of cross-VM execution-bound settlement honesty
  (cross-VM intent solver / RWA settlement leg / Tempo↔Solana broker).

## Caveats

- Desk analysis of docs, not the deployed GPv2Settlement bytecode; the one load-bearing assumption is
  "compliant ERC-20 ⇒ every value movement emits a `Transfer`." Non-standard tokens are the single-chain
  exception, but too niche to anchor a primitive.
- The cross-VM re-execution moat itself still needs its own demand kill (probe ②) — this finding relocates
  the opening, it does not prove a buyer.

## Sources
- https://docs.cow.fi/cow-protocol/concepts/introduction/solvers
- https://docs.cow.fi/cow-protocol/reference/core/auctions/competition-rules
- https://docs.cow.fi/cow-protocol/reference/core/auctions/accounting
- https://docs.cow.fi/cow-protocol/reference/contracts/core/settlement
