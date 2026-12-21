//! The layout protocol: a container's layout measures and places its
//! children, and the kernel keeps each arrangement until something under
//! it changes. See docs/kernel/layout-protocol.md.

use std::any::TypeId;
use std::rc::Rc;

use ratatui_core::layout::Rect;

use crate::draw::Draw;
use crate::instrument::{Link, SpanKind};
use crate::shared::MAX_NESTING;
use crate::tree::{NodeId, NodeKind, Tree};
use crate::view::Viewport;
use crate::wrappers::{failure, guard};

/// A width and a height, in cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Size {
    /// Columns.
    pub width: u16,
    /// Rows.
    pub height: u16,
}

/// The smallest and largest size a container may take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Limits {
    /// The least it gets.
    pub min: Size,
    /// The most it gets.
    pub max: Size,
}

impl Limits {
    /// `size` kept inside these limits. A `max` under `min` gives `min`.
    #[must_use]
    pub fn clamp(self, size: Size) -> Size {
        Size {
            width: size
                .width
                .clamp(self.min.width, self.max.width.max(self.min.width)),
            height: size
                .height
                .clamp(self.min.height, self.max.height.max(self.min.height)),
        }
    }
}

/// Places a container's children.
///
/// Same inputs, same output: no clock, no randomness. The kernel keeps
/// what `arrange` gave until the area or something under the container
/// changes.
pub trait Layout: 'static {
    /// The size this container wants inside `limits`, given its children.
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size;

    /// Each child's rect inside `area`, in child order. A child may get an
    /// empty rect, which hides it. Rects past `area` are cut to it, and a
    /// child with no rect gets none.
    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>);

    /// Whether the result depends on the viewport. The kernel lays every
    /// container out again when the viewport changes, so this is only a
    /// note for readers. A layout reads the viewport, or a breakpoint, with
    /// [`Children::context`].
    fn responsive(&self) -> bool {
        false
    }

    /// Where child `i` comes in Tab order among its siblings, lowest
    /// first. Siblings with the same order keep child order. By default
    /// it's the order the child set with [`Element::tab_order`]; a layout
    /// that draws children out of order can give that order instead, so
    /// Tab goes the way the eye does.
    ///
    /// [`Element::tab_order`]: crate::Element::tab_order
    fn tab_order(&self, i: usize, children: &mut Children<'_>) -> i32 {
        children.tab_order(i)
    }
}

/// What a layout may know of a container's children: how many, their
/// sizes, their hints and whether they're hidden.
pub struct Children<'a> {
    tree: &'a Tree,
    ids: &'a [NodeId],
    /// The container being laid out.
    at: NodeId,
}

impl Children<'_> {
    /// How many children there are, hidden ones too.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The size child `i` wants inside `limits`. A hidden child wants
    /// nothing, nor does one past the end.
    pub fn measure(&mut self, i: usize, limits: Limits) -> Size {
        match self.ids.get(i) {
            Some(id) => self.tree.measure(*id, limits),
            None => Size::default(),
        }
    }

    /// Child `i`'s hint of type `H`, set with [`Element::hint`].
    ///
    /// [`Element::hint`]: crate::Element::hint
    #[must_use]
    pub fn hint<H: 'static>(&self, i: usize) -> Option<&H> {
        let id = self.ids.get(i)?;
        self.tree
            .node(*id)
            .hints
            .iter()
            .find_map(|hint| hint.as_any().downcast_ref::<H>())
    }

    /// Whether child `i` is hidden. A hidden child gets no rect whatever
    /// the layout says.
    #[must_use]
    pub fn hidden(&self, i: usize) -> bool {
        self.ids.get(i).is_some_and(|id| self.tree.node(*id).hidden)
    }

    /// Child `i`'s own Tab order, set with [`Element::tab_order`], 0 when
    /// it has none.
    ///
    /// [`Element::tab_order`]: crate::Element::tab_order
    #[must_use]
    pub fn tab_order(&self, i: usize) -> i32 {
        self.ids
            .get(i)
            .map_or(0, |id| self.tree.node(*id).tab_order)
    }

    /// The value of the nearest [`Provider`] of a `T` at or above the
    /// container being laid out, `None` when there's none. The view's
    /// [`Viewport`] is always provided at its root. Once read, a change
    /// to it lays the container out again.
    ///
    /// [`Provider`]: crate::Provider
    #[must_use]
    pub fn context<T: Clone + 'static>(&self) -> Option<T> {
        let mut at = Some(self.at);
        while let Some(id) = at {
            let node = self.tree.get(id)?;
            if let Some(value) = node.provides()
                && let Some(value) = (**value).as_any().downcast_ref::<T>()
            {
                self.tree.layout_reads.borrow_mut().push((id, self.at));
                return Some(value.clone());
            }
            at = node.parent;
        }
        None
    }
}

/// Every child in the full area, as big as the biggest.
pub(crate) struct StackLayout;

impl Layout for StackLayout {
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
        out.extend(std::iter::repeat_n(area, children.len()));
    }
}

// So a layout a module made by name, see `Kernel::make_layout`, can be
// given to `Element::layout`.
impl Layout for Box<dyn Layout> {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        (**self).measure(limits, children)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        (**self).arrange(area, children, out);
    }

    fn responsive(&self) -> bool {
        (**self).responsive()
    }

    fn tab_order(&self, i: usize, children: &mut Children<'_>) -> i32 {
        (**self).tab_order(i, children)
    }
}

/// A layout with what's needed to tell whether a new one is the same.
#[derive(Clone)]
pub(crate) struct LayoutRef {
    layout: Rc<dyn Layout>,
    ty: TypeId,
    /// A layout with no fields equals any other of its type, so a
    /// container built again with it keeps its arrangement.
    unit: bool,
}

impl LayoutRef {
    pub(crate) fn new<L: Layout>(layout: L) -> Self {
        Self {
            layout: Rc::new(layout),
            ty: TypeId::of::<L>(),
            unit: size_of::<L>() == 0,
        }
    }

    pub(crate) fn stack() -> Self {
        // One for every node that has no layout of its own, shared.
        thread_local! {
            static STACK: LayoutRef = LayoutRef::new(StackLayout);
        }
        STACK.with(Clone::clone)
    }

    /// Whether `other` surely places children as this does.
    pub(crate) fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.layout, &other.layout) || (self.ty == other.ty && self.unit)
    }
}

/// `rect` cut to `area`. Anything empty becomes [`Rect::ZERO`], so a
/// hidden child sits nowhere at all.
fn clamp(rect: Rect, area: Rect) -> Rect {
    let rect = rect.intersection(area);
    if rect.is_empty() { Rect::ZERO } else { rect }
}

impl Tree {
    /// The size node `id` wants inside `limits`.
    pub(crate) fn measure(&self, id: NodeId, limits: Limits) -> Size {
        let node = self.node(id);
        if node.hidden {
            return Size::default();
        }
        // A failed node shows its failure, not its children, and they
        // might panic again.
        if let Some(message) = &node.failed {
            return limits.clamp(failure(message).measure(limits));
        }
        // It floats over the view, its parent makes no room for it.
        if node.overlay.is_some() {
            return limits.clamp(Size::default());
        }
        if let Some(size) = self.measure_scroll(id, limits) {
            return size;
        }
        match &node.kind {
            NodeKind::Leaf(draw) => {
                let size = guard(|| draw.measure(limits));
                return limits.clamp(self.measured(id, size));
            }
            // A placement wants what its shared container wants.
            NodeKind::Mount(shared) => {
                let nesting = self.nesting.get();
                let Some(holder) = self.holder(*shared).filter(|_| nesting < MAX_NESTING) else {
                    return limits.clamp(Size::default());
                };
                self.nesting.set(nesting + 1);
                let size = self.measure(holder, limits);
                self.nesting.set(nesting);
                return size;
            }
            _ => {}
        }
        let size = guard(|| {
            let mut children = Children {
                tree: self,
                ids: &node.children,
                at: id,
            };
            node.layout.layout.measure(limits, &mut children)
        });
        limits.clamp(self.measured(id, size))
    }

    /// Node `id`'s children in Tab order, `None` when that's child order,
    /// as it is unless a child or the layout says otherwise. A layout
    /// that panics here leaves child order.
    pub(crate) fn tab_sequence(&self, id: NodeId) -> Option<Vec<NodeId>> {
        let node = self.node(id);
        if node.children.len() < 2 {
            return None;
        }
        let keys = guard(|| {
            let mut children = Children {
                tree: self,
                ids: &node.children,
                at: id,
            };
            let mut keys = Vec::new();
            for i in 0..node.children.len() {
                let key = node.layout.layout.tab_order(i, &mut children);
                if key != 0 && keys.is_empty() {
                    keys.resize(i, 0);
                }
                if !keys.is_empty() || key != 0 {
                    keys.push(key);
                }
            }
            keys
        })
        .ok()?;
        if keys.is_empty() {
            return None;
        }
        let mut sequence: Vec<(i32, NodeId)> = keys
            .into_iter()
            .zip(node.children.iter().copied())
            .collect();
        // Stable, so equal orders keep child order.
        sequence.sort_by_key(|(key, _)| *key);
        Some(sequence.into_iter().map(|(_, id)| id).collect())
    }

    /// `size`, or nothing when measuring node `id` panicked, the panic
    /// kept to charge.
    fn measured(&self, id: NodeId, size: Result<Size, String>) -> Size {
        size.unwrap_or_else(|message| {
            self.failures.borrow_mut().push((self.owner(id), message));
            Size::default()
        })
    }

    /// Lays out the view rooted at `root` in `area`, then notes where
    /// each shared container in it shows, see [`Tree::place_holders`].
    pub(crate) fn layout_view(&mut self, root: NodeId, area: Rect, viewport: Viewport) {
        self.screen = area;
        self.layout(root, area, viewport);
        self.place_holders(root, viewport);
        self.note_layout_reads();
        self.note_moved();
    }

    /// Keeps the providers layouts read since the last call on those
    /// providers, so a change lays the readers out again.
    pub(crate) fn note_layout_reads(&mut self) {
        let reads = std::mem::take(self.layout_reads.get_mut());
        for (provider, reader) in reads {
            let Some(kept) = self
                .get(provider)
                .map(|node| node.ctx.as_ref().map(|ctx| ctx.arrangers.clone()))
            else {
                continue;
            };
            // Readers that went are dropped as a new one comes, so a
            // provider over containers that come and go keeps no more
            // than those still there.
            let mut kept: Vec<NodeId> = kept
                .unwrap_or_default()
                .into_iter()
                .filter(|id| self.get(*id).is_some())
                .collect();
            if !kept.contains(&reader) {
                kept.push(reader);
            }
            if let Some(node) = self.get_mut(provider) {
                node.ctx_mut().arrangers = kept;
            }
        }
    }

    /// Queues each node that reads its rect and now has another to
    /// render. Checked once the view is laid out, not as each layout
    /// runs: a shared container is laid out at every placement on the
    /// way, and only where it counts is its rect.
    pub(crate) fn note_moved(&mut self) {
        if self.moved.is_empty() {
            return;
        }
        for id in std::mem::take(&mut self.moved) {
            if let Some(node) = self.get(id)
                && node.area_seen.is_some_and(|seen| seen != node.rect)
            {
                self.mark_dirty(id, crate::Why::Area);
            }
        }
    }

    /// Places node `id` in `area` and its children by its layout. A node
    /// laid out before in the same area, viewport and version, with
    /// nothing under it changed, is skipped with all it holds.
    pub(crate) fn layout(&mut self, id: NodeId, area: Rect, viewport: Viewport) {
        let node = self.node_mut(id);
        let key = (area, viewport, node.version);
        if node.arranged == Some(key) {
            return;
        }
        if node.rect.is_empty() && !area.is_empty() {
            self.showed = true;
        }
        let node = self.node_mut(id);
        node.rect = area;
        node.arranged = Some(key);
        if node.area_seen.is_some_and(|seen| seen != area) {
            self.moved.push(id);
        }
        let node = self.node(id);
        let _span = self.instr.span(
            self.instr.level(node.level),
            &node.path,
            SpanKind::Layout,
            None,
            Link::Enclosing,
        );
        let node = self.node_mut(id);
        // A failed node's children aren't shown, and laying them out
        // could panic again on every frame.
        if node.failed.is_some() {
            return;
        }
        if node.scroll.is_some() {
            self.layout_scroll(id, area, viewport);
            return;
        }
        // A placement lays its shared container out in its rect, so what's
        // inside has rects before it's first drawn. Each placement does it
        // again when it's drawn or clicked. One with no room shows nothing
        // and leaves the rects another placement gave.
        if let NodeKind::Mount(shared) = node.kind {
            let nesting = self.nesting.get();
            if let Some(holder) = self
                .holder(shared)
                .filter(|_| nesting < MAX_NESTING && !area.is_empty() && !self.shallow)
            {
                self.nesting.set(nesting + 1);
                self.layout(holder, area, viewport);
                self.nesting.set(nesting);
            }
            return;
        }
        if node.children.is_empty() {
            return;
        }
        // No room, so no child gets any: the layout isn't asked. An
        // overlay still gets the view.
        if area.is_empty() {
            let ids = std::mem::take(&mut node.children);
            for child in &ids {
                let child_node = self.node_mut(*child);
                child_node.denied = false;
                let rect = if child_node.overlay.is_some() && !child_node.hidden {
                    self.screen
                } else {
                    Rect::ZERO
                };
                self.layout(*child, rect, viewport);
            }
            self.node_mut(id).children = ids;
            return;
        }
        // Taken out while the layout reads the tree, put back after.
        let ids = std::mem::take(&mut node.children);
        let layout = Rc::clone(&node.layout.layout);
        let mut rects = self.scratch.pop().unwrap_or_default();
        rects.clear();
        let arranged = guard(|| {
            layout.arrange(
                area,
                &mut Children {
                    tree: self,
                    ids: &ids,
                    at: id,
                },
                &mut rects,
            );
        });
        if let Err(message) = arranged {
            // Its children get no room, and it's arranged again next time.
            rects.clear();
            self.node_mut(id).arranged = None;
            let owner = self.owner(id);
            self.failures.get_mut().push((owner, message));
        }
        for (i, child) in ids.iter().enumerate() {
            let child_node = self.node(*child);
            let hidden = child_node.hidden;
            let rect = match rects.get(i) {
                _ if child_node.overlay.is_some() && !hidden => self.screen,
                Some(rect) if !hidden => clamp(*rect, area),
                _ => Rect::ZERO,
            };
            // Only a child left with no room is measured for it.
            let denied = rect.is_empty() && !hidden && self.wants_room(*child, area);
            self.node_mut(*child).denied = denied;
            self.layout(*child, rect, viewport);
        }
        self.scratch.push(rects);
        self.node_mut(id).children = ids;
    }
}

#[cfg(test)]
mod tests {
    use ratatui_core::layout::Rect;

    use super::{Limits, Size, clamp};

    /// A container that reads a `u32` provided above it as it lays out.
    struct Reads;

    impl super::Layout for Reads {
        fn measure(&self, limits: Limits, _: &mut super::Children<'_>) -> Size {
            limits.max
        }

        fn arrange(&self, area: Rect, children: &mut super::Children<'_>, out: &mut Vec<Rect>) {
            let _ = children.context::<u32>();
            out.extend((0..children.len()).map(|_| area));
        }
    }

    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn churning(cx: &mut crate::Cx, (): &()) -> crate::Element {
        let _ = cx.use_tick_when(std::time::Duration::from_secs(1), true);
        let n = cx.now().as_secs();
        crate::Element::from(crate::Stack::new().child(crate::Text::new("x")))
            .layout(Reads)
            .key(n.to_string())
    }

    #[test]
    fn a_provider_keeps_only_the_layouts_still_reading_it() {
        use crate::testing::TestApp;
        let root = crate::Provider::new(7_u32).child(crate::component(churning, ()));
        let mut t = TestApp::new(root.into()).size(10, 2);
        t.frame();
        for _ in 0..20 {
            t.advance(std::time::Duration::from_secs(1));
        }
        let most = t.with(|k| {
            k.tree
                .nodes()
                .filter_map(|(_, node)| node.ctx.as_ref())
                .map(|ctx| ctx.arrangers.len())
                .max()
                .unwrap_or(0)
        });
        assert!((1..=2).contains(&most), "a provider kept {most} readers");
    }

    #[test]
    fn clamping_cuts_to_the_area_and_empties_to_zero() {
        let area = Rect::new(2, 2, 5, 5);
        assert_eq!(clamp(Rect::new(4, 3, 10, 1), area), Rect::new(4, 3, 3, 1));
        assert_eq!(clamp(Rect::new(20, 20, 3, 3), area), Rect::ZERO);
        assert_eq!(clamp(Rect::new(3, 3, 0, 4), area), Rect::ZERO);
    }

    #[test]
    fn limits_with_max_under_min_give_min() {
        let limits = Limits {
            min: Size {
                width: 4,
                height: 1,
            },
            max: Size {
                width: 2,
                height: 9,
            },
        };
        let size = Size {
            width: 10,
            height: 0,
        };
        assert_eq!(
            limits.clamp(size),
            Size {
                width: 4,
                height: 1
            }
        );
    }
}
