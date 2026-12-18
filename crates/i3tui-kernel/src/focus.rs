//! Focus: which container keys go to, Tab order, scopes, and handing
//! focus on when the focused container hides or goes.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ratatui_core::layout::Position;

use crate::element::Element;
use crate::hooks::{StoreId, with_store};
use crate::kernel::{Kernel, View, ViewId, Viewport};
use crate::shared::MAX_NESTING;
#[cfg(test)]
use crate::testing::plant::{Fault, planted};
use crate::tree::{NodeId, NodeKind, Tree};

/// What [`Cx::use_focus`] gives: whether focus is here, and a way to ask
/// for it.
///
/// [`Cx::use_focus`]: crate::Cx::use_focus
#[derive(Clone, Copy)]
pub struct Focus {
    has: bool,
    store: StoreId,
    node: NodeId,
}

impl Focus {
    pub(crate) fn new(has: bool, store: StoreId, node: NodeId) -> Self {
        Self { has, store, node }
    }

    /// Whether focus is on this container or one under it in any view,
    /// as of this render. For structure, not looks: a shared container
    /// has it in every view when one view focuses it. Draw focus with
    /// [`DrawCx::focused`], which is per view.
    ///
    /// [`DrawCx::focused`]: crate::DrawCx::focused
    #[must_use]
    pub fn has(&self) -> bool {
        self.has
    }

    /// Moves focus here: to this container if it's focusable, else to
    /// the first focusable under it. Nothing happens when there's none.
    /// It takes effect before the next frame is drawn.
    pub fn request(&self) {
        let node = self.node;
        with_store(self.store, |store| store.focus_requests.push(node));
    }
}

impl Element {
    /// Makes this container focusable, so Tab and clicks can reach it.
    #[must_use]
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.attrs.focusable = focusable;
        self
    }

    /// Keeps Tab and Shift+Tab inside this container once focus is in
    /// it, for panes. A click outside still moves focus out.
    #[must_use]
    pub fn focus_scope(mut self) -> Self {
        self.attrs.focus_scope = true;
        self
    }

    /// Makes this container a modal when `modal`. While it's mounted and
    /// shown it has focus, Tab stays inside it, and keys and clicks never
    /// reach what's behind it. Closed, it gives focus back to where it was.
    #[must_use]
    pub fn modal(mut self, modal: bool) -> Self {
        self.attrs.modal = modal;
        self
    }
}

/// A scrolling container that moved to show focus handed to it, with
/// the row it wanted before and after.
pub(crate) type Scrolled = (NodeId, (u64, u64), (u64, u64));

/// A view's focus.
#[derive(Default)]
pub(crate) struct ViewFocus {
    pub(crate) node: Option<NodeId>,
    /// The focused node and its ancestors up to the view's root. Kept so
    /// focus can be handed on after the node is gone.
    pub(crate) trail: Vec<NodeId>,
    /// A container that lost focus by hiding. It gets focus back when it
    /// can take it again, unless the user moved focus since.
    pub(crate) lost: Option<NodeId>,
    /// Whether `lost` was in view when it lost focus. Given back, it's
    /// scrolled to only then: out of view it was scrolled away on purpose.
    pub(crate) lost_in_view: bool,
    /// Where focus was when `lost` got it back. If it loses it the same
    /// way again, focus goes back there, so a hide and show and back,
    /// a width crossed and crossed back say, leaves focus where it was.
    pub(crate) gave: Option<NodeId>,
    /// Scrolls that moved to show where focus was handed when `lost`
    /// lost it, each with where it wanted to be before and after. When
    /// `lost` gets focus back they go back, unless they moved since.
    pub(crate) scrolled: Vec<Scrolled>,
    /// Open modals, oldest first, each with the node that had focus
    /// before it opened.
    pub(crate) modals: Vec<(NodeId, Option<NodeId>)>,
    /// The open modal drawn on top, the last in tree order. Keys, clicks
    /// and Tab stay in it, whichever opened last.
    pub(crate) top: Option<NodeId>,
    /// Focus that moved since the last frame, to scroll into view again
    /// after each layout of the next one, as rows may change height.
    pub(crate) unrevealed: Option<NodeId>,
}

/// Where each shared container counts under the root and under
/// `inside`, see [`Tree::placements`], each worked out when first asked.
#[derive(Default)]
pub(crate) struct Picks {
    inside: Option<NodeId>,
    under_inside: OnceCell<Rc<HashMap<NodeId, NodeId>>>,
    under_root: OnceCell<Rc<HashMap<NodeId, NodeId>>>,
}

impl Picks {
    /// Picks for trails through the placements under `inside`.
    pub(crate) fn inside(inside: Option<NodeId>) -> Self {
        Self {
            inside,
            ..Self::default()
        }
    }

    /// The placement `holder` counts at under `inside`, if there's one.
    fn in_inside(&self, tree: &Tree, holder: NodeId) -> Option<NodeId> {
        let inside = self.inside?;
        let picked = self
            .under_inside
            .get_or_init(|| tree.placements_kept(inside));
        picked.get(&holder).copied()
    }

    /// The placement `holder` counts at under `root`, the view's root.
    /// What the view's last layout found does while it holds, so focus
    /// checks on a steady frame allocate nothing.
    fn in_root(&self, tree: &Tree, root: NodeId, holder: NodeId) -> Option<NodeId> {
        if let Some(counted) = tree.counted_now(root) {
            return counted
                .iter()
                .find(|(at, _)| *at == holder)
                .map(|(_, mount)| *mount);
        }
        let picked = self.under_root.get_or_init(|| tree.placements_kept(root));
        picked.get(&holder).copied()
    }
}

impl Tree {
    /// The node above `id` in the view rooted at `root`: its parent, or
    /// for a shared container's holder, the placement it counts at in
    /// the view, see [`Tree::placements`].
    /// With no `root`, only parents.
    pub(crate) fn up(&self, root: Option<NodeId>, id: NodeId) -> Option<NodeId> {
        self.up_in(root, id, &Picks::default(), None)
    }

    /// [`Tree::up`], a holder going up through the placement it counts at under
    /// `inside` when there's one.
    /// `prefer` is a placement to go up through when it places `id`: the
    /// one a focusable inside it gets room at.
    fn up_in(
        &self,
        root: Option<NodeId>,
        id: NodeId,
        picks: &Picks,
        prefer: Option<NodeId>,
    ) -> Option<NodeId> {
        let node = self.get(id)?;
        if node.parent.is_some() {
            return node.parent;
        }
        match root {
            Some(root) if root != id && self.is_holder(id) => picks
                .in_inside(self, id)
                .or_else(|| prefer.filter(|mount| self.places(*mount, id)))
                .or_else(|| picks.in_root(self, root, id)),
            _ => None,
        }
    }

    /// Whether `id` is `ancestor` or under it, in the view rooted at
    /// `root`.
    pub(crate) fn within(&self, root: NodeId, id: NodeId, ancestor: NodeId) -> bool {
        let mut found = false;
        self.up_each(Some(root), id, &Picks::default(), |at| {
            found = at == ancestor;
            !found
        });
        found
    }

    /// [`Tree::within`], a shared container going up through a placement
    /// under `ancestor` when it has one there, as focus in a modal does.
    pub(crate) fn within_through(&self, root: NodeId, id: NodeId, ancestor: NodeId) -> bool {
        let mut found = false;
        self.up_each(Some(root), id, &Picks::inside(Some(ancestor)), |at| {
            found = at == ancestor;
            !found
        });
        found
    }

    /// Goes up [`Tree::trail_picked`] without keeping it, calling `f` on
    /// each node from `id` until it says to stop. Focus checks this on
    /// every frame, so it allocates nothing.
    fn up_each(
        &self,
        root: Option<NodeId>,
        id: NodeId,
        picks: &Picks,
        mut f: impl FnMut(NodeId) -> bool,
    ) {
        let prefer = self.room_at.get(&id).copied();
        let mut at = self.get(id).map(|_| id);
        // A shared container placed inside itself would loop: no trail
        // is longer than the tree.
        for _ in 0..=self.len() {
            let Some(id) = at else {
                return;
            };
            if !f(id) {
                return;
            }
            at = self.up_in(root, id, picks, prefer);
        }
    }

    /// `id` and what's above it in the view rooted at `root`, nearest
    /// first. It ends at `root` when `id` is shown in that view.
    pub(crate) fn trail(&self, root: Option<NodeId>, id: NodeId) -> Vec<NodeId> {
        self.trail_in(root, id, None)
    }

    /// [`Tree::trail`] through the placements under `inside` where a
    /// shared container is placed there.
    pub(crate) fn trail_in(
        &self,
        root: Option<NodeId>,
        id: NodeId,
        inside: Option<NodeId>,
    ) -> Vec<NodeId> {
        self.trail_picked(root, id, &Picks::inside(inside))
    }

    /// [`Tree::trail_in`] with where shared containers count worked out
    /// once in `picks`, for many trails at a time.
    pub(crate) fn trail_picked(
        &self,
        root: Option<NodeId>,
        id: NodeId,
        picks: &Picks,
    ) -> Vec<NodeId> {
        let mut trail = Vec::new();
        let prefer = self.room_at.get(&id).copied();
        let mut at = self.get(id).map(|_| id);
        while let Some(id) = at {
            // A shared container placed inside itself would loop here.
            if trail.contains(&id) {
                break;
            }
            trail.push(id);
            at = self.up_in(root, id, picks, prefer);
        }
        trail
    }

    /// Whether `id` can take focus in the view rooted at `root`: shown
    /// there, focusable or a modal, neither it nor anything above it
    /// hidden, nothing above it failed, and its layout gave it room.
    pub(crate) fn can_focus(&self, root: NodeId, id: NodeId) -> bool {
        if !self
            .get(id)
            .is_some_and(|node| node.focusable || node.modal)
        {
            return false;
        }
        self.shown_in(root, id)
    }

    /// Whether `id`'s last layout gave it no room, which hides it. One
    /// not laid out since it mounted or showed may yet get some.
    pub(crate) fn laid_out_empty(&self, id: NodeId) -> bool {
        self.get(id)
            .is_some_and(|node| node.arranged.is_some() && node.rect.is_empty())
            && !self.room_at.contains_key(&id)
    }

    /// Whether `mount` is a placement of the shared container `holder`.
    fn places(&self, mount: NodeId, holder: NodeId) -> bool {
        matches!(
            self.get(mount).map(|node| &node.kind),
            Some(NodeKind::Mount(shared)) if self.holder(*shared) == Some(holder)
        )
    }

    /// Forgets where `id` and what's under it were laid out, so nothing
    /// takes the old rects for where they are now.
    pub(crate) fn forget_layout(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(id) = stack.pop() {
            if let Some(node) = self.get_mut(id) {
                node.arranged = None;
                stack.extend(node.children.iter().copied());
            }
        }
    }

    /// Whether `id` is shown in the view rooted at `root`: neither it nor
    /// anything above it hidden, nothing above it failed, and its layout
    /// gave it room.
    fn shown_in(&self, root: NodeId, id: NodeId) -> bool {
        if self.laid_out_empty(id) {
            return false;
        }
        let (mut last, mut shown) = (None, true);
        self.up_each(Some(root), id, &Picks::default(), |at| {
            last = Some(at);
            let node = self.node(at);
            shown = !node.hidden && (at == id || node.failed.is_none());
            shown
        });
        shown && last == Some(root)
    }

    /// Whether `trail`, kept from when focus moved, still leads up to
    /// `root` the same way: each node there and under the next, nothing
    /// on it hidden or given no room, nothing above its first failed.
    /// A placement focus went in by can hide or go while another still
    /// shows the node.
    fn trail_holds(&self, root: NodeId, trail: &[NodeId]) -> bool {
        if trail.last() != Some(&root) {
            return false;
        }
        // Inside a shared container laid out where it counts, what's above
        // a focusable that gets room only at another placement has none.
        let laid_out_elsewhere = if trail
            .first()
            .is_some_and(|id| self.room_at.contains_key(id))
        {
            trail.iter().position(|id| self.is_holder(*id)).unwrap_or(0)
        } else {
            0
        };
        trail.iter().enumerate().all(|(at, id)| {
            let Some(node) = self.get(*id) else {
                return false;
            };
            let empty = at >= laid_out_elsewhere && self.laid_out_empty(*id);
            if node.hidden || empty || (at > 0 && node.failed.is_some()) {
                return false;
            }
            let Some(next) = trail.get(at + 1) else {
                return true;
            };
            match node.parent {
                Some(parent) => parent == *next,
                None => matches!(
                    self.get(*next).map(|next| &next.kind),
                    Some(NodeKind::Mount(shared)) if self.holder(*shared) == Some(*id)
                ),
            }
        })
    }

    /// Where focus goes when something above `id` failed: the topmost
    /// failed container above it, if that one is shown. Keys then reach
    /// the failed container and what's above it, never what's inside.
    fn failed_above(&self, root: NodeId, id: NodeId) -> Option<NodeId> {
        let trail = self.trail(Some(root), id);
        trail
            .iter()
            .skip(1)
            .rev()
            .find(|at| self.get(**at).is_some_and(|node| node.failed.is_some()))
            .copied()
            .filter(|at| self.shown_in(root, *at))
    }

    /// Whether failed container `id` may keep focus it was handed.
    fn holds_failed(&self, root: NodeId, id: NodeId) -> bool {
        self.get(id).is_some_and(|node| node.failed.is_some()) && self.shown_in(root, id)
    }

    /// The focusables under `id`, `id` too, in Tab order. Hidden
    /// subtrees, and those a layout gave no room, are skipped, and a
    /// shared container counts once, at the placement it counts at.
    pub(crate) fn focusables(&self, id: NodeId) -> Vec<NodeId> {
        let mut found = Vec::new();
        self.walk(id, |id, node| {
            if node.hidden || self.laid_out_empty(id) {
                return false;
            }
            // One with no room where its shared container counts is a
            // stop at the placement that gives it room.
            if node.focusable && !self.room_at.contains_key(&id) {
                found.push(id);
            }
            if let Some(there) = self.room_by_mount.get(&id) {
                found.extend(there.iter().filter(|id| self.get(**id).is_some()));
            }
            // A failed container's children aren't shown.
            node.failed.is_none()
        });
        found
    }

    /// Puts the shown modals under `root` in `found`, in tree order. One
    /// its layout gave no room is hidden. Focus asks on every frame, so
    /// with one modal or none it allocates nothing.
    fn modals(&self, root: NodeId, found: &mut Vec<NodeId>) {
        found.clear();
        let shown = |id: NodeId| {
            // As a walk down from `root` would find it: nothing on the
            // way hidden or given no room, nothing above it failed.
            let (mut last, mut shown) = (None, true);
            self.up_each(Some(root), id, &Picks::default(), |at| {
                last = Some(at);
                let node = self.node(at);
                shown =
                    !node.hidden && !self.laid_out_empty(at) && (at == id || node.failed.is_none());
                shown
            });
            shown && last == Some(root)
        };
        found.extend(self.modal_nodes.iter().copied().filter(|id| shown(*id)));
        if found.len() < 2 {
            return;
        }
        // Several: their order is the tree's, kept while the view is
        // laid out the same and nothing changed.
        found.clear();
        let key = (root, self.node(root).arranged, self.changes());
        let mut kept = self.modals_kept.borrow_mut();
        if let Some((_, order)) = kept.iter().find(|(was, _)| *was == key) {
            found.extend_from_slice(order);
            return;
        }
        self.walk(root, |id, node| {
            if node.hidden || self.laid_out_empty(id) {
                return false;
            }
            if node.modal {
                found.push(id);
            }
            node.failed.is_none()
        });
        kept.retain(|((at, _, _), _)| *at != root && self.get(*at).is_some());
        kept.push((key, found.clone()));
    }

    /// What's under `(x, y)`, deepest first up to `id`, later siblings
    /// tried first as they're drawn on top. A placement lays its shared
    /// container out again in its own rect before looking inside, so a
    /// click lands in the placement it's on. `nesting` counts the
    /// placements it's inside.
    pub(crate) fn hit(
        &mut self,
        id: NodeId,
        x: u16,
        y: u16,
        viewport: Viewport,
        nesting: u8,
    ) -> Option<Vec<NodeId>> {
        let node = self.get(id)?;
        // A row cut by a scroll is laid out at its own origin, so the
        // point is moved there.
        let (x, y) = match node.shown {
            Some(shown) if !shown.on.contains(Position { x, y }) => return None,
            Some(shown) => (
                (x - shown.on.x).saturating_add(shown.from.0),
                (y - shown.on.y).saturating_add(shown.from.1),
            ),
            None => (x, y),
        };
        if node.hidden || !node.rect.contains(Position { x, y }) {
            return None;
        }
        let mut trail = match node.kind {
            // A failed container's children aren't shown, it's hit itself.
            _ if node.failed.is_some() => None,
            NodeKind::Mount(shared) => {
                let rect = node.rect;
                self.holder(shared)
                    .filter(|_| nesting < MAX_NESTING)
                    .and_then(|holder| {
                        self.layout(holder, rect, viewport);
                        self.hit(holder, x, y, viewport, nesting + 1)
                    })
            }
            _ => node
                .children
                .clone()
                .into_iter()
                .rev()
                .find_map(|child| self.hit(child, x, y, viewport, nesting)),
        }
        .unwrap_or_default();
        trail.push(id);
        Some(trail)
    }

    /// Where focus goes when the focused node, whose ancestors up to the
    /// root are `trail` (nearest first), can't keep it. The search starts
    /// from the topmost of them that's gone or hidden: the previous
    /// focusable shown among its siblings' subtrees, else the next, else
    /// the same a level up. `gone` holds, for a node reconciling removed,
    /// the sibling kept just before it.
    fn hand_off(
        &self,
        root: NodeId,
        trail: &[NodeId],
        gone: &HashMap<NodeId, Option<NodeId>>,
    ) -> Option<NodeId> {
        let lost = trail
            .iter()
            .rev()
            .position(|id| self.get(*id).is_none_or(|node| node.hidden))
            .map_or(0, |from_top| trail.len() - 1 - from_top);
        let mut from = *trail.get(lost)?;
        let mut at = lost + 1;
        let mut parent = *trail.get(at)?;
        loop {
            let siblings = &self.get(parent)?.children;
            let (before, after) = if let Some(at) = siblings.iter().position(|id| *id == from) {
                (&siblings[..at], &siblings[at + 1..])
            } else {
                // Gone: its place is just after the sibling kept before it.
                let at = gone
                    .get(&from)
                    .copied()
                    .flatten()
                    .and_then(|kept| siblings.iter().position(|id| *id == kept))
                    .map_or(0, |at| at + 1);
                siblings.split_at(at)
            };
            // Only one the view shows: inside a shared container that no
            // placement shows, rects another placement gave are left.
            let shown = |id: &NodeId| self.can_focus(root, *id);
            let found = before
                .iter()
                .rev()
                .find_map(|id| self.focusables(*id).into_iter().rev().find(shown))
                .or_else(|| {
                    after
                        .iter()
                        .find_map(|id| self.focusables(*id).into_iter().find(shown))
                });
            if found.is_some() {
                return found;
            }
            if self.can_focus(root, parent) {
                return Some(parent);
            }
            from = parent;
            // Up the way focus came, through the placement it went in by,
            // which may be inside a modal another placement isn't.
            at += 1;
            parent = match trail.get(at) {
                Some(next) if self.get(*next).is_some() => *next,
                _ => self.up(Some(root), parent)?,
            };
        }
    }
}

impl Kernel {
    /// The focused container's path in `view`.
    pub(crate) fn focused(&self, view: ViewId) -> Option<&str> {
        let node = self.views.get(view)?.focus.node?;
        self.tree.get(node).map(|node| &*node.path)
    }

    /// Where a key starts in `view`: the focused container, or with none,
    /// the top of the user's tree.
    pub(crate) fn key_target(&self, view: ViewId) -> Option<NodeId> {
        let view = self.views.get(view)?;
        if let Some(node) = view.focus.node {
            return Some(node);
        }
        Some(self.tree.user_root(view.root))
    }

    /// The open modal drawn on top in `view`, what keys, clicks and Tab
    /// stay in.
    pub(crate) fn top_modal(&self, view: ViewId) -> Option<NodeId> {
        self.views
            .get(view)
            .and_then(|view| self.top_modal_of(view))
    }

    fn top_modal_of(&self, view: &View) -> Option<NodeId> {
        if let Some(top) = view.focus.top.filter(|top| self.tree.get(*top).is_some()) {
            return Some(top);
        }
        view.focus
            .modals
            .iter()
            .rev()
            .map(|(modal, _)| *modal)
            .find(|modal| self.tree.get(*modal).is_some())
    }

    /// Where Tab moves in `view`: the innermost focus scope around the
    /// focus, else its root. A shown modal wins over any scope outside it,
    /// so Tab goes into a modal even before focus is there.
    pub(crate) fn scope(&self, view: ViewId) -> NodeId {
        let view = &self.views[view];
        let root = view.root;
        let scope = view
            .focus
            .trail
            .iter()
            .copied()
            .find(|id| self.tree.get(*id).is_some_and(|node| node.focus_scope));
        match (self.top_modal_of(view), scope) {
            (Some(modal), Some(scope)) if self.tree.within(root, scope, modal) => scope,
            (Some(modal), _) => modal,
            #[cfg(test)]
            (None, _) if planted(Fault::ScopeLeaks) => view.root,
            (None, scope) => scope.unwrap_or(view.root),
        }
    }

    /// Moves focus to the next focusable in the scope, or the previous
    /// when not `forward`, wrapping round.
    ///
    /// Rows of a scrolling container that aren't mounted count too: when
    /// one comes before the next focusable, it's mounted and scrolled to,
    /// and the walk goes on from there, so Tab reaches every row in order.
    pub(crate) fn tab(&mut self, view: ViewId, forward: bool) {
        #[cfg(test)]
        let forward = forward || planted(Fault::BackTabForward);
        // The rows each scrolling container mounted this Tab, so rows
        // passed over and unmounted again aren't tried twice. Each round
        // mounts a row not tried before, so it ends.
        let mut past: HashMap<NodeId, crate::scroll::Tried> = HashMap::new();
        // A shared container placed in the scope and outside it too is
        // reached through its placement in the scope, so Tab stays in.
        let within = Some(self.scope(view)).filter(|scope| *scope != self.views[view].root);
        // Tab goes by where things are now: what has no room is skipped,
        // and a list just mounted has rows to look in.
        self.lay_out(view);
        // Rows mounted before the press with nothing to focus are no gap
        // to fill when a later mount scrolls them out of the window. One
        // with something to focus still counts, it may be where Tab lands.
        let scope = self.scope(view);
        let root = self.views[view].root;
        // What holds a stop of the Tab order, through the placements
        // shared containers count at.
        // Where shared containers count is worked out once for all the
        // trails, not a walk of the tree for each.
        let picks = Picks::inside(Some(scope));
        let holding: HashSet<NodeId> = self
            .tree
            .focusables(scope)
            .into_iter()
            .flat_map(|id| self.tree.trail_picked(Some(root), id, &picks))
            .collect();
        let mut empty = Vec::new();
        self.tree.walk(scope, |id, node| {
            if node.scroll.is_some() {
                for child in &node.children {
                    if !holding.contains(child) {
                        let row = self.tree.node(*child).row;
                        empty.push((id, row..row + 1));
                    }
                }
            }
            !node.hidden
        });
        for (id, rows) in empty {
            past.entry(id).or_default().ranges.push(rows);
        }
        loop {
            // Inside a shared container focus went into elsewhere, Tab
            // goes through its focusables first, then on from where it
            // went in.
            let inside = self.tab_inside(view, forward);
            let next = match &inside {
                Some(trail) => trail.first().copied(),
                None => self.next_focusable(view, forward),
            };
            let from = match (&inside, self.entered_by(view)) {
                (None, Some((_, mount))) => Some(mount),
                _ => self.views[view].focus.node,
            };
            let scope = self.scope(view);
            if let Some((scroller, row)) = self.unmounted_between(from, next, scope, forward, &past)
            {
                // A row the window leaves out, one with no height, is
                // passed over like a row with nothing to focus.
                let was = self.tree.scroll_mark(scroller);
                self.mount_row(scroller, row);
                self.lay_out(view);
                let tried = past.entry(scroller).or_default();
                tried.was = tried.was.or(was);
                tried.mounts += 1;
                // The row itself too, in case the window left it out.
                tried.ranges.push(row..row + 1);
                tried.ranges.extend(self.tree.window_of(scroller));
                continue;
            }
            match (inside, next) {
                (Some(trail), _) => self.set_focus_along(view, trail),
                (None, Some(next)) => self.set_focus_in(view, Some(next), true, within),
                (None, None) => {}
            }
            self.unscroll_searched(view, past);
            // Tab may land where focus is, scrolled out of view since, or
            // have nowhere to go, as in a modal with nothing to focus.
            self.reveal_focus(view);
            return;
        }
    }

    /// Puts each list Tab scrolled to look through back where it was,
    /// unless focus is in it now. Only what's around the new focus
    /// scrolls, the rest stays where the user left it.
    fn unscroll_searched(&mut self, view: ViewId, past: HashMap<NodeId, crate::scroll::Tried>) {
        let trail = &self.views[view].focus.trail;
        let searched: Vec<_> = past
            .into_iter()
            .filter(|(id, _)| !trail.contains(id))
            .filter_map(|(id, tried)| Some((id, tried.was?)))
            .collect();
        if searched.is_empty() {
            return;
        }
        for (id, mark) in searched {
            // A list inside one put back already may be unmounted now.
            if self.tree.get(id).is_none() {
                continue;
            }
            self.tree.scroll_reset(id, mark);
            self.note_kept();
            self.tree.window(id);
            self.drop_removed();
        }
        self.render();
        self.lay_out(view);
    }

    /// The placement focus went into its shared container by, when the
    /// container now counts at another one in the scope: a row mounted
    /// since put an earlier placement in the Tab order. Tab goes on from
    /// where focus is, not from where the container counts.
    fn entered_by(&self, view: ViewId) -> Option<(NodeId, NodeId)> {
        let focus = &self.views[view].focus;
        let node = focus.node?;
        // A control with no room where its shared container counts is a
        // stop at the placement that gives it room. That placement isn't
        // one focus went in by, but a container placed around it may be.
        let room = self.tree.room_at.get(&node);
        let picked = self.tree.placements_kept(self.scope(view));
        let mut entered = None;
        for (at, id) in focus.trail.iter().enumerate() {
            if !self.tree.is_holder(*id) {
                continue;
            }
            if let Some(mount) = focus.trail.get(at + 1)
                && room != Some(mount)
                && picked.get(id).is_some_and(|counted| counted != mount)
            {
                entered = Some((*id, *mount));
            }
        }
        entered
    }

    /// The trail to where Tab goes, `forward` or back, when focus is in a
    /// shared container it went into by a placement other than the one
    /// the container counts at. Each shared container on focus's trail,
    /// innermost first, gets a turn: its next focusable after where focus
    /// sits in it, reached by the same placements focus is in by. `None`
    /// when Tab leaves the outermost one.
    fn tab_inside(&self, view: ViewId, forward: bool) -> Option<Vec<NodeId>> {
        let (outer, _) = self.entered_by(view)?;
        #[cfg(test)]
        if planted(Fault::SharedLeftEarly) {
            return None;
        }
        let focus = &self.views[view].focus;
        let old = &focus.trail;
        let top = old.iter().position(|id| *id == outer)?;
        let mut from = focus.node?;
        let mut left = None;
        // A control with no room where its shared container counts is a
        // stop of the container around the placement that gives it room,
        // so the turn starts there.
        let room = self
            .tree
            .room_at
            .get(&from)
            .and_then(|room| old.iter().position(|id| id == room));
        for (at, holder) in old[..=top].iter().enumerate() {
            if !self.tree.is_holder(*holder) || room.is_some_and(|room| at < room) {
                continue;
            }
            if let Some(next) = self.next_in(*holder, from, left, forward) {
                let mut trail = self.tree.trail_in(Some(*holder), next, Some(*holder));
                if trail.last() != Some(holder) {
                    return None;
                }
                trail.extend_from_slice(&old[at + 1..]);
                return Some(trail);
            }
            #[cfg(test)]
            if planted(Fault::SharedOneLevel) {
                return None;
            }
            from = *old.get(at + 1)?;
            left = Some(*holder);
        }
        None
    }

    /// The focusable in shared container `holder` after `from`, or before
    /// it, without wrapping. `from` is a node in it, or the placement of
    /// `left`, a container inside it Tab just went through, whose
    /// focusables don't count again when that's where it counts.
    fn next_in(
        &self,
        holder: NodeId,
        from: NodeId,
        left: Option<NodeId>,
        forward: bool,
    ) -> Option<NodeId> {
        let places = self.tab_places(holder);
        let left = left.filter(|left| self.tree.placements_kept(holder).get(left) == Some(&from));
        // Out of `left` where it counts, Tab goes on from `left` itself.
        // The stops its placement gives room to come before what's in it,
        // and aren't passed yet going back.
        let at = match left.and_then(|left| places.get(&left)) {
            Some(at) => *at,
            None => *places.get(&from)?,
        };
        let done = left
            .map(|left| self.tree.focusables(left))
            .unwrap_or_default();
        let mut stops = self
            .tree
            .focusables(holder)
            .into_iter()
            .filter(|id| *id != from && !done.contains(id))
            .filter_map(|id| Some((*places.get(&id)?, id)));
        let found = if forward {
            stops.find(|(place, _)| *place > at)
        } else {
            stops.rfind(|(place, _)| *place < at)
        };
        found.map(|(_, id)| id)
    }

    /// The next focusable in the mounted Tab order of `view`'s scope.
    fn next_focusable(&self, view: ViewId, forward: bool) -> Option<NodeId> {
        let scope = self.scope(view);
        let order = self.tree.focusables(scope);
        if order.is_empty() {
            return None;
        }
        let entered = self.entered_by(view);
        #[cfg(test)]
        let entered = entered.filter(|_| !planted(Fault::SharedLeftByCounted));
        if let Some((_, mount)) = entered {
            // Out of a shared container focus went into elsewhere: on
            // from the placement it went in by.
            let node = self.views[view].focus.node;
            if let Some(next) = self.next_from(scope, &order, mount, forward, node) {
                return Some(next);
            }
        }
        let at = self.views[view]
            .focus
            .node
            .and_then(|node| order.iter().position(|id| *id == node));
        let last = order.len() - 1;
        let next = match (at, forward) {
            (None, true) => 0,
            (None, false) => last,
            (Some(at), true) => {
                if at == last {
                    0
                } else {
                    at + 1
                }
            }
            (Some(at), false) => at.checked_sub(1).unwrap_or(last),
        };
        #[cfg(test)]
        let next = if at == Some(last) && forward && last > 1 && planted(Fault::TabRepeats) {
            1
        } else {
            next
        };
        #[cfg(test)]
        let next = if at.is_none() && forward && planted(Fault::FirstTabSkips) {
            last.min(1)
        } else {
            next
        };
        Some(order[next])
    }

    /// The stop after placement `mount` in `order`, or before it, wrapping
    /// round, the focused node left out as it sits at `mount`.
    fn next_from(
        &self,
        scope: NodeId,
        order: &[NodeId],
        mount: NodeId,
        forward: bool,
        focused: Option<NodeId>,
    ) -> Option<NodeId> {
        let places = self.tab_places(scope);
        let at = *places.get(&mount)?;
        let stops: Vec<(i64, NodeId)> = order
            .iter()
            .filter(|id| Some(**id) != focused)
            .filter_map(|id| Some((*places.get(id)?, *id)))
            .collect();
        let found = if forward {
            stops
                .iter()
                .find(|(place, _)| *place > at)
                .or_else(|| stops.first())
        } else {
            stops
                .iter()
                .rev()
                .find(|(place, _)| *place < at)
                .or_else(|| stops.last())
        };
        found.map(|(_, id)| *id)
    }

    /// Focuses `node` in `view`. Components that read focus with
    /// [`Focus::has`] and whose answer changed render again. A move
    /// `by_user` forgets the container waiting to get focus back.
    pub(crate) fn set_focus(&mut self, view: ViewId, node: Option<NodeId>, by_user: bool) {
        self.set_focus_in(view, node, by_user, None);
    }

    /// [`Kernel::set_focus`], where focus in a shared container is
    /// reached through its placement under `inside`, else under the open
    /// modal, else its first in the view.
    pub(crate) fn set_focus_in(
        &mut self,
        view: ViewId,
        node: Option<NodeId>,
        by_user: bool,
        inside: Option<NodeId>,
    ) {
        self.move_focus(view, node, by_user, inside, true);
    }

    /// Focuses the node `trail` starts with, going up by `trail`: the
    /// placements a click went through, all the way up.
    pub(crate) fn set_focus_along(&mut self, view: ViewId, trail: Vec<NodeId>) {
        let node = trail.first().copied();
        self.move_focus_along(view, node, true, Some(trail), None, true);
    }

    /// [`Kernel::set_focus_in`], scrolling to show `node` when `reveal`.
    fn move_focus(
        &mut self,
        view: ViewId,
        node: Option<NodeId>,
        by_user: bool,
        inside: Option<NodeId>,
        reveal: bool,
    ) {
        self.move_focus_along(view, node, by_user, None, inside, reveal);
    }

    /// [`Kernel::move_focus`], going up by `along` when given.
    fn move_focus_along(
        &mut self,
        view: ViewId,
        node: Option<NodeId>,
        by_user: bool,
        along: Option<Vec<NodeId>>,
        inside: Option<NodeId>,
        reveal: bool,
    ) {
        let Some(root) = self.views.get(view).map(|view| view.root) else {
            return;
        };
        let inside = inside.or_else(|| self.top_modal(view));
        let trail = along.unwrap_or_else(|| {
            node.map(|node| self.tree.trail_in(Some(root), node, inside))
                .unwrap_or_default()
        });
        let focus = &mut self.views[view].focus;
        if by_user {
            focus.lost = None;
            focus.scrolled.clear();
        }
        // The same node through another placement is a move too: a modal
        // that opens round a shared container focus is in already.
        if focus.node == node && focus.trail == trail {
            return;
        }
        focus.node = node;
        focus.unrevealed = None;
        focus.gave = None;
        let old = std::mem::replace(&mut focus.trail, trail);
        // Focus never sits on something you can't see. Where a node not
        // laid out yet goes, the next layout says.
        if let Some(node) = node.filter(|_| reveal) {
            if self
                .tree
                .get(node)
                .is_some_and(|node| node.arranged.is_none())
            {
                self.views[view].focus.unrevealed = Some(node);
            } else {
                self.reveal_focus(view);
                // Rows may change height before the frame is drawn, so
                // it's shown again after each layout. Moved by the kernel,
                // it's in a render whose layout hasn't run. Moved by the
                // user, a row the scroll brought into view may draw a
                // failure in place of its leaves, and an outer scroll went
                // by where the inner one had it before.
                self.views[view].focus.unrevealed = Some(node);
            }
        }
        let new = &self.views[view].focus.trail;
        let changed: Vec<NodeId> = old
            .iter()
            .filter(|id| !new.contains(id))
            .chain(new.iter().filter(|id| !old.contains(id)))
            .copied()
            .filter(|id| self.tree.get(*id).is_some_and(|node| node.watches_focus))
            .collect();
        for id in changed {
            self.tree.mark_dirty(id, crate::Why::Context);
        }
        self.share_focus();
    }

    /// Scrolls focus that moved since the last frame into view again, now
    /// `view` is laid out.
    pub(crate) fn reveal_late(&mut self, view: ViewId) {
        let Some(focus) = self.views.get_mut(view).map(|view| &mut view.focus) else {
            return;
        };
        if let Some(node) = focus.unrevealed
            && focus.node == Some(node)
        {
            // Focus handed on from what hid, or given back to it: what
            // this scrolled goes back with the rest when focus goes back.
            let handed = focus.lost.is_some() || focus.gave.is_some();
            let before = self.scroll_wants(&self.views[view].focus.trail);
            self.reveal_focus(view);
            if handed {
                self.note_scrolled(view, before);
            }
        }
    }

    /// Where each scrolling container on `trail` wants to be.
    fn scroll_wants(&self, trail: &[NodeId]) -> Vec<(NodeId, (u64, u64))> {
        trail
            .iter()
            .filter_map(|id| Some((*id, self.tree.scroll_want(*id)?)))
            .collect()
    }

    /// Adds the scrolls that moved since `before` to those that go back
    /// when focus goes back.
    fn note_scrolled(&mut self, view: ViewId, before: Vec<(NodeId, (u64, u64))>) {
        for (id, was) in before {
            let Some(now) = self.tree.scroll_want(id).filter(|now| *now != was) else {
                continue;
            };
            let scrolled = &mut self.views[view].focus.scrolled;
            match scrolled.iter_mut().find(|(at, ..)| *at == id) {
                Some((_, _, after)) => *after = now,
                None => scrolled.push((id, was, now)),
            }
        }
    }

    /// Scrolls what `view`'s focus is in to show it, through the
    /// placement it was reached by when it's in a shared container.
    fn reveal_focus(&mut self, view: ViewId) {
        let trail = self.views[view].focus.trail.clone();
        self.tree.reveal(&trail);
    }

    /// Tells [`Focus::has`] what every view's focus trail holds now.
    pub(crate) fn share_focus(&mut self) {
        let chain: Vec<NodeId> = self
            .views
            .values()
            .flat_map(|view| view.focus.trail.iter().copied())
            .collect();
        with_store(self.store, |store| store.focus_chain = chain);
    }

    /// Applies focus requests in the order they came.
    pub(crate) fn take_focus_requests(&mut self) {
        let requests = with_store(self.store, |store| {
            std::mem::take(&mut store.focus_requests)
        })
        .unwrap_or_default();
        for node in requests {
            // A shared container may be shown in several views. A request
            // from it moves focus only in the view whose event is being
            // handled, and in views whose focus is in it already, never
            // in a view that didn't ask.
            let holder = self
                .tree
                .trail(None, node)
                .last()
                .copied()
                .filter(|top| self.tree.is_holder(*top));
            for (view, root) in self.views_showing(node) {
                if let Some(holder) = holder
                    && self.input_view != Some(view)
                    && !self.views[view].focus.trail.contains(&holder)
                {
                    continue;
                }
                // Nothing behind an open modal takes focus from it.
                if self
                    .top_modal(view)
                    .is_some_and(|modal| !self.tree.within(root, node, modal))
                {
                    continue;
                }
                // Only what can take focus now. A request for a hidden
                // container is dropped, not kept for when it shows.
                let target = self
                    .tree
                    .focusables(node)
                    .into_iter()
                    .find(|target| self.tree.can_focus(root, *target));
                if let Some(target) = target {
                    self.set_focus(view, Some(target), true);
                }
            }
        }
    }

    /// The views `node` is shown in, with their roots.
    fn views_showing(&self, node: NodeId) -> Vec<(ViewId, NodeId)> {
        self.views
            .iter()
            .map(|(id, view)| (id, view.root))
            .filter(|(_, root)| self.tree.trail(Some(*root), node).last() == Some(root))
            .collect()
    }

    /// Settles focus after a render: modals that opened or closed, then
    /// requests, then a container
    /// that lost focus by hiding gets it back if it can, then focus that
    /// went or hid is handed on.
    pub(crate) fn settle_focus(&mut self) {
        // A list kept from frame to frame, so a frame needn't allocate.
        let mut views = std::mem::take(&mut self.view_ids);
        views.clear();
        views.extend(self.views.keys());
        // Modals first, so one that opens remembers the focus from before
        // this render, and a request from inside it wins over its own
        // first focusable.
        for view in &views {
            self.sync_modals(*view);
        }
        self.take_focus_requests();
        let gone = self.tree.take_gone();
        for view in views.iter().copied() {
            let root = self.views[view].root;
            let top = self.top_modal(view);
            let focus = &self.views[view].focus;
            if let Some(lost) = focus.lost {
                if self.tree.get(lost).is_none() {
                    self.views[view].focus.lost = None;
                } else if self.tree.can_focus(root, lost)
                    && top.is_none_or(|modal| self.tree.within_through(root, lost, modal))
                {
                    let from = self.views[view].focus.node;
                    // The scrolls that showed where focus was handed go
                    // back, and go the other way again if focus goes back
                    // there.
                    let scrolled = std::mem::take(&mut self.views[view].focus.scrolled);
                    let scrolled = self.scroll_back(scrolled);
                    // Back where it was, scrolled to if it was in view
                    // and isn't now. Shown in part, it's left as it is.
                    let trail = self.tree.trail_in(Some(root), lost, top);
                    let reveal =
                        self.views[view].focus.lost_in_view && !self.tree.trail_in_view(&trail);
                    let before = self.scroll_wants(&trail);
                    self.move_focus(view, Some(lost), false, None, reveal);
                    self.views[view].focus.lost = None;
                    self.views[view].focus.gave = from;
                    self.views[view].focus.scrolled = scrolled;
                    // What showing it scrolled goes back too.
                    self.note_scrolled(view, before);
                }
            }
            let focus = &self.views[view].focus;
            let Some(node) = focus.node else {
                continue;
            };
            if self.tree.can_focus(root, node) || self.tree.holds_failed(root, node) {
                // Still shown, but maybe not the way focus went in. Keys
                // go up the trail, so it goes by where it's shown now.
                if !self.tree.trail_holds(root, &focus.trail) {
                    self.move_focus(view, Some(node), false, None, true);
                }
                continue;
            }
            // Focus inside a failed container goes to it, and comes back
            // when it recovers, like focus that hid.
            let back = focus
                .gave
                .filter(|gave| self.tree.can_focus(root, *gave))
                .filter(|gave| {
                    top.is_none_or(|modal| self.tree.within_through(root, *gave, modal))
                });
            let failed = self.tree.failed_above(root, node);
            let to =
                failed.or_else(|| back.or_else(|| self.tree.hand_off(root, &focus.trail, &gone)));
            // Back where focus came from it's as it was, scrolled out of
            // view on purpose maybe, so it's not scrolled to.
            let returning = failed.is_none() && back.is_some();
            // What showing `to` scrolls, so it can scroll back.
            let scrollers = to
                .map(|to| self.tree.trail_in(Some(root), to, top))
                .unwrap_or_default()
                .into_iter()
                .filter_map(|id| Some((id, self.tree.scroll_want(id)?)))
                .collect::<Vec<_>>();
            let in_view = self.tree.trail_in_view(&focus.trail);
            let undone = std::mem::take(&mut self.views[view].focus.scrolled);
            self.move_focus(view, to, false, None, !returning);
            let scrolled = if returning {
                self.scroll_back(undone)
            } else {
                scrollers
                    .into_iter()
                    .filter_map(|(id, before)| {
                        let after = self.tree.scroll_want(id)?;
                        (after != before).then_some((id, before, after))
                    })
                    .collect()
            };
            if self.tree.get(node).is_some() {
                self.views[view].focus.lost = Some(node);
                self.views[view].focus.lost_in_view = in_view;
                self.views[view].focus.scrolled = scrolled;
            }
        }
        self.view_ids = views;
    }

    /// Puts each scroll in `scrolled` back where it was, when it's still
    /// where it was put. Gives what it moved, the other way round, so it
    /// can be put back again.
    fn scroll_back(&mut self, scrolled: Vec<Scrolled>) -> Vec<Scrolled> {
        scrolled
            .into_iter()
            .filter(|(scroller, before, after)| self.tree.scroll_back(*scroller, *before, *after))
            .map(|(scroller, before, after)| (scroller, after, before))
            .collect()
    }

    /// Closes modals that hid or went, newest first, giving focus back to
    /// where it was before each opened, then opens the ones newly shown.
    /// The one drawn on top takes focus as it opens: its first
    /// focusable, else itself. One opening under it waits its turn.
    /// Focus never stays behind the top modal.
    fn sync_modals(&mut self, view: ViewId) {
        let root = self.views[view].root;
        // In tree order, so the last is drawn on top. A list kept from
        // frame to frame, so a frame needn't allocate.
        let mut shown = std::mem::take(&mut self.shown_modals);
        self.tree.modals(root, &mut shown);
        self.sync_shown_modals(view, &shown);
        self.shown_modals = shown;
    }

    /// [`Kernel::sync_modals`] with the modals `shown` in `view`.
    fn sync_shown_modals(&mut self, view: ViewId, shown: &[NodeId]) {
        let root = self.views[view].root;
        let top = shown.last().copied();
        // Focus was in a modal that closed and couldn't give it back, most
        // likely because it went back into an older modal closing too. That
        // one gives focus back in its place.
        let mut handed = false;
        loop {
            let modals = &self.views[view].focus.modals;
            let Some(at) = modals.iter().rposition(|(modal, _)| !shown.contains(modal)) else {
                break;
            };
            let (modal, back) = self.views[view].focus.modals.remove(at);
            let focus = &self.views[view].focus;
            // Only when focus was in it. Where it can't go back, the
            // usual hand-off finds it a place.
            if !(handed || focus.node.is_none() || focus.trail.contains(&modal)) {
                continue;
            }
            let back = back
                .filter(|back| self.tree.can_focus(root, *back))
                .filter(|back| top.is_none_or(|top| self.tree.within_through(root, *back, top)));
            handed = back.is_none();
            if back.is_some() {
                self.set_focus(view, back, false);
            }
        }
        let before = self.views[view].focus.node;
        let mut opened = false;
        for modal in shown.iter().copied() {
            if self.views[view]
                .focus
                .modals
                .iter()
                .any(|(open, _)| *open == modal)
            {
                continue;
            }
            self.views[view].focus.modals.push((modal, before));
            opened |= Some(modal) == top;
        }
        self.views[view].focus.top = top;
        let Some(top) = top else {
            return;
        };
        let focus = &self.views[view].focus;
        let inside = focus
            .node
            .is_some_and(|node| self.tree.within_through(root, node, top));
        // Focus in the modal on something that hid or lost its room is
        // handed on after this, the way that gives it back once it shows.
        let hid = focus.node.is_some_and(|node| {
            self.tree.get(node).is_some()
                && focus.trail.contains(&top)
                && !self.tree.can_focus(root, node)
        });
        if opened || !(inside || hid) {
            let target = self.tree.focusables(top).first().copied().unwrap_or(top);
            self.set_focus(view, Some(target), false);
        }
    }
}
