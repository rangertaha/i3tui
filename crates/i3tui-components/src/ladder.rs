//! Ladder: a depth ladder. Prices down the middle, bid sizes to the left
//! and ask sizes to the right as bars, the inside market and the last
//! trade marked, and your working orders in the outer columns. A click or
//! a key on a price asks for an order there, as an event. It never sends
//! anything itself. See docs/components/ladder.md.
//!
//! The book is rows in `StreamTable`'s change format, fed the way a `StreamTable` is, and
//! read into `i3tui_rows::book`, the one the ladder widget uses.

use std::collections::{HashMap, HashSet};
use std::io::Read;

use futures_core::Stream;
use i3tui_fdc3::Channel;
use i3tui_kernel::{Coalesce, Element, KeyAction, element};
use i3tui_rows::num::Finite;
use serde_json::{Value, json};

pub use i3tui_rows::book::Side;

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::plot::Broadcast;
use crate::rows::{Feed, on_channel};

/// Whether the ladder keeps the last trade in the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Recentre {
    /// It follows the last trade until you scroll away.
    #[default]
    Last,
    /// It stays where it is.
    Never,
}

/// What a bar's length shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Bars {
    /// Each level's own size.
    #[default]
    Size,
    /// The running total from the inside market out.
    Total,
}

/// The cursor moved to a price. One a frame, the latest.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelSelected {
    /// The price.
    pub price: Finite,
}

impl Coalesce for LevelSelected {}

/// `Enter` on a price.
#[derive(Clone, Debug, PartialEq)]
pub struct PricePicked {
    /// The price.
    pub price: Finite,
    /// It as an `i3tui.price` context.
    pub context: Value,
}

/// A click or a key asked for an order. The ladder sends nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderRequested {
    /// The instrument's ticker.
    pub symbol: String,
    /// Buy or sell.
    pub side: Side,
    /// At this price.
    pub price: Finite,
    /// How many.
    pub qty: u64,
}

/// `x` asked for one of your orders to be cancelled.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderCancelRequested {
    /// The order's id, when its source gave one.
    pub id: Option<String>,
    /// Its price.
    pub price: Finite,
}

/// It stopped following the last trade, or began again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowChanged {
    /// Whether it follows now.
    pub following: bool,
}

/// A depth ladder.
#[derive(Clone)]
pub struct Ladder {
    props: Props,
    channel: Option<Channel>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    symbol: String,
    depth: Feed,
    tick: Option<Finite>,
    /// The places prices are said with, none by the tick.
    decimals: Option<usize>,
    qty: u64,
    lot: u64,
    recentre: Recentre,
    bars: Bars,
    broadcast: Broadcast,
    border: Border,
    /// Its id, for its config section.
    id: Option<String>,
    /// The source orders and cancels go down to, its own by default.
    orders: Option<String>,
}

impl Ladder {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("down", &["j", "Down"], "the price below"),
        KeyAction::new("up", &["k", "Up"], "the price above"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("first", &["g g"], "the top price"),
        KeyAction::new("last", &["G"], "the bottom price"),
        KeyAction::new("centre", &["c"], "back to the middle, following it").moves(),
        KeyAction::new("buy", &["b"], "buy at the price").once(),
        KeyAction::new("sell", &["s"], "sell at the price").once(),
        KeyAction::new("cancel", &["x"], "cancel my orders at the price").once(),
        KeyAction::new("more", &["+", "="], "a lot more"),
        KeyAction::new("less", &["-"], "a lot less"),
        KeyAction::new("pick", &["Enter"], "pick the price"),
    ];

    /// A ladder for `symbol`.
    #[must_use]
    pub fn new(symbol: &str) -> Self {
        Self {
            props: Props {
                symbol: symbol.to_owned(),
                depth: Feed::rows([]),
                tick: None,
                decimals: None,
                qty: 100,
                lot: 1,
                recentre: Recentre::Last,
                bars: Bars::Size,
                broadcast: Broadcast::OnPick,
                border: Border::Auto,
                id: None,
                orders: None,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// The book as rows in `StreamTable`'s change format: each row a level
    /// (`side` `bid` or `ask`, `price`, `size`), the last trade (`side`
    /// `trade`), one of your orders (`side` `buy` or `sell`, `price`,
    /// `qty`, `id`) or the tick (`side` `tick`, `price`). A row with a
    /// `symbol` is only for that symbol.
    #[must_use]
    pub fn feed(mut self, feed: Feed) -> Self {
        self.props.depth = feed;
        self
    }

    /// The places its prices are said with, at most 10; none, as many as
    /// the tick has.
    #[must_use]
    pub fn decimals(mut self, decimals: impl Into<Option<usize>>) -> Self {
        self.props.decimals = decimals.into();
        self
    }

    /// The book from the runtime's source `name`, rows as
    /// [`Ladder::feed`] takes them: `market`, or `market/depth` for its
    /// lines on one topic. Orders and cancels go back down to it, and a
    /// badge in the corner says how it's doing.
    #[must_use]
    pub fn source(self, name: impl Into<String>) -> Self {
        self.feed(Feed::source(name))
    }

    /// Where orders and cancels go: the source `name`, in place of the
    /// one it's fed by. Each goes as a JSON line, `{"event": "order",
    /// "symbol", "side", "price", "qty"}` or `{"event": "cancel", "id",
    /// "price"}`.
    #[must_use]
    pub fn orders(mut self, name: impl Into<String>) -> Self {
        self.props.orders = Some(name.into());
        self
    }

    /// The book as a stream of the ladder's own changes, the ones
    /// [`Ladder::json_lines`] reads.
    #[must_use]
    pub fn stream(self, changes: impl Stream<Item = Value> + Send + 'static) -> Self {
        let mut depth = Depth::default();
        self.feed(Feed::stream_with(changes, move |c| depth.change(c)))
    }

    /// The book as JSON lines: `{"book": {"bids": [[189.22, 3400]],
    /// "asks": [..]}}`, `{"level": {"side": "bid", "price", "size"}}`,
    /// `{"trade": {"price", "size"}}`, `{"orders": [..]}`, `{"tick": ..}`
    /// and `{"status": ..}`, each with a `symbol` if you like. `StreamTable`
    /// changes go through as they are.
    #[must_use]
    pub fn json_lines(self, reader: impl Read + Send + 'static) -> Self {
        let mut depth = Depth::default();
        self.feed(Feed::json_lines_with(reader, move |c| depth.change(c)))
    }

    /// The price step. The source's by default, or none, a row only for
    /// each price with something at it.
    #[must_use]
    pub fn tick(mut self, tick: f64) -> Self {
        if let Some(tick) = Finite::new(tick).filter(|t| *t > Finite::ZERO) {
            self.props.tick = Some(tick);
        }
        self
    }

    /// What a click or a key asks for. 100 by default.
    #[must_use]
    pub fn qty(mut self, qty: u64) -> Self {
        self.props.qty = qty.max(1);
        self
    }

    /// The step for `+` and `-`. 1 by default.
    #[must_use]
    pub fn lot(mut self, lot: u64) -> Self {
        self.props.lot = lot.max(1);
        self
    }

    /// Whether it keeps the last trade in the middle. `Last` by default.
    #[must_use]
    pub fn recentre(mut self, recentre: Recentre) -> Self {
        self.props.recentre = recentre;
        self
    }

    /// What a bar's length shows. `Size` by default.
    #[must_use]
    pub fn bars(mut self, bars: Bars) -> Self {
        self.props.bars = bars;
        self
    }

    /// The FDC3 channel prices go out and come in on.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    /// When a price goes out on the channel. On pick by default.
    #[must_use]
    pub fn broadcast(mut self, broadcast: Broadcast) -> Self {
        self.props.broadcast = broadcast;
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    common_options!();
}

impl From<Ladder> for Element {
    fn from(mut ladder: Ladder) -> Self {
        // Its id is the contract's, given with the other shared options.
        ladder.props.id.clone_from(&ladder.common.id);
        ladder.common.apply(on_channel(
            element(imp::Ladder, ladder.props),
            ladder.channel,
        ))
    }
}

/// The ladder's own changes turned into `StreamTable` changes, keyed so a level,
/// the last trade and an order each keep one row. It remembers the keys
/// it made, so a whole book or a list of orders takes the place of the
/// ones before. The keys are kept by symbol, so one symbol's book or
/// orders never take the place of another's.
#[derive(Default)]
struct Depth {
    levels: HashMap<Option<String>, HashSet<String>>,
    orders: HashMap<Option<String>, HashSet<String>>,
}

impl Depth {
    #[allow(clippy::too_many_lines)]
    fn change(&mut self, line: Value) -> Value {
        let Some(object) = line.as_object() else {
            return line;
        };
        let ours = ["book", "level", "trade", "orders", "tick"];
        if !ours.iter().any(|k| object.contains_key(*k)) {
            return line;
        }
        let symbol = object.get("symbol").and_then(Value::as_str);
        let key = |what: &str| match symbol {
            Some(s) => format!("{s} {what}"),
            None => what.to_owned(),
        };
        let row = |what: &str, mut fields: Value| {
            fields["key"] = json!(key(what));
            if let Some(s) = symbol {
                fields["symbol"] = json!(s);
            }
            fields
        };
        let mut upsert = Vec::new();
        let mut remove = Vec::new();
        let level = |side: &str, l: &Value| {
            let (price, size) = match l {
                Value::Array(pair) => (pair.first().cloned(), pair.get(1).cloned()),
                Value::Object(o) => (o.get("price").cloned(), o.get("size").cloned()),
                _ => (None, None),
            };
            let price = price.as_ref().and_then(i3tui_rows::number_of)?;
            let size = size
                .as_ref()
                .and_then(i3tui_rows::number_of)
                .unwrap_or_default();
            Some((format!("{side} {price}"), price, size))
        };
        if let Some(book) = object.get("book") {
            let mut made = HashSet::new();
            for side in ["bid", "ask"] {
                let list = book.get(format!("{side}s")).and_then(Value::as_array);
                for l in list.into_iter().flatten() {
                    if let Some((what, price, size)) = level(side, l) {
                        let k = key(&what);
                        upsert.push(row(
                            &what,
                            json!({"side": side, "price": price, "size": size}),
                        ));
                        made.insert(k);
                    }
                }
            }
            let had = self.levels.insert(symbol.map(str::to_owned), made.clone());
            remove.extend(had.unwrap_or_default().difference(&made).cloned());
        }
        if let Some(l) = object.get("level") {
            let side = l
                .get("side")
                .and_then(Value::as_str)
                .and_then(Side::of)
                .map(|s| if s == Side::Buy { "bid" } else { "ask" });
            if let Some((what, price, size)) = side.and_then(|side| level(side, l)) {
                let k = key(&what);
                if size > Finite::ZERO {
                    upsert.push(row(
                        &what,
                        json!({"side": side, "price": price, "size": size}),
                    ));
                    self.levels
                        .entry(symbol.map(str::to_owned))
                        .or_default()
                        .insert(k);
                } else {
                    if let Some(levels) = self.levels.get_mut(&symbol.map(str::to_owned)) {
                        levels.remove(&k);
                    }
                    remove.push(k);
                }
            }
        }
        if let Some(trade) = object.get("trade") {
            upsert.push(row(
                "trade",
                json!({"side": "trade", "price": trade.get("price"), "size": trade.get("size")}),
            ));
        }
        if let Some(tick) = object.get("tick") {
            upsert.push(row("tick", json!({"side": "tick", "price": tick})));
        }
        if let Some(orders) = object.get("orders").and_then(Value::as_array) {
            let mut made = HashSet::new();
            for (n, o) in orders.iter().enumerate() {
                let id = o.get("id").map_or_else(
                    || n.to_string(),
                    |id| match id {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    },
                );
                let what = format!("order {id}");
                let side = o.get("side").and_then(Value::as_str).and_then(Side::of);
                let Some(side) = side else { continue };
                made.insert(key(&what));
                upsert.push(row(
                    &what,
                    json!({"side": side.name(), "price": o.get("price"), "qty": o.get("qty"), "id": id}),
                ));
            }
            let had = self.orders.insert(symbol.map(str::to_owned), made.clone());
            remove.extend(had.unwrap_or_default().difference(&made).cloned());
        }
        let mut out = json!({});
        if !upsert.is_empty() {
            out["upsert"] = json!(upsert);
        }
        if !remove.is_empty() {
            out["remove"] = json!(remove);
        }
        if let Some(status) = object.get("status") {
            out["status"] = status.clone();
        }
        out
    }
}

mod imp {
    use std::cell::RefCell;
    use std::fmt::Write as _;
    use std::rc::Rc;

    use i3tui_fdc3::Context;
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, Stream,
        leaf,
    };
    use i3tui_layout::{Breakpoint, use_breakpoints};
    use i3tui_rows::book::{Book, same, size_said};
    use i3tui_rows::num::{self, Finite};
    use i3tui_theme::{Role, Tone};
    use ratatui_core::layout::{Position, Rect};
    use ratatui_core::style::Style;
    use serde_json::{Value, json};

    use super::{
        Bars, FollowChanged, LevelSelected, OrderCancelRequested, OrderRequested, PricePicked,
        Props, Recentre, Side,
    };
    use crate::base::{Skin, bold, put};
    use crate::plot::{Boxed, Broadcast, Painted, use_channel};
    use i3tui_text::cells::width;

    /// `size` as [`size_said`] says it, or shorter when that has no room
    /// for all of it: never cut into another number.
    fn size_fit(size: Finite, room: u16) -> String {
        let said = size_said(size);
        if width(&said).get() <= room {
            said
        } else {
            num::fit(size.get(), 0, usize::from(room))
        }
    }
    use crate::rows::{Taps, use_feed};
    use crate::sourced::{events_to, use_source, with_badge};
    use i3tui_runtime::SourceRef;

    pub(super) struct Ladder;

    /// What a ladder keeps between frames.
    struct State {
        /// The symbol a context switched it to.
        symbol: Option<String>,
        /// The price the cursor is on; none: the best bid.
        cursor: Option<Finite>,
        following: bool,
        /// The price at the top row, while it isn't following.
        top: Option<Finite>,
        qty: u64,
        /// `g` pressed, waiting for the second.
        g: bool,
    }

    /// Where a frame put things, for the keys and the mouse.
    #[derive(Clone)]
    struct Placed {
        prices: Rc<Vec<Finite>>,
        /// The first price shown, and how many rows there are for prices.
        top: usize,
        rows: usize,
        /// The rows' first line, and where the price column starts and
        /// ends.
        y: u16,
        /// Where a row starts and ends, inside the border.
        x: (u16, u16),
        price: (u16, u16),
        /// Where the left column of yours ends and the right one starts.
        yours: (u16, u16),
        free: Option<Rect>,
        /// Your orders at each price, for `x`.
        mine: Rc<Vec<(Finite, Option<String>)>>,
    }

    impl Placed {
        /// The row of the first price at or under `price`.
        fn row_of(&self, price: Finite) -> usize {
            self.prices
                .iter()
                .position(|p| *p < price || same(*p, price))
                .unwrap_or(self.prices.len())
                .min(self.prices.len().saturating_sub(1))
        }
    }

    fn schema() -> Value {
        json!({"columns": [
            {"key": "side"},
            {"key": "price", "type": "number"},
            {"key": "size", "type": "number"},
            {"key": "qty", "type": "number"},
            {"key": "id"},
            {"key": "symbol"},
        ]})
    }

    impl Component for Ladder {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Ladder::KEYS;

        #[allow(clippy::too_many_lines, clippy::many_single_char_names)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let depth = use_source(cx, &p.depth, p.id.as_deref());
            let out = events_to(cx, &depth, p.orders.as_deref());
            let fed = use_feed(
                cx,
                &depth,
                Some(&schema()),
                Stream::default(),
                &Taps::default(),
            );
            let area = cx.use_area();
            let points = use_breakpoints(cx);
            let focused = cx.use_focus().shown();
            let (desktop, heard) = use_channel(cx);
            let emit = cx.emitter();
            let state = cx
                .use_ref(|| {
                    Rc::new(RefCell::new(State {
                        symbol: None,
                        cursor: None,
                        following: p.recentre == Recentre::Last,
                        top: None,
                        qty: p.qty,
                        g: false,
                    }))
                })
                .borrow()
                .clone();
            let tick = cx.use_state(|| 0u64);
            {
                let mut st = state.borrow_mut();
                if let Some(heard) = heard.as_ref() {
                    let json = heard.as_json();
                    if heard.is("fdc3.instrument")
                        && let Some(ticker) = json["id"]["ticker"].as_str()
                    {
                        st.symbol = Some(ticker.to_owned());
                        st.cursor = None;
                        st.top = None;
                        st.following = p.recentre == Recentre::Last;
                    }
                    if heard.is("i3tui.price")
                        && let Some(price) = i3tui_rows::number_of(&json["price"])
                    {
                        st.cursor = Some(price);
                    }
                }
            }
            let symbol = state
                .borrow()
                .symbol
                .clone()
                .unwrap_or_else(|| p.symbol.clone());
            let (mut book, status) = {
                let mut fed = fed.borrow_mut();
                let _ = fed.model.take_touched();
                let len = fed.model.len();
                let status = fed.model.status.clone();
                let rows = fed.model.rows(0, len);
                let book = Book::from_rows(rows.into_iter().filter(|row| {
                    row.cells
                        .get("symbol")
                        .and_then(Value::as_str)
                        .is_none_or(|s| s.eq_ignore_ascii_case(&symbol))
                }));
                (book, status)
            };
            let tick_now = p.tick.or(book.tick());
            book.set_tick(tick_now);
            book.set_decimals(p.decimals);
            let boxed =
                Boxed::new(cx, &skin, p.border, Some(&symbol)).badge(depth.source_name().is_some());

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let inner = boxed.draw(buf, buf.area, focused);
            let bp = skin.bp.min(Breakpoint::of(area.width, &points));
            let prices = Rc::new(book.prices());
            let rows = usize::from(inner.height.saturating_sub(2));
            let mut st = state.borrow_mut();
            // The cursor, on a price that's there.
            let default_at = book
                .bids()
                .first()
                .map(|l| l.0)
                .or(book.last())
                .or_else(|| prices.first().copied());
            let mut placed = Placed {
                prices: Rc::clone(&prices),
                top: 0,
                rows,
                y: inner.y + 1,
                x: (inner.x, inner.right()),
                price: (0, 0),
                yours: (0, u16::MAX),
                free: None,
                mine: Rc::new(
                    book.orders()
                        .iter()
                        .map(|o| (o.price, o.id.clone()))
                        .collect(),
                ),
            };
            let cursor = st.cursor.or(default_at).map(|c| placed.row_of(c));
            let most_top = prices.len().saturating_sub(rows);
            let top = if st.following {
                let centre = book
                    .last()
                    .or_else(|| match book.inside() {
                        (Some(b), Some(a)) => {
                            Some(Finite::lossy(f64::midpoint(b.0.get(), a.0.get())))
                        }
                        (b, a) => b.or(a).map(|l| l.0),
                    })
                    .map_or(0, |c| placed.row_of(c));
                centre.saturating_sub(rows / 2).min(most_top)
            } else {
                let top = st.top.map_or_else(
                    || cursor.unwrap_or(0).saturating_sub(rows / 2),
                    |t| placed.row_of(t),
                );
                top.min(most_top)
            };
            if !st.following {
                st.top = prices.get(top).copied();
            }
            placed.top = top;

            // The columns: yours, totals at Lg, bids, the price, asks,
            // totals, yours.
            let xs = bp < Breakpoint::Sm;
            let md = bp >= Breakpoint::Md;
            let lg = bp >= Breakpoint::Lg;
            let places_w = prices
                .iter()
                .map(|p| width(&book.price_text(*p)).get())
                .max()
                .unwrap_or(6);
            let pw = places_w + 3;
            let yw: u16 = if xs {
                2
            } else if md {
                9
            } else {
                7
            };
            let tw: u16 = if lg { 10 } else { 0 };
            let side_w = inner.width.saturating_sub(2 * yw + 2 * tw + pw) / 2;
            let left_total = inner.x + yw;
            let bid_x = left_total + tw;
            let price_x = bid_x + side_w;
            let ask_x = price_x + pw;
            let right_total = ask_x + side_w;
            let right_yours = right_total + tw;
            placed.price = (price_x, ask_x);
            placed.yours = (inner.x + yw, right_yours);

            let theme = skin.theme();
            let plain = skin.look.plain;
            let band = if plain {
                Style::new()
            } else {
                skin.ground(skin.band())
            };
            // The headings.
            if inner.height > 0 {
                let y = inner.y;
                buf.set_style(Rect::new(inner.x, y, inner.width, 1), band);
                let heading = band.patch(skin.muted()).patch(bold());
                let (bid, px, ask) = if xs {
                    ("BID", "PX", "ASK")
                } else {
                    ("BID SIZE", "PRICE", "ASK SIZE")
                };
                if !xs {
                    put(buf, inner, inner.x + 1, y, "YOURS", yw - 1, heading);
                    put(buf, inner, right_yours, y, "YOURS", yw, heading);
                }
                if lg {
                    let w = width("TOTAL").get();
                    put(
                        buf,
                        inner,
                        bid_x.saturating_sub(w + 1),
                        y,
                        "TOTAL",
                        w,
                        heading,
                    );
                    put(buf, inner, right_total + 1, y, "TOTAL", w, heading);
                }
                let w = width(bid).get();
                put(
                    buf,
                    inner,
                    price_x.saturating_sub(w + 1),
                    y,
                    bid,
                    w,
                    heading,
                );
                put(buf, inner, price_x + 2, y, px, pw - 2, heading);
                put(buf, inner, ask_x + 1, y, ask, side_w, heading);
            }

            // The rows.
            let (best_bid, best_ask) = book.inside();
            let bar_of = |side: Side, price: Finite| match p.bars {
                Bars::Size => book.size_at(side, price),
                Bars::Total => book
                    .size_at(side, price)
                    .and_then(|_| book.total_at(side, price)),
            };
            let shown: Vec<Finite> = prices.iter().skip(top).take(rows).copied().collect();
            let most = shown
                .iter()
                .flat_map(|p| [bar_of(Side::Buy, *p), bar_of(Side::Sell, *p)])
                .flatten()
                .max()
                .unwrap_or_default();
            if shown.is_empty() && rows > 0 {
                put(
                    buf,
                    inner,
                    inner.x + 1,
                    inner.y + 1,
                    "waiting for the book",
                    inner.width.saturating_sub(2),
                    skin.muted(),
                );
            }
            for (i, price) in shown.iter().copied().enumerate() {
                let y = placed.y + u16::try_from(i).unwrap_or(0);
                for side in [Side::Buy, Side::Sell] {
                    let Some(size) = book.size_at(side, price) else {
                        continue;
                    };
                    let inside = match side {
                        Side::Buy => best_bid.is_some_and(|b| same(b.0, price)),
                        Side::Sell => best_ask.is_some_and(|a| same(a.0, price)),
                    };
                    let share = bar_of(side, price)
                        .and_then(|v| v.checked_div(most))
                        .map_or(0.0, Finite::get);
                    let cells = u16::try_from(num::cells(share, usize::from(side_w)))
                        .unwrap_or(side_w)
                        .max(1)
                        .min(side_w);
                    let tone = theme.tone(
                        if side == Side::Buy {
                            Tone::Buy
                        } else {
                            Tone::Sell
                        },
                        false,
                    );
                    let ink = tone.text.colour();
                    let ground = if inside {
                        theme.blended(ink)
                    } else {
                        tone.ground.map_or(skin.shade(), i3tui_theme::Bg::colour)
                    };
                    let bar = match side {
                        Side::Buy => Rect::new(price_x - cells, y, cells, 1),
                        Side::Sell => Rect::new(ask_x, y, cells, 1),
                    };
                    if plain {
                        for x in bar.x..bar.right() {
                            put(buf, inner, x, y, "▒", 1, Style::new());
                        }
                    } else {
                        buf.set_style(bar, Style::new().bg(ground));
                    }
                    let mut text_style = skin.ink(ink);
                    if inside {
                        text_style = text_style.patch(bold());
                    }
                    let said = size_fit(size, side_w.saturating_sub(1));
                    let w = width(&said).get();
                    let x = match side {
                        Side::Buy => price_x.saturating_sub(w + 1),
                        Side::Sell => ask_x + 1,
                    };
                    put(buf, inner, x, y, &said, w, text_style);
                    if lg && let Some(total) = book.total_at(side, price) {
                        let said = size_fit(total, tw - 1);
                        let w = width(&said).get();
                        let x = match side {
                            Side::Buy => bid_x.saturating_sub(w + 1),
                            Side::Sell => right_total + 1,
                        };
                        put(buf, inner, x, y, &said, w, skin.muted());
                    }
                }
                // The price, the inside market's on a lighter block.
                let inside = best_bid
                    .filter(|b| same(b.0, price))
                    .map(|_| Tone::Buy)
                    .or_else(|| best_ask.filter(|a| same(a.0, price)).map(|_| Tone::Sell));
                let sized = book.size_at(Side::Buy, price).is_some()
                    || book.size_at(Side::Sell, price).is_some();
                let on_cursor = cursor == Some(top + i);
                let style = if on_cursor && focused {
                    skin.cursor()
                } else if let Some(tone) = inside {
                    if plain {
                        crate::base::focus_style()
                    } else {
                        let ink = theme.tone(tone, false).text.colour();
                        Style::new()
                            .bg(theme.blended(ink))
                            .fg(theme.lifted(ink))
                            .patch(bold())
                    }
                } else if sized {
                    skin.text()
                } else {
                    skin.muted()
                };
                let text = format!(" {} ", book.price_text(price));
                buf.set_style(Rect::new(price_x + 1, y, pw - 1, 1), style);
                put(buf, inner, price_x + 1, y, &text, pw - 1, style);
                if book.last().is_some_and(|l| same(l, price)) {
                    put(
                        buf,
                        inner,
                        price_x,
                        y,
                        "●",
                        1,
                        skin.ink(skin.role(Role::Mode)).patch(bold()),
                    );
                }
                // Yours, on a block of the info tone.
                for (side, x) in [(Side::Buy, inner.x + 1), (Side::Sell, right_yours)] {
                    let qty = book.mine_at(side, price);
                    if qty <= Finite::ZERO {
                        continue;
                    }
                    let letter = if side == Side::Buy { "B" } else { "S" };
                    let said = if xs {
                        letter.to_owned()
                    } else {
                        format!("{letter} {}", size_said(qty))
                    };
                    let (text, ground) = skin.tone(Tone::Info, false);
                    let style = ground.map_or(text, |g| g.patch(text)).patch(bold());
                    let room = if side == Side::Buy {
                        yw - 1
                    } else {
                        inner.right().saturating_sub(x)
                    };
                    put(buf, inner, x, y, &said, room, style);
                }
                if on_cursor {
                    let style = if focused {
                        skin.ink(skin.glow())
                    } else {
                        skin.muted()
                    };
                    put(buf, inner, inner.x, y, "▌", 1, style);
                }
            }

            // The bar.
            if inner.height > 1 {
                let y = inner.bottom() - 1;
                let r = Rect::new(inner.x, y, inner.width, 1);
                buf.set_style(r, band);
                let mut said = format!(" {symbol}  qty {}", st.qty);
                if let Some(last) = book.last() {
                    let _ = write!(said, "  last {}", book.price_text(last));
                }
                if !xs && let Some(spread) = book.spread() {
                    let _ = write!(said, "  spread {}", book.price_text(spread));
                }
                let mut x = inner.x
                    + put(
                        buf,
                        r,
                        inner.x,
                        y,
                        &said,
                        inner.width,
                        band.patch(skin.text()),
                    );
                if !xs {
                    x += put(buf, r, x, y, "  ", 2, band);
                    let (word, style) = if st.following {
                        ("following", band.patch(skin.muted()))
                    } else {
                        (
                            "FREE",
                            band.patch(skin.ink(skin.role(Role::Warning))).patch(bold()),
                        )
                    };
                    let w = put(buf, r, x, y, word, r.right().saturating_sub(x), style);
                    if !st.following {
                        placed.free = Some(Rect::new(x, y, w, 1));
                    }
                    x += w;
                    if let Some(status) = &status {
                        let status = format!("  {status}");
                        x += put(
                            buf,
                            r,
                            x,
                            y,
                            &status,
                            r.right().saturating_sub(x),
                            band.patch(skin.muted()),
                        );
                    }
                }
                if md {
                    let keys = "jk b s x c +- ⏎ ";
                    let w = width(keys).get();
                    let kx = r.right().saturating_sub(w);
                    if kx > x + 1 {
                        put(buf, r, kx, y, keys, w, band.patch(skin.muted()));
                    }
                }
            }
            drop(st);

            let ctl = Ctl {
                state: Rc::clone(&state),
                placed: placed.clone(),
                emit,
                desktop,
                broadcast: p.broadcast,
                symbol,
                lot: p.lot,
                redraw: Rc::new(move || tick.update(|n| *n = n.wrapping_add(1))),
                default_at,
                out,
            };
            let keys = ctl.clone();
            let on_key = move |key: &KeyEvent| keys.key(key);
            let on_mouse = move |mouse: &MouseEvent| {
                let (Some(mx), Some(my)) =
                    (mouse.x.checked_sub(area.x), mouse.y.checked_sub(area.y))
                else {
                    return Handled::No;
                };
                // Only the left button clicks: a click can send an order.
                if mouse.kind == MouseKind::Down && mouse.button != i3tui_kernel::MouseButton::Left
                {
                    return Handled::No;
                }
                ctl.mouse(mouse.kind, mx, my)
            };
            let ladder = leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .on_mouse(on_mouse);
            with_badge(cx, ladder, &depth, Some(p.border))
        }
    }

    /// What the keys and the mouse act through.
    #[derive(Clone)]
    struct Ctl {
        state: Rc<RefCell<State>>,
        placed: Placed,
        emit: i3tui_kernel::Emitter,
        desktop: i3tui_fdc3::Desktop,
        broadcast: Broadcast,
        symbol: String,
        lot: u64,
        redraw: Rc<dyn Fn()>,
        default_at: Option<Finite>,
        /// Where orders and cancels go down to.
        out: Option<SourceRef>,
    }

    impl Ctl {
        fn cursor_row(&self) -> Option<usize> {
            let st = self.state.borrow();
            st.cursor
                .or(self.default_at)
                .map(|c| self.placed.row_of(c))
                .filter(|_| !self.placed.prices.is_empty())
        }

        fn cursor_price(&self) -> Option<Finite> {
            let on = self.state.borrow().cursor;
            // Its level gone, the cursor is on none until it moves: an
            // order or a cancel never goes to the price next to it.
            self.cursor_row()
                .and_then(|row| self.placed.prices.get(row).copied())
                .filter(|price| on.is_none_or(|on| same(*price, on)))
        }

        fn context(&self, price: Finite) -> Value {
            json!({
                "type": "i3tui.price",
                "instrument": {"type": "fdc3.instrument", "id": {"ticker": self.symbol}},
                "price": price,
            })
        }

        fn send(&self, price: Finite) {
            if let Ok(c) = Context::try_from(self.context(price)) {
                self.desktop.broadcast(c);
            }
        }

        fn set_following(&self, following: bool) {
            let mut st = self.state.borrow_mut();
            if st.following != following {
                st.following = following;
                drop(st);
                self.emit.emit(FollowChanged { following });
            }
        }

        /// Moves the cursor to row `to`, and the rows with it when it
        /// leaves them, which stops following.
        fn go(&self, to: usize) {
            let pl = &self.placed;
            let Some(&price) = pl.prices.get(to) else {
                return;
            };
            let outside = to < pl.top || to >= pl.top + pl.rows.max(1);
            if outside {
                self.set_following(false);
                let top = if to < pl.top {
                    to
                } else {
                    (to + 1).saturating_sub(pl.rows.max(1))
                };
                self.state.borrow_mut().top = pl.prices.get(top).copied();
            }
            self.state.borrow_mut().cursor = Some(price);
            self.emit.emit_latest(LevelSelected { price });
            if self.broadcast == Broadcast::OnSelect {
                self.send(price);
            }
        }

        /// A key's move from row `at` to row `to`.
        fn step(&self, at: usize, to: usize) {
            crate::base::note_edge(at, to);
            if at != to {
                self.go(to);
            }
        }

        /// Scrolls the rows by `by`, which stops following.
        fn scroll(&self, by: isize) {
            let pl = &self.placed;
            let most = pl.prices.len().saturating_sub(pl.rows);
            let top = pl.top.saturating_add_signed(by).min(most);
            self.set_following(false);
            self.state.borrow_mut().top = pl.prices.get(top).copied();
        }

        fn order(&self, side: Side, price: Finite) {
            let qty = self.state.borrow().qty;
            if let Some(out) = &self.out {
                let order = json!({
                    "event": "order",
                    "symbol": self.symbol,
                    "side": side.name(),
                    "price": price,
                    "qty": qty,
                });
                let _ = out.send(&order);
            }
            self.emit.emit(OrderRequested {
                symbol: self.symbol.clone(),
                side,
                price,
                qty,
            });
        }

        fn centre(&self) {
            let mut st = self.state.borrow_mut();
            st.cursor = None;
            st.top = None;
            drop(st);
            self.set_following(true);
        }

        fn key(&self, key: &KeyEvent) -> Handled {
            let pl = &self.placed;
            let last = pl.prices.len().saturating_sub(1);
            let at = self.cursor_row();
            let half = isize::try_from(pl.rows / 2).unwrap_or(1).max(1);
            let g = std::mem::take(&mut self.state.borrow_mut().g);
            // A count typed before it: `5j` is five prices down.
            let times = usize::from(key.repeat.max(1));
            if key.mods == Mods::CTRL {
                match key.code {
                    KeyCode::Char('d') => {
                        self.scroll(half);
                        if let Some(at) = at {
                            self.go((at + half.unsigned_abs()).min(last));
                        }
                    }
                    KeyCode::Char('u') => {
                        self.scroll(-half);
                        if let Some(at) = at {
                            self.go(at.saturating_sub(half.unsigned_abs()));
                        }
                    }
                    _ => return Handled::No,
                }
                (self.redraw)();
                return Handled::Yes;
            }
            if !key.mods.is_empty() && key.mods != Mods::SHIFT {
                return Handled::No;
            }
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    let at = at.unwrap_or(last);
                    self.step(at, at.saturating_add(times).min(last));
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    let at = at.unwrap_or(0);
                    self.step(at, at.saturating_sub(times));
                }
                KeyCode::Char('g') if g => self.go(0),
                KeyCode::Char('g') => self.state.borrow_mut().g = true,
                KeyCode::Char('G') => self.go(last),
                KeyCode::Char('c') => self.centre(),
                KeyCode::Char(c @ ('b' | 's')) => {
                    let Some(price) = self.cursor_price() else {
                        return Handled::Yes;
                    };
                    self.order(if c == 'b' { Side::Buy } else { Side::Sell }, price);
                }
                KeyCode::Char('x') => {
                    let Some(price) = self.cursor_price() else {
                        return Handled::Yes;
                    };
                    for (_, id) in pl.mine.iter().filter(|(p, _)| same(*p, price)) {
                        if let Some(out) = &self.out {
                            let cancel = json!({"event": "cancel", "id": id, "price": price});
                            let _ = out.send(&cancel);
                        }
                        self.emit.emit(OrderCancelRequested {
                            id: id.clone(),
                            price,
                        });
                    }
                }
                KeyCode::Char(c @ ('+' | '-' | '=')) => {
                    let by = self.lot.saturating_mul(u64::from(key.repeat.max(1)));
                    let mut st = self.state.borrow_mut();
                    st.qty = if c == '-' {
                        st.qty.saturating_sub(by).max(self.lot)
                    } else {
                        st.qty.saturating_add(by)
                    };
                }
                KeyCode::Enter => {
                    let Some(price) = self.cursor_price() else {
                        return Handled::Yes;
                    };
                    self.emit.emit(PricePicked {
                        price,
                        context: self.context(price),
                    });
                    if self.broadcast != Broadcast::Never {
                        self.send(price);
                    }
                }
                _ => return Handled::No,
            }
            (self.redraw)();
            Handled::Yes
        }

        fn mouse(&self, kind: MouseKind, x: u16, y: u16) -> Handled {
            let pl = &self.placed;
            match kind {
                MouseKind::ScrollUp | MouseKind::ScrollDown => {
                    self.scroll(if kind == MouseKind::ScrollUp { -3 } else { 3 });
                }
                MouseKind::Down => {
                    if pl.free.is_some_and(|r| r.contains(Position::new(x, y))) {
                        self.centre();
                        (self.redraw)();
                        return Handled::Yes;
                    }
                    let Some(row) = y
                        .checked_sub(pl.y)
                        .map(usize::from)
                        .filter(|r| *r < pl.rows && (pl.x.0..pl.x.1).contains(&x))
                    else {
                        return Handled::No;
                    };
                    let to = pl.top + row;
                    let Some(&price) = pl.prices.get(to) else {
                        return Handled::No;
                    };
                    self.go(to);
                    // A click on one of yours only selects it.
                    let mine = pl.mine.iter().any(|(p, _)| same(*p, price));
                    let selects = mine && (x < pl.yours.0 || x >= pl.yours.1);
                    if !selects && x < pl.price.0 {
                        self.order(Side::Buy, price);
                    } else if !selects && x >= pl.price.1 {
                        self.order(Side::Sell, price);
                    }
                }
                _ => return Handled::No,
            }
            (self.redraw)();
            Handled::Yes
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Depth;

    #[test]
    fn a_book_for_one_symbol_keeps_the_others_levels() {
        let mut depth = Depth::default();
        let book = |symbol: &str, price: f64| json!({"symbol": symbol, "book": {"bids": [[price, 5]], "asks": []}});
        let _ = depth.change(book("AAPL", 1.0));
        let out = depth.change(book("MSFT", 2.0));
        assert!(out.get("remove").is_none(), "{out}");
        let out = depth.change(book("MSFT", 3.0));
        assert_eq!(out["remove"], json!(["MSFT bid 2"]));
        let order = |symbol: &str| json!({"symbol": symbol, "orders": [{"id": "o1", "side": "buy", "price": 1.0, "qty": 1}]});
        let _ = depth.change(order("AAPL"));
        let out = depth.change(order("MSFT"));
        assert!(out.get("remove").is_none(), "{out}");
    }
}
