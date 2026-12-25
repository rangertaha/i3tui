//! The checks every layer's tests share, behind the `testing` feature.
//!
//! Each holds after any run of events: the pool in step, the hit map
//! where it was drawn, nothing drawn past its owner's rect, no colour of
//! a theme gone, no ground drawn as text, the cursor in the line typed
//! in, the row on among the rows drawn, and text that reads.
//! A layer's own test runs its check alone; a driver over the whole
//! stack runs them all after every step with [`check_frame`].

use std::borrow::Cow;
use std::collections::HashSet;

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier};

use crate::component::{MenuEntry, Pick, Progress, Subject};
use crate::{
    Act, App, Bg, Chord, CommandError, Component, Effect, Fg, Key, Keymaps, Manager, NoApp,
    Outcome, PaneCtx, PaneView, State, Stroke, Theme, contrast,
};

/// What a fenced pane writes on every cell of its buffer past its area.
pub const MARK: &str = "▒";

/// The least contrast text keeps with its ground, as WCAG asks of large
/// text and of what isn't body text.
pub const LEAST_CONTRAST: f64 = 3.0;

/// The key event a terminal sends for `chord`, with Alt as `$mod`.
#[must_use]
pub fn key_event(chord: Chord) -> KeyEvent {
    let mut mods = KeyModifiers::NONE;
    if chord.modifier || chord.alt {
        mods |= KeyModifiers::ALT;
    }
    if chord.ctrl {
        mods |= KeyModifiers::CONTROL;
    }
    if chord.shift {
        mods |= KeyModifiers::SHIFT;
    }
    let code = match chord.key {
        Key::Char(c) if chord.shift && c.is_ascii_digit() => {
            // What a US keyboard sends for Shift and a digit.
            let over = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];
            KeyCode::Char(
                c.to_digit(10)
                    .and_then(|d| over.get(d as usize))
                    .copied()
                    .unwrap_or(c),
            )
        }
        Key::Char(c) if chord.shift => KeyCode::Char(c.to_ascii_uppercase()),
        Key::Char(c) => KeyCode::Char(c),
        Key::Enter => KeyCode::Enter,
        Key::Esc => KeyCode::Esc,
        Key::Tab if chord.shift => KeyCode::BackTab,
        Key::Tab => KeyCode::Tab,
        Key::Space => KeyCode::Char(' '),
        Key::Backspace => KeyCode::Backspace,
        Key::Delete => KeyCode::Delete,
        Key::Insert => KeyCode::Insert,
        Key::Left => KeyCode::Left,
        Key::Right => KeyCode::Right,
        Key::Up => KeyCode::Up,
        Key::Down => KeyCode::Down,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
        Key::F(n) => KeyCode::F(n),
    };
    KeyEvent::new(code, mods)
}

/// What a test drives the tiling with: keys, the mouse, pastes and
/// command lines in, the screen, the cursor, the hit map and the session
/// out. Tests written against it run on any tiling that implements it.
pub trait Driver {
    /// What an event asks of the host.
    type Effect;

    /// Sends one key.
    fn key(&mut self, key: KeyEvent) -> Vec<Self::Effect>;

    /// Presses the keys `keys` names, separated by spaces and written as a
    /// binding writes them (`$mod+Shift+h`, `Return`, `j`).
    ///
    /// # Panics
    ///
    /// When a word isn't a key.
    fn press(&mut self, keys: &str) -> Vec<Self::Effect> {
        let mut effects = Vec::new();
        for text in keys.split_whitespace() {
            let Ok(chord) = text.parse::<Chord>() else {
                panic!("{text} is a key");
            };
            effects.extend(self.key(key_event(chord)));
        }
        effects
    }

    /// Sends one mouse event.
    fn mouse(&mut self, mouse: MouseEvent) -> Vec<Self::Effect>;

    /// A left button press at `column`, `row`. What's there comes from
    /// the last frame drawn.
    fn click(&mut self, column: u16, row: u16) -> Vec<Self::Effect> {
        self.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column,
            row,
            modifiers: KeyModifiers::NONE,
        })
    }

    /// Pastes `text`, as a bracketed paste.
    fn paste(&mut self, text: &str) -> Vec<Self::Effect>;

    /// Makes the screen `width` by `height` for the frames after.
    fn resize(&mut self, width: u16, height: u16);

    /// Draws a frame and gives the buffer and the cursor.
    fn frame(&mut self) -> (Buffer, Option<Position>);

    /// Draws a frame on a terminal and gives its text, a line a row with
    /// the spaces at the end cut.
    fn screen(&mut self) -> String;

    /// Draws a frame and gives where the cursor is.
    fn cursor(&mut self) -> Option<Position> {
        self.frame().1
    }

    /// What a click at `at` reaches, as debug text, from the last frame.
    fn hit_at(&self, at: Position) -> Option<String>;

    /// The session as it would be stored.
    fn state(&self) -> State;

    /// Runs a command line, as `:` runs it.
    ///
    /// # Errors
    ///
    /// When the line doesn't read as a command.
    fn run(&mut self, line: &str) -> Result<Vec<Self::Effect>, CommandError>;
}

impl<A: App> Driver for Manager<A> {
    type Effect = Effect<A>;

    fn key(&mut self, key: KeyEvent) -> Vec<Effect<A>> {
        self.update(crate::Event::Key(key))
    }

    fn mouse(&mut self, mouse: MouseEvent) -> Vec<Effect<A>> {
        self.update(crate::Event::Mouse(mouse))
    }

    fn paste(&mut self, text: &str) -> Vec<Effect<A>> {
        self.update(crate::Event::Paste(text.to_owned()))
    }

    fn resize(&mut self, width: u16, height: u16) {
        self.resize_screen(Rect::new(0, 0, width, height));
    }

    fn frame(&mut self) -> (Buffer, Option<Position>) {
        let (width, height) = driven_size(self.drawn_screen());
        draw(self, width, height)
    }

    fn screen(&mut self) -> String {
        let (width, height) = driven_size(self.drawn_screen());
        let Ok(mut terminal) = ratatui::Terminal::new(TestBackend::new(width, height));
        assert!(terminal.draw(|frame| self.view(frame)).is_ok());
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn hit_at(&self, at: Position) -> Option<String> {
        Manager::hit_at(self, at)
    }

    fn state(&self) -> State {
        Manager::state(self)
    }

    fn run(&mut self, line: &str) -> Result<Vec<Effect<A>>, CommandError> {
        self.command(line)
    }
}

/// The size a driver draws at: the screen's, 80 by 24 before any.
fn driven_size(screen: Rect) -> (u16, u16) {
    if screen.is_empty() {
        (80, 24)
    } else {
        (screen.width, screen.height)
    }
}

/// Closes what overlay is open as a person would, with Escape, and a
/// timer's lock, which takes every key, with `timer cancel`: never a loop
/// that waits for ever on a lock a run of keys put up.
///
/// # Panics
///
/// When an overlay stays open after all that.
pub fn close_overlays<A: App>(m: &mut Manager<A>) {
    for _ in 0..32 {
        if !m.overlay_open() {
            return;
        }
        let _ = m.update(crate::Event::Key(key_event(Chord::plain(Key::Esc))));
    }
    let _ = m.command("timer cancel");
    assert!(!m.overlay_open(), "an overlay nothing closes");
}

/// `m` drawn on a screen of `width` by `height`: the buffer and the
/// cursor.
pub fn draw<A: App>(m: &mut Manager<A>, width: u16, height: u16) -> (Buffer, Option<Position>) {
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    let cursor = m.render(area, &mut buf);
    (buf, cursor)
}

/// The pool and the tables beside it in step, and the session as it
/// would be stored one i3tui reads back.
///
/// # Errors
///
/// What is out of step.
pub fn check_pool<A: App>(m: &Manager<A>) -> Result<(), String> {
    m.check_consistent()?;
    m.state()
        .check()
        .map_err(|why| format!("the session stored is refused: {why:?}"))
}

/// The four corners of `area`, a non-empty one.
fn corners(area: Rect) -> [Position; 4] {
    let (right, bottom) = (area.right() - 1, area.bottom() - 1);
    [
        Position::new(area.x, area.y),
        Position::new(right, area.y),
        Position::new(area.x, bottom),
        Position::new(right, bottom),
    ]
}

/// Every area the last draw recorded for the mouse is on `screen`, and
/// at each of its corners a click reaches what was drawn on top there.
///
/// # Errors
///
/// The first area off the screen or corner that reaches something else.
pub fn check_hits<A: App>(m: &Manager<A>, screen: Rect) -> Result<(), String> {
    let areas = m.hit_areas();
    for hit in &areas {
        if hit.area.is_empty() {
            return Err(format!("{hit:?} is empty"));
        }
        if hit.area.intersection(screen) != hit.area {
            return Err(format!("{hit:?} runs off the screen {screen:?}"));
        }
        for corner in corners(hit.area) {
            let top = areas
                .iter()
                .filter(|other| other.area.contains(corner))
                .max_by_key(|other| other.z)
                .map(|top| top.target.clone());
            let reached = m.hit_at(corner);
            if reached != top {
                return Err(format!(
                    "a click at {corner:?} reaches {reached:?}, drawn there is {top:?}"
                ));
            }
        }
    }
    Ok(())
}

/// No [`MARK`] in `buf` outside every shown pane's inside and the open
/// overlay: what a pane writes past its area never shows.
///
/// # Errors
///
/// The first cell marked outside.
pub fn check_clipped<A: App>(m: &Manager<A>, buf: &Buffer) -> Result<(), String> {
    let insides: Vec<Rect> = m
        .tree()
        .panes()
        .into_iter()
        .filter_map(|pane| m.drawn_inside(pane))
        .collect();
    // The map's preview of the panes is the overlay's: it is in there.
    let overlay: Vec<Rect> = m
        .hit_areas()
        .into_iter()
        .filter(|hit| hit.target.starts_with("Overlay("))
        .map(|hit| hit.area)
        .collect();
    for at in buf.area.positions() {
        if buf[at].symbol() == MARK && !insides.iter().chain(&overlay).any(|area| area.contains(at))
        {
            return Err(format!(
                "a pane's cell at {at:?}, outside every pane's inside and the overlay"
            ));
        }
    }
    Ok(())
}

/// The cursor, when there is one, is on `screen` and in the line typed
/// in: the overlay's when one is open, else the focused pane's inside.
///
/// # Errors
///
/// Where the cursor is and the line it should be in.
pub fn check_cursor<A: App>(
    m: &Manager<A>,
    screen: Rect,
    cursor: Option<Position>,
) -> Result<(), String> {
    let Some(at) = cursor else {
        return Ok(());
    };
    if !screen.contains(at) {
        return Err(format!("the cursor {at:?} off the screen {screen:?}"));
    }
    let line = if m.overlay_open() {
        m.drawn_typing()
    } else {
        m.tree().focused().and_then(|pane| m.drawn_inside(pane))
    };
    if line.is_some_and(|line| line.contains(at)) {
        Ok(())
    } else {
        Err(format!(
            "the cursor {at:?} outside the line typed in {line:?}"
        ))
    }
}

/// The row an overlay's list drew as the one on is among the rows it
/// drew, and a click on it reaches it: the cursor is in sight.
///
/// # Errors
///
/// The row on, and the rows drawn.
pub fn check_row_on<A: App>(m: &Manager<A>) -> Result<(), String> {
    let Some(on) = m.drawn_row_on() else {
        return Ok(());
    };
    let target = format!("Overlay(Row({on}))");
    let areas = m.hit_areas();
    let Some(row) = areas.iter().find(|hit| hit.target == target) else {
        let drawn: Vec<&str> = areas
            .iter()
            .map(|hit| hit.target.as_str())
            .filter(|target| target.starts_with("Overlay(Row("))
            .collect();
        return Err(format!("row {on} is on, the rows drawn are {drawn:?}"));
    };
    let at = Position::new(row.area.x, row.area.y);
    match m.hit_at(at) {
        Some(reached) if reached == target => Ok(()),
        reached => Err(format!("a click on row {on} reaches {reached:?}")),
    }
}

/// A theme whose every colour is `Rgb(tag, n, tag)`, `n` the role's
/// place: no colour of it is any other theme's, so a cell left in it is
/// found.
#[must_use]
pub fn tagged(tag: u8) -> Theme {
    let mut n = 0u8;
    let mut next = || {
        n += 7;
        Color::Rgb(tag, n, tag)
    };
    let mut theme = Theme::default();
    for role in [
        &mut theme.focused,
        &mut theme.title,
        &mut theme.text,
        &mut theme.muted,
        &mut theme.danger,
        &mut theme.warning,
        &mut theme.ok,
        &mut theme.info,
        &mut theme.new,
        &mut theme.target,
    ]
    .into_iter()
    .chain(theme.rule.iter_mut())
    .chain(theme.series.iter_mut())
    {
        *role = Fg::new(next());
    }
    for role in [&mut theme.unfocused, &mut theme.indicator, &mut theme.scope] {
        *role = Stroke::new(next());
    }
    for role in [
        &mut theme.selected,
        &mut theme.bar,
        &mut theme.ground,
        &mut theme.tabs,
        &mut theme.panel,
        &mut theme.heading,
        &mut theme.column,
        &mut theme.mode,
    ] {
        *role = Bg::new(next());
    }
    theme
}

/// Every colour a theme gives, a role's, the terminal's own left out.
#[must_use]
pub fn colours(theme: &Theme) -> HashSet<Color> {
    [
        theme.focused,
        theme.title,
        theme.text,
        theme.muted,
        theme.danger,
        theme.warning,
        theme.ok,
        theme.info,
        theme.new,
        theme.target,
    ]
    .into_iter()
    .chain(theme.rule)
    .chain(theme.series)
    .map(Fg::colour)
    .chain([theme.unfocused, theme.indicator, theme.scope].map(Stroke::colour))
    .chain(
        [
            theme.selected,
            theme.bar,
            theme.ground,
            theme.tabs,
            theme.panel,
            theme.heading,
            theme.column,
            theme.mode,
        ]
        .map(Bg::colour),
    )
    .filter(|colour| *colour != Color::Reset)
    .collect()
}

/// Each cell of `buf` in one of the colours `old`, said with where.
#[must_use]
pub fn stale_cells<S: std::hash::BuildHasher>(
    buf: &Buffer,
    old: &HashSet<Color, S>,
) -> Vec<String> {
    buf.area
        .positions()
        .filter_map(|at| {
            let cell = &buf[at];
            [cell.fg, cell.bg]
                .into_iter()
                .find(|colour| old.contains(colour))
                .map(|colour| format!("{at:?} {:?} {colour:?}", cell.symbol()))
        })
        .collect()
}

/// Whether `symbol` is a line or a block: a frame's line, a gauge's or a
/// chart's fill. Lines are blended toward the ground on purpose, and a
/// block's fill is its foreground and background alike.
#[must_use]
pub fn drawing(symbol: &str) -> bool {
    symbol
        .chars()
        .all(|c| ('\u{2500}'..='\u{259f}').contains(&c) || ('\u{2800}'..='\u{28ff}').contains(&c))
}

/// Each cell of text in `buf` whose colour has less than
/// [`LEAST_CONTRAST`] with its ground, the terminal's own colours read as
/// `theme`'s text and ground.
#[must_use]
pub fn faint_text(buf: &Buffer, theme: &Theme) -> Vec<String> {
    let mut short = Vec::new();
    for (at, cell) in buf.content().iter().enumerate() {
        let symbol = cell.symbol();
        if symbol.trim().is_empty() || drawing(symbol) || symbol == MARK {
            continue;
        }
        let fg = match cell.fg {
            Color::Reset => theme.text.colour(),
            colour => colour,
        };
        let bg = match cell.bg {
            Color::Reset => theme.ground.colour(),
            colour => colour,
        };
        let (fg, bg) = if cell.modifier.contains(Modifier::REVERSED) {
            (bg, fg)
        } else {
            (fg, bg)
        };
        let ratio = contrast(fg, bg);
        if ratio < LEAST_CONTRAST {
            let (x, y) = buf.pos_of(at);
            short.push(format!(
                "({x}, {y}) {symbol:?}: {fg:?} on {bg:?}, {ratio:.2}:1"
            ));
        }
    }
    short
}

/// Each cell of text in `buf` drawn in one of `theme`'s grounds, a colour
/// no text or line role of it has: a [`Bg`] turned into a raw colour and
/// drawn as text. Lines and blocks may take a ground's colour (a fill, a
/// swatch), so only text is looked at.
#[must_use]
pub fn grounds_as_text(buf: &Buffer, theme: &Theme) -> Vec<String> {
    let inks: HashSet<Color> = [
        theme.focused,
        theme.title,
        theme.text,
        theme.muted,
        theme.danger,
        theme.warning,
        theme.ok,
        theme.info,
        theme.new,
        theme.target,
    ]
    .into_iter()
    .chain(theme.rule)
    .chain(theme.series)
    .map(Fg::colour)
    .chain([theme.unfocused, theme.indicator, theme.scope].map(Stroke::colour))
    .collect();
    let grounds: HashSet<Color> = [
        theme.selected,
        theme.bar,
        theme.ground,
        theme.tabs,
        theme.panel,
        theme.heading,
        theme.column,
        theme.mode,
    ]
    .map(Bg::colour)
    .into_iter()
    .filter(|colour| *colour != Color::Reset && !inks.contains(colour))
    .collect();
    let mut wrong = Vec::new();
    for (at, cell) in buf.content().iter().enumerate() {
        let symbol = cell.symbol();
        if symbol.trim().is_empty() || drawing(symbol) || symbol == MARK {
            continue;
        }
        // Reversed, the text takes the cell's ground on purpose: a tab
        // or a row inverted.
        if cell.modifier.contains(Modifier::REVERSED) {
            continue;
        }
        // A chip's text is picked to read on its colour, and that can be
        // white, which a light theme's ground is too.
        if cell.fg == i3tui_theme::on(cell.bg) {
            continue;
        }
        if grounds.contains(&cell.fg) {
            let (x, y) = buf.pos_of(at);
            wrong.push(format!(
                "({x}, {y}) {symbol:?}: text in the ground {:?}",
                cell.fg
            ));
        }
    }
    wrong
}

/// The themes a run put in force: the colours of each, so a cell left
/// in one no longer in force is found.
#[derive(Debug, Default, Clone)]
pub struct Themes {
    tagged: HashSet<Color>,
    others: HashSet<Color>,
}

impl Themes {
    /// The theme [`tagged`] by `tag`, its colours remembered.
    pub fn tagged(&mut self, tag: u8) -> Theme {
        let theme = tagged(tag);
        self.tagged.extend(colours(&theme));
        theme
    }

    /// Remembers `theme`, in force now, when it is no tagged one. The
    /// two colours text on a chip takes, whatever the theme, are left
    /// out: a chip in any theme draws in them.
    pub fn in_force(&mut self, theme: &Theme) {
        let all = colours(theme);
        if !all.is_subset(&self.tagged) {
            let on_chips = [Color::Black, Color::White].map(|ground| Theme::chip(ground).fg);
            self.others.extend(
                all.into_iter()
                    .filter(|colour| !on_chips.contains(&Some(*colour))),
            );
        }
    }

    /// The colours of themes put in force before and not `now`'s: every
    /// tagged one's, and under a tagged theme every other theme's too
    /// (no colour of a tagged theme is any other's, so none of those is
    /// drawn but by a theme kept past its time).
    #[must_use]
    pub fn old(&self, now: &Theme) -> HashSet<Color> {
        let kept = colours(now);
        let mut old: HashSet<Color> = self.tagged.difference(&kept).copied().collect();
        if kept.is_subset(&self.tagged) {
            old.extend(self.others.difference(&kept));
        }
        old
    }
}

/// Every check of a frame: `buf` and `cursor`, as `m` drew them last.
/// The text's contrast is checked when the theme in force is a built-in
/// one (a tagged theme is all one dark hue).
///
/// # Errors
///
/// The first check that fails, named.
pub fn check_frame<A: App>(
    m: &Manager<A>,
    (buf, cursor): (&Buffer, Option<Position>),
    themes: &Themes,
) -> Result<(), String> {
    let screen = buf.area;
    check_pool(m).map_err(|why| format!("pool: {why}"))?;
    check_hits(m, screen).map_err(|why| format!("hit map: {why}"))?;
    check_clipped(m, buf).map_err(|why| format!("clipping: {why}"))?;
    check_cursor(m, screen, cursor).map_err(|why| format!("cursor: {why}"))?;
    check_row_on(m).map_err(|why| format!("row on: {why}"))?;
    let theme = m.theme();
    let stale = stale_cells(buf, &themes.old(theme));
    if !stale.is_empty() {
        return Err(format!(
            "theme: cells in a colour of a theme gone:\n{}",
            stale.join("\n")
        ));
    }
    let wrong = grounds_as_text(buf, theme);
    if !wrong.is_empty() {
        return Err(format!(
            "theme: a ground drawn as text:\n{}",
            wrong.join("\n")
        ));
    }
    if crate::THEMES
        .iter()
        .any(|name| Theme::named(name).as_ref() == Some(theme))
    {
        let faint = faint_text(buf, theme);
        if !faint.is_empty() {
            return Err(format!(
                "contrast: text that won't read:\n{}",
                faint.join("\n")
            ));
        }
    }
    Ok(())
}

/// A pane that draws what its component draws and then writes [`MARK`]
/// on every cell of the buffer past the area it was handed, so a draw
/// that lets a pane's cells through to its neighbours is caught by
/// [`check_clipped`]. Everything else is the component's.
pub struct Fenced<A: App = NoApp>(pub Box<dyn Component<A>>);

impl<A: App> Component<A> for Fenced<A> {
    fn title(&self) -> Cow<'_, str> {
        self.0.title()
    }
    fn render(&mut self, area: Rect, buf: &mut Buffer, pane: &PaneView<'_>) {
        self.0.render(area, buf, pane);
        for at in buf.area.positions() {
            if !area.contains(at) {
                buf[at].set_symbol(MARK);
            }
        }
    }
    fn foreground(&self) -> Option<String> {
        self.0.foreground()
    }
    fn keymaps(&self) -> Keymaps {
        self.0.keymaps()
    }
    fn act(&mut self, act: &Act, pane: &mut PaneCtx<'_>) -> Outcome<A> {
        self.0.act(act, pane)
    }
    fn report(&self) -> Option<serde_json::Value> {
        self.0.report()
    }
    fn status(&self) -> Option<String> {
        self.0.status()
    }
    fn hints(&self) -> Vec<String> {
        self.0.hints()
    }
    fn menu(&self) -> Vec<(String, Vec<MenuEntry>)> {
        self.0.menu()
    }
    fn subject(&self) -> Option<Subject> {
        self.0.subject()
    }
    fn failures(&self) -> u64 {
        self.0.failures()
    }
    fn matches(&self) -> u64 {
        self.0.matches()
    }
    fn progress(&self) -> Option<Progress> {
        self.0.progress()
    }
    fn running(&self) -> Option<std::time::Duration> {
        self.0.running()
    }
    fn watch(&mut self, pattern: Option<&str>) {
        self.0.watch(pattern);
    }
    fn badge(&self) -> Option<(String, bool)> {
        self.0.badge()
    }
    fn bar_word(&self) -> Option<String> {
        self.0.bar_word()
    }
    fn take_selection(&mut self) -> Option<(String, serde_json::Value)> {
        self.0.take_selection()
    }
    fn animating(&self) -> bool {
        self.0.animating()
    }
    fn fits(&self) -> bool {
        self.0.fits()
    }
    fn wanted_height(&self) -> Option<u16> {
        self.0.wanted_height()
    }
    fn has_items(&self) -> bool {
        self.0.has_items()
    }
    fn focus_item(&mut self, direction: crate::tree::Direction) -> bool {
        self.0.focus_item(direction)
    }
    fn enter_items(&mut self, from: crate::tree::Direction) {
        self.0.enter_items(from);
    }
    fn move_item(&mut self, direction: crate::tree::Direction) -> bool {
        self.0.move_item(direction)
    }
    fn lock_item(&mut self) -> Option<bool> {
        self.0.lock_item()
    }
    fn take_refocus(&mut self) -> bool {
        self.0.take_refocus()
    }
    fn item_name(&self) -> Option<String> {
        self.0.item_name()
    }
    fn named(&self) -> bool {
        self.0.named()
    }
    fn metrics(&self) -> Vec<(String, u64)> {
        self.0.metrics()
    }
    fn settling(&self) -> bool {
        self.0.settling()
    }
    fn hidden(&self) -> bool {
        self.0.hidden()
    }
    fn stale(&self) -> bool {
        self.0.stale()
    }
    fn min_size(&self) -> (u16, u16) {
        self.0.min_size()
    }
    fn focus_lost(&mut self) {
        self.0.focus_lost();
    }
    fn set_theme(&mut self, theme: &Theme) {
        self.0.set_theme(theme);
    }
    fn click(&mut self, at: Position, double: bool, pane: &mut PaneCtx<'_>) -> Outcome<A> {
        self.0.click(at, double, pane)
    }
    fn margin(&self, area: Rect, view: &PaneView<'_>) -> u16 {
        self.0.margin(area, view)
    }
    fn drawn_key(&self) -> Option<u64> {
        self.0.drawn_key()
    }
    fn select(&mut self, at: Position, how: Pick, pane: &mut PaneCtx<'_>) -> Outcome<A> {
        self.0.select(at, how, pane)
    }
    fn released(&mut self, pane: &mut PaneCtx<'_>) -> Outcome<A> {
        self.0.released(pane)
    }
    fn scroll(&mut self, down: bool, lines: usize, pane: &mut PaneCtx<'_>) -> Outcome<A> {
        self.0.scroll(down, lines, pane)
    }
    fn scroll_at(
        &mut self,
        at: Position,
        down: bool,
        lines: usize,
        pane: &mut PaneCtx<'_>,
    ) -> Outcome<A> {
        self.0.scroll_at(at, down, lines, pane)
    }
    fn commands(&self) -> Vec<(String, String)> {
        self.0.commands()
    }
    fn complete(&self, line: &str) -> Vec<String> {
        self.0.complete(line)
    }
    fn run(&mut self, line: &str, pane: &mut PaneCtx<'_>) -> Outcome<A> {
        self.0.run(line, pane)
    }
    fn position(&self) -> Option<String> {
        self.0.position()
    }
    fn cursor(&self) -> Option<Position> {
        self.0.cursor()
    }
    fn cursor_shape(&self) -> i3tui_kernel::CursorShape {
        self.0.cursor_shape()
    }
    fn due(&self) -> Option<std::time::Duration> {
        self.0.due()
    }
    fn raw_keys(&self) -> bool {
        self.0.raw_keys()
    }
    fn takes_paste(&self) -> bool {
        self.0.takes_paste()
    }
    fn key(&mut self, chord: Chord, pane: &mut PaneCtx<'_>) -> Outcome<A> {
        self.0.key(chord, pane)
    }
    fn asked(&mut self) -> Outcome<A> {
        self.0.asked()
    }
    fn paste(&mut self, text: &str, pane: &mut PaneCtx<'_>) {
        self.0.paste(text, pane);
    }
    fn person_pasted(&mut self, text: &str, pane: &mut PaneCtx<'_>) {
        self.0.person_pasted(text, pane);
    }
    fn cwd(&self) -> Option<std::path::PathBuf> {
        self.0.cwd()
    }
    fn host(&self) -> Option<String> {
        self.0.host()
    }
    fn remote(&self) -> Option<Vec<String>> {
        self.0.remote()
    }
    fn mouse(&mut self, mouse: ratatui::crossterm::event::MouseEvent) -> bool {
        self.0.mouse(mouse)
    }
    fn text(&self, scrollback: usize) -> Option<String> {
        self.0.text(scrollback)
    }
    fn text_rows(&self, from: u64, to: u64, last_cols: Option<u16>) -> Option<(String, u64)> {
        self.0.text_rows(from, to, last_cols)
    }
    fn text_key(&self) -> Option<u64> {
        self.0.text_key()
    }
    fn ended(&self) -> bool {
        self.0.ended()
    }
    fn legend(&self) -> Vec<(String, String)> {
        self.0.legend()
    }
    fn cursor_value(&self) -> Option<String> {
        self.0.cursor_value()
    }
    fn save(&self) -> serde_json::Value {
        self.0.save()
    }
    fn start(&mut self, script: &str) -> bool {
        self.0.start(script)
    }
}
