//! What a data table's keys change: where the cursor is, what's asked
//! of the source (order, filters, search), and the line you type a search
//! or a filter on. Pure, so the keys are tested without drawing.

use i3tui_kernel::{KeyCode, KeyEvent, Mods};
use i3tui_text::Editor;

use super::edit::Editing;
use super::source::Query;
use crate::base::TabTo;
use crate::field::press;
use crate::list::Dir;
use crate::reading::Scroll;

/// A line being typed under the rows, edited as an input box is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Prompt {
    /// Text any value must contain, after `/`.
    Search(Editor),
    /// The filter row under the headings, after `f`: a box for each
    /// column, the text its values must contain, and the one typed in.
    Filters(usize, Vec<Editor>),
}

impl Prompt {
    /// The line being typed: the search, or the filter box you're in.
    #[cfg(test)]
    pub(crate) fn editor(&self) -> Option<&Editor> {
        match self {
            Self::Search(ed) => Some(ed),
            Self::Filters(at, eds) => eds.get(*at),
        }
    }

    fn editor_mut(&mut self) -> Option<&mut Editor> {
        match self {
            Self::Search(ed) => Some(ed),
            Self::Filters(at, eds) => eds.get_mut(*at),
        }
    }
}

/// What the table shows and asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct View {
    /// Saves sent, counted so each one draws the table again: a cell
    /// turned over where it is changes nothing else the view holds.
    pub(crate) saves: u64,
    pub(crate) row: usize,
    pub(crate) col: usize,
    /// The first row shown, kept across a resize.
    pub(crate) scroll: Scroll,
    pub(crate) sort: Option<(String, Dir)>,
    pub(crate) search: String,
    pub(crate) filters: Vec<(String, String)>,
    pub(crate) prompt: Option<Prompt>,
    /// The cell being edited.
    pub(crate) edit: Option<Edit>,
    /// A change the source refused, and why: shown until the next key.
    pub(crate) refused: Option<Refused>,
    /// What the last key did, a copy or a paste: shown until the next.
    pub(crate) note: Option<String>,
    /// The key of a row asked about deleting: `y` deletes it, any other
    /// key keeps it.
    pub(crate) deleting: Option<String>,
    /// Where a selection started: it runs from here to the cursor.
    pub(crate) anchor: Option<(usize, usize)>,
    /// What the selection takes: the block of cells, whole rows, whole
    /// columns, or the rows visual mode chooses.
    pub(crate) shape: Shape,
    /// The selection was started with a key, `v` or `V`: moves stretch
    /// it until Esc.
    pub(crate) held: bool,
    /// A copy or a pick of visual mode's rows found some not here: they're
    /// fetched, and how it goes is said until the next key.
    pub(crate) short: bool,
    /// The last row and column when the selection started, for one of
    /// whole rows or columns.
    pub(crate) extent: (usize, usize),
    /// The columns' keys in the order shown; empty, the code's order.
    pub(crate) order: Vec<String>,
    /// A heading held down: the column it's at now, and whether it moved.
    pub(crate) drag: Option<(usize, bool)>,
    /// A count typed before a move, as in `5j`.
    pub(crate) count: Option<usize>,
    /// The first `g` of `g g` came.
    pub(crate) g: bool,
    /// The `z`, `y` or `d` before: the first of `z z`, `y y` or `d d`.
    pub(crate) before: Option<char>,
    /// Rows clicked, counted so each click picks its cell once.
    pub(crate) clicks: u32,
    /// The last press on a row: its row, column and when, for a double
    /// click.
    pub(crate) pressed: Option<(usize, usize, std::time::Instant)>,
    /// Double clicks on a row, counted so each picks the row once, as
    /// `Enter` does.
    pub(crate) doubles: u32,
}

/// What a selection takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shape {
    /// The block of cells from where it started to the cursor.
    #[default]
    Cells,
    /// Every cell of the rows it runs over.
    Rows,
    /// Every cell of the columns it runs over.
    Columns,
    /// The rows visual mode chooses, to copy or pick: no key fills,
    /// empties or pastes over them.
    Visual,
}

impl Shape {
    /// The selection `key` starts: `v` visual mode, Ctrl+v cells, `V` or
    /// Shift+Space whole rows, Ctrl+Space whole columns.
    fn asked(key: &KeyEvent) -> Option<Self> {
        match (key.code, key.mods) {
            (KeyCode::Char('v'), m) if m.is_empty() => Some(Self::Visual),
            (KeyCode::Char('v'), m) if m == Mods::CTRL => Some(Self::Cells),
            (KeyCode::Char('V'), m) if m.is_empty() || m == Mods::SHIFT => Some(Self::Rows),
            (KeyCode::Char(' '), m) if m == Mods::SHIFT => Some(Self::Rows),
            (KeyCode::Char(' '), m) if m == Mods::CTRL => Some(Self::Columns),
            _ => None,
        }
    }
}

/// The most a count before a move goes to.
const MOST_COUNT: usize = 99_999;

/// The cells from the top left to the bottom right, as rows and columns.
pub(crate) type Range = ((usize, usize), (usize, usize));

/// What a copy takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Take {
    /// The cursor's cell.
    Cell,
    /// The cursor's row, its cells apart by tabs.
    Row,
}

/// A cell being edited: where, its row's key, the text as it was and as
/// it's typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Edit {
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) key: String,
    pub(crate) was: String,
    pub(crate) editor: Editor,
    /// A pick column's options, gone through in place of typing.
    pub(crate) picks: Option<Vec<String>>,
}

/// The option `key` goes to from `now` in a pick column: Space or
/// Right the next, Left the one before, round at the ends; a letter the
/// next after `now` starting with it.
fn picked(options: &[String], now: &str, key: &KeyEvent) -> Option<String> {
    let n = options.len();
    if n == 0 {
        return None;
    }
    let at = options.iter().position(|o| o == now);
    let to = match key.code {
        KeyCode::Char(' ') | KeyCode::Right => at.map_or(0, |at| (at + 1) % n),
        KeyCode::Left => at.map_or(n - 1, |at| (at + n - 1) % n),
        KeyCode::Char(c) => {
            let starts = |i: &usize| {
                options[*i]
                    .chars()
                    .next()
                    .is_some_and(|first| first.eq_ignore_ascii_case(&c))
            };
            let from = at.map_or(0, |at| at + 1);
            (from..n).chain(0..from).find(|i| starts(i))?
        }
        _ => return None,
    };
    options.get(to).cloned()
}

/// A change refused: the cell, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refused {
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) why: String,
}

/// A cell's new text, to save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Save {
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) key: String,
    pub(crate) text: String,
}

/// What the keys need to know of the table as drawn.
pub(crate) struct Facts<'a> {
    /// The last row, once the source has said how many.
    pub(crate) last: Option<usize>,
    /// Rows in view.
    pub(crate) page: usize,
    /// Each column's key.
    pub(crate) columns: &'a [String],
    /// The cursor's cell, when it can be edited: its row's key, its
    /// text, and how it's edited.
    pub(crate) cell: Option<(String, String, Editing)>,
    /// The cursor's row's key, when it's here and rows can be added and
    /// deleted.
    pub(crate) row: Option<String>,
    /// Rows can be added and deleted.
    pub(crate) editable: bool,
    /// There are rows, as far as the source has said.
    pub(crate) any: bool,
}

/// What a key did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Did {
    /// The view changed.
    Changed,
    /// Enter on a row: pick it, with visual mode's rows while it's on.
    Pick,
    /// A cell edited: save it, the view changed too.
    Save(Save),
    /// Copy to the clipboard.
    Copy(Take),
    /// Copy visual mode's rows, and back to normal.
    Yank,
    /// Take back the last change saved.
    Undo,
    /// Make again the last change taken back.
    Redo,
    /// Add a row.
    Add,
    /// Delete the row with this key, as `y` answered.
    Delete(String),
    /// Fetch the rows again.
    Reload,
    /// Only the rows with the cursor's value in its column.
    Like,
    /// Fill the selection down from its top row.
    FillDown,
    /// Empty the selected cells.
    Clear,
    /// Not a key of the table's.
    No,
}

impl View {
    /// The query the view asks of the source, its window left to the cache.
    pub(crate) fn query(&self) -> Query {
        Query {
            sort: self.sort.clone(),
            filters: self.filters.clone(),
            search: self.search.clone(),
            ..Query::default()
        }
    }

    /// The text column `key` is filtered by, if it is.
    pub(crate) fn filter(&self, key: &str) -> Option<&str> {
        self.filters
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, text)| text.as_str())
    }

    /// Sorts by column `key`: up, then down, then the source's own order.
    /// The rows visual mode chose by place are others then, so it ends.
    pub(crate) fn sort_by(&mut self, key: &str) {
        self.end_visual();
        self.sort = match &self.sort {
            Some((k, Dir::Asc)) if k == key => Some((key.to_owned(), Dir::Desc)),
            Some((k, Dir::Desc)) if k == key => None,
            _ => Some((key.to_owned(), Dir::Asc)),
        };
    }

    /// The selection, when there is one: from its top left to its bottom
    /// right. Whole rows run across every column, whole columns down every
    /// row.
    pub(crate) fn range(&self) -> Option<Range> {
        let (r, c) = self.anchor?;
        let (rows, cols) = (
            (r.min(self.row), r.max(self.row)),
            (c.min(self.col), c.max(self.col)),
        );
        let (last_row, last_col) = self.extent;
        Some(match self.shape {
            Shape::Cells => ((rows.0, cols.0), (rows.1, cols.1)),
            Shape::Rows | Shape::Visual => ((rows.0, 0), (rows.1, last_col.max(cols.1))),
            Shape::Columns => ((0, cols.0), (last_row.max(rows.1), cols.1)),
        })
    }

    /// Starts a selection of `shape` at the cursor, held till Esc; the
    /// same key again lets it go.
    fn start(&mut self, shape: Shape, facts: &Facts<'_>) {
        // A count typed before it isn't the next move's.
        self.count = None;
        self.g = false;
        if self.held && self.shape == shape {
            self.let_go();
            return;
        }
        let last = facts.last.unwrap_or(self.row);
        self.extent = (last, facts.columns.len().saturating_sub(1));
        self.anchor = Some((self.row, self.col));
        self.shape = shape;
        self.held = true;
    }

    /// No selection.
    pub(super) fn let_go(&mut self) {
        self.anchor = None;
        self.shape = Shape::Cells;
        self.held = false;
        self.short = false;
    }

    /// A move held with Shift starts a selection, or stretches it; one
    /// without lets it go.
    fn select(&mut self, key: &KeyEvent) {
        let arrow = matches!(
            key.code,
            KeyCode::Up
                | KeyCode::Down
                | KeyCode::Left
                | KeyCode::Right
                | KeyCode::PageUp
                | KeyCode::PageDown
                | KeyCode::Home
                | KeyCode::End
        );
        let step = matches!(key.code, KeyCode::Char('h' | 'j' | 'k' | 'l' | 'g' | 'G'));
        if self.held && (arrow || step) {
            return;
        }
        if arrow && key.mods == Mods::SHIFT {
            self.anchor.get_or_insert((self.row, self.col));
        } else if arrow || step {
            self.let_go();
        }
    }

    /// Shows only the rows with `text` in column `key`, or all of them
    /// again when that's the filter already.
    pub(super) fn like(&mut self, key: &str, text: &str) {
        let same = self.filter(key) == Some(text);
        self.filters.retain(|(k, _)| k != key);
        if !same {
            self.filters.push((key.to_owned(), text.to_owned()));
        }
        self.back_to_top();
    }

    /// Back to the first row, as after the rows asked for changed, and out
    /// of visual mode, whose rows they were.
    fn back_to_top(&mut self) {
        self.end_visual();
        self.row = 0;
        self.scroll.set(0);
    }

    /// Applies `key`.
    pub(crate) fn key(&mut self, key: &KeyEvent, facts: &Facts<'_>) -> Did {
        self.refused = None;
        self.note = None;
        self.short = false;
        if self.prompt.is_some() {
            return self.typed(key, facts);
        }
        if self.edit.is_some() {
            return self.editing(key, facts);
        }
        if let Some(did) = self.not_a_move(key, facts) {
            return did;
        }
        if let Some(shape) = Shape::asked(key) {
            if shape == Shape::Visual && !facts.any {
                return Did::No;
            }
            self.start(shape, facts);
            return Did::Changed;
        }
        if key.mods == Mods::CTRL {
            return self.ctrl_key(key, facts);
        }
        if key.mods == Mods::CTRL | Mods::SHIFT && key.code == KeyCode::Char('Z') {
            return self.steps(Did::Redo, facts);
        }
        if !(key.mods.is_empty() || key.mods == Mods::SHIFT) {
            return Did::No;
        }
        // A count before a move, `5j`; a lone `0` is the first column.
        if let KeyCode::Char(d @ '0'..='9') = key.code
            && key.mods.is_empty()
            && (d != '0' || self.count.is_some())
        {
            let digit = usize::from(d as u8 - b'0');
            self.count = Some((self.count.unwrap_or(0) * 10 + digit).min(MOST_COUNT));
            return Did::Changed;
        }
        let count = self.count.take();
        let g = key.code == KeyCode::Char('g') && key.mods.is_empty();
        let gg = g && self.g;
        self.g = g && !gg;
        if self.g {
            // The count waits for the second `g`.
            self.count = count;
            return Did::Changed;
        }
        self.select(key);
        let row = self.row;
        let times = count.unwrap_or(1);
        let cols = facts.columns.len();
        let clamp = |to: usize| facts.last.map_or(to, |last| to.min(last));
        let top = self.scroll.top();
        let page = facts.page.max(1);
        match key.code {
            _ if gg => self.row = clamp(count.map_or(0, |c| c.saturating_sub(1))),
            KeyCode::Down | KeyCode::Char('j') => self.row = clamp(row + times),
            KeyCode::Up | KeyCode::Char('k') => self.row = row.saturating_sub(times),
            KeyCode::PageDown => self.row = clamp(row + page * times),
            KeyCode::PageUp => self.row = row.saturating_sub(page * times),
            KeyCode::Home => self.row = 0,
            KeyCode::End => self.row = facts.last.unwrap_or(row),
            KeyCode::Char('G') => {
                self.row = match count {
                    Some(c) => clamp(c.saturating_sub(1)),
                    None => facts.last.unwrap_or(row),
                };
            }
            KeyCode::Char('H') => self.row = clamp(top),
            KeyCode::Char('M') => self.row = clamp(top + page / 2),
            KeyCode::Char('L') => self.row = clamp(top + page - 1),
            KeyCode::Left | KeyCode::Char('h' | 'b') => {
                self.col = self.col.saturating_sub(times);
            }
            KeyCode::Right | KeyCode::Char('l' | 'w') => {
                self.col = (self.col + times).min(cols.saturating_sub(1));
            }
            KeyCode::Char('0' | '^') => self.col = 0,
            KeyCode::Char('$') => self.col = cols.saturating_sub(1),
            KeyCode::Char('s') => {
                let Some(column) = facts.columns.get(self.col) else {
                    return Did::No;
                };
                self.sort_by(column);
                self.back_to_top();
            }
            KeyCode::Char('/') => self.prompt = Some(Prompt::Search(Editor::line(&self.search))),
            KeyCode::Char('f') => return self.open_filters(facts),
            KeyCode::Char('F') if !self.filters.is_empty() || !self.search.is_empty() => {
                self.filters.clear();
                self.search.clear();
                self.back_to_top();
            }
            KeyCode::Char('y') => return Did::Copy(Take::Cell),
            KeyCode::Char('Y') => return Did::Copy(Take::Row),
            KeyCode::Enter => return Did::Pick,
            _ => return Did::No,
        }
        Did::Changed
    }

    /// The keys that do more than move, tried before those that do.
    fn not_a_move(&mut self, key: &KeyEvent, facts: &Facts<'_>) -> Option<Did> {
        self.two_keys(key, facts)
            .or_else(|| self.visual_key(key))
            .or_else(|| self.changes(key, facts))
            .or_else(|| self.verb(key, facts))
    }

    /// The verbs of one letter: `u` undoes, `r` fetches the rows again and
    /// `*` shows only those like the cell.
    fn verb(&mut self, key: &KeyEvent, facts: &Facts<'_>) -> Option<Did> {
        if !(key.mods.is_empty() || key.mods == Mods::SHIFT) {
            return None;
        }
        let did = match key.code {
            KeyCode::Char('u') if facts.editable => self.steps(Did::Undo, facts),
            KeyCode::Char('r') => Did::Reload,
            KeyCode::Char('*') => Did::Like,
            _ => return None,
        };
        self.count = None;
        self.g = false;
        Some(did)
    }

    /// The keys of two, `g g` aside: `z z`, `z t` and `z b` scroll the
    /// cursor's row to the middle, the top and the bottom, `y y` copies the
    /// row and `d d` asks about deleting it. A `z` or a `d` then any other
    /// key does nothing. `y` copies at once, so only a second is waited
    /// for.
    fn two_keys(&mut self, key: &KeyEvent, facts: &Facts<'_>) -> Option<Did> {
        let before = self.before.take();
        if self.deleting.is_some() {
            return None;
        }
        let plain = key.mods.is_empty();
        let page = facts.page.max(1);
        match (before, key.code) {
            (Some('y'), KeyCode::Char('y')) if plain => return Some(Did::Copy(Take::Row)),
            (Some('d'), KeyCode::Char('d')) if plain => self.ask_delete(facts),
            (Some('z'), KeyCode::Char('z')) if plain => {
                self.scroll.set(self.row.saturating_sub(page / 2));
            }
            (Some('z'), KeyCode::Char('t')) if plain => self.scroll.set(self.row),
            (Some('z'), KeyCode::Char('b')) if plain => {
                self.scroll.set((self.row + 1).saturating_sub(page));
            }
            (Some('z' | 'd'), _) => {}
            (_, KeyCode::Char(c @ ('z' | 'd')))
                if plain && (c == 'z' || (facts.editable && !self.visual())) =>
            {
                self.before = Some(c);
                self.count = None;
                self.g = false;
            }
            (_, KeyCode::Char('y')) if plain && self.anchor.is_none() => {
                self.before = Some('y');
                return None;
            }
            _ => return None,
        }
        Some(Did::Changed)
    }

    /// Undo or redo, `did`: a change, so visual mode ends before it.
    fn steps(&mut self, did: Did, facts: &Facts<'_>) -> Did {
        if facts.editable {
            self.end_visual();
        }
        did
    }

    /// A key with Ctrl: a copy, undo and redo, a fill down when it's
    /// editable, and half and whole pages, `Ctrl-d`, `Ctrl-u`, `Ctrl-f`
    /// and `Ctrl-b`, as many as a count says. In visual mode `Ctrl-d`
    /// always moves.
    fn ctrl_key(&mut self, key: &KeyEvent, facts: &Facts<'_>) -> Did {
        let times = self.count.take().unwrap_or(1);
        let half = (facts.page / 2).max(1) * times;
        let page = facts.page.max(1) * times;
        let clamp = |to: usize| facts.last.map_or(to, |last| to.min(last));
        let row = self.row;
        match key.code {
            KeyCode::Char('c') => return Did::Copy(Take::Cell),
            KeyCode::Char('d') if facts.editable && !self.visual() => return Did::FillDown,
            KeyCode::Char('z') => return self.steps(Did::Undo, facts),
            KeyCode::Char('y') => return self.steps(Did::Redo, facts),
            KeyCode::Char('r') if facts.editable => return self.steps(Did::Redo, facts),
            KeyCode::Char('d') => self.row = clamp(row + half),
            KeyCode::Char('u') => self.row = row.saturating_sub(half),
            KeyCode::Char('f') => self.row = clamp(row + page),
            KeyCode::Char('b') => self.row = row.saturating_sub(page),
            _ => return Did::No,
        }
        Did::Changed
    }

    /// Asks about deleting the cursor's row, when it's here: that one
    /// alone, so visual mode ends.
    fn ask_delete(&mut self, facts: &Facts<'_>) {
        self.deleting.clone_from(&facts.row);
        if self.deleting.is_some() {
            self.end_visual();
        }
    }

    /// A key that starts a change, while the table is editable: Enter, F2
    /// `i` or `a` edits the cell, `o` or `O` adds a row, `D` or Delete asks
    /// about deleting one, and the answer to that. Each ends visual mode.
    fn changes(&mut self, key: &KeyEvent, facts: &Facts<'_>) -> Option<Did> {
        if let Some(row) = self.deleting.take() {
            if key.code == KeyCode::Char('y') && key.mods.is_empty() {
                return Some(Did::Delete(row));
            }
            self.note = Some(format!("kept {row}"));
            return Some(Did::Changed);
        }
        if key.code == KeyCode::Esc && self.anchor.is_some() {
            self.let_go();
            return Some(Did::Changed);
        }
        let bare = key.mods.is_empty() || key.mods == Mods::SHIFT;
        if facts.editable && bare && key.code == KeyCode::Char('O') {
            self.end_visual();
            return Some(Did::Add);
        }
        if facts.editable && key.mods.is_empty() {
            match key.code {
                KeyCode::Char('o') => {
                    self.end_visual();
                    return Some(Did::Add);
                }
                KeyCode::Delete if self.anchor.is_some() && !self.visual() => {
                    return Some(Did::Clear);
                }
                KeyCode::Delete => {
                    self.ask_delete(facts);
                    return Some(Did::Changed);
                }
                _ => {}
            }
        }
        if facts.editable
            && key.code == KeyCode::Char('D')
            && (key.mods.is_empty() || key.mods == Mods::SHIFT)
        {
            self.ask_delete(facts);
            return Some(Did::Changed);
        }
        let Some((row_key, text, editing)) = &facts.cell else {
            return None;
        };
        let opens = matches!(
            key.code,
            KeyCode::Enter | KeyCode::F(2) | KeyCode::Char('i' | 'a')
        );
        if !key.mods.is_empty() {
            return None;
        }
        // A yes or no is turned over where it is, Space too.
        if let Editing::Turned(to) = editing
            && (opens || key.code == KeyCode::Char(' '))
        {
            self.let_go();
            return Some(Did::Save(Save {
                row: self.row,
                col: self.col,
                key: row_key.clone(),
                text: to.clone(),
            }));
        }
        if !opens {
            return None;
        }
        self.let_go();
        self.edit = Some(Edit {
            row: self.row,
            col: self.col,
            key: row_key.clone(),
            was: text.clone(),
            editor: Editor::line(text),
            picks: match editing {
                Editing::Picked(options) => Some(options.clone()),
                _ => None,
            },
        });
        Some(Did::Changed)
    }

    /// A key while a cell is edited: Enter saves it and goes down, Tab
    /// and Shift+Tab save it and go across, Up and Down save it and go
    /// there, Esc leaves it as it was.
    fn editing(&mut self, key: &KeyEvent, facts: &Facts<'_>) -> Did {
        let Some(edit) = &mut self.edit else {
            return Did::No;
        };
        let cols = facts.columns.len();
        let clamp = |to: usize| facts.last.map_or(to, |last| to.min(last));
        let (row, col) = (self.row, self.col);
        let to = match (key.code, key.mods) {
            (KeyCode::Esc, _) => {
                self.edit = None;
                return Did::Changed;
            }
            (KeyCode::Enter | KeyCode::Down, _) => (clamp(row + 1), col),
            (KeyCode::Up, _) => (row.saturating_sub(1), col),
            // Across, and at a row's end on to the next row, as in a
            // spreadsheet: the cell is being typed, so Tab stays.
            (KeyCode::Tab | KeyCode::BackTab, _) => {
                let forward = key.code == KeyCode::Tab;
                match TabTo::from(col, cols, forward) {
                    TabTo::Stop(to) => (row, to),
                    TabTo::Out(to) if forward => (clamp(row + 1), to),
                    TabTo::Out(to) => (row.saturating_sub(1), to),
                }
            }
            _ => {
                if let Some(options) = &edit.picks {
                    let now = edit.editor.text();
                    if let Some(to) = picked(options, &now, key) {
                        edit.editor = Editor::line(&to);
                    }
                } else if let Some(p) = press(key) {
                    edit.editor.press(p);
                }
                return Did::Changed;
            }
        };
        let Some(edit) = self.edit.take() else {
            return Did::No;
        };
        (self.row, self.col) = to;
        let text = edit.editor.text();
        if text == edit.was {
            return Did::Changed;
        }
        Did::Save(Save {
            row: edit.row,
            col: edit.col,
            key: edit.key,
            text,
        })
    }

    /// Opens the filter row, a box under each column holding what it's
    /// filtered by, typing in the cursor's column.
    fn open_filters(&mut self, facts: &Facts<'_>) -> Did {
        if facts.columns.get(self.col).is_none() {
            return Did::No;
        }
        let eds = facts
            .columns
            .iter()
            .map(|key| Editor::line(self.filter(key).unwrap_or_default()))
            .collect();
        self.prompt = Some(Prompt::Filters(self.col, eds));
        Did::Changed
    }

    /// A key while a search or a filter is typed: Enter asks for it, Esc
    /// leaves it as it was.
    fn typed(&mut self, key: &KeyEvent, facts: &Facts<'_>) -> Did {
        let Some(prompt) = &mut self.prompt else {
            return Did::No;
        };
        match key.code {
            KeyCode::Esc => self.prompt = None,
            // Along the filter row: the next box, the one before.
            KeyCode::Tab | KeyCode::BackTab if matches!(prompt, Prompt::Filters(..)) => {
                if let Prompt::Filters(at, eds) = prompt {
                    let n = eds.len().max(1);
                    *at = if key.code == KeyCode::Tab {
                        (*at + 1) % n
                    } else {
                        (*at + n - 1) % n
                    };
                }
            }
            KeyCode::Enter => {
                match self.prompt.take() {
                    Some(Prompt::Search(ed)) => ed.text().trim().clone_into(&mut self.search),
                    Some(Prompt::Filters(_, eds)) => {
                        // Every box at once: an empty one drops its filter.
                        self.filters = facts
                            .columns
                            .iter()
                            .zip(&eds)
                            .filter_map(|(column, ed)| {
                                let text = ed.text();
                                let text = text.trim();
                                (!text.is_empty()).then(|| (column.clone(), text.to_owned()))
                            })
                            .collect();
                    }
                    None => {}
                }
                self.back_to_top();
            }
            // The rest edits the line: Backspace or Ctrl+H, Delete, the
            // arrows, Home and End, Ctrl+W, U and K, undo.
            _ => {
                if let (Some(p), Some(ed)) = (press(key), prompt.editor_mut()) {
                    ed.press(p);
                }
            }
        }
        // Everything is the line's while it's open.
        Did::Changed
    }

    /// Text pasted while a line is open goes into it.
    pub(crate) fn paste(&mut self, text: &str) -> bool {
        // One line: a pasted line break would end it.
        let line: String = text
            .chars()
            .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
            .collect();
        if let Some(edit) = &mut self.edit {
            edit.editor.insert(&line);
            return true;
        }
        let Some(prompt) = &mut self.prompt else {
            return false;
        };
        if let Some(ed) = prompt.editor_mut() {
            ed.insert(&line);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use i3tui_kernel::{KeyCode, KeyEvent, Mods};

    use super::{Did, Editing, Facts, Take, View};
    use crate::list::Dir;

    const COLUMNS: [&str; 3] = ["name", "city", "total"];

    fn facts() -> Facts<'static> {
        static OWNED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        let columns = OWNED.get_or_init(|| COLUMNS.iter().map(|c| (*c).to_owned()).collect());
        Facts {
            last: Some(999),
            page: 10,
            columns,
            cell: None,
            row: None,
            editable: false,
            any: true,
        }
    }

    fn press(view: &mut View, keys: &str) {
        let facts = facts();
        for c in keys.chars() {
            let code = match c {
                '\t' => KeyCode::Tab,
                '\n' => KeyCode::Enter,
                '\u{1b}' => KeyCode::Esc,
                '\u{8}' => KeyCode::Backspace,
                c => KeyCode::Char(c),
            };
            let _ = view.key(&KeyEvent::new(code, Mods::NONE), &facts);
        }
    }

    /// What's typed on the open line.
    fn typed(view: &View) -> String {
        view.prompt
            .as_ref()
            .and_then(|p| p.editor().map(super::Editor::text))
            .unwrap_or_default()
    }

    fn chord(view: &mut View, code: KeyCode, mods: Mods) {
        let columns = ["name".to_owned()];
        let facts = Facts {
            last: Some(9),
            page: 5,
            columns: &columns,
            cell: None,
            row: None,
            editable: false,
            any: true,
        };
        let _ = view.key(&KeyEvent::new(code, mods), &facts);
    }

    /// `code` on an editable cell keyed `k7` that reads `was`, in three
    /// columns of ten rows.
    fn on_cell(view: &mut View, code: KeyCode, mods: Mods, was: &str) -> Did {
        let columns = ["name".to_owned(), "city".to_owned(), "total".to_owned()];
        let facts = Facts {
            last: Some(9),
            page: 5,
            columns: &columns,
            cell: Some(("k7".to_owned(), was.to_owned(), Editing::Typed)),
            row: Some("k7".to_owned()),
            editable: true,
            any: true,
        };
        view.key(&KeyEvent::new(code, mods), &facts)
    }

    #[test]
    fn a_cell_edits_and_leaving_it_says_what_to_save() {
        let mut view = View::default();
        let none = Mods::NONE;
        assert_eq!(
            on_cell(&mut view, KeyCode::Enter, none, "Paris"),
            Did::Changed
        );
        assert!(view.edit.is_some());
        on_cell(&mut view, KeyCode::Char('!'), none, "Paris");
        // Tab saves and goes across.
        let did = on_cell(&mut view, KeyCode::Tab, none, "Paris");
        let Did::Save(save) = did else {
            panic!("{did:?}")
        };
        assert_eq!(
            (save.row, save.col, save.key.as_str(), save.text.as_str()),
            (0, 0, "k7", "Paris!")
        );
        assert_eq!((view.row, view.col, view.edit.is_none()), (0, 1, true));
        // Unchanged, leaving saves nothing; Shift+Tab goes back.
        on_cell(&mut view, KeyCode::F(2), none, "Lyon");
        assert_eq!(
            on_cell(&mut view, KeyCode::BackTab, Mods::SHIFT, "Lyon"),
            Did::Changed
        );
        assert_eq!(view.col, 0);
        // Esc leaves it as it was, where it was.
        on_cell(&mut view, KeyCode::Char('i'), none, "Rome");
        on_cell(&mut view, KeyCode::Char('x'), none, "Rome");
        assert_eq!(on_cell(&mut view, KeyCode::Esc, none, "Rome"), Did::Changed);
        assert_eq!((view.row, view.col, view.edit.is_none()), (0, 0, true));
        // Tab at the row's end saves and goes on to the next row's first.
        view.col = 2;
        on_cell(&mut view, KeyCode::Enter, none, "9");
        on_cell(&mut view, KeyCode::Char('1'), none, "9");
        assert!(matches!(
            on_cell(&mut view, KeyCode::Tab, none, "9"),
            Did::Save(_)
        ));
        assert_eq!((view.row, view.col), (1, 0));
        view.row = 0;
        // Down saves and goes down, never past the last row.
        view.row = 9;
        on_cell(&mut view, KeyCode::Enter, none, "Oslo");
        on_cell(&mut view, KeyCode::Char('2'), none, "Oslo");
        assert!(matches!(
            on_cell(&mut view, KeyCode::Down, none, "Oslo"),
            Did::Save(_)
        ));
        assert_eq!(view.row, 9);
    }

    #[test]
    fn o_adds_and_d_asks_before_it_deletes() {
        let mut view = View::default();
        let none = Mods::NONE;
        assert_eq!(on_cell(&mut view, KeyCode::Char('o'), none, "x"), Did::Add);
        // D asks; y deletes the row asked about.
        assert_eq!(
            on_cell(&mut view, KeyCode::Char('D'), Mods::SHIFT, "x"),
            Did::Changed
        );
        assert_eq!(view.deleting.as_deref(), Some("k7"));
        assert_eq!(
            on_cell(&mut view, KeyCode::Char('y'), none, "x"),
            Did::Delete("k7".into())
        );
        // Delete asks too; anything but y keeps it, and moves nothing.
        on_cell(&mut view, KeyCode::Delete, none, "x");
        assert_eq!(
            on_cell(&mut view, KeyCode::Char('j'), none, "x"),
            Did::Changed
        );
        assert_eq!((view.row, view.deleting.is_none()), (0, true));
        assert_eq!(view.note.as_deref(), Some("kept k7"));
    }

    /// The verbs every component shares, over the table's older keys.
    #[test]
    fn the_shared_verbs_copy_delete_add_and_take_back() {
        let none = Mods::NONE;
        let mut view = View::default();
        let mut on = |code, mods| on_cell(&mut view, code, mods, "x");
        // The cell, then with a second y its row; a third starts over.
        assert_eq!(on(KeyCode::Char('y'), none), Did::Copy(Take::Cell));
        assert_eq!(on(KeyCode::Char('y'), none), Did::Copy(Take::Row));
        assert_eq!(on(KeyCode::Char('y'), none), Did::Copy(Take::Cell));
        on(KeyCode::Char('j'), none);
        assert_eq!(on(KeyCode::Char('y'), none), Did::Copy(Take::Cell));
        assert_eq!(on(KeyCode::Char('O'), Mods::SHIFT), Did::Add);
        assert_eq!(on(KeyCode::Char('u'), none), Did::Undo);
        assert_eq!(on(KeyCode::Char('r'), Mods::CTRL), Did::Redo);
        assert_eq!(on(KeyCode::Char('r'), none), Did::Reload);
        assert_eq!(on(KeyCode::Char('*'), none), Did::Like);
        // d d asks, and only y deletes.
        on(KeyCode::Char('d'), none);
        on(KeyCode::Char('d'), none);
        assert_eq!(on(KeyCode::Char('y'), none), Did::Delete("k7".into()));
        // A d then anything else does nothing, not that key either.
        on(KeyCode::Char('d'), none);
        assert_eq!(on(KeyCode::Char('o'), none), Did::Changed);
        assert!(view.deleting.is_none());
        on_cell(&mut view, KeyCode::Char('a'), none, "x");
        assert!(view.edit.is_some());
    }

    /// Read-only, the verbs that change rows are left for what's round it.
    #[test]
    fn a_table_thats_read_only_leaves_the_verbs_that_change_rows() {
        let mut view = View::default();
        let columns = ["name".to_owned()];
        let facts = Facts {
            last: Some(9),
            page: 5,
            columns: &columns,
            cell: None,
            row: Some("k7".into()),
            editable: false,
            any: true,
        };
        for c in ['d', 'u', 'o', 'O', 'a', 'i'] {
            let key = KeyEvent::new(KeyCode::Char(c), Mods::NONE);
            assert_eq!(view.key(&key, &facts), Did::No, "{c}");
        }
        let redo = KeyEvent::new(KeyCode::Char('r'), Mods::CTRL);
        assert_eq!(view.key(&redo, &facts), Did::No);
    }

    #[test]
    fn z_z_z_t_and_z_b_scroll_the_row_and_move_nothing() {
        let mut view = View {
            row: 50,
            ..View::default()
        };
        // Ten rows of a hundred in view.
        let mut top = |keys: &str| {
            press(&mut view, keys);
            (view.row, view.scroll.view(50, 10, 100))
        };
        assert_eq!(top("zt"), (50, 50));
        assert_eq!(top("zz"), (50, 45));
        assert_eq!(top("zb"), (50, 41));
        // Another key after z is dropped.
        assert_eq!(top("zj"), (50, 41));
    }

    #[test]
    fn like_filters_by_the_cell_and_lets_go() {
        let mut view = View::default();
        view.like("name", "Oslo");
        assert_eq!(view.filter("name"), Some("Oslo"));
        view.like("name", "Rome");
        assert_eq!(view.filter("name"), Some("Rome"));
        view.like("name", "Rome");
        assert_eq!(view.filter("name"), None);
    }

    #[test]
    fn rows_and_columns_are_selected_whole_and_held_till_esc() {
        let mut view = View::default();
        let none = Mods::NONE;
        on_cell(&mut view, KeyCode::Char('j'), none, "x");
        on_cell(&mut view, KeyCode::Char('V'), Mods::SHIFT, "x");
        on_cell(&mut view, KeyCode::Char('j'), none, "x");
        // The last of the three columns, rows 1 and 2.
        assert_eq!(view.range(), Some(((1, 0), (2, 2))));
        on_cell(&mut view, KeyCode::Esc, none, "x");
        assert_eq!(view.range(), None);
        on_cell(&mut view, KeyCode::Char(' '), Mods::CTRL, "x");
        on_cell(&mut view, KeyCode::Char('l'), none, "x");
        // Down every row of the ten, columns 0 and 1.
        assert_eq!(view.range(), Some(((0, 0), (9, 1))));
        on_cell(&mut view, KeyCode::Char(' '), Mods::CTRL, "x");
        assert_eq!(view.range(), None);
        on_cell(&mut view, KeyCode::Char('v'), Mods::CTRL, "x");
        on_cell(&mut view, KeyCode::Char('j'), none, "x");
        assert_eq!(view.range(), Some(((2, 1), (3, 1))));
    }

    #[test]
    fn shift_and_the_arrows_select_and_a_move_lets_go() {
        let mut view = View::default();
        let shift = Mods::SHIFT;
        on_cell(&mut view, KeyCode::Down, shift, "x");
        on_cell(&mut view, KeyCode::Down, shift, "x");
        on_cell(&mut view, KeyCode::Right, shift, "x");
        assert_eq!(view.range(), Some(((0, 0), (2, 1))));
        // Back up past where it started: it runs the other way.
        for _ in 0..3 {
            on_cell(&mut view, KeyCode::Up, shift, "x");
        }
        assert_eq!(view.range(), Some(((0, 0), (0, 1))));
        assert_eq!(
            on_cell(&mut view, KeyCode::Char('d'), Mods::CTRL, "x"),
            Did::FillDown
        );
        assert_eq!(
            on_cell(&mut view, KeyCode::Delete, Mods::NONE, "x"),
            Did::Clear
        );
        on_cell(&mut view, KeyCode::Char('j'), Mods::NONE, "x");
        assert_eq!(view.range(), None);
        on_cell(&mut view, KeyCode::Left, shift, "x");
        assert_eq!(
            on_cell(&mut view, KeyCode::Esc, Mods::NONE, "x"),
            Did::Changed
        );
        assert_eq!(view.range(), None);
    }

    #[test]
    fn copy_undo_and_redo_have_their_keys() {
        let mut view = View::default();
        let mut on = |code, mods| on_cell(&mut view, code, mods, "x");
        assert_eq!(on(KeyCode::Char('y'), Mods::NONE), Did::Copy(Take::Cell));
        assert_eq!(on(KeyCode::Char('Y'), Mods::SHIFT), Did::Copy(Take::Row));
        assert_eq!(on(KeyCode::Char('c'), Mods::CTRL), Did::Copy(Take::Cell));
        assert_eq!(on(KeyCode::Char('z'), Mods::CTRL), Did::Undo);
        assert_eq!(on(KeyCode::Char('y'), Mods::CTRL), Did::Redo);
        assert_eq!(on(KeyCode::Char('Z'), Mods::CTRL | Mods::SHIFT), Did::Redo);
    }

    #[test]
    fn a_cell_that_cant_be_edited_leaves_enter_to_pick() {
        let mut view = View::default();
        let columns = ["name".to_owned()];
        let facts = Facts {
            last: Some(9),
            page: 5,
            columns: &columns,
            cell: None,
            row: None,
            editable: false,
            any: true,
        };
        assert_eq!(
            view.key(&KeyEvent::new(KeyCode::Enter, Mods::NONE), &facts),
            Did::Pick
        );
        assert_eq!(
            view.key(&KeyEvent::new(KeyCode::F(2), Mods::NONE), &facts),
            Did::No
        );
    }

    #[test]
    fn the_line_edits_as_an_input_box_does() {
        let mut view = View::default();
        press(&mut view, "/acmx");
        // Ctrl+H is Backspace in many terminals.
        chord(&mut view, KeyCode::Char('h'), Mods::CTRL);
        press(&mut view, "e");
        assert_eq!(typed(&view), "acme");
        // In the middle: two left, then a letter.
        chord(&mut view, KeyCode::Left, Mods::NONE);
        chord(&mut view, KeyCode::Left, Mods::NONE);
        press(&mut view, "X");
        assert_eq!(typed(&view), "acXme");
        chord(&mut view, KeyCode::Delete, Mods::NONE);
        assert_eq!(typed(&view), "acXe");
        chord(&mut view, KeyCode::Home, Mods::NONE);
        press(&mut view, ">");
        assert_eq!(typed(&view), ">acXe");
        chord(&mut view, KeyCode::End, Mods::NONE);
        chord(&mut view, KeyCode::Char('u'), Mods::CTRL);
        assert_eq!(typed(&view), "");
        assert!(view.paste("two\nlines"));
        assert_eq!(typed(&view), "two lines");
        press(&mut view, "\n");
        assert_eq!(view.search, "two lines");
        assert!(
            !view.paste("x"),
            "no line open, the paste isn't the table's"
        );
    }

    #[test]
    fn s_sorts_by_the_cursors_column_up_down_then_off() {
        let mut view = View::default();
        press(&mut view, "jjjls");
        assert_eq!(view.sort, Some(("city".into(), Dir::Asc)));
        assert_eq!(view.row, 0, "a new order starts at the top");
        press(&mut view, "s");
        assert_eq!(view.sort, Some(("city".into(), Dir::Desc)));
        press(&mut view, "s");
        assert_eq!(view.sort, None);
        assert_eq!(view.query().sort, None);
    }

    #[test]
    fn a_search_is_asked_for_on_enter_and_esc_leaves_it() {
        let mut view = View::default();
        press(&mut view, "/acmx\u{8}e");
        assert_eq!(typed(&view), "acme");
        assert_eq!(view.search, "", "not asked for while typed");
        press(&mut view, "\n");
        assert_eq!((view.search.as_str(), view.prompt.clone()), ("acme", None));
        press(&mut view, "/other\u{1b}");
        assert_eq!(view.search, "acme");
        // While typing, j is a letter, not a move.
        press(&mut view, "/j");
        assert_eq!(view.row, 0);
    }

    #[test]
    fn the_filter_row_has_a_box_for_each_column_and_tab_moves_along_it() {
        let mut view = View::default();
        press(&mut view, "f");
        assert!(matches!(&view.prompt, Some(super::Prompt::Filters(0, eds)) if eds.len() == 3));
        press(&mut view, "an\tlis");
        let _ = view.key(&KeyEvent::new(KeyCode::BackTab, Mods::SHIFT), &facts());
        press(&mut view, "n\n");
        assert_eq!(
            view.filters,
            [
                ("name".to_owned(), "ann".to_owned()),
                ("city".to_owned(), "lis".to_owned())
            ]
        );
    }

    #[test]
    fn f_filters_the_cursors_column_and_capital_f_clears() {
        let mut view = View::default();
        press(&mut view, "lflis\n");
        assert_eq!(view.filters, [("city".to_owned(), "lis".to_owned())]);
        // Again on the same column: the text it had, to change.
        press(&mut view, "f");
        assert_eq!(typed(&view), "lis");
        press(&mut view, "\u{8}\u{8}\u{8}\n");
        assert!(view.filters.is_empty(), "an empty filter goes");
        press(&mut view, "fos\nh/x\n");
        assert_eq!(view.query().filters.len(), 1);
        assert_eq!(view.query().search, "x");
        press(&mut view, "F");
        assert_eq!(view.query(), View::default().query());
    }

    #[test]
    fn moves_stay_inside_the_rows_and_columns() {
        let mut view = View::default();
        press(&mut view, "kh");
        assert_eq!((view.row, view.col), (0, 0));
        press(&mut view, "Glll");
        assert_eq!((view.row, view.col), (999, 2));
        assert_eq!(
            view.key(
                &KeyEvent::new(KeyCode::Enter, Mods::NONE),
                &Facts {
                    last: None,
                    page: 1,
                    columns: &[],
                    cell: None,
                    row: None,
                    editable: false,
                    any: true,
                }
            ),
            Did::Pick
        );
    }
}
