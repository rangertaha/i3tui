//! QR code: a code drawn with half blocks, two modules to a cell, light
//! on dark the way a printed one looks. See docs/components/qr-code.md.

mod encode;

use std::time::Duration;

use i3tui_kernel::{Element, KeyAction, element};

use crate::base::{Common, common_options};
use crate::card::Border;

/// How much of a code can be lost and it still reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Level {
    /// 7 %, the smallest code.
    L,
    /// 15 %, the default.
    #[default]
    M,
    /// 25 %, for glare or fingerprints.
    Q,
    /// 30 %, for print or across a room.
    H,
}

impl Level {
    fn letter(self) -> char {
        match self {
            Self::L => 'L',
            Self::M => 'M',
            Self::Q => 'Q',
            Self::H => 'H',
        }
    }
}

/// Which way round the code is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Invert {
    /// By the theme's ground: a light square on a dark one, dark modules
    /// on a light one.
    #[default]
    Auto,
    /// Dark modules drawn, for a light terminal.
    Always,
    /// The light parts drawn, for a dark terminal.
    Never,
}

/// A code was drawn for new text, or shown again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrShown {
    /// The text in it.
    pub data: String,
    /// Its version, 1 to 40.
    pub version: u8,
    /// Its level.
    pub level: Level,
}

/// The text was copied, with `c` or a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrCopied {
    /// The text.
    pub data: String,
}

/// `.expires(d)` ran out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrExpired {
    /// The text that expired.
    pub data: String,
}

/// A QR code, drawn whole at its size or not at all.
#[derive(Clone)]
pub struct Qr {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    data: String,
    level: Level,
    min_version: u8,
    max_version: u8,
    quiet: u8,
    invert: Invert,
    caption: Option<String>,
    title: Option<String>,
    secret: bool,
    expires: Option<Duration>,
    border: Border,
}

impl Qr {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("copy", &["c"], "copy what it holds"),
        KeyAction::new("invert", &["v"], "swap dark and light"),
        KeyAction::new("reveal", &["r"], "show it again"),
    ];

    /// A code holding `data`.
    #[must_use]
    pub fn new(data: impl Into<String>) -> Self {
        Self {
            props: Props {
                data: data.into(),
                level: Level::M,
                min_version: 1,
                max_version: 10,
                quiet: 4,
                invert: Invert::Auto,
                caption: None,
                title: None,
                secret: false,
                expires: None,
                border: Border::Auto,
            },
            common: Common::default(),
        }
    }

    /// How much can be lost and it still reads. `M` by default.
    #[must_use]
    pub fn level(mut self, level: Level) -> Self {
        self.props.level = level;
        self
    }

    /// A code bigger than the text needs.
    #[must_use]
    pub fn min_version(mut self, version: u8) -> Self {
        self.props.min_version = version.clamp(1, 40);
        self
    }

    /// The biggest code it draws. Past it, `TOO LONG`. 10 by default.
    #[must_use]
    pub fn max_version(mut self, version: u8) -> Self {
        self.props.max_version = version.clamp(1, 40);
        self
    }

    /// Modules of quiet zone all round. The spec says four, and less may
    /// not scan.
    #[must_use]
    pub fn quiet(mut self, modules: u8) -> Self {
        self.props.quiet = modules;
        self
    }

    /// Which way round, for a light or a dark terminal. `Auto` by default.
    #[must_use]
    pub fn invert(mut self, invert: Invert) -> Self {
        self.props.invert = invert;
        self
    }

    /// The text beside or under the code.
    #[must_use]
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.props.caption = Some(caption.into());
        self
    }

    /// The name in its top line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Hidden when it loses focus and after it expires, shown again on
    /// `r`.
    #[must_use]
    pub fn secret(mut self, secret: bool) -> Self {
        self.props.secret = secret;
        self
    }

    /// Counts down, then says `EXPIRED` and sends [`QrExpired`].
    #[must_use]
    pub fn expires(mut self, after: Duration) -> Self {
        self.props.expires = Some(after);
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

impl From<Qr> for Element {
    fn from(qr: Qr) -> Self {
        qr.common.apply(element(imp::Qr, qr.props))
    }
}

/// `m:ss`, for a countdown.
fn clock(left: Duration) -> String {
    let s = left.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

mod imp {
    use std::time::Duration;

    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, MouseEvent, MouseKind, leaf,
    };
    use i3tui_theme::Role;
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Color, Style};

    use super::encode::{Code, encode};
    use super::{Invert, Props, QrCopied, QrExpired, QrShown, clock};
    use crate::base::{Skin, bold, put};
    use crate::plot::{Boxed, Painted};
    use i3tui_text::cells::CellStr;

    pub(super) struct Qr;

    /// The fixed light of a code, never themed: contrast is what scans.
    const LIGHT: Color = Color::Rgb(0xf2, 0xf2, 0xf2);
    /// The dark modules on a light terminal.
    const DARK: Color = Color::Rgb(0x10, 0x10, 0x10);

    /// Whether `colour` is a light ground.
    fn light_ground(colour: Color) -> bool {
        match colour {
            Color::Rgb(r, g, b) => {
                u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114 > 128_000
            }
            Color::White | Color::Gray => true,
            _ => false,
        }
    }

    /// What the person did to it.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    struct Looking {
        /// Light and dark swapped with `v`.
        flipped: bool,
        /// Shown on `r` while it's a secret.
        revealed: bool,
        /// When the countdown started.
        since: Option<Duration>,
        /// Whether it had focus last frame.
        had_focus: bool,
    }

    /// Draws `code` at `x`, `y`, `quiet` modules of quiet zone round it.
    /// `dark_drawn` draws the dark modules, else the light parts.
    fn draw_code(
        buf: &mut Buffer,
        (x, y): (u16, u16),
        code: &Code,
        quiet: usize,
        dark_drawn: bool,
        style: Style,
    ) {
        let across = code.size + quiet * 2;
        let rows = across.div_ceil(2);
        let light = |mx: usize, my: usize| {
            let inside =
                mx >= quiet && my >= quiet && mx < quiet + code.size && my < quiet + code.size;
            !(inside && code.dark(mx - quiet, my - quiet))
        };
        let area = buf.area;
        for r in 0..rows {
            for c in 0..across {
                let (top, bottom) = (light(c, r * 2), light(c, r * 2 + 1));
                let (top, bottom) = if dark_drawn {
                    (!top, !bottom && r * 2 + 1 < across)
                } else {
                    (top, bottom)
                };
                let glyph = match (top, bottom) {
                    (true, true) => "█",
                    (true, false) => "▀",
                    (false, true) => "▄",
                    (false, false) => " ",
                };
                let (Ok(cx), Ok(cy)) = (u16::try_from(c), u16::try_from(r)) else {
                    continue;
                };
                put(buf, area, x + cx, y + cy, glyph, 1, style);
            }
        }
    }

    /// Lines of words in `area`, the first bold.
    fn say(buf: &mut Buffer, area: Rect, lines: &[String], skin: &Skin) {
        for (i, (line, y)) in lines.iter().zip(area.y..area.bottom()).enumerate() {
            let style = if i == 0 {
                skin.text().patch(bold())
            } else {
                skin.text()
            };
            put(buf, area, area.x, y, line, area.width, style);
        }
    }

    impl Component for Qr {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Qr::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let emit = cx.emitter();
            let now = cx.now();
            let looking = cx.use_state(Looking::default);
            let mut look = looking.get();
            let made = (p.data.clone(), p.level, p.min_version, p.max_version);
            let (data, level, min, max) = made.clone();
            let code = cx.use_memo(made, move || encode(data.as_bytes(), level, min, max));
            if p.expires.is_some() && look.since.is_none() {
                look.since = Some(now);
            }
            let left = p.expires.map(|after| {
                let gone = now.saturating_sub(look.since.unwrap_or(now));
                after.saturating_sub(gone)
            });
            let expired = left == Some(Duration::ZERO);
            // A secret hides as focus leaves it.
            if p.secret && look.had_focus && !focused {
                look.revealed = false;
            }
            look.had_focus = focused;
            let hidden = p.secret && !look.revealed;
            let _ = cx.use_tick_when(Duration::from_secs(1), left.is_some() && !expired);
            let expired_once = cx.use_ref(|| false);
            if expired && !*expired_once.borrow() {
                *expired_once.borrow_mut() = true;
                emit.emit(QrExpired {
                    data: p.data.clone(),
                });
            }
            let shown = code
                .as_ref()
                .filter(|_| !hidden && !expired)
                .map(|c| (p.data.clone(), c.version, p.level));
            cx.use_effect(shown, move |shown| {
                if let Some((data, version, level)) = shown.clone() {
                    emit.emit(QrShown {
                        data,
                        version,
                        level,
                    });
                }
            });

            let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let inner = boxed.draw(buf, buf.area, focused);
            let level = p.level.letter();
            let quiet = usize::from(p.quiet);
            // Bytes: a code holds bytes, and the message says how many.
            #[allow(clippy::disallowed_methods)]
            let message: Option<Vec<String>> = match &code {
                None => Some(vec![
                    "TOO LONG".into(),
                    format!(
                        "The text is {} bytes, more than a code up to version {} holds at level {level}.",
                        p.data.len(),
                        p.max_version
                    ),
                ]),
                Some(_) if expired => Some(vec!["EXPIRED".into(), "Press r for a new one.".into()]),
                Some(_) if hidden => Some(vec!["HIDDEN".into(), "Press r to show it.".into()]),
                Some(c) => {
                    let across = c.size + quiet * 2;
                    let (w, h) = (
                        u16::try_from(across).unwrap_or(u16::MAX),
                        u16::try_from(across.div_ceil(2)).unwrap_or(u16::MAX),
                    );
                    (inner.width < w || inner.height < h).then(|| {
                        vec![
                            "TOO SMALL".into(),
                            format!("This code needs {w} x {h} cells."),
                            format!("This pane has {} x {}.", inner.width, inner.height),
                            String::new(),
                            "Make the pane bigger.".into(),
                        ]
                    })
                }
            };
            if let Some(lines) = message {
                let at = Rect::new(
                    inner.x + 1,
                    inner.y + u16::from(inner.height > 6),
                    inner.width.saturating_sub(2),
                    inner.height,
                );
                let wrapped: Vec<String> = lines
                    .iter()
                    .flat_map(|l| CellStr::new(l).wrap(at.width).map(String::from))
                    .collect();
                say(buf, at, &wrapped, &skin);
            } else if let Some(c) = &code {
                let ground = skin.role(Role::Ground);
                let dark_drawn = match p.invert {
                    Invert::Auto => light_ground(ground),
                    Invert::Always => true,
                    Invert::Never => false,
                } ^ look.flipped;
                let style = if skin.look.plain {
                    Style::new()
                } else if dark_drawn {
                    Style::new().fg(DARK)
                } else {
                    Style::new().fg(LIGHT)
                };
                draw_code(buf, (inner.x, inner.y), c, quiet, dark_drawn, style);
                let across = u16::try_from(c.size + quiet * 2).unwrap_or(u16::MAX);
                let rows = across.div_ceil(2);
                let mut facts = format!("level {level}  ·  {0} x {0} modules", c.size);
                if let Some(left) = left {
                    facts = format!("{facts}  ·  expires in {}", clock(left));
                }
                let side = inner.width.saturating_sub(across + 3);
                if side >= 16 {
                    let at = Rect::new(
                        inner.x + across + 3,
                        inner.y + 2,
                        side,
                        inner.height.saturating_sub(2),
                    );
                    let mut lines: Vec<String> = Vec::new();
                    if let Some(caption) = &p.caption {
                        for (i, para) in caption.split('\n').enumerate() {
                            if i == 1 {
                                lines.push(String::new());
                            }
                            lines.extend(CellStr::new(para).wrap(side).map(String::from));
                        }
                        lines.push(String::new());
                    }
                    let first_facts = lines.len();
                    lines.extend(CellStr::new(&facts).wrap(side).map(String::from));
                    for (i, (line, y)) in lines.iter().zip(at.y..at.bottom()).enumerate() {
                        let style = if i >= first_facts {
                            skin.muted()
                        } else if i == 0 && p.caption.as_ref().is_some_and(|c| c.contains('\n')) {
                            skin.text().patch(bold())
                        } else {
                            skin.text()
                        };
                        put(buf, at, at.x, y, line, at.width, style);
                    }
                } else if inner.height > rows {
                    let words = p.caption.as_deref().map_or_else(
                        || facts.clone(),
                        |caption| {
                            let first = caption.split('\n').next().unwrap_or_default();
                            format!("{first}  ·  level {level}")
                        },
                    );
                    put(
                        buf,
                        inner,
                        inner.x + 1,
                        inner.y + rows,
                        &words,
                        inner.width.saturating_sub(1),
                        skin.muted(),
                    );
                }
            }
            if look != looking.get() {
                looking.set(look);
            }

            let data = p.data.clone();
            let copy = move || {
                emit.emit(QrCopied { data: data.clone() });
            };
            let copy_click = copy.clone();
            let on_key = move |key: &KeyEvent| {
                if !key.mods.is_empty() {
                    return Handled::No;
                }
                let mut look = looking.get();
                match key.code {
                    KeyCode::Char('c') => copy(),
                    KeyCode::Char('v') => look.flipped = !look.flipped,
                    KeyCode::Char('r') => {
                        look.revealed = true;
                        look.since = Some(now);
                        *expired_once.borrow_mut() = false;
                    }
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            let on_click = move |mouse: &MouseEvent| {
                if mouse.kind != MouseKind::Down {
                    return Handled::No;
                }
                copy_click();
                Handled::Yes
            };
            leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .on_click(on_click)
        }
    }
}
