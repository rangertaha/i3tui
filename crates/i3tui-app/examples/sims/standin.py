#!/usr/bin/env python3
"""A stand-in market for the examples' runtime, until the real simulators.

It walks a few prices and prints a quote a second as Table JSON lines.
With --close it's an end-of-day script instead: it prints its progress
as {"progress": …} lines and ends.
"""
import argparse
import json
import random
import sys
import time


def market(symbols, seed, speed):
    rng = random.Random(seed)
    prices = {s: 100.0 + 50.0 * rng.random() for s in symbols}
    print(json.dumps({"status": "live"}), flush=True)
    while True:
        rows = []
        for s in symbols:
            prices[s] *= 1.0 + rng.gauss(0.0, 0.002)
            rows.append({"key": s, "symbol": s, "last": round(prices[s], 2)})
        print(json.dumps({"upsert": rows}), flush=True)
        time.sleep(1.0 / max(speed, 0.01))


def close(steps):
    for i in range(1, steps + 1):
        time.sleep(0.3)
        print(json.dumps({"progress": i / steps, "message": f"step {i} of {steps}"}), flush=True)
    print("close done", flush=True)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--symbols", default="NVDA,AAPL,MSFT")
    p.add_argument("--seed", type=int, default=7)
    p.add_argument("--speed", type=float, default=1.0)
    p.add_argument("--close", action="store_true")
    p.add_argument("--steps", type=int, default=10)
    a = p.parse_args()
    try:
        if a.close:
            close(a.steps)
        else:
            market(a.symbols.split(","), a.seed, a.speed)
    except (BrokenPipeError, KeyboardInterrupt):
        sys.exit(0)


if __name__ == "__main__":
    main()
