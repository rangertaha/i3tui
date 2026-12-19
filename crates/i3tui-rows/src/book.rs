//! A depth ladder's book: the bids, the asks, the last trade and your
//! working orders, and the prices it has rows for. No terminal. The
//! ladder component reads one from rows ([`Book::from_rows`]), the
//! ladder widget from its source's messages ([`Book::apply`]).
//!
//! ```
//! use i3tui_rows::book::{Book, Side};
//! use serde_json::json;
//!
//! let mut book = Book::default();
//! book.apply(&json!({"tick": 0.01, "bids": [[10.00, 300]], "asks": [[10.03, 200]]})).unwrap();
//! assert_eq!(book.prices().len(), 4, "every tick between");
//! assert_eq!(book.size_at(Side::Buy, 10.0), Some(300.0));
//! assert_eq!(book.spread().map(|s| book.price_text(s)).as_deref(), Some("0.03"));
//! ```

use serde_json::Value;

use crate::model::{Row, number_of};
use crate::num;

/// The most levels a side keeps, and the most rows a ladder makes
/// between its top and bottom levels when it fills in the ticks.
pub const MOST_LEVELS: usize = 1000;

/// Which side of the market.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// Buying: a bid.
    Buy,
    /// Selling: an ask, an offer.
    Sell,
}

impl Side {
    /// Its name, as a source writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
        }
    }

    /// The side `word` names: `buy` or `bid`, `sell` or `ask`.
    #[must_use]
    pub fn of(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "buy" | "bid" | "b" => Some(Self::Buy),
            "sell" | "ask" | "offer" | "s" => Some(Self::Sell),
            _ => None,
        }
    }
}

/// One of your orders, working.
#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    /// Its id, when the source gave one.
    pub id: Option<String>,
    /// Its price.
    pub price: f64,
    /// Buying or selling.
    pub side: Side,
    /// How much.
    pub qty: f64,
}

/// A price level: its price and the size there.
pub type Level = (f64, f64);

/// A book, as a ladder shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Book {
    /// Its title, as its source said.
    pub title: Option<String>,
    /// The bids, the best (highest) first.
    bids: Vec<Level>,
    /// The asks, the best (lowest) first.
    asks: Vec<Level>,
    last: Option<f64>,
    last_size: Option<f64>,
    orders: Vec<Order>,
    tick: Option<f64>,
    decimals: Option<usize>,
}

/// A side's levels as a source writes them.
fn levels_of(value: &Value, name: &str) -> Result<Vec<Level>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| format!("{name} is a list of [price, size]"))?;
    if items.len() > MOST_LEVELS {
        return Err(format!("more than {MOST_LEVELS} {name}"));
    }
    items
        .iter()
        .map(|level| {
            let (price, size) = match level {
                Value::Array(pair) => (pair.first(), pair.get(1)),
                Value::Object(object) => (object.get("price"), object.get("size")),
                _ => (None, None),
            };
            match (price.and_then(number_of), size.and_then(number_of)) {
                (Some(price), Some(size)) => Ok((price, size)),
                _ => Err(format!("a level of {name} is [price, size]")),
            }
        })
        .collect()
}

/// Your orders as a source writes them.
fn orders_of(value: &Value) -> Result<Vec<Order>, String> {
    let items = value.as_array().ok_or("orders is a list")?;
    items
        .iter()
        .take(MOST_LEVELS)
        .map(|order| {
            let side = order
                .get("side")
                .and_then(Value::as_str)
                .and_then(Side::of)
                .ok_or("an order's side is buy or sell")?;
            let price = order
                .get("price")
                .and_then(number_of)
                .ok_or("an order has a price")?;
            Ok(Order {
                id: order.get("id").and_then(id_of),
                price,
                side,
                qty: order.get("qty").and_then(number_of).unwrap_or(0.0),
            })
        })
        .collect()
}

fn id_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Two prices the same, to a hair (prices come as text and floats). The
/// hair is far below a tick even at large prices: at 1e-9 of the price,
/// two levels a cent apart at twenty million were one.
#[must_use]
pub fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= a.abs().max(b.abs()).max(1.0) * 1e-12
}

/// `levels`, sorted, with those at the same price made one holding their
/// sizes together. A side has one level a price: a row shows one, and the
/// totals and the bars are worked out from the levels, so two at a price
/// would show one size and count both.
fn one_a_price(levels: Vec<Level>) -> Vec<Level> {
    let mut merged: Vec<Level> = Vec::with_capacity(levels.len());
    for (price, size) in levels {
        match merged.last_mut() {
            Some(last) if same(last.0, price) => {
                last.1 = num::sum(&[last.1, size]);
            }
            _ => merged.push((price, size)),
        }
    }
    merged
}

/// A side's levels as the book keeps them, however they came: those
/// with nothing at their price left out (a size of 0 takes a level
/// away), the best first, one a price, and the best [`MOST_LEVELS`]
/// kept. Every way a side is taken goes through here.
fn side_of(mut levels: Vec<Level>, side: Side) -> Vec<Level> {
    levels.retain(|level| level.1 > 0.0);
    match side {
        Side::Buy => levels.sort_by(|a, b| b.0.total_cmp(&a.0)),
        Side::Sell => levels.sort_by(|a, b| a.0.total_cmp(&b.0)),
    }
    let mut levels = one_a_price(levels);
    levels.truncate(MOST_LEVELS);
    levels
}

/// A size, short: whole or to two places, then thousands whole (`12k`),
/// then millions to a tenth (`1.2M`). A size that would round to `1000k`
/// is already `1.0M`.
#[must_use]
pub fn size_said(size: f64) -> String {
    match size.abs() {
        s if s >= 999_500.0 => format!("{}M", num::fixed(size / 1e6, 1)),
        s if s >= 1e4 => format!("{}k", num::fixed(size / 1e3, 0)),
        _ => num::number(size, 2),
    }
}

impl Book {
    /// The book in `rows`: each a level (`side` `bid` or `ask`, `price`,
    /// `size`), the last trade (`side` `trade`, `price`, `size`), one of
    /// your orders (`side` `buy` or `sell`, `price`, `qty`, `id`), or the
    /// tick (`side` `tick`, `price`). Rows that say none of these are
    /// left out.
    pub fn from_rows<'a>(rows: impl IntoIterator<Item = &'a Row>) -> Self {
        let mut book = Self::default();
        let (mut bids, mut asks) = (Vec::new(), Vec::new());
        for row in rows {
            let cell = |key: &str| row.cells.get(key);
            let number = |key: &str| cell(key).and_then(number_of);
            let Some(side) = cell("side").and_then(Value::as_str) else {
                continue;
            };
            let Some(price) = number("price") else {
                continue;
            };
            match side.trim().to_ascii_lowercase().as_str() {
                "bid" => bids.push((price, number("size").unwrap_or(0.0))),
                "ask" | "offer" => asks.push((price, number("size").unwrap_or(0.0))),
                "trade" | "last" => {
                    book.last = Some(price);
                    book.last_size = number("size");
                }
                "tick" if price > 0.0 => book.tick = Some(price),
                word => {
                    if let Some(side) = Side::of(word)
                        && book.orders.len() < MOST_LEVELS
                    {
                        book.orders.push(Order {
                            id: cell("id").and_then(id_of),
                            price,
                            side,
                            qty: number("qty").or_else(|| number("size")).unwrap_or(0.0),
                        });
                    }
                }
            }
        }
        book.bids = side_of(bids, Side::Buy);
        book.asks = side_of(asks, Side::Sell);
        book
    }

    /// Takes one message from a source that writes the book whole:
    ///
    /// * `bids`, `asks`: every level of the side, in place of those there,
    ///   `[[price, size], …]` or `[{"price", "size"}, …]`;
    /// * `last`: the last trade's price (and `last_size`);
    /// * `orders`: your working orders, in place of those there,
    ///   `[{"price", "side": "buy" | "sell", "qty", "id"}]`;
    /// * `tick`: the price step, every price between the levels a row;
    /// * `title`, `decimals`, `clear`.
    ///
    /// # Errors
    ///
    /// Why it does not read: nothing of it is taken then.
    pub fn apply(&mut self, message: &Value) -> Result<(), String> {
        let object = message.as_object().ok_or("a message is an object")?;
        let bids = object
            .get("bids")
            .map(|b| levels_of(b, "bids"))
            .transpose()?;
        let asks = object
            .get("asks")
            .map(|a| levels_of(a, "asks"))
            .transpose()?;
        let orders = object.get("orders").map(orders_of).transpose()?;
        let tick = match object.get("tick") {
            None => self.tick,
            Some(Value::Null) => None,
            Some(tick) => Some(
                number_of(tick)
                    .filter(|t| *t > 0.0)
                    .ok_or("tick is a price step above nought")?,
            ),
        };
        if object.get("clear").and_then(Value::as_bool) == Some(true) {
            self.bids.clear();
            self.asks.clear();
            self.orders.clear();
            self.last = None;
            self.last_size = None;
        }
        self.tick = tick;
        if let Some(bids) = bids {
            self.bids = side_of(bids, Side::Buy);
        }
        if let Some(asks) = asks {
            self.asks = side_of(asks, Side::Sell);
        }
        if let Some(orders) = orders {
            self.orders = orders;
        }
        if let Some(last) = object.get("last") {
            self.last = number_of(last);
        }
        if let Some(size) = object.get("last_size") {
            self.last_size = number_of(size);
        }
        if let Some(title) = object.get("title") {
            self.title = title.as_str().map(str::to_owned);
        }
        if let Some(decimals) = object.get("decimals").and_then(Value::as_u64) {
            self.decimals = usize::try_from(decimals.min(10)).ok();
        }
        Ok(())
    }

    /// The price step, when there is one.
    #[must_use]
    pub const fn tick(&self) -> Option<f64> {
        self.tick
    }

    /// Sets the price step, `None` for none. One that isn't above nought
    /// is none.
    pub fn set_tick(&mut self, tick: Option<f64>) {
        self.tick = tick.filter(|t| t.is_finite() && *t > 0.0);
    }

    /// The bids, the best first.
    #[must_use]
    pub fn bids(&self) -> &[Level] {
        &self.bids
    }

    /// The asks, the best first.
    #[must_use]
    pub fn asks(&self) -> &[Level] {
        &self.asks
    }

    /// A side's levels, the best first.
    #[must_use]
    pub fn side(&self, side: Side) -> &[Level] {
        match side {
            Side::Buy => &self.bids,
            Side::Sell => &self.asks,
        }
    }

    /// The last trade's price.
    #[must_use]
    pub const fn last(&self) -> Option<f64> {
        self.last
    }

    /// The last trade's size.
    #[must_use]
    pub const fn last_size(&self) -> Option<f64> {
        self.last_size
    }

    /// Your working orders.
    #[must_use]
    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    /// Whether it has nothing to show.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bids.is_empty()
            && self.asks.is_empty()
            && self.last.is_none()
            && self.orders.is_empty()
    }

    /// The best bid and the best ask.
    #[must_use]
    pub fn inside(&self) -> (Option<Level>, Option<Level>) {
        (self.bids.first().copied(), self.asks.first().copied())
    }

    /// The best ask less the best bid.
    #[must_use]
    pub fn spread(&self) -> Option<f64> {
        match self.inside() {
            (Some(bid), Some(ask)) => num::finite(ask.0 - bid.0),
            _ => None,
        }
    }

    /// The size on `side` at `price`.
    #[must_use]
    pub fn size_at(&self, side: Side, price: f64) -> Option<f64> {
        self.side(side)
            .iter()
            .find(|level| same(level.0, price))
            .map(|level| level.1)
    }

    /// The sizes on `side` from the inside market out to `price`, added
    /// up: none past the side's last level, or on the wrong side of the
    /// inside.
    #[must_use]
    pub fn total_at(&self, side: Side, price: f64) -> Option<f64> {
        let levels = self.side(side);
        let at = levels.iter().position(|level| same(level.0, price))?;
        let sizes: Vec<f64> = levels[..=at].iter().map(|level| level.1).collect();
        Some(num::sum(&sizes))
    }

    /// Your orders on `side` at `price`, their quantities added up.
    #[must_use]
    pub fn mine_at(&self, side: Side, price: f64) -> f64 {
        let qty: Vec<f64> = self
            .orders
            .iter()
            .filter(|o| o.side == side && same(o.price, price))
            .map(|o| o.qty)
            .collect();
        num::sum(&qty)
    }

    /// The prices it has rows for, the highest first: every level's, the
    /// last price's and your orders', and with a tick every step between
    /// the lowest and the highest (at most [`MOST_LEVELS`]).
    #[must_use]
    pub fn prices(&self) -> Vec<f64> {
        let mut prices: Vec<f64> = self
            .bids
            .iter()
            .chain(&self.asks)
            .map(|level| level.0)
            .chain(self.last)
            .chain(self.orders.iter().map(|order| order.price))
            .collect();
        if let Some(tick) = self.tick
            && let (Some(low), Some(high)) = (
                prices.iter().copied().reduce(f64::min),
                prices.iter().copied().reduce(f64::max),
            )
        {
            let steps = ((high - low) / tick).round();
            let most = num::of_count(u64::try_from(MOST_LEVELS).unwrap_or(u64::MAX));
            if steps.is_finite() && steps < most {
                let steps = num::to_u64(steps);
                prices.extend(
                    (0..=steps)
                        .map(|n| (low + num::of_count(n) * tick) / tick)
                        .map(|units| units.round() * tick),
                );
            }
        }
        prices.sort_by(|a, b| b.total_cmp(a));
        prices.dedup_by(|a, b| same(*a, *b));
        prices
    }

    /// The places a price is shown to: as the source said, else the
    /// tick's own, else two.
    #[must_use]
    pub fn places(&self) -> usize {
        self.decimals.unwrap_or_else(|| {
            self.tick.map_or(2, |tick| {
                // A tick's own places, as it was written; no more than a
                // price is ever shown to.
                let text = tick.to_string();
                text.split_once('.')
                    .map_or(0, |(_, places)| places.len())
                    .min(10)
            })
        })
    }

    /// `price` as the book shows it.
    #[must_use]
    pub fn price_text(&self, price: f64) -> String {
        num::fixed(price, self.places())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(key: usize, side: &str, price: f64) -> Row {
        Row {
            key: key.to_string(),
            cells: [
                ("side".to_owned(), json!(side)),
                ("price".to_owned(), json!(price)),
                ("size".to_owned(), json!(1)),
            ]
            .into_iter()
            .collect(),
            context: None,
            highlight: None,
        }
    }

    #[test]
    fn a_level_of_no_size_is_left_out_however_the_side_comes() {
        let mut book = Book::default();
        let sent =
            json!({"bids": [[100, 0], [99, 5], [98, -1]], "asks": [{"price": 101, "size": 0}]});
        assert_eq!(book.apply(&sent), Ok(()));
        assert_eq!(book.bids(), &[(99.0, 5.0)]);
        assert_eq!(book.asks(), &[]);
        let rows = [row(1, "bid", 100.0), row(2, "bid", 99.0)];
        let mut gone = rows[0].clone();
        gone.cells.insert("size".to_owned(), json!(0));
        let from_rows = Book::from_rows(&[gone, rows[1].clone()]);
        assert_eq!(from_rows.bids(), &[(99.0, 1.0)]);
    }

    #[test]
    fn past_the_most_levels_the_best_are_kept() {
        // The best bid comes last: kept over the worst ones before it.
        let mut rows: Vec<Row> = (0..MOST_LEVELS + 5)
            .map(|n| row(n, "bid", num::of_count(n as u64)))
            .collect();
        rows.push(row(9999, "ask", 1e6));
        let book = Book::from_rows(&rows);
        assert_eq!(book.bids().len(), MOST_LEVELS);
        assert_eq!(book.bids()[0].0, num::of_count((MOST_LEVELS + 4) as u64));
    }
}
