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
//! only grows searches what the last one found.

use super::Canvas;
use crate::manager::Spot;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Position, Rect};
use ratatui::style::Modifier;
use ratatui::text::Span;
use ratatui::widgets::{Block, Widget as _};

use super::{Flow, Overlay, Query, fuzzy};
use crate::app::App;
use crate::keys::{Chord, Key};
use crate::layout::{self, Screen};
use crate::manager::Manager;
use crate::paths;
use crate::text::cells;
use crate::theme::Theme;
use crate::tree::PaneId;
use i3tui_core::selection::Selection;

/// The most entries a folder shows, and a filter searches.
const MOST: usize = 5000;
/// How deep a filter searches.
const DEEP: usize = 8;
/// Folders a filter does not go into.
const SKIPPED: [&str; 3] = [".git", "node_modules", "target"];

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
    /// Everything a filter searches under the root: its path from the
    /// root, the path, whether a folder. Read at the first filter.
    index: Option<Vec<(String, PathBuf, bool)>>,
    /// The last filter, and the places in the index it found.
    last: Option<(String, Vec<usize>)>,
    /// The list's keys, as every list's (`gg`, `Ctrl+d`, `PageDown`).
    nav: super::NavKeys,
    /// Where it was drawn, the list in it and its first row: what a click
    /// picks, and how far a page goes.
    drawn: Option<(Rect, Rect, usize)>,
    /// The first row in sight: it moves only when the cursor would leave
    /// the view.
    top: usize,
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
            last: None,
            nav: super::NavKeys::default(),
            drawn: None,
            top: 0,
        };
        explorer.refresh();
        explorer
    }

    /// How many rows a page is: the list's height as last drawn.
    fn page(&self) -> usize {
        self.drawn
            .map_or(1, |(_, list, _)| usize::from(list.height))
    }

    /// The folder's entries, read once.
    fn listing(&self, dir: &Path) -> Listing {
        if let Some(kept) = self.listings.borrow().get(dir) {
            return Rc::clone(kept);
        }
        let read: Listing = Self::entries(dir).into();
        self.listings
            .borrow_mut()
            .insert(dir.to_path_buf(), Rc::clone(&read));
        read
    }

    /// Forgets what was read: the next rows read the disk again.
    fn forget(&mut self) {
        self.listings.borrow_mut().clear();
        self.index = None;
        self.last = None;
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
    fn refresh(&mut self) {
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
        let index = self.index.take().unwrap_or_else(|| self.read_index());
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

    /// The files and folders a filter searches: breadth first, so that
    /// what is nearest the root is kept when there are more than
    /// [`MOST`].
    fn read_index(&self) -> Vec<(String, PathBuf, bool)> {
        let mut all = Vec::new();
        let mut queue = VecDeque::from([(self.root.clone(), 0)]);
        'reading: while let Some((dir, depth)) = queue.pop_front() {
            for entry in self.listing(&dir).iter() {
                if all.len() >= MOST {
                    break 'reading;
                }
                let skipped = SKIPPED.contains(&entry.name.as_str());
                if entry.walked() && depth < DEEP && !skipped {
                    queue.push_back((entry.path.clone(), depth + 1));
                }
                all.push((
                    self.relative(&entry.path),
                    entry.path.clone(),
                    entry.folder(),
                ));
            }
        }
        all
    }

    /// `path` from the root, as drawn: a control character in a name is
    /// taken out, as [`paths::shown`] takes it out of one.
    fn relative(&self, path: &Path) -> String {
        let text = path.strip_prefix(&self.root).map_or_else(
            |_| path.display().to_string(),
            |rel| rel.display().to_string(),
        );
        crate::text::printable(&text).into_owned()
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

    /// Draws `node`, row `index`, at row `y` of `list`: its number from
    /// the row on, its guides, its mark and its name.
    fn draw_row(
        &self,
        node: &Node,
        index: usize,
        y: u16,
        list: Rect,
        theme: &Theme,
        buf: &mut Buffer,
    ) {
        let on = index == self.on.index();
        let base = if on {
            theme.plain().patch(theme.tabs)
        } else {
            theme.plain()
        };
        buf.set_style(Rect::new(list.x, y, list.width, 1), base);
        // The line's number, from the row on (vim's relativenumber).
        let number = format!("{:>3} ", index.abs_diff(self.on.index())); // ascii: a number
        let number_style = if on {
            base.add_modifier(Modifier::BOLD)
        } else {
            theme.dim()
        };
        crate::text::put(buf, list.x, y, &number, 4, number_style);
        let mut guides = String::new();
        if self.query.text().trim().is_empty() && node.depth > 0 {
            for was_last in &node.above {
                guides.push_str(if *was_last { "  " } else { "│ " });
            }
            guides.push_str(if node.last { "└─" } else { "├─" });
        }
        let name = if self.query.text().trim().is_empty() {
            // The root's own name, as snacks shows it.
            paths::name_of(&node.path)
        } else {
            self.relative(&node.path)
        };
        let mark = match (node.dir, self.open.contains(&node.path)) {
            (true, true) => "▾ ",
            (true, false) => "▸ ",
            (false, _) => "  ",
        };
        let x = list.x + 4;
        let room = list.width.saturating_sub(4);
        crate::text::put(buf, x, y, &guides, usize::from(room), theme.dim());
        let x = x + i3tui_text::cells::width(&guides).get();
        let name_style = if node.dir {
            base.patch(theme.focused).add_modifier(Modifier::BOLD)
        } else {
            base
        };
        // Deep in a narrow box the guides fill the row: the mark is cut
        // at its edge, never drawn on the border.
        let left = usize::from(list.right().saturating_sub(x));
        crate::text::put(buf, x, y, mark, left.min(2), name_style);
        let spans = crate::text::marked(
            &name,
            |at| node.hits.contains(&at),
            name_style.patch(theme.indicator),
            name_style,
        );
        crate::text::put_line(
            buf,
            x + 2,
            y,
            &ratatui::text::Line::from(spans),
            room.saturating_sub(i3tui_text::cells::width(&guides).get() + 2),
        );
    }

    /// Where the forms' list is drawn over the explorer in `area`, its
    /// frame included: what a click on it is read against too.
    fn forms_area(area: Rect) -> Rect {
        let width = area.width.saturating_sub(8).min(100);
        let height = cells(FORMS.len()) + 2;
        Rect::new(
            area.x + (area.width - width) / 2,
            area.y + area.height.saturating_sub(height) / 2,
            width,
            height.min(area.height),
        )
    }

    /// Draws the forms' list over the explorer, in `area`.
    fn draw_choosing(&self, area: Rect, theme: &Theme, buf: &mut Buffer) {
        let Some((path, on)) = &self.choosing else {
            return;
        };
        let inner = framed(
            "Insert into the terminal",
            Self::forms_area(area),
            theme,
            buf,
        );
        for (row, name) in FORMS.iter().enumerate() {
            let y = inner.y + cells(row);
            if y >= inner.y + inner.height {
                break;
            }
            let line = format!(" {}. {name}: {}", row + 1, self.form(path, row));
            let style = if row == *on {
                theme.selected_row()
            } else {
                theme.plain()
            };
            buf.set_style(Rect::new(inner.x, y, inner.width, 1), style);
            crate::text::put(buf, inner.x, y, &line, usize::from(inner.width), style);
        }
    }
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
    if text.chars().all(plain) {
        return text.to_owned();
    }
    let (lead, rest) = if home && text.starts_with("~/") {
        ("~/", &text[2..])
    } else {
        ("", text)
    };
    format!("{lead}'{}'", rest.replace('\'', r"'\''"))
}

/// Clears `area` and draws a box with square corners (its lines the theme's) there, `title`
/// centred on its top line; gives the inside.
fn framed(title: &str, area: Rect, theme: &Theme, buf: &mut Buffer) -> Rect {
    crate::text::clear(buf, area);
    let block = Block::bordered()
        .border_set(theme.lines())
        .border_style(Theme::coloured(theme.focused))
        .title(Span::styled(
            format!(" {title} "),
            Theme::coloured(theme.focused).add_modifier(Modifier::BOLD),
        ))
        .title_alignment(Alignment::Center)
        .style(theme.plain());
    let inner = block.inner(area);
    block.render(area, buf);
    inner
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
                    self.open.insert(up.clone());
                    self.root = up;
                    self.on.clear();
                    self.index = None;
                    self.last = None;
                    self.refresh();
                }
            }
            // Enter on no row (a filter that finds nothing): closed, as
            // every finder closes on it.
            (Key::Enter, false) if self.row().is_none() => return Flow::Close,
            (Key::Char('l') | Key::Right | Key::Enter, false) => {
                if let Some(row) = self.row() {
                    if row.dir && !self.query.is_empty() {
                        // A folder the filter found: gone into, the
                        // filter cleared.
                        self.open.insert(row.path.clone());
                        self.root = row.path;
                        self.query.clear();
                        self.on.clear();
                        self.index = None;
                        self.last = None;
                        self.refresh();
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
        _: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        let area = buf.place(layout::floating(screen.whole()));
        let inner = framed("Explorer", area, theme, buf);
        if inner.height < 3 {
            return None;
        }
        // The filter, how many are shown of how many, and a line under them.
        let of = if self.searched == 0 {
            self.rows.len()
        } else {
            self.searched
        };
        let count = format!("{}/{of}", self.rows.len());
        let prompt = format!("> {}", self.query.text());
        crate::text::put(
            buf,
            inner.x,
            inner.y,
            &prompt,
            usize::from(inner.width),
            theme.plain(),
        );
        let count_x = inner.x
            + inner
                .width
                .saturating_sub(i3tui_text::cells::width(&count).get());
        crate::text::put(
            buf,
            count_x,
            inner.y,
            &count,
            usize::from(inner.width),
            theme.dim(),
        );
        let rule = "─".repeat(usize::from(inner.width));
        crate::text::put(
            buf,
            inner.x,
            inner.y + 1,
            &rule,
            usize::from(inner.width),
            Theme::coloured(theme.focused),
        );
        let list = Rect::new(inner.x, inner.y + 2, inner.width, inner.height - 2);
        let height = usize::from(list.height).max(1);
        let top = super::list::in_sight(self.top, self.on.index(), self.rows.len(), height);
        self.top = top;
        self.drawn = Some((area, list, top));
        for (line, (index, node)) in self
            .rows
            .iter()
            .enumerate()
            .skip(top)
            .take(height)
            .enumerate()
        {
            self.draw_row(node, index, list.y + cells(line), list, theme, buf);
        }
        if self.choosing.is_some() {
            // A form clicked is picked as its number would be; the list
            // under them takes no click.
            let forms = Self::forms_area(area);
            let inner = Rect::new(
                forms.x + 1,
                forms.y + 1,
                forms.width.saturating_sub(2),
                forms.height.saturating_sub(2),
            );
            for (line, form) in inner.rows().zip(0..FORMS.len()) {
                buf.hit(line, Spot::Choice(form));
            }
        } else {
            buf.rows(list, top, self.rows.len(), Some(self.on.index()));
        }
        self.draw_choosing(area, theme, buf);
        if self.filtering {
            buf.typing(Rect::new(inner.x, inner.y, inner.width, 1));
            let typed = i3tui_text::cells::width("> ").count()
                + i3tui_text::cells::width(self.query.split().0).count();
            let at = inner.x + cells(typed).min(inner.width.saturating_sub(1));
            return Some(Position::new(at, inner.y));
        }
        None
    }

    fn chip(&self) -> &'static str {
        "EXPLORE"
    }

    /// A click on a row opens it, as Enter on it; one elsewhere in it is
    /// nothing; one outside it is Esc, as in every finder.
    fn click(&mut self, spot: Option<Spot>, manager: &mut Manager<A>) -> Flow {
        let choosing = self.choosing.is_some();
        match spot {
            // A form picked as its number picks it, as in every list.
            Some(Spot::Choice(form)) if choosing => match u8::try_from(form) {
                Ok(form) => self.choose_key(Chord::plain(Key::Char(char::from(b'1' + form)))),
                Err(_) => Flow::Stay,
            },
            None if choosing => self.choose_key(Chord::plain(Key::Esc)),
            Some(Spot::Row(row)) if !choosing => {
                self.go(row);
                // Opened as Enter in the list opens it, the filter kept.
                if self.filtering {
                    self.query.remember(manager);
                    self.filtering = false;
                }
                self.key(Chord::plain(Key::Enter), manager)
            }
            Some(_) => Flow::Stay,
            None => self.key(Chord::plain(Key::Esc), manager),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_quoted_only_when_a_shell_would_read_it() {
        assert_eq!(quoted("src/main.rs", false), "src/main.rs");
        assert_eq!(quoted("my notes.txt", false), "'my notes.txt'");
        assert_eq!(quoted("it's", false), r"'it'\''s'");
        assert_eq!(quoted("~/my dir/a", true), "~/'my dir/a'");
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
        assert_eq!(names(&mut explorer, "rs").len(), 3);
    }
}
