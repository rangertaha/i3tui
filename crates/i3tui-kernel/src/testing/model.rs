//! What the screen should show, worked out from the tree without asking
//! the kernel: which container each cell belongs to, and which
//! focusables Tab should reach. The checks hold the kernel's answers up
//! against these.

// Without the `testing` feature only clicks on focusables use it.
#![cfg_attr(not(feature = "testing"), allow(dead_code))]

use std::collections::{HashMap, HashSet};

use ratatui_core::layout::{Position, Rect};

use super::TestApp;
use crate::shared::MAX_NESTING;
use crate::tree::{NodeId, NodeKind, Tree};

/// Each cell of the screen with the containers under it, as a click
/// would find them: the topmost container drawn there and its ancestors.
pub(crate) struct Paint {
    area: Rect,
    /// What's drawn, in drawing order, so the last one over a cell is
    /// what a click there hits.
    drawn: Vec<Drawn>,
    /// Ancestors down to the container itself, the view's root first.
    trails: Vec<Vec<NodeId>>,
    /// Where each container shows, its first placement for a shared one.
    shown: HashMap<NodeId, Rect>,
    /// Shared containers shown at a size they weren't last laid out at,
    /// so what's inside them can't be placed.
    unsure: HashSet<NodeId>,
}

/// A container where it shows on screen.
struct Drawn {
    rect: Rect,
    /// Its trail in `Paint::trails`.
    trail: usize,
    /// A shared container placed at another size than it was last laid
    /// out at, where rects can't say what's inside.
    unknown: bool,
}

impl Paint {
    /// The screen of `t` as its last layout left it.
    pub(crate) fn new(t: &TestApp) -> Self {
        let area = t.buf.area;
        let mut paint = Self {
            area,
            drawn: Vec::new(),
            trails: Vec::new(),
            shown: HashMap::new(),
            unsure: HashSet::new(),
        };
        let tree = &t.kernel.tree;
        let root = t.kernel.views[t.view].root;
        paint.visit(tree, root, (0, 0), area, &mut Vec::new(), 0);
        paint
    }

    /// Notes `id` and what's under it in drawing order. `offset` takes
    /// the node's coordinates to the screen's, `clip` is what its parent
    /// shows.
    fn visit(
        &mut self,
        tree: &Tree,
        id: NodeId,
        offset: (i32, i32),
        clip: Rect,
        trail: &mut Vec<NodeId>,
        nesting: u8,
    ) {
        let Some(node) = tree.get(id) else {
            return;
        };
        if node.hidden {
            return;
        }
        // A row cut by a scroll is laid out at its own origin, and shows
        // part of itself at `on`.
        let (offset, clip) = match node.shown {
            Some(shown) => {
                let on = clip.intersection(shift(shown.on, offset));
                if on.is_empty() {
                    return;
                }
                let offset = (
                    offset.0 + i32::from(shown.on.x) - i32::from(shown.from.0),
                    offset.1 + i32::from(shown.on.y) - i32::from(shown.from.1),
                );
                (offset, on)
            }
            None => (offset, clip),
        };
        if node.rect.is_empty() {
            return;
        }
        let rect = clip.intersection(shift(node.rect, offset));
        if rect.is_empty() {
            return;
        }
        trail.push(id);
        self.shown.entry(id).or_insert(rect);
        self.trails.push(trail.clone());
        let at = self.drawn.len();
        self.drawn.push(Drawn {
            rect,
            trail: self.trails.len() - 1,
            unknown: false,
        });
        if node.failed.is_none() {
            if let NodeKind::Mount(shared) = node.kind {
                if let Some(holder) = tree.holder(shared).filter(|_| nesting < MAX_NESTING) {
                    let laid = tree.node(holder).rect;
                    if (laid.width, laid.height) == (node.rect.width, node.rect.height) {
                        let offset = (
                            offset.0 + i32::from(node.rect.x) - i32::from(laid.x),
                            offset.1 + i32::from(node.rect.y) - i32::from(laid.y),
                        );
                        self.visit(tree, holder, offset, rect, trail, nesting + 1);
                    } else {
                        self.drawn[at].unknown = true;
                        self.unsure.insert(holder);
                    }
                }
            } else {
                for child in &node.children {
                    self.visit(tree, *child, offset, rect, trail, nesting);
                }
            }
        }
        trail.pop();
    }

    /// The containers under `(x, y)`, the view's root first. `None` where
    /// nothing is, or where the model can't tell.
    pub(crate) fn at(&self, x: u16, y: u16) -> Option<&[NodeId]> {
        let cell = Position { x, y };
        let drawn = self
            .drawn
            .iter()
            .rev()
            .find(|drawn| drawn.rect.contains(cell))?;
        (!drawn.unknown).then(|| self.trails[drawn.trail].as_slice())
    }

    /// Whether what's in the shared container held by `holder` shows
    /// somewhere the model can't place.
    pub(crate) fn unsure(&self, holder: NodeId) -> bool {
        self.unsure.contains(&holder)
    }

    /// Where container `id` shows on screen, nothing when it doesn't.
    pub(crate) fn shown(&self, id: NodeId) -> Option<Rect> {
        self.shown.get(&id).copied()
    }

    /// Every cell on screen, top row first.
    pub(crate) fn cells(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        cells(self.area)
    }

    /// A cell whose click focuses `id` with `modal` open: its middle if
    /// that will do, else the first that does.
    pub(crate) fn cell_for(
        &self,
        tree: &Tree,
        id: NodeId,
        modal: Option<NodeId>,
    ) -> Option<(u16, u16)> {
        let rect = self.shown(id)?;
        let middle = (rect.x + rect.width / 2, rect.y + rect.height / 2);
        let hits = |(x, y): &(u16, u16)| {
            self.at(*x, *y)
                .is_some_and(|trail| click_target(tree, trail, modal) == Some(id))
        };
        if hits(&middle) {
            return Some(middle);
        }
        // Something drawn after it and not inside it may cover it whole.
        let own = self
            .drawn
            .iter()
            .position(|drawn| self.trails[drawn.trail].last() == Some(&id))?;
        let covered = self.drawn[own + 1..].iter().any(|drawn| {
            drawn.rect.intersection(rect) == rect && !self.trails[drawn.trail].contains(&id)
        });
        if covered {
            return None;
        }
        cells(rect).find(|cell| hits(cell))
    }

    /// [`Paint::cell_for`], on a cell shown through every placement in
    /// `through`, so a click there reaches `id` the way focus did.
    pub(crate) fn cell_through(
        &self,
        tree: &Tree,
        id: NodeId,
        modal: Option<NodeId>,
        through: &[NodeId],
    ) -> Option<(u16, u16)> {
        if through.is_empty() {
            return self.cell_for(tree, id, modal);
        }
        self.cells().find(|(x, y)| {
            self.at(*x, *y).is_some_and(|trail| {
                click_target(tree, trail, modal) == Some(id)
                    && through.iter().all(|mount| trail.contains(mount))
            })
        })
    }

    /// The `n`th focusable, counted round, that a click can reach, and
    /// where to click it.
    pub(crate) fn clickable(&self, t: &TestApp, n: u16) -> Option<(u16, u16)> {
        let tree = &t.kernel.tree;
        let modal = top_modal(t);
        let cells: Vec<(u16, u16)> = focusables(tree, view_root(t))
            .into_iter()
            .filter_map(|id| self.cell_for(tree, id, modal))
            .collect();
        if cells.is_empty() {
            return None;
        }
        cells.get(usize::from(n) % cells.len()).copied()
    }
}

/// The cells of `rect`, top row first.
fn cells(rect: Rect) -> impl Iterator<Item = (u16, u16)> {
    (rect.top()..rect.bottom()).flat_map(move |y| (rect.left()..rect.right()).map(move |x| (x, y)))
}

/// `rect` moved by `offset`, cut to where cells can be.
fn shift(rect: Rect, offset: (i32, i32)) -> Rect {
    let left = i32::from(rect.x) + offset.0;
    let top = i32::from(rect.y) + offset.1;
    let right = left + i32::from(rect.width);
    let bottom = top + i32::from(rect.height);
    let fit = |n: i32| u16::try_from(n.clamp(0, i32::from(u16::MAX))).unwrap_or(0);
    let (left, top) = (fit(left), fit(top));
    Rect::new(
        left,
        top,
        fit(right).saturating_sub(left),
        fit(bottom).saturating_sub(top),
    )
}

/// What a click on a cell with `trail` under it focuses: the deepest
/// focusable, inside `modal` when one is open. `None` when the click is
/// outside the modal or nothing there takes focus.
pub(crate) fn click_target(tree: &Tree, trail: &[NodeId], modal: Option<NodeId>) -> Option<NodeId> {
    let from = match modal {
        Some(modal) => trail.iter().position(|id| *id == modal)?,
        None => 0,
    };
    trail[from..]
        .iter()
        .rev()
        .copied()
        .find(|id| tree.get(*id).is_some_and(|node| node.focusable))
}

/// The deepest scrolling container in `trail`.
pub(crate) fn scroller_in(tree: &Tree, trail: &[NodeId]) -> Option<NodeId> {
    trail
        .iter()
        .rev()
        .copied()
        .find(|id| tree.get(*id).is_some_and(|node| node.scroll.is_some()))
}

/// The root of the app's view.
pub(crate) fn view_root(t: &TestApp) -> NodeId {
    t.kernel.views[t.view].root
}

/// The focused container, as the kernel has it.
pub(crate) fn focus(t: &TestApp) -> Option<NodeId> {
    t.kernel.views[t.view].focus.node
}

/// The modal drawn on top, the last shown in tree order that the kernel
/// has open, whichever opened last.
pub(crate) fn top_modal(t: &TestApp) -> Option<NodeId> {
    let open = &t.kernel.views[t.view].focus.modals;
    modals(&t.kernel.tree, view_root(t))
        .into_iter()
        .rev()
        .find(|shown| open.iter().any(|(modal, _)| modal == shown))
}

/// The focusables under `from`, `from` too, in tree order: hidden ones,
/// those a layout gave no room and what's inside a failed container
/// left out, a shared container counted at its first placement.
pub(crate) fn focusables(tree: &Tree, from: NodeId) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    collect(tree, from, &mut seen, &mut |id| {
        if tree.node(id).focusable {
            found.push(id);
        }
    });
    found
}

/// What's shown under `from`, `from` too, in tree order: a shared
/// container's nodes at the placement it counts at, every placement
/// itself.
pub(crate) fn shown_in_order(tree: &Tree, from: NodeId) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    collect(tree, from, &mut seen, &mut |id| found.push(id));
    found
}

/// The modals shown under `from`, in tree order.
pub(crate) fn modals(tree: &Tree, from: NodeId) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    collect(tree, from, &mut seen, &mut |id| {
        if tree.node(id).modal {
            found.push(id);
        }
    });
    found
}

/// Visits what's shown under `id` in tree order, into placements the
/// first time each shared container comes up.
fn collect(tree: &Tree, id: NodeId, seen: &mut HashSet<NodeId>, visit: &mut impl FnMut(NodeId)) {
    let picked = picked(tree, id);
    collect_at(tree, id, &picked, seen, visit);
}

fn collect_at(
    tree: &Tree,
    id: NodeId,
    picked: &HashMap<NodeId, NodeId>,
    seen: &mut HashSet<NodeId>,
    visit: &mut impl FnMut(NodeId),
) {
    let Some(node) = tree.get(id) else {
        return;
    };
    if node.hidden || no_room(tree, id) {
        return;
    }
    // One with no room where its shared container counts is visited at
    // the placement that gives it room.
    if !tree.room_at.contains_key(&id) {
        visit(id);
    }
    if node.failed.is_some() {
        return;
    }
    if let NodeKind::Mount(shared) = node.kind {
        for there in tree.room_by_mount.get(&id).into_iter().flatten() {
            if tree.get(*there).is_some() {
                visit(*there);
            }
        }
        if let Some(holder) = tree.holder(shared)
            && picked.get(&holder).is_none_or(|at| *at == id)
            && seen.insert(holder)
        {
            collect_at(tree, holder, picked, seen, visit);
        }
        return;
    }
    for child in &node.children {
        collect_at(tree, *child, picked, seen, visit);
    }
}

/// The shared containers under `from` placed only in rows, where a row
/// before the first one mounted isn't mounted, so it may hold a
/// placement they count at once Tab mounts it.
pub(crate) fn unplaced(tree: &Tree, from: NodeId) -> Vec<NodeId> {
    let mut found = Vec::new();
    for (holder, mount) in picked(tree, from) {
        let mut at = mount;
        // The row the placement is in, and its scrolling container.
        let row = loop {
            let Some(parent) = tree.get(at).and_then(|node| node.parent) else {
                break None;
            };
            if tree.node(parent).scroll.is_some() {
                break Some((parent, tree.node(at).row));
            }
            at = parent;
        };
        let Some((scroller, row)) = row else {
            continue;
        };
        let mounted: HashSet<u64> = tree
            .node(scroller)
            .children
            .iter()
            .map(|child| tree.node(*child).row)
            .collect();
        if (0..row).any(|earlier| !mounted.contains(&earlier)) {
            found.push(holder);
        }
    }
    found
}

/// Where each shared container under `from` counts: the first placement
/// that shows and isn't in a scrolling container's rows, else the first
/// in rows. Rows come and go with the window, so a placement outside
/// them is the one that stays put.
pub(crate) fn picked(tree: &Tree, from: NodeId) -> HashMap<NodeId, NodeId> {
    fn look(
        tree: &Tree,
        id: NodeId,
        in_rows: bool,
        entered: &mut HashSet<NodeId>,
        found: &mut HashMap<NodeId, (NodeId, Option<NodeId>)>,
    ) {
        let Some(node) = tree.get(id) else {
            return;
        };
        if node.hidden || no_room(tree, id) {
            return;
        }
        if let NodeKind::Mount(shared) = node.kind {
            if let Some(holder) = tree.holder(shared) {
                let first = found.entry(holder).or_insert((id, None));
                if !in_rows && first.1.is_none() {
                    first.1 = Some(id);
                }
                if entered.insert(holder) {
                    look(tree, holder, in_rows, entered, found);
                }
            }
            return;
        }
        if node.failed.is_some() {
            return;
        }
        let in_rows = in_rows || node.scroll.is_some();
        for child in &node.children {
            look(tree, *child, in_rows, entered, found);
        }
    }
    let mut found = HashMap::new();
    look(tree, from, false, &mut HashSet::new(), &mut found);
    found
        .into_iter()
        .map(|(holder, (first, outside))| (holder, outside.unwrap_or(first)))
        .collect()
}

/// Whether the last layout gave `id` no room, which hides it.
pub(crate) fn no_room(tree: &Tree, id: NodeId) -> bool {
    tree.get(id)
        .is_some_and(|node| node.arranged.is_some() && node.rect.is_empty())
        && !tree.room_at.contains_key(&id)
}

/// `id` and what's above it, nearest first, up to the view's `root`
/// when it's shown there. From a shared container it goes on from its
/// first placement in the view.
pub(crate) fn trail(tree: &Tree, root: NodeId, id: NodeId) -> Vec<NodeId> {
    let mut trail = Vec::new();
    // A focusable with no room where its shared container counts goes up
    // through the placement that gives it room.
    let prefer = tree.room_at.get(&id).copied();
    let mut at = tree.get(id).map(|_| id);
    while let Some(id) = at {
        if trail.contains(&id) {
            break;
        }
        trail.push(id);
        let node = tree.node(id);
        at = match node.parent {
            Some(parent) => Some(parent),
            None if id != root => prefer
                .filter(|mount| {
                    matches!(
                        tree.get(*mount).map(|node| &node.kind),
                        Some(NodeKind::Mount(shared)) if tree.holder(*shared) == Some(id)
                    )
                })
                .or_else(|| first_placement(tree, root, id)),
            None => None,
        };
    }
    trail
}

/// The placement the shared container under `holder` counts at, see
/// [`picked`].
fn first_placement(tree: &Tree, root: NodeId, holder: NodeId) -> Option<NodeId> {
    picked(tree, root).get(&holder).copied()
}

/// The focused container and what's above it, nearest first, up to the
/// view's root. A shared container is shown in several places and focus
/// went in through one of them: inside the focus scope Tab was in, the
/// open modal, or where it was clicked. That's the kernel's to say, so
/// its trail is followed where it goes up from a shared container to a
/// placement of it that shows, and the first placement taken where it
/// doesn't.
pub(crate) fn focus_trail(t: &TestApp) -> Vec<NodeId> {
    let tree = &t.kernel.tree;
    let root = view_root(t);
    let Some(focus) = focus(t) else {
        return Vec::new();
    };
    let said = &t.kernel.views[t.view].focus.trail;
    let mut trail = Vec::new();
    let mut at = tree.get(focus).map(|_| focus);
    while let Some(id) = at {
        if trail.contains(&id) {
            break;
        }
        trail.push(id);
        let node = tree.node(id);
        at = match node.parent {
            Some(parent) => Some(parent),
            None if id != root => said
                .iter()
                .position(|said| *said == id)
                .and_then(|at| said.get(at + 1))
                .copied()
                .filter(|mount| placement_of(tree, root, *mount, id))
                .or_else(|| first_placement(tree, root, id)),
            None => None,
        };
    }
    trail
}

/// Whether `mount` is a placement of the shared container under
/// `holder` that shows in the view rooted at `root`.
fn placement_of(tree: &Tree, root: NodeId, mount: NodeId, holder: NodeId) -> bool {
    let Some(node) = tree.get(mount) else {
        return false;
    };
    let NodeKind::Mount(shared) = node.kind else {
        return false;
    };
    if tree.holder(shared) != Some(holder) {
        return false;
    }
    let mut seen = HashSet::new();
    let mut shows = false;
    collect(tree, root, &mut seen, &mut |id| shows |= id == mount);
    shows
}

/// Where Tab moves with focus on `focus`: the innermost focus scope
/// around it, the open modal over any scope outside it, else the root.
pub(crate) fn scope(t: &TestApp, focus: Option<NodeId>) -> NodeId {
    let tree = &t.kernel.tree;
    let root = view_root(t);
    let modal = top_modal(t);
    let around = match focus {
        Some(at) if Some(at) == self::focus(t) => focus_trail(t),
        Some(at) => trail(tree, root, at),
        None => Vec::new(),
    };
    let scope = around.into_iter().find(|id| tree.node(*id).focus_scope);
    match (modal, scope) {
        (Some(modal), Some(scope)) if trail(tree, root, scope).contains(&modal) => scope,
        (Some(modal), _) => modal,
        (None, scope) => scope.unwrap_or(root),
    }
}

/// The path of node `id`, or a note that it's gone.
pub(crate) fn path(tree: &Tree, id: NodeId) -> String {
    tree.get(id)
        .map_or_else(|| "(gone)".to_owned(), |node| node.path.to_string())
}
