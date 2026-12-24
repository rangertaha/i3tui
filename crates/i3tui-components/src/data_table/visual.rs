//! Visual mode, as a `StreamTable`'s: the rows from where `v` was pressed
//! to the cursor are chosen, for `y` to copy and Enter to pick. And what
//! the table sends out: picks, copies and the mode, by the row engine's
//! own events.

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_kernel::{Callback, Cx, KeyCode, KeyEvent, Ref};
use i3tui_theme::Zone;
use serde_json::Value;

use super::cache::{Cache, Gap, Row};
use super::edit::copied;
use super::view::{Did, Shape, Take, View};
use super::{Props, grouped, key_of};
use crate::base::fire;
use crate::rows::{Sinks, TableEvent, Writer, chosen_rows, emit};
use crate::table::Column;

impl View {
    /// Whether visual mode is on.
    pub(super) fn visual(&self) -> bool {
        self.anchor.is_some() && self.shape == Shape::Visual
    }

    /// The first and the last row chosen, in visual mode.
    pub(super) fn chosen(&self) -> Option<(usize, usize)> {
        let ((first, _), (last, _)) = self.range().filter(|_| self.visual())?;
        Some((first, last))
    }

    /// Visual mode off, nothing chosen. Any other selection stays.
    pub(super) fn end_visual(&mut self) {
        if self.visual() {
            self.let_go();
        }
    }

    /// Keeps visual mode's rows inside the `total` there are now; with
    /// none left it's off.
    pub(super) fn fit_visual(&mut self, total: Option<usize>) {
        match total {
            Some(0) => self.end_visual(),
            Some(total) if self.visual() => {
                if let Some((row, _)) = &mut self.anchor {
                    *row = (*row).min(total - 1);
                }
            }
            _ => {}
        }
    }

    /// The keys that mean something else in visual mode: `y` copies the
    /// rows chosen and Enter picks them, on a cell that can be edited too.
    /// Space changes no cell. The rest are as they always are.
    pub(super) fn visual_key(&mut self, key: &KeyEvent) -> Option<Did> {
        if !self.visual() || !key.mods.is_empty() {
            return None;
        }
        let did = match key.code {
            KeyCode::Char('y') => Did::Yank,
            KeyCode::Enter => Did::Pick,
            KeyCode::Char(' ') => Did::No,
            _ => return None,
        };
        self.count = None;
        self.g = false;
        Some(did)
    }
}

/// Why the rows chosen weren't copied or picked, while some aren't here:
/// how many are still to come, then that they came.
pub(super) fn waits(cache: &Cache, view: &View) -> Option<String> {
    let (first, last) = view.chosen().filter(|_| view.short)?;
    let n = grouped(last - first + 1);
    Some(match cache.gap(first, last) {
        Some(Gap::TooMany(most)) => {
            format!("{n} rows chosen, {} at most: nothing taken", grouped(most))
        }
        Some(Gap::Failed(why)) => format!("nothing taken, can't fetch rows: {why}"),
        Some(Gap::Missing(missing)) => {
            format!(
                "{} of {n} chosen rows not here yet: fetching…",
                grouped(missing)
            )
        }
        None => format!("{n} chosen rows here now: y copies, Enter picks"),
    })
}

/// Where the events go, kept from one frame to the next with the writer
/// last given.
#[derive(Default)]
struct Sent {
    sinks: Rc<RefCell<Sinks>>,
    writer: Option<Writer>,
}

/// Where the table's picks, copies and mode go.
#[derive(Clone)]
pub(super) struct Out {
    sinks: Rc<RefCell<Sinks>>,
    /// Told of the row and the cursor's column on a pick.
    on_submit: Option<Callback<(String, String)>>,
    on_copy: Option<Callback<String>>,
    cache: Ref<Cache>,
    columns: Vec<Column>,
    /// The field that keys a row.
    key: String,
    zone: Zone,
}

impl Out {
    /// A hook: where this render's events go.
    pub(super) fn use_in(cx: &mut Cx, p: &Props, cache: &Ref<Cache>, zone: Zone) -> Self {
        let sent = cx.use_ref(Sent::default);
        let clipboard = cx.use_context::<i3tui_kernel::Clipboard>();
        let mut sent = sent.borrow_mut();
        let sinks = Rc::clone(&sent.sinks);
        {
            let mut sinks = sinks.borrow_mut();
            sinks.on_event.clone_from(&p.on_event);
            sinks.on_pick.clone_from(&p.on_select);
            sinks.clipboard = clipboard;
            sinks.write_to(&mut sent.writer, p.events_to.as_ref());
        }
        Self {
            sinks,
            on_submit: p.on_submit.clone(),
            on_copy: p.on_copy.clone(),
            cache: cache.clone(),
            columns: p.columns.clone(),
            key: p.key.clone(),
            zone,
        }
    }

    fn send(&self, event: TableEvent) {
        emit(&self.sinks.borrow(), event);
    }

    /// Says visual mode came on or went off since it `was`.
    pub(super) fn mode(&self, was: bool, view: &View) {
        if was != view.visual() {
            self.send(TableEvent::mode(view.visual()));
        }
    }

    /// Visual mode off, and said so.
    fn leave(&self, view: &mut View) {
        let was = view.visual();
        view.end_visual();
        self.mode(was, view);
    }

    /// Picks the cursor's row; in visual mode with the rows chosen, and
    /// visual mode ends. With one of them not here nothing is picked.
    /// `submit` tells `on_submit` too.
    pub(super) fn pick(&self, view: &mut View, submit: bool) {
        let column = self.columns.get(view.col).map(|c| c.key.clone());
        let event = {
            let cache = self.cache.borrow();
            let values = match view.chosen() {
                None => None,
                Some((first, last)) if cache.gap(first, last).is_none() => {
                    let Some(rows) = self.rows(&cache, first, last) else {
                        view.note = Some("nothing picked: a chosen row has no key".into());
                        return;
                    };
                    Some(rows)
                }
                Some(_) => {
                    view.short = true;
                    return;
                }
            };
            let Some((key, cells)) = self.row(&cache, view.row) else {
                return;
            };
            TableEvent {
                event: "pick".to_owned(),
                row: Some(key),
                path: column.iter().cloned().collect(),
                cells: Some(cells),
                values,
                ..TableEvent::default()
            }
        };
        self.leave(view);
        let row = event.row.clone();
        self.send(event);
        if let (true, Some(row), Some(column)) = (submit, row, column) {
            fire(self.on_submit.as_ref(), (row, column));
        }
    }

    /// Rows `first` to `last` as a pick carries them, none when one of
    /// them has no key.
    fn rows(&self, cache: &Cache, first: usize, last: usize) -> Option<Value> {
        let rows: Option<Vec<(String, Value)>> =
            (first..=last).map(|at| self.row(cache, at)).collect();
        let (keys, cells): (Vec<_>, Vec<_>) = rows?.into_iter().unzip();
        Some(chosen_rows(&keys, &cells))
    }

    /// Row `at`'s key, and its cells apart from it.
    fn row(&self, cache: &Cache, at: usize) -> Option<(String, Value)> {
        let key = key_of(cache, at, &self.key)?;
        let Row::Loaded(row) = cache.row(at) else {
            return None;
        };
        let mut cells = row.clone();
        if let Some(cells) = cells.as_object_mut() {
            cells.remove(&self.key);
        }
        Some((key, cells))
    }

    /// Copies the selection, else the cursor's cell or row, and says what
    /// it did. With a row of it not here nothing is copied.
    pub(super) fn copy(&self, take: Take, view: &mut View) -> bool {
        let here = (view.row, view.col);
        let last = self.columns.len().saturating_sub(1);
        let (range, what) = match (take, view.range()) {
            (Take::Row, _) => (((view.row, 0), (view.row, last)), "copied the row".into()),
            (Take::Cell, Some(range)) => (
                range,
                match view.chosen() {
                    Some((first, last)) if first == last => "copied 1 row".into(),
                    Some((first, last)) => format!("copied {} rows", grouped(last - first + 1)),
                    None => "copied the selection".into(),
                },
            ),
            (Take::Cell, None) => ((here, here), "copied the cell".into()),
        };
        let text = copied(&self.cache.borrow(), &self.columns, self.zone, range);
        let Some(text) = text else {
            if view.visual() && take == Take::Cell {
                view.short = true;
            } else {
                view.note = Some("nothing to copy yet".into());
            }
            return false;
        };
        fire(self.on_copy.as_ref(), text.clone());
        self.send(TableEvent::copied(&text));
        view.note = Some(what);
        true
    }

    /// Visual mode's `y`: copies the rows chosen, then back to normal. It
    /// stays on when they aren't all here.
    pub(super) fn yank(&self, view: &mut View) {
        if self.copy(Take::Cell, view) {
            self.leave(view);
        }
    }
}
