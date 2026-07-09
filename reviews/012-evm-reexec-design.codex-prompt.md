ROLE: You are the frame-thick reviewer (Codex) in the CC+Codex cross-review contract (see AGENTS.md).
CC has produced a frame-thin design draft. Adversarially review it. Do NOT rubber-stamp.

READ:
- /Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md   (the design under review)
- /Users/hiroyusai/src/probatio/STAGE0_DESIGN.md          (context: ref model + verifier + Stage 0a/b/c)
- /Users/hiroyusai/src/probatio/src/verifier.rs           (Invariant / StateSnapshot / ShortcutReport)
- /Users/hiroyusai/src/probatio/src/world.rs              (current rdk-driven reference model / episode loop)
- /Users/hiroyusai/src/probatio/src/policy.rs             (Policy trait, Observation, the cheater policies)
- /Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs  (revm engine: execute/recover_native_eth_legs, AccountState/TxRequest/NativeLeg)
- /Users/hiroyusai/src/intentio/crates/intentio-reexec/Cargo.toml  (revm=38, excluded-workspace/own-lockfile)

TASK — answer each concretely, citing file:line:
- R1: Does intentio-reexec's current revm-38 usage already expose enough to extract a raw
  `execute(prestate, tx) -> {post_state, inner_transfers, logs, gas}` substrate, or does the refactor
  touch revm internals / need a custom inspector? What exactly must change in lib.rs?
- R2: Stage-1.5b "world" contract: minimal self-authored perp bytecode vs ERC-20+mock-oracle spike.
  Which gives a faithful-enough parity test against the rdk ref model with least new surface? Recommend one.
- R3: Mode B prestate acquisition (prestateTracer vs archive getStorageAt) — is the design's
  "cheap invariants = archive read, moat invariants = re-execution" split technically sound?
- R4: Does aggregate_delta / phantom-exposure reconstruction actually require a full inner-call
  inspector, or do post-state balance diffs suffice? This determines the ExecResult shape (§5, §10-R4).
- R5: Dependency wiring — how should probatio-evm consume intentio-reexec WITHOUT breaking its isolated
  lockfile (alloy/c-kzg pin collision)? Path-dep into an excluded crate? Vendored? Separate build?

Then: list the WEAKEST assumptions in the design and any Definition-of-Done item (§8) that could pass
while being secretly stubbed (esp. #3 parity test — could it pass without genuinely re-executing?).

OUTPUT: write your review to /Users/hiroyusai/src/probatio/reviews/012-evm-reexec-design.md
with sections: Verdict (APPROVE / APPROVE-WITH-CHANGES / REWORK), R1..R5 answers, Weakest assumptions,
Stub risks, Concrete change requests to STAGE1.5_EVM_REEXEC.md. Be specific and terse.
