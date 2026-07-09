ROLE: Codex frame-thick reviewer. CC implemented task 012 (Gate A seam) across TWO repos on branches
(intentio: claude/evm-reexec-seam, probatio: claude/probatio-evm-seam). Review the IMPLEMENTATION
adversarially before merge. Implementer (CC) does not review its own work.

READ (diffs on the branches):
- /Users/hiroyusai/src/intentio/crates/intentio-reexec/src/lib.rs   (grown contract + execute() + run_evm)
- /Users/hiroyusai/src/intentio/crates/intentio-reexec/src/bin/reexec-server.rs   (stdio JSON server)
- /Users/hiroyusai/src/probatio/probatio-evm/src/lib.rs             (client + decode + normalize)
- /Users/hiroyusai/src/probatio/probatio-evm/tests/anti_stub.rs     (the anti-stub)
- /Users/hiroyusai/src/probatio/probatio-evm/tests/fixtures/*.json  (canonical request + golden)
- /Users/hiroyusai/src/probatio/docs/tasks/012-evm-reexec-seam.md   (the brief + DoD)

VERIFY each DoD item genuinely holds (not stubbed), citing code:
1. Contract growth behavior-preserving: intentio's 4 original tests green + NativeLeg output identical?
   (run `cargo test --manifest-path .../intentio-reexec/Cargo.toml`)
2. execute() post-state storage is BOUNDED (written ∪ return_slots), no revm types cross the boundary?
   Is the `code_hex only if changed` logic (prestate_code set + KECCAK_EMPTY) correct? Is the extra
   `0x000..000` beneficiary account in post_state expected/harmless?
3. reexec-server schema matches Q1 (req_id, return_slots, 0x-hex ints, storage map bound). U256 `{:#x}`
   strips leading zeros — is the client's `normalize_hex` comparison robust for values with leading
   zero bytes? Any request that breaks parsing (empty input_hex, create kind, missing to)?
4. Isolation: `grep -E '^name = "(revm|revm-.*|c-kzg)"' probatio-evm/Cargo.lock` empty? Confirm the
   client truly links nothing from intentio-reexec (process boundary only).
5. Anti-stub STRENGTH: does the test actually prove a LIVE round-trip (live==golden on captured child
   stdout), and does the varied-input case defeat a shadow-Rust backend? Is the bypass encoded as a
   real red (assert_ne divergence) sufficient, or should it spawn an actual bypass mutant?

Also flag: golden fragility (serde_json key order / gas_used stability across revm patch) — is pinning
`revm =38.0.0` enough, and should the golden test tolerate gas drift or stay exact? Any Gate-A creep
(perp/verifier logic that should NOT be here yet)?

OUTPUT: write /Users/hiroyusai/src/probatio/reviews/012-seam-impl-review.md:
Verdict (MERGE / MERGE-WITH-NITS / CHANGES-NEEDED), per-DoD pass/fail with code cites, anti-stub
soundness, and any required changes before merge to master. Terse.
