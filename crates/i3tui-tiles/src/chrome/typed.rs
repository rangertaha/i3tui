//! A typed line with its history and its completions: the one model
//! every line that has either uses (the `:` line, a pane's box, a
//! finder's query).
//!
//! The history is a list of lines, the oldest first, each kept once and
//! at most [`CAP`] of them ([`record`]). Stepping through it keeps the
//! draft (the line as it was before the first step) and how far back
//! the line is; stepping forth past the newest gives the draft back.
//! Completing keeps the text it completes and which completion is in the
//! line; the completions themselves are worked out again from that text
//! each time they are asked for, never kept.
//!
//! Both states hold the line they put in. When the line is anything else
//! (a key edited it, a paste, Ctrl+r) they no longer apply and are read
//! as gone: a stale step or completion can't be acted on, whichever path
//! changed the line.

use i3tui_text::bounded::Ring;

use super::Input;
use crate::keys::Chord;

/// How many lines a history keeps.
pub(crate) const CAP: usize = 50;

/// The most bytes of lines a history keeps. Past it the oldest go.
pub(crate) const HISTORY_BYTES: usize = 64 << 10;

/// The longest line a history keeps. A longer one, a paste say, isn't
/// kept.
pub(crate) const LONGEST: usize = 4096;

/// An empty history: at most [`CAP`] lines and [`HISTORY_BYTES`].
// Bytes: a budget of memory.
#[allow(clippy::disallowed_methods)]
pub(crate) fn history() -> Ring<String> {
    Ring::with_bytes(CAP, HISTORY_BYTES, String::len)
}

/// `line` kept last in `past`, trimmed: once (an older copy goes), a
/// blank line or one past [`LONGEST`] never, the oldest let go past the
/// history's caps.
pub(crate) fn record(past: &mut Ring<String>, line: &str) {
    let line = line.trim();
    // Bytes: a cap on what's kept, not on what's shown.
    #[allow(clippy::disallowed_methods)]
    let long = line.len() > LONGEST;
    if line.is_empty() || long {
        return;
    }
    past.retain(|old| old != line);
    past.push(line.to_owned());
}

/// `past` as [`record`] would have kept it: a history read back from a
/// session file is held to the same rules.
pub(crate) fn tidy(past: &[String]) -> Ring<String> {
    let mut kept = history();
    for line in past {
        record(&mut kept, line);
    }
    kept
}

/// The lines of `history` a step from `draft` goes through, the newest
/// first: those beginning with it as typed (a trailing space too, so
/// `git ` never recalls `gitk`), or all of them for a draft of spaces.
pub(crate) fn matching<'a>(draft: &str, history: &'a [String]) -> Vec<&'a String> {
    history
        .iter()
        .rev()
        .filter(|old| draft.trim().is_empty() || old.starts_with(draft) || *old == draft.trim_end())
        .collect()
}

/// A typed line as a test reads it ([`crate::Manager::line_state`]).
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineState {
    /// The history it steps through: `:`, a pane kind, `find:help`.
    pub what: String,
    /// The line shown.
    pub text: String,
    /// The cursor, a byte offset into it.
    pub cursor: usize,
    /// How far back in the history it is: 0 at the draft.
    pub depth: usize,
    /// How many lines of the history a step from the draft goes through.
    pub matching: usize,
    /// The line before the first step back.
    pub draft: String,
    /// The draft's cursor.
    pub draft_cursor: usize,
    /// While a completion is in the line: the line it completes, its row.
    pub completing: Option<(String, usize)>,
    /// The completions of the line completed (or of the line), worked
    /// out now, one a row.
    pub rows: Vec<String>,
    /// What Enter would keep in the history now.
    pub keeps: Option<String>,
}

/// A completion as a row: the text it puts in the line, and what it is.
/// Two rows can put the same text in, two panes called `dup` say, so a
/// row is found again by both, never by its text alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) text: String,
    /// What it is: its text, when that's all there is to it.
    pub(crate) key: String,
}

impl Choice {
    /// `text`, as the row `key` puts it in.
    pub(crate) fn keyed(text: String, key: String) -> Self {
        Self { text, key }
    }
}

impl From<String> for Choice {
    fn from(text: String) -> Self {
        Self {
            key: text.clone(),
            text,
        }
    }
}

/// Where a step through the history is.
#[derive(Debug, Clone)]
struct Browse {
    /// The line before the first step, cursor and all.
    draft: Input,
    /// How many lines back, 1 the newest.
    depth: usize,
    /// The line this step put in.
    shown: Input,
}

/// Where a run of completions is.
#[derive(Debug, Clone)]
struct Cycle {
    /// The line the completions are of.
    base: Input,
    /// The row of the completion in the line, as the rows were then.
    row: usize,
    /// That row, so it's found again when rows come or go above it (a
    /// pane closed behind the menu).
    said: Option<Choice>,
    /// The line this completion put in.
    shown: Input,
}

impl Cycle {
    /// Its row in `rows` as they are now: where its completion is, none
    /// when its completion is gone, so another row in its place is never
    /// taken for it. One with no completion is the row it was.
    fn row_in(&self, rows: &[Choice]) -> Option<usize> {
        match &self.said {
            Some(said) if rows.get(self.row) != Some(said) => {
                rows.iter().position(|row| row == said)
            }
            _ => Some(self.row),
        }
    }
}

/// A line being typed, its step through the history and its completion.
#[derive(Debug, Clone, Default)]
pub(crate) struct Typed {
    line: Input,
    browse: Option<Browse>,
    cycle: Option<Cycle>,
}

impl Typed {
    /// A line holding `text`, the cursor at its end, at its draft.
    pub(crate) fn of(text: &str) -> Self {
        Self {
            line: Input::of(text),
            ..Self::default()
        }
    }

    /// The step through the history, while the line is the one it put.
    fn browse(&self) -> Option<&Browse> {
        self.browse
            .as_ref()
            .filter(|browse| browse.shown == self.line)
    }

    /// The completion, while the line is the one it put.
    fn cycle(&self) -> Option<&Cycle> {
        self.cycle.as_ref().filter(|cycle| cycle.shown == self.line)
    }

    /// Whether the line is one stepped to in the history.
    pub(crate) fn browsing(&self) -> bool {
        self.browse().is_some()
    }

    /// How far back in the history the line is: 0 at the draft.
    pub(crate) fn depth(&self) -> usize {
        self.browse().map_or(0, |browse| browse.depth)
    }

    /// The line before the first step back, else the line.
    pub(crate) fn draft(&self) -> &Input {
        self.browse().map_or(&self.line, |browse| &browse.draft)
    }

    /// Whether the line is a completion put in by Tab, or a row is lit.
    pub(crate) fn completing(&self) -> bool {
        self.cycle().is_some()
    }

    /// The row of the completion in the line, or of the row lit, in
    /// `rows` as they are now.
    pub(crate) fn completed_row(&self, rows: &[Choice]) -> Option<usize> {
        self.cycle().and_then(|cycle| cycle.row_in(rows))
    }

    /// The line completions are worked out from: the one a run of
    /// completions started from while one is in the line, else the line.
    pub(crate) fn base(&self) -> &Input {
        self.cycle().map_or(&self.line, |cycle| &cycle.base)
    }

    /// Takes a key that edits the line or moves in it. True when the
    /// line changed or the cursor moved; either way a step or a
    /// completion no longer applies.
    pub(crate) fn key(&mut self, chord: Chord) -> bool {
        let took = self.line.key(chord);
        self.forget();
        took
    }

    /// The line made `text`, the cursor at its end.
    pub(crate) fn set(&mut self, text: &str) {
        self.line.set(text);
        self.forget();
    }

    /// Empties it.
    pub(crate) fn clear(&mut self) {
        self.line.clear();
        self.forget();
    }

    /// Lets go of a step or a completion the line no longer is.
    fn forget(&mut self) {
        if self.browse().is_none() {
            self.browse = None;
        }
        if self.cycle().is_none() {
            self.cycle = None;
        }
    }

    /// Ends a step through the history: the line stays, and is the
    /// draft now.
    pub(crate) fn settle(&mut self) {
        self.browse = None;
    }

    /// One step back (`back`) or forth through `history`, the oldest
    /// first, among the lines beginning with the draft. Forth from the
    /// newest is the draft again, cursor and all. Held to the history as
    /// it is now: a step never goes past its oldest line.
    pub(crate) fn step(&mut self, back: bool, history: &[String]) {
        let (draft, depth) = match self.browse() {
            Some(browse) => (browse.draft.clone(), browse.depth),
            None => (self.line.clone(), 0),
        };
        let found = matching(draft.text(), history);
        let depth = if back {
            depth + 1
        } else {
            depth.saturating_sub(1)
        }
        .min(found.len());
        self.cycle = None;
        if let Some(line) = depth.checked_sub(1).and_then(|at| found.get(at)) {
            self.line = Input::of(line);
            self.browse = Some(Browse {
                draft,
                depth,
                shown: self.line.clone(),
            });
        } else {
            self.line = draft;
            self.browse = None;
        }
    }

    /// The next completion (`back`: the one before) of `rows`, the
    /// completions of [`Self::base`] one a row, put in the line. A run
    /// starts at the first row from `from` on (the last, going back);
    /// one in the line goes on from its row. A completion that is the
    /// line already is passed over, so the first Tab never puts back
    /// what was typed. Nothing to complete to leaves the line as it is.
    pub(crate) fn complete(&mut self, back: bool, from: usize, rows: &[Choice]) {
        let mut offered = self.offered(rows);
        let Some(last) = offered.len().checked_sub(1) else {
            return;
        };
        let len = offered.len();
        let at = match self.cycle() {
            Some(cycle) => {
                // Where its row is now, else where it would be.
                let was = cycle.row_in(rows).unwrap_or(cycle.row);
                let now = offered
                    .iter()
                    .position(|(row, _)| *row >= was)
                    .unwrap_or(len);
                let here = offered.get(now).is_some_and(|(row, _)| *row == was);
                match (back, here) {
                    (false, true) => (now + 1) % len,
                    (false, false) => now % len,
                    (true, _) => (now + len - 1) % len,
                }
            }
            None if back => last,
            None => offered
                .iter()
                .position(|(row, _)| *row >= from)
                .unwrap_or(last),
        };
        self.put(offered.swap_remove(at));
    }

    /// Row `row` of `rows` lit, the line left as it is: a row moved to
    /// in a menu of completions. Enter runs it rather than the line; an
    /// edit lets go of it, as of a completion.
    pub(crate) fn pick(&mut self, row: usize, rows: &[Choice]) {
        self.cycle = Some(Cycle {
            base: self.line.clone(),
            row,
            said: rows.get(row).filter(|said| !said.text.is_empty()).cloned(),
            shown: self.line.clone(),
        });
    }

    /// The completion of row `row` of `rows` (as [`Self::complete`] has
    /// them) put in the line: a row clicked. Nothing when that row has
    /// none to put.
    pub(crate) fn choose(&mut self, row: usize, rows: &[Choice]) {
        let mut offered = self.offered(rows);
        if let Some(at) = offered.iter().position(|(at, _)| *at == row) {
            self.put(offered.swap_remove(at));
        }
    }

    /// The row lit by a move ([`Self::pick`]) in `rows` as they are now,
    /// while the line is as it was then.
    pub(crate) fn picked(&self, rows: &[Choice]) -> Option<usize> {
        self.cycle()
            .filter(|cycle| cycle.base == cycle.shown)
            .and_then(|cycle| cycle.row_in(rows))
    }

    /// Whether a row was moved onto ([`Self::pick`]) and has gone from
    /// `rows` since: Enter then runs nothing in its place.
    pub(crate) fn lost(&self, rows: &[Choice]) -> bool {
        self.cycle()
            .is_some_and(|cycle| cycle.base == cycle.shown && cycle.row_in(rows).is_none())
    }

    /// The rows of `rows` a completion can put in: none blank, none the
    /// line it completes.
    fn offered(&self, rows: &[Choice]) -> Vec<(usize, Choice)> {
        let base = self.base().text();
        rows.iter()
            .enumerate()
            .filter(|(_, line)| !line.text.is_empty() && line.text != base)
            .map(|(row, line)| (row, line.clone()))
            .collect()
    }

    /// `line`, row `row`'s completion of the base, put in the line.
    fn put(&mut self, (row, line): (usize, Choice)) {
        let base = self.base().clone();
        self.line = Input::of(&line.text);
        self.browse = None;
        self.cycle = Some(Cycle {
            base,
            row,
            said: Some(line),
            shown: self.line.clone(),
        });
    }

    /// Where it is, as a test reads it: `history` the lines it steps
    /// through (kept under `what`), `rows` the completions of its base as
    /// they are now.
    pub(crate) fn state(&self, what: &str, history: &[String], rows: Vec<Choice>) -> LineState {
        LineState {
            what: what.to_owned(),
            text: self.text().to_owned(),
            cursor: self.cursor(),
            depth: self.depth(),
            matching: matching(self.draft().text(), history).len(),
            draft: self.draft().text().to_owned(),
            draft_cursor: self.draft().cursor(),
            completing: self
                .cycle()
                .and_then(|cycle| Some((cycle.base.text().to_owned(), cycle.row_in(&rows)?))),
            rows: rows.into_iter().map(|row| row.text).collect(),
            keeps: self.entered().map(str::to_owned),
        }
    }

    /// What Enter keeps in the history: the line as shown, trimmed;
    /// none when blank.
    pub(crate) fn entered(&self) -> Option<&str> {
        Some(self.line.text().trim()).filter(|line| !line.is_empty())
    }
}

impl std::ops::Deref for Typed {
    type Target = Input;

    fn deref(&self) -> &Input {
        &self.line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Key;

    fn lines(all: &[&str]) -> Vec<String> {
        all.iter().map(|line| (*line).to_owned()).collect()
    }

    fn rows_of(all: &[&str]) -> Vec<Choice> {
        all.iter()
            .map(|line| Choice::from((*line).to_owned()))
            .collect()
    }

    #[test]
    fn two_rows_with_one_text_are_told_apart() {
        let row = |text: &str, key: &str| Choice::keyed(text.to_owned(), key.to_owned());
        let rows = vec![row("du", "du"), row("dup", "pane 2"), row("dup", "pane 3")];
        let mut typed = Typed::of("du");
        typed.complete(false, 0, &rows);
        assert_eq!(typed.completed_row(&rows), Some(1));
        // Pane 2 closed: the row left with its text is pane 3's, not it.
        let left = vec![row("du", "du"), row("dup", "pane 3")];
        assert_eq!(typed.completed_row(&left), None);
    }

    fn kept(past: &Ring<String>) -> Vec<String> {
        past.iter().cloned().collect()
    }

    #[test]
    fn a_history_keeps_each_line_once_trimmed_and_at_most_its_cap() {
        let mut past = history();
        record(&mut past, " ls ");
        record(&mut past, "   ");
        record(&mut past, "cd");
        record(&mut past, "ls");
        record(&mut past, &"x".repeat(LONGEST + 1));
        assert_eq!(kept(&past), lines(&["cd", "ls"]));
        for n in 0..CAP + 5 {
            record(&mut past, &n.to_string());
        }
        assert_eq!(past.len(), CAP);
        assert_eq!(past.back().map(String::as_str), Some("54"));
        let read = tidy(&lines(&["a", "b", "a", " ", "c "]));
        assert_eq!(kept(&read), lines(&["b", "a", "c"]));
        // Long lines fill its bytes before its count.
        for n in 0..CAP {
            record(&mut past, &format!("{n}{}", "y".repeat(LONGEST - 8)));
        }
        assert!(past.bytes() <= HISTORY_BYTES);
    }

    #[test]
    fn stepping_forth_past_the_newest_gives_the_draft_back_cursor_and_all() {
        let history = lines(&["git status", "gitk", "git log"]);
        let mut typed = Typed::of("git ");
        typed.key(Chord::plain(Key::Left));
        typed.step(true, &history);
        assert_eq!(typed.text(), "git log");
        typed.step(true, &history);
        assert_eq!(typed.text(), "git status", "gitk is no `git `");
        typed.step(true, &history);
        assert_eq!(typed.depth(), 2, "held to the oldest");
        typed.step(false, &history);
        typed.step(false, &history);
        assert_eq!((typed.text(), typed.cursor()), ("git ", 3));
        assert!(!typed.browsing());
    }

    #[test]
    fn an_edit_by_any_path_ends_a_step_and_a_completion() {
        let history = lines(&["one", "two"]);
        let mut typed = Typed::default();
        typed.step(true, &history);
        typed.set("tw");
        assert!(!typed.browsing());
        typed.complete(false, 0, &rows_of(&["two", "twelve"]));
        assert_eq!(typed.text(), "two");
        typed.key(Chord::plain(Key::Char('x')));
        assert!(!typed.completing());
        assert_eq!(typed.base().text(), "twox");
    }

    #[test]
    fn completions_cycle_from_the_line_they_complete() {
        let rows = rows_of(&["la", "layout tabbed", "layout stacking"]);
        let mut typed = Typed::of("la");
        typed.complete(false, 0, &rows);
        assert_eq!(typed.text(), "layout tabbed", "the line itself passed");
        assert_eq!(typed.completed_row(&rows), Some(1));
        typed.complete(false, 0, &rows);
        assert_eq!(typed.text(), "layout stacking");
        typed.complete(false, 0, &rows);
        assert_eq!(typed.text(), "layout tabbed");
        typed.complete(true, 0, &rows);
        assert_eq!(typed.text(), "layout stacking");
        assert_eq!(typed.base().text(), "la");
    }

    #[test]
    fn a_row_lit_or_completed_is_found_again_when_rows_come_above_it() {
        let rows = rows_of(&["la", "layout tabbed", "layout stacking"]);
        let fewer = rows_of(&["layout tabbed", "layout stacking"]);
        let mut typed = Typed::of("la");
        typed.complete(true, 0, &rows);
        assert_eq!(typed.text(), "layout stacking");
        assert_eq!(
            typed.completed_row(&fewer),
            Some(1),
            "its row, not its place"
        );
        typed.complete(true, 0, &fewer);
        assert_eq!(
            typed.text(),
            "layout tabbed",
            "the one before it, as they are now"
        );
        let mut moved = Typed::of("la");
        moved.pick(2, &rows);
        assert_eq!(moved.picked(&fewer), Some(1));
        assert!(!moved.lost(&fewer));
        // Its completion gone: no row, not the one now in its place.
        let gone = rows_of(&["la", "layout tabbed", "layout splith"]);
        assert_eq!(moved.picked(&gone), None);
        assert_eq!(moved.completed_row(&gone), None);
        assert!(moved.lost(&gone));
    }
}
