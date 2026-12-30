//! List: live rows in `StreamTable`'s format, one field shown. See
//! docs/components/list.md.

use std::io::Write;
use std::time::Duration;

use i3tui_fdc3::Channel;
use i3tui_kernel::{
    Callback, Canvas, Draw, DrawCx, Element, Key, Limits, MouseEvent, PartId, Size, element,
};
use i3tui_theme::Variant;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;
use serde_json::{Value, json};

use crate::base::{Common, Outline, Shrink, common_options, write, write_fit};
use crate::card::Border;
use crate::rows::{Feed, ListEvent, Writer, on_channel};
use i3tui_kernel::KeyAction;
use i3tui_text::cells::width;

/// One row of a [`List`] built in code.
#[derive(Clone, Debug, PartialEq)]
pub struct ListItem {
    text: String,
    badge: Option<u64>,
    variant: Option<Variant>,
    key: Option<Key>,
    marks: Vec<usize>,
    detail: Option<String>,
    chip: Option<(String, Variant)>,
}

impl ListItem {
    /// A row saying `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            badge: None,
            variant: None,
            key: None,
            marks: Vec::new(),
            detail: None,
            chip: None,
        }
    }

    /// A word before its text on `variant`'s colour: a state, `running`
    /// or `failed`. Every chip in a list is as wide as the widest.
    #[must_use]
    pub fn chip(mut self, word: impl Into<String>, variant: Variant) -> Self {
        self.chip = Some((word.into(), variant));
        self
    }

    /// A word or two at the right, muted: where the row is from, what
    /// kind it is. Half the row at most, cut short past that.
    #[must_use]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The characters of its text at these places (counted from 0, in
    /// characters) drawn in the accent, bold: the letters a search
    /// matched, as every finder marks them.
    #[must_use]
    pub fn marked(mut self, places: impl IntoIterator<Item = usize>) -> Self {
        self.marks = places.into_iter().collect();
        self
    }

    /// A count at the right. 0 shows none.
    #[must_use]
    pub fn badge(mut self, n: u64) -> Self {
        self.badge = Some(n);
        self
    }

    /// Its text's colour, and its badge's colour and letter.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = Some(variant);
        self
    }

    /// Keeps the cursor and its check on it when rows come, go or are
    /// sorted. Its index by default.
    #[must_use]
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The row in `StreamTable`'s format: its key, `text`, `badge` and `variant`.
    fn row(&self, i: usize) -> Value {
        let key = match &self.key {
            Some(Key::Str(key)) => json!(key),
            Some(Key::Int(n)) => json!(n),
            None => json!(i),
        };
        let mut row = json!({ "key": key, "text": self.text });
        if let Some(n) = self.badge {
            row["badge"] = json!(n);
        }
        if let Some(v) = self.variant {
            row["variant"] = json!(v.name());
        }
        if !self.marks.is_empty() {
            row["marks"] = json!(self.marks);
        }
        if let Some(detail) = &self.detail {
            row["detail"] = json!(detail);
        }
        if let Some((word, variant)) = &self.chip {
            row["chip"] = json!(word);
            row["chip_variant"] = json!(variant.name());
        }
        row
    }
}

/// The fields a List built from [`ListItem`]s carries.
fn item_schema() -> Value {
    json!({ "columns": [
        { "key": "text", "display": true },
        { "key": "badge", "type": "number" },
        { "key": "variant" },
        { "key": "marks" },
        { "key": "detail" },
        { "key": "chip" },
        { "key": "chip_variant" },
    ] })
}

/// Which way a sort goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    /// Least first.
    Asc,
    /// Most first.
    Desc,
}

/// Row numbers at the left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Numbers {
    /// None.
    #[default]
    Off,
    /// Each row's place, from 1.
    On,
    /// How far each row is from the cursor, the cursor's row its place.
    Relative,
}

/// Live rows you watch, search, act on and move through, one field of
/// each shown. Only the rows in view are drawn.
#[derive(Clone)]
pub struct List {
    props: Props,
    channel: Option<Channel>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    feed: Feed,
    /// Applied before the feed, for rows built in code.
    schema: Option<Value>,
    title: Option<String>,
    show: Option<String>,
    sort: Option<(String, Dir)>,
    numbers: Numbers,
    new_for: Duration,
    selected: Option<usize>,
    unlit: bool,
    from_bottom: bool,
    multi: bool,
    border: Border,
    keep: Option<usize>,
    events_to: Option<Writer>,
    /// Its id, for its config section.
    id: Option<String>,
    on_event: Option<Callback<ListEvent>>,
    on_select: Option<Callback<String>>,
    on_pick: Option<Callback<String>>,
    on_choose: Option<Callback<Vec<String>>>,
}

impl List {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the row below"),
        KeyAction::new("prev", &["k", "Up"], "the row above"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new("page-up", &["PageUp", "Ctrl-b"], "a page up"),
        KeyAction::new("first", &["Home", "g g"], "the first row"),
        KeyAction::new("last", &["End", "G"], "the last row"),
        KeyAction::new("top", &["H"], "the top row in view"),
        KeyAction::new("middle", &["M"], "the middle row in view"),
        KeyAction::new("bottom", &["L"], "the bottom row in view"),
        KeyAction::new("centre", &["z z"], "scroll the row to the middle"),
        KeyAction::new("to-top", &["z t"], "scroll the row to the top"),
        KeyAction::new("to-bottom", &["z b"], "scroll the row to the bottom"),
        KeyAction::new("visual", &["v"], "choose the rows from here as you move"),
        KeyAction::new("yank", &["y"], "in visual mode, copy the rows chosen"),
        KeyAction::new("copy-row", &["y y"], "copy the row"),
        KeyAction::new("count", &["1-9"], "a count before a move"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("next-match", &["n"], "the next match, searching"),
        KeyAction::new("prev-match", &["N"], "the match before, searching"),
        KeyAction::new("clear", &["Esc"], "clear the search or the filter"),
        KeyAction::new("sort", &["s"], "the next sort"),
        KeyAction::new("pick", &["Enter"], "pick the row, or open its level"),
        KeyAction::new("back", &["h", "Esc"], "back out of an open level"),
        KeyAction::new("choose", &["Space"], "tick the row, when several can be"),
        KeyAction::new("actions", &["a"], "the row's actions"),
        KeyAction::new("menu", &["m"], "the menu"),
    ];

    /// Rows built in code.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = ListItem>) -> Self {
        let rows = items.into_iter().enumerate().map(|(i, item)| item.row(i));
        let mut list = Self::feed(Feed::rows(rows));
        list.props.schema = Some(item_schema());
        list
    }

    /// Rows from a feed, in `StreamTable`'s change format.
    #[must_use]
    pub fn feed(feed: Feed) -> Self {
        Self {
            props: Props {
                feed,
                schema: None,
                title: None,
                show: None,
                sort: None,
                numbers: Numbers::Off,
                new_for: Duration::from_secs(4),
                selected: None,
                unlit: false,
                from_bottom: false,
                multi: false,
                border: Border::Auto,
                keep: None,
                events_to: None,
                id: None,
                on_event: None,
                on_select: None,
                on_pick: None,
                on_choose: None,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// Rows from the runtime's source `name`, as `[sources]` in the app
    /// config sets it up: `market`, or `market/news` for its lines on one
    /// topic. Each event goes back down to it, and a badge in the corner
    /// says how it's doing.
    #[must_use]
    pub fn source(mut self, name: impl Into<String>) -> Self {
        self.props.feed = Feed::source(name);
        self
    }

    /// The schema, in `StreamTable`'s format, applied before the feed's rows.
    /// Rows from code without one take their fields as its columns.
    #[must_use]
    pub fn schema(mut self, schema: Value) -> Self {
        self.props.schema = Some(schema);
        self
    }

    /// The title in the header.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// The field each row shows. The schema's `display` field, else the
    /// first that isn't the key, by default.
    #[must_use]
    pub fn show(mut self, field: &str) -> Self {
        self.props.show = Some(field.to_owned());
        self
    }

    /// Sorts by `field`, shown or not. By time, newest first, when rows
    /// have one, else as they came, by default.
    #[must_use]
    pub fn sort_by(mut self, field: &str, dir: Dir) -> Self {
        self.props.sort = Some((field.to_owned(), dir));
        self
    }

    /// Row numbers at the left. Off by default.
    #[must_use]
    pub fn numbers(mut self, numbers: Numbers) -> Self {
        self.props.numbers = numbers;
        self
    }

    /// How long a new row shows its `new` tag. 4 s by default, and
    /// `Duration::ZERO` turns it off.
    #[must_use]
    pub fn new_for(mut self, time: Duration) -> Self {
        self.props.new_for = time;
        self
    }

    /// Its rows run up from the bottom: the first on the last line, the
    /// next above it, as a finder lists its matches over its prompt. Up and
    /// `k` go to the next row, Down and `j` to the one before. The heading
    /// band stays on top. Down from the top unless set.
    #[must_use]
    pub fn from_bottom(mut self, on: bool) -> Self {
        self.props.from_bottom = on;
        self
    }

    /// The place the cursor is on once there are rows, and whenever you
    /// change it. 0 by default.
    #[must_use]
    pub fn selected(mut self, i: usize) -> Self {
        self.props.selected = Some(i);
        self
    }

    /// Lights no row: the cursor's place is kept, but not shown, as a
    /// command line's completions before one is moved onto.
    #[must_use]
    pub const fn unlit(mut self, on: bool) -> Self {
        self.props.unlit = on;
        self
    }

    /// Keeps only the newest `most` rows (at most
    /// [`i3tui_rows::MOST_KEPT`]), for a feed that runs on: once a
    /// sixteenth more have come, the oldest go together, so the screen
    /// keeps up. The oldest are those first sent; a row sent again keeps
    /// its age. Without it every row is kept, and rows past
    /// [`i3tui_rows::MOST_ROWS`] are refused, as a table of live keys
    /// (orders, positions) wants.
    #[must_use]
    pub fn keep_last(mut self, most: usize) -> Self {
        self.props.keep = Some(most);
        self
    }

    /// A checkbox before every row, ticked with `Space`, and a count of
    /// what's chosen under them.
    #[must_use]
    pub fn multi(mut self, multi: bool) -> Self {
        self.props.multi = multi;
        self
    }

    /// No border. The same as `.border(Border::None)`.
    #[must_use]
    pub fn flush(mut self, flush: bool) -> Self {
        self.props.border = if flush { Border::None } else { Border::Auto };
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Writes each event as a JSON line, the same as a `StreamTable`'s.
    #[must_use]
    pub fn events_to(mut self, w: impl Write + Send + 'static) -> Self {
        self.props.events_to = Some(Writer::new(w));
        self
    }

    /// Called with every event, the same ones [`List::events_to`] writes.
    #[must_use]
    pub fn on_event(mut self, f: impl Fn(&ListEvent) + 'static) -> Self {
        self.props.on_event = Some(Callback::new(move |e: ListEvent| f(&e)));
        self
    }

    /// Called with the key of the row the cursor moved to.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.props.on_select = Some(Callback::new(move |key: String| f(&key)));
        self
    }

    /// Called with the key of the row `Enter` or a click picked.
    #[must_use]
    pub fn on_pick(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.props.on_pick = Some(Callback::new(move |key: String| f(&key)));
        self
    }

    /// Called with every chosen row's key, in order, when a check changes.
    #[must_use]
    pub fn on_choose(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.props.on_choose = Some(Callback::new(f));
        self
    }

    /// The FDC3 channel a picked row's context goes out on, and a context
    /// on it moves the cursor to the row about the same thing.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    common_options!(own events);
}

impl From<List> for Element {
    fn from(mut list: List) -> Self {
        // Its id is the contract's, given with the other shared options.
        list.props.id.clone_from(&list.common.id);
        let el = on_channel(element(imp::List, list.props), list.channel);
        list.common.apply(el)
    }
}

/// One row as drawn.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    /// The row it is, counted through what's listed, for its part.
    row: usize,
    number: String,
    checked: Option<bool>,
    text: String,
    /// The text's colour.
    style: Style,
    /// The characters of the text marked, by their place.
    marks: Vec<usize>,
    /// Across the whole row: a tone's ground, a flash or the cursor's.
    ground: Option<Style>,
    badge: String,
    badge_style: Style,
    /// Muted at the right, before the badge.
    detail: String,
    /// A word before the text, on its colour.
    chip: Option<(String, Style)>,
    arrow: Option<(&'static str, Style)>,
    /// A toggle's `on` or `off`, so the state reads without colour.
    word: Option<(&'static str, Style)>,
    new: bool,
    /// Cells the row's content is pushed right, sliding in.
    slide: u16,
    cursor: bool,
}

/// The heading band over the first line, while the List has focus.
#[derive(Clone, Debug, PartialEq)]
struct Header {
    left: Vec<(String, Style)>,
    right: (String, Style),
    ground: Style,
}

/// Styles every row shares.
#[derive(Clone, Debug, PartialEq)]
struct Looks {
    bar: Style,
    number: Style,
    chip: Style,
    track: Style,
    thumb: Style,
    band: Style,
    muted: Style,
    /// A marked character's.
    mark: Style,
}

/// Everything a List draws, laid out in one leaf.
#[derive(Clone, Debug, PartialEq)]
struct Body {
    frame: Option<Outline>,
    header: Option<Header>,
    lines: Vec<Option<Line>>,
    /// Where the scrollbar's thumb starts and how long it is, when the
    /// rows don't all fit.
    thumb: Option<(u16, u16)>,
    band: Option<String>,
    numbers: u16,
    /// How wide the widest chip is: none, 0.
    chips: u16,
    /// The cells the rows keep while levels are open over them.
    collapsed: Option<u16>,
    /// The rows run up from the bottom.
    from_bottom: bool,
    looks: Looks,
    size: Size,
}

impl Body {
    /// The line the `at`th of the lines goes on, inside `inside`: down
    /// from the top, or with the rows from the bottom, up from the last
    /// line, a heading band kept on top.
    fn line_y(&self, inside: Rect, at: usize) -> Option<u16> {
        let at = u16::try_from(at).ok()?;
        if at >= inside.height {
            return None;
        }
        if !self.from_bottom {
            return Some(inside.y + at);
        }
        let banded = self.header.is_some();
        if banded && at == 0 {
            return Some(inside.y);
        }
        let from_end = at - u16::from(banded);
        Some(inside.bottom() - 1 - from_end)
    }

    /// A row behind open levels: its colour and, with room, its text,
    /// nothing else.
    fn draw_collapsed(c: &mut Canvas<'_>, line: &Line) {
        let row = c.area();
        if let Some(ground) = line.ground {
            c.style(row, ground);
        }
        if row.width <= 1 {
            if line.ground.is_none() {
                write(c, (row.x, row.y), "▍", 1, line.style);
            }
            return;
        }
        let room = row.width.saturating_sub(2);
        write_fit(
            c,
            (row.x + 1, row.y),
            &line.text,
            room,
            Shrink::End,
            line.style,
        );
    }

    fn draw_line(&self, c: &mut Canvas<'_>, line: &Line) {
        let row = c.area();
        if let Some(ground) = line.ground {
            c.style(row, ground);
        }
        if line.cursor {
            write(c, (row.x, row.y), "▌", 1, self.looks.bar);
        }
        let y = row.y;
        let mut x = row.x + 1;
        if self.numbers > 0 {
            let pad = self.numbers.saturating_sub(width(&line.number).get());
            write(
                c,
                (x + pad, y),
                &line.number,
                self.numbers,
                self.looks.number,
            );
            x = x.saturating_add(self.numbers + 1);
        }
        let slide = line.slide;
        x = x.saturating_add(slide);
        if let Some(checked) = line.checked {
            let mark = if checked { "[x] " } else { "[ ] " };
            x += write(c, (x, y), mark, 4, line.style);
        }
        if self.chips > 0 {
            // Every row past the chips' column, one with none too.
            if let Some((word, style)) = &line.chip {
                let pad = " ".repeat(usize::from(self.chips.saturating_sub(width(word).get())));
                write(c, (x, y), &format!(" {word}{pad} "), self.chips + 2, *style);
            }
            x = x.saturating_add(self.chips + 3);
        }
        let mut end = row.right();
        if let Some((arrow, style)) = line.arrow {
            end = end.saturating_sub(2);
            write(c, (end.saturating_add(slide), y), arrow, 1, style);
        }
        if let Some((word, style)) = line.word {
            let ww = width(word).get();
            end = end.saturating_sub(ww + 1);
            write(c, (end.saturating_add(slide), y), word, ww, style);
        }
        if line.new {
            end = end.saturating_sub(6);
            let at = end.saturating_add(slide);
            write(c, (at, y), " new ", 5, self.looks.chip);
        }
        let bw = width(&line.badge).get();
        if bw > 0 {
            end = end.saturating_sub(bw + 1);
            let at = end.saturating_add(slide);
            write(c, (at, y), &line.badge, bw, line.badge_style);
        }
        // Half the row at most, cut short past that, so the text keeps
        // room of its own; none where it's cut to under three cells.
        let whole = width(&line.detail).get();
        let dw = whole.min(end.saturating_sub(x) / 2);
        if dw > 0 && (dw == whole || dw >= 3) {
            end = end.saturating_sub(dw + 1);
            let at = end.saturating_add(slide);
            // On the cursor's row, in its colours: muted wouldn't read there.
            let style = if line.cursor {
                line.style
            } else {
                self.looks.muted
            };
            write_fit(c, (at, y), &line.detail, dw, Shrink::End, style);
        }
        let room = end.saturating_sub(x).saturating_sub(1);
        if slide > 0 {
            write(c, (x, y), &line.text, room, line.style);
        } else {
            write_fit(c, (x, y), &line.text, room, Shrink::End, line.style);
        }
        self.mark(c, line, (x, y), room);
    }

    /// The text's marked characters, over what was written from `at` in
    /// `room` cells: none past the room, nor under a `…` that cut it.
    fn mark(&self, c: &mut Canvas<'_>, line: &Line, (x, y): (u16, u16), room: u16) {
        if line.marks.is_empty() {
            return;
        }
        let cut = width(&line.text).get() > room;
        let last = if cut { room.saturating_sub(1) } else { room };
        let mut at = 0u16;
        for (i, ch) in line.text.chars().enumerate() {
            let wide = width(ch.encode_utf8(&mut [0; 4])).get();
            if at.saturating_add(wide) > last {
                break;
            }
            if line.marks.contains(&i) {
                c.style(Rect::new(x + at, y, wide, 1), self.looks.mark);
            }
            at += wide;
        }
    }
}

/// A row of a List or a `StreamTable`, by its place in what's listed.
pub(crate) const ROW: &str = "row";
/// The heading band over a List's or a `StreamTable`'s first line.
pub(crate) const HEADER: PartId = PartId::named("header");

/// `key` as a List with its rows run up from the bottom takes it: up is
/// the next row, down the one before. After a `z`, its `t` and `b`.
fn upside_down(key: &i3tui_kernel::KeyEvent, after_z: bool) -> i3tui_kernel::KeyEvent {
    use i3tui_kernel::{KeyCode, KeyEvent, Mods};
    let ctrl = key.mods == Mods::CTRL;
    let code = match key.code {
        KeyCode::Up => KeyCode::Down,
        KeyCode::Down => KeyCode::Up,
        KeyCode::PageUp => KeyCode::PageDown,
        KeyCode::PageDown => KeyCode::PageUp,
        KeyCode::Char('k') => KeyCode::Char('j'),
        KeyCode::Char('j') => KeyCode::Char('k'),
        KeyCode::Char('H') => KeyCode::Char('L'),
        KeyCode::Char('L') => KeyCode::Char('H'),
        KeyCode::Char('d') if ctrl => KeyCode::Char('u'),
        KeyCode::Char('u') if ctrl => KeyCode::Char('d'),
        KeyCode::Char('f') if ctrl => KeyCode::Char('b'),
        KeyCode::Char('b') if ctrl => KeyCode::Char('f'),
        KeyCode::Char('t') if after_z => KeyCode::Char('b'),
        KeyCode::Char('b') if after_z => KeyCode::Char('t'),
        other => other,
    };
    KeyEvent { code, ..*key }
}

/// What a click on a List or a `StreamTable` landed on.
pub(crate) enum RowHit {
    /// The heading band.
    Header,
    /// A row, by its place in what's listed.
    Row(usize),
}

/// The row or the heading a click on a List or a `StreamTable` landed on.
pub(crate) fn row_hit(mouse: &MouseEvent) -> Option<RowHit> {
    let part = mouse.hit?.part;
    if part == HEADER {
        return Some(RowHit::Header);
    }
    if part.name != ROW {
        return None;
    }
    usize::try_from(part.index).ok().map(RowHit::Row)
}

impl Body {
    /// Names each row drawn a part, and the heading over the first.
    fn name_parts(&self, c: &mut Canvas<'_>) {
        let mut inside = c.area();
        if self.frame.is_some() {
            inside = Rect::new(
                1,
                1,
                inside.width.saturating_sub(2),
                inside.height.saturating_sub(2),
            );
        }
        if self.band.is_some() {
            inside.height = inside.height.saturating_sub(1);
        }
        let thumb = self.thumb.filter(|_| self.collapsed.is_none());
        let across = match self.collapsed {
            Some(cells) => cells.min(inside.width),
            None => inside.width - u16::from(thumb.is_some() && inside.width > 0),
        };
        for (at, line) in self.lines.iter().enumerate() {
            let Some(y) = self.line_y(inside, at) else {
                break;
            };
            let row = Rect::new(inside.x, y, across, 1);
            if at == 0 && self.header.is_some() {
                let _ = c.part(HEADER, row);
            } else if let Some(line) = line {
                let index = u32::try_from(line.row).unwrap_or(u32::MAX);
                let _ = c.part(PartId::new(ROW, index), row);
            }
        }
    }
}

impl Draw for Body {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        self.name_parts(c);
        let area = c.area();
        if area.is_empty() {
            return;
        }
        let mut inside = area;
        if let Some(frame) = &self.frame {
            frame.draw(c);
            inside = Rect::new(
                area.x + 1,
                area.y + 1,
                area.width.saturating_sub(2),
                area.height.saturating_sub(2),
            );
        }
        if inside.is_empty() {
            return;
        }
        if let Some(text) = &self.band {
            let y = inside.bottom() - 1;
            let mut band = c.within(Rect::new(inside.x, y, inside.width, 1));
            let room = band.area().width;
            band.style(band.area(), self.looks.band);
            write(&mut band, (0, 0), text, room, self.looks.muted);
            inside.height -= 1;
        }
        let thumb = self.thumb.filter(|_| self.collapsed.is_none());
        let right = inside.right() - u16::from(thumb.is_some());
        let row_w = right.saturating_sub(inside.x);
        for (at, line) in self.lines.iter().enumerate() {
            let Some(y) = self.line_y(inside, at) else {
                break;
            };
            let Some(line) = line else {
                continue;
            };
            match self.collapsed {
                Some(cells) => {
                    let row = Rect::new(inside.x, y, cells.min(inside.width), 1);
                    Self::draw_collapsed(&mut c.within(row), line);
                }
                None => self.draw_line(&mut c.within(Rect::new(inside.x, y, row_w, 1)), line),
            }
        }
        if let Some((at, len)) = thumb {
            let mut bar = c.within(Rect::new(inside.right() - 1, inside.y, 1, inside.height));
            // Run up from the bottom, the rows' scrollbar does too.
            let at = if self.from_bottom {
                inside.height.saturating_sub(at + len)
            } else {
                at
            };
            for r in 0..inside.height {
                let (glyph, style) = if r >= at && r < at + len {
                    ("┃", self.looks.thumb)
                } else {
                    ("│", self.looks.track)
                };
                write(&mut bar, (0, r), glyph, 1, style);
            }
        }
        if let Some(header) = &self.header {
            let across = self.collapsed.map_or(inside.width, |c| c.min(inside.width));
            let mut band = c.within(Rect::new(inside.x, inside.y, across, 1));
            let wide = band.area().width;
            // The band covers the top row, so none of its text shows
            // between the title and the count.
            let blank = " ".repeat(usize::from(wide));
            band.text(
                (0, 0),
                &i3tui_text::cells::CellStr::new(&blank),
                header.ground,
            );
            let (text, style) = &header.right;
            let rw = width(text).get();
            let rx = wide.saturating_sub(rw + 1);
            let mut x = 0;
            for (piece, style) in &header.left {
                let room = rx.saturating_sub(x).saturating_sub(1);
                x += write_fit(&mut band, (x, 0), piece, room, Shrink::End, *style);
            }
            if rx > x {
                write(&mut band, (rx, 0), text, rw, *style);
            }
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(self.size)
    }
}

/// The badge as drawn, ` E:3 `, or nothing.
fn badge_text(n: u64, variant: Option<Variant>) -> String {
    if n == 0 {
        return String::new();
    }
    let letter = match variant {
        Some(Variant::Success) => Some('S'),
        Some(Variant::Danger) => Some('E'),
        Some(Variant::Warning) => Some('W'),
        Some(Variant::Info) => Some('I'),
        _ => None,
    };
    match letter {
        Some(letter) => format!(" {letter}:{n} "),
        None => format!(" {n} "),
    }
}

mod imp {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyEvent, MouseButton, MouseEvent, MouseKind, Size, Stack,
        Stream, leaf,
    };
    use i3tui_rows::num::Finite;
    use i3tui_rows::{ActionState, Model, Row, Tone, number_of, value_at};
    use i3tui_theme::{Role, Variant};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Modifier, Style};
    use serde_json::Value;

    use super::{Body, Dir, Header, Line, Looks, Numbers, Props, badge_text};
    use crate::base::{Outline, Skin, bold, fire};
    use crate::card::Border;
    use crate::rows::{
        Actions, Ctl, Does, FLASH, Filter, Found, Host, Kept, Levels, Order, Placed, Tab, Taps,
        Times, Took, Widths, Wiring, alert_tone, facts, field_text, fields, find, flash, name_of,
        next_new_for, next_numbers, numbers_word, path_text, render_levels, settle, shown_order,
        sign_tone, slide_in, text_tone, trend_tone, use_rows,
    };
    use crate::sourced::with_badge;
    use i3tui_text::cells::width;

    /// Rows the wheel moves a step, in a level.
    const WHEEL: usize = 3;

    /// How soon a second press on the same cell makes a double click, as
    /// the kernel counts it.
    const DOUBLE_CLICK: Duration = Duration::from_millis(500);

    /// What only a List keeps between frames.
    struct Own {
        /// The field `d` shows on the rows, over the code's.
        show: Option<Vec<String>>,
        show_given: Option<String>,
        /// The field each row shows, as of the last frame, as a path.
        shown: Vec<String>,
        /// A row's hidden fields, open over the rows.
        levels: Levels,
        /// The cell and time of the press that opened the levels, so the
        /// second press of a double click doesn't land on them.
        pressed: Option<(u16, u16, Instant)>,
        widest: Widths,
        /// The row numbers and the `new` tag's time the menu set, over
        /// the code's, which are kept to see when the code changes them.
        numbers: Numbers,
        numbers_given: Numbers,
        new_for: Duration,
        new_for_given: Duration,
    }

    impl Own {
        fn new(p: &Props) -> Self {
            Self {
                show: None,
                show_given: p.show.clone(),
                shown: Vec::new(),
                levels: Levels::default(),
                pressed: None,
                widest: Widths::default(),
                numbers: p.numbers,
                numbers_given: p.numbers,
                new_for: p.new_for,
                new_for_given: p.new_for,
            }
        }
    }

    impl Host for Own {
        const TABS: &'static [Tab] = &[Tab::Sort, Tab::View, Tab::Sources];

        fn order<'a>(
            &'a self,
            found: Option<&'a Found>,
            model: &'a mut Model,
        ) -> Box<dyn Order + 'a> {
            Box::new(shown_order(model, found))
        }

        fn key(ctl: &Ctl<Self>, key: &KeyEvent) -> Option<Handled> {
            let open = ctl.kept.borrow().own.levels.is_open();
            if open {
                Some(ctl.levels_key(key))
            } else {
                ctl.two_keys(key)
            }
        }

        fn sort(ctl: &Ctl<Self>) {
            ctl.step_sort();
        }

        fn picked(ctl: &Ctl<Self>, key: &str) {
            let fed = ctl.fed.borrow();
            let mut kept = ctl.kept.borrow_mut();
            let own = &mut kept.own;
            own.levels.open(&fed.model, key, &own.shown);
        }

        fn title(kept: &Kept<Self>, row: &Row) -> String {
            field_text(value_at(row, &kept.own.shown), "")
        }

        fn menu_row(ctl: &Ctl<Self>, tab: Tab, at: usize, _shift: Option<bool>) {
            if tab != Tab::View {
                return;
            }
            let all = fields(&ctl.fed.borrow().model);
            let own = &mut ctl.kept.borrow_mut().own;
            match at {
                0 => {
                    let now = match own.shown.as_slice() {
                        [one] => all.iter().position(|f| f.0 == *one),
                        _ => None,
                    };
                    let next = now.map_or(0, |n| (n + 1) % all.len().max(1));
                    if let Some((key, _)) = all.into_iter().nth(next) {
                        own.show = Some(vec![key]);
                    }
                }
                1 => own.numbers = next_numbers(own.numbers),
                _ => own.new_for = next_new_for(own.new_for),
            }
        }

        fn field_view(kept: &mut Kept<Self>, does: &Does, path: &[String], value: &Value) {
            match does {
                Does::Filter => {
                    let nested = matches!(value, Value::Object(_) | Value::Array(_));
                    kept.filter = Some(Filter {
                        path: path.to_vec(),
                        value: (!nested).then(|| value.clone()),
                        any_of: Vec::new(),
                        between: None,
                    });
                    kept.win.fall_back(0);
                }
                Does::Show => kept.own.show = Some(path.to_vec()),
                Does::Open => {
                    kept.own.levels.open_path(path);
                }
                Does::Copy | Does::Sort | Does::Edit | Does::Schema(_) => {}
            }
        }
    }

    impl Ctl<Own> {
        /// `s`: the next field's sort, each field down, then up, then back
        /// to the default.
        fn step_sort(&self) {
            let next = {
                let fed = self.fed.borrow();
                let mut kept = self.kept.borrow_mut();
                let fields: Vec<String> = fields(&fed.model).into_iter().map(|f| f.0).collect();
                let next = match &kept.sort {
                    None => fields.first().map(|f| (vec![f.clone()], Dir::Desc)),
                    Some((f, Dir::Desc)) => Some((f.clone(), Dir::Asc)),
                    Some((f, Dir::Asc)) => fields
                        .iter()
                        .position(|k| f.len() == 1 && f.first() == Some(k))
                        .and_then(|at| fields.get(at + 1))
                        .map(|f| (vec![f.clone()], Dir::Desc)),
                };
                kept.sort.clone_from(&next);
                next
            };
            self.sorted(next);
        }

        /// `a`, or Enter on a leaf, in a level: the actions on the field
        /// under its cursor, beside it.
        fn field_actions(&self) {
            let actions = {
                let fed = self.fed.borrow();
                let kept = self.kept.borrow();
                let levels = &kept.own.levels;
                let (Some(row), Some(here)) = (levels.row(), levels.here(&fed.model)) else {
                    return;
                };
                let inside = kept.placed.inside;
                let at = here.spot.map_or(inside, |spot| {
                    Rect::new(
                        inside.x.saturating_add(spot.x),
                        inside.y.saturating_add(spot.y),
                        spot.width,
                        1,
                    )
                });
                let at = crate::layer::from_corner(at, kept.placed.screen);
                Actions::field(&fed.model, row, here.path, here.value, here.title, at)
            };
            self.show_actions(actions);
        }

        /// A key while a row's levels are open.
        fn levels_key(&self, key: &KeyEvent) -> Handled {
            let took = self.kept.borrow_mut().own.levels.key(key);
            match took {
                Took::No => Handled::No,
                Took::Yes => {
                    self.redraw();
                    Handled::Yes
                }
                Took::Actions => {
                    self.field_actions();
                    Handled::Yes
                }
            }
        }

        fn click(&self, mouse: &MouseEvent) -> Handled {
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let Some(hit) = super::row_hit(mouse) else {
                return Handled::Yes;
            };
            let super::RowHit::Row(row) = hit else {
                // The headings' right-click is the menu.
                if mouse.button == MouseButton::Right {
                    self.open_menu();
                }
                return Handled::Yes;
            };
            {
                self.go(row);
                if mouse.button == MouseButton::Right {
                    self.row_actions();
                } else {
                    self.pick();
                    let mut kept = self.kept.borrow_mut();
                    let own = &mut kept.own;
                    own.pressed = own
                        .levels
                        .is_open()
                        .then(|| (mouse.x, mouse.y, Instant::now()));
                }
            }
            Handled::Yes
        }

        /// A click on the levels. Past them, on the List's own rows, it's a
        /// click on the List.
        fn stage_click(&self, mouse: &MouseEvent) -> Handled {
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            // The levels aren't a Tab stop of their own, so a click on them
            // focuses the List's rows.
            self.focus.request();
            let (Some(x), Some(y)) = (
                mouse.x.checked_sub(mouse.area.x),
                mouse.y.checked_sub(mouse.area.y),
            ) else {
                return Handled::Yes;
            };
            let (rows, past) = {
                let kept = self.kept.borrow();
                let levels = &kept.own.levels;
                let past = !levels.is_open() || x < levels.base().unwrap_or(0);
                (kept.placed.rows, past)
            };
            // The second press of a double click on a row is for neither
            // the levels the first one opened under it, nor the row again.
            let pressed = self.kept.borrow_mut().own.pressed.take();
            if pressed.is_some_and(|(px, py, at)| {
                (px, py) == (mouse.x, mouse.y) && at.elapsed() <= DOUBLE_CLICK
            }) {
                return Handled::Yes;
            }
            // Once they've closed, a level still sliding out takes none.
            if past {
                let area = Rect::new(
                    mouse.area.x.saturating_sub(rows.x),
                    mouse.area.y.saturating_sub(rows.y),
                    0,
                    0,
                );
                return self.click(&MouseEvent { area, ..*mouse });
            }
            if mouse.button == MouseButton::Right {
                // A right-click opens the actions on the field it's on.
                if self.kept.borrow_mut().own.levels.point(x, y) {
                    self.redraw();
                    self.field_actions();
                }
                return Handled::Yes;
            }
            self.kept.borrow_mut().own.levels.click(x, y);
            self.redraw();
            Handled::Yes
        }

        /// The wheel on the levels moves the open level's cursor, and on
        /// the List's own rows, the List's.
        fn stage_wheel(&self, mouse: &MouseEvent) -> Handled {
            let down = match mouse.kind {
                MouseKind::ScrollDown => true,
                MouseKind::ScrollUp => false,
                _ => return Handled::No,
            };
            let x = mouse.x.saturating_sub(mouse.area.x);
            let past = {
                let levels = &self.kept.borrow().own.levels;
                !levels.is_open() || x < levels.base().unwrap_or(0)
            };
            if past {
                return self.wheel(mouse);
            }
            let rows = usize::from(mouse.repeat.max(1)) * WHEEL;
            self.kept.borrow_mut().own.levels.wheel(down, rows);
            self.redraw();
            Handled::Yes
        }
    }

    /// The tones a row is drawn in, and the arrow its trend gives it.
    struct Tones {
        /// The one that gives the whole row a ground: its highlight, an
        /// alert on it, or a toggle's state. table.md's colour code gives a
        /// ground to nothing else.
        ground: Option<Tone>,
        /// The one its text takes: the ground's, else a trend's last move,
        /// the sign, or the shown field's tone.
        text: Option<Tone>,
        trend: Option<bool>,
    }

    fn row_tone(
        model: &Model,
        row: &Row,
        alerts: &HashMap<&str, &str>,
        field: Option<&str>,
        toggle: Option<bool>,
    ) -> Tones {
        let trend = model
            .columns()
            .iter()
            .filter(|c| c.trend)
            .find_map(|c| model.tick_of(&row.key, &c.key));
        let alert = alerts.get(row.key.as_str()).map(|level| alert_tone(level));
        let sign = || {
            model
                .columns()
                .iter()
                .filter(|c| c.sign)
                .find_map(|c| sign_tone(row.cells.get(&c.key)?))
        };
        let ground = row.highlight.or(alert).or(toggle.map(trend_tone));
        let column = || field.and_then(|f| model.column(f)?.tone);
        let text = ground.or_else(|| text_tone(trend, sign, column));
        Tones {
            ground,
            text,
            trend,
        }
    }

    /// Whether the row is on or off under the schema's first toggle it's
    /// offered, which the whole row shows.
    fn toggle_on(model: &Model, row: &Row) -> Option<bool> {
        if model.left_out.actions {
            return None;
        }
        let toggle = model
            .actions
            .iter()
            .find(|a| matches!(a.state, ActionState::Toggle { .. }) && a.offered(row))?;
        Some(toggle.state_of(row)? == "on")
    }

    pub(super) struct List;

    impl Component for List {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::List::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let zone = skin.zone;
            // The row a host set, or the app's.
            let selected = crate::base::use_follow_remote(cx, &p.selected, |v| {
                crate::base::remote_index(v).map(Some)
            })
            .get();
            let wiring = Wiring {
                feed: &p.feed,
                id: p.id.as_deref(),
                schema: p.schema.as_ref(),
                keep: p.keep,
                buffer: Stream::default(),
                taps: &Taps::default(),
                events_to: p.events_to.as_ref(),
                on_event: p.on_event.as_ref(),
                on_pick: p.on_pick.as_ref(),
            };
            let frame = use_rows(cx, &wiring, p.sort.as_ref(), || Own::new(p));
            let fed_by = frame.feed.clone();
            let (area, focused, now) = (frame.area, frame.focus.shown(), frame.now);

            let mut guard = frame.fed.borrow_mut();
            let fed_now = &mut *guard;
            let mut guard_kept = frame.kept.borrow_mut();
            let st = &mut *guard_kept;
            let model = &mut fed_now.model;
            let red_up = model.red_up;

            // The sort: the code's or the person's, else newest first.
            st.sort_given(p.sort.as_ref());
            st.sort_model(model, true);

            // The menu's numbers and `new` time, until the code sets its own.
            let own = &mut st.own;
            if own.numbers_given != p.numbers {
                own.numbers_given = p.numbers;
                own.numbers = p.numbers;
            }
            if own.new_for_given != p.new_for {
                own.new_for_given = p.new_for;
                own.new_for = p.new_for;
            }
            let (numbers, new_for) = (own.numbers, own.new_for);

            // What's new and what moved, since the last frame.
            st.mark(model, now, new_for);

            // The rows that changed since the last frame, the only ones
            // searched and measured again.
            let touched = model.take_touched();
            let times = Times::of(model, zone);
            find(model, st, &touched, &times);

            // The field shown: `d`'s, else the code's, else the schema's.
            let own = &mut st.own;
            if own.show_given != p.show {
                own.show_given.clone_from(&p.show);
                own.show = None;
            }
            let path: Vec<String> = own.show.clone().unwrap_or_else(|| {
                p.show
                    .clone()
                    .or_else(|| model.display_field().map(ToOwned::to_owned))
                    .into_iter()
                    .collect()
            });
            own.shown.clone_from(&path);
            let total = model.len();

            // Geometry.
            let border = match p.border {
                Border::Auto if frame.framed => Border::None,
                b => b,
            };
            let glyphs = border.glyphs();
            let edge = u16::from(glyphs.is_some());
            let band = u16::from(p.multi);
            let height = usize::from(area.height.saturating_sub(edge * 2 + band));
            let header = focused && height >= 2;

            let (view, n, moved) = settle(st, model, selected, height, usize::from(header));
            let scroll = u16::from(n > height && height > 0);
            let inside = Rect::new(
                area.x + edge,
                area.y + edge,
                area.width.saturating_sub(edge * 2),
                area.height.saturating_sub(edge * 2),
            );
            st.placed = Placed {
                view,
                rows: Rect::new(
                    edge,
                    edge,
                    area.width.saturating_sub(edge * 2 + scroll),
                    u16::try_from(height).unwrap_or(u16::MAX),
                ),
                screen: area,
                inside,
            };

            // The levels over the rows, read again. If the cursor went to
            // another row, they show that row.
            let cursor = st.win.cursor().map(ToOwned::to_owned);
            let own = &mut st.own;
            own.levels.refresh(model, &own.shown, now);
            let other = cursor.filter(|key| own.levels.row().is_some_and(|row| row != *key));
            if let Some(key) = other {
                own.levels.follow(model, &key, &own.shown);
            }
            let stage = own.levels.stage(&skin, inside, model, numbers, red_up);
            let collapsed = own.levels.collapsed();

            // The rows in view.
            let alerts: HashMap<&str, &str> = model
                .alerts
                .iter()
                .filter_map(|a| Some((a.row.as_deref()?, a.level.as_str())))
                .collect();
            let digits = if numbers == Numbers::Off {
                0
            } else {
                width(&n.max(1).to_string()).get()
            };
            let still = skin.look.still;
            let chosen = skin.cursor();
            let row_w = area.width.saturating_sub(edge * 2 + 1);
            let mut lines = Vec::with_capacity(height);
            for line in 0..height {
                let Some(r) = view.row(line, n) else {
                    lines.push(None);
                    continue;
                };
                let row = match &st.found {
                    Some(found) => found.keys.get(r).and_then(|key| model.get(key)),
                    None => model.sorted_row(r),
                };
                let Some(row) = row else {
                    lines.push(None);
                    continue;
                };
                let cursor = r == view.cursor && !p.unlit;
                let variant = row
                    .cells
                    .get("variant")
                    .and_then(serde_json::Value::as_str)
                    .and_then(Variant::named);
                let toggle = toggle_on(model, row);
                let Tones {
                    ground: grounded,
                    text: tone,
                    trend,
                } = row_tone(model, row, &alerts, crate::rows::own_field(&path), toggle);
                let (mut style, mut ground) = match tone {
                    Some(tone) => {
                        let (text, ground) = skin.tone(tone, red_up);
                        (text, ground.filter(|_| grounded.is_some()))
                    }
                    None => (
                        variant.map_or_else(|| skin.text(), |v| skin.ink(skin.variant(v))),
                        None,
                    ),
                };
                if toggle == Some(false) && tone == Some(Tone::Down) {
                    // Off is a red row with muted text.
                    style = skin.muted();
                }
                let word = toggle.map(|on| {
                    if on {
                        ("on", skin.tone(Tone::Up, red_up).0)
                    } else {
                        ("off", skin.muted())
                    }
                });
                let came = st.news.get(&row.key).copied();
                let age = came.map(|at| now.saturating_sub(at));
                let flashed = match st.flashes.row(&row.key) {
                    Some(up) => flash(&skin, Some(up), tone, red_up),
                    None if age.is_some_and(|a| a < FLASH) => flash(&skin, None, tone, red_up),
                    None => None,
                };
                if let Some(flashed) = flashed {
                    style = flashed;
                    ground = Some(flashed);
                }
                // The cursor's ground wins over a flash, which keeps only
                // its text colour, as table.md says.
                if cursor {
                    let coloured = tone.is_some() || variant.is_some() || flashed.is_some();
                    style = match style.fg.filter(|_| coloured) {
                        Some(fg) => chosen.fg(fg),
                        None => chosen,
                    };
                    ground = Some(chosen);
                }
                let slide = match age {
                    Some(a) if !still => slide_in(a, row_w),
                    _ => 0,
                };
                let number = match numbers {
                    Numbers::Off => String::new(),
                    Numbers::On => (r + 1).to_string(),
                    Numbers::Relative if cursor => (r + 1).to_string(),
                    Numbers::Relative => r.abs_diff(view.cursor).to_string(),
                };
                let badge = row
                    .cells
                    .get("badge")
                    .and_then(number_of)
                    .filter(|b| *b >= Finite::ONE)
                    // A count, cut to a whole one.
                    .map(|b| badge_text(b.to_u64(), variant))
                    .unwrap_or_default();
                let badge_colour = match variant {
                    None | Some(Variant::Primary | Variant::Secondary) => skin.shade(),
                    Some(v) => skin.variant(v),
                };
                let arrow = trend.map(|up| {
                    let tone = trend_tone(up);
                    let glyph = if up { "▲" } else { "▼" };
                    let (style, _) = skin.tone(tone, red_up);
                    (glyph, style)
                });
                lines.push(Some(Line {
                    row: r,
                    number,
                    checked: (p.multi || st.visual.is_some())
                        .then(|| st.checked.contains(&row.key)),
                    text: path_text(row, &path, &times, ""),
                    style,
                    marks: row
                        .cells
                        .get("marks")
                        .and_then(Value::as_array)
                        .map(|places| {
                            places
                                .iter()
                                .filter_map(Value::as_u64)
                                .filter_map(|n| usize::try_from(n).ok())
                                .collect()
                        })
                        .unwrap_or_default(),
                    ground,
                    badge,
                    badge_style: skin.block(badge_colour),
                    chip: row.cells.get("chip").and_then(Value::as_str).map(|word| {
                        let colour = row
                            .cells
                            .get("chip_variant")
                            .and_then(Value::as_str)
                            .and_then(Variant::named)
                            .map_or_else(|| skin.shade(), |v| skin.variant(v));
                        (word.to_owned(), skin.block(colour))
                    }),
                    detail: row
                        .cells
                        .get("detail")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    arrow,
                    word,
                    new: came.is_some(),
                    slide,
                    cursor,
                }));
            }

            // Its search is typed into: letters go in as typed.
            let typing = st.typing;
            let choosing = st.visual.is_some() && !typing;
            // The header: the title, or the search, and the count.
            let header = header.then(|| {
                let mut left = if st.typing || !st.query.is_empty() {
                    let mut left = vec![
                        (" / ".to_owned(), skin.muted()),
                        (st.query.clone(), skin.text()),
                    ];
                    if st.typing {
                        left.push(("▏".to_owned(), skin.ink(skin.glow())));
                    }
                    left
                } else {
                    let title = p.title.clone().or_else(|| model.title.clone());
                    let style = skin.ink(skin.role(Role::Title)).patch(bold());
                    vec![(format!(" {}", title.unwrap_or_default()), style)]
                };
                if let Some(filter) = &st.filter {
                    left.push(("  only ".to_owned(), skin.muted()));
                    left.push((filter.text(), skin.text()));
                }
                let count = match &st.found {
                    Some(found) => format!("{}/{total}", found.keys.len()),
                    None => total.to_string(),
                };
                Header {
                    left,
                    right: (count, skin.muted()),
                    ground: if skin.look.plain {
                        Style::new().add_modifier(Modifier::REVERSED)
                    } else {
                        skin.ground(skin.band())
                    },
                }
            });

            let top = usize::try_from(view.top.max(0)).unwrap_or(0);
            let thumb = crate::reading::thumb(n, top, height).map(|(at, len)| {
                (
                    u16::try_from(at).unwrap_or(0),
                    u16::try_from(len).unwrap_or(1),
                )
            });

            let outline = glyphs.map(|glyphs| {
                if focused {
                    Outline::focused(&skin, glyphs)
                } else {
                    Outline::container(&skin, glyphs, skin.role(Role::Unfocused))
                }
            });

            let tally = p.multi.then(|| {
                let count = st.checked.iter().filter(|k| model.has_row(k)).count();
                format!(" {count} chosen")
            });

            // As wide as its widest text.
            let widest = st
                .own
                .widest
                .of(model, std::slice::from_ref(&path), &touched, &times)
                .first()
                .copied()
                .unwrap_or(0);
            let chrome = 2 + edge * 2 + if digits > 0 { digits + 1 } else { 0 } + 8;
            let check = if p.multi { 4 } else { 0 };
            let size = Size {
                width: widest.saturating_add(chrome + check),
                height: u16::try_from(total)
                    .unwrap_or(u16::MAX)
                    .saturating_add(edge * 2 + band),
            };

            // Ticks only while something moves or fades.
            let (every, moving) = st.pace(now, still);
            let actions = st.actions.as_ref().map(|a| a.shown(area));
            let view_rows = {
                let shown_new = if new_for.is_zero() {
                    "off".to_owned()
                } else {
                    format!("{} s", new_for.as_secs_f64())
                };
                vec![
                    ("Shown field".to_owned(), name_of(model, &st.own.shown)),
                    ("Row numbers".to_owned(), numbers_word(numbers).to_owned()),
                    ("New tag for".to_owned(), shown_new),
                ]
            };
            let menu = st
                .menu
                .as_ref()
                .map(|menu| menu.shown(&facts(st, fed_now, &frame.feed, true, view_rows), area));
            let focusable = total > 0;
            drop(guard_kept);
            drop(guard);
            let _ = cx.use_tick_when(every, moving);
            if let Some(key) = moved {
                fire(p.on_select.as_ref(), key);
            }

            let chips = lines
                .iter()
                .flatten()
                .filter_map(|line| line.chip.as_ref())
                .map(|(word, _)| width(word).get())
                .max()
                .unwrap_or(0);
            let body = Body {
                frame: outline,
                header,
                lines,
                thumb,
                band: tally,
                numbers: digits,
                chips,
                collapsed,
                from_bottom: p.from_bottom,
                looks: Looks {
                    bar: skin.ink(skin.glow()),
                    number: skin.muted(),
                    chip: skin.block(skin.glow()),
                    track: skin.ink(skin.role(Role::Unfocused)),
                    thumb: skin.ink(skin.glow()),
                    band: if skin.look.plain {
                        Style::new()
                    } else {
                        skin.ground(skin.band())
                    },
                    muted: skin.muted(),
                    mark: skin.ink(skin.glow()).patch(crate::base::bold()),
                },
                size,
            };

            let ctl = frame.ctl(p.on_select.as_ref(), p.on_choose.as_ref(), p.multi);
            let (panel, menu) = ctl.panels(actions, menu);
            let (keys, clicks, wheel) = (ctl.clone(), ctl.clone(), ctl.clone());
            let (stage_clicks, stage_wheel) = (ctl.clone(), ctl);
            let levels = render_levels(
                cx,
                inside,
                stage,
                move |mouse: &MouseEvent| stage_clicks.stage_click(mouse),
                move |mouse: &MouseEvent| stage_wheel.stage_wheel(mouse),
            );
            let pastes = keys.clone();
            let from_bottom = p.from_bottom;
            let rows = leaf(body)
                .focusable(focusable)
                .typing(typing)
                .key_mode(choosing.then_some(i3tui_kernel::KeyMode::Visual))
                .on_paste(move |text: &str| pastes.paste(text))
                .on_key(move |key: &KeyEvent| {
                    // Typed, or in what's open over the rows, a key is
                    // itself.
                    let (rows, after_z) = {
                        let kept = keys.kept.borrow();
                        let over = kept.typing || kept.actions.is_some() || kept.menu.is_some();
                        let rows = !over && !kept.own.levels.is_open();
                        (rows, kept.before == Some('z'))
                    };
                    if from_bottom && rows {
                        keys.key(&super::upside_down(key, after_z))
                    } else {
                        keys.key(key)
                    }
                })
                .on_click(move |mouse: &MouseEvent| clicks.click(mouse))
                .on_mouse(move |mouse: &MouseEvent| wheel.wheel(mouse));
            let list = Element::from(
                Stack::new()
                    .child(rows)
                    .child(levels)
                    .child(panel)
                    .child(menu),
            );
            with_badge(cx, list, &fed_by, Some(p.border))
        }
    }
}
