//! What floats over the page: modals, offcanvas panels, popovers and
//! tooltips.
//!
//! Each is a kernel overlay where its owner renders it, so it draws over
//! the whole screen from wherever it is in the tree and reads the context
//! there. [`Layers`] at the root tells tooltips and popovers where the
//! pointer moves.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use i3tui_kernel::{
    Callback, Canvas, Children, Component, Cx, Draw, DrawCx, Element, Handled, Layout, Limits,
    Module, MouseEvent, Provider, Registry, Size, Stack, element,
};
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Modifier, Style};

use crate::base::{Skin, Slot};
use crate::toast::Toasts;

/// The side of the screen an Offcanvas slides in from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Edge {
    /// Down the left, full height.
    #[default]
    Left,
    /// Down the right, full height.
    Right,
    /// Across the top, full width.
    Top,
    /// Across the bottom, full width.
    Bottom,
}

/// The side of its target a tooltip or popover tries first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Placement {
    /// Under it, lined up with its start.
    #[default]
    Below,
    /// Over it.
    Above,
    /// To its left.
    Left,
    /// To its right.
    Right,
}

/// Tells what floats over `child` where the pointer moves, so tooltips
/// show on hover. Put it around your app's root, or add the [`Overlays`]
/// module, which does that for every view.
pub struct Layers {
    child: Element,
}

impl Layers {
    /// Layers over `child`.
    #[must_use]
    pub fn new(child: impl Into<Element>) -> Self {
        Self {
            child: child.into(),
        }
    }
}

impl From<Layers> for Element {
    fn from(layers: Layers) -> Self {
        // Transparent, so the page keeps its path.
        let child = layers.child;
        element(LayersHost, Slot::new(vec![child.clone()])).wrapping(&child)
    }
}

/// A module that wraps every view's root in [`Toasts`] and [`Layers`],
/// so modals, panels, popovers, tooltips and toasts float over it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Overlays;

impl Module for Overlays {
    fn name(&self) -> &'static str {
        "overlays"
    }

    fn register(&self, reg: &mut Registry) {
        reg.wrap_root(|root| Toasts::new(Layers::new(root)).into());
    }
}

/// How a floating panel is sized along one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Want {
    /// This many cells, or all there is.
    Cells(u16),
    /// This many cells, but at most this percent of what there is.
    Share(u16, u16),
    /// As much as its content measures, up to this many cells.
    Measure(u16),
    /// All there is.
    Fill,
}

/// Where a floating panel goes in the area it floats over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anchor {
    Center,
    Edge(Edge),
    /// Next to `target`, clear of it, trying `placement` first.
    Beside(Rect, Placement),
    /// Over `target` exactly, as much of it as is in the area.
    Over(Rect),
    /// Along the bottom, as wide as the area.
    Sheet,
}

/// A floating panel's anchor and size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) anchor: Anchor,
    pub(crate) width: Want,
    pub(crate) height: Want,
}

impl Place {
    /// The panel's rect in `area`, `measure` giving the content's size
    /// inside some limits.
    pub(crate) fn rect(&self, area: Rect, mut measure: impl FnMut(Limits) -> Size) -> Rect {
        let width = match self.width {
            // Centred, it keeps 2 cells clear either side.
            Want::Cells(n) if self.anchor == Anchor::Center => {
                n.min(area.width.saturating_sub(4).max(area.width.min(n.min(20))))
            }
            Want::Cells(n) => n.min(area.width),
            Want::Share(n, pct) => n.min(share(area.width, pct)),
            Want::Fill => area.width,
            Want::Measure(max) => {
                let max = Size {
                    width: max.min(area.width),
                    height: area.height,
                };
                measure(Limits {
                    min: Size::default(),
                    max,
                })
                .width
            }
        };
        let height = match self.height {
            Want::Cells(n) => n.min(area.height),
            Want::Share(n, pct) => n.min(share(area.height, pct)),
            Want::Fill => area.height,
            Want::Measure(max) => {
                let limits = Limits {
                    min: Size { width, height: 0 },
                    max: Size {
                        width,
                        height: max.min(area.height),
                    },
                };
                measure(limits).height.min(area.height)
            }
        };
        let (w, h) = (width, height);
        match self.anchor {
            Anchor::Center => Rect::new(
                area.x + (area.width - w) / 2,
                area.y + (area.height - h) / 2,
                w,
                h,
            ),
            Anchor::Edge(Edge::Left | Edge::Top) => Rect::new(area.x, area.y, w, h),
            Anchor::Edge(Edge::Right) => Rect::new(area.right() - w, area.y, w, h),
            Anchor::Edge(Edge::Bottom) => Rect::new(area.x, area.bottom() - h, w, h),
            Anchor::Sheet => Rect::new(area.x, area.bottom() - h, area.width, h),
            Anchor::Beside(target, placement) => beside(area, target, placement, (w, h)),
            Anchor::Over(target) => target.intersection(area),
        }
    }
}

/// `at`, a rect on the screen, as one from `area`'s top left. A panel
/// beside a part of a component keeps this, so it moves with the
/// component when a resize or a layout moves it.
pub(crate) fn from_corner(at: Rect, area: Rect) -> Rect {
    Rect::new(
        at.x.saturating_sub(area.x),
        at.y.saturating_sub(area.y),
        at.width,
        at.height,
    )
}

/// A rect kept by [`from_corner`] back on the screen, in `area` as it is
/// now, cut to it.
pub(crate) fn on_screen(kept: Rect, area: Rect) -> Rect {
    Rect::new(
        area.x.saturating_add(kept.x),
        area.y.saturating_add(kept.y),
        kept.width,
        kept.height,
    )
    .intersection(area)
}

/// `pct` percent of `cells`, rounded down.
fn share(cells: u16, pct: u16) -> u16 {
    u16::try_from(u32::from(cells) * u32::from(pct) / 100).unwrap_or(cells)
}

/// A `w` by `h` panel next to `target` in `area`: on the `first` side if
/// it fits, else the opposite one, then the left and right, slid back
/// along the side until it's on the screen. When no side fits, the side
/// with the most room, cut to it. It never covers the target.
fn beside(area: Rect, target: Rect, first: Placement, (w, h): (u16, u16)) -> Rect {
    use Placement::{Above, Below, Left, Right};
    let room = |side: Placement| match side {
        Below => area.bottom().saturating_sub(target.bottom()),
        Above => target.y.saturating_sub(area.y),
        Left => target.x.saturating_sub(area.x),
        Right => area.right().saturating_sub(target.right()),
    };
    let need = |side: Placement| match side {
        Below | Above => h,
        Left | Right => w,
    };
    let order = match first {
        Below => [Below, Above, Right, Left],
        Above => [Above, Below, Right, Left],
        Left => [Left, Right, Below, Above],
        Right => [Right, Left, Below, Above],
    };
    let side = order
        .into_iter()
        .find(|side| room(*side) >= need(*side))
        .unwrap_or_else(|| {
            order
                .into_iter()
                .max_by_key(|side| room(*side))
                .unwrap_or(first)
        });
    // Slid along the side it sits on until it's inside the area.
    let along_x = |w: u16| {
        target
            .x
            .clamp(area.x, area.right().saturating_sub(w).max(area.x))
    };
    let along_y = |h: u16| {
        target
            .y
            .clamp(area.y, area.bottom().saturating_sub(h).max(area.y))
    };
    match side {
        Below => {
            let h = h.min(room(Below));
            Rect::new(along_x(w), target.bottom(), w, h)
        }
        Above => {
            let h = h.min(room(Above));
            Rect::new(along_x(w), target.y - h, w, h)
        }
        Left => {
            let w = w.min(room(Left));
            Rect::new(target.x - w, along_y(h), w, h)
        }
        Right => {
            let w = w.min(room(Right));
            Rect::new(target.right(), along_y(h), w, h)
        }
    }
}

/// The dark ground of what floats, with a thin glowing edge in `edge`
/// and no box lines: `▔` along the top, `▁` along the bottom, `▏` and
/// `▕` down the sides.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Panel {
    ground: Style,
    /// Its outline's style; none for a panel with none.
    edge: Option<Style>,
}

impl Panel {
    pub(crate) fn new(skin: &Skin, edge: Color) -> Self {
        let ground = skin.floating();
        if skin.look.plain {
            Self {
                ground: Style::new(),
                edge: Some(Style::new()),
            }
        } else {
            Self {
                ground: Style::new()
                    .bg(ground)
                    .fg(skin.text().fg.unwrap_or(Color::Reset)),
                edge: Some(Style::new().bg(ground).fg(edge)),
            }
        }
    }
}

impl Panel {
    /// Draws over the whole of `c`, for a leaf that draws a panel under
    /// what it draws itself.
    pub(crate) fn paint(&self, c: &mut Canvas<'_>) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        // It covers what's under it, text and all.
        c.clear();
        c.style(area, self.ground);
        let Some(edge) = self.edge else {
            return;
        };
        let (right, bottom) = (area.width - 1, area.height - 1);
        if area.height >= 3 {
            for x in 0..=right {
                c.cell((x, 0), "▔", edge);
                c.cell((x, bottom), "▁", edge);
            }
        }
        if area.width >= 3 {
            let (from, to) = if area.height >= 3 {
                (1, bottom)
            } else {
                (0, bottom + 1)
            };
            for y in from..to {
                c.cell((0, y), "▏", edge);
                c.cell((right, y), "▕", edge);
            }
        }
    }
}

impl Draw for Panel {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        self.paint(c);
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.min
    }
}

/// Dims what's under it, behind a modal or an open panel. With `false`
/// it only takes the clicks there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dim(bool);

impl Dim {
    /// Dims what's under it.
    pub(crate) const fn on() -> Self {
        Self(true)
    }
}

impl Draw for Dim {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        if self.0 {
            c.style(c.area(), Style::new().add_modifier(Modifier::DIM));
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.min
    }
}

/// What a child of a floating container is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// Covers the whole area.
    Backdrop,
    /// Placed by the container's `Place`.
    Panel,
}

/// The cells a panel keeps clear inside its edge, either side and above
/// and below.
pub(crate) const INSET: (u16, u16) = (2, 1);

/// Places a [`Panel`] leaf over its whole rect and the content inside
/// it, [`INSET`] from the edge.
struct Inset;

impl Layout for Inset {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let (x, y) = INSET;
        let inner = Limits {
            min: Size {
                width: limits.min.width.saturating_sub(x * 2),
                height: limits.min.height.saturating_sub(y * 2),
            },
            max: Size {
                width: limits.max.width.saturating_sub(x * 2),
                height: limits.max.height.saturating_sub(y * 2),
            },
        };
        // Content with no room inside isn't rendered, so it would measure
        // as it was when it last had some. It takes none, so the panel is
        // the same size whatever it showed before.
        let content = if inner.max.width == 0 || inner.max.height == 0 {
            Size::default()
        } else {
            children.measure(1, inner)
        };
        limits.clamp(Size {
            width: content.width + x * 2,
            height: content.height + y * 2,
        })
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let (x, y) = INSET;
        out.push(area);
        out.push(Rect::new(
            area.x + x.min(area.width),
            area.y + y.min(area.height),
            area.width.saturating_sub(x * 2),
            area.height.saturating_sub(y * 2),
        ));
    }
}

/// `content` on a [`Panel`] with its edge in `edge`.
pub(crate) fn panel(skin: &Skin, edge: Color, content: Element) -> Element {
    Element::from(
        Stack::new()
            .child(i3tui_kernel::leaf(Panel::new(skin, edge)))
            .child(content),
    )
    .layout(Inset)
}

/// `content` on a [`Panel`]'s ground, to its edge, with no outline.
pub(crate) fn flat_panel(skin: &Skin, content: Element) -> Element {
    Stack::new()
        .child(i3tui_kernel::leaf(Panel {
            edge: None,
            ..Panel::new(skin, skin.floating())
        }))
        .child(content)
        .into()
}

/// The lines of a panel with no outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Lines {
    /// Where a drawer meets what it slides over.
    pub(crate) side: Option<Edge>,
    /// Along its top.
    pub(crate) top: bool,
}

impl Lines {
    /// Whether one runs along the top: its own, or its side's.
    fn along_top(self) -> bool {
        self.top || self.side == Some(Edge::Top)
    }
}

/// A panel with no outline but its `lines`. What's in it fills the rest.
pub(crate) fn seamed_panel(skin: &Skin, lines: Lines, content: Element) -> Element {
    let edge = if skin.look.plain {
        Style::new()
    } else {
        Style::new().bg(skin.floating()).fg(skin.glow())
    };
    Element::from(
        Stack::new()
            .child(i3tui_kernel::leaf(Seam {
                panel: Panel {
                    edge: None,
                    ..Panel::new(skin, skin.floating())
                },
                lines,
                edge,
            }))
            .child(content),
    )
    .layout(Seamed(lines))
}

/// The ground of a seamed panel, and its lines.
#[derive(Clone, PartialEq)]
struct Seam {
    panel: Panel,
    lines: Lines,
    edge: Style,
}

impl Draw for Seam {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        self.panel.paint(c);
        let area = c.area();
        if area.is_empty() {
            return;
        }
        let (right, bottom) = (area.width - 1, area.height - 1);
        match self.lines.side {
            Some(Edge::Left) => (0..=bottom).for_each(|y| c.cell((0, y), "▏", self.edge)),
            Some(Edge::Right) => (0..=bottom).for_each(|y| c.cell((right, y), "▕", self.edge)),
            Some(Edge::Bottom) => (0..=right).for_each(|x| c.cell((x, bottom), "▁", self.edge)),
            Some(Edge::Top) | None => {}
        }
        // Last, so it has the corners, as the outline's top has.
        if self.lines.along_top() {
            (0..=right).for_each(|x| c.cell((x, 0), "▔", self.edge));
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.min
    }
}

/// A seamed panel's place: the ground over it all, what's in it off the
/// lines.
#[derive(Clone, Copy, PartialEq)]
struct Seamed(Lines);

impl Layout for Seamed {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut inside = area;
        match self.0.side {
            Some(Edge::Left) => {
                inside.x = area.x.saturating_add(1).min(area.right());
                inside.width = area.width.saturating_sub(1);
            }
            Some(Edge::Right) => inside.width = area.width.saturating_sub(1),
            Some(Edge::Bottom) => inside.height = area.height.saturating_sub(1),
            Some(Edge::Top) | None => {}
        }
        if self.0.along_top() {
            inside.y = area.y.saturating_add(1).min(area.bottom());
            inside.height = inside.height.saturating_sub(1);
        }
        out.push(area);
        out.extend((1..children.len()).map(|_| inside));
    }
}

/// Places a floating container's children: a backdrop over the area and
/// the panel where its `Place` says.
struct Float(Place);

impl Layout for Float {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            let rect = match children.hint::<Part>(i) {
                Some(Part::Backdrop) => area,
                _ => self.0.rect(area, |limits| children.measure(i, limits)),
            };
            out.push(rect);
        }
    }
}

/// What a floating thing does with a key.
pub(crate) type KeyHandler = Rc<dyn Fn(&i3tui_kernel::KeyEvent) -> Handled>;

/// Who hears the mouse, by the id of what they show.
type Watchers = Rc<RefCell<Vec<(u64, Callback<MouseEvent>)>>>;

/// A floating thing as its owner hands it over: the panel, where it
/// goes, and what's behind it.
pub(crate) struct Floating {
    pub(crate) panel: Element,
    pub(crate) place: Place,
    /// Covers what's behind, taking the clicks there.
    pub(crate) backdrop: bool,
    /// Called on a click on the backdrop.
    pub(crate) on_backdrop: Option<Callback<()>>,
    /// Whether the backdrop dims what's behind, or only takes clicks.
    pub(crate) dim: bool,
    /// Keeps focus, keys and clicks inside until it closes.
    pub(crate) modal: bool,
    pub(crate) on_key: Option<KeyHandler>,
}

impl Floating {
    pub(crate) fn new(panel: Element, place: Place) -> Self {
        Self {
            panel,
            place,
            backdrop: false,
            on_backdrop: None,
            dim: true,
            modal: false,
            on_key: None,
        }
    }

    /// The panel placed by its `Place`, over a backdrop when it has one.
    fn element(self) -> Element {
        let place = self.place;
        let mut el = if self.backdrop {
            let mut dim = i3tui_kernel::leaf(Dim(self.dim)).hint(Part::Backdrop);
            if let Some(on_click) = self.on_backdrop {
                dim = crate::base::clicked(dim, move || on_click.call(()));
            }
            Element::from(Stack::new().child(dim).child(self.panel.hint(Part::Panel)))
        } else {
            Element::from(Stack::new().child(self.panel.hint(Part::Panel)))
        };
        el = el.layout(Float(place)).modal(self.modal);
        if let Some(f) = self.on_key {
            el = el.on_key(move |key| f(key));
        }
        el
    }
}

/// How high a layer floats: tooltips over popovers, popovers over
/// modals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Z {
    Panel,
    Tooltip,
}

impl Z {
    /// Its overlay layer in the kernel.
    fn layer(self) -> u8 {
        match self {
            Self::Panel => 1,
            Self::Tooltip => 2,
        }
    }
}

/// What `Layers` gives the tree: who hears the mouse moving.
#[derive(Clone)]
pub(crate) struct Host {
    watchers: Watchers,
}

impl PartialEq for Host {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.watchers, &other.watchers)
    }
}

/// A fresh id for a floating thing, unique in the process.
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A component's way to float things, from [`use_layer`].
pub(crate) struct LayerSlot {
    host: Option<Host>,
    id: u64,
}

impl LayerSlot {
    /// Whether it can float over the screen. A kernel overlay always can.
    #[expect(clippy::unused_self, reason = "callers ask before they float")]
    pub(crate) fn hosted(&self) -> bool {
        true
    }

    /// The element that shows `floating` over the screen, for the owner
    /// to render in its own place.
    #[expect(clippy::unused_self, reason = "the pair of `hide`")]
    pub(crate) fn show(&self, z: Z, floating: Floating) -> Element {
        floating.element().overlay(z.layer())
    }

    /// Nothing floats, and nothing is rendered.
    #[expect(clippy::unused_self, reason = "the pair of `show`")]
    pub(crate) fn hide(&self) -> Element {
        nothing()
    }

    /// Calls `f` on every mouse event nothing else took, while mounted.
    pub(crate) fn watch(&self, f: Callback<MouseEvent>) {
        if let Some(host) = &self.host {
            let mut watchers = host.watchers.borrow_mut();
            match watchers.iter_mut().find(|(id, _)| *id == self.id) {
                Some(old) => old.1 = f,
                None => watchers.push((self.id, f)),
            }
        }
    }
}

/// An element that draws nothing and takes no room.
pub(crate) fn nothing() -> Element {
    Element::from(Stack::new()).hidden(true)
}

/// This component's way to float things, and to hear the pointer from
/// the nearest [`Layers`]. Its watch goes when it unmounts. It calls
/// hooks, so call it at the top of a render.
pub(crate) fn use_layer(cx: &mut Cx) -> LayerSlot {
    let host = cx.use_context::<Host>();
    let id = *cx.use_ref(next_id).borrow();
    let gone = host.clone();
    cx.use_effect((), move |()| {
        move || {
            if let Some(host) = gone {
                host.watchers.borrow_mut().retain(|(w, _)| *w != id);
            }
        }
    });
    LayerSlot { host, id }
}

/// The component behind [`Layers`].
struct LayersHost;

impl Component for LayersHost {
    type Props = Slot;

    fn render(&self, cx: &mut Cx, page: &Slot) -> Element {
        let host = cx.use_memo((), || Host {
            watchers: Rc::default(),
        });
        let provider = page
            .iter()
            .fold(Provider::new(host.clone()), Provider::child);
        let watchers = Rc::clone(&host.watchers);
        Element::from(provider)
            .transparent()
            .on_mouse(move |mouse: &MouseEvent| {
                let all: Vec<Callback<MouseEvent>> =
                    watchers.borrow().iter().map(|(_, f)| f.clone()).collect();
                for f in all {
                    f.call(*mouse);
                }
                Handled::No
            })
    }
}
