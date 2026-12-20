//! What changed between two texts: lines compared with Myers' diff,
//! grouped into hunks with a few unchanged lines around each change, and
//! the words that differ inside a changed line. A unified diff, from
//! `git diff` or a review tool, is read back into the same hunks.
//!
//! A diff holds only its hunks' lines: the unchanged runs between hunks
//! are counts, never copies.
//!
//! ```
//! use i3tui_content::diff::{Compared, Op};
//!
//! let diff = Compared::unified("--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n a\n-b\n+c\n");
//! let hunk = &diff.files[0].hunks[0];
//! assert_eq!(hunk.rows[1].op, Op::Del);
//! assert_eq!((hunk.adds, hunk.dels), (1, 1));
//! ```

use std::collections::HashMap;

/// The most edits compared exactly. Past it, what's left in the middle
/// is shown as removed then added, so a diff of two unrelated texts
/// still comes back at once. The search holds two rows of this many
/// diagonals, never one for each round.
const MOST_EDITS: usize = 2048;

/// The longest line whose words are compared, in bytes.
pub const LONGEST_WORDS: usize = 2000;

/// What a line in a hunk is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    /// The same on both sides.
    Same,
    /// Only in the old text.
    Del,
    /// Only in the new text.
    Add,
}

impl Op {
    /// Its sign, as a unified diff writes it.
    #[must_use]
    pub const fn sign(self) -> char {
        match self {
            Self::Same => ' ',
            Self::Del => '-',
            Self::Add => '+',
        }
    }
}

/// One line of a hunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What it is.
    pub op: Op,
    /// Its number in the old text, from 1, if it's there.
    pub old: Option<usize>,
    /// Its number in the new text, from 1, if it's there.
    pub new: Option<usize>,
    /// What it says, without its line break.
    pub text: String,
}

/// A run of changed lines with the unchanged ones around them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hunk {
    /// Where it starts in the old text, from 1, and how many lines.
    pub old_start: usize,
    /// How many old lines it covers.
    pub old_len: usize,
    /// Where it starts in the new text, from 1.
    pub new_start: usize,
    /// How many new lines it covers.
    pub new_len: usize,
    /// The function it's in, as the header after `@@` says.
    pub name: String,
    /// Its lines.
    pub rows: Vec<Row>,
    /// Lines added.
    pub adds: usize,
    /// Lines removed.
    pub dels: usize,
}

impl Hunk {
    /// Its header: `@@ -41,8 +41,9 @@`.
    #[must_use]
    pub fn header(&self) -> String {
        format!(
            "@@ -{},{} +{},{} @@",
            self.old_start, self.old_len, self.new_start, self.new_len
        )
    }

    /// The hunk as a patch: its header and its lines, each with its sign.
    #[must_use]
    pub fn patch(&self) -> String {
        let mut out = self.header();
        if !self.name.is_empty() {
            out.push(' ');
            out.push_str(&self.name);
        }
        out.push('\n');
        for row in &self.rows {
            out.push(row.op.sign());
            out.push_str(&row.text);
            out.push('\n');
        }
        out
    }

    fn count(&mut self) {
        self.adds = self.rows.iter().filter(|r| r.op == Op::Add).count();
        self.dels = self.rows.iter().filter(|r| r.op == Op::Del).count();
    }
}

/// What happened to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Status {
    /// It changed.
    #[default]
    Modified,
    /// It's new.
    Added,
    /// It was deleted.
    Deleted,
    /// It moved, and may have changed too.
    Renamed,
}

impl Status {
    /// Its letter: `M`, `A`, `D` or `R`.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::Modified => 'M',
            Self::Added => 'A',
            Self::Deleted => 'D',
            Self::Renamed => 'R',
        }
    }
}

/// One file's changes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileDiff {
    /// Its name before.
    pub old_name: String,
    /// Its name after: the one shown.
    pub new_name: String,
    /// What happened to it.
    pub status: Status,
    /// Its hunks, in order.
    pub hunks: Vec<Hunk>,
    /// Whether it's a binary file, compared as a whole.
    pub binary: bool,
}

impl FileDiff {
    /// Its name as shown: the new one, or the old one when it's gone.
    #[must_use]
    pub fn name(&self) -> &str {
        if self.new_name.is_empty() {
            &self.old_name
        } else {
            &self.new_name
        }
    }

    /// Lines added and removed in it.
    #[must_use]
    pub fn totals(&self) -> (usize, usize) {
        self.hunks
            .iter()
            .fold((0, 0), |(a, d), h| (a + h.adds, d + h.dels))
    }
}

/// A diff of one file or more.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Compared {
    /// Its files, in order.
    pub files: Vec<FileDiff>,
}

impl Compared {
    /// `old` and `new` compared line by line, with `context` unchanged
    /// lines around each change. With `ignore_space`, lines that differ
    /// only in whitespace are the same.
    #[must_use]
    pub fn strings(old: &str, new: &str, context: usize, ignore_space: bool) -> Self {
        let file = FileDiff {
            hunks: hunks(old, new, context, ignore_space),
            ..FileDiff::default()
        };
        Self { files: vec![file] }
    }

    /// A unified diff read back: `git diff`'s files, renames and binary
    /// files included, or a plain `---`, `+++` and `@@` patch.
    #[must_use]
    pub fn unified(text: &str) -> Self {
        read_unified(text)
    }

    /// Lines added and removed in every file.
    #[must_use]
    pub fn totals(&self) -> (usize, usize) {
        self.files.iter().fold((0, 0), |(a, d), f| {
            let (fa, fd) = f.totals();
            (a + fa, d + fd)
        })
    }
}

/// `text`'s lines, without their breaks.
fn lines_of(text: &str) -> Vec<&str> {
    text.lines().collect()
}

/// What a line is compared by: itself, or with `ignore_space`, its words
/// alone.
fn key_of(line: &str, ignore_space: bool) -> String {
    if ignore_space {
        line.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        line.to_owned()
    }
}

/// The edits that make `a` into `b`, each an op: `Same` takes one of
/// each, `Del` one of `a`, `Add` one of `b`. In a run of changes the
/// removed lines come before the added ones, as diff writes them.
fn edits<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Op> {
    let mut ops = Vec::with_capacity(a.len() + b.len());
    let (mut fwd, mut bwd) = (Vec::new(), Vec::new());
    split(a, b, &mut ops, &mut fwd, &mut bwd, true);
    removed_first(&mut ops);
    ops
}

/// Puts each run of changes in diff's order, the removed then the added.
/// Splitting at a crossing can leave an add before a remove, and a
/// replaced line is only paired with its new one when they come in this
/// order. Within a run the order changes nothing that's made.
fn removed_first(ops: &mut [Op]) {
    for run in ops.split_mut(|op| *op == Op::Same) {
        let removed = run.iter().filter(|op| **op == Op::Del).count();
        let (dels, adds) = run.split_at_mut(removed);
        dels.fill(Op::Del);
        adds.fill(Op::Add);
    }
}

/// The edits of `a` into `b` pushed on `ops`: the same start and end
/// taken off, then the middle split where a shortest edit crosses it
/// and each half done the same way. Only the top call is held to
/// [`MOST_EDITS`]: past it the middle is removed then added. Each half
/// has fewer edits than the whole, so the halves always get there.
fn split<T: PartialEq>(
    a: &[T],
    b: &[T],
    ops: &mut Vec<Op>,
    fwd: &mut Vec<isize>,
    bwd: &mut Vec<isize>,
    capped: bool,
) {
    // Most diffs are small changes in big texts.
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (a, b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    ops.extend(std::iter::repeat_n(Op::Same, head));
    let crossing = if a.is_empty() || b.is_empty() {
        None
    } else {
        bisect(a, b, fwd, bwd, capped)
    };
    match crossing {
        // A crossing at either corner would split nothing off.
        Some((x, y)) if x <= a.len() && y <= b.len() && x + y > 0 && x + y < a.len() + b.len() => {
            split(&a[..x], &b[..y], ops, fwd, bwd, false);
            split(&a[x..], &b[y..], ops, fwd, bwd, false);
        }
        _ => {
            ops.extend(std::iter::repeat_n(Op::Del, a.len()));
            ops.extend(std::iter::repeat_n(Op::Add, b.len()));
        }
    }
    ops.extend(std::iter::repeat_n(Op::Same, tail));
}

/// Where a shortest edit of `a` into `b` crosses the middle, searched
/// from both ends at once (Myers' linear-space diff, as diff-match-patch
/// writes it). Only the furthest point on each diagonal is kept, so it
/// holds two rows of the search, never a trace of every round. None
/// when `capped` and they are more than [`MOST_EDITS`] apart, and for
/// two texts with nothing in common.
#[allow(clippy::many_single_char_names)]
fn bisect<T: PartialEq>(
    a: &[T],
    b: &[T],
    fwd: &mut Vec<isize>,
    bwd: &mut Vec<isize>,
    capped: bool,
) -> Option<(usize, usize)> {
    let signed = |n: usize| isize::try_from(n).unwrap_or(isize::MAX);
    let (n, m) = (signed(a.len()), signed(b.len()));
    let mut most = (n + m + 1) / 2;
    if capped {
        most = most.min(signed(MOST_EDITS.div_ceil(2)));
    }
    let offset = most;
    let len = 2 * most + 2;
    // -1 is a diagonal not reached yet.
    fwd.clear();
    fwd.resize(usize::try_from(len).unwrap_or(0), -1);
    bwd.clear();
    bwd.resize(usize::try_from(len).unwrap_or(0), -1);
    let at = |k: isize| usize::try_from(offset + k).unwrap_or(0);
    let index = |i: isize| usize::try_from(i).unwrap_or(0);
    fwd[at(1)] = 0;
    bwd[at(1)] = 0;
    let delta = n - m;
    // An odd difference meets going forward, an even one going back.
    let front = delta % 2 != 0;
    // Diagonals cut off at each end once a path runs off the grid.
    let (mut k1start, mut k1end, mut k2start, mut k2end) = (0, 0, 0, 0);
    for d in 0..most {
        let mut k1 = -d + k1start;
        while k1 <= d - k1end {
            let mut x1 = if k1 == -d || (k1 != d && fwd[at(k1 - 1)] < fwd[at(k1 + 1)]) {
                fwd[at(k1 + 1)]
            } else {
                fwd[at(k1 - 1)] + 1
            };
            let mut y1 = x1 - k1;
            while x1 < n && y1 < m && a[index(x1)] == b[index(y1)] {
                x1 += 1;
                y1 += 1;
            }
            fwd[at(k1)] = x1;
            if x1 > n {
                k1end += 2;
            } else if y1 > m {
                k1start += 2;
            } else if front {
                let k2 = delta - k1;
                if (-offset..len - offset).contains(&k2)
                    && bwd[at(k2)] != -1
                    && x1 >= n - bwd[at(k2)]
                {
                    return Some((index(x1), index(y1)));
                }
            }
            k1 += 2;
        }
        let mut k2 = -d + k2start;
        while k2 <= d - k2end {
            let mut x2 = if k2 == -d || (k2 != d && bwd[at(k2 - 1)] < bwd[at(k2 + 1)]) {
                bwd[at(k2 + 1)]
            } else {
                bwd[at(k2 - 1)] + 1
            };
            let mut y2 = x2 - k2;
            while x2 < n && y2 < m && a[index(n - x2 - 1)] == b[index(m - y2 - 1)] {
                x2 += 1;
                y2 += 1;
            }
            bwd[at(k2)] = x2;
            if x2 > n {
                k2end += 2;
            } else if y2 > m {
                k2start += 2;
            } else if !front {
                let k1 = delta - k2;
                if (-offset..len - offset).contains(&k1) && fwd[at(k1)] != -1 {
                    let x1 = fwd[at(k1)];
                    let y1 = x1 - k1;
                    if x1 >= n - x2 {
                        return Some((index(x1), index(y1)));
                    }
                }
            }
            k2 += 2;
        }
    }
    None
}

/// Whether `line` starts a function or a section, as git's default for
/// a hunk's name has it: a letter, `_` or `$` first.
fn starts_section(line: &str) -> bool {
    line.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
}

/// A section line as a hunk names it: up to its first `(` or `{`.
fn section_name(line: &str) -> String {
    let end = line.find(['(', '{']).unwrap_or(line.len());
    // Printable, as a patch read back makes it.
    let name = crate::text::printable(line[..end].trim_end());
    i3tui_text::cells::CellStr::new(&name)
        .cut(i3tui_text::cells::Cells::new(60))
        .as_str()
        .to_owned()
}

/// The name of the hunk starting at old line `start` (from 0): the last
/// section line before it.
fn hunk_name(old: &[&str], start: usize) -> String {
    old[..start.min(old.len())]
        .iter()
        .rev()
        .find(|line| starts_section(line))
        .map(|line| section_name(line))
        .unwrap_or_default()
}

/// `old` and `new`'s hunks, `context` lines around each change.
#[allow(clippy::many_single_char_names)]
fn hunks(old: &str, new: &str, context: usize, ignore_space: bool) -> Vec<Hunk> {
    let (a, b) = (lines_of(old), lines_of(new));
    // Lines as numbers, so comparing them is cheap.
    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut id = |line: &str| {
        let next = ids.len();
        *ids.entry(key_of(line, ignore_space)).or_insert(next)
    };
    let ai: Vec<usize> = a.iter().map(|l| id(l)).collect();
    let bi: Vec<usize> = b.iter().map(|l| id(l)).collect();
    let ops = edits(&ai, &bi);
    // Each op with the old and new line it's at, from 0.
    let mut placed = Vec::with_capacity(ops.len());
    let (mut x, mut y) = (0, 0);
    for op in ops {
        placed.push((op, x, y));
        match op {
            Op::Same => {
                x += 1;
                y += 1;
            }
            Op::Del => x += 1,
            Op::Add => y += 1,
        }
    }
    let changed: Vec<usize> = placed
        .iter()
        .enumerate()
        .filter(|(_, (op, _, _))| *op != Op::Same)
        .map(|(i, _)| i)
        .collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < changed.len() {
        let first = changed[i];
        let mut last = first;
        // Any context is taken: one past the text is all of it.
        let joined = context.saturating_mul(2).saturating_add(1);
        while i + 1 < changed.len() && changed[i + 1] <= last.saturating_add(joined) {
            i += 1;
            last = changed[i];
        }
        i += 1;
        let from = first.saturating_sub(context);
        let to = last
            .saturating_add(context)
            .saturating_add(1)
            .min(placed.len());
        let (_, ox, oy) = placed[from];
        let mut hunk = Hunk {
            old_start: ox + 1,
            new_start: oy + 1,
            name: hunk_name(&a, ox),
            ..Hunk::default()
        };
        for &(op, x, y) in &placed[from..to] {
            let (old_no, new_no, text) = match op {
                Op::Same => (Some(x + 1), Some(y + 1), b[y]),
                Op::Del => (Some(x + 1), None, a[x]),
                Op::Add => (None, Some(y + 1), b[y]),
            };
            hunk.old_len += usize::from(old_no.is_some());
            hunk.new_len += usize::from(new_no.is_some());
            hunk.rows.push(Row {
                op,
                old: old_no,
                new: new_no,
                text: text.to_owned(),
            });
        }
        // An empty side starts at the line before, as diff writes it.
        if hunk.old_len == 0 {
            hunk.old_start -= 1;
        }
        if hunk.new_len == 0 {
            hunk.new_start -= 1;
        }
        hunk.count();
        out.push(hunk);
    }
    out
}

/// A word's kind, so a run is one word.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Word,
    Space,
    Mark,
}

fn class(c: char) -> Class {
    if c.is_alphanumeric() || c == '_' {
        Class::Word
    } else if c.is_whitespace() {
        Class::Space
    } else {
        Class::Mark
    }
}

/// `line` cut into words: runs of letters and digits, runs of spaces,
/// and each mark alone. Each is its byte range.
fn words_of(line: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    let mut last = Class::Mark;
    for (at, c) in line.char_indices() {
        let k = class(c);
        match start {
            Some(s) if k == last && k != Class::Mark => {
                let _ = s;
            }
            Some(s) => {
                out.push((s, at));
                start = Some(at);
            }
            None => start = Some(at),
        }
        last = k;
    }
    if let Some(s) = start {
        out.push((s, line.len()));
    }
    out
}

/// Byte ranges in a line, each start and end.
pub type Marks = Vec<(usize, usize)>;

/// The byte ranges of `old` and of `new` that aren't in the other, word
/// by word. With `ignore_space`, a change of spaces alone isn't marked.
/// Lines longer than [`LONGEST_WORDS`] get no marks.
#[must_use]
pub fn words(old: &str, new: &str, ignore_space: bool) -> (Marks, Marks) {
    if old.len() > LONGEST_WORDS || new.len() > LONGEST_WORDS {
        return (Vec::new(), Vec::new());
    }
    let (wa, wb) = (words_of(old), words_of(new));
    let ta: Vec<&str> = wa.iter().map(|(s, e)| &old[*s..*e]).collect();
    let tb: Vec<&str> = wb.iter().map(|(s, e)| &new[*s..*e]).collect();
    let mut marks = (Vec::new(), Vec::new());
    let (mut x, mut y) = (0, 0);
    let space = |t: &str| t.chars().all(char::is_whitespace);
    for op in edits(&ta, &tb) {
        match op {
            Op::Same => {
                x += 1;
                y += 1;
            }
            Op::Del => {
                if !(ignore_space && space(ta[x])) {
                    join(&mut marks.0, wa[x]);
                }
                x += 1;
            }
            Op::Add => {
                if !(ignore_space && space(tb[y])) {
                    join(&mut marks.1, wb[y]);
                }
                y += 1;
            }
        }
    }
    marks
}

/// Adds `range` to `marks`, joined to the last one when they touch.
fn join(marks: &mut Vec<(usize, usize)>, range: (usize, usize)) {
    match marks.last_mut() {
        Some(last) if last.1 == range.0 => last.1 = range.1,
        _ => marks.push(range),
    }
}

/// A name after `a/` or `b/`, as git writes it, and none for
/// `/dev/null`.
fn side_name(name: &str) -> Option<String> {
    let name = name.split('\t').next().unwrap_or(name).trim_end();
    if name == "/dev/null" {
        return None;
    }
    let name = name
        .strip_prefix("a/")
        .or_else(|| name.strip_prefix("b/"))
        .unwrap_or(name);
    Some(crate::text::printable(name).into_owned())
}

/// `-41,8` or `+41`: where a side starts and how many lines.
fn range_of(part: &str) -> (usize, usize) {
    // Past its sign, whatever character a broken header has there.
    let sign = part.chars().next().map_or(0, char::len_utf8);
    let part = &part[sign..];
    let mut it = part.splitn(2, ',');
    let start = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let len = it.next().map_or(1, |s| s.parse().unwrap_or(0));
    (start, len)
}

#[allow(clippy::too_many_lines)]
fn read_unified(text: &str) -> Compared {
    let mut files: Vec<FileDiff> = Vec::new();
    // The hunk being read: its next old and new numbers, and how many
    // lines of each side it still has.
    let (mut old_no, mut new_no) = (0usize, 0usize);
    let (mut old_left, mut new_left) = (0usize, 0usize);
    // Whether the file last started has had its `---` line.
    let mut named = false;
    for line in text.lines() {
        if old_left > 0 || new_left > 0 {
            let (op, rest) = match line.chars().next() {
                Some('+') => (Op::Add, &line[1..]),
                Some('-') => (Op::Del, &line[1..]),
                Some(' ') => (Op::Same, &line[1..]),
                Some('\\') => continue,
                None => (Op::Same, ""),
                // Not a hunk's line: the hunk ended early.
                _ => {
                    old_left = 0;
                    new_left = 0;
                    (Op::Same, "")
                }
            };
            if old_left > 0 || new_left > 0 {
                let (old, new) = match op {
                    Op::Same => (Some(old_no), Some(new_no)),
                    Op::Del => (Some(old_no), None),
                    Op::Add => (None, Some(new_no)),
                };
                if old.is_some() {
                    old_no = old_no.saturating_add(1);
                    old_left = old_left.saturating_sub(1);
                }
                if new.is_some() {
                    new_no = new_no.saturating_add(1);
                    new_left = new_left.saturating_sub(1);
                }
                if let Some(hunk) = files.last_mut().and_then(|f| f.hunks.last_mut()) {
                    hunk.rows.push(Row {
                        op,
                        old,
                        new,
                        text: rest.to_owned(),
                    });
                }
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let mut parts = rest.splitn(2, " b/");
            let old = parts.next().map_or("", |a| a.trim_start_matches("a/"));
            let new = parts.next().unwrap_or(old);
            files.push(FileDiff {
                old_name: crate::text::printable(old).into_owned(),
                new_name: crate::text::printable(new).into_owned(),
                ..FileDiff::default()
            });
            named = false;
            continue;
        }
        if let Some(name) = line.strip_prefix("--- ") {
            let fresh = files.last().is_some_and(|f| f.hunks.is_empty() && !named);
            if !fresh {
                files.push(FileDiff::default());
            }
            if let Some(file) = files.last_mut() {
                match side_name(name) {
                    Some(n) => file.old_name = n,
                    None => file.status = Status::Added,
                }
            }
            named = true;
            continue;
        }
        let Some(file) = files.last_mut() else {
            continue;
        };
        if let Some(name) = line.strip_prefix("+++ ") {
            if let Some(n) = side_name(name) {
                file.new_name = n;
            } else {
                file.status = Status::Deleted;
                file.new_name.clear();
            }
        } else if line.starts_with("new file mode") {
            file.status = Status::Added;
        } else if line.starts_with("deleted file mode") {
            file.status = Status::Deleted;
        } else if let Some(name) = line.strip_prefix("rename from ") {
            file.old_name = crate::text::printable(name).into_owned();
            file.status = Status::Renamed;
        } else if let Some(name) = line.strip_prefix("rename to ") {
            file.new_name = crate::text::printable(name).into_owned();
            file.status = Status::Renamed;
        } else if line.starts_with("Binary files ") || line.starts_with("GIT binary patch") {
            file.binary = true;
        } else if let Some(rest) = line.strip_prefix("@@ ") {
            let mut parts = rest.splitn(2, " @@");
            let ranges = parts.next().unwrap_or("");
            let name = parts.next().unwrap_or("").trim();
            let mut sides = ranges.split_whitespace();
            let (os, ol) = sides.next().map_or((0, 0), range_of);
            let (ns, nl) = sides.next().map_or((0, 0), range_of);
            file.hunks.push(Hunk {
                old_start: os,
                old_len: ol,
                new_start: ns,
                new_len: nl,
                name: crate::text::printable(name).into_owned(),
                ..Hunk::default()
            });
            // An empty side starts at the line before, as diff writes it.
            old_no = if ol == 0 { os.saturating_add(1) } else { os };
            new_no = if nl == 0 { ns.saturating_add(1) } else { ns };
            old_left = ol;
            new_left = nl;
        }
    }
    for file in &mut files {
        if file.new_name.is_empty() && file.status != Status::Deleted {
            file.new_name.clone_from(&file.old_name);
        }
        // Counted once its lines are all in: a count each line would go
        // over a long hunk once a line.
        file.hunks.iter_mut().for_each(Hunk::count);
    }
    Compared { files }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_of_any_text_or_number_reads_without_a_panic() {
        for text in [
            "@@ é1,2 +ü1 @@\n a\n",
            "@@ -18446744073709551615,2 +18446744073709551615,2 @@\n a\n-b\n+c\n",
            "@@ -18446744073709551615,0 +18446744073709551615,0 @@\n+c\n",
            "@@ - + @@\n",
        ] {
            let _ = Compared::unified(&format!("--- a/x\n+++ b/x\n{text}"));
        }
    }

    #[test]
    fn any_context_is_taken() {
        let diff = Compared::strings("a\nb\n", "a\nc\n", usize::MAX, false);
        assert_eq!(diff.files[0].hunks.len(), 1);
        assert_eq!(diff.files[0].hunks[0].rows.len(), 3);
    }

    #[test]
    fn a_long_hunk_is_counted_once() {
        let mut text = String::from("--- a/x\n+++ b/x\n@@ -1,200000 +1,0 @@\n");
        for _ in 0..200_000 {
            text.push_str("-x\n");
        }
        let started = std::time::Instant::now();
        let diff = Compared::unified(&text);
        assert_eq!(diff.totals(), (0, 200_000));
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    }

    #[test]
    fn a_replaced_line_is_removed_then_added_and_its_words_marked() {
        // The search splits this one with the add before the remove.
        assert_eq!(
            edits(&[0, 0], &[1, 0, 1]),
            [Op::Add, Op::Same, Op::Del, Op::Add]
        );
        let diff = Compared::strings(
            "let a = 1;\nlet b = 2;\n",
            "use x;\nlet a = 1;\nlet c = 2;\n",
            3,
            false,
        );
        let rows = &diff.files[0].hunks[0].rows;
        let ops: Vec<Op> = rows.iter().map(|row| row.op).collect();
        assert_eq!(ops, [Op::Add, Op::Same, Op::Del, Op::Add]);
        // The replaced line's partner is the one after it, so its words are marked.
        assert_eq!(
            words(&rows[2].text, &rows[3].text, false),
            (vec![(4, 5)], vec![(4, 5)])
        );
    }

    /// The fewest edits of `a` into `b`, from the whole table.
    fn fewest(a: &[u8], b: &[u8]) -> usize {
        let mut row = vec![0usize; b.len() + 1];
        for x in a {
            let mut diagonal = 0;
            for (j, y) in b.iter().enumerate() {
                let kept = row[j + 1];
                row[j + 1] = if x == y {
                    diagonal + 1
                } else {
                    row[j + 1].max(row[j])
                };
                diagonal = kept;
            }
        }
        a.len() + b.len() - 2 * row[b.len()]
    }

    proptest::proptest! {
        /// The edits make one into the other, and are as few as can be.
        #[test]
        fn the_edits_are_a_shortest_way_from_one_to_the_other(
            a in proptest::collection::vec(0u8..4, 0..40),
            b in proptest::collection::vec(0u8..4, 0..40),
        ) {
            let ops = edits(&a, &b);
            let (mut x, mut y, mut made) = (0, 0, Vec::new());
            for op in &ops {
                match op {
                    Op::Same => {
                        proptest::prop_assert_eq!(a[x], b[y]);
                        made.push(a[x]);
                        x += 1;
                        y += 1;
                    }
                    Op::Del => x += 1,
                    Op::Add => {
                        made.push(b[y]);
                        y += 1;
                    }
                }
            }
            proptest::prop_assert_eq!((x, y), (a.len(), b.len()));
            proptest::prop_assert_eq!(&made, &b);
            let changed = ops.iter().filter(|op| **op != Op::Same).count();
            proptest::prop_assert_eq!(changed, fewest(&a, &b));
            // No add comes straight before a remove.
            proptest::prop_assert!(!ops.windows(2).any(|pair| pair == [Op::Add, Op::Del]), "{:?}", ops);
        }
        /// A diff's hunks printed as a patch read back as the same hunks.
        #[test]
        fn a_patch_reads_back_as_its_hunks(
            old in proptest::collection::vec("[ab ]{0,3}|f\u{1b}?n [a-z]{1,3}\\(|\u{1b}x", 0..12),
            new in proptest::collection::vec("[ab ]{0,3}|f\u{1b}?n [a-z]{1,3}\\(|\u{1b}x", 0..12),
            context in 0usize..4,
        ) {
            let (old, new) = (old.join("\n"), new.join("\n"));
            let diff = Compared::strings(&old, &new, context, false);
            let mut patch = String::from("--- a/x\n+++ b/x\n");
            for hunk in &diff.files[0].hunks {
                patch.push_str(&hunk.patch());
            }
            let read = Compared::unified(&patch);
            let hunks = read.files.first().map(|file| file.hunks.clone()).unwrap_or_default();
            proptest::prop_assert_eq!(&hunks, &diff.files[0].hunks);
        }

        /// Any text read as a unified diff never panics.
        #[test]
        fn any_text_reads_as_a_diff(text in "(@@ |[-+ ]|diff --git |--- |\\+\\+\\+ |[0-9,é \\n])*") {
            let _ = Compared::unified(&format!("--- a/x\n+++ b/x\n{text}"));
        }
    }
}
