//! A depth ladder (a DOM, depth of market): prices down the middle, the
//! highest at the top; the size bid at each on the left and the size
//! offered on the right, each over a bar as long as its share of the
//! biggest; the inside market (the best bid and ask) marked, the last
//! trade's price pointed at, and your working orders beside their
//! prices. The cursor is on a price: `b` buys there, `s` sells, `x`
//! cancels what you have there, each told to the source.
//!
//! The colours are the table's colour code ([`crate::table::colours`]):
//! bids in the buy tone, asks in the sell tone, your orders in info.
//!
//! Its source sends JSON objects ([`Ladder::apply`]):
//!
//! * `bids`, `asks`: every level of the side, in place of those there:
//!   `[[price, size], …]` or `[{"price", "size"}, …]`, the sizes of a
//!   price given twice added up and a level of size 0 left out;
//! * `last`: the last trade's price (and `last_size`);
//! * `orders`: your working orders, in place of those there:
//!   `[{"price", "side": "buy" | "sell", "qty"}]`;
//! * `tick`: the price step: with it, every price between the levels has
//!   a row (a level with nothing at it shown empty), as a ladder does;
//! * `title`, `decimals`, `clear`.
//!
//! Keys: `j` `k` move, `c` (or Esc) centres on the inside market and
//! keeps it there, `b` `s` buy and sell at the cursor's price, `x`
//! cancels there, Enter picks the price. Once the cursor's level went
//! they do nothing until it is on a price again.

use std::fmt::Write as _;

use i3tui_rows::book::{Book, same, size_said};
pub use i3tui_rows::book::{Level, MOST_LEVELS, Order, Side};
use i3tui_tiles::{Chord, Key, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use serde_json::Value;

use crate::table::colours;
use crate::table::model::Tone;

/// What the person did, for the source.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// `b` or `s`: an order asked for at `price`.
    Order {
        /// Buying or selling.
        side: Side,
        /// At this price.
        price: f64,
    },
    /// `x`: your orders at `price` to cancel.
    Cancel {
        /// At this price.
        price: f64,
    },
    /// Enter on a price.
    Pick {
        /// The price.
        price: f64,
    },
}

/// A depth ladder. Its book is `i3tui_rows::book`'s, shared with the
/// ladder component.
#[derive(Debug)]
pub struct Ladder {
    theme: Theme,
    book: Book,
    /// The price the cursor is on; none: centred on the inside market,
    /// kept there as it moves.
    cursor: Option<f64>,
    events: Vec<Event>,
}

impl Ladder {
    /// An empty ladder, drawn in `theme`.
    #[must_use]
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            book: Book::default(),
            cursor: None,
            events: Vec::new(),
        }
    }

    /// Its title, as its source said.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.book.title.as_deref()
    }

    /// Draws in `theme` from now on: its host hands it the theme in force
    /// before each draw, as [`i3tui_tiles::Component::set_theme`] does.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// The best bid and the best ask.
    #[must_use]
    pub fn inside(&self) -> (Option<Level>, Option<Level>) {
        self.book.inside()
    }

    /// Your working orders.
    #[must_use]
    pub fn orders(&self) -> &[Order] {
        self.book.orders()
    }

    /// The price the cursor is on: as moved, else the best bid (else the
    /// best ask, the last price, the first price drawn).
    #[must_use]
    pub fn cursor_price(&self) -> Option<f64> {
        self.cursor
            .or_else(|| self.book.bids().first().map(|level| level.0))
            .or_else(|| self.book.asks().first().map(|level| level.0))
            .or(self.book.last())
            // A ladder of only your orders still has prices to move on.
            .or_else(|| self.prices().first().copied())
    }

    /// Takes one message from its source, as [`Book::apply`] reads it.
    ///
    /// # Errors
    ///
    /// Why it does not read: nothing of it is taken then.
    pub fn apply(&mut self, message: &Value) -> Result<(), String> {
        self.book.apply(message)?;
        if message.get("clear").and_then(Value::as_bool) == Some(true) {
            self.cursor = None;
        }
        Ok(())
    }

    /// The prices it has rows for, the highest first ([`Book::prices`]).
    #[must_use]
    pub fn prices(&self) -> Vec<f64> {
        self.book.prices()
    }

    fn places(&self) -> usize {
        self.book.places()
    }

    /// What the person did since last asked.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Takes a key: whether it was the ladder's.
    pub fn key(&mut self, chord: Chord) -> bool {
        if chord.ctrl || chord.alt {
            return false;
        }
        let prices = self.prices();
        let price = self.cursor_price();
        // The cursor's row, or where its level was (that level gone): the
        // first price at or under it, prices running down.
        let on = price.map(|price| {
            let at = prices
                .iter()
                .position(|p| *p < price || same(*p, price))
                .unwrap_or(prices.len());
            (at, prices.get(at).is_some_and(|p| same(*p, price)))
        });
        let last = prices.len().saturating_sub(1);
        // The price a key acts on: the cursor's, while its row is there
        // (drawn as the cursor); none once its level went.
        let shown = price.filter(|_| on.is_some_and(|(_, exact)| exact));
        match chord.key {
            Key::Char('j') | Key::Down => {
                self.cursor = on.and_then(|(at, exact)| {
                    let to = if exact { at + 1 } else { at };
                    prices.get(to.min(last)).copied()
                });
            }
            Key::Char('k') | Key::Up => {
                self.cursor =
                    on.and_then(|(at, _)| prices.get(at.saturating_sub(1).min(last)).copied());
            }
            Key::Char('c') | Key::Esc => self.cursor = None,
            Key::Char(c @ ('b' | 's')) => {
                if let Some(price) = shown {
                    let side = if c == 'b' { Side::Buy } else { Side::Sell };
                    self.events.push(Event::Order { side, price });
                }
            }
            Key::Char('x') => {
                if let Some(price) = shown {
                    self.events.push(Event::Cancel { price });
                }
            }
            Key::Enter => {
                if let Some(price) = shown {
                    self.events.push(Event::Pick { price });
                }
            }
            _ => return false,
        }
        true
    }

    /// Moves the cursor a row by a wheel's turn.
    pub fn scroll(&mut self, down: bool) {
        self.key(Chord::plain(if down {
            Key::Char('j')
        } else {
            Key::Char('k')
        }));
    }

    /// The ladder as text: a row a price, bid size, price, ask size
    /// (what a search or `pane.read` reads).
    #[must_use]
    pub fn as_text(&self) -> String {
        let d = self.places();
        let mut text = String::from("Bid\tPrice\tAsk");
        for price in self.prices() {
            let size = |side: &[(f64, f64)]| {
                side.iter()
                    .find(|level| same(level.0, price))
                    .map_or_else(String::new, |level| size_said(level.1))
            };
            let _ = write!(
                text,
                "\n{}\t{}\t{}",
                size(self.book.bids()),
                crate::num::fixed(price, d),
                size(self.book.asks())
            );
        }
        text
    }

    /// Draws it in `area`.
    pub fn render(&mut self, area: Rect, buf: &mut Buffer) {
        let _span = i3tui_tiles::trace::span("ladder.draw");
        ratatui::widgets::Widget::render(ratatui::widgets::Clear, area, buf);
        if area.width < 20 || area.height < 4 {
            return;
        }
        let dim = self.theme.dim();
        self.draw_head(area, buf);
        let prices = self.prices();
        let cols = self.columns(area, &prices);
        // The headings.
        let y = area.y + 1;
        let side = usize::from(cols.side);
        let bid = i3tui_tiles::text::pad_left("Bid", side);
        crate::put_in(buf, area, (cols.bid, y), &bid, side, dim);
        let width = usize::from(cols.price_width);
        let price = i3tui_tiles::text::centre("Price", width);
        crate::put_in(buf, area, (cols.price, y), &price, width, dim);
        crate::put_in(buf, area, (cols.ask, y), "Ask", side, dim);
        if prices.is_empty() {
            let width = usize::from(area.width);
            crate::put_in(
                buf,
                area,
                (area.x, y + 1),
                "waiting for the book",
                width,
                dim,
            );
            return;
        }
        // The rows in sight: the cursor's (or the inside market's) in the
        // middle.
        let rows = usize::from(area.height - 2);
        let (best_bid, best_ask) = self.inside();
        let centre = self
            .cursor
            .or_else(|| match (best_bid, best_ask) {
                (Some(bid), Some(ask)) => Some(f64::midpoint(bid.0, ask.0)),
                (bid, ask) => bid.or(ask).map(|level| level.0).or(self.book.last()),
            })
            .and_then(|price| prices.iter().position(|p| *p < price || same(*p, price)))
            .unwrap_or(0);
        let top = centre
            .saturating_sub(rows / 2)
            .min(prices.len().saturating_sub(rows));
        let sizes: Vec<f64> = self
            .book
            .bids()
            .iter()
            .chain(self.book.asks())
            .map(|level| level.1)
            .collect();
        let most = crate::num::range(&sizes).map_or(0.0, |(_, most)| most.max(0.0));
        for (line, price) in prices.iter().skip(top).take(rows).enumerate() {
            let y = area.y + 2 + u16::try_from(line).unwrap_or(0);
            let row = Row {
                area,
                y,
                price: *price,
            };
            let level = |side: &[Level]| side.iter().find(|l| same(l.0, *price)).map(|l| l.1);
            let (bid, ask) = (level(self.book.bids()), level(self.book.asks()));
            if let Some(size) = bid {
                draw_size(&row, &cols, Side::Buy, size / most, size, buf);
            }
            if let Some(size) = ask {
                draw_size(&row, &cols, Side::Sell, size / most, size, buf);
            }
            self.draw_price(&row, &cols, bid.is_some() || ask.is_some(), buf);
            self.draw_orders(&row, &cols, buf);
        }
    }

    /// The top line: the title, the spread, the sizes each side.
    fn draw_head(&self, area: Rect, buf: &mut Buffer) {
        let d = self.places();
        let total = |side: &[Level]| {
            let sizes: Vec<f64> = side.iter().map(|level| level.1).collect();
            crate::num::sum(&sizes)
        };
        let spread = match self.inside() {
            (Some(bid), Some(ask)) => format!("spread {}", crate::num::fixed(ask.0 - bid.0, d)),
            _ => String::new(),
        };
        let head = format!(
            "{}  {spread}  bids {}  asks {}",
            self.title().unwrap_or(""),
            size_said(total(self.book.bids())),
            size_said(total(self.book.asks()))
        );
        crate::put_in(
            buf,
            area,
            (area.x, area.y),
            head.trim_start(),
            usize::from(area.width),
            Style::from(self.theme.text).add_modifier(Modifier::BOLD),
        );
    }

    /// Where its columns go: orders, bid size, price, ask size, orders.
    fn columns(&self, area: Rect, prices: &[f64]) -> Columns {
        let d = self.places();
        let price_width = prices
            .iter()
            .map(|p| crate::num::fixed(*p, d).len())
            .max()
            .unwrap_or(6)
            + 3;
        let price_width = u16::try_from(price_width).unwrap_or(10);
        let orders = 7.min((area.width.saturating_sub(price_width)) / 6);
        let side = (area.width.saturating_sub(price_width + orders * 2)) / 2;
        let bid = area.x + orders;
        let price = bid + side;
        let ask = price + price_width;
        Columns {
            left_orders: area.x,
            bid,
            price,
            ask,
            right_orders: ask + side,
            side,
            price_width,
            orders,
        }
    }

    /// A row's price: the inside market's in its side's colours, the last
    /// trade's pointed at, the cursor's reversed, one with no size dim.
    fn draw_price(&self, row: &Row, cols: &Columns, sized: bool, buf: &mut Buffer) {
        let (price, d) = (row.price, self.places());
        let (best_bid, best_ask) = self.inside();
        let plain = Style::from(self.theme.text);
        let mut style = if best_bid.is_some_and(|b| same(b.0, price)) {
            colours::row(Tone::Buy, false).add_modifier(Modifier::BOLD)
        } else if best_ask.is_some_and(|a| same(a.0, price)) {
            colours::row(Tone::Sell, false).add_modifier(Modifier::BOLD)
        } else if sized {
            plain
        } else {
            self.theme.dim()
        };
        if self.cursor_price().is_some_and(|c| same(c, price)) {
            style = style.add_modifier(Modifier::REVERSED);
        }
        let text = format!(
            " {} ",
            i3tui_tiles::text::centre(
                &crate::num::fixed(price, d),
                usize::from(cols.price_width - 2)
            )
        );
        let width = usize::from(cols.price_width);
        crate::put_in(buf, row.area, (cols.price, row.y), &text, width, style);
        if self.book.last().is_some_and(|l| same(l, price)) {
            let mark = plain
                .fg(colours::text(Tone::Info, false))
                .add_modifier(Modifier::BOLD);
            crate::put_in(buf, row.area, (cols.price, row.y), "▶", 1, mark);
        }
    }

    /// Your orders at a row's price, beside their side.
    fn draw_orders(&self, row: &Row, cols: &Columns, buf: &mut Buffer) {
        if cols.orders <= 1 {
            return;
        }
        let width = usize::from(cols.orders - 1);
        for (side, x) in [
            (Side::Buy, cols.left_orders),
            (Side::Sell, cols.right_orders),
        ] {
            let qty = self.book.mine_at(side, row.price);
            if qty > 0.0 {
                let text = i3tui_tiles::text::centre(&size_said(qty), width);
                let style = colours::row(Tone::Info, false);
                crate::put_in(buf, row.area, (x, row.y), &text, width, style);
            }
        }
    }
}

/// A side's size at a row: a bar `share` of the side's width growing
/// out from the price, the size on it.
fn draw_size(row: &Row, cols: &Columns, side: Side, share: f64, amount: f64, buf: &mut Buffer) {
    let cells =
        u16::try_from(crate::num::cells(share, usize::from(cols.side))).unwrap_or(cols.side);
    let (text_colour, ground) = match side {
        Side::Buy => (colours::text(Tone::Buy, false), colours::BID_BAR),
        Side::Sell => (colours::text(Tone::Sell, false), colours::ASK_BAR),
    };
    let style = Style::default().fg(text_colour).bg(ground);
    let (bar, text) = match side {
        Side::Buy => (
            cols.price - cells..cols.price,
            format!("{} ", size_said(amount)),
        ),
        Side::Sell => (
            cols.ask..cols.ask + cells,
            format!(" {}", size_said(amount)),
        ),
    };
    for x in bar {
        buf[(x, row.y)].set_symbol(" ").set_style(style);
    }
    let w = u16::try_from(i3tui_tiles::text::width(&text))
        .unwrap_or(0)
        .min(cols.side);
    let x = match side {
        Side::Buy => cols.price - w,
        Side::Sell => cols.ask,
    };
    let on = if cells >= w {
        style
    } else {
        Style::default().fg(text_colour)
    };
    crate::put_in(
        buf,
        row.area,
        (x, row.y),
        &text,
        usize::from(w),
        on.add_modifier(Modifier::BOLD),
    );
}

/// Where a ladder's columns start, and their widths.
struct Columns {
    left_orders: u16,
    bid: u16,
    price: u16,
    ask: u16,
    right_orders: u16,
    /// A side's size column's width.
    side: u16,
    price_width: u16,
    /// An orders column's width.
    orders: u16,
}

/// A row being drawn: where, and its price.
struct Row {
    area: Rect,
    y: u16,
    price: f64,
}

#[cfg(test)]
mod tests {
    use super::{Event, Ladder, Side, Tone};
    use i3tui_tiles::{Chord, Key, Theme};
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use serde_json::json;

    fn ladder() -> Ladder {
        let mut ladder = Ladder::new(Theme::default());
        let ok = ladder.apply(&json!({
            "title": "AAPL", "tick": 0.01,
            "bids": [[190.48, 300], [190.50, 500], {"price": 190.47, "size": 1200}],
            "asks": [[190.53, 400], [190.52, 100]],
            "last": 190.52,
            "orders": [{"price": 190.48, "side": "buy", "qty": 100}],
        }));
        assert_eq!(ok, Ok(()));
        ladder
    }

    fn screen(ladder: &mut Ladder) -> (Vec<String>, Buffer) {
        let area = Rect::new(0, 0, 48, 12);
        let mut buf = Buffer::empty(area);
        ladder.render(area, &mut buf);
        let lines = (0..area.height)
            .map(|y| (0..area.width).map(|x| buf[(x, y)].symbol()).collect())
            .collect();
        (lines, buf)
    }

    #[test]
    fn its_rows_are_every_tick_between_the_levels_highest_first() {
        let mut ladder = ladder();
        let prices: Vec<String> = ladder
            .prices()
            .iter()
            .map(|p| crate::num::fixed(*p, 2))
            .collect();
        assert_eq!(
            prices,
            [
                "190.53", "190.52", "190.51", "190.50", "190.49", "190.48", "190.47"
            ]
        );
        assert_eq!(
            ladder.inside(),
            (Some((190.50, 500.0)), Some((190.52, 100.0))),
            "sorted"
        );
        assert!(
            ladder.apply(&json!({"bids": [[1]]})).is_err(),
            "a level has a size"
        );
    }

    #[test]
    fn it_draws_bids_and_asks_in_their_tones_around_the_prices() {
        use crate::table::colours;
        let mut ladder = ladder();
        let (lines, buf) = screen(&mut ladder);
        assert!(lines[0].contains("spread 0.02"), "{lines:?}");
        let row = |price: &str| {
            lines
                .iter()
                .position(|line| line.contains(price))
                .unwrap_or(0)
        };
        let (ask, bid) = (row("190.53"), row("190.50"));
        assert!(ask < bid, "the highest at the top: {lines:?}");
        assert!(lines[bid].contains("500"), "{lines:?}");
        assert!(
            lines[row("190.52")].contains('▶'),
            "the last trade: {lines:?}"
        );
        // The bid's bar in its tone, behind its size.
        let y = u16::try_from(bid).unwrap_or(0);
        assert!(
            (0..48).any(|x| buf[(x, y)].bg == colours::BID_BAR),
            "{lines:?}"
        );
        let y = u16::try_from(ask).unwrap_or(0);
        assert!(
            (0..48).any(|x| buf[(x, y)].bg == colours::ASK_BAR),
            "{lines:?}"
        );
        // Your order beside its price, in info.
        let y = u16::try_from(row("190.48")).unwrap_or(0);
        assert!(
            (0..48)
                .any(|x| buf[(x, y)].bg == colours::row(Tone::Info, false).bg.unwrap_or_default()),
            "{lines:?}"
        );
    }

    #[test]
    fn keys_move_buy_sell_and_cancel_at_the_cursors_price() {
        let mut ladder = ladder();
        assert_eq!(ladder.cursor_price(), Some(190.50), "the best bid");
        assert!(ladder.key(Chord::plain(Key::Char('k'))));
        assert!(ladder.key(Chord::plain(Key::Char('k'))));
        assert!(ladder.key(Chord::plain(Key::Char('s'))));
        assert!(ladder.key(Chord::plain(Key::Char('j'))));
        assert!(ladder.key(Chord::plain(Key::Char('j'))));
        assert!(ladder.key(Chord::plain(Key::Char('j'))));
        assert!(ladder.key(Chord::plain(Key::Char('b'))));
        assert!(ladder.key(Chord::plain(Key::Char('x'))));
        let events = ladder.take_events();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(
            matches!(events[0], Event::Order { side: Side::Sell, price } if near(price, 190.52)),
            "{events:?}"
        );
        assert!(
            matches!(events[1], Event::Order { side: Side::Buy, price } if near(price, 190.49)),
            "{events:?}"
        );
        assert!(
            matches!(events[2], Event::Cancel { price } if near(price, 190.49)),
            "{events:?}"
        );
        assert!(ladder.key(Chord::plain(Key::Char('c'))));
        assert_eq!(
            ladder.cursor_price(),
            Some(190.50),
            "back on the inside market"
        );
    }
}
