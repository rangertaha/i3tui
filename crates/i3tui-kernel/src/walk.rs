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

/// Something that takes the focus: itself, where it is, and what it's in
/// from the root down, itself last.
struct Stop {
    id: NodeId,
    rect: Rect,
    down: Vec<NodeId>,
}

/// The stops under one child of a container, and the room they take.
struct Branch<'a> {
    stops: Vec<&'a Stop>,
    rect: Rect,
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
        let Some(from) = trail
            .first()
            .and_then(|id| self.tree.get(*id))
            .map(|node| node.rect)
            .filter(|rect| !rect.is_empty())
        else {
            return false;
        };
        let stops = self.stops_round(view, root);
        let to = up_and_down(&stops, &v.nav.recent, &trail, from, dir);
        self.land(view, to)
    }

    /// Everything shown that takes the focus, inside the open modal when
    /// there's one.
    fn stops_round(&self, view: ViewId, root: NodeId) -> Vec<Stop> {
        let modal = self.top_modal(view);
        self.tree
            .nodes()
            .filter(|(id, node)| {
                node.focusable && !node.rect.is_empty() && self.tree.can_focus(root, *id)
            })
            .map(|(id, node)| {
                let mut down = self.tree.trail(Some(root), id);
                down.reverse();
                Stop {
                    id,
                    rect: node.rect,
                    down,
                }
            })
            .filter(|stop| modal.is_none_or(|m| stop.down.contains(&m)))
            .collect()
    }
}

/// Up `trail`, the focus first, to the first container with a branch that
/// way, and down that branch.
fn up_and_down(
    stops: &[Stop],
    recent: &[NodeId],
    trail: &[NodeId],
    from: Rect,
    dir: Dir,
) -> Option<NodeId> {
    for pair in trail.windows(2) {
        let (mine, round) = (pair[0], pair[1]);
        let mut branches = branches(stops.iter(), round);
        let here = branches
            .iter()
            .position(|(child, _)| *child == mine)
            .map_or(from, |at| branches.swap_remove(at).1.rect.union(from));
        let next = branches
            .into_iter()
            .filter_map(|(child, branch)| {
                let gap = ahead(here, branch.rect, dir)?;
                let (apart, off) = across(from, branch.rect, dir);
                Some(((apart > 0, gap, apart, off), child, branch))
            })
            .min_by_key(|(how, _, _)| *how);
        if let Some((_, child, branch)) = next {
            return Some(down_into(child, branch, recent, from, dir));
        }
    }
    // What floats over the page overlaps it, so no container has the one
    // beside the other: the nearest stop that lines up.
    let focus = trail.first()?;
    stops
        .iter()
        .filter(|stop| !stop.down.contains(focus) && !trail.contains(&stop.id))
        .filter_map(|stop| {
            let gap = ahead(from, stop.rect, dir)?;
            Some(((gap, across(from, stop.rect, dir)), stop.id))
        })
        .min_by_key(|(how, _)| *how)
        .map(|(_, id)| id)
}

/// Down from `at` to the one of `branch`'s stops the focus goes to.
fn down_into(
    mut at: NodeId,
    mut branch: Branch<'_>,
    recent: &[NodeId],
    from: Rect,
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
                .any(|(_, other)| ahead(other.rect, one.rect, dir).is_some())
        };
        let next = inside
            .iter()
            .enumerate()
            .filter(|(_, (_, one))| nearest(one))
            .min_by_key(|(i, (_, one))| {
                let (apart, off) = across(from, one.rect, dir);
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
        let Some(child) = stop
            .down
            .iter()
            .position(|id| *id == round)
            .and_then(|at| stop.down.get(at + 1))
        else {
            continue;
        };
        if let Some((_, branch)) = found.iter_mut().find(|(id, _)| id == child) {
            branch.rect = branch.rect.union(stop.rect);
            branch.stops.push(stop);
        } else {
            found.push((
                *child,
                Branch {
                    stops: vec![stop],
                    rect: stop.rect,
                },
            ));
        }
    }
    found
}

/// How far ahead of `from` that way `to` starts, when it does and the two
/// line up. Sharing a border still counts as beside.
fn ahead(from: Rect, to: Rect, dir: Dir) -> Option<i32> {
    let (from_x, from_y) = spans(from);
    let (to_x, to_y) = spans(to);
    let gap = match dir {
        Dir::Right => to_x.0 - from_x.1,
        Dir::Left => from_x.0 - to_x.1,
        Dir::Down => to_y.0 - from_y.1,
        Dir::Up => from_y.0 - to_y.1,
    };
    // One cell over is a shared border, unless that's all there is of it.
    let thin = match dir {
        Dir::Left | Dir::Right => from.width.min(to.width) < 2,
        Dir::Up | Dir::Down => from.height.min(to.height) < 2,
    };
    let least = if thin { 0 } else { -1 };
    (gap >= least && across(from, to, dir).0 == 0).then_some(gap)
}

/// How far `to` is off to the side of a move that way from `from`: the
/// cells between them, `0` when they line up, and between their middles.
fn across(from: Rect, to: Rect, dir: Dir) -> (i32, i32) {
    let ((from_x, from_y), (to_x, to_y)) = (spans(from), spans(to));
    let (a, b) = match dir {
        Dir::Left | Dir::Right => (from_y, to_y),
        Dir::Up | Dir::Down => (from_x, to_x),
    };
    // Spans that only touch don't line up: a cell apart.
    let apart = (a.0.max(b.0) - a.1.min(b.1) + 1).max(0);
    (apart, (a.0 + a.1 - b.0 - b.1).abs())
}

/// Where `r` starts and ends across and down.
fn spans(r: Rect) -> ((i32, i32), (i32, i32)) {
    (
        (i32::from(r.left()), i32::from(r.right())),
        (i32::from(r.top()), i32::from(r.bottom())),
    )
}
