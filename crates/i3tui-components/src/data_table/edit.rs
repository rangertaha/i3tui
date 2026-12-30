//! Editing: a cell saved, a paste, rows added and deleted, and the
//! history that takes them back. Shown at once, then asked of the source
//! on the table's thread.

use i3tui_theme::{Role, Variant, Zone};
use ratatui_core::style::{Modifier, Style};
use serde_json::Value;

use super::cache::{Cache, Row};
use super::view::{Range, Refused, Save, View};
use super::worker::{Answer, Change, Job, Saved, Worker};
use super::{Line, Props, cell, key_of};
use crate::base::Skin;
use crate::table::Column;

/// The value `text` typed in a cell of `column` is: a number in a number
/// column (none when empty), else the text. Why not, when it can't be.
pub(super) fn typed_value(column: &Column, text: &str) -> Result<Value, String> {
    let text = text.trim();
    if text.is_empty() && matches!(column.kind, "number" | "date" | "pick") {
        return Ok(Value::Null);
    }
    match column.kind {
        "number" => {
            if let Ok(n) = text.parse::<i64>() {
                return Ok(Value::from(n));
            }
            text.parse::<i3tui_rows::num::Finite>()
                .map(|n| serde_json::json!(n))
                .map_err(|_| format!("not a number: {text}"))
        }
        "bool" => match text.to_lowercase().as_str() {
            "true" | "yes" | "y" | "1" | "x" | "[x]" | "on" => Ok(Value::Bool(true)),
            "false" | "no" | "n" | "0" | "" | "[ ]" | "off" => Ok(Value::Bool(false)),
            _ => Err(format!("not yes or no: {text}")),
        },
        "date" => chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d")
            .map(|day| Value::String(day.format("%Y-%m-%d").to_string()))
            .map_err(|_| format!("not a date: {text} (like 2026-12-22)")),
        "pick" => column
            .options
            .iter()
            .find(|option| option.eq_ignore_ascii_case(text))
            .map(|option| Value::String(option.clone()))
            .ok_or_else(|| format!("not one of {}: {text}", column.options.join(", "))),
        _ => Ok(Value::String(text.to_owned())),
    }
}

/// How a cell is edited: typed, turned over, or picked from a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Editing {
    /// Typed in place.
    Typed,
    /// Turned over by Enter or Space: what it becomes.
    Turned(String),
    /// One of these, in order.
    Picked(Vec<String>),
}

impl Editing {
    /// How `column`'s cells are edited, the cursor's showing `text`.
    fn of(column: &Column, text: &str) -> Self {
        match column.kind {
            "bool" => Self::Turned(if text == CHECKED { "false" } else { "true" }.to_owned()),
            "pick" => Self::Picked(column.options.clone()),
            _ => Self::Typed,
        }
    }
}

/// How a true cell shows in a column of yes or no.
pub(super) const CHECKED: &str = "[x]";
/// How a false one shows.
pub(super) const UNCHECKED: &str = "[ ]";

/// The cursor's cell, when it can be edited: its row's key and its text.
pub(super) fn editable_cell(
    cache: &Cache,
    p: &Props,
    zone: Zone,
    (at, col): (usize, usize),
) -> Option<(String, String, Editing)> {
    let column = p
        .columns
        .get(col)
        .filter(|c| p.editable && c.key != p.key)?;
    let Row::Loaded(row) = cache.row(at) else {
        return None;
    };
    let text = cell(column, row, zone);
    let editing = Editing::of(column, &text);
    Some((key_of(cache, at, &p.key)?, text, editing))
}

/// The cell being edited drawn as typed, its cursor in it, and a cell
/// whose change was refused in red.
pub(super) fn mark_edits(lines: &mut [Line], view: &View, top: usize, skin: &Skin) {
    if let Some(edit) = &view.edit
        && let Some(line) = edit.row.checked_sub(top).and_then(|i| lines.get_mut(i))
        && let Some(cell) = line.cells.get_mut(edit.col)
    {
        *cell = if edit.picks.is_some() {
            // Gone through, not typed: the arrows say so.
            format!("‹{}›", edit.editor.text())
        } else {
            let (before, after) = edit.editor.split();
            format!("{before}▏{after}")
        };
    }
    if let Some(((first, left), (last, right))) = view.range() {
        // A ground under the cells picked, the text kept: the cursor's
        // cell stays the brightest. Underlined without colour.
        let picked = if skin.look.plain {
            Style::new().add_modifier(Modifier::UNDERLINED)
        } else {
            Style::new().bg(skin.role(Role::Selected))
        };
        let shown = lines.iter_mut().enumerate();
        for (_, line) in shown.filter(|(i, _)| (first..=last).contains(&(top + i))) {
            line.span = Some((left, right, picked));
        }
    }
    if let Some(refused) = &view.refused
        && let Some(line) = refused.row.checked_sub(top).and_then(|i| lines.get_mut(i))
    {
        line.red = Some((refused.col, skin.ink(skin.variant(Variant::Danger))));
    }
}

/// Where row `key` is now: at `at`, or wherever else it's held.
fn place_of(cache: &Cache, at: usize, key: &str, key_field: &str) -> Option<usize> {
    let is = |at: &usize| key_of(cache, *at, key_field).as_deref() == Some(key);
    Some(at).filter(is).or_else(|| cache.places().find(is))
}

/// What the source said to a change: the row as saved in its place, or
/// each cell as the source has it back, and why, while the same row is
/// there. One changed again since shows that until it's answered too.
fn settle(
    cache: &mut Cache,
    history: &mut History,
    key_field: &str,
    columns: &[Column],
    saved: Saved,
    view: &mut View,
) {
    let Saved { change, result } = saved;
    let here = place_of(cache, change.at, &change.key, key_field);
    match result {
        Ok(row) => {
            for (column, sent) in &change.changes {
                let now = row.get(column).unwrap_or(sent);
                history.answered(&change.key, column, Some(now));
            }
            if let Some(at) = here.filter(|_| row.is_object()) {
                cache.set_row(at, row);
            }
        }
        Err(why) => {
            history.drop_refused(&change);
            let mut row = here.and_then(|at| match cache.row(at) {
                Row::Loaded(row) => row.as_object().cloned(),
                _ => None,
            });
            for column in change.changes.keys() {
                let held = history.answered(&change.key, column, None);
                if let (Some(row), Some(held)) = (&mut row, held) {
                    row.insert(column.clone(), held);
                }
            }
            if let (Some(at), Some(row)) = (here, row) {
                cache.set_row(at, Value::Object(row));
            }
            let col = columns.iter().position(|c| c.key == change.column);
            view.refused = Some(Refused {
                row: here.unwrap_or(change.at),
                // Its column gone, no cell is shown in red.
                col: col.unwrap_or(usize::MAX),
                why,
            });
        }
    }
}

/// One cell's change: where, and its value before and after, as undo
/// and redo send it again.
#[derive(Clone, Debug)]
pub(super) struct CellChange {
    pub(super) at: usize,
    pub(super) key: String,
    /// The column's key: its place changes as headings are dragged.
    pub(super) column: String,
    pub(super) before: Value,
    pub(super) after: Value,
    /// The step it was made in, numbered as it's sent; `0` before.
    pub(super) step: u64,
}

impl CellChange {
    /// The same change the other way, to take it back.
    pub(super) fn undone(&self) -> Self {
        Self {
            before: self.after.clone(),
            after: self.before.clone(),
            ..self.clone()
        }
    }
}

/// A step to take back and make again.
#[derive(Clone, Debug)]
pub(super) enum Step {
    /// A cell saved, or a paste's cells.
    Cells(Vec<CellChange>),
    /// A row added, as the source keyed it.
    Added(Value),
    /// A row deleted, as it was.
    Deleted(Value),
}

/// The steps saved, to take back and make again.
#[derive(Default)]
pub(super) struct History {
    pub(super) undo: Vec<Step>,
    pub(super) redo: Vec<Step>,
    /// The cells whose changes the source hasn't all answered.
    asked: Vec<Asked>,
    /// How many steps of cells were made: the last one's number.
    made: u64,
}

/// A cell changed and not answered yet.
struct Asked {
    key: String,
    column: String,
    /// Its value in the source, as last known.
    held: Value,
    /// How many of its changes aren't answered.
    left: usize,
}

impl History {
    /// Column `column` of row `key`, `held` until now, is asked to change.
    fn ask(&mut self, key: &str, column: &str, held: &Value) {
        let mut asked = self.asked.iter_mut();
        if let Some(cell) = asked.find(|a| a.key == key && a.column == column) {
            cell.left += 1;
        } else {
            self.asked.push(Asked {
                key: key.to_owned(),
                column: column.to_owned(),
                held: held.clone(),
                left: 1,
            });
        }
    }

    /// One of a cell's changes answered, `now` its value in the source
    /// when it was taken. The value there once all are.
    fn answered(&mut self, key: &str, column: &str, now: Option<&Value>) -> Option<Value> {
        let mut asked = self.asked.iter();
        let at = asked.position(|a| a.key == key && a.column == column)?;
        let cell = &mut self.asked[at];
        if let Some(now) = now {
            cell.held = now.clone();
        }
        cell.left -= 1;
        (cell.left == 0).then(|| self.asked.swap_remove(at).held)
    }

    /// `change`, which the source refused, is nothing to take back, nor
    /// to make again when it was taken back already. The next change of
    /// each of its cells was made to what the source has instead.
    fn drop_refused(&mut self, change: &Change) {
        let Some(step) = change.step else {
            return;
        };
        let mut refused = Vec::new();
        for steps in [&mut self.undo, &mut self.redo] {
            steps.retain_mut(|made| {
                let Step::Cells(cells) = made else {
                    return true;
                };
                refused.extend(cells.extract_if(.., |cell| {
                    cell.step == step
                        && cell.key == change.key
                        && change.changes.contains_key(&cell.column)
                }));
                !cells.is_empty()
            });
        }
        for gone in refused {
            let steps = self.undo.iter_mut().chain(&mut self.redo);
            let cells = steps.flat_map(|made| match made {
                Step::Cells(cells) => cells.iter_mut(),
                _ => [].iter_mut(),
            });
            let next = cells
                .filter(|cell| {
                    cell.step > step && cell.key == gone.key && cell.column == gone.column
                })
                .min_by_key(|cell| cell.step);
            if let Some(next) = next.filter(|next| next.before == gone.after) {
                next.before = gone.before;
            }
        }
    }

    /// A new step: what was taken back can't be made again after it.
    pub(super) fn push(&mut self, step: Step) {
        self.undo.push(step);
        self.redo.clear();
    }
}

/// What saving needs: the rows held, the thread that asks the source,
/// the columns, what was saved, and the key field.
#[derive(Clone)]
pub(super) struct Saving {
    pub(super) cache: i3tui_kernel::Ref<Cache>,
    pub(super) worker: i3tui_kernel::Ref<Worker>,
    pub(super) history: i3tui_kernel::Ref<History>,
    pub(super) columns: Vec<Column>,
    pub(super) key: String,
}

impl Saving {
    /// Filters the cursor's column by the cell under it, or lets that
    /// filter go. An empty cell, or a row not here yet, filters nothing.
    pub(super) fn like(&self, view: &mut View) {
        let Some(column) = self.columns.get(view.col) else {
            return;
        };
        let text = self
            .value_at(view.row, view.col)
            .map_or_else(String::new, |(_, value)| super::source::text(&value));
        if text.is_empty() {
            view.note = Some("nothing here to filter by".into());
        } else {
            view.like(&column.key, &text);
        }
    }

    /// A cell's value as held now, while its row is.
    pub(super) fn value_at(&self, at: usize, col: usize) -> Option<(String, Value)> {
        let column = self.columns.get(col)?;
        let cache = self.cache.borrow();
        let key = key_of(&cache, at, &self.key)?;
        let Row::Loaded(row) = cache.row(at) else {
            return None;
        };
        Some((key, row.get(&column.key).cloned().unwrap_or(Value::Null)))
    }

    /// A cell typed: the change, or why the column can't take it.
    pub(super) fn change(
        &self,
        at: usize,
        col: usize,
        text: &str,
    ) -> Result<Option<CellChange>, String> {
        let Some(column) = self.columns.get(col).filter(|c| c.key != self.key) else {
            return Ok(None);
        };
        let after = typed_value(column, text)?;
        Ok(self.value_at(at, col).map(|(key, before)| CellChange {
            at,
            key,
            column: column.key.clone(),
            before,
            after,
            step: 0,
        }))
    }

    /// Row `key` as held now, null when it isn't at `at`.
    fn row_as(&self, at: usize, key: &str) -> Value {
        let cache = self.cache.borrow();
        match cache.row(at) {
            Row::Loaded(row) if key_of(&cache, at, &self.key).as_deref() == Some(key) => {
                row.clone()
            }
            _ => Value::Null,
        }
    }

    /// Keeps the open edit on its own row after the rows moved, sorted
    /// by a click say or one added above.
    pub(super) fn follow_edit(&self, view: &mut View) {
        if let Some(edit) = &mut view.edit
            && let Some(at) = place_of(&self.cache.borrow(), edit.row, &edit.key, &self.key)
        {
            edit.row = at;
        }
    }

    /// Shows each change at once and asks the source to keep them, a
    /// row's in one update. `step` is theirs, when they're one.
    fn send(&self, changes: &[CellChange], step: Option<u64>) {
        let mut rows: Vec<(usize, String, Vec<&CellChange>)> = Vec::new();
        for change in changes {
            match rows
                .iter_mut()
                .find(|(at, key, _)| *at == change.at && *key == change.key)
            {
                Some((_, _, cells)) => cells.push(change),
                None => rows.push((change.at, change.key.clone(), vec![change])),
            }
        }
        for (at, key, cells) in rows {
            let at = place_of(&self.cache.borrow(), at, &key, &self.key).unwrap_or(at);
            let before = self.row_as(at, &key);
            let mut fields = serde_json::Map::new();
            for cell in &cells {
                fields.insert(cell.column.clone(), cell.after.clone());
                let held = before.get(&cell.column).unwrap_or(&cell.before);
                let mut history = self.history.borrow_mut();
                history.ask(&key, &cell.column, held);
            }
            if let Some(mut after) = before.as_object().cloned() {
                after.extend(fields.clone());
                self.cache.borrow_mut().set_row(at, Value::Object(after));
            }
            self.worker.borrow().send(Job::Save(Change {
                at,
                column: cells.first().map_or_else(String::new, |c| c.column.clone()),
                key,
                changes: fields,
                step,
            }));
        }
    }

    /// Saves `changes` as one step to take back.
    pub(super) fn keep(&self, mut changes: Vec<CellChange>) {
        if changes.is_empty() {
            return;
        }
        let step = {
            let mut history = self.history.borrow_mut();
            history.made += 1;
            history.made
        };
        for change in &mut changes {
            change.step = step;
        }
        self.send(&changes, Some(step));
        self.history.borrow_mut().push(Step::Cells(changes));
    }

    /// Each column of the selection filled down with its top row's value,
    /// as one step; the key column is left.
    pub(super) fn fill_down(&self, range: Range, view: &mut View) {
        let ((top, left), (bottom, right)) = range;
        let mut changes = Vec::new();
        for col in left..=right {
            let Some((_, value)) = self.value_at(top, col) else {
                continue;
            };
            let Some(column) = self.columns.get(col).filter(|c| c.key != self.key) else {
                continue;
            };
            for at in top + 1..=bottom {
                if let Some((key, before)) = self.value_at(at, col)
                    && before != value
                {
                    changes.push(CellChange {
                        at,
                        key,
                        column: column.key.clone(),
                        before,
                        after: value.clone(),
                        step: 0,
                    });
                }
            }
        }
        let n = changes.len();
        self.keep(changes);
        view.note = Some(format!("filled {n} {}", cells(n)));
    }

    /// The selected cells emptied, as one step; the key column is left.
    pub(super) fn clear(&self, range: Range, view: &mut View) {
        let ((top, left), (bottom, right)) = range;
        let mut changes = Vec::new();
        for col in left..=right {
            let Some(column) = self.columns.get(col).filter(|c| c.key != self.key) else {
                continue;
            };
            for at in top..=bottom {
                if let Some((key, before)) = self.value_at(at, col)
                    && !before.is_null()
                {
                    changes.push(CellChange {
                        at,
                        key,
                        column: column.key.clone(),
                        before,
                        after: Value::Null,
                        step: 0,
                    });
                }
            }
        }
        let n = changes.len();
        self.keep(changes);
        view.note = Some(format!("cleared {n} {}", cells(n)));
    }

    /// Asks the source for a new row, empty but for what it fills in.
    pub(super) fn add(&self, view: &mut View) {
        self.worker
            .borrow()
            .send(Job::Add(Value::Object(serde_json::Map::new()), true));
        view.note = Some("adding a row…".into());
    }

    /// Asks the source to delete row `key`, wherever the cursor is by
    /// now.
    pub(super) fn delete(&self, key: String, view: &mut View) {
        let at = place_of(&self.cache.borrow(), view.row, &key, &self.key);
        let row = at.map_or(Value::Null, |at| self.row_as(at, &key));
        view.note = Some(format!("deleting {key}…"));
        self.worker.borrow().send(Job::Delete(row, key, true));
    }

    /// What the source said: a cell saved, a row added or deleted. A row
    /// added or deleted fetches the rows again, and is a step to take
    /// back unless it was an undo's. It moves the rows, so visual mode,
    /// which chooses them by place, ends.
    pub(super) fn settle(&self, answer: Answer, view: &mut View) {
        let mut cache = self.cache.borrow_mut();
        match answer {
            Answer::Saved(saved) => {
                let mut history = self.history.borrow_mut();
                let (key, columns) = (&self.key, &self.columns);
                settle(&mut cache, &mut history, key, columns, saved, view);
            }
            Answer::Added(Ok(row), step) => {
                cache.refresh();
                view.end_visual();
                // An undo's says what it undid already.
                if step {
                    let key = row.get(&self.key).map_or_else(String::new, plain);
                    view.note = Some(format!("added {key}"));
                    self.history.borrow_mut().push(Step::Added(row));
                }
            }
            Answer::Added(Err(why), _) => view.note = Some(format!("not added: {why}")),
            Answer::Deleted(row, key, Ok(()), step) => {
                cache.refresh();
                view.end_visual();
                if step {
                    view.note = Some(format!("deleted {key}"));
                    if row.is_object() {
                        self.history.borrow_mut().push(Step::Deleted(row));
                    }
                }
            }
            Answer::Deleted(_, key, Err(why), _) => {
                view.note = Some(format!("{key} not deleted: {why}"));
            }
        }
    }

    /// The cell edited, saved; a value the column can't take is refused
    /// here.
    pub(super) fn save(&self, save: &Save, view: &mut View) {
        let Some(at) = place_of(&self.cache.borrow(), save.row, &save.key, &self.key) else {
            view.note = Some(format!("not saved: row {} is no longer here", save.key));
            return;
        };
        match self.change(at, save.col, &save.text) {
            Ok(change) => self.keep(change.into_iter().collect()),
            Err(why) => {
                view.refused = Some(Refused {
                    row: at,
                    col: save.col,
                    why,
                });
            }
        }
    }

    /// Text pasted on the cursor's cell: lines down, tabs across, as a
    /// spreadsheet copies; each cell that can take it saved.
    pub(super) fn paste(&self, text: &str, view: &mut View) {
        // From the selection's top left, or the cursor's cell.
        let ((top, left), _) = view
            .range()
            .unwrap_or(((view.row, view.col), (view.row, view.col)));
        let text = text.strip_suffix('\n').unwrap_or(text);
        let mut changes = Vec::new();
        let mut refused = None;
        let mut skipped = 0usize;
        for (r, line) in text.split('\n').enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            for (c, cell) in line.split('\t').enumerate() {
                let (at, col) = (top + r, left + c);
                match self.change(at, col, cell) {
                    Ok(Some(change)) => changes.push(change),
                    Ok(None) => skipped += 1,
                    Err(why) => {
                        skipped += 1;
                        refused.get_or_insert(Refused { row: at, col, why });
                    }
                }
            }
        }
        let pasted = changes.len();
        self.keep(changes);
        view.note = Some(match skipped {
            0 => format!("pasted {pasted} {}", cells(pasted)),
            _ => format!("pasted {pasted} {}, {skipped} not", cells(pasted)),
        });
        if refused.is_some() {
            view.refused = refused;
        }
    }

    /// Takes back the last step, or makes again the last taken back; for
    /// cells the cursor goes to the first.
    pub(super) fn undo(&self, redo: bool, view: &mut View) {
        let step = {
            let mut held = self.history.borrow_mut();
            let history = &mut *held;
            let (from, to) = if redo {
                (&mut history.redo, &mut history.undo)
            } else {
                (&mut history.undo, &mut history.redo)
            };
            let Some(step) = from.pop() else {
                view.note = Some(
                    if redo {
                        "nothing to redo"
                    } else {
                        "nothing to undo"
                    }
                    .into(),
                );
                return;
            };
            to.push(step.clone());
            step
        };
        let did = if redo { "redid" } else { "undid" };
        // A row added comes back by adding it again, keyed as it was; one
        // deleted goes by deleting it.
        let row_job = |row: &Value, add: bool| {
            let key = row.get(&self.key).map_or_else(String::new, plain);
            let job = if add {
                Job::Add(row.clone(), false)
            } else {
                Job::Delete(row.clone(), key.clone(), false)
            };
            self.worker.borrow().send(job);
            key
        };
        match step {
            Step::Cells(cells) => {
                let sent: Vec<CellChange> = if redo {
                    cells.clone()
                } else {
                    cells.iter().map(CellChange::undone).collect()
                };
                self.send(&sent, None);
                if let Some(first) = cells.first() {
                    let at = place_of(&self.cache.borrow(), first.at, &first.key, &self.key);
                    view.row = at.unwrap_or(first.at);
                    let col = self.columns.iter().position(|c| c.key == first.column);
                    view.col = col.unwrap_or(view.col);
                }
                let n = cells.len();
                view.note = Some(format!("{did} {n} {}", self::cells(n)));
            }
            Step::Added(row) => {
                let key = row_job(&row, redo);
                view.note = Some(format!("{did} adding {key}"));
            }
            Step::Deleted(row) => {
                let key = row_job(&row, !redo);
                view.note = Some(format!("{did} deleting {key}"));
            }
        }
    }
}

/// A value as plain text: a string without its quotes.
pub(super) fn plain(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// "cell" or "cells", for `n`.
pub(super) const fn cells(n: usize) -> &'static str {
    if n == 1 { "cell" } else { "cells" }
}

/// The text a copy takes, its cells as shown: a block of rows, tabs
/// between their cells, from the top left to the bottom right. None while
/// a row of it is still on its way.
pub(super) fn copied(
    cache: &Cache,
    columns: &[Column],
    zone: Zone,
    range: Range,
) -> Option<String> {
    let ((top, left), (bottom, right)) = range;
    let mut lines = Vec::new();
    for at in top..=bottom {
        let Row::Loaded(row) = cache.row(at) else {
            return None;
        };
        let cells: Vec<String> = (left..=right)
            .filter_map(|n| columns.get(n))
            .map(|c| cell(c, row, zone))
            .collect();
        lines.push(cells.join("\t"));
    }
    Some(lines.join("\n"))
}
