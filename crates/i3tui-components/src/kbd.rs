//! Key cap: keys drawn as small chips, a chord's joined by `+` and a
//! sequence's steps apart. See docs/components/kbd.md.

use i3tui_kernel::{Cx, Element, HandedKeys, KeyEvent, Mods, element};

use crate::base::{Common, common_options};

/// What `$mod` is, as the config sets it: `Alt` by default, `Super`, or
/// a prefix like `Ctrl+a`. Give one with a `Provider`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ModKey {
    written: String,
    /// Whether whatever owns `$mod` took its keys before they got here.
    handed: bool,
}

impl Default for ModKey {
    fn default() -> Self {
        Self::new("Alt")
    }
}

impl ModKey {
    /// `$mod` as the config writes it: `Alt`, `Super`, `Ctrl+a`.
    #[must_use]
    pub fn new(written: impl Into<String>) -> Self {
        Self {
            written: written.into(),
            handed: false,
        }
    }

    /// Says the keys that come here were handed on by what owns `$mod`,
    /// a tiling pane's manager say, which kept its own: a key held with
    /// `$mod` is then the component's, Alt+b a shell's word back.
    #[must_use]
    pub const fn handed(mut self) -> Self {
        self.handed = true;
        self
    }

    /// How it's written.
    #[must_use]
    pub fn written(&self) -> &str {
        &self.written
    }

    /// Its keys, one chord.
    fn keys(&self) -> Vec<String> {
        chord(&self.written)
    }

    /// The modifiers it holds, when it's only modifiers. A prefix has a
    /// key of its own, so it's pressed first, not held.
    pub(crate) fn mods(&self) -> Option<Mods> {
        let mut mods = Mods::NONE;
        for key in self.keys() {
            mods |= match name_of(&key).as_str() {
                "Ctrl" => Mods::CTRL,
                "Alt" => Mods::ALT,
                "Shift" => Mods::SHIFT,
                "Super" => Mods::SUPER,
                _ => return None,
            };
        }
        (!mods.is_empty()).then_some(mods)
    }

    /// Whether `key` is held with `$mod` and so not this component's: never
    /// once the keys were [handed](Self::handed) on.
    pub(crate) fn held(&self, key: &KeyEvent) -> bool {
        !self.handed && self.with(key)
    }

    /// Whether `key` is held with `$mod`, handed on or not: for the one
    /// key a component keeps whoever sent it, a terminal's `$mod+Esc`.
    pub(crate) fn with(&self, key: &KeyEvent) -> bool {
        self.mods().is_some_and(|mods| key.mods.contains(mods))
    }
}

/// The nearest provided [`ModKey`], else `Alt`, [handed](ModKey::handed)
/// under a host that gives [`HandedKeys`].
pub fn use_mod_key(cx: &mut Cx) -> ModKey {
    let m = cx.use_context::<ModKey>().unwrap_or_default();
    if cx.use_context::<HandedKeys>().is_some() {
        m.handed()
    } else {
        m
    }
}

/// A `.clickable(true)` cap was clicked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KbdClicked {
    /// The binding, as written.
    pub keys: String,
}

/// Keys drawn as caps: `Ctrl+s` is a chip for `Ctrl`, a `+`, and a chip
/// for `s`.
#[derive(Clone)]
pub struct Kbd {
    props: Props,
    common: Common,
}

// One flag for each way a cap can be drawn.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, PartialEq)]
struct Props {
    keys: String,
    compact: bool,
    bare: bool,
    lit: bool,
    symbols: bool,
    clickable: bool,
}

impl Kbd {
    /// A binding as the keymap files write it: a chord, `Ctrl+s`, or a
    /// sequence with spaces, `g g`.
    #[must_use]
    pub fn new(keys: impl Into<String>) -> Self {
        Self {
            props: Props {
                keys: keys.into(),
                compact: false,
                bare: false,
                lit: false,
                symbols: true,
                clickable: false,
            },
            common: Common::default(),
        }
    }

    /// A sequence, keys pressed one after another. The same as
    /// [`Kbd::new`], said where it reads better.
    #[must_use]
    pub fn seq(keys: impl Into<String>) -> Self {
        Self::new(keys)
    }

    /// One chip for each chord, for narrow places.
    #[must_use]
    pub fn compact(mut self, compact: bool) -> Self {
        self.props.compact = compact;
        self
    }

    /// Muted text with no chip, for bars.
    #[must_use]
    pub fn bare(mut self, bare: bool) -> Self {
        self.props.bare = bare;
        self
    }

    /// The chip lit in Tron cyan, for a key being pressed.
    #[must_use]
    pub fn lit(mut self, lit: bool) -> Self {
        self.props.lit = lit;
        self
    }

    /// `⏎ ⇥ ⌫` and arrows, or the words. On by default.
    #[must_use]
    pub fn symbols(mut self, symbols: bool) -> Self {
        self.props.symbols = symbols;
        self
    }

    /// A click sends [`KbdClicked`].
    #[must_use]
    pub fn clickable(mut self, clickable: bool) -> Self {
        self.props.clickable = clickable;
        self
    }

    common_options!();
}

impl From<Kbd> for Element {
    fn from(kbd: Kbd) -> Self {
        kbd.common.apply(element(imp::Kbd, kbd.props))
    }
}

/// A chord's keys: split at `+`, with a `+` that stands alone kept as
/// the key itself, `Ctrl++`.
fn chord(written: &str) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut rest = written;
    while !rest.is_empty() {
        match rest.find('+') {
            // A `+` first, or right after another, is the key.
            Some(0) => {
                keys.push("+".to_owned());
                rest = rest.get(1..).unwrap_or("");
                rest = rest.strip_prefix('+').unwrap_or(rest);
            }
            Some(at) => {
                keys.push(rest[..at].to_owned());
                rest = &rest[at + 1..];
            }
            None => {
                keys.push(rest.to_owned());
                rest = "";
            }
        }
    }
    keys
}

/// A key's name as a cap says it: `ctrl` is `Ctrl`, `return` is
/// `Enter`, a single character as it is.
fn name_of(key: &str) -> String {
    let lower = key.to_lowercase();
    let named = match lower.as_str() {
        "ctrl" | "control" => "Ctrl",
        "alt" | "meta" | "option" => "Alt",
        "shift" => "Shift",
        "super" | "cmd" | "win" | "mod4" => "Super",
        "space" | "spc" => "Space",
        "enter" | "return" | "cr" => "Enter",
        "esc" | "escape" => "Esc",
        "tab" => "Tab",
        "backspace" | "bs" => "Backspace",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        _ => {
            if let Some(n) = lower.strip_prefix('f')
                && n.parse::<u8>().is_ok_and(|n| (1..=12).contains(&n))
            {
                return format!("F{n}");
            }
            return key.to_owned();
        }
    };
    named.to_owned()
}

/// The symbol a key is drawn as, when it has one.
fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "Enter" => "⏎",
        "Tab" => "⇥",
        "Backspace" => "⌫",
        "Up" => "↑",
        "Down" => "↓",
        "Left" => "←",
        "Right" => "→",
        _ => return None,
    })
}

/// `binding`'s steps, each a chord's names, with `$mod` as `m` has it: a
/// modifier joins the chord, a prefix is a step of its own first.
pub(crate) fn steps(binding: &str, m: &ModKey, symbols: bool) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for word in binding.split_whitespace() {
        let keys = chord(word);
        let mut step = Vec::new();
        for key in keys {
            if key == "$mod" {
                if m.mods().is_some() {
                    step.extend(m.keys());
                } else {
                    out.push(m.keys());
                }
            } else {
                step.push(key);
            }
        }
        if !step.is_empty() {
            out.push(step);
        }
    }
    out.into_iter()
        .map(|step| {
            step.iter()
                .map(|key| {
                    let name = name_of(key);
                    match symbol(&name) {
                        Some(s) if symbols => s.to_owned(),
                        _ => name,
                    }
                })
                .collect()
        })
        .collect()
}

/// How the caps are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum How {
    Caps,
    Compact,
    Bare,
}

mod imp {
    use i3tui_kernel::{
        Canvas, Component, Cx, Draw, DrawCx, Element, Handled, Limits, MouseEvent, MouseKind, Size,
        leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::{Role, mix};
    use ratatui_core::style::Style;

    use super::{How, KbdClicked, Props, steps, use_mod_key};
    use crate::base::{Skin, write};
    use i3tui_text::cells::width;

    pub(super) struct Kbd;

    /// The caps as drawn: the steps, the styles, and the way asked for,
    /// which gives way to a narrower one when the room is short.
    #[derive(Clone, Debug, PartialEq)]
    struct Caps {
        steps: Vec<Vec<String>>,
        how: How,
        cap: Style,
        plus: Style,
        bare: Style,
    }

    impl Caps {
        /// The pieces drawn the way `how` says, each with its style.
        fn pieces(&self, how: How) -> Vec<(String, Style)> {
            let mut out = Vec::new();
            for (n, step) in self.steps.iter().enumerate() {
                if n > 0 {
                    let gap = if how == How::Bare { " " } else { "  " };
                    out.push((gap.to_owned(), Style::new()));
                }
                match how {
                    How::Caps => {
                        for (k, key) in step.iter().enumerate() {
                            if k > 0 {
                                out.push((" + ".to_owned(), self.plus));
                            }
                            out.push((format!(" {key} "), self.cap));
                        }
                    }
                    How::Compact => out.push((format!(" {} ", step.join("+")), self.cap)),
                    How::Bare => out.push((step.join("+"), self.bare)),
                }
            }
            out
        }

        fn wide(&self, how: How) -> u16 {
            self.pieces(how)
                .iter()
                .fold(0u16, |sum, (t, _)| sum.saturating_add(width(t).get()))
        }

        /// The way asked for, or the first narrower one that fits.
        fn fitted(&self, room: u16) -> How {
            [How::Caps, How::Compact, How::Bare]
                .into_iter()
                .filter(|how| *how >= self.how)
                .find(|how| self.wide(*how) <= room)
                .unwrap_or(How::Bare)
        }
    }

    impl Draw for Caps {
        fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
            let area = c.area();
            let how = self.fitted(area.width);
            let mut x = 0;
            for (text, style) in self.pieces(how) {
                x += write(c, (x, 0), &text, area.width.saturating_sub(x), style);
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            let how = self.fitted(limits.max.width);
            limits.clamp(Size {
                width: self.wide(how),
                height: 1,
            })
        }
    }

    impl Component for Kbd {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let m = use_mod_key(cx);
            let emit = cx.emitter();
            let how = if p.bare {
                How::Bare
            } else if p.compact || skin.bp == Breakpoint::Xs {
                How::Compact
            } else {
                How::Caps
            };
            let cap = if p.lit {
                if skin.look.plain {
                    crate::base::focus_style()
                } else {
                    skin.block(skin.glow())
                }
            } else if skin.look.plain {
                crate::base::focus_style()
            } else {
                let shade = mix(skin.shade(), skin.role(Role::Muted), 30);
                Style::new().bg(shade).fg(skin.role(Role::Text))
            };
            let caps = Caps {
                steps: steps(&p.keys, &m, p.symbols),
                how,
                cap,
                plus: skin.muted(),
                bare: skin.muted(),
            };
            let el = leaf(caps);
            if !p.clickable {
                return el;
            }
            let keys = p.keys.clone();
            el.on_click(move |mouse: &MouseEvent| {
                if mouse.kind != MouseKind::Down {
                    return Handled::No;
                }
                emit.emit(KbdClicked { keys: keys.clone() });
                Handled::Yes
            })
        }
    }
}
