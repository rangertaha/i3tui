//! The explorer: the files under a directory as a tree, as snacks.nvim's
//! (a floating box, the filter on its first line, guides and line
//! numbers relative to the row on). A file picked opens a list of what
//! to insert (its name, its path from here, from home, as a URI...), and
//! that is typed into the pane it was opened from.
//!
//! Keys: j / k (↓ / ↑) move, l / Enter open a folder (or a file's list;
//! a folder the filter found is gone into), h closes one or goes to its
//! folder, - goes up a directory, g / G the first and last, / filters
//! (typing, Enter or Esc back to the list; Backspace with nothing left
//! does nothing), Ctrl+r reads the disk again, Esc or q leaves.
//!
//! The disk is read once: each folder's listing when first shown, and
//! the files a filter searches when it is first typed; a filter that
//! only grows searches what the last one found. It is read on threads of
//! its own, waited for a moment ([`GRACE`]) and no longer: a folder on a
//! slow or hung mount leaves every pane and client as they were, its rows
//! coming as it answers, "reading…" until then.

use super::Canvas;
use super::finder::{FinderRow, FinderView, Said};
use super::hosted::Hosted;
use super::telescope::Order;
use i3tui_theme::Variant;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ratatui::layout::{Position, Rect};

use super::{Flow, Overlay, Query, fuzzy};
use crate::app::App;
use crate::keys::{Chord, Key};
use crate::layout::{self, Screen};
use crate::manager::Manager;
use crate::paths;
use crate::theme::Theme;
use crate::tree::PaneId;
use i3tui_core::selection::Selection;

/// The most entries a folder shows, and a filter searches.
const MOST: usize = 5000;
/// How deep a filter searches.
const DEEP: usize = 8;
/// Folders a filter does not go into.
const SKIPPED: [&str; 3] = [".git", "node_modules", "target"];
/// How long a read just asked for is waited for: a disk that answers at
/// once shows at once, with no "reading…" between.
const GRACE: Duration = Duration::from_millis(50);

/// A row of the tree.
#[derive(Debug, Clone)]
struct Node {
    path: PathBuf,
    dir: bool,
    depth: usize,
    /// Whether it is its folder's last: `└─` rather than `├─`.
    last: bool,
    /// For each folder above it, whether that one was its folder's last:
    /// a blank rather than `│`.
    above: Vec<bool>,
    /// In a filter, the letters matched (of its path from the root).
    hits: Vec<usize>,
}

/// What can be inserted of a file.
const FORMS: [&str; 7] = [
    "BASENAME",
    "EXTENSION",
    "FILENAME",
    "PATH",
    "PATH (CWD)",
    "PATH (HOME)",
    "URI",
];

/// A folder's entries as read.
type Listing = Rc<[paths::Entry]>;

/// Everything a filter searches under a root: each path from it, the
/// path, whether a folder.
type Index = Vec<(String, PathBuf, bool)>;

/// What a thread read, by the read of the disk it was asked in: one
/// from before a `Ctrl+r` is dropped.
enum Read {
    Listing(u64, PathBuf, Vec<paths::Entry>),
    Index(u64, PathBuf, Index),
}

/// The reads of the disk asked for, and those come.
struct Reading {
    sent: mpsc::Sender<Read>,
    came: mpsc::Receiver<Read>,
    /// Come, not yet taken in.
    arrived: Vec<Read>,
    /// The folders asked for, not yet come.
    asked: HashSet<PathBuf>,
    /// The index asked for, not yet come.
    index_asked: bool,
    /// Asked for since the last wait.
    fresh: bool,
    /// Which read of the disk: one more at each `Ctrl+r`.
    read: u64,
}

impl Reading {
    fn new() -> Self {
        let (sent, came) = mpsc::channel();
        Self {
            sent,
            came,
            arrived: Vec::new(),
            asked: HashSet::new(),
            index_asked: false,
            fresh: false,
            read: 0,
        }
    }

    /// Asks for `dir`'s entries, once until they come.
    fn ask(&mut self, dir: &Path) {
        if self.asked.contains(dir) {
            return;
        }
        let (read, of) = (self.read, dir.to_path_buf());
        if self.start(move || Read::Listing(read, of.clone(), Explorer::entries(&of))) {
            self.asked.insert(dir.to_path_buf());
        }
    }

    /// Asks for the index of `root`, once until it comes.
    fn ask_index(&mut self, root: &Path) {
        if self.index_asked {
            return;
        }
        let (read, of) = (self.read, root.to_path_buf());
        self.index_asked =
            self.start(move || Read::Index(read, of.clone(), Explorer::read_index(&of)));
    }

    /// `work` on a thread of its own; whether one started.
    fn start(&mut self, work: impl FnOnce() -> Read + Send + 'static) -> bool {
        let sent = self.sent.clone();
        let started = std::thread::Builder::new()
            .name("explorer".to_owned())
            .spawn(move || {
                // The explorer gone: no one to tell.
                let _ = sent.send(work());
            })
            .is_ok();
        self.fresh |= started;
        started
    }

    /// What came since, kept until taken in.
    fn poll(&mut self) {
        while let Ok(read) = self.came.try_recv() {
            self.arrived.push(read);
        }
    }

    /// As [`Self::poll`], waiting until `until` at most for one to come.
    fn wait(&mut self, until: Instant) {
        self.poll();
        if self.arrived.is_empty()
            && let Ok(read) = self
                .came
                .recv_timeout(until.saturating_duration_since(Instant::now()))
        {
            self.arrived.push(read);
        }
    }

    /// Whether anything asked for has yet to come.
    fn waiting(&self) -> bool {
        self.index_asked || !self.asked.is_empty()
    }
}

/// The explorer.
pub(crate) struct Explorer {
    root: PathBuf,
    /// The pane's directory: what `PATH (CWD)` is from.
    cwd: PathBuf,
    /// The pane a path goes into.
    target: Option<PaneId>,
    open: HashSet<PathBuf>,
    query: Query,
    /// Typing the filter, rather than moving in the list.
    filtering: bool,
    /// The row on, by its path: a reload or a folder opened above it
    /// leaves it on the same file.
    on: Selection<PathBuf>,
    rows: Vec<Node>,
    /// The file whose list of forms is open, and the form on.
    choosing: Option<(PathBuf, usize)>,
    /// How many a filter searched: what it found is of these.
    searched: usize,
    /// Each folder's entries, as read.
    listings: RefCell<HashMap<PathBuf, Listing>>,
    /// Everything a filter searches under the root, read at the first
    /// filter.
    index: Option<Index>,
    /// The disk's reads, on threads of their own.
    reading: RefCell<Reading>,
    /// The last filter, and the places in the index it found.
    last: Option<(String, Vec<usize>)>,
    /// The list's keys, as every list's (`gg`, `Ctrl+d`, `PageDown`).
    nav: super::NavKeys,
    /// How many rows a page is: the list's height as last drawn.
    page: usize,
    /// It drawn as components, made at its first draw.
    hosted: Option<Hosted<FinderView, Said>>,
}

impl Explorer {
    /// The explorer at `root`, for pane `target` working in `cwd`.
    pub(crate) fn new(root: PathBuf, cwd: PathBuf, target: Option<PaneId>) -> Self {
        let mut explorer = Self {
            open: HashSet::from([root.clone()]),
            root,
            cwd,
            target,
            query: Query::new("explorer"),
            filtering: false,
            on: Selection::new(),
            rows: Vec::new(),
            choosing: None,
            searched: 0,
            listings: RefCell::new(HashMap::new()),
            index: None,
            reading: RefCell::new(Reading::new()),
            last: None,
            nav: super::NavKeys::default(),
            page: 1,
            hosted: None,
        };
        explorer.refresh();
        explorer
    }

    /// How many rows a page is: the list's height as last drawn.
    fn page(&self) -> usize {
        self.page
    }

    /// The folder's entries, read once: none until they come.
    fn listing(&self, dir: &Path) -> Listing {
        if let Some(kept) = self.listings.borrow().get(dir) {
            return Rc::clone(kept);
        }
        self.reading.borrow_mut().ask(dir);
        Rc::from([])
    }

    /// Takes in what the disk's reads gave since; whether anything came.
    fn take_in(&mut self) -> bool {
        let reading = self.reading.get_mut();
        reading.poll();
        let mut any = false;
        for read in std::mem::take(&mut reading.arrived) {
            match read {
                Read::Listing(read, dir, entries) if read == reading.read => {
                    reading.asked.remove(&dir);
                    self.listings.get_mut().insert(dir, entries.into());
                    any = true;
                }
                // Of the root shown now: not one gone up or into since.
                Read::Index(read, root, index) if read == reading.read && root == self.root => {
                    reading.index_asked = false;
                    self.index = Some(index);
                    self.last = None;
                    any = true;
                }
                _ => {}
            }
        }
        any
    }

    /// The rows made again with what came since, if anything did.
    fn take_read(&mut self) {
        if self.take_in() {
            self.refresh();
        }
    }

    /// Reads the disk again: what is shown stays until it answers, and a
    /// read still under way is dropped.
    fn forget(&mut self) {
        let reading = self.reading.get_mut();
        reading.read += 1;
        reading.asked.clear();
        reading.index_asked = false;
        reading.arrived.clear();
        let listings = self.listings.get_mut();
        let (root, open) = (&self.root, &self.open);
        // A folder not shown is read when it next is.
        listings.retain(|dir, _| dir == root || (open.contains(dir) && dir.starts_with(root)));
        for dir in listings.keys() {
            reading.ask(dir);
        }
        if self.index.is_some() {
            reading.ask_index(&self.root);
        }
    }

    /// The folder's entries, folders first, each by name.
    fn entries(dir: &Path) -> Vec<paths::Entry> {
        let mut entries = paths::listing(dir, MOST).unwrap_or_default();
        entries.sort_by(|a, b| {
            b.folder()
                .cmp(&a.folder())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        entries
    }

    /// The rows again: the tree as it is open, or what the filter finds.
    /// What that asks of the disk is waited for up to [`GRACE`].
    fn refresh(&mut self) {
        self.make_rows();
        let until = Instant::now() + GRACE;
        while self.reading.borrow().fresh && Instant::now() < until {
            self.reading.borrow_mut().wait(until);
            if self.take_in() {
                self.make_rows();
            }
            let mut reading = self.reading.borrow_mut();
            reading.fresh = reading.waiting();
        }
        self.reading.borrow_mut().fresh = false;
    }

    fn make_rows(&mut self) {
        let query = self.query.text().trim().to_owned();
        self.searched = 0;
        self.rows = if query.is_empty() {
            let mut rows = vec![Node {
                path: self.root.clone(),
                dir: true,
                depth: 0,
                last: true,
                above: Vec::new(),
                hits: Vec::new(),
            }];
            self.walk(&self.root.clone(), 1, &[], &mut rows);
            rows
        } else {
            self.found(&query)
        };
        let rows = &self.rows;
        self.on
            .resolve(rows.len(), |at| rows.get(at).map(|node| &node.path));
    }

    /// On the row at `at`.
    fn go(&mut self, at: usize) {
        let rows = &self.rows;
        self.on
            .select(at, rows.len(), |at| rows.get(at).map(|node| &node.path));
    }

    fn walk(&self, dir: &Path, depth: usize, above: &[bool], rows: &mut Vec<Node>) {
        let entries = self.listing(dir);
        let count = entries.len();
        for (at, entry) in entries.iter().enumerate() {
            let (path, is_dir) = (entry.path.clone(), entry.folder());
            let last = at + 1 == count;
            let open = is_dir && self.open.contains(&path);
            rows.push(Node {
                path: path.clone(),
                dir: is_dir,
                depth,
                last,
                above: above.to_vec(),
                hits: Vec::new(),
            });
            if open {
                let mut deeper = above.to_vec();
                deeper.push(last);
                self.walk(&path, depth + 1, &deeper, rows);
            }
        }
    }

    /// The files and folders under the root whose path from it matches
    /// `query`, the best first.
    fn found(&mut self, query: &str) -> Vec<Node> {
        let Some(index) = self.index.take() else {
            self.reading.borrow_mut().ask_index(&self.root);
            return Vec::new();
        };
        self.searched = index.len();
        // A filter that only grew finds a part of what the last one did;
        // not one that excludes (`!`), offers either (`|`) or anchors an
        // end (`$`), where typing more can find more.
        let narrows = |was: &str| query.starts_with(was) && !query.contains(['!', '|', '$']);
        let among: Vec<(usize, &str)> = match &self.last {
            Some((was, places)) if narrows(was) => places
                .iter()
                .map(|at| (*at, index[*at].0.as_str()))
                .collect(),
            _ => index
                .iter()
                .enumerate()
                .map(|(at, (text, _, _))| (at, text.as_str()))
                .collect(),
        };
        let found = fuzzy::filter(query, among, |(_, text)| text);
        self.last = Some((
            query.to_owned(),
            found.iter().map(|((at, _), _)| *at).collect(),
        ));
        let rows = found
            .into_iter()
            .map(|((at, _), matched)| Node {
                path: index[at].1.clone(),
                dir: index[at].2,
                depth: 0,
                last: false,
                above: Vec::new(),
                hits: matched.hits,
            })
            .collect();
        self.index = Some(index);
        rows
    }

    /// The files and folders a filter searches under `root`: breadth
    /// first, so that what is nearest the root is kept when there are
    /// more than [`MOST`].
    fn read_index(root: &Path) -> Index {
        let mut all = Vec::new();
        let mut queue = VecDeque::from([(root.to_path_buf(), 0)]);
        'reading: while let Some((dir, depth)) = queue.pop_front() {
            for entry in Self::entries(&dir) {
                if all.len() >= MOST {
                    break 'reading;
                }
                let skipped = SKIPPED.contains(&entry.name.as_str());
                let folder = entry.folder();
                if entry.walked() && depth < DEEP && !skipped {
                    queue.push_back((entry.path.clone(), depth + 1));
                }
                all.push((relative(root, &entry.path), entry.path, folder));
            }
        }
        all
    }

    /// `path` from the root, as drawn: a control character in a name is
    /// taken out, as [`paths::shown`] takes it out of one.
    fn relative(&self, path: &Path) -> String {
        relative(&self.root, path)
    }

    /// `root` the folder shown, the first row on.
    fn go_into(&mut self, root: PathBuf) {
        self.open.insert(root.clone());
        self.root = root;
        self.on.clear();
        self.index = None;
        // An index still being read is the old root's, dropped as it
        // comes: the new one's is asked for.
        self.reading.borrow_mut().index_asked = false;
        self.last = None;
        self.refresh();
    }

    /// Form `form` (of [`FORMS`]) of `path`, as typed for a shell.
    fn form(&self, path: &Path, form: usize) -> String {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let text = match form {
            0 => path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned()),
            // None (a Makefile's): none, never the path.
            1 => Some(
                path.extension()
                    .map(|ext| ext.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
            2 => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned()),
            4 => path
                .strip_prefix(&self.cwd)
                .ok()
                .map(|rel| rel.display().to_string()),
            5 => home
                .as_ref()
                .and_then(|home| path.strip_prefix(home).ok())
                .map(|rel| format!("~/{}", rel.display())),
            6 => Some(file_uri(path)),
            _ => None,
        }
        .unwrap_or_else(|| path.display().to_string());
        quoted(&text, form == 5)
    }

    /// The row on, for a key that acts on it.
    fn row(&self) -> Option<Node> {
        self.rows.get(self.on.index()).cloned()
    }

    /// The forms' list's keys.
    fn choose_key(&mut self, chord: Chord) -> Flow {
        let Some((path, on)) = self.choosing.clone() else {
            return Flow::Stay;
        };
        let pick = |at: usize| match self.target {
            Some(pane) => Flow::Paste(pane, self.form(&path, at)),
            None => Flow::Close,
        };
        match chord.key {
            Key::Esc | Key::Char('q' | 'h') | Key::Left => self.choosing = None,
            Key::Char(c @ '1'..='7') => return pick(usize::from(c as u8 - b'1')),
            Key::Enter | Key::Char('l') => return pick(on),
            // Moved as every list moves (j k, the arrows, Ctrl+n Ctrl+p,
            // Home End, the pages).
            _ => {
                if let Some(to) = super::NavKeys::default()
                    .read(chord, false)
                    .and_then(|nav| nav.moved(on, FORMS.len(), FORMS.len()))
                {
                    self.choosing = Some((path, to));
                }
            }
        }
        Flow::Stay
    }

    /// `node`, row `index`, as the finder shows it: its number from the
    /// row on (vim's relativenumber), its guides, its mark and its name,
    /// a folder in the accent.
    fn finder_row(&self, node: &Node, index: usize) -> FinderRow {
        let filtered = !self.query.text().trim().is_empty();
        let mut lead = format!("{:>3} ", index.abs_diff(self.on.index())); // ascii: a number
        if !filtered && node.depth > 0 {
            for was_last in &node.above {
                lead.push_str(if *was_last { "  " } else { "│ " });
            }
            lead.push_str(if node.last { "└─" } else { "├─" });
        }
        lead.push_str(match (node.dir, self.open.contains(&node.path)) {
            (true, true) => "▾ ",
            (true, false) => "▸ ",
            (false, _) => "  ",
        });
        let name = if filtered {
            self.relative(&node.path)
        } else {
            // The root's own name, as snacks shows it.
            paths::name_of(&node.path)
        };
        let shift = lead.chars().count(); // not drawn: hits count characters
        FinderRow {
            text: format!("{lead}{name}"),
            hits: node.hits.iter().map(|at| at + shift).collect(),
            detail: String::new(),
            chip: None,
            variant: node.dir.then_some(Variant::Primary),
        }
    }

    /// The view: the forms of the file being chosen, or the tree.
    fn view(&self) -> FinderView {
        if let Some((path, on)) = &self.choosing {
            let rows: Vec<FinderRow> = FORMS
                .iter()
                .enumerate()
                .map(|(at, name)| FinderRow {
                    // The whole path matters: in the text, never cut at
                    // half the row as a detail is.
                    text: format!("{}. {name}: {}", at + 1, self.form(path, at)),
                    hits: Vec::new(),
                    detail: String::new(),
                    chip: None,
                    variant: None,
                })
                .collect();
            return FinderView {
                title: "Insert into the terminal".to_owned(),
                hint: format!("{} · 1-7 or Enter inserts · Esc", paths::name_of(path)),
                query: String::new(),
                cursor: 0,
                total: rows.len(),
                rows,
                on: *on,
                tabs: Vec::new(),
                tab: 0,
                preview: None,
                order: Order::Down,
                foot: None,
            };
        }
        let total = if self.searched == 0 {
            self.rows.len()
        } else {
            self.searched
        };
        FinderView {
            title: "Explorer".to_owned(),
            hint: if self.reading.borrow().waiting() {
                "reading… · - goes up · Esc".to_owned()
            } else {
                "/ filters · l opens · h closes · - goes up · Esc".to_owned()
            },
            query: self.query.text().to_owned(),
            cursor: i3tui_text::cells::width(self.query.split().0).count(),
            rows: self
                .rows
                .iter()
                .enumerate()
                .map(|(index, node)| self.finder_row(node, index))
                .collect(),
            on: self.on.index(),
            total,
            tabs: Vec::new(),
            tab: 0,
            preview: None,
            order: Order::Down,
            foot: None,
        }
    }
}

/// `path` from `root`, as drawn: a control character in a name is taken
/// out, as [`paths::shown`] takes it out of one.
fn relative(root: &Path, path: &Path) -> String {
    let text = path.strip_prefix(root).map_or_else(
        |_| path.display().to_string(),
        |rel| rel.display().to_string(),
    );
    crate::text::printable(&text).into_owned()
}

/// `path` as a `file://` URI: its bytes percent-encoded but for those
/// a path in a URI holds as they are (RFC 3986's unreserved, and `/`).
fn file_uri(path: &Path) -> String {
    use std::fmt::Write as _;
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(byte) {
            uri.push(char::from(*byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

/// `text` as a shell takes it: in single quotes when it has anything a
/// shell reads (a `~/` kept outside them when `home`).
fn quoted(text: &str, home: bool) -> String {
    let plain = |c: char| c.is_alphanumeric() || "/._-+:@%,=~".contains(c);
    // A name's own `~` is no home folder, and zsh reads `=ls` as a program.
    let read = !home && text.starts_with(['~', '=']);
    if !read && text.chars().all(plain) {
        return text.to_owned();
    }
    let (lead, rest) = if home && text.starts_with("~/") {
        ("~/", &text[2..])
    } else {
        ("", text)
    };
    format!("{lead}'{}'", rest.replace('\'', r"'\''"))
}

impl<A: App> Overlay<A> for Explorer {
    fn line_state(&self, manager: &Manager<A>) -> Option<super::typed::LineState> {
        Some(self.query.state(manager))
    }

    fn kind(&self) -> &'static str {
        "explorer"
    }

    fn pane(&self) -> Option<PaneId> {
        None
    }

    /// Only while the filter is typed: in the list, a character is a key
    /// that does something.
    fn takes_paste(&self) -> bool {
        self.filtering && self.choosing.is_none()
    }

    fn closes_with(&self) -> Option<PaneId> {
        self.target
    }

    fn key(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        self.take_read();
        if self.choosing.is_some() {
            return self.choose_key(chord);
        }
        if self.filtering {
            match chord.key {
                Key::Enter => {
                    self.query.remember(manager);
                    self.filtering = false;
                }
                Key::Esc => self.filtering = false,
                // Nothing left to take back: nothing done, so a key held
                // down never climbs out of the folder.
                Key::Backspace if self.query.is_empty() => {}
                _ => {
                    if let Some(on) = super::typing_nav(chord)
                        .and_then(|nav| nav.moved(self.on.index(), self.rows.len(), self.page()))
                    {
                        self.go(on);
                    } else if self.query.edit(chord, manager) {
                        self.on.clear();
                        self.refresh();
                    }
                }
            }
            return Flow::Stay;
        }
        if let Some(on) = self
            .nav
            .read(chord, false)
            .and_then(|nav| nav.moved(self.on.index(), self.rows.len(), self.page()))
        {
            self.go(on);
            return Flow::Stay;
        }
        match (chord.key, chord.ctrl) {
            (Key::Esc | Key::Char('q'), _) => {
                if self.query.is_empty() {
                    return Flow::Close;
                }
                // A filter first: Esc goes back to the tree.
                self.query.clear();
                self.refresh();
            }
            (Key::Char('/'), false) => self.filtering = true,
            (Key::Char('r'), true) => {
                self.forget();
                self.refresh();
            }
            (Key::Char('-') | Key::Backspace, false) => {
                if let Some(up) = self.root.parent().map(Path::to_path_buf) {
                    self.go_into(up);
                }
            }
            // Enter on no row (a filter that finds nothing): closed, as
            // every finder closes on it. Not while it may yet find one.
            (Key::Enter, false) if self.row().is_none() => {
                if !self.reading.borrow().waiting() {
                    return Flow::Close;
                }
            }
            (Key::Char('l') | Key::Right | Key::Enter, false) => {
                if let Some(row) = self.row() {
                    if row.dir && !self.query.is_empty() {
                        // A folder the filter found: gone into, the
                        // filter cleared.
                        self.query.clear();
                        self.go_into(row.path);
                    } else if row.dir && row.path != self.root {
                        self.open.insert(row.path.clone());
                        self.refresh();
                    } else if !row.dir {
                        self.choosing = Some((row.path, 3));
                    }
                }
            }
            (Key::Char('h') | Key::Left, false) => {
                if let Some(row) = self.row() {
                    if row.dir && self.open.contains(&row.path) && row.path != self.root {
                        self.open.remove(&row.path);
                        self.refresh();
                    } else if let Some(parent) = row.path.parent() {
                        // To its folder's row.
                        if let Some(at) = self.rows.iter().position(|node| node.path == parent) {
                            self.go(at);
                        }
                    }
                }
            }
            _ => {}
        }
        Flow::Stay
    }

    fn draw(
        &mut self,
        manager: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        self.take_read();
        let area = buf.place(layout::floating(screen.whole()));
        // The results' rows: less the prompt and the two frames.
        self.page = usize::from(area.height.saturating_sub(3 + 2)).max(1);
        let view = self.view();
        let smooth = manager.smooth();
        let hosted = match &mut self.hosted {
            Some(hosted) => {
                hosted.set(view);
                hosted
            }
            None => self
                .hosted
                .insert(Hosted::new(FinderView::tree, view).filled()),
        };
        hosted.draw(area, theme, smooth, buf);
        let cursor = hosted
            .cursor()
            .filter(|_| self.filtering && self.choosing.is_none())?;
        buf.typing(Rect::new(area.x, cursor.y, area.width, 1));
        Some(cursor)
    }

    fn chip(&self) -> &'static str {
        "EXPLORE"
    }

    /// A read of the disk came: drawn again with it.
    fn stale(&self) -> bool {
        let mut reading = self.reading.borrow_mut();
        reading.poll();
        !reading.arrived.is_empty()
    }

    /// A click on a row opens it, as Enter on it, and on a form picks
    /// it; the wheel moves the row on; a click outside is Esc, as in
    /// every finder.
    fn mouse(
        &mut self,
        mouse: ratatui::crossterm::event::MouseEvent,
        manager: &mut Manager<A>,
    ) -> Option<Flow> {
        use ratatui::crossterm::event::{MouseButton, MouseEventKind};
        self.take_read();
        let choosing = self.choosing.is_some();
        let said = self.hosted.as_mut().and_then(|hosted| hosted.mouse(mouse));
        let Some(said) = said else {
            return Some(match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) if choosing => {
                    self.choose_key(Chord::plain(Key::Esc))
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    self.key(Chord::plain(Key::Esc), manager)
                }
                _ => Flow::Stay,
            });
        };
        for said in said {
            match said {
                // A form picked as its number picks it.
                Said::Pick(form) if choosing => {
                    return Some(match u8::try_from(form) {
                        Ok(form) if usize::from(form) < FORMS.len() => {
                            self.choose_key(Chord::plain(Key::Char(char::from(b'1' + form))))
                        }
                        _ => Flow::Stay,
                    });
                }
                Said::On(form) if choosing => {
                    if let Some((_, on)) = self.choosing.as_mut() {
                        *on = form.min(FORMS.len() - 1);
                    }
                }
                Said::Pick(row) => {
                    self.go(row);
                    // Opened as Enter in the list opens it, the filter kept.
                    if self.filtering {
                        self.query.remember(manager);
                        self.filtering = false;
                    }
                    return Some(self.key(Chord::plain(Key::Enter), manager));
                }
                Said::On(row) => self.go(row),
                Said::Tab(_) => {}
            }
        }
        Some(Flow::Stay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Takes in every read asked for.
    fn read_all(explorer: &mut Explorer) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while explorer.reading.borrow().waiting() {
            assert!(Instant::now() < deadline, "the disk never answered");
            std::thread::sleep(Duration::from_millis(1));
            explorer.take_read();
        }
    }

    #[test]
    fn a_path_is_quoted_only_when_a_shell_would_read_it() {
        assert_eq!(quoted("src/main.rs", false), "src/main.rs");
        assert_eq!(quoted("my notes.txt", false), "'my notes.txt'");
        assert_eq!(quoted("it's", false), r"'it'\''s'");
        assert_eq!(quoted("~/my dir/a", true), "~/'my dir/a'");
        assert_eq!(quoted("~/a", true), "~/a");
        assert_eq!(quoted("~/note", false), "'~/note'", "a folder named ~");
    }

    #[test]
    fn a_file_of_no_extension_has_none_never_its_path() {
        let root = PathBuf::from("/work");
        let explorer = Explorer::new(root.clone(), root.clone(), None);
        assert_eq!(explorer.form(&root.join("Makefile"), 1), "");
        assert_eq!(explorer.form(&root.join("main.rs"), 1), "rs");
    }

    #[test]
    fn the_disk_is_read_once_until_ctrl_r_and_a_growing_filter_narrows() {
        let Ok(dir) = tempfile::tempdir() else {
            return;
        };
        let root = dir.path().to_path_buf();
        let touch = |name: &str| {
            let path = root.join(name);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, "");
        };
        touch("src/main.rs");
        touch("src/lib.rs");
        touch("README.md");
        let mut explorer = Explorer::new(root.clone(), root.clone(), None);
        let names = |explorer: &mut Explorer, query: &str| -> Vec<String> {
            explorer.found(query);
            read_all(explorer);
            explorer
                .found(query)
                .iter()
                // As written here: Windows shows its own separator.
                .map(|node| explorer.relative(&node.path).replace('\\', "/"))
                .collect()
        };
        assert_eq!(names(&mut explorer, "rs").len(), 2);
        assert_eq!(names(&mut explorer, "rs mai"), ["src/main.rs"]);
        // A file made since is not seen until the disk is read again.
        touch("src/new.rs");
        assert_eq!(names(&mut explorer, "rs").len(), 2);
        explorer.forget();
        read_all(&mut explorer);
        assert_eq!(names(&mut explorer, "rs").len(), 3);
    }

    /// `-` while the index of the folder below is still being read: the
    /// filter searches the new root, never the old one's index.
    #[test]
    fn going_up_while_the_index_is_read_searches_the_new_root() {
        let Ok(dir) = tempfile::tempdir() else {
            return;
        };
        let root = dir.path().to_path_buf();
        let sub = root.join("sub");
        let _ = std::fs::create_dir_all(&sub);
        let _ = std::fs::write(sub.join("a.rs"), "");
        let _ = std::fs::write(root.join("b.rs"), "");
        let mut explorer = Explorer::new(sub.clone(), sub, None);
        // The index of sub asked for, not yet taken in.
        assert!(explorer.found("rs").is_empty());
        explorer.go_into(root);
        read_all(&mut explorer);
        explorer.found("rs");
        read_all(&mut explorer);
        let mut names: Vec<String> = explorer
            .found("rs")
            .iter()
            .map(|node| explorer.relative(&node.path).replace('\\', "/"))
            .collect();
        names.sort();
        assert_eq!(names, ["b.rs", "sub/a.rs"]);
    }

    /// A folder that never answers (a hung mount): a key is held up a
    /// moment, once, and Enter doesn't close what is still reading.
    #[test]
    fn a_folder_that_never_answers_holds_nothing_up() {
        let Ok(dir) = tempfile::tempdir() else {
            return;
        };
        let root = dir.path().to_path_buf();
        let mut explorer = Explorer::new(root.clone(), root.clone(), None);
        read_all(&mut explorer);
        // Asked for, and no thread to answer.
        explorer.listings.borrow_mut().clear();
        explorer.reading.borrow_mut().asked.insert(root);
        let began = Instant::now();
        explorer.refresh();
        assert!(began.elapsed() < Duration::from_secs(5));
        assert!(explorer.reading.borrow().waiting());
        assert!(explorer.view().hint.contains("reading"));
        assert_eq!(explorer.rows.len(), 1, "the root's own row");
    }
}
