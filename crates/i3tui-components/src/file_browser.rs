//! File browser: folders five ways, a navigator of Miller columns,
//! columns of names, a detailed list, a tree, or a grid of folder tiles.
//! See docs/components/file-browser.md.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use i3tui_kernel::{Element, KeyAction, element};

use crate::base::{Common, common_options};
use crate::card::Border;

/// How a file browser shows a folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    /// Miller columns: the folder above, this one and a preview.
    #[default]
    Navigator,
    /// Names flowing down a column and on into the next, like `ls -C`.
    Columns,
    /// A row an entry, with its size, when it changed and its
    /// permissions.
    List,
    /// The folder as a tree you open and close in place.
    Tree,
    /// A grid of tiles, one an entry.
    Folder,
}

impl View {
    const ALL: [Self; 5] = [
        Self::Navigator,
        Self::Columns,
        Self::List,
        Self::Tree,
        Self::Folder,
    ];

    fn next(self) -> Self {
        let at = Self::ALL.iter().position(|v| *v == self).unwrap_or(0);
        Self::ALL[(at + 1) % Self::ALL.len()]
    }
}

/// The mark before each name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KindMark {
    /// `■` folders, `●` files.
    #[default]
    Shapes,
    /// `●` for everything.
    Dot,
    /// `■` for everything: any terminal draws it.
    Square,
    /// `▎` for everything.
    Bar,
    /// A coloured space.
    Cell,
    /// None.
    None,
}

/// What the list sorts by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortBy {
    /// By name, folders first.
    #[default]
    Name,
    /// The largest first.
    Size,
    /// The newest first.
    Modified,
    /// By kind, then name.
    Kind,
}

impl SortBy {
    fn next(self) -> Self {
        match self {
            Self::Name => Self::Size,
            Self::Size => Self::Modified,
            Self::Modified => Self::Kind,
            Self::Kind => Self::Name,
        }
    }
}

/// How a file was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpenHow {
    /// `Enter` or `l`.
    Key,
    /// A double click.
    Click,
}

/// The cursor landed on a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSelected {
    /// The file.
    pub path: PathBuf,
    /// Its kind: its extension in lower case, empty for none.
    pub kind: String,
}

/// A file was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileOpen {
    /// The file.
    pub path: PathBuf,
    /// Its kind: its extension in lower case.
    pub kind: String,
    /// How.
    pub how: OpenHow,
}

/// A folder was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderEntered {
    /// The folder.
    pub path: PathBuf,
}

/// You went up, with `h` or `../`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderLeft {
    /// Where you were.
    pub from: PathBuf,
    /// Where you are.
    pub to: PathBuf,
}

/// The folder was read again, with `r`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderReloaded {
    /// The folder.
    pub path: PathBuf,
    /// How many entries it holds.
    pub entries: usize,
}

/// The view changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewChanged {
    /// The view before.
    pub from: View,
    /// The view now.
    pub to: View,
}

/// The list's sort changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortChanged {
    /// What it sorts by.
    pub by: SortBy,
    /// Whether it's the other way round.
    pub reversed: bool,
}

/// Dot files were shown or hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenToggled {
    /// Whether they show now.
    pub shown: bool,
}

/// The filter typed after `/` changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindChanged {
    /// What's typed.
    pub query: String,
    /// How many names match.
    pub matches: usize,
}

/// `/` went to a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathJumped {
    /// Where you were.
    pub from: PathBuf,
    /// Where you are.
    pub to: PathBuf,
}

/// Why an action was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// The system said no.
    Permission,
    /// The disk or the folder is read-only.
    ReadOnly,
    /// Another program holds it.
    Locked,
    /// Your app said no.
    Policy,
}

/// What was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Opening a folder.
    Open,
}

/// An action was refused, and nothing changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDenied {
    /// What was refused.
    pub action: Action,
    /// What it was done to.
    pub path: PathBuf,
    /// Why.
    pub reason: Reason,
}

/// Folders five ways: a navigator of Miller columns, columns of names, a
/// detailed list, a tree, or a grid of folder tiles.
#[derive(Clone)]
pub struct FileBrowser {
    props: Props,
    common: Common,
}

/// What a file opened is handed to.
type Opener = Rc<dyn Fn(&Path)>;

#[derive(Clone)]
pub(crate) struct Props {
    pub(crate) start: PathBuf,
    pub(crate) view: View,
    pub(crate) preview: bool,
    pub(crate) hidden: bool,
    pub(crate) columns: u8,
    pub(crate) mark: KindMark,
    pub(crate) sort: SortBy,
    pub(crate) border: Border,
    pub(crate) home: Option<PathBuf>,
    pub(crate) on_open: Option<Opener>,
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        self.start == other.start
            && self.view == other.view
            && self.preview == other.preview
            && self.hidden == other.hidden
            && self.columns == other.columns
            && self.mark == other.mark
            && self.sort == other.sort
            && self.border == other.border
            && self.home == other.home
            && match (&self.on_open, &other.on_open) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl FileBrowser {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("down", &["j", "Down"], "the entry below"),
        KeyAction::new("up", &["k", "Up"], "the entry above"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new("page-up", &["PageUp", "Ctrl-b"], "a page up"),
        KeyAction::new("first", &["Home", "g g"], "the first entry"),
        KeyAction::new("last", &["G", "End"], "the last entry"),
        KeyAction::new("open", &["Enter"], "open it"),
        KeyAction::new("right", &["l", "Right"], "open it, or the next column"),
        KeyAction::new("left", &["h", "Left"], "close it, or go up"),
        KeyAction::new("parent", &["Backspace"], "the folder above"),
        KeyAction::new("toggle", &["Space"], "open or close a folder"),
        KeyAction::new("view", &["v"], "the next view"),
        KeyAction::new("navigator", &["1"], "the navigator view"),
        KeyAction::new("columns", &["2"], "the columns view"),
        KeyAction::new("list", &["3"], "the list view"),
        KeyAction::new("tree", &["4"], "the tree view"),
        KeyAction::new("tiles", &["5"], "the folder view, in tiles"),
        KeyAction::new("sort", &["s"], "sort by the next field, in the list"),
        KeyAction::new("hidden", &["z", "z h"], "then h show hidden files or not"),
        KeyAction::new("reload", &["r"], "read the folder again"),
        KeyAction::new("search", &["/"], "find by name, or type a path"),
        KeyAction::new("clear", &["Esc"], "clear the search"),
    ];

    /// A browser that starts in `dir`. A leading `~` is your home.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let dir: PathBuf = dir.into();
        let start = match (dir.strip_prefix("~"), &home) {
            (Ok(rest), Some(home)) => home.join(rest),
            _ => dir,
        };
        // Whole, so there's a folder above `.` to go up to.
        let start = std::path::absolute(&start).unwrap_or(start);
        Self {
            props: Props {
                start,
                view: View::Navigator,
                preview: true,
                hidden: false,
                columns: 3,
                mark: KindMark::Shapes,
                sort: SortBy::Name,
                border: Border::Auto,
                home,
                on_open: None,
            },
            common: Common::default(),
        }
    }

    /// The view it opens in. The navigator by default.
    #[must_use]
    pub fn view(mut self, view: View) -> Self {
        self.props.view = view;
        self
    }

    /// The navigator's last column previews the selected entry. On by
    /// default.
    #[must_use]
    pub fn preview(mut self, preview: bool) -> Self {
        self.props.preview = preview;
        self
    }

    /// Dot files shown. Off by default, and `z h` switches it.
    #[must_use]
    pub fn hidden_files(mut self, shown: bool) -> Self {
        self.props.hidden = shown;
        self
    }

    /// How many levels of folders the navigator shows at `Lg` and up. 3
    /// by default: two above and this one.
    #[must_use]
    pub fn columns(mut self, n: u8) -> Self {
        self.props.columns = n.clamp(2, 3);
        self
    }

    /// The mark before each name.
    #[must_use]
    pub fn kind_mark(mut self, mark: KindMark) -> Self {
        self.props.mark = mark;
        self
    }

    /// The list's sort. By name by default, and `s` steps it.
    #[must_use]
    pub fn sort(mut self, by: SortBy) -> Self {
        self.props.sort = by;
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// The folder `~` stands for in the path. `$HOME` by default.
    #[must_use]
    pub fn home(mut self, home: impl Into<PathBuf>) -> Self {
        self.props.home = Some(home.into());
        self
    }

    /// Called with a file's path when you open it.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(&Path) + 'static) -> Self {
        self.props.on_open = Some(Rc::new(f));
        self
    }

    common_options!();
}

impl From<FileBrowser> for Element {
    fn from(browser: FileBrowser) -> Self {
        browser
            .common
            .apply(element(imp::FileBrowser, browser.props))
    }
}

mod imp {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;

    use i3tui_content::doc::Document;
    use i3tui_content::paths::{self, Entry, Kind};
    use i3tui_content::preview::{self, Budget};
    use i3tui_content::tree::{Forest, Node, Shown};
    use i3tui_kernel::{
        Component, Cx, Element, Emitter, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind,
        State, Task, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Color, Style};

    use super::{
        Action, ActionDenied, FileOpen, FileSelected, FindChanged, FolderEntered, FolderLeft,
        FolderReloaded, HiddenToggled, KindMark, OpenHow, PathJumped, Props, Reason, SortBy,
        SortChanged, View, ViewChanged,
    };
    use crate::base::{Outline, Shrink, Skin, bold, put, put_fit};
    use crate::markdown::style_of;
    use crate::plot::{Boxed, Painted, keys_line};
    use crate::reading::{Clicks, Search, Typed, cut_path, hit_style, scrollbar, wheel};
    use crate::select::{Matcher, find};
    use i3tui_text::cells::width;

    /// The most entries of one folder read.
    const MOST: usize = 100_000;

    /// The most folders whose entries are counted for a listing.
    const COUNTED: usize = 200;

    pub(super) struct FileBrowser;

    /// An entry as the browser shows it.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Item {
        pub(crate) entry: Entry,
        modified: Option<i64>,
        mode: Option<u32>,
        exec: bool,
        /// How many entries a folder holds, when it was counted.
        count: Option<usize>,
    }

    impl Item {
        fn kind(&self) -> String {
            if self.entry.folder() {
                return String::new();
            }
            Path::new(&self.entry.name)
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_lowercase)
                .unwrap_or_default()
        }
    }

    /// A folder read: its entries, or why it couldn't be.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Listing {
        dir: PathBuf,
        items: Result<Vec<Item>, (String, bool)>,
    }

    /// `entry` with what the list shows of it.
    fn item(entry: Entry, count: bool) -> Item {
        let meta = std::fs::metadata(&entry.path).ok();
        let modified = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|d| i64::try_from(d.as_secs()).ok());
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            meta.as_ref().map(|m| m.permissions().mode())
        };
        #[cfg(not(unix))]
        let mode = meta.as_ref().map(|m| u32::from(m.permissions().readonly()));
        let exec = cfg!(unix) && !entry.folder() && mode.is_some_and(|m| m & 0o111 != 0);
        let count = (count && entry.walked())
            .then(|| paths::listing(&entry.path, 10_000).map(|l| l.len()).ok())
            .flatten();
        Item {
            entry,
            modified,
            mode,
            exec,
            count,
        }
    }

    /// The folder `dir`, read off the UI thread.
    fn listing(dir: &Path, hidden: bool) -> Listing {
        let items = preview::folder(dir, hidden, MOST)
            .map(|entries| {
                let mut counted = 0;
                entries
                    .into_iter()
                    .map(|e| {
                        let count = e.folder() && counted < COUNTED;
                        counted += usize::from(count);
                        item(e, count)
                    })
                    .collect()
            })
            .map_err(|e| {
                let denied = e.kind() == std::io::ErrorKind::PermissionDenied;
                (e.to_string(), denied)
            });
        Listing {
            dir: dir.to_path_buf(),
            items,
        }
    }

    /// A row of a list or columns: the folder above, or an entry.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Slot {
        Up,
        At(usize),
    }

    /// What a browser keeps between frames.
    #[derive(Default)]
    struct Kept {
        dir: Option<PathBuf>,
        view: Option<View>,
        hidden: Option<bool>,
        sort: Option<(SortBy, bool)>,
        /// The folders last read, shown while they're read again.
        last: Option<(Vec<PathBuf>, Arc<Vec<Listing>>)>,
        /// What the tree's lines are filtered by.
        tree_filter: String,
        /// Read again on `r`: counts the reads asked for.
        reload: u64,
        /// The entry the cursor is on, by name, in each folder.
        cursors: HashMap<PathBuf, String>,
        /// The cursor's place, for when its entry goes.
        at: usize,
        top: crate::reading::Scroll,
        search: Search,
        pending: crate::reading::Pending,
        z: bool,
        forest: Forest<PathBuf>,
        tree_lines: Vec<Shown<PathBuf>>,
        tree_at: usize,
        /// The tree's lines are read as things are now: false at the start,
        /// so a browser that opens on the tree reads it.
        tree_fresh: bool,
        /// The path the tree's cursor stays on when its lines are read
        /// again (`r`, `zh`), so rows that came or went above it don't
        /// move it to another.
        tree_follow: Option<Vec<String>>,
        /// A refusal the bar says until the next key.
        denied: Option<String>,
        clicks: Clicks,
        told: Option<PathBuf>,
        /// Where the last frame put the rows of the view you move in,
        /// and how they map to places.
        hits: Vec<(Rect, usize)>,
        page: usize,
        per_column: usize,
        /// Tiles across a row of the folder view.
        per_row: usize,
    }

    /// `path` as the bar says it: `~` for home.
    fn shown_path(path: &Path, home: Option<&Path>) -> String {
        if let Some(home) = home
            && let Ok(rest) = path.strip_prefix(home)
        {
            if rest.as_os_str().is_empty() {
                return "~".to_owned();
            }
            return format!("~/{}", paths_text(rest));
        }
        paths_text(path)
    }

    fn paths_text(path: &Path) -> String {
        i3tui_content::text::printable(&path.display().to_string()).into_owned()
    }

    /// A size as the list says it: `-` for a folder.
    fn size_text(item: &Item) -> String {
        if item.entry.folder() {
            "-".to_owned()
        } else {
            i3tui_rows::num::size(item.entry.size)
        }
    }

    /// When an entry changed, as the list says it.
    fn when_text(item: &Item, zone: i3tui_theme::Zone) -> String {
        item.modified
            .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
            .map(|t| zone.of(t).format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default()
    }

    /// The permissions as `ls -l` writes them: `drwxr-xr-x`.
    fn perms_text(item: &Item) -> String {
        let kind = if item.entry.link {
            'l'
        } else if item.entry.folder() {
            'd'
        } else {
            '-'
        };
        let Some(mode) = item.mode else {
            return kind.to_string();
        };
        if cfg!(not(unix)) {
            return if mode == 1 {
                "read-only".to_owned()
            } else {
                "writable".to_owned()
            };
        }
        let mut out = String::with_capacity(10);
        out.push(kind);
        // Set-user, set-group and sticky are said in the `x` they go with,
        // as `ls` does.
        for (shift, special, set) in [(6u32, 0o4000, 's'), (3, 0o2000, 's'), (0, 0o1000, 't')] {
            let bits = (mode >> shift) & 0o7;
            out.push(if bits & 4 != 0 { 'r' } else { '-' });
            out.push(if bits & 2 != 0 { 'w' } else { '-' });
            out.push(match (mode & special != 0, bits & 1 != 0) {
                (true, true) => set,
                (true, false) => set.to_ascii_uppercase(),
                (false, true) => 'x',
                (false, false) => '-',
            });
        }
        out
    }

    /// The list's kind column: `dir`, `rust`, `shell`.
    fn kind_word(item: &Item) -> String {
        if item.entry.folder() {
            return "dir".to_owned();
        }
        if item.exec && item.kind().is_empty() {
            return "program".to_owned();
        }
        crate::file_viewer::kind_name(&item.kind()).to_lowercase()
    }

    /// A kind's mark colour, by the theme's roles.
    fn kind_colour(skin: &Skin, item: &Item) -> Color {
        if item.entry.folder() {
            return skin.role(Role::Info);
        }
        match item.kind().as_str() {
            "rs" => skin.role(Role::Warning),
            "md" => skin.role(Role::Scope),
            "toml" | "lock" | "sh" => skin.role(Role::Ok),
            "py" => skin.role(Role::Series(3)),
            _ if item.exec => skin.role(Role::Ok),
            _ => skin.role(Role::Muted),
        }
    }

    /// The mark before a name, and its style.
    fn mark_of(skin: &Skin, mark: KindMark, item: &Item) -> (&'static str, Style) {
        if skin.look.plain {
            return ("", Style::new());
        }
        let colour = kind_colour(skin, item);
        let glyph = match mark {
            KindMark::Shapes if item.entry.folder() => "■ ",
            KindMark::Shapes | KindMark::Dot => "● ",
            KindMark::Square => "■ ",
            KindMark::Bar => "▎ ",
            KindMark::Cell => {
                return ("  ", Style::new().bg(colour));
            }
            KindMark::None => return ("", Style::new()),
        };
        (glyph, skin.ink(colour))
    }

    /// A name as drawn: a folder's with `/`.
    fn name_of(item: &Item) -> String {
        if item.entry.folder() {
            format!("{}/", item.entry.name)
        } else {
            item.entry.name.clone()
        }
    }

    /// The style a name takes: folders in info, programs in ok.
    fn name_style(skin: &Skin, item: &Item) -> Style {
        if item.entry.folder() {
            skin.ink(skin.role(Role::Info))
        } else if item.exec {
            skin.ink(skin.role(Role::Ok))
        } else {
            skin.text()
        }
    }

    /// Draws a mark and a name at `x`, `y` in `room` cells, the name cut
    /// before its extension. Gives the cells used.
    #[allow(clippy::too_many_arguments)]
    fn draw_name(
        buf: &mut Buffer,
        area: Rect,
        (x, y): (u16, u16),
        room: u16,
        item: &Item,
        skin: &Skin,
        mark: KindMark,
        style: Option<Style>,
        hits: &[usize],
    ) -> u16 {
        let (glyph, mstyle) = mark_of(skin, mark, item);
        let mut used = put(buf, area, x, y, glyph, room, mstyle);
        let name = name_of(item);
        let nstyle = style.unwrap_or_else(|| name_style(skin, item));
        let at = x + used;
        let wrote = put_fit(
            buf,
            area,
            (at, y),
            &name,
            room.saturating_sub(used),
            Shrink::KeepExt,
            nstyle,
        );
        if !hits.is_empty() && wrote >= width(&name).get() {
            let marks: Vec<(usize, usize)> = name
                .char_indices()
                .enumerate()
                .filter(|(n, _)| hits.contains(n))
                .map(|(_, (b, c))| (b, b + c.len_utf8()))
                .collect();
            crate::reading::mark(buf, area, (at, y), &name, wrote, &marks, hit_style(skin));
        }
        used += wrote;
        used
    }

    /// The items shown: sorted, and filtered by what's typed after `/`.
    fn shown_items(items: &[Item], query: &str, sort: (SortBy, bool)) -> Vec<(usize, Vec<usize>)> {
        let mut out: Vec<(usize, Vec<usize>, u8)> = items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let (rank, hits) = find(Matcher::Fuzzy, query, &item.entry.name)?;
                Some((i, hits, rank))
            })
            .collect();
        let (by, reversed) = sort;
        out.sort_by(|a, b| {
            let (x, y) = (&items[a.0], &items[b.0]);
            let folders = y.entry.folder().cmp(&x.entry.folder());
            let ranked = if query.is_empty() {
                std::cmp::Ordering::Equal
            } else {
                a.2.cmp(&b.2)
            };
            let by = match by {
                SortBy::Name => x.entry.name.cmp(&y.entry.name),
                SortBy::Size => y.entry.size.cmp(&x.entry.size),
                SortBy::Modified => y.modified.cmp(&x.modified),
                SortBy::Kind => x
                    .kind()
                    .cmp(&y.kind())
                    .then(x.entry.name.cmp(&y.entry.name)),
            };
            let by = if reversed { by.reverse() } else { by };
            ranked.then(folders).then(by)
        });
        out.into_iter().map(|(i, hits, _)| (i, hits)).collect()
    }

    /// Whether `query` is a path to go to rather than a name to filter by.
    fn is_path(query: &str) -> bool {
        query.starts_with('~') || query.starts_with('/') || query.starts_with("./")
    }

    /// A typed path made whole: `~` is home, `./` is the folder you're in.
    fn typed_path(query: &str, dir: &Path, home: Option<&Path>) -> PathBuf {
        if let Some(rest) = query.strip_prefix('~') {
            let rest = rest.trim_start_matches('/');
            return home.map_or_else(|| PathBuf::from(query), |h| h.join(rest));
        }
        if let Some(rest) = query.strip_prefix("./") {
            return dir.join(rest);
        }
        PathBuf::from(query)
    }

    /// `query` completed as far as the names in its folder agree.
    fn complete(query: &str, dir: &Path, home: Option<&Path>) -> String {
        let (head, part) = match query.rfind('/') {
            Some(at) => (&query[..=at], &query[at + 1..]),
            None => (query, ""),
        };
        let folder = typed_path(head, dir, home);
        let Ok(entries) = preview::folder(&folder, part.starts_with('.'), 10_000) else {
            return query.to_owned();
        };
        let names: Vec<String> = entries
            .iter()
            .filter(|e| e.name.starts_with(part))
            .map(|e| {
                if e.folder() {
                    format!("{}/", e.name)
                } else {
                    e.name.clone()
                }
            })
            .collect();
        let Some(first) = names.first() else {
            return query.to_owned();
        };
        let mut common = first.clone();
        for name in &names[1..] {
            while !name.starts_with(&common) {
                common.pop();
            }
        }
        format!("{head}{common}")
    }

    #[derive(Clone)]
    struct Ctl {
        kept: Rc<RefCell<Kept>>,
        props: Props,
        bump: State<u64>,
        emit: Emitter,
        dir: PathBuf,
        listing: Option<Arc<Vec<Listing>>>,
        /// The slots shown in the view, in order.
        slots: Rc<Vec<Slot>>,
        view: View,
    }

    impl Ctl {
        fn redraw(&self) {
            self.bump.set(self.bump.get().wrapping_add(1));
        }

        fn items(&self) -> &[Item] {
            match self.listing.as_ref().and_then(|l| l.last()) {
                Some(Listing {
                    items: Ok(items), ..
                }) => items,
                _ => &[],
            }
        }

        fn slot_item(&self, slot: Slot) -> Option<&Item> {
            match slot {
                Slot::At(i) => self.items().get(i),
                Slot::Up => None,
            }
        }

        /// Puts the cursor on place `at` of the view.
        /// A key's move from slot `at` to `to`, or to the last.
        fn step(&self, at: usize, to: usize) {
            crate::base::note_edge(at, to.min(self.slots.len().saturating_sub(1)));
            self.go(to);
        }

        fn go(&self, at: usize) {
            let n = self.slots.len();
            if n == 0 {
                return;
            }
            let at = at.min(n - 1);
            let name = match self.slots[at] {
                Slot::Up => "..".to_owned(),
                Slot::At(i) => self
                    .items()
                    .get(i)
                    .map(|it| it.entry.name.clone())
                    .unwrap_or_default(),
            };
            {
                let mut kept = self.kept.borrow_mut();
                kept.at = at;
                kept.cursors.insert(self.dir.clone(), name);
            }
            self.selected();
            self.redraw();
        }

        /// Tells who listens about the file the cursor landed on.
        fn selected(&self) {
            let at = self.kept.borrow().at;
            let Some(item) = self.slots.get(at).and_then(|s| self.slot_item(*s)) else {
                return;
            };
            if item.entry.folder() {
                return;
            }
            let path = item.entry.path.clone();
            let mut kept = self.kept.borrow_mut();
            if kept.told.as_ref() == Some(&path) {
                return;
            }
            kept.told = Some(path.clone());
            drop(kept);
            self.emit.emit(FileSelected {
                kind: item.kind(),
                path,
            });
        }

        /// Whether folder `to` can't be read, said on the bar when so.
        fn refused(&self, to: &Path) -> bool {
            let Err(e) = std::fs::read_dir(to) else {
                return false;
            };
            let reason = if e.kind() == std::io::ErrorKind::PermissionDenied {
                Reason::Permission
            } else {
                Reason::Locked
            };
            let name = paths::name_of(to);
            let why = if reason == Reason::Permission {
                "no read permission".to_owned()
            } else {
                e.to_string()
            };
            self.kept.borrow_mut().denied = Some(format!("can't open {name}/, {why}"));
            self.emit.emit(ActionDenied {
                action: Action::Open,
                path: to.to_path_buf(),
                reason,
            });
            self.redraw();
            true
        }

        /// Opens the file at `path`.
        fn open_file(&self, path: PathBuf, how: OpenHow) {
            if let Some(f) = &self.props.on_open {
                f(&path);
            }
            self.emit.emit(FileOpen {
                kind: path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_lowercase)
                    .unwrap_or_default(),
                path,
                how,
            });
        }

        /// Goes to folder `to`: whether it could.
        fn cd(&self, to: PathBuf, left: bool) -> bool {
            let from = self.dir.clone();
            // A folder that can't be read is refused, nothing changes.
            if !left && self.refused(&to) {
                return false;
            }
            {
                let mut kept = self.kept.borrow_mut();
                if left && let Some(name) = from.file_name() {
                    kept.cursors.insert(to.clone(), paths::shown(name));
                }
                kept.dir = Some(to.clone());
                kept.search.clear();
                // A click there was on this folder's entries, no first
                // of two on the next one's.
                kept.clicks = Clicks::default();
                kept.top.set(0);
                kept.forest = Forest::new();
                kept.tree_fresh = false;
                kept.tree_at = 0;
            }
            if left {
                self.emit.emit(FolderLeft { from, to });
            } else {
                self.emit.emit(FolderEntered { path: to });
            }
            self.redraw();
            true
        }

        fn up(&self) {
            if let Some(parent) = self.dir.parent() {
                let _ = self.cd(parent.to_path_buf(), true);
            }
        }

        fn open_slot(&self, at: usize, how: OpenHow) {
            match self.slots.get(at).copied() {
                Some(Slot::Up) => self.up(),
                Some(Slot::At(i)) => {
                    let Some(item) = self.items().get(i).cloned() else {
                        return;
                    };
                    if item.entry.folder() {
                        let _ = self.cd(item.entry.path.clone(), false);
                    } else {
                        let path = item.entry.path.clone();
                        if let Some(f) = &self.props.on_open {
                            f(&path);
                        }
                        self.emit.emit(FileOpen {
                            kind: item.kind(),
                            path,
                            how,
                        });
                    }
                }
                None => {}
            }
        }

        fn set_view(&self, to: View) {
            let from = {
                let mut kept = self.kept.borrow_mut();
                let from = kept.view.unwrap_or(self.props.view);
                kept.view = Some(to);
                kept.top.set(0);
                kept.tree_fresh = false;
                // The cursor stays on its entry from one view to the next.
                let on = kept.tree_lines.get(kept.tree_at).map(|l| l.path.clone());
                if from == View::Tree {
                    if let Some(name) = on.and_then(|path| path.into_iter().next()) {
                        kept.cursors.insert(self.dir.clone(), name);
                    }
                } else if to == View::Tree
                    && let Some(name) = kept.cursors.get(&self.dir).cloned()
                {
                    // Deeper in that entry, where it was.
                    let within = on.filter(|path| path.first() == Some(&name));
                    kept.tree_follow = Some(within.unwrap_or_else(|| vec![name]));
                }
                from
            };
            if from != to {
                self.emit.emit(ViewChanged { from, to });
            }
            self.redraw();
        }

        fn tree_key(&self, key: &KeyEvent) -> Option<Handled> {
            let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
            let mut kept = self.kept.borrow_mut();
            let at = kept.tree_at;
            let line = kept.tree_lines.get(at).cloned()?;
            let opens = matches!(
                key.code,
                KeyCode::Char(' ' | 'l') | KeyCode::Right | KeyCode::Enter
            );
            if plain && opens && line.node.branch && !line.open {
                drop(kept);
                if self.refused(&line.node.item) {
                    return Some(Handled::Yes);
                }
                kept = self.kept.borrow_mut();
            }
            match key.code {
                KeyCode::Char(' ') if plain && line.node.branch => {
                    kept.forest.set_open(&line.path, !line.open);
                    kept.tree_fresh = false;
                }
                KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter if plain => {
                    if line.node.branch {
                        if line.open {
                            // Open and empty, there's nothing to step into.
                            let last = kept.tree_lines.len().saturating_sub(1);
                            crate::base::note_edge(at, (at + 1).min(last));
                            kept.tree_at = (at + 1).min(last);
                        } else {
                            kept.forest.set_open(&line.path, true);
                            kept.tree_fresh = false;
                        }
                    } else {
                        drop(kept);
                        self.open_file(line.node.item.clone(), OpenHow::Key);
                        return Some(Handled::Yes);
                    }
                }
                KeyCode::Char('h') | KeyCode::Left if plain => {
                    if line.open {
                        kept.forest.set_open(&line.path, false);
                        kept.tree_fresh = false;
                    } else if line.path.len() > 1 {
                        let parent = &line.path[..line.path.len() - 1];
                        if let Some(p) = kept.tree_lines.iter().position(|l| l.path == parent) {
                            kept.tree_at = p;
                        }
                    } else {
                        drop(kept);
                        self.up();
                        return Some(Handled::Yes);
                    }
                }
                _ => {
                    let n = kept.tree_lines.len();
                    let page = kept.page;
                    let to = crate::reading::motion(key, &mut kept.pending, at, n, page)?;
                    kept.tree_at = to;
                }
            }
            drop(kept);
            self.redraw();
            Some(Handled::Yes)
        }

        #[allow(clippy::too_many_lines)]
        fn key(&self, key: &KeyEvent) -> Handled {
            self.kept.borrow_mut().denied = None;
            if self.kept.borrow().search.typing {
                return self.typing(key);
            }
            let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
            if self.kept.borrow().z {
                self.kept.borrow_mut().z = false;
                if key.code == KeyCode::Char('h') {
                    let shown = {
                        let mut kept = self.kept.borrow_mut();
                        let now = !kept.hidden.unwrap_or(self.props.hidden);
                        kept.hidden = Some(now);
                        // Each folder read is read again, hidden files
                        // shown or not; what's open stays open.
                        kept.forest.forget(&[]);
                        kept.tree_follow =
                            kept.tree_lines.get(kept.tree_at).map(|l| l.path.clone());
                        kept.tree_fresh = false;
                        now
                    };
                    self.emit.emit(HiddenToggled { shown });
                    self.redraw();
                    return Handled::Yes;
                }
            }
            match key.code {
                KeyCode::Char('z') if plain => {
                    self.kept.borrow_mut().z = true;
                    return Handled::Yes;
                }
                KeyCode::Char('v') if plain => {
                    self.set_view(self.view.next());
                    return Handled::Yes;
                }
                KeyCode::Char(c @ '1'..='5') if plain => {
                    let at = usize::from(c as u8 - b'1');
                    self.set_view(View::ALL[at]);
                    return Handled::Yes;
                }
                KeyCode::Char('r') if plain => {
                    {
                        let mut kept = self.kept.borrow_mut();
                        kept.reload += 1;
                        kept.tree_fresh = false;
                        // Read again, what was open still open.
                        kept.forest.forget(&[]);
                        kept.tree_follow =
                            kept.tree_lines.get(kept.tree_at).map(|l| l.path.clone());
                    }
                    self.emit.emit(FolderReloaded {
                        path: self.dir.clone(),
                        entries: self.items().len(),
                    });
                    self.redraw();
                    return Handled::Yes;
                }
                KeyCode::Char('/') if plain => {
                    self.kept.borrow_mut().search.start();
                    self.redraw();
                    return Handled::Yes;
                }
                KeyCode::Char('s') if plain && self.view == View::List => {
                    let (by, reversed) = {
                        let mut kept = self.kept.borrow_mut();
                        let (by, _) = kept.sort.unwrap_or((self.props.sort, false));
                        let next = (by.next(), false);
                        kept.sort = Some(next);
                        next
                    };
                    self.emit.emit(SortChanged { by, reversed });
                    self.redraw();
                    return Handled::Yes;
                }
                KeyCode::Esc if !self.kept.borrow().search.query().is_empty() => {
                    self.kept.borrow_mut().search.clear();
                    self.redraw();
                    return Handled::Yes;
                }
                _ => {}
            }
            if self.view == View::Tree {
                return self.tree_key(key).unwrap_or(Handled::No);
            }
            let at = self.kept.borrow().at;
            let n = self.slots.len();
            let per = self.kept.borrow().per_column.max(1);
            let columns = matches!(self.view, View::Columns | View::Folder);
            let across = self.kept.borrow().per_row.max(1);
            match key.code {
                // The folder view's tiles go across, so `j` and `k` are a row.
                KeyCode::Char('j') | KeyCode::Down if plain && self.view == View::Folder => {
                    self.step(at, at + across);
                }
                KeyCode::Char('k') | KeyCode::Up if plain && self.view == View::Folder => {
                    self.step(at, at.saturating_sub(across));
                }
                KeyCode::Char('l') | KeyCode::Right if plain && columns => self.step(at, at + per),
                KeyCode::Char('h') | KeyCode::Left if plain && columns => {
                    if at >= per {
                        self.go(at - per);
                    } else {
                        self.up();
                    }
                }
                KeyCode::Char('l') | KeyCode::Enter | KeyCode::Right if plain => {
                    self.open_slot(at, OpenHow::Key);
                }
                KeyCode::Enter if plain => self.open_slot(at, OpenHow::Key),
                KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace if plain => self.up(),
                _ => {
                    let to = {
                        let mut kept = self.kept.borrow_mut();
                        let page = kept.page;
                        crate::reading::motion(key, &mut kept.pending, at, n, page)
                    };
                    match to {
                        Some(to) => self.go(to),
                        None => return Handled::No,
                    }
                }
            }
            Handled::Yes
        }

        fn typing(&self, key: &KeyEvent) -> Handled {
            let query = self.kept.borrow().search.query();
            match key.code {
                KeyCode::Tab if is_path(&query) => {
                    let done = complete(&query, &self.dir, self.props.home.as_deref());
                    self.kept.borrow_mut().search.start_with(&done);
                    self.redraw();
                    return Handled::Yes;
                }
                KeyCode::Enter if is_path(&query) => {
                    let to = typed_path(&query, &self.dir, self.props.home.as_deref());
                    let target = paths::resolve(&to);
                    let from = self.dir.clone();
                    match target.kind {
                        Kind::Folder => {
                            if self.cd(to.clone(), false) {
                                self.emit.emit(PathJumped { from, to });
                            }
                        }
                        Kind::File => {
                            if let Some(parent) = to.parent() {
                                let name = paths::name_of(&to);
                                self.kept
                                    .borrow_mut()
                                    .cursors
                                    .insert(parent.to_path_buf(), name);
                                if self.cd(parent.to_path_buf(), false) {
                                    self.emit.emit(PathJumped { from, to });
                                }
                            }
                        }
                        _ => {
                            self.kept.borrow_mut().denied = Some(format!("nothing at {query}"));
                        }
                    }
                    self.kept.borrow_mut().search.clear();
                    self.redraw();
                    return Handled::Yes;
                }
                KeyCode::Up | KeyCode::Down if self.view == View::Tree => {
                    let mut kept = self.kept.borrow_mut();
                    let last = kept.tree_lines.len().saturating_sub(1);
                    kept.tree_at = if key.code == KeyCode::Up {
                        kept.tree_at.saturating_sub(1)
                    } else {
                        (kept.tree_at + 1).min(last)
                    };
                    drop(kept);
                    self.redraw();
                    return Handled::Yes;
                }
                KeyCode::Up | KeyCode::Down => {
                    let at = self.kept.borrow().at;
                    self.go(if key.code == KeyCode::Up {
                        at.saturating_sub(1)
                    } else {
                        at + 1
                    });
                    return Handled::Yes;
                }
                _ => {}
            }
            let typed = self.kept.borrow_mut().search.key(key);
            match typed {
                Typed::Changed => {
                    let query = self.kept.borrow().search.query();
                    if !is_path(&query) {
                        let matches = self
                            .items()
                            .iter()
                            .filter(|i| find(Matcher::Fuzzy, &query, &i.entry.name).is_some())
                            .count();
                        self.emit.emit(FindChanged { query, matches });
                    }
                    self.kept.borrow_mut().at = 0;
                }
                Typed::Done if self.view == View::Tree => {
                    self.redraw();
                    return self.tree_key(key).unwrap_or(Handled::Yes);
                }
                Typed::Done => {
                    // Enter on a match opens it, as a click would.
                    let at = self.kept.borrow().at;
                    self.open_slot(at, OpenHow::Key);
                }
                Typed::Cancelled => {}
                Typed::Ignored => return Handled::No,
            }
            self.redraw();
            Handled::Yes
        }

        fn mouse(&self, mouse: &MouseEvent) -> Handled {
            if let Some(by) = wheel(mouse) {
                if self.view == View::Tree {
                    let mut kept = self.kept.borrow_mut();
                    let n = kept.tree_lines.len();
                    kept.tree_at = kept
                        .tree_at
                        .saturating_add_signed(by)
                        .min(n.saturating_sub(1));
                    drop(kept);
                    self.redraw();
                } else {
                    let at = self.kept.borrow().at;
                    self.go(at.saturating_add_signed(by));
                }
                return Handled::Yes;
            }
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let at = ratatui_core::layout::Position::new(
                mouse.x.saturating_sub(mouse.area.x),
                mouse.y.saturating_sub(mouse.area.y),
            );
            let (place, double) = {
                let mut kept = self.kept.borrow_mut();
                let Some((_, place)) = kept.hits.iter().find(|(r, _)| r.contains(at)).copied()
                else {
                    return Handled::No;
                };
                (place, kept.clicks.double(mouse.x, mouse.y))
            };
            if self.view == View::Tree {
                let line = {
                    let mut kept = self.kept.borrow_mut();
                    kept.tree_at = place;
                    kept.denied = None;
                    kept.tree_lines.get(place).cloned()
                };
                self.redraw();
                let Some(line) = line else {
                    return Handled::Yes;
                };
                if !line.node.branch {
                    if double {
                        self.open_file(line.node.item, OpenHow::Click);
                    }
                } else if line.open || !self.refused(&line.node.item) {
                    let mut kept = self.kept.borrow_mut();
                    kept.forest.set_open(&line.path, !line.open);
                    kept.tree_fresh = false;
                }
                return Handled::Yes;
            }
            self.go(place);
            let folder = self.slots.get(place).is_some_and(|s| match s {
                Slot::Up => true,
                Slot::At(i) => self.items().get(*i).is_some_and(|it| it.entry.folder()),
            });
            if folder || double {
                self.open_slot(place, OpenHow::Click);
            }
            Handled::Yes
        }
    }

    /// Leaves the lines whose name has `query` in it, and the folders they
    /// are in: which of them is the first match. All stay with no query.
    fn keep_matches(lines: &mut Vec<Shown<PathBuf>>, query: &str) -> Option<usize> {
        if query.is_empty() {
            return None;
        }
        // From the last up: a folder stays when a line kept is inside it.
        let mut inside: Option<usize> = None;
        let mut first = 0;
        let mut out = Vec::new();
        for line in std::mem::take(lines).into_iter().rev() {
            let depth = line.path.len();
            let name = line.path.last().map_or("", String::as_str);
            let found = find(Matcher::Fuzzy, query, name).is_some();
            if found || inside.is_some_and(|d| depth < d) {
                inside = Some(depth);
                out.push(line);
                if found {
                    first = out.len();
                }
            }
        }
        out.reverse();
        *lines = out;
        (first > 0).then(|| lines.len() - first)
    }

    /// The tree's children of a folder: read when it opens.
    fn tree_children(
        path: &[String],
        item: Option<&PathBuf>,
        root: &Path,
        hidden: bool,
    ) -> Vec<Node<PathBuf>> {
        let dir = match item {
            Some(p) => p.clone(),
            None => root.to_path_buf(),
        };
        let _ = path;
        preview::folder(&dir, hidden, 10_000)
            .unwrap_or_default()
            .into_iter()
            .map(|e| Node::with(&e.name, &e.name, e.walked(), e.path.clone()))
            .collect()
    }

    impl Component for FileBrowser {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::FileBrowser::KEYS;

        #[allow(clippy::too_many_lines, clippy::many_single_char_names)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let boxed = Boxed::new(cx, &skin, p.border, None);
            let bump = cx.use_state(|| 0u64);
            let _ = bump.get();
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::default())))
                .borrow()
                .clone();
            let start = crate::base::use_follow(cx, &p.start);
            let (dir, view, hidden, sort, reload) = {
                let mut k = kept.borrow_mut();
                if k.dir.is_none() {
                    k.dir = Some(start.get());
                }
                (
                    k.dir.clone().unwrap_or_else(|| p.start.clone()),
                    k.view.unwrap_or(p.view),
                    k.hidden.unwrap_or(p.hidden),
                    k.sort.unwrap_or((p.sort, false)),
                    k.reload,
                )
            };
            let md = skin.bp >= Breakpoint::Md;
            let lg = skin.bp >= Breakpoint::Lg;
            let sm = skin.bp >= Breakpoint::Sm;
            let tall = area.height * 2 > area.width;
            let levels = if view == View::Navigator && md && !tall {
                if lg { usize::from(p.columns) } else { 2 }
            } else {
                1
            };
            // The folders read: those above this one the navigator shows at
            // its widest, and this one, off the UI thread. Read for the
            // widest whatever the width, so a resize doesn't read them again.
            let most = if view == View::Navigator {
                usize::from(p.columns).max(2)
            } else {
                1
            };
            let mut dirs: Vec<PathBuf> = Vec::new();
            let mut at = Some(dir.as_path());
            for _ in 0..most {
                if let Some(d) = at {
                    dirs.insert(0, d.to_path_buf());
                    at = d.parent();
                }
            }
            let task = cx.use_task((dirs.clone(), hidden, reload), |(dirs, hidden, _)| {
                let (dirs, hidden) = (dirs.clone(), *hidden);
                async move { Arc::new(dirs.iter().map(|d| listing(d, hidden)).collect::<Vec<_>>()) }
            });
            // Read again (`r`, `zh`), the last ones stay till then, with the
            // cursor and the scroll where they are.
            let listings = match task {
                Task::Done(l) => {
                    kept.borrow_mut().last = Some((dirs.clone(), Arc::clone(&l)));
                    Some(l)
                }
                Task::Pending => {
                    let k = kept.borrow();
                    let last = k.last.as_ref().filter(|(of, _)| *of == dirs);
                    last.map(|(_, l)| Arc::clone(l))
                }
            };
            let items: Vec<Item> = match listings.as_ref().and_then(|l| l.last()) {
                Some(Listing {
                    items: Ok(items),
                    dir: d,
                }) if *d == dir => items.clone(),
                _ => Vec::new(),
            };
            let error = match listings.as_ref().and_then(|l| l.last()) {
                Some(Listing {
                    items: Err((e, _)), ..
                }) => Some(e.clone()),
                _ => None,
            };
            let mut k = kept.borrow_mut();
            let query = k.search.query();
            let filter = if is_path(&query) {
                String::new()
            } else {
                query.clone()
            };
            let shown = shown_items(&items, &filter, sort);
            let up = matches!(view, View::List | View::Columns)
                && dir.parent().is_some()
                && filter.is_empty();
            let mut slots: Vec<Slot> = Vec::with_capacity(shown.len() + 1);
            if up {
                slots.push(Slot::Up);
            }
            slots.extend(shown.iter().map(|(i, _)| Slot::At(*i)));
            let hits_of: HashMap<usize, Vec<usize>> = shown.iter().cloned().collect();
            // The cursor, by name in this folder.
            let want = k.cursors.get(&dir).cloned();
            let found = want.as_ref().and_then(|name| {
                let is = |s: &Slot| match s {
                    Slot::Up => name == "..",
                    Slot::At(i) => items[*i].entry.name == *name,
                };
                // Where it was, when two names show the same.
                let same = Some(k.at).filter(|at| slots.get(*at).is_some_and(is));
                same.or_else(|| slots.iter().position(is))
            });
            let cursor = found.unwrap_or(k.at.min(slots.len().saturating_sub(1)));
            k.at = cursor;
            let selected = slots.get(cursor).and_then(|s| match s {
                Slot::At(i) => items.get(*i).cloned(),
                Slot::Up => None,
            });
            drop(k);
            // The preview, read off the UI thread within its budget.
            let wants_preview = view == View::Navigator && p.preview && sm;
            let preview_of = selected
                .as_ref()
                .filter(|_| wants_preview)
                .map(|s| s.entry.path.clone());
            let previewed = cx.use_task(preview_of, |path| {
                let path = path.clone();
                async move { path.map(|p| Arc::new(read_preview(&p))) }
            });
            let previewed = match previewed {
                Task::Done(p) => p,
                Task::Pending => None,
            };
            let mut k = kept.borrow_mut();

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let bar_y = inner.bottom().saturating_sub(1);
            let body = Rect::new(
                inner.x,
                inner.y,
                inner.width,
                inner.height.saturating_sub(1),
            );
            let muted = skin.muted();
            k.hits.clear();
            let entry_row =
                |buf: &mut Buffer, rect: Rect, slot: Slot, cursor: bool, k: &Kept, room: u16| {
                    let _ = k;
                    if cursor {
                        buf.set_style(rect, if focused { skin.cursor() } else { Style::new() });
                        let mark = if skin.look.plain { ">" } else { "▌" };
                        put(buf, rect, rect.x, rect.y, mark, 1, skin.ink(skin.glow()));
                    }
                    let style = cursor.then(|| skin.cursor()).filter(|_| focused);
                    match slot {
                        Slot::Up => {
                            let up = Item {
                                entry: Entry {
                                    path: PathBuf::new(),
                                    name: "..".to_owned(),
                                    kind: Kind::Folder,
                                    link: false,
                                    size: 0,
                                },
                                modified: None,
                                mode: None,
                                exec: false,
                                count: None,
                            };
                            draw_name(
                                buf,
                                rect,
                                (rect.x + 1, rect.y),
                                room,
                                &up,
                                &skin,
                                p.mark,
                                style,
                                &[],
                            )
                        }
                        Slot::At(i) => {
                            let hits = hits_of.get(&i).map_or(&[][..], Vec::as_slice);
                            draw_name(
                                buf,
                                rect,
                                (rect.x + 1, rect.y),
                                room,
                                &items[i],
                                &skin,
                                p.mark,
                                style,
                                hits,
                            )
                        }
                    }
                };
            let rows = usize::from(body.height);
            k.page = rows;
            let overflow;
            if listings.is_none() {
                put(buf, body, body.x + 1, body.y, "reading…", body.width, muted);
            } else if let Some(e) = &error {
                put(
                    buf,
                    body,
                    body.x + 1,
                    body.y,
                    &format!("can't read this folder: {e}"),
                    body.width,
                    skin.ink(skin.role(Role::Danger)),
                );
            }
            match view {
                View::Navigator => {
                    // Columns: those above, this one, the preview.
                    let beside = p.preview && sm;
                    let parents = levels.saturating_sub(1);
                    let (cur_rect, prev_rect, parent_rects) = if tall {
                        let half = body.height / 2;
                        (
                            Rect::new(body.x, body.y, body.width, half.saturating_sub(1)),
                            beside.then(|| {
                                Rect::new(body.x, body.y + half, body.width, body.height - half)
                            }),
                            Vec::new(),
                        )
                    } else {
                        let col_w = if md { 20 } else { 18 };
                        let mut x = body.x;
                        let mut parent_rects = Vec::new();
                        for _ in 0..parents {
                            parent_rects.push(Rect::new(x, body.y, col_w - 1, body.height));
                            x += col_w;
                        }
                        let cur_w = if beside {
                            col_w - 1
                        } else {
                            body.right().saturating_sub(x)
                        };
                        let cur = Rect::new(x, body.y, cur_w, body.height);
                        x += cur_w + 1;
                        let prev = beside.then(|| {
                            Rect::new(x, body.y, body.right().saturating_sub(x), body.height)
                        });
                        (cur, prev, parent_rects)
                    };
                    let line = skin.ink(skin.role(Role::Unfocused));
                    // The folders read past those shown.
                    let above = dirs.len().saturating_sub(levels);
                    for (n, r) in parent_rects.iter().enumerate() {
                        if let Some(Listing { items: Ok(its), .. }) =
                            listings.as_ref().and_then(|l| l.get(above + n))
                        {
                            let here = dirs
                                .get(above + n + 1)
                                .and_then(|d| d.file_name())
                                .map(paths::shown);
                            for (it, y) in its.iter().zip(r.y..r.bottom()) {
                                let rect = Rect::new(r.x, y, r.width, 1);
                                let on = here.as_deref() == Some(it.entry.name.as_str());
                                if on {
                                    put(buf, rect, r.x, y, "▌", 1, skin.ink(skin.glow()));
                                }
                                draw_name(
                                    buf,
                                    rect,
                                    (r.x + 1, y),
                                    r.width.saturating_sub(1),
                                    it,
                                    &skin,
                                    p.mark,
                                    None,
                                    &[],
                                );
                            }
                        }
                        for y in r.y..r.bottom() {
                            put(buf, body, r.right(), y, "│", 1, line);
                        }
                    }
                    let n = slots.len();
                    let top = k.top.view(cursor, usize::from(cur_rect.height), n);
                    for (place, y) in (top..n).zip(cur_rect.y..cur_rect.bottom()) {
                        let rect = Rect::new(cur_rect.x, y, cur_rect.width, 1);
                        entry_row(
                            buf,
                            rect,
                            slots[place],
                            place == cursor,
                            &k,
                            cur_rect.width.saturating_sub(1),
                        );
                        k.hits.push((rect, place));
                    }
                    overflow = n > usize::from(cur_rect.height);
                    if let Some(pr) = prev_rect {
                        if !tall {
                            for y in pr.y..pr.bottom() {
                                put(buf, body, pr.x.saturating_sub(1), y, "│", 1, line);
                            }
                        }
                        k.per_column = 1;
                        if let (Some(sel), Some(read)) = (&selected, &previewed) {
                            draw_preview(buf, pr, sel, read, &skin, p.mark, lg, tall);
                        }
                    }
                }
                View::Columns => {
                    let col_w: u16 = if md { 19 } else { 16 };
                    let per = if tall {
                        usize::from(body.height)
                    } else {
                        rows.max(1)
                    };
                    k.per_column = per;
                    let n = slots.len();
                    // Tall, a name takes the whole width.
                    let cols_fit = if tall {
                        1
                    } else {
                        usize::from((body.width.saturating_sub(1) / col_w).max(1))
                    };
                    let total_cols = n.div_ceil(per.max(1));
                    let cur_col = cursor / per.max(1);
                    let first = k.top.view_of((cursor, 0), cur_col, cols_fit, total_cols);
                    for col in first..(first + cols_fit).min(total_cols) {
                        let x =
                            body.x + u16::try_from((col - first) * usize::from(col_w)).unwrap_or(0);
                        for r in 0..per {
                            let place = col * per + r;
                            if place >= n {
                                break;
                            }
                            let y = body.y + u16::try_from(r).unwrap_or(0);
                            let w = if tall {
                                body.width.saturating_sub(1)
                            } else {
                                col_w - 2
                            };
                            let rect = Rect::new(x, y, w + 1, 1);
                            entry_row(buf, rect, slots[place], place == cursor, &k, w);
                            k.hits.push((rect, place));
                        }
                    }
                    overflow = total_cols > cols_fit;
                    if overflow {
                        scrollbar(buf, body, (total_cols, first), &skin);
                    }
                }
                View::List => {
                    let kind_on = lg;
                    let when_on = md;
                    let perms_on = sm || tall;
                    let size_on = sm || !tall;
                    let name_w: u16 = if lg {
                        22
                    } else if sm {
                        26
                    } else {
                        body.width.saturating_sub(12)
                    };
                    let head_y = body.y;
                    let (by, rev) = sort;
                    let arrow = |b: SortBy| {
                        if b == by {
                            if rev { " ▴" } else { " ▾" }
                        } else {
                            ""
                        }
                    };
                    let mut x = body.x + 3;
                    put(
                        buf,
                        body,
                        x,
                        head_y,
                        &format!("NAME{}", arrow(SortBy::Name)),
                        name_w,
                        muted.patch(bold()),
                    );
                    x += name_w;
                    if kind_on {
                        put(
                            buf,
                            body,
                            x + 2,
                            head_y,
                            &format!("KIND{}", arrow(SortBy::Kind)),
                            10,
                            muted.patch(bold()),
                        );
                        x += 12;
                    }
                    if size_on {
                        let h = format!("SIZE{}", arrow(SortBy::Size));
                        put(
                            buf,
                            body,
                            x + 8u16.saturating_sub(width(&h).get()),
                            head_y,
                            &h,
                            10,
                            muted.patch(bold()),
                        );
                        x += 10;
                    }
                    if when_on {
                        put(
                            buf,
                            body,
                            x,
                            head_y,
                            &format!("MODIFIED{}", arrow(SortBy::Modified)),
                            20,
                            muted.patch(bold()),
                        );
                        x += 20;
                    }
                    if perms_on {
                        put(buf, body, x, head_y, "PERMS", 10, muted.patch(bold()));
                    }
                    let list = Rect::new(
                        body.x,
                        body.y + 1,
                        body.width,
                        body.height.saturating_sub(1),
                    );
                    let n = slots.len();
                    let top = k.top.view(cursor, usize::from(list.height), n);
                    overflow = n > usize::from(list.height);
                    let row_w = list.width.saturating_sub(u16::from(overflow));
                    for (place, y) in (top..n).zip(list.y..list.bottom()) {
                        let rect = Rect::new(list.x, y, row_w, 1);
                        let slot = slots[place];
                        entry_row(buf, rect, slot, place == cursor, &k, name_w);
                        k.hits.push((rect, place));
                        let item = match slot {
                            Slot::At(i) => Some(&items[i]),
                            Slot::Up => None,
                        };
                        let mut x = list.x + 3 + name_w;
                        if kind_on {
                            let w = item.map_or_else(|| "dir".to_owned(), kind_word);
                            put(buf, rect, x + 2, y, &w, 10, muted);
                            x += 12;
                        }
                        if size_on {
                            let s = item.map_or_else(|| "-".to_owned(), size_text);
                            put(
                                buf,
                                rect,
                                x + 8u16.saturating_sub(width(&s).get()),
                                y,
                                &s,
                                10,
                                skin.text(),
                            );
                            x += 10;
                        }
                        if when_on {
                            let w = item
                                .map(|item| when_text(item, skin.zone))
                                .unwrap_or_default();
                            put(buf, rect, x, y, &w, 19, muted);
                            x += 20;
                        }
                        if perms_on {
                            let text = item.map_or_else(|| "drwxr-xr-x".to_owned(), perms_text);
                            draw_perms(buf, rect, (x, y), &text, &skin);
                        }
                    }
                    if overflow {
                        scrollbar(buf, list, (n, top), &skin);
                    }
                }
                View::Tree => {
                    let filtered = k.tree_filter != filter;
                    if !k.tree_fresh || filtered {
                        if filtered && k.tree_follow.is_none() {
                            k.tree_follow = k.tree_lines.get(k.tree_at).map(|l| l.path.clone());
                        }
                        k.tree_filter.clone_from(&filter);
                        let root = dir.clone();
                        let Kept {
                            forest, tree_lines, ..
                        } = &mut *k;
                        *tree_lines =
                            forest.shown(&mut |path: &[String], item: Option<&PathBuf>| {
                                tree_children(path, item, &root, hidden)
                            });
                        k.tree_fresh = true;
                        let first = keep_matches(&mut k.tree_lines, &filter);
                        if filtered && let Some(first) = first {
                            k.tree_follow = None;
                            k.tree_at = first;
                        }
                        if let Some(follow) = k.tree_follow.take()
                            && let Some(at) = k.tree_lines.iter().position(|l| l.path == follow)
                        {
                            k.tree_at = at;
                        }
                    }
                    let n = k.tree_lines.len();
                    k.tree_at = k.tree_at.min(n.saturating_sub(1));
                    let at = k.tree_at;
                    let top = k.top.view(at, rows, n);
                    overflow = n > rows;
                    // The folder itself first, open, then its tree.
                    let name = paths::name_of(&dir);
                    let lines: Vec<Shown<PathBuf>> = k.tree_lines.clone();
                    for (place, y) in (top..n).zip(body.y..body.bottom()) {
                        let line = &lines[place];
                        let rect = Rect::new(body.x, y, body.width, 1);
                        let cursor = place == at;
                        if cursor {
                            buf.set_style(rect, if focused { skin.cursor() } else { Style::new() });
                            put(buf, rect, body.x, y, "▌", 1, skin.ink(skin.glow()));
                        }
                        let mut x = body.x + 1;
                        for _ in 0..line.depth {
                            x += put(
                                buf,
                                rect,
                                x,
                                y,
                                "│ ",
                                2,
                                skin.ink(skin.role(Role::Unfocused)),
                            );
                        }
                        let arrow = match (line.node.branch, line.open) {
                            (false, _) => "  ",
                            (true, true) => "▾ ",
                            (true, false) => "▸ ",
                        };
                        x += put(buf, rect, x, y, arrow, 2, muted);
                        let entry = paths::resolve(&line.node.item);
                        let it = item(entry, false);
                        let style = (cursor && focused).then(|| skin.cursor());
                        draw_name(
                            buf,
                            rect,
                            (x, y),
                            rect.right().saturating_sub(x + 1),
                            &it,
                            &skin,
                            p.mark,
                            style,
                            &[],
                        );
                        k.hits.push((rect, place));
                    }
                    let _ = name;
                }
                View::Folder => {
                    let tile_w: u16 = 16;
                    let tile_h: u16 = 5;
                    let per_row = usize::from((body.width.saturating_sub(2) / tile_w).max(1));
                    k.per_column = 1;
                    k.per_row = per_row;
                    let n = slots.len();
                    let rows_fit = usize::from((body.height / tile_h).max(1));
                    let cur_row = cursor / per_row;
                    let total_rows = n.div_ceil(per_row);
                    let first = k.top.view_of((cursor, 0), cur_row, rows_fit, total_rows);
                    overflow = total_rows > rows_fit;
                    for row in first..(first + rows_fit).min(total_rows) {
                        for c in 0..per_row {
                            let place = row * per_row + c;
                            let Some(Slot::At(i)) = slots.get(place).copied() else {
                                continue;
                            };
                            let x = body.x + 1 + u16::try_from(c).unwrap_or(0) * tile_w;
                            let y = body.y + u16::try_from(row - first).unwrap_or(0) * tile_h;
                            let rect = Rect::new(x, y, tile_w - 1, tile_h);
                            draw_tile(buf, rect, &items[i], place == cursor, focused, &skin);
                            k.hits.push((rect, place));
                        }
                    }
                    // `h` and `l` go along a row, `j` and `k` a row down and up.
                    k.per_column = 1;
                    if overflow {
                        scrollbar(buf, body, (total_rows, first), &skin);
                    }
                }
            }
            if overflow && matches!(view, View::Navigator | View::Tree) {
                let n = if view == View::Tree {
                    k.tree_lines.len()
                } else {
                    slots.len()
                };
                scrollbar(buf, body, (n, k.top.top()), &skin);
            }
            // The bar: the path, or the input line, or a refusal.
            if inner.height > 0 {
                let band = Rect::new(inner.x, bar_y, inner.width, 1);
                if k.search.typing || !query.is_empty() {
                    if !skin.look.plain {
                        buf.set_style(band, skin.ground(skin.role(Role::Bar)));
                    }
                    k.search.draw(buf, band, (band.x + 1, bar_y), "/  ", &skin);
                } else if let Some(why) = &k.denied {
                    let x = band.x
                        + 1
                        + put(
                            buf,
                            band,
                            band.x + 1,
                            bar_y,
                            "DENIED",
                            6,
                            skin.ink(skin.role(Role::Danger)).patch(bold()),
                        );
                    put(buf, band, x + 2, bar_y, why, band.width, skin.text());
                } else {
                    let place = if view == View::Tree {
                        let n = k.tree_lines.len();
                        (n > rows).then(|| format!("{}/{n}", k.tree_at + 1))
                    } else {
                        overflow.then(|| format!("{}/{}", cursor + 1, slots.len()))
                    };
                    let keys = match view {
                        View::List => "hjkl ⏎ / v s",
                        View::Tree => "hjkl ⏎ / v ␣",
                        _ => "hjkl ⏎ / v",
                    };
                    let keys_w = if md { width(keys).get() + 2 } else { 0 };
                    let place_w = place.as_ref().map_or(0, |p| width(p).get() + 2);
                    let room = band.width.saturating_sub(keys_w + place_w + 2);
                    let path = shown_path(&dir, p.home.as_deref());
                    let path = if md { path } else { cut_path(&path, room) };
                    let used = put_fit(
                        buf,
                        band,
                        (band.x + 1, bar_y),
                        &path,
                        room,
                        Shrink::End,
                        muted,
                    );
                    if let Some(place) = place {
                        put(
                            buf,
                            band,
                            band.x + 1 + used + 2,
                            bar_y,
                            &place,
                            place_w,
                            muted,
                        );
                    }
                    if md {
                        let kx = band.right().saturating_sub(width(keys).get() + 1);
                        keys_line(buf, band, (kx, bar_y), keys, &skin);
                    }
                }
            }
            let typing = k.search.typing;
            drop(k);
            let ctl = Ctl {
                kept,
                props: p.clone(),
                bump,
                emit: cx.emitter(),
                dir,
                listing: listings,
                slots: Rc::new(slots),
                view,
            };
            ctl.selected();
            let keys = ctl.clone();
            leaf(painted)
                .focusable(true)
                .typing(typing)
                .on_key(move |key: &KeyEvent| keys.key(key))
                .on_mouse(move |mouse: &MouseEvent| ctl.mouse(mouse))
        }
    }

    /// The permissions, each letter in its colour: a folder in info, a
    /// link in scope, read in yellow, write in danger, run in ok.
    fn draw_perms(buf: &mut Buffer, area: Rect, (x, y): (u16, u16), text: &str, skin: &Skin) {
        let mut at = x;
        for c in text.chars() {
            let style = match c {
                'd' => skin.ink(skin.role(Role::Info)),
                'l' => skin.ink(skin.role(Role::Scope)),
                'r' => skin.ink(skin.role(Role::Warning)),
                'w' => skin.ink(skin.role(Role::Danger)),
                'x' | 's' | 't' => skin.ink(skin.role(Role::Ok)),
                _ => skin.muted(),
            };
            at += put(buf, area, at, y, &c.to_string(), 1, style);
        }
    }

    /// What the navigator's preview shows of an entry.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) enum Previewed {
        /// A folder's entries, each with its count when it's a folder.
        Folder(Vec<(Item, Option<usize>)>),
        /// A file's head, laid out.
        File(Document),
        /// An image, shrunk for the preview, or why it can't be shown.
        #[cfg(feature = "images")]
        Image(Result<i3tui_content::image::Picture, String>),
    }

    /// `path` previewed, within the preview's budget.
    fn read_preview(path: &Path) -> Previewed {
        let entry = paths::resolve(path);
        if entry.folder() {
            let entries = preview::folder(path, false, 10_000).unwrap_or_default();
            return Previewed::Folder(
                entries
                    .into_iter()
                    .take(500)
                    .map(|e| {
                        let count = e
                            .walked()
                            .then(|| paths::listing(&e.path, 10_000).map(|l| l.len()).ok())
                            .flatten();
                        (item(e, false), count)
                    })
                    .collect(),
            );
        }
        #[cfg(feature = "images")]
        if i3tui_content::image::is_image(&entry.name) {
            // Shrunk once here, so each frame lays out few pixels.
            return Previewed::Image(
                i3tui_content::image::Picture::open(path).map(|picture| picture.shrunk(PICTURE)),
            );
        }
        Previewed::File(preview::of_file_in(path, &Budget::PREVIEW))
    }

    /// The longer side of a picture kept for the preview, in pixels.
    #[cfg(feature = "images")]
    const PICTURE: u32 = 400;

    /// The navigator's preview of `item` in `area`.
    #[allow(clippy::too_many_arguments)]
    fn draw_preview(
        buf: &mut Buffer,
        area: Rect,
        item: &Item,
        read: &Previewed,
        skin: &Skin,
        mark: KindMark,
        lg: bool,
        tall: bool,
    ) {
        let x = area.x + 1;
        let room = area.width.saturating_sub(2);
        let mut y = area.y;
        match read {
            Previewed::Folder(entries) => {
                if tall {
                    let folders = entries.iter().filter(|(e, _)| e.entry.folder()).count();
                    let head = format!(
                        "{}/  {folders} folders, {} files",
                        item.entry.name,
                        entries.len() - folders
                    );
                    let band = Rect::new(area.x, y, area.width, 1);
                    if !skin.look.plain {
                        buf.set_style(band, skin.ground(skin.band()));
                    }
                    put(buf, area, x, y, &head, room, skin.text());
                    y += 2;
                }
                for (it, count) in entries {
                    if y >= area.bottom() {
                        break;
                    }
                    let used = draw_name(buf, area, (x, y), room, it, skin, mark, None, &[]);
                    if let Some(count) = count {
                        let count = count.to_string();
                        let cx = (x + used + 2).max(x + 18);
                        put(buf, area, cx, y, &count, room, skin.muted());
                    }
                    y += 1;
                }
            }
            #[cfg(feature = "images")]
            Previewed::Image(picture) => {
                let size = match picture {
                    Ok(_) => i3tui_rows::num::size(item.entry.size),
                    Err(why) => format!("can't be shown: {why}"),
                };
                let head = format!("{}  {size}", item.entry.name);
                put(buf, area, x, y, &head, room, skin.muted());
                y += 2;
                if let Ok(picture) = picture
                    && !skin.look.plain
                {
                    let rows = area.bottom().saturating_sub(y);
                    let halves = picture.halves(room, rows);
                    let mut on = i3tui_kernel::Canvas::over(buf, Rect::new(x, y, room, rows));
                    crate::image::draw_halves(&mut on, (0, 0), &halves);
                }
            }
            Previewed::File(doc) => {
                let mut head = format!(
                    "{}  {}",
                    item.entry.name,
                    i3tui_rows::num::size(item.entry.size)
                );
                if lg {
                    head.push(' ');
                    head.push_str(&when_text(item, skin.zone));
                }
                put(buf, area, x, y, &head, room, skin.muted());
                y += 2;
                for row in doc
                    .wrapped(usize::from(room.max(1)))
                    .into_iter()
                    .map(|(_, l)| l)
                {
                    if y >= area.bottom() {
                        break;
                    }
                    let mut at = x;
                    for (text, role) in &row.spans {
                        at += put(
                            buf,
                            area,
                            at,
                            y,
                            text,
                            (x + room).saturating_sub(at),
                            style_of(skin, *role),
                        );
                    }
                    y += 1;
                }
            }
        }
    }

    /// A name in two lines of `cells`: broken after a `_` or `-`, or
    /// before the extension, and past two lines its end after `…`.
    fn tile_lines(name: &str, cells: u16) -> (String, String) {
        if width(name).get() <= cells {
            return (name.to_owned(), String::new());
        }
        let head = i3tui_text::cells::CellStr::new(name).cut(cells).as_str();
        // Bytes: where the name may break, as byte offsets into it.
        #[allow(clippy::disallowed_methods)]
        let head_len = head.len();
        let breaks: Vec<usize> = name
            .char_indices()
            .filter(|(i, c)| {
                *i > 0
                    && *i <= head_len
                    && (matches!(c, '_' | '-') || (*c == '.' && *i == name.rfind('.').unwrap_or(0)))
            })
            .map(|(i, c)| if c == '.' { i } else { i + c.len_utf8() })
            .filter(|i| *i <= head_len)
            .collect();
        let at = breaks.last().copied().unwrap_or(head_len);
        let (first, rest) = name.split_at(at);
        if width(rest).get() <= cells {
            return (first.to_owned(), rest.to_owned());
        }
        let tail = i3tui_text::cells::CellStr::new(name).last(cells.saturating_sub(1));
        (head.to_owned(), format!("…{tail}"))
    }

    /// A folder view's tile: a dark box with a thin edge, the name at the
    /// left and the size, or a folder's count, at the right.
    fn draw_tile(
        buf: &mut Buffer,
        rect: Rect,
        item: &Item,
        cursor: bool,
        focused: bool,
        skin: &Skin,
    ) {
        let edge = if item.entry.folder() {
            skin.role(Role::Scope)
        } else {
            skin.theme().blended(skin.role(Role::Scope))
        };
        let lines = if cursor {
            Outline::new(skin, ["┌", "╲", "└", "┘", "─", "│"], skin.ink(skin.glow()))
        } else {
            Outline::new(skin, ["┌", "╲", "└", "┘", "─", "│"], skin.ink(edge))
        };
        if cursor && focused && !skin.look.plain {
            buf.set_style(rect, Style::new().bg(skin.role(Role::Column)));
        }
        lines.draw(&mut i3tui_kernel::Canvas::over(buf, rect));
        let room = rect.width.saturating_sub(3);
        let (a, b) = tile_lines(&name_of(item), room);
        let style = name_style(skin, item);
        put(buf, rect, rect.x + 2, rect.y + 1, &a, room, style);
        put(buf, rect, rect.x + 2, rect.y + 2, &b, room, style);
        let size = if item.entry.folder() {
            item.count.map(|c| c.to_string()).unwrap_or_default()
        } else {
            i3tui_rows::num::size(item.entry.size)
        };
        let sx = rect.right().saturating_sub(width(&size).get() + 2);
        put(
            buf,
            rect,
            sx,
            rect.y + 3,
            &size,
            width(&size).get(),
            skin.muted(),
        );
    }
}
