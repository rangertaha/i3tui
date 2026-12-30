//! Candles: open, high, low and close over time, as candlesticks with
//! volume. See docs/components/candles.md.

use std::rc::Rc;

use chrono::NaiveDateTime;
use i3tui_kernel::{Callback, Cx, Element, KeyAction, component, element};
use i3tui_rows::num::Finite;

use crate::base::{Common, Reporter, common_options};
use crate::card::Border;
use crate::rows::Feed;
use crate::sourced::{Sourcing, number, time, use_fed_rows, with_badge};

/// The most candles kept, the newest.
const MOST: usize = 20_000;

/// One period's open, high, low and close, and what traded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ohlc {
    /// When the period starts.
    pub time: NaiveDateTime,
    /// Its first price.
    pub open: Finite,
    /// Its highest.
    pub high: Finite,
    /// Its lowest.
    pub low: Finite,
    /// Its last.
    pub close: Finite,
    /// What traded in it.
    pub volume: Finite,
}

impl Ohlc {
    /// A period at `time`, with no volume. An infinity is the largest
    /// finite price. A NaN open or close is 0, and a NaN high or low the
    /// higher or lower of the open and the close.
    #[must_use]
    pub fn new(time: NaiveDateTime, open: f64, high: f64, low: f64, close: f64) -> Self {
        let (open, close) = (Finite::lossy(open), Finite::lossy(close));
        Self {
            time,
            open,
            high: Finite::or(high, open.max(close)),
            low: Finite::or(low, open.min(close)),
            close,
            volume: Finite::ZERO,
        }
    }

    /// What traded in it. A NaN is none.
    #[must_use]
    pub const fn volume(mut self, volume: f64) -> Self {
        self.volume = Finite::lossy(volume);
        self
    }

    /// Whether it closed at or above its open.
    #[must_use]
    pub fn up(&self) -> bool {
        self.close >= self.open
    }
}

/// Candlesticks, the newest at the right, with a cursor held by time.
#[derive(Clone)]
pub struct Candles {
    props: Props,
    fed: Fed,
    common: Common,
}

/// Where its candles come from when they aren't given in code.
#[derive(Clone, Default, PartialEq)]
struct Fed {
    sourcing: Sourcing,
    symbol: Option<String>,
}

/// The last price: whether a line marks it, and what it is, none the
/// newest close.
#[derive(Clone, Copy, Default, PartialEq)]
struct Last {
    line: bool,
    price: Option<Finite>,
}

#[derive(Clone, PartialEq)]
struct Props {
    bars: Rc<[Ohlc]>,
    volume: bool,
    title: Option<String>,
    border: Border,
    on_cursor: Option<Callback<Option<Ohlc>>>,
    on_submit: Option<Callback<Ohlc>>,
    report: Reporter,
    /// The places prices are said with, none by their size.
    decimals: Option<usize>,
    /// Up red and down green, as in China, Japan and Korea.
    red_up: bool,
    last: Last,
    /// Fed by a source, so its badge needs room.
    fed: bool,
}

impl Candles {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("prev", &["h", "Left"], "the bar before"),
        KeyAction::new("next", &["l", "Right"], "the bar after, or the newest"),
        KeyAction::new("zoom-in", &["+", "="], "wider bars"),
        KeyAction::new("zoom-out", &["-"], "narrower bars"),
        KeyAction::new("first", &["g", "Home"], "the oldest bar"),
        KeyAction::new(
            "newest",
            &["G", "End", "Esc"],
            "the newest bar, following it again",
        ),
        KeyAction::new("pick", &["Enter"], "pick the bar under the cursor"),
    ];

    /// `bars`, oldest first. Only the newest 20,000 are kept.
    #[must_use]
    pub fn new(bars: impl AsRef<[Ohlc]>) -> Self {
        let bars = bars.as_ref();
        Self {
            props: Props {
                bars: bars[bars.len().saturating_sub(MOST)..].into(),
                volume: false,
                title: None,
                border: Border::Auto,
                on_cursor: None,
                on_submit: None,
                report: Reporter::default(),
                decimals: None,
                red_up: false,
                last: Last::default(),
                fed: false,
            },
            fed: Fed::default(),
            common: Common::default(),
        }
    }

    /// Candles from a feed, a row each in `StreamTable`'s change format: a
    /// `time` (`2026-12-19T14:30:05`, or seconds since 1970), `open`,
    /// `high`, `low` and `close`, a `volume` if you like, and a `symbol`
    /// to keep it to one symbol's chart. Each row is keyed, so the newest
    /// candle can tick in place.
    #[must_use]
    pub fn feed(feed: Feed) -> Self {
        let mut candles = Self::new([]);
        candles.fed.sourcing.feed = Some(feed);
        candles
    }

    /// Candles from the runtime's source `name`, rows as
    /// [`Candles::feed`] takes them: `market`, or `market/candles` for its
    /// lines on one topic. A badge in the corner says how it's doing.
    #[must_use]
    pub fn source(mut self, name: impl Into<String>) -> Self {
        self.fed.sourcing.feed = Some(Feed::source(name));
        self
    }

    /// Only the fed rows whose `symbol` is this one, and those with none.
    #[must_use]
    pub fn symbol(mut self, symbol: impl Into<String>) -> Self {
        self.fed.symbol = Some(symbol.into());
        self
    }

    /// Volume in a strip under the candles. Off by default.
    #[must_use]
    pub fn volume(mut self, volume: bool) -> Self {
        self.props.volume = volume;
        self
    }

    /// The places its prices are said with, at most 10; none, by their
    /// size and the axis's step.
    #[must_use]
    pub fn decimals(mut self, decimals: impl Into<Option<usize>>) -> Self {
        self.props.decimals = decimals.into().map(|d| d.min(10));
        self
    }

    /// Gains red and losses green, as markets in China, Japan and Korea
    /// draw them. Off by default.
    #[must_use]
    pub fn red_up(mut self, red_up: bool) -> Self {
        self.props.red_up = red_up;
        self
    }

    /// A dashed line at the last price, the price marked on the axis. Off
    /// by default.
    #[must_use]
    pub fn last_line(mut self, last_line: bool) -> Self {
        self.props.last.line = last_line;
        self
    }

    /// The last price, for [`Candles::last_line`]; none, the newest
    /// close. One not finite is none.
    #[must_use]
    pub fn last(mut self, last: impl Into<Option<f64>>) -> Self {
        let last = last.into().filter(|last| last.is_finite());
        self.props.last.price = last.map(Finite::lossy);
        self
    }

    /// Its name, in its top line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Called with the candle under the cursor when it moves, and none
    /// when it follows the newest again.
    #[must_use]
    pub fn on_cursor(mut self, f: impl Fn(Option<&Ohlc>) + 'static) -> Self {
        self.props.on_cursor = Some(Callback::new(move |bar: Option<Ohlc>| f(bar.as_ref())));
        self
    }

    /// Called with the bar under the cursor, or the newest, when Enter
    /// picks it; `on_event` hears `submit` with it.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(Ohlc) + 'static) -> Self {
        self.props.on_submit = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Candles> for Element {
    fn from(mut candles: Candles) -> Self {
        candles.props.report = candles.common.reporter();
        // Its id is the contract's, given with the other shared options.
        candles.fed.sourcing.id.clone_from(&candles.common.id);
        let el = if candles.fed.sourcing.on() {
            component(fed_candles, (candles.props, candles.fed))
        } else {
            element(imp::Candles, candles.props)
        };
        candles.common.apply(el)
    }
}

/// Candles read from their feed's rows, oldest first.
fn fed_candles(cx: &mut Cx, (props, from): &(Props, Fed)) -> Element {
    let zone = i3tui_theme::use_zone(cx);
    let symbol = from.symbol.as_deref();
    let (feed, bars) = use_fed_rows(cx, &from.sourcing, |rows| {
        let mut bars: Vec<Ohlc> = rows
            .iter()
            .filter(|row| {
                let theirs = row.cells.get("symbol").and_then(serde_json::Value::as_str);
                theirs.is_none_or(|s| symbol.is_none_or(|mine| s.eq_ignore_ascii_case(mine)))
            })
            .filter_map(|row| {
                let cell = |name: &str| number(row.cells.get(name));
                let bar = Ohlc::new(
                    time(row.cells.get("time"), zone)?,
                    cell("open")?.get(),
                    cell("high")?.get(),
                    cell("low")?.get(),
                    cell("close")?.get(),
                );
                Some(bar.volume(cell("volume").unwrap_or_default().get()))
            })
            .collect();
        bars.sort_by_key(|bar| bar.time);
        bars
    });
    let mut props = props.clone();
    props.bars = bars[bars.len().saturating_sub(MOST)..].into();
    props.fed = feed.source_name().is_some();
    let border = props.border;
    with_badge(cx, element(imp::Candles, props), &feed, Some(border))
}

/// How the person is looking at it: the cursor's candle by its time,
/// none following the newest, and the cells from one candle to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Looking {
    cursor: Option<NaiveDateTime>,
    step: u16,
}

/// The fewest places a price is said with, by its size. The axis's
/// places when it has more.
fn places(price: Finite) -> usize {
    match price.get().abs() {
        p if p >= 1000.0 => 0,
        p if p >= 1.0 => 2,
        _ => 4,
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent, leaf};
    use i3tui_layout::Breakpoint;
    use i3tui_rows::num::{self, Finite};
    use i3tui_rows::plot;
    use i3tui_theme::{Role, Tone};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Modifier;

    use super::{Looking, Props, places};
    use crate::base::{Skin, fire, put};
    use crate::plot::{Boxed, Painted, axis_number, keys_line, tick_places, value_ticks, y_axis};
    use i3tui_text::cells::width;

    pub(super) struct Candles;

    impl Component for Candles {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Candles::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref()).badge(p.fed);
            let looking = cx.use_state(|| Looking {
                cursor: None,
                step: 2,
            });
            let look = looking.get();
            let wide = skin.bp >= Breakpoint::Md;

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let muted = skin.muted();
            let line = skin.ink(skin.theme().blended(skin.role(Role::Unfocused)));
            let (up, _) = skin.tone(Tone::Up, false);
            let (down, _) = skin.tone(Tone::Down, false);
            let (up, down) = if p.red_up { (down, up) } else { (up, down) };

            let bars = &p.bars;
            let last = p.last.price.or_else(|| bars.last().map(|b| b.close));
            let last = last.filter(|_| p.last.line);
            // As many places as asked, while they leave the candles room.
            let most = (inner.width / 3).max(6);
            let price_text = |price: f64, tick: f64| {
                p.decimals
                    .map(|places| num::fixed(price, places))
                    .filter(|text| width(text).get() <= most)
                    .unwrap_or_else(|| axis_number(price, tick))
            };
            // The cursor's candle found by its time; gone, it follows the
            // newest.
            let at = look
                .cursor
                .and_then(|t| bars.binary_search_by_key(&t, |b| b.time).ok());
            let shown = at.and_then(|i| bars.get(i)).or_else(|| bars.last());

            let below = u16::from(p.volume) + 2 * u16::from(wide);
            let rows = inner.height.saturating_sub(below);
            if rows > 0 && !bars.is_empty() {
                let step = look.step.max(1);
                // The axis's room is its widest label, and the labels
                // follow the candles the room leaves in sight, so it's
                // found again until it holds: the room only grows, so it
                // settles in a pass or two.
                let mut room = 3;
                let (plot, start, sight, lo, hi, tick, labels) = loop {
                    let plot = Rect::new(
                        inner.x + room + 1,
                        inner.y,
                        inner.width.saturating_sub(room + 1),
                        rows,
                    );
                    let fit = usize::from(plot.width.saturating_sub(2) / step + 1).max(1);
                    let end = at.map_or(bars.len(), |i| (i + 1).max(fit.min(bars.len())));
                    let start = end.saturating_sub(fit);
                    let sight = &bars[start..end];
                    let prices: Vec<f64> = sight
                        .iter()
                        .flat_map(|b| [b.low.get(), b.high.get()])
                        // The last price in sight while the newest is.
                        .chain(last.filter(|_| end == bars.len()).map(Finite::get))
                        .collect();
                    let (low, high) = num::range(&prices).unwrap_or((0.0, 1.0));
                    let steps = usize::from(rows);
                    let most = if steps <= 6 { steps } else { steps.div_ceil(2) };
                    let (lo, hi, tick) = plot::ticks(low, high, most.max(2));
                    let labels: Vec<(u16, String)> = value_ticks(lo, hi, tick, steps)
                        .into_iter()
                        .map(|price| {
                            let row = plot::on_grid(price, lo, hi, steps);
                            (u16::try_from(row).unwrap_or(0), price_text(price, tick))
                        })
                        .collect();
                    let widest = labels
                        .iter()
                        .map(|(_, l)| width(l).get())
                        .chain(last.map(|last| width(&price_text(last.get(), tick)).get()))
                        .max()
                        .unwrap_or(1)
                        + 2;
                    if widest <= room {
                        break (plot, start, sight, lo, hi, tick, labels);
                    }
                    room = widest;
                };
                let steps = usize::from(rows);
                y_axis(buf, plot, room, &labels, (muted, line));
                let loudest = sight.iter().map(|b| b.volume).max().unwrap_or_default();
                let row_of = |price: Finite| {
                    plot.y + u16::try_from(plot::on_grid(price.get(), lo, hi, steps)).unwrap_or(0)
                };
                for (i, bar) in sight.iter().enumerate() {
                    let x = plot.x + 1 + u16::try_from(i).unwrap_or(0) * step;
                    if x >= plot.right() {
                        break;
                    }
                    let style = if bar.up() { up } else { down };
                    // Up hollow, down filled, so they read without colour.
                    let body = if bar.up() { "┃" } else { "█" };
                    let (top, bottom) = (row_of(bar.high), row_of(bar.low));
                    let (body_top, body_bottom) = (
                        row_of(bar.open.max(bar.close)),
                        row_of(bar.open.min(bar.close)),
                    );
                    let cursor = at == Some(start + i);
                    for y in plot.y..plot.bottom() {
                        let glyph = if (body_top..=body_bottom).contains(&y) {
                            body
                        } else if (top..=bottom).contains(&y) {
                            "│"
                        } else if cursor {
                            put(buf, plot, x, y, "┊", 1, muted);
                            continue;
                        } else {
                            continue;
                        };
                        put(buf, plot, x, y, glyph, 1, style);
                    }
                    if p.volume {
                        let y = plot.bottom();
                        let glyph = plot::spark(bar.volume.get(), loudest.get());
                        let style = if cursor { skin.text() } else { muted };
                        put(buf, whole, x, y, glyph, 1, style);
                    }
                }
                if let Some(last) = last.filter(|last| (lo..=hi).contains(&last.get())) {
                    let y = row_of(last);
                    for x in plot.x..plot.right() {
                        if buf.cell((x, y)).is_some_and(|cell| cell.symbol() == " ") {
                            put(buf, plot, x, y, "╌", 1, muted);
                        }
                    }
                    let before = bars.len().checked_sub(2).and_then(|i| bars.get(i));
                    let rose = before.is_none_or(|b| last >= b.close);
                    let marked = if rose { up } else { down }.add_modifier(Modifier::REVERSED);
                    let text = price_text(last.get(), tick);
                    let w = width(&text).get() + 1;
                    // The label of the axis on that row gives way.
                    let axis = Rect::new(inner.x, y, plot.x - inner.x, 1);
                    let blank = " ".repeat(usize::from(room));
                    put(buf, axis, inner.x, y, &blank, room, muted);
                    let x = (plot.x - 1).saturating_sub(w);
                    put(buf, axis, x, y, &format!("{text} "), w, marked);
                }
                if p.volume {
                    put(buf, whole, plot.x - 1, plot.bottom(), "│", 1, line);
                }
                if wide && let Some(bar) = shown {
                    let by_size = places(bar.close).max(tick_places(tick));
                    let d = p.decimals.unwrap_or(by_size);
                    // Whole prices only: one with no room is left off, never
                    // cut into another number.
                    let mut said = String::new();
                    for (name, price) in [
                        ("O", bar.open),
                        ("H", bar.high),
                        ("L", bar.low),
                        ("C", bar.close),
                    ] {
                        let gap = if said.is_empty() { "" } else { "  " };
                        let part = format!("{gap}{name} {}", num::fixed(price, d));
                        if width(&said).get() + width(&part).get() > inner.width.saturating_sub(1) {
                            break;
                        }
                        said.push_str(&part);
                    }
                    let y = plot.bottom() + u16::from(p.volume);
                    let style = if bar.up() { up } else { down };
                    put(buf, inner, inner.x + 1, y, &said, inner.width, style);
                    keys_line(buf, inner, (inner.x + 1, y + 1), "hl + -", &skin);
                }
            } else if inner.height > 0 {
                put(
                    buf,
                    inner,
                    inner.x + 1,
                    inner.y,
                    "no candles yet",
                    inner.width,
                    muted,
                );
            }

            let bars = p.bars.clone();
            let on_cursor = p.on_cursor.clone();
            let on_submit = p.on_submit.clone();
            let sender = p.report.sender(cx);
            let on_key = move |key: &KeyEvent| {
                if !key.mods.is_empty() {
                    return Handled::No;
                }
                let mut look = looking.get();
                let newest = bars.len().saturating_sub(1);
                let at = look
                    .cursor
                    .and_then(|t| bars.binary_search_by_key(&t, |b| b.time).ok());
                match key.code {
                    KeyCode::Char('h') | KeyCode::Left if !bars.is_empty() => {
                        let to = at.unwrap_or(newest).saturating_sub(1);
                        look.cursor = bars.get(to).map(|b| b.time);
                        fire(on_cursor.as_ref(), bars.get(to).copied());
                    }
                    KeyCode::Char('l') | KeyCode::Right if !bars.is_empty() => {
                        // Onto the newest: following it again.
                        let to = at.map_or(newest, |i| i + 1);
                        if to >= newest {
                            look.cursor = None;
                            fire(on_cursor.as_ref(), None);
                        } else {
                            look.cursor = bars.get(to).map(|b| b.time);
                            fire(on_cursor.as_ref(), bars.get(to).copied());
                        }
                    }
                    KeyCode::Char('g') | KeyCode::Home if !bars.is_empty() => {
                        look.cursor = bars.first().map(|b| b.time);
                        fire(on_cursor.as_ref(), bars.first().copied());
                    }
                    KeyCode::Char('G') | KeyCode::End | KeyCode::Esc if look.cursor.is_some() => {
                        look.cursor = None;
                        fire(on_cursor.as_ref(), None);
                    }
                    KeyCode::Enter => {
                        let Some(bar) = at.and_then(|i| bars.get(i)).or_else(|| bars.last()) else {
                            return Handled::No;
                        };
                        fire(on_submit.as_ref(), *bar);
                        sender.send("submit", super::bar_json(bar));
                        return Handled::Yes;
                    }
                    KeyCode::Char('+' | '=') => look.step = (look.step + 1).min(4),
                    KeyCode::Char('-') => look.step = look.step.saturating_sub(1).max(1),
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            leaf(painted).focusable(true).on_key(on_key)
        }
    }
}

/// A bar as its `submit` event says it.
fn bar_json(bar: &Ohlc) -> serde_json::Value {
    serde_json::json!({
        "time": bar.time.format("%Y-%m-%dT%H:%M:%S").to_string(),
        "open": bar.open.get(),
        "high": bar.high.get(),
        "low": bar.low.get(),
        "close": bar.close.get(),
        "volume": bar.volume.get(),
    })
}
