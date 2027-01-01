//! What a List and a `StreamTable` share past the feed: a search's matches, the
//! widest text of each field, the cursor and the keys that move it, the
//! actions panel, the menu, and the work every frame does before either
//! draws. Each brings a [`Host`] for what's its own.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use i3tui_fdc3::{Channel, Context, Desktop, OnChannel, same_context};
use i3tui_kernel::{
    Callback, Cx, Element, Focus, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, State,
    Stream,
};
use i3tui_rows::{Model, Row, Touched, shown, value_at};
use ratatui_core::layout::Rect;
use serde_json::{Value, json};
use unicode_segmentation::UnicodeSegmentation;

use super::actions::{self, Actions, Does, Step, Target, actions_panel, copy_text};
use super::feed::{Fed, Feed, use_feed_keeping};
use super::marks::{FLASH, Flashes, SLIDE, Times, cell_text, field_text, time_text};
use super::menu::{self, Act, Facts, Menu, Tab, fields, menu_panel};
use super::out::{Format, ListEvent, Sinks, Taps, Writer, chosen_rows, emit};
use super::window::{Order, View, Window};
use crate::base::fire;
use crate::list::Dir;
use crate::plot::use_channel;
use i3tui_text::cells::width;

/// Rows the wheel moves a step.
const WHEEL: usize = 3;

/// The most a count before a motion goes to.
const MOST_COUNT: usize = 10_000_000;

/// Rows matching a search and a filter, in view order. Kept up as rows
/// change: only the rows touched are tried again.
pub(crate) struct Found {
    /// The query and the filter they were found for.
    asked: String,
    hits: HashSet<String>,
    /// The model's move count when `keys` was put in order.
    moves: u64,
    pub(crate) keys: Vec<String>,
    places: HashMap<String, usize>,
    /// Counts the times `keys` was put in order, so what's built on it
    /// knows when to build again.
    pub(crate) version: u64,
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
        self.version = self.version.wrapping_add(1);
    }
}

/// The rows in the order shown: all of them, or a search's matches.
pub(crate) enum Shown<'a> {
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
pub(crate) fn shown_order<'a>(model: &'a mut Model, found: Option<&'a Found>) -> Shown<'a> {
    model.resort();
    match found {
        Some(found) => Shown::Found(found),
        None => Shown::All(model),
    }
}

/// The widest text of each of some fields, kept up as rows change: only
/// the rows touched are measured again, and every row when rows go or
/// the fields change.
/// The field at `path` of `row` as shown: a top-level time field in
/// its zone ([`Times`]), anything else as [`field_text`] shows it.
pub(crate) fn path_text(row: &Row, path: &[String], times: &Times, nothing: &str) -> String {
    match path {
        [key] => cell_text(key, row.cells.get(key), times, nothing),
        _ => field_text(value_at(row, path), nothing),
    }
}

#[derive(Default)]
pub(crate) struct Widths {
    /// The fields measured, each as a path.
    fields: Vec<Vec<String>>,
    /// The time fields and zone they were measured with.
    times: Times,
    /// Each row's widths, by key, a field's at its place.
    each: HashMap<String, Vec<u16>>,
    /// For each field, how many rows have each width.
    counts: Vec<BTreeMap<u16, usize>>,
}

impl Widths {
    /// The widest text of each of `fields`, after `touched` changed.
    pub(crate) fn of(
        &mut self,
        model: &Model,
        fields: &[Vec<String>],
        touched: &Touched,
        times: &Times,
    ) -> Vec<u16> {
        let measure = |row: &Row| -> Vec<u16> {
            fields
                .iter()
                .map(|path| width(&path_text(row, path, times, "")).get())
                .collect()
        };
        match touched {
            Touched::Rows(keys) if self.fields == fields && self.times == *times => {
                for key in keys {
                    if let Some(row) = model.get(key) {
                        self.set(key, measure(row));
                    }
                }
            }
            _ => {
                self.fields = fields.to_vec();
                self.times.clone_from(times);
                self.each.clear();
                self.counts = vec![BTreeMap::new(); fields.len()];
                for row in (0..model.len()).filter_map(|n| model.sorted_row(n)) {
                    self.set(&row.key, measure(row));
                }
            }
        }
        self.counts
            .iter()
            .map(|counts| counts.last_key_value().map_or(0, |(w, _)| *w))
            .collect()
    }

    fn set(&mut self, key: &str, widths: Vec<u16>) {
        let Self { each, counts, .. } = self;
        if let Some(was) = each.get(key) {
            if *was == widths {
                return;
            }
            for (counts, old) in counts.iter_mut().zip(was) {
                if let Some(n) = counts.get_mut(old) {
                    *n -= 1;
                    if *n == 0 {
                        counts.remove(old);
                    }
                }
            }
        }
        for (counts, w) in counts.iter_mut().zip(&widths) {
            *counts.entry(*w).or_insert(0) += 1;
        }
        each.insert(key.to_owned(), widths);
    }
}

/// Rows kept by `f` on a field: those whose field is `value`, or with
/// none, those that have the field. With `any_of`, those whose field is
/// one of them, as a Log view's levels keep lines.
pub(crate) struct Filter {
    pub(crate) path: Vec<String>,
    pub(crate) value: Option<Value>,
    pub(crate) any_of: Vec<Value>,
    /// With it, those whose field is from the one to the other, both in:
    /// times as times, numbers as numbers, else as text.
    pub(crate) between: Option<(Value, Value)>,
}

impl Filter {
    fn keeps(&self, row: &Row) -> bool {
        let here = value_at(row, &self.path).filter(|v| !v.is_null());
        if let Some((from, to)) = &self.between {
            return here.is_some_and(|v| {
                order(from, v).is_some_and(std::cmp::Ordering::is_le)
                    && order(v, to).is_some_and(std::cmp::Ordering::is_le)
            });
        }
        if !self.any_of.is_empty() {
            return here.is_some_and(|v| self.any_of.contains(v));
        }
        match &self.value {
            Some(value) => here == Some(value),
            None => here.is_some(),
        }
    }

    /// Whether it's `other` over again.
    pub(crate) fn same(&self, other: &Self) -> bool {
        self.path == other.path
            && self.value == other.value
            && self.any_of == other.any_of
            && self.between == other.between
    }

    /// What the header says of it: `author.desk = Rates`.
    pub(crate) fn text(&self) -> String {
        let name = self.path.join(".");
        if let Some((from, to)) = &self.between {
            return format!(
                "{name} {} – {}",
                field_text(Some(from), "—"),
                field_text(Some(to), "—")
            );
        }
        match &self.value {
            Some(value) => format!("{name} = {}", field_text(Some(value), "—")),
            None => format!("has {name}"),
        }
    }
}

/// How `a` stands to `b`: as times when both read as RFC 3339, as numbers
/// when both are, else as text. None when they can't be put in order.
fn order(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Number(_), Value::Number(_)) => {
            Some(i3tui_rows::number_of(a)?.cmp(&i3tui_rows::number_of(b)?))
        }
        (Value::String(x), Value::String(y)) => {
            let time = |t: &str| chrono::DateTime::parse_from_rfc3339(t).ok();
            match (time(x), time(y)) {
                (Some(x), Some(y)) => Some(x.cmp(&y)),
                _ => Some(x.cmp(y)),
            }
        }
        _ => None,
    }
}

/// Where the last frame put things, for clicks and for the panels.
#[derive(Clone, Copy, Default)]
pub(crate) struct Placed {
    pub(crate) view: View,
    /// Where the rows are drawn, from the top left. Lines, headings and
    /// bars are outside it.
    pub(crate) rows: Rect,
    /// The rows on screen, and their inside.
    pub(crate) screen: Rect,
    pub(crate) inside: Rect,
}

/// What a List or a `StreamTable` keeps between frames, shared with its
/// handlers. `own` is what only the one has.
pub(crate) struct Kept<H> {
    pub(crate) win: Window,
    pub(crate) placed: Placed,
    /// A count typed before a motion, the 5 of `5j`.
    pub(crate) count: Option<usize>,
    /// `g` pressed once, waiting for the second.
    pub(crate) g: bool,
    /// The `z` or `y` typed before: the first of `z z` or `y y`.
    pub(crate) before: Option<char>,
    pub(crate) query: String,
    pub(crate) typing: bool,
    pub(crate) found: Option<Found>,
    /// Each row's fields as one text in lower case, by key, kept while a
    /// search is on.
    texts: Option<HashMap<String, String>>,
    /// The time fields and zone `texts` were made with.
    texts_for: Times,
    /// The rows `f` keeps.
    pub(crate) filter: Option<Filter>,
    pub(crate) checked: HashSet<String>,
    /// Visual mode's anchor: the row `v` was pressed on. The rows from
    /// it to the cursor are the chosen ones while it's on.
    pub(crate) visual: Option<String>,
    pub(crate) flashes: Flashes,
    /// New rows and when they came.
    pub(crate) news: HashMap<String, Duration>,
    /// The sort `s` or the code set, none for the default: a field's path
    /// from the row, outermost first, and its way.
    pub(crate) sort: Option<(Vec<String>, Dir)>,
    sort_given: Option<(String, Dir)>,
    /// The actions panel, open on a row or a field.
    pub(crate) actions: Option<Actions>,
    /// The schema actions already counted as left out of a panel.
    told: HashSet<String>,
    /// Schema actions left out for a key kept for moving, and why the
    /// last one was.
    pub(crate) clashes: (u64, Option<String>),
    /// The menu, when it's open.
    pub(crate) menu: Option<Menu>,
    selected_given: Option<usize>,
    writer: Option<Writer>,
    /// A context heard on the channel, still to move the cursor to.
    pub(crate) follow: Option<Value>,
    /// A row to move the cursor to, by key: an alert's.
    pub(crate) go_to: Option<String>,
    /// What the host adds to the menu's Sources tab.
    pub(crate) notes: Vec<(String, String)>,
    pub(crate) inputs: Vec<super::control::Input>,
    pub(crate) own: H,
}

impl<H> Kept<H> {
    fn new(sort: Option<&(String, Dir)>, own: H) -> Self {
        Self {
            win: Window::default(),
            placed: Placed::default(),
            count: None,
            g: false,
            before: None,
            query: String::new(),
            typing: false,
            found: None,
            texts: None,
            texts_for: Times::default(),
            filter: None,
            checked: HashSet::new(),
            visual: None,
            flashes: Flashes::default(),
            news: HashMap::new(),
            sort: sort.map(|(field, dir)| (vec![field.clone()], *dir)),
            sort_given: sort.cloned(),
            actions: None,
            told: HashSet::new(),
            clashes: (0, None),
            menu: None,
            // So the first frame goes to it.
            selected_given: None,
            writer: None,
            follow: None,
            go_to: None,
            notes: Vec::new(),
            inputs: Vec::new(),
            own,
        }
    }

    /// The code's sort, when it changes, over the one `s` set.
    pub(crate) fn sort_given(&mut self, given: Option<&(String, Dir)>) {
        if self.sort_given.as_ref() != given {
            self.sort_given = given.cloned();
            self.sort = given.map(|(field, dir)| (vec![field.clone()], *dir));
        }
    }

    /// Sorts `model` by the sort that's on, else by its time newest
    /// first when `time_first`, else as the rows came.
    pub(crate) fn sort_model(&self, model: &mut Model, time_first: bool) {
        let want = match &self.sort {
            Some((path, dir)) if !path.is_empty() => Some((path.clone(), *dir == Dir::Asc)),
            _ if time_first => model.time_field().map(|t| (vec![t.to_owned()], false)),
            _ => None,
        };
        let by = want
            .as_ref()
            .and_then(|(path, up)| Some((path.split_first()?, *up)));
        model.set_sort(by.map(|((field, _), up)| (field.as_str(), up)));
        model.set_sort_inside(by.map_or(&[][..], |((_, inside), _)| inside));
        model.resort();
    }

    /// Takes the new rows and the ticks since the last frame, at `now`.
    /// New rows are kept `new_for`, and none with zero.
    pub(crate) fn mark(&mut self, model: &mut Model, now: Duration, new_for: Duration) {
        for key in model.new_keys() {
            if !new_for.is_zero() {
                self.news.insert(key, now);
            }
        }
        self.flashes.update(model, now);
        self.news
            .retain(|key, at| now.saturating_sub(*at) < new_for && model.has_row(key));
    }

    /// How often to draw again, and whether to at all: fast while a new
    /// row slides in, less while something flashes, and slowly while a
    /// new row's tag waits to go.
    pub(crate) fn pace(&self, now: Duration, still: bool) -> (Duration, bool) {
        let sliding = !still && self.news.values().any(|at| now.saturating_sub(*at) < SLIDE);
        let flashing = !self.flashes.is_empty()
            || self.news.values().any(|at| now.saturating_sub(*at) < FLASH);
        let every = if sliding {
            Duration::from_millis(33)
        } else if flashing {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(500)
        };
        (every, sliding || flashing || !self.news.is_empty())
    }
}

/// What's a List's or a `StreamTable`'s own in the engine.
pub(crate) trait Host: Sized + 'static {
    /// The menu's tabs.
    const TABS: &'static [Tab];

    /// The rows in the order shown, sorted first.
    fn order<'a>(&'a self, found: Option<&'a Found>, model: &'a mut Model) -> Box<dyn Order + 'a>;

    /// A key the host takes before the engine's own, or none.
    fn key(ctl: &Ctl<Self>, key: &KeyEvent) -> Option<Handled>;

    /// `s` on the rows.
    fn sort(ctl: &Ctl<Self>);

    /// After row `key`'s pick went out.
    fn picked(ctl: &Ctl<Self>, key: &str);

    /// What a row's actions panel is titled.
    fn title(kept: &Kept<Self>, row: &Row) -> String;

    /// Row `at` of a tab the engine leaves to the host was picked, or
    /// with `shift`, moved a place earlier (true) or later.
    fn menu_row(ctl: &Ctl<Self>, tab: Tab, at: usize, shift: Option<bool>);

    /// `z` then `c`, one of the fold keys, for a host with folds.
    fn fold(_ctl: &Ctl<Self>, _c: char) {}

    /// Copies the rows chosen, or the cursor's: each one's title.
    fn copy(ctl: &Ctl<Self>) {
        ctl.copy_titles();
    }

    /// What a built in field action does to the view.
    fn field_view(_kept: &mut Kept<Self>, _does: &Does, _path: &[String], _value: &Value) {}

    /// The column the cursor's in, by key, for a host that has one.
    fn cursor_column(&self) -> Option<String> {
        None
    }
}

/// What the handlers share.
pub(crate) struct Ctl<H> {
    pub(crate) fed: Rc<RefCell<Fed>>,
    pub(crate) kept: Rc<RefCell<Kept<H>>>,
    pub(crate) sinks: Rc<RefCell<Sinks>>,
    pub(crate) bump: State<u64>,
    pub(crate) on_select: Option<Callback<String>>,
    pub(crate) on_choose: Option<Callback<Vec<String>>>,
    pub(crate) multi: bool,
    /// The focus of the rows, asked for back when a panel lets go.
    pub(crate) focus: Focus,
    /// Where picks go out and intents are raised.
    pub(crate) desktop: Desktop,
}

impl<H> Clone for Ctl<H> {
    fn clone(&self) -> Self {
        Self {
            fed: Rc::clone(&self.fed),
            kept: Rc::clone(&self.kept),
            sinks: Rc::clone(&self.sinks),
            bump: self.bump,
            on_select: self.on_select.clone(),
            on_choose: self.on_choose.clone(),
            multi: self.multi,
            focus: self.focus,
            desktop: self.desktop.clone(),
        }
    }
}

impl<H: Host> Ctl<H> {
    pub(crate) fn redraw(&self) {
        self.bump.set(self.bump.get().wrapping_add(1));
    }

    /// Sends `event` to every sink.
    pub(crate) fn emit(&self, event: ListEvent) {
        emit(&self.sinks.borrow(), event);
    }

    /// How many rows are shown, and the cursor's place.
    pub(crate) fn here(&self) -> (usize, usize) {
        let mut fed = self.fed.borrow_mut();
        let kept = self.kept.borrow();
        let order = kept.own.order(kept.found.as_ref(), &mut fed.model);
        (order.len(), kept.win.at())
    }

    /// The keys of two, as nvim's: `z` and a letter scroll the cursor's
    /// row or fold, and `y y` copies it; choosing rows, one `y` copies them
    /// and is done. The first waits for the second. After a `z` any other
    /// key does nothing, and after a `y` it does what it does alone.
    pub(crate) fn two_keys(&self, key: &KeyEvent) -> Option<Handled> {
        let none = key.mods.is_empty();
        let plain = none || key.mods == Mods::SHIFT;
        let before = self.kept.borrow_mut().before.take();
        match (before, key.code) {
            (Some('z'), KeyCode::Char(c @ ('z' | 't' | 'b'))) if none => {
                {
                    let mut fed = self.fed.borrow_mut();
                    let mut kept = self.kept.borrow_mut();
                    let kept = &mut *kept;
                    let order = kept.own.order(kept.found.as_ref(), &mut fed.model);
                    kept.win.scroll_row(&*order, c);
                }
                self.redraw();
            }
            (Some('z'), KeyCode::Char(c @ ('a' | 'o' | 'c' | 'R' | 'M'))) if plain => {
                H::fold(self, c);
            }
            (Some('z'), _) => {}
            (Some('y'), KeyCode::Char('y')) if none => H::copy(self),
            (_, KeyCode::Char('y')) if none && self.in_visual() => {
                H::copy(self);
                self.visual(false);
            }
            (_, KeyCode::Char(c @ ('z' | 'y'))) if none => {
                let mut kept = self.kept.borrow_mut();
                kept.before = Some(c);
                kept.count = None;
                kept.g = false;
            }
            _ => return None,
        }
        // A `j` that only ended a `z` isn't at the edge.
        Some(Handled::stay())
    }

    /// Copies the titles of the rows chosen, in the order sorted, or of
    /// the cursor's row: a line each.
    fn copy_titles(&self) {
        let text = {
            let mut fed = self.fed.borrow_mut();
            let kept = self.kept.borrow();
            let model = &mut fed.model;
            model.resort();
            let keys: Vec<String> = if kept.checked.is_empty() {
                kept.win
                    .cursor()
                    .map(ToOwned::to_owned)
                    .into_iter()
                    .collect()
            } else {
                (0..model.len())
                    .filter_map(|n| model.sorted_key(n))
                    .filter(|key| kept.checked.contains(*key))
                    .cloned()
                    .collect()
            };
            let rows = keys.iter().filter_map(|key| model.get(key));
            let lines: Vec<String> = rows.map(|row| H::title(&kept, row)).collect();
            if lines.is_empty() {
                return;
            }
            lines.join("\n")
        };
        self.emit(ListEvent::copied(&text));
    }

    /// From row `at` of `n` to row `place` by a key.
    fn go_from(&self, at: usize, place: usize, n: usize) {
        crate::base::note_edge(at, place);
        if n > 0 {
            self.go(place);
        }
    }

    /// Moves the cursor to `place`.
    pub(crate) fn go(&self, place: usize) {
        let moved = {
            let mut fed = self.fed.borrow_mut();
            let mut kept = self.kept.borrow_mut();
            let kept = &mut *kept;
            let order = kept.own.order(kept.found.as_ref(), &mut fed.model);
            let moved = kept.win.go(&*order, place);
            // In visual mode, what's chosen runs from the anchor to here.
            if let Some(anchor) = kept.visual.clone() {
                let from = order.place(&anchor).unwrap_or(0);
                let to = kept.win.at();
                kept.checked = (from.min(to)..=from.max(to))
                    .filter_map(|n| order.key(n))
                    // A group's own line is no row to choose.
                    .filter(|key| !key.starts_with('\u{1}'))
                    .map(ToOwned::to_owned)
                    .collect();
            }
            moved
        };
        if let Some(key) = moved {
            fire(self.on_select.as_ref(), key);
        }
        self.redraw();
    }

    /// Visual mode on, from the cursor's row, or off, what it chose let
    /// go; said in a `mode` event, `visual` or `normal`.
    pub(crate) fn visual(&self, on: bool) {
        {
            let mut kept = self.kept.borrow_mut();
            if on {
                let Some(key) = kept.win.cursor().map(ToOwned::to_owned) else {
                    return;
                };
                kept.checked = HashSet::from([key.clone()]);
                kept.visual = Some(key);
            } else {
                if kept.visual.take().is_none() {
                    return;
                }
                kept.checked.clear();
            }
        }
        self.emit(ListEvent::mode(on));
        self.redraw();
    }

    /// Whether `code` is visual mode's: `v` with rows to choose, Esc
    /// while it's on.
    fn visual_wants(&self, code: KeyCode, rows: usize) -> bool {
        match code {
            KeyCode::Char('v') => rows > 0 || self.in_visual(),
            _ => self.in_visual(),
        }
    }

    /// `v` turns visual mode on or off; Esc only off.
    fn visual_key(&self, v: bool) {
        let on = v && !self.in_visual();
        self.visual(on);
    }

    /// Whether visual mode is on.
    pub(crate) fn in_visual(&self) -> bool {
        self.kept.borrow().visual.is_some()
    }

    /// Sends a pick for the cursor's row; in visual mode with the rows
    /// chosen, in `values.chosen`, and visual mode ends.
    pub(crate) fn pick(&self) {
        let visual = self.in_visual();
        let event = {
            let mut fed = self.fed.borrow_mut();
            let kept = self.kept.borrow();
            let chosen: Option<Value> = visual.then(|| {
                let model = &mut fed.model;
                model.resort();
                let keys: Vec<String> = (0..model.len())
                    .filter_map(|n| model.sorted_key(n))
                    .filter(|key| kept.checked.contains(*key))
                    .cloned()
                    .collect();
                let cells: Vec<Value> = keys
                    .iter()
                    .filter_map(|key| model.get(key))
                    .map(cells_of)
                    .collect();
                chosen_rows(&keys, &cells)
            });
            let fed = &*fed;
            let Some(row) = kept.win.cursor().and_then(|key| fed.model.get(key)) else {
                return;
            };
            ListEvent {
                event: "pick".to_owned(),
                row: Some(row.key.clone()),
                // The column the cursor's in, so a pick can mean the cell.
                path: kept.own.cursor_column().into_iter().collect(),
                context: row.context.clone(),
                cells: Some(cells_of(row)),
                values: chosen,
                ..ListEvent::default()
            }
        };
        if visual {
            self.visual(false);
        }
        let key = event.row.clone().unwrap_or_default();
        if let Some(context) = event
            .context
            .clone()
            .and_then(|c| Context::try_from(c).ok())
        {
            self.desktop.broadcast(context);
        }
        self.emit(event);
        H::picked(self, &key);
        self.redraw();
    }

    /// Ticks or clears the cursor's row.
    pub(crate) fn choose(&self) {
        let chosen = {
            let mut fed = self.fed.borrow_mut();
            let mut kept = self.kept.borrow_mut();
            let Some(key) = kept.win.cursor().map(ToOwned::to_owned) else {
                return;
            };
            if !kept.checked.remove(&key) {
                kept.checked.insert(key);
            }
            let model = &mut fed.model;
            model.resort();
            (0..model.len())
                .filter_map(|n| model.sorted_key(n))
                .filter(|key| kept.checked.contains(*key))
                .cloned()
                .collect::<Vec<_>>()
        };
        fire(self.on_choose.as_ref(), chosen);
        self.redraw();
    }

    /// `s` on a field: by it down, or up if it's down already.
    pub(crate) fn sort_on(&self, path: Vec<String>) {
        let next = {
            let mut kept = self.kept.borrow_mut();
            let dir = match &kept.sort {
                Some((on, Dir::Desc)) if *on == path => Dir::Asc,
                _ => Dir::Desc,
            };
            kept.sort = Some((path, dir));
            kept.sort.clone()
        };
        self.sorted(next);
    }

    /// Sends the sort that's now on.
    pub(crate) fn sorted(&self, sort: Option<(Vec<String>, Dir)>) {
        let (path, state) = match sort {
            Some((path, dir)) => {
                let dir = if dir == Dir::Asc { "asc" } else { "desc" };
                (path, Some(dir.to_owned()))
            }
            None => (Vec::new(), None),
        };
        self.emit(ListEvent {
            event: "sort".to_owned(),
            path,
            state,
            ..ListEvent::default()
        });
        self.redraw();
    }

    /// `a` on the rows: the cursor row's actions, under it.
    pub(crate) fn row_actions(&self) {
        let actions = {
            let fed = self.fed.borrow();
            let kept = self.kept.borrow();
            let Some(key) = kept.win.cursor() else {
                return;
            };
            let placed = kept.placed;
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
                .map(|row| H::title(&kept, row))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| key.to_owned());
            let at = crate::layer::from_corner(at, placed.screen);
            Actions::row(&fed.model, key, title, at)
        };
        self.show_actions(actions);
    }

    /// Shows `actions`, counting the schema actions it left out once
    /// each. With none left to show it stays shut.
    pub(crate) fn show_actions(&self, actions: Option<Actions>) {
        let Some(mut actions) = actions else {
            return;
        };
        let mut kept = self.kept.borrow_mut();
        for why in std::mem::take(&mut actions.skipped) {
            if kept.told.insert(why.clone()) {
                kept.clashes.0 += 1;
                kept.clashes.1 = Some(why);
            }
        }
        if !actions.is_empty() {
            kept.actions = Some(actions);
        }
        drop(kept);
        self.redraw();
    }

    /// A key while the actions panel is open. While its form is open the
    /// form has the keys.
    fn actions_key(&self, key: &KeyEvent) -> Handled {
        let step = {
            let mut kept = self.kept.borrow_mut();
            match kept.actions.as_mut() {
                Some(actions) if !actions.asking() => actions.key(key),
                _ => return Handled::No,
            }
        };
        self.step(step)
    }

    /// A click on the panel's action `at`.
    fn actions_pick(&self, at: usize) {
        let step = match self.kept.borrow_mut().actions.as_mut() {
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
                let target = self.kept.borrow_mut().actions.take().map(|a| a.target);
                if let Some(target) = target {
                    self.run(target, &entry.does, entry.key, None);
                }
            }
        }
        Handled::Yes
    }

    fn close_actions(&self) {
        self.kept.borrow_mut().actions = None;
        self.redraw();
    }

    /// An action's form was sent with `values`.
    fn send_form(&self, values: Value) {
        let taken = {
            let fed = self.fed.borrow();
            let mut kept = self.kept.borrow_mut();
            // Its row went while it was filled: what was typed stays.
            if let Some(actions) = kept.actions.as_mut()
                && fed.model.get(actions.target.row()).is_none()
            {
                actions.gone = true;
                drop(kept);
                self.redraw();
                return;
            }
            let entry = kept.actions.as_mut().and_then(Actions::take_asked);
            let target = kept.actions.take().map(|a| a.target);
            entry.zip(target)
        };
        if let Some((entry, target)) = taken {
            self.run(target, &entry.does, entry.key, Some(values));
        }
    }

    /// Runs action `key` on `target`, with its form's `values`.
    fn run(&self, target: Target, does: &Does, key: char, values: Option<Value>) {
        let (row, context, state, cells) = {
            let fed = self.fed.borrow();
            let row = target.row();
            // A row that went takes no action.
            let Some(found) = fed.model.get(row) else {
                self.redraw();
                return;
            };
            let state = match does {
                Does::Schema(action) => action.next_state(found),
                _ => None,
            };
            (
                row.to_owned(),
                found.context.clone(),
                state,
                cells_of(found),
            )
        };
        let action = Some(key.to_string());
        let values = Some(values.unwrap_or_else(|| json!({})));
        let event = match target {
            // A toggle or a cycle says its new state. The source sends the
            // row back with it, so it shows then.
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
            Target::Row(_) => {
                let (intent, name) = match does {
                    Does::Schema(action) => (action.intent.as_deref(), Some(action.name.clone())),
                    _ => (None, None),
                };
                let raised = context.clone().and_then(|c| Context::try_from(c).ok());
                if let (Some(intent), Some(raised)) = (intent, raised) {
                    // What it resolved to is the handler's to show.
                    drop(self.desktop.raise_intent(intent, raised).into_inner());
                }
                ListEvent {
                    event: "action".to_owned(),
                    row: Some(row),
                    action,
                    values,
                    context,
                    cells: Some(cells),
                    name,
                    intent: intent.map(ToOwned::to_owned),
                    ..ListEvent::default()
                }
            }
            Target::Field { path, value, .. } => {
                if *does == Does::Sort {
                    // A sort goes out as its own `sort` event.
                    self.sort_on(path);
                    return;
                }
                let values = match does {
                    // No clipboard reaches a component, so the host copies
                    // this text.
                    Does::Copy => Some(json!({ "text": copy_text(&value) })),
                    _ => values,
                };
                H::field_view(&mut self.kept.borrow_mut(), does, &path, &value);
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
        self.emit(event);
        self.redraw();
    }

    /// `m`: opens the menu over the rows' top.
    pub(crate) fn open_menu(&self) {
        // From the component's top left, so it moves with it.
        let at = {
            let kept = self.kept.borrow();
            let rows = kept.placed.rows;
            Rect::new(rows.x, rows.y, rows.width, 1)
        };
        self.kept.borrow_mut().menu = Some(Menu::open(at, H::TABS));
        self.redraw();
    }

    fn close_menu(&self) {
        self.kept.borrow_mut().menu = None;
        // Its Input may have had the keys.
        self.focus.request();
        self.redraw();
    }

    /// A key for the menu, from the rows or from the path's field in it.
    fn menu_key(&self, key: &KeyEvent, in_path: bool) -> Handled {
        let act = {
            let fed = self.fed.borrow();
            let mut kept = self.kept.borrow_mut();
            let extra = (kept.notes.len(), kept.inputs.len());
            match kept.menu.as_mut() {
                Some(menu) => {
                    menu.extra = extra;
                    menu.key(key, &fed.model, in_path)
                }
                None => return Handled::No,
            }
        };
        self.menu_act(act)
    }

    /// A click on the menu's row `at`.
    fn menu_pick(&self, at: usize) {
        let act = {
            let mut kept = self.kept.borrow_mut();
            let extra = (kept.notes.len(), kept.inputs.len());
            match kept.menu.as_mut() {
                Some(menu) => {
                    menu.extra = extra;
                    menu.pick(at)
                }
                None => return,
            }
        };
        self.menu_act(act);
    }

    /// A tab of the menu was chosen.
    fn menu_tab(&self, at: usize) {
        if let Some(menu) = self.kept.borrow_mut().menu.as_mut() {
            menu.show(at);
        }
        self.redraw();
    }

    /// The export path was typed in.
    fn menu_typed(&self, path: String) {
        if let Some(menu) = self.kept.borrow_mut().menu.as_mut() {
            menu.typed(path);
        }
    }

    /// Enter in the export path.
    fn menu_saved(&self, path: String) {
        let format = {
            let mut kept = self.kept.borrow_mut();
            let Some(menu) = kept.menu.as_mut() else {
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
            let mut kept = self.kept.borrow_mut();
            if let Some(menu) = kept.menu.as_mut() {
                menu.save(&mut fed.model, format);
            }
        }
        self.redraw();
    }

    fn menu_act(&self, act: Act) -> Handled {
        match act {
            Act::No => return Handled::No,
            Act::Held | Act::Pick(Tab::Sources, _) => {}
            Act::Back => self.focus.request(),
            Act::Close => {
                self.close_menu();
                return Handled::Yes;
            }
            Act::Pick(Tab::Alerts, at) => {
                let row = self
                    .fed
                    .borrow()
                    .model
                    .alerts
                    .iter()
                    .rev()
                    .nth(at)
                    .and_then(|alert| alert.row.clone());
                if let Some(row) = row {
                    self.kept.borrow_mut().go_to = Some(row);
                    self.close_menu();
                    return Handled::Yes;
                }
            }
            Act::Pick(Tab::Sort, at) => {
                let field = fields(&self.fed.borrow().model).into_iter().nth(at);
                if let Some((key, _)) = field {
                    self.sort_on(vec![key]);
                } else {
                    self.kept.borrow_mut().sort = None;
                    self.sorted(None);
                }
            }
            Act::Pick(tab, at) => H::menu_row(self, tab, at, None),
            Act::Shift(tab, at, earlier) => H::menu_row(self, tab, at, Some(earlier)),
            Act::Export(format) => self.export(format),
            Act::Input(at, edit) => self.emit(ListEvent {
                event: "source".to_owned(),
                value: Some(json!(at)),
                state: edit.then(|| "edit".to_owned()),
                ..ListEvent::default()
            }),
        }
        self.redraw();
        Handled::Yes
    }

    /// A key while the search line takes typing.
    fn typing(&self, key: &KeyEvent) -> Handled {
        let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
        let mut kept = self.kept.borrow_mut();
        match key.code {
            KeyCode::Esc => {
                kept.query.clear();
                kept.typing = false;
            }
            KeyCode::Enter => kept.typing = false,
            KeyCode::Backspace => {
                let keep = kept
                    .query
                    .grapheme_indices(true)
                    .next_back()
                    .map_or(0, |(at, _)| at);
                kept.query.truncate(keep);
                kept.win.fall_back(0);
            }
            KeyCode::Char(c) if plain => {
                kept.query.push(c);
                kept.win.fall_back(0);
            }
            KeyCode::Up | KeyCode::Down => {
                drop(kept);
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
        drop(kept);
        self.redraw();
        Handled::Yes
    }

    /// Text pasted while the search line takes typing goes in it, on one
    /// line.
    pub(crate) fn paste(&self, text: &str) -> Handled {
        let mut kept = self.kept.borrow_mut();
        if !kept.typing {
            return Handled::No;
        }
        let line = text.replace("\r\n", " ").replace(char::is_control, " ");
        kept.query.push_str(line.trim_end());
        kept.win.fall_back(0);
        drop(kept);
        self.redraw();
        Handled::Yes
    }

    /// Takes the filter off, and says so, so code that set it knows.
    fn unfilter(&self) {
        self.kept.borrow_mut().filter = None;
        self.emit(ListEvent {
            event: "unfiltered".to_owned(),
            ..ListEvent::default()
        });
        self.redraw();
    }

    pub(crate) fn key(&self, key: &KeyEvent) -> Handled {
        if self.kept.borrow().typing {
            return self.typing(key);
        }
        if self.kept.borrow().actions.is_some() {
            return self.actions_key(key);
        }
        if self.kept.borrow().menu.is_some() {
            return self.menu_key(key, false);
        }
        if let Some(handled) = H::key(self, key) {
            return handled;
        }
        let none = key.mods.is_empty();
        let plain = none || key.mods == Mods::SHIFT;
        let ctrl = key.mods == Mods::CTRL;
        let (count, gg) = {
            let mut kept = self.kept.borrow_mut();
            if let KeyCode::Char(d @ '0'..='9') = key.code
                && none
                && (d != '0' || kept.count.is_some())
            {
                let digit = usize::from(d as u8 - b'0');
                let count = kept.count.unwrap_or(0) * 10 + digit;
                kept.count = Some(count.min(MOST_COUNT));
                return Handled::Yes;
            }
            let count = kept.count.take();
            let g = key.code == KeyCode::Char('g') && none;
            let gg = g && kept.g;
            kept.g = g && !gg;
            if kept.g {
                // The count waits for the second `g`.
                kept.count = count;
                return Handled::Yes;
            }
            (count, gg)
        };
        let (n, at) = self.here();
        let last = n.saturating_sub(1);
        let times = count.unwrap_or(1);
        let (page, top) = {
            let kept = self.kept.borrow();
            (kept.win.lines.max(1), kept.win.first_line())
        };
        let half = (page / 2).max(1);
        let to = match key.code {
            _ if gg => Some(count.map_or(0, |c| c.saturating_sub(1))),
            KeyCode::Char('G') if plain => Some(count.map_or(last, |c| c.saturating_sub(1))),
            KeyCode::Char('j') | KeyCode::Down if none => Some(at.saturating_add(times)),
            KeyCode::Char('k') | KeyCode::Up if none => Some(at.saturating_sub(times)),
            KeyCode::Char('d') if ctrl => Some(at.saturating_add(half * times)),
            KeyCode::Char('u') if ctrl => Some(at.saturating_sub(half * times)),
            KeyCode::Char('f') if ctrl => Some(at.saturating_add(page * times)),
            KeyCode::Char('b') if ctrl => Some(at.saturating_sub(page * times)),
            KeyCode::Char('H') if plain => Some(top),
            KeyCode::Char('M') if plain => Some(top + page / 2),
            KeyCode::Char('L') if plain => Some(top + page - 1),
            KeyCode::PageDown if none => Some(at.saturating_add(page * times)),
            KeyCode::PageUp if none => Some(at.saturating_sub(page * times)),
            KeyCode::Home if none => Some(0),
            KeyCode::End if none => Some(last),
            _ => None,
        };
        if let Some(place) = to {
            self.go_from(at, place.min(last), n);
            return Handled::Yes;
        }
        let searching = !self.kept.borrow().query.is_empty();
        let filtered = self.kept.borrow().filter.is_some();
        match key.code {
            KeyCode::Char('/') if plain => {
                let mut kept = self.kept.borrow_mut();
                kept.query.clear();
                kept.typing = true;
                drop(kept);
                self.redraw();
            }
            KeyCode::Char('n') if none && searching && n > 0 => {
                self.go(if at >= last { 0 } else { at + 1 });
            }
            KeyCode::Char('N') if plain && searching && n > 0 => {
                self.go(if at == 0 { last } else { at - 1 });
            }
            KeyCode::Esc | KeyCode::Char('v') if none && self.visual_wants(key.code, n) => {
                self.visual_key(key.code == KeyCode::Char('v'));
            }
            KeyCode::Esc if none && searching => {
                self.kept.borrow_mut().query.clear();
                self.redraw();
            }
            KeyCode::Esc if none && filtered => self.unfilter(),
            KeyCode::Char('s') if none => H::sort(self),
            KeyCode::Char(' ') if none && self.multi && n > 0 => self.choose(),
            KeyCode::Enter if none && n > 0 => self.pick(),
            KeyCode::Char('a') if none && n > 0 => self.row_actions(),
            KeyCode::Char('m') if none => self.open_menu(),
            _ => return Handled::No,
        }
        Handled::Yes
    }

    pub(crate) fn wheel(&self, mouse: &MouseEvent) -> Handled {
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

    /// The actions panel and the menu, wired to these handlers.
    pub(crate) fn panels(
        &self,
        actions: Option<actions::Shown>,
        menu: Option<menu::Shown>,
    ) -> (Element, Element) {
        let (picks, closes, sends) = (self.clone(), self.clone(), self.clone());
        let panel = actions_panel(
            actions,
            Callback::new(move |at: usize| picks.actions_pick(at)),
            Callback::new(move |()| closes.close_actions()),
            Callback::new(move |values: Value| sends.send_form(values)),
        );
        let (tabs, menu_picks, menu_closes) = (self.clone(), self.clone(), self.clone());
        let (menu_keys, typed, saved) = (self.clone(), self.clone(), self.clone());
        let menu = menu_panel(
            menu,
            Callback::new(move |at: usize| tabs.menu_tab(at)),
            Callback::new(move |at: usize| menu_picks.menu_pick(at)),
            Callback::new(move |()| menu_closes.close_menu()),
            Callback::new(move |key: KeyEvent| {
                menu_keys.menu_key(&key, true);
            }),
            (
                Callback::new(move |path: String| typed.menu_typed(path)),
                Callback::new(move |path: String| saved.menu_saved(path)),
            ),
        );
        // Their keys are theirs, out of reach of the rows' remaps.
        (panel.keys_apart(), menu.keys_apart())
    }
}

/// Every field of `row` as one text in lower case, for a search, and a
/// time as it's shown too ([`Times`]), so either is found. Fields are
/// kept apart, so a match can't span two.
fn row_text(row: &Row, times: &Times) -> String {
    let mut text = String::new();
    for (key, value) in &row.cells {
        text.push_str(&shown(Some(value)).to_lowercase());
        text.push('\n');
        if times.has(key)
            && let Some(time) = time_text(value, times.zone)
        {
            text.push_str(&time);
            text.push('\n');
        }
    }
    text
}

/// The search's matches and the rows the filter keeps, after `touched`
/// changed. A new query or filter tries every row, and a change tries
/// only the rows it touched. They're put in view order again only when
/// that changed.
pub(crate) fn find<H>(model: &Model, st: &mut Kept<H>, touched: &Touched, times: &Times) {
    let same = st.texts_for == *times;
    if st.query.is_empty() {
        st.texts = None;
    } else if let (Some(texts), Touched::Rows(keys), true) = (&mut st.texts, touched, same) {
        for key in keys {
            if let Some(row) = model.get(key) {
                texts.insert(key.clone(), row_text(row, times));
            }
        }
    } else {
        let rows = (0..model.len()).filter_map(|n| model.sorted_row(n));
        st.texts = Some(
            rows.map(|row| (row.key.clone(), row_text(row, times)))
                .collect(),
        );
        st.texts_for.clone_from(times);
    }
    if st.query.is_empty() && st.filter.is_none() {
        st.found = None;
        return;
    }
    // By the filter's JSON, so two values that read alike (`1` and `"1"`)
    // aren't taken for each other.
    let filter = st
        .filter
        .as_ref()
        .map(|f| json!([f.path, f.value, f.any_of]).to_string())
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
        last => {
            let rows = (0..model.len()).filter_map(|n| model.sorted_row(n));
            let mut found = Found {
                asked,
                hits: rows.filter(|r| hit(r)).map(|r| r.key.clone()).collect(),
                moves: 0,
                keys: Vec::new(),
                places: HashMap::new(),
                version: last.map_or(0, |f| f.version),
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

/// Places the cursor and the view in `lines` lines, `cover` of them under
/// a header, going to `selected` first when the code changed it. Gives
/// the view, how many rows are shown, and the cursor's key if it came to
/// a row: the first one, or another after a row went or a search.
pub(crate) fn settle<H: Host>(
    kept: &mut Kept<H>,
    model: &mut Model,
    selected: Option<usize>,
    lines: usize,
    cover: usize,
) -> (View, usize, Option<String>) {
    // A context heard on the channel: the row about the same thing, once.
    // Heard before any rows came, it waits for them.
    let rows_came = !model.is_empty();
    let follow = kept.follow.take_if(|_| rows_came).and_then(|heard| {
        (0..model.len())
            .filter_map(|n| model.sorted_row(n))
            .find(|row| {
                row.context
                    .as_ref()
                    .is_some_and(|c| same_context(c, &heard))
            })
            .map(|row| row.key.clone())
    });
    let follow = kept.go_to.take().or(follow);
    let order = kept.own.order(kept.found.as_ref(), model);
    // Taken only once there are rows to put the cursor on.
    if kept.selected_given != selected && order.len() > 0 {
        kept.selected_given = selected;
        if let Some(i) = selected {
            kept.win.go(&*order, i);
        }
    }
    let before = kept.win.cursor().map(ToOwned::to_owned);
    let place = follow.and_then(|key| order.place(&key));
    if let Some(place) = place {
        kept.win.go(&*order, place);
    }
    let view = kept.win.settle(&*order, lines, cover);
    // The first row the cursor lands on is told too, as a move to it.
    let moved = kept
        .win
        .cursor()
        .filter(|now| before.as_deref() != Some(*now))
        .map(ToOwned::to_owned);
    (view, order.len(), moved)
}

/// Where a List's or a `StreamTable`'s rows come from and where its events go.
pub(crate) struct Wiring<'a> {
    pub(crate) feed: &'a Feed,
    /// Its id, for `source = "…"` in its config section.
    pub(crate) id: Option<&'a str>,
    pub(crate) schema: Option<&'a Value>,
    /// The newest rows kept, the oldest dropped past them; none keeps
    /// every row.
    pub(crate) keep: Option<usize>,
    pub(crate) buffer: Stream,
    pub(crate) taps: &'a Taps,
    pub(crate) events_to: Option<&'a Writer>,
    pub(crate) on_event: Option<&'a Callback<ListEvent>>,
    pub(crate) on_pick: Option<&'a Callback<String>>,
}

/// What every frame of a List or a `StreamTable` starts from.
pub(crate) struct Frame<H> {
    /// The feed it reads: the code's, or the source its config names.
    pub(crate) feed: Feed,
    pub(crate) fed: Rc<RefCell<Fed>>,
    pub(crate) kept: Rc<RefCell<Kept<H>>>,
    pub(crate) sinks: Rc<RefCell<Sinks>>,
    pub(crate) bump: State<u64>,
    /// Whether a container around it draws the lines.
    pub(crate) framed: bool,
    pub(crate) area: Rect,
    pub(crate) focus: Focus,
    pub(crate) now: Duration,
    desktop: Desktop,
}

impl<H: Host> Frame<H> {
    /// The handlers' shared state.
    pub(crate) fn ctl(
        &self,
        on_select: Option<&Callback<String>>,
        on_choose: Option<&Callback<Vec<String>>>,
        multi: bool,
    ) -> Ctl<H> {
        Ctl {
            fed: Rc::clone(&self.fed),
            kept: Rc::clone(&self.kept),
            sinks: Rc::clone(&self.sinks),
            bump: self.bump,
            on_select: on_select.cloned(),
            on_choose: on_choose.cloned(),
            multi,
            focus: self.focus,
            desktop: self.desktop.clone(),
        }
    }
}

/// Feeds the rows and reads what every frame needs, `own` made on the
/// first. `sort` is the code's. It's a hook, call it at the top of a
/// render.
pub(crate) fn use_rows<H: Host>(
    cx: &mut Cx,
    wiring: &Wiring<'_>,
    sort: Option<&(String, Dir)>,
    own: impl FnOnce() -> H,
) -> Frame<H> {
    let resolved = crate::sourced::use_source(cx, wiring.feed, wiring.id);
    let fed = use_feed_keeping(
        cx,
        &resolved,
        wiring.schema,
        wiring.buffer,
        wiring.taps,
        wiring.keep,
    );
    let source = crate::sourced::events_to(cx, &resolved, None);
    let kept = cx
        .use_ref(|| Rc::new(RefCell::new(Kept::new(sort, own()))))
        .borrow()
        .clone();
    let sinks = cx
        .use_ref(|| Rc::new(RefCell::new(Sinks::default())))
        .borrow()
        .clone();
    let bump = cx.use_state(|| 0u64);
    let framed = crate::card::in_card(cx).framed;
    let area = cx.use_area();
    let focus = cx.use_focus();
    let now = cx.now();
    let (desktop, heard) = use_channel(cx);
    let clipboard = cx.use_context::<i3tui_kernel::Clipboard>();
    {
        let mut sinks = sinks.borrow_mut();
        sinks.on_pick = wiring.on_pick.cloned();
        sinks.on_event = wiring.on_event.cloned();
        sinks.source = source;
        sinks.clipboard = clipboard;
        let mut st = kept.borrow_mut();
        sinks.write_to(&mut st.writer, wiring.events_to);
        // A context from the channel moves the cursor and isn't sent back:
        // only a pick broadcasts.
        if let Some(heard) = heard {
            st.follow = Some(heard.into_json());
        }
    }
    Frame {
        feed: resolved,
        fed,
        kept,
        sinks,
        bump,
        framed,
        area,
        focus,
        now,
        desktop,
    }
}

/// `el` on FDC3 channel `channel`, or as it is with none.
pub(crate) fn on_channel(el: Element, channel: Option<Channel>) -> Element {
    match channel {
        Some(channel) => OnChannel::new(channel).child(el).into(),
        None => el,
    }
}

/// What the menu shows of `model` and the feed.
pub(crate) fn facts<'a, H>(
    kept: &'a Kept<H>,
    fed: &'a Fed,
    source: &'a Feed,
    time_first: bool,
    view: Vec<(String, String)>,
) -> Facts<'a> {
    Facts {
        model: &fed.model,
        sort: kept.sort.as_ref(),
        time_first,
        view,
        feed: source,
        read: fed.read,
        skipped: &fed.skipped,
        clashes: &kept.clashes,
        notes: &kept.notes,
        inputs: &kept.inputs,
    }
}

/// `row`'s cells as one object, its fields by key.
fn cells_of(row: &Row) -> Value {
    Value::Object(
        row.cells
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    )
}
