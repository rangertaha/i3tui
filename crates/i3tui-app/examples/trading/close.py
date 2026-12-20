#!/usr/bin/env python3
"""End of day: reads your positions from the broker and says each one's
P&L, then the day's. It prints its progress as {"progress": ...} lines,
which the units panel shows as a bar.

    python3 close.py --broker tcp:127.0.0.1:7002

It needs the Python broker, as a service. The rust:broker one has no
socket to read.
"""
import argparse
import json
import socket
import sys
import time


def positions(where, wait):
    """The positions in the broker's snapshot, at where."""
    kind, _, at = where.partition(":")
    if kind == "tcp":
        host, _, port = at.rpartition(":")
        conn = socket.create_connection((host or "127.0.0.1", int(port)), timeout=wait)
    elif kind == "unix":
        conn = socket.socket(socket.AF_UNIX)
        conn.settimeout(wait)
        conn.connect(at)
    else:
        sys.exit(f"--broker should be tcp:HOST:PORT or unix:PATH, not {where}")
    with conn, conn.makefile("r") as lines:
        for line in lines:
            change = json.loads(line)
            if change.get("topic") == "positions" and "rows" in change:
                return change["rows"]
    return []


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--broker", default="tcp:127.0.0.1:7002")
    a = p.parse_args()
    try:
        rows = positions(a.broker, 5)
    except OSError as why:
        sys.exit(f"can't read the broker at {a.broker}: {why}")
    total = 0.0
    for n, row in enumerate(rows, 1):
        time.sleep(0.2)
        total += row["pnl"]
        message = f"{row['symbol']} {row['qty']} shares, P&L {row['pnl']:.2f}"
        print(json.dumps({"progress": n / len(rows), "message": message}), flush=True)
    print(f"close done: {len(rows)} positions, P&L {total:.2f}", flush=True)


if __name__ == "__main__":
    main()
