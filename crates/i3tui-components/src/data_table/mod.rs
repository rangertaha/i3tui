//! [`DataTable`]: rows that live in a service, asked for a page at a time
//! as you scroll, so a table of millions of rows holds only the few
//! hundred around the view. Where [`StreamTable`](crate::StreamTable)
//! takes rows streamed in, a data table asks a [`DataSource`] for them.

mod cache;
mod source;

pub use source::{DataSource, MemorySource, Page, Query};

use std::sync::{Arc, Mutex, PoisonError, mpsc};

use i3tui_kernel::{
    Callback, Canvas, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, MouseEvent, MouseKind,
    Sender, element, leaf,
};
use i3tui_theme::{Zone, use_zone};
use ratatui_core::style::Style;
use serde_json::Value;

use crate::base::{Common, Shrink, Skin, bold, common_options, fire, write, write_fit};
use crate::list::Dir;
use crate::rows::marks::time_text;
use crate::table::Column;
use cache::{Cache, Row};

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
}

impl DataTable {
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

/// Posted to the table when pages are in, to render it again.
struct Arrived;

/// The table's thread: it takes fetches in order and puts what came back
/// in `done`. It ends when the table goes, as its end of the channel
/// does.
struct Worker {
    jobs: mpsc::Sender<(u64, usize, Query)>,
    done: Arc<Mutex<Vec<Done>>>,
}

impl Worker {
    fn start(source: Arc<dyn DataSource>, sender: Sender) -> Self {
        let (jobs, inbox) = mpsc::channel::<(u64, usize, Query)>();
        let done = Arc::new(Mutex::new(Vec::new()));
        let out = Arc::clone(&done);
        std::thread::spawn(move || {
            while let Ok((generation, index, query)) = inbox.recv() {
                let page = source.query(&query);
                out.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(Done {
                        generation,
                        index,
                        page,
                    });
                sender.post(Box::new(Arrived));
            }
        });
        Self { jobs, done }
    }

    /// Asks for the pages `cache` wants for `height` rows from `first`.
    fn fetch(&self, cache: &mut Cache, first: usize, height: usize) {
        let generation = cache.generation();
        for index in cache.wanted(first, height) {
            let _ = self.jobs.send((generation, index, cache.fetch(index)));
        }
    }

    fn take(&self) -> Vec<Done> {
        std::mem::take(&mut *self.done.lock().unwrap_or_else(PoisonError::into_inner))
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
        for ((text, w), right) in line.cells.iter().zip(&self.widths).zip(&self.right) {
            let room = (*w).min(width.saturating_sub(x));
            let pad = if *right {
                room.saturating_sub(i3tui_text::cells::width(text).get())
            } else {
                0
            };
            let style = line.across.map_or(line.style, |a| a.patch(line.style));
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

/// The first row shown: `top` moved just enough to show row `at`, and no
/// further than a screenful before the end.
fn first_shown(top: usize, at: usize, height: usize, total: Option<usize>) -> usize {
    let mut first = top;
    if at < first {
        first = at;
    } else if at >= first + height {
        first = at + 1 - height;
    }
    if let Some(total) = total {
        first = first.min(total.saturating_sub(height));
    }
    first
}

/// The lines for `rows`, the cursor on row `at`, and whether any is still
/// on its way.
fn grid_lines(
    cache: &Cache,
    p: &Props,
    skin: &Skin,
    zone: Zone,
    rows: std::ops::Range<usize>,
    at: usize,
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
            Row::Loading => {
                loading = true;
                (
                    p.columns.iter().map(|_| "…".to_owned()).collect(),
                    skin.muted(),
                )
            }
            Row::Failed(why) => (vec![format!("can't fetch these rows: {why}")], skin.muted()),
        };
        lines.push(Line {
            cells,
            style,
            across,
        });
    }
    (lines, loading)
}

/// Where you are, under the rows.
fn status(total: Option<usize>, at: usize, loading: bool) -> String {
    let mut status = match total {
        None => "fetching…".to_owned(),
        Some(0) => "no rows".to_owned(),
        Some(total) => format!("row {} of {}", grouped(at + 1), grouped(total)),
    };
    if loading && total.is_some() {
        status.push_str("  fetching…");
    }
    status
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

mod imp {
    use super::{
        Arrived, Cache, Component, Cx, Element, Grid, Handled, KeyCode, KeyEvent, Line, MouseEvent,
        MouseKind, Props, Query, Skin, Worker, bold, fire, first_shown, grid_lines, key_of, leaf,
        status, use_zone, widths,
    };

    pub(super) struct DataTable;

    impl Component for DataTable {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let zone = use_zone(cx);
            let sender = cx.sender();
            let worker = cx.use_ref(|| Worker::start(std::sync::Arc::clone(&p.source.0), sender));
            let query = Query {
                sort: p.sort.clone(),
                ..Query::default()
            };
            let cache = cx.use_ref(|| Cache::new(p.page, p.keep, query.clone()));
            // A new source: its own thread, and every page again.
            let source_for = cx.use_ref(|| p.source.clone());
            if *source_for.borrow() != p.source {
                *source_for.borrow_mut() = p.source.clone();
                *worker.borrow_mut() =
                    Worker::start(std::sync::Arc::clone(&p.source.0), cx.sender());
                cache.borrow_mut().forget();
            }
            cache.borrow_mut().set_query(query);
            let top = cx.use_state(|| 0usize);
            let cursor = cx.use_state(|| 0usize);
            let _: Option<Arrived> = cx.use_posted();
            for done in worker.borrow().take() {
                cache
                    .borrow_mut()
                    .arrived(done.generation, done.index, done.page);
            }

            let area = cx.use_area();
            // A heading line and a status line around the rows.
            let height = usize::from(area.height.saturating_sub(2)).max(1);
            let total = cache.borrow().total();
            let last = total.map(|t| t.saturating_sub(1));
            let at = last.map_or(cursor.get(), |last| cursor.get().min(last));
            let first = first_shown(top.get(), at, height, total);
            worker
                .borrow()
                .fetch(&mut cache.borrow_mut(), first, height);

            let cache_now = cache.borrow();
            let (lines, loading) =
                grid_lines(&cache_now, p, &skin, zone, first..first + height, at);
            let status = status(total, at, loading);
            let selected = key_of(&cache_now, at, &p.key);
            drop(cache_now);
            let grid = Grid {
                widths: widths(&p.columns, area.width),
                right: p.columns.iter().map(|c| c.kind == "number").collect(),
                heading: Line {
                    cells: p.columns.iter().map(|c| c.name.clone()).collect(),
                    style: skin.muted().patch(bold()),
                    across: None,
                },
                lines,
                status: (status, skin.muted()),
            };
            if top.get() != first {
                top.set(first);
            }

            let pick = p.on_select.clone();
            let page = height;
            let on_key = move |key: &KeyEvent| {
                let now = cursor.get().min(at);
                let to = match key.code {
                    KeyCode::Down | KeyCode::Char('j') => now + 1,
                    KeyCode::Up | KeyCode::Char('k') => now.saturating_sub(1),
                    KeyCode::PageDown => now + page,
                    KeyCode::PageUp => now.saturating_sub(page),
                    KeyCode::Home | KeyCode::Char('g') => 0,
                    KeyCode::End | KeyCode::Char('G') => last.unwrap_or(now),
                    KeyCode::Enter => {
                        if let Some(key) = &selected {
                            fire(pick.as_ref(), key.clone());
                        }
                        return Handled::Yes;
                    }
                    _ => return Handled::No,
                };
                cursor.set(last.map_or(to, |last| to.min(last)));
                Handled::Yes
            };
            let on_mouse = move |mouse: &MouseEvent| {
                let now = cursor.get().min(at);
                let to = match mouse.kind {
                    MouseKind::ScrollDown => now + 3,
                    MouseKind::ScrollUp => now.saturating_sub(3),
                    MouseKind::Down => {
                        let y = mouse.y.saturating_sub(area.y);
                        if y == 0 || usize::from(y) > page {
                            return Handled::No;
                        }
                        first + usize::from(y) - 1
                    }
                    _ => return Handled::No,
                };
                cursor.set(last.map_or(to, |last| to.min(last)));
                Handled::Yes
            };
            leaf(grid).focusable(true).on_key(on_key).on_mouse(on_mouse)
        }
    }
}

use i3tui_kernel::{Component, Cx};
