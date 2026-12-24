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

use crate::base::{Common, Reporter, common_options};
use crate::card::Border;
use crate::term::Program;
use i3tui_kernel::KeyAction;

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
    pub(crate) loading: Option<String>,
    pub(crate) root: bool,
    pub(crate) linked: bool,
    pub(crate) sets: crate::Remote,
    pub(crate) report: Reporter,
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Terminal {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("half-up", &["Ctrl-u"], "half a screen up, in command mode"),
        KeyAction::new(
            "half-down",
            &["Ctrl-d"],
            "half a screen down, in command mode",
        ),
        KeyAction::new("left", &["h", "Left"], "the cell before, in command mode"),
        KeyAction::new("right", &["l", "Right"], "the cell after, in command mode"),
        KeyAction::new("down", &["j", "Down"], "the line below, in command mode"),
        KeyAction::new("up", &["k", "Up"], "the line above, in command mode"),
        KeyAction::new("line-start", &["0", "Home"], "the line's start"),
        KeyAction::new("line-end", &["$", "End"], "the line's end"),
        KeyAction::new("word", &["w"], "the next word"),
        KeyAction::new("word-back", &["b"], "the word before"),
        KeyAction::new("top", &["g"], "the top of the scrollback"),
        KeyAction::new("bottom", &["G"], "the bottom"),
        KeyAction::new("visual", &["v"], "select by character"),
        KeyAction::new("visual-line", &["V"], "select by line"),
        KeyAction::new("copy", &["y"], "copy the selection"),
        KeyAction::new("search", &["/"], "search the scrollback"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("back", &["i", "Esc"], "back to the program"),
    ];

    fn of(program: Option<Program>) -> Self {
        Self {
            props: Props {
                program,
                output: None,
                scrollback: 10_000,
                title: None,
                border: Border::Auto,
                loading: None,
                root: false,
                linked: false,
                sets: crate::Remote::default(),
                report: Reporter::default(),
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

    /// Runs the program as root, through `sudo`. When sudo wants your
    /// password, a password field comes up over the terminal and what you
    /// type in it goes to sudo, kept nowhere; Esc there gives sudo none,
    /// and it gives up. When sudo still remembers your password, no field
    /// comes up. Off by default.
    #[must_use]
    pub fn as_root(mut self, root: bool) -> Self {
        self.props.root = root;
        self
    }

    /// A progress bar saying `label` across its middle until the program
    /// first writes, for one slow to start. None by default.
    #[must_use]
    pub fn loading(mut self, label: impl Into<String>) -> Self {
        self.props.loading = Some(label.into());
        self
    }

    /// Linked to the program, an i3tui app, so it shows as one of this
    /// app's own components: it's told a socket of the Terminal's own in
    /// `I3TUI_LINK`, draws in this app's colours and look, its title and
    /// status show on the border, and its components' events come out of
    /// this Terminal's `on_event`, their ids after this one's. It joins
    /// again when it's started again. A program that isn't an i3tui app
    /// runs as before. Off by default. See docs/extend/link.md.
    #[must_use]
    pub fn linked(mut self, linked: bool) -> Self {
        self.props.linked = linked;
        self
    }

    /// What to set in the linked program, by its components' ids: each
    /// value, focus or hiding new since the last `sets` is sent to it.
    /// Built with [`Remote::set`](crate::Remote::set), kept in the app's
    /// state, and given again as it changes.
    #[must_use]
    pub fn sets(mut self, sets: crate::Remote) -> Self {
        self.props.sets = sets;
        self
    }

    common_options!();
}

impl From<Terminal> for Element {
    fn from(mut term: Terminal) -> Self {
        term.props.report = term.common.reporter();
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
        Children, Component, Cx, Element, Handled, KeyCode, KeyEvent, Layout, Limits, Mods,
        MouseEvent, MouseKind, Size, Stack, Stream, leaf,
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
    use i3tui_text::cells::{CellStr, width};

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
        /// What a linked program says of itself, on the bottom border.
        status: Option<String>,
        ended: Option<u32>,
        failed: Option<String>,
    }

    #[cfg(all(unix, feature = "terminal"))]
    use crate::hosting::Hosting;

    /// Where the link would be, without one to be had.
    #[cfg(not(all(unix, feature = "terminal")))]
    struct Hosting;

    #[cfg(not(all(unix, feature = "terminal")))]
    #[allow(clippy::unused_self, reason = "the same methods as the real one")]
    impl Hosting {
        fn address(&self) -> String {
            String::new()
        }

        fn configure(&self, _: i3tui_link::Config) {}

        fn send(&self, _: &i3tui_link::Message) {}
    }

    /// A link for the program named `name`.
    #[cfg(all(unix, feature = "terminal"))]
    fn host(
        name: &str,
        config: i3tui_link::Config,
        heard: impl Fn(i3tui_link::Message) + Send + 'static,
    ) -> std::io::Result<Hosting> {
        Hosting::new(name, config, heard)
    }

    #[cfg(not(all(unix, feature = "terminal")))]
    fn host(
        _: &str,
        _: i3tui_link::Config,
        _: impl Fn(i3tui_link::Message) + Send + 'static,
    ) -> std::io::Result<Hosting> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    /// What a linked program is told to draw with: this app's colours and
    /// look.
    fn link_config(skin: &Skin) -> i3tui_link::Config {
        i3tui_link::Config {
            theme: skin.theme().role_colours(),
            look: i3tui_link::Look {
                plain: skin.look.plain,
                still: skin.look.still,
            },
            ..i3tui_link::Config::default()
        }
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

    /// What a program asking for its terminal's colours is told: the
    /// theme's. None when the theme leaves the ground to the terminal, or
    /// draws with no colour: there's nothing true to say.
    fn colours(skin: &Skin) -> Option<term::Colours> {
        if skin.look.plain {
            return None;
        }
        let theme = skin.theme();
        let rgb = |c: Color| match c {
            Color::Rgb(r, g, b) => Some((r, g, b)),
            _ => None,
        };
        let mut named = [(0, 0, 0); 16];
        for (n, slot) in (0u8..).zip(named.iter_mut()) {
            *slot = colour(vt100::Color::Idx(n), theme).and_then(rgb)?;
        }
        Some(term::Colours {
            text: rgb(theme.colour(Role::Text))?,
            ground: rgb(theme.colour(Role::Ground))?,
            named,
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

    /// A row of the screen as text, as vt100 writes it, with the column
    /// each cell's letters start at, read from the cells themselves. The
    /// screen's columns are vt100's, a char's width each, so an emoji
    /// with a skin tone takes two cells there and a ZWJ family more: a
    /// width measured from the text would put marks and cuts elsewhere.
    #[derive(Default)]
    struct Row {
        text: String,
        /// Each cell that holds letters or a blank before some: the byte
        /// it starts at, its column and its width.
        cells: Vec<(usize, u16, u16)>,
    }

    // Bytes: a row maps byte offsets in its text to the grid's columns.
    #[allow(clippy::disallowed_methods)]
    impl Row {
        fn of(screen: &vt100::Screen, r: u16, cols: u16) -> Self {
            let mut row = Self::default();
            let mut kept = (0, 0);
            let mut after_wide = false;
            for c in 0..cols {
                let Some(cell) = screen.cell(r, c) else {
                    break;
                };
                if after_wide {
                    after_wide = false;
                    continue;
                }
                after_wide = cell.is_wide();
                let wide = if cell.is_wide() { 2 } else { 1 };
                row.cells.push((row.text.len(), c, wide));
                if cell.has_contents() {
                    row.text.push_str(cell.contents());
                    kept = (row.text.len(), row.cells.len());
                } else {
                    row.text.push(' ');
                }
            }
            // Blanks after the last letter aren't written.
            row.text.truncate(kept.0);
            row.cells.truncate(kept.1);
            row
        }

        /// The column the letter at byte `at` is drawn on; past the end,
        /// the column after the last.
        fn col_of(&self, at: usize) -> u16 {
            match self.cells.iter().rev().find(|(byte, _, _)| *byte <= at) {
                Some(&(_, col, wide)) if at >= self.text.len() => col + wide,
                Some(&(_, col, _)) => col,
                None => 0,
            }
        }

        /// The bytes of the letter drawn over column `col`, empty at the
        /// end past the last.
        fn bytes_at(&self, col: u16) -> std::ops::Range<usize> {
            let at = self
                .cells
                .iter()
                .position(|&(_, from, wide)| from <= col && col < from + wide);
            match at {
                Some(i) => {
                    let end = self.cells.get(i + 1).map_or(self.text.len(), |c| c.0);
                    self.cells[i].0..end
                }
                None => self.text.len()..self.text.len(),
            }
        }
    }

    /// A line of the scrollback and the screen, by its number from the
    /// top of the scrollback, as a [`Row`]. It moves the view, so the
    /// caller puts it back.
    fn line_row(parser: &mut vt100::Parser<term::Asked>, line: usize) -> Row {
        let back = parser.screen().scrollback_len();
        let (rows, cols) = parser.screen().size();
        let offset = back.saturating_sub(line);
        parser.screen_mut().set_scrollback(offset);
        let top = back - parser.screen().scrollback();
        let row = line.saturating_sub(top);
        match u16::try_from(row) {
            Ok(r) if r < rows.get() => Row::of(parser.screen(), r, cols.get()),
            _ => Row::default(),
        }
    }

    /// Where `q` is in `text` with case ignored, as byte ranges of `text`.
    /// A letter can lower to more bytes than it is, `İ` to `i̇`, so the
    /// places are mapped back. Bytes throughout, nothing measured.
    #[allow(clippy::disallowed_methods)]
    fn found_in(text: &str, q: &str) -> Vec<std::ops::Range<usize>> {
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
            let last = from.get((start + i + q.len()).saturating_sub(1));
            if let (Some(at), Some(last)) = (from.get(start + i), last) {
                let end = last + text[*last..].chars().next().map_or(0, char::len_utf8);
                hits.push(*at..end);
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

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Terminal::KEYS;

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
            let screens = cx.use_ref(|| {
                let (r, c) = if room { (rows, cols) } else { (24, 80) };
                term::screen(r, c, p.scrollback)
            });
            let screen: Screen = screens.borrow().clone();
            // Which program this is, counted, and whether it wrote yet.
            let runs = cx.use_ref(|| 0u32);
            let wrote = cx.use_ref(|| false);
            // The lines scrolled out as last drawn.
            let had = cx.use_ref(|| 0usize);
            // Sudo asking for the password, as its thread says.
            let asking = cx.use_state(|| false);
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
            let spawn_running = running.clone();
            let (count, wrote_now, replay) = (runs.clone(), wrote.clone(), replayed.clone());
            let scrollback = p.scrollback;
            let askpass = cx.use_ref(|| None::<crate::askpass::Askpass>);
            let spawn_askpass = askpass.clone();
            let hosting = cx.use_ref(|| None::<Hosting>);
            let spawn_hosting = hosting.clone();
            let settings = link_config(&skin);
            let first_settings = settings.clone();
            let link_sender = sender.clone();
            cx.use_effect(
                (p.program.clone(), p.root, p.linked),
                move |(program, root, linked)| {
                    let run = *count.borrow() + 1;
                    *count.borrow_mut() = run;
                    if run > 1 {
                        // Another program: nothing of the last one's is kept.
                        let (r, c) = lock(&screens.borrow()).screen().size();
                        *screens.borrow_mut() = term::screen(r.get(), c.get(), scrollback);
                        *wrote_now.borrow_mut() = false;
                        *replay.borrow_mut() = None;
                        asking.set(false);
                        failed.set(None);
                        looking.set(Looking::default());
                    }
                    let program = match (program, linked) {
                        (Some(program), true) => {
                            let told = link_sender.clone();
                            let heard = move |message| {
                                let _ = told.send(Heard::Linked(message));
                            };
                            match host(program.name(), first_settings.clone(), heard) {
                                Ok(made) => {
                                    let mut program = program.clone();
                                    program
                                        .env
                                        .push((i3tui_link::ENV.to_owned(), made.address()));
                                    *spawn_hosting.borrow_mut() = Some(made);
                                    Some(program)
                                }
                                // Unlinked, it still runs.
                                Err(_) => Some(program.clone()),
                            }
                        }
                        (program, _) => program.clone(),
                    };
                    if let Some(program) = &program {
                        let program = if *root {
                            let ask = sender.clone();
                            let told = move || {
                                let _ = ask.send(Heard::Asked);
                            };
                            match crate::askpass::Askpass::new(told) {
                                Ok(made) => {
                                    let run_as = program.as_root(made.script());
                                    *spawn_askpass.borrow_mut() = Some(made);
                                    Some(run_as)
                                }
                                Err(why) => {
                                    failed.set(Some(format!("sudo: {why}")));
                                    None
                                }
                            }
                        } else {
                            Some(program.clone())
                        };
                        if let Some(program) = program {
                            match term::spawn(&program, &screens.borrow(), sender, run) {
                                Ok(run) => *spawn_running.borrow_mut() = Some(run),
                                Err(why) => failed.set(Some(why)),
                            }
                        }
                    }
                    // Dropped, it ends the program's process group, and the
                    // password's pipe goes.
                    move || {
                        spawn_running.borrow_mut().take();
                        spawn_askpass.borrow_mut().take();
                        spawn_hosting.borrow_mut().take();
                    }
                },
            );
            // A change of theme or look goes to the linked program.
            let configuring = hosting.clone();
            cx.use_effect(settings, move |settings| {
                if let Some(hosting) = configuring.borrow().as_ref() {
                    hosting.configure(settings.clone());
                }
            });
            // What the app sets in the program, sent as it changes.
            let setting = hosting.clone();
            let sent = cx.use_ref(crate::Remote::default);
            cx.use_effect(p.sets.clone(), move |sets| {
                for change in sets.since(&sent.borrow()) {
                    if let Some(hosting) = setting.borrow().as_ref() {
                        hosting.send(&i3tui_link::Message::Set {
                            id: change.id,
                            value: change.value,
                            focus: change.focus,
                            hidden: change.hidden,
                        });
                    }
                }
                *sent.borrow_mut() = sets.clone();
            });
            let report = p.report.sender(cx);
            let notes = cx.peek_context::<crate::PaneNotes>();
            // Each ask's field is new, so nothing typed at the last is kept.
            let asks = cx.use_state(|| 0u32);
            look.failed = failed.get();
            for h in heard {
                match h {
                    // The last program's, heard late.
                    Heard::Wrote(run) | Heard::Ended(run, _) if run != *runs.borrow() => {}
                    Heard::Wrote(_) => *wrote.borrow_mut() = true,
                    Heard::Asked => {
                        asking.set(true);
                        asks.set(asks.get().wrapping_add(1));
                    }
                    Heard::Ended(_, code) => {
                        look.ended = Some(code);
                        asking.set(false);
                        emit.emit(TerminalExited { code });
                    }
                    Heard::Linked(message) => match message {
                        i3tui_link::Message::Title { text } => look.title = Some(text),
                        i3tui_link::Message::Status { text } => {
                            look.status = (!text.is_empty()).then_some(text);
                        }
                        i3tui_link::Message::Event { event } => {
                            report.send_inner(&event.id, &event.event, event.value);
                        }
                        i3tui_link::Message::Keys { keys } => {
                            if let Some(notes) = &notes {
                                notes
                                    .set_keys(keys.into_iter().map(|k| (k.keys, k.does)).collect());
                            }
                        }
                        _ => {}
                    },
                }
            }
            // Until the program first writes, or ends or fails first; not
            // over the password field.
            let loading = p
                .loading
                .clone()
                .filter(|_| p.program.is_some() && !*wrote.borrow() && !asking.get())
                .filter(|_| look.ended.is_none() && look.failed.is_none());
            {
                let mut parser = lock(&screen);
                let asked = parser.callbacks_mut();
                let theirs = colours(&skin);
                if asked.colours != theirs {
                    asked.colours = theirs;
                }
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
                if let (None, Some(status)) = (look.ended, &look.status) {
                    let said = format!(" {status} ");
                    let room = area.width.saturating_sub(4);
                    put(
                        buf,
                        buf.area,
                        2,
                        area.height.saturating_sub(1),
                        &said,
                        width(&said).get().min(room),
                        skin.muted(),
                    );
                }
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
            // Scrolled back, the lines looked at stay as more come in.
            if look.offset > 0 {
                look.offset += back.saturating_sub(*had.borrow());
            }
            *had.borrow_mut() = back;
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
                        let line = Row::of(screen_now, r, cols);
                        // Found in the text itself: a letter lowered can
                        // take more bytes, so the lowered text's places
                        // aren't the text's.
                        for hit in found_in(&line.text, q) {
                            marks.push((line.col_of(hit.start), line.col_of(hit.end)));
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
                // While sudo asks, nothing typed reaches the program: a key
                // before the field has the focus may be the password's.
                if asking.get() {
                    return Handled::stay();
                }
                let mut look = looking.get();
                let mut parser = lock(&screen_k);
                let back = parser.screen().scrollback_len();
                let total = back + rows_n;
                // `$mod+Esc` leaves terminal mode, keys handed on or not;
                // other `$mod` keys are the app's.
                if m.held(key) || (key.code == KeyCode::Esc && m.with(key)) {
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
                    // Every key is the program's: an `l` typed is no move.
                    return Handled::stay();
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
                let row = line_row(&mut parser, look.at.0);
                let text = &row.text;
                // The column of the last letter on the line.
                let last_col = {
                    let kept = text.trim_end();
                    let start = kept
                        .grapheme_indices(true)
                        .next_back()
                        .map_or(0, |(at, _)| at);
                    row.col_of(start)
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
                        // The letter after the next space past the cursor.
                        let next = CellStr::new(text).graphemes().find_map(|g| {
                            (row.col_of(g.at) > col && g.is_space() && !text[g.end()..].is_empty())
                                .then(|| row.col_of(g.end()))
                        });
                        look.at.1 = next.unwrap_or(col);
                    }
                    KeyCode::Char('b') => {
                        let head = &text[..row.bytes_at(col).start];
                        let start = head.trim_end().rfind(' ').map_or(0, |i| i + 1);
                        look.at.1 = row.col_of(start);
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
                            let r = line_row(&mut parser, l);
                            let t = &r.text;
                            let from = if whole || l != a.0 {
                                0
                            } else {
                                r.bytes_at(a.1).start
                            };
                            let kept = if whole || l != b.0 {
                                t.get(from..)
                            } else {
                                let to = r.bytes_at(b.1).end;
                                t.get(from..to.max(from))
                            }
                            .unwrap_or_default();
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
                if asking.get() {
                    return Handled::Yes;
                }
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
            // In terminal mode every key is the program's, out of reach of
            // remaps; a search is typed as typed.
            let now = looking.get();
            let screen = leaf(painted)
                .focusable(true)
                .typing(now.typing.is_some())
                .key_mode(
                    matches!(now.mode, Mode::Visual(_)).then_some(i3tui_kernel::KeyMode::Visual),
                )
                .on_key(on_key)
                .on_paste(on_paste)
                .on_mouse(on_mouse);
            let screen = if now.mode == Mode::Terminal {
                screen.keys_apart()
            } else {
                screen
            };
            let over: Option<Element> = if asking.get() {
                let name = p.program.as_ref().map_or("it", term::Program::name);
                Some(password_field(name, &askpass, asking).key(format!("ask-{}", asks.get())))
            } else {
                loading.map(|label| crate::Progress::indeterminate().label(label).into())
            };
            match over {
                Some(over) => {
                    Element::from(Stack::new().child(screen).child(over)).layout(Middle { edge })
                }
                None => screen,
            }
        }
    }

    /// The field sudo's password is typed into: Enter hands it to sudo,
    /// Esc hands it none.
    fn password_field(
        name: &str,
        askpass: &i3tui_kernel::Ref<Option<crate::askpass::Askpass>>,
        asking: i3tui_kernel::State<bool>,
    ) -> Element {
        let (to_answer, to_refuse) = (askpass.clone(), askpass.clone());
        let field = crate::Input::new("")
            .kind(crate::InputKind::Password)
            .label(format!("sudo password to run {name}"))
            .autofocus(true)
            .on_submit(move |mut typed| {
                if let Some(askpass) = to_answer.borrow().as_ref() {
                    askpass.answer(&mut typed);
                }
                asking.set(false);
            });
        Element::from(field)
            .keys_apart()
            .on_key(move |key: &KeyEvent| {
                if key.code != KeyCode::Esc {
                    return Handled::No;
                }
                if let Some(askpass) = to_refuse.borrow().as_ref() {
                    askpass.refuse();
                }
                asking.set(false);
                Handled::Yes
            })
    }

    /// The screen in the whole area, and over its middle, inside the
    /// border and two cells in from each side, the loading bar or the
    /// password field, as high as it measures.
    struct Middle {
        edge: u16,
    }

    impl Layout for Middle {
        fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
            let mut size = Size::default();
            if !children.is_empty() {
                size = children.measure(0, limits);
            }
            limits.clamp(size)
        }

        fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
            let inset = self.edge + 2;
            let wide = area.width.saturating_sub(inset * 2);
            let high = children
                .measure(
                    1,
                    Limits {
                        min: Size::default(),
                        max: Size {
                            width: wide,
                            height: area.height,
                        },
                    },
                )
                .height
                .clamp(1, area.height.max(1))
                .min(area.height);
            let bar = Rect::new(
                area.x + inset.min(area.width),
                area.y + (area.height - high) / 2,
                wide,
                high,
            );
            out.extend([area, bar]);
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
            let shown_rows = parser.screen().size().0.get();
            for r in 0..shown_rows {
                let line = top + usize::from(r);
                if line < next {
                    continue;
                }
                next = line + 1;
                let shown = Row::of(parser.screen(), r, cols.get());
                for hit in found_in(&shown.text, q) {
                    hits.push((line, shown.col_of(hit.start)));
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

    #[cfg(test)]
    mod tests {
        use std::num::NonZeroU16;

        use super::Row;

        fn row_of(bytes: &str) -> Row {
            let size = |n| NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN);
            let mut parser = vt100::Parser::new(size(2), size(30), 0);
            parser.process(bytes.as_bytes());
            Row::of(parser.screen(), 0, 30)
        }

        #[test]
        fn a_row_s_columns_are_the_grid_s_after_a_skin_tone_and_a_family() {
            // vt100 gives 👍 and 🏽 two cells each, and each person of a
            // family two: the columns of "ok" are where it draws them.
            for line in [
                "\u{1f44d}\u{1f3fd} ok",
                "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} ok",
            ] {
                let mut parser = vt100::Parser::new(
                    NonZeroU16::new(2).unwrap_or(NonZeroU16::MIN),
                    NonZeroU16::new(30).unwrap_or(NonZeroU16::MIN),
                    0,
                );
                parser.process(line.as_bytes());
                let o = (0..30)
                    .find(|c| {
                        parser
                            .screen()
                            .cell(0, *c)
                            .is_some_and(|cell| cell.contents() == "o")
                    })
                    .unwrap_or(0);
                let row = row_of(line);
                let at = row.text.find("ok").unwrap_or(0);
                assert_eq!(row.col_of(at), o, "{line:?}");
                assert_eq!(&row.text[row.bytes_at(o)], "o", "{line:?}");
                assert_eq!(&row.text[row.bytes_at(o + 1)], "k", "{line:?}");
            }
        }

        #[test]
        fn a_wide_letter_answers_for_both_its_columns() {
            let row = row_of("a\u{65e5}b");
            assert_eq!(row.col_of(1), 1);
            assert_eq!(&row.text[row.bytes_at(1)], "\u{65e5}");
            assert_eq!(&row.text[row.bytes_at(2)], "\u{65e5}");
            assert_eq!(&row.text[row.bytes_at(3)], "b");
            assert_eq!(row.col_of(usize::MAX), 4, "past the end");
            assert!(row.bytes_at(9).is_empty());
        }
    }
}
