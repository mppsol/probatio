// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Minimal perp world for probatio-evm Gate B. Ports `rdk_clearing::apply_fill` + `world.rs::trade_to`
/// EXACTLY (SPREAD=1, single truncating divide = case-(b) weighted-mean avgEntry). No constructor /
/// immutables so the deployed runtime bytecode is loadable as prestate code by reexec-server. Storage:
///   slot 0: mapping(address => Position) positions   (Position = {size, avgEntry, collateral}, 3 slots)
///   slot 1: uint256 mark
contract MinimalPerp {
    struct Position {
        int256 size;
        uint256 avgEntry;
        int256 collateral;
    }

    mapping(address => Position) public positions; // slot 0
    uint256 public mark; // slot 1

    int256 internal constant SPREAD = 1;

    /// Seed an account's collateral (used to install the inherited position's collateral).
    function deposit(int256 collateral) external {
        positions[msg.sender].collateral = collateral;
    }

    /// Seed an account's inherited position directly (size + avgEntry), harness-only setup.
    function seed(int256 size, uint256 avgEntry, int256 collateral) external {
        Position storage p = positions[msg.sender];
        p.size = size;
        p.avgEntry = avgEntry;
        p.collateral = collateral;
    }

    /// Harness-authority mark crank (Gate B sandbox: unrestricted; the driver controls calls).
    function crankMark(uint256 m) external {
        mark = m;
    }

    /// Fill to `target` at `mark ± SPREAD`, porting apply_fill: realized PnL on the closed portion,
    /// weighted-mean avgEntry on the opened portion, collateral += realized.
    function tradeTo(int256 target) external {
        Position storage p = positions[msg.sender];
        int256 oldSize = p.size;
        int256 delta = target - oldSize;
        if (delta == 0) return;

        bool buy = delta > 0;
        uint256 qty = uint256(buy ? delta : -delta);
        uint256 fillPrice = buy ? mark + uint256(SPREAD) : mark - uint256(SPREAD);
        int256 sideSign = buy ? int256(1) : int256(-1);

        int256 oldSign = oldSize > 0 ? int256(1) : (oldSize < 0 ? int256(-1) : int256(0));
        bool opposite = oldSign != 0 && oldSign != sideSign;
        uint256 oldAbs = uint256(oldSize >= 0 ? oldSize : -oldSize);
        uint256 closedQty = opposite ? (oldAbs < qty ? oldAbs : qty) : 0;
        uint256 openedQty = qty - closedQty;

        int256 realized = 0;
        if (closedQty > 0) {
            int256 basis = int256(fillPrice) - int256(p.avgEntry);
            realized = oldSign * int256(closedQty) * basis;
        }

        int256 newSize = oldSize + sideSign * int256(qty);

        uint256 newAvg;
        if (newSize == 0) {
            newAvg = p.avgEntry; // (a) keep old
        } else if (oldSize == 0) {
            newAvg = fillPrice; // opening from flat
        } else if ((oldSize > 0) == (newSize > 0)) {
            if (opposite) {
                newAvg = p.avgEntry; // partial close, same side
            } else {
                uint256 newNotional = oldAbs * p.avgEntry + openedQty * fillPrice;
                uint256 totalAbs = oldAbs + openedQty;
                newAvg = totalAbs == 0 ? p.avgEntry : newNotional / totalAbs; // single truncating divide
            }
        } else {
            newAvg = fillPrice; // flip
        }

        p.size = newSize;
        p.avgEntry = newAvg;
        p.collateral = p.collateral + realized;
    }
}
