//! Terminal: a shell, or any program, running in a pane, with command
//! and visual modes to scroll, search and copy. See
//! docs/components/terminal.md.
//!
//! The program runs in a pseudo-terminal and its screen is read by the
//! one VT100 parser in `term`, which the Editor's programs use too. It
//! only ever runs the program it was given, by path and arguments, never
//! a line for a shell to read.

use std::path::PathBuf;
use std::rc::Rc;

use i3tui_kernel::{Element, element};

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::term::Program;

/// The program set its title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalTitle {
    /// The title.
    pub title: String,
}

/// The program rang the bell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalBell;

/// The program ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalExited {
    /// Its exit code.
    pub code: u32,
}

/// Text was copied in visual mode, with `y`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalCopied {
    /// What was selected.
    pub text: String,
}

/// A program running in a pane.
#[derive(Clone)]
pub struct Terminal {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    pub(crate) program: Option<Program>,
    pub(crate) output: Option<Rc<[u8]>>,
    pub(crate) scrollback: usize,
    pub(crate) title: Option<String>,
    pub(crate) border: Border,
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Terminal {
    fn of(program: Option<Program>) -> Self {
        Self {
            props: Props {
                program,
                output: None,
                scrollback: 10_000,
                title: None,
                border: Border::Auto,
            },
            common: Common::default(),
        }
    }

    /// Runs your `$SHELL`.
    #[must_use]
    pub fn new() -> Self {
        Self::of(Some(Program::shell()))
    }

    /// Runs `command` with `args`, as they are: no shell reads them.
    #[must_use]
    pub fn command(command: &str, args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::of(Some(Program {
            command: command.to_owned(),
            args: args.into_iter().map(Into::into).collect(),
            ..Program::default()
        }))
    }

    /// Shows what a program printed, `bytes` read as a terminal reads
    /// them, with nothing running. For a recording, or a picture.
    #[must_use]
    pub fn output(bytes: impl Into<Vec<u8>>) -> Self {
        let mut term = Self::of(None);
        term.props.output = Some(bytes.into().into());
        term
    }

    /// Where it starts. The app's folder by default.
    #[must_use]
    pub fn cwd(mut self, path: impl Into<PathBuf>) -> Self {
        if let Some(program) = &mut self.props.program {
            program.cwd = Some(path.into());
        }
        self
    }

    /// Adds `key` to its environment.
    #[must_use]
    pub fn env(mut self, key: &str, value: &str) -> Self {
        if let Some(program) = &mut self.props.program {
            program.env.push((key.to_owned(), value.to_owned()));
        }
        self
    }

    /// Lines kept above the screen. 10,000 by default.
    #[must_use]
    pub fn scrollback(mut self, lines: usize) -> Self {
        self.props.scrollback = lines;
        self
    }

    /// The name on its border, in place of the program's.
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

    common_options!();
}

impl From<Terminal> for Element {
    fn from(term: Terminal) -> Self {
        term.common.apply(element(imp::Terminal, term.props))
    }
}

/// The terminal's three modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Keys go to the program.
    #[default]
    Terminal,
    /// Keys move through the screen and the scrollback.
    Command,
    /// What you move over is selected; by whole lines when `true`.
    Visual(bool),
}

impl Mode {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Terminal => "TERMINAL",
            Self::Command => "COMMAND",
            Self::Visual(_) => "VISUAL",
        }
    }
}

mod imp {
    use std::rc::Rc;

    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, Stream,
        leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::{Role, Theme};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Color, Modifier, Style};
    use unicode_segmentation::UnicodeSegmentation;

    use super::{Mode, Props, TerminalBell, TerminalCopied, TerminalExited, TerminalTitle};
    use crate::base::{Skin, bold, put};
    use crate::kbd::use_mod_key;
    use crate::plot::{Boxed, Painted};
    use crate::term::{self, Heard, Running, Screen, key_bytes, lock, paste_bytes};
    use i3tui_text::cells::width;

    pub(super) struct Terminal;

    /// What the person is doing to it.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Looking {
        mode: Mode,
        /// The cursor in command and visual mode: a line counted from the
        /// top of the scrollback, and a column.
        at: (usize, u16),
        anchor: (usize, u16),
        /// Lines scrolled back from the live screen.
        offset: usize,
        typing: Option<String>,
        query: Option<String>,
        /// Which match the cursor is on, of how many.
        found: Option<(usize, usize)>,
        title: Option<String>,
        ended: Option<u32>,
        failed: Option<String>,
    }

    /// A program's colour as the theme draws it: the sixteen named ones
    /// are the theme's own, so a program's red is the theme's danger.
    fn colour(c: vt100::Color, theme: &Theme) -> Option<Color> {
        let lift = |c: Color| theme.lifted(c);
        Some(match c {
            vt100::Color::Default => return None,
            vt100::Color::Idx(n) => match n {
                0 => Color::Rgb(0x1a, 0x1e, 0x24),
                1 => theme.colour(Role::Danger),
                2 => theme.colour(Role::Ok),
                3 => theme.colour(Role::Warning),
                4 => theme.colour(Role::Info),
                5 => Color::Rgb(0xb4, 0x8c, 0xff),
                6 => theme.colour(Role::Scope),
                7 => theme.colour(Role::Text),
                8 => theme.colour(Role::Muted),
                9 => lift(theme.colour(Role::Danger)),
                10 => lift(theme.colour(Role::Ok)),
                11 => lift(theme.colour(Role::Warning)),
                12 => lift(theme.colour(Role::Info)),
                13 => Color::Rgb(0xd2, 0xb8, 0xff),
                14 => lift(theme.colour(Role::Scope)),
                15 => Color::Rgb(0xff, 0xff, 0xff),
                n => Color::Indexed(n),
            },
            vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
        })
    }

    fn cell_style(cell: &vt100::Cell, skin: &Skin) -> Style {
        if skin.look.plain {
            let mut s = Style::new();
            if cell.bold() {
                s = s.add_modifier(Modifier::BOLD);
            }
            if cell.inverse() {
                s = s.add_modifier(Modifier::REVERSED);
            }
            return s;
        }
        let theme = skin.theme();
        let (mut fg, mut bg) = (colour(cell.fgcolor(), theme), colour(cell.bgcolor(), theme));
        let mut s = Style::new();
        if cell.inverse() {
            if fg.is_none() && bg.is_none() {
                s = s.add_modifier(Modifier::REVERSED);
            } else {
                std::mem::swap(&mut fg, &mut bg);
                fg = fg.or(Some(skin.role(Role::Ground)));
                bg = bg.or(Some(skin.role(Role::Text)));
            }
        }
        if let Some(fg) = fg {
            s = s.fg(fg);
        }
        if let Some(bg) = bg {
            s = s.bg(bg);
        }
        if cell.bold() {
            s = s.add_modifier(Modifier::BOLD);
        }
        if cell.dim() {
            s = s.add_modifier(Modifier::DIM);
        }
        if cell.italic() {
            s = s.add_modifier(Modifier::ITALIC);
        }
        if cell.underline() {
            s = s.add_modifier(Modifier::UNDERLINED);
        }
        s
    }

    /// A line of the scrollback and the screen, by its number from the
    /// top of the scrollback, as text. It moves the view, so the caller
    /// puts it back.
    fn line_text(parser: &mut vt100::Parser<term::Asked>, line: usize) -> String {
        let back = parser.screen().scrollback_len();
        let (rows, cols) = parser.screen().size();
        let offset = back.saturating_sub(line);
        parser.screen_mut().set_scrollback(offset);
        let top = back - parser.screen().scrollback();
        let row = line.saturating_sub(top);
        if row >= usize::from(rows.get()) {
            return String::new();
        }
        parser
            .screen()
            .rows(0, cols.get())
            .nth(row)
            .unwrap_or_default()
    }

    /// The column each grapheme of `text` starts at, by its byte.
    fn columns(text: &str) -> Vec<(usize, u16)> {
        let mut col = 0u16;
        text.grapheme_indices(true)
            .map(|(at, g)| {
                let here = (at, col);
                col += width(g).get().max(1);
                here
            })
            .collect()
    }

    // The cursor is in cells and text is in bytes. A wide letter takes
    // two cells, so these two are the only way between them.

    /// The column of byte `at` in `text`: of the letter starting there or
    /// after, else just past the end.
    fn col_of(text: &str, at: usize) -> u16 {
        columns(text)
            .into_iter()
            .find(|(b, _)| *b >= at)
            .map_or_else(|| width(text).get(), |(_, c)| c)
    }

    /// The bytes of the letter under column `col` in `text`, or an empty
    /// range at the end past it.
    fn bytes_at(text: &str, col: u16) -> std::ops::Range<usize> {
        let cols = columns(text);
        let i = cols.iter().rposition(|(_, c)| *c <= col);
        match i {
            Some(i) => {
                let start = cols[i].0;
                let end = cols.get(i + 1).map_or(text.len(), |(b, _)| *b);
                if col < cols[i].1 + width(&text[start..end]).get().max(1) {
                    start..end
                } else {
                    end..end
                }
            }
            None => text.len()..text.len(),
        }
    }

    /// Where `q` is in `text` with case ignored, as bytes of `text`. A
    /// letter can lower to more bytes than it is, `İ` to `i̇`, so the
    /// places are mapped back.
    fn found_in(text: &str, q: &str) -> Vec<usize> {
        let mut lower = String::new();
        let mut from: Vec<usize> = Vec::new();
        for (at, ch) in text.char_indices() {
            for low in ch.to_lowercase() {
                let before = lower.len();
                lower.push(low);
                from.extend(std::iter::repeat_n(at, lower.len() - before));
            }
        }
        let q = q.to_lowercase();
        let mut hits = Vec::new();
        let mut start = 0;
        while let Some(i) = lower[start..].find(&q) {
            if let Some(at) = from.get(start + i) {
                hits.push(*at);
            }
            start += i + q.len().max(1);
            if start > lower.len() {
                break;
            }
        }
        hits
    }

    impl Component for Terminal {
        type Props = Props;

        #[allow(
            clippy::too_many_lines,
            clippy::many_single_char_names,
            clippy::similar_names
        )]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let emit = cx.emitter();
            let m = use_mod_key(cx);
            let (sender, heard) = cx.use_stream::<Heard>(Stream::default());
            let looking = cx.use_state(Looking::default);
            let mut look = looking.get();
            let title = p
                .title
                .clone()
                .or_else(|| look.title.clone())
                .unwrap_or_else(|| {
                    p.program.as_ref().map_or_else(String::new, |prog| {
                        let place = prog
                            .cwd
                            .as_ref()
                            .map(|c| c.display().to_string())
                            .or_else(|| {
                                std::env::current_dir()
                                    .ok()
                                    .map(|c| c.display().to_string())
                            })
                            .unwrap_or_default();
                        if skin.bp >= Breakpoint::Md && !place.is_empty() {
                            format!("{}  {place}", prog.name())
                        } else {
                            prog.name().to_owned()
                        }
                    })
                });
            let shown_title = (skin.bp >= Breakpoint::Sm).then_some(title.as_str());
            let boxed = Boxed::new(cx, &skin, p.border, shown_title);
            let edge = boxed.edge();
            let (rows, cols) = (
                area.height.saturating_sub(edge * 2).max(1),
                area.width.saturating_sub(edge * 2).max(1),
            );
            // Hidden, or with no room inside its border, it keeps the size it
            // had, or starts at 80x24: a program told it's one column wide
            // wraps all it prints.
            let room = area.width > edge * 2 && area.height > edge * 2;
            let screen: Screen = cx
                .use_ref(|| {
                    let (r, c) = if room { (rows, cols) } else { (24, 80) };
                    term::screen(r, c, p.scrollback)
                })
                .borrow()
                .clone();
            let running = cx.use_ref(|| None::<Running>);
            let replayed = cx.use_ref(|| None::<(u16, u16)>);
            // A recording is read again at each size, so it wraps the way
            // the program's output would.
            if let Some(bytes) = &p.output
                && room
                && *replayed.borrow() != Some((rows, cols))
            {
                let mut parser = lock(&screen);
                *parser = vt100::Parser::new_with_callbacks(
                    rows.try_into().unwrap_or(std::num::NonZeroU16::MIN),
                    cols.try_into().unwrap_or(std::num::NonZeroU16::MIN),
                    p.scrollback,
                    term::Asked::default(),
                );
                parser.process(bytes);
                *replayed.borrow_mut() = Some((rows, cols));
            } else if p.output.is_none() && room {
                let mut parser = lock(&screen);
                let (r, c) = parser.screen().size();
                if (r.get(), c.get()) != (rows, cols) {
                    parser.set_size(
                        rows.try_into().unwrap_or(std::num::NonZeroU16::MIN),
                        cols.try_into().unwrap_or(std::num::NonZeroU16::MIN),
                    );
                    if let Some(run) = running.borrow().as_ref() {
                        run.resize(rows, cols);
                    }
                }
            }
            let failed = cx.use_state(|| None::<String>);
            let (spawn_screen, spawn_running) = (screen.clone(), running.clone());
            cx.use_effect(p.program.clone(), move |program| {
                if let Some(program) = program {
                    match term::spawn(program, &spawn_screen, sender) {
                        Ok(run) => *spawn_running.borrow_mut() = Some(run),
                        Err(why) => failed.set(Some(why)),
                    }
                }
                // Dropped, it ends the program's process group.
                move || drop(spawn_running.borrow_mut().take())
            });
            look.failed = failed.get();
            for h in heard {
                if let Heard::Ended(code) = h {
                    look.ended = Some(code);
                    emit.emit(TerminalExited { code });
                }
            }
            {
                let mut parser = lock(&screen);
                let asked = parser.callbacks_mut();
                if let Some(t) = asked.title.take() {
                    look.title = Some(t.clone());
                    emit.emit(TerminalTitle { title: t });
                }
                if std::mem::take(&mut asked.bell) {
                    emit.emit(TerminalBell);
                }
            }

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let inner = boxed.draw(buf, buf.area, focused);
            // The mode's chip, on the top border at the right.
            if edge > 0 {
                let chip = format!(" {} ", look.mode.word());
                let w = width(&chip).get();
                let x = area.width.saturating_sub(w + 2);
                let style = if skin.look.plain {
                    crate::base::focus_style()
                } else if look.mode == Mode::Terminal {
                    skin.block(skin.role(if focused {
                        Role::Focused
                    } else {
                        Role::Unfocused
                    }))
                } else {
                    skin.block(skin.role(Role::Mode))
                };
                put(buf, buf.area, x, 0, &chip, w, style.patch(bold()));
                if let Some(code) = look.ended {
                    let said = format!(" exited {code} ");
                    put(
                        buf,
                        buf.area,
                        2,
                        area.height.saturating_sub(1),
                        &said,
                        width(&said).get(),
                        skin.muted(),
                    );
                }
            }
            let mut parser = lock(&screen);
            let back = parser.screen().scrollback_len();
            let total = back + usize::from(rows);
            // Command and visual mode keep their cursor in view.
            if look.mode != Mode::Terminal {
                look.at.0 = look.at.0.min(total.saturating_sub(1));
                let top = back.saturating_sub(look.offset);
                if look.at.0 < top {
                    look.offset = back - look.at.0;
                } else if look.at.0 >= top + usize::from(rows) {
                    look.offset = back.saturating_sub(look.at.0 + 1 - usize::from(rows));
                }
            }
            look.offset = look.offset.min(back);
            parser.screen_mut().set_scrollback(look.offset);
            let top = back - parser.screen().scrollback();
            let selected = |line: usize, col: u16| -> bool {
                let Mode::Visual(whole) = look.mode else {
                    return false;
                };
                let (a, b) = if look.anchor <= look.at {
                    (look.anchor, look.at)
                } else {
                    (look.at, look.anchor)
                };
                if whole {
                    return line >= a.0 && line <= b.0;
                }
                (line, col) >= a && (line, col) <= b
            };
            let hit = skin.block(skin.role(Role::Indicator));
            if let Some(why) = &look.failed {
                put(
                    buf,
                    inner,
                    inner.x,
                    inner.y,
                    why,
                    inner.width,
                    skin.ink(skin.role(Role::Danger)),
                );
            } else {
                let screen_now = parser.screen();
                for r in 0..rows.min(inner.height) {
                    let line = top + usize::from(r);
                    let y = inner.y + r;
                    // Matches of the search on this row, by column.
                    let mut marks: Vec<(u16, u16)> = Vec::new();
                    if let Some(q) = look
                        .query
                        .as_ref()
                        .or(look.typing.as_ref())
                        .filter(|q| !q.is_empty())
                    {
                        let text = screen_now
                            .rows(0, cols)
                            .nth(usize::from(r))
                            .unwrap_or_default();
                        let lower = text.to_lowercase();
                        let q = q.to_lowercase();
                        let mut from = 0;
                        while let Some(i) = lower[from..].find(&q) {
                            let at = from + i;
                            marks.push((col_of(&text, at), col_of(&text, at + q.len())));
                            from = at + q.len().max(1);
                        }
                    }
                    let mut c = 0u16;
                    while c < cols.min(inner.width) {
                        let Some(cell) = screen_now.cell(r, c) else {
                            break;
                        };
                        if cell.is_wide_continuation() {
                            c += 1;
                            continue;
                        }
                        let text = if cell.has_contents() {
                            cell.contents()
                        } else {
                            " "
                        };
                        let mut style = cell_style(cell, &skin);
                        if marks.iter().any(|(a, b)| c >= *a && c < *b) {
                            style = style.patch(hit);
                        }
                        if selected(line, c) {
                            style = style.patch(skin.cursor());
                        }
                        let w = if cell.is_wide() { 2 } else { 1 };
                        put(buf, inner, inner.x + c, y, text, w, style);
                        c += w;
                    }
                }
                // The cursor: the program's in terminal mode, else ours.
                let cursor_style = if skin.look.plain {
                    crate::base::focus_style()
                } else {
                    Style::new().bg(skin.glow()).fg(skin.role(Role::Ground))
                };
                let at = match look.mode {
                    Mode::Terminal if look.offset == 0 && !screen_now.hide_cursor() && focused => {
                        let (r, c) = screen_now.cursor_position();
                        Some((r, c))
                    }
                    Mode::Terminal => None,
                    _ => look
                        .at
                        .0
                        .checked_sub(top)
                        .and_then(|r| u16::try_from(r).ok())
                        .map(|r| (r, look.at.1)),
                };
                if let Some((r, c)) = at
                    && r < inner.height
                    && c < inner.width
                {
                    let cell = &mut buf[(inner.x + c, inner.y + r)];
                    cell.set_style(cursor_style);
                    if cell.symbol().trim().is_empty() {
                        cell.set_symbol(" ");
                    }
                }
            }
            // The search line, over the last row while you type.
            if let Some(typed) = &look.typing {
                let y = inner.bottom().saturating_sub(1);
                let r = Rect::new(inner.x, y, inner.width, 1);
                let band = if skin.look.plain {
                    Style::new()
                } else {
                    skin.ground(skin.band())
                };
                buf.set_style(r, band);
                for x in r.left()..r.right() {
                    buf[(x, y)].set_symbol(" ");
                }
                put(
                    buf,
                    r,
                    r.x,
                    y,
                    &format!("/{typed}▏"),
                    r.width,
                    band.patch(skin.text()),
                );
            } else if let (Some((i, n)), true) = (look.found, look.query.is_some()) {
                let said = format!(" {} of {n} ", i + 1);
                let w = width(&said).get();
                put(
                    buf,
                    buf.area,
                    area.width.saturating_sub(w + 2),
                    area.height.saturating_sub(1),
                    &said,
                    w,
                    skin.muted(),
                );
            }
            drop(parser);
            if look != looking.get() {
                looking.set(look.clone());
            }

            let (screen_k, running_k) = (screen.clone(), running.clone());
            let rows_n = usize::from(rows);
            let on_key = move |key: &KeyEvent| {
                let mut look = looking.get();
                let mut parser = lock(&screen_k);
                let back = parser.screen().scrollback_len();
                let total = back + rows_n;
                // `$mod+Esc` leaves terminal mode; other `$mod` keys are the app's.
                if m.held(key) {
                    if key.code == KeyCode::Esc && look.mode == Mode::Terminal {
                        let (r, c) = parser.screen().cursor_position();
                        look.mode = Mode::Command;
                        look.at = (back + usize::from(r), c);
                        drop(parser);
                        looking.set(look);
                        return Handled::Yes;
                    }
                    return Handled::No;
                }
                if look.mode == Mode::Terminal {
                    if running_k.borrow().is_none() {
                        return Handled::No;
                    }
                    let app_cursor = parser.screen().application_cursor();
                    drop(parser);
                    let Some(bytes) = key_bytes(key, app_cursor) else {
                        return Handled::No;
                    };
                    if let Some(run) = running_k.borrow_mut().as_mut() {
                        run.send(&bytes);
                    }
                    if look.offset > 0 {
                        look.offset = 0;
                        looking.set(look);
                    }
                    return Handled::Yes;
                }
                if let Some(typed) = look.typing.as_mut() {
                    match key.code {
                        KeyCode::Esc => look.typing = None,
                        KeyCode::Backspace => {
                            typed.pop();
                        }
                        KeyCode::Enter => {
                            look.query = look.typing.take().filter(|q| !q.is_empty());
                            if let Some(q) = look.query.clone() {
                                let (found, at) = search(&mut parser, &q, look.at, true);
                                look.found = found;
                                if let Some(at) = at {
                                    look.at = at;
                                }
                            }
                        }
                        KeyCode::Char(c) if key.mods.is_empty() || key.mods == Mods::SHIFT => {
                            typed.push(c);
                        }
                        _ => {}
                    }
                    parser.screen_mut().set_scrollback(look.offset);
                    drop(parser);
                    looking.set(look);
                    return Handled::Yes;
                }
                let ctrl = key.mods == Mods::CTRL;
                let half = (rows_n / 2).max(1);
                let text = line_text(&mut parser, look.at.0);
                // The column of the last letter on the line.
                let last_col = {
                    let kept = text.trim_end();
                    let start = kept
                        .grapheme_indices(true)
                        .next_back()
                        .map_or(0, |(at, _)| at);
                    col_of(kept, start)
                };
                let (line, col) = look.at;
                match key.code {
                    KeyCode::Char('u') if ctrl => look.at.0 = line.saturating_sub(half),
                    KeyCode::Char('d') if ctrl => look.at.0 = (line + half).min(total - 1),
                    _ if ctrl || (!key.mods.is_empty() && key.mods != Mods::SHIFT) => {
                        return Handled::No;
                    }
                    KeyCode::Char('h') | KeyCode::Left => look.at.1 = col.saturating_sub(1),
                    KeyCode::Char('l') | KeyCode::Right => {
                        look.at.1 = (col + 1).min(cols.saturating_sub(1));
                    }
                    KeyCode::Char('j') | KeyCode::Down => look.at.0 = (line + 1).min(total - 1),
                    KeyCode::Char('k') | KeyCode::Up => look.at.0 = line.saturating_sub(1),
                    KeyCode::Char('0') | KeyCode::Home => look.at.1 = 0,
                    KeyCode::Char('$') | KeyCode::End => look.at.1 = last_col,
                    KeyCode::Char('w') => {
                        let cols_of = columns(&text);
                        let next = text
                            .grapheme_indices(true)
                            .zip(cols_of.iter())
                            .skip_while(|(_, (_, c))| *c <= col)
                            .find(|((at, g), _)| g.trim().is_empty() && *at + 1 < text.len())
                            .map(|((at, _), _)| col_of(&text, at + 1));
                        look.at.1 = next.unwrap_or(col);
                    }
                    KeyCode::Char('b') => {
                        let head = &text[..bytes_at(&text, col).start];
                        let start = head.trim_end().rfind(' ').map_or(0, |i| i + 1);
                        look.at.1 = col_of(&text, start);
                    }
                    KeyCode::Char('g') => look.at = (0, 0),
                    KeyCode::Char('G') => look.at = (total - 1, 0),
                    KeyCode::Char('v') => {
                        look.mode = if look.mode == Mode::Visual(false) {
                            Mode::Command
                        } else {
                            Mode::Visual(false)
                        };
                        look.anchor = look.at;
                    }
                    KeyCode::Char('V') => {
                        look.mode = if look.mode == Mode::Visual(true) {
                            Mode::Command
                        } else {
                            Mode::Visual(true)
                        };
                        look.anchor = look.at;
                    }
                    KeyCode::Char('y') if matches!(look.mode, Mode::Visual(_)) => {
                        let whole = look.mode == Mode::Visual(true);
                        let (a, b) = if look.anchor <= look.at {
                            (look.anchor, look.at)
                        } else {
                            (look.at, look.anchor)
                        };
                        let mut lines = Vec::new();
                        for l in a.0..=b.0 {
                            let t = line_text(&mut parser, l);
                            let from = if whole || l != a.0 {
                                0
                            } else {
                                bytes_at(&t, a.1).start
                            };
                            let to = if whole || l != b.0 {
                                t.len()
                            } else {
                                bytes_at(&t, b.1).end
                            };
                            let kept = t.get(from..to.max(from)).unwrap_or_default();
                            lines.push(kept.trim_end().to_owned());
                        }
                        emit.emit(TerminalCopied {
                            text: lines.join("\n"),
                        });
                        look.mode = Mode::Command;
                    }
                    KeyCode::Char('/') => look.typing = Some(String::new()),
                    KeyCode::Char('n' | 'N') => {
                        if let Some(q) = look.query.clone() {
                            let (found, at) =
                                search(&mut parser, &q, look.at, key.code == KeyCode::Char('n'));
                            look.found = found;
                            if let Some(at) = at {
                                look.at = at;
                            }
                        }
                    }
                    KeyCode::Esc if matches!(look.mode, Mode::Visual(_)) => {
                        look.mode = Mode::Command;
                    }
                    KeyCode::Esc if look.query.is_some() => {
                        look.query = None;
                        look.found = None;
                    }
                    KeyCode::Char('i') | KeyCode::Esc => {
                        look.mode = Mode::Terminal;
                        look.offset = 0;
                    }
                    _ => return Handled::No,
                }
                parser.screen_mut().set_scrollback(look.offset);
                drop(parser);
                looking.set(look);
                Handled::Yes
            };
            let running_p = Rc::new(running);
            let screen_p = screen.clone();
            let on_paste = move |text: &str| {
                if looking.get().mode != Mode::Terminal {
                    return Handled::No;
                }
                let bracketed = lock(&screen_p).screen().bracketed_paste();
                if let Some(run) = running_p.borrow_mut().as_mut() {
                    run.send(&paste_bytes(text, bracketed));
                    return Handled::Yes;
                }
                Handled::No
            };
            let screen_m = screen.clone();
            let on_mouse = move |mouse: &MouseEvent| {
                let mut look = looking.get();
                let back = lock(&screen_m).screen().scrollback_len();
                match mouse.kind {
                    MouseKind::ScrollUp => {
                        look.offset = (look.offset + 3).min(back);
                        if look.mode != Mode::Terminal {
                            look.at.0 = look.at.0.saturating_sub(3);
                        }
                    }
                    MouseKind::ScrollDown => {
                        look.offset = look.offset.saturating_sub(3);
                        if look.mode != Mode::Terminal {
                            look.at.0 += 3;
                        }
                    }
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .on_paste(on_paste)
                .on_mouse(on_mouse)
        }
    }

    /// Which match of how many, and where it is.
    type Found = (Option<(usize, usize)>, Option<(usize, u16)>);

    /// The next match of `q` from `at`, forward or back, through the
    /// scrollback and the screen, and which of how many it is. It reads a
    /// screenful at a time, and moves the view, so the caller puts it
    /// back.
    fn search(
        parser: &mut vt100::Parser<term::Asked>,
        q: &str,
        at: (usize, u16),
        forward: bool,
    ) -> Found {
        let (rows, cols) = parser.screen().size();
        let back = parser.screen().scrollback_len();
        let mut hits: Vec<(usize, u16)> = Vec::new();
        let mut next = 0;
        let mut offset = back;
        loop {
            parser.screen_mut().set_scrollback(offset);
            let top = back - parser.screen().scrollback();
            for (r, text) in parser.screen().rows(0, cols.get()).enumerate() {
                let line = top + r;
                if line < next {
                    continue;
                }
                next = line + 1;
                for at in found_in(&text, q) {
                    hits.push((line, col_of(&text, at)));
                }
            }
            if offset == 0 {
                break;
            }
            offset = offset.saturating_sub(usize::from(rows.get()));
        }
        if hits.is_empty() {
            return (None, None);
        }
        let i = if forward {
            hits.iter().position(|h| *h > at).unwrap_or(0)
        } else {
            hits.iter().rposition(|h| *h < at).unwrap_or(hits.len() - 1)
        };
        (Some((i, hits.len())), Some(hits[i]))
    }
}
