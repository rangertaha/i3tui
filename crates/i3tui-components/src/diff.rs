//! Diff: what changed between two texts, line by line and word by word.
//! See docs/components/diff.md.

use std::path::PathBuf;
use std::sync::Arc;

use i3tui_kernel::{Callback, Coalesce, Element, KeyAction, element};

use crate::base::{Common, common_options};
use crate::card::Border;

/// How a diff lays out its two sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Layout {
    /// Split from `Md`, where each side gets 48 columns, else unified;
    /// words for two one-line strings.
    #[default]
    Auto,
    /// Removed and added lines one under the other.
    Unified,
    /// The old text on the left and the new on the right, in step.
    Split,
    /// The changed lines one over the other, every difference marked.
    Words,
}

impl Layout {
    /// Its name, as the bar's chip says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Auto | Self::Unified => "UNIFIED",
            Self::Split => "SPLIT",
            Self::Words => "WORDS",
        }
    }
}

/// Which side of a diff a line is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// The old text.
    Old,
    /// The new text.
    New,
}

/// The cursor moved into another hunk. One a frame, the latest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HunkSelected {
    /// The file it's in.
    pub file: String,
    /// Its place among the file's hunks, from 0.
    pub index: usize,
    /// Where it starts in the old text.
    pub old_start: usize,
    /// Where it starts in the new text.
    pub new_start: usize,
}

impl Coalesce for HunkSelected {}

/// A line was picked, with `Enter` or a double click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinePicked {
    /// The file it's in.
    pub file: String,
    /// Which side it's on: the new one, unless it was removed.
    pub side: Side,
    /// Its number on that side.
    pub line: usize,
    /// What it says.
    pub text: String,
}

/// A hunk was folded or opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldChanged {
    /// The file it's in.
    pub file: String,
    /// Its place among the file's hunks.
    pub index: usize,
    /// Whether it's folded now.
    pub folded: bool,
}

/// Unified and split were switched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutChanged {
    /// The layout now.
    pub layout: Layout,
}

/// What a diff compares.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Source {
    Strings(Arc<str>, Arc<str>),
    Files(PathBuf, PathBuf),
    Unified(Arc<str>),
}

impl Source {
    /// Text in memory this many bytes or fewer is compared in the render.
    const INLINE: usize = 64 << 10;

    /// Whether it's text in memory small enough to compare in the render.
    // Bytes: a budget of memory, not of cells.
    #[allow(clippy::disallowed_methods)]
    fn inline(&self) -> bool {
        match self {
            Self::Strings(a, b) => a.len() + b.len() <= Self::INLINE,
            Self::Unified(text) => text.len() <= Self::INLINE,
            Self::Files(..) => false,
        }
    }
}

/// What changed between two texts, unified or side by side, with line
/// numbers, hunks you can fold and keys from change to change.
#[derive(Clone)]
pub struct Diff {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    pub(crate) source: Source,
    pub(crate) layout: Layout,
    pub(crate) words: bool,
    pub(crate) context: usize,
    pub(crate) ignore_space: bool,
    pub(crate) numbers: bool,
    pub(crate) title: Option<String>,
    pub(crate) border: Border,
    pub(crate) on_copy: Option<Callback<String>>,
}

impl Diff {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("down", &["j", "Down"], "the row below"),
        KeyAction::new("up", &["k", "Up"], "the row above"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new("page-up", &["PageUp", "Ctrl-b"], "a page up"),
        KeyAction::new("first", &["Home", "g g"], "the first row"),
        KeyAction::new("last", &["G", "End"], "the last row"),
        KeyAction::new("centre", &["z z"], "scroll the row to the middle"),
        KeyAction::new("to-top", &["z t"], "scroll the row to the top"),
        KeyAction::new("to-bottom", &["z b"], "scroll the row to the bottom"),
        KeyAction::new("left", &["h", "Left"], "scroll left"),
        KeyAction::new("right", &["l", "Right"], "scroll right"),
        KeyAction::new(
            "forward",
            &["]", "] c", "] f"],
            "then c the next change, f the next file",
        ),
        KeyAction::new(
            "back",
            &["[", "[ c", "[ f"],
            "then c the change before, f the file before",
        ),
        KeyAction::new(
            "fold",
            &["z", "z a", "z o", "z c", "z R", "z M"],
            "then a toggle, o open, c fold the hunk, R open all, M fold all",
        ),
        KeyAction::new("layout", &["s"], "split or unified"),
        KeyAction::new("whitespace", &["i"], "ignore whitespace or not"),
        KeyAction::new("files", &["f"], "show or hide the file strip"),
        KeyAction::new("copy", &["y"], "copy the hunk"),
        KeyAction::new("pick", &["Enter"], "pick the line"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("clear", &["Esc"], "clear the search"),
    ];

    fn of(source: Source) -> Self {
        Self {
            props: Props {
                source,
                layout: Layout::Auto,
                words: true,
                context: 3,
                ignore_space: false,
                numbers: true,
                title: None,
                border: Border::Auto,
                on_copy: None,
            },
            common: Common::default(),
        }
    }

    /// Two strings compared line by line, or word by word when each has
    /// one line.
    #[must_use]
    pub fn strings(old: impl Into<String>, new: impl Into<String>) -> Self {
        let (old, new): (String, String) = (old.into(), new.into());
        Self::of(Source::Strings(
            Arc::from(old.as_str()),
            Arc::from(new.as_str()),
        ))
    }

    /// Two files, read when the diff is built, off the UI thread and no
    /// more than 16 MiB of each.
    #[must_use]
    pub fn files(old: impl AsRef<std::path::Path>, new: impl AsRef<std::path::Path>) -> Self {
        Self::of(Source::Files(
            old.as_ref().to_path_buf(),
            new.as_ref().to_path_buf(),
        ))
    }

    /// A unified diff you already have, from `git diff`, a file or a
    /// review tool.
    #[must_use]
    pub fn unified(text: impl Into<String>) -> Self {
        let text: String = text.into();
        Self::of(Source::Unified(Arc::from(text.as_str())))
    }

    /// The layout. `Auto` by default, and `s` switches while you read.
    #[must_use]
    pub fn layout(mut self, layout: Layout) -> Self {
        self.props.layout = layout;
        self
    }

    /// Marks the words that changed inside a changed line. On by default.
    #[must_use]
    pub fn words(mut self, words: bool) -> Self {
        self.props.words = words;
        self
    }

    /// Unchanged lines kept around a change. 3 by default.
    #[must_use]
    pub fn context_lines(mut self, n: usize) -> Self {
        self.props.context = n;
        self
    }

    /// Lines that differ only in whitespace are the same. Off by default,
    /// and `i` switches it.
    #[must_use]
    pub fn ignore_space(mut self, ignore: bool) -> Self {
        self.props.ignore_space = ignore;
        self
    }

    /// Line numbers. On by default.
    #[must_use]
    pub fn numbers(mut self, numbers: bool) -> Self {
        self.props.numbers = numbers;
        self
    }

    /// The name in the top line. The file's name by default.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Called with the hunk `y` copied, as a patch. No clipboard reaches
    /// a component, so your app puts it there.
    #[must_use]
    pub fn on_copy(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_copy = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Diff> for Element {
    fn from(diff: Diff) -> Self {
        diff.common.apply(element(imp::Diff, diff.props))
    }
}

mod imp {
    use std::cell::RefCell;
    use std::collections::{HashMap, HashSet};
    use std::rc::Rc;
    use std::sync::Arc;

    use i3tui_content::diff::{self, Compared, FileDiff, Op, Status};
    use i3tui_content::preview;
    use i3tui_kernel::{
        Component, Cx, Element, Emitter, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind,
        State, Task, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;

    use super::{
        FoldChanged, HunkSelected, Layout, LayoutChanged, LinePicked, Props, Side, Source,
    };
    use crate::base::{Shrink, Skin, bold, fire, put, put_fit};
    use crate::plot::{Boxed, Painted, keys_line};
    use crate::reading::{
        Clicks, Pending, Search, Typed, cut_middle, hit_style, motion, scrollbar, wheel,
    };
    use crate::rows::{Order, Window};
    use i3tui_text::cells::width;

    /// The most of a file read to compare.
    const MOST: usize = 16 << 20;

    /// Columns each side of a split needs.
    const SIDE: u16 = 48;

    pub(super) struct Diff;

    /// One row as drawn.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Row {
        /// A hunk's shaded header.
        Hunk(usize),
        /// A line of a hunk, unified.
        Line(usize, usize),
        /// A split row: the old side's line and the new side's.
        Pair(usize, Option<usize>, Option<usize>),
        /// Unchanged lines between two hunks, folded.
        Gap(usize),
        /// A space between two changes, in the words layout.
        Blank(usize),
        /// A binary file, or one that couldn't be read.
        Note(String),
    }

    /// What a diff keeps between frames.
    #[derive(Default)]
    struct Kept {
        file: usize,
        folded: HashSet<(usize, usize)>,
        layout: Option<Layout>,
        ignore: Option<bool>,
        strip: bool,
        rows: Vec<Row>,
        keys: Vec<String>,
        places: HashMap<String, usize>,
        /// What `rows` were made for.
        made_for: Option<(usize, usize, Layout, u64)>,
        folds: u64,
        win: Window,
        pending: Pending,
        /// `]`, `[` or `z` pressed, waiting for the next key.
        lead: Option<char>,
        scroll: u16,
        search: Search,
        clicks: Clicks,
        told: Option<(usize, usize)>,
        drawn: Rect,
        top: usize,
        /// Each removed line's added partner and back, by hunk and row.
        partner: HashMap<(usize, usize), usize>,
        /// The line each split row came from when the layout last went
        /// split, so going back lands on that line, not its partner.
        came_from: HashMap<String, String>,
        /// Word marks found for the rows drawn, by hunk and row.
        marks: HashMap<(usize, usize), Vec<(usize, usize)>>,
        /// The view each layout had when it was left. Back in it with the
        /// cursor on the same row, it shows what it showed, so a resize
        /// that switches the layout and back doesn't scroll.
        views: HashMap<Layout, Window>,
    }

    struct Rows<'a> {
        keys: &'a [String],
        places: &'a HashMap<String, usize>,
    }

    impl Order for Rows<'_> {
        fn len(&self) -> usize {
            self.keys.len()
        }

        fn key(&self, place: usize) -> Option<&str> {
            self.keys.get(place).map(String::as_str)
        }

        fn place(&self, key: &str) -> Option<usize> {
            self.places.get(key).copied()
        }
    }

    fn key_of(row: &Row, n: usize) -> String {
        match row {
            Row::Hunk(h) => format!("h{h}"),
            Row::Line(h, r) => format!("l{h}.{r}"),
            Row::Pair(h, a, b) => format!("p{h}.{a:?}.{b:?}"),
            Row::Gap(h) => format!("g{h}"),
            Row::Blank(h) => format!("b{h}.{n}"),
            Row::Note(_) => format!("n{n}"),
        }
    }

    /// Each removed line's place paired with the added line it became,
    /// both ways, run by run.
    fn partners(file: &FileDiff) -> HashMap<(usize, usize), usize> {
        let mut out = HashMap::new();
        for (h, hunk) in file.hunks.iter().enumerate() {
            let mut r = 0;
            while r < hunk.rows.len() {
                let dels: Vec<usize> = (r..hunk.rows.len())
                    .take_while(|i| hunk.rows[*i].op == Op::Del)
                    .collect();
                let after = r + dels.len();
                let adds: Vec<usize> = (after..hunk.rows.len())
                    .take_while(|i| hunk.rows[*i].op == Op::Add)
                    .collect();
                for (d, a) in dels.iter().zip(&adds) {
                    out.insert((h, *d), *a);
                    out.insert((h, *a), *d);
                }
                r = (after + adds.len()).max(r + 1);
            }
        }
        out
    }

    /// `file`'s rows in `layout`, folded hunks one row each.
    fn rows_of(
        file: &FileDiff,
        layout: Layout,
        folded: &HashSet<(usize, usize)>,
        fi: usize,
    ) -> Vec<Row> {
        let mut rows = Vec::new();
        if file.binary {
            rows.push(Row::Note("binary files differ".to_owned()));
            return rows;
        }
        if file.hunks.is_empty() {
            rows.push(Row::Note("no changes".to_owned()));
            return rows;
        }
        for (h, hunk) in file.hunks.iter().enumerate() {
            if layout == Layout::Words {
                if h > 0 {
                    rows.push(Row::Blank(h));
                }
                let mut last_same = false;
                for (r, row) in hunk.rows.iter().enumerate() {
                    if row.op == Op::Same {
                        last_same = true;
                        continue;
                    }
                    if last_same && rows.last().is_some_and(|x| !matches!(x, Row::Blank(_))) {
                        rows.push(Row::Blank(h));
                    }
                    last_same = false;
                    rows.push(Row::Line(h, r));
                }
                continue;
            }
            if h > 0 {
                let prev = &file.hunks[h - 1];
                let gap = hunk.old_start.saturating_sub(prev.old_start + prev.old_len);
                if gap > 0 {
                    rows.push(Row::Gap(h));
                }
            }
            rows.push(Row::Hunk(h));
            if folded.contains(&(fi, h)) {
                continue;
            }
            if layout == Layout::Split {
                let mut r = 0;
                while r < hunk.rows.len() {
                    if hunk.rows[r].op == Op::Same {
                        rows.push(Row::Pair(h, Some(r), Some(r)));
                        r += 1;
                        continue;
                    }
                    let dels: Vec<usize> = (r..hunk.rows.len())
                        .take_while(|i| hunk.rows[*i].op == Op::Del)
                        .collect();
                    let after = r + dels.len();
                    let adds: Vec<usize> = (after..hunk.rows.len())
                        .take_while(|i| hunk.rows[*i].op == Op::Add)
                        .collect();
                    for i in 0..dels.len().max(adds.len()) {
                        rows.push(Row::Pair(h, dels.get(i).copied(), adds.get(i).copied()));
                    }
                    r = after + adds.len();
                }
            } else {
                rows.extend((0..hunk.rows.len()).map(|r| Row::Line(h, r)));
            }
        }
        rows
    }

    impl Kept {
        fn rebuild(&mut self, compared: &Compared, layout: Layout) {
            let id = std::ptr::from_ref(compared) as usize;
            let key = (id, self.file, layout, self.folds);
            if self.made_for == Some(key) {
                return;
            }
            let Some(file) = compared.files.get(self.file) else {
                self.rows = vec![Row::Note("nothing to compare".to_owned())];
                self.keys = vec!["n0".to_owned()];
                self.places = HashMap::from([("n0".to_owned(), 0)]);
                self.made_for = Some(key);
                return;
            };
            let old_rows = std::mem::take(&mut self.rows);
            let old_places = std::mem::take(&mut self.places);
            self.rows = rows_of(file, layout, &self.folded, self.file);
            self.keys = self
                .rows
                .iter()
                .enumerate()
                .map(|(n, r)| key_of(r, n))
                .collect();
            self.places = self
                .keys
                .iter()
                .enumerate()
                .map(|(n, k)| (k.clone(), n))
                .collect();
            let same_file = self
                .made_for
                .is_some_and(|(i, f, _, _)| i == id && f == self.file);
            let left = self
                .made_for
                .map(|(_, _, was, _)| was)
                .filter(|was| *was != layout);
            if same_file {
                if let Some(was) = left {
                    self.views.insert(was, self.win.clone());
                }
                self.follow_lines(&old_rows, &old_places);
                if left.is_some()
                    && let Some(view) = self.views.get(&layout)
                    && view.cursor().is_some()
                    && view.cursor() == self.win.cursor()
                {
                    self.win = view.clone();
                }
            } else {
                self.partner = partners(file);
                self.marks.clear();
                self.came_from.clear();
                self.views.clear();
            }
            self.made_for = Some(key);
        }

        /// Keeps the cursor and the view on the lines they were on when
        /// the rows are made again in another layout: a line goes to the
        /// split row holding it, and a split row back to the line it came
        /// from.
        fn follow_lines(&mut self, old_rows: &[Row], old_places: &HashMap<String, usize>) {
            // Where each line is in the new rows.
            let mut holding: HashMap<(usize, usize), String> = HashMap::new();
            for (row, key) in self.rows.iter().zip(&self.keys) {
                match row {
                    Row::Line(h, r) => {
                        holding.insert((*h, *r), key.clone());
                    }
                    Row::Pair(h, a, b) => {
                        for r in [a, b].into_iter().flatten() {
                            holding.entry((*h, *r)).or_insert_with(|| key.clone());
                        }
                    }
                    _ => {}
                }
            }
            let (places, back) = (&self.places, &self.came_from);
            let came = std::cell::RefCell::new(HashMap::new());
            self.win.rekey(|key| {
                if places.contains_key(key) {
                    return None;
                }
                match old_rows.get(*old_places.get(key)?)? {
                    Row::Line(h, r) => {
                        let new = holding.get(&(*h, *r))?.clone();
                        came.borrow_mut().insert(new.clone(), key.to_owned());
                        Some(new)
                    }
                    Row::Pair(h, a, b) => back
                        .get(key)
                        .filter(|line| places.contains_key(*line))
                        .cloned()
                        .or_else(|| {
                            [a, b]
                                .into_iter()
                                .flatten()
                                .find_map(|r| holding.get(&(*h, *r)).cloned())
                        }),
                    _ => None,
                }
            });
            let came = came.into_inner();
            if !came.is_empty() {
                self.came_from = came;
            }
        }

        fn at(&self) -> usize {
            self.win
                .cursor()
                .and_then(|k| self.places.get(k).copied())
                .unwrap_or_else(|| self.win.at().min(self.rows.len().saturating_sub(1)))
        }

        fn go(&mut self, place: usize) {
            let Self {
                win, keys, places, ..
            } = self;
            win.go(&Rows { keys, places }, place);
        }

        /// The words marked in a row, found the first time it's drawn.
        fn marks_for(
            &mut self,
            file: &FileDiff,
            at: (usize, usize),
            words: bool,
            ignore: bool,
        ) -> Vec<(usize, usize)> {
            word_marks(
                &mut self.marks,
                &self.partner,
                file,
                at.0,
                at.1,
                words,
                ignore,
            )
        }

        /// The hunk the cursor is in.
        fn hunk(&self) -> Option<usize> {
            match self.rows.get(self.at())? {
                Row::Hunk(h) | Row::Line(h, _) | Row::Pair(h, _, _) | Row::Blank(h) => Some(*h),
                Row::Gap(h) => Some(h.saturating_sub(1)),
                Row::Note(_) => None,
            }
        }
    }

    /// Whether a row starts a change: a removed or added line after an
    /// unchanged one or a header.
    fn starts_change(file: &FileDiff, rows: &[Row], n: usize) -> bool {
        let changed = |row: &Row| match row {
            Row::Line(h, r) => file.hunks[*h].rows[*r].op != Op::Same,
            Row::Pair(h, a, b) => {
                let hunk = &file.hunks[*h];
                a.is_some_and(|r| hunk.rows[r].op != Op::Same)
                    || b.is_some_and(|r| hunk.rows[r].op != Op::Same)
            }
            _ => false,
        };
        changed(&rows[n]) && (n == 0 || !changed(&rows[n - 1]))
    }

    #[derive(Clone)]
    struct Ctl {
        kept: Rc<RefCell<Kept>>,
        compared: Option<Arc<Compared>>,
        bump: State<u64>,
        emit: Emitter,
        layout: Layout,
        on_copy: Option<i3tui_kernel::Callback<String>>,
        page: usize,
    }

    impl Ctl {
        fn redraw(&self) {
            self.bump.set(self.bump.get().wrapping_add(1));
        }

        fn file(&self) -> Option<&FileDiff> {
            let at = self.kept.borrow().file;
            self.compared.as_ref()?.files.get(at)
        }

        fn rebuilt(&self, kept: &mut Kept) {
            if let Some(c) = &self.compared {
                kept.folds += 1;
                let layout = kept.layout.unwrap_or(self.layout);
                kept.rebuild(c, layout);
            }
        }

        /// Tells who listens which hunk the cursor is in now.
        fn told(&self) {
            let Some(file) = self.file() else { return };
            let mut kept = self.kept.borrow_mut();
            let Some(h) = kept.hunk() else { return };
            let now = Some((kept.file, h));
            if kept.told == now {
                return;
            }
            kept.told = now;
            let hunk = &file.hunks.get(h);
            if let Some(hunk) = hunk {
                self.emit.emit_latest(HunkSelected {
                    file: file.name().to_owned(),
                    index: h,
                    old_start: hunk.old_start,
                    new_start: hunk.new_start,
                });
            }
        }

        fn go(&self, place: usize) {
            self.kept.borrow_mut().go(place);
            self.told();
            self.redraw();
        }

        fn change(&self, forward: bool) {
            let Some(file) = self.file() else { return };
            let next = {
                let kept = self.kept.borrow();
                let at = kept.at();
                let starts: Vec<usize> = (0..kept.rows.len())
                    .filter(|n| starts_change(file, &kept.rows, *n))
                    .collect();
                if forward {
                    starts.iter().find(|n| **n > at).copied()
                } else {
                    starts.iter().rev().find(|n| **n < at).copied()
                }
            };
            match next {
                Some(n) => self.go(n),
                // At the end of a file it carries on into the next one.
                None => self.next_file(forward),
            }
        }

        fn next_file(&self, forward: bool) {
            let Some(c) = &self.compared else { return };
            let n = c.files.len();
            if n < 2 {
                return;
            }
            let mut kept = self.kept.borrow_mut();
            kept.file = if forward {
                (kept.file + 1).min(n - 1)
            } else {
                kept.file.saturating_sub(1)
            };
            self.rebuilt(&mut kept);
            kept.go(0);
            drop(kept);
            self.told();
            self.redraw();
        }

        fn fold(&self, c: char) {
            let Some(file) = self.file() else { return };
            let mut kept = self.kept.borrow_mut();
            let fi = kept.file;
            let Some(h) = kept.hunk() else { return };
            let all: Vec<(usize, usize)> = (0..file.hunks.len()).map(|h| (fi, h)).collect();
            let was = kept.folded.contains(&(fi, h));
            match c {
                'a' if was => {
                    kept.folded.remove(&(fi, h));
                }
                'a' | 'c' => {
                    kept.folded.insert((fi, h));
                }
                'o' => {
                    kept.folded.remove(&(fi, h));
                }
                'R' => kept.folded.retain(|(f, _)| *f != fi),
                'M' => kept.folded.extend(all),
                _ => return,
            }
            let now = kept.folded.contains(&(fi, h));
            self.rebuilt(&mut kept);
            // Opening or folding keeps your place on the hunk.
            if let Some(place) = kept.places.get(&format!("h{h}")).copied() {
                kept.go(place);
            }
            drop(kept);
            if now != was {
                self.emit.emit(FoldChanged {
                    file: file.name().to_owned(),
                    index: h,
                    folded: now,
                });
            }
            self.redraw();
        }

        fn pick(&self) {
            let Some(file) = self.file() else { return };
            let kept = self.kept.borrow();
            let (h, r) = match kept.rows.get(kept.at()) {
                Some(Row::Line(h, r)) => (*h, *r),
                Some(Row::Pair(h, a, b)) => (*h, b.or(*a).unwrap_or(0)),
                _ => return,
            };
            let Some(row) = file.hunks.get(h).and_then(|x| x.rows.get(r)) else {
                return;
            };
            let (side, line) = match (row.new, row.old) {
                (Some(n), _) => (Side::New, n),
                (None, Some(o)) => (Side::Old, o),
                _ => return,
            };
            self.emit.emit(LinePicked {
                file: file.name().to_owned(),
                side,
                line,
                text: row.text.clone(),
            });
        }

        fn copy(&self) {
            let Some(file) = self.file() else { return };
            let h = self.kept.borrow().hunk();
            if let Some(hunk) = h.and_then(|h| file.hunks.get(h)) {
                fire(self.on_copy.as_ref(), hunk.patch());
            }
        }

        fn switch(&self) {
            let mut kept = self.kept.borrow_mut();
            let now = kept.layout.unwrap_or(self.layout);
            let next = if now == Layout::Split {
                Layout::Unified
            } else {
                Layout::Split
            };
            kept.layout = Some(next);
            self.rebuilt(&mut kept);
            drop(kept);
            self.emit.emit(LayoutChanged { layout: next });
            self.redraw();
        }

        fn find(&self, forward: bool, from_here: bool) {
            let Some(file) = self.file() else { return };
            let mut kept = self.kept.borrow_mut();
            let query = kept.search.query().to_lowercase();
            if query.is_empty() {
                return;
            }
            let text_of = |row: &Row| -> String {
                match row {
                    Row::Line(h, r) => file.hunks[*h].rows[*r].text.to_lowercase(),
                    Row::Pair(h, a, b) => {
                        let hunk = &file.hunks[*h];
                        let side = |r: &Option<usize>| {
                            r.map(|r| hunk.rows[r].text.to_lowercase())
                                .unwrap_or_default()
                        };
                        format!("{}\n{}", side(a), side(b))
                    }
                    _ => String::new(),
                }
            };
            let n = kept.rows.len();
            let at = kept.at();
            let found = (0..n)
                .map(|step| {
                    if forward {
                        (at + step + usize::from(!from_here)) % n
                    } else {
                        (at + n - 1 - step % n) % n
                    }
                })
                .find(|i| text_of(&kept.rows[*i]).contains(&query));
            if let Some(i) = found {
                kept.go(i);
            }
            drop(kept);
            self.redraw();
        }

        /// `z z`, `z t` and `z b`.
        fn scroll_row(&self, c: char) {
            {
                let mut kept = self.kept.borrow_mut();
                let Kept {
                    win, keys, places, ..
                } = &mut *kept;
                win.scroll_row(&Rows { keys, places }, c);
            }
            self.redraw();
        }

        #[allow(clippy::too_many_lines)]
        fn key(&self, key: &KeyEvent) -> Handled {
            if self.kept.borrow().search.typing {
                let typed = self.kept.borrow_mut().search.key(key);
                match typed {
                    Typed::Changed => {
                        // Drawn even when the line is left empty and nothing's found.
                        self.find(true, true);
                        self.redraw();
                    }
                    Typed::Done | Typed::Cancelled => self.redraw(),
                    Typed::Ignored => return Handled::No,
                }
                return Handled::Yes;
            }
            let lead = self.kept.borrow_mut().lead.take();
            let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
            if let (Some(lead), KeyCode::Char(c), true) = (lead, key.code, plain) {
                match (lead, c) {
                    (']', 'c') => self.change(true),
                    ('[', 'c') => self.change(false),
                    (']', 'f') => self.next_file(true),
                    ('[', 'f') => self.next_file(false),
                    ('z', c @ ('a' | 'o' | 'c' | 'R' | 'M')) => self.fold(c),
                    ('z', c @ ('z' | 't' | 'b')) => self.scroll_row(c),
                    // Not a move out of it, only a pair that's none.
                    (_, 'h' | 'j' | 'k' | 'l') => {}
                    _ => return Handled::No,
                }
                return Handled::stay();
            }
            let searching = !self.kept.borrow().search.query().is_empty();
            match key.code {
                KeyCode::Char(c @ (']' | '[' | 'z')) if plain => {
                    self.kept.borrow_mut().lead = Some(c);
                }
                KeyCode::Char('h') | KeyCode::Left if plain => {
                    let mut kept = self.kept.borrow_mut();
                    kept.scroll = kept.scroll.saturating_sub(4);
                    drop(kept);
                    self.redraw();
                }
                KeyCode::Char('l') | KeyCode::Right if plain => {
                    let mut kept = self.kept.borrow_mut();
                    kept.scroll = kept.scroll.saturating_add(4).min(400);
                    drop(kept);
                    self.redraw();
                }
                KeyCode::Char('s') if plain => self.switch(),
                KeyCode::Char('i') if plain => {
                    let mut kept = self.kept.borrow_mut();
                    kept.ignore = Some(!kept.ignore.unwrap_or(false));
                    kept.made_for = None;
                    drop(kept);
                    self.redraw();
                }
                KeyCode::Char('f') if plain => {
                    let mut kept = self.kept.borrow_mut();
                    kept.strip = !kept.strip;
                    drop(kept);
                    self.redraw();
                }
                KeyCode::Char('y') if plain => self.copy(),
                KeyCode::Enter if plain => self.pick(),
                KeyCode::Char('/') if plain => {
                    self.kept.borrow_mut().search.start();
                    self.redraw();
                }
                KeyCode::Char('n') if plain && searching => self.find(true, false),
                KeyCode::Char('N') if plain && searching => self.find(false, false),
                KeyCode::Esc if searching => {
                    self.kept.borrow_mut().search.clear();
                    self.redraw();
                }
                _ => {
                    let to = {
                        let mut kept = self.kept.borrow_mut();
                        let (at, len) = (kept.at(), kept.rows.len());
                        motion(key, &mut kept.pending, at, len, self.page)
                    };
                    let Some(to) = to else {
                        return Handled::No;
                    };
                    self.go(to);
                }
            }
            Handled::Yes
        }

        fn mouse(&self, mouse: &MouseEvent) -> Handled {
            if let Some(by) = wheel(mouse) {
                if mouse.mods.contains(Mods::SHIFT) {
                    let mut kept = self.kept.borrow_mut();
                    kept.scroll = kept
                        .scroll
                        .saturating_add_signed(i16::try_from(by).unwrap_or(0));
                    drop(kept);
                    self.redraw();
                    return Handled::Yes;
                }
                let at = self.kept.borrow().at();
                self.go(at.saturating_add_signed(by));
                return Handled::Yes;
            }
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let (place, double, hunk) = {
                let mut kept = self.kept.borrow_mut();
                let drawn = kept.drawn;
                let y = mouse.y.saturating_sub(mouse.area.y);
                let x = mouse.x.saturating_sub(mouse.area.x);
                if y < drawn.y || y >= drawn.bottom() || x < drawn.x {
                    return Handled::No;
                }
                let place = kept.top + usize::from(y - drawn.y);
                if place >= kept.rows.len() {
                    return Handled::No;
                }
                let hunk = matches!(kept.rows[place], Row::Hunk(_));
                (place, kept.clicks.double(mouse.x, mouse.y), hunk)
            };
            self.go(place);
            if hunk {
                self.fold('a');
            } else if double {
                self.pick();
            }
            Handled::Yes
        }
    }

    /// What a diff's source reads as, compared. Async, so it runs when
    /// the task's thread polls it and files are read and compared off
    /// the UI thread.
    #[allow(clippy::unused_async)]
    async fn compare(source: Source, context: usize, ignore: bool) -> Arc<Compared> {
        Arc::new(compared_of(source, context, ignore))
    }

    fn compared_of(source: Source, context: usize, ignore: bool) -> Compared {
        match source {
            Source::Strings(a, b) => Compared::strings(&a, &b, context, ignore),
            Source::Unified(text) => Compared::unified(&text),
            Source::Files(a, b) => {
                let name = i3tui_content::paths::name_of;
                let read = |p: &std::path::Path| -> Result<Option<String>, String> {
                    let (bytes, size) = preview::head(p, MOST)
                        .map_err(|e| format!("can't read {}: {e}", p.display()))?;
                    // Cut, it would show changes that aren't there.
                    if size > MOST as u64 {
                        return Err(format!(
                            "{} is {}, too big to compare",
                            name(p),
                            preview::size_text(size)
                        ));
                    }
                    Ok(preview::text_of(&bytes).map(std::borrow::Cow::into_owned))
                };
                match (read(&a), read(&b)) {
                    (Ok(Some(old)), Ok(Some(new))) => {
                        let mut c = Compared::strings(&old, &new, context, ignore);
                        if let Some(f) = c.files.first_mut() {
                            f.old_name = name(&a);
                            f.new_name = name(&b);
                        }
                        c
                    }
                    (Err(e), _) | (_, Err(e)) => Compared {
                        files: vec![FileDiff {
                            new_name: e,
                            binary: true,
                            ..FileDiff::default()
                        }],
                    },
                    _ => Compared {
                        files: vec![FileDiff {
                            old_name: name(&a),
                            new_name: name(&b),
                            binary: true,
                            ..FileDiff::default()
                        }],
                    },
                }
            }
        }
    }

    /// Styles a diff draws with.
    struct Looks {
        del: Style,
        add: Style,
        del_mark: Style,
        add_mark: Style,
        num: Style,
        band: Style,
        muted: Style,
        text: Style,
    }

    /// Draws one side of a line: its number, its sign and its text, the
    /// changed words marked, from cell `scroll` of the text.
    #[allow(clippy::too_many_arguments)]
    fn side(
        buf: &mut Buffer,
        rect: Rect,
        row: &diff::Row,
        number: Option<usize>,
        num_w: u16,
        marks: &[(usize, usize)],
        scroll: u16,
        looks: &Looks,
    ) {
        let mut x = rect.x;
        if num_w > 0 {
            let n = number.map(|n| n.to_string()).unwrap_or_default();
            let pad = num_w.saturating_sub(width(&n).get());
            put(buf, rect, x + pad, rect.y, &n, num_w, looks.num);
            x += num_w + 1;
        }
        let (style, mark) = match row.op {
            Op::Del => (looks.del, looks.del_mark),
            Op::Add => (looks.add, looks.add_mark),
            Op::Same => (looks.text, looks.text),
        };
        put(buf, rect, x, rect.y, &row.op.sign().to_string(), 1, style);
        x += 2;
        let text = i3tui_content::text::printable(&row.text);
        // Scrolled sideways by whole graphemes.
        let (skipped, shown) = i3tui_text::cells::CellStr::new(&text).split(scroll);
        let shown = shown.as_str();
        // Bytes: the marks are byte ranges of the text.
        #[allow(clippy::disallowed_methods)]
        let skipped = skipped.len();
        let room = rect.right().saturating_sub(x);
        let used = put_fit(buf, rect, (x, rect.y), shown, room, Shrink::End, style);
        let moved: Vec<(usize, usize)> = marks
            .iter()
            .filter_map(|(s, e)| {
                let (s, e) = (s.saturating_sub(skipped), e.saturating_sub(skipped));
                (s < e).then_some((s, e))
            })
            .collect();
        // Marks are byte ranges of the text as it came, so a line made
        // printable gets none, unless no byte moved (a tab made a space).
        #[allow(clippy::disallowed_methods)]
        let same = text.len() == row.text.len();
        if same {
            crate::reading::mark(buf, rect, (x, rect.y), shown, used, &moved, mark);
        }
    }

    impl Component for Diff {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Diff::KEYS;

        #[allow(clippy::too_many_lines, clippy::many_single_char_names)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let bump = cx.use_state(|| 0u64);
            let _ = bump.get();
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::default())))
                .borrow()
                .clone();
            let ignore = kept.borrow().ignore.unwrap_or(p.ignore_space);
            let deps = (p.source.clone(), p.context, ignore);
            // Small text in memory is compared in the render, so it draws
            // on its first frame. Files, and text too big to compare
            // between frames, go to the task's thread.
            let inline = p.source.inline();
            let now = cx.use_memo(deps.clone(), || {
                inline.then(|| Arc::new(compared_of(p.source.clone(), p.context, ignore)))
            });
            let task = cx.use_task(deps, |(source, context, ignore)| {
                let off = (!inline).then(|| compare(source.clone(), *context, *ignore));
                async move {
                    match off {
                        Some(off) => Some(off.await),
                        None => None,
                    }
                }
            });
            let compared = match task {
                Task::Done(c) => now.or(c),
                Task::Pending => now,
            };
            let name = p.title.clone().unwrap_or_else(|| {
                compared
                    .as_ref()
                    .map(|c| match c.files.as_slice() {
                        [one] => one.name().to_owned(),
                        many => format!("{} files", many.len()),
                    })
                    .unwrap_or_default()
            });
            let title = format!("diff  {name}");
            let boxed = Boxed::new(cx, &skin, p.border, Some(title.trim_end()));
            let emit = cx.emitter();

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let mut k = kept.borrow_mut();
            let one_liners = matches!(&p.source, Source::Strings(a, b) if a.lines().count() <= 1 && b.lines().count() <= 1);
            let auto = if one_liners {
                Layout::Words
            } else if skin.bp >= Breakpoint::Md && inner.width >= SIDE * 2 + 2 {
                Layout::Split
            } else {
                Layout::Unified
            };
            let base = if p.layout == Layout::Auto {
                auto
            } else {
                p.layout
            };
            let layout = k.layout.unwrap_or(base);
            let looks = Looks {
                del: skin.ink(skin.role(Role::Danger)),
                add: skin.ink(skin.role(Role::Ok)),
                del_mark: skin.block(skin.role(Role::Danger)),
                add_mark: skin.block(skin.role(Role::Ok)),
                num: skin.muted(),
                band: if skin.look.plain {
                    Style::new()
                } else {
                    skin.ground(skin.band())
                },
                muted: skin.muted(),
                text: skin.text(),
            };
            let multi = compared.as_ref().is_some_and(|c| c.files.len() > 1);
            let strip_w = if multi && (skin.bp >= Breakpoint::Lg || k.strip) {
                (inner.width / 4).clamp(20, 30)
            } else {
                0
            };
            let bar_y = inner.bottom().saturating_sub(1);
            let rows_h = inner.height.saturating_sub(1);
            let body = Rect::new(
                inner.x + strip_w,
                inner.y,
                inner.width.saturating_sub(strip_w),
                rows_h,
            );
            if let Some(c) = &compared {
                k.file = k.file.min(c.files.len().saturating_sub(1));
                k.rebuild(c, layout);
            }
            let total = k.rows.len();
            let scroll_bar = total > usize::from(rows_h);
            let row_w = body.width.saturating_sub(u16::from(scroll_bar));
            let view = {
                let Kept {
                    win, keys, places, ..
                } = &mut *k;
                win.settle(&Rows { keys, places }, usize::from(rows_h), 0)
            };
            let top = usize::try_from(view.top.max(0)).unwrap_or(0);
            k.top = top;
            k.drawn = Rect::new(body.x, body.y, row_w, rows_h);
            let xs = skin.bp < Breakpoint::Sm;
            let num_w: u16 = if p.numbers { 4 } else { 0 };
            let hit = hit_style(&skin);
            let query = k.search.query().to_lowercase();
            if let Some(c) = &compared
                && let Some(file) = c.files.get(k.file)
            {
                for (n, y) in (top..total).zip(body.y..body.y + rows_h) {
                    let row = k.rows[n].clone();
                    let rect = Rect::new(body.x, y, row_w, 1);
                    let cursor = n == view.cursor;
                    match &row {
                        Row::Hunk(h) => {
                            let hunk = &file.hunks[*h];
                            buf.set_style(rect, looks.band);
                            let folded = k.folded.contains(&(k.file, *h));
                            let arrow = if folded { "▸ " } else { "▾ " };
                            let mut head = format!("{arrow}{}", hunk.header());
                            if !xs && !hunk.name.is_empty() {
                                head.push(' ');
                                head.push_str(&hunk.name);
                            }
                            let count = if folded {
                                format!("{} lines  +{} -{}", hunk.rows.len(), hunk.adds, hunk.dels)
                            } else {
                                format!("+{} -{}", hunk.adds, hunk.dels)
                            };
                            let cw = if xs { 0 } else { width(&count).get() };
                            put_fit(
                                buf,
                                rect,
                                (rect.x + 1, y),
                                &head,
                                rect.width.saturating_sub(cw + 3),
                                Shrink::End,
                                looks.text.patch(bold()),
                            );
                            if cw > 0 {
                                put(
                                    buf,
                                    rect,
                                    rect.right().saturating_sub(cw + 1),
                                    y,
                                    &count,
                                    cw,
                                    looks.muted,
                                );
                            }
                        }
                        Row::Gap(h) => {
                            let prev = &file.hunks[h - 1];
                            let gap = file.hunks[*h]
                                .old_start
                                .saturating_sub(prev.old_start + prev.old_len);
                            let text = format!("··· {gap} unchanged lines");
                            put(buf, rect, rect.x + 1, y, &text, rect.width, looks.muted);
                        }
                        Row::Blank(_) => {}
                        Row::Note(text) => {
                            put(buf, rect, rect.x + 1, y, text, rect.width, looks.muted);
                        }
                        Row::Line(h, r) => {
                            let hunk = &file.hunks[*h];
                            let line = &hunk.rows[*r];
                            let marks = k.marks_for(file, (*h, *r), p.words, ignore);
                            let text_rect =
                                Rect::new(rect.x + 1, y, rect.width.saturating_sub(1), 1);
                            if layout == Layout::Words {
                                side(buf, text_rect, line, None, 0, &marks, k.scroll, &looks);
                            } else if xs || !p.numbers {
                                let n = if line.op == Op::Del {
                                    line.old
                                } else {
                                    line.new
                                };
                                side(
                                    buf,
                                    text_rect,
                                    line,
                                    n,
                                    if p.numbers { 3 } else { 0 },
                                    &marks,
                                    k.scroll,
                                    &looks,
                                );
                            } else {
                                let old = line.old.map(|n| n.to_string()).unwrap_or_default();
                                let pad = num_w.saturating_sub(width(&old).get());
                                put(buf, text_rect, text_rect.x + pad, y, &old, num_w, looks.num);
                                let after = Rect::new(
                                    text_rect.x + num_w + 1,
                                    y,
                                    text_rect.width.saturating_sub(num_w + 1),
                                    1,
                                );
                                side(buf, after, line, line.new, num_w, &marks, k.scroll, &looks);
                            }
                            if !query.is_empty() && line.text.to_lowercase().contains(&query) {
                                put(buf, rect, rect.right().saturating_sub(2), y, "◂", 1, hit);
                            }
                        }
                        Row::Pair(h, a, b) => {
                            let hunk = &file.hunks[*h];
                            let half = row_w.saturating_sub(1) / 2;
                            let left = Rect::new(rect.x + 1, y, half.saturating_sub(1), 1);
                            let right =
                                Rect::new(rect.x + half + 2, y, row_w.saturating_sub(half + 2), 1);
                            put(
                                buf,
                                rect,
                                rect.x + half + 1,
                                y,
                                "│",
                                1,
                                skin.ink(skin.role(Role::Unfocused)),
                            );
                            if let Some(r) = a {
                                let line = &hunk.rows[*r];
                                let marks = k.marks_for(file, (*h, *r), p.words, ignore);
                                side(buf, left, line, line.old, num_w, &marks, k.scroll, &looks);
                            }
                            if let Some(r) = b {
                                let line = &hunk.rows[*r];
                                let marks = k.marks_for(file, (*h, *r), p.words, ignore);
                                side(buf, right, line, line.new, num_w, &marks, k.scroll, &looks);
                            }
                        }
                    }
                    if cursor {
                        if focused {
                            let ground = skin.role(Role::Column);
                            if !skin.look.plain {
                                for x in rect.x..rect.right() {
                                    if let Some(cell) = buf.cell_mut((x, y))
                                        && cell.bg == ratatui_core::style::Color::Reset
                                    {
                                        cell.set_bg(ground);
                                    }
                                }
                            }
                        }
                        let mark = if skin.look.plain { ">" } else { "▌" };
                        put(buf, rect, rect.x, y, mark, 1, skin.ink(skin.glow()));
                    }
                }
                // The file strip at the left.
                if strip_w > 0 {
                    let strip = Rect::new(inner.x, inner.y, strip_w.saturating_sub(1), rows_h);
                    for (i, (f, y)) in c.files.iter().zip(strip.y..strip.bottom()).enumerate() {
                        let rect = Rect::new(strip.x, y, strip.width, 1);
                        if i == k.file {
                            buf.set_style(rect, skin.cursor());
                            put(buf, rect, strip.x, y, "▌", 1, skin.ink(skin.glow()));
                        }
                        let letter = f.status.letter().to_string();
                        let style = match f.status {
                            Status::Added => looks.add,
                            Status::Deleted => looks.del,
                            Status::Renamed => skin.ink(skin.role(Role::Info)),
                            Status::Modified => skin.ink(skin.role(Role::Warning)),
                        };
                        put(buf, rect, strip.x + 1, y, &letter, 1, style);
                        let (a, d) = f.totals();
                        let count = match (a, d) {
                            (a, 0) => format!("+{a}"),
                            (0, d) => format!("-{d}"),
                            (a, d) => format!("+{a} -{d}"),
                        };
                        let cw = width(&count).get();
                        let room = strip.width.saturating_sub(cw + 5);
                        put_fit(
                            buf,
                            rect,
                            (strip.x + 3, y),
                            &cut_middle(f.name(), room),
                            room,
                            Shrink::End,
                            looks.text,
                        );
                        put(
                            buf,
                            rect,
                            strip.right().saturating_sub(cw + 1),
                            y,
                            &count,
                            cw,
                            looks.muted,
                        );
                    }
                    let (a, d) = c.totals();
                    let summary = format!("{} files  +{a} -{d}", c.files.len());
                    let sy = strip.y + u16::try_from(c.files.len()).unwrap_or(0) + 1;
                    if sy < strip.bottom() {
                        put(
                            buf,
                            strip,
                            strip.x + 1,
                            sy,
                            &summary,
                            strip.width,
                            looks.muted,
                        );
                    }
                    for y in strip.y..strip.bottom() {
                        put(
                            buf,
                            inner,
                            inner.x + strip_w - 1,
                            y,
                            "│",
                            1,
                            skin.ink(skin.role(Role::Unfocused)),
                        );
                    }
                }
            }
            if scroll_bar {
                scrollbar(
                    buf,
                    Rect::new(body.x, body.y, body.width, rows_h),
                    (total, top),
                    &skin,
                );
            }
            // The bar: the layout's chip, the hunk, the totals, the keys.
            if inner.height > 0 {
                let band = Rect::new(inner.x, bar_y, inner.width, 1);
                buf.set_style(band, looks.band);
                if k.search.typing || !k.search.query().is_empty() {
                    k.search.draw(buf, band, (band.x + 1, bar_y), "/ ", &skin);
                } else {
                    let chip = if skin.look.plain {
                        crate::base::focus_style()
                    } else {
                        skin.block(skin.glow())
                    };
                    let mut x = band.x + 1;
                    x += put(
                        buf,
                        band,
                        x,
                        bar_y,
                        &format!(" {} ", layout.name()),
                        9,
                        chip.patch(bold()),
                    );
                    x += 2;
                    let said = match &compared {
                        None => "comparing".to_owned(),
                        Some(c) => {
                            let file = c.files.get(k.file);
                            let hunks = file.map_or(0, |f| f.hunks.len());
                            let (a, d) = file.map_or((0, 0), FileDiff::totals);
                            if layout == Layout::Words {
                                let changed = file.map_or(0, |f| {
                                    f.hunks.iter().map(|h| h.adds.max(h.dels)).sum::<usize>()
                                });
                                format!("{changed} lines changed  +{a} -{d}")
                            } else {
                                let h = k.hunk().map_or(0, |h| h + 1);
                                let hunk = if skin.bp >= Breakpoint::Md {
                                    format!("hunk {h}/{hunks}")
                                } else {
                                    format!("{h}/{hunks}")
                                };
                                let files = if multi {
                                    format!("  file {}/{}", k.file + 1, c.files.len())
                                } else {
                                    String::new()
                                };
                                format!("{hunk}  +{a} -{d}{files}")
                            }
                        }
                    };
                    put(
                        buf,
                        band,
                        x,
                        bar_y,
                        &said,
                        band.right().saturating_sub(x),
                        looks.muted,
                    );
                    if skin.bp >= Breakpoint::Md && layout != Layout::Words {
                        let keys = if multi {
                            "]c [c ]f [f hjkl z s ⏎"
                        } else {
                            "]c [c hjkl z s i ⏎"
                        };
                        let kx = band.right().saturating_sub(width(keys).get() + 2);
                        keys_line(buf, band, (kx, bar_y), keys, &skin);
                    }
                }
            }
            let typing = k.search.typing;
            drop(k);
            let ctl = Ctl {
                kept,
                compared,
                bump,
                emit,
                layout: base,
                on_copy: p.on_copy.clone(),
                page: usize::from(rows_h),
            };
            let keys = ctl.clone();
            leaf(painted)
                .focusable(true)
                .typing(typing)
                .on_key(move |key: &KeyEvent| keys.key(key))
                .on_mouse(move |mouse: &MouseEvent| ctl.mouse(mouse))
        }
    }

    /// The words marked in row `r` of hunk `h`: found once, when it's
    /// first drawn, against the line it became or came from.
    #[allow(clippy::too_many_arguments)]
    fn word_marks(
        marks: &mut HashMap<(usize, usize), Vec<(usize, usize)>>,
        partner: &HashMap<(usize, usize), usize>,
        file: &FileDiff,
        h: usize,
        r: usize,
        words: bool,
        ignore: bool,
    ) -> Vec<(usize, usize)> {
        if !words {
            return Vec::new();
        }
        if let Some(found) = marks.get(&(h, r)) {
            return found.clone();
        }
        let hunk = &file.hunks[h];
        let Some(other) = partner.get(&(h, r)) else {
            return Vec::new();
        };
        let (old_r, new_r) = if hunk.rows[r].op == Op::Del {
            (r, *other)
        } else {
            (*other, r)
        };
        let (old, new) = diff::words(&hunk.rows[old_r].text, &hunk.rows[new_r].text, ignore);
        marks.insert((h, old_r), old);
        marks.insert((h, new_r), new);
        marks.get(&(h, r)).cloned().unwrap_or_default()
    }
}
