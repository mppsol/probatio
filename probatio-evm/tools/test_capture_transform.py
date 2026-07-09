#!/usr/bin/env python3
"""Offline unit test for capture_fixture.build_fixture — no RPC. Validates the transform logic against
mock prestateTracer/callTracer/tx/block responses (modeled on intentio's token->ETH scenario)."""
from capture_fixture import build_fixture

SUBJECT = "0x790f117af8169487725a1c3e92828176042cfc88"
ROUTER = "0x111111125421ca6dc452d289314280a0f8842a65"
LEG_WEI = 0x14D1120D7B160000  # 1.5 ETH

TX = {
    "from": SUBJECT, "to": ROUTER, "value": "0x0", "input": "0xabcdef",
    "gas": "0x30d40", "gasPrice": "0x3b9aca00", "type": "0x2", "accessList": [],
    "blockNumber": "0x112a880", "chainId": "0x1",
}
BLK = {
    "number": "0x112a880", "timestamp": "0x66000000", "baseFeePerGas": "0x7",
    "miner": "0xC0FFEE0000000000000000000000000000000000",
    "mixHash": "0x" + "ab" * 32,
}
PRE = {
    SUBJECT: {"balance": "0xde0b6b3a7640000", "nonce": 5},
    ROUTER: {"balance": "0x8ac7230489e80000", "nonce": 1, "code": "0x60006000f3", "storage": {"0x0": "0x1"}},
}
CT = {  # callTracer tree: subject -> router (value 0), router -> subject (1.5 ETH internal)
    "from": SUBJECT, "to": ROUTER, "value": "0x0",
    "calls": [{"from": ROUTER, "to": SUBJECT, "value": hex(LEG_WEI)}],
}


def test_happy():
    fx = build_fixture("0xdead", TX, BLK, PRE, CT, "0x1")
    assert fx["expected_subject_eth_wei"] == hex(LEG_WEI), fx["expected_subject_eth_wei"]
    assert fx["subject"] == SUBJECT and fx["router"] == ROUTER
    assert fx["tx"]["gas_price"] == "0x3b9aca00" and fx["tx"]["caller"] == SUBJECT
    assert fx["block_env"]["prevrandao"] == "0x" + "ab" * 32
    assert fx["block_env"]["basefee"] == "0x7" and fx["block_env"]["coinbase"] == BLK["miner"].lower()
    accts = {a["address"]: a for a in fx["prestate"]}
    assert set(accts) == {SUBJECT, ROUTER}
    assert "code_hex" not in accts[SUBJECT] and accts[SUBJECT]["nonce"] == "0x5"
    assert accts[ROUTER]["code_hex"] == "0x60006000f3"
    assert accts[ROUTER]["storage"] == [["0x0", "0x1"]]
    print("happy: OK")


def test_freeze_rejects_blob():
    try:
        build_fixture("0xdead", {**TX, "type": "0x3"}, BLK, PRE, CT, "0x1")
    except SystemExit as e:
        assert "freeze" in str(e)
        print("freeze-blob: OK")
        return
    raise AssertionError("expected SystemExit for blob tx")


def test_freeze_rejects_access_list():
    try:
        build_fixture("0xdead", {**TX, "accessList": [{"address": ROUTER, "storageKeys": []}]}, BLK, PRE, CT, "0x1")
    except SystemExit as e:
        assert "freeze" in str(e)
        print("freeze-AL: OK")
        return
    raise AssertionError("expected SystemExit for non-empty access list")


if __name__ == "__main__":
    test_happy()
    test_freeze_rejects_blob()
    test_freeze_rejects_access_list()
    print("all transform tests passed")
