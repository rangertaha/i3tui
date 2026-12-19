//! What floats over the page: modals, offcanvas panels, popovers and
//! tooltips.
//!
//! A layout cuts every child's rect to its parent's, so something deep
//! in the tree can't draw over the rest of the screen from where it is.
//! [`Layers`] sits at the root instead. A component that floats hands
//! its panel to the nearest `Layers` as it renders, and `Layers` draws
//! the panels over the page, the newest on top. With no `Layers` above
//! it, a Modal or an Offcanvas floats over the rect it's given, so it
//! still works in a `Stack` over what it covers.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use i3tui_kernel::{
    Callback, Children, Component, Cx, Draw, DrawCx, Element, Handled, Layout, Limits, Module,
    MouseEvent, Provider, Registry, Size, Stack, element,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Modifier, Style};

use crate::base::{Skin, Slot, put};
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

/// Draws what floats over `child`. Put it around your app's root, or add
/// the [`Overlays`] module, which does that for every view.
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
        element(LayersHost, Slot::new(vec![layers.child]))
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
        }
    }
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
    edge: Style,
}

impl Panel {
    pub(crate) fn new(skin: &Skin, edge: Color) -> Self {
        let ground = skin.shade();
        if skin.look.plain {
            Self {
                ground: Style::new(),
                edge: Style::new(),
            }
        } else {
            Self {
                ground: Style::new()
                    .bg(ground)
                    .fg(skin.text().fg.unwrap_or(Color::Reset)),
                edge: Style::new().bg(ground).fg(edge),
            }
        }
    }
}

impl Draw for Panel {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        // It covers what's under it, text and all.
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.reset();
                    cell.set_style(self.ground);
                }
            }
        }
        let (left, right) = (area.x, area.right() - 1);
        let (top, bottom) = (area.y, area.bottom() - 1);
        if area.height >= 3 {
            for x in left..=right {
                put(buf, area, x, top, "▔", 1, self.edge);
                put(buf, area, x, bottom, "▁", 1, self.edge);
            }
        }
        if area.width >= 3 {
            let (from, to) = if area.height >= 3 {
                (top + 1, bottom)
            } else {
                (top, bottom + 1)
            };
            for y in from..to {
                put(buf, area, left, y, "▏", 1, self.edge);
                put(buf, area, right, y, "▕", 1, self.edge);
            }
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.min
    }
}

/// Dims what's under it, behind a modal or an open panel. With `false`
/// it only takes the clicks there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dim(bool);

impl Draw for Dim {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        if !self.0 {
            return;
        }
        buf.set_style(
            area.intersection(buf.area),
            Style::new().add_modifier(Modifier::DIM),
        );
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
        let content = children.measure(1, inner);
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

    /// The element `Layers` mounts: the panel alone, or over a backdrop.
    fn element(self) -> (Element, bool) {
        let has_backdrop = self.backdrop;
        let mut el = if self.backdrop {
            {
                let mut dim = i3tui_kernel::leaf(Dim(self.dim)).hint(Part::Backdrop);
                if let Some(on_click) = self.on_backdrop {
                    dim = crate::base::clicked(dim, move || on_click.call(()));
                }
                Element::from(Stack::new().child(dim).child(self.panel.hint(Part::Panel)))
                    .layout(Float(self.place))
            }
        } else {
            self.panel
        };
        el = el.modal(self.modal);
        if let Some(f) = self.on_key {
            el = el.on_key(move |key| f(key));
        }
        (el, has_backdrop)
    }

    /// The element when there's no `Layers`: it floats over the rect its
    /// owner is given.
    fn inline(self) -> Element {
        let place = self.place;
        let (el, has_backdrop) = self.element();
        if has_backdrop {
            el
        } else {
            Element::from(Stack::new().child(el.hint(Part::Panel))).layout(Float(place))
        }
    }
}

/// How high a layer floats: tooltips over popovers, popovers over
/// modals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Z {
    Panel,
    Tooltip,
}

/// One floating thing in a [`Layers`].
struct Layer {
    id: u64,
    z: Z,
    el: Element,
    place: Place,
    full: bool,
}

/// What `Layers` gives the tree: where floating things go, and who
/// hears the mouse moving.
#[derive(Clone)]
pub(crate) struct Host {
    layers: Rc<RefCell<Vec<Layer>>>,
    watchers: Watchers,
    bump: Callback<()>,
}

impl PartialEq for Host {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.layers, &other.layers)
    }
}

impl Host {
    fn put(&self, id: u64, z: Z, floating: Floating) {
        let place = floating.place;
        let (el, full) = floating.element();
        let layer = Layer {
            id,
            z,
            el,
            place,
            full,
        };
        {
            let mut layers = self.layers.borrow_mut();
            match layers.iter_mut().find(|l| l.id == id) {
                Some(old) => *old = layer,
                None => layers.push(layer),
            }
        }
        self.bump.call(());
    }

    fn remove(&self, id: u64) {
        let gone = {
            let mut layers = self.layers.borrow_mut();
            let before = layers.len();
            layers.retain(|l| l.id != id);
            layers.len() != before
        };
        if gone {
            self.bump.call(());
        }
    }
}

/// A fresh id for a floating thing, unique in the process.
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A component's place in the nearest [`Layers`], from [`use_layer`].
pub(crate) struct LayerSlot {
    host: Option<Host>,
    id: u64,
}

impl LayerSlot {
    /// Whether there's a `Layers` above, so it can float over the screen.
    pub(crate) fn hosted(&self) -> bool {
        self.host.is_some()
    }

    /// Shows `floating` and gives what the owner renders in its own
    /// place: nothing when it floats in a `Layers`, else the floating
    /// thing itself, over the owner's rect.
    pub(crate) fn show(&self, z: Z, floating: Floating) -> Element {
        match &self.host {
            Some(host) => {
                host.put(self.id, z, floating);
                nothing()
            }
            None => floating.inline(),
        }
    }

    /// Takes it away again, and gives nothing to render.
    pub(crate) fn hide(&self) -> Element {
        if let Some(host) = &self.host {
            host.remove(self.id);
        }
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

/// This component's place in the nearest [`Layers`]. What it shows goes
/// when it unmounts. It calls hooks, so call it at the top of a render.
pub(crate) fn use_layer(cx: &mut Cx) -> LayerSlot {
    let host = cx.use_context::<Host>();
    let id = *cx.use_ref(next_id).borrow();
    let gone = host.clone();
    cx.use_effect((), move |()| {
        move || {
            if let Some(host) = gone {
                host.remove(id);
                host.watchers.borrow_mut().retain(|(w, _)| *w != id);
            }
        }
    });
    LayerSlot { host, id }
}

/// Places the page over the whole area, and each layer over the whole
/// area when it has a backdrop, else where its panel goes, so the page
/// around a panel still gets its clicks.
struct HostLayout;

/// A layer's place, as its hint.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spread {
    place: Place,
    full: bool,
}

impl Layout for HostLayout {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        children.measure(0, limits)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            let rect = match children.hint::<Spread>(i) {
                Some(spread) if !spread.full => {
                    let place = spread.place;
                    place.rect(area, |limits| children.measure(i, limits))
                }
                _ => area,
            };
            out.push(rect);
        }
    }
}

/// The component behind [`Layers`].
struct LayersHost;

impl Component for LayersHost {
    type Props = Slot;

    fn render(&self, cx: &mut Cx, page: &Slot) -> Element {
        let version = cx.use_state(|| 0u64);
        let bump = cx.use_callback(move |()| version.update(|v| *v = v.wrapping_add(1)));
        let host = cx.use_memo((), || Host {
            layers: Rc::default(),
            watchers: Rc::default(),
            bump,
        });
        let mut provider = Provider::new(host.clone());
        for child in page.iter() {
            provider = provider.child(child.key("page"));
        }
        let mut layers: Vec<(Z, u64)> = host.layers.borrow().iter().map(|l| (l.z, l.id)).collect();
        // Stable, so among equals the one shown first stays under.
        layers.sort_by_key(|(z, _)| *z);
        for (_, id) in layers {
            let found = host.layers.borrow().iter().find(|l| l.id == id).map(|l| {
                let spread = Spread {
                    place: l.place,
                    full: l.full,
                };
                l.el.clone().key(id).hint(spread)
            });
            if let Some(el) = found {
                provider = provider.child(el);
            }
        }
        let watchers = Rc::clone(&host.watchers);
        Element::from(provider)
            .layout(HostLayout)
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
