//! The tree of containers: nodes in an arena, laid out and drawn.
//! [`crate::reconcile`] makes and matches them from elements.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use slotmap::SlotMap;

use crate::component::AnyComponent;
use crate::draw::{AnyDraw, DrawCx};
use crate::element::{AnyProps, Key};

slotmap::new_key_type! {
    /// A node in the tree. Generational, so an id kept after its node went
    /// names nothing.
    pub(crate) struct NodeId;
}

/// Places a container's children. Only `Stack` until layouts come as
/// modules; the full protocol is in docs/kernel/layout-protocol.md.
pub(crate) trait Layout: 'static {
    /// Each child's rect inside `area`, in child order.
    fn arrange(&self, area: Rect, children: &Children<'_>, out: &mut Vec<Rect>);
}

/// What a layout may know of a container's children.
pub(crate) struct Children<'a> {
    ids: &'a [NodeId],
}

impl Children<'_> {
    pub(crate) fn len(&self) -> usize {
        self.ids.len()
    }
}

/// Every child in the full area.
pub(crate) struct StackLayout;

impl Layout for StackLayout {
    fn arrange(&self, area: Rect, children: &Children<'_>, out: &mut Vec<Rect>) {
        out.extend(std::iter::repeat_n(area, children.len()));
    }
}

pub(crate) enum NodeKind {
    Component {
        component: Rc<dyn AnyComponent>,
        props: Rc<dyn AnyProps>,
    },
    Leaf(Rc<dyn AnyDraw>),
    Container {
        name: &'static str,
    },
}

pub(crate) struct Node {
    pub(crate) kind: NodeKind,
    pub(crate) key: Option<Key>,
    pub(crate) children: Vec<NodeId>,
    pub(crate) layout: Rc<dyn Layout>,
    /// Where it was last laid out.
    pub(crate) rect: Rect,
    /// Waits in [`Tree::dirty`] to render.
    pub(crate) dirty: bool,
    /// `clock#a`: its name and key, or place, among its siblings. Kept
    /// apart from `path` as a key may hold a `/`.
    pub(crate) segment: Rc<str>,
    /// `root/Stack/clock#a`: its segment after its parent's path.
    pub(crate) path: Rc<str>,
    pub(crate) depth: u16,
    /// Renders since it was mounted.
    pub(crate) renders: usize,
}

#[derive(Default)]
pub(crate) struct Tree {
    nodes: SlotMap<NodeId, Node>,
    /// Component nodes waiting to render. Ids of removed nodes may linger,
    /// they're skipped when taken.
    dirty: Vec<NodeId>,
    /// Nodes removed since [`Tree::take_removed`], so their hooks go too.
    removed: Vec<NodeId>,
}

impl Tree {
    pub(crate) fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }

    pub(crate) fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id]
    }

    /// The node at `path`, if there's one.
    pub(crate) fn find(&self, path: &str) -> Option<NodeId> {
        self.nodes
            .iter()
            .find(|(_, node)| &*node.path == path)
            .map(|(id, _)| id)
    }

    /// Nodes removed since the last call.
    pub(crate) fn take_removed(&mut self) -> Vec<NodeId> {
        std::mem::take(&mut self.removed)
    }

    /// A view's root: a stack named `root`, the user's root its child.
    pub(crate) fn add_root(&mut self) -> NodeId {
        self.nodes.insert(Node {
            kind: NodeKind::Container { name: "root" },
            key: None,
            children: Vec::new(),
            layout: Rc::new(StackLayout),
            rect: Rect::default(),
            dirty: false,
            segment: "root".into(),
            path: "root".into(),
            depth: 0,
            renders: 0,
        })
    }

    /// Whether `id` is a mounted component.
    pub(crate) fn is_component(&self, id: NodeId) -> bool {
        self.nodes
            .get(id)
            .is_some_and(|node| matches!(node.kind, NodeKind::Component { .. }))
    }

    /// Each node under `roots` by its place in a walk parents first,
    /// children in order.
    pub(crate) fn order(&self, roots: impl IntoIterator<Item = NodeId>) -> HashMap<NodeId, usize> {
        let mut order = HashMap::new();
        let mut stack: Vec<NodeId> = roots.into_iter().collect();
        stack.reverse();
        while let Some(id) = stack.pop() {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            order.insert(id, order.len());
            stack.extend(node.children.iter().rev());
        }
        order
    }

    pub(crate) fn has_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// The shallowest dirty node, taken off the list, so parents render
    /// before their children.
    pub(crate) fn take_dirty(&mut self) -> Option<NodeId> {
        self.dirty.retain(|id| self.nodes.contains_key(*id));
        let (at, _) = self
            .dirty
            .iter()
            .enumerate()
            .min_by_key(|(_, id)| self.nodes[**id].depth)?;
        let id = self.dirty.swap_remove(at);
        self.nodes[id].dirty = false;
        Some(id)
    }

    /// Queues node `id` to render. A removed node is skipped.
    pub(crate) fn mark_dirty(&mut self, id: NodeId) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        if !node.dirty {
            node.dirty = true;
            self.dirty.push(id);
        }
    }

    /// Adds `node` with no parent yet, the caller links it.
    pub(crate) fn insert(&mut self, node: Node) -> NodeId {
        self.nodes.insert(node)
    }

    /// Removes node `id` and everything under it. Their hooks go once the
    /// kernel takes them from [`Tree::take_removed`].
    pub(crate) fn remove(&mut self, id: NodeId) {
        if let Some(node) = self.nodes.remove(id) {
            self.removed.push(id);
            for child in node.children {
                self.remove(child);
            }
        }
    }

    /// Places node `id` in `area` and its children by its layout.
    pub(crate) fn layout(&mut self, id: NodeId, area: Rect) {
        let node = &mut self.nodes[id];
        node.rect = area;
        let children = node.children.clone();
        let mut rects = Vec::with_capacity(children.len());
        node.layout
            .arrange(area, &Children { ids: &children }, &mut rects);
        for (child, rect) in children.into_iter().zip(rects) {
            self.layout(child, rect);
        }
    }

    /// Draws the leaves under `id` into `buf`, later siblings over earlier.
    pub(crate) fn draw(&self, id: NodeId, buf: &mut Buffer, now: Duration) {
        let node = &self.nodes[id];
        if let NodeKind::Leaf(draw) = &node.kind
            && !node.rect.is_empty()
        {
            draw.draw(node.rect, buf, &DrawCx::new(now, node.rect));
        }
        for child in &node.children {
            self.draw(*child, buf, now);
        }
    }
}
