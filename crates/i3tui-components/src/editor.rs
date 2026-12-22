//! Editor: a text file open for editing in a pane. Your editor in a
//! Terminal when it's installed, else the built-in one on the shared
//! text engine, with vim's keys from the same place the Textarea gets
//! them. See docs/components/editor.md.

use std::path::{Path, PathBuf};

use i3tui_kernel::{Coalesce, Element, element};

use crate::base::{Common, common_options};
use crate::card::Border;
use i3tui_kernel::KeyAction;

/// How lines are numbered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineNumbers {
    /// Each line by its number.
    #[default]
    Absolute,
    /// Each line by how far it is from the cursor's.
    Relative,
    /// No numbers.
    Off,
}

/// The text changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextChanged {
    /// The file, if it has one.
    pub path: Option<PathBuf>,
    /// Counts the changes.
    pub version: u64,
}

impl Coalesce for TextChanged {}

/// It was saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSaved {
    /// The file.
    pub path: PathBuf,
}

/// Vim's mode changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeChanged {
    /// The mode it left: `NORMAL` or `INSERT`.
    pub from: &'static str,
    /// The mode it's in.
    pub to: &'static str,
}

/// The cursor moved. One a frame, the latest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorMoved {
    /// Its line, from 1.
    pub line: usize,
    /// Its column, from 1.
    pub column: usize,
}

impl Coalesce for CursorMoved {}

/// A save or a change was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDenied {
    /// What was tried: `save` or `change`.
    pub action: &'static str,
    /// The file, if it has one.
    pub path: Option<PathBuf>,
    /// Why, in words.
    pub reason: String,
}

/// Which editor it is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Which {
    /// Neovim, or ours without it.
    Neovim,
    /// Ours.
    Builtin,
    /// This program, or ours without it.
    Program(String),
    /// `$VISUAL`, then `$EDITOR`, or ours.
    Env,
}

/// A text file, open for editing.
#[derive(Clone)]
pub struct Editor {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    which: Which,
    path: Option<PathBuf>,
    text: Option<String>,
    args: Vec<String>,
    vim: bool,
    language: Option<String>,
    numbers: LineNumbers,
    tab_width: u8,
    read_only: bool,
    border: Border,
}

impl Editor {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new("save", &["Ctrl-s"], "save the file")];

    fn of(which: Which, path: Option<PathBuf>, text: Option<String>) -> Self {
        Self {
            props: Props {
                which,
                path,
                text,
                args: Vec::new(),
                vim: true,
                language: None,
                numbers: LineNumbers::Absolute,
                tab_width: 4,
                read_only: false,
                border: Border::Auto,
            },
            common: Common::default(),
        }
    }

    /// `path` in Neovim, or in the built-in editor without it.
    #[must_use]
    pub fn open(path: impl AsRef<Path>) -> Self {
        Self::of(Which::Neovim, Some(path.as_ref().to_path_buf()), None)
    }

    /// `path` in the built-in editor.
    #[must_use]
    pub fn builtin(path: impl AsRef<Path>) -> Self {
        Self::of(Which::Builtin, Some(path.as_ref().to_path_buf()), None)
    }

    /// `path` in `command`, like `vim` or `nano`, run in a Terminal; the
    /// built-in editor when it isn't installed.
    #[must_use]
    pub fn program(command: &str, path: impl AsRef<Path>) -> Self {
        Self::of(
            Which::Program(command.to_owned()),
            Some(path.as_ref().to_path_buf()),
            None,
        )
    }

    /// `path` in `$VISUAL`, then `$EDITOR`, then the built-in editor.
    #[must_use]
    pub fn from_env(path: impl AsRef<Path>) -> Self {
        Self::of(Which::Env, Some(path.as_ref().to_path_buf()), None)
    }

    /// Text that isn't a file yet, in the built-in editor.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self::of(Which::Builtin, None, Some(text.into()))
    }

    /// More arguments for the program, before the file.
    #[must_use]
    pub fn args<'a>(mut self, args: impl IntoIterator<Item = &'a str>) -> Self {
        self.props.args = args.into_iter().map(str::to_owned).collect();
        self
    }

    /// Vim's keys and modes, or plain keys. On by default.
    #[must_use]
    pub fn vim(mut self, vim: bool) -> Self {
        self.props.vim = vim;
        self
    }

    /// Which syntax colours, by a file extension like `rs`. The file's
    /// own by default.
    #[must_use]
    pub fn language(mut self, language: &str) -> Self {
        self.props.language = Some(language.to_owned());
        self
    }

    /// How lines are numbered. `Absolute` by default.
    #[must_use]
    pub fn line_numbers(mut self, numbers: LineNumbers) -> Self {
        self.props.numbers = numbers;
        self
    }

    /// Spaces a tab takes. 4 by default.
    #[must_use]
    pub fn tab_width(mut self, width: u8) -> Self {
        self.props.tab_width = width.max(1);
        self
    }

    /// Can be read, searched and copied, not changed.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.props.read_only = read_only;
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    common_options!();
}

impl From<Editor> for Element {
    fn from(editor: Editor) -> Self {
        editor.common.apply(element(imp::Editor, editor.props))
    }
}

/// The program `which` asks for, with its arguments, when it's
/// installed. A value from the environment is split at spaces and run
/// as words, never read by a shell.
fn program_for(
    which: &Which,
    path: Option<&Path>,
    args: &[String],
) -> Option<crate::term::Program> {
    let words: Vec<String> = match which {
        Which::Builtin => return None,
        Which::Neovim => vec!["nvim".into()],
        Which::Program(command) => vec![command.clone()],
        Which::Env => {
            let value = std::env::var("VISUAL")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .or_else(|| {
                    std::env::var("EDITOR")
                        .ok()
                        .filter(|v| !v.trim().is_empty())
                })?;
            value.split_whitespace().map(str::to_owned).collect()
        }
    };
    let (command, own) = words.split_first()?;
    if !crate::term::installed(command) {
        return None;
    }
    let mut all: Vec<String> = own.to_vec();
    all.extend(args.iter().cloned());
    if let Some(path) = path {
        // A relative path goes as `./name`, so a file named `-c…` or
        // `+!cmd` can't be read by the program as an option or a command.
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            Path::new(".").join(path)
        };
        all.push(path.display().to_string());
    }
    Some(crate::term::Program {
        command: command.clone(),
        args: all,
        ..crate::term::Program::default()
    })
}

/// The most of a file the built-in editor opens. Past it a file is
/// refused, not cut, as a save would cut it.
const EDIT_MOST: usize = 8 << 20;

/// The file at `path` as text to edit: read through the bounded reader,
/// so a pipe or a device is refused and a huge file isn't read whole.
/// One that isn't there yet is empty, to be made by the first save. One
/// too big, or not UTF-8, is refused, as saving it would change it.
fn read_for_editing(path: &Path) -> Result<String, String> {
    match i3tui_content::preview::head(path, EDIT_MOST + 1) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("can't read it, {e}")),
        Ok((_, size)) if size > EDIT_MOST as u64 => Err(format!(
            "it's {}, too big to edit here",
            i3tui_content::preview::size_text(size)
        )),
        Ok((bytes, _)) if bytes.len() > EDIT_MOST => Err("it's too big to edit here".to_owned()),
        Ok((bytes, _)) => String::from_utf8(bytes)
            .map_err(|_| "it isn't UTF-8 text, so it isn't opened".to_owned()),
    }
}

mod imp {
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::{Duration, SystemTime};

    use i3tui_kernel::{Component, Cx, Element, Handled, KeyEvent, leaf};
    use i3tui_layout::Breakpoint;
    use i3tui_text::TextArea;
    use i3tui_theme::Role;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;

    use super::{
        ActionDenied, CursorMoved, FileSaved, LineNumbers, ModeChanged, Props, TextChanged, Which,
        program_for,
    };
    use crate::base::{Skin, bold, put};
    use crate::field::is_ctrl;
    use crate::markdown::style_of;
    use crate::plot::{Boxed, Painted};
    use crate::reading::cut_middle;
    use crate::terminal::Terminal;
    use crate::toast::{Toast, use_toasts};
    use crate::vim::{Pending, normal, typing};
    use i3tui_text::cells::width;

    pub(super) struct Editor;

    fn modified(path: Option<&PathBuf>) -> Option<SystemTime> {
        std::fs::metadata(path?).and_then(|m| m.modified()).ok()
    }

    impl Component for Editor {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Editor::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let asked = (p.which.clone(), p.path.clone(), p.args.clone());
            let (which, path, args) = asked.clone();
            let program = cx.use_memo(asked, move || program_for(&which, path.as_deref(), &args));
            let emit = cx.emitter();
            let toasts = use_toasts(cx);
            // A program, watched for saves by the file's time.
            let watched = cx.use_ref(|| modified(p.path.as_ref()));
            let _ = cx.use_tick_when(Duration::from_secs(1), program.is_some());
            if program.is_some() {
                let now = modified(p.path.as_ref());
                if now != *watched.borrow() {
                    *watched.borrow_mut() = now;
                    if let Some(path) = p.path.clone() {
                        emit.emit(FileSaved { path });
                    }
                }
            }
            let fell_back = program.is_none() && p.which != Which::Builtin;
            let name = match &p.which {
                Which::Neovim => "nvim".to_owned(),
                Which::Program(c) => c.clone(),
                _ => "the editor".to_owned(),
            };
            cx.use_effect(fell_back, move |fell_back| {
                if *fell_back {
                    toasts.push(
                        Toast::new(format!(
                            "{name} didn't start, so the built-in editor opened"
                        ))
                        .source("editor"),
                    );
                }
            });
            match program {
                Some(program) => {
                    let mut term =
                        Terminal::command(&program.command, program.args.clone()).border(p.border);
                    if let Some(dir) = p
                        .path
                        .as_ref()
                        .and_then(|p| p.parent())
                        .filter(|d| !d.as_os_str().is_empty())
                    {
                        term = term.cwd(dir);
                    }
                    term.into()
                }
                None => i3tui_kernel::element(Builtin, p.clone()),
            }
        }
    }

    mod built_in {
        /// The built-in editor, named as the component, so its keys remap
        /// under `[keys.editor]` as the outside one's do.
        pub(super) struct Editor;
    }
    use built_in::Editor as Builtin;

    /// The built-in editor's state between frames.
    struct Kept {
        area: i3tui_kernel::Ref<TextArea>,
    }

    impl Component for Builtin {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Editor::KEYS;

        #[allow(
            clippy::too_many_lines,
            clippy::many_single_char_names,
            clippy::similar_names
        )]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area_rect = cx.use_area();
            let focused = cx.use_focus().shown();
            let emit = cx.emitter();
            // The file, read off the UI thread.
            let read = cx.use_task(p.path.clone(), |path| {
                let path = path.clone();
                async move { path.map(|p| super::read_for_editing(&p)) }
            });
            let loaded = match read {
                i3tui_kernel::Task::Done(done) => Some(done),
                i3tui_kernel::Task::Pending => None,
            };
            let vim = p.vim;
            let area = cx.use_ref(|| {
                let text = p.text.clone().unwrap_or_default();
                if vim {
                    TextArea::new(&text)
                } else {
                    TextArea::typing(&text)
                }
            });
            let kept = Kept { area: area.clone() };
            let took = cx.use_ref(|| false);
            let failed = match loaded {
                Some(Some(Ok(text))) if !*took.borrow() => {
                    *took.borrow_mut() = true;
                    *kept.area.borrow_mut() = if vim {
                        TextArea::new(&text)
                    } else {
                        TextArea::typing(&text)
                    };
                    None
                }
                Some(Some(Err(why))) => Some(why),
                _ => None,
            };
            let loading = p.path.is_some() && !*took.borrow() && failed.is_none();
            let pending = cx.use_ref(Pending::default);
            let version = cx.use_ref(|| 0u64);
            let dirty = cx.use_ref(|| false);
            let tick = cx.use_state(|| 0u64);
            let top = cx.use_ref(crate::reading::Scroll::default);
            let ext = p
                .language
                .clone()
                .or_else(|| {
                    p.path
                        .as_ref()
                        .and_then(|p| p.extension())
                        .map(|e| e.to_string_lossy().into_owned())
                })
                .unwrap_or_default();
            let v = *version.borrow();
            // Coloured again only when the text changed.
            let (for_doc, ext_doc) = (kept.area.clone(), ext.clone());
            let doc = cx.use_memo((v, ext.clone(), *took.borrow()), move || {
                i3tui_content::preview::of_text(&for_doc.borrow().text(), Some(&ext_doc))
            });
            let search = pending
                .borrow()
                .search
                .clone()
                .or_else(|| kept.area.borrow().search().map(str::to_owned));
            let marks = {
                let (a, s) = (kept.area.clone(), search.clone());
                cx.use_memo((v, search.clone(), *took.borrow()), move || {
                    s.filter(|s| !s.is_empty())
                        .map(|s| a.borrow().matches(&s))
                        .unwrap_or_default()
                })
            };

            let name = p.path.as_ref().and_then(|p| p.file_name()).map_or_else(
                || "untitled".to_owned(),
                |n| n.to_string_lossy().into_owned(),
            );
            let boxed = Boxed::new(cx, &skin, p.border, None);
            let mut painted = Painted::blank(area_rect);
            let buf = &mut painted.cells;
            let inner = boxed.draw(buf, buf.area, focused);
            if inner.height < 2 {
                return leaf(painted);
            }
            let a = kept.area.borrow();
            let (row, col) = a.cursor();
            let lines = a.editor().rows();
            let body = Rect::new(inner.x, inner.y, inner.width, inner.height - 1);
            let numbers = if skin.bp < Breakpoint::Sm {
                LineNumbers::Off
            } else {
                p.numbers
            };
            // Bytes: a count's digits are ASCII.
            #[allow(clippy::disallowed_methods)]
            let digits = u16::try_from(lines.len().max(1).to_string().len()).unwrap_or(4);
            let gutter = match numbers {
                LineNumbers::Off => 0,
                _ if skin.bp < Breakpoint::Md => digits + 1,
                _ => digits.max(3) + 2,
            };
            let rows = usize::from(body.height);
            let t = top.borrow_mut().view(row, rows, lines.len());
            let tab = " ".repeat(usize::from(p.tab_width));
            let hit = skin.block(skin.role(Role::Indicator));
            if let Some(why) = &failed {
                put(
                    buf,
                    body,
                    body.x + 1,
                    body.y,
                    why,
                    body.width,
                    skin.ink(skin.role(Role::Danger)),
                );
            } else if loading {
                put(
                    buf,
                    body,
                    body.x + 1,
                    body.y,
                    "reading…",
                    body.width,
                    skin.muted(),
                );
            }
            for (i, line) in lines.iter().enumerate().skip(t).take(rows) {
                if loading || failed.is_some() {
                    break;
                }
                let y = body.y + u16::try_from(i - t).unwrap_or(0);
                let here = i == row;
                if here && focused && !skin.look.plain {
                    buf.set_style(
                        Rect::new(body.x, y, body.width, 1),
                        skin.ground(skin.shade()),
                    );
                }
                if gutter > 0 {
                    let n = match numbers {
                        LineNumbers::Relative if !here => i.abs_diff(row).to_string(),
                        _ => (i + 1).to_string(),
                    };
                    let style = if here {
                        skin.text().patch(bold())
                    } else {
                        skin.muted()
                    };
                    let n = format!("{n:>w$} ", w = usize::from(gutter.saturating_sub(1))); // ascii: a line number
                    put(buf, body, body.x, y, &n, gutter, style);
                }
                let tx = body.x + gutter + 1;
                let room = body.right().saturating_sub(tx);
                // The line in its colours, from the highlighted document
                // when it lines up with the text, else plain.
                let spans: Vec<(String, Style)> = match doc.lines.get(i) {
                    Some(l) if l.text() == *line => l
                        .spans
                        .iter()
                        .map(|(s, r)| (s.clone(), style_of(&skin, *r)))
                        .collect(),
                    _ => vec![(line.clone(), skin.text())],
                };
                let mut x = tx;
                let mut chars = 0usize;
                for (text, style) in spans {
                    for ch in text.chars() {
                        let shown = if ch == '\t' {
                            tab.clone()
                        } else {
                            ch.to_string()
                        };
                        let w = width(&shown).get().max(1);
                        if x + w > tx + room {
                            break;
                        }
                        let mut st = style;
                        if marks.iter().any(|(r, c)| {
                            *r == i
                                && chars >= *c
                                && chars < *c + search.as_ref().map_or(0, |s| s.chars().count()) // not drawn: marks are kept in chars
                        }) {
                            st = st.patch(hit);
                        }
                        if here && chars == col && focused {
                            st = if skin.look.plain {
                                crate::base::focus_style()
                            } else {
                                Style::new().bg(skin.glow()).fg(skin.role(Role::Ground))
                            };
                        }
                        put(buf, body, x, y, &shown, w, st);
                        x += w;
                        chars += 1;
                    }
                }
                if here && col >= chars && focused && x < body.right() {
                    let st = if a.inserting() {
                        skin.ink(skin.glow())
                    } else if skin.look.plain {
                        crate::base::focus_style()
                    } else {
                        Style::new().bg(skin.glow())
                    };
                    put(
                        buf,
                        body,
                        x,
                        y,
                        if a.inserting() { "▏" } else { " " },
                        1,
                        st,
                    );
                }
            }
            // The bar: the mode, the name, the language, where you are.
            let y = inner.bottom() - 1;
            let bar = Rect::new(inner.x, y, inner.width, 1);
            let band = if skin.look.plain {
                Style::new()
            } else {
                skin.ground(skin.band())
            };
            buf.set_style(bar, band);
            let mut x = bar.x;
            let typed = pending.borrow().search.clone();
            if let Some(typed) = typed {
                let said = format!(" /{typed}▏");
                put(buf, bar, x, y, &said, bar.width, band.patch(skin.text()));
                let count = format!("{} matches ", marks.len());
                put(
                    buf,
                    bar,
                    bar.right().saturating_sub(width(&count).get()),
                    y,
                    &count,
                    width(&count).get(),
                    band.patch(skin.muted()),
                );
            } else {
                if vim {
                    let mode = if a.inserting() {
                        " INSERT "
                    } else {
                        " NORMAL "
                    };
                    let style = if skin.look.plain {
                        crate::base::focus_style()
                    } else {
                        skin.block(skin.role(Role::Mode))
                    };
                    x += put(buf, bar, x, y, mode, 8, style.patch(bold()));
                    x += 1;
                }
                let place = format!("{}:{}", row + 1, col + 1);
                let lang = if skin.bp >= Breakpoint::Md && !ext.is_empty() {
                    ext.clone()
                } else {
                    String::new()
                };
                let keys = if skin.bp >= Breakpoint::Md {
                    "i insert  / find  Ctrl+s save"
                } else {
                    ""
                };
                let tail = width(&place).get()
                    + 2
                    + if lang.is_empty() {
                        0
                    } else {
                        width(&lang).get() + 3
                    }
                    + if keys.is_empty() {
                        0
                    } else {
                        width(keys).get() + 3
                    };
                let mut shown_name = name.clone();
                if *dirty.borrow() {
                    shown_name.push_str(" +");
                }
                let room = bar.right().saturating_sub(x + tail);
                let cut = cut_middle(&shown_name, room);
                put(
                    buf,
                    bar,
                    x + 1,
                    y,
                    &cut,
                    room,
                    band.patch(skin.text()).patch(bold()),
                );
                let mut rx = bar.right().saturating_sub(tail) + 1;
                if !keys.is_empty() {
                    rx += put(
                        buf,
                        bar,
                        rx,
                        y,
                        keys,
                        width(keys).get(),
                        band.patch(skin.muted()),
                    ) + 3;
                }
                if !lang.is_empty() {
                    rx += put(
                        buf,
                        bar,
                        rx,
                        y,
                        &lang,
                        width(&lang).get(),
                        band.patch(skin.muted()),
                    ) + 3;
                }
                put(
                    buf,
                    bar,
                    rx,
                    y,
                    &place,
                    width(&place).get(),
                    band.patch(skin.text()),
                );
            }
            drop(a);

            let path = p.path.clone();
            let read_only = p.read_only;
            // Until the file is read whole, what's here isn't the file: a
            // save would write it over the file, and typing would be lost.
            let unread = match (&failed, loading) {
                (Some(why), _) => Some(why.clone()),
                (None, true) => Some("it isn't read yet".to_owned()),
                (None, false) => None,
            };
            let area_k = kept.area.clone();
            let on_key = move |key: &KeyEvent| {
                if let Some(why) = &unread {
                    if !is_ctrl(key, 's') {
                        return Handled::No;
                    }
                    emit.emit(ActionDenied {
                        action: "save",
                        path: path.clone(),
                        reason: why.clone(),
                    });
                    return Handled::Yes;
                }
                if is_ctrl(key, 's') {
                    let Some(path) = path.clone() else {
                        return Handled::No;
                    };
                    if read_only {
                        emit.emit(ActionDenied {
                            action: "save",
                            path: Some(path),
                            reason: "it's read-only".into(),
                        });
                        return Handled::Yes;
                    }
                    match std::fs::write(&path, area_k.borrow().text()) {
                        Ok(()) => {
                            *dirty.borrow_mut() = false;
                            emit.emit(FileSaved { path });
                        }
                        Err(e) => emit.emit(ActionDenied {
                            action: "save",
                            path: Some(path),
                            reason: e.to_string(),
                        }),
                    }
                    tick.update(|n| *n = n.wrapping_add(1));
                    return Handled::Yes;
                }
                let (before, was_inserting, was_at) = {
                    let a = area_k.borrow();
                    (a.text(), a.inserting(), a.cursor())
                };
                let took = if vim && !was_inserting {
                    normal(&area_k, &pending, key)
                } else {
                    typing(&area_k, key, vim)
                };
                if took == Handled::No {
                    return Handled::No;
                }
                let (after, inserting, at) = {
                    let a = area_k.borrow();
                    (a.text(), a.inserting(), a.cursor())
                };
                if read_only && (after != before || inserting) {
                    let mut a = area_k.borrow_mut();
                    if after != before {
                        a.replace_text(&before);
                    }
                    if a.inserting() {
                        a.normal();
                    }
                    emit.emit(ActionDenied {
                        action: "change",
                        path: path.clone(),
                        reason: "it's read-only".into(),
                    });
                } else if after != before {
                    let v = {
                        let mut v = version.borrow_mut();
                        *v += 1;
                        *v
                    };
                    *dirty.borrow_mut() = true;
                    emit.emit_latest(TextChanged {
                        path: path.clone(),
                        version: v,
                    });
                }
                if inserting != was_inserting && vim {
                    let word = |i: bool| if i { "INSERT" } else { "NORMAL" };
                    emit.emit(ModeChanged {
                        from: word(was_inserting),
                        to: word(inserting),
                    });
                }
                if at != was_at {
                    emit.emit_latest(CursorMoved {
                        line: at.0 + 1,
                        column: at.1 + 1,
                    });
                }
                tick.update(|n| *n = n.wrapping_add(1));
                Handled::Yes
            };
            let area_p = Rc::new(kept.area);
            let on_paste = move |text: &str| {
                if read_only {
                    return Handled::No;
                }
                area_p.borrow_mut().editor_mut().insert(text);
                tick.update(|n| *n = n.wrapping_add(1));
                Handled::Yes
            };
            leaf(painted)
                .focusable(true)
                .typing(true)
                .on_key(on_key)
                .on_paste(on_paste)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{EDIT_MOST, Which, program_for, read_for_editing};

    #[test]
    fn a_file_named_like_an_option_goes_as_a_path() {
        let which = Which::Program("sh".to_owned());
        let Some(program) = program_for(&which, Some(Path::new("+!touch pwned")), &[]) else {
            return;
        };
        assert_eq!(
            program.args.last().map(String::as_str),
            Some("./+!touch pwned")
        );
        let program = program_for(&which, Some(Path::new("/tmp/-x")), &[]);
        assert_eq!(
            program.and_then(|p| p.args.last().cloned()).as_deref(),
            Some("/tmp/-x")
        );
    }

    #[test]
    fn the_editor_reads_only_what_it_can_save_back() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let big = dir.path().join("big.txt");
        std::fs::write(&big, vec![b'a'; EDIT_MOST + 1]).unwrap_or_else(|e| panic!("{e}"));
        assert!(read_for_editing(&big).is_err());
        let latin = dir.path().join("latin.txt");
        std::fs::write(&latin, b"caf\xe9").unwrap_or_else(|e| panic!("{e}"));
        assert!(read_for_editing(&latin).is_err());
        assert_eq!(
            read_for_editing(&dir.path().join("new.txt")),
            Ok(String::new())
        );
        assert!(read_for_editing(dir.path()).is_err());
        #[cfg(unix)]
        assert!(read_for_editing(Path::new("/dev/zero")).is_err());
    }
}
