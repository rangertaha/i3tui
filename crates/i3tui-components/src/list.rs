//! List: live rows in Table's format, one field shown. See
//! docs/components/list.md.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::Duration;

use i3tui_kernel::{Callback, Draw, DrawCx, Element, Key, Limits, Size, element};
use i3tui_theme::Variant;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;
use serde_json::{Value, json};

use crate::base::{Common, Shrink, common_options, put, put_fit, width};
use crate::card::Border;
use crate::rows::Feed;

/// One row of a [`List`] built in code.
#[derive(Clone, Debug, PartialEq)]
pub struct ListItem {
    text: String,
    badge: Option<u64>,
    variant: Option<Variant>,
    key: Option<Key>,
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
        }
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

    /// The row in Table's format: its key, `text`, `badge` and `variant`.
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
        row
    }
}

/// The fields a List built from [`ListItem`]s carries.
fn item_schema() -> Value {
    json!({ "columns": [
        { "key": "text", "display": true },
        { "key": "badge", "type": "number" },
        { "key": "variant" },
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

/// A writer the List takes once. Clones share it and are equal only to
/// each other.
#[derive(Clone)]
struct Writer(Rc<RefCell<Option<Box<dyn Write + Send>>>>);

impl PartialEq for Writer {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Live rows you watch, search, act on and move through, one field of
/// each shown. Only the rows in view are drawn.
#[derive(Clone)]
pub struct List {
    props: Props,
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
    multi: bool,
    border: Border,
    events_to: Option<Writer>,
    on_select: Option<Callback<String>>,
    on_pick: Option<Callback<String>>,
    on_choose: Option<Callback<Vec<String>>>,
}

impl List {
    /// Rows built in code.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = ListItem>) -> Self {
        let rows = items.into_iter().enumerate().map(|(i, item)| item.row(i));
        let mut list = Self::feed(Feed::rows(rows));
        list.props.schema = Some(item_schema());
        list
    }

    /// Rows from a feed, in Table's change format.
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
                multi: false,
                border: Border::Auto,
                events_to: None,
                on_select: None,
                on_pick: None,
                on_choose: None,
            },
            common: Common::default(),
        }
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

    /// The place the cursor is on at first, and whenever you change it.
    /// 0 by default.
    #[must_use]
    pub fn selected(mut self, i: usize) -> Self {
        self.props.selected = Some(i);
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

    /// Writes each event as a JSON line, the same as a Table's.
    #[must_use]
    pub fn events_to(mut self, w: impl Write + Send + 'static) -> Self {
        let w: Box<dyn Write + Send> = Box::new(w);
        self.props.events_to = Some(Writer(Rc::new(RefCell::new(Some(w)))));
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

    common_options!();
}

impl From<List> for Element {
    fn from(list: List) -> Self {
        list.common.apply(element(imp::List, list.props))
    }
}

/// One row as drawn.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    number: String,
    checked: Option<bool>,
    text: String,
    /// The text's colour.
    style: Style,
    /// Across the whole row: a tone's ground, a flash or the cursor's.
    ground: Option<Style>,
    badge: String,
    badge_style: Style,
    arrow: Option<(&'static str, Style)>,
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

/// The List's own lines.
#[derive(Clone, Debug, PartialEq)]
struct Frame {
    glyphs: [&'static str; 6],
    lines: Style,
    corners: Style,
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
}

/// Everything a List draws, laid out in one leaf.
#[derive(Clone, Debug, PartialEq)]
struct Body {
    frame: Option<Frame>,
    header: Option<Header>,
    lines: Vec<Option<Line>>,
    /// Where the scrollbar's thumb starts and how long it is, when the
    /// rows don't all fit.
    thumb: Option<(u16, u16)>,
    band: Option<String>,
    numbers: u16,
    looks: Looks,
    size: Size,
}

impl Body {
    fn draw_line(&self, buf: &mut Buffer, row: Rect, line: &Line) {
        if let Some(ground) = line.ground {
            buf.set_style(row, ground);
        }
        if line.cursor {
            put(buf, row, row.x, row.y, "▌", 1, self.looks.bar);
        }
        let y = row.y;
        let mut x = row.x + 1;
        if self.numbers > 0 {
            let pad = self.numbers.saturating_sub(width(&line.number));
            put(
                buf,
                row,
                x + pad,
                y,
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
            x += put(buf, row, x, y, mark, 4, line.style);
        }
        let mut end = row.right();
        if let Some((arrow, style)) = line.arrow {
            end = end.saturating_sub(2);
            put(buf, row, end.saturating_add(slide), y, arrow, 1, style);
        }
        if line.new {
            end = end.saturating_sub(6);
            let at = end.saturating_add(slide);
            put(buf, row, at, y, " new ", 5, self.looks.chip);
        }
        let bw = width(&line.badge);
        if bw > 0 {
            end = end.saturating_sub(bw + 1);
            let at = end.saturating_add(slide);
            put(buf, row, at, y, &line.badge, bw, line.badge_style);
        }
        let room = end.saturating_sub(x).saturating_sub(1);
        if slide > 0 {
            put(buf, row, x, y, &line.text, room, line.style);
        } else {
            put_fit(buf, row, (x, y), &line.text, room, Shrink::End, line.style);
        }
    }
}

impl Draw for Body {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let mut inside = area;
        if let Some(frame) = &self.frame {
            draw_frame(buf, area, frame);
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
            let band = Rect::new(inside.x, y, inside.width, 1);
            buf.set_style(band, self.looks.band);
            put(buf, band, band.x, y, text, band.width, self.looks.muted);
            inside.height -= 1;
        }
        let right = inside.right() - u16::from(self.thumb.is_some());
        let row_w = right.saturating_sub(inside.x);
        for (line, y) in self.lines.iter().zip(inside.y..inside.bottom()) {
            if let Some(line) = line {
                self.draw_line(buf, Rect::new(inside.x, y, row_w, 1), line);
            }
        }
        if let Some((at, len)) = self.thumb {
            let x = inside.right() - 1;
            for (r, y) in (0..inside.height).zip(inside.y..) {
                let (glyph, style) = if r >= at && r < at + len {
                    ("┃", self.looks.thumb)
                } else {
                    ("│", self.looks.track)
                };
                put(buf, inside, x, y, glyph, 1, style);
            }
        }
        if let Some(header) = &self.header {
            let band = Rect::new(inside.x, inside.y, inside.width, 1);
            buf.set_style(band, header.ground);
            let (text, style) = &header.right;
            let rw = width(text);
            let rx = band.right().saturating_sub(rw + 1);
            let mut x = band.x;
            for (piece, style) in &header.left {
                let room = rx.saturating_sub(x).saturating_sub(1);
                x += put_fit(buf, band, (x, band.y), piece, room, Shrink::End, *style);
            }
            if rx > x {
                put(buf, band, rx, band.y, text, rw, *style);
            }
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(self.size)
    }
}

/// Thin lines and bright corners, as look.md draws a fixed container.
fn draw_frame(buf: &mut Buffer, area: Rect, frame: &Frame) {
    let [tl, tr, bl, br, across, down] = frame.glyphs;
    let (left, right) = (area.x, area.right() - 1);
    let (top, bottom) = (area.y, area.bottom() - 1);
    for x in left..=right {
        put(buf, area, x, top, across, 1, frame.lines);
        put(buf, area, x, bottom, across, 1, frame.lines);
    }
    for y in top..=bottom {
        put(buf, area, left, y, down, 1, frame.lines);
        put(buf, area, right, y, down, 1, frame.lines);
    }
    put(buf, area, left, top, tl, 1, frame.corners);
    put(buf, area, right, top, tr, 1, frame.corners);
    put(buf, area, left, bottom, bl, 1, frame.corners);
    put(buf, area, right, bottom, br, 1, frame.corners);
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
    use std::cell::RefCell;
    use std::collections::{HashMap, HashSet};
    use std::rc::Rc;
    use std::time::Duration;

    use i3tui_kernel::{
        Callback, Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind,
        Size, State, Stream, leaf,
    };
    use i3tui_rows::{Model, Row, Tone, number_of, shown};
    use i3tui_theme::{Role, Variant};
    use ratatui_core::style::{Color, Modifier, Style};
    use unicode_segmentation::UnicodeSegmentation;

    use super::{Body, Dir, Frame, Header, Line, Looks, Numbers, Props, Writer, badge_text};
    use crate::base::{Skin, bold, fire, width};
    use crate::card::{Border, Framed};
    use crate::rows::{ListEvent, Order, Sinks, View, Window, emit, use_feed};

    /// How long a row flashes when a trend field moves, or when it's new.
    const FLASH: Duration = Duration::from_millis(800);

    /// How long a new row takes to slide in.
    const SLIDE: Duration = Duration::from_millis(150);

    /// Rows the wheel moves a step.
    const WHEEL: usize = 3;

    /// The most a count before a motion goes to.
    const MOST_COUNT: usize = 10_000_000;

    /// Rows matching a search, in view order.
    struct Found {
        /// What they were found for: the model's change and move counts
        /// and the query.
        stamp: (u64, u64, String),
        keys: Vec<String>,
        places: HashMap<String, usize>,
    }

    /// The rows in the order shown: all of them, or a search's matches.
    enum Shown<'a> {
        All(&'a Model),
        Found(&'a Found),
    }

    impl Order for Shown<'_> {
        fn len(&self) -> usize {
            match self {
                Self::All(model) => model.len(),
                Self::Found(found) => found.keys.len(),
            }
        }

        fn key(&self, place: usize) -> Option<&str> {
            match self {
                Self::All(model) => model.sorted_key(place).map(String::as_str),
                Self::Found(found) => found.keys.get(place).map(String::as_str),
            }
        }

        fn place(&self, key: &str) -> Option<usize> {
            match self {
                Self::All(model) => model.sorted_place(key),
                Self::Found(found) => found.places.get(key).copied(),
            }
        }
    }

    /// The order shown, sorted first.
    fn shown_order<'a>(model: &'a mut Model, found: Option<&'a Found>) -> Shown<'a> {
        model.resort();
        match found {
            Some(found) => Shown::Found(found),
            None => Shown::All(model),
        }
    }

    /// Where the last frame put things, for clicks.
    #[derive(Clone, Copy, Default)]
    struct Placed {
        view: View,
        /// Cells the lines take on each side.
        edge: u16,
        header: bool,
        len: usize,
    }

    /// What a List keeps between frames, shared with its handlers.
    struct Inner {
        win: Window,
        placed: Placed,
        /// A count typed before a motion, the 5 of `5j`.
        count: Option<usize>,
        /// `g` pressed once, waiting for the second.
        g: bool,
        query: String,
        typing: bool,
        found: Option<Found>,
        checked: HashSet<String>,
        /// Rows flashing: which way their trend moved and when.
        flashes: HashMap<String, (bool, Duration)>,
        /// New rows and when they came.
        news: HashMap<String, Duration>,
        /// The sort `s` or the code set, none for the default.
        sort: Option<(String, Dir)>,
        sort_given: Option<(String, Dir)>,
        selected_given: Option<usize>,
        writer: Option<Writer>,
        /// The widest shown text, by the model's change count and field.
        widest: (u64, String, u16),
    }

    impl Inner {
        fn new(p: &Props) -> Self {
            Self {
                win: Window::default(),
                placed: Placed::default(),
                count: None,
                g: false,
                query: String::new(),
                typing: false,
                found: None,
                checked: HashSet::new(),
                flashes: HashMap::new(),
                news: HashMap::new(),
                sort: p.sort.clone(),
                sort_given: p.sort.clone(),
                // So the first frame goes to it.
                selected_given: None,
                writer: None,
                widest: (u64::MAX, String::new(), 0),
            }
        }
    }

    /// Opens the row's hidden fields. Filled in by the property levels
    /// change, for now `Enter` and a click only pick.
    fn open_levels(_row: &str) {}

    /// Filled in by the row actions change.
    fn open_actions() {}

    /// Filled in by the menu change.
    fn open_menu() {}

    /// What the handlers share.
    #[derive(Clone)]
    struct Ctl {
        fed: Rc<RefCell<crate::rows::Fed>>,
        inner: Rc<RefCell<Inner>>,
        sinks: Rc<RefCell<Sinks>>,
        bump: State<u64>,
        on_select: Option<Callback<String>>,
        on_choose: Option<Callback<Vec<String>>>,
        multi: bool,
    }

    impl Ctl {
        fn redraw(&self) {
            self.bump.set(self.bump.get().wrapping_add(1));
        }

        /// How many rows are shown, and the cursor's place.
        fn here(&self) -> (usize, usize) {
            let mut fed = self.fed.borrow_mut();
            let inner = self.inner.borrow();
            let order = shown_order(&mut fed.model, inner.found.as_ref());
            (order.len(), inner.win.at())
        }

        /// Moves the cursor to `place`.
        fn go(&self, place: usize) {
            let moved = {
                let mut fed = self.fed.borrow_mut();
                let mut inner = self.inner.borrow_mut();
                let inner = &mut *inner;
                let order = shown_order(&mut fed.model, inner.found.as_ref());
                inner.win.go(&order, place)
            };
            if let Some(key) = moved {
                fire(self.on_select.as_ref(), key);
            }
            self.redraw();
        }

        /// Sends a pick for the cursor's row, and opens it.
        fn pick(&self) {
            let event = {
                let fed = self.fed.borrow();
                let inner = self.inner.borrow();
                let Some(key) = inner.win.cursor() else {
                    return;
                };
                let Some(row) = fed.model.get(key) else {
                    return;
                };
                ListEvent {
                    event: "pick".to_owned(),
                    row: Some(row.key.clone()),
                    context: row.context.clone(),
                    ..ListEvent::default()
                }
            };
            let key = event.row.clone().unwrap_or_default();
            emit(&self.sinks.borrow(), event);
            open_levels(&key);
        }

        /// Ticks or clears the cursor's row.
        fn choose(&self) {
            let chosen = {
                let mut fed = self.fed.borrow_mut();
                let mut inner = self.inner.borrow_mut();
                let Some(key) = inner.win.cursor().map(ToOwned::to_owned) else {
                    return;
                };
                if !inner.checked.remove(&key) {
                    inner.checked.insert(key);
                }
                let model = &mut fed.model;
                model.resort();
                (0..model.len())
                    .filter_map(|n| model.sorted_key(n))
                    .filter(|key| inner.checked.contains(*key))
                    .cloned()
                    .collect::<Vec<_>>()
            };
            fire(self.on_choose.as_ref(), chosen);
            self.redraw();
        }

        /// `s`: the next field's sort, each field down, then up, then
        /// back to the default.
        fn step_sort(&self) {
            let next = {
                let fed = self.fed.borrow();
                let mut inner = self.inner.borrow_mut();
                let fields: Vec<&str> = fed
                    .model
                    .columns()
                    .iter()
                    .map(|c| c.key.as_str())
                    .filter(|k| *k != "key")
                    .collect();
                let next = match &inner.sort {
                    None => fields.first().map(|f| ((*f).to_owned(), Dir::Desc)),
                    Some((f, Dir::Desc)) => Some((f.clone(), Dir::Asc)),
                    Some((f, Dir::Asc)) => fields
                        .iter()
                        .position(|k| k == f)
                        .and_then(|at| fields.get(at + 1))
                        .map(|f| ((*f).to_owned(), Dir::Desc)),
                };
                inner.sort.clone_from(&next);
                next
            };
            let (path, state) = match next {
                Some((field, dir)) => {
                    let dir = if dir == Dir::Asc { "asc" } else { "desc" };
                    (vec![field], Some(dir.to_owned()))
                }
                None => (Vec::new(), None),
            };
            let event = ListEvent {
                event: "sort".to_owned(),
                path,
                state,
                ..ListEvent::default()
            };
            emit(&self.sinks.borrow(), event);
            self.redraw();
        }

        /// A key while the search line takes typing.
        fn typing(&self, key: &KeyEvent) -> Handled {
            let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
            let mut inner = self.inner.borrow_mut();
            match key.code {
                KeyCode::Esc => {
                    inner.query.clear();
                    inner.typing = false;
                }
                KeyCode::Enter => inner.typing = false,
                KeyCode::Backspace => {
                    let keep = inner
                        .query
                        .grapheme_indices(true)
                        .next_back()
                        .map_or(0, |(at, _)| at);
                    inner.query.truncate(keep);
                    inner.win.fall_back(0);
                }
                KeyCode::Char(c) if plain => {
                    inner.query.push(c);
                    inner.win.fall_back(0);
                }
                KeyCode::Up | KeyCode::Down => {
                    drop(inner);
                    let (_, at) = self.here();
                    self.go(if key.code == KeyCode::Up {
                        at.saturating_sub(1)
                    } else {
                        at + 1
                    });
                    return Handled::Yes;
                }
                _ => return Handled::No,
            }
            drop(inner);
            self.redraw();
            Handled::Yes
        }

        fn key(&self, key: &KeyEvent) -> Handled {
            if self.inner.borrow().typing {
                return self.typing(key);
            }
            let none = key.mods.is_empty();
            let plain = none || key.mods == Mods::SHIFT;
            let ctrl = key.mods == Mods::CTRL;
            let (count, gg) = {
                let mut inner = self.inner.borrow_mut();
                if let KeyCode::Char(d @ '0'..='9') = key.code
                    && none
                    && (d != '0' || inner.count.is_some())
                {
                    let digit = usize::from(d as u8 - b'0');
                    let count = inner.count.unwrap_or(0) * 10 + digit;
                    inner.count = Some(count.min(MOST_COUNT));
                    return Handled::Yes;
                }
                let count = inner.count.take();
                let g = key.code == KeyCode::Char('g') && none;
                let gg = g && inner.g;
                inner.g = g && !gg;
                if inner.g {
                    // The count waits for the second `g`.
                    inner.count = count;
                    return Handled::Yes;
                }
                (count, gg)
            };
            let (n, at) = self.here();
            let last = n.saturating_sub(1);
            let times = count.unwrap_or(1);
            let page = self.inner.borrow().win.lines.max(1);
            let half = (page / 2).max(1);
            let to = match key.code {
                _ if gg => Some(count.map_or(0, |c| c.saturating_sub(1))),
                KeyCode::Char('G') if plain => Some(count.map_or(last, |c| c.saturating_sub(1))),
                KeyCode::Char('j') | KeyCode::Down if none => Some(at.saturating_add(times)),
                KeyCode::Char('k') | KeyCode::Up if none => Some(at.saturating_sub(times)),
                KeyCode::Char('d') if ctrl => Some(at.saturating_add(half * times)),
                KeyCode::Char('u') if ctrl => Some(at.saturating_sub(half * times)),
                KeyCode::PageDown if none => Some(at.saturating_add(page * times)),
                KeyCode::PageUp if none => Some(at.saturating_sub(page * times)),
                KeyCode::Home if none => Some(0),
                KeyCode::End if none => Some(last),
                _ => None,
            };
            if let Some(place) = to {
                if n > 0 {
                    self.go(place.min(last));
                }
                return Handled::Yes;
            }
            let searching = !self.inner.borrow().query.is_empty();
            match key.code {
                KeyCode::Char('/') if plain => {
                    let mut inner = self.inner.borrow_mut();
                    inner.query.clear();
                    inner.typing = true;
                    drop(inner);
                    self.redraw();
                }
                KeyCode::Char('n') if none && searching && n > 0 => {
                    self.go(if at >= last { 0 } else { at + 1 });
                }
                KeyCode::Char('N') if plain && searching && n > 0 => {
                    self.go(if at == 0 { last } else { at - 1 });
                }
                KeyCode::Esc if none && searching => {
                    self.inner.borrow_mut().query.clear();
                    self.redraw();
                }
                KeyCode::Char('s') if none => self.step_sort(),
                KeyCode::Char(' ') if none && self.multi && n > 0 => self.choose(),
                KeyCode::Enter if none && n > 0 => self.pick(),
                KeyCode::Char('a') if none => open_actions(),
                KeyCode::Char('m') if none => open_menu(),
                _ => return Handled::No,
            }
            Handled::Yes
        }

        fn click(&self, mouse: &MouseEvent) -> Handled {
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let placed = self.inner.borrow().placed;
            let top = mouse.area.y.saturating_add(placed.edge);
            let Some(line) = mouse.y.checked_sub(top) else {
                return Handled::Yes;
            };
            if placed.header && line == 0 {
                return Handled::Yes;
            }
            if let Some(row) = placed.view.row(usize::from(line), placed.len) {
                self.go(row);
                self.pick();
            }
            Handled::Yes
        }

        fn wheel(&self, mouse: &MouseEvent) -> Handled {
            let rows = usize::from(mouse.repeat.max(1)) * WHEEL;
            let (n, at) = self.here();
            if n == 0 {
                return Handled::No;
            }
            match mouse.kind {
                MouseKind::ScrollDown => self.go((at + rows).min(n - 1)),
                MouseKind::ScrollUp => self.go(at.saturating_sub(rows)),
                _ => return Handled::No,
            }
            Handled::Yes
        }
    }

    /// `a` with `part` percent of `b` mixed in. A colour that isn't RGB
    /// stays as it is.
    fn mix(a: Color, b: Color, part: u16) -> Color {
        let (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) = (a, b) else {
            return a;
        };
        let blend = |x: u8, y: u8| {
            let v = (u16::from(x) * (100 - part) + u16::from(y) * part) / 100;
            u8::try_from(v).unwrap_or(u8::MAX)
        };
        Color::Rgb(blend(r1, r2), blend(g1, g2), blend(b1, b2))
    }

    /// A tone's text and ground.
    fn tone_styles(skin: &Skin, tone: Tone, red_up: bool) -> (Style, Option<Style>) {
        if skin.look.plain {
            let text = if tone == Tone::Alert {
                bold()
            } else {
                Style::new()
            };
            return (text, None);
        }
        let c = skin.theme().tone(tone, red_up);
        let mut text = Style::from(c.text);
        if c.bold {
            text = text.add_modifier(Modifier::BOLD);
        }
        (text, c.ground.map(Style::from))
    }

    /// The tone a row is drawn in, and the arrow its trend gives it.
    fn row_tone(
        model: &Model,
        row: &Row,
        alerts: &HashMap<&str, &str>,
        field: Option<&str>,
    ) -> (Option<Tone>, Option<bool>) {
        let trend = model
            .columns()
            .iter()
            .filter(|c| c.trend)
            .find_map(|c| model.tick_of(&row.key, &c.key));
        let alert = alerts.get(row.key.as_str()).map(|level| match *level {
            "error" => Tone::Alert,
            "warn" => Tone::Warn,
            _ => Tone::Info,
        });
        let sign = || {
            model.columns().iter().filter(|c| c.sign).find_map(|c| {
                let n = number_of(row.cells.get(&c.key)?)?;
                if n > 0.0 {
                    Some(Tone::Up)
                } else if n < 0.0 {
                    Some(Tone::Down)
                } else {
                    None
                }
            })
        };
        let tone = row
            .highlight
            .or(alert)
            .or(trend.map(|up| if up { Tone::Up } else { Tone::Down }))
            .or_else(sign)
            .or_else(|| field.and_then(|f| model.column(f)?.tone));
        (tone, trend)
    }

    /// A field's value as one row shows it: an object or a list as its
    /// count.
    fn row_text(value: Option<&serde_json::Value>) -> String {
        match value {
            Some(serde_json::Value::Object(o)) => format!("{{{}}}", o.len()),
            Some(serde_json::Value::Array(a)) => format!("[{}]", a.len()),
            other => shown(other),
        }
    }

    /// Whether any of `row`'s fields reads `query`, in lower case.
    fn matches(row: &Row, query: &str) -> bool {
        row.cells
            .values()
            .any(|v| shown(Some(v)).to_lowercase().contains(query))
    }

    pub(super) struct List;

    impl Component for List {
        type Props = Props;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let fed = use_feed(cx, &p.feed, p.schema.as_ref(), Stream::default());
            let inner = cx
                .use_ref(|| Rc::new(RefCell::new(Inner::new(p))))
                .borrow()
                .clone();
            let sinks = cx
                .use_ref(|| Rc::new(RefCell::new(Sinks::default())))
                .borrow()
                .clone();
            let bump = cx.use_state(|| 0u64);
            let framed = cx.use_context::<Framed>().is_some_and(|f| f.0);
            let area = cx.use_area();
            let focused = cx.use_focus().has();
            let now = cx.now();

            {
                let mut sinks = sinks.borrow_mut();
                sinks.on_pick.clone_from(&p.on_pick);
                let mut st = inner.borrow_mut();
                if st.writer != p.events_to {
                    st.writer.clone_from(&p.events_to);
                    if let Some(w) = &p.events_to {
                        *sinks.events_to.borrow_mut() = w.0.borrow_mut().take();
                    }
                }
            }

            let mut guard = fed.borrow_mut();
            let model = &mut guard.model;
            let mut guard_inner = inner.borrow_mut();
            let st = &mut *guard_inner;
            let red_up = model.red_up;

            // The sort: the code's or the person's, else newest first.
            if st.sort_given != p.sort {
                st.sort_given.clone_from(&p.sort);
                st.sort.clone_from(&p.sort);
            }
            let want = match &st.sort {
                Some((field, dir)) => Some((field.clone(), *dir == Dir::Asc)),
                None => model.time_field().map(|t| (t.to_owned(), false)),
            };
            model.set_sort(want.as_ref().map(|(f, up)| (f.as_str(), *up)));
            model.resort();

            // What's new and what moved, since the last frame.
            let marks = !p.new_for.is_zero();
            for key in model.new_keys() {
                if marks {
                    st.news.insert(key, now);
                }
            }
            for (key, _, up) in model.take_ticks() {
                st.flashes.insert(key, (up, now));
            }
            st.flashes
                .retain(|key, (_, at)| now.saturating_sub(*at) < FLASH && model.has_row(key));
            let new_for = p.new_for;
            st.news
                .retain(|key, at| now.saturating_sub(*at) < new_for && model.has_row(key));

            // The search's matches, found again only when rows or the
            // query changed.
            if st.query.is_empty() {
                st.found = None;
            } else {
                let stamp = (model.generation, model.moves(), st.query.clone());
                if st.found.as_ref().map(|f| &f.stamp) != Some(&stamp) {
                    let query = st.query.to_lowercase();
                    let keys: Vec<String> = (0..model.len())
                        .filter_map(|n| model.sorted_row(n))
                        .filter(|row| matches(row, &query))
                        .map(|row| row.key.clone())
                        .collect();
                    let places = keys
                        .iter()
                        .enumerate()
                        .map(|(at, key)| (key.clone(), at))
                        .collect();
                    st.found = Some(Found {
                        stamp,
                        keys,
                        places,
                    });
                }
            }

            let field = p
                .show
                .clone()
                .or_else(|| model.display_field().map(ToOwned::to_owned));
            let total = model.len();

            // Geometry.
            let border = match p.border {
                Border::Auto if framed => Border::None,
                b => b,
            };
            let glyphs = border.glyphs();
            let edge = u16::from(glyphs.is_some());
            let band = u16::from(p.multi);
            let height = usize::from(area.height.saturating_sub(edge * 2 + band));
            let header = focused && height >= 2;

            let order = shown_order(model, st.found.as_ref());
            if st.selected_given != p.selected {
                st.selected_given = p.selected;
                if let Some(i) = p.selected {
                    st.win.go(&order, i);
                }
            }
            let view = st.win.settle(&order, height, usize::from(header));
            let n = order.len();
            st.placed = Placed {
                view,
                edge,
                header,
                len: n,
            };

            // The rows in view.
            let alerts: HashMap<&str, &str> = model
                .alerts
                .iter()
                .filter_map(|a| Some((a.row.as_deref()?, a.level.as_str())))
                .collect();
            let digits = if p.numbers == Numbers::Off {
                0
            } else {
                u16::try_from(n.max(1).to_string().len()).unwrap_or(0)
            };
            let still = skin.look.still;
            let chosen = skin.chosen();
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
                let cursor = r == view.cursor;
                let variant = row
                    .cells
                    .get("variant")
                    .and_then(serde_json::Value::as_str)
                    .and_then(Variant::named);
                let (tone, trend) = row_tone(model, row, &alerts, field.as_deref());
                let (mut style, mut ground) = match tone {
                    Some(tone) => tone_styles(&skin, tone, red_up),
                    None => (
                        variant.map_or_else(|| skin.text(), |v| skin.ink(skin.variant(v))),
                        None,
                    ),
                };
                if cursor {
                    let coloured = tone.is_some() || variant.is_some();
                    style = match style.fg.filter(|_| coloured) {
                        Some(fg) => chosen.fg(fg),
                        None => chosen,
                    };
                    ground = Some(chosen);
                }
                let came = st.news.get(&row.key).copied();
                let age = came.map(|at| now.saturating_sub(at));
                if !skin.look.plain {
                    if let Some(&(up, _)) = st.flashes.get(&row.key) {
                        let (fg, bg) = skin.theme().flash(up, red_up);
                        let flash = Style::from(fg).patch(Style::from(bg));
                        style = flash;
                        ground = Some(flash);
                    } else if age.is_some_and(|a| a < FLASH) {
                        let colour = tone.map_or_else(
                            || skin.role(Role::New),
                            |t| skin.theme().tone(t, red_up).text.colour(),
                        );
                        let flash = Style::new()
                            .bg(mix(colour, Color::Black, 50))
                            .fg(skin.role(Role::Text));
                        style = flash;
                        ground = Some(flash);
                    }
                }
                let slide = match age {
                    Some(a) if !still && a < SLIDE => {
                        let left = 1.0 - a.as_secs_f64() / SLIDE.as_secs_f64();
                        // Whole cells, inside the row.
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let cells = (left * left * f64::from(row_w)).round() as u16;
                        cells.min(row_w)
                    }
                    _ => 0,
                };
                let number = match p.numbers {
                    Numbers::Off => String::new(),
                    Numbers::On => (r + 1).to_string(),
                    Numbers::Relative if cursor => (r + 1).to_string(),
                    Numbers::Relative => r.abs_diff(view.cursor).to_string(),
                };
                let badge = row
                    .cells
                    .get("badge")
                    .and_then(number_of)
                    .filter(|b| *b >= 1.0)
                    .map(|b| {
                        // A count, cut to a whole one.
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let b = b as u64;
                        badge_text(b, variant)
                    })
                    .unwrap_or_default();
                let badge_colour = match variant {
                    None | Some(Variant::Primary | Variant::Secondary) => skin.shade(),
                    Some(v) => skin.variant(v),
                };
                let arrow = trend.map(|up| {
                    let tone = if up { Tone::Up } else { Tone::Down };
                    let glyph = if up { "▲" } else { "▼" };
                    let (style, _) = tone_styles(&skin, tone, red_up);
                    (glyph, style)
                });
                lines.push(Some(Line {
                    number,
                    checked: p.multi.then(|| st.checked.contains(&row.key)),
                    text: row_text(field.as_deref().and_then(|f| row.cells.get(f))),
                    style,
                    ground,
                    badge,
                    badge_style: skin.block(badge_colour),
                    arrow,
                    new: came.is_some(),
                    slide,
                    cursor,
                }));
            }

            // The header: the title, or the search, and the count.
            let header = header.then(|| {
                let left = if st.typing || !st.query.is_empty() {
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

            let thumb = (n > height && height > 0).then(|| {
                let len = (height * height / n).max(1);
                let top = usize::try_from(view.top.max(0)).unwrap_or(0);
                let at = (top * height).div_ceil(n).min(height - len);
                (
                    u16::try_from(at).unwrap_or(0),
                    u16::try_from(len).unwrap_or(1),
                )
            });

            let frame = glyphs.map(|glyphs| {
                let ground = skin.role(Role::Ground);
                let line = if focused {
                    skin.role(Role::Focused)
                } else {
                    mix(skin.role(Role::Unfocused), ground, 60)
                };
                Frame {
                    glyphs,
                    lines: skin.ink(line),
                    corners: skin.ink(mix(line, Color::Rgb(255, 255, 255), 50)),
                }
            });

            let tally = p.multi.then(|| {
                let count = st.checked.iter().filter(|k| model.has_row(k)).count();
                format!(" {count} chosen")
            });

            // As wide as its widest text, measured again only when rows change.
            let field_key = field.clone().unwrap_or_default();
            if st.widest.0 != model.generation || st.widest.1 != field_key {
                let widest = (0..model.len())
                    .filter_map(|i| model.sorted_row(i))
                    .map(|row| width(&row_text(row.cells.get(&field_key))))
                    .max()
                    .unwrap_or(0);
                st.widest = (model.generation, field_key, widest);
            }
            let chrome = 2 + edge * 2 + if digits > 0 { digits + 1 } else { 0 } + 8;
            let check = if p.multi { 4 } else { 0 };
            let size = Size {
                width: st.widest.2.saturating_add(chrome + check),
                height: u16::try_from(total)
                    .unwrap_or(u16::MAX)
                    .saturating_add(edge * 2 + band),
            };

            // Ticks only while something moves or fades.
            let sliding = !still && st.news.values().any(|at| now.saturating_sub(*at) < SLIDE);
            let flashing = !st.flashes.is_empty()
                || st.news.values().any(|at| now.saturating_sub(*at) < FLASH);
            let every = if sliding {
                Duration::from_millis(33)
            } else if flashing {
                Duration::from_millis(100)
            } else {
                Duration::from_millis(500)
            };
            let moving = sliding || flashing || !st.news.is_empty();
            let focusable = total > 0;
            drop(guard_inner);
            drop(guard);
            let _ = cx.use_tick_when(every, moving);

            let body = Body {
                frame,
                header,
                lines,
                thumb,
                band: tally,
                numbers: digits,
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
                },
                size,
            };

            let ctl = Ctl {
                fed,
                inner,
                sinks,
                bump,
                on_select: p.on_select.clone(),
                on_choose: p.on_choose.clone(),
                multi: p.multi,
            };
            let (keys, clicks, wheel) = (ctl.clone(), ctl.clone(), ctl);
            leaf(body)
                .focusable(focusable)
                .on_key(move |key: &KeyEvent| keys.key(key))
                .on_click(move |mouse: &MouseEvent| clicks.click(mouse))
                .on_mouse(move |mouse: &MouseEvent| wheel.wheel(mouse))
        }
    }
}
