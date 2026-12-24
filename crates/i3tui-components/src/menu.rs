//! Menu: a list of things to do, each with its key, one opening another
//! menu. See docs/components/menu.md.

use i3tui_kernel::{Callback, Element, KeyAction, element};

use crate::base::{Common, Reporter, common_options};
use crate::tooltip::CloseReason;

/// One item of a [`Menu`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    label: String,
    hint: String,
    more: bool,
    state: State,
}

/// How an item stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Plain,
    /// Shown, not to be picked.
    Dimmed,
    /// Where you are already: bold.
    Current,
}

impl MenuItem {
    /// An item saying `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            hint: String::new(),
            more: false,
            state: State::Plain,
        }
    }

    /// Its key, at the right: `Ctrl+s`.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// It opens another menu: `›` at the right, in place of its key.
    #[must_use]
    pub fn more(mut self, more: bool) -> Self {
        self.more = more;
        self
    }

    /// Shown muted, not to be picked: something else opens it.
    #[must_use]
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        if dimmed {
            self.state = State::Dimmed;
        } else if self.state == State::Dimmed {
            self.state = State::Plain;
        }
        self
    }

    /// Where you are already, bold: the mode you're in, the workspace
    /// showing.
    #[must_use]
    pub fn current(mut self, current: bool) -> Self {
        if current {
            self.state = State::Current;
        } else if self.state == State::Current {
            self.state = State::Plain;
        }
        self
    }
}

/// A list of things to do, one under another on the menu's ground, each
/// with its key at the right and a letter of it underlined to pick it
/// by.
#[derive(Clone)]
pub struct Menu {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    items: Vec<MenuItem>,
    selected: usize,
    on_submit: Option<Callback<usize>>,
    on_select: Option<Callback<usize>>,
    on_close: Option<Callback<CloseReason>>,
    report: Reporter,
}

impl Menu {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the item below"),
        KeyAction::new("prev", &["k", "Up"], "the item above"),
        KeyAction::new("first", &["Home"], "the first item"),
        KeyAction::new("last", &["End", "G"], "the last item"),
        KeyAction::new(
            "pick",
            &["Enter", "l", "Right"],
            "pick it, or open its menu",
        ),
        KeyAction::new("close", &["Esc", "h", "Left"], "close it"),
        KeyAction::new(
            "letter",
            &["a-z"],
            "pick the item with that letter underlined",
        ),
    ];

    /// A menu of `items`, top first.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = MenuItem>) -> Self {
        Self {
            props: Props {
                items: items.into_iter().collect(),
                selected: 0,
                on_submit: None,
                on_select: None,
                on_close: None,
                report: Reporter::default(),
            },
            common: Common::default(),
        }
    }

    /// The item the cursor is on, and whenever you change it. 0 by
    /// default.
    #[must_use]
    pub const fn selected(mut self, i: usize) -> Self {
        self.props.selected = i;
        self
    }

    /// Called with the place of the item picked: `Enter`, its letter, a
    /// click. A dimmed item isn't picked.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.props.on_submit = Some(Callback::new(f));
        self
    }

    /// Called with the place of the item the cursor moved to.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.props.on_select = Some(Callback::new(f));
        self
    }

    /// Called on `Esc`, `h` or `Left`, with [`CloseReason::Esc`].
    #[must_use]
    pub fn on_close(mut self, f: impl Fn(CloseReason) + 'static) -> Self {
        self.props.on_close = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Menu> for Element {
    fn from(mut menu: Menu) -> Self {
        menu.props.report = menu.common.reporter();
        menu.common.apply(element(imp::Menu, menu.props))
    }
}

impl MenuItem {
    /// It opens another menu.
    pub(crate) const fn opens_more(&self) -> bool {
        self.more
    }

    /// The cells it takes in a menu: label, key and room.
    pub(crate) fn width(&self) -> usize {
        let more = if self.more {
            1
        } else {
            usize::from(i3tui_text::cells::width(&self.hint).get())
        };
        usize::from(i3tui_text::cells::width(&self.label).get()) + more + 3
    }

    /// It can be picked: it isn't dimmed.
    pub(crate) fn pickable(&self) -> bool {
        self.state != State::Dimmed
    }
}

pub(crate) use imp::{Looks, Rows};

/// Each item's underlined letter: its first not taken by one before it,
/// nor one of the keys that move (`h` `j` `k` `l`), by its place among
/// the label's characters.
pub(crate) fn letters(items: &[MenuItem]) -> Vec<Option<(usize, char)>> {
    let mut taken: Vec<char> = Vec::new();
    items
        .iter()
        .map(|item| {
            let found = item.label.chars().enumerate().find(|(_, c)| {
                c.is_alphanumeric()
                    && !matches!(c.to_ascii_lowercase(), 'h' | 'j' | 'k' | 'l')
                    && !taken.contains(&c.to_ascii_lowercase())
            });
            if let Some((_, c)) = found {
                taken.push(c.to_ascii_lowercase());
            }
            found
        })
        .collect()
}

mod imp {
    use i3tui_kernel::{
        Canvas, Component, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, Limits,
        MouseEvent, MouseKind, Size, leaf,
    };
    use i3tui_text::cells::{CellStr, width};
    use i3tui_theme::Role;
    use ratatui_core::style::{Modifier, Style};

    use super::{CloseReason, MenuItem, Props, State, letters};
    use crate::base::{Skin, fire, use_follow};

    pub(super) struct Menu;

    /// What it draws: the items in view, from `top`, the one on marked.
    #[derive(Clone, PartialEq)]
    pub(crate) struct Rows {
        items: Vec<MenuItem>,
        letters: Vec<Option<(usize, char)>>,
        on: usize,
        top: usize,
        looks: Looks,
    }

    impl Rows {
        /// `items` from `top`, the cursor on `on`.
        pub(crate) fn new(items: Vec<MenuItem>, on: usize, top: usize, looks: Looks) -> Self {
            let letters = letters(&items);
            Self {
                items,
                letters,
                on,
                top,
                looks,
            }
        }
    }

    /// How a menu's rows look.
    #[derive(Clone, Copy, PartialEq)]
    pub(crate) struct Looks {
        pub(crate) ground: Style,
        pub(crate) text: Style,
        pub(crate) key: Style,
        pub(crate) on: Style,
        pub(crate) dimmed: Style,
        pub(crate) current: Style,
    }

    impl Looks {
        /// A menu's look in `skin`: on the tabs' ground, keys in the focus
        /// colour, the cursor as a block.
        pub(crate) fn of(skin: &Skin) -> Self {
            let ground = skin.ground(skin.role(Role::Tabs));
            Self {
                ground,
                text: ground.patch(skin.text()),
                key: ground.patch(skin.ink(skin.role(Role::Focused))),
                on: skin.cursor(),
                dimmed: ground.patch(skin.muted()).add_modifier(Modifier::DIM),
                current: ground.patch(skin.text()).add_modifier(Modifier::BOLD),
            }
        }
    }

    impl Draw for Rows {
        fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
            let area = c.area();
            c.style(area, self.looks.ground);
            for y in 0..area.height {
                for x in 0..area.width {
                    c.cell((x, y), " ", self.looks.ground);
                }
            }
            let wide = usize::from(area.width);
            let shown = self
                .items
                .iter()
                .enumerate()
                .skip(self.top)
                .take(usize::from(area.height));
            for (y, (at, item)) in (0..area.height).zip(shown) {
                let (label_style, key_style) = if at == self.on {
                    (self.looks.on, self.looks.on)
                } else {
                    match item.state {
                        State::Dimmed => (self.looks.dimmed, self.looks.dimmed),
                        State::Current => (self.looks.current, self.looks.current),
                        State::Plain => (self.looks.text, self.looks.key),
                    }
                };
                let more = if item.more { "›" } else { item.hint.as_str() };
                // The key whole when the label leaves it room; else half
                // each.
                let more = CellStr::new(more)
                    .fit(wide.saturating_sub(width(&item.label).count().min(wide / 2) + 3))
                    .to_string();
                let label_room = wide.saturating_sub(width(&more).count() + 3);
                let label = CellStr::new(&item.label).fit(label_room).to_string();
                c.style(
                    ratatui_core::layout::Rect::new(0, y, area.width, 1),
                    label_style,
                );
                c.text((1, y), &CellStr::new(&label), label_style);
                if let Some((place, letter)) = self.letters.get(at).copied().flatten()
                    && label.chars().nth(place) == Some(letter)
                {
                    let x = 1 + CellStr::new(&label).col_of_char(place).get();
                    let mut buf = [0; 4];
                    c.cell(
                        (x, y),
                        letter.encode_utf8(&mut buf),
                        label_style.add_modifier(Modifier::UNDERLINED),
                    );
                }
                let more_x = area.width.saturating_sub(width(&more).get() + 1);
                c.text((more_x, y), &CellStr::new(&more), key_style);
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            let wide = self
                .items
                .iter()
                .map(|item| {
                    let more = if item.more {
                        1
                    } else {
                        width(&item.hint).get()
                    };
                    width(&item.label).get() + more + 3
                })
                .max()
                .unwrap_or(10);
            let high = u16::try_from(self.items.len()).unwrap_or(u16::MAX);
            limits.clamp(Size {
                width: wide.max(6),
                height: high,
            })
        }
    }

    /// What a key does to a menu of `len` items, the cursor on `at`:
    /// moves it (`go`), picks an item (`pick`) or closes it.
    fn keyed(
        key: &KeyEvent,
        at: usize,
        len: usize,
        marks: &[Option<(usize, char)>],
        go: &impl Fn(usize),
        pick: &impl Fn(usize),
        close: Option<&i3tui_kernel::Callback<()>>,
    ) -> Handled {
        let last = len.saturating_sub(1);
        let plain = key.mods.is_empty() || key.mods == i3tui_kernel::Mods::SHIFT;
        match key.code {
            KeyCode::Down | KeyCode::Char('j') if plain && at >= last => return Handled::edge(),
            KeyCode::Up | KeyCode::Char('k') if plain && at == 0 => return Handled::edge(),
            KeyCode::Down | KeyCode::Char('j') if plain => go(at + 1),
            KeyCode::Up | KeyCode::Char('k') if plain => go(at - 1),
            KeyCode::Home if len > 0 => go(0),
            KeyCode::End | KeyCode::Char('G') if plain && len > 0 => go(last),
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') if plain => {
                pick(at);
                // One that's dimmed does nothing, and isn't the edge.
                return Handled::stay();
            }
            KeyCode::Esc | KeyCode::Left | KeyCode::Char('h') if plain => fire(close, ()),
            KeyCode::Char(c) if plain => {
                let lower = c.to_ascii_lowercase();
                let Some(i) = marks
                    .iter()
                    .position(|mark| mark.is_some_and(|(_, m)| m.to_ascii_lowercase() == lower))
                else {
                    return Handled::No;
                };
                go(i);
                pick(i);
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }

    impl Component for Menu {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Menu::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let len = p.items.len();
            let on = use_follow(cx, &p.selected);
            let at = on.get().min(len.saturating_sub(1));
            let room = usize::from(cx.use_area().height).max(1);
            let scroll = cx.use_ref(crate::reading::Scroll::default);
            let first = scroll.borrow_mut().view(at, room, len);
            let looks = Looks::of(&skin);
            let marks = letters(&p.items);
            let sender = p.report.sender(cx);
            let pickable = {
                let items = p.items.clone();
                move |i: usize| items.get(i).is_some_and(|item| item.state != State::Dimmed)
            };
            // Moves the cursor to `to`, telling who listens.
            let go = {
                let select = p.on_select.clone();
                let sender = sender.clone();
                move |to: usize| {
                    on.set(to);
                    fire(select.as_ref(), to);
                    sender.send("select", to);
                }
            };
            let pick = {
                let picked = p.on_submit.clone();
                let sender = sender.clone();
                let pickable = pickable.clone();
                move |i: usize| {
                    if pickable(i) {
                        fire(picked.as_ref(), i);
                        sender.send("submit", i);
                    }
                }
            };
            let (go_key, pick_key) = (go.clone(), pick.clone());
            let close = {
                let on_close = p.on_close.clone();
                let sender = sender.clone();
                i3tui_kernel::Callback::new(move |()| {
                    fire(on_close.as_ref(), CloseReason::Esc);
                    sender.send("close", "esc");
                })
            };
            let keyed_marks = marks.clone();
            let (go_wheel, pick_click) = (go.clone(), pick);
            let rows = Rows {
                items: p.items.clone(),
                letters: marks,
                on: at,
                top: first,
                looks,
            };
            leaf(rows)
                .focusable(len > 0)
                .on_key(move |key: &KeyEvent| {
                    keyed(key, at, len, &keyed_marks, &go_key, &pick_key, Some(&close))
                })
                .on_click(move |mouse: &MouseEvent| {
                    let Some((_, y)) = mouse.local() else {
                        return Handled::No;
                    };
                    let i = first + usize::from(y);
                    if mouse.kind != MouseKind::Down || i >= len {
                        return Handled::No;
                    }
                    pick_click(i);
                    Handled::Yes
                })
                .on_mouse(move |mouse: &MouseEvent| {
                    let to = match mouse.kind {
                        MouseKind::ScrollDown => (at + 1).min(len.saturating_sub(1)),
                        MouseKind::ScrollUp => at.saturating_sub(1),
                        _ => return Handled::No,
                    };
                    if len > 0 {
                        go_wheel(to);
                    }
                    Handled::Yes
                })
        }
    }
}
