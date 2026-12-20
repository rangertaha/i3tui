//! What every component shares, so each one is a thin builder on top.
//!
//! - [`Skin`] is what a render reads from the tree: the theme, the
//!   breakpoint and the [`Look`], turned into styles.
//! - [`Strip`] is the leaf most of them draw with: one row of styled
//!   pieces, one of which gives way with `…` when the row is short.
//! - [`Flow`] lays children out in a row, wrapped or not, and [`Grow`]
//!   marks the child that takes what's left.
//! - [`step`], [`is_press`] and [`clicked`] are the keys and the mouse,
//!   and [`fire`] calls a callback prop.
//! - [`use_frame`] is a frame count for what moves.
//! - [`Column`] stacks children one under another, [`Para`] wraps text,
//!   and [`Panel`], [`Dim`] and [`Place`] draw what floats.
//! - [`Shared`] is a cell a leaf writes as it draws, so a handler can
//!   read where it was drawn, and [`use_follow`] is a prop the component
//!   also moves itself.
//!
//! A component is a builder that turns into `element(imp::Name, props)`.
//! Its render reads a `Skin`, builds leaves and containers, and puts its
//! handlers on what it returns. Text is measured grapheme by grapheme, as
//! the buffer draws it, never by chars.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use i3tui_kernel::{
    Callback, Children, Cx, Draw, DrawCx, Element, Handled, Key, KeyCode, KeyEvent, Layout, Limits,
    Mods, MouseEvent, MouseKind, Size, Stack, State,
};
use i3tui_layout::{Breakpoint, use_breakpoint};
use i3tui_rows::num;
use i3tui_theme::{Role, Theme, Tone, Variant, on, use_theme};
use ratatui_core::buffer::{Buffer, CellWidth};
use ratatui_core::layout::{Position, Rect};
use ratatui_core::style::{Color, Modifier, Style};
use unicode_segmentation::UnicodeSegmentation;

/// How the terminal wants things drawn, past the theme. Give one with a
/// `Provider` to override the environment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Look {
    /// No colour (`NO_COLOR`): components keep their words, brackets and
    /// weight, and focus shows reversed.
    pub plain: bool,
    /// No motion (`I3TUI_REDUCED_MOTION=1`): spinners and shimmers stand
    /// still.
    pub still: bool,
}

impl Look {
    /// What the environment says, read once per process.
    #[must_use]
    pub fn from_env() -> Self {
        static LOOK: OnceLock<Look> = OnceLock::new();
        *LOOK.get_or_init(|| {
            let on = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty() && v != "0");
            Look {
                // NO_COLOR counts whatever it's set to, as no-color.org says.
                plain: std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
                still: on("I3TUI_REDUCED_MOTION"),
            }
        })
    }
}

/// The nearest provided [`Look`], else the environment's.
pub fn use_look(cx: &mut Cx) -> Look {
    cx.use_context::<Look>().unwrap_or_else(Look::from_env)
}

/// What a component's render reads from the tree around it.
pub(crate) struct Skin {
    theme: Theme,
    pub(crate) bp: Breakpoint,
    pub(crate) look: Look,
}

impl Skin {
    /// Reads the theme, the breakpoint and the look. It calls hooks, so
    /// call it at the top of a render.
    pub(crate) fn of(cx: &mut Cx) -> Self {
        Self {
            theme: use_theme(cx),
            bp: use_breakpoint(cx),
            look: use_look(cx),
        }
    }

    /// The theme, for what isn't a role, like the colour code's tones.
    pub(crate) fn theme(&self) -> &Theme {
        &self.theme
    }

    /// This, with up and down in blue and orange.
    pub(crate) fn blue_orange(mut self) -> Self {
        self.theme = self.theme.blue_orange();
        self
    }

    pub(crate) fn variant(&self, variant: Variant) -> Color {
        self.theme.variant(variant)
    }

    pub(crate) fn role(&self, role: Role) -> Color {
        self.theme.colour(role)
    }

    /// The dark ground behind a button that isn't chosen, or a bar's rest.
    pub(crate) fn shade(&self) -> Color {
        self.role(Role::Tabs)
    }

    /// The ground of a footer band.
    pub(crate) fn band(&self) -> Color {
        self.role(Role::Heading)
    }

    /// Text in `colour`, no colour when plain.
    pub(crate) fn ink(&self, colour: Color) -> Style {
        if self.look.plain {
            Style::new()
        } else {
            Style::new().fg(colour)
        }
    }

    /// A block of `colour`, its text in whatever reads on it.
    pub(crate) fn block(&self, colour: Color) -> Style {
        if self.look.plain {
            Style::new()
        } else {
            Style::new().bg(colour).fg(on(colour))
        }
    }

    /// A ground of `colour` under the theme's text.
    pub(crate) fn ground(&self, colour: Color) -> Style {
        if self.look.plain {
            Style::new()
        } else {
            Style::new().bg(colour).fg(self.role(Role::Text))
        }
    }

    pub(crate) fn text(&self) -> Style {
        self.ink(self.role(Role::Text))
    }

    pub(crate) fn muted(&self) -> Style {
        self.ink(self.role(Role::Muted))
    }

    /// Tron cyan, the glow of what floats and of where you are.
    pub(crate) fn glow(&self) -> Color {
        self.role(Role::Scope)
    }

    /// A tone of the colour code as text and a ground. Without colour,
    /// an alert is bold and the rest plain.
    pub(crate) fn tone(&self, tone: Tone, red_up: bool) -> (Style, Option<Style>) {
        if self.look.plain {
            let text = if tone == Tone::Alert {
                bold()
            } else {
                Style::new()
            };
            return (text, None);
        }
        let c = self.theme.tone(tone, red_up);
        let mut text = Style::from(c.text);
        if c.bold {
            text = text.add_modifier(Modifier::BOLD);
        }
        (text, c.ground.map(Style::from))
    }

    /// The row you're on in any list: bright cyan text on the dark cyan
    /// of the cursor's row, "you are here" as look.md has it. Reversed
    /// when there's no colour.
    pub(crate) fn cursor(&self) -> Style {
        if self.look.plain {
            focus_style()
        } else {
            Style::new()
                .bg(self.role(Role::Column))
                .fg(self.glow())
                .add_modifier(Modifier::BOLD)
        }
    }

    /// What's chosen in a bar, like Navbar's active tab: a green ground
    /// under bright text, reversed when there's no colour.
    pub(crate) fn chosen(&self) -> Style {
        if self.look.plain {
            focus_style()
        } else {
            Style::new()
                .bg(self.role(Role::Selected))
                .fg(self.glow())
                .add_modifier(Modifier::BOLD)
        }
    }

    /// A ground in a variant's colour where one means something, for
    /// Light and Dark, which only change the ground.
    pub(crate) fn surface(&self, variant: Variant) -> Option<Style> {
        let palette = self.theme.palette();
        let colour = match variant {
            Variant::Light => palette.light,
            Variant::Dark => palette.dark,
            _ => return None,
        };
        Some(self.block(colour.into()))
    }
}

/// How focus is drawn on a piece: reversed, so it shows without colour.
pub(crate) fn focus_style() -> Style {
    Style::new().add_modifier(Modifier::REVERSED)
}

/// Bold, for Primary and for what's current when there's no colour.
pub(crate) fn bold() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}

/// What any component takes besides its own options.
#[derive(Clone, Default)]
pub(crate) struct Common {
    pub(crate) key: Option<Key>,
    pub(crate) hidden: bool,
}

impl Common {
    /// The element you get for component `el`. Events start at the
    /// emitter's parent, so `el` goes one container down: `.on::<E>()`
    /// on what you get then catches what the component emits.
    pub(crate) fn apply(self, el: Element) -> Element {
        let mut el: Element = i3tui_kernel::Stack::new().child(el).into();
        if let Some(key) = self.key {
            el = el.key(key);
        }
        el.hidden(self.hidden)
    }
}

/// `.key()` and `.hidden()` on a builder with a `common` field.
macro_rules! common_options {
    () => {
        /// Keeps its state when its siblings move.
        #[must_use]
        pub fn key(mut self, key: impl Into<i3tui_kernel::Key>) -> Self {
            self.common.key = Some(key.into());
            self
        }

        /// Not drawn, and takes no room, when `hidden`. It keeps its state.
        #[must_use]
        pub fn hidden(mut self, hidden: bool) -> Self {
            self.common.hidden = hidden;
            self
        }
    };
}
pub(crate) use common_options;

/// Elements as props, equal only to themselves: elements can't be
/// compared, so a component holding them renders again whenever its
/// parent gives it new ones.
#[derive(Clone, Default)]
pub(crate) struct Slot(pub(crate) Rc<Vec<Element>>);

impl PartialEq for Slot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Slot {
    pub(crate) fn new(children: Vec<Element>) -> Self {
        Self(Rc::new(children))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = Element> + '_ {
        self.0.iter().cloned()
    }
}

/// Where Tab takes a component that keeps its own `n` stops, from `at`.
/// Past either end Tab goes on out of it, as only a modal traps focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabTo {
    /// To this stop of its own.
    Stop(usize),
    /// Out, with this stop where the same way of Tab comes back in.
    Out(usize),
}

impl TabTo {
    /// Tab from `at` of `n` stops, forward or back.
    pub(crate) fn from(at: usize, n: usize, forward: bool) -> Self {
        let last = n.saturating_sub(1);
        match (forward, at.min(last)) {
            (true, at) if at < last => Self::Stop(at + 1),
            (true, _) => Self::Out(0),
            (false, 0) => Self::Out(last),
            (false, at) => Self::Stop(at - 1),
        }
    }
}

/// Calls `on` with `value`, if it's set.
pub(crate) fn fire<T: 'static>(on: Option<&Callback<T>>, value: T) {
    if let Some(on) = on {
        on.call(value);
    }
}

/// A move through a row of things, as the keys say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Back,
    On,
    First,
    Last,
}

/// The move `key` asks for: `h`/Left, `l`/Right, Home, End or `G`.
pub(crate) fn step(key: &KeyEvent) -> Option<Step> {
    if !(key.mods.is_empty() || key.mods == Mods::SHIFT) {
        return None;
    }
    match key.code {
        KeyCode::Char('h') | KeyCode::Left => Some(Step::Back),
        KeyCode::Char('l') | KeyCode::Right => Some(Step::On),
        KeyCode::Home => Some(Step::First),
        KeyCode::End | KeyCode::Char('G') => Some(Step::Last),
        _ => None,
    }
}

impl Step {
    /// Where index `at` of `len` goes, kept inside.
    pub(crate) fn from(self, at: usize, len: usize) -> usize {
        let last = len.saturating_sub(1);
        match self {
            Self::Back => at.saturating_sub(1),
            Self::On => (at + 1).min(last),
            Self::First => 0,
            Self::Last => last,
        }
    }
}

/// The move `key` asks for down a column: `k`/Up, `j`/Down, Home, End
/// or `G`.
pub(crate) fn line_step(key: &KeyEvent) -> Option<Step> {
    if !(key.mods.is_empty() || key.mods == Mods::SHIFT) {
        return None;
    }
    match key.code {
        KeyCode::Char('k') | KeyCode::Up => Some(Step::Back),
        KeyCode::Char('j') | KeyCode::Down => Some(Step::On),
        KeyCode::Home => Some(Step::First),
        KeyCode::End | KeyCode::Char('G') => Some(Step::Last),
        _ => None,
    }
}

/// A wheel notch that turns a control's value: `1` up, `-1` down. `None`
/// for anything else, and while the control hasn't focus, so the wheel
/// over a slider or a field you're only passing scrolls the page.
pub(crate) fn turned(focused: bool, mouse: &MouseEvent) -> Option<i8> {
    match mouse.kind {
        MouseKind::ScrollUp if focused => Some(1),
        MouseKind::ScrollDown if focused => Some(-1),
        _ => None,
    }
}

/// Whether `key` presses what has focus: Enter or Space.
pub(crate) fn is_press(key: &KeyEvent) -> bool {
    key.mods.is_empty() && matches!(key.code, KeyCode::Enter | KeyCode::Char(' '))
}

/// Whether `key` is the plain character `c`.
pub(crate) fn is_char(key: &KeyEvent, c: char) -> bool {
    key.code == KeyCode::Char(c) && (key.mods.is_empty() || key.mods == Mods::SHIFT)
}

/// `el`, running `f` when it's clicked.
pub(crate) fn clicked(el: Element, f: impl Fn() + 'static) -> Element {
    el.on_click(move |mouse: &MouseEvent| {
        if mouse.kind == MouseKind::Down {
            f();
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

/// Frames of `every` since the kernel started, for what moves. Asks for
/// a tick only while it moves: still, it's always frame 0. Call it in a
/// component of its own, so what doesn't move never ticks.
pub(crate) fn use_frame(cx: &mut Cx, every: Duration, still: bool) -> u64 {
    let every = every.max(Duration::from_millis(1));
    let now = cx.use_tick_when(every, !still);
    if still {
        0
    } else {
        u64::try_from(now.as_millis() / every.as_millis()).unwrap_or(0)
    }
}

/// Each grapheme of `text` with the cells it takes, as the buffer draws
/// it. A grapheme with a control character is left out, as the buffer
/// leaves it out.
fn graphemes(text: &str) -> impl DoubleEndedIterator<Item = (usize, &str, u16)> {
    text.grapheme_indices(true)
        .filter(|(_, g)| !g.contains(char::is_control))
        .map(|(at, g)| (at, g, g.cell_width()))
}

/// The most cells [`width`] says, wider than any screen. Capped there, a
/// few widths and gaps added up in a `u16` never overflow, however long
/// the text.
pub(crate) const WIDEST: u16 = 16_383;

/// How many cells `text` takes, at most [`WIDEST`].
pub(crate) fn width(text: &str) -> u16 {
    let mut sum = 0u16;
    for (_, _, w) in graphemes(text) {
        sum += w;
        if sum >= WIDEST {
            return WIDEST;
        }
    }
    sum
}

/// The longest start of `text` in at most `cells` cells.
pub(crate) fn cut(text: &str, cells: u16) -> &str {
    let mut used = 0u16;
    for (at, g, w) in graphemes(text) {
        if used + w > cells {
            return &text[..at];
        }
        used += w;
        let _ = g;
    }
    text
}

/// The longest end of `text` in at most `cells` cells.
fn tail(text: &str, cells: u16) -> &str {
    let mut used = 0u16;
    for (at, g, w) in graphemes(text).rev() {
        if used + w > cells {
            return &text[at + g.len()..];
        }
        used += w;
    }
    text
}

/// Writes `text` at `x`, `y` in at most `room` cells, only where it's
/// inside `area` and the buffer. Gives the cells written.
pub(crate) fn put(
    buf: &mut Buffer,
    area: Rect,
    x: u16,
    y: u16,
    text: &str,
    room: u16,
    style: Style,
) -> u16 {
    let inside = area.intersection(buf.area);
    if !inside.contains(Position::new(x, y)) {
        return 0;
    }
    let room = room.min(inside.right() - x);
    // A number cut short reads as another number, `-0.42` as `-0`, so one
    // with no room for all of it is written shorter (fewer places, then
    // `k`, `M`), or as `…`, and text cut inside one ends before it. A text
    // no longer in bytes than the room fits.
    let refit;
    let text = if text.len() <= usize::from(room) || width(text) <= room {
        text
    } else if room > 0 && numeric(text) {
        refit = shorter_number(text, room);
        &refit
    } else {
        unsplit(text, room)
    };
    let (end, _) = buf.set_stringn(x, y, text, usize::from(room), style);
    end - x
}

/// `text`, a number as drawn ([`numeric`]), written again in `room`
/// cells by [`num::fit`]: rounded to fewer places or put in thousands,
/// never cut. A `%` after it stays.
fn shorter_number(text: &str, room: u16) -> String {
    let text = text.trim();
    let (body, percent) = match text.strip_suffix('%') {
        Some(body) => (body, "%"),
        None => (text, ""),
    };
    let (body, scale) = match body.char_indices().next_back() {
        Some((at, unit @ ('k' | 'M' | 'G' | 'T' | 'P' | 'E'))) => {
            let power = "kMGTPE".find(unit).unwrap_or(0) + 1;
            (&body[..at], 1000f64.powi(i32::try_from(power).unwrap_or(1)))
        }
        _ => (body, 1.0),
    };
    let plain: String = body
        .chars()
        .filter(|c| *c != ',')
        .map(|c| if c == '\u{2212}' { '-' } else { c })
        .collect();
    let places = plain.split_once('.').map_or(0, |(_, after)| after.len());
    let room = usize::from(room).saturating_sub(percent.len());
    match plain.parse::<f64>() {
        Ok(value) if room > 0 => {
            let places = if scale > 1.0 { 1 } else { places };
            let fitted = num::fit(value * scale, places, room);
            if fitted == "…" {
                fitted
            } else {
                format!("{fitted}{percent}")
            }
        }
        _ => "…".to_owned(),
    }
}

/// The longest start of `text` in `room` cells that doesn't end inside a
/// number.
fn unsplit(text: &str, room: u16) -> &str {
    let in_number = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | '%');
    let kept = cut(text, room);
    let split = kept.chars().next_back().is_some_and(in_number)
        && text[kept.len()..].chars().next().is_some_and(in_number);
    if split {
        kept.trim_end_matches(in_number)
    } else {
        kept
    }
}

/// Whether `text` is a number as drawn: a sign, digits with `.` or `,`,
/// and at most one unit or `%` after, like `-0.42`, `1,204`, `3.1k`.
pub(crate) fn numeric(text: &str) -> bool {
    let text = text.trim();
    let body = text.strip_prefix(['-', '+', '−']).unwrap_or(text);
    let body = body
        .strip_suffix(['%', 'k', 'M', 'G', 'T', 'P', 'E'])
        .unwrap_or(body);
    body.chars().any(|c| c.is_ascii_digit())
        && body
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

/// How a piece gives way when its row is too short.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shrink {
    /// It keeps its width, and what's past the edge is cut off.
    #[default]
    No,
    /// Cut at the end with `…`.
    End,
    /// Cut with `…` before its extension, so `name….rs` still says
    /// what kind of file it is.
    KeepExt,
}

/// Writes `text` in `room` cells, cut with `…` the way `shrink` says
/// when it's wider. Gives the cells written.
pub(crate) fn put_fit(
    buf: &mut Buffer,
    area: Rect,
    (x, y): (u16, u16),
    text: &str,
    room: u16,
    shrink: Shrink,
    style: Style,
) -> u16 {
    if width(text) <= room || shrink == Shrink::No || room == 0 || numeric(text) {
        return put(buf, area, x, y, text, room, style);
    }
    let ext = match shrink {
        Shrink::KeepExt => text
            .rfind('.')
            .filter(|at| *at > 0)
            .map(|at| &text[at..])
            .filter(|ext| width(ext) + 2 <= room),
        _ => None,
    };
    let ext = ext.unwrap_or("");
    let keep = room - 1 - width(ext);
    let mut used = put(buf, area, x, y, cut(text, keep), keep, style);
    used += put(buf, area, x + used, y, "…", 1, style);
    used + put(
        buf,
        area,
        x + used,
        y,
        tail(ext, width(ext)),
        width(ext),
        style,
    )
}

/// A box's lines as look.md draws them: thin lines and sharp corners,
/// each corner the line's colour lifted halfway to white.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Outline {
    /// Corners top-left, top-right, bottom-left, bottom-right, then the
    /// across and down lines.
    pub(crate) glyphs: [&'static str; 6],
    pub(crate) lines: Style,
    pub(crate) corners: Style,
}

impl Outline {
    /// Lines in `lines`, with bright corners.
    pub(crate) fn new(skin: &Skin, glyphs: [&'static str; 6], lines: Style) -> Self {
        let corners = match lines.fg {
            Some(colour) if !skin.look.plain => lines.fg(skin.theme().lifted(colour)),
            _ => lines,
        };
        Self {
            glyphs,
            lines,
            corners,
        }
    }

    /// A fixed container's lines: `colour` blended most of the way into
    /// the ground, so they sit back.
    pub(crate) fn container(skin: &Skin, glyphs: [&'static str; 6], colour: Color) -> Self {
        Self::new(skin, glyphs, skin.ink(skin.theme().blended(colour)))
    }

    /// A focused container's lines, in `focused` green.
    pub(crate) fn focused(skin: &Skin, glyphs: [&'static str; 6]) -> Self {
        Self::new(skin, glyphs, skin.ink(skin.role(Role::Focused)))
    }

    /// Draws the box around `area`. A box one line tall draws only its
    /// top.
    pub(crate) fn draw(&self, buf: &mut Buffer, area: Rect) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let [tl, tr, bl, br, across, down] = self.glyphs;
        let (left, right) = (area.x, area.right() - 1);
        let (top, bottom) = (area.y, area.bottom() - 1);
        for x in left..=right {
            put(buf, area, x, top, across, 1, self.lines);
            if bottom > top {
                put(buf, area, x, bottom, across, 1, self.lines);
            }
        }
        for y in top..=bottom {
            put(buf, area, left, y, down, 1, self.lines);
            put(buf, area, right, y, down, 1, self.lines);
        }
        put(buf, area, left, top, tl, 1, self.corners);
        put(buf, area, right, top, tr, 1, self.corners);
        if bottom > top {
            put(buf, area, left, bottom, bl, 1, self.corners);
            put(buf, area, right, bottom, br, 1, self.corners);
        }
    }
}

/// Where a row's content sits when it's narrower than the row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Align {
    #[default]
    Start,
    Center,
    End,
}

impl Align {
    /// How far content `used` cells wide moves in, of `room`.
    fn offset(self, used: u16, room: u16) -> u16 {
        let left = room.saturating_sub(used);
        match self {
            Self::Start => 0,
            Self::Center => left / 2,
            Self::End => left,
        }
    }
}

/// One piece of a [`Strip`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seg {
    text: String,
    style: Style,
    shrink: Shrink,
}

/// One row of styled pieces: the leaf most components draw with. When
/// the row is short, the first piece that shrinks gives way first, and
/// what still doesn't fit is cut at the right edge.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Strip {
    segs: Vec<Seg>,
    ground: Option<Style>,
    focus: Option<Style>,
}

impl Strip {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Adds a piece that keeps its width.
    pub(crate) fn seg(self, text: impl Into<String>, style: Style) -> Self {
        self.piece(text, style, Shrink::No)
    }

    /// Adds a piece that gives way with `…`.
    pub(crate) fn fit(self, text: impl Into<String>, style: Style) -> Self {
        self.piece(text, style, Shrink::End)
    }

    pub(crate) fn piece(mut self, text: impl Into<String>, style: Style, shrink: Shrink) -> Self {
        self.segs.push(Seg {
            text: text.into(),
            style,
            shrink,
        });
        self
    }

    /// A style over the whole row, under the pieces.
    pub(crate) fn ground(mut self, style: Style) -> Self {
        self.ground = Some(style);
        self
    }

    /// A style laid over every piece while it has focus.
    pub(crate) fn focus(mut self, style: Style) -> Self {
        self.focus = Some(style);
        self
    }

    fn used(&self) -> u16 {
        self.segs
            .iter()
            .fold(0u16, |sum, seg| sum.saturating_add(width(&seg.text)))
    }
}

impl Draw for Strip {
    fn draw(&self, area: Rect, buf: &mut Buffer, cx: &DrawCx) {
        if area.is_empty() {
            return;
        }
        let focus = self.focus.filter(|_| cx.focused());
        let lay = |style: Style| focus.map_or(style, |f| style.patch(f));
        if let Some(ground) = self.ground {
            buf.set_style(area.intersection(buf.area), lay(ground));
        }
        let used = self.used();
        let mut over = used.saturating_sub(area.width);
        let mut x = area.x;
        for seg in &self.segs {
            let room = area.right().saturating_sub(x);
            if room == 0 {
                break;
            }
            let wide = width(&seg.text);
            let fits = if seg.shrink != Shrink::No && over > 0 {
                let keep = wide.saturating_sub(over);
                over = 0;
                keep
            } else {
                wide
            };
            let style = lay(seg.style);
            x += put_fit(
                buf,
                area,
                (x, area.y),
                &seg.text,
                fits.min(room),
                seg.shrink,
                style,
            );
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: self.used(),
            height: 1,
        })
    }
}

impl From<Strip> for Element {
    fn from(strip: Strip) -> Self {
        i3tui_kernel::leaf(strip)
    }
}

/// A ground of one style over its whole rect, like a footer's band.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fill(pub(crate) Style);

impl Draw for Fill {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        buf.set_style(area.intersection(buf.area), self.0);
    }
}

impl From<Fill> for Element {
    fn from(fill: Fill) -> Self {
        i3tui_kernel::leaf(fill)
    }
}

/// Marks the child of a [`Flow`] that takes the room the others leave,
/// and gives it back first when the row is short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Grow;

/// Children side by side at the widths they measure, `gap` cells apart.
/// Wrapped, a child that doesn't fit starts the next line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flow {
    pub(crate) gap: u16,
    pub(crate) align: Align,
    pub(crate) wrap: bool,
}

impl Flow {
    pub(crate) fn row(gap: u16) -> Self {
        Self {
            gap,
            ..Self::default()
        }
    }

    pub(crate) fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub(crate) fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// `children` in a stack placed by this flow.
    pub(crate) fn of(self, children: impl IntoIterator<Item = Element>) -> Element {
        Element::from(children.into_iter().fold(Stack::new(), Stack::child)).layout(self)
    }

    /// Each shown child's size, `None` for a hidden one.
    fn sizes(children: &mut Children<'_>, max: Size) -> Vec<Option<Size>> {
        let limits = Limits {
            min: Size::default(),
            max,
        };
        (0..children.len())
            .map(|i| (!children.hidden(i)).then(|| children.measure(i, limits)))
            .collect()
    }

    /// The children on each line, as ranges of indices, for `room` cells.
    fn lines(self, sizes: &[Option<Size>], room: u16) -> Vec<(usize, usize)> {
        let mut lines = Vec::new();
        let (mut start, mut used, mut any) = (0, 0u16, false);
        for (i, size) in sizes.iter().enumerate() {
            let Some(size) = size else { continue };
            let next = if any {
                used.saturating_add(self.gap).saturating_add(size.width)
            } else {
                size.width
            };
            if self.wrap && any && next > room {
                lines.push((start, i));
                start = i;
                used = size.width;
            } else {
                used = next;
            }
            any = true;
        }
        lines.push((start, sizes.len()));
        lines
    }

    /// Cells the shown children of `from..to` take, gaps included, and
    /// the tallest of them.
    fn span(self, sizes: &[Option<Size>], (from, to): (usize, usize)) -> (u16, u16) {
        let shown = sizes[from..to].iter().flatten();
        let count = u16::try_from(shown.clone().count()).unwrap_or(u16::MAX);
        let width = shown
            .clone()
            .fold(0u16, |sum, s| sum.saturating_add(s.width))
            .saturating_add(self.gap.saturating_mul(count.saturating_sub(1)));
        let height = shown.map(|s| s.height).max().unwrap_or(0);
        (width, height)
    }
}

impl Layout for Flow {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let sizes = Self::sizes(children, limits.max);
        let mut size = Size::default();
        for line in self.lines(&sizes, limits.max.width) {
            let (width, height) = self.span(&sizes, line);
            size.width = size.width.max(width);
            size.height = size.height.saturating_add(height);
        }
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let sizes = Self::sizes(
            children,
            Size {
                width: area.width,
                height: area.height,
            },
        );
        let mut rects = vec![Rect::ZERO; sizes.len()];
        let mut y = area.y;
        for line in self.lines(&sizes, area.width) {
            let (used, height) = self.span(&sizes, line);
            let grow = (line.0..line.1)
                .find(|i| sizes[*i].is_some() && children.hint::<Grow>(*i).is_some());
            let (mut x, give, take) = match grow {
                Some(_) => (
                    area.x,
                    area.width.saturating_sub(used),
                    used.saturating_sub(area.width),
                ),
                None => (area.x + self.align.offset(used, area.width), 0, 0),
            };
            let height = if self.wrap { height } else { area.height };
            for i in line.0..line.1 {
                let Some(size) = sizes[i] else { continue };
                let wide = if Some(i) == grow {
                    (size.width + give).saturating_sub(take)
                } else {
                    size.width
                };
                rects[i] = Rect::new(x, y, wide, height);
                x = x.saturating_add(wide).saturating_add(self.gap);
            }
            y = y.saturating_add(height);
        }
        out.extend(rects);
    }
}

/// A value a leaf writes as it draws and a handler reads, like where the
/// leaf was drawn. Equal only to itself, so a new one draws again.
#[derive(Debug, Default)]
pub(crate) struct Shared<T: Copy>(Rc<Cell<T>>);

impl<T: Copy> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T: Copy> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: Copy> Shared<T> {
    pub(crate) fn get(&self) -> T {
        self.0.get()
    }

    pub(crate) fn set(&self, value: T) {
        self.0.set(value);
    }
}

/// A leaf that draws nothing and keeps where it was drawn. A click
/// handler gets no rect of its own, so it reads this one.
///
/// It keeps where it was laid out too. A panel placed beside it reads
/// that, so after a resize it's placed by where the spot is now, not
/// where it was drawn a frame ago.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Spot(pub(crate) Shared<Rect>, Shared<Rect>, Shared<(i32, i32)>);

impl Spot {
    /// Where it was last drawn, `Rect::ZERO` before the first frame.
    pub(crate) fn rect(&self) -> Rect {
        self.0.get()
    }

    /// Where it was last laid out, on the screen. Its owner renders
    /// again after a layout that moves it when it reads its own area, so
    /// this is where it is in the frame about to be drawn.
    pub(crate) fn placed(&self) -> Rect {
        let laid = self.1.get();
        let (dx, dy) = self.2.get();
        let at = |v: u16, d: i32| u16::try_from(i32::from(v) + d).unwrap_or(v);
        Rect::new(at(laid.x, dx), at(laid.y, dy), laid.width, laid.height)
    }

    /// `el` with this spot under it, drawn over the same rect.
    pub(crate) fn on(&self, el: Element) -> Element {
        // First, so a click finds `el` before it.
        Element::from(
            Stack::new()
                .child(i3tui_kernel::leaf(self.clone()))
                .child(el),
        )
        .layout(Laid(self.1.clone()))
    }
}

impl Draw for Spot {
    fn draw(&self, area: Rect, _buf: &mut Buffer, _cx: &DrawCx) {
        self.0.set(area);
        // In a scrolling container's row a layout is at the row's own
        // origin, so how far the drawing is from it is kept.
        let laid = self.1.get();
        let d = |a: u16, b: u16| i32::from(a) - i32::from(b);
        self.2.set((d(area.x, laid.x), d(area.y, laid.y)));
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.min
    }
}

/// Lays its children over each other, as a stack does, and keeps the
/// rect it was given.
struct Laid(Shared<Rect>);

impl Layout for Laid {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let mut size = Size::default();
        for i in 0..children.len() {
            let child = children.measure(i, limits);
            size.width = size.width.max(child.width);
            size.height = size.height.max(child.height);
        }
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        self.0.set(area);
        out.extend(std::iter::repeat_n(area, children.len()));
    }
}

/// A prop the component also moves itself, like the tab shown: the
/// state follows the prop whenever the prop changes, and stays where
/// the component put it otherwise.
pub(crate) fn use_follow<T: Clone + PartialEq + 'static>(cx: &mut Cx, prop: &T) -> State<T> {
    let state = cx.use_state(|| prop.clone());
    let seen = cx.use_ref(|| prop.clone());
    if *seen.borrow() != *prop {
        *seen.borrow_mut() = prop.clone();
        state.set(prop.clone());
    }
    state
}

/// Children one under another, each as tall as it measures and as wide
/// as the column. A child marked [`Grow`] takes the rows the others
/// leave, and gives them back first when the column is short.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Column;

impl Column {
    /// `children` in a stack placed by a column.
    pub(crate) fn of(children: impl IntoIterator<Item = Element>) -> Element {
        Element::from(children.into_iter().fold(Stack::new(), Stack::child)).layout(Self)
    }

    fn heights(children: &mut Children<'_>, max: Size) -> Vec<u16> {
        let limits = Limits {
            min: Size::default(),
            max,
        };
        (0..children.len())
            .map(|i| {
                if children.hidden(i) {
                    0
                } else {
                    children.measure(i, limits).height
                }
            })
            .collect()
    }
}

impl Layout for Column {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let item = Limits {
            min: Size::default(),
            max: limits.max,
        };
        let mut size = Size::default();
        for i in 0..children.len() {
            if children.hidden(i) {
                continue;
            }
            let child = children.measure(i, item);
            size.width = size.width.max(child.width);
            size.height = size.height.saturating_add(child.height);
        }
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let heights = Self::heights(
            children,
            Size {
                width: area.width,
                height: area.height,
            },
        );
        let used = heights.iter().fold(0u16, |sum, h| sum.saturating_add(*h));
        let grow = (0..children.len())
            .find(|i| !children.hidden(*i) && children.hint::<Grow>(*i).is_some());
        let mut y = area.y;
        for (i, h) in heights.iter().enumerate() {
            let h = if Some(i) == grow {
                (h + area.height.saturating_sub(used))
                    .saturating_sub(used.saturating_sub(area.height))
            } else {
                *h
            };
            let h = h.min(area.bottom().saturating_sub(y));
            out.push(Rect::new(area.x, y, area.width, h));
            y = y.saturating_add(h);
        }
    }
}

/// `text` broken into lines of at most `cells` cells, at spaces where it
/// can, and inside a word only when the word alone is wider. Each
/// grapheme is read once, so a line of any length wraps in time to its
/// length.
pub(crate) fn wrap(text: &str, cells: u16) -> Vec<String> {
    let cells = cells.max(1);
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        let mut used = 0u16;
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            // Saturated at u16::MAX for a huge word, so it's wider than
            // any line and never added to.
            let wide = width(word);
            if used > 0 && u32::from(used) + 1 + u32::from(wide) <= u32::from(cells) {
                line.push(' ');
                line.push_str(word);
                used += 1 + wide;
                continue;
            }
            if used > 0 {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            if wide <= cells {
                line.push_str(word);
                used = wide;
                continue;
            }
            // Too wide for a line: cut between graphemes. One wider than
            // the line goes on a line alone.
            for (_, g, w) in graphemes(word) {
                if used > 0 && used.saturating_add(w) > cells {
                    lines.push(std::mem::take(&mut line));
                    used = 0;
                }
                line.push_str(g);
                used = used.saturating_add(w);
            }
        }
        lines.push(line);
    }
    lines
}

/// Text wrapped to its width, cut with `…` past `max_lines`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Para {
    text: String,
    style: Style,
    max_lines: u16,
}

impl Para {
    pub(crate) fn new(text: impl Into<String>, style: Style) -> Self {
        Self {
            text: text.into(),
            style,
            max_lines: u16::MAX,
        }
    }

    pub(crate) fn max_lines(mut self, n: u16) -> Self {
        self.max_lines = n.max(1);
        self
    }

    fn lines(&self, cells: u16) -> Vec<String> {
        let mut lines = wrap(&self.text, cells);
        let max = usize::from(self.max_lines);
        if lines.len() > max {
            lines.truncate(max);
            if let Some(last) = lines.last_mut() {
                let keep = cut(last, cells.saturating_sub(1)).to_owned();
                *last = format!("{keep}…");
            }
        }
        lines
    }
}

impl Draw for Para {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        for (line, y) in self.lines(area.width).iter().zip(area.y..area.bottom()) {
            put(buf, area, area.x, y, line, area.width, self.style);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let lines = self.lines(limits.max.width);
        let wide = lines.iter().map(|l| width(l)).max().unwrap_or(0);
        limits.clamp(Size {
            width: wide,
            height: u16::try_from(lines.len()).unwrap_or(u16::MAX),
        })
    }
}

impl From<Para> for Element {
    fn from(para: Para) -> Self {
        i3tui_kernel::leaf(para)
    }
}

/// A line down its whole rect, like the divider beside vertical tabs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VLine(pub(crate) Style);

impl Draw for VLine {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        for y in area.top()..area.bottom() {
            put(buf, area, area.x, y, "│", 1, self.0);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: 1,
            height: 1,
        })
    }
}

impl From<VLine> for Element {
    fn from(line: VLine) -> Self {
        i3tui_kernel::leaf(line)
    }
}

/// Its one child at most this many cells wide, at the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cap(pub(crate) u16);

impl Cap {
    /// `child` at most `cells` wide.
    pub(crate) fn of(cells: u16, child: Element) -> Element {
        Element::from(Stack::new().child(child)).layout(Self(cells))
    }

    /// `child` at most `cells` wide, or as wide as it's given. It's
    /// wrapped either way, so a change of cap doesn't mount it again and
    /// lose its focus.
    pub(crate) fn upto(cells: Option<u16>, child: Element) -> Element {
        Self::of(cells.unwrap_or(u16::MAX), child)
    }
}

impl Layout for Cap {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let max = Size {
            width: limits.max.width.min(self.0),
            height: limits.max.height,
        };
        let size = children.measure(
            0,
            Limits {
                min: Size::default(),
                max,
            },
        );
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(
            area.x,
            area.y,
            area.width.min(self.0),
            area.height,
        ));
    }
}

/// Its first child when there are at least this many cells across, else
/// its second. The other gets no room, so Tab passes over it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ByWidth {
    cells: u16,
    /// Set to whether the second one was placed, for a handler to read.
    narrow: Option<Shared<bool>>,
}

impl ByWidth {
    /// `wide` from `cells` across, `narrow` below.
    pub(crate) fn of(cells: u16, wide: Element, narrow: Element) -> Element {
        Self::watched(cells, wide, narrow, None)
    }

    /// Like [`ByWidth::of`], writing to `flag` which one it placed.
    pub(crate) fn watched(
        cells: u16,
        wide: Element,
        narrow: Element,
        flag: Option<Shared<bool>>,
    ) -> Element {
        Element::from(Stack::new().child(wide).child(narrow)).layout(Self {
            cells,
            narrow: flag,
        })
    }

    fn pick(&self, room: u16) -> usize {
        usize::from(room < self.cells)
    }
}

impl Layout for ByWidth {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let i = self.pick(limits.max.width);
        let size = children.measure(
            i,
            Limits {
                min: Size::default(),
                max: limits.max,
            },
        );
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let i = self.pick(area.width);
        if let Some(flag) = &self.narrow {
            flag.set(i == 1);
        }
        for n in 0..2 {
            out.push(if n == i {
                area
            } else {
                Rect::new(area.x, area.y, 0, 0)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;

    use super::{Shrink, numeric, put, put_fit, width, wrap};

    #[test]
    fn a_huge_word_wraps_in_one_pass_after_another_word() {
        // Past u16::MAX cells, after a word, where the sum overflowed.
        let text = format!("a {}", "x".repeat(200_000));
        let start = std::time::Instant::now();
        let lines = wrap(&text, 40);
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        assert_eq!(lines[0], "a");
        assert!(lines.iter().all(|l| width(l) <= 40));
        assert_eq!(lines.iter().map(String::len).sum::<usize>(), 200_001);
        assert_eq!(wrap("ab cd 日本語", 3), ["ab", "cd", "日", "本", "語"]);
        assert_eq!(wrap("日本", 1), ["日", "本"]);
    }

    #[test]
    fn a_number_is_never_cut_into_another() {
        for text in ["-0.42", "1,204", "3.1k", "+12%", "7"] {
            assert!(numeric(text), "{text}");
        }
        for text in ["1/11", "12:00", "2026-12-19", "v0.9", "", "-", "a1"] {
            assert!(!numeric(text), "{text}");
        }
        let area = Rect::new(0, 0, 10, 1);
        let drawn = |text: &str, room: u16| {
            let mut buf = Buffer::empty(area);
            put(&mut buf, area, 0, 0, text, room, Style::new());
            (0..10)
                .map(|x| buf[(x, 0)].symbol().to_owned())
                .collect::<String>()
                .trim_end()
                .to_owned()
        };
        // Rounded or put in thousands, never cut to `-0.` or `1234`.
        assert_eq!(drawn("-0.42", 4), "-0.4");
        assert_eq!(drawn("-0.42", 3), "0");
        assert_eq!(drawn("123456.78", 6), "123457");
        assert_eq!(drawn("1,234,567", 5), "1.2M");
        assert_eq!(drawn("12.5%", 3), "12%");
        assert_eq!(drawn("123456", 1), "…");
        let mut buf = Buffer::empty(area);
        put_fit(
            &mut buf,
            area,
            (0, 0),
            "-1234.5",
            3,
            Shrink::End,
            Style::new(),
        );
        let shown: String = (0..4).map(|x| buf[(x, 0)].symbol().to_owned()).collect();
        assert_eq!(shown, "-1k ");
    }
}
