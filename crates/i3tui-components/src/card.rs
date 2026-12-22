//! Card: a bordered box with an optional header, body and footer. See
//! docs/components/card.md.

use std::cell::Cell;
use std::rc::Rc;

use i3tui_kernel::{
    Callback, Canvas, Children, Cx, Draw, DrawCx, Element, KeyEvent, Layout, Limits, Size, element,
};
use i3tui_theme::Variant;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::base::{Common, Fill, Outline, Shrink, Slot, common_options, write, write_fit};
use i3tui_kernel::KeyAction;
use i3tui_text::cells::width;

/// A card's lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Border {
    /// Plain lines, dropped when the card sits alone inside a bordered
    /// card.
    #[default]
    Auto,
    /// `┌─┐`.
    Plain,
    /// `┏━┓`.
    Heavy,
    /// `╔═╗`.
    Double,
    /// `╭─╮`.
    Rounded,
    /// No lines. The title and padding stay.
    None,
}

impl Border {
    /// Its corners, top-left, top-right, bottom-left, bottom-right, then
    /// the across and down lines.
    pub(crate) fn glyphs(self) -> Option<[&'static str; 6]> {
        match self {
            Self::Auto | Self::Plain => Some(["┌", "┐", "└", "┘", "─", "│"]),
            Self::Heavy => Some(["┏", "┓", "┗", "┛", "━", "┃"]),
            Self::Double => Some(["╔", "╗", "╚", "╝", "═", "║"]),
            Self::Rounded => Some(["╭", "╮", "╰", "╯", "─", "│"]),
            Self::None => None,
        }
    }
}

/// A bordered box. Its children stack top to bottom, and the footer is a
/// shaded band across the bottom.
#[derive(Clone)]
pub struct Card {
    props: Props,
    common: Common,
}

#[derive(Clone)]
struct Props {
    title: Option<String>,
    subtitle: Option<String>,
    children: Vec<Element>,
    footer: Option<Element>,
    variant: Option<Variant>,
    border: Border,
    padding: (u16, u16),
    focusable: bool,
    keys: Vec<(char, Callback<KeyEvent>)>,
    on_press: Option<Callback<()>>,
}

/// What the component is given: the props with the elements behind a
/// `Slot`, as elements can't be compared.
#[derive(Clone, PartialEq)]
struct Given {
    title: Option<String>,
    subtitle: Option<String>,
    body: Slot,
    footer: Slot,
    variant: Option<Variant>,
    border: Border,
    padding: (u16, u16),
    focusable: bool,
    keys: Vec<(char, Callback<KeyEvent>)>,
    on_press: Option<Callback<()>>,
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl Card {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new(
        "press",
        &["Enter"],
        "press it, when it has an on_press",
    )];

    /// An empty card with plain lines.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                title: None,
                subtitle: None,
                children: Vec::new(),
                footer: None,
                variant: None,
                border: Border::Auto,
                padding: (1, 0),
                focusable: false,
                keys: Vec::new(),
                on_press: None,
            },
            common: Common::default(),
        }
    }

    /// Text on the top border, at the left.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Text on the top border, at the right. Below `Sm` it's the first
    /// line of the body.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.props.subtitle = Some(subtitle.into());
        self
    }

    /// Adds a child to the body, under the ones before it.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.props.children.push(child.into());
        self
    }

    /// Adds several children to the body.
    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = impl Into<Element>>) -> Self {
        self.props
            .children
            .extend(children.into_iter().map(Into::into));
        self
    }

    /// A shaded row at the bottom.
    #[must_use]
    pub fn footer(mut self, footer: impl Into<Element>) -> Self {
        self.props.footer = Some(footer.into());
        self
    }

    /// The border and title's colour.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = Some(variant);
        self
    }

    /// Its lines.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Cells inside the border, `x` either side and `y` above and below.
    /// `(1, 0)` by default, and none below `Sm`.
    #[must_use]
    pub fn padding(mut self, x: u16, y: u16) -> Self {
        self.props.padding = (x, y);
        self
    }

    /// Takes focus as a whole, for a card that acts as a button.
    #[must_use]
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.props.focusable = focusable;
        self
    }

    /// A key of the card's own, while it or a child has focus.
    #[must_use]
    pub fn on_key(mut self, key: char, f: impl Fn(&KeyEvent) + 'static) -> Self {
        self.props
            .keys
            .push((key, Callback::new(move |k: KeyEvent| f(&k))));
        self
    }

    /// Called on Enter or a click, when it's focusable.
    #[must_use]
    pub fn on_press(mut self, f: impl Fn() + 'static) -> Self {
        self.props.on_press = Some(Callback::new(move |()| f()));
        self
    }

    common_options!();
}

impl From<Card> for Element {
    fn from(card: Card) -> Self {
        let p = card.props;
        let given = Given {
            title: p.title,
            subtitle: p.subtitle,
            body: Slot::new(p.children),
            footer: Slot::new(p.footer.into_iter().collect()),
            variant: p.variant,
            border: p.border,
            padding: p.padding,
            focusable: p.focusable,
            keys: p.keys,
            on_press: p.on_press,
        };
        card.common.apply(element(imp::Card, given))
    }
}

/// What a card that draws lines lends its one child: the rect it gave
/// it, and where a fed component that draws no lines of its own hands
/// its source's unit, so the card wears the badge on its bottom line and
/// it covers nothing inside. A unit is handed with `true` and taken back
/// with `false`. With more than one handed, the newest shows. Read it
/// through [`in_card`].
#[derive(Clone)]
pub(crate) struct Lined {
    body: Rc<Cell<Rect>>,
    badge: Callback<(String, bool)>,
}

impl PartialEq for Lined {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.body, &other.body) && self.badge == other.badge
    }
}

/// What a component sitting alone inside a card's lines reads of it.
pub(crate) struct InCard {
    /// It fills the card's lines, so with `Border::Auto` it draws none.
    /// It goes by the rect too: one in a column with a heading, say, has
    /// less than the card gave, and keeps its own lines.
    pub(crate) framed: bool,
    /// Where it hands its source's unit, `None` outside a card that
    /// draws the lines.
    pub(crate) badge: Option<Callback<(String, bool)>>,
}

/// What the card the component rendering sits alone in lends it. Only
/// the first component under the card reads it, never what that one
/// renders. It's a hook, call it at the top of a render.
pub(crate) fn in_card(cx: &mut Cx) -> InCard {
    let Some(lined) = cx.use_lent::<Lined>() else {
        return InCard {
            framed: false,
            badge: None,
        };
    };
    let area = cx.use_area();
    InCard {
        framed: lined.body.get() == area,
        badge: Some(lined.badge),
    }
}

/// Which part of a card a child is, for its layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Frame,
    Body,
    Band,
    Footer,
    /// The source badge of the one child, on the bottom line.
    Badge,
}

/// The lines and the title, drawn under everything else.
#[derive(Clone, Debug, PartialEq)]
struct Frame {
    outline: Option<Outline>,
    title: String,
    subtitle: String,
    /// The subtitle's text: the card's colour, not blended as its lines
    /// are, so it reads.
    sub: Style,
    name: Style,
    /// The lines and name chip while it has focus, for a focusable card.
    focus: Option<(Option<Outline>, Style)>,
}

impl Draw for Frame {
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        let (outline, name) = match self.focus {
            Some(focus) if cx.focused() => focus,
            _ => (self.outline, self.name),
        };
        let Some(outline) = outline else {
            if !self.title.is_empty() {
                write_fit(
                    c,
                    (area.x, area.y),
                    &self.title,
                    area.width,
                    Shrink::End,
                    name,
                );
            }
            return;
        };
        outline.draw(c);
        let lines = outline.lines;
        let (left, right) = (area.x, area.right() - 1);
        let top = area.y;
        // `┌─ title ─── subtitle ─┐`: a line cell and a space either side.
        let room = area.width.saturating_sub(4);
        let mut used = 0;
        if !self.title.is_empty() && room > 2 {
            let x = left + 2;
            used = write(c, (x, top), " ", 1, name);
            used += write_fit(c, (x + used, top), &self.title, room - 2, Shrink::End, name);
            used += write(c, (x + used, top), " ", 1, name);
        }
        let sub = width(&self.subtitle).get();
        if sub > 0 && used + sub + 3 <= room {
            let x = right - 2 - sub;
            write(c, (x - 1, top), " ", 1, lines);
            write(c, (x, top), &self.subtitle, sub, self.sub);
            write(c, (x + sub, top), " ", 1, lines);
        }
    }
}

impl From<Frame> for Element {
    fn from(frame: Frame) -> Self {
        i3tui_kernel::leaf(frame)
    }
}

/// Places a card's parts: the frame over the whole card, the body
/// children one under another inside the lines and padding, and the
/// footer at the bottom on its band.
struct CardLayout {
    /// Cells the lines take: top, left, right, bottom.
    lines: (u16, u16, u16, u16),
    padding: (u16, u16),
    /// Where the body went last, for [`in_card`].
    body: Rc<Cell<Rect>>,
}

impl CardLayout {
    fn part(children: &Children<'_>, i: usize) -> Part {
        children.hint::<Part>(i).copied().unwrap_or(Part::Body)
    }

    /// The footer's height inside `inner` wide.
    fn footer(&self, children: &mut Children<'_>, inner: Size) -> u16 {
        let room = Size {
            width: inner.width.saturating_sub(self.padding.0 * 2),
            height: inner.height,
        };
        let mut tallest = 0;
        for i in 0..children.len() {
            if Self::part(children, i) == Part::Footer {
                let limits = Limits {
                    min: Size::default(),
                    max: room,
                };
                tallest = tallest.max(children.measure(i, limits).height);
            }
        }
        tallest
    }
}

impl Layout for CardLayout {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let (top, left, right, bottom) = self.lines;
        let (px, py) = self.padding;
        let edge_w = left + right + px * 2;
        let edge_h = top + bottom + py * 2;
        let room = Size {
            width: limits.max.width.saturating_sub(edge_w),
            height: limits.max.height.saturating_sub(edge_h),
        };
        let mut size = Size::default();
        for i in 0..children.len() {
            if matches!(
                Self::part(children, i),
                Part::Frame | Part::Band | Part::Badge
            ) {
                continue;
            }
            let child = children.measure(
                i,
                Limits {
                    min: Size::default(),
                    max: room,
                },
            );
            size.width = size.width.max(child.width);
            size.height = size.height.saturating_add(child.height);
        }
        limits.clamp(Size {
            width: size.width.saturating_add(edge_w),
            height: size.height.saturating_add(edge_h),
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let (top, left, right, bottom) = self.lines;
        let (px, py) = self.padding;
        let inner = Rect::new(
            area.x + left.min(area.width),
            area.y + top.min(area.height),
            area.width.saturating_sub(left + right),
            area.height.saturating_sub(top + bottom),
        );
        let foot = self
            .footer(
                children,
                Size {
                    width: inner.width,
                    height: inner.height,
                },
            )
            .min(inner.height);
        let band = Rect::new(inner.x, inner.bottom() - foot, inner.width, foot);
        let body = Rect::new(
            inner.x + px.min(inner.width),
            inner.y + py.min(inner.height),
            inner.width.saturating_sub(px * 2),
            inner.height.saturating_sub(py * 2 + foot),
        );
        let mut y = body.y;
        for i in 0..children.len() {
            let rect = match Self::part(children, i) {
                Part::Frame => area,
                Part::Band => band,
                // A cell in from the corner, as it sits on a top line.
                Part::Badge => {
                    let one = Size {
                        width: area.width,
                        height: 1,
                    };
                    let wanted = children.measure(
                        i,
                        Limits {
                            min: Size::default(),
                            max: one,
                        },
                    );
                    let w = wanted.width.min(area.width.saturating_sub(2));
                    Rect::new(
                        area.right().saturating_sub(w + 1),
                        area.bottom().saturating_sub(1),
                        w,
                        area.height.min(1),
                    )
                }
                Part::Footer => Rect::new(
                    band.x + px.min(band.width),
                    band.y,
                    band.width.saturating_sub(px * 2),
                    band.height,
                ),
                Part::Body => {
                    let left = body.bottom().saturating_sub(y);
                    let max = Size {
                        width: body.width,
                        height: left,
                    };
                    let h = children
                        .measure(
                            i,
                            Limits {
                                min: Size::default(),
                                max,
                            },
                        )
                        .height
                        .min(left);
                    let rect = Rect::new(body.x, y, body.width, h);
                    if y == body.y {
                        self.body.set(rect);
                    }
                    y += h;
                    rect
                }
            };
            out.push(rect);
        }
    }
}

mod imp {
    use i3tui_kernel::{Callback, Component, Cx, Element, Handled, KeyEvent, Stack, Text};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;

    use super::{Border, CardLayout, Fill, Frame, Given, Lined, Outline, Part};
    use crate::base::{Skin, bold, clicked, fire, is_char, is_press};
    use ratatui_core::layout::Rect;
    use std::cell::Cell;
    use std::rc::Rc;

    pub(super) struct Card;

    /// The badge a fed child handed up, the newest, and where it hands
    /// one. It's a hook.
    fn use_handed(cx: &mut Cx) -> (Option<String>, Callback<(String, bool)>) {
        let badge = cx.use_state(Vec::<String>::new);
        let hand = cx.use_callback(move |(unit, on): (String, bool)| {
            badge.update(|handed| {
                if on {
                    handed.push(unit);
                } else if let Some(at) = handed.iter().rposition(|u| *u == unit) {
                    handed.remove(at);
                }
            });
        });
        (badge.get().pop(), hand)
    }

    /// The body children on `stack`. With `lined`, the one child sits
    /// inside the card's lines, and the badge it hands up goes on the
    /// bottom line.
    fn body(
        mut stack: Stack,
        p: &Given,
        lined: bool,
        set_badge: &Callback<(String, bool)>,
        badge: Option<String>,
        given: &Rc<Cell<Rect>>,
    ) -> Stack {
        for child in p.body.iter() {
            let child = if lined {
                child.lend(Lined {
                    body: Rc::clone(given),
                    badge: set_badge.clone(),
                })
            } else {
                child
            };
            stack = stack.child(child.hint(Part::Body));
        }
        if let Some(unit) = badge.filter(|_| lined) {
            stack = stack.child(Element::from(crate::SourceBadge::new(unit)).hint(Part::Badge));
        }
        stack
    }

    /// Its title. With no colour the variant's word says what it means.
    fn title_of(skin: &Skin, p: &Given) -> String {
        let title = p.title.clone().unwrap_or_default();
        match p.variant.and_then(i3tui_theme::Variant::word) {
            Some(word) if skin.look.plain && title.is_empty() => word.to_owned(),
            Some(word) if skin.look.plain => format!("{word} {title}"),
            _ => title,
        }
    }

    impl Component for Card {
        type Props = Given;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Card::KEYS;

        fn render(&self, cx: &mut Cx, p: &Given) -> Element {
            let skin = Skin::of(cx);
            let framed = super::in_card(cx).framed;
            let given = cx
                .use_ref(|| Rc::new(Cell::new(Rect::ZERO)))
                .borrow()
                .clone();
            let (shown, set_badge) = use_handed(cx);
            let border = match p.border {
                Border::Auto if framed => Border::None,
                b => b,
            };
            let glyphs = border.glyphs();
            let small = skin.bp < Breakpoint::Sm;
            let padding = if small { (0, 0) } else { p.padding };
            let line = p
                .variant
                .map_or_else(|| skin.role(Role::Unfocused), |v| skin.variant(v));
            let name = p
                .variant
                .map_or_else(|| skin.role(Role::Title), |v| skin.variant(v));
            let title = title_of(&skin, p);
            let focused = skin.role(Role::Focused);
            let frame = Frame {
                outline: glyphs.map(|g| Outline::container(&skin, g, line)),
                title: title.clone(),
                subtitle: p.subtitle.clone().filter(|_| !small).unwrap_or_default(),
                sub: skin.ink(line),
                name: skin.ink(name).patch(bold()),
                focus: p.focusable.then(|| {
                    let chip = if skin.look.plain {
                        crate::base::focus_style()
                    } else {
                        skin.block(focused)
                    };
                    (
                        glyphs.map(|g| Outline::focused(&skin, g)),
                        chip.patch(bold()),
                    )
                }),
            };
            let mut stack = Stack::new().child(Element::from(frame).hint(Part::Frame));
            if small && let Some(sub) = &p.subtitle {
                stack = stack.child(
                    Element::from(Text::new(sub.clone()).style(skin.muted())).hint(Part::Body),
                );
            }
            let alone = p.body.0.len() == 1 && p.footer.0.is_empty();
            stack = body(
                stack,
                p,
                alone && glyphs.is_some(),
                &set_badge,
                shown,
                &given,
            );
            for footer in p.footer.iter() {
                let band = if skin.look.plain {
                    ratatui_core::style::Style::new()
                } else {
                    skin.ground(skin.band())
                };
                stack = stack
                    .child(Element::from(Fill(band)).hint(Part::Band))
                    .child(footer.hint(Part::Footer));
            }
            let top = u16::from(glyphs.is_some() || !title.is_empty());
            let side = u16::from(glyphs.is_some());
            let layout = CardLayout {
                lines: (top, side, side, side),
                padding,
                body: Rc::clone(&given),
            };
            let keys = p.keys.clone();
            let press = p.on_press.clone().filter(|_| p.focusable);
            let on_click = press.clone();
            let el = Element::from(stack)
                .layout(layout)
                .focusable(p.focusable)
                .on_key(move |key: &KeyEvent| {
                    if is_press(key) && key.code == i3tui_kernel::KeyCode::Enter && press.is_some()
                    {
                        fire(press.as_ref(), ());
                        return Handled::Yes;
                    }
                    match keys.iter().find(|(c, _)| is_char(key, *c)) {
                        Some((_, f)) => {
                            f.call(*key);
                            Handled::Yes
                        }
                        None => Handled::No,
                    }
                });
            if p.focusable {
                clicked(el, move || fire(on_click.as_ref(), ()))
            } else {
                el
            }
        }
    }
}
