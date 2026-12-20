#!/usr/bin/env python3
"""A simulated broker: orders, amends and cancels in, each order's
status, its fills and your positions with their P&L out.

It runs its own copy of market.py's market from the same seed, so it
fills against the prices the market writes. It follows
docs/extend/simulators.md, so it writes the same lines, byte for byte,
as the Rust version in crates/i3tui-sims. Standard library only.

    python3 broker.py                                  # orders on standard input
    python3 broker.py --listen tcp:7002                # a service
    python3 broker.py --fast --steps 500 --script orders.jsonl
"""
import json
import sys

from market import Market, Out, Pace, flags, money, stamp, write

MAX_QTY = 100000
MAX_VALUE = 1000000000
FILLS_KEPT = 200
ORDERS_KEPT = 500
LIVE = ("working", "part-filled")
BIG = 1 << 64


def is_number(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool)


def is_whole(v):
    """A whole number that fits in 64 bits, as serde_json reads one."""
    return isinstance(v, int) and not isinstance(v, bool) and -(1 << 63) <= v < BIG


def four(x):
    """Ten-thousandths, as a JSON number with four places."""
    return x / 10000


def text(d, key, default):
    """d[key] if it's text, "" if it's anything else, default if it's missing."""
    if not isinstance(d, dict) or key not in d:
        return default
    v = d[key]
    return v if isinstance(v, str) else ""


def check_qty(present, v):
    whole = "quantity should be a whole number above 0"
    if not present or not is_whole(v):
        return None, whole
    if v >= 1 << 63:
        return None, f"quantity is over {MAX_QTY}"
    if v < 1:
        return None, whole
    if v > MAX_QTY:
        return None, f"quantity is over {MAX_QTY}"
    return v, None


def check_price(present, v):
    bad = "price should be above 0 and at most 1000000"
    if not present or not is_number(v):
        return None, bad
    if isinstance(v, int):
        if not 0 < v <= 1000000:
            return None, bad
    elif not 0.0 < v <= 1000000.0:
        return None, bad
    x = float(v) * 100.0
    t = round(x)
    if abs(x - t) > 1e-6:
        return None, "price isn't on a tick"
    return int(t), None


def check_band(kind, side, ticks, last):
    if abs(ticks - last) * 10000 > last * 1000:
        return "price is more than 10% from the last"
    if kind == "stop" and ((side == "buy" and ticks <= last) or (side == "sell" and ticks >= last)):
        return "a buy stop should be above the last, a sell stop below"
    return None


def check_value(qty, price):
    if qty * price > MAX_VALUE:
        return f"order value is over {MAX_VALUE // 100}"
    return None


def asked(event):
    """What a new order asked for: symbol, side, type, tif, and its
    quantity and price as (present, value)."""
    if "order" in event:
        order = event["order"]
        details = order.get("details") if isinstance(order, dict) else None
        if not isinstance(details, dict):
            details = None
        product = details.get("product") if details else None
        pid = product.get("id") if isinstance(product, dict) else None
        symbol = pid.get("ticker") if isinstance(pid, dict) else None
        kind = text(details, "orderType", "limit")
        price_key = {"limit": "limitPrice", "stop": "stopPrice"}.get(kind)
        get = lambda key: (details is not None and key in details, (details or {}).get(key))
        return {
            "symbol": symbol if isinstance(symbol, str) else "",
            "side": text(details, "side", ""),
            "type": kind,
            "tif": text(details, "timeInForce", "day"),
            "qty": get("quantity"),
            "price": get(price_key) if price_key else (False, None),
        }
    return {
        "symbol": text(event, "symbol", ""),
        "side": text(event, "side", ""),
        "type": text(event, "type", "limit"),
        "tif": text(event, "tif", "day"),
        "qty": ("qty" in event, event.get("qty")),
        "price": ("price" in event, event.get("price")),
    }


class Order:
    def __init__(self, n, a, time_, born):
        self.n = n
        self.symbol, self.side, self.type, self.tif = a["symbol"], a["side"], a["type"], a["tif"]
        self.at = 0
        self.qty, self.price, self.filled, self.value = 0, None, 0, 0
        self.status, self.reason = "working", ""
        self.time, self.born, self.triggered = time_, born, False

    def id(self):
        return f"o{self.n}"

    def row(self):
        return {
            "key": self.id(), "id": self.id(), "symbol": self.symbol, "side": self.side,
            "type": self.type, "tif": self.tif, "qty": self.qty,
            "price": money(self.price) if self.price is not None else None,
            "filled": self.filled,
            "avg": four(self.value * 100 // self.filled) if self.filled > 0 else None,
            "status": self.status, "reason": self.reason, "time": stamp(self.time),
        }


class Position:
    def __init__(self):
        self.qty, self.cost, self.realized = 0, 0, 0

    def fill(self, side, q, p):
        way = 1 if side == "buy" else -1
        if self.qty == 0 or (self.qty > 0) == (way > 0):
            self.cost += q * p
            self.qty += way * q
            return
        held = abs(self.qty)
        closed = min(q, held)
        part = self.cost * closed // held
        if self.qty > 0:
            self.realized += closed * p - part
        else:
            self.realized += part - closed * p
        self.cost -= part
        self.qty += way * closed
        left = q - closed
        if left > 0:
            self.cost = left * p
            self.qty = way * left
        if self.qty == 0:
            self.cost = 0

    def unrealized(self, last):
        if self.qty >= 0:
            return last * self.qty - self.cost
        return self.cost - last * abs(self.qty)


def alert(what, shown, row, why):
    return {"topic": "orders", "alert": {"level": "warn", "text": f"{what} {shown}: {why}", "row": row}}


class Broker:
    def __init__(self, seed=7, symbols=(), volatility=4):
        self.market = Market(seed, symbols, volatility).warm()
        self.pending = []  # [due, event], in the order they came
        self.orders = []
        self.next_order = 1
        self.fills = []
        self.next_fill = 1
        self.positions = [None] * len(self.market.stocks)

    def receive(self, event):
        nxt = self.market.step + 1
        s = event.get("step") if isinstance(event, dict) else None
        due = max(s, nxt) if is_whole(s) else nxt
        self.pending.append([due, event])

    def snapshot(self):
        positions = [self.position_row(i, p) for i, p in enumerate(self.positions) if p is not None]
        return [
            {"topic": "orders", "schema": ORDER_SCHEMA},
            {"topic": "orders", "rows": [o.row() for o in self.orders]},
            {"topic": "fills", "schema": FILL_SCHEMA},
            {"topic": "fills", "rows": list(self.fills)},
            {"topic": "positions", "schema": POSITION_SCHEMA},
            {"topic": "positions", "rows": positions},
        ]

    def next_step(self):
        moves = self.market.advance()
        step = self.market.step
        out = []
        due = [e for at, e in self.pending if at <= step]
        self.pending = [p for p in self.pending if p[0] > step]
        for event in due:
            self.apply(event, out)
        touched = [False] * len(self.positions)
        self.fill(step, touched, out)
        stirred = [False] * len(self.positions)
        for i in moves.moved:
            stirred[i] = True
        rows = [self.position_row(i, p) for i, p in enumerate(self.positions)
                if p is not None and (touched[i] or (stirred[i] and p.qty != 0))]
        if rows:
            out.append({"topic": "positions", "upsert": rows})
        return out, moves.dt

    def position_row(self, at, p):
        s = self.market.stocks[at]
        u = p.unrealized(s.last)
        return {
            "key": s.symbol, "symbol": s.symbol, "qty": p.qty,
            "avg": four(p.cost * 100 // abs(p.qty)) if p.qty != 0 else None,
            "last": money(s.last), "unrealized": money(u), "realized": money(p.realized),
            "pnl": money(u + p.realized),
        }

    def apply(self, event, out):
        if not isinstance(event, dict):
            return
        kind = event.get("event")
        if kind == "order":
            self.new_order(event, out)
        elif kind == "amend":
            self.amend(event, out)
        elif kind == "cancel":
            self.cancel(event, out)

    def new_order(self, event, out):
        a = asked(event)
        order = Order(self.next_order, a, self.market.now, self.market.step)
        self.next_order += 1
        why = self.check_new(a, order)
        if why is not None:
            order.status, order.reason = "rejected", why
        out.append({"topic": "orders", "upsert": [order.row()]})
        self.orders.append(order)
        if len(self.orders) > ORDERS_KEPT:
            for i, o in enumerate(self.orders):
                if o.status not in LIVE:
                    del self.orders[i]
                    out.append({"topic": "orders", "remove": [o.id()]})
                    break

    def check_new(self, a, order):
        at = self.market.find(a["symbol"])
        if at is None:
            return "unknown symbol"
        order.at = at
        if a["side"] not in ("buy", "sell"):
            return "side should be buy or sell"
        if a["type"] not in ("market", "limit", "stop"):
            return "type should be market, limit or stop"
        if a["tif"] not in ("day", "gtc", "ioc", "fok"):
            return "time in force should be day, gtc, ioc or fok"
        qty, why = check_qty(*a["qty"])
        if why:
            return why
        order.qty = qty
        last = self.market.stocks[at].last
        if a["type"] == "market":
            price = last
        else:
            price, why = check_price(*a["price"])
            if why:
                return why
            order.price = price
            why = check_band(a["type"], a["side"], price, last)
            if why:
                return why
        return check_value(qty, price)

    def live(self, event, what):
        """The live order event names, or the alert that says it's none."""
        oid = event.get("id")
        oid = oid if isinstance(oid, str) else None
        if oid is not None:
            for i, o in enumerate(self.orders):
                if o.id() == oid and o.status in LIVE:
                    return i, None
        shown = oid if oid is not None else "?"
        return None, alert(what, shown, oid or "", f"no live order {shown}")

    def amend(self, event, out):
        at, line = self.live(event, "amend")
        if line is not None:
            out.append(line)
            return
        order = self.orders[at]
        last = self.market.stocks[order.at].last
        why, qty, price = None, order.qty, order.price
        if "qty" in event:
            qty, why = check_qty(True, event["qty"])
            if why is None and qty <= order.filled:
                why = f"quantity should be more than the {order.filled} filled"
        if why is None and "price" in event and order.type in ("limit", "stop"):
            price, why = check_price(True, event["price"])
            if why is None:
                why = check_band(order.type, order.side, price, last)
        if why is None:
            why = check_value(qty, price if price is not None else last)
        if why is not None:
            out.append(alert("amend", order.id(), order.id(), why))
            return
        order.qty, order.price, order.time = qty, price, self.market.now
        out.append({"topic": "orders", "upsert": [order.row()]})

    def cancel(self, event, out):
        at, line = self.live(event, "cancel")
        if line is not None:
            out.append(line)
            return
        order = self.orders[at]
        order.status, order.time = "cancelled", self.market.now
        out.append({"topic": "orders", "upsert": [order.row()]})

    def fill(self, step, touched, out):
        now = self.market.now
        room = [[s.sizes[0], s.sizes[10]] for s in self.market.stocks]
        for o in list(self.orders):
            if o.status not in LIVE:
                continue
            s = self.market.stocks[o.at]
            last, bid, ask = s.last, s.bid(), s.ask()
            buy = o.side == "buy"
            price = o.price if o.price is not None else last
            o.triggered = o.triggered or (
                o.type == "stop" and ((buy and last >= price) or (not buy and last <= price)))
            if o.type == "market":
                fillable = True
            elif o.type == "stop":
                fillable = o.triggered
            else:
                fillable = ask <= price if buy else bid >= price
            fresh = o.born == step and o.tif in ("ioc", "fok")
            side = 1 if buy else 0
            left = o.qty - o.filled
            if fresh and o.tif == "fok" and (not fillable or left > room[o.at][side]):
                self.end(o, now, out)
                continue
            q = min(left, room[o.at][side]) if fillable else 0
            if q > 0:
                room[o.at][side] -= q
                self.fill_one(o, q, ask if buy else bid, now, out)
                touched[o.at] = True
            if fresh and o.status in LIVE:
                self.end(o, now, out)

    def end(self, o, now, out):
        o.status, o.time = "cancelled", now
        out.append({"topic": "orders", "upsert": [o.row()]})

    def fill_one(self, o, q, p, now, out):
        o.filled += q
        o.value += q * p
        o.status = "filled" if o.filled == o.qty else "part-filled"
        o.time = now
        fid = f"f{self.next_fill}"
        self.next_fill += 1
        fill = {"key": fid, "id": fid, "order": o.id(), "symbol": o.symbol, "side": o.side,
                "qty": q, "price": money(p), "time": stamp(now)}
        out.append({"topic": "fills", "upsert": [fill]})
        self.fills.append(fill)
        if len(self.fills) > FILLS_KEPT:
            gone = self.fills.pop(0)
            out.append({"topic": "fills", "remove": [gone["key"]]})
        out.append({"topic": "orders", "upsert": [o.row()]})
        if self.positions[o.at] is None:
            self.positions[o.at] = Position()
        self.positions[o.at].fill(o.side, q, p)


ORDER_SCHEMA = {"title": "Orders", "columns": [
    {"key": "id", "name": "Id", "display": True},
    {"key": "symbol", "name": "Symbol"},
    {"key": "side", "name": "Side"},
    {"key": "type", "name": "Type"},
    {"key": "tif", "name": "TIF"},
    {"key": "qty", "name": "Qty", "type": "number"},
    {"key": "price", "name": "Price", "type": "number"},
    {"key": "filled", "name": "Filled", "type": "number"},
    {"key": "avg", "name": "Avg", "type": "number"},
    {"key": "status", "name": "Status"},
    {"key": "reason", "name": "Reason"},
    {"key": "time", "name": "Time", "type": "time"},
]}
FILL_SCHEMA = {"title": "Fills", "columns": [
    {"key": "id", "name": "Id", "display": True},
    {"key": "order", "name": "Order"},
    {"key": "symbol", "name": "Symbol"},
    {"key": "side", "name": "Side"},
    {"key": "qty", "name": "Qty", "type": "number"},
    {"key": "price", "name": "Price", "type": "number"},
    {"key": "time", "name": "Time", "type": "time"},
]}
POSITION_SCHEMA = {"title": "Positions", "columns": [
    {"key": "symbol", "name": "Symbol", "display": True},
    {"key": "qty", "name": "Qty", "type": "number", "sign": True},
    {"key": "avg", "name": "Avg", "type": "number"},
    {"key": "last", "name": "Last", "type": "number", "trend": True},
    {"key": "unrealized", "name": "Unrealized", "type": "number", "sign": True},
    {"key": "realized", "name": "Realized", "type": "number", "sign": True},
    {"key": "pnl", "name": "P&L", "type": "number", "sign": True},
]}


def run_broker(a):
    broker = Broker(a.seed, a.symbols, a.volatility)
    scripted = bool(a.script)
    if scripted:
        with open(a.script, encoding="utf-8") as f:
            for line in f:
                try:
                    broker.receive(json.loads(line))
                except ValueError:
                    continue
    out = Out(a.listen, broker.snapshot, None if scripted else broker.receive)
    if not a.listen:
        out.send(broker.snapshot())
    pace = Pace(a)
    while a.steps == 0 or broker.market.step < a.steps:
        lines, dt = broker.next_step()
        out.send(lines)
        out.wait_until(pace.after(dt))
        if out.input_closed and not a.listen:
            return


def main():
    a = flags("A simulated broker: orders in, statuses, fills and positions out.", broker=True)
    try:
        run_broker(a)
    except (BrokenPipeError, KeyboardInterrupt):
        sys.exit(0)


if __name__ == "__main__":
    main()

__all__ = ["Broker", "write"]
