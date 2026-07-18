# Task 020 — K2/cross-VM demand desk-check (probe ②)

Author: CC (frame-thin). Date: 2026-07-15. **No RPC / no capture spent — desk analysis of the cross-chain
intent-settlement landscape.** Follows `020-k1-finding.md` (which merged probe ① into probe ②).
Decision: **probe ② (cross-VM settlement honesty) is DEMAND-WEAK for the crypto-native buyer; it is NOT the
vehicle for a personal "attack now."** probatio-xvm remains a valid slow-burn *regulated/institutional* bet.

## Question

probatio-xvm's build is done (STAGE-0 XVM complete); its own memo says "the next real constraint is DEMAND
(first solver/intent-network buyer)." K1 relocated the re-execution moat here (cross-VM = where a leg is
invisible to the near chain's logs). So: **is there a day-1 buyer for third-party, re-execution-based
cross-VM settlement-honesty proofs?**

## Evidence (cross-chain intent-settlement landscape, 2026)

The mainstream cross-VM intent bridges — **Mayan Swift** (EVM↔Solana, Wormhole-based auction), **deBridge
DLN**, **Across** (largest by volume, UMA Optimistic Oracle) — **already enforce atomicity on-chain**:
- "Atomic settlement is enforced on-chain by the settlement contract: either the user receives the
  destination asset or the source funds are released back. **The user does not need to trust the solver.**"
- Formalized as: user signs "pay X on A iff I receive Y on B"; the solver fills destination and claims
  origin funds **against a proof**; the intent contract **enforces atomicity — the solver only gets paid if
  the user got their asset.**
- Verification is already provided by: cross-chain messaging (Wormhole VAAs), **optimistic oracles (UMA, in
  Across)** with dispute windows, and solver **collateral + slashing**.

## Verdict

The exact guarantee probatio-xvm sells — "prove the two legs were one atomic settlement, as a third party
who is not the broker" — is **already produced on-chain** by the settlement contract + messaging/oracle +
slashing. A third-party re-execution verifier is **redundant with the protocol's own enforcement** for the
crypto-native intent-bridge buyer. This is the **same structural redundancy K1 found for single-chain CoW**,
one layer up.

Residual roles where re-execution could matter:
- **Optimistic dispute-window watcher / fisherman** (raise a dispute when a solver posts a false proof and
  the user won't). Real, but **commoditized, protocol-incentivized (bond/reward, not a paying customer),**
  and living inside the most-capitalized infra layer (Wormhole / LayerZero / Chainlink CCIP / UMA).
- **Messaging-layer compromise detection** — competing head-on with the same infra giants. Not a solo lane.

## Where demand DOES survive (and why it's not the now-offensive)

**Institutional / regulated cross-VM settlement audit** — an independent third party attesting settlement
finality/atomicity *because compliance requires a non-venue attestor*, not because the contract fails to
enforce it (Tempo↔Solana, EU AI Act audit obligations; cf. "Institutional Cross-Chain Settlement",
Chainlink). This is real — but probatio-xvm's own demand forecast already dates it **2027-2028,
regulation-driven, institutional**, i.e. the **SBI day-job lane**, not the personal indie offensive Hiro is
trying to open now.

## Consequence for the 3-probe offensive

- ① (single-chain honesty): killed (K1).
- ② (cross-VM honesty): no day-1 personal-lane buyer; redundant-with-enforcement (crypto-native) or
  deferred+institutional. **probatio-xvm not dead — just not the "attack now" vehicle.**
- **③ (a NEW core mechanism lean-state uniquely unlocks): the last standing candidate for a personal
  offensive, and the one that matches Hiro's stated want — a mechanism people use directly, not a meta-tool
  that verifies someone else's finance.** Untested; apply the same desk-kill discipline before building.

## Caveats

- Landscape-level analysis, not a per-protocol contract audit; a specific niche bridge with *weak* on-chain
  atomicity could be a narrow exception, but that inverts the pitch (you'd be selling to the worst-secured
  venues) and is not a durable lane.
- "No day-1 buyer" is a demand judgement, not proof one can't emerge — but per `feedback_demand_not_feasibility`
  the burden is a nameable payer now, and none survived.

## Sources
- https://eco.com/support/en/articles/15264361-what-are-cross-chain-intents-2026-guide-to-intent-based-routing
- https://debridge.com/learn/guides/top-7-solana-bridge-2026/
- https://medium.com/@to.epochprotocol/intents-and-solver-settlements-for-cross-chain-bridging-in-web3-9b666d85ab1c
- https://chain.link/article/institutional-cross-chain-settlement
