//! Reconciling: making a node's children match the elements it got this
//! time, keeping each old child that can stand for a new element.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use ratatui_core::layout::Rect;

use crate::element::{Element, ElementKind, Key};
use crate::tree::{Layout, Node, NodeId, NodeKind, StackLayout, Tree};

impl Tree {
    /// Makes `elements` the children of `parent`. A keyed element takes
    /// the old child with its key, an unkeyed one the old unkeyed child at
    /// its place among the unkeyed, so keyed and unkeyed never match. Either
    /// is kept only for the same component, leaf type or builder, else a
    /// new node mounts. Old children nothing took are removed. Fragments
    /// flatten into `parent`'s children here.
    ///
    /// Siblings with the same key match the old ones with that key in
    /// order, extras mount fresh.
    pub(crate) fn reconcile(&mut self, parent: NodeId, elements: Vec<Element>) {
        let mut flat = Vec::with_capacity(elements.len());
        flatten(elements, &mut flat);
        let segments = segments(&flat);
        let old = std::mem::take(&mut self.node_mut(parent).children);

        // Built once per pass, so finding a child's match is a lookup.
        let mut keyed: HashMap<Key, VecDeque<NodeId>> = HashMap::new();
        let mut unkeyed = Vec::new();
        for &id in &old {
            match &self.node(id).key {
                Some(key) => {
                    keyed.entry(key.clone()).or_default().push_back(id);
                }
                None => unkeyed.push(id),
            }
        }
        let mut unkeyed = unkeyed.into_iter();

        let parent_path = Rc::clone(&self.node(parent).path);
        let mut kept = HashSet::with_capacity(flat.len());
        let mut children = Vec::with_capacity(flat.len());
        for (element, segment) in flat.into_iter().zip(segments) {
            // Taken either way: an old child of another type is removed,
            // not offered to a later sibling.
            let candidate = match &element.key {
                Some(key) => keyed.get_mut(key).and_then(VecDeque::pop_front),
                None => unkeyed.next(),
            };
            let segment: Rc<str> = segment.into();
            let path: Rc<str> = format!("{parent_path}/{segment}").into();
            let id = match candidate {
                Some(id) if self.same_type(id, &element) => {
                    kept.insert(id);
                    self.update(id, element, segment, path);
                    id
                }
                _ => self.mount(parent, element, segment, path),
            };
            children.push(id);
        }
        for id in old {
            if !kept.contains(&id) {
                self.remove(id);
            }
        }
        self.node_mut(parent).children = children;
    }

    /// Whether node `id` is the same component, leaf type or builder as
    /// `element`. Keys were matched before this.
    fn same_type(&self, id: NodeId, element: &Element) -> bool {
        match (&self.node(id).kind, &element.kind) {
            (
                NodeKind::Component { component: a, .. },
                ElementKind::Component { component: b, .. },
            ) => a.identity() == b.identity(),
            (NodeKind::Leaf(a), ElementKind::Leaf(b)) => a.identity() == b.identity(),
            (NodeKind::Container { name: a }, ElementKind::Container { name: b, .. }) => a == b,
            _ => false,
        }
    }

    /// Gives a kept node its new element. A component renders again only
    /// when its props changed, or it's dirty already.
    fn update(&mut self, id: NodeId, element: Element, segment: Rc<str>, path: Rc<str>) {
        self.set_path(id, segment, path);
        match element.kind {
            ElementKind::Component { props, .. } => {
                let NodeKind::Component { props: old, .. } = &mut self.node_mut(id).kind else {
                    return;
                };
                if !old.eq_dyn(&*props) {
                    *old = props;
                    self.mark_dirty(id);
                }
            }
            ElementKind::Leaf(draw) => {
                if let NodeKind::Leaf(old) = &mut self.node_mut(id).kind
                    && !old.eq_dyn(&*draw)
                {
                    *old = draw;
                }
            }
            ElementKind::Container {
                layout, children, ..
            } => {
                self.node_mut(id).layout = layout;
                self.reconcile(id, children);
            }
            // Flattened before it gets here.
            ElementKind::Fragment(_) => {}
        }
    }

    fn mount(
        &mut self,
        parent: NodeId,
        element: Element,
        segment: Rc<str>,
        path: Rc<str>,
    ) -> NodeId {
        let depth = self.node(parent).depth.saturating_add(1);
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
        let id = self.insert(Node {
            kind,
            key: element.key,
            children: Vec::new(),
            layout,
            rect: Rect::default(),
            dirty: false,
            segment,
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

    /// Sets a kept node's segment and path, and its descendants' paths
    /// when it changed, say from `Text` to `Text[0]` when a sibling of the
    /// same name came.
    fn set_path(&mut self, id: NodeId, segment: Rc<str>, path: Rc<str>) {
        let node = self.node_mut(id);
        node.segment = segment;
        if node.path == path {
            return;
        }
        let children = node.children.clone();
        for child in children {
            let segment = Rc::clone(&self.node(child).segment);
            let child_path = format!("{path}/{segment}").into();
            self.set_path(child, segment, child_path);
        }
        self.node_mut(id).path = path;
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
/// place among the unkeyed siblings of that name. A key repeated among
/// siblings gives `Name#key[1]`, `Name#key[2]` after the first, so every
/// path names one container.
fn segments(elements: &[Element]) -> Vec<String> {
    // Name to (unkeyed siblings of that name, how many of them came so far).
    let mut unkeyed: HashMap<&'static str, (usize, usize)> = HashMap::new();
    // How many came so far of each keyed segment.
    let mut keyed: HashMap<String, usize> = HashMap::new();
    for element in elements.iter().filter(|element| element.key.is_none()) {
        unkeyed.entry(name(element)).or_default().0 += 1;
    }
    elements
        .iter()
        .map(|element| {
            let name = name(element);
            if let Some(key) = &element.key {
                let segment = format!("{name}#{key}");
                let seen = keyed.entry(segment.clone()).or_default();
                *seen += 1;
                return if *seen == 1 {
                    segment
                } else {
                    format!("{segment}[{}]", *seen - 1)
                };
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
    use crate::tree::{NodeId, Tree};
    use crate::{Element, Fragment, Stack, Text};

    fn paths(tree: &Tree, id: NodeId, out: &mut Vec<String>) {
        out.push(tree.node(id).path.to_string());
        for child in &tree.node(id).children {
            paths(tree, *child, out);
        }
    }

    fn keyed(text: &str, key: &str) -> Element {
        Element::from(Text::new(text)).key(key)
    }

    #[test]
    fn paths_name_siblings_by_key_or_place() {
        let mut tree = Tree::default();
        let root = tree.add_root();
        let stack = Stack::new()
            .child(Text::new("a"))
            .child(Fragment::new().child(Text::new("b")).child(Stack::new()))
            .child(keyed("c", "c"));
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

    #[test]
    fn keyed_children_follow_their_keys() {
        let mut tree = Tree::default();
        let root = tree.add_root();
        tree.reconcile(root, vec![keyed("a", "a"), keyed("b", "b")]);
        let [a, b] = tree.node(root).children[..] else {
            panic!("two children");
        };
        tree.reconcile(root, vec![keyed("b", "b"), keyed("a", "a")]);
        assert_eq!(tree.node(root).children, [b, a]);
    }

    #[test]
    fn duplicate_keys_match_the_first_and_mount_the_rest() {
        let mut tree = Tree::default();
        let root = tree.add_root();
        tree.reconcile(root, vec![keyed("a", "a")]);
        let first = tree.node(root).children[0];
        tree.reconcile(root, vec![keyed("a", "a"), keyed("a", "a")]);
        let children = tree.node(root).children.clone();
        assert_eq!(children[0], first);
        assert_ne!(children[1], first);
        // Old duplicates: the first is kept, the second removed.
        tree.reconcile(root, vec![keyed("a", "a")]);
        assert_eq!(tree.node(root).children, [first]);
        assert_eq!(tree.take_removed(), [children[1]]);
    }

    #[test]
    fn duplicate_keys_match_in_order() {
        let mut tree = Tree::default();
        let root = tree.add_root();
        tree.reconcile(root, vec![keyed("a", "a"), keyed("a", "a")]);
        let before = tree.node(root).children.clone();
        tree.reconcile(root, vec![keyed("a", "a"), keyed("a", "a")]);
        assert_eq!(tree.node(root).children, before);
        assert_eq!(tree.take_removed(), [] as [NodeId; 0]);
    }

    #[test]
    fn duplicate_keys_get_their_own_paths() {
        let mut tree = Tree::default();
        let root = tree.add_root();
        tree.reconcile(
            root,
            vec![
                keyed("a", "a"),
                keyed("b", "b"),
                keyed("a", "a"),
                keyed("a", "a"),
            ],
        );
        let mut found = Vec::new();
        paths(&tree, root, &mut found);
        assert_eq!(
            found,
            [
                "root",
                "root/Text#a",
                "root/Text#b",
                "root/Text#a[1]",
                "root/Text#a[2]",
            ]
        );
    }

    #[test]
    fn a_keyed_child_never_takes_an_unkeyed_one() {
        let mut tree = Tree::default();
        let root = tree.add_root();
        tree.reconcile(root, vec![Text::new("a").into()]);
        let first = tree.node(root).children[0];
        tree.reconcile(root, vec![keyed("a", "a")]);
        assert_ne!(tree.node(root).children, [first]);
        tree.reconcile(root, vec![Text::new("a").into()]);
        assert_ne!(tree.node(root).children, [first]);
    }

    // A component gets its props by reference whatever their size.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn shows(_cx: &mut crate::Cx, n: &u32) -> Element {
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
