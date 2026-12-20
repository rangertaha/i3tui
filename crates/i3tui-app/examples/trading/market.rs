//! The simulated market: twelve stocks on a random walk, each with a
//! book ten levels deep, five second candles, headlines now and then and
//! an alert once in a while. It knows nothing of the screen. It hands out
//! rows in Table's change format, and the app or the docs' picture writes
//! them where they go.

use std::collections::HashMap;

use chrono::{NaiveDateTime, TimeDelta, Timelike};
use i3tui_components::Ohlc;
use i3tui_num::Finite;
use serde_json::{Value, json};

/// Seconds a candle stands for.
pub(crate) const CANDLE: i64 = 5;

/// Candles kept a stock, the oldest dropped first.
const KEPT: usize = 240;

/// Price levels on each side of a book.
const DEPTH: usize = 10;

/// Headlines kept before the oldest goes.
const NEWS_KEPT: usize = 18;

/// The price step every stock trades in.
pub(crate) const TICK: f64 = 0.01;

/// Symbol, name, last price and the day's change in percent, as the
/// session opens.
const STOCKS: [(&str, &str, f64, f64); 12] = [
    ("AAPL", "Apple", 188.77, -0.91),
    ("MSFT", "Microsoft", 411.18, 0.29),
    ("NVDA", "Nvidia", 120.63, 1.84),
    ("AMZN", "Amazon", 179.34, -0.48),
    ("TSLA", "Tesla", 237.65, -3.23),
    ("NFLX", "Netflix", 599.84, 1.67),
    ("GOOGL", "Alphabet", 167.20, 0.85),
    ("META", "Meta", 497.50, 1.12),
    ("JPM", "JPMorgan", 198.40, -0.74),
    ("AMD", "AMD", 142.10, 2.41),
    ("IBM", "IBM", 186.64, 0.67),
    ("ORCL", "Oracle", 141.30, -1.36),
];

/// Headline, source, sentiment from -1 to 1, and the symbol it's about.
const HEADLINES: [(&str, &str, f64, &str); 18] = [
    (
        "Nvidia lifts its outlook on data centre demand",
        "Bloomberg",
        0.83,
        "NVDA",
    ),
    (
        "Tesla deliveries miss as prices fall",
        "Reuters",
        -0.78,
        "TSLA",
    ),
    (
        "Apple faces a new EU probe over its app store",
        "FT",
        -0.52,
        "AAPL",
    ),
    (
        "Microsoft wins a $9bn cloud contract",
        "Reuters",
        0.66,
        "MSFT",
    ),
    ("Amazon opens two more fulfilment hubs", "AP", 0.31, "AMZN"),
    (
        "Netflix adds 9m members on its ads tier",
        "AP",
        0.71,
        "NFLX",
    ),
    ("Alphabet settles its ad tech case", "WSJ", 0.44, "GOOGL"),
    (
        "Meta cuts spending on its headset unit",
        "Bloomberg",
        -0.18,
        "META",
    ),
    ("JPMorgan sets aside more for bad loans", "FT", -0.47, "JPM"),
    (
        "AMD ships its new server chip early",
        "Reuters",
        0.62,
        "AMD",
    ),
    ("IBM buys a database start-up", "WSJ", 0.22, "IBM"),
    ("Oracle misses on cloud revenue", "Bloomberg", -0.69, "ORCL"),
    (
        "Regulator opens a probe into Tesla's driver assist",
        "Reuters",
        -0.88,
        "TSLA",
    ),
    (
        "Apple's services hit a record quarter",
        "Bloomberg",
        0.58,
        "AAPL",
    ),
    (
        "Nvidia faces new export rules for China",
        "FT",
        -0.63,
        "NVDA",
    ),
    ("Microsoft raises its dividend by 10%", "AP", 0.49, "MSFT"),
    (
        "Amazon workers walk out at three sites",
        "Reuters",
        -0.41,
        "AMZN",
    ),
    ("AMD gains share in laptops, data shows", "WSJ", 0.37, "AMD"),
];

/// How many headlines the session opens with.
const OPENING_NEWS: usize = 12;

/// A small random number source, seeded so a run can be had again.
pub(crate) struct Dice(u64);

impl Dice {
    /// Dice from `seed`. Never 0, which xorshift can't leave.
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// The next number, from 0 to 1.
    pub(crate) fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        #[allow(clippy::cast_precision_loss)]
        let n = (self.0 >> 11) as f64 / (1u64 << 53) as f64;
        n
    }

    /// One of `0..n`.
    pub(crate) fn pick(&mut self, n: usize) -> usize {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let at = (self.roll() * n as f64) as usize;
        at.min(n.saturating_sub(1))
    }

    /// A whole number from `low` to `high`, both in.
    fn between(&mut self, low: i64, high: i64) -> i64 {
        let span = usize::try_from(high - low + 1).unwrap_or(1);
        low + i64::try_from(self.pick(span)).unwrap_or(0)
    }
}

/// `x` on the price grid.
fn on_tick(x: f64) -> f64 {
    (x / TICK).round() * TICK
}

/// `x` to two places, as a percent shows.
fn cents(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// A price as a quote sends it, as text with its two places, so 119.60
/// doesn't show as 119.6. A number column still reads it as a number.
fn price(x: f64) -> String {
    format!("{x:.2}")
}

/// One stock as the session goes.
pub(crate) struct Stock {
    pub(crate) symbol: &'static str,
    pub(crate) name: &'static str,
    /// Yesterday's close, which the day's change counts from.
    prev: f64,
    pub(crate) last: f64,
    pub(crate) bid: f64,
    pub(crate) ask: f64,
    pub(crate) volume: u64,
    /// Sizes on each level, from the inside out, bids then asks.
    sizes: [u64; DEPTH * 2],
    /// The book's rows' keys as last sent, so the gone ones can go.
    levels: Vec<String>,
    pub(crate) candles: Vec<Ohlc>,
}

impl Stock {
    /// The day's change in percent.
    pub(crate) fn change(&self) -> f64 {
        cents((self.last - self.prev) / self.prev * 100.0)
    }

    /// The stock as an FDC3 instrument.
    fn context(&self) -> Value {
        json!({"type": "fdc3.instrument", "name": self.name, "id": {"ticker": self.symbol}})
    }

    /// Every field of its quote, for a snapshot.
    fn quote(&self) -> Value {
        json!({
            "key": self.symbol,
            "symbol": self.symbol,
            "name": self.name,
            "bid": price(self.bid),
            "ask": price(self.ask),
            "last": price(self.last),
            "change": price(self.change()),
            "volume": self.volume,
            "context": self.context(),
        })
    }

    /// What moves in its quote, for an upsert.
    fn moved(&self) -> Value {
        json!({
            "key": self.symbol,
            "bid": price(self.bid),
            "ask": price(self.ask),
            "last": price(self.last),
            "change": price(self.change()),
            "volume": self.volume,
        })
    }

    /// Its book as the ladder's rows: the tick, each level and the last
    /// trade, every row tagged with the symbol.
    fn book(&self, traded: u64) -> Vec<Value> {
        let s = self.symbol;
        let mut rows = vec![
            json!({"key": format!("{s} tick"), "symbol": s, "side": "tick", "price": TICK}),
            json!({"key": format!("{s} trade"), "symbol": s, "side": "trade", "price": self.last, "size": traded}),
        ];
        for (side, start, step) in [("bid", self.bid, -TICK), ("ask", self.ask, TICK)] {
            let at = if side == "bid" { 0 } else { DEPTH };
            for (n, size) in self.sizes[at..at + DEPTH].iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let price = cents(start + step * n as f64);
                rows.push(json!({
                    "key": format!("{s} {side} {price:.2}"),
                    "symbol": s,
                    "side": side,
                    "price": price,
                    "size": size,
                }));
            }
        }
        rows
    }
}

/// What an alert says, and how loud.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Alert {
    /// `error`, `warn` or `info`.
    pub(crate) level: &'static str,
    pub(crate) symbol: &'static str,
    pub(crate) text: String,
}

/// What one step of the market changed, as Table changes and alerts.
#[derive(Default)]
pub(crate) struct Moves {
    /// Quote upserts.
    pub(crate) quotes: Vec<Value>,
    /// Depth upserts, and the keys of levels that went.
    pub(crate) depth: Vec<Value>,
    pub(crate) gone: Vec<String>,
    /// News upserts and the keys of stories that went.
    pub(crate) news: Vec<Value>,
    pub(crate) old_news: Vec<String>,
    pub(crate) alerts: Vec<Alert>,
}

/// The whole market.
pub(crate) struct Market {
    dice: Dice,
    pub(crate) stocks: Vec<Stock>,
    /// When the session started, and how far in it is, in seconds.
    started: NaiveDateTime,
    elapsed: f64,
    /// Headlines as rows, oldest first, and the next one to send.
    news: Vec<(String, Value)>,
    next_news: usize,
    news_due: f64,
    alert_due: f64,
}

impl Market {
    /// A market seeded with `seed`, its session starting at `started`,
    /// with twenty minutes of candles behind it and the morning's news.
    pub(crate) fn new(seed: u64, started: NaiveDateTime) -> Self {
        let mut dice = Dice::new(seed);
        let stocks = STOCKS
            .iter()
            .map(|&(symbol, name, last, change)| {
                history(&mut dice, started, symbol, name, last, change)
            })
            .collect();
        let mut market = Self {
            dice,
            stocks,
            started,
            elapsed: 0.0,
            news: Vec::new(),
            next_news: 0,
            news_due: 8.0,
            alert_due: 6.0,
        };
        for n in 0..OPENING_NEWS {
            let back = i64::try_from(OPENING_NEWS - n).unwrap_or(0) * 140;
            let at = started - TimeDelta::seconds(back);
            market.headline(at);
        }
        market
    }

    /// Now, on the session's clock.
    pub(crate) fn now(&self) -> NaiveDateTime {
        #[allow(clippy::cast_possible_truncation)]
        let millis = (self.elapsed * 1000.0) as i64;
        self.started + TimeDelta::milliseconds(millis)
    }

    /// Every stock's candles as rows, as `Candles::feed` reads them.
    pub(crate) fn candle_rows(&self) -> Vec<Value> {
        let mut rows = Vec::new();
        for s in &self.stocks {
            for c in &s.candles {
                let at = c.time.format("%Y-%m-%dT%H:%M:%S").to_string();
                rows.push(json!({
                    "key": format!("{} {at}", s.symbol),
                    "symbol": s.symbol,
                    "time": at,
                    "open": c.open,
                    "high": c.high,
                    "low": c.low,
                    "close": c.close,
                    "volume": c.volume,
                }));
            }
        }
        rows
    }

    /// The stock with `symbol`.
    pub(crate) fn stock(&self, symbol: &str) -> Option<&Stock> {
        self.stocks.iter().find(|s| s.symbol == symbol)
    }

    /// The quotes' columns. Last ticks with an arrow, bid and ask too in
    /// the Table, and change is coloured by its sign.
    pub(crate) fn quote_schema() -> Value {
        json!({"schema": {"title": "Quotes", "columns": [
            {"key": "symbol", "name": "Symbol", "display": true},
            {"key": "name", "name": "Name"},
            {"key": "bid", "name": "Bid", "type": "number", "trend": true, "tone": "buy"},
            {"key": "ask", "name": "Ask", "type": "number", "trend": true, "tone": "sell"},
            {"key": "last", "name": "Last", "type": "number", "trend": true},
            {"key": "change", "name": "Chg %", "type": "number", "sign": true},
            {"key": "volume", "name": "Volume", "type": "number"},
        ]}})
    }

    /// The watchlist's columns: the symbol shown, coloured by the day's
    /// change, flashing as the last price ticks.
    pub(crate) fn watch_schema() -> Value {
        json!({"schema": {"title": "Watchlist", "columns": [
            {"key": "symbol", "display": true},
            {"key": "name"},
            {"key": "last", "type": "number", "trend": true},
            {"key": "change", "type": "number", "sign": true},
            {"key": "bid", "type": "number"},
            {"key": "ask", "type": "number"},
            {"key": "volume", "type": "number"},
        ]}})
    }

    /// Every stock's quote, as a snapshot.
    pub(crate) fn quotes(&self) -> Value {
        json!({"rows": self.stocks.iter().map(Stock::quote).collect::<Vec<_>>()})
    }

    /// The ladder's columns.
    pub(crate) fn depth_schema() -> Value {
        json!({"schema": {"title": "Depth", "columns": [
            {"key": "symbol"},
            {"key": "side"},
            {"key": "price", "type": "number"},
            {"key": "size", "type": "number"},
        ]}})
    }

    /// Every stock's book, as a snapshot.
    pub(crate) fn depth(&mut self) -> Value {
        let mut rows = Vec::new();
        for stock in &mut self.stocks {
            let book = stock.book(100);
            stock.levels = keys(&book);
            rows.extend(book);
        }
        json!({"rows": rows})
    }

    /// The headlines' columns. Sentiment colours a row and flashes as it
    /// moves, and a row's context is the stock it's about.
    pub(crate) fn news_schema() -> Value {
        json!({"schema": {"title": "News", "columns": [
            {"key": "headline", "display": true},
            {"key": "source"},
            {"key": "time", "type": "time"},
            {"key": "sentiment", "type": "number", "trend": true, "sign": true},
            {"key": "symbol"},
        ]}})
    }

    /// The headlines so far, as a snapshot.
    pub(crate) fn news(&self) -> Value {
        json!({"rows": self.news.iter().map(|(_, row)| row.clone()).collect::<Vec<_>>()})
    }

    /// The next headline, at `at`, kept and given as its row.
    fn headline(&mut self, at: NaiveDateTime) -> Value {
        let n = self.next_news;
        self.next_news += 1;
        let (headline, source, sentiment, symbol) = HEADLINES[n % HEADLINES.len()];
        let name = self.stock(symbol).map_or(symbol, |s| s.name);
        let key = format!("n{n}");
        let row = json!({
            "key": key,
            "headline": headline,
            "source": source,
            "time": at.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            "sentiment": sentiment,
            "symbol": symbol,
            "context": {"type": "fdc3.instrument", "name": name, "id": {"ticker": symbol}},
        });
        self.news.push((key, row.clone()));
        row
    }

    /// Moves the market on by `dt` seconds: a few stocks tick, their
    /// books and candles with them, and now and then a headline or an
    /// alert.
    pub(crate) fn step(&mut self, dt: f64) -> Moves {
        self.elapsed += dt;
        let now = self.now();
        let mut moves = Moves::default();
        let count = 2 + self.dice.pick(4);
        for _ in 0..count {
            let at = self.dice.pick(self.stocks.len());
            let traded = self.tick(at, now);
            let stock = &mut self.stocks[at];
            moves.quotes.push(stock.moved());
            let book = stock.book(traded);
            let fresh = keys(&book);
            moves
                .gone
                .extend(stock.levels.iter().filter(|k| !fresh.contains(k)).cloned());
            stock.levels = fresh;
            moves.depth.extend(book);
        }
        if self.elapsed >= self.news_due {
            self.news_due = self.elapsed + 8.0 + self.dice.roll() * 10.0;
            moves.news.push(self.headline(now));
            if self.news.len() > NEWS_KEPT {
                let (gone, _) = self.news.remove(0);
                moves.old_news.push(gone);
            }
        } else if self.dice.roll() < 0.02 && !self.news.is_empty() {
            // Sentiment drifts as the story's read.
            let at = self.dice.pick(self.news.len());
            let (key, row) = &mut self.news[at];
            let was = row["sentiment"].as_f64().unwrap_or(0.0);
            let now = cents((was + (self.dice.roll() - 0.5) * 0.3).clamp(-1.0, 1.0));
            row["sentiment"] = json!(now);
            moves.news.push(json!({"key": key, "sentiment": now}));
        }
        if self.elapsed >= self.alert_due {
            self.alert_due = self.elapsed + 14.0 + self.dice.roll() * 16.0;
            moves.alerts.push(self.alert());
        }
        moves
    }

    /// One stock's price moves a tick or two, mostly back towards where
    /// it opened, and it trades. Gives how many traded.
    fn tick(&mut self, at: usize, now: NaiveDateTime) -> u64 {
        let pull = {
            let s = &self.stocks[at];
            (s.candles.first().map_or(s.last, |c| c.open.get()) - s.last) / s.last
        };
        let mut ticks = self.dice.between(-2, 2);
        if self.dice.roll() < pull.abs() * 40.0 {
            ticks += if pull > 0.0 { 1 } else { -1 };
        }
        let spread = self.dice.between(1, 3);
        let traded = u64::try_from(self.dice.between(1, 40)).unwrap_or(1) * 100;
        let lean = self.dice.pick(DEPTH * 2);
        let jitter: Vec<i64> = (0..DEPTH * 2).map(|_| self.dice.between(-4, 4)).collect();
        let stock = &mut self.stocks[at];
        #[allow(clippy::cast_precision_loss)]
        let last = on_tick(stock.last + ticks as f64 * TICK);
        stock.last = cents(last);
        let below = u8::from(self.dice.roll() >= 0.5);
        #[allow(clippy::cast_precision_loss)]
        {
            stock.bid = cents(stock.last - f64::from(below) * TICK);
            stock.ask = cents(stock.bid + spread as f64 * TICK);
        }
        stock.volume += traded;
        for (n, size) in stock.sizes.iter_mut().enumerate() {
            let moved = i64::try_from(*size / 100).unwrap_or(1) + jitter[n];
            let bulk = if n == lean { 20 } else { 0 };
            *size = u64::try_from(moved.clamp(1, 60) + bulk).unwrap_or(1) * 100;
        }
        candle(&mut stock.candles, now, stock.last, traded);
        traded
    }

    /// An alert about a stock that's moved, or one that trades heavily.
    fn alert(&mut self) -> Alert {
        let at = self.dice.pick(self.stocks.len());
        let stock = &self.stocks[at];
        let change = stock.change();
        let (level, text) = if change <= -3.0 {
            (
                "error",
                format!("{} down {:.2}% on the day", stock.symbol, -change),
            )
        } else if change <= -1.0 {
            (
                "warn",
                format!(
                    "{} down {:.2}%, under {:.2}",
                    stock.symbol,
                    -change,
                    stock.last.ceil()
                ),
            )
        } else if change >= 1.5 {
            (
                "info",
                format!("{} up {:.2}% on the day", stock.symbol, change),
            )
        } else {
            let heavy = stock.volume / 1000;
            (
                "info",
                format!("{} trading heavy, {heavy}K so far", stock.symbol),
            )
        };
        Alert {
            level,
            symbol: stock.symbol,
            text,
        }
    }
}

/// The keys of `rows`.
fn keys(rows: &[Value]) -> Vec<String> {
    rows.iter()
        .filter_map(|r| r["key"].as_str().map(str::to_owned))
        .collect()
}

/// Puts a trade at `price` into the candle it falls in, starting a new
/// one when the last has closed.
fn candle(candles: &mut Vec<Ohlc>, now: NaiveDateTime, price: f64, traded: u64) {
    let start = period(now);
    let traded = Finite::of_count(traded);
    let at = Finite::lossy(price);
    match candles.last_mut() {
        Some(c) if c.time == start => {
            c.high = c.high.max(at);
            c.low = c.low.min(at);
            c.close = at;
            c.volume = c.volume + traded;
        }
        last => {
            let open = last.map_or(price, |c| c.close.get());
            candles.push(
                Ohlc::new(start, open, open.max(price), open.min(price), price)
                    .volume(traded.get()),
            );
            if candles.len() > KEPT {
                candles.remove(0);
            }
        }
    }
}

/// The start of the candle `at` falls in.
fn period(at: NaiveDateTime) -> NaiveDateTime {
    let second = i64::from(at.second());
    let start = at.with_nanosecond(0).unwrap_or(at);
    start - TimeDelta::seconds(second % CANDLE)
}

/// A stock at the session's start, with the candles that led there: a
/// walk from yesterday's close to `last`, so it's `change` percent up.
fn history(
    dice: &mut Dice,
    started: NaiveDateTime,
    symbol: &'static str,
    name: &'static str,
    last: f64,
    change: f64,
) -> Stock {
    let prev = cents(last / (1.0 + change / 100.0));
    let count = KEPT - 1;
    let start = period(started) - TimeDelta::seconds(CANDLE * i64::try_from(count).unwrap_or(0));
    #[allow(clippy::cast_precision_loss)]
    let drift = (last - prev) / count as f64;
    let swing = last * 0.0009;
    let mut walk = Vec::with_capacity(count);
    let mut open = prev;
    for n in 0..count {
        let wave = (f64::from(u32::try_from(n).unwrap_or(0)) / 9.0).sin() * swing * 0.6;
        let close = open + drift + wave * 0.3 + (dice.roll() - 0.5) * swing * 2.0;
        let high = open.max(close) + dice.roll() * swing;
        let low = open.min(close) - dice.roll() * swing;
        let volume = 2_000.0 + dice.roll() * 18_000.0 + (close - open).abs() / swing * 6_000.0;
        walk.push((open, high, low, close, volume.round()));
        open = close;
    }
    // Bent so the last candle closes where the session opens, a little
    // more each candle, so no candle jumps.
    #[allow(clippy::cast_precision_loss)]
    let bend = (last - open) / count as f64;
    let candles = walk
        .into_iter()
        .enumerate()
        .map(|(n, (open, high, low, close, volume))| {
            #[allow(clippy::cast_precision_loss)]
            let (before, after) = (bend * n as f64, bend * (n + 1) as f64);
            let at = start + TimeDelta::seconds(CANDLE * i64::try_from(n).unwrap_or(0));
            let (open, close) = (cents(on_tick(open + before)), cents(on_tick(close + after)));
            let high = cents(on_tick(high + after.max(before))).max(open.max(close));
            let low = cents(on_tick(low + after.min(before))).min(open.min(close));
            Ohlc::new(at, open, high, low, close).volume(volume)
        })
        .collect();
    let last = cents(last);
    let mut sizes = [0u64; DEPTH * 2];
    for size in &mut sizes {
        *size = u64::try_from(dice.between(2, 60)).unwrap_or(1) * 100;
    }
    let volume = u64::try_from(dice.between(40, 900)).unwrap_or(1) * 10_000;
    Stock {
        symbol,
        name,
        prev,
        last,
        bid: cents(last - TICK),
        ask: cents(last + TICK),
        volume,
        sizes,
        levels: Vec::new(),
        candles,
    }
}

/// What the bar reads beside the feeds: each stock's quote, and the
/// session's clock.
#[derive(Clone, Debug, Default)]
pub(crate) struct Board {
    /// Name, last and change, by symbol.
    pub(crate) quotes: HashMap<String, (String, f64, f64)>,
    pub(crate) clock: String,
    /// Alerts raised this session.
    pub(crate) alerts: usize,
}

impl Board {
    /// The board as `market` stands.
    pub(crate) fn of(market: &Market) -> Self {
        let mut board = Self::default();
        board.update(market);
        board
    }

    /// Takes in what `market` has now.
    pub(crate) fn update(&mut self, market: &Market) {
        for s in &market.stocks {
            self.quotes
                .insert(s.symbol.to_owned(), (s.name.to_owned(), s.last, s.change()));
        }
        self.clock = market.now().format("%H:%M:%S").to_string();
    }
}
