// SPDX-License-Identifier: GPL-3.0-or-later
//! A move that way through the tree, as i3 moves between its containers:
//! up from the focus to the first container with something that way, then
//! down into it. Going down, of things side by side along the move the
//! nearest is entered, and of things across it the one last focused. With
//! nothing further out it stays.

use ratatui_core::layout::Rect;

use crate::Kernel;
use crate::nav::Dir;
use crate::tree::NodeId;
use crate::view::ViewId;

/// The cells something takes across and down, from its first to past its
/// last. What's scrolled out of view is where it would be, so they run
/// past the screen, before its start too.
#[derive(Clone, Copy, Debug)]
struct Place {
    x: (i32, i32),
    y: (i32, i32),
}

impl Place {
    /// `r`, moved by `by`.
    fn of(r: Rect, by: (i32, i32)) -> Self {
        Self {
            x: (i32::from(r.left()) + by.0, i32::from(r.right()) + by.0),
            y: (i32::from(r.top()) + by.1, i32::from(r.bottom()) + by.1),
        }
    }

    fn union(self, other: Self) -> Self {
        let both = |a: (i32, i32), b: (i32, i32)| (a.0.min(b.0), a.1.max(b.1));
        Self {
            x: both(self.x, other.x),
            y: both(self.y, other.y),
        }
    }

    /// The part of it in `view`, all of `view` when none is.
    fn seen_in(self, view: Self) -> Self {
        let part = |a: (i32, i32), b: (i32, i32)| (a.0.max(b.0), a.1.min(b.1));
        let (x, y) = (part(self.x, view.x), part(self.y, view.y));
        if x.0 < x.1 && y.0 < y.1 {
            Self { x, y }
        } else {
            view
        }
    }
}

/// Something that takes the focus: itself, what it's in from the root
/// down, itself last, and where it is as seen from each of those. From
/// inside a scrolling container that's its place among the rows, from
/// outside the part in view.
struct Stop {
    id: NodeId,
    down: Vec<NodeId>,
    seen: Vec<Place>,
}

impl Stop {
    /// Where it is as seen from `round`, and the child of it it's under.
    fn under(&self, round: NodeId) -> Option<(NodeId, Place)> {
        let at = self.down.iter().position(|id| *id == round)?;
        Some((*self.down.get(at + 1)?, self.seen[at]))
    }
}

/// The stops under one child of a container, and the room they take.
struct Branch<'a> {
    stops: Vec<&'a Stop>,
    place: Place,
}

impl Kernel {
    /// Moves the focus in `view` that way through the tree, as i3 does.
    /// Up to the nearest container round it with something that way that
    /// lines up, then down into that: to the nearest of what's side by
    /// side that way, and to where the focus last was of what's across
    /// it. At the outer edge it stays. Whether it moved.
    pub fn focus_toward(&mut self, view: ViewId, dir: Dir) -> bool {
        let Some(v) = self.views.get(view) else {
            return false;
        };
        let (root, trail) = (v.root, v.focus.trail.clone());
        let shown = trail.first().and_then(|id| self.tree.get(*id));
        if shown.is_none_or(|node| node.rect.is_empty()) {
            return false;
        }
        let mut from = self.seen(&trail);
        from.reverse();
        let stops = self.stops_round(view, root);
        let to = up_and_down(&stops, &v.nav.recent, &trail, &from, dir);
        self.land(view, to)
    }

    /// Everything shown that takes the focus, inside the open modal when
    /// there's one, in the tree's order: of two as near, the first is
    /// taken, the same one each run.
    fn stops_round(&self, view: ViewId, root: NodeId) -> Vec<Stop> {
        let modal = self.top_modal(view);
        let order = self.tree.order([root]);
        let mut stops: Vec<Stop> = self
            .tree
            .nodes()
            .filter(|(id, node)| {
                node.focusable && !node.rect.is_empty() && self.tree.can_focus(root, *id)
            })
            .map(|(id, _)| (id, self.tree.trail(Some(root), id)))
            .filter(|(_, trail)| modal.is_none_or(|m| trail.contains(&m)))
            .map(|(id, trail)| {
                let seen = self.seen(&trail);
                let down = trail.into_iter().rev().collect();
                Stop { id, down, seen }
            })
            .collect();
        stops.sort_by_key(|stop| order.get(&stop.id).copied());
        stops
    }

    /// Where the first of `trail` is as seen from each of it, from the
    /// root down. A row that's cut or out of view is laid out at its own
    /// origin, so each is moved to where it is among the rows.
    fn seen(&self, trail: &[NodeId]) -> Vec<Place> {
        let mut by = (0, 0);
        let mut places = Vec::with_capacity(trail.len());
        let mut above: Option<&crate::tree::Node> = None;
        for node in trail.iter().rev().filter_map(|id| self.tree.get(*id)) {
            if node.shown.is_some()
                && let Some(parent) = above
                && let Some(scroller) = &parent.scroll
            {
                let (x, y) = scroller.row_start(node.row);
                by.0 += i32::from(parent.rect.x) + x;
                by.1 += i32::from(parent.rect.y) + y;
            }
            places.push((Place::of(node.rect, by), node.scroll.is_some()));
            above = Some(node);
        }
        let Some((mut seen, _)) = places.last().copied() else {
            return Vec::new();
        };
        let last = places.len() - 1;
        let mut found: Vec<Place> = places
            .iter()
            .enumerate()
            .rev()
            .map(|(i, (place, scrolls))| {
                let here = seen;
                if *scrolls && i < last {
                    seen = seen.seen_in(*place);
                }
                here
            })
            .collect();
        found.reverse();
        found
    }
}

/// Up `trail`, the focus first, to the first container with a branch that
/// way, and down that branch. `from` is where the focus is as seen from
/// each of `trail`.
fn up_and_down(
    stops: &[Stop],
    recent: &[NodeId],
    trail: &[NodeId],
    from: &[Place],
    dir: Dir,
) -> Option<NodeId> {
    for (pair, from) in trail.windows(2).zip(from.iter().skip(1).copied()) {
        let (mine, round) = (pair[0], pair[1]);
        let mut branches = branches(stops.iter(), round);
        let here = branches
            .iter()
            .position(|(child, _)| *child == mine)
            .map_or(from, |at| branches.remove(at).1.place.union(from));
        let next = branches
            .into_iter()
            .filter_map(|(child, branch)| {
                let gap = ahead(here, branch.place, dir)?;
                let (apart, off) = across(from, branch.place, dir);
                Some(((apart > 0, gap, apart, off), child, branch))
            })
            .min_by_key(|(how, _, _)| *how);
        if let Some((_, child, branch)) = next {
            return Some(down_into(child, branch, recent, from, dir));
        }
    }
    // What floats over the page overlaps it, so no container has the one
    // beside the other: the nearest stop that lines up.
    let (focus, from) = (trail.first()?, *from.last()?);
    stops
        .iter()
        .filter(|stop| !stop.down.contains(focus) && !trail.contains(&stop.id))
        .filter_map(|stop| {
            let place = *stop.seen.first()?;
            let gap = ahead(from, place, dir)?;
            Some(((gap, across(from, place, dir)), stop.id))
        })
        .min_by_key(|(how, _)| *how)
        .map(|(_, id)| id)
}

/// Down from `at` to the one of `branch`'s stops the focus goes to.
fn down_into(
    mut at: NodeId,
    mut branch: Branch<'_>,
    recent: &[NodeId],
    from: Place,
    dir: Dir,
) -> NodeId {
    // Later is focused later; none was never.
    let last = |stops: &[&Stop]| {
        stops
            .iter()
            .filter_map(|stop| recent.iter().rposition(|id| *id == stop.id))
            .max()
    };
    loop {
        // The container takes the focus itself, unless it was last on
        // something inside.
        let own = branch.stops.iter().any(|stop| stop.id == at);
        if own && last(&branch.stops) == recent.iter().rposition(|id| *id == at) {
            return at;
        }
        let inside = branches(branch.stops.iter().copied(), at);
        let nearest = |one: &Branch<'_>| {
            !inside
                .iter()
                .any(|(_, other)| ahead(other.place, one.place, dir).is_some())
        };
        let next = inside
            .iter()
            .enumerate()
            .filter(|(_, (_, one))| nearest(one))
            .min_by_key(|(i, (_, one))| {
                let (apart, off) = across(from, one.place, dir);
                (std::cmp::Reverse(last(&one.stops)), apart, off, *i)
            })
            .map(|(i, _)| i);
        let Some(next) = next else {
            return at;
        };
        (at, branch) = inside.into_iter().nth(next).unwrap_or_else(|| {
            unreachable!("it was just found there");
        });
    }
}

/// `stops` under container `round`, by which child of it they're under.
/// `round` itself is under none.
fn branches<'a>(stops: impl Iterator<Item = &'a Stop>, round: NodeId) -> Vec<(NodeId, Branch<'a>)> {
    let mut found: Vec<(NodeId, Branch<'a>)> = Vec::new();
    for stop in stops {
        let Some((child, place)) = stop.under(round) else {
            continue;
        };
        if let Some((_, branch)) = found.iter_mut().find(|(id, _)| *id == child) {
            branch.place = branch.place.union(place);
            branch.stops.push(stop);
        } else {
            found.push((
                child,
                Branch {
                    stops: vec![stop],
                    place,
                },
            ));
        }
    }
    found
}

/// How far ahead of `from` that way `to` starts, when it does and the two
/// line up. Sharing a border still counts as beside.
fn ahead(from: Place, to: Place, dir: Dir) -> Option<i32> {
    let gap = match dir {
        Dir::Right => to.x.0 - from.x.1,
        Dir::Left => from.x.0 - to.x.1,
        Dir::Down => to.y.0 - from.y.1,
        Dir::Up => from.y.0 - to.y.1,
    };
    // One cell over is a shared border, unless that's all there is of it.
    let thin = match dir {
        Dir::Left | Dir::Right => long(from.x).min(long(to.x)) < 2,
        Dir::Up | Dir::Down => long(from.y).min(long(to.y)) < 2,
    };
    let least = if thin { 0 } else { -1 };
    (gap >= least && across(from, to, dir).0 == 0).then_some(gap)
}

/// How far `to` is off to the side of a move that way from `from`: the
/// cells between them, `0` when they line up, and between their middles.
fn across(from: Place, to: Place, dir: Dir) -> (i32, i32) {
    let (a, b) = match dir {
        Dir::Left | Dir::Right => (from.y, to.y),
        Dir::Up | Dir::Down => (from.x, to.x),
    };
    // Spans that only touch don't line up: a cell apart.
    let apart = (a.0.max(b.0) - a.1.min(b.1) + 1).max(0);
    (apart, (a.0 + a.1 - b.0 - b.1).abs())
}

/// How many cells a span is long.
fn long(span: (i32, i32)) -> i32 {
    span.1 - span.0
}
