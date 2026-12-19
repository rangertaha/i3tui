#!/usr/bin/env python3
"""A stand-in market and broker for the examples, until the real simulators.

As a market it walks twelve prices and prints Table JSON lines on three
topics: "quotes" (a row a stock), "depth" (each stock's book, ten levels a
side) and "candles" (five second candles). Each topic starts with its
schema and a snapshot, then sends upserts.

With --broker it listens on --port for order events, one JSON line each,
and answers each with the order's row, filled or rejected.

With --close it's an end-of-day script instead: it prints its progress as
{"progress": ...} lines and ends.
"""
import argparse
import datetime
import json
import random
import socket
import sys
import time

STOCKS = [
    ("AAPL", "Apple", 188.77), ("MSFT", "Microsoft", 411.18),
    ("NVDA", "Nvidia", 120.63), ("AMZN", "Amazon", 179.34),
    ("TSLA", "Tesla", 237.65), ("NFLX", "Netflix", 599.84),
    ("GOOGL", "Alphabet", 167.20), ("META", "Meta", 497.50),
    ("JPM", "JPMorgan", 198.40), ("AMD", "AMD", 142.10),
    ("IBM", "IBM", 186.64), ("ORCL", "Oracle", 141.30),
]
TICK = 0.01
DEPTH = 10
CANDLE = 5
KEPT = 120


def send(topic, change):
    change["topic"] = topic
    print(json.dumps(change), flush=True)


def stamp(at):
    return at.strftime("%Y-%m-%dT%H:%M:%S")


def period(at):
    return at.replace(microsecond=0) - datetime.timedelta(seconds=at.second % CANDLE)


class Stock:
    def __init__(self, symbol, name, last, rng):
        self.symbol, self.name, self.prev, self.last = symbol, name, last, last
        self.volume = rng.randint(40, 900) * 10_000
        self.candles = []

    def quote(self):
        p = lambda x: f"{x:.2f}"
        return {
            "key": self.symbol, "symbol": self.symbol, "name": self.name,
            "bid": p(self.last - TICK), "ask": p(self.last + TICK), "last": p(self.last),
            "change": p((self.last - self.prev) / self.prev * 100),
            "volume": self.volume,
            "context": {"type": "fdc3.instrument", "name": self.name, "id": {"ticker": self.symbol}},
        }

    def book(self, rng):
        s = self.symbol
        rows = [
            {"key": f"{s} tick", "symbol": s, "side": "tick", "price": TICK},
            {"key": f"{s} trade", "symbol": s, "side": "trade", "price": round(self.last, 2)},
        ]
        for side, step in (("bid", -TICK), ("ask", TICK)):
            for n in range(DEPTH):
                price = round(self.last + step * (n + 1), 2)
                size = rng.randint(2, 60) * 100
                rows.append({"key": f"{s} {side} {n}", "symbol": s, "side": side, "price": price, "size": size})
        return rows

    def trade(self, at, price, size):
        self.last, self.volume = price, self.volume + size
        start = period(at)
        if self.candles and self.candles[-1]["start"] == start:
            c = self.candles[-1]
            c["high"], c["low"] = max(c["high"], price), min(c["low"], price)
            c["close"], c["volume"] = price, c["volume"] + size
        else:
            open_ = self.candles[-1]["close"] if self.candles else price
            self.candles.append({"start": start, "open": open_, "high": max(open_, price),
                                 "low": min(open_, price), "close": price, "volume": size})
        return self.candle(self.candles[-1])

    def candle(self, c):
        return {"key": f"{self.symbol} {stamp(c['start'])}", "symbol": self.symbol,
                "time": stamp(c["start"]), "open": round(c["open"], 2), "high": round(c["high"], 2),
                "low": round(c["low"], 2), "close": round(c["close"], 2), "volume": c["volume"]}


def walk(stock, rng):
    price = stock.last * (1.0 + rng.gauss(0.0, 0.0008))
    return max(TICK, round(round(price / TICK) * TICK, 2)), rng.randint(1, 20) * 100


def market(symbols, seed, speed):
    rng = random.Random(seed)
    stocks = [Stock(s, n, p, rng) for s, n, p in STOCKS if not symbols or s in symbols]
    # A few minutes of history, so the candles have something to show.
    now = datetime.datetime.now()
    for back in range(KEPT * CANDLE, 0, -1):
        for s in stocks:
            s.trade(now - datetime.timedelta(seconds=back), *walk(s, rng))
    for s in stocks:
        s.prev = s.candles[0]["open"]
    cols = lambda *keys: {"columns": [{"key": k} for k in keys]}
    send("quotes", {"schema": cols("symbol", "name", "bid", "ask", "last", "change", "volume"),
                    "status": "live"})
    send("quotes", {"rows": [s.quote() for s in stocks]})
    send("depth", {"schema": cols("symbol", "side", "price", "size")})
    send("depth", {"rows": [row for s in stocks for row in s.book(rng)]})
    send("candles", {"schema": cols("symbol", "time", "open", "high", "low", "close", "volume")})
    send("candles", {"rows": [s.candle(c) for s in stocks for c in s.candles]})
    while True:
        time.sleep(1.0 / max(speed, 0.01))
        now = datetime.datetime.now()
        moved = [s for s in stocks if rng.random() < 0.5]
        candles, gone = [], []
        for s in moved:
            candles.append(s.trade(now, *walk(s, rng)))
            if len(s.candles) > KEPT:
                gone.append(s.candle(s.candles.pop(0))["key"])
        if moved:
            send("quotes", {"upsert": [s.quote() for s in moved]})
            send("depth", {"upsert": [row for s in moved for row in s.book(rng)]})
            send("candles", {"upsert": candles})
        if gone:
            send("candles", {"remove": gone})


def answer(order, n):
    """An order event as its row: the ladder's, or the ticket's fdc3.order."""
    if "order" in order:
        d = order["order"].get("details", {})
        symbol = d.get("product", {}).get("id", {}).get("ticker", "")
        side, qty = d.get("side", ""), d.get("quantity", 0)
        price = d.get("limitPrice", d.get("stopPrice"))
    else:
        symbol, side, qty, price = (order.get(k) for k in ("symbol", "side", "qty", "price"))
    ok = bool(symbol) and isinstance(qty, (int, float)) and qty > 0
    return {"key": f"o{n}", "symbol": symbol, "side": side, "qty": qty,
            "price": price, "status": "filled" if ok else "rejected"}


def broker(port):
    server = socket.create_server(("127.0.0.1", port))
    print(json.dumps({"status": f"listening on {port}"}), flush=True)
    n = 0
    while True:
        conn, _ = server.accept()
        with conn, conn.makefile("rw") as io:
            io.write(json.dumps({"schema": {"columns": [{"key": "symbol"}, {"key": "status"}]}}) + "\n")
            io.flush()
            for line in io:
                try:
                    event = json.loads(line)
                except ValueError:
                    continue
                if event.get("event") == "order":
                    n += 1
                    row = answer(event, n)
                    print(json.dumps(row), flush=True)
                    io.write(json.dumps({"upsert": [row]}) + "\n")
                    io.flush()


def close(steps):
    for i in range(1, steps + 1):
        time.sleep(0.3)
        print(json.dumps({"progress": i / steps, "message": f"step {i} of {steps}"}), flush=True)
    print("close done", flush=True)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--symbols", default="")
    p.add_argument("--seed", type=int, default=7)
    p.add_argument("--speed", type=float, default=5.0, help="steps a second")
    p.add_argument("--broker", action="store_true")
    p.add_argument("--port", type=int, default=7002)
    p.add_argument("--close", action="store_true")
    p.add_argument("--steps", type=int, default=10)
    a = p.parse_args()
    try:
        if a.close:
            close(a.steps)
        elif a.broker:
            broker(a.port)
        else:
            market([s for s in a.symbols.split(",") if s], a.seed, a.speed)
    except (BrokenPipeError, KeyboardInterrupt):
        sys.exit(0)


if __name__ == "__main__":
    main()
