//! Focus: which container keys go to, Tab order, scopes, and handing
//! focus on when the focused container hides or goes.

use std::collections::{HashMap, HashSet};

use ratatui_core::layout::Position;

use crate::element::Element;
use crate::hooks::{StoreId, with_store};
use crate::kernel::{Kernel, View, ViewId, Viewport};
use crate::placing::{Order, PathId, Stop, VIEW};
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
    shown: bool,
    store: StoreId,
    node: NodeId,
}

impl Focus {
    pub(crate) fn new(has: bool, shown: bool, store: StoreId, node: NodeId) -> Self {
        Self {
            has,
            shown,
            store,
            node,
        }
    }

    /// Whether focus is on this container or one under it in any view,
    /// as of this render, the window's focus or not. Only the kernel
    /// reads it: a component asks [`Cx::use_focus_holds`] for logic and
    /// [`Focus::shown`] for looks.
    ///
    /// [`Cx::use_focus_holds`]: crate::Cx::use_focus_holds
    #[must_use]
    pub(crate) fn has(&self) -> bool {
        self.has
    }

    /// Whether to draw it focused: focus is on it or under it in a view
    /// that has the window's focus, so a tree hosted in a pane you've
    /// left, or in a terminal that lost the focus, draws none
    /// ([`crate::Event::FocusLost`]). For looks, as of this render. A
    /// leaf reads [`DrawCx::focused`] instead.
    ///
    /// [`DrawCx::focused`]: crate::DrawCx::focused
    #[must_use]
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Moves focus here: to this container if it's focusable, else to
    /// the first focusable under it. Nothing happens when there's none.
    /// It takes effect before the next frame is drawn.
    pub fn request(&self) {
        let node = self.node;
        with_store(self.store, |store| store.focus_requests.push(node));
    }

    /// Moves focus here as [`Self::request`] does, or, with nothing here
    /// able to take it yet, a table still waiting for its rows say, once
    /// something can. Focus that went elsewhere by then stays there.
    pub fn request_when_ready(&self) {
        let node = self.node;
        with_store(self.store, |store| {
            store.focus_requests.push(node);
            store.focus_waits.push(node);
        });
    }
}

impl Element {
    /// Makes this container focusable, so Tab and clicks can reach it.
    #[must_use]
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.attrs.focusable = focusable;
        self
    }

    /// Where this element comes in Tab order among its siblings, lowest
    /// first, 0 unless you set it. Siblings with the same order keep
    /// tree order. Its parent's layout may say otherwise, see
    /// [`Layout::tab_order`].
    ///
    /// [`Layout::tab_order`]: crate::Layout::tab_order
    #[must_use]
    pub fn tab_order(mut self, order: i32) -> Self {
        self.attrs.tab_order = order;
        self
    }

    /// Keeps Tab and Shift+Tab inside this container once focus is in
    /// it, for panes. A click outside still moves focus out.
    ///
    /// It remembers the last container under it that had focus, and
    /// [`Focus::request`] on it goes back there, so you come back to a
    /// pane where you left it. Hidden, it hands focus on as anything
    /// does, and it still remembers when it shows again. When that
    /// container is gone or can't take focus, a request goes to the
    /// first focusable as usual.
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
    /// The trail `lost` lost focus by. Given back, it goes back by it
    /// when that shows it, so a shared container comes back at the
    /// placement it had, else by where it shows now.
    pub(crate) lost_trail: Vec<NodeId>,
    /// Whether `lost` was still shown at another placement, focus having
    /// gone there. Then it waits for `lost_trail` to show it again.
    pub(crate) lost_waits: bool,
    /// Whether `lost` was in view when it lost focus. Given back, it's
    /// scrolled to only then: out of view it was scrolled away on purpose.
    pub(crate) lost_in_view: bool,
    /// Where focus was when `lost` got it back. If it loses it the same
    /// way again, focus goes back there, so a hide and show and back,
    /// a width crossed and crossed back say, leaves focus where it was.
    pub(crate) gave: Option<NodeId>,
    /// Focus was on nothing when `lost` got it back. Lost the same way
    /// again, focus goes back to nothing.
    pub(crate) gave_nothing: bool,
    /// Scrolls that moved to show where focus was handed when `lost`
    /// lost it, each with where it wanted to be before and after. When
    /// `lost` gets focus back they go back, unless they moved since.
    pub(crate) scrolled: Vec<Scrolled>,
    /// Open modals, oldest first, each with where focus was before it
    /// opened.
    pub(crate) modals: Vec<(NodeId, Before)>,
    /// Modals still open that hid with focus in them, a width with no
    /// room for them say, each with the trail focus had in it. Shown
    /// again, one gives focus back there.
    pub(crate) hidden_modals: Vec<(NodeId, Vec<NodeId>)>,
    /// The open modal drawn on top, the last in tree order. Keys, clicks
    /// and Tab stay in it, whichever opened last.
    pub(crate) top: Option<NodeId>,
    /// A modal that took focus itself as it opened, nothing in it taking
    /// any yet, and how much had changed when it was last looked through.
    /// The first thing in it that takes focus gets it.
    pub(crate) bare: Option<(NodeId, u64)>,
    /// What asked for focus with nothing in it able to take it, and how
    /// much had changed when it was last looked through. It gets focus
    /// once something can, unless anything else has it by then.
    pub(crate) asked: Option<(NodeId, u64)>,
    /// Focus that moved since the last frame, to scroll into view again
    /// after each layout of the next one, as rows may change height.
    pub(crate) unrevealed: Option<NodeId>,
}

/// What the last Tab did that the checks need to know.
#[cfg(feature = "testing")]
#[derive(Default)]
pub(crate) struct TabNotes {
    /// It looked through as many windows of a list as one press may, so
    /// it may have passed a stop by.
    pub(crate) looked_out: bool,
    /// It passed over a row that failed as it drew.
    pub(crate) drew_failure: bool,
}

/// Where focus was as a modal opened, to go back to as it closes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Before {
    /// The trail focus had, the focused node first. Empty with none.
    pub(crate) trail: Vec<NodeId>,
    /// Whether it was in view. Out of view, it's not scrolled to.
    pub(crate) in_view: bool,
}

/// What Tab goes by: the scope's walk, its stops in order, and where
/// focus is in the walk.
struct Tabbing {
    order: Order,
    /// The scope's stops, the one list Tab and Shift+Tab go by.
    stops: Vec<Stop>,
    /// Focus's place in the walk, `None` when Tab starts over.
    from: Option<i64>,
    /// Set when focus went into a shared container by a placement where
    /// its controls aren't stops, see [`Detour`].
    detour: Option<Detour>,
}

/// Focus went into a shared container by a placement where its controls
/// aren't stops, a click say. Tab goes through the controls in that
/// placement first, then on from the placement in the scope's stops.
struct Detour {
    /// The stops in the outermost such placement, those at each
    /// placement focus went in by too.
    inside: Vec<Stop>,
    /// That placement's place in the walk.
    leave_from: Option<i64>,
}

impl Tabbing {
    /// Where the next Tab goes from, a place in the walk, and the stop
    /// it goes to, `forward` or back.
    fn next(&self, forward: bool) -> (Option<i64>, Option<Stop>) {
        let Some(detour) = &self.detour else {
            return (self.from, Self::next_from(&self.stops, self.from, forward));
        };
        if let Some(at) = self.from {
            let mut inside = detour.inside.iter();
            let found = if forward {
                inside.find(|stop| stop.0 > at)
            } else {
                inside.rfind(|stop| stop.0 < at)
            };
            if let Some(found) = found {
                return (self.from, Some(*found));
            }
        }
        (
            detour.leave_from,
            Self::next_from(&self.stops, detour.leave_from, forward),
        )
    }

    /// The stop in `stops` after place `from`, or before it when not
    /// `forward`, wrapping round. The same rule both ways, so Shift+Tab
    /// undoes Tab.
    fn next_from(stops: &[Stop], from: Option<i64>, forward: bool) -> Option<Stop> {
        if stops.is_empty() {
            return None;
        }
        let last = stops.len() - 1;
        let next = match (from, forward) {
            (None, true) => 0,
            (None, false) => last,
            (Some(at), true) => stops.iter().position(|s| s.0 > at).unwrap_or(0),
            (Some(at), false) => stops.iter().rposition(|s| s.0 < at).unwrap_or(last),
        };
        #[cfg(test)]
        let next =
            if from == Some(stops[last].0) && forward && last > 1 && planted(Fault::TabRepeats) {
                1
            } else {
                next
            };
        #[cfg(test)]
        let next = if from.is_none() && forward && planted(Fault::FirstTabSkips) {
            last.min(1)
        } else {
            next
        };
        Some(stops[next])
    }
}

impl Tree {
    /// `id` and what's above it in the view rooted at `root`, nearest
    /// first, up through the placements it's at home at. It ends at
    /// `root` when `id` is shown in that view. With no `root`, only
    /// parents.
    pub(crate) fn trail(&self, root: Option<NodeId>, id: NodeId) -> Vec<NodeId> {
        if let Some(root) = root
            && let Some(p) = self.home(root, id)
        {
            return self.trail_at(root, id, p);
        }
        let mut trail = Vec::new();
        let mut at = self.get(id).map(|_| id);
        while let Some(id) = at {
            trail.push(id);
            at = self.node(id).parent;
        }
        trail
    }

    /// [`Tree::trail`] through a placement under `inside` where `id` is
    /// in a shared container placed there.
    pub(crate) fn trail_in(
        &self,
        root: Option<NodeId>,
        id: NodeId,
        inside: Option<NodeId>,
    ) -> Vec<NodeId> {
        if let (Some(root), Some(inside)) = (root, inside)
            && let Some(p) = self.path_through(root, id, inside)
        {
            return self.trail_at(root, id, p);
        }
        self.trail(root, id)
    }

    /// Whether `id` is `ancestor` or under it in the view rooted at
    /// `root`, through any placement that shows `id`, as focus in a modal
    /// goes up through one in it.
    pub(crate) fn within_through(&self, root: NodeId, id: NodeId, ancestor: NodeId) -> bool {
        self.path_through(root, id, ancestor).is_some()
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
    /// not laid out since it mounted or showed may yet get some. A node
    /// of a shared container has a rect for each placement, see
    /// [`Tree::room`].
    pub(crate) fn laid_out_empty(&self, id: NodeId) -> bool {
        self.get(id)
            .is_some_and(|node| node.arranged.is_some() && node.rect.is_empty())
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

    /// Whether `id` is shown in the view rooted at `root` where it's at
    /// home: neither it nor anything above it hidden or given no room,
    /// nothing above it failed.
    pub(crate) fn shown_in(&self, root: NodeId, id: NodeId) -> bool {
        self.home(root, id)
            .is_some_and(|p| self.shown_at(root, id, p))
    }

    /// Whether `trail`, kept from when focus moved, still leads up to
    /// `root` the same way: each node there and under the next, through
    /// placements that show, nothing on it hidden or given no room at
    /// its placement, nothing above its first failed. A placement focus
    /// went in by can hide or go while another still shows the node.
    fn trail_holds(&self, root: NodeId, trail: &[NodeId]) -> bool {
        if trail.last() != Some(&root) {
            return false;
        }
        let placing = self.placing(root);
        let mut p = crate::placing::VIEW;
        // Above an overlay, room doesn't count, see `Tree::shown_at`.
        let lift = trail
            .iter()
            .position(|id| self.get(*id).is_some_and(|node| node.overlay.is_some()));
        for at in (0..trail.len()).rev() {
            let id = trail[at];
            let Some(node) = self.get(id) else {
                return false;
            };
            if let Some(above) = trail.get(at + 1) {
                if node.parent == Some(*above) {
                } else if node.parent.is_none() && self.places(*above, id) {
                    match self.child_path(placing, p, *above) {
                        Some(q) => p = q,
                        None => return false,
                    }
                } else {
                    return false;
                }
            }
            let fits = self.room(placing, p, id) || (lift.is_some_and(|l| at > l) && !node.denied);
            if node.hidden || !fits || (at > 0 && node.failed.is_some()) {
                return false;
            }
        }
        true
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

    /// The Tab stops under `id` in the view rooted at `root`, `id` too,
    /// in order, each with its path, see [`Order::stops`]. `id` is taken
    /// where it's at home.
    pub(crate) fn focusables(&self, root: NodeId, id: NodeId) -> Vec<(NodeId, PathId)> {
        match self.home(root, id) {
            Some(p) => self.stops(root, id, p),
            None => Vec::new(),
        }
    }

    /// Puts the shown modals under `root` in `found`, in tree order. One
    /// its layout gave no room is hidden. Focus asks on every frame, so
    /// with one modal or none it allocates nothing.
    fn modals(&self, root: NodeId, found: &mut Vec<NodeId>) {
        found.clear();
        found.extend(
            self.modal_nodes
                .iter()
                .copied()
                .filter(|id| self.shown_in(root, *id)),
        );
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
        self.walk_shown(root, root, crate::placing::VIEW, |id, _, node| {
            if node.modal && !found.contains(&id) {
                found.push(id);
            }
            true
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
            // Overlays are tried apart, see `Tree::hit_view`. A child with
            // nothing under the point that draws or hears the mouse lets
            // it through to the siblings below, so a closed modal or
            // panel laid over a stack doesn't take its clicks.
            _ => node.children.clone().into_iter().rev().find_map(|child| {
                let overlay = self.get(child).is_some_and(|c| c.overlay.is_some());
                if overlay {
                    None
                } else {
                    self.hit(child, x, y, viewport, nesting)
                        .filter(|trail| trail.iter().any(|id| self.solid(*id)))
                }
            }),
        }
        .unwrap_or_default();
        trail.push(id);
        Some(trail)
    }

    /// Whether a click on `id` lands on something: it draws, takes focus,
    /// hears the mouse, scrolls, names a part, holds focus in, or shows
    /// a failure. A container that's only room, or a component that
    /// rendered nothing, doesn't.
    pub(crate) fn solid(&self, id: NodeId) -> bool {
        let Some(node) = self.get(id) else {
            return false;
        };
        let hears = node.input.as_ref().is_some_and(|input| {
            input.on_click.is_some()
                || input.on_mouse.is_some()
                || input.on_double_click.is_some()
                || input.on_hover.is_some()
        });
        matches!(node.kind, NodeKind::Leaf(_) | NodeKind::Mount(_))
            || hears
            || node.focusable
            || node.focus_scope
            || node.modal
            || node.scroll.is_some()
            || node.part.is_some()
            || node.failed.is_some()
    }

    /// What's under `(x, y)` in the view rooted at `root`, deepest first
    /// up to `root`: the overlays first, top one first, then the rest. An
    /// overlay covers the whole view, so it only takes the point where
    /// something in it is.
    pub(crate) fn hit_view(
        &mut self,
        root: NodeId,
        x: u16,
        y: u16,
        viewport: Viewport,
    ) -> Option<Vec<NodeId>> {
        for id in self.overlays(root).into_iter().rev() {
            let Some(mut trail) = self.hit_overlay(id, x, y, viewport) else {
                continue;
            };
            trail.extend(self.trail(Some(root), id).into_iter().skip(1));
            return Some(trail);
        }
        self.hit(root, x, y, viewport, 0)
    }

    /// What's under `(x, y)` in overlay `id`, deepest first up to `id`.
    /// It covers the whole view, so only where something in it is, or
    /// anywhere in it when it has nothing in it.
    pub(crate) fn hit_overlay(
        &mut self,
        id: NodeId,
        x: u16,
        y: u16,
        viewport: Viewport,
    ) -> Option<Vec<NodeId>> {
        let trail = self.hit(id, x, y, viewport, 0)?;
        (trail.len() >= 2 || self.node(id).children.is_empty()).then_some(trail)
    }

    /// The overlays the view rooted at `root` shows, in the order they're
    /// drawn: lowest layer first, tree order within one.
    pub(crate) fn overlays(&self, root: NodeId) -> Vec<NodeId> {
        let mut found: Vec<NodeId> = self
            .overlay_nodes
            .iter()
            .copied()
            .filter(|id| self.shown_in(root, *id) && !self.scrolled_away(*id))
            .collect();
        if found.len() > 1 {
            let order = self.order([root]);
            found.sort_by_key(|id| {
                let layer = self.node(*id).overlay.unwrap_or(0);
                (layer, order.get(id).copied().unwrap_or(usize::MAX))
            });
        }
        found
    }

    /// Whether `id` is in a scrolling container's row that's out of view.
    fn scrolled_away(&self, id: NodeId) -> bool {
        let mut at = Some(id);
        while let Some(node) = at.and_then(|id| self.get(id)) {
            if node.shown.is_some_and(|shown| shown.on.is_empty()) {
                return true;
            }
            at = node.parent;
        }
        false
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
                .find_map(|id| {
                    let stops = self.focusables(root, *id).into_iter().rev();
                    stops.map(|(id, _)| id).find(shown)
                })
                .or_else(|| {
                    after.iter().find_map(|id| {
                        let stops = self.focusables(root, *id).into_iter();
                        stops.map(|(id, _)| id).find(shown)
                    })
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
                _ => self.trail(Some(root), parent).get(1).copied()?,
            };
        }
    }
}

/// A component as focus sees it: what type it is, the id the app gave
/// it, its key, and its path in the tree.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FocusedComponent {
    /// Its type, as its path names it: `DataTable`, `Tree`, `Input`.
    pub kind: String,
    /// The id given it with `.id(..)`, or the nearest one above it.
    pub id: Option<String>,
    /// Its key, or the nearest one above it.
    pub key: Option<String>,
    /// `root/Stack/DataTable#list`.
    pub path: String,
}

impl Kernel {
    /// The component the focus is on in `view`: the nearest one up from
    /// the focus that names its keys (a table, not the rows it draws), or
    /// with none, the nearest component; then the id and key nearest it
    /// on the way up. `None` when nothing has focus.
    #[must_use]
    pub fn focused_component(&self, view: ViewId) -> Option<FocusedComponent> {
        let focus = self.views.get(view)?.focus.node?;
        let up = |from: NodeId| {
            std::iter::successors(Some(from), |n| self.tree.get(*n).and_then(|n| n.parent))
        };
        let named = |n: &NodeId| {
            let node = self.tree.get(*n)?;
            match &node.kind {
                crate::tree::NodeKind::Component { component, .. } => Some((
                    *n,
                    component.name().to_owned(),
                    !component.keys().is_empty(),
                )),
                _ => None,
            }
        };
        let (at, kind) = up(focus)
            .filter_map(|n| named(&n))
            .find(|(_, _, keys)| *keys)
            .or_else(|| up(focus).find_map(|n| named(&n)))
            .map(|(n, kind, _)| (n, kind))
            .or_else(|| {
                let segment = &*self.tree.get(focus)?.segment;
                let kind = segment.split(['#', '[']).next().unwrap_or(segment);
                Some((focus, kind.to_owned()))
            })?;
        let (mut id, mut key) = (None, None);
        for n in up(at) {
            let Some(node) = self.tree.get(n) else { break };
            if id.is_none() {
                id = node.keys_id.as_deref().map(str::to_owned);
            }
            if key.is_none() {
                key = node.key.as_ref().map(ToString::to_string);
            }
            if id.is_some() && key.is_some() {
                break;
            }
        }
        Some(FocusedComponent {
            kind,
            id,
            key,
            path: self.tree.get(at)?.path.to_string(),
        })
    }

    /// Moves the focus in `view` to the container at `path`, or the first
    /// thing under it that takes focus. Whether it moved: nothing there
    /// can take it, or it isn't shown.
    pub fn focus_path(&mut self, view: ViewId, path: &str) -> bool {
        let Some(root) = self.views.get(view).map(|v| v.root) else {
            return false;
        };
        let Some(node) = self.tree.find(path) else {
            return false;
        };
        let target = if self.tree.can_focus(root, node) {
            Some(node)
        } else {
            self.tree
                .focusables(root, node)
                .into_iter()
                .map(|(n, _)| n)
                .find(|n| self.tree.can_focus(root, *n))
        };
        let Some(target) = target else {
            return false;
        };
        self.set_focus(view, Some(target), true);
        true
    }

    /// Where `target` is drawn: the outermost node whose id or key is
    /// `target`, else whose path holds it (`Tabs`, `DataTable#list`).
    /// `None` when there's none, or it's not drawn.
    #[must_use]
    pub fn rect_of_target(&self, target: &str) -> Option<ratatui_core::layout::Rect> {
        let named = |node: &crate::tree::Node| {
            node.keys_id.as_deref() == Some(target)
                || node.key.as_ref().is_some_and(|k| k.to_string() == target)
        };
        let drawn = || {
            self.tree
                .nodes()
                .map(|(_, node)| node)
                .filter(|node| !node.transparent && !node.rect.is_empty())
        };
        let outermost = |a: &&crate::tree::Node, b: &&crate::tree::Node| {
            // The fewest steps down is the outermost.
            a.path
                .matches('/')
                .count()
                .cmp(&b.path.matches('/').count())
        };
        drawn()
            .filter(|node| named(node))
            .min_by(outermost)
            .or_else(|| {
                drawn()
                    .filter(|node| node.path.contains(target))
                    .min_by(outermost)
            })
            .map(|node| node.rect)
    }

    /// Whether the focus in `view` is on `target` or inside it, as
    /// [`Self::rect_of_target`] finds a target.
    #[must_use]
    pub fn focus_in(&self, view: ViewId, target: &str) -> bool {
        let Some(focus) = self.views.get(view).and_then(|v| v.focus.node) else {
            return false;
        };
        std::iter::successors(Some(focus), |n| self.tree.get(*n).and_then(|n| n.parent))
            .filter_map(|n| self.tree.get(n))
            .any(|node| {
                node.keys_id.as_deref() == Some(target)
                    || node.key.as_ref().is_some_and(|k| k.to_string() == target)
                    || node.path.contains(target)
            })
    }

    /// Where the container at `path` was last laid out, on the screen.
    #[must_use]
    pub fn rect_of(&self, path: &str) -> Option<ratatui_core::layout::Rect> {
        let node = self.tree.find(path)?;
        let rect = self.tree.get(node)?.rect;
        (!rect.is_empty()).then_some(rect)
    }

    /// The focused container's path in `view`, `None` when nothing has
    /// focus.
    #[must_use]
    pub fn focused(&self, view: ViewId) -> Option<&str> {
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

    /// Where Tab moves in `view`, and the path it's at: the innermost
    /// focus scope around the focus, else its root. A shown modal wins
    /// over any scope outside it, so Tab goes into a modal even before
    /// focus is there. On focus's trail it's at the path focus went up
    /// through, else at home.
    fn scope_at(&self, view: ViewId) -> (NodeId, PathId) {
        let view = &self.views[view];
        let root = view.root;
        let trail = &view.focus.trail;
        let on_trail = |at: usize| {
            let id = trail[at];
            let p = self
                .tree
                .path_of(root, &trail[at..])
                .or_else(|| self.tree.home(root, id));
            (id, p.unwrap_or(VIEW))
        };
        let scope = trail
            .iter()
            .position(|id| self.tree.get(*id).is_some_and(|node| node.focus_scope));
        match (self.top_modal_of(view), scope) {
            (Some(modal), Some(at)) if trail[at..].contains(&modal) => on_trail(at),
            (Some(modal), _) => match trail.iter().position(|id| *id == modal) {
                Some(at) => on_trail(at),
                None => (modal, self.tree.home(root, modal).unwrap_or(VIEW)),
            },
            #[cfg(test)]
            (None, _) if planted(Fault::ScopeLeaks) => (root, VIEW),
            (None, Some(at)) => on_trail(at),
            (None, None) => (root, VIEW),
        }
    }

    /// Moves focus to the next stop in the scope, or the previous when
    /// not `forward`, wrapping round. Both go by one list, see
    /// [`Order::stops`], so Shift+Tab undoes Tab.
    ///
    /// Rows of a scrolling container that aren't mounted count too: when
    /// one comes before the next stop, it's mounted and scrolled to, and
    /// the walk goes on from there, so Tab reaches every row in order.
    pub(crate) fn tab(&mut self, view: ViewId, forward: bool) {
        #[cfg(test)]
        let forward = forward || planted(Fault::BackTabForward);
        // The rows each scrolling container mounted this Tab, so rows
        // passed over and unmounted again aren't tried twice. Each round
        // mounts a row not tried before, so it ends.
        let mut past: HashMap<NodeId, crate::scroll::Tried> = HashMap::new();
        // Tab goes by where things are now: what has no room is skipped,
        // and a list just mounted has rows to look in.
        self.lay_out(view);
        let root = self.views[view].root;
        // Rows mounted before the press with nothing to focus are no gap
        // to fill when a later mount scrolls them out of the window. One
        // with something to focus still counts, it may be where Tab lands.
        let mut tabbing = self.tabbing(view);
        let holding: HashSet<NodeId> = tabbing
            .stops
            .iter()
            .flat_map(|(_, id, p)| self.tree.trail_at(root, *id, *p))
            .collect();
        let mut empty = Vec::new();
        for ((scroller, _), _) in &tabbing.order.scrollers {
            for child in &self.tree.node(*scroller).children {
                if !holding.contains(child) {
                    let row = self.tree.node(*child).row;
                    empty.push((*scroller, row..row + 1));
                }
            }
        }
        for (id, rows) in empty {
            past.entry(id).or_default().ranges.push(rows);
        }
        let focus = &self.views[view].focus;
        let start = (focus.node, focus.trail.clone());
        let mut redraws = 0;
        #[cfg(feature = "testing")]
        {
            self.last_tab.drew_failure = false;
        }
        loop {
            let (from, next) = tabbing.next(forward);
            let to = next.map(|(at, _, _)| at);
            if let Some((scroller, row)) =
                self.unmounted_between(&tabbing.order, from, to, forward, &past)
            {
                // A row the window leaves out, one with no height, is
                // passed over like a row with nothing to focus.
                let was = self.tree.scroll_mark(scroller);
                self.looking = true;
                self.mount_row(scroller, row);
                self.lay_out(view);
                // Rows not laid out yet have estimated heights, which can
                // leave the row short of the window. Measured now, once
                // more brings it in.
                if self
                    .tree
                    .window_of(scroller)
                    .is_some_and(|rows| !rows.contains(&row))
                {
                    self.mount_row(scroller, row);
                    self.lay_out(view);
                }
                self.looking = false;
                let tried = past.entry(scroller).or_default();
                tried.was = tried.was.or(was);
                tried.mounts += 1;
                // The row itself too, in case the window left it out.
                tried.ranges.push(row..row + 1);
                tried.ranges.extend(self.tree.window_of(scroller));
                tabbing = self.tabbing(view);
                continue;
            }
            if let Some((_, id, p)) = next {
                let trail = self.tree.trail_at(root, id, p);
                self.set_focus_along(view, trail);
                // Layout alone can't tell a row that fails as it draws, and
                // the frame would take the stop away again. Drawn now, out
                // of sight, with the stop in view, its failure shows, and
                // Tab goes again from where it was. Each failure fails a
                // container for good, so it ends.
                self.looking = true;
                self.lay_out(view);
                let failed = self.draw_unseen(view);
                self.looking = false;
                #[cfg(feature = "testing")]
                {
                    self.last_tab.drew_failure |= failed;
                }
                if failed && redraws < crate::kernel::MAX_PASSES {
                    redraws += 1;
                    let (node, trail) = start.clone();
                    self.move_focus_along(view, node, false, Some(trail), None, false);
                    tabbing = self.tabbing(view);
                    continue;
                }
            }
            #[cfg(feature = "testing")]
            {
                self.last_tab.looked_out = self.looked_out(&past);
            }
            self.unscroll_searched(view, past);
            // Tab may land where focus is, scrolled out of view since, or
            // have nowhere to go, as in a modal with nothing to focus.
            self.reveal_focus(view);
            return;
        }
    }

    /// What Tab in `view` goes by now: its scope's walk and stops, and
    /// where focus is in it. Tab and Shift+Tab both go by this.
    fn tabbing(&self, view: ViewId) -> Tabbing {
        let root = self.views[view].root;
        let (scope, scope_path) = self.scope_at(view);
        let order = self.tree.tab_order(root, scope, scope_path);
        let placing = self.tree.placing(root);
        let focus = &self.views[view].focus;
        let at = focus
            .node
            .filter(|node| focus.trail.first() == Some(node))
            .and_then(|node| Some((node, self.tree.path_of(root, &focus.trail)?)));
        let stops = order.stops(placing, None);
        // On something that's no stop, a modal or a failed container, Tab
        // goes on from where it is in the walk, else starts over.
        let from = at.and_then(|at| order.pre.get(&at).copied());
        let mut tabbing = Tabbing {
            order,
            stops,
            from,
            detour: None,
        };
        let Some((node, p)) = at else {
            return tabbing;
        };
        let stop = |stops: &[Stop]| stops.iter().any(|(_, id, q)| *id == node && *q == p);
        if p == scope_path || from.is_none() || stop(&tabbing.stops) {
            return tabbing;
        }
        // The outermost placement focus went in by inside the scope.
        let mut outer = p;
        while let Some(path) = placing.path(outer).filter(|path| path.parent != scope_path) {
            outer = path.parent;
        }
        let Some(path) = placing.path(outer) else {
            return tabbing;
        };
        let inside = tabbing.order.stops(placing, Some((p, outer)));
        let group = tabbing.order.group_at(node, p);
        if !stop(&inside) || group.is_none() {
            return tabbing;
        }
        #[cfg(test)]
        let inside = {
            let mut inside = inside;
            if planted(Fault::SharedOneLevel) {
                inside.retain(|stop| stop.2 == p);
            }
            if planted(Fault::SharedLeftEarly) {
                inside.clear();
            }
            inside
        };
        let leave_from = tabbing.order.pre.get(&(path.mount, path.parent)).copied();
        #[cfg(test)]
        let leave_from = if planted(Fault::SharedLeftByCounted) {
            let home = tabbing.stops.iter().find(|stop| stop.1 == node);
            home.map(|stop| stop.0).or(leave_from)
        } else {
            leave_from
        };
        // Leaving, what's in the placement isn't a stop again, nor the
        // focused control where it's a stop: that would only move focus
        // to another placement of it.
        let leave: Vec<Stop> = tabbing
            .order
            .grouped(placing, None)
            .into_iter()
            .filter(|(stop, at)| Some(*at) != group && !placing.under(stop.2, outer))
            .map(|(stop, _)| stop)
            .collect();
        // With nothing else to go to, Tab goes to where it's a stop.
        if !leave.is_empty() {
            tabbing.stops = leave;
        }
        tabbing.detour = Some(Detour { inside, leave_from });
        tabbing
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

    /// Focuses `id` at path `p`, the stop it's at, in `view`. A move
    /// `by_user` forgets the container waiting to get focus back.
    fn focus_stop(&mut self, view: ViewId, (id, p): (NodeId, PathId), by_user: bool) {
        let root = self.views[view].root;
        let trail = self.tree.trail_at(root, id, p);
        self.move_focus_along(view, Some(id), by_user, Some(trail), None, true);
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
            focus.lost_trail.clear();
            focus.scrolled.clear();
        }
        // The same node through another placement is a move too: a modal
        // that opens round a shared container focus is in already.
        if focus.node == node && focus.trail == trail {
            return;
        }
        let was = focus
            .node
            .and_then(|n| self.tree.get(n))
            .filter(|_| by_user)
            .map(|n| n.path.to_string());
        let focus = &mut self.views[view].focus;
        focus.node = node;
        focus.unrevealed = None;
        focus.gave = None;
        focus.gave_nothing = false;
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
        self.remember_in_scopes(view);
        if let Some(node) = node {
            self.note_recent(view, node);
            self.note_jump(view, was);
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

    /// Tells each focus scope on `view`'s focus trail where focus is in
    /// it now, so a request for the scope goes back there.
    fn remember_in_scopes(&mut self, view: ViewId) {
        let trail = &self.views[view].focus.trail;
        let Some(focused) = trail.first().copied() else {
            return;
        };
        for id in trail {
            if let Some(node) = self.tree.get_mut(*id)
                && node.focus_scope
            {
                node.remembered = (*id != focused).then_some(focused);
            }
        }
    }

    /// Where a request for scope `scope`, reached at path `p` in the view
    /// rooted at `root`, goes back to: the last node under it that had
    /// focus, if it's still there, under it, and can take focus now.
    fn remembered(
        &self,
        root: NodeId,
        scope: NodeId,
        p: PathId,
        top: Option<NodeId>,
    ) -> Option<(NodeId, PathId)> {
        let node = self.tree.get(scope).filter(|node| node.focus_scope)?;
        let back = node.remembered?;
        if !self.tree.get(back)?.focusable {
            return None;
        }
        let q = self.tree.path_through(root, back, scope)?;
        let trail = self.tree.trail_at(root, back, q);
        let under = self
            .tree
            .path_of(root, &trail[trail.iter().position(|id| *id == scope)?..]);
        (under == Some(p)
            && self.tree.shown_at(root, back, q)
            && top.is_none_or(|modal| trail.contains(&modal)))
        .then_some((back, q))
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

    /// Tells [`Focus::has`] what every view's focus trail holds now, and
    /// [`Focus::shown`] what those of views with the window's focus hold.
    pub(crate) fn share_focus(&mut self) {
        let chain: Vec<NodeId> = self
            .views
            .values()
            .flat_map(|view| view.focus.trail.iter().copied())
            .collect();
        let shown: Vec<NodeId> = self
            .views
            .values()
            .filter(|view| !view.blurred)
            .flat_map(|view| view.focus.trail.iter().copied())
            .collect();
        let blurred = !self.views.is_empty() && self.views.values().all(|view| view.blurred);
        with_store(self.store, |store| {
            store.focus_chain = chain;
            store.shown_chain = shown;
            store.window_blurred = blurred;
        });
    }

    /// Applies focus requests in the order they came.
    pub(crate) fn take_focus_requests(&mut self) {
        let requests = with_store(self.store, |store| {
            std::mem::take(&mut store.focus_requests)
        })
        .unwrap_or_default();
        let waits = with_store(self.store, |store| std::mem::take(&mut store.focus_waits))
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
                // Nothing behind an open modal takes focus from it. In a
                // shared container placed in it, it's reached there.
                let top = self.top_modal(view);
                let p = match top {
                    Some(modal) => self.tree.path_through(root, node, modal),
                    None => self.tree.home(root, node),
                };
                let Some(p) = p else {
                    continue;
                };
                // A scope goes back to where focus last was in it.
                if let Some(back) = self.remembered(root, node, p, top) {
                    self.focus_stop(view, back, true);
                    continue;
                }
                // Only what can take focus now. A request for a hidden
                // container is dropped, not kept for when it shows.
                let target = self
                    .tree
                    .stops(root, node, p)
                    .into_iter()
                    .find(|(target, q)| self.tree.shown_at(root, *target, *q));
                if let Some(target) = target {
                    self.focus_stop(view, target, true);
                } else if waits.contains(&node) && self.views[view].focus.node.is_none() {
                    self.views[view].focus.asked = Some((node, self.tree.changes()));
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
        // While Tab looks through rows, focus holds still: a row it
        // scrolled away or a modal it brought in is settled once it's
        // done, not in the middle.
        if self.looking {
            return;
        }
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
            self.answer_asked(view);
            let root = self.views[view].root;
            let top = self.top_modal(view);
            self.give_back(view, root, top);
            let focus = &self.views[view].focus;
            let Some(node) = focus.node else {
                continue;
            };
            // Still shown the way focus went in: it stays, whichever
            // placement its container counts at now.
            let takes = self
                .tree
                .get(node)
                .is_some_and(|at| at.focusable || at.modal || at.failed.is_some());
            if takes
                && focus.trail.first() == Some(&node)
                && self.tree.trail_holds(root, &focus.trail)
            {
                continue;
            }
            // Shown only outside the open modal is as good as hidden.
            let shown = self.tree.can_focus(root, node)
                && top.is_none_or(|modal| self.tree.within_through(root, node, modal));
            if shown || self.tree.holds_failed(root, node) {
                // Still shown, but not the way focus went in. Keys go up
                // the trail, so it goes by where it's shown now. Like
                // focus that hid, it goes back once that way shows again,
                // and what showing it here scrolled goes back too.
                let left = focus.trail.clone();
                let kept = focus.lost.is_none_or(|lost| lost == node)
                    && left.first() == Some(&node)
                    && left.last() == Some(&root);
                let in_view = self.tree.trail_in_view(&left);
                let to = self.tree.trail_in(Some(root), node, top);
                let before = self.scroll_wants(&to);
                self.move_focus(view, Some(node), false, None, true);
                if kept {
                    let focus = &mut self.views[view].focus;
                    focus.lost = Some(node);
                    focus.lost_trail = left;
                    focus.lost_waits = true;
                    focus.lost_in_view = in_view;
                    focus.scrolled.clear();
                    self.note_scrolled(view, before);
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
            // Focus came from nothing, so it goes back to nothing.
            let nothing = failed.is_none() && focus.gave_nothing;
            let to = failed.or_else(|| {
                back.or_else(|| {
                    (!nothing)
                        .then(|| self.tree.hand_off(root, &focus.trail, &gone))
                        .flatten()
                })
            });
            // Back where focus came from it's as it was, scrolled out of
            // view on purpose maybe, so it's not scrolled to.
            let returning = failed.is_none() && (back.is_some() || nothing);
            // What showing `to` scrolls, so it can scroll back.
            let scrollers = to
                .map(|to| self.tree.trail_in(Some(root), to, top))
                .unwrap_or_default()
                .into_iter()
                .filter_map(|id| Some((id, self.tree.scroll_want(id)?)))
                .collect::<Vec<_>>();
            let in_view = self.tree.trail_in_view(&focus.trail);
            let left = focus.trail.clone();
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
                let focus = &mut self.views[view].focus;
                focus.lost = Some(node);
                focus.lost_trail = left;
                focus.lost_waits = false;
                focus.lost_in_view = in_view;
                self.views[view].focus.scrolled = scrolled;
            }
        }
        self.view_ids = views;
    }

    /// Gives focus back to the container in `view` that lost it by
    /// hiding, or at the placement it lost it at, once it shows there
    /// again. `top` is the open modal on top, which it must be inside.
    fn give_back(&mut self, view: ViewId, root: NodeId, top: Option<NodeId>) {
        let focus = &self.views[view].focus;
        let Some(lost) = focus.lost else {
            return;
        };
        if self.tree.get(lost).is_none() {
            self.views[view].focus.lost = None;
            self.views[view].focus.lost_trail.clear();
            return;
        }
        let holds = self.tree.trail_holds(root, &focus.lost_trail)
            && top.is_none_or(|modal| focus.lost_trail.contains(&modal));
        // Lost while still shown elsewhere: back once that placement
        // shows it. Lost by hiding: back once anything shows it.
        let back = if focus.lost_waits {
            holds
        } else {
            self.tree.can_focus(root, lost)
                && top.is_none_or(|modal| self.tree.within_through(root, lost, modal))
        };
        if !back {
            return;
        }
        let from = focus.node;
        // The scrolls that showed where focus was handed go back, and go
        // the other way again if focus goes back there.
        let scrolled = std::mem::take(&mut self.views[view].focus.scrolled);
        let scrolled = self.scroll_back(scrolled);
        // Back where it was, scrolled to if it was in view and isn't now.
        // Shown in part, it's left as it is.
        let trail = std::mem::take(&mut self.views[view].focus.lost_trail);
        let trail = if holds {
            trail
        } else {
            self.tree.trail_in(Some(root), lost, top)
        };
        let reveal = self.views[view].focus.lost_in_view && !self.tree.trail_in_view(&trail);
        let before = self.scroll_wants(&trail);
        self.move_focus_along(view, Some(lost), false, Some(trail), None, reveal);
        self.views[view].focus.lost = None;
        self.views[view].focus.gave = from;
        self.views[view].focus.gave_nothing = from.is_none();
        self.views[view].focus.scrolled = scrolled;
        // What showing it scrolled goes back too.
        self.note_scrolled(view, before);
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
            let focus = &mut self.views[view].focus;
            if focus.trail.contains(&modal) && self.tree.get(modal).is_some_and(|node| node.modal) {
                let trail = focus.trail.clone();
                focus.hidden_modals.push((modal, trail));
            }
            // Only when focus was in it. Where it can't go back, the
            // usual hand-off finds it a place.
            if !(handed || focus.node.is_none() || focus.trail.contains(&modal)) {
                continue;
            }
            let node = back
                .trail
                .first()
                .copied()
                .filter(|back| self.tree.can_focus(root, *back))
                .filter(|back| top.is_none_or(|top| self.tree.within_through(root, *back, top)));
            handed = node.is_none();
            if node.is_some() {
                // Back by the placement it was at when that still shows it.
                let along = (self.tree.trail_holds(root, &back.trail)
                    && top.is_none_or(|top| back.trail.contains(&top)))
                .then_some(back.trail);
                self.move_focus_along(view, node, false, along, None, back.in_view);
            }
        }
        // One closed or gone since it hid opens afresh.
        let tree = &self.tree;
        self.views[view]
            .focus
            .hidden_modals
            .retain(|(modal, _)| tree.get(*modal).is_some_and(|node| node.modal));
        // Where focus is now, kept only when a modal opens. A steady frame
        // with a modal open copies no trail, so it allocates nothing.
        let mut before: Option<Before> = None;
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
            let back = before
                .get_or_insert_with(|| {
                    let focus = &self.views[view].focus;
                    Before {
                        trail: focus.trail.clone(),
                        in_view: self.tree.trail_in_view(&focus.trail),
                    }
                })
                .clone();
            self.views[view].focus.modals.push((modal, back));
            opened |= Some(modal) == top;
        }
        self.views[view].focus.top = top;
        let Some(top) = top else {
            return;
        };
        self.fill_bare(view, root, top);
        let focus = &self.views[view].focus;
        let inside = focus
            .node
            .is_some_and(|node| self.tree.within_through(root, node, top));
        // Focus in the modal on something that hid or lost its room is
        // handed on after this, the way that gives it back once it shows.
        let hid = focus.node.is_some_and(|node| {
            self.tree.get(node).is_some()
                && focus.trail.contains(&top)
                && !self.tree.trail_holds(root, &focus.trail)
        });
        if opened || !(inside || hid) {
            let focus = &mut self.views[view].focus;
            let kept = focus
                .hidden_modals
                .iter()
                .position(|(modal, _)| *modal == top)
                .map(|at| focus.hidden_modals.remove(at).1)
                .filter(|trail| opened && self.tree.trail_holds(root, trail));
            if let Some(trail) = kept {
                let node = trail.first().copied();
                self.move_focus_along(view, node, false, Some(trail), None, true);
                return;
            }
            if let Some(target) = self.tree.focusables(root, top).first() {
                self.focus_stop(view, *target, false);
            } else {
                self.set_focus(view, Some(top), false);
                self.views[view].focus.bare = Some((top, self.tree.changes()));
            }
        }
    }

    /// Gives focus to what asked for it and had nothing to take it, once
    /// it does. Focus that went anywhere meanwhile is left there.
    fn answer_asked(&mut self, view: ViewId) {
        let focus = &self.views[view].focus;
        let Some((node, seen)) = focus.asked else {
            return;
        };
        if focus.node.is_some() || self.tree.get(node).is_none() {
            self.views[view].focus.asked = None;
            return;
        }
        let changes = self.tree.changes();
        if seen == changes {
            return;
        }
        let root = self.views[view].root;
        let target = self
            .tree
            .focusables(root, node)
            .into_iter()
            .find(|(target, q)| self.tree.shown_at(root, *target, *q));
        if let Some(target) = target {
            self.views[view].focus.asked = None;
            self.focus_stop(view, target, true);
        } else {
            self.views[view].focus.asked = Some((node, changes));
        }
    }

    /// Hands focus on from a modal that opened with nothing in it to
    /// focus, a form whose fields render a pass later say, to the first
    /// thing that takes it once there is one. Only while focus is still
    /// on the modal itself.
    fn fill_bare(&mut self, view: ViewId, root: NodeId, top: NodeId) {
        let focus = &self.views[view].focus;
        let Some((bare, seen)) = focus.bare else {
            return;
        };
        if focus.node != Some(bare) {
            self.views[view].focus.bare = None;
            return;
        }
        // Looked through only after a change, so a steady frame with
        // such a modal open allocates nothing.
        let changes = self.tree.changes();
        if bare != top || seen == changes {
            return;
        }
        if let Some(target) = self.tree.focusables(root, top).first().copied() {
            self.views[view].focus.bare = None;
            self.focus_stop(view, target, false);
        } else {
            self.views[view].focus.bare = Some((bare, changes));
        }
    }
}
