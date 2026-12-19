//! Where shared containers show in a view, placement by placement. See
//! docs/kernel/views.md.
//!
//! A shared container is laid out once per placement, but each of its
//! nodes keeps one rect, the last layout's. So a view's layout notes
//! here where each node of a shared container shows at each placement
//! path: the chain of placements from the view down to it, the one in
//! the view first, then the one inside that container, and so on. Room,
//! focus trails and Tab order inside shared containers read this, never
//! a node's own rect.
//!
//! A shared container counts at its first path in tree order that isn't
//! in a scrolling container's rows, else its first. A node inside it is
//! at home at the path its container counts at when it shows there,
//! else at the first path that shows it. A node with no other say goes
//! up through its home. Tab doesn't go by homes: [`Order::stops`] says
//! where it stops, the same way whichever rows are mounted.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use ratatui_core::layout::Rect;

use crate::shared::MAX_NESTING;
use crate::tree::{Node, NodeId, NodeKind, Placed, Shown, Tree};
use crate::view::Viewport;

/// A placement path in a view's [`Placing`], by its place there.
pub(crate) type PathId = u32;

/// The view's own tree, no placement at all.
pub(crate) const VIEW: PathId = 0;

/// A placement path: a placement inside the path it's in.
#[derive(Clone, Copy)]
pub(crate) struct Path {
    /// The path the placement is in.
    pub(crate) parent: PathId,
    /// The placement, a `Mount` node.
    pub(crate) mount: NodeId,
    /// The holder of the shared container it shows.
    pub(crate) holder: NodeId,
    /// The rect the container gets there.
    pub(crate) rect: Rect,
    /// Inside a scrolling container's rows, here or on a path above.
    pub(crate) in_rows: bool,
}

/// Where a node of a shared container shows at a path.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub(crate) rect: Rect,
    /// For a scrolling container's row, where it shows, see [`Node::shown`].
    pub(crate) shown: Option<Shown>,
}

/// What a view's last layout found of the shared containers in it.
pub(crate) struct Placing {
    /// The view's root, how it was arranged and the tree's change count
    /// then. `None` before the view's first layout.
    pub(crate) key: Option<Placed>,
    /// Each path that shows its container, in tree order. The first is
    /// a stand-in for [`VIEW`].
    paths: Vec<Path>,
    /// Each path by the path its placement is in and the placement.
    by_mount: HashMap<(PathId, NodeId), PathId>,
    /// Each node of a shared container that shows at a path: neither it
    /// nor anything above it in the container hidden or given no room,
    /// nothing above it failed.
    spots: HashMap<(PathId, NodeId), Spot>,
    /// What `spots` holds, in tree order.
    order: Vec<(PathId, NodeId)>,
    /// The path each shared container counts at.
    counted: HashMap<NodeId, PathId>,
    /// The path each node in `spots` is at home at.
    home: HashMap<NodeId, PathId>,
    /// Paths through placements not laid out since they mounted, so not
    /// in `paths`, found as focus looks for them. Numbered on from
    /// `paths`, gone at the next layout.
    provisional: RefCell<Vec<Path>>,
}

impl Default for Placing {
    fn default() -> Self {
        let stand_in = Path {
            parent: VIEW,
            mount: NodeId::default(),
            holder: NodeId::default(),
            rect: Rect::ZERO,
            in_rows: false,
        };
        Self {
            key: None,
            paths: vec![stand_in],
            by_mount: HashMap::new(),
            spots: HashMap::new(),
            order: Vec::new(),
            counted: HashMap::new(),
            home: HashMap::new(),
            provisional: RefCell::new(Vec::new()),
        }
    }
}

/// `n` as a path number. A view never has billions of placements.
fn id(n: usize) -> PathId {
    PathId::try_from(n).unwrap_or(PathId::MAX)
}

impl Placing {
    /// The view's root, once it's been laid out.
    fn root(&self) -> Option<NodeId> {
        self.key.map(|(root, _, _)| root)
    }

    /// Forgets what it found, keeping what it allocated.
    fn clear(&mut self) {
        self.paths.truncate(1);
        self.by_mount.clear();
        self.spots.clear();
        self.order.clear();
        self.counted.clear();
        self.home.clear();
        self.provisional.get_mut().clear();
    }

    /// Path `p`, `None` for [`VIEW`] or one it doesn't have.
    pub(crate) fn path(&self, p: PathId) -> Option<Path> {
        let at = usize::try_from(p).ok()?;
        if p == VIEW {
            return None;
        }
        match self.paths.get(at) {
            Some(path) => Some(*path),
            None => self
                .provisional
                .borrow()
                .get(at - self.paths.len())
                .copied(),
        }
    }

    /// Whether `p` goes through a placement not laid out yet.
    fn provisional(&self, p: PathId) -> bool {
        let mut at = p;
        while at != VIEW {
            if usize::try_from(at).is_ok_and(|at| at >= self.paths.len()) {
                return true;
            }
            at = self.path(at).map_or(VIEW, |path| path.parent);
        }
        false
    }

    /// The path through `mount` inside `parent`, if it shows. Only what
    /// the layout found: no provisional path.
    pub(crate) fn child(&self, parent: PathId, mount: NodeId) -> Option<PathId> {
        self.by_mount.get(&(parent, mount)).copied()
    }

    /// Where node `id` of a shared container shows at path `p`.
    pub(crate) fn spot(&self, p: PathId, id: NodeId) -> Option<Spot> {
        self.spots.get(&(p, id)).copied()
    }

    /// The path `holder`'s container counts at.
    pub(crate) fn counted(&self, holder: NodeId) -> Option<PathId> {
        self.counted.get(&holder).copied()
    }

    /// The paths the layout found, in tree order, past the view's own.
    pub(crate) fn paths(&self) -> impl Iterator<Item = (PathId, Path)> + '_ {
        self.paths
            .iter()
            .enumerate()
            .skip(1)
            .map(|(at, path)| (id(at), *path))
    }

    /// Whether `holder`'s container is on path `p`, so placing it there
    /// again would go round.
    fn on_path(&self, p: PathId, holder: NodeId) -> bool {
        let mut at = p;
        while let Some(path) = self.path(at) {
            if path.holder == holder {
                return true;
            }
            at = path.parent;
        }
        false
    }

    /// Whether path `p` is `outer` or goes through it.
    pub(crate) fn under(&self, p: PathId, outer: PathId) -> bool {
        let mut at = p;
        loop {
            if at == outer {
                return true;
            }
            match self.path(at) {
                Some(path) => at = path.parent,
                None => return false,
            }
        }
    }

    /// How many placements deep `p` is.
    fn depth(&self, p: PathId) -> u8 {
        let mut depth = 0u8;
        let mut at = p;
        while let Some(path) = self.path(at) {
            depth = depth.saturating_add(1);
            at = path.parent;
        }
        depth
    }

    /// Where each container counts, and where each node is at home.
    fn settle(&mut self) {
        // Each holder's first path, and first out of rows.
        let mut first: HashMap<NodeId, (PathId, Option<PathId>)> = HashMap::new();
        for (p, path) in self.paths() {
            let found = first.entry(path.holder).or_insert((p, None));
            if !path.in_rows && found.1.is_none() {
                found.1 = Some(p);
            }
        }
        self.counted.extend(
            first
                .into_iter()
                .map(|(holder, (first, outside))| (holder, outside.unwrap_or(first))),
        );
        for (p, id) in &self.order {
            self.home.entry(*id).or_insert(*p);
        }
        for (p, id) in &self.order {
            let holder = self.paths[*p as usize].holder;
            if self.counted.get(&holder) == Some(p) {
                self.home.insert(*id, *p);
            }
        }
    }
}

impl Tree {
    /// What the last layout of the view rooted at `root` found. A view
    /// not laid out yet has nothing placed.
    pub(crate) fn placing(&self, root: NodeId) -> &Placing {
        self.placings
            .iter()
            .find(|placing| placing.root() == Some(root))
            .unwrap_or(&self.unplaced)
    }

    /// Notes where each shared container in the view rooted at `root`
    /// shows, path by path, laying it out at each, then lays each out
    /// again where it counts. The view is laid out already. With the
    /// view laid out as last time and nothing changed since, what it
    /// found holds and each container only goes back where it counts.
    pub(crate) fn place_holders(&mut self, root: NodeId, viewport: Viewport) {
        let key = (root, self.node(root).arranged, self.changes());
        let mut placings = std::mem::take(&mut self.placings);
        // Views that went leave theirs behind, cleared here.
        placings.retain(|placing| {
            placing
                .root()
                .is_some_and(|at| at == root || self.get(at).is_some())
        });
        let at = if let Some(at) = placings.iter().position(|p| p.root() == Some(root)) {
            at
        } else {
            placings.push(Placing::default());
            placings.len() - 1
        };
        if placings[at].key != Some(key) {
            let placing = &mut placings[at];
            placing.clear();
            placing.key = Some(key);
            if !self.shared.is_empty() {
                // Each container is laid out at each of its paths here,
                // so laying one out doesn't lay out what's placed in it.
                let shallow = std::mem::replace(&mut self.shallow, true);
                self.place_view(root, placing, viewport);
                self.shallow = shallow;
                placing.settle();
            }
        }
        self.placings = placings;
        self.unplaced.provisional.get_mut().clear();
        self.put_holders_back(root, viewport);
    }

    /// Lays each shared container in the view rooted at `root` out again
    /// where it counts. Drawing lays one out at each placement, and a
    /// node's own rect, which scrolls and the test kit read, goes by
    /// where it counts.
    pub(crate) fn put_holders_back(&mut self, root: NodeId, viewport: Viewport) {
        let placings = std::mem::take(&mut self.placings);
        if let Some(placing) = placings.iter().find(|p| p.root() == Some(root)) {
            let shallow = std::mem::replace(&mut self.shallow, true);
            for (holder, p) in &placing.counted {
                if let Some(path) = placing.path(*p)
                    && self.get(*holder).is_some()
                {
                    self.layout(*holder, path.rect, viewport);
                }
            }
            self.shallow = shallow;
        }
        self.placings = placings;
    }

    /// Goes through the view rooted at `root` in tree order, into each
    /// placement that shows.
    fn place_view(&mut self, root: NodeId, placing: &mut Placing, viewport: Viewport) {
        let mut stack = vec![(root, false)];
        while let Some((id, in_rows)) = stack.pop() {
            let Some(node) = self.get(id) else {
                continue;
            };
            if node.hidden || node.failed.is_some() || self.laid_out_empty(id) {
                continue;
            }
            if matches!(node.kind, NodeKind::Mount(_)) {
                let rect = node.rect;
                self.place_at(id, rect, VIEW, in_rows, placing, viewport);
                continue;
            }
            let in_rows = in_rows || node.scroll.is_some();
            stack.extend(node.children.iter().rev().map(|child| (*child, in_rows)));
        }
    }

    /// Lays the shared container placed by `mount` out in `rect`, inside
    /// path `parent`, notes where what's in it shows, and goes on into
    /// what's placed in it.
    fn place_at(
        &mut self,
        mount: NodeId,
        rect: Rect,
        parent: PathId,
        in_rows: bool,
        placing: &mut Placing,
        viewport: Viewport,
    ) {
        let NodeKind::Mount(shared) = self.node(mount).kind else {
            return;
        };
        let Some(holder) = self.holder(shared) else {
            return;
        };
        // Placed inside itself it stops, as drawing does a few levels on.
        if rect.is_empty()
            || placing.depth(parent) >= MAX_NESTING
            || placing.on_path(parent, holder)
        {
            return;
        }
        self.layout(holder, rect, viewport);
        let p = id(placing.paths.len());
        placing.paths.push(Path {
            parent,
            mount,
            holder,
            rect,
            in_rows,
        });
        placing.by_mount.insert((parent, mount), p);
        let mut stack = vec![(holder, in_rows)];
        while let Some((id, in_rows)) = stack.pop() {
            let node = self.node(id);
            if node.hidden || node.rect.is_empty() {
                continue;
            }
            let spot = Spot {
                rect: node.rect,
                shown: node.shown,
            };
            placing.spots.insert((p, id), spot);
            placing.order.push((p, id));
            if node.failed.is_some() {
                continue;
            }
            // Laid out shallow, so this container's rects stay while one
            // placed in it is laid out.
            if matches!(node.kind, NodeKind::Mount(_)) {
                self.place_at(id, spot.rect, p, in_rows, placing, viewport);
                continue;
            }
            let in_rows = in_rows || node.scroll.is_some();
            stack.extend(node.children.iter().rev().map(|child| (*child, in_rows)));
        }
    }

    /// The path through placement `mount` inside path `parent`, when it
    /// shows its container. One not laid out since it mounted gets a
    /// provisional path, what's inside going by the rects its container
    /// has, until the next layout says.
    pub(crate) fn child_path(
        &self,
        placing: &Placing,
        parent: PathId,
        mount: NodeId,
    ) -> Option<PathId> {
        if let Some(p) = placing.child(parent, mount) {
            return Some(p);
        }
        let node = self.get(mount)?;
        let NodeKind::Mount(shared) = node.kind else {
            return None;
        };
        let holder = self.holder(shared)?;
        if node.arranged.is_some()
            || placing.on_path(parent, holder)
            || placing.depth(parent) >= MAX_NESTING
        {
            return None;
        }
        let in_rows = placing.path(parent).is_some_and(|path| path.in_rows) || self.in_rows(mount);
        let mut provisional = placing.provisional.borrow_mut();
        let base = placing.paths.len();
        let known = provisional
            .iter()
            .position(|path| path.parent == parent && path.mount == mount);
        let at = if let Some(at) = known {
            at
        } else {
            provisional.push(Path {
                parent,
                mount,
                holder,
                rect: node.rect,
                in_rows,
            });
            provisional.len() - 1
        };
        Some(id(base + at))
    }

    /// Whether `id` is in a scrolling container's rows, as far as its
    /// own tree goes.
    fn in_rows(&self, id: NodeId) -> bool {
        let mut at = self.get(id).and_then(|node| node.parent);
        while let Some(above) = at {
            let node = self.node(above);
            if node.scroll.is_some() {
                return true;
            }
            at = node.parent;
        }
        false
    }

    /// Whether node `id` at path `p` got room, its own, not what's above
    /// it. One not laid out since it mounted or showed may yet get some.
    pub(crate) fn room(&self, placing: &Placing, p: PathId, id: NodeId) -> bool {
        if p == VIEW || placing.provisional(p) {
            return !self.laid_out_empty(id);
        }
        placing.spots.contains_key(&(p, id)) || self.get(id).is_some_and(|n| n.arranged.is_none())
    }

    /// Calls `f` on `id` at path `p` and each node above it, with its
    /// path, up through `p`'s placements, until it says to stop.
    pub(crate) fn climb(
        &self,
        placing: &Placing,
        id: NodeId,
        p: PathId,
        mut f: impl FnMut(NodeId, PathId) -> bool,
    ) {
        let (mut at, mut p) = (id, p);
        // A tree going round would loop: no trail is longer than it.
        for _ in 0..=self.len() {
            let Some(node) = self.get(at) else {
                return;
            };
            if !f(at, p) {
                return;
            }
            match node.parent {
                Some(parent) => at = parent,
                None => match placing.path(p).filter(|path| path.holder == at) {
                    Some(path) => (at, p) = (path.mount, path.parent),
                    None => return,
                },
            }
        }
    }

    /// `id` and what's above it at path `p`, nearest first.
    pub(crate) fn trail_at(&self, root: NodeId, id: NodeId, p: PathId) -> Vec<NodeId> {
        let mut trail = Vec::new();
        self.climb(self.placing(root), id, p, |at, _| {
            trail.push(at);
            true
        });
        trail
    }

    /// The path the first of `trail`, a node and what's above it up to
    /// `root`, is at. `None` when it doesn't go up to `root` through
    /// placements that show.
    pub(crate) fn path_of(&self, root: NodeId, trail: &[NodeId]) -> Option<PathId> {
        if trail.last() != Some(&root) {
            return None;
        }
        let placing = self.placing(root);
        let mut p = VIEW;
        for pair in trail.windows(2).rev() {
            let (below, above) = (pair[0], pair[1]);
            if self.get(below)?.parent == Some(above) {
                continue;
            }
            if !self.places(above, below) {
                return None;
            }
            p = self.child_path(placing, p, above)?;
        }
        Some(p)
    }

    /// Where each of `trail`, a node and what's above it up to a view's
    /// root, was laid out at the placements the trail goes through.
    /// Empty when a node on it is gone.
    pub(crate) fn rects_along(&self, trail: &[NodeId]) -> Vec<Rect> {
        let Some(root) = trail.last() else {
            return Vec::new();
        };
        let placing = self.placing(*root);
        let mut rects = vec![Rect::ZERO; trail.len()];
        let mut p = VIEW;
        for at in (0..trail.len()).rev() {
            let id = trail[at];
            let Some(node) = self.get(id) else {
                return Vec::new();
            };
            if let Some(above) = trail.get(at + 1)
                && node.parent != Some(*above)
            {
                p = self.child_path(placing, p, *above).unwrap_or(VIEW);
            }
            rects[at] = match placing.spot(p, id) {
                Some(spot) if p != VIEW => spot.rect,
                _ => node.rect,
            };
        }
        rects
    }

    /// Whether `mount` is a placement of the shared container `holder`.
    pub(crate) fn places(&self, mount: NodeId, holder: NodeId) -> bool {
        matches!(
            self.get(mount).map(|node| &node.kind),
            Some(NodeKind::Mount(shared)) if self.holder(*shared) == Some(holder)
        )
    }

    /// The path `id` is at home at in the view rooted at `root`, `None`
    /// when no placement there shows it.
    pub(crate) fn home(&self, root: NodeId, id: NodeId) -> Option<PathId> {
        let top = self.top(id);
        if top == root {
            return Some(VIEW);
        }
        if !self.is_holder(top) {
            return None;
        }
        let placing = self.placing(root);
        // Placements on the way that went since the layout don't count.
        let there = |p: PathId| {
            let mut at = p;
            while let Some(path) = placing.path(at) {
                if self.get(path.mount).is_none() {
                    return false;
                }
                at = path.parent;
            }
            true
        };
        if let Some(p) = placing.home.get(&id).filter(|p| there(**p)) {
            return Some(*p);
        }
        // Mounted since the layout: at home where its container counts.
        if let Some(p) = placing.counted(top).filter(|p| there(*p)) {
            let fresh = |id: NodeId| self.get(id).is_some_and(|node| node.arranged.is_none());
            if fresh(id) {
                return Some(p);
            }
        }
        // A container placed since: through a placement in the view.
        let shared = self.holders.get(&top)?;
        self.shared[shared]
            .mounts
            .iter()
            .filter(|mount| self.top(**mount) == root)
            .find_map(|mount| self.child_path(placing, VIEW, *mount))
    }

    /// A path that shows `id` with `ancestor` above it in the view rooted
    /// at `root`: its home if that one does, else where its container
    /// counts among those, else the first of them.
    pub(crate) fn path_through(
        &self,
        root: NodeId,
        id: NodeId,
        ancestor: NodeId,
    ) -> Option<PathId> {
        let placing = self.placing(root);
        let through = |p: PathId| {
            let mut found = false;
            self.climb(placing, id, p, |at, _| {
                found = at == ancestor;
                !found
            });
            found
        };
        let home = self.home(root, id)?;
        if through(home) {
            return Some(home);
        }
        if home == VIEW {
            return None;
        }
        let holder = self.top(id);
        let mut first = None;
        let mut counted = None;
        for (p, path) in placing.paths() {
            if path.holder != holder || !through(p) {
                continue;
            }
            if counted.is_none() && !path.in_rows {
                counted = Some(p);
            }
            if first.is_none() && placing.spots.contains_key(&(p, id)) {
                first = Some(p);
            }
        }
        counted
            .filter(|p| placing.spots.contains_key(&(*p, id)))
            .or(first)
    }

    /// Whether `id` at path `p` shows in the view rooted at `root`:
    /// neither it nor anything above it hidden or given no room, nothing
    /// above it failed, all the way up to `root`.
    pub(crate) fn shown_at(&self, root: NodeId, id: NodeId, p: PathId) -> bool {
        let placing = self.placing(root);
        let (mut last, mut shown, mut lifted) = (None, true, false);
        self.climb(placing, id, p, |at, q| {
            last = Some(at);
            let node = self.node(at);
            // Above an overlay only hiding counts: a parent with no room
            // still shows it, one denied room it wanted doesn't.
            let fits = self.room(placing, q, at) || (lifted && !node.denied);
            shown = !node.hidden && fits && (at == id || node.failed.is_none());
            lifted |= node.overlay.is_some();
            shown
        });
        shown && last == Some(root)
    }

    /// Visits what shows under `id` at path `p` in the view rooted at
    /// `root`, parents first, children in order, into each placement
    /// that shows. `visit` says whether to go under a node.
    pub(crate) fn walk_shown(
        &self,
        root: NodeId,
        id: NodeId,
        p: PathId,
        mut visit: impl FnMut(NodeId, PathId, &Node) -> bool,
    ) {
        let placing = self.placing(root);
        let overlays = !self.overlay_nodes.is_empty();
        // `only`: under a node with no room, where only overlays show.
        let mut stack = vec![(id, p, false)];
        while let Some((id, p, only)) = stack.pop() {
            let Some(node) = self.get(id) else {
                continue;
            };
            if node.hidden {
                continue;
            }
            let fits = self.room(placing, p, id);
            let only = node.overlay.is_none() && (only || !fits);
            if only && (!overlays || node.denied) {
                continue;
            }
            if !only && !visit(id, p, node) {
                continue;
            }
            if node.failed.is_some() {
                continue;
            }
            if only {
                stack.extend(node.children.iter().rev().map(|child| (*child, p, true)));
                continue;
            }
            if matches!(node.kind, NodeKind::Mount(_)) {
                if let Some(q) = self.child_path(placing, p, id)
                    && let Some(path) = placing.path(q)
                {
                    stack.push((path.holder, q, false));
                }
                continue;
            }
            stack.extend(node.children.iter().rev().map(|child| (*child, p, false)));
        }
    }

    /// The focusables that are Tab stops under `id` at path `p`, `id` too,
    /// in Tab order, each with its path.
    pub(crate) fn stops(&self, root: NodeId, id: NodeId, p: PathId) -> Vec<(NodeId, PathId)> {
        let order = self.tab_order(root, id, p);
        order
            .stops(self.placing(root), None)
            .into_iter()
            .map(|(_, id, p)| (id, p))
            .collect()
    }

    /// The Tab order under `scope` at path `p` in the view rooted at
    /// `root`.
    pub(crate) fn tab_order(&self, root: NodeId, scope: NodeId, p: PathId) -> Order {
        let mut order = Order {
            pre: HashMap::new(),
            found: Vec::new(),
            last: HashMap::new(),
            scrollers: Vec::new(),
        };
        let at = Walk {
            p,
            shown: true,
            lift: true,
            depth: 0,
            row: None,
        };
        self.visit(self.placing(root), &mut order, scope, at);
        order
    }

    /// Notes `id` in `order` and goes on under it. What can't show, a
    /// hidden node, one given no room or one under a failed container,
    /// is noted but never a stop: this is the one test Tab goes by.
    fn visit(&self, placing: &Placing, order: &mut Order, id: NodeId, at: Walk) {
        let Some(node) = self.get(id) else {
            return;
        };
        let place = order.place();
        order.pre.insert((id, at.p), place);
        if node.hidden {
            return;
        }
        let room = self.room(placing, at.p, id);
        // An overlay shows where its parent has no room, see `shown_at`.
        let shown = (at.shown || (at.lift && node.overlay.is_some())) && room;
        let lift = at.lift && node.failed.is_none() && !node.denied;
        if shown && node.focusable {
            order.found.push(((place, id, at.p), at.row));
        }
        let shown = shown && node.failed.is_none();
        if matches!(node.kind, NodeKind::Mount(_)) {
            if shown
                && let Some(q) = self.child_path(placing, at.p, id)
                && let Some(path) = placing.path(q)
            {
                let inner = Walk {
                    p: q,
                    shown: true,
                    lift,
                    depth: at.depth + 1,
                    row: at.row,
                };
                self.visit(placing, order, path.holder, inner);
            }
            return;
        }
        let scrolls = node.scroll.is_some();
        // A scroll's rows keep row order, Tab mounts them in that order.
        let sequence = if scrolls { None } else { self.tab_sequence(id) };
        for child in sequence.as_deref().unwrap_or(&node.children) {
            let inner = Walk {
                shown,
                lift,
                depth: at.depth + 1,
                row: if scrolls {
                    Some((*child, at.p))
                } else {
                    at.row
                },
                ..at
            };
            self.visit(placing, order, *child, inner);
        }
        if scrolls {
            order.last.insert((id, at.p), order.place() - 1);
            order.scrollers.push(((id, at.p), at.depth));
        }
    }
}

/// Where the Tab walk is: the path, whether what's above shows, whether
/// an overlay would, how deep it is and the scrolling container's row
/// it's in.
#[derive(Clone, Copy)]
struct Walk {
    p: PathId,
    shown: bool,
    /// Nothing above is failed or denied room, so an overlay here shows
    /// even where `shown` says no.
    lift: bool,
    depth: i64,
    row: Row,
}

/// The innermost scrolling container's row a node is in, with the path
/// it's at, `None` outside any.
pub(crate) type Row = Option<(NodeId, PathId)>;

/// A Tab scope's nodes in walk order, hidden subtrees not entered, each
/// shared container at every path that shows it.
#[derive(Default)]
pub(crate) struct Order {
    /// Each node's place in the walk, at each path it's met at.
    pub(crate) pre: HashMap<(NodeId, PathId), i64>,
    /// The focusables that show, each with its place, path and row.
    found: Vec<(Stop, Row)>,
    /// The place of the last node under each scrolling container.
    pub(crate) last: HashMap<(NodeId, PathId), i64>,
    /// The scrolling containers, with their depth.
    pub(crate) scrollers: Vec<((NodeId, PathId), i64)>,
}

/// A Tab stop: its place in the walk, the focusable and its path.
pub(crate) type Stop = (i64, NodeId, PathId);

impl Order {
    /// The next place in the walk.
    fn place(&self) -> i64 {
        i64::try_from(self.pre.len()).unwrap_or(i64::MAX / 4)
    }

    /// The Tab stops in order, the one list Tab and Shift+Tab both go by.
    ///
    /// A control in a shared container is a stop once, at the first
    /// placement that shows it outside scrolling rows. With none there,
    /// it's a stop once in each row that places it, at the first
    /// placement in that row that shows it. A row mounts whole, so which
    /// placements count never depends on which rows the window holds.
    ///
    /// With `within`, a path focus is at and a placement it went in by,
    /// only the stops in that placement, those at each placement focus
    /// went in by too.
    pub(crate) fn stops(&self, placing: &Placing, within: Option<(PathId, PathId)>) -> Vec<Stop> {
        self.grouped(placing, within)
            .into_iter()
            .map(|(stop, _)| stop)
            .collect()
    }

    /// The controls `inside` says to look at that show outside rows.
    fn outside_rows(&self, inside: &dyn Fn(PathId) -> bool) -> HashSet<NodeId> {
        self.found
            .iter()
            .filter(|((_, _, p), row)| row.is_none() && inside(*p))
            .map(|((_, id, _), _)| *id)
            .collect()
    }

    /// What makes `id` at path `p` one stop in [`Order::stops`], wherever
    /// it's a stop: see [`Order::grouped`].
    pub(crate) fn group_at(&self, id: NodeId, p: PathId) -> Option<(NodeId, Row)> {
        let row = self
            .found
            .iter()
            .find(|((_, at, q), _)| *at == id && *q == p)
            .map(|(_, row)| *row)?;
        let outside = self.outside_rows(&|_| true).contains(&id);
        Some((id, row.filter(|_| !outside)))
    }

    /// [`Order::stops`], each with what makes it one: the control, and
    /// the row it's a stop in, `None` when it's a stop outside rows.
    pub(crate) fn grouped(
        &self,
        placing: &Placing,
        within: Option<(PathId, PathId)>,
    ) -> Vec<(Stop, (NodeId, Row))> {
        let mut through = Vec::new();
        if let Some((focus, outer)) = within {
            let mut at = focus;
            while let Some(path) = placing.path(at) {
                through.push(at);
                if at == outer {
                    break;
                }
                at = path.parent;
            }
        }
        let inside = |p: PathId| within.is_none_or(|(_, outer)| placing.under(p, outer));
        let outside_rows = self.outside_rows(&inside);
        let group = |id: NodeId, row: Row| (id, row.filter(|_| !outside_rows.contains(&id)));
        let mut picked: HashMap<(NodeId, Row), i64> = HashMap::new();
        for ((place, id, p), row) in &self.found {
            // A control shown outside rows isn't a stop in a row.
            if inside(*p) && (row.is_none() || !outside_rows.contains(id)) {
                picked.entry(group(*id, *row)).or_insert(*place);
            }
        }
        self.found
            .iter()
            .filter(|((place, id, p), row)| {
                picked.get(&group(*id, *row)) == Some(place) || through.contains(p)
            })
            .map(|(stop, row)| (*stop, group(stop.1, *row)))
            .collect()
    }
}
