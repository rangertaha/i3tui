//! The desk's screen: a bar and a ticker tape on top, then six panes in
//! the grid. From `Lg` up the three columns sit side by side. At `Md`
//! the quotes and the chart stay and tabs swap the column beside them,
//! and below `Md` the tabs show one column at a time.
//!
//! The tree is the same at every width. A column that's off is hidden,
//! not dropped, so every pane keeps its feed and its cursor.
//!
//! Each pane has an id, so a feed left empty here is fed by the source
//! its section in `trading.toml` names. The docs' picture gives every
//! feed in code instead, and code wins.

use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use i3tui_components::ladder::{OrderCancelRequested, OrderRequested};
use i3tui_components::order_ticket::{OrderDenied, OrderSubmitted};
use i3tui_components::{
    Badge, Border, Candles, Card, Column, Feed, Ladder, List, Nav, Navbar, OrderTicket,
    StreamTable, TickerTape, Toast, ToastQueue, use_toasts,
};
use i3tui_fdc3::{Context, UseFdc3};
use i3tui_kernel::{
    Children, Cx, Element, Handled, KeyCode, KeyEvent, Layout, Limits, Mods, Size, Stack, Text,
    component,
};
use i3tui_layout::{Breakpoint, Col, Row, use_breakpoint};
use i3tui_runtime::UseRuntime;
use i3tui_theme::{Role, Theme, Tone, Variant};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use serde_json::{Value, json};

use super::market::{Alert, Board, CANDLE};

/// The board the market's thread keeps up.
pub(crate) type Shared = Arc<Mutex<Board>>;

/// Alerts waiting to go up as toasts.
pub(crate) type Alerts = Arc<Mutex<Vec<Alert>>>;

/// Everything the desk is fed. Each component reads a feed of its own,
/// since a reader's lines are read once. A feed left as no rows is fed by
/// the source the pane's config section names.
#[derive(Clone)]
pub(crate) struct Sources {
    pub(crate) watch: Feed,
    pub(crate) quotes: Feed,
    pub(crate) tape: Feed,
    pub(crate) ticket: Feed,
    pub(crate) depth: Feed,
    pub(crate) candles: Feed,
    pub(crate) news: Feed,
    /// The source orders go down to, `None` to only say what would go.
    pub(crate) orders: Option<String>,
    pub(crate) board: Shared,
    pub(crate) alerts: Alerts,
    /// The symbol every pane starts on.
    pub(crate) symbol: String,
}

impl PartialEq for Sources {
    fn eq(&self, other: &Self) -> bool {
        self.watch == other.watch
            && self.quotes == other.quotes
            && self.tape == other.tape
            && self.ticket == other.ticket
            && self.depth == other.depth
            && self.candles == other.candles
            && self.news == other.news
            && self.orders == other.orders
            && Arc::ptr_eq(&self.board, &other.board)
            && Arc::ptr_eq(&self.alerts, &other.alerts)
            && self.symbol == other.symbol
    }
}

/// The desk, as the app's root.
pub(crate) fn desk(sources: Sources) -> Element {
    component(desk_view, sources)
}

/// The six panes, numbered as `Alt+1` to `Alt+6` focus them.
const PANES: [&str; 6] = ["Watchlist", "Quotes", "Chart", "Ladder", "Ticket", "News"];

/// Which column each pane is in: 0 the watchlist and news, 1 the quotes
/// and chart, 2 the ladder and ticket.
const COLUMN_OF: [usize; 6] = [0, 1, 1, 2, 2, 0];

/// How much of the screen there is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Room {
    /// All three columns.
    Wide,
    /// The middle column, and one beside it.
    Middle,
    /// One column.
    Narrow,
}

impl Room {
    fn of(bp: Breakpoint) -> Self {
        if bp >= Breakpoint::Lg {
            Self::Wide
        } else if bp >= Breakpoint::Md {
            Self::Middle
        } else {
            Self::Narrow
        }
    }

    /// The tabs, and the columns each one shows.
    fn tabs(self) -> &'static [(&'static str, &'static [usize])] {
        match self {
            Self::Wide => &[],
            Self::Middle => &[("Trade", &[1, 2]), ("Watch", &[0, 1])],
            Self::Narrow => &[("Market", &[1]), ("Trade", &[2]), ("Watch", &[0])],
        }
    }

    /// Each column's span, as it shows.
    fn spans(self) -> [u16; 3] {
        match self {
            Self::Wide => [3, 6, 3],
            Self::Middle => [5, 7, 5],
            Self::Narrow => [12, 12, 12],
        }
    }

    /// The tab showing `column`, keeping `tab` when it already does.
    fn tab_for(self, column: usize, tab: usize) -> usize {
        let tabs = self.tabs();
        if tabs
            .get(tab)
            .is_some_and(|(_, shows)| shows.contains(&column))
        {
            return tab;
        }
        tabs.iter()
            .position(|(_, shows)| shows.contains(&column))
            .unwrap_or(0)
    }
}

fn desk_view(cx: &mut Cx, s: &Sources) -> Element {
    let room = Room::of(use_breakpoint(cx));
    let tab = cx.use_state(|| 0usize);
    // The pane asked to take the focus, and a count so asking again counts.
    let want = cx.use_state(|| (1usize, 1u64));
    let toasts = use_toasts(cx);
    let fdc3 = cx.use_fdc3();
    let start = start_context(&s.board, &s.symbol);
    cx.use_effect((), move |()| fdc3.broadcast(start));

    let tabs = room.tabs();
    let at = tab.get().min(tabs.len().saturating_sub(1));
    let shown = |column: usize| {
        tabs.get(at)
            .is_none_or(|(_, shows)| shows.contains(&column))
    };
    let spans = room.spans();
    let framed = |n: usize, body: Element| {
        component(
            pane_view,
            PaneProps {
                n,
                want: want.get(),
                body: Body(Rc::new(body)),
            },
        )
    };
    let column = |c: usize, keep: Keep, top: Element, bottom: Element| -> Element {
        let split = Element::from(Stack::new().child(top).child(bottom)).layout(Split(keep));
        Element::from(Col::new(spans[c]).child(split)).hidden(!shown(c))
    };

    let watch = List::feed(s.watch.clone())
        .id("watchlist")
        .show("symbol")
        .title("Watchlist");
    let news = List::feed(s.news.clone())
        .id("news")
        .show("headline")
        .title("News");
    let quotes = StreamTable::new(quote_columns())
        .with_feed(s.quotes.clone())
        .id("quotes")
        .title("Quotes");
    let chart = component(
        chart_view,
        ChartProps {
            candles: s.candles.clone(),
            symbol: s.symbol.clone(),
        },
    );
    let ladder = ladder(s, &toasts);
    let ticket = ticket(s, &toasts);

    let body = Row::new()
        .gutter(1, 0)
        .fill()
        .child(column(
            0,
            Keep::Top(14),
            framed(0, watch.into()),
            framed(5, news.into()),
        ))
        .child(column(
            1,
            Keep::Top(16),
            framed(1, quotes.into()),
            framed(2, chart),
        ))
        .child(column(
            2,
            Keep::Bottom(15),
            framed(3, ladder),
            framed(4, ticket),
        ));
    let nav = Nav::new(tabs.iter().map(|(label, _)| *label))
        .selected(at)
        .on_change(move |i| tab.set(i));
    let page = Stack::new()
        .child(component(header_view, HeaderProps(s.clone())))
        .child(TickerTape::quotes(s.tape.clone()))
        .child(Element::from(nav).hidden(room == Room::Wide))
        .child(body)
        .child(component(alerts_view, AlertsProps(Arc::clone(&s.alerts))))
        .child(component(fills_view, s.orders.clone()));
    Element::from(page)
        .layout(Page)
        .on_key(move |key: &KeyEvent| {
            let KeyCode::Char(c) = key.code else {
                return Handled::No;
            };
            let n = c.to_digit(10).and_then(|d| usize::try_from(d).ok());
            match n {
                Some(n @ 1..=6) if key.mods == Mods::ALT => {
                    tab.set(room.tab_for(COLUMN_OF[n - 1], tab.get()));
                    want.set((n - 1, want.get().1 + 1));
                    Handled::Yes
                }
                _ => Handled::No,
            }
        })
}

/// The ladder, its orders sent to the broker, or said as dry runs with
/// none.
fn ladder(s: &Sources, toasts: &ToastQueue) -> Element {
    let (said, cancelled) = (toasts.clone(), toasts.clone());
    let (live, live_too) = (s.orders.is_some(), s.orders.is_some());
    let mut ladder = Ladder::new(&s.symbol).feed(s.depth.clone()).id("ladder");
    if let Some(to) = &s.orders {
        ladder = ladder.orders(to);
    }
    Element::from(ladder)
        .on::<OrderRequested>(move |o| {
            let what = format!("{} {} {} @ {:.2}", o.side.name(), o.qty, o.symbol, o.price);
            said.push(order_toast(live, &what));
            Handled::Yes
        })
        .on::<OrderCancelRequested>(move |o| {
            cancelled.push(order_toast(live_too, &format!("cancel @ {:.2}", o.price)));
            Handled::Yes
        })
}

/// The order ticket, its orders sent to the broker, or said as dry runs
/// with none.
fn ticket(s: &Sources, toasts: &ToastQueue) -> Element {
    let (sent, denied) = (toasts.clone(), toasts.clone());
    let live = s.orders.is_some();
    let mut ticket = OrderTicket::new(&s.symbol)
        .quote(s.ticket.clone())
        .id("ticket")
        .lot(100);
    if let Some(to) = &s.orders {
        ticket = ticket.orders(to);
    }
    Element::from(ticket)
        .on::<OrderSubmitted>(move |o| {
            sent.push(order_toast(live, &order_words(&o.context)));
            Handled::Yes
        })
        .on::<OrderDenied>(move |o| {
            denied.push(
                Toast::new(o.reason.clone())
                    .variant(Variant::Warning)
                    .source("orders"),
            );
            Handled::Yes
        })
}

/// What the desk tells the other panes as it opens: the symbol it starts
/// on, so the lists and the tape move to it too.
fn start_context(board: &Shared, symbol: &str) -> Context {
    let board = board.lock().unwrap_or_else(PoisonError::into_inner);
    let name = board.quotes.get(symbol).map_or(symbol, |q| q.0.as_str());
    Context::instrument().ticker(symbol).name(name).into()
}

/// A toast saying what went to the broker, or what would have with none.
/// A toast is 40 cells at most, so it's said short.
fn order_toast(sent: bool, what: &str) -> Toast {
    let said = if sent { "Sent" } else { "Dry run" };
    Toast::new(format!("{said}: {what}"))
        .variant(Variant::Info)
        .source("orders")
}

/// Puts what the broker answers up as toasts: an order filled, part
/// filled, cancelled or rejected, and an amend or a cancel it refused.
/// It draws nothing, and with no broker it reads nothing.
// A component gets its props by reference whatever their size.
#[allow(clippy::ref_option)]
fn fills_view(cx: &mut Cx, orders: &Option<String>) -> Element {
    let toasts = use_toasts(cx);
    let topic = orders
        .as_ref()
        .map_or_else(String::new, |o| format!("{o}/orders"));
    let lines = cx.use_lines(&topic);
    for line in lines {
        if let Some(text) = line["alert"]["text"].as_str() {
            toasts.push(Toast::new(text).variant(Variant::Warning).source("broker"));
        }
        for row in line["upsert"].as_array().into_iter().flatten() {
            if let Some(toast) = order_status(row) {
                toasts.push(toast.source("broker"));
            }
        }
    }
    Stack::new().into()
}

/// An order's row from the broker as a toast, `None` for one that's only
/// working.
fn order_status(row: &Value) -> Option<Toast> {
    let what = format!(
        "{} {} {}",
        row["side"].as_str().unwrap_or(""),
        row["qty"],
        row["symbol"].as_str().unwrap_or("")
    );
    let avg = row["avg"].as_f64().unwrap_or_default();
    let filled = row["filled"].as_u64().unwrap_or_default();
    Some(match row["status"].as_str()? {
        "filled" => Toast::new(format!("Filled: {what} @ {avg:.2}")).variant(Variant::Success),
        "part-filled" => {
            Toast::new(format!("Part filled: {filled} of {what}")).variant(Variant::Info)
        }
        "cancelled" => Toast::new(format!("Cancelled: {what}")).variant(Variant::Info),
        "rejected" => Toast::new(format!(
            "Rejected: {}",
            row["reason"].as_str().unwrap_or("")
        ))
        .variant(Variant::Warning),
        _ => return None,
    })
}

/// An `fdc3.order` context in words: `buy 100 NVDA @ 120.63`, `stop`
/// in place of `@` for a stop, and `at market` with no price.
fn order_words(order: &Value) -> String {
    let d = &order["details"];
    let side = d["side"].as_str().unwrap_or("");
    let qty = d["quantity"].as_u64().unwrap_or(0);
    let ticker = d["product"]["id"]["ticker"].as_str().unwrap_or("");
    let price = match (d["limitPrice"].as_f64(), d["stopPrice"].as_f64()) {
        (Some(p), _) => format!("@ {p:.2}"),
        (None, Some(p)) => format!("stop {p:.2}"),
        (None, None) => "at market".to_owned(),
    };
    format!("{side} {qty} {ticker} {price}")
}

/// The quotes' columns, as wide as a desk wants them. The name goes
/// first when it's narrow, then the volume.
fn quote_columns() -> Vec<Column> {
    vec![
        Column::new("Symbol").width(6),
        Column::new("Name").fill().priority(3),
        Column::number("Bid").trend(true).tone(Tone::Buy),
        Column::number("Ask").trend(true).tone(Tone::Sell),
        Column::number("Last").trend(true),
        Column::number("Chg %").key("change").sign(true),
        Column::number("Volume").priority(2),
    ]
}

/// A pane's body, given once a render of the desk.
#[derive(Clone)]
struct Body(Rc<Element>);

impl PartialEq for Body {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, PartialEq)]
struct PaneProps {
    n: usize,
    want: (usize, u64),
    body: Body,
}

/// A pane: its body in a card with its name and its key. It takes the
/// focus when `Alt` and its number ask for it.
fn pane_view(cx: &mut Cx, p: &PaneProps) -> Element {
    let focus = cx.use_focus();
    let holds = cx.use_focus_holds();
    // The ask answered, and the tries at it: a list with no rows yet
    // takes no focus, so it asks again each 20 ms for a while.
    let done = cx.use_ref(|| (0u64, 0u8));
    let (pane, count) = p.want;
    let (answered, tries) = *done.borrow();
    let asking = pane == p.n && answered != count;
    cx.use_tick_when(Duration::from_millis(20), asking);
    if asking {
        if holds || tries >= 100 {
            *done.borrow_mut() = (count, 0);
        } else {
            *done.borrow_mut() = (answered, tries + 1);
            focus.request();
        }
    }
    Card::new()
        .padding(0, 0)
        .title(PANES[p.n])
        .subtitle(format!("alt {}", p.n + 1))
        .child((*p.body.0).clone())
        .into()
}

#[derive(Clone, PartialEq)]
struct ChartProps {
    candles: Feed,
    symbol: String,
}

/// The candles of the symbol on the channel, from rows of every symbol's
/// candles.
fn chart_view(cx: &mut Cx, p: &ChartProps) -> Element {
    let heard = cx.use_context_listener("fdc3.instrument");
    let symbol = heard
        .get()
        .and_then(|c| c.id("ticker"))
        .unwrap_or_else(|| p.symbol.clone());
    // A card lends its lines to the first component in it, which is this
    // one, so the chart is told itself that the pane's card draws them.
    Candles::feed(p.candles.clone())
        .border(Border::None)
        .id("chart")
        .symbol(&symbol)
        .volume(true)
        .title(format!("{symbol} {CANDLE}s"))
        .into()
}

#[derive(Clone)]
struct HeaderProps(Sources);

impl PartialEq for HeaderProps {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

/// The bar: the desk's name, the symbol on the channel with its price,
/// the alerts raised and the session's clock.
fn header_view(cx: &mut Cx, p: &HeaderProps) -> Element {
    cx.use_tick(Duration::from_millis(500));
    let heard = cx.use_context_listener("fdc3.instrument").get();
    let fdc3 = cx.use_fdc3();
    let symbol = heard
        .as_ref()
        .and_then(|c| c.id("ticker"))
        .unwrap_or_else(|| p.0.symbol.clone());
    let theme = cx.use_context::<Theme>().unwrap_or_default();
    let (name, last, change, clock, alerts) = {
        let board = p.0.board.lock().unwrap_or_else(PoisonError::into_inner);
        let (name, last, change) = board.quotes.get(&symbol).cloned().unwrap_or_default();
        (name, last, change, board.clock.clone(), board.alerts)
    };
    // The ticket keeps its price when the symbol changes, so the new
    // symbol's last price follows the instrument, a frame after it.
    let priced = heard.as_ref().map(|c| c.as_json().clone());
    cx.use_effect(symbol.clone(), move |_| {
        if let Some(instrument) = priced {
            let price = json!({"type": "i3tui.price", "instrument": instrument, "price": last});
            if let Ok(price) = Context::from_json(price) {
                fdc3.broadcast(price);
            }
        }
    });
    let (arrow, tone) = if change < 0.0 {
        ("▼", Role::Danger)
    } else {
        ("▲", Role::Ok)
    };
    let bold = Style::new()
        .fg(theme.colour(Role::Text))
        .add_modifier(Modifier::BOLD);
    let muted = Style::new().fg(theme.colour(Role::Muted));
    let moved = Style::new().fg(theme.colour(tone));
    let red = Style::new().fg(theme.colour(Role::Danger));
    let cell = |e: Element| Col::auto().child(e);
    let end = Row::new()
        .gutter(2, 0)
        .child(cell(Text::new(symbol).style(bold).into()))
        .child(cell(Text::new(name).style(muted).into()))
        .child(cell(Text::new(format!("{last:.2}")).style(bold).into()))
        .child(cell(
            Text::new(format!("{arrow} {change:+.2}%"))
                .style(moved)
                .into(),
        ))
        .child(cell(Text::new("●").style(red).into()))
        .child(cell(Text::new("red channel").style(muted).into()))
        .child(cell(Badge::count(alerts as u64).letter('A').into()))
        .child(cell(Text::new(clock).style(bold).into()));
    Navbar::new().brand("i3tui desk").end(end).into()
}

#[derive(Clone)]
struct AlertsProps(Alerts);

impl PartialEq for AlertsProps {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Puts the market's alerts up as toasts, which the notification centre
/// keeps. It draws nothing.
fn alerts_view(cx: &mut Cx, p: &AlertsProps) -> Element {
    cx.use_tick(Duration::from_millis(250));
    let toasts = use_toasts(cx);
    let waiting: Vec<Alert> =
        std::mem::take(&mut *p.0.lock().unwrap_or_else(PoisonError::into_inner));
    for alert in waiting {
        raise(&toasts, &alert);
    }
    Stack::new().into()
}

/// One alert as a toast.
fn raise(toasts: &ToastQueue, alert: &Alert) {
    let variant = match alert.level {
        "error" => Variant::Danger,
        "warn" => Variant::Warning,
        _ => Variant::Info,
    };
    toasts.push(
        Toast::new(alert.text.clone())
            .variant(variant)
            .source("alerts"),
    );
}

/// The page: a line each for the bar, the tape and the tabs, the body
/// under them, and the alerts, which take no room. Anything hidden gets
/// no line.
struct Page;

impl Layout for Page {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut y = area.y;
        for i in 0..children.len() {
            let height = match i {
                3 => area.bottom().saturating_sub(y),
                4 => 0,
                _ if children.hidden(i) => 0,
                _ => 1.min(area.bottom().saturating_sub(y)),
            };
            out.push(Rect::new(area.x, y, area.width, height));
            y = y.saturating_add(height);
        }
    }
}

/// Which of a column's two panes keeps its height.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keep {
    Top(u16),
    Bottom(u16),
}

/// Two panes one over the other. The one `Keep` names gets its rows
/// when there's room, leaving the other at least a third.
struct Split(Keep);

impl Layout for Split {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let most = area.height - area.height / 3;
        let top = match self.0 {
            Keep::Top(rows) => rows.min(most),
            Keep::Bottom(rows) => area.height - rows.min(most),
        };
        out.push(Rect::new(area.x, area.y, area.width, top));
        out.push(Rect::new(
            area.x,
            area.y + top,
            area.width,
            area.height - top,
        ));
        for _ in 2..children.len() {
            out.push(Rect::new(area.x, area.y, 0, 0));
        }
    }
}
