//! What the screen should show, worked out from the tree without asking
//! the kernel: which container each cell belongs to, and which
//! focusables Tab should reach. The checks hold the kernel's answers up
//! against these.
//!
//! Where a shared container's nodes are at each placement path is the
//! layout's to say, so that's read from what the view's last layout
//! noted. Where each counts and which placement Tab stops at is worked
//! out here, from the rules in docs/kernel/views.md.

// Without the `testing` feature only clicks on focusables use it.
#![cfg_attr(not(feature = "testing"), allow(dead_code))]

use std::collections::{HashMap, HashSet};

use ratatui_core::layout::{Position, Rect};

use super::TestApp;
use crate::placing::{PathId, Placing, VIEW};
use crate::tree::{NodeId, NodeKind, Shown, Tree};

/// A node at a placement path.
pub(crate) type At = (NodeId, PathId);

/// Each cell of the screen with the containers under it, as a click
/// would find them: the topmost container drawn there and its ancestors.
pub(crate) struct Paint {
    area: Rect,
    /// What's drawn, in drawing order, so the last one over a cell is
    /// what a click there hits.
    drawn: Vec<Drawn>,
    /// Ancestors down to the container itself, the view's root first.
    trails: Vec<Vec<NodeId>>,
    /// Where each container first shows.
    shown: HashMap<NodeId, Rect>,
}

/// A container where it shows on screen.
struct Drawn {
    rect: Rect,
    /// Its trail in `Paint::trails`.
    trail: usize,
    /// Whether a click lands on it, by the kernel's own rule.
    solid: bool,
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
        };
        let tree = &t.kernel.tree;
        let root = view_root(t);
        let placing = tree.placing(root);
        paint.visit(tree, placing, (root, VIEW), (0, 0), area, &mut Vec::new());
        paint
    }

    /// Notes `id` at path `p` and what's under it in drawing order.
    /// `offset` takes the node's coordinates to the screen's, `clip` is
    /// what its parent shows.
    fn visit(
        &mut self,
        tree: &Tree,
        placing: &Placing,
        (id, p): At,
        offset: (i32, i32),
        clip: Rect,
        trail: &mut Vec<NodeId>,
    ) {
        let Some(node) = tree.get(id) else {
            return;
        };
        if node.hidden {
            return;
        }
        let Some((rect, shown)) = laid_out(tree, placing, (id, p)) else {
            return;
        };
        // A row cut by a scroll is laid out at its own origin, and shows
        // part of itself at `on`.
        let (offset, clip) = match shown {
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
        if rect.is_empty() {
            return;
        }
        let on_screen = clip.intersection(shift(rect, offset));
        if on_screen.is_empty() {
            return;
        }
        trail.push(id);
        self.shown.entry(id).or_insert(on_screen);
        self.trails.push(trail.clone());
        self.drawn.push(Drawn {
            rect: on_screen,
            trail: self.trails.len() - 1,
            solid: tree.solid(id),
        });
        if node.failed.is_none() {
            if matches!(node.kind, NodeKind::Mount(_)) {
                // The container is laid out in the placement's rect, in
                // the same coordinates.
                if let Some(q) = placing.child(p, id)
                    && let Some(path) = placing.path(q)
                {
                    self.visit(tree, placing, (path.holder, q), offset, on_screen, trail);
                }
            } else {
                for child in &node.children {
                    self.visit(tree, placing, (*child, p), offset, on_screen, trail);
                }
            }
        }
        trail.pop();
    }

    /// The containers a click at `(x, y)` goes down through, the view's
    /// root first. `None` where nothing is. As the kernel's hit test has
    /// it, a container drawn last there with nothing that draws or hears
    /// the mouse under the point, a closed panel laid over a stack say,
    /// lets the click through to what was drawn before it.
    pub(crate) fn at(&self, x: u16, y: u16) -> Option<&[NodeId]> {
        let cell = Position { x, y };
        let mut under = self
            .drawn
            .iter()
            .rev()
            .filter(|drawn| drawn.rect.contains(cell));
        let top = under.next()?;
        let mut hollow: Vec<NodeId> = Vec::new();
        for drawn in std::iter::once(top).chain(under) {
            let trail = &self.trails[drawn.trail];
            if trail.iter().any(|id| hollow.contains(id)) {
                continue;
            }
            if drawn.solid {
                return Some(trail.as_slice());
            }
            // Nothing deeper took it, so neither does this one.
            hollow.extend(trail.last());
        }
        // Nothing solid at all: the root takes it, as the kernel's does.
        let root = self.drawn.iter().find(|drawn| drawn.rect.contains(cell))?;
        Some(self.trails[root.trail].as_slice())
    }

    /// Where container `id` first shows on screen, nothing when it
    /// doesn't.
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
        let cells: Vec<(u16, u16)> = at_home(t, (view_root(t), VIEW))
            .into_iter()
            .filter_map(|id| self.cell_for(tree, id, modal))
            .collect();
        if cells.is_empty() {
            return None;
        }
        cells.get(usize::from(n) % cells.len()).copied()
    }
}

/// Where node `id` was laid out at path `p`, and where it shows if it's
/// a scrolled row: its own rect in the view's tree, what the layout
/// noted in a shared container. `None` where it got no room.
fn laid_out(tree: &Tree, placing: &Placing, (id, p): At) -> Option<(Rect, Option<Shown>)> {
    let node = tree.get(id)?;
    if p == VIEW {
        return Some((node.rect, node.shown));
    }
    let spot = placing.spot(p, id)?;
    Some((spot.rect, spot.shown))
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
    modals(t)
        .into_iter()
        .rev()
        .find(|shown| open.iter().any(|(modal, _)| modal == shown))
}

/// Whether `id` at path `p` got room: its own rect in the view's tree,
/// a spot the layout noted in a shared container.
pub(crate) fn room(t: &TestApp, (id, p): At) -> bool {
    let tree = &t.kernel.tree;
    let placing = tree.placing(view_root(t));
    laid_out(tree, placing, (id, p)).is_some_and(|(rect, _)| {
        !rect.is_empty() || tree.get(id).is_some_and(|node| node.arranged.is_none())
    })
}

/// What's shown under `from` in tree order, `from` too, each at its
/// path: into every placement that shows its container, each placement
/// itself too. Hidden ones, those a layout gave no room and what's
/// inside a failed container are left out.
fn expand(t: &TestApp, from: At) -> Vec<At> {
    walk(t, from).into_iter().map(|(at, _)| at).collect()
}

/// The innermost scrolling container's row a node is in, at its path.
type Row = Option<At>;

/// [`expand`], each with the row it's in under `from`.
fn walk(t: &TestApp, from: At) -> Vec<(At, Row)> {
    let tree = &t.kernel.tree;
    let placing = tree.placing(view_root(t));
    let mut found = Vec::new();
    let mut stack = vec![(from, None)];
    while let Some(((id, p), row)) = stack.pop() {
        let Some(node) = tree.get(id) else {
            continue;
        };
        if node.hidden || !room(t, (id, p)) {
            continue;
        }
        found.push(((id, p), row));
        if node.failed.is_some() {
            continue;
        }
        if matches!(node.kind, NodeKind::Mount(_)) {
            if let Some(q) = placing.child(p, id)
                && let Some(path) = placing.path(q)
            {
                stack.push(((path.holder, q), row));
            }
            continue;
        }
        let scrolls = node.scroll.is_some();
        stack.extend(node.children.iter().rev().map(|child| {
            let row = if scrolls { Some((*child, p)) } else { row };
            ((*child, p), row)
        }));
    }
    found
}

/// The Tab stops under `from` in order, as docs/kernel/views.md has
/// them: a control in a shared container once, at the first placement
/// that shows it outside scrolling rows, else once in each row that
/// places it, at the first placement there.
pub(crate) fn stops(t: &TestApp, from: At) -> Vec<At> {
    let tree = &t.kernel.tree;
    let walked: Vec<(At, Row)> = walk(t, from)
        .into_iter()
        .filter(|((id, _), _)| tree.node(*id).focusable)
        .collect();
    let outside: HashSet<NodeId> = walked
        .iter()
        .filter(|(_, row)| row.is_none())
        .map(|((id, _), _)| *id)
        .collect();
    let mut seen = HashSet::new();
    walked
        .into_iter()
        .filter(|((id, _), row)| {
            if outside.contains(id) {
                row.is_none() && seen.insert((*id, None))
            } else {
                seen.insert((*id, *row))
            }
        })
        .map(|(at, _)| at)
        .collect()
}

/// A stop told apart from the same control at another placement: the
/// paths of it and what's above it, up through its placements.
pub(crate) fn stop_key(tree: &Tree, trail: &[NodeId]) -> String {
    let paths: Vec<String> = trail.iter().map(|id| path(tree, *id)).collect();
    paths.join(" < ")
}

/// The key of the stop focus is at, see [`stop_key`].
pub(crate) fn focus_key(t: &TestApp) -> Option<String> {
    focus(t)?;
    Some(stop_key(&t.kernel.tree, &focus_trail(t)))
}

/// The keys of [`stops`] under `from`.
pub(crate) fn stop_keys(t: &TestApp, from: At) -> Vec<String> {
    stops(t, from)
        .into_iter()
        .map(|at| stop_key(&t.kernel.tree, &trail_at(t, at)))
        .collect()
}

/// Where each shared container in `shown`, what's shown under a scope in
/// tree order, counts: its first path that isn't in a scrolling
/// container's rows, else its first. Rows come and go with the window,
/// so a placement outside them is the one that stays put.
fn counted(t: &TestApp, shown: &[At]) -> HashMap<NodeId, PathId> {
    let placing = t.kernel.tree.placing(view_root(t));
    let mut found: HashMap<NodeId, (PathId, Option<PathId>)> = HashMap::new();
    let mut seen = HashSet::new();
    for (_, p) in shown {
        let Some(path) = placing.path(*p).filter(|_| seen.insert(*p)) else {
            continue;
        };
        let first = found.entry(path.holder).or_insert((*p, None));
        if !path.in_rows && first.1.is_none() {
            first.1 = Some(*p);
        }
    }
    found
        .into_iter()
        .map(|(holder, (first, outside))| (holder, outside.unwrap_or(first)))
        .collect()
}

/// Where each node in `shown` that's in a shared container is at home:
/// where its container counts if it shows there, else the first path
/// that shows it. The scope's own nodes, at `scope_path`, are at home
/// there.
fn homes(t: &TestApp, shown: &[At], scope_path: PathId) -> HashMap<NodeId, PathId> {
    homes_by(t, shown, scope_path, &counted(t, shown))
}

/// [`homes`], each shared container counting where `counted` says.
fn homes_by(
    t: &TestApp,
    shown: &[At],
    scope_path: PathId,
    counted: &HashMap<NodeId, PathId>,
) -> HashMap<NodeId, PathId> {
    let placing = t.kernel.tree.placing(view_root(t));
    let mut home = HashMap::new();
    for (id, p) in shown {
        if *p == scope_path {
            home.insert(*id, *p);
            continue;
        }
        let holder = placing.path(*p).map(|path| path.holder);
        if holder.and_then(|holder| counted.get(&holder)) == Some(p) {
            home.insert(*id, *p);
        }
    }
    for (id, p) in shown {
        home.entry(*id).or_insert(*p);
    }
    home
}

/// Each focusable under `from` once, where it's at home, in tree order.
/// What a scripted click counts, so a script found before keeps meaning
/// the same clicks.
fn at_home(t: &TestApp, from: At) -> Vec<NodeId> {
    let tree = &t.kernel.tree;
    let shown = expand(t, from);
    let home = homes(t, &shown, from.1);
    shown
        .into_iter()
        .filter(|(id, p)| home.get(id) == Some(p) && tree.node(*id).focusable)
        .map(|(id, _)| id)
        .collect()
}

/// The focusables under `from`, `from` too, in Tab order, one for each
/// of its [`stops`].
pub(crate) fn focusables(t: &TestApp, from: At) -> Vec<NodeId> {
    stops(t, from).into_iter().map(|(id, _)| id).collect()
}

/// What's shown under `from` in tree order, each at its path, every
/// placement itself too.
pub(crate) fn shown(t: &TestApp, from: At) -> Vec<At> {
    expand(t, from)
}

/// The modals shown in the view, in tree order.
pub(crate) fn modals(t: &TestApp) -> Vec<NodeId> {
    let tree = &t.kernel.tree;
    let mut found = Vec::new();
    for (id, _) in expand(t, (view_root(t), VIEW)) {
        if tree.node(id).modal && !found.contains(&id) {
            found.push(id);
        }
    }
    found
}

/// Where each shared container under `from` counts, by the placement
/// its path ends with.
pub(crate) fn picked(t: &TestApp, from: At) -> HashMap<NodeId, NodeId> {
    let placing = t.kernel.tree.placing(view_root(t));
    counted(t, &expand(t, from))
        .into_iter()
        .filter_map(|(holder, p)| Some((holder, placing.path(p)?.mount)))
        .collect()
}

/// The paths of the nodes with a way up to the view's root: the view's
/// own, room or not, and those of each shared container shown in it
/// that one of its placements there places.
pub(crate) fn in_view(t: &TestApp) -> HashSet<String> {
    let tree = &t.kernel.tree;
    let placing = tree.placing(view_root(t));
    let root = view_root(t);
    let shown = expand(t, (root, VIEW));
    // Each shared container's paths that show it.
    let mut paths: HashMap<NodeId, Vec<PathId>> = HashMap::new();
    for (id, p) in &shown {
        if tree.is_holder(*id) {
            paths.entry(*id).or_default().push(*p);
        }
    }
    // A node of one gets no room at any of them only when its room was
    // at a placement that went with the window since: nowhere to place,
    // as a container whose placements all went. Hidden or failed above
    // is still in view, it just doesn't show.
    let placed = |id: NodeId, top: NodeId, p: PathId| {
        if placing.spot(p, id).is_some() {
            return true;
        }
        let mut at = tree.get(id).and_then(|node| node.parent);
        let hidden = tree.node(id).hidden;
        let mut above = hidden;
        while let Some(up) = at {
            let node = tree.node(up);
            above |= node.hidden || node.failed.is_some();
            if up == top {
                break;
            }
            at = node.parent;
        }
        above
    };
    tree.nodes()
        .filter(|(id, _)| {
            let top = tree.top(*id);
            top == root
                || paths
                    .get(&top)
                    .is_some_and(|paths| paths.iter().any(|p| placed(*id, top, *p)))
        })
        .map(|(id, _)| path(tree, id))
        .collect()
}

/// The path `id` is at home at in the view, `None` when it's not shown.
pub(crate) fn home(t: &TestApp, id: NodeId) -> Option<PathId> {
    let tree = &t.kernel.tree;
    let root = view_root(t);
    if tree.top(id) == root {
        return Some(VIEW);
    }
    homes(t, &expand(t, (root, VIEW)), VIEW).get(&id).copied()
}

/// `id` and what's above it at path `p`, nearest first, up through the
/// placements on `p`.
pub(crate) fn trail_at(t: &TestApp, (id, p): At) -> Vec<NodeId> {
    let tree = &t.kernel.tree;
    let placing = tree.placing(view_root(t));
    let mut trail = Vec::new();
    let (mut at, mut p) = (Some(id), p);
    while let Some(id) = at {
        if trail.contains(&id) {
            break;
        }
        trail.push(id);
        at = match tree.node(id).parent {
            Some(parent) => Some(parent),
            None => placing
                .path(p)
                .filter(|path| path.holder == id)
                .map(|path| {
                    p = path.parent;
                    path.mount
                }),
        };
    }
    trail
}

/// `id` and what's above it, nearest first, up to the view's root when
/// it's shown there, through the placements it's at home at.
pub(crate) fn trail(t: &TestApp, id: NodeId) -> Vec<NodeId> {
    match home(t, id) {
        Some(p) => trail_at(t, (id, p)),
        None => trail_at(t, (id, VIEW)),
    }
}

/// The path at the start of `trail`, a node and what's above it up to
/// the view's root, through placements the layout found showing. `None`
/// when it isn't one.
pub(crate) fn path_of(t: &TestApp, trail: &[NodeId]) -> Option<PathId> {
    let tree = &t.kernel.tree;
    let placing = tree.placing(view_root(t));
    if trail.last() != Some(&view_root(t)) {
        return None;
    }
    let mut p = VIEW;
    for pair in trail.windows(2).rev() {
        let (below, above) = (pair[0], pair[1]);
        let node = tree.get(below)?;
        if node.parent == Some(above) {
            continue;
        }
        let q = placing.child(p, above)?;
        if placing.path(q)?.holder != below {
            return None;
        }
        p = q;
    }
    Some(p)
}

/// The focused container and what's above it, nearest first, up to the
/// view's root. A shared container is shown in several places and focus
/// went in through one of them: inside the focus scope Tab was in, the
/// open modal, or where it was clicked. That's the kernel's to say, so
/// its trail is taken when it goes up through placements that show, and
/// the way up from home where it doesn't.
pub(crate) fn focus_trail(t: &TestApp) -> Vec<NodeId> {
    let Some(focus) = focus(t) else {
        return Vec::new();
    };
    let said = &t.kernel.views[t.view].focus.trail;
    if said.first() == Some(&focus) && path_of(t, said).is_some() {
        return said.clone();
    }
    trail(t, focus)
}

/// Where Tab moves with focus on `focus`: the innermost focus scope
/// around it, the open modal over any scope outside it, else the root,
/// each at its path.
pub(crate) fn scope(t: &TestApp, focus: Option<NodeId>) -> At {
    let tree = &t.kernel.tree;
    let root = view_root(t);
    let modal = top_modal(t);
    let around = match focus {
        Some(at) if Some(at) == self::focus(t) => focus_trail(t),
        Some(at) => trail(t, at),
        None => Vec::new(),
    };
    let on_trail = |at: usize| {
        let p = path_of(t, &around[at..])
            .or_else(|| home(t, around[at]))
            .unwrap_or(VIEW);
        (around[at], p)
    };
    let scope = around.iter().position(|id| tree.node(*id).focus_scope);
    match (modal, scope) {
        (Some(modal), Some(at)) if around[at..].contains(&modal) => on_trail(at),
        (Some(modal), _) => match around.iter().position(|id| *id == modal) {
            Some(at) => on_trail(at),
            None => (modal, home(t, modal).unwrap_or(VIEW)),
        },
        (None, Some(at)) => on_trail(at),
        (None, None) => (root, VIEW),
    }
}

/// The path of node `id`, or a note that it's gone.
pub(crate) fn path(tree: &Tree, id: NodeId) -> String {
    tree.get(id)
        .map_or_else(|| "(gone)".to_owned(), |node| node.path.to_string())
}
