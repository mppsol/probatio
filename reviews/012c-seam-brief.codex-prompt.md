ROLE: Codex frame-thick reviewer. Two things in one pass.

PART 1 — confirm the 3 APPROVE-WITH-CHANGES items from your v2 re-review are now closed in the design:
READ /Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md (see "v2.1 fixes" in Rework log).
- CR1: §3 now says the contract growth is source-breaking → behavior-preserving via #[non_exhaustive] + builders +
  intentio call-site migration. Is that a correct, sufficient compat story? Any remaining source-break?
- CR4: §6 "Action→tx mapping" (1 action = 1 tx = 1 snapshot step; slot-end for BASELINE; per-action for 1.5c-bis
  requiring a world.rs change). Is the slot/tx correspondence now unambiguous and parity-testable?
- CR6: §9.3 anti-stub anchored to compiled bytecode + golden reexec-server JSON, keccak-derived slot, bypass-mutant-red.
  Does this genuinely close the shadow-Rust loophole?

PART 2 — brief-review the first task before CC implements (implementer never reviews own work):
READ /Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md
- Is Gate A scoped tightly (no perp/verifier creep)?
- Q1 frozen JSON schema: complete + foot-gun-free? (U256 as 0x-hex, call vs create, storage map size bound, log shape)
- Does the seam-level anti-stub (keccak-derived slot fixture) defeat a shadow-Rust backend at the SEAM?
- Is "no revm/c-kzg in probatio-evm's Cargo.lock" the right isolation assertion, and is it checkable as written?
- Any DoD item that could pass while stubbed?

OUTPUT: write to /Users/hiroyusai/src/probatio/reviews/012-seam-brief-review.md:
Verdict (READY-TO-IMPLEMENT / CHANGES-NEEDED), Part-1 per-item closed?/not, Part-2 findings on the brief,
and the minimal changes (if any) before CC starts coding task 012. Terse.
