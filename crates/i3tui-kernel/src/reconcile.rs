//! Reconciling: making a node's children match the elements it got this
//! time, keeping each old child that can stand for a new element.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::context::type_of;
use crate::element::{AnyProps, Attrs, Element, ElementKind, Key};
use crate::instrument::{Level, Why};
use crate::layout::LayoutRef;
use crate::scroll::RowPlan;
#[cfg(test)]
use crate::testing::plant::{Fault, planted};
use crate::tree::{Node, NodeId, NodeKind, Tree};
use crate::wrappers::{Boundary, guard};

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
        if self.node(parent).scroll.is_some() {
            self.reconcile_scroll(parent, elements);
            return;
        }
        let mut flat = Vec::with_capacity(elements.len());
        flatten(elements, &mut flat);
        let mut segments = segments(&flat);
        // A wrapper's one child takes the segment the wrapper was named by.
        // A holder has no parent, its segment starts its container's path.
        let node = self.node(parent);
        if node.transparent && node.parent.is_some() && !node.segment.is_empty() && flat.len() == 1
        {
            segments[0] = node.segment.to_string();
        }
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
            #[cfg(test)]
            let candidate = candidate.filter(|id| {
                let moved = old.get(children.len()) != Some(id);
                !(moved && element.key.is_some() && planted(Fault::KeysIgnored))
            });
            let segment: Rc<str> = segment.into();
            let path: Rc<str> = if element.attrs.transparent {
                Rc::clone(&parent_path)
            } else {
                format!("{parent_path}/{segment}").into()
            };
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
        // A child added, removed or moved changes how the parent is laid out.
        let moved = children != old;
        let mut before = None;
        for id in old {
            if kept.contains(&id) {
                before = Some(id);
            } else {
                self.mark_gone(id, before);
                self.remove(id);
            }
        }
        self.node_mut(parent).children = children;
        if moved {
            self.touch(parent);
        }
    }

    /// Makes `rows` the children of scrolling container `parent`, each
    /// with its row index. Old children match by segment, so a row keeps
    /// its node however the window moves, and those no row took are
    /// removed. Children go in row order.
    /// A row that goes while `in_data` says it's still in the data only
    /// left the window, so its state is stashed for when it's back.
    pub(crate) fn reconcile_rows(
        &mut self,
        parent: NodeId,
        rows: Vec<(u64, Element, Rc<str>)>,
        in_data: &dyn Fn(&str) -> bool,
    ) {
        let old = std::mem::take(&mut self.node_mut(parent).children);
        let shown: HashSet<Rc<str>> = rows.iter().map(|(_, _, s)| Rc::clone(s)).collect();
        // Rows that share a segment (transparent ones all have `""`)
        // match in row order, each its own: one node a segment would
        // give the first row the second's node, and mount the second
        // anew on every pass.
        let mut by_segment: HashMap<Rc<str>, VecDeque<NodeId>> = HashMap::new();
        for id in &old {
            by_segment
                .entry(Rc::clone(&self.node(*id).segment))
                .or_default()
                .push_back(*id);
        }
        let parent_path = Rc::clone(&self.node(parent).path);
        let mut kept = HashSet::with_capacity(rows.len());
        let mut children = Vec::with_capacity(rows.len());
        for (row, element, segment) in rows {
            let path: Rc<str> = if element.attrs.transparent {
                Rc::clone(&parent_path)
            } else {
                format!("{parent_path}/{segment}").into()
            };
            let id = match by_segment.get_mut(&segment).and_then(VecDeque::pop_front) {
                Some(id) if self.same_type(id, &element) => {
                    kept.insert(id);
                    self.update(id, element, segment, path);
                    id
                }
                _ => self.mount(parent, element, segment, path),
            };
            self.node_mut(id).row = row;
            children.push(id);
        }
        let mut before = None;
        for id in &old {
            if kept.contains(id) {
                before = Some(*id);
            } else {
                let segment = Rc::clone(&self.node(*id).segment);
                if !shown.contains(&segment) && in_data(&segment) {
                    let plan = self.plan_row(*id);
                    self.stashing.push((parent, segment, plan));
                }
                self.mark_gone(*id, before);
                self.remove(*id);
            }
        }
        children.sort_by_key(|id| self.node(*id).row);
        let moved = children != old;
        self.node_mut(parent).children = children;
        if moved {
            self.touch(parent);
        }
    }

    /// What to keep of row `id` as it leaves its scroller's window: the
    /// components in it, and for each scrolling container in it, the
    /// stash it had and a plan for each of its own rows, so those keep
    /// their state too. Stashes are taken off their scrollers, which go
    /// with the row. Placements aren't followed.
    fn plan_row(&mut self, id: NodeId) -> RowPlan {
        let mut plan = RowPlan::default();
        let mut stack = vec![id];
        while let Some(at) = stack.pop() {
            let node = self.node(at);
            if matches!(node.kind, NodeKind::Component { .. }) {
                plan.components.push((at, Rc::clone(&node.path)));
            }
            let children = node.children.clone();
            // A scroll's rows are planned as rows of its own, under it.
            if node.scroll.is_some() && at != id {
                let path = Rc::clone(&node.path);
                let stash = self
                    .node_mut(at)
                    .scroll
                    .as_mut()
                    .and_then(|scroller| scroller.take_stash())
                    .unwrap_or_default();
                let rows = children
                    .into_iter()
                    .map(|row| (Rc::clone(&self.node(row).segment), self.plan_row(row)))
                    .collect();
                plan.inner.push((path, stash, rows));
                continue;
            }
            stack.extend(children);
        }
        plan
    }

    /// Whether node `id` is the same component, leaf type or builder as
    /// `element`. Keys were matched before this.
    fn same_type(&self, id: NodeId, element: &Element) -> bool {
        match (&self.node(id).kind, &element.kind) {
            (
                NodeKind::Component { component: a, .. },
                ElementKind::Component { component: b, .. },
            ) => a.identity() == b.identity() && a.name() == b.name() && a.same_function(&**b),
            (NodeKind::Leaf(a), ElementKind::Leaf(b)) => a.identity() == b.identity(),
            (
                NodeKind::Container { name: a },
                ElementKind::Container {
                    name: b, provides, ..
                },
            ) => {
                // A provider of another type is another provider.
                a == b && self.node(id).provides().map(type_of) == provides.as_ref().map(type_of)
            }
            // Another shared container is another placement.
            (NodeKind::Mount(a), ElementKind::Mount(b)) => a == b,
            _ => false,
        }
    }

    /// Gives a kept node its new element. A component renders again only
    /// when its props changed, or it's dirty already.
    fn update(&mut self, id: NodeId, mut element: Element, segment: Rc<str>, path: Rc<str>) {
        self.set_path(id, segment, path);
        self.set_input(id, &mut element.attrs);
        self.set_instrument(id, element.attrs.instrument);
        self.lend(id, element.attrs.lent.take());
        if !matches!(element.kind, ElementKind::Leaf(_) | ElementKind::Mount(_)) {
            self.set_scroll(id, &element.attrs);
        }
        let mut changed = false;
        let layout = match element.kind {
            ElementKind::Component { component, props } => {
                if let NodeKind::Component {
                    component: was,
                    props: old,
                } = &mut self.node_mut(id).kind
                {
                    // A component value that changed (a type with other
                    // fields, a closure) renders again like new props
                    // would. A fn pointer to another function was mounted
                    // fresh instead, in `same_type`.
                    let kept = was.same(&*component);
                    *was = component;
                    // A props `==` that panics counts as changed. The node
                    // shows the failure and renders the new props on its
                    // retry, its state kept.
                    let same = guard(|| old.eq_dyn(&*props));
                    if same != Ok(true) {
                        *old = props;
                    }
                    match same {
                        Ok(true) if kept => {}
                        Ok(_) => self.mark_dirty(id, Why::Props),
                        Err(message) => self.failures.get_mut().push((id, message)),
                    }
                }
                element.attrs.layout.unwrap_or_else(LayoutRef::stack)
            }
            ElementKind::Leaf(draw) => {
                if let NodeKind::Leaf(old) = &mut self.node_mut(id).kind {
                    let same = guard(|| old.eq_dyn(&*draw));
                    if same != Ok(true) {
                        *old = draw;
                        // New content may measure differently.
                        changed = true;
                    }
                    if let Err(message) = same {
                        self.failures.get_mut().push((id, message));
                    }
                }
                LayoutRef::stack()
            }
            ElementKind::Container {
                layout,
                provides,
                children,
                ..
            } => {
                if let Some(value) = provides {
                    self.provide(id, value);
                }
                // A boundary showing its fallback keeps it until its key
                // changes, which mounts a new one. Its parent rendering
                // again would only mount the child to fail again. A new
                // fallback is mounted in place of the one showing.
                let (showing, new_fallback) =
                    match (&mut self.node_mut(id).boundary, element.attrs.boundary) {
                        (Some(boundary), Some(fallback)) => {
                            let new = !std::ptr::fn_addr_eq(boundary.fallback, fallback);
                            boundary.fallback = fallback;
                            (boundary.showing, new)
                        }
                        _ => (false, false),
                    };
                if showing && new_fallback && !self.caught.contains(&id) {
                    self.caught.push(id);
                }
                if !showing {
                    self.reconcile(id, children);
                }
                element.attrs.layout.unwrap_or(layout)
            }
            ElementKind::Mount(_) => LayoutRef::stack(),
            // Flattened before it gets here.
            ElementKind::Fragment(_) => return,
        };
        let node = self.node_mut(id);
        // Only a component renders to retry. Anything else failed in a
        // callback with no component above, and a new element is its retry.
        if !matches!(node.kind, NodeKind::Component { .. }) && node.failed.take().is_some() {
            changed = true;
        }
        if !node.layout.same(&layout) {
            node.layout = layout;
            changed = true;
        }
        let shows = node.hidden && !element.attrs.hidden;
        if node.hidden != element.attrs.hidden {
            node.hidden = element.attrs.hidden;
            changed = true;
        }
        let same = guard(|| same_hints(&node.hints, &element.attrs.hints));
        if same != Ok(true) {
            node.hints = element.attrs.hints;
            changed = true;
        }
        if let Err(message) = same {
            self.failures.get_mut().push((id, message));
        }
        if changed {
            self.touch(id);
        }
        if shows {
            self.showed = true;
            // Hidden, it was laid out with no room. That's not where it
            // shows now, and focus mustn't think so until it's laid out.
            self.forget_layout(id);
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
        let mut attrs = element.attrs;
        let layout = attrs.layout.take();
        let (kind, layout, provides, children) = match element.kind {
            ElementKind::Component { component, props } => (
                NodeKind::Component { component, props },
                layout.unwrap_or_else(LayoutRef::stack),
                None,
                None,
            ),
            ElementKind::Leaf(draw) => (NodeKind::Leaf(draw), LayoutRef::stack(), None, None),
            ElementKind::Container {
                name,
                layout: own,
                provides,
                children,
            } => (
                NodeKind::Container { name },
                layout.unwrap_or(own),
                provides,
                Some(children),
            ),
            ElementKind::Mount(shared) => (NodeKind::Mount(shared), LayoutRef::stack(), None, None),
            ElementKind::Fragment(_) => unreachable!("fragments are flattened before mounting"),
        };
        let is_component = matches!(kind, NodeKind::Component { .. });
        let scrolls = matches!(
            kind,
            NodeKind::Component { .. } | NodeKind::Container { .. }
        );
        let placed = match kind {
            NodeKind::Mount(shared) => Some(shared),
            _ => None,
        };
        let mut node = Node::new(kind, element.key, layout, segment, path, depth);
        node.parent = Some(parent);
        node.set_input(&mut attrs);
        for (ty, _) in node.on() {
            self.heard.on(*ty, true);
        }
        if children.is_some() {
            node.boundary = attrs.boundary.map(|fallback| {
                Box::new(Boundary {
                    fallback,
                    caught: None,
                    showing: false,
                })
            });
        }
        node.hidden = attrs.hidden;
        node.instrument = attrs.instrument;
        node.level = attrs.instrument.or(self.node(parent).level);
        if let Some(level) = attrs.instrument {
            self.instr.count_override(level, true);
        }
        node.hints = std::mem::take(&mut attrs.hints);
        if provides.is_some() {
            node.ctx_mut().provides = provides;
        }
        if let Some(lent) = attrs.lent.take() {
            node.ctx_mut().lends = Some(lent);
        }
        let id = self.insert(node);
        if scrolls {
            self.set_scroll(id, &attrs);
            // A scroll in a row mounting again gets its rows' state back.
            if !self.restoring_stashes.is_empty() {
                let path = Rc::clone(&self.node(id).path);
                if let Some(stash) = self.restoring_stashes.remove(&path)
                    && let Some(scroller) = self.node_mut(id).scroll.as_mut()
                {
                    scroller.give_stash(stash);
                }
            }
        }
        if let Some(shared) = placed {
            self.place(shared, id);
        }
        // A component renders on the next frame, not now: mounting a view
        // does no rendering.
        if is_component {
            self.mark_dirty(id, Why::Props);
            // A row coming back into a window gets its state back.
            let path = Rc::clone(&self.node(id).path);
            if let Some(slots) = self.restoring.remove(&path) {
                self.restored.push((id, slots));
            }
        }
        if let Some(children) = children {
            self.reconcile(id, children);
        }
        id
    }

    /// Gives a kept node the level it now sets on itself, and its subtree
    /// the levels that follow from it.
    fn set_instrument(&mut self, id: NodeId, own: Option<Level>) {
        let old = self.node(id).instrument;
        if old == own {
            return;
        }
        if let Some(level) = old {
            self.instr.count_override(level, false);
        }
        if let Some(level) = own {
            self.instr.count_override(level, true);
        }
        self.node_mut(id).instrument = own;
        let mut stack = vec![id];
        while let Some(at) = stack.pop() {
            let above = self.node(at).parent.and_then(|p| self.node(p).level);
            let node = self.node_mut(at);
            node.level = node.instrument.or(above);
            stack.extend(node.children.iter().copied());
        }
    }

    /// Gives node `id` the callbacks and focus flags of `attrs`, keeping
    /// count of the modals.
    fn set_input(&mut self, id: NodeId, attrs: &mut Attrs) {
        let node = self.node_mut(id);
        let (was, was_overlay) = (node.modal, node.overlay.is_some());
        // Most nodes have no `.on` before or after, and count nothing.
        if node.on().is_empty() && attrs.on.is_empty() {
            node.set_input(attrs);
        } else {
            let heard = Rc::clone(&self.heard);
            let node = self.node_mut(id);
            for (ty, _) in node.on() {
                heard.on(*ty, false);
            }
            node.set_input(attrs);
            for (ty, _) in node.on() {
                heard.on(*ty, true);
            }
        }
        let node = self.node_mut(id);
        let overlay = node.overlay.is_some();
        match (was, node.modal) {
            (false, true) => self.modal_nodes.push(id),
            (true, false) => self.modal_nodes.retain(|modal| *modal != id),
            _ => {}
        }
        match (was_overlay, overlay) {
            (false, true) => self.overlay_nodes.push(id),
            (true, false) => self.overlay_nodes.retain(|o| *o != id),
            _ => {}
        }
    }

    /// Sets a kept node's segment and path, and its descendants' paths
    /// when it changed, say from `Text` to `Text[0]` when a sibling of the
    /// same name came.
    pub(crate) fn set_path(&mut self, id: NodeId, segment: Rc<str>, path: Rc<str>) {
        let node = self.node_mut(id);
        node.segment = segment;
        if node.path == path {
            return;
        }
        // Draw times so far are the old path's.
        let old = Rc::clone(&node.path);
        self.instr.flush_draws(id, &old);
        let node = self.node(id);
        let children = node.children.clone();
        for child in children {
            let child_node = self.node(child);
            let segment = Rc::clone(&child_node.segment);
            let child_path = if child_node.transparent {
                Rc::clone(&path)
            } else {
                format!("{path}/{segment}").into()
            };
            self.set_path(child, segment, child_path);
        }
        self.node_mut(id).path = path;
    }
}

/// Fragments' children in their place, in order. A fragment's hidden
/// flag and hints go to each of its children, a child's own hint of the
/// same type wins.
pub(crate) fn flatten(elements: Vec<Element>, out: &mut Vec<Element>) {
    for element in elements {
        match element.kind {
            ElementKind::Fragment(children) => {
                let attrs = element.attrs;
                let children = children.into_iter().map(|mut child| {
                    child.attrs.hidden |= attrs.hidden;
                    for hint in &attrs.hints {
                        let ty = (**hint).as_any().type_id();
                        if !child
                            .attrs
                            .hints
                            .iter()
                            .any(|own| (**own).as_any().type_id() == ty)
                        {
                            child.attrs.hints.push(Rc::clone(hint));
                        }
                    }
                    child
                });
                flatten(children.collect(), out);
            }
            _ => out.push(element),
        }
    }
}

/// Whether two hint lists hold equal hints in the same order.
fn same_hints(a: &[Rc<dyn AnyProps>], b: &[Rc<dyn AnyProps>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.eq_dyn(&**b))
}

/// Each element's path segment: `Name#key` when keyed, `Name` when it's
/// the only unkeyed sibling of its name, else `Name[i]` with `i` its
/// place among the unkeyed siblings of that name. A key repeated among
/// siblings gives `Name#key[1]`, `Name#key[2]` after the first, skipping
/// any a sibling keyed `key[1]` already has, so every path names one
/// container. A transparent element has no segment, unless it wraps
/// another and takes that one's name.
pub(crate) fn segments(elements: &[Element]) -> Vec<String> {
    // Name to (unkeyed siblings of that name, how many of them came so far).
    let mut unkeyed: HashMap<&str, (usize, usize)> = HashMap::new();
    // Each keyed segment to the next suffix to try for a repeat of it.
    let mut keyed: HashMap<String, usize> = HashMap::new();
    // Every keyed segment given out or held by a sibling. Only made once a
    // key repeats, which is rare.
    let mut taken: Option<HashSet<String>> = None;
    for element in elements.iter().filter(|element| element.key.is_none()) {
        if let Some(name) = named(element) {
            unkeyed.entry(name).or_default().0 += 1;
        }
    }
    elements
        .iter()
        .map(|element| {
            let Some(name) = named(element) else {
                return String::new();
            };
            if let Some(key) = &element.key {
                let segment = format!("{name}#{key}");
                let next = keyed.entry(segment.clone()).or_default();
                if *next == 0 {
                    *next = 1;
                    return segment;
                }
                let taken = taken.get_or_insert_with(|| keyed_segments(elements));
                loop {
                    let repeat = format!("{segment}[{next}]");
                    *next += 1;
                    if taken.insert(repeat.clone()) {
                        return repeat;
                    }
                }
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

/// The `Name#key` segment of each keyed sibling that's named.
fn keyed_segments(elements: &[Element]) -> HashSet<String> {
    elements
        .iter()
        .filter_map(|element| Some(format!("{}#{}", named(element)?, element.key.as_ref()?)))
        .collect()
}

/// The name an element is named by among its siblings. A transparent one
/// has none, unless it wraps another, see [`Element::wrapping`].
fn named(element: &Element) -> Option<&str> {
    if element.attrs.transparent {
        element.attrs.wraps.as_deref()
    } else {
        Some(name(element))
    }
}

pub(crate) fn name(element: &Element) -> &str {
    match &element.kind {
        ElementKind::Component { component, .. } => component.name(),
        ElementKind::Leaf(draw) => draw.name(),
        ElementKind::Container { name, .. } => name,
        ElementKind::Fragment(_) => "Fragment",
        ElementKind::Mount(_) => "Mount",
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
