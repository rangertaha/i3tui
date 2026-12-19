//! A text area's model: lines edited with vim's keys, a register of
//! what was yanked or deleted, and a search. Its edits are calls, as vim
//! names them, so whatever reads the keys decides which key does what.

use unicode_segmentation::UnicodeSegmentation;

use crate::editor::{Editor, Motion};

/// The most bytes one `p` puts, however big its count.
const MOST_PUT: usize = 1 << 20;

/// The byte `col` characters into `line`, or its end.
fn byte_of_char(line: &str, col: usize) -> usize {
    line.char_indices()
        .nth(col)
        .map_or(line.len(), |(at, _)| at) // not drawn: a column to a byte
}

/// Lines of text, a cursor, a register, undo and a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextArea {
    ed: Editor,
    /// Whether typing (INSERT): the cursor may sit past the last
    /// grapheme.
    inserting: bool,
    register: Vec<String>,
    /// Whether the register holds whole lines (`dd`, `yy`), else text
    /// from inside one (`x`, `D`).
    linewise: bool,
    search: Option<String>,
}

impl TextArea {
    /// `text`, its lines split at `\n`, the cursor at its start.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let mut ed = Editor::lines(text);
        ed.set_past_end(false);
        Self {
            ed,
            inserting: false,
            register: Vec::new(),
            linewise: false,
            search: None,
        }
    }

    /// `text` always typing, the cursor at its end, no undo step open:
    /// each edit is a step of its own (a form's lines field).
    #[must_use]
    pub fn typing(text: &str) -> Self {
        let mut area = Self::new(text);
        area.inserting = true;
        area.ed.set_past_end(true);
        area.ed.motion(Motion::Bottom);
        area.ed.motion(Motion::LineEnd);
        area
    }

    /// Its editor: the text, the cursor and undo.
    #[must_use]
    pub const fn editor(&self) -> &Editor {
        &self.ed
    }

    /// Its editor, to edit as a caller likes.
    pub const fn editor_mut(&mut self) -> &mut Editor {
        &mut self.ed
    }

    /// Its text, lines joined by `\n`.
    #[must_use]
    pub fn text(&self) -> String {
        self.ed.text()
    }

    /// Its lines.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.ed.line_count()
    }

    /// The cursor: its line and its character in it.
    #[must_use]
    pub fn cursor(&self) -> (usize, usize) {
        let (row, at) = self.ed.cursor();
        (row, self.ed.row(row)[..at].chars().count()) // not drawn: a column in characters
    }

    /// The cursor put on line `row`, `col` characters in (moved onto a
    /// grapheme's start).
    fn place(&mut self, row: usize, col: usize) {
        let row = row.min(self.ed.line_count() - 1);
        let at = byte_of_char(self.ed.row(row), col);
        self.ed.place(row, at);
    }

    /// Whether it is typing (INSERT).
    #[must_use]
    pub const fn inserting(&self) -> bool {
        self.inserting
    }

    /// The search, if one is set.
    #[must_use]
    pub fn search(&self) -> Option<&str> {
        self.search.as_deref()
    }

    /// Its text replaced by `text`, the cursor kept where it can be, and
    /// typing and the search kept as they were.
    pub fn replace_text(&mut self, text: &str) {
        let (row, col) = self.cursor();
        let search = self.search.take();
        let inserting = self.inserting;
        *self = Self::new(text);
        if inserting {
            self.inserting = true;
            self.ed.set_past_end(true);
        }
        self.place(row, col);
        self.search = search;
    }

    /// `u`: the last edit undone; whether there was one.
    pub fn undo(&mut self) -> bool {
        self.ed.undo()
    }

    /// Ctrl+r: the last edit undone done again; whether there was one.
    pub fn redo(&mut self) -> bool {
        self.ed.redo()
    }

    /// Moves the cursor by `motion`, `times` times.
    pub fn motion(&mut self, motion: Motion, times: usize) {
        self.ed.motions(motion, times);
    }

    /// `i`: typing before the cursor.
    pub fn insert(&mut self) {
        self.ed.begin();
        self.inserting = true;
        self.ed.set_past_end(true);
    }

    /// `a`: typing after the cursor.
    pub fn insert_after(&mut self) {
        self.insert();
        self.ed.motion(Motion::Right);
    }

    /// `I` / `A`: typing at the line's first character or its end.
    pub fn insert_at(&mut self, end: bool) {
        self.insert();
        self.ed.motion(if end {
            Motion::LineEnd
        } else {
            Motion::FirstChar
        });
    }

    /// `o` / `O`: a new line below (or above), typing in it.
    pub fn open_line(&mut self, below: bool) {
        self.insert();
        if below {
            self.ed.motion(Motion::LineEnd);
            self.ed.type_char('\n');
        } else {
            self.ed.motion(Motion::LineStart);
            self.ed.type_char('\n');
            self.ed.motion(Motion::Up);
        }
    }

    /// Esc: typing ends, the cursor a grapheme back, as vim's.
    pub fn normal(&mut self) {
        if self.inserting {
            self.inserting = false;
            // Nothing typed is no edit: `u` undoes the one before, as vim's.
            self.ed.commit();
            self.ed.motion(Motion::Left);
            self.ed.set_past_end(false);
        }
    }

    /// Types `c` at the cursor (a new line at `\n`).
    pub fn type_char(&mut self, c: char) {
        self.ed.type_char(c);
    }

    /// Types `text` at the cursor.
    pub fn type_str(&mut self, text: &str) {
        self.ed.type_str(text);
    }

    /// Backspace in INSERT: the grapheme before, or the line joined to
    /// the one above.
    pub fn backspace(&mut self) {
        self.ed.backspace();
    }

    /// Delete in INSERT: the grapheme after, or the next line joined.
    pub fn delete(&mut self) {
        self.ed.delete();
    }

    /// The byte `times` graphemes on from the cursor in its line.
    fn graphemes_on(&self, times: usize) -> usize {
        let (row, at) = self.ed.cursor();
        let line = self.ed.row(row);
        line[at..]
            .grapheme_indices(true)
            .nth(times.max(1))
            .map_or(line.len(), |(n, _)| at + n)
    }

    /// The cursor's line from `from` to `to` deleted into the register.
    fn cut(&mut self, from: usize, to: usize) {
        let (row, _) = self.ed.cursor();
        let line = self.ed.row(row).to_owned();
        if from >= to {
            return;
        }
        let mut lines: Vec<String> = self.ed.rows().to_vec();
        self.register = vec![line[from..to].to_owned()];
        self.linewise = false;
        lines[row].replace_range(from..to, "");
        self.replace(&lines, row, from);
    }

    /// The lines made `lines`, the cursor at `row` and byte `at`: one
    /// step to undo.
    fn replace(&mut self, lines: &[String], row: usize, at: usize) {
        let past_end = self.inserting;
        self.ed.set_past_end(true);
        self.ed.set_text(&lines.join("\n"));
        self.ed.place(row, at);
        self.ed.set_past_end(past_end);
    }

    /// `x`: the cursor's grapheme deleted, `times` of them.
    pub fn delete_char(&mut self, times: usize) {
        let at = self.ed.cursor().1;
        let to = self.graphemes_on(times);
        self.cut(at, to);
    }

    /// `D`: from the cursor to the line's end deleted.
    pub fn delete_to_end(&mut self) {
        let (row, at) = self.ed.cursor();
        let end = self.ed.row(row).len();
        self.cut(at, end);
    }

    /// `dd`: `times` lines deleted into the register.
    pub fn delete_line(&mut self, times: usize) {
        let row = self.ed.cursor().0;
        let mut lines: Vec<String> = self.ed.rows().to_vec();
        let end = row.saturating_add(times.max(1)).min(lines.len());
        self.register = lines.drain(row..end).collect();
        self.linewise = true;
        if lines.is_empty() {
            lines.push(String::new());
        }
        let row = row.min(lines.len() - 1);
        self.replace(&lines, row, 0);
    }

    /// `yy`: `times` lines yanked into the register.
    pub fn yank_line(&mut self, times: usize) {
        let row = self.ed.cursor().0;
        let lines = self.ed.rows();
        let end = row.saturating_add(times.max(1)).min(lines.len());
        self.register = lines[row..end].to_vec();
        self.linewise = true;
    }

    /// `p` / `P`: the register's lines put below (or above) the cursor's;
    /// text from inside a line put after (or before) the cursor. `times`
    /// of it.
    pub fn put(&mut self, below: bool, times: usize) {
        if self.register.is_empty() {
            return;
        }
        // A count typed by hand can be any size: what it puts is held
        // to MOST_PUT bytes, and once at least.
        let size = self
            .register
            .iter()
            .map(|line| line.len() + 1)
            .sum::<usize>();
        let times = times.clamp(1, (MOST_PUT / size.max(1)).max(1));
        let (row, at) = self.ed.cursor();
        let mut lines: Vec<String> = self.ed.rows().to_vec();
        if !self.linewise {
            let text = self.register.concat().repeat(times);
            if text.is_empty() {
                return;
            }
            let at = if below && !lines[row].is_empty() {
                self.graphemes_on(1)
            } else {
                at
            };
            lines[row].insert_str(at, &text);
            // On the last grapheme put, as vim leaves it.
            let last = text
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(n, _)| n);
            self.replace(&lines, row, at + last);
            return;
        }
        let at_row = if below { row + 1 } else { row };
        let put: Vec<String> = self
            .register
            .iter()
            .cycle()
            .take(self.register.len() * times)
            .cloned()
            .collect();
        lines.splice(at_row..at_row, put);
        self.replace(&lines, at_row, 0);
    }

    /// `/`: the search set (empty: none); the cursor to its next match.
    /// Whether it matched.
    pub fn set_search(&mut self, pattern: &str) -> bool {
        self.search = (!pattern.is_empty()).then(|| pattern.to_owned());
        self.search.is_some() && self.next_match(true)
    }

    /// `n` / `N`: the cursor to the search's next (or last) match, round
    /// the end. Whether there is one.
    pub fn next_match(&mut self, forward: bool) -> bool {
        let Some(pattern) = self.search.clone() else {
            return false;
        };
        let matches = self.matches(&pattern);
        let here = self.cursor();
        let found = if forward {
            matches
                .iter()
                .find(|at| **at > here)
                .or_else(|| matches.first())
        } else {
            matches
                .iter()
                .rev()
                .find(|at| **at < here)
                .or_else(|| matches.last())
        };
        found.is_some_and(|&(row, col)| {
            self.place(row, col);
            true
        })
    }

    /// Where `pattern` is found, as (line, character), in order; case
    /// ignored when it is all lower case (vim's smartcase).
    #[must_use]
    pub fn matches(&self, pattern: &str) -> Vec<(usize, usize)> {
        let fold = pattern.chars().all(|c| !c.is_uppercase());
        let wanted: Vec<char> = pattern.chars().collect();
        let same = |a: char, b: char| {
            if fold {
                a.to_lowercase().eq(b.to_lowercase())
            } else {
                a == b
            }
        };
        let mut found = Vec::new();
        for (row, line) in self.ed.rows().iter().enumerate() {
            let line: Vec<char> = line.chars().collect();
            if wanted.is_empty() || line.len() < wanted.len() {
                continue;
            }
            for col in 0..=line.len() - wanted.len() {
                if line[col..col + wanted.len()]
                    .iter()
                    .zip(&wanted)
                    .all(|(a, b)| same(*a, *b))
                {
                    found.push((row, col));
                }
            }
        }
        found
    }
}
