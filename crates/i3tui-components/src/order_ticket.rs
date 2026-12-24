//! Order ticket: a small order form with the live quote in it. It only
//! says what was filled in, as an event; it never sends an order
//! anywhere. See docs/components/order-ticket.md.
//!
//! The quote is rows in `StreamTable`'s change format, keyed by symbol, fed the
//! way a `StreamTable` is. The text fields are the shared editor's.

use std::io::Read;

use i3tui_fdc3::Channel;
use i3tui_kernel::{Coalesce, Element, KeyAction, element};
use i3tui_rows::num::Finite;
use serde_json::{Value, json};

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::plot::Broadcast;
use crate::rows::{Feed, on_channel};

/// Buy or sell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Side {
    /// Buy.
    #[default]
    Buy,
    /// Sell.
    Sell,
}

/// How the price is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OrderType {
    /// At the market, no price.
    Market,
    /// At this price or better.
    #[default]
    Limit,
    /// At the market once it trades at this price.
    Stop,
}

/// How long an order stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tif {
    /// Until the close.
    #[default]
    Day,
    /// Until it's cancelled.
    Gtc,
    /// Filled at once, the rest cancelled.
    Ioc,
    /// Filled whole at once, or not at all.
    Fok,
}

impl Tif {
    fn word(self) -> &'static str {
        match self {
            Self::Day => "Day",
            Self::Gtc => "GTC",
            Self::Ioc => "IOC",
            Self::Fok => "FOK",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Gtc => "gtc",
            Self::Ioc => "ioc",
            Self::Fok => "fok",
        }
    }
}

/// What to do with the values after a send.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum After {
    /// Keep them, so a second press sends another.
    #[default]
    Keep,
    /// Empty the quantity and the price.
    Clear,
}

/// An order as the ticket holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    /// The instrument's ticker.
    pub symbol: String,
    /// Buy or sell.
    pub side: Side,
    /// How many.
    pub quantity: u64,
    /// How the price is set.
    pub order_type: OrderType,
    /// The limit or stop price; none for a market order.
    pub price: Option<Finite>,
    /// How long it stands.
    pub tif: Tif,
}

impl Order {
    /// The order as an `fdc3.order` context.
    #[must_use]
    pub fn context(&self) -> Value {
        let mut details = json!({
            "side": match self.side { Side::Buy => "buy", Side::Sell => "sell" },
            "quantity": self.quantity,
            "orderType": match self.order_type {
                OrderType::Market => "market",
                OrderType::Limit => "limit",
                OrderType::Stop => "stop",
            },
            "timeInForce": self.tif.name(),
            "product": {"type": "fdc3.instrument", "id": {"ticker": self.symbol}},
        });
        match (self.order_type, self.price) {
            (OrderType::Limit, Some(p)) => details["limitPrice"] = json!(p),
            (OrderType::Stop, Some(p)) => details["stopPrice"] = json!(p),
            _ => {}
        }
        json!({"type": "fdc3.order", "details": details})
    }
}

/// A field changed. One a frame, the latest.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderChanged {
    /// The order as it stands, whether or not it's right yet.
    pub order: Order,
}

impl Coalesce for OrderChanged {}

/// The order was submitted: `Ctrl+s`, `Enter` on the last field, or the
/// button. The ticket sends nothing itself.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderSubmitted {
    /// The order.
    pub order: Order,
    /// It as an `fdc3.order` context.
    pub context: Value,
}

/// A submit was refused, with why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderDenied {
    /// The first thing wrong with it.
    pub reason: String,
}

/// A small order form with the live bid, ask and last.
pub struct OrderTicket {
    props: Props,
    channel: Option<Channel>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    symbol: String,
    quote: Feed,
    lot: u64,
    tick: Finite,
    band: Finite,
    after: After,
    broadcast: Broadcast,
    border: Border,
    /// Its id, for its config section.
    id: Option<String>,
    /// The source orders go down to, its own by default.
    orders: Option<String>,
}

impl OrderTicket {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("send", &["Ctrl-s"], "send the order").once(),
        KeyAction::new("enter", &["Enter"], "edit, change or send the field").once(),
        KeyAction::new("close", &["Esc"], "stop editing, or clear the ticket"),
        KeyAction::new("buy", &["b"], "buy").acts(),
        KeyAction::new("sell", &["s"], "sell"),
        KeyAction::new("market", &["m"], "a market order").acts(),
        KeyAction::new("limit", &["l"], "a limit order").acts(),
        KeyAction::new("stop", &["t"], "a stop order"),
        KeyAction::new("more", &["+"], "more"),
        KeyAction::new("less", &["-"], "less"),
        KeyAction::new("next", &["j", "Down"], "the field below"),
        KeyAction::new("prev", &["k", "Up"], "the field above"),
        KeyAction::new("left", &["h", "Left"], "the choice to the left"),
        KeyAction::new("right", &["Right"], "the choice to the right"),
        KeyAction::new("flip", &["Space"], "the other side, on the side field"),
    ];

    /// A ticket for `symbol`.
    #[must_use]
    pub fn new(symbol: &str) -> Self {
        Self {
            props: Props {
                symbol: symbol.to_owned(),
                quote: Feed::rows([]),
                lot: 1,
                tick: Finite::lossy(0.01),
                band: Finite::from(10),
                after: After::Keep,
                broadcast: Broadcast::OnPick,
                border: Border::Auto,
                id: None,
                orders: None,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// The live bid, ask and last: rows in `StreamTable`'s change format keyed by
    /// symbol, with a `bid`, an `ask` and a `last`.
    #[must_use]
    pub fn quote(mut self, feed: Feed) -> Self {
        self.props.quote = feed;
        self
    }

    /// The quote from the runtime's source `name`, rows as
    /// [`OrderTicket::quote`] takes them: `market`, or `market/quotes`
    /// for its lines on one topic. Orders go back down to it, unless
    /// [`OrderTicket::orders`] says where, and a badge in the corner says
    /// how it's doing.
    #[must_use]
    pub fn source(self, name: impl Into<String>) -> Self {
        self.quote(Feed::source(name))
    }

    /// Where submitted orders go: the source `name`, in place of the one
    /// it's fed by. Each goes as a JSON line, `{"event": "order",
    /// "order": …}` with the `fdc3.order` context.
    #[must_use]
    pub fn orders(mut self, name: impl Into<String>) -> Self {
        self.props.orders = Some(name.into());
        self
    }

    /// The quote as JSON lines, `{"quote": {"symbol": .., "bid": ..}}`.
    #[must_use]
    pub fn quote_lines(self, reader: impl Read + Send + 'static) -> Self {
        self.quote(Feed::json_lines_with(reader, quote_change))
    }

    /// The quantity's step. 1 by default.
    #[must_use]
    pub fn lot(mut self, lot: u64) -> Self {
        self.props.lot = lot.max(1);
        self
    }

    /// The price's step. 0.01 by default. One that isn't a number above
    /// nought keeps the one it had.
    #[must_use]
    pub fn tick(mut self, tick: f64) -> Self {
        if let Some(tick) = Finite::new(tick).filter(|t| *t > Finite::ZERO) {
            self.props.tick = tick;
        }
        self
    }

    /// How far, in percent, a limit or stop price may be from the last.
    /// 10 by default. A NaN keeps the one it had.
    #[must_use]
    pub fn band(mut self, percent: f64) -> Self {
        self.props.band = Finite::or(percent, self.props.band).abs();
        self
    }

    /// Keep the values after a send, or clear them. Keep by default.
    #[must_use]
    pub fn after(mut self, after: After) -> Self {
        self.props.after = after;
        self
    }

    /// The FDC3 channel it follows.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    /// When a symbol you commit goes out. On commit by default.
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

impl From<OrderTicket> for Element {
    fn from(mut ticket: OrderTicket) -> Self {
        // Its id is the contract's, given with the other shared options.
        ticket.props.id.clone_from(&ticket.common.id);
        ticket.common.apply(on_channel(
            element(imp::OrderTicket, ticket.props),
            ticket.channel,
        ))
    }
}

/// A `{"quote": ..}` line as a `StreamTable` change: an upsert of the row keyed
/// by its symbol. Any other line goes through as it is.
fn quote_change(line: Value) -> Value {
    match line.get("quote") {
        Some(quote) => {
            let mut row = quote.clone();
            if let Some(symbol) = row.get("symbol").cloned() {
                row["key"] = symbol;
            }
            json!({"upsert": [row]})
        }
        None => line,
    }
}

mod imp {
    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_fdc3::Context;
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, PartId,
        Stream, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_rows::num::{self, Finite};
    use i3tui_text::Editor;
    use i3tui_theme::{Role, Tone};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;
    use serde_json::json;

    use super::{
        After, Order, OrderChanged, OrderDenied, OrderSubmitted, OrderType, Props, Side, Tif,
    };
    use crate::base::{Skin, TabTo, bold, put};
    use crate::field::press;
    use crate::plot::{Boxed, Broadcast, Painted, use_channel};
    use crate::rows::{Taps, use_feed};
    use crate::sourced::{events_to, use_source, with_badge};
    use i3tui_text::cells::width;

    pub(super) struct OrderTicket;

    /// The places Tab goes through, in order.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Stop {
        Symbol,
        Side,
        Qty,
        Type,
        Price,
        Time,
        Reset,
        Send,
    }

    const STOPS: [Stop; 8] = [
        Stop::Symbol,
        Stop::Side,
        Stop::Qty,
        Stop::Type,
        Stop::Price,
        Stop::Time,
        Stop::Reset,
        Stop::Send,
    ];

    /// The ticket's values, and where the cursor is.
    #[derive(Clone)]
    struct Ticket {
        symbol: Editor,
        side: Side,
        qty: Editor,
        kind: OrderType,
        price: Editor,
        tif: Tif,
        at: usize,
        /// Typing in a text field: keys are characters, not hotkeys.
        editing: bool,
        /// The last price seen, and whether it last went up, once it has
        /// moved.
        last: Option<(Finite, Option<bool>)>,
        symbol_seen: String,
        /// The symbol the price and `last` are for. Another symbol's
        /// price is never kept.
        priced_for: String,
    }

    impl Ticket {
        fn new(symbol: &str) -> Self {
            Self {
                symbol: Editor::line(symbol),
                side: Side::Buy,
                qty: Editor::line("100"),
                kind: OrderType::Limit,
                price: Editor::line(""),
                tif: Tif::Day,
                at: 0,
                editing: false,
                last: None,
                symbol_seen: symbol.to_owned(),
                priced_for: symbol.trim().to_uppercase(),
            }
        }

        fn stop(&self) -> Stop {
            STOPS[self.at.min(STOPS.len() - 1)]
        }

        fn editor(&mut self) -> Option<&mut Editor> {
            match self.stop() {
                Stop::Symbol => Some(&mut self.symbol),
                Stop::Qty => Some(&mut self.qty),
                Stop::Price if self.kind != OrderType::Market => Some(&mut self.price),
                _ => None,
            }
        }

        fn order(&self) -> Order {
            Order {
                symbol: self.symbol.text().trim().to_uppercase(),
                side: self.side,
                quantity: self.qty.text().trim().parse().unwrap_or(0),
                order_type: self.kind,
                price: self.price(),
                tif: self.tif,
            }
        }

        /// The first thing wrong with the order, and the field it's in.
        fn wrong(&self, lot: u64, tick: Finite, band: Finite) -> Option<(Stop, String)> {
            let symbol = self.symbol.text();
            if symbol.trim().is_empty() {
                return Some((Stop::Symbol, "a symbol is needed".into()));
            }
            let qty = self.qty.text();
            let Ok(n) = qty.trim().parse::<u64>() else {
                return Some((Stop::Qty, "the quantity is a whole number".into()));
            };
            if n == 0 {
                return Some((Stop::Qty, "the quantity is more than 0".into()));
            }
            if n % lot != 0 {
                return Some((Stop::Qty, format!("the quantity is in lots of {lot}")));
            }
            if self.kind == OrderType::Market {
                return None;
            }
            let Some(price) = self.price() else {
                return Some((Stop::Price, "a price is needed".into()));
            };
            if price <= Finite::ZERO {
                return Some((Stop::Price, "the price is more than 0".into()));
            }
            let steps = price.get() / tick.get();
            if (steps - steps.round()).abs() > 1e-6 {
                return Some((Stop::Price, format!("price must be in steps of {tick}")));
            }
            // Every price is held to the band, and a stop to its side of
            // the last too, as a stop on the far side fills the moment
            // it's sent.
            let (last, _) = self.last.filter(|(l, _)| *l > Finite::ZERO)?;
            let off = (price - last).abs().checked_div(last)? * Finite::from(100);
            if off > band {
                return Some((
                    Stop::Price,
                    format!("price is more than {band}% from the last"),
                ));
            }
            match (self.kind, self.side) {
                (OrderType::Stop, Side::Buy) if price <= last => {
                    Some((Stop::Price, "a buy stop is above the last".into()))
                }
                (OrderType::Stop, Side::Sell) if price >= last => {
                    Some((Stop::Price, "a sell stop is below the last".into()))
                }
                _ => None,
            }
        }

        /// The price typed, when it's a number. `nan` and `inf` parse as
        /// floats but aren't prices.
        fn price(&self) -> Option<Finite> {
            (self.kind != OrderType::Market)
                .then(|| self.price.text().parse::<Finite>().ok())
                .flatten()
        }
    }

    impl Component for OrderTicket {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::OrderTicket::KEYS;

        #[allow(
            clippy::too_many_lines,
            clippy::many_single_char_names,
            clippy::similar_names
        )]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let fed_by = use_source(cx, &p.quote, p.id.as_deref());
            let out = events_to(cx, &fed_by, p.orders.as_deref());
            let fed = use_feed(
                cx,
                &fed_by,
                Some(
                    &json!({"columns": [{"key": "bid", "type": "number"}, {"key": "ask", "type": "number"}, {"key": "last", "type": "number"}]}),
                ),
                Stream::default(),
                &Taps::default(),
            );
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let (desktop, heard) = use_channel(cx);
            let emit = cx.emitter();
            let ticket = cx
                .use_ref(|| Rc::new(RefCell::new(Ticket::new(&p.symbol))))
                .borrow()
                .clone();
            let tick = cx.use_state(|| 0u64);
            let mut t = ticket.borrow_mut();
            if t.symbol_seen != p.symbol {
                t.symbol_seen.clone_from(&p.symbol);
                t.symbol.set_text(&p.symbol);
            }
            // What the channel says: an instrument sets the symbol, a price
            // from a ladder the price.
            let mut priced_now = false;
            if let Some(heard) = heard.as_ref() {
                let json = heard.as_json();
                if heard.is("fdc3.instrument")
                    && let Some(ticker) = json["id"]["ticker"].as_str()
                {
                    t.symbol.set_text(ticker);
                }
                if heard.is("i3tui.price")
                    && let Some(price) = i3tui_rows::number_of(&json["price"])
                        .or_else(|| i3tui_rows::number_of(&json["value"]))
                {
                    t.price.set_text(&price.to_string());
                    priced_now = true;
                    if t.kind == OrderType::Market {
                        t.kind = OrderType::Limit;
                    }
                }
            }
            let symbol = t.symbol.text().trim().to_uppercase();
            let boxed = Boxed::new(cx, &skin, p.border, Some(&format!("{symbol} order")))
                .badge(fed_by.source_name().is_some());
            if t.priced_for != symbol {
                t.priced_for.clone_from(&symbol);
                t.last = None;
                if !priced_now {
                    t.price.set_text("");
                }
            }
            let quote = {
                let fed = fed.borrow();
                fed.model.get(&symbol).map(|row| {
                    let n = |k: &str| row.cells.get(k).and_then(i3tui_rows::number_of);
                    (n("bid"), n("ask"), n("last"))
                })
            };
            let _ = fed.borrow_mut().model.take_touched();
            if let Some((_, _, Some(last))) = quote {
                // An empty price starts at the last one seen.
                if t.last.is_none() && t.price.text().trim().is_empty() {
                    t.price.set_text(&on_tick(last, p.tick));
                }
                let up = t
                    .last
                    .and_then(|(was, up)| if last == was { up } else { Some(last > was) });
                t.last = Some((last, up));
            }
            let wrong = t.wrong(p.lot, p.tick, p.band);
            let order = t.order();

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let inner = boxed.draw(buf, buf.area, focused);
            let mut hits: Vec<(Rect, Hit)> = Vec::new();
            let band = if skin.look.plain {
                Style::new()
            } else {
                skin.ground(skin.band())
            };
            let field_ground = if skin.look.plain {
                Style::new()
            } else {
                skin.ground(skin.shade())
            };
            let error_ground = if skin.look.plain {
                Style::new()
            } else {
                skin.ground(skin.theme().blended(skin.role(Role::Danger)))
            };
            let small = skin.bp < Breakpoint::Sm;
            let mut y = inner.y;
            let x = inner.x + 1;
            let room = inner.width.saturating_sub(2);
            if !small && inner.height > 0 {
                let r = Rect::new(inner.x, y, inner.width, 1);
                buf.set_style(r, band);
                let mut said = String::new();
                if let Some((bid, ask, last)) = quote {
                    let f = |v: Option<Finite>| {
                        v.map_or_else(|| num::GAP.to_owned(), |v| num::fixed(v.get(), 2))
                    };
                    said = format!("bid {}  ask {}  last {}", f(bid), f(ask), f(last));
                } else {
                    said.push_str("no quote yet");
                }
                let w = put(buf, r, x, y, &said, room, band.patch(skin.text()));
                if let Some((_, Some(up))) = t.last {
                    let tone = skin
                        .theme()
                        .tone(if up { Tone::Up } else { Tone::Down }, false)
                        .text
                        .colour();
                    put(
                        buf,
                        r,
                        x + w,
                        y,
                        if up { "▲" } else { "▼" },
                        1,
                        band.patch(skin.ink(tone)),
                    );
                }
                y += 2;
            }
            let label_w = 10u16;
            let value_x = x + label_w;
            let value_w = room.saturating_sub(label_w);
            let lit = |s: Stop| focused && t.stop() == s;
            let label = |s: Stop, text: &str, buf: &mut ratatui_core::buffer::Buffer, y: u16| {
                let style = if lit(s) {
                    skin.ink(skin.glow()).patch(bold())
                } else {
                    skin.muted()
                };
                put(buf, inner, x, y, text, label_w, style);
            };
            let mut rows: Vec<(Stop, u16)> = Vec::new();
            for stop in [
                Stop::Symbol,
                Stop::Side,
                Stop::Qty,
                Stop::Type,
                Stop::Price,
                Stop::Time,
            ] {
                if y >= inner.bottom().saturating_sub(3) {
                    break;
                }
                rows.push((stop, y));
                let in_error = wrong.as_ref().is_some_and(|(s, _)| *s == stop);
                let ground = if in_error { error_ground } else { field_ground };
                let r = Rect::new(value_x, y, value_w, 1);
                match stop {
                    Stop::Symbol | Stop::Qty | Stop::Price => {
                        let name = match stop {
                            Stop::Symbol => "Symbol",
                            Stop::Qty => "Qty",
                            _ => "Price",
                        };
                        label(stop, name, buf, y);
                        buf.set_style(r, ground);
                        let ed = match stop {
                            Stop::Symbol => &t.symbol,
                            Stop::Qty => &t.qty,
                            _ => &t.price,
                        };
                        let market = stop == Stop::Price && t.kind == OrderType::Market;
                        let text = if market {
                            "market".to_owned()
                        } else {
                            ed.text()
                        };
                        let style = if market {
                            ground.patch(skin.muted())
                        } else {
                            ground.patch(skin.text())
                        };
                        put(
                            buf,
                            r,
                            value_x + 1,
                            y,
                            &text,
                            value_w.saturating_sub(1),
                            style,
                        );
                        if lit(stop) && t.editing && !market {
                            let (_, at) = ed.cursor();
                            let before =
                                i3tui_text::cells::CellStr::new(&ed.text()).col_of(at).get();
                            put(
                                buf,
                                r,
                                value_x + 1 + before,
                                y,
                                "▏",
                                1,
                                ground.patch(skin.ink(skin.glow())),
                            );
                        }
                        if stop == Stop::Qty && value_w > 12 {
                            let bx = r.right().saturating_sub(7);
                            put(buf, r, bx, y, " -   + ", 7, ground.patch(skin.text()));
                            // The field is what the buttons leave of it,
                            // the cell between them too.
                            let left = Rect::new(r.x, y, bx - r.x, 1);
                            hits.push((left, Hit::Field(stop)));
                            hits.push((Rect::new(bx, y, 3, 1), Hit::Less));
                            hits.push((Rect::new(bx + 3, y, 1, 1), Hit::Field(stop)));
                            hits.push((Rect::new(bx + 4, y, 3, 1), Hit::More));
                        } else {
                            hits.push((r, Hit::Field(stop)));
                        }
                    }
                    Stop::Side => {
                        label(stop, "Side", buf, y);
                        let half = value_w / 2;
                        for (i, (side, word)) in [(Side::Buy, "Buy"), (Side::Sell, "Sell")]
                            .into_iter()
                            .enumerate()
                        {
                            let hx = value_x + u16::try_from(i).unwrap_or(0) * half;
                            let hr = Rect::new(hx, y, half.saturating_sub(1), 1);
                            let on = t.side == side;
                            let style = if !on {
                                ground.patch(skin.muted())
                            } else if skin.look.plain {
                                crate::base::focus_style()
                            } else {
                                let tone = if side == Side::Buy {
                                    Tone::Buy
                                } else {
                                    Tone::Sell
                                };
                                skin.block(skin.theme().tone(tone, false).text.colour())
                                    .patch(bold())
                            };
                            buf.set_style(hr, style);
                            put(
                                buf,
                                hr,
                                hx + 1,
                                y,
                                &format!("{}{word}", if on { "●" } else { "○" }),
                                hr.width,
                                style,
                            );
                            hits.push((hr, Hit::Side(side)));
                        }
                    }
                    Stop::Type => {
                        label(stop, "Type", buf, y);
                        let mut tx = value_x;
                        for (kind, word) in [
                            (OrderType::Market, "Market"),
                            (OrderType::Limit, "Limit"),
                            (OrderType::Stop, "Stop"),
                        ] {
                            let on = t.kind == kind;
                            let text = format!("{}{word}", if on { "●" } else { "○" });
                            let w = width(&text).get() + 2;
                            let style = if on {
                                if skin.look.plain {
                                    crate::base::focus_style()
                                } else {
                                    skin.block(skin.glow()).patch(bold())
                                }
                            } else {
                                skin.muted()
                            };
                            put(buf, inner, tx, y, &format!(" {text} "), w, style);
                            hits.push((Rect::new(tx, y, w, 1), Hit::Kind(kind)));
                            tx += w + 1;
                        }
                    }
                    Stop::Time => {
                        label(stop, "Time", buf, y);
                        buf.set_style(r, ground);
                        put(
                            buf,
                            r,
                            value_x + 1,
                            y,
                            t.tif.word(),
                            value_w,
                            ground.patch(skin.text()),
                        );
                        put(
                            buf,
                            r,
                            r.right().saturating_sub(3),
                            y,
                            "▾",
                            1,
                            ground.patch(skin.muted()),
                        );
                        hits.push((r, Hit::Field(stop)));
                    }
                    Stop::Reset | Stop::Send => {}
                }
                y += 1;
            }
            // The message line, the buttons, and the keys.
            let bottom = inner.bottom();
            if inner.height > 4 {
                let my = bottom.saturating_sub(3);
                if let Some((_, why)) = &wrong {
                    // Too long for the line, it wraps up into the free rows
                    // over it rather than being cut mid-word.
                    let style = skin.ink(skin.role(Role::Danger)).patch(bold());
                    let lines: Vec<_> = i3tui_text::cells::CellStr::new(why)
                        .wrap(room.saturating_sub(7))
                        .collect();
                    let free = usize::from(my.saturating_sub(y));
                    let shown = lines.len().clamp(1, free + 1);
                    let top = my - u16::try_from(shown - 1).unwrap_or(0);
                    put(buf, inner, x, top, "ERROR", room, style);
                    for (row, line) in (top..).zip(lines.iter().take(shown)) {
                        put(buf, inner, x + 7, row, line, room.saturating_sub(7), style);
                    }
                } else {
                    let price = order.price.or(t.last.map(|l| l.0)).unwrap_or_default();
                    let value = Finite::of_count(order.quantity) * price;
                    let said = format!("est {}", num::grouped(value.get()));
                    put(buf, inner, x, my, &said, room, skin.text());
                }
                let by = bottom.saturating_sub(2);
                let verb = if order.side == Side::Buy {
                    "Buy"
                } else {
                    "Sell"
                };
                let send_text = format!(" {verb} {} {} ", order.quantity, order.symbol);
                let reset_text = " Reset ";
                let sw = width(&send_text).get();
                let rw = width(reset_text).get();
                let sx = inner.right().saturating_sub(sw + 1);
                let rx = sx.saturating_sub(rw + 2);
                let send_style = if wrong.is_some() || skin.look.plain {
                    if lit(Stop::Send) {
                        crate::base::focus_style()
                    } else {
                        skin.ground(skin.shade()).patch(skin.muted())
                    }
                } else {
                    let tone = if order.side == Side::Buy {
                        Role::Ok
                    } else {
                        Role::Danger
                    };
                    let s = skin.block(skin.role(tone)).patch(bold());
                    if lit(Stop::Send) {
                        s.patch(crate::base::focus_style())
                    } else {
                        s
                    }
                };
                let reset_style = if lit(Stop::Reset) {
                    crate::base::focus_style()
                } else {
                    skin.ground(skin.shade()).patch(skin.text())
                };
                put(buf, inner, rx, by, reset_text, rw, reset_style);
                put(buf, inner, sx, by, &send_text, sw, send_style);
                // Where there's no room for both, Send is drawn over Reset.
                let reset_w = rw.min(sx.saturating_sub(rx));
                hits.push((Rect::new(rx, by, reset_w, 1), Hit::Reset));
                hits.push((Rect::new(sx, by, sw, 1), Hit::Send));
                if !small {
                    let ky = bottom.saturating_sub(1);
                    put(
                        buf,
                        inner,
                        x,
                        ky,
                        "b s  m l t  Tab  Ctrl+s sends",
                        room,
                        skin.muted(),
                    );
                }
            }
            drop(t);
            painted.parts = hits.iter().map(|(r, hit)| (hit.part(), *r)).collect();
            let order_now = order.clone();
            cx.use_effect(order_now.clone(), move |order| {
                emit.emit_latest(OrderChanged {
                    order: order.clone(),
                });
            });

            let lot = p.lot;
            let (tick_p, band_p, after) = (p.tick, p.band, p.after);
            let broadcast = p.broadcast;
            let redraw = move || tick.update(|n| *n = n.wrapping_add(1));
            let submit = {
                let ticket = Rc::clone(&ticket);
                move || {
                    let mut t = ticket.borrow_mut();
                    if let Some((stop, why)) = t.wrong(lot, tick_p, band_p) {
                        t.at = STOPS.iter().position(|s| *s == stop).unwrap_or(0);
                        emit.emit(OrderDenied { reason: why });
                        return;
                    }
                    let order = t.order();
                    if let Some(out) = &out {
                        let _ = out.send(&json!({"event": "order", "order": order.context()}));
                    }
                    emit.emit(OrderSubmitted {
                        context: order.context(),
                        order,
                    });
                    if after == After::Clear {
                        t.qty.set_text("");
                        t.price.set_text("");
                    }
                }
            };
            let commit_symbol = {
                let ticket = Rc::clone(&ticket);
                let desktop = desktop.clone();
                move || {
                    let symbol = ticket.borrow().symbol.text().trim().to_uppercase();
                    if broadcast != Broadcast::Never
                        && !symbol.is_empty()
                        && let Ok(c) = Context::try_from(
                            json!({"type": "fdc3.instrument", "id": {"ticker": symbol}}),
                        )
                    {
                        desktop.broadcast(c);
                    }
                }
            };
            let step_qty = move |t: &mut Ticket, by: i64| {
                // Saturating, as a typed quantity can be as large as u64.
                let n: u64 = t.qty.text().trim().parse().unwrap_or(0);
                let next = if by > 0 {
                    n.saturating_add(lot)
                } else {
                    n.saturating_sub(lot)
                };
                t.qty.set_text(&next.to_string());
            };
            let typing = ticket.borrow().editing;
            let (ticket_k, submit_k, commit_k) =
                (Rc::clone(&ticket), submit.clone(), commit_symbol.clone());
            let on_key = move |key: &KeyEvent| {
                // A count typed before it: `3+` is three lots more.
                let times = key.repeat.max(1);
                let mut t = ticket_k.borrow_mut();
                if key.code == KeyCode::Char('s') && key.mods == Mods::CTRL {
                    drop(t);
                    submit_k();
                    redraw();
                    return Handled::Yes;
                }
                match key.code {
                    KeyCode::Tab | KeyCode::BackTab => {
                        let forward = key.code == KeyCode::Tab;
                        match TabTo::from(t.at, STOPS.len(), forward) {
                            TabTo::Stop(at) => {
                                t.at = at;
                                t.editing = t.editor().is_some();
                            }
                            TabTo::Out(at) => {
                                t.at = at;
                                t.editing = false;
                                drop(t);
                                redraw();
                                return Handled::No;
                            }
                        }
                    }
                    KeyCode::Esc if t.editing => t.editing = false,
                    KeyCode::Esc => {
                        let symbol = t.symbol.text();
                        *t = Ticket::new(&symbol);
                    }
                    KeyCode::Enter => match t.stop() {
                        Stop::Symbol if t.editing => {
                            t.editing = false;
                            drop(t);
                            commit_k();
                            redraw();
                            return Handled::Yes;
                        }
                        Stop::Time => {
                            t.tif = match t.tif {
                                Tif::Day => Tif::Gtc,
                                Tif::Gtc => Tif::Ioc,
                                Tif::Ioc => Tif::Fok,
                                Tif::Fok => Tif::Day,
                            };
                        }
                        Stop::Reset => {
                            let symbol = t.symbol.text();
                            *t = Ticket::new(&symbol);
                        }
                        Stop::Send | Stop::Price => {
                            drop(t);
                            submit_k();
                            redraw();
                            return Handled::Yes;
                        }
                        _ => t.editing = t.editor().is_some(),
                    },
                    _ if t.editing => {
                        let Some(press) = press(key) else {
                            return Handled::No;
                        };
                        let typed = press.typed().is_some();
                        let Some(ed) = t.editor() else {
                            return Handled::No;
                        };
                        if !(ed.press(press) || typed) {
                            return Handled::No;
                        }
                    }
                    _ if !key.mods.is_empty() && key.mods != Mods::SHIFT => return Handled::No,
                    KeyCode::Char('b') => t.side = Side::Buy,
                    KeyCode::Char('s') => t.side = Side::Sell,
                    KeyCode::Char('m') => t.kind = OrderType::Market,
                    KeyCode::Char('l') => t.kind = OrderType::Limit,
                    KeyCode::Char('t') => t.kind = OrderType::Stop,
                    KeyCode::Char(c @ ('+' | '-')) => {
                        for _ in 0..times {
                            step_qty(&mut t, if c == '+' { 1 } else { -1 });
                        }
                    }
                    KeyCode::Char('j') | KeyCode::Down => {
                        let to = (t.at + usize::from(times)).min(STOPS.len() - 1);
                        crate::base::note_edge(t.at, to);
                        t.at = to;
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        let to = t.at.saturating_sub(usize::from(times));
                        crate::base::note_edge(t.at, to);
                        t.at = to;
                    }
                    KeyCode::Char(' ') if t.stop() == Stop::Side => {
                        t.side = if t.side == Side::Buy {
                            Side::Sell
                        } else {
                            Side::Buy
                        };
                    }
                    // Buy is on the left. A move past the end leaves the
                    // ticket, and never turns the order round.
                    KeyCode::Char('h') | KeyCode::Left if t.stop() == Stop::Side => {
                        if t.side == Side::Buy {
                            return Handled::edge();
                        }
                        t.side = Side::Buy;
                    }
                    KeyCode::Right if t.stop() == Stop::Side => {
                        if t.side == Side::Sell {
                            return Handled::edge();
                        }
                        t.side = Side::Sell;
                    }
                    KeyCode::Char('h') | KeyCode::Left
                        if t.stop() == Stop::Type && t.kind == OrderType::Market =>
                    {
                        return Handled::edge();
                    }
                    KeyCode::Right if t.stop() == Stop::Type && t.kind == OrderType::Stop => {
                        return Handled::edge();
                    }
                    KeyCode::Char('h') | KeyCode::Left if t.stop() == Stop::Type => {
                        t.kind = match t.kind {
                            OrderType::Market | OrderType::Limit => OrderType::Market,
                            OrderType::Stop => OrderType::Limit,
                        };
                    }
                    KeyCode::Right if t.stop() == Stop::Type => {
                        t.kind = match t.kind {
                            OrderType::Market => OrderType::Limit,
                            OrderType::Limit | OrderType::Stop => OrderType::Stop,
                        };
                    }
                    KeyCode::Char(c)
                        if (c.is_ascii_digit() || c == '.') && t.editor().is_some() =>
                    {
                        // A digit on a number field starts typing it.
                        t.editing = true;
                        if let Some(ed) = t.editor() {
                            ed.set_text("");
                            ed.type_char(c);
                        }
                    }
                    _ => return Handled::No,
                }
                drop(t);
                redraw();
                Handled::Yes
            };
            let on_mouse = move |mouse: &MouseEvent| {
                let Some(hit) = mouse.hit.and_then(|hit| Hit::of(hit.part)) else {
                    return Handled::No;
                };
                // Only the left button clicks: a click can send the order.
                if mouse.kind == MouseKind::Down && mouse.button != i3tui_kernel::MouseButton::Left
                {
                    return Handled::No;
                }
                let mut t = ticket.borrow_mut();
                let turned = crate::base::turned(focused, mouse);
                match mouse.kind {
                    MouseKind::Down => match hit {
                        Hit::Side(s) => t.side = s,
                        Hit::Kind(k) => t.kind = k,
                        Hit::Less => step_qty(&mut t, -1),
                        Hit::More => step_qty(&mut t, 1),
                        Hit::Field(stop) => {
                            t.at = STOPS.iter().position(|s| *s == stop).unwrap_or(0);
                            t.editing = t.editor().is_some();
                        }
                        Hit::Reset => {
                            let symbol = t.symbol.text();
                            *t = Ticket::new(&symbol);
                        }
                        Hit::Send => {
                            drop(t);
                            submit();
                            redraw();
                            return Handled::Yes;
                        }
                    },
                    _ if turned.is_some() => {
                        let up = turned > Some(0);
                        match hit {
                            Hit::Field(Stop::Qty) | Hit::Less | Hit::More => {
                                step_qty(&mut t, if up { 1 } else { -1 });
                            }
                            Hit::Field(Stop::Price) => {
                                let p: Finite = t.price.text().parse().unwrap_or_default();
                                let next = p.steps(tick_p, if up { 1 } else { -1 });
                                t.price.set_text(&on_tick(next.max(Finite::ZERO), tick_p));
                            }
                            _ => return Handled::No,
                        }
                    }
                    _ => return Handled::No,
                }
                drop(t);
                redraw();
                Handled::Yes
            };
            let ticket = leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .typing(typing)
                .on_mouse(on_mouse);
            with_badge(cx, ticket, &fed_by, Some(p.border))
        }
    }

    /// `price` at the nearest tick, written to the tick's places.
    fn on_tick(price: Finite, tick: Finite) -> String {
        num::fixed(price.round_to(tick).get(), num::places_of(tick.get()))
    }

    /// What a click on the ticket lands on, each drawn as a part.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Hit {
        Field(Stop),
        Side(Side),
        Kind(OrderType),
        Less,
        More,
        Reset,
        Send,
    }

    const SIDES: [Side; 2] = [Side::Buy, Side::Sell];
    const KINDS: [OrderType; 3] = [OrderType::Market, OrderType::Limit, OrderType::Stop];

    impl Hit {
        /// The part it's drawn as.
        fn part(self) -> PartId {
            let at = |i: Option<usize>| u32::try_from(i.unwrap_or(0)).unwrap_or(0);
            match self {
                Self::Field(stop) => {
                    PartId::new("field", at(STOPS.iter().position(|s| *s == stop)))
                }
                Self::Side(side) => PartId::new("side", at(SIDES.iter().position(|s| *s == side))),
                Self::Kind(kind) => PartId::new("kind", at(KINDS.iter().position(|k| *k == kind))),
                Self::Less => PartId::named("less"),
                Self::More => PartId::named("more"),
                Self::Reset => PartId::named("reset"),
                Self::Send => PartId::named("send"),
            }
        }

        /// The one drawn as `part`.
        fn of(part: PartId) -> Option<Self> {
            let at = usize::try_from(part.index).ok()?;
            Some(match part.name {
                "field" => Self::Field(*STOPS.get(at)?),
                "side" => Self::Side(*SIDES.get(at)?),
                "kind" => Self::Kind(*KINDS.get(at)?),
                "less" => Self::Less,
                "more" => Self::More,
                "reset" => Self::Reset,
                "send" => Self::Send,
                _ => return None,
            })
        }
    }
}
