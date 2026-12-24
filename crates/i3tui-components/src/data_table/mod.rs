//! [`DataTable`]: rows that live in a service, asked for a page at a time
//! as you scroll, so a table of millions of rows holds only the few
//! hundred around the view. Where [`StreamTable`](crate::StreamTable)
//! takes rows streamed in, a data table asks a [`DataSource`] for them.

mod cache;
mod edit;
mod live;
pub mod rest;
#[cfg(feature = "rest")]
mod rest_source;
mod source;
mod view;
mod visual;
mod worker;

pub use live::LiveSource;
pub use rest::RestApi;
#[cfg(feature = "rest")]
pub use rest_source::RestSource;
pub use source::{Changed, DataSource, MemorySource, Page, Query, Watch, Watchers};

/// How a person left a table's columns: their order and the sort. Give
/// it back with `.layout(..)` to show a table as it was, and keep what
/// `on_layout` says, in memory or on disk.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableLayout {
    /// The columns' keys, left to right. A key the table doesn't have is
    /// passed over, and a column left out goes after these.
    pub order: Vec<String>,
    /// The column sorted by, if any.
    pub sort: Option<String>,
    /// Whether that sort goes down.
    pub descending: bool,
    /// Whether a search or a filter narrows the rows now: so an empty
    /// table can say nothing matches rather than that there's nothing.
    /// Told, never saved or given back.
    #[serde(default, skip)]
    pub narrowed: bool,
}

impl TableLayout {
    fn of(view: &View) -> Self {
        Self {
            order: view.order.clone(),
            sort: view.sort.as_ref().map(|(key, _)| key.clone()),
            descending: matches!(view.sort, Some((_, Dir::Desc))),
            narrowed: !view.filters.is_empty() || !view.search.is_empty(),
        }
    }
}

/// `columns` in the order `order` gives.
fn ordered(columns: &[Column], order: &[String]) -> Vec<Column> {
    let mut out: Vec<Column> = order
        .iter()
        .filter_map(|key| columns.iter().find(|c| &c.key == key))
        .cloned()
        .collect();
    out.extend(columns.iter().filter(|c| !order.contains(&c.key)).cloned());
    out
}

use std::fmt::Write as _;
use std::sync::Arc;

use i3tui_kernel::{
    Callback, Canvas, Draw, DrawCx, Element, Handled, KeyEvent, KeyMode, MouseEvent, MouseKind,
    element, leaf,
};
use i3tui_text::Editor;
use i3tui_theme::{Zone, use_zone};
use ratatui_core::style::{Modifier, Style};
use serde_json::Value;

use crate::base::{Common, Shrink, Skin, bold, common_options, write, write_fit};
use crate::list::Dir;
use crate::rows::marks::time_text;
use crate::rows::{TableEvent, Writer};
use crate::table::Column;
use cache::{Cache, Row};
use edit::{CHECKED, Editing, History, Saving, UNCHECKED, editable_cell, mark_edits};
use i3tui_kernel::KeyAction;
use view::{Did, Facts, Prompt, View};
use visual::{Out, waits};
use worker::{Arrived, Worker};

/// Rows of a [`DataSource`], a page at a time: the rows in view and
/// half a page either side are fetched in the background as you scroll,
/// and rows not here yet show as `…` until they are.
#[derive(Clone)]
pub struct DataTable {
    props: Props,
    common: Common,
}

/// The source, equal only to itself: a new one starts the table over.
#[derive(Clone)]
struct Source(Arc<dyn DataSource>);

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

// One flag for each part it shows and each way it can be used.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, PartialEq)]
struct Props {
    columns: Vec<Column>,
    source: Source,
    key: String,
    page: usize,
    keep: usize,
    sort: Option<(String, Dir)>,
    on_select: Option<Callback<String>>,
    on_submit: Option<Callback<(String, String)>>,
    start_column: Option<String>,
    on_cursor: Option<Callback<String>>,
    on_position: Option<Callback<(usize, usize)>>,
    on_copy: Option<Callback<String>>,
    on_event: Option<Callback<TableEvent>>,
    events_to: Option<Writer>,
    on_error: Option<Callback<Option<String>>>,
    layout: Option<TableLayout>,
    on_layout: Option<Callback<TableLayout>>,
    upper: bool,
    quiet_headings: bool,
    bar: bool,
    editable: bool,
}

impl DataTable {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the row below"),
        KeyAction::new("prev", &["k", "Up"], "the row above"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new("page-up", &["PageUp", "Ctrl-b"], "a page up"),
        KeyAction::new(
            "first",
            &["Home", "g g"],
            "the first row, or row n after a count",
        ),
        KeyAction::new(
            "last",
            &["End", "G"],
            "the last row, or row n after a count",
        ),
        KeyAction::new("top", &["H"], "the top row in view"),
        KeyAction::new("middle", &["M"], "the middle row in view"),
        KeyAction::new("bottom", &["L"], "the bottom row in view"),
        KeyAction::new("centre", &["z z"], "scroll the row to the middle").moves(),
        KeyAction::new("to-top", &["z t"], "scroll the row to the top").moves(),
        KeyAction::new("to-bottom", &["z b"], "scroll the row to the bottom").moves(),
        KeyAction::new("count", &["1-9"], "a count before a move"),
        KeyAction::new("left", &["h", "Left", "b"], "the column before"),
        KeyAction::new("right", &["l", "Right", "w"], "the column after"),
        KeyAction::new("first-col", &["0", "^"], "the first column"),
        KeyAction::new("last-col", &["$"], "the last column"),
        KeyAction::new("sort", &["s"], "sort by the column"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("filter", &["f"], "filter the column"),
        KeyAction::new(
            "like",
            &["*"],
            "only the rows like this cell, or all of them again",
        ),
        KeyAction::new("clear", &["F"], "clear the search and filters"),
        KeyAction::new("reload", &["r"], "fetch the rows again").moves(),
        KeyAction::new(
            "pick",
            &["Enter"],
            "pick the row, or edit the cell when editable",
        ),
        KeyAction::new(
            "visual",
            &["v"],
            "visual mode: choose the rows from here as you move",
        ),
        KeyAction::new(
            "yank",
            &["y"],
            "in visual mode, copy the rows chosen; else the cell or the selection",
        ),
        KeyAction::new(
            "select-cells",
            &["Ctrl-v"],
            "select cells from here, till Esc",
        ),
        KeyAction::new(
            "select-rows",
            &["V", "Shift-Space"],
            "select whole rows from here, till Esc",
        ),
        KeyAction::new(
            "select-columns",
            &["Ctrl-Space"],
            "select whole columns from here, till Esc",
        ),
        KeyAction::new("edit", &["F2", "i", "a"], "edit the cell, when editable"),
        KeyAction::new("copy", &["Ctrl-c"], "copy the cell or the selection"),
        KeyAction::new(
            "copy-row",
            &["Y", "y y"],
            "copy the row, tabs between its cells",
        ),
        KeyAction::new("undo", &["Ctrl-z", "u"], "take back the last change"),
        KeyAction::new(
            "fill-down",
            &["Ctrl-d"],
            "fill the selection down, when editable",
        ),
        KeyAction::new("add", &["o", "O"], "add a row, when editable"),
        KeyAction::new(
            "delete",
            &["D", "Delete", "d d"],
            "delete the row, asked first, when editable",
        ),
        KeyAction::new(
            "redo",
            &["Ctrl-y", "Ctrl-Shift-z", "Ctrl-r"],
            "make the last change again",
        ),
    ];

    /// The `columns` of `source`'s rows, keyed by their `key` field.
    #[must_use]
    pub fn new(columns: impl IntoIterator<Item = Column>, source: impl DataSource) -> Self {
        Self::shared(columns, Arc::new(source))
    }

    /// The same, from a source shared with other code: the app's own
    /// handle to it, say, to change rows the table then fetches again.
    #[must_use]
    pub fn shared(columns: impl IntoIterator<Item = Column>, source: Arc<dyn DataSource>) -> Self {
        Self {
            props: Props {
                columns: columns.into_iter().collect(),
                source: Source(source),
                key: "key".to_owned(),
                page: 100,
                keep: 20,
                sort: None,
                on_select: None,
                on_submit: None,
                start_column: None,
                on_cursor: None,
                on_position: None,
                on_copy: None,
                on_event: None,
                events_to: None,
                on_error: None,
                layout: None,
                on_layout: None,
                upper: true,
                quiet_headings: false,
                bar: true,
                editable: false,
            },
            common: Common::default(),
        }
    }

    /// The field that keys a row, `key` by default.
    #[must_use]
    pub fn key_field(mut self, field: impl Into<String>) -> Self {
        self.props.key = field.into();
        self
    }

    /// Rows asked for at a time, 100 by default.
    #[must_use]
    pub fn page_size(mut self, rows: usize) -> Self {
        self.props.page = rows.max(1);
        self
    }

    /// The most pages held, 20 by default: those farthest from the view
    /// go first.
    #[must_use]
    pub fn keep_pages(mut self, pages: usize) -> Self {
        self.props.keep = pages.max(2);
        self
    }

    /// The order asked of the source at first: by column `key`, `dir`
    /// way.
    #[must_use]
    pub fn sorted_by(mut self, key: &str, dir: Dir) -> Self {
        self.props.sort = Some((key.to_owned(), dir));
        self
    }

    /// Called with a row's key when you press Enter on it.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_select = Some(Callback::new(f));
        self
    }

    /// Called with a row's key and the key of the column the cursor is
    /// in, when you press Enter on a cell or click one: for a table whose
    /// columns lead to different places.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.props.on_submit = Some(Callback::new(move |(row, col)| f(row, col)));
        self
    }

    /// The column the cursor starts in, by key: the first unless set.
    #[must_use]
    pub fn start_column(mut self, key: &str) -> Self {
        self.props.start_column = Some(key.to_owned());
        self
    }

    /// Called with the key of the row the cursor is on, each time it
    /// comes to another one, the first included.
    #[must_use]
    pub fn on_cursor(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_cursor = Some(Callback::new(f));
        self
    }

    /// Called with the cursor's row, from 1, and how many rows there are,
    /// each time either changes, once the total is known.
    #[must_use]
    pub fn on_position(mut self, f: impl Fn(usize, usize) + 'static) -> Self {
        self.props.on_position = Some(Callback::new(move |(at, of)| f(at, of)));
        self
    }

    /// Called with the text `y` or `Y` copied, as well as its going on
    /// the clipboard.
    #[must_use]
    pub fn on_copy(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_copy = Some(Callback::new(f));
        self
    }

    /// Called with each `pick`, `copy` and `mode`, the same events a
    /// [`StreamTable`](crate::StreamTable) sends: a pick in visual mode
    /// has the chosen rows' keys in `values.chosen` and their cells in
    /// `values.cells`.
    #[must_use]
    pub fn on_event(mut self, f: impl Fn(&TableEvent) + 'static) -> Self {
        self.props.on_event = Some(Callback::new(move |e: TableEvent| f(&e)));
        self
    }

    /// Writes every event to `w`, one line of JSON each, the same ones
    /// [`DataTable::on_event`] is called with. It stops when a write
    /// fails.
    #[must_use]
    pub fn events_to(mut self, w: impl std::io::Write + Send + 'static) -> Self {
        self.props.events_to = Some(Writer::new(w));
        self
    }

    /// Called when the source fails to give rows, with why, and with
    /// none once it gives them again: once each time, however many pages
    /// failed, so an app can say it in one place. With it, the table
    /// leaves the reason off its own status line.
    #[must_use]
    pub fn on_error(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.props.on_error = Some(Callback::new(f));
        self
    }

    /// The columns' order and the sort to start with, as `on_layout` gave
    /// them: the table as it was left. A sort given here wins over
    /// `sorted_by`.
    #[must_use]
    pub fn layout(mut self, layout: TableLayout) -> Self {
        self.props.layout = Some(layout);
        self
    }

    /// Called when a heading is dragged to another place or the sort
    /// changes, with the columns' order and the sort as they are now.
    #[must_use]
    pub fn on_layout(mut self, f: impl Fn(TableLayout) + 'static) -> Self {
        self.props.on_layout = Some(Callback::new(f));
        self
    }

    /// Its cells edited in place: Enter, F2 or `i` edits the cell under
    /// the cursor, and leaving it asks the source to save it
    /// ([`DataSource::update`]). The row's key isn't edited. A change the
    /// source refuses is taken back, its cell red, and why is said under
    /// the rows. Off by default.
    #[must_use]
    pub const fn editable(mut self, editable: bool) -> Self {
        self.props.editable = editable;
        self
    }

    /// Headings in upper case, as given to the columns otherwise. On by
    /// default.
    #[must_use]
    pub const fn upper_headings(mut self, upper: bool) -> Self {
        self.props.upper = upper;
        self
    }

    /// The headings only while it has the focus, as a `StreamTable`'s by
    /// default: their line stays, blank, so the rows don't move. Off by
    /// default.
    #[must_use]
    pub const fn headings_when_focused(mut self, on: bool) -> Self {
        self.props.quiet_headings = on;
        self
    }

    /// The status line under the rows: where the cursor is, the search,
    /// the filters. On by default; off, it still shows while a search or
    /// a filter is typed, a delete is asked about, a change refused or
    /// chosen rows are waited for.
    #[must_use]
    pub fn bar(mut self, on: bool) -> Self {
        self.props.bar = on;
        self
    }

    common_options!(own events);
}

impl From<DataTable> for Element {
    fn from(table: DataTable) -> Self {
        table.common.apply(element(imp::DataTable, table.props))
    }
}

/// A cell's text.
fn cell(column: &Column, row: &Value, zone: Zone) -> String {
    let value = row.get(&column.key);
    if column.kind == "time"
        && let Some(text) = value.and_then(|v| time_text(v, zone))
    {
        return text;
    }
    if column.kind == "bool" {
        let on = value.is_some_and(|v| match v {
            Value::Bool(on) => *on,
            Value::Number(_) => i3tui_rows::number_of(v).is_some_and(|n| n.get().abs() > 0.0),
            Value::String(s) => matches!(s.to_lowercase().as_str(), "true" | "yes" | "1"),
            _ => false,
        });
        return if on { CHECKED } else { UNCHECKED }.to_owned();
    }
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// Each column's width in `room` cells, a cell between them: those given
/// a width keep it, numbers take 10 and times 19, and the rest share
/// what's left.
fn widths(columns: &[Column], room: u16) -> Vec<u16> {
    let gaps = u16::try_from(columns.len().saturating_sub(1)).unwrap_or(u16::MAX);
    let room = room.saturating_sub(gaps);
    let fixed = |c: &Column| {
        c.width.or(match c.kind {
            "number" if !c.fill => Some(10),
            "time" if !c.fill => Some(19),
            _ => None,
        })
    };
    let taken: u16 = columns
        .iter()
        .filter_map(fixed)
        .fold(0, u16::saturating_add);
    let free = columns.iter().filter(|c| fixed(c).is_none()).count();
    let share = if free == 0 {
        0
    } else {
        room.saturating_sub(taken) / u16::try_from(free).unwrap_or(1)
    };
    columns.iter().map(|c| fixed(c).unwrap_or(share)).collect()
}

/// One line of the grid: its cells, how they're drawn, and the style
/// across the whole line (the cursor's).
#[derive(Clone, Debug, PartialEq)]
struct Line {
    cells: Vec<String>,
    style: Style,
    across: Option<Style>,
    /// The cell the cursor is on, and how it's drawn.
    focus: Option<(usize, Style)>,
    /// A cell whose change was refused, and how it's drawn.
    red: Option<(usize, Style)>,
    /// The columns of it selected, first to last, and how they're drawn.
    span: Option<(usize, usize, Style)>,
}

/// The grid drawn: a heading line, then the rows, then where you are.
#[derive(Clone, Debug, PartialEq)]
struct Grid {
    widths: Vec<u16>,
    right: Vec<bool>,
    heading: Line,
    lines: Vec<Line>,
    /// The filter row under the headings, while it's open.
    filters: Option<FilterRow>,
    /// The status line, when it shows.
    status: Option<(String, Style)>,
}

/// The filter row: each column's box, the one typed in and where in it.
#[derive(Clone, Debug, PartialEq)]
struct FilterRow {
    boxes: Vec<String>,
    at: usize,
    /// A byte offset into the box typed in.
    cursor: usize,
    field: Style,
    focus: Style,
    muted: Style,
    caret: Style,
}

impl Grid {
    fn line(&self, c: &mut Canvas<'_>, y: u16, line: &Line) {
        let width = c.area().width;
        if let Some(across) = line.across {
            write(c, (0, y), &" ".repeat(usize::from(width)), width, across);
        }
        let mut x = 0u16;
        for (n, ((text, w), right)) in line
            .cells
            .iter()
            .zip(&self.widths)
            .zip(&self.right)
            .enumerate()
        {
            let room = (*w).min(width.saturating_sub(x));
            let pad = if *right {
                room.saturating_sub(i3tui_text::cells::width(text).get())
            } else {
                0
            };
            let mut style = line.across.map_or(line.style, |a| a.patch(line.style));
            if let Some((at, focus)) = line.focus
                && at == n
            {
                style = style.patch(focus);
                write(c, (x, y), &" ".repeat(usize::from(room)), room, style);
            }
            if let Some((first, last, picked)) = line.span
                && (first..=last).contains(&n)
                && line.focus.is_none_or(|(at, _)| at != n)
            {
                style = style.patch(picked);
                write(c, (x, y), &" ".repeat(usize::from(room)), room, style);
            }
            if let Some((at, red)) = line.red
                && at == n
            {
                style = style.patch(red);
            }
            write_fit(c, (x + pad, y), text, room - pad, Shrink::End, style);
            x = x.saturating_add(*w).saturating_add(1);
        }
    }
}

impl Grid {
    /// The filter row at `y`: a box under each heading, `≈` in an empty
    /// one, the one typed in lit with its caret.
    fn filter_row(&self, c: &mut Canvas<'_>, y: u16, row: &FilterRow) {
        let width = c.area().width;
        let mut x = 0u16;
        let mut here = None;
        for (n, (text, w)) in row.boxes.iter().zip(&self.widths).enumerate() {
            let room = (*w).min(width.saturating_sub(x));
            if room == 0 {
                break;
            }
            if n == row.at {
                here = Some((x, room, text));
            } else {
                write(c, (x, y), &" ".repeat(usize::from(room)), room, row.field);
                if text.is_empty() {
                    write(c, (x, y), "≈", room, row.muted.patch(row.field));
                } else {
                    write_fit(c, (x, y), text, room, Shrink::End, row.field);
                }
            }
            x = x.saturating_add(*w).saturating_add(1);
        }
        // The box typed in last, over its neighbours when what's typed
        // is wider than its column, so all of it shows.
        if let Some((x, room, text)) = here {
            let need = i3tui_text::cells::width(text).get().saturating_add(1);
            let room = room.max(need).min(width.saturating_sub(x));
            write(c, (x, y), &" ".repeat(usize::from(room)), room, row.focus);
            let before = text.get(..row.cursor).unwrap_or(text);
            let shown = i3tui_text::cells::width(before).get();
            // Past the room, the end of what's typed shows.
            let skip = shown.saturating_sub(room.saturating_sub(1));
            let (_, tail) = i3tui_text::cells::CellStr::new(text).split(skip);
            write(c, (x, y), tail.as_str(), room, row.focus);
            write(c, (x + shown - skip, y), "▏", 1, row.caret.patch(row.focus));
        }
    }
}

impl Draw for Grid {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        self.line(c, 0, &self.heading);
        let rows_end = if self.status.is_some() {
            area.height.saturating_sub(1)
        } else {
            area.height
        };
        let first = if let Some(row) = &self.filters {
            self.filter_row(c, 1, row);
            2
        } else {
            1
        };
        for (y, line) in (first..rows_end).zip(&self.lines) {
            self.line(c, y, line);
        }
        if let Some((text, style)) = &self.status {
            write(c, (0, area.height - 1), text, area.width, *style);
        }
    }
}

/// `n` with thousands apart: 12,345.
fn grouped(n: usize) -> String {
    let digits: Vec<char> = n.to_string().chars().collect();
    let mut out = String::new();
    for (i, d) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*d);
    }
    out
}

/// The lines for `rows`, the cursor on row `at`, whether any is still on
/// its way, and why the first that failed did.
fn grid_lines(
    cache: &Cache,
    p: &Props,
    skin: &Skin,
    zone: Zone,
    rows: std::ops::Range<usize>,
    (at, col): (usize, usize),
) -> (Vec<Line>, bool, Option<String>) {
    let mut lines = Vec::new();
    let mut loading = false;
    let mut failed = None;
    for i in rows {
        let across = (i == at).then(|| skin.cursor());
        let (cells, style) = match cache.row(i) {
            Row::Past => break,
            Row::Loaded(row) => {
                let style = if i == at {
                    skin.text().patch(bold())
                } else {
                    skin.text()
                };
                (
                    p.columns.iter().map(|c| cell(c, row, zone)).collect(),
                    style,
                )
            }
            Row::Stale(row) => {
                loading = true;
                (
                    p.columns.iter().map(|c| cell(c, row, zone)).collect(),
                    skin.muted(),
                )
            }
            Row::Loading => {
                loading = true;
                (
                    p.columns.iter().map(|_| "…".to_owned()).collect(),
                    skin.muted(),
                )
            }
            Row::Failed(why) => {
                // Said once, on the status line, not on every row.
                failed.get_or_insert_with(|| why.to_owned());
                (Vec::new(), skin.muted())
            }
        };
        let focus = (i == at).then(|| (col, skin.chosen()));
        lines.push(Line {
            cells,
            style,
            across,
            focus,
            red: None,
            span: None,
        });
    }
    (lines, loading, failed)
}

/// The line under the rows, or why the rows can't be fetched when
/// nobody else is told: `(loading, stale)` as the cache stands.
fn said(
    view: &View,
    p: &Props,
    total: Option<usize>,
    (loading, stale): (bool, bool),
    failed: Option<String>,
) -> String {
    match failed.filter(|_| p.on_error.is_none() && view.prompt.is_none()) {
        Some(why) => format!("can't fetch rows: {why}"),
        None => status(view, &p.columns, total, loading, stale),
    }
}

/// The line under the rows: what's typed, while it is, else where you
/// are and what's asked of the source.
fn status(
    view: &View,
    columns: &[Column],
    total: Option<usize>,
    loading: bool,
    stale: bool,
) -> String {
    let at = view.row;
    // A column without a name, like a mark's, by its key.
    let name = |n: usize| {
        columns.get(n).map_or("", |c| {
            if c.name.trim().is_empty() {
                c.key.as_str()
            } else {
                c.name.as_str()
            }
        })
    };
    if let Some(prompt) = &view.prompt {
        // The cursor where it is in the line, not always at its end.
        return match prompt {
            Prompt::Search(ed) => {
                let (before, after) = ed.split();
                format!("/{before}▏{after}  Enter searches, Esc leaves it")
            }
            Prompt::Filters(n, _) => format!(
                "filter {}: Tab the next column, Enter filters, Esc leaves it",
                name(*n)
            ),
        };
    }
    if let Some(row) = &view.deleting {
        return format!("delete row {row}? y deletes it, any other key keeps it");
    }
    if let Some(edit) = &view.edit {
        let (before, after) = edit.editor.split();
        return format!(
            "{}: {before}▏{after}  Enter saves, Esc leaves it",
            name(edit.col)
        );
    }
    if let Some(refused) = &view.refused {
        let said = format!("{} not saved: {}", name(refused.col), refused.why);
        return match &view.note {
            Some(note) => format!("{note}  {said}"),
            None => said,
        };
    }
    let mut status = match total {
        None => "fetching…".to_owned(),
        Some(0) => "no rows".to_owned(),
        Some(total) => format!("row {} of {}", grouped(at + 1), grouped(total)),
    };
    if let Some((first, last)) = view.chosen() {
        let _ = write!(status, "  {} chosen", grouped(last - first + 1));
    }
    if !view.search.is_empty() {
        let _ = write!(status, "  /{}", view.search);
    }
    for (key, text) in &view.filters {
        let name = columns
            .iter()
            .find(|c| &c.key == key)
            .map_or(key.as_str(), |c| c.name.as_str());
        let _ = write!(status, "  {name}≈{text}");
    }
    if !view.search.is_empty() || !view.filters.is_empty() {
        status.push_str("  (F clears)");
    }
    if let Some(note) = &view.note {
        let _ = write!(status, "  {note}");
    }
    if stale {
        status.push_str("  asking for the new order…");
    } else if loading && total.is_some() {
        status.push_str("  fetching…");
    }
    status
}

/// The heading line as it shows: blank, its line kept, while the table
/// hasn't the focus and wants its headings only then.
fn shown_heading(p: &Props, view: &View, skin: &Skin, holds: bool) -> Line {
    if p.quiet_headings && !holds {
        return Line {
            cells: Vec::new(),
            style: Style::new(),
            across: None,
            focus: None,
            red: None,
            span: None,
        };
    }
    heading(&p.columns, view, skin, p.upper)
}

/// The filter row as drawn, while it's open.
fn filter_row(v: &View, skin: &Skin) -> Option<FilterRow> {
    let Some(Prompt::Filters(at, eds)) = &v.prompt else {
        return None;
    };
    let cursor = eds.get(*at).map_or(0, |ed| ed.cursor().1);
    Some(FilterRow {
        boxes: eds.iter().map(Editor::text).collect(),
        at: *at,
        cursor,
        field: skin
            .text()
            .patch(Style::new().add_modifier(Modifier::UNDERLINED)),
        focus: skin.cursor(),
        muted: skin.muted(),
        caret: skin.ink(skin.glow()),
    })
}

/// The headings: the sorted column marked `▲` or `▼`, a filtered one `≈`.
fn heading(columns: &[Column], view: &View, skin: &Skin, upper: bool) -> Line {
    let cells = columns
        .iter()
        .map(|c| {
            let mut name = if upper {
                c.name.to_uppercase()
            } else {
                c.name.clone()
            };
            if view.filter(&c.key).is_some() {
                name.push('≈');
            }
            match &view.sort {
                Some((key, Dir::Asc)) if *key == c.key => name.push_str(" ▲"),
                Some((key, Dir::Desc)) if *key == c.key => name.push_str(" ▼"),
                _ => {}
            }
            name
        })
        .collect();
    Line {
        cells,
        style: skin.muted().patch(bold()),
        across: None,
        focus: Some((view.col, skin.text().patch(bold()))),
        red: None,
        span: None,
    }
}

/// The column at `x` cells from the left, a cell between columns.
fn column_at(widths: &[u16], x: u16) -> Option<usize> {
    let mut left = 0u16;
    for (n, w) in widths.iter().enumerate() {
        let right = left.saturating_add(*w);
        if x >= left && x < right {
            return Some(n);
        }
        left = right.saturating_add(1);
    }
    None
}

/// Row `at`'s key, when it's here.
fn key_of(cache: &Cache, at: usize, field: &str) -> Option<String> {
    match cache.row(at) {
        Row::Loaded(row) => row.get(field).map(|k| match k {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        }),
        _ => None,
    }
}

/// What the mouse does: the wheel moves three rows, a click on a heading
/// sorts by it, a heading dragged moves its column, a click on a row puts
/// the cursor on that cell.
fn on_mouse(
    view: State<View>,
    last: Option<usize>,
    height: usize,
    area: Rect,
    widths: Vec<u16>,
    keys: Vec<String>,
    out: Out,
) -> impl Fn(&MouseEvent) -> Handled + 'static {
    move |mouse: &MouseEvent| {
        let mut now = view.get();
        let was = now.visual();
        let clamp = |to: usize| last.map_or(to, |last| to.min(last));
        match mouse.kind {
            MouseKind::ScrollDown => now.row = clamp(now.row + 3),
            MouseKind::ScrollUp => now.row = now.row.saturating_sub(3),
            MouseKind::Drag => {
                let Some((from, _)) = now.drag else {
                    return Handled::No;
                };
                let Some(to) = column_at(&widths, mouse.x.saturating_sub(area.x)) else {
                    return Handled::Yes;
                };
                if to != from && to < keys.len() {
                    let mut order = keys.clone();
                    let key = order.remove(from);
                    order.insert(to, key);
                    // The cursor and an open edit stay on their columns.
                    let moved = |col: usize| {
                        let at = keys
                            .get(col)
                            .and_then(|k| order.iter().position(|o| o == k));
                        at.unwrap_or(col)
                    };
                    now.col = moved(now.col);
                    if let Some(edit) = &mut now.edit {
                        edit.col = moved(edit.col);
                    }
                    now.order = order;
                    now.drag = Some((to, true));
                }
            }
            MouseKind::Up => match now.drag.take() {
                // Let go where it was: a click, which sorts.
                Some((at, false)) => {
                    let Some(key) = keys.get(at) else {
                        return Handled::No;
                    };
                    now.sort_by(key);
                    now.row = 0;
                    now.scroll.set(0);
                }
                Some(_) => {}
                None => return Handled::No,
            },
            MouseKind::Down => {
                // A click is no yes to deleting.
                if let Some(row) = now.deleting.take() {
                    now.note = Some(format!("kept {row}"));
                }
                let y = mouse.y.saturating_sub(area.y);
                let col = column_at(&widths, mouse.x.saturating_sub(area.x));
                // The filter row, while open, is the row under the headings.
                let boxes = u16::from(matches!(now.prompt, Some(Prompt::Filters(..))));
                if y == 0 {
                    // Sorts if let go here, moves the column if dragged.
                    let Some(at) = col.filter(|n| *n < keys.len()) else {
                        return Handled::No;
                    };
                    now.drag = Some((at, false));
                } else if boxes == 1 && y == 1 {
                    // A box: typed in from here on.
                    if let (Some(Prompt::Filters(at, eds)), Some(n)) = (&mut now.prompt, col)
                        && n < eds.len()
                    {
                        *at = n;
                    }
                } else if usize::from(y - boxes) <= height {
                    now.row = clamp(now.scroll.top() + usize::from(y - boxes) - 1);
                    now.col = col.unwrap_or(now.col);
                    now.clicks = now.clicks.wrapping_add(1);
                    // A second press on the same cell soon after: a double
                    // click, which picks the row as Enter does.
                    let here = (now.row, now.col);
                    let double = now
                        .pressed
                        .take()
                        .is_some_and(|(r, c, at)| (r, c) == here && at.elapsed() <= DOUBLE_CLICK);
                    if double {
                        now.doubles = now.doubles.wrapping_add(1);
                    } else {
                        now.pressed = Some((here.0, here.1, std::time::Instant::now()));
                    }
                } else {
                    return Handled::No;
                }
            }
            MouseKind::Move => return Handled::No,
        }
        out.mode(was, &now);
        view.set(now);
        Handled::Yes
    }
}

/// Text pasted into the line or the cell being typed, else, when the
/// table is editable, on the cursor's cell and those after it, out of
/// visual mode.
fn on_paste(
    view: State<View>,
    saving: Option<Saving>,
    out: Out,
) -> impl Fn(&str) -> Handled + 'static {
    move |text: &str| {
        let mut now = view.get();
        if !now.paste(text) {
            let Some(saving) = &saving else {
                return Handled::No;
            };
            now.refused = None;
            let was = now.visual();
            now.end_visual();
            out.mode(was, &now);
            saving.paste(text, &mut now);
        }
        view.set(now);
        Handled::Yes
    }
}

/// What the keys need, for [`on_key`].
struct Keys {
    view: State<View>,
    last: Option<usize>,
    page: usize,
    columns: Vec<String>,
    editable: Option<(String, String, Editing)>,
    rows: bool,
    selected: Option<String>,
    /// There are rows.
    any: bool,
    saving: Saving,
    out: Out,
}

/// What the keys do: the view's keys, then what they ask for: a pick, a
/// save, a copy, undo and redo.
fn on_key(k: Keys) -> impl Fn(&KeyEvent) -> Handled + 'static {
    move |key: &KeyEvent| {
        let mut now = k.view.get();
        let facts = Facts {
            last: k.last,
            page: k.page,
            columns: &k.columns,
            cell: k.editable.clone(),
            row: k.selected.clone(),
            editable: k.rows,
            any: k.any,
        };
        let was = now.visual();
        let did = now.key(key, &facts);
        k.out.mode(was, &now);
        match did {
            Did::No => return Handled::No,
            Did::Pick => k.out.pick(&mut now, true),
            Did::Yank => k.out.yank(&mut now),
            Did::Copy(take) => {
                k.out.copy(take, &mut now);
            }
            Did::Save(save) => {
                now.saves = now.saves.wrapping_add(1);
                k.saving.save(&save, &mut now);
            }
            Did::FillDown => match now.range() {
                Some(range) => k.saving.fill_down(range, &mut now),
                None => now.note = Some("select cells first: Shift and the arrows".into()),
            },
            Did::Clear => {
                if let Some(range) = now.range() {
                    k.saving.clear(range, &mut now);
                }
            }
            Did::Add => k.saving.add(&mut now),
            Did::Reload => {
                k.saving.cache.borrow_mut().renew();
                // Drawn again, which fetches them.
                now.saves = now.saves.wrapping_add(1);
            }
            Did::Like => k.saving.like(&mut now),
            Did::Delete(row) => k.saving.delete(row, &mut now),
            Did::Undo => k.saving.undo(false, &mut now),
            Did::Redo => k.saving.undo(true, &mut now),
            Did::Changed => {}
        }
        k.view.set(now);
        Handled::Yes
    }
}

/// How soon a second press on the same cell makes a double click.
const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(500);

mod imp {
    use super::{
        Arrived, Cache, Component, Cx, Dir, Element, Grid, History, KeyMode, Keys, Line, Out,
        Prompt, Props, Saving, Skin, TableLayout, View, Worker, Zone, editable_cell, filter_row,
        grid_lines, key_of, leaf, mark_edits, on_key, on_mouse, on_paste, ordered, said,
        shown_heading, use_zone, waits, widths,
    };

    pub(super) struct DataTable;

    /// `on_layout` told of the columns' order and sort when they changed
    /// from what it was told last.
    fn tell_layout(
        told: &i3tui_kernel::Ref<TableLayout>,
        view: &View,
        on_layout: Option<&i3tui_kernel::Callback<TableLayout>>,
    ) {
        let now = TableLayout::of(view);
        if *told.borrow() != now {
            told.borrow_mut().clone_from(&now);
            crate::base::fire(on_layout, now);
        }
    }

    /// `on_cursor` told of the cursor's row when it isn't the one it was
    /// told last.
    fn tell_cursor(
        told: &i3tui_kernel::Ref<Option<String>>,
        row: Option<&String>,
        on_cursor: Option<&i3tui_kernel::Callback<String>>,
    ) {
        if let Some(key) = row
            && told.borrow().as_ref() != Some(key)
        {
            *told.borrow_mut() = Some(key.clone());
            crate::base::fire(on_cursor, key.clone());
        }
    }

    /// What the callers were told last: the cursor's row, its place, and
    /// the clicks seen.
    struct Told(
        i3tui_kernel::Ref<Option<String>>,
        i3tui_kernel::Ref<Option<(usize, usize)>>,
        i3tui_kernel::Ref<u32>,
        i3tui_kernel::Ref<u32>,
    );

    impl Told {
        fn new(cx: &mut Cx) -> Self {
            Self(
                cx.use_ref(|| None),
                cx.use_ref(|| None),
                cx.use_ref(|| 0),
                cx.use_ref(|| 0),
            )
        }

        /// Tells each caller what changed since it was told, and gives
        /// whether a double click is still to pick its row.
        fn tell(&self, p: &Props, v: &View, row: Option<&String>, total: Option<usize>) -> bool {
            tell_cursor(&self.0, row, p.on_cursor.as_ref());
            tell_position(&self.1, v.row, total, p.on_position.as_ref());
            let pick_cell = cell_pick(p, v);
            tell_click(&self.2, v.clicks, row, pick_cell.as_ref());
            std::mem::replace(&mut *self.3.borrow_mut(), v.doubles) != v.doubles
        }
    }

    /// What a pick tells `on_submit`, if anything: it, and the key
    /// of the column the cursor is in.
    fn cell_pick(
        p: &Props,
        v: &View,
    ) -> Option<(i3tui_kernel::Callback<(String, String)>, String)> {
        let cell = p.on_submit.clone()?;
        // The columns are in the order shown by now.
        let col = p.columns.get(v.col)?.key.clone();
        Some((cell, col))
    }

    /// A click on a row picks its cell, once for each click.
    fn tell_click(
        told: &i3tui_kernel::Ref<u32>,
        clicks: u32,
        row: Option<&String>,
        pick: Option<&(i3tui_kernel::Callback<(String, String)>, String)>,
    ) {
        if *told.borrow() == clicks {
            return;
        }
        *told.borrow_mut() = clicks;
        if let (Some(key), Some((cell, col))) = (row, pick) {
            cell.call((key.clone(), col.clone()));
        }
    }

    /// `on_position` told of the cursor's row and the total when either
    /// changed, once the total is known.
    fn tell_position(
        told: &i3tui_kernel::Ref<Option<(usize, usize)>>,
        row: usize,
        total: Option<usize>,
        on_position: Option<&i3tui_kernel::Callback<(usize, usize)>>,
    ) {
        let Some(total) = total else { return };
        let position = (if total == 0 { 0 } else { row + 1 }, total);
        if *told.borrow() != Some(position) {
            *told.borrow_mut() = Some(position);
            crate::base::fire(on_position, position);
        }
    }

    /// Whether the status line shows (while it's asked for, or while a
    /// search or filter is typed, a delete asked, a change refused or
    /// chosen rows waited for), and the rows left under the heading line
    /// in `tall` lines.
    fn rows_room(p: &Props, v: &View, tall: u16) -> (bool, usize) {
        let bar =
            p.bar || v.prompt.is_some() || v.deleting.is_some() || v.refused.is_some() || v.short;
        let filters = u16::from(matches!(v.prompt, Some(Prompt::Filters(..))));
        (
            bar,
            usize::from(tall.saturating_sub(1 + filters + u16::from(bar))).max(1),
        )
    }

    /// The view it starts with: the layout given, else the code's sort.
    fn first_view(p: &Props) -> View {
        let mut view = first_order(p);
        // The cursor starts in the column asked for, as shown.
        let shown = ordered(&p.columns, &view.order);
        view.col = match &p.start_column {
            Some(key) => shown.iter().position(|c| &c.key == key).unwrap_or(0),
            // Not on a mark's column, one with no name: the first named.
            None => shown
                .iter()
                .position(|c| !c.name.trim().is_empty())
                .unwrap_or(0),
        };
        view
    }

    /// The first view's sort and column order: as left, else as set.
    fn first_order(p: &Props) -> View {
        match &p.layout {
            Some(layout) => View {
                sort: layout.sort.clone().map(|key| {
                    let dir = if layout.descending {
                        Dir::Desc
                    } else {
                        Dir::Asc
                    };
                    (key, dir)
                }),
                order: layout.order.clone(),
                ..View::default()
            },
            None => View {
                sort: p.sort.clone(),
                ..View::default()
            },
        }
    }

    /// A source whose rows change by themselves says so, at most once a
    /// frame however often: what's here when it did. It's watched before
    /// the first rows are asked for, so no change falls between the two.
    fn use_watch(cx: &mut Cx, p: &Props) -> Vec<()> {
        let (said, changes) = cx.use_stream::<()>(i3tui_kernel::Stream::new());
        let watched = cx.use_ref(|| None);
        let same = matches!(&*watched.borrow(), Some((source, _)) if *source == p.source);
        if !same {
            let now = p.source.0.watch(std::sync::Arc::new(move || {
                let _ = said.send(());
            }));
            // The old watch goes outside the borrow.
            let old = watched.borrow_mut().replace((p.source.clone(), now));
            drop(old);
        }
        changes
    }

    /// The pages that came, into `cache`; a failure, or rows again after
    /// one, told to `on_error` once (`told` keeps what it was last told).
    /// A new source: its own thread, and every page again.
    fn keep_source(
        cx: &mut Cx,
        p: &Props,
        worker: &i3tui_kernel::Ref<Worker>,
        cache: &i3tui_kernel::Ref<Cache>,
        history: &i3tui_kernel::Ref<History>,
        view: &mut View,
    ) {
        let source_for = cx.use_ref(|| p.source.clone());
        if *source_for.borrow() != p.source {
            *source_for.borrow_mut() = p.source.clone();
            *worker.borrow_mut() = Worker::start(std::sync::Arc::clone(&p.source.0), cx.sender());
            cache.borrow_mut().forget();
            view.end_visual();
            // What was done to the old source's rows is nothing to the new.
            *history.borrow_mut() = History::default();
            view.edit = None;
            view.deleting = None;
            view.refused = None;
        }
    }

    /// The rows' lines, timed as the `rows` span, with how many rows
    /// there are as the `rows_total` gauge.
    fn measured_lines(
        cx: &Cx,
        cache: &Cache,
        (p, skin, zone): (&Props, &Skin, Zone),
        rows: std::ops::Range<usize>,
        cursor: (usize, usize),
    ) -> (Vec<Line>, bool, Option<String>) {
        if let Some(total) = cache.total() {
            cx.gauge("rows_total")
                .set(f64::from(u32::try_from(total).unwrap_or(u32::MAX)));
        }
        let _span = cx.span("rows");
        grid_lines(cache, p, skin, zone, rows, cursor)
    }

    /// What the pages that came say of the source, for instrumentation:
    /// how many, how many failed, and how long each took.
    fn measure_pages(cx: &Cx, pages: &[super::worker::Done]) {
        if pages.is_empty() {
            return;
        }
        let (fetched, failed, took) = (
            cx.counter("pages"),
            cx.counter("fetch_errors"),
            cx.histogram("fetch"),
        );
        for done in pages {
            fetched.add(1);
            failed.add(u64::from(done.page.is_err()));
            took.record(done.took);
        }
    }

    fn arrive(
        pages: Vec<super::worker::Done>,
        cache: &mut Cache,
        told: &i3tui_kernel::Ref<Option<String>>,
        on_error: Option<&i3tui_kernel::Callback<Option<String>>>,
    ) {
        let mut now_failing = None;
        for done in &pages {
            now_failing = Some(done.page.as_ref().err().cloned());
        }
        if let Some(failing) = now_failing
            && *told.borrow() != failing
        {
            told.borrow_mut().clone_from(&failing);
            crate::base::fire(on_error, failing);
        }
        for done in pages {
            cache.arrived(done.generation, done.index, done.page);
        }
    }

    /// What came since the last frame: pages, and the answers to changes,
    /// into `cache` and `view`. Gives what saving needs.
    fn use_answers(
        cx: &mut Cx,
        p: &Props,
        (worker, cache): (&i3tui_kernel::Ref<Worker>, &i3tui_kernel::Ref<Cache>),
        history: i3tui_kernel::Ref<History>,
        view: &mut View,
    ) -> Saving {
        let changes = use_watch(cx, p);
        let _: Option<Arrived> = cx.use_posted();
        let (pages, answers) = worker.borrow().take();
        let told = cx.use_ref(|| None::<String>);
        measure_pages(cx, &pages);
        arrive(pages, &mut cache.borrow_mut(), &told, p.on_error.as_ref());
        let saving = Saving {
            cache: cache.clone(),
            worker: worker.clone(),
            history,
            columns: p.columns.clone(),
            key: p.key.clone(),
        };
        for answer in answers {
            saving.settle(answer, view);
        }
        if !changes.is_empty() {
            cache.borrow_mut().renew();
        }
        saving.follow_edit(view);
        saving
    }

    impl Component for DataTable {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::DataTable::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let holds = cx.use_focus_holds();
            let zone = use_zone(cx);
            let sender = cx.sender();
            let worker = cx.use_ref(|| Worker::start(std::sync::Arc::clone(&p.source.0), sender));
            let view = cx.use_state(|| first_view(p));
            let told_layout = cx.use_ref(|| TableLayout::of(&view.get()));
            let cache = cx.use_ref(|| Cache::new(p.page, p.keep, view.get().query()));
            let mut v = view.get();
            let was_visual = v.visual();
            let history = cx.use_ref(History::default);
            keep_source(cx, p, &worker, &cache, &history, &mut v);
            tell_layout(&told_layout, &v, p.on_layout.as_ref());
            // The columns as dragged: everything below draws and edits in
            // this order.
            let in_order = Props {
                columns: ordered(&p.columns, &v.order),
                ..p.clone()
            };
            let p = &in_order;
            cache.borrow_mut().set_query(v.query());
            let told_at = Told::new(cx);
            let saving = use_answers(cx, p, (&worker, &cache), history, &mut v);

            let area = cx.use_area();
            let (bar, height) = rows_room(p, &v, area.height);
            let total = cache.borrow().total();
            let last = total.map(|t| t.saturating_sub(1));
            v.row = last.map_or(v.row, |last| v.row.min(last));
            v.col = v.col.min(p.columns.len().saturating_sub(1));
            v.fit_visual(total);
            // Until the total is in, the cursor's row is the last known.
            let top = v.scroll.view(v.row, height, total.unwrap_or(v.row + 1));
            let out = Out::use_in(cx, p, &cache, zone);
            out.mode(was_visual, &v);
            if v != view.get() {
                view.set(v.clone());
            }
            cache.borrow_mut().hold(v.chosen().filter(|_| v.short));
            worker.borrow().fetch(&mut cache.borrow_mut(), top, height);

            let cache_now = cache.borrow();
            let (mut lines, loading, failed) = measured_lines(
                cx,
                &cache_now,
                (p, &skin, zone),
                top..top + height,
                (v.row, v.col),
            );
            let selected = key_of(&cache_now, v.row, &p.key);
            if told_at.tell(p, &v, selected.as_ref(), total) {
                out.pick(&mut v, false);
                view.set(v.clone());
            }
            mark_edits(&mut lines, &v, top, &skin);
            let editable = editable_cell(&cache_now, p, zone, (v.row, v.col));
            let said = waits(&cache_now, &v)
                .unwrap_or_else(|| said(&v, p, total, (loading, cache_now.is_stale()), failed));
            drop(cache_now);
            let widths = widths(&p.columns, area.width);
            let grid = Grid {
                widths: widths.clone(),
                right: p.columns.iter().map(|c| c.kind == "number").collect(),
                heading: shown_heading(p, &v, &skin, holds),
                lines,
                filters: filter_row(&v, &skin),
                status: bar.then(|| (said, skin.muted())),
            };

            let keys: Vec<String> = p.columns.iter().map(|c| c.key.clone()).collect();
            let keys_for_mouse = keys.clone();
            // A search, a filter or a cell typed: letters go in as typed.
            // Asked about a delete too: the next key is the answer.
            let typing = v.prompt.is_some() || v.edit.is_some() || v.deleting.is_some();
            let paste = p.editable.then(|| saving.clone());
            let on_key = on_key(Keys {
                view,
                last,
                page: height,
                columns: keys,
                editable,
                rows: p.editable,
                selected,
                any: total.is_some_and(|total| total > 0),
                saving,
                out: out.clone(),
            });
            let mouse = on_mouse(
                view,
                last,
                height,
                area,
                widths,
                keys_for_mouse,
                out.clone(),
            );
            leaf(grid)
                .focusable(true)
                .typing(typing)
                .key_mode((v.visual() && !typing).then_some(KeyMode::Visual))
                .on_key(on_key)
                .on_mouse(mouse)
                .on_paste(on_paste(view, paste, out))
        }
    }
}

use i3tui_kernel::{Component, Cx, State};
use ratatui_core::layout::Rect;
