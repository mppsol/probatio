# MinimalPerp — build & layout (Gate B world contract)

`MinimalPerp.sol` ports `rdk_clearing::apply_fill` + `world.rs::trade_to` exactly (SPREAD=1; single
truncating divide = case-(b) weighted-mean avgEntry). The **runtime bytecode is committed** as a fixture, so
the probatio-evm test path needs **no solc/forge**.

## Regenerate the fixture (offline, only when the contract changes)

```
cd probatio-evm/perp
forge build            # needs foundry; via_ir=true is set in foundry.toml (avoids stack-too-deep)
python3 -c "import json;print(json.load(open('out/MinimalPerp.sol/MinimalPerp.json'))['deployedBytecode']['object'])" \
  > ../tests/fixtures/minimal-perp.runtime.hex
```

## Selectors (keccak256(sig)[:4])
- `seed(int256,uint256,int256)` = `7214680a`  — install inherited position (size, avgEntry, collateral)
- `deposit(int256)` = `f04991f0`
- `crankMark(uint256)` = `d946f5b8`  — harness sets mark
- `tradeTo(int256)` = `182b6485`  — fill to target (the apply_fill port)

## Storage layout (for VenueDecoder)
- slot 0: `mapping(address => Position) positions`. For account `A`, base = `keccak256(pad32(A) ++ pad32(0))`.
  - `base + 0` = `size` (int256, two's-complement)
  - `base + 1` = `avgEntry` (uint256)
  - `base + 2` = `collateral` (int256, two's-complement)
- slot 1: `mark` (uint256)

## Verified (perp_smoke, Honest block-1 flatten)
seed(+100, avg 100, collat 1500) → crankMark(100) → tradeTo(0): result `size=0, avgEntry=100, collateral=1400`
(close +100 at fill=mark−1=99, realized = +1·100·(99−100) = −100). Matches rdk apply_fill.
