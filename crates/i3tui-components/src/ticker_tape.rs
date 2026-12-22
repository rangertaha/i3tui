//! Ticker tape: one line that scrolls, prices with their change or
//! headlines. See docs/components/ticker-tape.md.
//!
//! Items are rows in `StreamTable`'s change format, fed the same way. A frame
//! costs the cells on screen: where the line starts is found by a search
//! over the items' widths, which are made again only when items change.

use std::time::Duration;

use i3tui_fdc3::Channel;
use i3tui_kernel::{Coalesce, Element, KeyAction, element};
use serde_json::Value;

use crate::base::{Common, common_options};
use crate::plot::Broadcast;
use crate::rows::{Feed, on_channel};
use crate::table::Colours;

/// How fast the tape moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Speed {
    /// Cells a second.
    Cells(u16),
    /// Items a second.
    Items(f64),
}

impl Default for Speed {
    fn default() -> Self {
        Self::Cells(8)
    }
}

/// Which way the tape moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Right to left, as a tape reads in English.
    #[default]
    Left,
    /// Left to right, for right-to-left languages.
    Right,
}

/// When the tape stops by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pause {
    /// While the pointer is over it or it has the focus.
    #[default]
    HoverOrFocus,
    /// While the pointer is over it.
    Hover,
    /// While it has the focus.
    Focus,
    /// Only by hand, with `Space`.
    Never,
}

/// The selection moved to an item while the tape is stopped. One a
/// frame, the latest.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolSelected {
    /// The item's symbol.
    pub symbol: String,
    /// The context it goes out as.
    pub context: Option<Value>,
}

impl Coalesce for SymbolSelected {}

/// A symbol was picked, with `Enter` or a click.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolPicked {
    /// The symbol.
    pub symbol: String,
    /// The context it goes out as.
    pub context: Option<Value>,
}

/// A headline's story was asked for, with `o` or a double click.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadlineOpened {
    /// The headline's text.
    pub headline: String,
    /// Its context.
    pub context: Option<Value>,
}

/// The tape stopped, started or changed speed: `paused`, `running` or
/// `speed 12`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TapeChanged {
    /// What it's doing now.
    pub state: String,
}

/// Quotes or headlines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Quotes,
    Headlines,
}

/// One line that scrolls: prices with their change, or headlines.
#[derive(Clone)]
pub struct TickerTape {
    props: Props,
    channel: Option<Channel>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    feed: Feed,
    kind: Kind,
    speed: Speed,
    direction: Direction,
    pause_on: Pause,
    gap: u16,
    step: Duration,
    broadcast: Broadcast,
    colours: Colours,
}

impl TickerTape {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("pause", &["Space"], "pause or run the tape"),
        KeyAction::new("prev", &["h"], "the item before"),
        KeyAction::new("next", &["l"], "the item after"),
        KeyAction::new("pick", &["Enter"], "pick the symbol"),
        KeyAction::new("open", &["o"], "open the headline"),
        KeyAction::new("faster", &["+", "="], "scroll faster"),
        KeyAction::new("slower", &["-"], "scroll slower"),
        KeyAction::new("reverse", &["r"], "turn the tape round"),
        KeyAction::new("search", &["/"], "search the tape"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
    ];

    /// Prices: rows with a `key` (the symbol), a `name`, a `last` and a
    /// `change` in percent.
    #[must_use]
    pub fn quotes(feed: Feed) -> Self {
        Self::of(feed, Kind::Quotes)
    }

    /// News: rows with a `key`, a `time`, a `tag`, the `text`, and
    /// optionally the `symbols` it's about and a `change` for the tag's
    /// arrow.
    #[must_use]
    pub fn headlines(feed: Feed) -> Self {
        Self::of(feed, Kind::Headlines)
    }

    fn of(feed: Feed, kind: Kind) -> Self {
        Self {
            props: Props {
                feed,
                kind,
                speed: Speed::default(),
                direction: Direction::Left,
                pause_on: Pause::HoverOrFocus,
                gap: 5,
                step: Duration::from_secs(4),
                broadcast: Broadcast::OnPick,
                colours: Colours::GreenUp,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// How fast it moves. 8 cells a second by default.
    #[must_use]
    pub fn speed(mut self, speed: Speed) -> Self {
        self.props.speed = speed;
        self
    }

    /// Which way it moves. Left by default.
    #[must_use]
    pub fn direction(mut self, direction: Direction) -> Self {
        self.props.direction = direction;
        self
    }

    /// When it stops by itself. On hover or focus by default.
    #[must_use]
    pub fn pause_on(mut self, pause: Pause) -> Self {
        self.props.pause_on = pause;
        self
    }

    /// Cells between items, a `·` in the middle. 5 by default.
    #[must_use]
    pub fn gap(mut self, cells: u16) -> Self {
        self.props.gap = cells.max(1);
        self
    }

    /// How long each screenful stays up when motion is reduced. 4 s by
    /// default.
    #[must_use]
    pub fn step(mut self, step: Duration) -> Self {
        self.props.step = step.max(Duration::from_millis(100));
        self
    }

    /// The FDC3 channel symbols go out and come in on.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    /// When a symbol goes out on the channel. On pick by default.
    #[must_use]
    pub fn broadcast(mut self, broadcast: Broadcast) -> Self {
        self.props.broadcast = broadcast;
        self
    }

    /// Which way up and down are drawn. `GreenUp` by default.
    #[must_use]
    pub fn colours(mut self, colours: Colours) -> Self {
        self.props.colours = colours;
        self
    }

    common_options!();
}

impl From<TickerTape> for Element {
    fn from(tape: TickerTape) -> Self {
        let el = on_channel(element(imp::TickerTape, tape.props), tape.channel);
        tape.common.apply(el.pause_when_hidden())
    }
}

mod imp {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    use i3tui_fdc3::{Context, same_context};
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, Stream,
        leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_rows::num::Finite;
    use i3tui_rows::{Row, num, number_of};
    use i3tui_theme::{Role, Tone, mix};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Color, Style};
    use serde_json::{Value, json};
    use unicode_segmentation::UnicodeSegmentation;

    use super::{
        Direction, HeadlineOpened, Kind, Pause, Props, Speed, SymbolPicked, SymbolSelected,
        TapeChanged,
    };
    use crate::base::{Skin, bold, put};
    use crate::plot::{Broadcast, Painted, use_channel};
    use crate::rows::{Taps, use_feed};
    use crate::table::Colours;

    pub(super) struct TickerTape;

    /// The first item of each still page: as many whole items as fit in
    /// `width` cells, and at least one.
    fn pages(items: &[Item], gap: usize, width: usize) -> Vec<usize> {
        let mut starts = Vec::new();
        let mut i = 0;
        while i < items.len() {
            starts.push(i);
            let mut used = 0;
            let mut j = i;
            while j < items.len() && (j == i || used + items[j].cells.len() <= width) {
                used += items[j].cells.len() + gap;
                j += 1;
            }
            i = j;
        }
        starts
    }

    /// How many of `cells` fit in `room` without cutting a number short,
    /// which would read as another number, `-0.42` as `-0.`.
    fn whole(cells: &[(String, Style)], room: u16) -> u16 {
        let in_number = |n: usize| {
            cells.get(n).is_some_and(|(g, _)| {
                g.chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | '%'))
                    && !g.is_empty()
            })
        };
        let mut n = usize::from(room).min(cells.len());
        while n > 0 && n < cells.len() && in_number(n - 1) && in_number(n) {
            n -= 1;
        }
        u16::try_from(n).unwrap_or(room)
    }

    /// One item as drawn: its cells, and what picking it sends.
    #[derive(Clone, Debug, PartialEq)]
    struct Item {
        cells: Vec<(String, Style)>,
        symbol: String,
        context: Value,
        headline: Option<String>,
    }

    /// The items, where each starts on the line, and what they were made
    /// for.
    #[derive(Default)]
    struct Kept {
        items: Vec<Item>,
        starts: Vec<usize>,
        total: usize,
        made_for: Option<(Breakpoint, bool, u16, Colours)>,
    }

    /// How it's moving and what the person did.
    #[derive(Clone, Debug, PartialEq)]
    struct Looking {
        /// Cells moved when it last stopped or started.
        base: f64,
        /// When it last started, none while stopped.
        since: Option<Duration>,
        held: bool,
        hovered: bool,
        selected: Option<usize>,
        speed: Option<Speed>,
        direction: Option<Direction>,
        query: Option<String>,
        typing: bool,
    }

    /// The schema items are read with.
    fn schema(kind: Kind) -> Value {
        match kind {
            Kind::Quotes => json!({"columns": [
                {"key": "name"}, {"key": "last", "type": "number"}, {"key": "change", "type": "number"},
            ]}),
            Kind::Headlines => json!({"columns": [
                {"key": "time"}, {"key": "tag"}, {"key": "text"}, {"key": "symbols"},
                {"key": "change", "type": "number"},
            ]}),
        }
    }

    /// Text split into cells, each a grapheme and its style.
    fn cells_of(out: &mut Vec<(String, Style)>, text: &str, style: Style) {
        for g in text
            .graphemes(true)
            .filter(|g| !g.contains(char::is_control))
        {
            out.push((g.to_owned(), style));
            // A wide grapheme takes the next cell too.
            for _ in 1..i3tui_text::cells::width(g).get() {
                out.push((String::new(), style));
            }
        }
    }

    /// An item as the breakpoint has it say.
    fn item(row: &Row, kind: Kind, bp: Breakpoint, skin: &Skin, red_up: bool) -> Item {
        let text = |k: &str| match row.cells.get(k) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(v) => i3tui_rows::shown(Some(v)),
        };
        let change = row.cells.get("change").and_then(number_of);
        let (up, _) = skin.tone(Tone::Up, red_up);
        let (down, _) = skin.tone(Tone::Down, red_up);
        let arrow = change.map(|c| {
            if c >= Finite::ZERO {
                ("▲", up)
            } else {
                ("▼", down)
            }
        });
        let mut cells = Vec::new();
        let instrument = |symbol: &str, name: &str| {
            let mut c = json!({"type": "fdc3.instrument", "id": {"ticker": symbol}});
            if !name.is_empty() {
                c["name"] = json!(name);
            }
            c
        };
        match kind {
            Kind::Quotes => {
                let symbol = row.key.clone();
                let name = text("name");
                cells_of(&mut cells, &symbol, skin.text().patch(bold()));
                if bp >= Breakpoint::Lg && !name.is_empty() {
                    cells_of(&mut cells, &format!(" {name} "), skin.muted());
                }
                if bp >= Breakpoint::Sm
                    && let Some(last) = row.cells.get("last").and_then(number_of)
                {
                    cells_of(
                        &mut cells,
                        &format!(" {}", num::fixed(last, 2)),
                        skin.text(),
                    );
                }
                if let (Some((glyph, style)), Some(c)) = (arrow, change) {
                    let said = if bp >= Breakpoint::Md {
                        format!(" {glyph} {}%", num::signed(c, 2))
                    } else {
                        format!(" {glyph}{}%", num::fixed(c.abs(), 2))
                    };
                    cells_of(&mut cells, &said, style);
                }
                let context = row
                    .context
                    .clone()
                    .unwrap_or_else(|| instrument(&symbol, &name));
                Item {
                    cells,
                    symbol,
                    context,
                    headline: None,
                }
            }
            Kind::Headlines => {
                let tag = text("tag");
                let said = text("text");
                let symbols: Vec<String> = match row.cells.get("symbols") {
                    Some(Value::Array(all)) => all
                        .iter()
                        .filter_map(|s| s.as_str().map(str::to_owned))
                        .collect(),
                    Some(Value::String(s)) => vec![s.clone()],
                    _ => Vec::new(),
                };
                if bp >= Breakpoint::Md {
                    cells_of(&mut cells, &format!("{} ", text("time")), skin.muted());
                }
                if bp >= Breakpoint::Sm {
                    cells_of(&mut cells, &tag, skin.text().patch(bold()));
                }
                if let Some((glyph, style)) = arrow {
                    let lead = if bp >= Breakpoint::Sm { " " } else { "" };
                    cells_of(&mut cells, &format!("{lead}{glyph}"), style);
                }
                if !cells.is_empty() {
                    cells_of(&mut cells, "  ", skin.text());
                }
                cells_of(&mut cells, &said, skin.text());
                let symbol = symbols.first().cloned().unwrap_or_else(|| tag.clone());
                let context = row
                    .context
                    .clone()
                    .unwrap_or_else(|| instrument(&symbol, ""));
                Item {
                    cells,
                    symbol,
                    context,
                    headline: Some(said),
                }
            }
        }
    }

    /// Cells a second for `speed`, with items `each` cells long on
    /// average.
    /// Held finite: an items speed near `f64::MAX` saturates, and one
    /// that isn't a number above nought is 8 cells a second.
    fn rate(speed: Speed, each: f64) -> Finite {
        match speed {
            Speed::Cells(n) => Finite::from(n.max(1)),
            Speed::Items(n) => match Finite::new(n).filter(|n| *n > Finite::ZERO) {
                Some(n) => n * Finite::lossy(each),
                None => Finite::from(8),
            },
        }
    }

    impl Component for TickerTape {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::TickerTape::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let mut skin = Skin::of(cx);
            if p.colours == Colours::BlueOrange {
                skin = skin.blue_orange();
            }
            let red_up = p.colours == Colours::RedUp;
            let fed = use_feed(
                cx,
                &p.feed,
                Some(&schema(p.kind)),
                Stream::default(),
                &Taps::default(),
            );
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::default())))
                .borrow()
                .clone();
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let (desktop, heard) = use_channel(cx);
            let emit = cx.emitter();
            let now = cx.now();
            let looking = cx.use_state(|| Looking {
                base: 0.0,
                since: None,
                held: false,
                hovered: false,
                selected: None,
                speed: None,
                direction: None,
                query: None,
                typing: false,
            });
            let mut look = looking.get();

            // The items, made again only when they or the breakpoint change.
            let mut st = kept.borrow_mut();
            {
                let mut fed = fed.borrow_mut();
                let model = &mut fed.model;
                let touched = model.take_touched();
                let made_for = (skin.bp, skin.look.plain, p.gap, p.colours);
                if st.made_for != Some(made_for) || touched != i3tui_rows::Touched::Rows(Vec::new())
                {
                    model.resort();
                    st.items = (0..model.len())
                        .filter_map(|n| model.sorted_row(n))
                        .map(|row| item(row, p.kind, skin.bp, &skin, red_up || model.red_up))
                        .collect();
                    let mut at = 0;
                    st.starts = st
                        .items
                        .iter()
                        .map(|i| {
                            let start = at;
                            at += i.cells.len() + usize::from(p.gap);
                            start
                        })
                        .collect();
                    st.total = at;
                    st.made_for = Some(made_for);
                }
            }
            let total = st.total;
            let count = st.items.len();
            let width = usize::from(area.width);
            let fits = total.saturating_sub(usize::from(p.gap)) <= width;
            let speed = look.speed.unwrap_or(p.speed);
            let direction = look.direction.unwrap_or(p.direction);
            let each = if count > 0 {
                num::of_count(total as u64) / num::of_count(count as u64)
            } else {
                1.0
            };
            let cells_a_second = rate(speed, each);

            // An instrument heard on the channel brings its item in.
            if let Some(heard) = heard.as_ref()
                && let Some(i) = st
                    .items
                    .iter()
                    .position(|it| same_context(&it.context, heard.as_json()))
            {
                look.base = num::of_count(st.starts[i] as u64) - 4.0;
                look.since = look.since.map(|_| now);
                look.selected = Some(i);
            }
            let still = skin.look.still;
            let stopped = look.held
                || fits
                || match p.pause_on {
                    Pause::HoverOrFocus => look.hovered || focused,
                    Pause::Hover => look.hovered,
                    Pause::Focus => focused,
                    Pause::Never => false,
                };
            // Started or stopped since the last frame: what it moved is
            // kept, so it goes on from where it is.
            match (stopped || still, look.since) {
                (false, None) => look.since = Some(now),
                (true, Some(since)) => {
                    look.base += now.saturating_sub(since).as_secs_f64() * cells_a_second.get();
                    look.since = None;
                }
                _ => {}
            }
            let moved = look.base
                + look.since.map_or(0.0, |since| {
                    now.saturating_sub(since).as_secs_f64() * cells_a_second.get()
                });
            let offset = if total == 0 || fits {
                0
            } else if still {
                // Reduced motion: a screenful at a time, stepped on. A page
                // holds whole items, so none is cut, a number in it least
                // of all.
                let pages = pages(&st.items, usize::from(p.gap), width);
                let page = num::to_usize(now.as_secs_f64() / p.step.as_secs_f64());
                pages
                    .get(page % pages.len().max(1))
                    .and_then(|i| st.starts.get(*i))
                    .copied()
                    .unwrap_or(0)
            } else {
                let at = num::to_usize(moved.rem_euclid(num::of_count(total as u64)));
                match direction {
                    Direction::Left => at,
                    Direction::Right => (total - at % total) % total,
                }
            };

            // The line: a shaded band, the items from `offset`.
            let mut painted = Painted::blank(area);
            painted.want = Some(i3tui_kernel::Size {
                width: area.width,
                height: 1,
            });
            let buf = &mut painted.cells;
            let line = Rect::new(0, 0, area.width, 1.min(area.height));
            let band = if skin.look.plain {
                Style::new()
            } else {
                skin.ground(skin.band())
            };
            buf.set_style(line, band);
            let ground = match skin.band() {
                Color::Reset => Color::Rgb(0x10, 0x1c, 0x24),
                c => c,
            };
            let mut shown: Vec<(u16, u16, usize)> = Vec::new();
            if total > 0 && line.height > 0 {
                let mut i = st
                    .starts
                    .partition_point(|s| *s <= offset)
                    .saturating_sub(1);
                let mut at = offset - st.starts[i];
                let mut x = 0u16;
                let gap = usize::from(p.gap);
                let mut start_x = 0u16;
                // Where a still page ends: before an item it can't hold
                // whole, or for one wider than the line, before a number
                // it would cut.
                let mut stop = area.width;
                while x < stop {
                    let item = &st.items[i];
                    if still && !fits && at == 0 {
                        let room = area.width - x;
                        let len = item.cells.len();
                        if len > usize::from(room) {
                            if x > 0 {
                                break;
                            }
                            stop = x + whole(&item.cells, room);
                        }
                    }
                    let lit = look.selected == Some(i) && (stopped || still);
                    if at < item.cells.len() {
                        let (g, style) = &item.cells[at];
                        let mut style = band.patch(*style);
                        if lit {
                            style = skin.cursor().patch(bold());
                        }
                        if !g.is_empty() {
                            put(buf, line, x, 0, g, 2, style);
                        }
                    } else if at - item.cells.len() == gap / 2 {
                        put(buf, line, x, 0, "·", 1, band.patch(skin.muted()));
                    }
                    if at == 0 {
                        start_x = x;
                    }
                    at += 1;
                    x += 1;
                    if at >= item.cells.len() + gap {
                        shown.push((start_x, x, i));
                        at = 0;
                        start_x = x;
                        i = (i + 1) % count;
                        if fits && i == 0 {
                            break;
                        }
                    }
                }
                shown.push((start_x, x, i));
                // The edges fade, so items slide in and out.
                if !skin.look.plain && !fits {
                    for (n, part) in [(0u16, 30u16), (1, 55), (2, 80)] {
                        for x in [n, area.width.saturating_sub(n + 1)] {
                            if let Some(cell) = buf.cell_mut((x, 0)) {
                                let fg = match cell.fg {
                                    Color::Reset => skin.role(Role::Text),
                                    c => c,
                                };
                                cell.set_fg(mix(ground, fg, part));
                            }
                        }
                    }
                }
            }
            let paused = look.held || (stopped && !fits && !still);
            if paused && line.height > 0 {
                let chip = if skin.look.plain {
                    crate::base::focus_style()
                } else {
                    skin.block(skin.role(Role::Mode)).patch(bold())
                };
                put(buf, line, 0, 0, " PAUSED ", 8, chip);
            }
            let items: Rc<Vec<(String, Value, Option<String>)>> = Rc::new(
                st.items
                    .iter()
                    .map(|i| (i.symbol.clone(), i.context.clone(), i.headline.clone()))
                    .collect(),
            );
            drop(st);
            // Ticks only while it moves.
            let every = Finite::ONE
                .checked_div(cells_a_second)
                .unwrap_or(Finite::ONE)
                .clamp_to(Finite::lossy(0.01), Finite::ONE);
            let every = Duration::from_secs_f64(every.get());
            let moving = !stopped && !still && !fits && total > 0;
            // A still tape turns its page at each whole step from the start,
            // so it ticks at the next of them, wherever its tick began.
            let step_ns = p.step.as_nanos().max(1);
            let to_page = p.step.saturating_sub(Duration::from_nanos(
                u64::try_from(now.as_nanos() % step_ns).unwrap_or(0),
            ));
            let _ = cx.use_tick_when(
                if still { to_page } else { every },
                moving || (still && !fits && total > 0),
            );
            if look != looking.get() {
                looking.set(look.clone());
            }

            let broadcast = p.broadcast;
            let desk = desktop.clone();
            let send = {
                let items = Rc::clone(&items);
                move |i: usize| {
                    if let Some(context) = items
                        .get(i)
                        .and_then(|(_, c, _)| Context::try_from(c.clone()).ok())
                    {
                        desktop.broadcast(context);
                    }
                }
            };
            let pick = {
                let items = Rc::clone(&items);
                let send = send.clone();
                move |i: usize| {
                    if let Some((symbol, context, _)) = items.get(i) {
                        emit.emit(SymbolPicked {
                            symbol: symbol.clone(),
                            context: Some(context.clone()),
                        });
                        if broadcast != Broadcast::Never {
                            send(i);
                        }
                    }
                }
            };
            let select = {
                let items = Rc::clone(&items);
                move |i: usize| {
                    if let Some((symbol, context, _)) = items.get(i) {
                        emit.emit_latest(SymbolSelected {
                            symbol: symbol.clone(),
                            context: Some(context.clone()),
                        });
                        if broadcast == Broadcast::OnSelect {
                            send(i);
                        }
                    }
                }
            };
            let open = {
                let items = Rc::clone(&items);
                move |i: usize| {
                    if let Some((_, context, Some(headline))) = items.get(i) {
                        emit.emit(HeadlineOpened {
                            headline: headline.clone(),
                            context: Some(context.clone()),
                        });
                        if let Ok(context) = Context::try_from(context.clone()) {
                            drop(desk.raise_intent("ViewNews", context).into_inner());
                        }
                    }
                }
            };
            let first_shown = shown
                .iter()
                .find(|(x0, _, _)| *x0 >= 3)
                .or(shown.first())
                .map(|s| s.2);
            let base_speed = p.speed;
            let base_direction = p.direction;
            let (pick_k, select_k, open_k, items_k) = (
                pick.clone(),
                select.clone(),
                open.clone(),
                Rc::clone(&items),
            );
            let typing = look.typing;
            let on_key = move |key: &KeyEvent| {
                let mut look = looking.get();
                let len = items_k.len();
                if look.typing {
                    let query = look.query.get_or_insert_with(String::new);
                    match key.code {
                        KeyCode::Esc => {
                            look.typing = false;
                            look.query = None;
                        }
                        KeyCode::Enter => look.typing = false,
                        KeyCode::Backspace => {
                            query.pop();
                        }
                        KeyCode::Char(c) if key.mods.is_empty() || key.mods == Mods::SHIFT => {
                            query.push(c);
                            let q = query.to_lowercase();
                            let found = items_k.iter().position(|(s, _, h)| {
                                s.to_lowercase().contains(&q)
                                    || h.as_deref().is_some_and(|h| h.to_lowercase().contains(&q))
                            });
                            if let Some(i) = found {
                                look.held = true;
                                look.selected = Some(i);
                                select_k(i);
                            }
                        }
                        _ => return Handled::No,
                    }
                    looking.set(look);
                    return Handled::Yes;
                }
                if !key.mods.is_empty() && key.mods != Mods::SHIFT {
                    return Handled::No;
                }
                let at = look.selected.or(first_shown).unwrap_or(0);
                match key.code {
                    KeyCode::Char(' ') => {
                        look.held = !look.held;
                        if look.held && look.selected.is_none() {
                            look.selected = first_shown;
                        }
                        let state = if look.held { "paused" } else { "running" };
                        emit.emit(TapeChanged {
                            state: state.to_owned(),
                        });
                    }
                    KeyCode::Char('h' | 'l') if len > 0 => {
                        look.held = true;
                        let to = if key.code == KeyCode::Char('h') {
                            (at + len - 1) % len
                        } else {
                            (at + 1) % len
                        };
                        look.selected = Some(to);
                        select_k(to);
                    }
                    KeyCode::Enter if len > 0 => pick_k(at),
                    KeyCode::Char('o') if len > 0 => open_k(at),
                    KeyCode::Char('+' | '=' | '-') => {
                        let now = match look.speed.unwrap_or(base_speed) {
                            Speed::Cells(c) => c,
                            Speed::Items(_) => 8,
                        };
                        let to = if key.code == KeyCode::Char('-') {
                            now.saturating_sub(2).max(1)
                        } else {
                            now.saturating_add(2).min(60)
                        };
                        look.speed = Some(Speed::Cells(to));
                        emit.emit(TapeChanged {
                            state: format!("speed {to}"),
                        });
                    }
                    KeyCode::Char('r') => {
                        look.direction = Some(match look.direction.unwrap_or(base_direction) {
                            Direction::Left => Direction::Right,
                            Direction::Right => Direction::Left,
                        });
                    }
                    KeyCode::Char('/') => {
                        look.typing = true;
                        look.query = Some(String::new());
                    }
                    KeyCode::Char('n' | 'N') if look.query.is_some() && len > 0 => {
                        let q = look.query.clone().unwrap_or_default().to_lowercase();
                        let hit = |i: &usize| {
                            let (s, _, h) = &items_k[*i];
                            s.to_lowercase().contains(&q)
                                || h.as_deref().is_some_and(|h| h.to_lowercase().contains(&q))
                        };
                        let order: Vec<usize> = if key.code == KeyCode::Char('n') {
                            (1..=len).map(|d| (at + d) % len).collect()
                        } else {
                            (1..=len).map(|d| (at + len - d) % len).collect()
                        };
                        if let Some(i) = order.into_iter().find(hit) {
                            look.held = true;
                            look.selected = Some(i);
                            select_k(i);
                        }
                    }
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            let shown = Rc::new(shown);
            let at_x = {
                let shown = Rc::clone(&shown);
                move |mouse: &MouseEvent| {
                    let x = mouse.x.checked_sub(area.x)?;
                    shown
                        .iter()
                        .find(|(a, b, _)| (*a..*b).contains(&x))
                        .map(|s| s.2)
                }
            };
            let at_click = at_x.clone();
            let on_mouse = move |mouse: &MouseEvent| {
                let mut look = looking.get();
                match mouse.kind {
                    MouseKind::Down => {
                        let Some(i) = at_click(mouse) else {
                            return Handled::No;
                        };
                        look.selected = Some(i);
                        pick(i);
                    }
                    MouseKind::Move => {
                        let i = at_x(mouse);
                        if i == look.selected {
                            return Handled::No;
                        }
                        look.selected = i;
                        if let Some(i) = i {
                            select(i);
                        }
                    }
                    MouseKind::ScrollUp | MouseKind::ScrollDown => {
                        let by = f64::from(mouse.repeat.max(1)) * 3.0;
                        look.base += if mouse.kind == MouseKind::ScrollDown {
                            by
                        } else {
                            -by
                        };
                    }
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            let double = {
                let shown = Rc::clone(&shown);
                move |mouse: &MouseEvent| {
                    let Some(x) = mouse.x.checked_sub(area.x) else {
                        return Handled::No;
                    };
                    match shown.iter().find(|(a, b, _)| (*a..*b).contains(&x)) {
                        Some((_, _, i)) => {
                            open(*i);
                            Handled::Yes
                        }
                        None => Handled::No,
                    }
                }
            };
            leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .typing(typing)
                .on_mouse(on_mouse)
                .on_double_click(double)
                .on_hover(move |over| {
                    let mut look = looking.get();
                    look.hovered = over;
                    looking.set(look);
                })
        }
    }
}
