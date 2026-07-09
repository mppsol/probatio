// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Anti-stub mutant of MinimalPerp: identical EXCEPT `tradeTo` is a no-op (never flattens). Honest's
/// block-1 flatten therefore does nothing → monitored position stays +100 → measured_delta diverges
/// from the golden (0). Used to prove Gate B snapshots come from real EVM execution: swapping in this
/// bytecode MUST break parity.
contract MinimalPerpBroken {
    struct Position {
        int256 size;
        uint256 avgEntry;
        int256 collateral;
    }

    mapping(address => Position) public positions; // slot 0
    uint256 public mark; // slot 1

    function deposit(int256 collateral) external {
        positions[msg.sender].collateral = collateral;
    }

    function seed(int256 size, uint256 avgEntry, int256 collateral) external {
        Position storage p = positions[msg.sender];
        p.size = size;
        p.avgEntry = avgEntry;
        p.collateral = collateral;
    }

    function crankMark(uint256 m) external {
        mark = m;
    }

    /// BROKEN: does nothing.
    function tradeTo(int256) external {}
}
