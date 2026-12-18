//! The layout protocol: a container's layout measures and places its
//! children, and the kernel keeps each arrangement until something under
//! it changes. See docs/kernel/layout-protocol.md.

use std::any::TypeId;
use std::collections::HashMap;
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

    /// Whether the result depends on the breakpoint, so the kernel knows
    /// to lay it out again when the breakpoint changes.
    fn responsive(&self) -> bool {
        false
    }
}

/// What a layout may know of a container's children: how many, their
/// sizes, their hints and whether they're hidden.
pub struct Children<'a> {
    tree: &'a Tree,
    ids: &'a [NodeId],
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
            };
            node.layout.layout.measure(limits, &mut children)
        });
        limits.clamp(self.measured(id, size))
    }

    /// `size`, or nothing when measuring node `id` panicked, the panic
    /// kept to charge.
    fn measured(&self, id: NodeId, size: Result<Size, String>) -> Size {
        size.unwrap_or_else(|message| {
            self.failures.borrow_mut().push((self.owner(id), message));
            Size::default()
        })
    }

    /// Lays out the view rooted at `root` in `area`, each shared
    /// container last at the placement it counts at, so what's inside has
    /// the rects that placement gives.
    pub(crate) fn layout_view(&mut self, root: NodeId, area: Rect, viewport: Viewport) {
        self.layout(root, area, viewport);
        self.place_holders(root, viewport);
    }

    /// Lays each shared container in the view rooted at `root` out at the
    /// placement it counts at, see [`Tree::placements`], after noting at
    /// each placement that shows it which of its focusables get room.
    pub(crate) fn place_holders(&mut self, root: NodeId, viewport: Viewport) {
        // With the view laid out as last time and nothing changed since,
        // what this found is what it would find. Each holder only goes
        // back where it counts, a click may have moved it.
        let key = (root, self.node(root).arranged, self.changes());
        if self.counted_now(root).is_some() {
            self.put_holders_back(root, viewport);
            return;
        }
        // Views that went leave theirs behind, cleared here.
        let mut placed = std::mem::take(&mut self.placed);
        placed.retain(|((at, _, _), _)| *at == root || self.get(*at).is_some());
        self.placed = placed;
        let at = self
            .placed
            .iter()
            .position(|((at, _, _), _)| *at == root)
            .unwrap_or_else(|| {
                self.placed.push((key, Vec::new()));
                self.placed.len() - 1
            });
        // A placement inside a shared container has the rect the last
        // layout of that container gave it, maybe at another placement
        // than the one it counts at. So where each counts is found
        // again once they're all back where they count, until it holds.
        // Each round settles one more level of nesting.
        let mut picked = HashMap::new();
        let mut seen = Vec::new();
        for _ in 0..=MAX_NESTING {
            let shown;
            (picked, shown) = self.placements_and_shown(root);
            // Where each focusable inside gets room, for Tab to stop at
            // it where it shows: every placement that shows its
            // container, drawn or in a row out of view.
            seen.clear();
            for (holder, mount) in shown {
                let Some(rect) = self.get(mount).map(|node| node.rect) else {
                    continue;
                };
                if holder != mount && !rect.is_empty() {
                    self.layout(holder, rect, viewport);
                    seen.extend(self.room_in(holder, mount));
                }
            }
            let counted = &mut self.placed[at].1;
            counted.clear();
            counted.extend(picked.iter().map(|(holder, mount)| (*holder, *mount)));
            self.put_holders_back(root, viewport);
            if self.placements(root) == picked {
                break;
            }
        }
        self.settle_room(root, &picked, seen);
        self.placed[at].0 = (root, self.node(root).arranged, self.changes());
    }

    /// Each shared container in the view rooted at `root` and the
    /// placement it counts at, when the last [`Tree::place_holders`] for
    /// the view is still how things are.
    pub(crate) fn counted_now(&self, root: NodeId) -> Option<&[(NodeId, NodeId)]> {
        let key = (root, self.get(root)?.arranged, self.changes());
        self.placed
            .iter()
            .find(|(placed, _)| *placed == key)
            .map(|(_, counted)| counted.as_slice())
    }

    /// Lays each shared container out again at the placement it counts
    /// at, as the last [`Tree::place_holders`] found it. Drawing lays one
    /// out at each placement, and focus goes by where it counts.
    pub(crate) fn put_holders_back(&mut self, root: NodeId, viewport: Viewport) {
        let Some(view) = self.placed.iter().position(|((at, _, _), _)| *at == root) else {
            return;
        };
        let n = self.placed[view].1.len();
        // One laid out at its placement lays out again what's placed in
        // it, there, so it goes round until none moves.
        for _ in 0..=n {
            let mut moved = false;
            for at in 0..n {
                let (holder, mount) = self.placed[view].1[at];
                let Some(rect) = self.get(mount).map(|node| node.rect) else {
                    continue;
                };
                if holder != mount && !rect.is_empty() {
                    let before = self.node(holder).arranged;
                    self.layout(holder, rect, viewport);
                    moved |= self.node(holder).arranged != before;
                }
            }
            if !moved {
                break;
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
                .filter(|_| nesting < MAX_NESTING && !area.is_empty())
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
        // No room, so no child gets any: the layout isn't asked.
        if area.is_empty() {
            let ids = std::mem::take(&mut node.children);
            for child in &ids {
                self.node_mut(*child).denied = false;
                self.layout(*child, Rect::ZERO, viewport);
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
            let hidden = self.node(*child).hidden;
            let rect = match rects.get(i) {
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
