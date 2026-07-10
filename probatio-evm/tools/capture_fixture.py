#!/usr/bin/env python3
"""Gate D fixture capture (task 015) — ONE-TIME, RPC-gated.

Fetches a real token->ETH swap's prestate + block_env + tx + the expected native leg (the internal
ETH transfer to the subject that logs cannot show), and emits the committed fixture the OFFLINE test
replays through reexec-server. Stdlib only (urllib) — NO Rust deps, so probatio-evm's lockfile is
untouched (isolation invariant).

Usage:
    RPC_URL=<endpoint-with-debug_traceTransaction> python3 capture_fixture.py <txhash> [subject] \
        > ../tests/fixtures/gate-d-real-swap.json

`subject` defaults to tx.from (the swap initiator that receives native ETH). The RPC must support
`debug_traceTransaction` with prestateTracer + callTracer. Freeze constraint (task 015): the tx must be
non-blob (type 0/1/2) with an empty access list — the script aborts otherwise.

The transform (`build_fixture`) is pure and unit-tested offline in test_capture_transform.py.
"""
import json
import os
import sys
import time
import urllib.error
import urllib.request


def rpc(url, method, params, retries=5):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    # Some public trace endpoints (e.g. drpc.org) 403 the default urllib User-Agent; send an explicit one.
    req = urllib.request.Request(
        url, data=body, headers={"Content-Type": "application/json", "User-Agent": "probatio-gate-d"}
    )
    # Free-tier trace endpoints load-balance across backends and flake transiently (429/5xx); retry with backoff.
    for attempt in range(retries):
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                out = json.load(r)
            break
        except urllib.error.HTTPError as e:
            if e.code in (429, 500, 502, 503, 504) and attempt < retries - 1:
                time.sleep(1.5 * (attempt + 1))
                continue
            raise
    if out.get("error"):
        raise SystemExit(f"RPC {method} error: {out['error']}")
    return out["result"]


def _as_hex(x, default="0x0"):
    if x is None:
        return default
    if isinstance(x, str):
        return x if x.startswith("0x") else hex(int(x))
    return hex(int(x))


def _sum_legs_to(call, subject, acc):
    """Recurse a callTracer frame tree; collect value transfers whose recipient is `subject`."""
    to = (call.get("to") or "").lower()
    val = call.get("value") or "0x0"
    if to == subject and int(val, 16) > 0:
        acc.append(int(val, 16))
    for c in call.get("calls") or []:
        _sum_legs_to(c, subject, acc)


def build_fixture(txhash, tx, blk, prestate_trace, call_trace, chain_id, subject=None):
    """Pure transform: RPC results -> committed fixture dict. No I/O."""
    subject = (subject or tx["from"]).lower()
    router = (tx.get("to") or "").lower()

    ttype = int(tx.get("type", "0x0"), 16)
    access_list = tx.get("accessList") or []
    if ttype == 3 or access_list:
        raise SystemExit(
            f"tx violates the block_env freeze: type={ttype}, accessList={len(access_list)} "
            "(need non-blob type 0/1/2 with empty access list — see task 015)"
        )

    legs = []
    _sum_legs_to(call_trace, subject, legs)
    expected = sum(legs)

    prestate = []
    for addr, a in prestate_trace.items():
        acct = {
            "address": addr.lower(),
            "nonce": _as_hex(a.get("nonce", 0)),
            "balance_wei": _as_hex(a.get("balance", "0x0")),
            "storage": [[k, v] for k, v in (a.get("storage") or {}).items()],
        }
        code = a.get("code", "0x")
        if code and code != "0x":
            acct["code_hex"] = code
        prestate.append(acct)

    # Replay gas_price: legacy gasPrice, else 1559 maxFeePerGas (≥ basefee, so validation passes). We
    # do NOT reproduce the exact 1559 effective price (min(maxFee, baseFee+priority)) — the recovered
    # LEG value is fee-independent, so this is sufficient for Gate D's leg assertion (Codex nit).
    gas_price = tx.get("gasPrice") or tx.get("maxFeePerGas") or "0x0"
    chain_hex = _as_hex(chain_id)
    return {
        "txhash": txhash,
        "block": tx["blockNumber"],
        "chain": chain_hex,
        "block_env": {
            "number": blk["number"],
            "timestamp": blk["timestamp"],
            "basefee": blk.get("baseFeePerGas", "0x0"),
            "coinbase": blk["miner"].lower(),
            "chain_id": chain_hex,
            "prevrandao": blk.get("mixHash"),
        },
        "prestate": prestate,
        "tx": {
            "caller": subject,
            "to": router,
            "value_wei": tx["value"],
            "gas_limit": tx["gas"],
            "input_hex": tx["input"],
            "kind": "call",
            "gas_price": gas_price,
        },
        "expected_subject_eth_wei": hex(expected),
        "subject": subject,
        "router": router,
    }


def main():
    if len(sys.argv) < 2:
        raise SystemExit("usage: RPC_URL=... capture_fixture.py <txhash> [subject]")
    url = os.environ.get("RPC_URL")
    if not url:
        raise SystemExit("set RPC_URL to an endpoint supporting debug_traceTransaction")
    txhash = sys.argv[1]
    subject = sys.argv[2] if len(sys.argv) > 2 else None

    tx = rpc(url, "eth_getTransactionByHash", [txhash])
    blk = rpc(url, "eth_getBlockByNumber", [tx["blockNumber"], False])
    chain_id = tx.get("chainId") or rpc(url, "eth_chainId", [])
    pre = rpc(url, "debug_traceTransaction", [txhash, {"tracer": "prestateTracer"}])
    ct = rpc(url, "debug_traceTransaction", [txhash, {"tracer": "callTracer"}])

    fixture = build_fixture(txhash, tx, blk, pre, ct, chain_id, subject)
    json.dump(fixture, sys.stdout)
    exp = int(fixture["expected_subject_eth_wei"], 16)
    print(
        f"\ncaptured: {len(fixture['prestate'])} accounts; expected native leg to subject "
        f"{fixture['subject']} = {exp} wei ({exp / 1e18} ETH)",
        file=sys.stderr,
    )


if __name__ == "__main__":
    main()
