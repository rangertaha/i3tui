//! The market: a random walk in whole ticks, with a book, candles,
//! headlines and alerts, as `docs/extend/simulators.md` sets out.

use std::collections::VecDeque;

use serde_json::{Value, json};

use crate::Config;
use crate::clock::stamp;
use crate::rng::SplitMix64;

/// Price levels on each side of a book.
pub const DEPTH: usize = 10;

/// Milliseconds a candle stands for.
pub const CANDLE_MS: i64 = 5000;

/// Candles a symbol keeps.
pub const CANDLES_KEPT: usize = 120;

/// Headlines the market keeps.
pub const NEWS_KEPT: usize = 18;

/// Steps run before anything is written.
pub const WARMUP: u64 = 2400;

/// The lowest a price goes, in ticks, so the tenth bid is a tick at least.
const FLOOR: i64 = 11;

/// Symbol, name, the price it opens at and yesterday's close, in ticks.
const SYMBOLS: [(&str, &str, i64, i64); 12] = [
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
];

/// Headline, source, sentiment in hundredths, and the symbol it's about.
const HEADLINES: [(&str, &str, i64, &str); 18] = [
    (
        "Nvidia lifts its outlook on data centre demand",
        "Bloomberg",
        83,
        "NVDA",
    ),
    (
        "Tesla deliveries miss as prices fall",
        "Reuters",
        -78,
        "TSLA",
    ),
    (
        "Apple faces a new EU probe over its app store",
        "FT",
        -52,
        "AAPL",
    ),
    (
        "Microsoft wins a $9bn cloud contract",
        "Reuters",
        66,
        "MSFT",
    ),
    ("Amazon opens two more fulfilment hubs", "AP", 31, "AMZN"),
    ("Netflix adds 9m members on its ads tier", "AP", 71, "NFLX"),
    ("Alphabet settles its ad tech case", "WSJ", 44, "GOOGL"),
    (
        "Meta cuts spending on its headset unit",
        "Bloomberg",
        -18,
        "META",
    ),
    ("JPMorgan sets aside more for bad loans", "FT", -47, "JPM"),
    ("AMD ships its new server chip early", "Reuters", 62, "AMD"),
    ("IBM buys a database start-up", "WSJ", 22, "IBM"),
    ("Oracle misses on cloud revenue", "Bloomberg", -69, "ORCL"),
    (
        "Regulator opens a probe into Tesla's driver assist",
        "Reuters",
        -88,
        "TSLA",
    ),
    (
        "Apple's services hit a record quarter",
        "Bloomberg",
        58,
        "AAPL",
    ),
    ("Nvidia faces new export rules for China", "FT", -63, "NVDA"),
    ("Microsoft raises its dividend by 10%", "AP", 49, "MSFT"),
    (
        "Amazon workers walk out at three sites",
        "Reuters",
        -41,
        "AMZN",
    ),
    ("AMD gains share in laptops, data shows", "WSJ", 37, "AMD"),
];

/// Ticks as a JSON number, the ticks over 100.
#[allow(clippy::cast_precision_loss, reason = "prices stay far under 2^53")]
pub(crate) fn money(ticks: i64) -> Value {
    json!(ticks as f64 / 100.0)
}

/// Ticks as text with two places, `"120.63"`.
pub(crate) fn price_text(ticks: i64) -> String {
    let sign = if ticks < 0 { "-" } else { "" };
    let t = ticks.abs();
    format!("{sign}{}.{:02}", t / 100, t % 100)
}

/// Basis points as a percent with two places, `"-0.91"`.
fn percent(bp: i64) -> String {
    price_text(bp)
}

/// One candle, prices in ticks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candle {
    /// Its start, in virtual milliseconds.
    pub start: i64,
    /// The first price.
    pub open: i64,
    /// The highest price.
    pub high: i64,
    /// The lowest price.
    pub low: i64,
    /// The latest price.
    pub close: i64,
    /// Shares traded.
    pub volume: i64,
}

/// One symbol's state.
#[derive(Clone, Debug)]
pub struct Stock {
    /// Its ticker.
    pub symbol: String,
    /// Its name.
    pub name: String,
    /// Yesterday's close, in ticks.
    pub prev: i64,
    /// The last price, in ticks.
    pub last: i64,
    /// Shares traded today.
    pub volume: i64,
    /// The last trade's size.
    pub traded: i64,
    /// Sizes on each level from the inside out, bids then asks.
    pub sizes: [i64; DEPTH * 2],
    /// Oldest first.
    pub candles: VecDeque<Candle>,
}

impl Stock {
    /// The best bid, in ticks.
    #[must_use]
    pub const fn bid(&self) -> i64 {
        self.last - 1
    }

    /// The best ask, in ticks.
    #[must_use]
    pub const fn ask(&self) -> i64 {
        self.last + 1
    }

    /// The change from yesterday's close in basis points, toward zero.
    #[must_use]
    pub const fn change_bp(&self) -> i64 {
        (self.last - self.prev) * 10_000 / self.prev
    }

    fn context(&self) -> Value {
        json!({"type": "fdc3.instrument", "name": self.name, "id": {"ticker": self.symbol}})
    }

    fn quote(&self) -> Value {
        json!({
            "key": self.symbol,
            "symbol": self.symbol,
            "name": self.name,
            "bid": price_text(self.bid()),
            "ask": price_text(self.ask()),
            "last": price_text(self.last),
            "change": percent(self.change_bp()),
            "volume": self.volume,
            "context": self.context(),
        })
    }

    fn moved(&self) -> Value {
        json!({
            "key": self.symbol,
            "bid": price_text(self.bid()),
            "ask": price_text(self.ask()),
            "last": price_text(self.last),
            "change": percent(self.change_bp()),
            "volume": self.volume,
        })
    }

    fn book(&self, with_tick: bool, rows: &mut Vec<Value>) {
        let s = &self.symbol;
        if with_tick {
            rows.push(
                json!({"key": format!("{s} tick"), "symbol": s, "side": "tick", "price": money(1)}),
            );
        }
        rows.push(json!({
            "key": format!("{s} trade"),
            "symbol": s,
            "side": "trade",
            "price": money(self.last),
            "size": self.traded,
        }));
        for (side, inside, step, at) in [("bid", self.bid(), -1, 0), ("ask", self.ask(), 1, DEPTH)]
        {
            for n in 0..DEPTH {
                #[allow(clippy::cast_possible_wrap, reason = "n is under 10")]
                let price = inside + step * n as i64;
                rows.push(json!({
                    "key": format!("{s} {side} {n}"),
                    "symbol": s,
                    "side": side,
                    "price": money(price),
                    "size": self.sizes[at + n],
                }));
            }
        }
    }

    fn candle_row(&self, c: &Candle) -> Value {
        let time = stamp(c.start);
        json!({
            "key": format!("{} {time}", self.symbol),
            "symbol": self.symbol,
            "time": time,
            "open": money(c.open),
            "high": money(c.high),
            "low": money(c.low),
            "close": money(c.close),
            "volume": c.volume,
        })
    }

    /// Takes a trade into the candles, giving the key of one that went.
    fn trade(&mut self, now: i64, price: i64, size: i64) -> Option<String> {
        let start = now - now.rem_euclid(CANDLE_MS);
        if let Some(c) = self.candles.back_mut()
            && c.start == start
        {
            c.high = c.high.max(price);
            c.low = c.low.min(price);
            c.close = price;
            c.volume += size;
            return None;
        }
        let open = self.candles.back().map_or(price, |c| c.close);
        self.candles.push_back(Candle {
            start,
            open,
            high: open.max(price),
            low: open.min(price),
            close: price,
            volume: size,
        });
        if self.candles.len() > CANDLES_KEPT {
            let gone = self.candles.pop_front()?;
            return Some(format!("{} {}", self.symbol, stamp(gone.start)));
        }
        None
    }
}

/// A headline kept.
#[derive(Clone, Debug)]
struct News {
    n: u64,
    at: usize,
    sentiment: i64,
    time: i64,
}

/// What one step changed.
#[derive(Clone, Debug, Default)]
pub struct Moves {
    /// The step's milliseconds.
    pub dt: i64,
    /// The symbols that moved, by their place.
    pub moved: Vec<usize>,
    /// Candles that went.
    pub gone: Vec<String>,
    /// A headline came.
    pub news: bool,
    /// The key of the headline it pushed out.
    pub old_news: Option<String>,
    /// An alert: its level, text and symbol.
    pub alert: Option<(&'static str, String, String)>,
}

/// The whole market.
#[derive(Clone, Debug)]
pub struct Market {
    rng: SplitMix64,
    volatility: i64,
    /// Virtual milliseconds since the session started.
    now: i64,
    /// Live steps so far; the warm-up's don't count.
    step: u64,
    stocks: Vec<Stock>,
    news: VecDeque<News>,
    next_news: u64,
    news_due: i64,
    alert_due: i64,
}

impl Market {
    /// The market set up from `config`, before its warm-up.
    #[must_use]
    pub fn new(config: &Config) -> Self {
        let mut rng = SplitMix64::new(config.seed);
        let picked: Vec<String> = if config.symbols.is_empty() {
            SYMBOLS.iter().map(|s| s.0.to_owned()).collect()
        } else {
            config.symbols.clone()
        };
        let mut stocks = Vec::with_capacity(picked.len());
        for symbol in picked {
            let (name, last, prev) = SYMBOLS
                .iter()
                .find(|s| s.0 == symbol)
                .map_or((symbol.clone(), 10_000, 10_000), |s| {
                    (s.1.to_owned(), s.2, s.3)
                });
            let volume = rng.between(40, 900) * 10_000;
            let mut sizes = [0; DEPTH * 2];
            for size in &mut sizes {
                *size = rng.between(2, 60) * 100;
            }
            stocks.push(Stock {
                symbol,
                name,
                prev,
                last,
                volume,
                traded: 0,
                sizes,
                candles: VecDeque::new(),
            });
        }
        let news_due = rng.between(2000, 8000);
        let alert_due = rng.between(6000, 14_000);
        Self {
            rng,
            volatility: config.volatility.max(0),
            now: 0,
            step: 0,
            stocks,
            news: VecDeque::new(),
            next_news: 1,
            news_due,
            alert_due,
        }
    }

    /// The market set up from `config` and warmed up, ready to write.
    #[must_use]
    pub fn open(config: &Config) -> Self {
        let mut market = Self::new(config);
        for _ in 0..WARMUP {
            market.advance();
        }
        market.step = 0;
        market
    }

    /// The symbols, in order.
    #[must_use]
    pub fn stocks(&self) -> &[Stock] {
        &self.stocks
    }

    /// Virtual milliseconds since the session started.
    #[must_use]
    pub const fn now(&self) -> i64 {
        self.now
    }

    /// The live steps so far.
    #[must_use]
    pub const fn steps(&self) -> u64 {
        self.step
    }

    /// The place of `symbol`.
    #[must_use]
    pub fn find(&self, symbol: &str) -> Option<usize> {
        self.stocks.iter().position(|s| s.symbol == symbol)
    }

    /// Runs one step, giving what changed.
    pub fn advance(&mut self) -> Moves {
        let mut moves = Moves {
            dt: self.rng.between(100, 400),
            ..Moves::default()
        };
        self.now += moves.dt;
        self.step += 1;
        let (now, volatility) = (self.now, self.volatility);
        for (at, s) in self.stocks.iter_mut().enumerate() {
            if !self.rng.chance(500) {
                continue;
            }
            let span = (s.last * volatility / 10_000).max(1);
            let delta = self.rng.between(-span, span);
            let size = self.rng.between(1, 20) * 100;
            s.last = (s.last + delta).max(FLOOR);
            s.volume += size;
            s.traded = size;
            for level in &mut s.sizes {
                *level = self.rng.between(2, 60) * 100;
            }
            if let Some(gone) = s.trade(now, s.last, size) {
                moves.gone.push(gone);
            }
            moves.moved.push(at);
        }
        if self.now >= self.news_due {
            self.headline();
            moves.news = true;
            if self.news.len() > NEWS_KEPT {
                moves.old_news = self.news.pop_front().map(|n| format!("n{}", n.n));
            }
            self.news_due = self.now + self.rng.between(8000, 18_000);
        }
        if self.now >= self.alert_due {
            moves.alert = self.alert();
            self.alert_due = self.now + self.rng.between(14_000, 30_000);
        }
        moves
    }

    fn headline(&mut self) {
        let traded: Vec<usize> = (0..HEADLINES.len())
            .filter(|&i| self.find(HEADLINES[i].3).is_some())
            .collect();
        let candidates = if traded.is_empty() {
            (0..HEADLINES.len()).collect()
        } else {
            traded
        };
        // In turn, so the headlines kept are all different.
        let turn = usize::try_from(self.next_news - 1).unwrap_or(0);
        let at = candidates[turn % candidates.len()];
        let sentiment = (HEADLINES[at].2 + self.rng.between(-10, 10)).clamp(-100, 100);
        self.news.push_back(News {
            n: self.next_news,
            at,
            sentiment,
            time: self.now,
        });
        self.next_news += 1;
    }

    fn alert(&self) -> Option<(&'static str, String, String)> {
        let mut best: Option<&Stock> = None;
        for s in &self.stocks {
            if best.is_none_or(|b| s.change_bp().abs() > b.change_bp().abs()) {
                best = Some(s);
            }
        }
        let s = best?;
        let bp = s.change_bp();
        let level = if bp.abs() >= 200 { "warn" } else { "info" };
        let way = if bp >= 0 { "up" } else { "down" };
        let text = format!("{} {way} {}% on the day", s.symbol, percent(bp.abs()));
        Some((level, text, s.symbol.clone()))
    }

    fn news_row(&self, n: &News) -> Value {
        let (headline, source, _, symbol) = HEADLINES[n.at];
        let name = self
            .find(symbol)
            .map_or_else(|| symbol.to_owned(), |i| self.stocks[i].name.clone());
        json!({
            "key": format!("n{}", n.n),
            "headline": headline,
            "source": source,
            "time": stamp(n.time),
            "sentiment": money(n.sentiment),
            "symbol": symbol,
            "context": {"type": "fdc3.instrument", "name": name, "id": {"ticker": symbol}},
        })
    }

    fn clock(&self) -> Value {
        json!({"topic": "clock", "time": stamp(self.now), "step": self.step})
    }

    /// Every topic's schema and rows, and the clock: what a new reader
    /// gets first.
    #[must_use]
    pub fn snapshot(&self) -> Vec<Value> {
        let mut depth = Vec::new();
        for s in &self.stocks {
            s.book(true, &mut depth);
        }
        let candles: Vec<Value> = self
            .stocks
            .iter()
            .flat_map(|s| s.candles.iter().map(move |c| s.candle_row(c)))
            .collect();
        vec![
            json!({"topic": "quotes", "schema": quote_schema()}),
            json!({"topic": "quotes", "rows": self.stocks.iter().map(Stock::quote).collect::<Vec<_>>()}),
            json!({"topic": "depth", "schema": depth_schema()}),
            json!({"topic": "depth", "rows": depth}),
            json!({"topic": "candles", "schema": candle_schema()}),
            json!({"topic": "candles", "rows": candles}),
            json!({"topic": "news", "schema": news_schema()}),
            json!({"topic": "news", "rows": self.news.iter().map(|n| self.news_row(n)).collect::<Vec<_>>()}),
            self.clock(),
        ]
    }

    /// The lines for what a step changed.
    #[must_use]
    pub fn lines(&self, moves: &Moves) -> Vec<Value> {
        let mut out = Vec::new();
        if !moves.moved.is_empty() {
            let shifted = || moves.moved.iter().map(|&i| &self.stocks[i]);
            out.push(json!({"topic": "quotes", "upsert": shifted().map(Stock::moved).collect::<Vec<_>>()}));
            let mut depth = Vec::new();
            for s in shifted() {
                s.book(false, &mut depth);
            }
            out.push(json!({"topic": "depth", "upsert": depth}));
            let candles: Vec<Value> = shifted()
                .filter_map(|s| s.candles.back().map(|c| s.candle_row(c)))
                .collect();
            out.push(json!({"topic": "candles", "upsert": candles}));
        }
        if !moves.gone.is_empty() {
            out.push(json!({"topic": "candles", "remove": moves.gone}));
        }
        if moves.news
            && let Some(n) = self.news.back()
        {
            out.push(json!({"topic": "news", "upsert": [self.news_row(n)]}));
        }
        if let Some(old) = &moves.old_news {
            out.push(json!({"topic": "news", "remove": [old]}));
        }
        if let Some((level, text, row)) = &moves.alert {
            out.push(
                json!({"topic": "alerts", "alert": {"level": level, "text": text, "row": row}}),
            );
        }
        out.push(self.clock());
        out
    }

    /// Runs one step and gives its lines and its milliseconds.
    pub fn step(&mut self) -> (Vec<Value>, i64) {
        let moves = self.advance();
        (self.lines(&moves), moves.dt)
    }
}

fn quote_schema() -> Value {
    json!({"title": "Quotes", "columns": [
        {"key": "symbol", "name": "Symbol", "display": true},
        {"key": "name", "name": "Name"},
        {"key": "bid", "name": "Bid", "type": "number", "trend": true, "tone": "buy"},
        {"key": "ask", "name": "Ask", "type": "number", "trend": true, "tone": "sell"},
        {"key": "last", "name": "Last", "type": "number", "trend": true},
        {"key": "change", "name": "Chg %", "type": "number", "sign": true},
        {"key": "volume", "name": "Volume", "type": "number"},
    ]})
}

fn depth_schema() -> Value {
    json!({"title": "Depth", "columns": [
        {"key": "symbol"},
        {"key": "side"},
        {"key": "price", "type": "number"},
        {"key": "size", "type": "number"},
    ]})
}

fn candle_schema() -> Value {
    json!({"title": "Candles", "columns": [
        {"key": "symbol"},
        {"key": "time", "type": "time"},
        {"key": "open", "type": "number"},
        {"key": "high", "type": "number"},
        {"key": "low", "type": "number"},
        {"key": "close", "type": "number"},
        {"key": "volume", "type": "number"},
    ]})
}

fn news_schema() -> Value {
    json!({"title": "News", "columns": [
        {"key": "headline", "name": "Headline", "display": true},
        {"key": "source", "name": "Source"},
        {"key": "time", "name": "Time", "type": "time"},
        {"key": "sentiment", "name": "Sentiment", "type": "number", "trend": true, "sign": true},
        {"key": "symbol", "name": "Symbol"},
    ]})
}
