//! [`DataTable`]: rows that live in a service, asked for a page at a time
//! as you scroll, so a table of millions of rows holds only the few
//! hundred around the view. Where [`StreamTable`](crate::StreamTable)
//! takes rows streamed in, a data table asks a [`DataSource`] for them.

mod cache;
mod source;
mod view;

pub use source::{DataSource, MemorySource, Page, Query};

use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError, mpsc};

use i3tui_kernel::{
    Callback, Canvas, Draw, DrawCx, Element, Handled, KeyEvent, MouseEvent, MouseKind, Sender,
    element, leaf,
};
use i3tui_theme::{Variant, Zone, use_zone};
use ratatui_core::style::Style;
use serde_json::Value;

use crate::base::{Common, Shrink, Skin, bold, common_options, fire, write, write_fit};
use crate::list::Dir;
use crate::rows::marks::time_text;
use crate::table::Column;
use cache::{Cache, Row};
use i3tui_kernel::KeyAction;
use view::{Did, Facts, Prompt, Refused, Save, View};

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

#[derive(Clone, PartialEq)]
struct Props {
    columns: Vec<Column>,
    source: Source,
    key: String,
    page: usize,
    keep: usize,
    sort: Option<(String, Dir)>,
    on_select: Option<Callback<String>>,
    upper: bool,
    editable: bool,
}

impl DataTable {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the row below"),
        KeyAction::new("prev", &["k", "Up"], "the row above"),
        KeyAction::new("page-down", &["PageDown"], "a page down"),
        KeyAction::new("page-up", &["PageUp"], "a page up"),
        KeyAction::new("first", &["Home", "g"], "the first row"),
        KeyAction::new("last", &["End", "G"], "the last row"),
        KeyAction::new("left", &["h", "Left"], "the column before"),
        KeyAction::new("right", &["l", "Right"], "the column after"),
        KeyAction::new("sort", &["s"], "sort by the column"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("filter", &["f"], "filter the column"),
        KeyAction::new("clear", &["F"], "clear the search and filters"),
        KeyAction::new(
            "pick",
            &["Enter"],
            "pick the row, or edit the cell when editable",
        ),
        KeyAction::new("edit", &["F2", "i"], "edit the cell, when editable"),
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
                upper: true,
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

    common_options!();
}

impl From<DataTable> for Element {
    fn from(table: DataTable) -> Self {
        table.common.apply(element(imp::DataTable, table.props))
    }
}

/// A page fetched, for query `generation`.
struct Done {
    generation: u64,
    index: usize,
    page: Result<Page, String>,
}

/// A change asked of the source: row `at`'s cell in column `col`, the row
/// as it was before, to take back if it's refused.
struct Change {
    at: usize,
    col: usize,
    key: String,
    changes: serde_json::Map<String, Value>,
    before: Value,
}

/// What the source said to a change: the row as saved, or why not.
struct Saved {
    change: Change,
    result: Result<Value, String>,
}

/// What the table's thread is asked to do.
enum Job {
    Fetch(u64, usize, Query),
    Save(Change),
}

/// Posted to the table when pages are in, or a change answered, to
/// render it again.
struct Arrived;

/// The table's thread: it takes fetches and changes in order and puts
/// what came back in `done` and `saved`. It ends when the table goes, as
/// its end of the channel does.
struct Worker {
    jobs: mpsc::Sender<Job>,
    done: Arc<Mutex<Vec<Done>>>,
    saved: Arc<Mutex<Vec<Saved>>>,
}

impl Worker {
    fn start(source: Arc<dyn DataSource>, sender: Sender) -> Self {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let done = Arc::new(Mutex::new(Vec::new()));
        let saved = Arc::new(Mutex::new(Vec::new()));
        let (out, answers) = (Arc::clone(&done), Arc::clone(&saved));
        std::thread::spawn(move || {
            while let Ok(job) = inbox.recv() {
                let mut jobs = vec![job];
                jobs.extend(inbox.try_iter());
                // Fetches for a query the table has since changed are
                // skipped: their answers would be thrown away.
                let newest = jobs
                    .iter()
                    .filter_map(|job| match job {
                        Job::Fetch(g, _, _) => Some(*g),
                        Job::Save(_) => None,
                    })
                    .max()
                    .unwrap_or(0);
                for job in jobs {
                    match job {
                        Job::Fetch(generation, _, _) if generation < newest => continue,
                        Job::Fetch(generation, index, query) => {
                            let page = source.query(&query);
                            lock(&out).push(Done {
                                generation,
                                index,
                                page,
                            });
                        }
                        Job::Save(change) => {
                            let result = source.update(&change.key, &change.changes);
                            lock(&answers).push(Saved { change, result });
                        }
                    }
                    sender.post(Box::new(Arrived));
                }
            }
        });
        Self { jobs, done, saved }
    }

    /// Asks for the pages `cache` wants for `height` rows from `first`.
    fn fetch(&self, cache: &mut Cache, first: usize, height: usize) {
        let generation = cache.generation();
        for index in cache.wanted(first, height) {
            let _ = self
                .jobs
                .send(Job::Fetch(generation, index, cache.fetch(index)));
        }
    }

    fn save(&self, change: Change) {
        let _ = self.jobs.send(Job::Save(change));
    }

    fn take(&self) -> (Vec<Done>, Vec<Saved>) {
        (
            std::mem::take(&mut *lock(&self.done)),
            std::mem::take(&mut *lock(&self.saved)),
        )
    }
}

/// What a lock holds, a panic in its thread or not.
fn lock<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The value `text` typed in a cell of `column` is: a number in a number
/// column (none when empty), else the text. Why not, when it can't be.
fn typed_value(column: &Column, text: &str) -> Result<Value, String> {
    let text = text.trim();
    if column.kind != "number" {
        return Ok(Value::String(text.to_owned()));
    }
    if text.is_empty() {
        return Ok(Value::Null);
    }
    if let Ok(n) = text.parse::<i64>() {
        return Ok(Value::from(n));
    }
    text.parse::<i3tui_rows::num::Finite>()
        .map(|n| serde_json::json!(n))
        .map_err(|_| format!("{} takes a number, not {text}", column.name))
}

/// A cell's text.
fn cell(column: &Column, row: &Value, zone: Zone) -> String {
    let value = row.get(&column.key);
    if column.kind == "time"
        && let Some(text) = value.and_then(|v| time_text(v, zone))
    {
        return text;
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
}

/// The grid drawn: a heading line, then the rows, then where you are.
#[derive(Clone, Debug, PartialEq)]
struct Grid {
    widths: Vec<u16>,
    right: Vec<bool>,
    heading: Line,
    lines: Vec<Line>,
    status: (String, Style),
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

impl Draw for Grid {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        self.line(c, 0, &self.heading);
        for (y, line) in (1..area.height.saturating_sub(1)).zip(&self.lines) {
            self.line(c, y, line);
        }
        let (text, style) = &self.status;
        write(c, (0, area.height - 1), text, area.width, *style);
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

/// The lines for `rows`, the cursor on row `at`, and whether any is still
/// on its way.
fn grid_lines(
    cache: &Cache,
    p: &Props,
    skin: &Skin,
    zone: Zone,
    rows: std::ops::Range<usize>,
    (at, col): (usize, usize),
) -> (Vec<Line>, bool) {
    let mut lines = Vec::new();
    let mut loading = false;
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
            Row::Failed(why) => (vec![format!("can't fetch these rows: {why}")], skin.muted()),
        };
        let focus = (i == at).then(|| (col, skin.chosen()));
        lines.push(Line {
            cells,
            style,
            across,
            focus,
            red: None,
        });
    }
    (lines, loading)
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
    let name = |n: usize| columns.get(n).map_or("", |c| c.name.as_str());
    if let Some(prompt) = &view.prompt {
        // The cursor where it is in the line, not always at its end.
        let (before, after) = prompt.editor().split();
        return match prompt {
            Prompt::Search(_) => format!("/{before}▏{after}  Enter searches, Esc leaves it"),
            Prompt::Filter(n, _) => {
                format!(
                    "{} has: {before}▏{after}  Enter filters, Esc leaves it",
                    name(*n)
                )
            }
        };
    }
    if let Some(edit) = &view.edit {
        let (before, after) = edit.editor.split();
        return format!(
            "{}: {before}▏{after}  Enter saves, Esc leaves it",
            name(edit.col)
        );
    }
    if let Some(refused) = &view.refused {
        return format!("{} not saved: {}", name(refused.col), refused.why);
    }
    let mut status = match total {
        None => "fetching…".to_owned(),
        Some(0) => "no rows".to_owned(),
        Some(total) => format!("row {} of {}", grouped(at + 1), grouped(total)),
    };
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
    if stale {
        status.push_str("  asking for the new order…");
    } else if loading && total.is_some() {
        status.push_str("  fetching…");
    }
    status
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
/// sorts by it, a click on a row puts the cursor on that cell.
fn on_mouse(
    view: State<View>,
    last: Option<usize>,
    height: usize,
    area: Rect,
    widths: Vec<u16>,
    keys: Vec<String>,
) -> impl Fn(&MouseEvent) -> Handled + 'static {
    move |mouse: &MouseEvent| {
        let mut now = view.get();
        let clamp = |to: usize| last.map_or(to, |last| to.min(last));
        match mouse.kind {
            MouseKind::ScrollDown => now.row = clamp(now.row + 3),
            MouseKind::ScrollUp => now.row = now.row.saturating_sub(3),
            MouseKind::Down => {
                let y = mouse.y.saturating_sub(area.y);
                let col = column_at(&widths, mouse.x.saturating_sub(area.x));
                if y == 0 {
                    let Some(key) = col.and_then(|n| keys.get(n)) else {
                        return Handled::No;
                    };
                    now.sort_by(key);
                    now.row = 0;
                    now.scroll.set(0);
                } else if usize::from(y) <= height {
                    now.row = clamp(now.scroll.top() + usize::from(y) - 1);
                    now.col = col.unwrap_or(now.col);
                } else {
                    return Handled::No;
                }
            }
            _ => return Handled::No,
        }
        view.set(now);
        Handled::Yes
    }
}

/// Text pasted into the line or the cell being typed.
fn on_paste(view: State<View>) -> impl Fn(&str) -> Handled + 'static {
    move |text: &str| {
        let mut now = view.get();
        if now.paste(text) {
            view.set(now);
            Handled::Yes
        } else {
            Handled::No
        }
    }
}

/// The cursor's cell, when it can be edited: its row's key and its text.
fn editable_cell(
    cache: &Cache,
    p: &Props,
    zone: Zone,
    (at, col): (usize, usize),
) -> Option<(String, String)> {
    let column = p
        .columns
        .get(col)
        .filter(|c| p.editable && c.key != p.key)?;
    let Row::Loaded(row) = cache.row(at) else {
        return None;
    };
    Some((key_of(cache, at, &p.key)?, cell(column, row, zone)))
}

/// The cell being edited drawn as typed, its cursor in it, and a cell
/// whose change was refused in red.
fn mark_edits(lines: &mut [Line], view: &View, top: usize, skin: &Skin) {
    if let Some(edit) = &view.edit
        && let Some(line) = edit.row.checked_sub(top).and_then(|i| lines.get_mut(i))
        && let Some(cell) = line.cells.get_mut(edit.col)
    {
        let (before, after) = edit.editor.split();
        *cell = format!("{before}▏{after}");
    }
    if let Some(refused) = &view.refused
        && let Some(line) = refused.row.checked_sub(top).and_then(|i| lines.get_mut(i))
    {
        line.red = Some((refused.col, skin.ink(skin.variant(Variant::Danger))));
    }
}

/// What the source said to a change: the row as saved in its place, or
/// the row as it was back, and why, while the same row is there.
fn settle(cache: &mut Cache, key_field: &str, saved: Saved, view: &mut View) {
    let Saved { change, result } = saved;
    let here = key_of(cache, change.at, key_field).as_deref() == Some(change.key.as_str());
    match result {
        Ok(row) => {
            if here && row.is_object() {
                cache.set_row(change.at, row);
            }
        }
        Err(why) => {
            if here {
                cache.set_row(change.at, change.before);
            }
            view.refused = Some(Refused {
                row: change.at,
                col: change.col,
                why,
            });
        }
    }
}

/// What saving a cell needs: the rows held, the thread that asks the
/// source, the columns.
struct Saving {
    cache: i3tui_kernel::Ref<Cache>,
    worker: i3tui_kernel::Ref<Worker>,
    columns: Vec<Column>,
}

impl Saving {
    /// Shows `save`'s value at once and asks the source to keep it; a
    /// value the column can't take is refused here.
    fn save(&self, save: Save, view: &mut View) {
        let Some(column) = self.columns.get(save.col) else {
            return;
        };
        let value = match typed_value(column, &save.text) {
            Ok(value) => value,
            Err(why) => {
                view.refused = Some(Refused {
                    row: save.row,
                    col: save.col,
                    why,
                });
                return;
            }
        };
        let before = match self.cache.borrow().row(save.row) {
            Row::Loaded(row) => row.clone(),
            _ => return,
        };
        let mut after = before.clone();
        if let Some(fields) = after.as_object_mut() {
            fields.insert(column.key.clone(), value.clone());
        }
        self.cache.borrow_mut().set_row(save.row, after);
        let mut changes = serde_json::Map::new();
        changes.insert(column.key.clone(), value);
        self.worker.borrow().save(Change {
            at: save.row,
            col: save.col,
            key: save.key,
            changes,
            before,
        });
    }
}

mod imp {
    use super::{
        Arrived, Cache, Component, Cx, Did, Element, Facts, Grid, Handled, KeyEvent, Props, Saving,
        Skin, View, Worker, editable_cell, fire, grid_lines, heading, key_of, leaf, mark_edits,
        on_mouse, on_paste, settle, status, use_zone, widths,
    };

    pub(super) struct DataTable;

    impl Component for DataTable {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::DataTable::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let zone = use_zone(cx);
            let sender = cx.sender();
            let worker = cx.use_ref(|| Worker::start(std::sync::Arc::clone(&p.source.0), sender));
            let view = cx.use_state(|| View {
                sort: p.sort.clone(),
                ..View::default()
            });
            let cache = cx.use_ref(|| Cache::new(p.page, p.keep, view.get().query()));
            // A new source: its own thread, and every page again.
            let source_for = cx.use_ref(|| p.source.clone());
            if *source_for.borrow() != p.source {
                *source_for.borrow_mut() = p.source.clone();
                *worker.borrow_mut() =
                    Worker::start(std::sync::Arc::clone(&p.source.0), cx.sender());
                cache.borrow_mut().forget();
            }
            let mut v = view.get();
            cache.borrow_mut().set_query(v.query());
            let _: Option<Arrived> = cx.use_posted();
            let (pages, answers) = worker.borrow().take();
            for done in pages {
                cache
                    .borrow_mut()
                    .arrived(done.generation, done.index, done.page);
            }
            for answer in answers {
                settle(&mut cache.borrow_mut(), &p.key, answer, &mut v);
            }

            let area = cx.use_area();
            // A heading line and a status line around the rows.
            let height = usize::from(area.height.saturating_sub(2)).max(1);
            let total = cache.borrow().total();
            let last = total.map(|t| t.saturating_sub(1));
            v.row = last.map_or(v.row, |last| v.row.min(last));
            v.col = v.col.min(p.columns.len().saturating_sub(1));
            // Until the total is in, the cursor's row is the last known.
            let top = v.scroll.view(v.row, height, total.unwrap_or(v.row + 1));
            if v != view.get() {
                view.set(v.clone());
            }
            worker.borrow().fetch(&mut cache.borrow_mut(), top, height);

            let cache_now = cache.borrow();
            let rows = top..top + height;
            let (mut lines, loading) = grid_lines(&cache_now, p, &skin, zone, rows, (v.row, v.col));
            mark_edits(&mut lines, &v, top, &skin);
            let selected = key_of(&cache_now, v.row, &p.key);
            let editable = editable_cell(&cache_now, p, zone, (v.row, v.col));
            let said = status(&v, &p.columns, total, loading, cache_now.is_stale());
            drop(cache_now);
            let widths = widths(&p.columns, area.width);
            let grid = Grid {
                widths: widths.clone(),
                right: p.columns.iter().map(|c| c.kind == "number").collect(),
                heading: heading(&p.columns, &v, &skin, p.upper),
                lines,
                status: (said, skin.muted()),
            };

            let keys: Vec<String> = p.columns.iter().map(|c| c.key.clone()).collect();
            let keys_for_mouse = keys.clone();
            let pick = p.on_select.clone();
            // A search, a filter or a cell typed: letters go in as typed.
            let typing = view.get().prompt.is_some() || view.get().edit.is_some();
            let saving = Saving {
                cache: cache.clone(),
                worker: worker.clone(),
                columns: p.columns.clone(),
            };
            let on_key = move |key: &KeyEvent| {
                let mut now = view.get();
                let facts = Facts {
                    last,
                    page: height,
                    columns: &keys,
                    cell: editable.clone(),
                };
                match now.key(key, &facts) {
                    Did::No => return Handled::No,
                    Did::Pick => {
                        if let Some(key) = &selected {
                            fire(pick.as_ref(), key.clone());
                        }
                    }
                    Did::Save(save) => {
                        saving.save(save, &mut now);
                        view.set(now);
                    }
                    Did::Changed => view.set(now),
                }
                Handled::Yes
            };
            let mouse = on_mouse(view, last, height, area, widths, keys_for_mouse);
            leaf(grid)
                .focusable(true)
                .typing(typing)
                .on_key(on_key)
                .on_mouse(mouse)
                .on_paste(on_paste(view))
        }
    }
}

use i3tui_kernel::{Component, Cx, State};
use ratatui_core::layout::Rect;
