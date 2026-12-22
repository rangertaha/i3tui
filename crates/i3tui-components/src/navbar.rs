//! Navbar: the bar across the top of an app. See
//! docs/components/navbar.md.

use i3tui_kernel::{Callback, Children, Element, Layout, Limits, Size, element};
use i3tui_layout::Breakpoint;
use i3tui_theme::Variant;
use ratatui_core::layout::Rect;

use crate::base::{Common, Reporter, Slot, common_options};
use i3tui_kernel::KeyAction;

/// The app's name, links to its main views and content at the right, on
/// one shaded row. Below its collapse breakpoint the links fold into a
/// `≡` button that opens them in an Offcanvas.
#[derive(Clone)]
pub struct Navbar {
    props: Props,
    end: Option<Element>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    brand: Option<String>,
    /// Called when the brand is clicked: a link of its own.
    brand_link: Option<Callback<()>>,
    links: Vec<NavLink>,
    end: Slot,
    collapse_below: Breakpoint,
    variant: Option<Variant>,
    report: Reporter,
}

impl Default for Navbar {
    fn default() -> Self {
        Self::new()
    }
}

impl Navbar {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the link below, in the folded menu"),
        KeyAction::new("prev", &["k", "Up"], "the link above, in the folded menu"),
        KeyAction::new("first", &["Home"], "the first link"),
        KeyAction::new("last", &["End", "G"], "the last link"),
        KeyAction::new("go", &["Enter", "Space"], "go to it"),
        KeyAction::new("link", &["g 1-9"], "the link at that place"),
    ];

    /// An empty bar.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                brand: None,
                brand_link: None,
                links: Vec::new(),
                end: Slot::default(),
                collapse_below: Breakpoint::Md,
                variant: None,
                report: Reporter::default(),
            },
            end: None,
            common: Common::default(),
        }
    }

    /// The app's name, bold, at the left.
    #[must_use]
    pub fn brand(mut self, brand: impl Into<String>) -> Self {
        self.props.brand = Some(brand.into());
        self
    }

    /// A link, a block of colour while `active`, calling `f` when chosen.
    #[must_use]
    pub fn link(mut self, label: &str, active: bool, f: impl Fn() + 'static) -> Self {
        self.props
            .links
            .push(NavLink::new(label).active(active).on_press(f));
        self
    }

    /// A link made with [`NavLink`], for one in a colour of its own.
    #[must_use]
    pub fn item(mut self, link: NavLink) -> Self {
        self.props.links.push(link);
        self
    }

    /// The brand as a link too, calling `f` when it's clicked: a menu
    /// it names, the app's first page.
    #[must_use]
    pub fn brand_link(mut self, f: impl Fn() + 'static) -> Self {
        self.props.brand_link = Some(Callback::new(move |()| f()));
        self
    }

    /// Content at the right.
    #[must_use]
    pub fn end(mut self, end: impl Into<Element>) -> Self {
        self.end = Some(end.into());
        self
    }

    /// Below this breakpoint the links fold into a menu. `Md` by default.
    #[must_use]
    pub fn collapse_below(mut self, bp: Breakpoint) -> Self {
        self.props.collapse_below = bp;
        self
    }

    /// The bar's ground: `Light` or `Dark`. The theme's bar colour by
    /// default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = Some(variant);
        self
    }

    common_options!();
}

/// A link of a [`Navbar`]: its label, whether it's the page you're on,
/// its colour, and what choosing it does.
#[derive(Clone, PartialEq)]
pub struct NavLink {
    label: String,
    active: bool,
    variant: Option<Variant>,
    f: Callback<()>,
}

impl NavLink {
    /// A link saying `label`, doing nothing yet.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            active: false,
            variant: None,
            f: Callback::new(|()| {}),
        }
    }

    /// The page you're on: a block of colour.
    #[must_use]
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Its colour: its text, bold, or its block while active. `Primary`
    /// by default, its text the bar's own.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = Some(variant);
        self
    }

    /// Calls `f` when it's chosen: Enter on it, a click, `g` and its place.
    #[must_use]
    pub fn on_press(mut self, f: impl Fn() + 'static) -> Self {
        self.f = Callback::new(move |()| f());
        self
    }
}

impl From<Navbar> for Element {
    fn from(mut navbar: Navbar) -> Self {
        navbar.props.end = Slot::new(navbar.end.into_iter().collect());
        navbar.props.report = navbar.common.reporter();
        navbar.common.apply(element(imp::Navbar, navbar.props))
    }
}

/// The ground over the whole rect, the row over it, and the folded menu
/// over it too. As tall as the row.
struct Band;

impl Layout for Band {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        children.measure(1, limits)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.extend((0..children.len()).map(|_| area));
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent, Stack};
    use i3tui_theme::Role;

    use super::{Band, NavLink, Props};
    use crate::base::{
        Column, Fill, Flow, Grow, Skin, Strip, bold, clicked, focus_style, is_char, is_press,
        line_step,
    };
    use crate::offcanvas::Offcanvas;

    pub(super) struct Navbar;

    impl Component for Navbar {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Navbar::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let sender = p.report.sender(cx);
            // Each link pressed is said as `press`, with its label.
            let links: Vec<NavLink> = p
                .links
                .iter()
                .map(|link| {
                    let (f, sender, label) = (link.f.clone(), sender.clone(), link.label.clone());
                    NavLink {
                        f: i3tui_kernel::Callback::new(move |()| {
                            sender.send("press", &label);
                            f.call(());
                        }),
                        ..link.clone()
                    }
                })
                .collect();
            let open = cx.use_state(|| false);
            let cursor = cx.use_state(|| 0usize);
            // Set by a first `g`, for `g 1` to `g 9`.
            let g = cx.use_ref(|| false);
            let folded = skin.bp < p.collapse_below;
            let ground = p
                .variant
                .and_then(|v| skin.surface(v))
                .unwrap_or_else(|| skin.block(skin.role(Role::Bar)));
            let ground = if skin.look.plain {
                ratatui_core::style::Style::new()
            } else {
                ground
            };
            let active = |variant: Option<i3tui_theme::Variant>| {
                if skin.look.plain {
                    focus_style().patch(bold())
                } else {
                    skin.block(skin.variant(variant.unwrap_or(i3tui_theme::Variant::Primary)))
                        .patch(bold())
                }
            };
            let style_of = |link: &NavLink| match (link.active, link.variant) {
                (true, variant) => active(variant),
                (false, Some(variant)) if !skin.look.plain => {
                    ground.patch(skin.ink(skin.variant(variant))).patch(bold())
                }
                (false, _) => ground,
            };
            // Each part keyed, so the parts after the menu's button and the
            // links keep their state and the focus when a resize folds or
            // unfolds the bar.
            let mut row: Vec<Element> =
                vec![Element::from(Strip::new().seg(" ", ground)).key("start")];
            if folded && !p.links.is_empty() {
                let button = Strip::new()
                    .seg("≡", ground.patch(bold()))
                    .seg("  ", ground);
                row.push(clicked(button.into(), move || open.set(!open.get())).key("menu"));
            }
            if let Some(brand) = &p.brand {
                let strip = Element::from(
                    Strip::new()
                        .fit(brand.clone(), ground.patch(bold()))
                        .seg("   ", ground),
                );
                let strip = match p.brand_link.clone() {
                    Some(f) => clicked(strip, move || f.call(())),
                    None => strip,
                };
                row.push(strip.key("brand"));
            }
            if !folded {
                for (i, link) in links.iter().enumerate() {
                    let f = link.f.clone();
                    let strip = Strip::new().seg(format!(" {} ", link.label), style_of(link));
                    row.push(clicked(strip.into(), move || f.call(())).key(format!("link{i}")));
                }
            }
            row.push(
                Element::from(Strip::new().ground(ground))
                    .hint(Grow)
                    .key("gap"),
            );
            row.extend(
                p.end
                    .iter()
                    .enumerate()
                    .map(|(i, el)| el.key(format!("end{i}"))),
            );
            row.push(Element::from(Strip::new().seg(" ", ground)).key("stop"));
            let n = links.len();
            let bar = Flow::row(0).of(row);
            let mut stack = Stack::new().child(Fill(ground)).child(bar);
            // The menu's there unfolded too, shut, so the bar's place
            // among its siblings is the same either way.
            {
                let at = cursor.get().min(n.saturating_sub(1));
                let items = links.iter().enumerate().map(|(i, link)| {
                    let (label, f) = (&link.label, &link.f);
                    let style = if link.active {
                        skin.chosen()
                    } else {
                        skin.text()
                    };
                    let key = if i < 9 {
                        format!("g {}", i + 1)
                    } else {
                        String::new()
                    };
                    let mut strip = Strip::new()
                        .fit(i3tui_text::cells::CellStr::new(label).pad(14), style)
                        .seg(key, skin.ink(skin.glow()));
                    if i == at {
                        strip = strip.focus(focus_style());
                    }
                    let f = f.clone();
                    clicked(strip.into(), move || {
                        open.set(false);
                        f.call(());
                    })
                });
                let pick = links.clone();
                let menu = Column::of(items)
                    .focusable(n > 0)
                    .on_key(move |key: &KeyEvent| {
                        if let Some(s) = line_step(key) {
                            cursor.set(s.from(at, n));
                            Handled::Yes
                        } else if is_press(key) && n > 0 {
                            open.set(false);
                            pick[at].f.call(());
                            Handled::Yes
                        } else {
                            Handled::No
                        }
                    });
                stack = stack.child(
                    Offcanvas::new(menu)
                        .title("Menu")
                        .width(30)
                        .open(folded && open.get())
                        .on_close(move || open.set(false)),
                );
            }
            Element::from(stack)
                .layout(Band)
                .focusable(n > 0)
                .on_key(move |key: &KeyEvent| {
                    let after_g = *g.borrow();
                    let first_g = is_char(key, 'g') && !after_g;
                    *g.borrow_mut() = first_g;
                    if first_g {
                        return Handled::Yes;
                    }
                    if after_g && let KeyCode::Char(c @ '1'..='9') = key.code {
                        let i = usize::from(c as u8 - b'1');
                        if let Some(link) = links.get(i) {
                            link.f.call(());
                        }
                        return Handled::Yes;
                    }
                    Handled::No
                })
        }
    }
}
