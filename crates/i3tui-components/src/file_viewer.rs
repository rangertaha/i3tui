//! File viewer: one file, in the view that fits its kind. See
//! docs/components/file-viewer.md.

use std::path::{Path, PathBuf};

use i3tui_kernel::{Callback, Element, KeyAction, element};

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::file_browser::{FileOpen, FileSelected};

/// Which of a file browser's events a viewer follows.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Follow {
    #[default]
    Off,
    Both,
    Selects,
    Opens,
}

/// An event a [`FileViewer`] can follow: [`FileSelected`] or
/// [`FileOpen`].
pub trait Followed: sealed::Sealed + 'static {
    #[doc(hidden)]
    const FOLLOW: Follow;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::FileSelected {}
    impl Sealed for super::FileOpen {}
}

impl Followed for FileSelected {
    const FOLLOW: Follow = Follow::Selects;
}

impl Followed for FileOpen {
    const FOLLOW: Follow = Follow::Opens;
}

/// One file, shown with the view that fits its kind: Markdown, a table,
/// an inspector, a log, numbered lines, or a binary file's first bytes.
#[derive(Clone)]
pub struct FileViewer {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    path: Option<PathBuf>,
    follow: Follow,
    numbers: bool,
    wrap: bool,
    border: Border,
    on_close: Option<Callback<PathBuf>>,
    on_error: Option<Callback<String>>,
}

impl FileViewer {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("down", &["j", "Down"], "a line down"),
        KeyAction::new("up", &["k", "Up"], "a line up"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new("page-up", &["PageUp", "Ctrl-b"], "a page up"),
        KeyAction::new("first", &["Home", "g g"], "the top"),
        KeyAction::new("last", &["G", "End"], "the end"),
        KeyAction::new("wrap", &["w"], "wrap long lines or not"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("close", &["Esc"], "clear the search, or close the file"),
    ];

    /// A viewer with nothing to show yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                path: None,
                follow: Follow::Off,
                numbers: true,
                wrap: false,
                border: Border::Auto,
                on_close: None,
                on_error: None,
            },
            common: Common::default(),
        }
    }

    /// The file to show.
    #[must_use]
    pub fn path(mut self, path: impl AsRef<Path>) -> Self {
        self.props.path = Some(path.as_ref().to_path_buf());
        self
    }

    /// Shows the file in the last [`FileSelected`] or [`FileOpen`] on the
    /// bus.
    #[must_use]
    pub fn follow_bus(mut self) -> Self {
        self.props.follow = Follow::Both;
        self
    }

    /// Follows only `E`: `follow_on::<FileOpen>()`, so moving a browser's
    /// cursor doesn't change what it shows.
    #[must_use]
    pub fn follow_on<E: Followed>(mut self) -> Self {
        self.props.follow = E::FOLLOW;
        self
    }

    /// Numbers on text files. On by default.
    #[must_use]
    pub fn line_numbers(mut self, numbers: bool) -> Self {
        self.props.numbers = numbers;
        self
    }

    /// Long lines wrapped. Off by default, and `w` switches it.
    #[must_use]
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.props.wrap = wrap;
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Called with the file's path when it's closed with `Esc`.
    #[must_use]
    pub fn on_close(mut self, f: impl Fn(&Path) + 'static) -> Self {
        self.props.on_close = Some(Callback::new(move |p: PathBuf| f(&p)));
        self
    }

    /// Called with what went wrong when the file couldn't be read. The
    /// viewer shows it too.
    #[must_use]
    pub fn on_error(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.props.on_error = Some(Callback::new(move |e: String| f(&e)));
        self
    }

    common_options!();
}

impl Default for FileViewer {
    fn default() -> Self {
        Self::new()
    }
}

impl From<FileViewer> for Element {
    fn from(viewer: FileViewer) -> Self {
        viewer.common.apply(element(imp::FileViewer, viewer.props))
    }
}

/// What a file reads as, by its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Read {
    Text {
        text: String,
        size: u64,
        cut: bool,
    },
    Binary {
        head: Vec<u8>,
        size: u64,
    },
    /// An image, drawn by an Image (the `images` feature).
    #[cfg_attr(not(feature = "images"), allow(dead_code))]
    Image {
        size: u64,
    },
    Failed(String),
}

/// The most of a file a viewer reads.
pub(crate) const VIEW: usize = 8 << 20;

/// The file at `path`, read within [`VIEW`]. An archive is its members,
/// listed from its headers as the file browser's preview lists them, and
/// an image is drawn, with the `images` feature.
pub(crate) fn read(path: &Path) -> Read {
    let name = i3tui_content::paths::name_of(path).to_lowercase();
    let entry = i3tui_content::paths::resolve(path);
    if entry.kind == i3tui_content::paths::Kind::File {
        if [".zip", ".tar", ".tar.gz", ".tgz", ".gz"]
            .iter()
            .any(|end| name.ends_with(end))
        {
            let listing = i3tui_content::preview::of_file(path);
            let text: Vec<String> = listing
                .lines
                .iter()
                .map(i3tui_content::doc::Line::text)
                .collect();
            return Read::Text {
                text: text.join("\n"),
                size: entry.size,
                cut: false,
            };
        }
        #[cfg(feature = "images")]
        if i3tui_content::image::is_image(&name) {
            return Read::Image { size: entry.size };
        }
    }
    match i3tui_content::preview::head(path, VIEW) {
        Err(e) => Read::Failed(format!("can't read {}\n{e}", path.display())),
        Ok((bytes, size)) => match i3tui_content::preview::text_of(&bytes) {
            Some(text) => Read::Text {
                text: text.into_owned(),
                size,
                cut: size > VIEW as u64,
            },
            None => Read::Binary {
                head: bytes.into_iter().take(4096).collect(),
                size,
            },
        },
    }
}

/// The kind a file's name says, as the bar names it.
pub(crate) fn kind_of(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default()
}

/// The kind's name in the bar: `MARKDOWN`, `RUST`, `TEXT`.
pub(crate) fn kind_name(kind: &str) -> String {
    let name = match kind {
        "md" | "markdown" => "markdown",
        "rs" => "rust",
        "py" => "python",
        "js" => "javascript",
        "ts" => "typescript",
        "sh" | "bash" | "zsh" => "shell",
        "toml" => "toml",
        "json" => "json",
        "csv" => "csv",
        "tsv" => "tsv",
        "log" => "log",
        "yaml" | "yml" => "yaml",
        "c" | "h" => "c",
        "go" => "go",
        "" => "text",
        other => other,
    };
    name.to_uppercase()
}

/// What a binary file's first bytes say it is.
pub(crate) fn magic(head: &[u8]) -> Option<&'static str> {
    let starts = |m: &[u8]| head.starts_with(m);
    if starts(b"\x7fELF") {
        Some(match head.get(4) {
            Some(2) => "ELF 64-bit",
            _ => "ELF 32-bit",
        })
    } else if starts(b"\x89PNG") {
        Some("PNG image")
    } else if starts(b"\xff\xd8\xff") {
        Some("JPEG image")
    } else if starts(b"GIF8") {
        Some("GIF image")
    } else if starts(b"PK\x03\x04") {
        Some("zip")
    } else if starts(b"%PDF") {
        Some("PDF")
    } else if starts(b"\x1f\x8b") {
        Some("gzip")
    } else if starts(b"MZ") {
        Some("Windows program")
    } else {
        None
    }
}

/// `text` read as rows of comma or tab separated fields, quotes kept to
/// their field.
pub(crate) fn fields(text: &str, sep: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            // Only as a field's first: `5" pipe` has an inch in it.
            '"' if field.is_empty() => quoted = true,
            c if c == sep && !quoted => row.push(std::mem::take(&mut field)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            '\r' if !quoted => {}
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

mod imp {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::Arc;

    use i3tui_content::doc::Document;
    use i3tui_kernel::{
        Children, Component, Cx, Element, Handled, KeyCode, KeyEvent, Layout, Limits, Mods,
        MouseEvent, Size, Stack, State, Task, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;
    use serde_json::json;

    use super::{Follow, Props, Read, fields, kind_name, kind_of, magic, read};
    use crate::base::{Shrink, Skin, bold, fire, put, put_fit};
    use crate::card::Border;
    use crate::file_browser::{FileOpen, FileSelected};
    use crate::markdown::style_of;
    use crate::plot::{Boxed, Painted, keys_line};
    use crate::reading::{
        Pending, Search, Typed, cut_middle, hit_style, motion, put_marked, scrollbar, wheel,
    };
    use crate::{Column, Inspector, LogView, Markdown, StreamTable};
    use i3tui_text::cells::{CellStr, width};

    pub(super) struct FileViewer;

    /// The frame in back, the view inside its lines and over its bar.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Inset {
        top: u16,
        side: u16,
        bottom: u16,
    }

    impl Layout for Inset {
        fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
            limits.max
        }

        fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
            out.push(area);
            let inner = Rect::new(
                area.x + self.side,
                area.y + self.top,
                area.width.saturating_sub(self.side * 2),
                area.height.saturating_sub(self.top + self.bottom),
            );
            for _ in 1..children.len() {
                out.push(inner);
            }
        }
    }

    /// What a text view keeps between frames.
    #[derive(Default)]
    struct Kept {
        top: usize,
        wrap: Option<bool>,
        pending: Pending,
        search: Search,
        hits: Vec<(usize, (usize, usize))>,
        /// With wrap on, each drawn row's line and the bytes of it there.
        spans: Vec<(usize, (usize, usize))>,
        /// The line to have at the top once it's laid out again.
        stay: Option<usize>,
        hit: usize,
        page: usize,
        rows: usize,
        /// The file it's of: another starts afresh.
        of: Option<PathBuf>,
        /// The file whose error `on_error` heard.
        told: Option<PathBuf>,
    }

    impl Kept {
        /// The drawn row byte `at` of line `n` is in.
        fn row_of(&self, n: usize, at: usize) -> usize {
            self.spans
                .iter()
                .rposition(|(line, (from, _))| *line == n && *from <= at)
                .unwrap_or(n)
        }

        /// The drawn row of match `i`.
        fn hit_row(&self, i: usize) -> usize {
            let (n, (at, _)) = self.hits.get(i).copied().unwrap_or_default();
            self.row_of(n, at)
        }

        /// Scrolls to the match it's on.
        fn show_hit(&mut self) {
            self.top = self.hit_row(self.hit).saturating_sub(self.page / 3);
        }
    }

    /// A text file laid out: a view of its kind, or numbered lines.
    #[derive(Clone)]
    enum Laid {
        Nothing,
        View(Element),
        Lines(Rc<Document>, Rc<Vec<String>>),
    }

    /// `text` as its `kind` is shown.
    fn lay_out(text: &str, kind: &str, name: &str) -> Laid {
        match kind {
            "md" | "markdown" => Laid::View(Markdown::new(text).border(Border::None).into()),
            "log" => Laid::View(LogView::new(text.lines()).border(Border::None).into()),
            "csv" | "tsv" => Laid::View(sheet(text, if kind == "tsv" { '\t' } else { ',' })),
            _ => {
                if kind == "json"
                    && let Ok(value) = serde_json::from_str::<serde_json::Value>(text)
                {
                    let root = name.rsplit_once('.').map_or(name, |(n, _)| n);
                    let view = Inspector::new(value).title(root).border(Border::None);
                    return Laid::View(view.into());
                }
                // Numbered lines, coloured by kind with the `highlight`
                // feature.
                let doc = i3tui_content::preview::of_text(text, Some(kind));
                let plain = text.lines().map(ToOwned::to_owned).collect();
                Laid::Lines(Rc::new(doc), Rc::new(plain))
            }
        }
    }

    /// Rows of fields split at `sep` as a table, the first its headings.
    fn sheet(text: &str, sep: char) -> Element {
        let mut rows = fields(text, sep).into_iter();
        let head = rows.next().unwrap_or_default();
        let columns: Vec<Column> = head
            .iter()
            .enumerate()
            .map(|(i, h)| Column::new(h.to_uppercase()).key(format!("c{i}")))
            .collect();
        let values: Vec<serde_json::Value> = rows
            .enumerate()
            .map(|(n, row)| {
                let mut v = json!({ "key": n });
                for (i, cell) in row.into_iter().enumerate() {
                    v[format!("c{i}")] = json!(cell);
                }
                v
            })
            .collect();
        StreamTable::new(columns)
            .rows(values)
            .border(Border::None)
            .headings(crate::Headings::Always)
            .bar(false)
            .into()
    }

    /// What says a file was too big to read whole.
    fn cut_said() -> String {
        format!(
            "cut: the first {} read",
            i3tui_rows::num::size(super::VIEW as u64)
        )
    }

    /// `line` wrapped to `room` cells, as the bytes each piece takes.
    // Bytes, to cut the line by: none of it is measured.
    #[allow(clippy::disallowed_methods)]
    fn pieces(line: &str, room: u16) -> Vec<(usize, usize)> {
        let mut from = 0;
        CellStr::new(line)
            .wrap(room)
            .map(String::from)
            .map(|piece| {
                // The spaces at a break are in neither piece.
                let at = line
                    .get(from..)
                    .and_then(|rest| rest.find(piece.as_str()))
                    .map_or(from, |skipped| from + skipped);
                from = (at + piece.len()).min(line.len());
                (at, from)
            })
            .collect()
    }

    #[derive(Clone)]
    struct Ctl {
        kept: Rc<RefCell<Kept>>,
        bump: State<u64>,
        path: Option<PathBuf>,
        on_close: Option<i3tui_kernel::Callback<PathBuf>>,
        lines: Option<Rc<Vec<String>>>,
    }

    impl Ctl {
        fn redraw(&self) {
            self.bump.set(self.bump.get().wrapping_add(1));
        }

        fn find(&self, k: &mut Kept) {
            let Some(lines) = &self.lines else { return };
            let query = k.search.query();
            k.hits = lines
                .iter()
                .enumerate()
                .flat_map(|(n, line)| {
                    i3tui_content::doc::found_in(&query, line)
                        .into_iter()
                        .map(move |r| (n, r))
                })
                .collect();
            k.hit = (0..k.hits.len())
                .find(|i| k.hit_row(*i) >= k.top)
                .unwrap_or(0);
            if !k.hits.is_empty() {
                k.show_hit();
            }
        }

        /// The keys every view shares: `w` and `Esc`.
        fn shared(&self, key: &KeyEvent) -> Handled {
            let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
            match key.code {
                KeyCode::Char('w') if plain => {
                    let mut k = self.kept.borrow_mut();
                    k.wrap = Some(!k.wrap.unwrap_or(false));
                    k.stay = Some(k.spans.get(k.top).map_or(k.top, |(line, _)| *line));
                    drop(k);
                    self.redraw();
                }
                KeyCode::Esc if key.mods.is_empty() => {
                    if let Some(path) = &self.path {
                        fire(self.on_close.as_ref(), path.clone());
                    }
                }
                _ => return Handled::No,
            }
            Handled::Yes
        }

        /// The keys of the numbered lines and the hex view.
        fn key(&self, key: &KeyEvent) -> Handled {
            let mut k = self.kept.borrow_mut();
            if k.search.typing {
                match k.search.key(key) {
                    Typed::Changed => self.find(&mut k),
                    Typed::Done => {}
                    Typed::Cancelled => k.hits.clear(),
                    Typed::Ignored => return Handled::No,
                }
                drop(k);
                self.redraw();
                return Handled::Yes;
            }
            let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
            let searching = !k.hits.is_empty();
            match key.code {
                KeyCode::Char('/') if plain && self.lines.is_some() => k.search.start(),
                KeyCode::Char('n') if plain && searching => {
                    k.hit = (k.hit + 1) % k.hits.len();
                    k.show_hit();
                }
                KeyCode::Char('N') if plain && searching => {
                    k.hit = (k.hit + k.hits.len() - 1) % k.hits.len();
                    k.show_hit();
                }
                KeyCode::Esc if searching || !k.search.query().is_empty() => {
                    k.search.clear();
                    k.hits.clear();
                }
                _ => {
                    let last = k.rows.saturating_sub(k.page.max(1));
                    let (top, page) = (k.top, k.page);
                    let Some(to) = motion(key, &mut k.pending, top, last + 1, page) else {
                        drop(k);
                        return self.shared(key);
                    };
                    k.top = to;
                }
            }
            drop(k);
            self.redraw();
            Handled::Yes
        }

        fn mouse(&self, mouse: &MouseEvent) -> Handled {
            let Some(by) = wheel(mouse) else {
                return Handled::No;
            };
            let mut k = self.kept.borrow_mut();
            let last = k.rows.saturating_sub(k.page.max(1));
            k.top = k.top.saturating_add_signed(by).min(last);
            drop(k);
            self.redraw();
            Handled::Yes
        }
    }

    /// `head` as hex: eight bytes a row, the offset, the bytes and what
    /// of them is text.
    fn hex_rows(head: &[u8]) -> Vec<String> {
        head.chunks(8)
            .enumerate()
            .map(|(n, chunk)| {
                let bytes: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
                let text: String = chunk
                    .iter()
                    .map(|b| {
                        if b.is_ascii_graphic() || *b == b' ' {
                            char::from(*b)
                        } else {
                            '.'
                        }
                    })
                    .collect();
                format!("{:08x}  {:<23}  |{text}|", n * 8, bytes.join(" ")) // ascii: hex
            })
            .collect()
    }

    impl Component for FileViewer {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::FileViewer::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let bump = cx.use_state(|| 0u64);
            let _ = bump.get();
            let shown = crate::base::use_follow(cx, &p.path);
            let follow = p.follow;
            cx.use_subscribe(move |e: &FileSelected| {
                if matches!(follow, Follow::Both | Follow::Selects) {
                    shown.set(Some(e.path.clone()));
                }
            });
            cx.use_subscribe(move |e: &FileOpen| {
                if matches!(follow, Follow::Both | Follow::Opens) {
                    shown.set(Some(e.path.clone()));
                }
            });
            let path = shown.get();
            let task = cx.use_task(path.clone(), |path| {
                let path = path.clone();
                async move { path.map(|p| Arc::new(read(&p))) }
            });
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::default())))
                .borrow()
                .clone();
            {
                let mut k = kept.borrow_mut();
                if k.of != path {
                    *k = Kept {
                        wrap: k.wrap,
                        told: k.told.take(),
                        of: path.clone(),
                        ..Kept::default()
                    };
                }
            }
            let name = path
                .as_deref()
                .map(i3tui_content::paths::name_of)
                .unwrap_or_default();
            let kind = path.as_deref().map(kind_of).unwrap_or_default();
            let read_now = match &task {
                Task::Done(r) => r.clone(),
                Task::Pending => None,
            };
            // Laid out once a read, not on each draw: a big file takes a while.
            let of = read_now.as_ref().map(|r| Arc::as_ptr(r).addr());
            let laid = cx.use_memo((path.clone(), of), || match read_now.as_deref() {
                Some(Read::Text { text, .. }) => lay_out(text, &kind, &name),
                _ => Laid::Nothing,
            });
            let failed = matches!(read_now.as_deref(), Some(Read::Failed(_)));
            let edge = u16::from(p.border != Border::None);
            let title = cut_middle(&name, area.width.saturating_sub(6));
            let boxed = Boxed::new(cx, &skin, p.border, Some(&title));
            let md = skin.bp >= Breakpoint::Md;
            let xs = skin.bp < Breakpoint::Sm;
            let wrap_on = kept.borrow().wrap.unwrap_or(p.wrap);
            {
                let mut k = kept.borrow_mut();
                if k.wrap.is_none() {
                    k.wrap = Some(p.wrap);
                }
            }
            let label = match read_now.as_deref() {
                Some(Read::Binary { .. }) => "BINARY".to_owned(),
                Some(Read::Image { .. }) => "IMAGE".to_owned(),
                Some(Read::Failed(_)) => "TEXT".to_owned(),
                _ => kind_name(&kind),
            };
            let size = match read_now.as_deref() {
                Some(
                    Read::Text { size, .. } | Read::Binary { size, .. } | Read::Image { size },
                ) => i3tui_rows::num::size(*size),
                _ => String::new(),
            };

            // The frame and the bar, in back.
            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = if failed {
                let lines = crate::base::Outline::new(
                    &skin,
                    p.border.glyphs().unwrap_or(["┌", "┐", "└", "┘", "─", "│"]),
                    skin.ink(skin.role(Role::Danger)),
                );
                lines.draw(&mut i3tui_kernel::Canvas::over(buf, whole));
                put(
                    buf,
                    whole,
                    2,
                    0,
                    &format!(" {title} "),
                    whole.width.saturating_sub(4),
                    skin.ink(skin.role(Role::Danger)).patch(bold()),
                );
                Rect::new(
                    1,
                    1,
                    whole.width.saturating_sub(2),
                    whole.height.saturating_sub(2),
                )
            } else {
                boxed.draw(buf, whole, focused)
            };
            let bar_y = inner.bottom().saturating_sub(1);
            let band = Rect::new(inner.x, bar_y, inner.width, 1);
            if inner.height > 0 {
                let ground = if skin.look.plain {
                    Style::new()
                } else {
                    skin.ground(skin.band())
                };
                buf.set_style(band, ground);
                let kind_text = if xs {
                    label.chars().next().map(String::from).unwrap_or_default()
                } else {
                    label.clone()
                };
                let mut x = band.x + 1;
                x += put(
                    buf,
                    band,
                    x,
                    bar_y,
                    &kind_text,
                    band.width,
                    skin.text().patch(bold()),
                );
                if md && !size.is_empty() {
                    x += 3;
                    let shown = match read_now.as_deref() {
                        Some(Read::Binary { head, .. }) => magic(head)
                            .map(|m| format!("{m}  {size}"))
                            .unwrap_or(size.clone()),
                        _ => size.clone(),
                    };
                    put(
                        buf,
                        band,
                        x,
                        bar_y,
                        &shown,
                        band.right().saturating_sub(x),
                        skin.muted(),
                    );
                }
                let keys = match (failed, kind.as_str(), read_now.as_deref()) {
                    (true, _, _) => "⎋",
                    (_, "json", _) => "hjkl y ⎋",
                    (_, "log", _) => "jk g G f ⎋",
                    (_, _, Some(Read::Text { .. }))
                        if !matches!(kind.as_str(), "md" | "markdown" | "csv" | "tsv") =>
                    {
                        "jk g G w ⎋"
                    }
                    _ => "jk g G ⎋",
                };
                if md || failed {
                    let kx = band.right().saturating_sub(width(keys).get() + 1);
                    keys_line(buf, band, (kx, bar_y), keys, &skin);
                }
            }
            let body = Rect::new(
                inner.x,
                inner.y,
                inner.width,
                inner.height.saturating_sub(1),
            );
            let ctl_lines;
            let mut child: Option<Element> = None;
            // A row under a view of its own, that the file was cut.
            let mut cut_row = 0;
            let mut k = kept.borrow_mut();
            match read_now.as_deref() {
                None => {
                    let text = if path.is_some() { "reading" } else { "no file" };
                    put(
                        buf,
                        body,
                        body.x + 1,
                        body.y,
                        text,
                        body.width,
                        skin.muted(),
                    );
                    ctl_lines = None;
                }
                Some(Read::Failed(why)) => {
                    let mut y = body.y + 1;
                    for line in why.lines() {
                        put(
                            buf,
                            body,
                            body.x + 1,
                            y,
                            line,
                            body.width.saturating_sub(2),
                            skin.text(),
                        );
                        y += 1;
                    }
                    put(
                        buf,
                        body,
                        body.x + 1,
                        y + 1,
                        "Esc to close",
                        body.width,
                        skin.muted(),
                    );
                    ctl_lines = None;
                }
                Some(Read::Binary { head, .. }) => {
                    let rows = hex_rows(head);
                    k.rows = rows.len();
                    k.page = usize::from(body.height);
                    let top = k.top.min(k.rows.saturating_sub(k.page));
                    for (row, y) in rows.iter().skip(top).zip(body.y..body.bottom()) {
                        put(
                            buf,
                            body,
                            body.x + 1,
                            y,
                            row,
                            body.width.saturating_sub(2),
                            skin.text(),
                        );
                    }
                    ctl_lines = None;
                }
                Some(Read::Image { .. }) => {
                    #[cfg(feature = "images")]
                    if let Some(path) = &path {
                        child = Some(crate::Image::open(path).into());
                    }
                    ctl_lines = None;
                }
                Some(Read::Text { cut, .. }) => match &laid {
                    Laid::Nothing => ctl_lines = None,
                    Laid::View(view) => {
                        child = Some(view.clone());
                        if *cut && body.height > 1 {
                            cut_row = 1;
                            let y = body.bottom() - 1;
                            let room = body.width.saturating_sub(2);
                            put(buf, body, body.x + 1, y, &cut_said(), room, skin.muted());
                        }
                        ctl_lines = None;
                    }
                    Laid::Lines(doc, plain) => {
                        // Bytes: a count's digits are ASCII.
                        #[allow(clippy::disallowed_methods)]
                        let digits = u16::try_from(plain.len().max(1).to_string().len())
                            .unwrap_or(4)
                            .max(3);
                        let num_w = if p.numbers { digits + 2 } else { 0 };
                        let text_w = body.width.saturating_sub(num_w + 2);
                        // Each drawn row: its line, and with wrap on the bytes
                        // of it there.
                        k.spans = if wrap_on {
                            let cut = |(n, l): (usize, &String)| {
                                pieces(l, text_w).into_iter().map(move |at| (n, at))
                            };
                            plain.iter().enumerate().flat_map(cut).collect()
                        } else {
                            Vec::new()
                        };
                        let rows: Vec<(usize, Option<(usize, usize)>)> = if wrap_on {
                            k.spans.iter().map(|(n, at)| (*n, Some(*at))).collect()
                        } else {
                            (0..plain.len()).map(|n| (n, None)).collect()
                        };
                        if let Some(line) = k.stay.take() {
                            k.top = k.row_of(line, 0);
                        }
                        k.rows = rows.len() + usize::from(*cut);
                        k.page = usize::from(body.height);
                        let top = k.top.min(k.rows.saturating_sub(k.page));
                        k.top = top;
                        let hit = hit_style(&skin);
                        let mut last_line = None;
                        for ((n, piece), y) in rows.iter().skip(top).zip(body.y..body.bottom()) {
                            if p.numbers && last_line != Some(*n) {
                                let num = (n + 1).to_string();
                                let pad = digits.saturating_sub(width(&num).get());
                                put(buf, body, body.x + 1 + pad, y, &num, digits, skin.muted());
                            }
                            last_line = Some(*n);
                            let x = body.x + 1 + num_w;
                            let marks: Vec<(usize, usize)> = k
                                .hits
                                .iter()
                                .filter(|(l, _)| l == n)
                                .map(|(_, r)| *r)
                                .collect();
                            if let Some((from, to)) = *piece {
                                let text = plain.get(*n).and_then(|l| l.get(from..to));
                                let text = text.unwrap_or_default();
                                // A match over a break is marked in both rows.
                                let marks: Vec<(usize, usize)> = marks
                                    .iter()
                                    .map(|(a, b)| {
                                        (a.max(&from) - from, b.min(&to).saturating_sub(from))
                                    })
                                    .filter(|(a, b)| a < b)
                                    .collect();
                                put_marked(
                                    buf,
                                    body,
                                    (x, y),
                                    text,
                                    text_w,
                                    skin.text(),
                                    &marks,
                                    hit,
                                );
                            } else {
                                {
                                    let mut at = x;
                                    if let Some(line) = doc.lines.get(*n) {
                                        for (span, role) in &line.spans {
                                            let room = (x + text_w).saturating_sub(at);
                                            at += put_fit(
                                                buf,
                                                body,
                                                (at, y),
                                                span,
                                                room,
                                                Shrink::End,
                                                style_of(&skin, *role),
                                            );
                                        }
                                    }
                                    if let Some(line) = plain.get(*n) {
                                        crate::reading::mark(
                                            buf,
                                            body,
                                            (x, y),
                                            line,
                                            text_w,
                                            &marks,
                                            hit,
                                        );
                                    }
                                }
                            }
                        }
                        if *cut {
                            let y = body.y
                                + u16::try_from(rows.len().saturating_sub(top)).unwrap_or(u16::MAX);
                            if y < body.bottom() {
                                let said = cut_said();
                                put(
                                    buf,
                                    body,
                                    body.x + 1 + num_w,
                                    y,
                                    &said,
                                    text_w,
                                    skin.muted(),
                                );
                            }
                        }
                        if k.rows > usize::from(body.height) {
                            scrollbar(buf, body, (k.rows, top), &skin);
                        }
                        ctl_lines = Some(Rc::clone(plain));
                    }
                },
            }
            if k.search.typing || !k.search.query().is_empty() {
                let shade = if skin.look.plain {
                    Style::new()
                } else {
                    skin.ground(skin.band())
                };
                buf.set_style(band, shade);
                for x in band.x..band.right() {
                    put(buf, band, x, bar_y, " ", 1, shade);
                }
                k.search.draw(buf, band, (band.x + 1, bar_y), "/ ", &skin);
                let count = if k.hits.is_empty() {
                    "no match".to_owned()
                } else {
                    format!("{} of {}", k.hit + 1, k.hits.len())
                };
                let cxx = band.right().saturating_sub(width(&count).get() + 2);
                put(
                    buf,
                    band,
                    cxx,
                    bar_y,
                    &count,
                    width(&count).get(),
                    skin.muted(),
                );
            }
            let typing = k.search.typing;
            drop(k);
            let ctl = Ctl {
                kept,
                bump,
                path: path.clone(),
                on_close: p.on_close.clone(),
                lines: ctl_lines,
            };
            if let Some(Read::Failed(why)) = read_now.as_deref() {
                let mut k = ctl.kept.borrow_mut();
                if k.told != path {
                    k.told.clone_from(&path);
                    drop(k);
                    fire(p.on_error.as_ref(), why.clone());
                }
            } else if read_now.is_some() {
                // Another was read since: failing again is said again.
                ctl.kept.borrow_mut().told = None;
            }
            if let Some(view) = child {
                // Another file's view is another view, not this one kept.
                let view = view.key(
                    path.as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                );
                {
                    let keys = ctl.clone();
                    Element::from(Stack::new().child(leaf(painted)).child(view))
                        .layout(Inset {
                            top: edge,
                            side: edge,
                            bottom: edge + 1 + cut_row,
                        })
                        .on_key(move |key: &KeyEvent| keys.shared(key))
                }
            } else {
                let keys = ctl.clone();
                leaf(painted)
                    .focusable(true)
                    .typing(typing)
                    .on_key(move |key: &KeyEvent| keys.key(key))
                    .on_mouse(move |mouse: &MouseEvent| ctl.mouse(mouse))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fields;

    #[test]
    fn a_quote_inside_a_field_is_a_quote() {
        assert_eq!(
            fields("5\" pipe,10\n3\" pipe,4\n", ','),
            [["5\" pipe", "10"], ["3\" pipe", "4"]]
        );
        assert_eq!(
            fields("\"a, b\",\"say \"\"hi\"\"\"\n\"\",c\n", ','),
            [["a, b", "say \"hi\""], ["", "c"]]
        );
    }
}
