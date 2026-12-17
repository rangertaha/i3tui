//! The tree of containers: nodes in an arena, made and matched from elements.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use slotmap::SlotMap;

use crate::component::AnyComponent;
use crate::draw::{AnyDraw, DrawCx};
use crate::element::{AnyProps, Element, ElementKind, Key};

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
            path: "root".into(),
            depth: 0,
            renders: 0,
        })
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

    /// Makes `elements` the children of `parent`, keeping a child where the
    /// element at its position is the same kind of thing with the same key.
    /// Fragments flatten into `parent`'s children here.
    pub(crate) fn reconcile(&mut self, parent: NodeId, elements: Vec<Element>) {
        let mut flat = Vec::with_capacity(elements.len());
        flatten(elements, &mut flat);
        let segments = segments(&flat);
        let old = std::mem::take(&mut self.nodes[parent].children);
        let mut old = old.into_iter();
        let mut children = Vec::with_capacity(flat.len());
        for (element, segment) in flat.into_iter().zip(segments) {
            let path: Rc<str> = format!("{}/{segment}", self.nodes[parent].path).into();
            let id = match old.next() {
                Some(id) if self.matches(id, &element) => {
                    self.update(id, element, path);
                    id
                }
                Some(id) => {
                    self.remove(id);
                    self.mount(parent, element, path)
                }
                None => self.mount(parent, element, path),
            };
            children.push(id);
        }
        for id in old {
            self.remove(id);
        }
        self.nodes[parent].children = children;
    }

    /// Whether node `id` can stand for `element`: same component, leaf type
    /// or builder, and same key.
    fn matches(&self, id: NodeId, element: &Element) -> bool {
        let node = &self.nodes[id];
        let same = match (&node.kind, &element.kind) {
            (
                NodeKind::Component { component: a, .. },
                ElementKind::Component { component: b, .. },
            ) => a.identity() == b.identity(),
            (NodeKind::Leaf(a), ElementKind::Leaf(b)) => a.identity() == b.identity(),
            (NodeKind::Container { name: a }, ElementKind::Container { name: b, .. }) => a == b,
            _ => false,
        };
        same && node.key == element.key
    }

    fn update(&mut self, id: NodeId, element: Element, path: Rc<str>) {
        self.set_path(id, path);
        match element.kind {
            ElementKind::Component { props, .. } => {
                let NodeKind::Component { props: old, .. } = &mut self.nodes[id].kind else {
                    return;
                };
                if !old.eq_dyn(&*props) {
                    *old = props;
                    self.mark_dirty(id);
                }
            }
            ElementKind::Leaf(draw) => {
                if let NodeKind::Leaf(old) = &mut self.nodes[id].kind
                    && !old.eq_dyn(&*draw)
                {
                    *old = draw;
                }
            }
            ElementKind::Container {
                layout, children, ..
            } => {
                self.nodes[id].layout = layout;
                self.reconcile(id, children);
            }
            // Flattened before it gets here.
            ElementKind::Fragment(_) => {}
        }
    }

    fn mount(&mut self, parent: NodeId, element: Element, path: Rc<str>) -> NodeId {
        let depth = self.nodes[parent].depth.saturating_add(1);
        let (kind, layout, children): (_, Rc<dyn Layout>, _) = match element.kind {
            ElementKind::Component { component, props } => (
                NodeKind::Component { component, props },
                Rc::new(StackLayout),
                None,
            ),
            ElementKind::Leaf(draw) => (NodeKind::Leaf(draw), Rc::new(StackLayout), None),
            ElementKind::Container {
                name,
                layout,
                children,
            } => (NodeKind::Container { name }, layout, Some(children)),
            ElementKind::Fragment(_) => unreachable!("fragments are flattened before mounting"),
        };
        let is_component = matches!(kind, NodeKind::Component { .. });
        let id = self.nodes.insert(Node {
            kind,
            key: element.key,
            children: Vec::new(),
            layout,
            rect: Rect::default(),
            dirty: false,
            path,
            depth,
            renders: 0,
        });
        // A component renders on the next frame, not now: mounting a view
        // does no rendering.
        if is_component {
            self.mark_dirty(id);
        }
        if let Some(children) = children {
            self.reconcile(id, children);
        }
        id
    }

    fn remove(&mut self, id: NodeId) {
        if let Some(node) = self.nodes.remove(id) {
            self.removed.push(id);
            for child in node.children {
                self.remove(child);
            }
        }
    }

    /// Sets a kept node's path, and its descendants' when it changed, say
    /// from `Text` to `Text[0]` when a sibling of the same name came.
    fn set_path(&mut self, id: NodeId, path: Rc<str>) {
        if self.nodes[id].path == path {
            return;
        }
        let children = self.nodes[id].children.clone();
        for child in children {
            let segment = self.nodes[child]
                .path
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned();
            self.set_path(child, format!("{path}/{segment}").into());
        }
        self.nodes[id].path = path;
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

/// Fragments' children in their place, in order.
fn flatten(elements: Vec<Element>, out: &mut Vec<Element>) {
    for element in elements {
        match element.kind {
            ElementKind::Fragment(children) => flatten(children, out),
            _ => out.push(element),
        }
    }
}

/// Each element's path segment: `Name#key` when keyed, `Name` when it's
/// the only unkeyed sibling of its name, else `Name[i]` with `i` its
/// place among the unkeyed siblings of that name.
fn segments(elements: &[Element]) -> Vec<String> {
    // Name to (unkeyed siblings of that name, how many of them came so far).
    let mut unkeyed: HashMap<&'static str, (usize, usize)> = HashMap::new();
    for element in elements.iter().filter(|element| element.key.is_none()) {
        unkeyed.entry(name(element)).or_default().0 += 1;
    }
    elements
        .iter()
        .map(|element| {
            let name = name(element);
            if let Some(key) = &element.key {
                return format!("{name}#{key}");
            }
            let (total, seen) = unkeyed.entry(name).or_default();
            *seen += 1;
            if *total == 1 {
                name.to_owned()
            } else {
                format!("{name}[{}]", *seen - 1)
            }
        })
        .collect()
}

fn name(element: &Element) -> &'static str {
    match &element.kind {
        ElementKind::Component { component, .. } => component.name(),
        ElementKind::Leaf(draw) => draw.name(),
        ElementKind::Container { name, .. } => name,
        ElementKind::Fragment(_) => "Fragment",
    }
}

#[cfg(test)]
mod tests {
    use super::Tree;
    use crate::{Fragment, Stack, Text};

    fn paths(tree: &Tree, id: super::NodeId, out: &mut Vec<String>) {
        out.push(tree.node(id).path.to_string());
        for child in &tree.node(id).children {
            paths(tree, *child, out);
        }
    }

    #[test]
    fn paths_name_siblings_by_key_or_place() {
        let mut tree = Tree::default();
        let root = tree.add_root();
        let stack = Stack::new()
            .child(Text::new("a"))
            .child(Fragment::new().child(Text::new("b")).child(Stack::new()))
            .child(crate::Element::from(Text::new("c")).key("c"));
        tree.reconcile(root, vec![stack.into()]);
        let mut found = Vec::new();
        paths(&tree, root, &mut found);
        assert_eq!(
            found,
            [
                "root",
                "root/Stack",
                "root/Stack/Text[0]",
                "root/Stack/Text[1]",
                "root/Stack/Stack",
                "root/Stack/Text#c",
            ]
        );
    }

    #[test]
    fn a_child_of_the_same_kind_is_kept_and_another_replaced() {
        let mut tree = Tree::default();
        let root = tree.add_root();
        tree.reconcile(root, vec![Text::new("a").into()]);
        let first = tree.node(root).children[0];
        tree.reconcile(root, vec![Text::new("b").into()]);
        assert_eq!(tree.node(root).children, [first]);
        tree.reconcile(root, vec![Stack::new().into()]);
        assert_ne!(tree.node(root).children, [first]);
        assert_eq!(tree.node(root).children.len(), 1);
    }

    // A component gets its props by reference whatever their size.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn shows(_cx: &mut crate::Cx, n: &u32) -> crate::Element {
        Text::new(n.to_string()).into()
    }

    #[test]
    fn equal_props_leave_a_component_clean_and_changed_props_dirty_it() {
        let mut tree = Tree::default();
        let root = tree.add_root();
        tree.reconcile(root, vec![crate::component(shows, 1u32)]);
        let first = tree.node(root).children[0];
        assert_eq!(tree.take_dirty(), Some(first), "a new component renders");
        assert_eq!(tree.take_dirty(), None);
        tree.reconcile(root, vec![crate::component(shows, 1u32)]);
        assert!(!tree.has_dirty());
        tree.reconcile(root, vec![crate::component(shows, 2u32)]);
        assert_eq!(tree.node(root).children, [first]);
        assert_eq!(tree.take_dirty(), Some(first));
    }
}
