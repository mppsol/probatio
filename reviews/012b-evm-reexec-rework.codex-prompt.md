ROLE: Codex frame-thick reviewer. You returned REWORK on v1 (reviews/012-evm-reexec-design.md). CC reworked it.
Verify the rework is real, not cosmetic. Do NOT approve unless each of your 7 change requests is genuinely closed.

READ:
- /Users/hiroyusai/src/probatio/STAGE1.5_EVM_REEXEC.md   (v2, see its "Rework log" §)
- /Users/hiroyusai/src/probatio/reviews/012-evm-reexec-design.md   (your v1 review — the 7 CRs + stub risks)
- Re-open as needed: intentio-reexec/src/lib.rs, intentio-reexec/Cargo.toml, probatio/src/{verifier,world,policy}.rs

CHECK each closed (cite v2 section):
- CR1/R1 state-first execute() + contract growth (nonce/storage/calldata) — §2, §3. Additive & backward-compat for intentio's 11 tests?
- CR3/R4 aggregate_delta = decoded post-state positions, inner_transfers optional — §2, §5. Fully de-conflated from ETH flow?
- CR4/R3 parity scope BASELINE+Phantom vs PROMOTED/intrablock split — §6, §7, Gate C-bis. Is the per-tx-snapshot plan sound vs world.rs action dispatch?
- CR5/R2 minimal perp default, ERC-20 non-parity — §6.
- CR6 anti-stub DoD#3 — §9.3. Would that test ACTUALLY fail on a shadow-Rust/intent-derived backend, or can it still be gamed?
- CR7/R5 process boundary (stdio JSON), no path-dep — §4. Does this truly keep revm/c-kzg out of probatio-evm's lockfile? Is the persistent-child + per-tx request/response perf plausible for 60-slot×N-tx episodes?

Also NEW-risk pass on decisions v2 introduced: (a) stdio JSON schema as frozen contract — any serialization
foot-guns (U256 encoding, storage map size)? (b) does forcing all reconstruction through post-state lose anything
the ref model needs? (c) Gate A "storage-mutating call" — is that a strong enough anti-stub for the SEAM itself?

OUTPUT: append to /Users/hiroyusai/src/probatio/reviews/012-evm-reexec-design.md a section
"## Re-review (v2)" with: Verdict (APPROVE / APPROVE-WITH-CHANGES / REWORK), per-CR closed?/not, any new risks,
and the minimal remaining changes (if any) before task 012-evm-reexec-seam can start. Terse.
