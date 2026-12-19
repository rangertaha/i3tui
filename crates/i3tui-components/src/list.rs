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

use crate::base::{Common, Outline, Shrink, common_options, put, put_fit, width};
use crate::card::Border;
use crate::rows::{Feed, ListEvent};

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
    on_event: Option<Callback<ListEvent>>,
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
                on_event: None,
                on_select: None,
                on_pick: None,
                on_choose: None,
            },
            common: Common::default(),
        }
    }

    /// The schema, in Table's format, applied before the feed's rows.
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

    /// The place the cursor is on once there are rows, and whenever you
    /// change it. 0 by default.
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
    /// The cells the rows keep while levels are open over them.
    collapsed: Option<u16>,
    looks: Looks,
    size: Size,
}

impl Body {
    /// A row behind open levels: its colour and, with room, its text,
    /// nothing else.
    fn draw_collapsed(buf: &mut Buffer, row: Rect, line: &Line) {
        if let Some(ground) = line.ground {
            buf.set_style(row, ground);
        }
        if row.width <= 1 {
            if line.ground.is_none() {
                put(buf, row, row.x, row.y, "▍", 1, line.style);
            }
            return;
        }
        let room = row.width.saturating_sub(2);
        put_fit(
            buf,
            row,
            (row.x + 1, row.y),
            &line.text,
            room,
            Shrink::End,
            line.style,
        );
    }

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
        if let Some((word, style)) = line.word {
            let ww = width(word);
            end = end.saturating_sub(ww + 1);
            put(buf, row, end.saturating_add(slide), y, word, ww, style);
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
            frame.draw(buf, area);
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
        let thumb = self.thumb.filter(|_| self.collapsed.is_none());
        let right = inside.right() - u16::from(thumb.is_some());
        let row_w = right.saturating_sub(inside.x);
        for (line, y) in self.lines.iter().zip(inside.y..inside.bottom()) {
            let Some(line) = line else {
                continue;
            };
            match self.collapsed {
                Some(cells) => {
                    let row = Rect::new(inside.x, y, cells.min(inside.width), 1);
                    Self::draw_collapsed(buf, row, line);
                }
                None => self.draw_line(buf, Rect::new(inside.x, y, row_w, 1), line),
            }
        }
        if let Some((at, len)) = thumb {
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
            let across = self.collapsed.map_or(inside.width, |c| c.min(inside.width));
            let band = Rect::new(inside.x, inside.y, across, 1);
            // The band covers the top row, so none of its text shows
            // between the title and the count.
            let blank = " ".repeat(usize::from(band.width));
            buf.set_string(band.x, band.y, blank, header.ground);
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
    use std::collections::{BTreeMap, HashMap, HashSet};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use i3tui_kernel::{
        Callback, Component, Cx, Element, Focus, Handled, KeyCode, KeyEvent, Mods, MouseButton,
        MouseEvent, MouseKind, Size, Stack, State, Stream, leaf,
    };
    use i3tui_rows::{ActionState, Model, Row, Tone, Touched, number_of, shown, value_at};
    use i3tui_theme::{Role, Variant};
    use ratatui_core::layout::{Position, Rect};
    use ratatui_core::style::{Modifier, Style};
    use serde_json::{Value, json};
    use unicode_segmentation::UnicodeSegmentation;

    use super::{Body, Dir, Header, Line, Looks, Numbers, Props, Writer, badge_text};
    use crate::base::{Outline, Skin, bold, fire, width};
    use crate::card::{Border, Framed};
    use crate::rows::{
        Act, Actions, Does, FLASH, Facts, Format, Levels, ListEvent, Menu, Order, SLIDE, Sinks,
        Step, Tab, Target, Took, View, Window, actions_panel, alert_tone, copy_text, emit,
        field_text, fields, flash, menu_panel, next_new_for, next_numbers, render_levels,
        sign_tone, slide_in, text_tone, trend_tone, use_feed,
    };

    /// Rows the wheel moves a step.
    const WHEEL: usize = 3;

    /// The most a count before a motion goes to.
    const MOST_COUNT: usize = 10_000_000;

    /// How soon a second press on the same cell makes a double click, as
    /// the kernel counts it.
    const DOUBLE_CLICK: Duration = Duration::from_millis(500);

    /// Rows matching a search and a filter, in view order. Kept up as
    /// rows change: only the rows touched are tried again.
    struct Found {
        /// The query and the filter they were found for.
        asked: String,
        hits: HashSet<String>,
        /// The model's move count when `keys` was put in order.
        moves: u64,
        keys: Vec<String>,
        places: HashMap<String, usize>,
    }

    impl Found {
        /// `hits` put in view order.
        fn order(&mut self, model: &Model) {
            let mut placed: Vec<(usize, &String)> = self
                .hits
                .iter()
                .filter_map(|key| Some((model.sorted_place(key)?, key)))
                .collect();
            placed.sort_unstable();
            self.keys = placed.into_iter().map(|(_, key)| key.clone()).collect();
            self.places = self
                .keys
                .iter()
                .enumerate()
                .map(|(at, key)| (key.clone(), at))
                .collect();
            self.moves = model.moves();
        }
    }

    /// The widest shown text, kept up as rows change: only the rows
    /// touched are measured again, and every row when rows go.
    #[derive(Default)]
    struct Widest {
        /// The field measured, as a path.
        field: Option<Vec<String>>,
        /// Each row's width, by key.
        each: HashMap<String, u16>,
        /// How many rows have each width.
        counts: BTreeMap<u16, usize>,
    }

    impl Widest {
        /// The widest text of field `path`, after `touched` changed.
        fn of(&mut self, model: &Model, path: &[String], touched: &Touched) -> u16 {
            let measure = |row: &Row| width(&field_text(value_at(row, path), ""));
            match touched {
                Touched::Rows(keys) if self.field.as_deref() == Some(path) => {
                    for key in keys {
                        if let Some(row) = model.get(key) {
                            self.set(key, measure(row));
                        }
                    }
                }
                _ => {
                    self.field = Some(path.to_vec());
                    self.each.clear();
                    self.counts.clear();
                    for row in (0..model.len()).filter_map(|n| model.sorted_row(n)) {
                        self.set(&row.key, measure(row));
                    }
                }
            }
            self.counts.last_key_value().map_or(0, |(w, _)| *w)
        }

        fn set(&mut self, key: &str, w: u16) {
            match self.each.get_mut(key) {
                Some(was) if *was == w => return,
                Some(was) => {
                    let old = std::mem::replace(was, w);
                    if let Some(n) = self.counts.get_mut(&old) {
                        *n -= 1;
                        if *n == 0 {
                            self.counts.remove(&old);
                        }
                    }
                }
                None => {
                    self.each.insert(key.to_owned(), w);
                }
            }
            *self.counts.entry(w).or_insert(0) += 1;
        }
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
        /// Where the rows are drawn, from the List's top left. Lines, the
        /// scrollbar and the chosen band are outside it.
        rows: Rect,
        header: bool,
        len: usize,
        /// The List on screen, and its inside, where levels open.
        screen: Rect,
        inside: Rect,
    }

    /// Rows kept by `f` on a field: those whose field is `value`, or with
    /// none, those that have the field.
    struct Filter {
        path: Vec<String>,
        value: Option<Value>,
    }

    impl Filter {
        fn keeps(&self, row: &Row) -> bool {
            let here = value_at(row, &self.path).filter(|v| !v.is_null());
            match &self.value {
                Some(value) => here == Some(value),
                None => here.is_some(),
            }
        }

        /// What the header says of it: `author.desk = Rates`.
        fn text(&self) -> String {
            let name = self.path.join(".");
            match &self.value {
                Some(value) => format!("{name} = {}", field_text(Some(value), "—")),
                None => format!("has {name}"),
            }
        }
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
        /// Each row's fields as one text in lower case, by key, kept
        /// while a search is on.
        texts: Option<HashMap<String, String>>,
        checked: HashSet<String>,
        /// Rows flashing: which way their trend moved and when.
        flashes: HashMap<String, (bool, Duration)>,
        /// New rows and when they came.
        news: HashMap<String, Duration>,
        /// The sort `s` or the code set, none for the default: a field's
        /// path from the row, outermost first, and its way.
        sort: Option<(Vec<String>, Dir)>,
        sort_given: Option<(String, Dir)>,
        /// The field `d` shows on the rows, over the code's.
        show: Option<Vec<String>>,
        show_given: Option<String>,
        /// The field each row shows, as of the last frame.
        shown: Vec<String>,
        /// The rows `f` keeps.
        filter: Option<Filter>,
        /// The actions panel, open on a row or a field.
        actions: Option<Actions>,
        /// The schema actions already counted as left out of a panel.
        told: HashSet<String>,
        /// Schema actions left out for a key the List keeps, and why
        /// the last one was.
        clashes: (u64, Option<String>),
        /// The cell and time of the press that opened the levels, so the
        /// second press of a double click doesn't land on them.
        pressed: Option<(u16, u16, Instant)>,
        selected_given: Option<usize>,
        writer: Option<Writer>,
        widest: Widest,
        /// The field each row shows, as of the last frame.
        field: Option<String>,
        /// A row's hidden fields, open over the rows.
        levels: Levels,
        /// The menu, when it's open.
        menu: Option<Menu>,
        /// The row numbers and the `new` tag's time the menu set, over
        /// the code's, which are kept to see when the code changes them.
        numbers: Numbers,
        numbers_given: Numbers,
        new_for: Duration,
        new_for_given: Duration,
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
                texts: None,
                checked: HashSet::new(),
                flashes: HashMap::new(),
                news: HashMap::new(),
                sort: p.sort.clone().map(|(field, dir)| (vec![field], dir)),
                sort_given: p.sort.clone(),
                show: None,
                show_given: p.show.clone(),
                shown: Vec::new(),
                filter: None,
                actions: None,
                told: HashSet::new(),
                clashes: (0, None),
                pressed: None,
                // So the first frame goes to it.
                selected_given: None,
                writer: None,
                widest: Widest::default(),
                field: None,
                levels: Levels::default(),
                menu: None,
                numbers: p.numbers,
                numbers_given: p.numbers,
                new_for: p.new_for,
                new_for_given: p.new_for,
            }
        }
    }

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
        /// The List's focus, asked for on a click on its levels.
        focus: Focus,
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
            {
                let fed = self.fed.borrow();
                let mut inner = self.inner.borrow_mut();
                let inner = &mut *inner;
                inner.levels.open(&fed.model, &key, inner.field.as_deref());
            }
            self.redraw();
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
                let fields: Vec<String> = fields(&fed.model).into_iter().map(|f| f.0).collect();
                let next = match &inner.sort {
                    None => fields.first().map(|f| (vec![f.clone()], Dir::Desc)),
                    Some((f, Dir::Desc)) => Some((f.clone(), Dir::Asc)),
                    Some((f, Dir::Asc)) => fields
                        .iter()
                        .position(|k| f.len() == 1 && f.first() == Some(k))
                        .and_then(|at| fields.get(at + 1))
                        .map(|f| (vec![f.clone()], Dir::Desc)),
                };
                inner.sort.clone_from(&next);
                next
            };
            self.sorted(next);
        }

        /// `s` on a field: by it down, or up if it's down already.
        fn sort_on(&self, path: Vec<String>) {
            let next = {
                let mut inner = self.inner.borrow_mut();
                let dir = match &inner.sort {
                    Some((on, Dir::Desc)) if *on == path => Dir::Asc,
                    _ => Dir::Desc,
                };
                inner.sort = Some((path, dir));
                inner.sort.clone()
            };
            self.sorted(next);
        }

        /// Sends the sort that's now on.
        fn sorted(&self, sort: Option<(Vec<String>, Dir)>) {
            let (path, state) = match sort {
                Some((path, dir)) => {
                    let dir = if dir == Dir::Asc { "asc" } else { "desc" };
                    (path, Some(dir.to_owned()))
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

        /// `a` on the rows: the cursor row's actions, under it.
        fn row_actions(&self) {
            let actions = {
                let fed = self.fed.borrow();
                let inner = self.inner.borrow();
                let Some(key) = inner.win.cursor() else {
                    return;
                };
                let placed = inner.placed;
                let line = isize::try_from(placed.view.cursor)
                    .unwrap_or(isize::MAX)
                    .saturating_sub(placed.view.top)
                    .max(0);
                let line = u16::try_from(line).unwrap_or(u16::MAX);
                let at = Rect::new(
                    placed.screen.x.saturating_add(placed.rows.x),
                    placed
                        .screen
                        .y
                        .saturating_add(placed.rows.y)
                        .saturating_add(line),
                    placed.rows.width,
                    1,
                );
                let title = fed
                    .model
                    .get(key)
                    .map(|row| field_text(value_at(row, &inner.shown), ""))
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| key.to_owned());
                Actions::row(&fed.model, key, title, at)
            };
            self.show_actions(actions);
        }

        /// `a`, or Enter on a leaf, in a level: the actions on the field
        /// under its cursor, beside it.
        fn field_actions(&self) {
            let actions = {
                let fed = self.fed.borrow();
                let inner = self.inner.borrow();
                let (Some(row), Some(here)) = (inner.levels.row(), inner.levels.here(&fed.model))
                else {
                    return;
                };
                let inside = inner.placed.inside;
                let at = here.spot.map_or(inside, |spot| {
                    Rect::new(
                        inside.x.saturating_add(spot.x),
                        inside.y.saturating_add(spot.y),
                        spot.width,
                        1,
                    )
                });
                Actions::field(&fed.model, row, here.path, here.value, here.title, at)
            };
            self.show_actions(actions);
        }

        /// Shows `actions`, counting the schema actions it left out once
        /// each. With none left to show it stays shut.
        fn show_actions(&self, actions: Option<Actions>) {
            let Some(mut actions) = actions else {
                return;
            };
            let mut inner = self.inner.borrow_mut();
            for why in std::mem::take(&mut actions.skipped) {
                if inner.told.insert(why.clone()) {
                    inner.clashes.0 += 1;
                    inner.clashes.1 = Some(why);
                }
            }
            if !actions.is_empty() {
                inner.actions = Some(actions);
            }
            drop(inner);
            self.redraw();
        }

        /// A key while the actions panel is open. While its form is open
        /// the form has the keys.
        fn actions_key(&self, key: &KeyEvent) -> Handled {
            let step = {
                let mut inner = self.inner.borrow_mut();
                match inner.actions.as_mut() {
                    Some(actions) if !actions.asking() => actions.key(key),
                    _ => return Handled::No,
                }
            };
            self.step(step)
        }

        /// A click on the panel's action `at`.
        fn actions_pick(&self, at: usize) {
            let step = match self.inner.borrow_mut().actions.as_mut() {
                Some(actions) => actions.pick(at),
                None => return,
            };
            self.step(step);
        }

        fn step(&self, step: Step) -> Handled {
            match step {
                Step::No => return Handled::No,
                Step::Held => self.redraw(),
                Step::Close => self.close_actions(),
                Step::Run(entry) => {
                    let target = self.inner.borrow_mut().actions.take().map(|a| a.target);
                    if let Some(target) = target {
                        self.run(target, &entry.does, entry.key, None);
                    }
                }
            }
            Handled::Yes
        }

        fn close_actions(&self) {
            self.inner.borrow_mut().actions = None;
            self.redraw();
        }

        /// An action's form was sent with `values`.
        fn send_form(&self, values: Value) {
            let taken = {
                let mut inner = self.inner.borrow_mut();
                let entry = inner.actions.as_mut().and_then(Actions::take_asked);
                let target = inner.actions.take().map(|a| a.target);
                entry.zip(target)
            };
            if let Some((entry, target)) = taken {
                self.run(target, &entry.does, entry.key, Some(values));
            }
        }

        /// Runs action `key` on `target`, with its form's `values`.
        fn run(&self, target: Target, does: &Does, key: char, values: Option<Value>) {
            let (row, context, state) = {
                let fed = self.fed.borrow();
                let row = match &target {
                    Target::Row(row) | Target::Field { row, .. } => row,
                };
                // A row that went takes no action.
                let Some(found) = fed.model.get(row) else {
                    self.redraw();
                    return;
                };
                let state = match does {
                    Does::Schema(action) => action.next_state(found),
                    _ => None,
                };
                (row.clone(), found.context.clone(), state)
            };
            let action = Some(key.to_string());
            let values = Some(values.unwrap_or_else(|| json!({})));
            let event = match target {
                // A toggle or a cycle says its new state. The source sends
                // the row back with it, so the List shows it then.
                Target::Row(_) | Target::Field { .. } if state.is_some() => {
                    let path = match target {
                        Target::Field { path, .. } => path,
                        Target::Row(_) => Vec::new(),
                    };
                    ListEvent {
                        event: "toggled".to_owned(),
                        row: Some(row),
                        path,
                        action,
                        state,
                        ..ListEvent::default()
                    }
                }
                Target::Row(_) => ListEvent {
                    event: "action".to_owned(),
                    row: Some(row),
                    action,
                    values,
                    context,
                    ..ListEvent::default()
                },
                Target::Field { path, value, .. } => {
                    if *does == Does::Sort {
                        // A sort goes out as the List's own `sort` event.
                        self.sort_on(path);
                        return;
                    }
                    let values = match does {
                        // No clipboard reaches a component, so the host
                        // copies this text.
                        Does::Copy => Some(json!({ "text": copy_text(&value) })),
                        _ => values,
                    };
                    self.field_view(does, &path, &value);
                    ListEvent {
                        event: "field_action".to_owned(),
                        row: Some(row),
                        path,
                        value: Some(value),
                        action,
                        values,
                        ..ListEvent::default()
                    }
                }
            };
            emit(&self.sinks.borrow(), event);
            self.redraw();
        }

        /// What a built in field action does to the List's own view.
        fn field_view(&self, does: &Does, path: &[String], value: &Value) {
            let mut inner = self.inner.borrow_mut();
            match does {
                Does::Filter => {
                    let nested = matches!(value, Value::Object(_) | Value::Array(_));
                    inner.filter = Some(Filter {
                        path: path.to_vec(),
                        value: (!nested).then(|| value.clone()),
                    });
                    inner.win.fall_back(0);
                }
                Does::Show => inner.show = Some(path.to_vec()),
                Does::Open => {
                    inner.levels.open_path(path);
                }
                Does::Copy | Does::Sort | Does::Edit | Does::Schema(_) => {}
            }
        }

        /// `m`: opens the menu under the header.
        fn open_menu(&self) {
            let at = {
                let inner = self.inner.borrow();
                let placed = inner.placed;
                Rect::new(
                    placed.screen.x.saturating_add(placed.rows.x),
                    placed.screen.y.saturating_add(placed.rows.y),
                    placed.rows.width,
                    1,
                )
            };
            self.inner.borrow_mut().menu = Some(Menu::open(at));
            self.redraw();
        }

        fn close_menu(&self) {
            self.inner.borrow_mut().menu = None;
            // Its Input may have had the keys.
            self.focus.request();
            self.redraw();
        }

        /// A key while the menu is open.
        fn menu_key(&self, key: &KeyEvent) -> Handled {
            let act = {
                let fed = self.fed.borrow();
                let mut inner = self.inner.borrow_mut();
                let fields = fields(&fed.model).len();
                match inner.menu.as_mut() {
                    Some(menu) => menu.key(key, fields),
                    None => return Handled::No,
                }
            };
            self.menu_act(act)
        }

        /// A click on the menu's row `at`.
        fn menu_pick(&self, at: usize) {
            let act = match self.inner.borrow_mut().menu.as_mut() {
                Some(menu) => menu.pick(at),
                None => return,
            };
            self.menu_act(act);
        }

        /// A tab of the menu was chosen.
        fn menu_tab(&self, at: usize) {
            if let Some(menu) = self.inner.borrow_mut().menu.as_mut() {
                menu.show(at);
            }
            self.redraw();
        }

        /// The export path was typed in.
        fn menu_typed(&self, path: String) {
            if let Some(menu) = self.inner.borrow_mut().menu.as_mut() {
                menu.typed(path);
            }
        }

        /// Enter in the export path.
        fn menu_saved(&self, path: String) {
            let format = {
                let mut inner = self.inner.borrow_mut();
                let Some(menu) = inner.menu.as_mut() else {
                    return;
                };
                menu.typed(path);
                menu.format()
            };
            self.export(format);
        }

        /// Writes the rows to the menu's path.
        fn export(&self, format: Format) {
            {
                let mut fed = self.fed.borrow_mut();
                let mut inner = self.inner.borrow_mut();
                if let Some(menu) = inner.menu.as_mut() {
                    menu.save(&mut fed.model, format);
                }
            }
            self.redraw();
        }

        fn menu_act(&self, act: Act) -> Handled {
            match act {
                Act::No => return Handled::No,
                Act::Held => {}
                Act::Back => self.focus.request(),
                Act::Close => {
                    self.close_menu();
                    return Handled::Yes;
                }
                Act::Pick(tab, at) => self.menu_row(tab, at),
                Act::Export(format) => self.export(format),
            }
            self.redraw();
            Handled::Yes
        }

        /// What picking row `at` of `tab` does, at once.
        fn menu_row(&self, tab: Tab, at: usize) {
            match tab {
                Tab::Sort => {
                    let field = fields(&self.fed.borrow().model).into_iter().nth(at);
                    if let Some((key, _)) = field {
                        self.sort_on(vec![key]);
                    } else {
                        self.inner.borrow_mut().sort = None;
                        self.sorted(None);
                    }
                }
                Tab::View => {
                    let mut inner = self.inner.borrow_mut();
                    match at {
                        0 => {
                            let all = fields(&self.fed.borrow().model);
                            let now = match inner.shown.as_slice() {
                                [one] => all.iter().position(|f| f.0 == *one),
                                _ => None,
                            };
                            let next = now.map_or(0, |n| (n + 1) % all.len().max(1));
                            if let Some((key, _)) = all.into_iter().nth(next) {
                                inner.show = Some(vec![key]);
                            }
                        }
                        1 => inner.numbers = next_numbers(inner.numbers),
                        _ => inner.new_for = next_new_for(inner.new_for),
                    }
                }
                Tab::Sources => {}
            }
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

        /// A key while a row's levels are open.
        fn levels_key(&self, key: &KeyEvent) -> Handled {
            let took = self.inner.borrow_mut().levels.key(key);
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

        fn key(&self, key: &KeyEvent) -> Handled {
            if self.inner.borrow().typing {
                return self.typing(key);
            }
            if self.inner.borrow().actions.is_some() {
                return self.actions_key(key);
            }
            if self.inner.borrow().menu.is_some() {
                return self.menu_key(key);
            }
            if self.inner.borrow().levels.is_open() {
                return self.levels_key(key);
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
            let filtered = self.inner.borrow().filter.is_some();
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
                KeyCode::Esc if none && filtered => {
                    self.inner.borrow_mut().filter = None;
                    self.redraw();
                }
                KeyCode::Char('s') if none => self.step_sort(),
                KeyCode::Char(' ') if none && self.multi && n > 0 => self.choose(),
                KeyCode::Enter if none && n > 0 => self.pick(),
                KeyCode::Char('a') if none && n > 0 => self.row_actions(),
                KeyCode::Char('m') if none => self.open_menu(),
                _ => return Handled::No,
            }
            Handled::Yes
        }

        fn click(&self, mouse: &MouseEvent) -> Handled {
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let placed = self.inner.borrow().placed;
            let (Some(x), Some(y)) = (
                mouse.x.checked_sub(mouse.area.x),
                mouse.y.checked_sub(mouse.area.y),
            ) else {
                return Handled::Yes;
            };
            if !placed.rows.contains(Position::new(x, y)) {
                return Handled::Yes;
            }
            let line = y - placed.rows.y;
            if placed.header && line == 0 {
                // The headings' right-click is the menu.
                if mouse.button == MouseButton::Right {
                    self.open_menu();
                }
                return Handled::Yes;
            }
            if let Some(row) = placed.view.row(usize::from(line), placed.len) {
                self.go(row);
                if mouse.button == MouseButton::Right {
                    self.row_actions();
                } else {
                    self.pick();
                    let mut inner = self.inner.borrow_mut();
                    inner.pressed = inner
                        .levels
                        .is_open()
                        .then(|| (mouse.x, mouse.y, Instant::now()));
                }
            }
            Handled::Yes
        }

        /// A click on the levels. Past them, on the List's own rows, it's
        /// a click on the List.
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
                let inner = self.inner.borrow();
                let levels = &inner.levels;
                let past = !levels.is_open() || x < levels.base().unwrap_or(0);
                (inner.placed.rows, past)
            };
            // The second press of a double click on a row is for neither
            // the levels the first one opened under it, nor the row again.
            let pressed = self.inner.borrow_mut().pressed.take();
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
                if self.inner.borrow_mut().levels.point(x, y) {
                    self.redraw();
                    self.field_actions();
                }
                return Handled::Yes;
            }
            self.inner.borrow_mut().levels.click(x, y);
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
                let levels = &self.inner.borrow().levels;
                !levels.is_open() || x < levels.base().unwrap_or(0)
            };
            if past {
                return self.wheel(mouse);
            }
            let rows = usize::from(mouse.repeat.max(1)) * WHEEL;
            self.inner.borrow_mut().levels.wheel(down, rows);
            self.redraw();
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

    /// The tones a row is drawn in, and the arrow its trend gives it.
    struct Tones {
        /// The one that gives the whole row a ground: its highlight, an
        /// alert on it, or a toggle's state. table.md's colour code gives
        /// a ground to nothing else.
        ground: Option<Tone>,
        /// The one its text takes: the ground's, else a trend's last
        /// move, the sign, or the shown field's tone.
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

    /// Every field of `row` as one text in lower case, for a search.
    /// Fields are kept apart, so a match can't span two.
    fn row_text(row: &Row) -> String {
        let mut text = String::new();
        for value in row.cells.values() {
            text.push_str(&shown(Some(value)).to_lowercase());
            text.push('\n');
        }
        text
    }

    /// The search's matches and the rows the filter keeps, after
    /// `touched` changed. A new query or filter tries every row, and a
    /// change tries only the rows it touched. They're put in view order
    /// again only when that changed.
    fn find(model: &Model, st: &mut Inner, touched: &Touched) {
        if st.query.is_empty() {
            st.texts = None;
        } else if let (Some(texts), Touched::Rows(keys)) = (&mut st.texts, touched) {
            for key in keys {
                if let Some(row) = model.get(key) {
                    texts.insert(key.clone(), row_text(row));
                }
            }
        } else {
            let rows = (0..model.len()).filter_map(|n| model.sorted_row(n));
            st.texts = Some(rows.map(|row| (row.key.clone(), row_text(row))).collect());
        }
        if st.query.is_empty() && st.filter.is_none() {
            st.found = None;
            return;
        }
        // By the filter's JSON, so two values that read alike (`1` and
        // `"1"`) aren't taken for each other.
        let filter = st
            .filter
            .as_ref()
            .map(|f| json!([f.path, f.value]).to_string())
            .unwrap_or_default();
        let asked = format!("{}\u{0}{filter}", st.query);
        let query = st.query.to_lowercase();
        let (texts, kept) = (st.texts.as_ref(), st.filter.as_ref());
        let hit = |row: &Row| {
            let said = texts
                .and_then(|t| t.get(&row.key))
                .is_none_or(|text| text.contains(&query));
            said && kept.is_none_or(|f| f.keeps(row))
        };
        let mut found = match st.found.take() {
            Some(found) if found.asked == asked && *touched != Touched::All => found,
            _ => {
                let rows = (0..model.len()).filter_map(|n| model.sorted_row(n));
                let mut found = Found {
                    asked,
                    hits: rows.filter(|r| hit(r)).map(|r| r.key.clone()).collect(),
                    moves: 0,
                    keys: Vec::new(),
                    places: HashMap::new(),
                };
                found.order(model);
                st.found = Some(found);
                return;
            }
        };
        let mut changed = false;
        if let Touched::Rows(keys) = touched {
            for key in keys {
                changed |= if model.get(key).is_some_and(hit) {
                    found.hits.insert(key.clone())
                } else {
                    found.hits.remove(key)
                };
            }
        }
        if changed || found.moves != model.moves() {
            found.order(model);
        }
        st.found = Some(found);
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
            let focus = cx.use_focus();
            let focused = focus.has();
            let now = cx.now();

            {
                let mut sinks = sinks.borrow_mut();
                sinks.on_pick.clone_from(&p.on_pick);
                sinks.on_event.clone_from(&p.on_event);
                let mut st = inner.borrow_mut();
                if st.writer != p.events_to {
                    st.writer.clone_from(&p.events_to);
                    if let Some(w) = &p.events_to {
                        *sinks.events_to.borrow_mut() = w.0.borrow_mut().take();
                    }
                }
            }

            let mut guard = fed.borrow_mut();
            let fed_now = &mut *guard;
            let (model, read, skipped) = (&mut fed_now.model, fed_now.read, &fed_now.skipped);
            let mut guard_inner = inner.borrow_mut();
            let st = &mut *guard_inner;
            let red_up = model.red_up;

            // The sort: the code's or the person's, else newest first.
            if st.sort_given != p.sort {
                st.sort_given.clone_from(&p.sort);
                st.sort = p.sort.clone().map(|(field, dir)| (vec![field], dir));
            }
            let want = match &st.sort {
                Some((path, dir)) if !path.is_empty() => Some((path.clone(), *dir == Dir::Asc)),
                _ => model.time_field().map(|t| (vec![t.to_owned()], false)),
            };
            let by = want
                .as_ref()
                .and_then(|(path, up)| Some((path.split_first()?, *up)));
            model.set_sort(by.map(|((field, _), up)| (field.as_str(), up)));
            model.set_sort_inside(by.map_or(&[][..], |((_, inside), _)| inside));
            model.resort();

            // The menu's numbers and `new` time, until the code sets its own.
            if st.numbers_given != p.numbers {
                st.numbers_given = p.numbers;
                st.numbers = p.numbers;
            }
            if st.new_for_given != p.new_for {
                st.new_for_given = p.new_for;
                st.new_for = p.new_for;
            }
            let (numbers, new_for) = (st.numbers, st.new_for);

            // What's new and what moved, since the last frame.
            let marks = !new_for.is_zero();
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
            st.news
                .retain(|key, at| now.saturating_sub(*at) < new_for && model.has_row(key));

            // The rows that changed since the last frame, the only ones
            // searched and measured again.
            let touched = model.take_touched();
            find(model, st, &touched);

            // The field shown: `d`'s, else the code's, else the schema's.
            if st.show_given != p.show {
                st.show_given.clone_from(&p.show);
                st.show = None;
            }
            let path: Vec<String> = st.show.clone().unwrap_or_else(|| {
                p.show
                    .clone()
                    .or_else(|| model.display_field().map(ToOwned::to_owned))
                    .into_iter()
                    .collect()
            });
            // A field inside another hides nothing from the levels.
            let field = match path.as_slice() {
                [one] => Some(one.clone()),
                _ => None,
            };
            st.shown.clone_from(&path);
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
            // Taken only once there are rows to put the cursor on.
            if st.selected_given != p.selected && order.len() > 0 {
                st.selected_given = p.selected;
                if let Some(i) = p.selected {
                    st.win.go(&order, i);
                }
            }
            let before = st.win.cursor().map(ToOwned::to_owned);
            let view = st.win.settle(&order, height, usize::from(header));
            let n = order.len();
            // A row going or a search moved the cursor to another row.
            let moved = st
                .win
                .cursor()
                .filter(|now| before.as_deref().is_some_and(|was| was != *now))
                .map(ToOwned::to_owned);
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
                header,
                len: n,
                screen: area,
                inside,
            };

            // The levels over the rows, read again. If the cursor went to
            // another row, they show that row.
            st.field.clone_from(&field);
            st.levels.refresh(model, field.as_deref(), now);
            let other = st
                .win
                .cursor()
                .filter(|key| st.levels.row().is_some_and(|row| row != *key))
                .map(ToOwned::to_owned);
            if let Some(key) = other {
                st.levels.follow(model, &key, field.as_deref());
            }
            let stage = st.levels.stage(&skin, inside, model, numbers, red_up);
            let collapsed = st.levels.collapsed();

            // The rows in view.
            let alerts: HashMap<&str, &str> = model
                .alerts
                .iter()
                .filter_map(|a| Some((a.row.as_deref()?, a.level.as_str())))
                .collect();
            let digits = if numbers == Numbers::Off {
                0
            } else {
                width(&n.max(1).to_string())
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
                let cursor = r == view.cursor;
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
                } = row_tone(model, row, &alerts, field.as_deref(), toggle);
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
                let flashed = match st.flashes.get(&row.key) {
                    Some(&(up, _)) => flash(&skin, Some(up), tone, red_up),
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
                    let tone = trend_tone(up);
                    let glyph = if up { "▲" } else { "▼" };
                    let (style, _) = skin.tone(tone, red_up);
                    (glyph, style)
                });
                lines.push(Some(Line {
                    number,
                    checked: p.multi.then(|| st.checked.contains(&row.key)),
                    text: field_text(value_at(row, &path), ""),
                    style,
                    ground,
                    badge,
                    badge_style: skin.block(badge_colour),
                    arrow,
                    word,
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
                let mut left = left;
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
            let widest = st.widest.of(model, &path, &touched);
            let chrome = 2 + edge * 2 + if digits > 0 { digits + 1 } else { 0 } + 8;
            let check = if p.multi { 4 } else { 0 };
            let size = Size {
                width: widest.saturating_add(chrome + check),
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
            let actions = st.actions.as_ref().map(Actions::shown);
            let menu = st.menu.as_ref().map(|menu| {
                menu.shown(&Facts {
                    model,
                    sort: st.sort.as_ref(),
                    shown: &st.shown,
                    numbers,
                    new_for,
                    feed: &p.feed,
                    read,
                    skipped,
                    clashes: &st.clashes,
                })
            });
            let focusable = total > 0;
            drop(guard_inner);
            drop(guard);
            let _ = cx.use_tick_when(every, moving);
            if let Some(key) = moved {
                fire(p.on_select.as_ref(), key);
            }

            let body = Body {
                frame,
                header,
                lines,
                thumb,
                band: tally,
                numbers: digits,
                collapsed,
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
                focus,
            };
            let (keys, clicks, wheel) = (ctl.clone(), ctl.clone(), ctl.clone());
            let (stage_clicks, stage_wheel) = (ctl.clone(), ctl.clone());
            let (tabs, menu_picks, menu_closes) = (ctl.clone(), ctl.clone(), ctl.clone());
            let (menu_keys, typed, saved) = (ctl.clone(), ctl.clone(), ctl.clone());
            let (picks, closes, sends) = (ctl.clone(), ctl.clone(), ctl);
            let panel = actions_panel(
                actions,
                Callback::new(move |at: usize| picks.actions_pick(at)),
                Callback::new(move |()| closes.close_actions()),
                Callback::new(move |values: Value| sends.send_form(values)),
            );
            let menu = menu_panel(
                menu,
                Callback::new(move |at: usize| tabs.menu_tab(at)),
                Callback::new(move |at: usize| menu_picks.menu_pick(at)),
                Callback::new(move |()| menu_closes.close_menu()),
                Callback::new(move |key: KeyEvent| {
                    menu_keys.menu_key(&key);
                }),
                (
                    Callback::new(move |path: String| typed.menu_typed(path)),
                    Callback::new(move |path: String| saved.menu_saved(path)),
                ),
            );
            let levels = render_levels(
                cx,
                inside,
                stage,
                move |mouse: &MouseEvent| stage_clicks.stage_click(mouse),
                move |mouse: &MouseEvent| stage_wheel.stage_wheel(mouse),
            );
            let rows = leaf(body)
                .focusable(focusable)
                .on_key(move |key: &KeyEvent| keys.key(key))
                .on_click(move |mouse: &MouseEvent| clicks.click(mouse))
                .on_mouse(move |mouse: &MouseEvent| wheel.wheel(mouse));
            Element::from(
                Stack::new()
                    .child(rows)
                    .child(levels)
                    .child(panel)
                    .child(menu),
            )
        }
    }
}
