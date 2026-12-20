#!/usr/bin/env python3
"""A simulated market: quotes, the book, candles, news and alerts.

It follows docs/extend/simulators.md, so from the same seed it writes the
same lines, byte for byte, as the Rust version in crates/i3tui-sims. Every
price is whole ticks and every random draw is splitmix64, written out
here. Standard library only.

    python3 market.py                        # lines on standard output
    python3 market.py --listen tcp:7001      # a service
    python3 market.py --fast --steps 500     # 500 steps, no pacing

broker.py imports this file for the market it fills against, and for
the flags and the service.
"""
import argparse
import datetime
import json
import os
import selectors
import socket
import sys
import time

MASK = (1 << 64) - 1
DEPTH = 10
CANDLE_MS = 5000
CANDLES_KEPT = 120
NEWS_KEPT = 18
WARMUP = 2400
FLOOR = 11
START = datetime.datetime(2026, 1, 5, 9, 30, 0)

# Symbol, name, the price it opens at and yesterday's close, in ticks.
SYMBOLS = [
    ("AAPL", "Apple", 18877, 19050),
    ("MSFT", "Microsoft", 41118, 40999),
    ("NVDA", "Nvidia", 12063, 11845),
    ("AMZN", "Amazon", 17934, 18020),
    ("TSLA", "Tesla", 23765, 24558),
    ("NFLX", "Netflix", 59984, 58999),
    ("GOOGL", "Alphabet", 16720, 16579),
    ("META", "Meta", 49750, 49199),
    ("JPM", "JPMorgan", 19840, 19988),
    ("AMD", "AMD", 14210, 13876),
    ("IBM", "IBM", 18664, 18540),
    ("ORCL", "Oracle", 14130, 14325),
]

# Headline, source, sentiment in hundredths, and the symbol it's about.
HEADLINES = [
    ("Nvidia lifts its outlook on data centre demand", "Bloomberg", 83, "NVDA"),
    ("Tesla deliveries miss as prices fall", "Reuters", -78, "TSLA"),
    ("Apple faces a new EU probe over its app store", "FT", -52, "AAPL"),
    ("Microsoft wins a $9bn cloud contract", "Reuters", 66, "MSFT"),
    ("Amazon opens two more fulfilment hubs", "AP", 31, "AMZN"),
    ("Netflix adds 9m members on its ads tier", "AP", 71, "NFLX"),
    ("Alphabet settles its ad tech case", "WSJ", 44, "GOOGL"),
    ("Meta cuts spending on its headset unit", "Bloomberg", -18, "META"),
    ("JPMorgan sets aside more for bad loans", "FT", -47, "JPM"),
    ("AMD ships its new server chip early", "Reuters", 62, "AMD"),
    ("IBM buys a database start-up", "WSJ", 22, "IBM"),
    ("Oracle misses on cloud revenue", "Bloomberg", -69, "ORCL"),
    ("Regulator opens a probe into Tesla's driver assist", "Reuters", -88, "TSLA"),
    ("Apple's services hit a record quarter", "Bloomberg", 58, "AAPL"),
    ("Nvidia faces new export rules for China", "FT", -63, "NVDA"),
    ("Microsoft raises its dividend by 10%", "AP", 49, "MSFT"),
    ("Amazon workers walk out at three sites", "Reuters", -41, "AMZN"),
    ("AMD gains share in laptops, data shows", "WSJ", 37, "AMD"),
]


class SplitMix64:
    """splitmix64, every sum and product wrapped at 2^64."""

    def __init__(self, seed):
        self.state = seed & MASK

    def next(self):
        self.state = (self.state + 0x9E3779B97F4A7C15) & MASK
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
        return z ^ (z >> 31)

    def below(self, n):
        return self.next() % max(n, 1)

    def between(self, lo, hi):
        return lo + self.below(max(hi - lo, 0) + 1)

    def chance(self, per_mille):
        return self.below(1000) < per_mille


def div0(a, b):
    """a / b, rounded toward zero as Rust's integer division is."""
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def money(ticks):
    """Ticks as a JSON number."""
    return ticks / 100


def price_text(ticks):
    """Ticks as text with two places."""
    sign = "-" if ticks < 0 else ""
    t = abs(ticks)
    return f"{sign}{t // 100}.{t % 100:02d}"


def stamp(ms):
    """The time ms virtual milliseconds into the session."""
    at = START + datetime.timedelta(seconds=ms // 1000)
    return at.strftime("%Y-%m-%dT%H:%M:%S")


def write(line):
    """A line as every version writes it: compact, keys in order."""
    return json.dumps(line, separators=(",", ":"))


class Stock:
    def __init__(self, symbol, name, last, prev, rng):
        self.symbol, self.name, self.last, self.prev = symbol, name, last, prev
        self.volume = rng.between(40, 900) * 10000
        self.sizes = [rng.between(2, 60) * 100 for _ in range(DEPTH * 2)]
        self.traded = 0
        self.candles = []  # [start, open, high, low, close, volume], oldest first

    def bid(self):
        return self.last - 1

    def ask(self):
        return self.last + 1

    def change_bp(self):
        return div0((self.last - self.prev) * 10000, self.prev)

    def context(self):
        return {"type": "fdc3.instrument", "name": self.name, "id": {"ticker": self.symbol}}

    def quote(self):
        return {
            "key": self.symbol, "symbol": self.symbol, "name": self.name,
            "bid": price_text(self.bid()), "ask": price_text(self.ask()),
            "last": price_text(self.last), "change": price_text(self.change_bp()),
            "volume": self.volume, "context": self.context(),
        }

    def moved(self):
        return {
            "key": self.symbol,
            "bid": price_text(self.bid()), "ask": price_text(self.ask()),
            "last": price_text(self.last), "change": price_text(self.change_bp()),
            "volume": self.volume,
        }

    def book(self, with_tick, rows):
        s = self.symbol
        if with_tick:
            rows.append({"key": f"{s} tick", "symbol": s, "side": "tick", "price": money(1)})
        rows.append({"key": f"{s} trade", "symbol": s, "side": "trade",
                     "price": money(self.last), "size": self.traded})
        for side, inside, step, at in (("bid", self.bid(), -1, 0), ("ask", self.ask(), 1, DEPTH)):
            for n in range(DEPTH):
                rows.append({"key": f"{s} {side} {n}", "symbol": s, "side": side,
                             "price": money(inside + step * n), "size": self.sizes[at + n]})

    def candle_row(self, c):
        t = stamp(c[0])
        return {"key": f"{self.symbol} {t}", "symbol": self.symbol, "time": t,
                "open": money(c[1]), "high": money(c[2]), "low": money(c[3]),
                "close": money(c[4]), "volume": c[5]}

    def trade(self, now, price, size):
        """Takes a trade into the candles, giving the key of one that went."""
        start = now - now % CANDLE_MS
        if self.candles and self.candles[-1][0] == start:
            c = self.candles[-1]
            c[2], c[3], c[4], c[5] = max(c[2], price), min(c[3], price), price, c[5] + size
            return None
        open_ = self.candles[-1][4] if self.candles else price
        self.candles.append([start, open_, max(open_, price), min(open_, price), price, size])
        if len(self.candles) > CANDLES_KEPT:
            gone = self.candles.pop(0)
            return f"{self.symbol} {stamp(gone[0])}"
        return None


class Moves:
    def __init__(self, dt):
        self.dt, self.moved, self.gone = dt, [], []
        self.news, self.old_news, self.alert = False, None, None


class Market:
    def __init__(self, seed=7, symbols=(), volatility=4):
        self.rng = SplitMix64(seed)
        self.volatility = max(volatility, 0)
        known = {s[0]: s for s in SYMBOLS}
        picked = list(symbols) or [s[0] for s in SYMBOLS]
        self.stocks = []
        for symbol in picked:
            _, name, last, prev = known.get(symbol, (symbol, symbol, 10000, 10000))
            self.stocks.append(Stock(symbol, name, last, prev, self.rng))
        self.news_due = self.rng.between(2000, 8000)
        self.alert_due = self.rng.between(6000, 14000)
        self.now = 0
        self.step = 0
        self.news = []  # [n, headline index, sentiment, time]
        self.next_news = 1

    def warm(self):
        for _ in range(WARMUP):
            self.advance()
        self.step = 0
        return self

    def find(self, symbol):
        for i, s in enumerate(self.stocks):
            if s.symbol == symbol:
                return i
        return None

    def advance(self):
        rng = self.rng
        moves = Moves(rng.between(100, 400))
        self.now += moves.dt
        self.step += 1
        for at, s in enumerate(self.stocks):
            if not rng.chance(500):
                continue
            span = max(1, div0(s.last * self.volatility, 10000))
            delta = rng.between(-span, span)
            size = rng.between(1, 20) * 100
            s.last = max(FLOOR, s.last + delta)
            s.volume += size
            s.traded = size
            for i in range(DEPTH * 2):
                s.sizes[i] = rng.between(2, 60) * 100
            gone = s.trade(self.now, s.last, size)
            if gone is not None:
                moves.gone.append(gone)
            moves.moved.append(at)
        if self.now >= self.news_due:
            self.headline()
            moves.news = True
            if len(self.news) > NEWS_KEPT:
                moves.old_news = f"n{self.news.pop(0)[0]}"
            self.news_due = self.now + rng.between(8000, 18000)
        if self.now >= self.alert_due:
            moves.alert = self.alert()
            self.alert_due = self.now + rng.between(14000, 30000)
        return moves

    def headline(self):
        traded = [i for i, h in enumerate(HEADLINES) if self.find(h[3]) is not None]
        candidates = traded or list(range(len(HEADLINES)))
        at = candidates[(self.next_news - 1) % len(candidates)]
        sentiment = min(100, max(-100, HEADLINES[at][2] + self.rng.between(-10, 10)))
        self.news.append([self.next_news, at, sentiment, self.now])
        self.next_news += 1

    def alert(self):
        best = None
        for s in self.stocks:
            if best is None or abs(s.change_bp()) > abs(best.change_bp()):
                best = s
        if best is None:
            return None
        bp = best.change_bp()
        level = "warn" if abs(bp) >= 200 else "info"
        way = "up" if bp >= 0 else "down"
        return (level, f"{best.symbol} {way} {price_text(abs(bp))}% on the day", best.symbol)

    def news_row(self, n):
        headline, source, _, symbol = HEADLINES[n[1]]
        at = self.find(symbol)
        name = self.stocks[at].name if at is not None else symbol
        return {"key": f"n{n[0]}", "headline": headline, "source": source,
                "time": stamp(n[3]), "sentiment": money(n[2]), "symbol": symbol,
                "context": {"type": "fdc3.instrument", "name": name, "id": {"ticker": symbol}}}

    def clock(self):
        return {"topic": "clock", "time": stamp(self.now), "step": self.step}

    def snapshot(self):
        depth = []
        for s in self.stocks:
            s.book(True, depth)
        candles = [s.candle_row(c) for s in self.stocks for c in s.candles]
        return [
            {"topic": "quotes", "schema": QUOTE_SCHEMA},
            {"topic": "quotes", "rows": [s.quote() for s in self.stocks]},
            {"topic": "depth", "schema": DEPTH_SCHEMA},
            {"topic": "depth", "rows": depth},
            {"topic": "candles", "schema": CANDLE_SCHEMA},
            {"topic": "candles", "rows": candles},
            {"topic": "news", "schema": NEWS_SCHEMA},
            {"topic": "news", "rows": [self.news_row(n) for n in self.news]},
            self.clock(),
        ]

    def lines(self, moves):
        out = []
        if moves.moved:
            moved = [self.stocks[i] for i in moves.moved]
            out.append({"topic": "quotes", "upsert": [s.moved() for s in moved]})
            depth = []
            for s in moved:
                s.book(False, depth)
            out.append({"topic": "depth", "upsert": depth})
            out.append({"topic": "candles", "upsert": [s.candle_row(s.candles[-1]) for s in moved]})
        if moves.gone:
            out.append({"topic": "candles", "remove": moves.gone})
        if moves.news:
            out.append({"topic": "news", "upsert": [self.news_row(self.news[-1])]})
        if moves.old_news is not None:
            out.append({"topic": "news", "remove": [moves.old_news]})
        if moves.alert is not None:
            level, text, row = moves.alert
            out.append({"topic": "alerts", "alert": {"level": level, "text": text, "row": row}})
        out.append(self.clock())
        return out

    def next_step(self):
        moves = self.advance()
        return self.lines(moves), moves.dt


QUOTE_SCHEMA = {"title": "Quotes", "columns": [
    {"key": "symbol", "name": "Symbol", "display": True},
    {"key": "name", "name": "Name"},
    {"key": "bid", "name": "Bid", "type": "number", "trend": True, "tone": "buy"},
    {"key": "ask", "name": "Ask", "type": "number", "trend": True, "tone": "sell"},
    {"key": "last", "name": "Last", "type": "number", "trend": True},
    {"key": "change", "name": "Chg %", "type": "number", "sign": True},
    {"key": "volume", "name": "Volume", "type": "number"},
]}
DEPTH_SCHEMA = {"title": "Depth", "columns": [
    {"key": "symbol"},
    {"key": "side"},
    {"key": "price", "type": "number"},
    {"key": "size", "type": "number"},
]}
CANDLE_SCHEMA = {"title": "Candles", "columns": [
    {"key": "symbol"},
    {"key": "time", "type": "time"},
    {"key": "open", "type": "number"},
    {"key": "high", "type": "number"},
    {"key": "low", "type": "number"},
    {"key": "close", "type": "number"},
    {"key": "volume", "type": "number"},
]}
NEWS_SCHEMA = {"title": "News", "columns": [
    {"key": "headline", "name": "Headline", "display": True},
    {"key": "source", "name": "Source"},
    {"key": "time", "name": "Time", "type": "time"},
    {"key": "sentiment", "name": "Sentiment", "type": "number", "trend": True, "sign": True},
    {"key": "symbol", "name": "Symbol"},
]}


# The flags, the pacing and the service, which broker.py shares.

def flags(about, broker=False):
    p = argparse.ArgumentParser(description=about)
    p.add_argument("--seed", type=int, default=7, help="the seed, 0 to 2^64 - 1")
    p.add_argument("--symbols", default="", help="the symbols, like NVDA,AAPL; all twelve when left out")
    p.add_argument("--speed", type=float, default=1.0, help="how fast the virtual clock runs")
    p.add_argument("--volatility", type=int, default=4, help="the most a price moves a step, in basis points")
    p.add_argument("--fast", action="store_true", help="no pacing: steps run back to back")
    p.add_argument("--steps", type=int, default=0, help="stop after this many steps, 0 for never")
    p.add_argument("--listen", default="", help="tcp:PORT or unix:PATH, to run as a service")
    if broker:
        p.add_argument("--script", default="", help="read the orders from this file")
    a = p.parse_args()
    a.symbols = [s for s in a.symbols.split(",") if s]
    if not (a.speed > 0 and a.speed != float("inf")):
        a.speed = 1.0
    return a


class Pace:
    """When each step is due: the virtual time so far over the speed."""

    def __init__(self, a):
        self.start, self.virtual_ms, self.speed, self.fast = time.monotonic(), 0, a.speed, a.fast

    def after(self, dt):
        self.virtual_ms += dt
        if self.fast:
            return time.monotonic()
        return self.start + self.virtual_ms / self.speed / 1000


class Out:
    """Where the lines go: standard output, or every connection to a
    service. A new connection gets snapshot() first. Events read from
    standard input or a connection go to on_event, if it's given."""

    def __init__(self, listen, snapshot, on_event=None):
        self.snapshot, self.on_event = snapshot, on_event
        self.sel = selectors.DefaultSelector()
        self.server = None
        self.clients = {}
        self.input_closed = False
        if listen:
            self.server = bind(listen)
            self.server.setblocking(False)
            self.sel.register(self.server, selectors.EVENT_READ, "accept")
            print(f"listening on {listen}", file=sys.stderr, flush=True)
        elif on_event is not None:
            os.set_blocking(sys.stdin.fileno(), False)
            self.sel.register(sys.stdin, selectors.EVENT_READ, "stdin")
            self.pending = b""

    def send(self, lines):
        text = "".join(write(line) + "\n" for line in lines)
        if self.server is None:
            sys.stdout.write(text)
            sys.stdout.flush()
            return
        data = text.encode()
        for conn in list(self.clients):
            try:
                conn.setblocking(True)
                conn.sendall(data)
                conn.setblocking(False)
            except OSError:
                self.drop(conn)

    def drop(self, conn):
        self.clients.pop(conn, None)
        try:
            self.sel.unregister(conn)
        except (KeyError, ValueError):
            pass
        conn.close()

    def wait_until(self, due):
        """Takes in connections and events until due."""
        while True:
            left = due - time.monotonic()
            for key, _ in self.sel.select(max(left, 0)):
                self.ready(key)
            if left <= 0:
                return

    def ready(self, key):
        if key.data == "accept":
            try:
                conn, _ = self.server.accept()
            except OSError:
                return
            self.clients[conn] = b""
            conn.setblocking(True)
            try:
                conn.sendall("".join(write(line) + "\n" for line in self.snapshot()).encode())
            except OSError:
                conn.close()
                del self.clients[conn]
                return
            conn.setblocking(False)
            self.sel.register(conn, selectors.EVENT_READ, "conn")
        elif key.data == "conn":
            conn = key.fileobj
            try:
                data = conn.recv(65536)
            except BlockingIOError:
                return
            except OSError:
                data = b""
            if not data:
                self.drop(conn)
                return
            self.clients[conn] = self.take(self.clients[conn] + data)
        elif key.data == "stdin":
            try:
                data = os.read(sys.stdin.fileno(), 65536)
            except BlockingIOError:
                return
            if not data:
                self.sel.unregister(sys.stdin)
                self.input_closed = True
                return
            self.pending = self.take(self.pending + data)

    def take(self, data):
        """Hands each whole line in data to on_event, giving what's left."""
        *lines, rest = data.split(b"\n")
        for line in lines:
            if self.on_event is None:
                continue
            try:
                event = json.loads(line)
            except ValueError:
                continue
            self.on_event(event)
        return rest[-(1 << 20):]


def bind(listen):
    """A listening socket for tcp:PORT or unix:PATH. A taken one ends
    the program with 0, so a desk that starts its own simulators shares
    one you started yourself."""
    kind, _, where = listen.partition(":")
    try:
        if kind == "tcp":
            return socket.create_server(("127.0.0.1", int(where)))
        if kind == "unix":
            if os.path.exists(where):
                probe = socket.socket(socket.AF_UNIX)
                try:
                    probe.connect(where)
                    probe.close()
                    raise OSError(98, "in use")
                except ConnectionRefusedError:
                    os.unlink(where)
            server = socket.socket(socket.AF_UNIX)
            server.bind(where)
            server.listen()
            return server
    except OSError as why:
        if why.errno == 98:
            print(f"{listen} is taken, leaving it to whoever has it", file=sys.stderr, flush=True)
            sys.exit(0)
        raise
    sys.exit(f"--listen should be tcp:PORT or unix:PATH, not {listen}")


def run_market(a):
    market = Market(a.seed, a.symbols, a.volatility).warm()
    out = Out(a.listen, market.snapshot)
    if not a.listen:
        out.send(market.snapshot())
    pace = Pace(a)
    while a.steps == 0 or market.step < a.steps:
        lines, dt = market.next_step()
        out.send(lines)
        out.wait_until(pace.after(dt))


def main():
    a = flags("A simulated market: quotes, depth, candles, news and alerts.")
    try:
        run_market(a)
    except (BrokenPipeError, KeyboardInterrupt):
        sys.exit(0)


if __name__ == "__main__":
    main()
