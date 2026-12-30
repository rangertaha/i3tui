//! The editor: lines of text, a cursor on a grapheme boundary, what was
//! cut, and undo.

use unicode_segmentation::UnicodeSegmentation;

use crate::bounded::Ring;
use crate::{KeyName, Press};

/// How many steps undo goes back at most.
const HISTORY: usize = 200;

/// The most bytes of text undo keeps, and redo apart. Each step keeps
/// the whole text, so after a huge paste fewer steps are kept.
const HISTORY_BYTES: usize = 32 << 20;

/// A cursor motion, as vim names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// `h`: a grapheme left, in the line.
    Left,
    /// `l`: a grapheme right, in the line.
    Right,
    /// `j`: the line below.
    Down,
    /// `k`: the line above.
    Up,
    /// `w`: the next word's start.
    WordNext,
    /// `b`: the word's start, or the one before's.
    WordBack,
    /// `e`: the word's end, or the next one's.
    WordEnd,
    /// `0`.
    LineStart,
    /// `^`: the first character not a space.
    FirstChar,
    /// `$`.
    LineEnd,
    /// `gg`.
    Top,
    /// `G`.
    Bottom,
}

/// What a grapheme is, for vim's word motions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    Word,
    Mark,
}

fn class(c: char) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if c.is_alphanumeric() || c == '_' {
        Class::Word
    } else {
        Class::Mark
    }
}

/// Whether `c` is part of a word, for readline's word keys.
fn wordy(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The byte each grapheme of `line` starts at. Raw graphemes, control
/// characters included: the cursor has to be able to stand on a `\r`.
fn starts(line: &str) -> impl DoubleEndedIterator<Item = usize> + '_ {
    line.grapheme_indices(true).map(|(at, _)| at)
}

/// The grapheme boundary before `at` (0 at the start).
fn back(line: &str, at: usize) -> usize {
    starts(line).rev().find(|start| *start < at).unwrap_or(0)
}

/// The grapheme boundary after `at` (the end at the end).
fn forth(line: &str, at: usize) -> usize {
    starts(line).find(|start| *start > at).unwrap_or(line.len())
}

/// `at` on a grapheme boundary: itself when it is one, else the next.
fn snap(line: &str, at: usize) -> usize {
    if at >= line.len() {
        return line.len();
    }
    starts(line)
        .find(|start| *start >= at)
        .unwrap_or(line.len())
}

/// The first character of the grapheme at `at`; a line's end is a space.
fn char_at(line: &str, at: usize) -> char {
    line.get(at..)
        .and_then(|rest| rest.chars().next())
        .unwrap_or(' ')
}

/// How many graphemes come before `at`.
fn column(line: &str, at: usize) -> usize {
    starts(line).take_while(|start| *start < at).count()
}

/// The byte the `col`th grapheme starts at, or the end.
fn byte_of_column(line: &str, col: usize) -> usize {
    starts(line).nth(col).unwrap_or(line.len())
}

/// `text` for a one-line editor: each line break a space.
fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' | '\u{0b}' | '\u{0c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Undo or redo steps: the oldest go past [`HISTORY`] steps and
/// [`HISTORY_BYTES`], the newest always kept.
fn steps() -> Ring<Snapshot> {
    Ring::with_bytes(HISTORY, HISTORY_BYTES, |kept: &Snapshot| kept.bytes)
}

/// The lines, and the cursor in them, as kept for undo.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    lines: Vec<String>,
    row: usize,
    at: usize,
    /// About what it holds, its lines' text and their headers.
    bytes: usize,
}

/// Which undo step the next change joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Step {
    /// None: the next change is a step of its own.
    #[default]
    Closed,
    /// A run of typing: more typing joins it.
    Typing,
    /// Opened by [`Editor::begin`] (vim's INSERT): everything joins it
    /// until [`Editor::commit`].
    Open,
}

/// Text being edited: its lines, the cursor, what was cut, and undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    /// Never empty; one line in a one-line editor, none holding `\n`.
    lines: Vec<String>,
    row: usize,
    /// A byte offset into `lines[row]`, on a grapheme boundary.
    at: usize,
    single: bool,
    /// Whether the cursor may stand after the last grapheme (vim's
    /// NORMAL keeps it on one).
    past_end: bool,
    undo: Ring<Snapshot>,
    redo: Ring<Snapshot>,
    step: Step,
    killed: String,
    /// Whether it keeps no copies of its text (a passphrase): no undo
    /// and nothing cut kept.
    secret: bool,
}

impl std::fmt::Display for Editor {
    /// Its text, lines joined by `\n`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::line("")
    }
}

impl Editor {
    /// One line holding `text` (each line break in it a space), the
    /// cursor at its end.
    #[must_use]
    pub fn line(text: &str) -> Self {
        let line = one_line(text);
        let at = line.len();
        Self {
            lines: vec![line],
            row: 0,
            at,
            single: true,
            past_end: true,
            undo: steps(),
            redo: steps(),
            step: Step::Closed,
            killed: String::new(),
            secret: false,
        }
    }

    /// Keeping no copies of its text, as a passphrase's: no undo, and
    /// nothing cut kept to put back.
    #[must_use]
    pub fn secret(mut self) -> Self {
        self.secret = true;
        self
    }

    /// Lines holding `text`, split at `\n`, the cursor at its start.
    #[must_use]
    pub fn lines(text: &str) -> Self {
        Self {
            lines: text.split('\n').map(str::to_owned).collect(),
            at: 0,
            single: false,
            ..Self::line("")
        }
    }

    /// Its text, lines joined by `\n`.
    #[must_use]
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// Its lines.
    #[must_use]
    pub fn rows(&self) -> &[String] {
        &self.lines
    }

    /// Line `row`'s text (empty past the last).
    #[must_use]
    pub fn row(&self, row: usize) -> &str {
        self.lines.get(row).map_or("", String::as_str)
    }

    /// How many lines it has: one at least.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Whether it holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.len() == 1 && self.lines[0].is_empty()
    }

    /// Whether it is one line.
    #[must_use]
    pub const fn single_line(&self) -> bool {
        self.single
    }

    /// The cursor: its line, and its byte in the line.
    #[must_use]
    pub const fn cursor(&self) -> (usize, usize) {
        (self.row, self.at)
    }

    /// The cursor's line before the cursor, and from it on.
    #[must_use]
    pub fn split(&self) -> (&str, &str) {
        self.lines[self.row].split_at(self.at)
    }

    /// What was last cut (Ctrl+w, Ctrl+u, Ctrl+k, Alt+d …).
    #[must_use]
    pub fn killed(&self) -> &str {
        &self.killed
    }

    /// Whether the cursor may stand after a line's last grapheme (it
    /// may, unless vim's NORMAL says not).
    pub fn set_past_end(&mut self, past_end: bool) {
        self.past_end = past_end;
        self.fix();
    }

    /// The cursor put at `row` and byte `at`, moved onto the line and a
    /// grapheme boundary.
    pub fn place(&mut self, row: usize, at: usize) {
        self.row = row;
        self.at = at;
        self.moved();
    }

    // Changes.

    /// The text made `text`, the cursor at its end: one step to undo.
    pub fn set_text(&mut self, text: &str) {
        let single = self.single;
        self.change(false, |ed| {
            if single {
                ed.lines = vec![one_line(text)];
            } else {
                ed.lines = text.split('\n').map(str::to_owned).collect();
            }
            ed.row = ed.lines.len() - 1;
            ed.at = ed.lines[ed.row].len();
        });
    }

    /// Empties it: one step to undo.
    pub fn clear(&mut self) {
        self.set_text("");
    }

    /// `text` put in at the cursor (a paste: one step to undo), the
    /// cursor after it. A one-line editor takes each line break as a
    /// space.
    pub fn insert(&mut self, text: &str) {
        self.change(false, |ed| ed.put_in(text));
    }

    /// `c` typed at the cursor: a run of typing is one step to undo. A
    /// new line at `\n` (a space in a one-line editor).
    pub fn type_char(&mut self, c: char) {
        self.change(true, |ed| ed.put_in(c.encode_utf8(&mut [0; 4])));
    }

    /// Each of `text`'s characters typed.
    pub fn type_str(&mut self, text: &str) {
        text.chars().for_each(|c| self.type_char(c));
    }

    /// Backspace: the grapheme before the cursor, or at a line's start the
    /// line joined to the one above.
    pub fn backspace(&mut self) {
        self.change(false, |ed| {
            if ed.at > 0 {
                let from = back(&ed.lines[ed.row], ed.at);
                ed.lines[ed.row].replace_range(from..ed.at, "");
                ed.at = from;
            } else if ed.row > 0 {
                let line = ed.lines.remove(ed.row);
                ed.row -= 1;
                ed.at = ed.lines[ed.row].len();
                ed.lines[ed.row].push_str(&line);
            }
        });
    }

    /// Delete: the grapheme after the cursor, or at a line's end the next
    /// line joined to it.
    pub fn delete(&mut self) {
        self.change(false, |ed| {
            let line = &ed.lines[ed.row];
            if ed.at < line.len() {
                let to = forth(line, ed.at);
                ed.lines[ed.row].replace_range(ed.at..to, "");
            } else if ed.row + 1 < ed.lines.len() {
                let next = ed.lines.remove(ed.row + 1);
                ed.lines[ed.row].push_str(&next);
            }
        });
    }

    /// Cuts the cursor's line from byte `from` to `to` (either order),
    /// kept to put back.
    fn kill(&mut self, from: usize, to: usize) {
        let (from, to) = (from.min(to), from.max(to));
        if from == to {
            return;
        }
        self.change(false, |ed| {
            if !ed.secret {
                ed.killed = ed.lines[ed.row][from..to].to_owned();
            }
            ed.lines[ed.row].replace_range(from..to, "");
            ed.at = from;
        });
    }

    /// Ctrl+w: back to the space before the word before.
    pub fn kill_blank_back(&mut self) {
        let line = &self.lines[self.row];
        let mut from = self.at;
        while from > 0 && char_at(line, back(line, from)).is_whitespace() {
            from = back(line, from);
        }
        while from > 0 && !char_at(line, back(line, from)).is_whitespace() {
            from = back(line, from);
        }
        self.kill(from, self.at);
    }

    /// Alt+Backspace: the word before.
    pub fn kill_word_back(&mut self) {
        self.kill(self.word_back_at(), self.at);
    }

    /// Alt+d: the word after.
    pub fn kill_word_forth(&mut self) {
        self.kill(self.at, self.word_forth_at());
    }

    /// Ctrl+u: back to the line's start.
    pub fn kill_to_start(&mut self) {
        self.kill(0, self.at);
    }

    /// Ctrl+k: on to the line's end.
    pub fn kill_to_end(&mut self) {
        self.kill(self.at, self.lines[self.row].len());
    }

    /// Ctrl+y: what was last cut put back at the cursor.
    pub fn yank(&mut self) {
        let killed = self.killed.clone();
        self.insert(&killed);
    }

    /// Undo opened: every change joins one step until [`Self::commit`]
    /// (vim's INSERT, undone as one).
    pub fn begin(&mut self) {
        self.commit();
        let snapshot = self.snapshot();
        self.keep(snapshot);
        self.step = Step::Open;
    }

    /// The step opened by [`Self::begin`] closed; dropped when nothing
    /// changed in it, so undo never takes back nothing.
    pub fn commit(&mut self) {
        if self.step == Step::Open
            && self
                .undo
                .back()
                .is_some_and(|kept| kept.lines == self.lines)
        {
            self.undo.pop_back();
        }
        self.step = Step::Closed;
    }

    /// The last step undone: whether there was one.
    pub fn undo(&mut self) -> bool {
        self.commit();
        let Some(kept) = self.undo.pop_back() else {
            return false;
        };
        let now = self.restore(kept);
        self.redo.push(now);
        true
    }

    /// The last step undone done again: whether there was one.
    pub fn redo(&mut self) -> bool {
        self.commit();
        let Some(kept) = self.redo.pop_back() else {
            return false;
        };
        let now = self.restore(kept);
        self.undo.push(now);
        true
    }

    // Motions.

    /// The cursor moved by `motion`.
    pub fn motion(&mut self, motion: Motion) {
        let line = &self.lines[self.row];
        match motion {
            Motion::Left => self.at = back(line, self.at),
            Motion::Right => self.at = self.right_of(self.at),
            Motion::Down => self.onto_row((self.row + 1).min(self.lines.len() - 1)),
            Motion::Up => self.onto_row(self.row.saturating_sub(1)),
            Motion::LineStart => self.at = 0,
            Motion::FirstChar => {
                self.at = line
                    .grapheme_indices(true)
                    .find(|(_, g)| !g.starts_with(char::is_whitespace))
                    .map_or(0, |(at, _)| at);
            }
            Motion::LineEnd => self.at = line.len(),
            Motion::Top => self.onto_row(0),
            Motion::Bottom => self.onto_row(self.lines.len() - 1),
            Motion::WordNext => self.word_next(),
            Motion::WordBack => self.vim_word_back(),
            Motion::WordEnd => self.word_end(),
        }
        self.moved();
    }

    /// The cursor `motion`, `times` times (once at least). It stops where
    /// the motion goes no further, so any count is done at once.
    pub fn motions(&mut self, motion: Motion, times: usize) {
        for _ in 0..times.max(1) {
            let was = self.cursor();
            self.motion(motion);
            if self.cursor() == was {
                break;
            }
        }
    }

    /// A grapheme right of `at`, no further than the cursor may stand.
    fn right_of(&self, at: usize) -> usize {
        let line = &self.lines[self.row];
        let next = forth(line, at);
        if !self.past_end && next >= line.len() {
            at
        } else {
            next
        }
    }

    /// The cursor to `row`, on the same grapheme column where it can be.
    fn onto_row(&mut self, row: usize) {
        let col = column(&self.lines[self.row], self.at);
        self.row = row;
        self.at = byte_of_column(&self.lines[row], col);
    }

    /// Where readline's word before the cursor starts: back over what is
    /// not a word, then over the word.
    fn word_back_at(&self) -> usize {
        let line = &self.lines[self.row];
        let mut at = self.at;
        while at > 0 && !wordy(char_at(line, back(line, at))) {
            at = back(line, at);
        }
        while at > 0 && wordy(char_at(line, back(line, at))) {
            at = back(line, at);
        }
        at
    }

    /// Where readline's word after the cursor ends.
    fn word_forth_at(&self) -> usize {
        let line = &self.lines[self.row];
        let mut at = self.at;
        while at < line.len() && !wordy(char_at(line, at)) {
            at = forth(line, at);
        }
        while at < line.len() && wordy(char_at(line, at)) {
            at = forth(line, at);
        }
        at
    }

    /// The place after (`row`, `at`), across lines; none at the end.
    fn after(&self, row: usize, at: usize) -> Option<(usize, usize)> {
        let line = &self.lines[row];
        let next = forth(line, at);
        if next < line.len() {
            Some((row, next))
        } else if row + 1 < self.lines.len() {
            Some((row + 1, 0))
        } else {
            None
        }
    }

    /// The place before (`row`, `at`), across lines; none at the start.
    fn before(&self, row: usize, at: usize) -> Option<(usize, usize)> {
        if at > 0 {
            Some((row, back(&self.lines[row], at)))
        } else if row > 0 {
            let line = &self.lines[row - 1];
            Some((row - 1, back(line, line.len())))
        } else {
            None
        }
    }

    fn class_at(&self, row: usize, at: usize) -> Class {
        class(char_at(&self.lines[row], at))
    }

    fn word_next(&mut self) {
        let (mut row, mut at) = (self.row, self.at);
        let start = self.class_at(row, at);
        // Past this word and the spaces after it (a line's end is one):
        // the next grapheme that is no space, and of another class or
        // after a space.
        let mut spaced = false;
        while let Some(next) = self.after(row, at) {
            spaced |= next.0 != row;
            (row, at) = next;
            if spaced && self.lines[row].is_empty() {
                break;
            }
            let now = self.class_at(row, at);
            if now == Class::Space {
                spaced = true;
            } else if spaced || now != start {
                break;
            }
        }
        (self.row, self.at) = (row, at);
    }

    fn vim_word_back(&mut self) {
        let (mut row, mut at) = (self.row, self.at);
        // Back over spaces, then to the start of the word before. An
        // empty line is a word of its own, as `w` stops on it.
        while let Some(before) = self.before(row, at) {
            let crossed = before.0 != row;
            (row, at) = before;
            if crossed && self.lines[row].is_empty() {
                break;
            }
            if self.class_at(row, at) != Class::Space {
                break;
            }
        }
        let word = self.class_at(row, at);
        let line = &self.lines[row];
        while at > 0 && class(char_at(line, back(line, at))) == word {
            at = back(line, at);
        }
        (self.row, self.at) = (row, at);
    }

    fn word_end(&mut self) {
        let (mut row, mut at) = (self.row, self.at);
        if let Some(next) = self.after(row, at) {
            (row, at) = next;
        }
        while self.class_at(row, at) == Class::Space {
            let Some(next) = self.after(row, at) else {
                break;
            };
            (row, at) = next;
        }
        let word = self.class_at(row, at);
        let line = &self.lines[row];
        loop {
            let next = forth(line, at);
            if next < line.len() && class(char_at(line, next)) == word {
                at = next;
            } else {
                break;
            }
        }
        (self.row, self.at) = (row, at);
    }

    // Keys.

    /// Takes a key that edits the text or moves in it, readline's. True
    /// when the text changed or the cursor moved: a move with nowhere to
    /// go (Left at the start, Up on the first line) is not taken, and is
    /// left to whatever else the key does there (a form's next field).
    /// Enter is never taken: a line's caller decides what it does.
    pub fn press(&mut self, press: Press) -> bool {
        let before = (self.row, self.at, self.undo.len(), self.redo.len());
        let text = self.lines.iter().map(String::len).sum::<usize>();
        let length = self.lines.len();
        self.apply(press);
        let text_after = self.lines.iter().map(String::len).sum::<usize>();
        before != (self.row, self.at, self.undo.len(), self.redo.len())
            || (text, length) != (text_after, self.lines.len())
    }

    fn apply(&mut self, press: Press) {
        if let Some(c) = press.typed() {
            self.type_char(c);
            return;
        }
        if press.erases() {
            self.backspace();
            return;
        }
        let line = &self.lines[self.row];
        match (press.key, press.ctrl, press.alt) {
            (KeyName::Delete, false, false) => self.delete(),
            (KeyName::Left, false, false) => {
                if self.at > 0 {
                    self.place(self.row, back(line, self.at));
                } else if self.row > 0 {
                    self.place(self.row - 1, usize::MAX);
                }
            }
            (KeyName::Right, false, false) => {
                if self.at < line.len() {
                    self.place(self.row, forth(line, self.at));
                } else if self.row + 1 < self.lines.len() {
                    self.place(self.row + 1, 0);
                }
            }
            (KeyName::Up, false, false) if self.row > 0 => self.motion(Motion::Up),
            (KeyName::Down, false, false) if self.row + 1 < self.lines.len() => {
                self.motion(Motion::Down);
            }
            (KeyName::Left, true, _)
            | (KeyName::Left, _, true)
            | (KeyName::Char('b'), false, true) => {
                self.place(self.row, self.word_back_at());
            }
            (KeyName::Right, true, _)
            | (KeyName::Right, _, true)
            | (KeyName::Char('f'), false, true) => {
                self.place(self.row, self.word_forth_at());
            }
            (KeyName::Home, ..) | (KeyName::Char('a'), true, false) => self.place(self.row, 0),
            (KeyName::End, ..) | (KeyName::Char('e'), true, false) => {
                self.place(self.row, usize::MAX);
            }
            (KeyName::Char('w'), true, false) => self.kill_blank_back(),
            (KeyName::Backspace, false, true) => self.kill_word_back(),
            (KeyName::Char('d'), false, true) => self.kill_word_forth(),
            (KeyName::Char('u'), true, false) => self.kill_to_start(),
            (KeyName::Char('k'), true, false) => self.kill_to_end(),
            (KeyName::Char('y'), true, false) => self.yank(),
            (KeyName::Char('z' | '_'), true, false) => {
                self.undo();
            }
            (KeyName::Char('z'), false, true) => {
                self.redo();
            }
            _ => {}
        }
    }

    // The one way the text changes.

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            lines: self.lines.clone(),
            row: self.row,
            at: self.at,
            bytes: self
                .lines
                .iter()
                .map(|line| line.len() + std::mem::size_of::<String>())
                .sum(),
        }
    }

    /// `kept` pushed for undo, the oldest dropped past [`HISTORY`] and
    /// [`HISTORY_BYTES`].
    fn keep(&mut self, kept: Snapshot) {
        if self.secret {
            return;
        }
        self.undo.push(kept);
    }

    /// The text and cursor made `kept`'s: what they were, given back.
    fn restore(&mut self, kept: Snapshot) -> Snapshot {
        let now = self.snapshot();
        self.lines = kept.lines;
        self.row = kept.row;
        self.at = kept.at;
        self.fix();
        now
    }

    /// Every change goes through here: `edit` applied, the lines and the
    /// cursor put right after it, and the step kept for undo when the
    /// text changed. `typing` joins a run of typing into one step.
    fn change(&mut self, typing: bool, edit: impl FnOnce(&mut Self)) {
        let before = self.snapshot();
        edit(self);
        self.fix();
        if self.lines == before.lines {
            return;
        }
        self.redo.clear();
        match self.step {
            Step::Open => {}
            Step::Typing if typing => {}
            _ => {
                self.keep(before);
                self.step = if typing { Step::Typing } else { Step::Closed };
            }
        }
    }

    /// `text` put in at the cursor, raw: a one-line editor's line breaks
    /// made spaces, a multi-line editor's split into lines.
    fn put_in(&mut self, text: &str) {
        if self.single {
            let text = one_line(text);
            self.lines[self.row].insert_str(self.at, &text);
            self.at += text.len();
            return;
        }
        // A terminal's paste has `\r` at its line breaks.
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut parts = text.split('\n');
        let first = parts.next().unwrap_or("");
        let rest: Vec<&str> = parts.collect();
        let tail = self.lines[self.row].split_off(self.at);
        self.lines[self.row].push_str(first);
        self.at = self.lines[self.row].len();
        for part in rest {
            self.row += 1;
            self.lines.insert(self.row, part.to_owned());
            self.at = part.len();
        }
        self.lines[self.row].push_str(&tail);
    }

    /// After a motion: on a boundary, and a run of typing ended.
    fn moved(&mut self) {
        if self.step == Step::Typing {
            self.step = Step::Closed;
        }
        self.fix();
    }

    /// The invariants put back: a line at least, one with no line break
    /// in a one-line editor, the cursor on a line and on a grapheme
    /// boundary in it (before the last grapheme when it may not stand
    /// past the end).
    fn fix(&mut self) {
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        if self.single && (self.lines.len() > 1 || self.lines[0].contains('\n')) {
            let joined = one_line(&self.lines.join("\n"));
            self.lines = vec![joined];
        }
        self.row = self.row.min(self.lines.len() - 1);
        let line = &self.lines[self.row];
        let mut at = snap(line, self.at);
        if !self.past_end && at >= line.len() {
            at = back(line, line.len());
        }
        self.at = at;
    }
}

#[cfg(test)]
mod tests {
    /// A terminal's paste breaks its lines with `\r`.
    #[test]
    fn a_paste_is_split_at_every_kind_of_line_break() {
        let mut ed = super::Editor::lines("");
        ed.insert("a\rb\r\nc\nd");
        assert_eq!(ed.text(), "a\nb\nc\nd");
    }

    use super::*;

    #[test]
    fn a_letter_typed_before_a_mark_joins_it_and_the_cursor_follows() {
        let mut ed = Editor::line("\u{301}x");
        ed.place(0, 0);
        ed.type_char('e');
        assert_eq!(ed.text(), "e\u{301}x");
        assert_eq!(ed.cursor(), (0, 3), "after the é, not inside it");
    }

    #[test]
    fn backspace_takes_a_whole_emoji() {
        let mut ed = Editor::line("a👍🏽");
        ed.backspace();
        assert_eq!(ed.text(), "a");
    }

    #[test]
    fn nothing_changed_is_no_step() {
        let mut ed = Editor::line("");
        ed.backspace();
        ed.delete();
        assert!(!ed.undo());
    }

    /// Bytes the undo and redo steps hold.
    fn held(ed: &Editor) -> usize {
        ed.undo.iter().chain(&ed.redo).map(|kept| kept.bytes).sum()
    }

    #[test]
    fn undo_after_a_huge_paste_holds_a_bounded_number_of_copies() {
        let mut ed = Editor::lines("");
        ed.insert(&"x".repeat(4 << 20));
        // Each backspace is a step of its own, and each kept a copy.
        for _ in 0..HISTORY {
            ed.backspace();
        }
        assert!(held(&ed) <= 40 << 20, "{} bytes", held(&ed));
        // What's kept still undoes, newest first.
        assert!(ed.undo());
        assert_eq!(ed.text().len(), (4 << 20) - HISTORY + 1);
        while ed.undo() {}
        assert!(held(&ed) <= 40 << 20, "{} bytes", held(&ed));
    }
}
