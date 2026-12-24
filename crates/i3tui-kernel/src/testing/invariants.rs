//! What [`check`] holds an app to, whatever its components and however
//! they nest. See docs/kernel/testing.md, "What's checked after every
//! step", "Visual consistency" and "Keyboard and mouse agree".
//!
//! The checks that press keys and click run on a copy of the app, built
//! again and given the same steps, so the app under test is left as it
//! was.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};

use ratatui_core::layout::Rect;

use super::compose::Label;
use super::model::{self, Paint};
use super::{Signal, Step, TestApp};
use crate::event::{KeyCode, Mods};
use crate::tree::{Audit, NodeId, NodeKind, Tree};

/// How many Tab presses a round may take before it counts as lost. A
/// round that's judged again takes three times round, and nested lists
/// can hold a few hundred stops.
const TAB_LIMIT: usize = 2000;

/// How far a scrolling container may go for the wheel and the page
/// keys to be run to its end and back. Longer ones are skipped.
const WHEEL_ROWS: u64 = 120;

/// A check another crate adds, a theme's say, run after the kernel's own
/// through [`check_with`].
pub trait Check {
    /// Its name, for the failure.
    fn name(&self) -> &'static str;

    /// What's wrong with `t`, if anything.
    fn check(&self, t: &mut TestApp) -> Result<(), String>;
}

/// An invariant an app broke: which, where and after how many steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Violation {
    /// A panic got out of the kernel.
    Panicked {
        /// Steps done when it happened.
        step: usize,
        /// The first line of its message.
        message: String,
    },
    /// A container wrote a cell outside its rect.
    DrewOutside {
        /// Steps done.
        step: usize,
        /// The container.
        path: String,
        /// Its rect.
        rect: Rect,
        /// The first cell outside it that it wrote.
        cell: (u16, u16),
    },
    /// Two parts one leaf named as it drew share a cell, so a click
    /// there could be either.
    PartsOverlap {
        /// Steps done.
        step: usize,
        /// The container that drew the first, and its part.
        first: (String, crate::PartId),
        /// The container that drew the second, and its part.
        second: (String, crate::PartId),
        /// The cells they share.
        cells: Rect,
    },
    /// Focus is somewhere it can't be: hidden, not focusable, gone, out
    /// of an open modal, or nowhere to be seen after Tab put it there.
    Focus {
        /// Steps done.
        step: usize,
        /// The focused container.
        path: String,
        /// What's wrong.
        problem: String,
    },
    /// The focus ring shows on a container that hasn't focus, or not on
    /// the one that has.
    FocusRing {
        /// Steps done.
        step: usize,
        /// The container drawn wrong.
        path: String,
        /// What's wrong.
        problem: String,
    },
    /// The terminal's cursor shows where it shouldn't: in a view that
    /// lost the window's focus, with nothing focused, or on a cell where
    /// what's on top isn't under the focused container.
    Cursor {
        /// Steps done.
        step: usize,
        /// The cell it's on.
        cell: (u16, u16),
        /// What's wrong.
        problem: String,
    },
    /// Tab missed a focusable, or went out of tree order.
    TabOrder {
        /// Steps done.
        step: usize,
        /// The container concerned.
        path: String,
        /// What's wrong.
        problem: String,
    },
    /// Shift+Tab didn't go back the way Tab came.
    BackTab {
        /// Steps done.
        step: usize,
        /// Where it should have gone.
        path: String,
        /// Where it went.
        got: Option<String>,
    },
    /// A click on a focusable focused something else.
    ClickTab {
        /// Steps done.
        step: usize,
        /// The focusable clicked.
        path: String,
        /// Where.
        cell: (u16, u16),
        /// What has focus after.
        got: Option<String>,
    },
    /// A click on a button didn't do what Enter on it does.
    ClickEnter {
        /// Steps done.
        step: usize,
        /// The button.
        path: String,
        /// What's wrong.
        problem: String,
    },
    /// The wheel and the page keys don't agree on a scrolling container.
    Wheel {
        /// Steps done.
        step: usize,
        /// The scrolling container.
        path: String,
        /// What's wrong.
        problem: String,
    },
    /// An open modal let a click or key out.
    Modal {
        /// Steps done.
        step: usize,
        /// The modal.
        path: String,
        /// What's wrong.
        problem: String,
    },
    /// A keyed child lost its state when its siblings moved.
    KeyedState {
        /// Steps done.
        step: usize,
        /// The child.
        path: String,
        /// What it showed before.
        before: String,
        /// What it showed after.
        after: String,
    },
    /// Going to another width and back changed the screen.
    Crossing {
        /// Steps done.
        step: usize,
        /// The width it went to.
        width: u16,
        /// The first difference.
        problem: String,
    },
    /// The same tree and steps gave another screen.
    NotRepeatable {
        /// Steps done.
        step: usize,
        /// The first difference.
        problem: String,
    },
    /// A check added with [`check_with`] failed.
    Extra {
        /// Steps done.
        step: usize,
        /// Its name.
        check: &'static str,
        /// What it said.
        message: String,
    },
}

impl fmt::Display for Violation {
    #[expect(clippy::too_many_lines, reason = "an arm for each violation")]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Panicked { step, message } => {
                write!(f, "after step {step}: a panic got out: {message}")
            }
            Self::DrewOutside {
                step,
                path,
                rect,
                cell,
            } => write!(
                f,
                "after step {step}: {path} drew at {cell:?}, outside its rect {rect:?}"
            ),
            Self::PartsOverlap {
                step,
                first,
                second,
                cells,
            } => write!(
                f,
                "after step {step}: part {:?} of {} and part {:?} of {} share {cells:?}",
                first.1, first.0, second.1, second.0
            ),
            Self::Focus {
                step,
                path,
                problem,
            } => write!(f, "after step {step}: focus on {path}: {problem}"),
            Self::FocusRing {
                step,
                path,
                problem,
            } => {
                write!(f, "after step {step}: focus ring on {path}: {problem}")
            }
            Self::Cursor {
                step,
                cell,
                problem,
            } => write!(f, "after step {step}: the cursor at {cell:?}: {problem}"),
            Self::TabOrder {
                step,
                path,
                problem,
            } => write!(f, "after step {step}: Tab at {path}: {problem}"),
            Self::BackTab { step, path, got } => write!(
                f,
                "after step {step}: Shift+Tab should be back on {path}, it went to {got:?}"
            ),
            Self::ClickTab {
                step,
                path,
                cell,
                got,
            } => write!(
                f,
                "after step {step}: a click at {cell:?} should focus {path}, it focused {got:?}"
            ),
            Self::ClickEnter {
                step,
                path,
                problem,
            } => {
                write!(f, "after step {step}: click and Enter on {path}: {problem}")
            }
            Self::Wheel {
                step,
                path,
                problem,
            } => write!(f, "after step {step}: wheel on {path}: {problem}"),
            Self::Modal {
                step,
                path,
                problem,
            } => write!(f, "after step {step}: modal {path}: {problem}"),
            Self::KeyedState {
                step,
                path,
                before,
                after,
            } => write!(
                f,
                "after step {step}: {path} showed {before:?} before its siblings moved and {after:?} after"
            ),
            Self::Crossing {
                step,
                width,
                problem,
            } => write!(
                f,
                "after step {step}: width {width} and back changed the screen: {problem}"
            ),
            Self::NotRepeatable { step, problem } => write!(
                f,
                "after step {step}: the same tree and steps gave another screen: {problem}"
            ),
            Self::Extra {
                step,
                check,
                message,
            } => write!(f, "after step {step}: {check}: {message}"),
        }
    }
}

impl std::error::Error for Violation {}

/// Checks `t` against every invariant the kernel can check. Nothing
/// that goes wrong panics out of it, it says so instead.
pub fn check(t: &mut TestApp) -> Result<(), Violation> {
    check_with(t, &[])
}

/// [`check`], then each of `extra` in order.
pub fn check_with(t: &mut TestApp, extra: &[&dyn Check]) -> Result<(), Violation> {
    let step = t.steps();
    let checked = catch_unwind(AssertUnwindSafe(|| kernel_checks(t, step)));
    match checked {
        Ok(result) => result?,
        Err(payload) => {
            return Err(Violation::Panicked {
                step,
                message: crate::wrappers::message(&*payload),
            });
        }
    }
    for check in extra {
        let said = catch_unwind(AssertUnwindSafe(|| check.check(t)))
            .unwrap_or_else(|payload| Err(crate::wrappers::message(&*payload)));
        said.map_err(|message| Violation::Extra {
            step,
            check: check.name(),
            message,
        })?;
    }
    Ok(())
}

fn kernel_checks(t: &mut TestApp, step: usize) -> Result<(), Violation> {
    if let Some((step, message)) = t.escaped.clone() {
        return Err(Violation::Panicked { step, message });
    }
    let audit = audited_frame(t);
    if let Some((step, message)) = t.escaped.clone() {
        return Err(Violation::Panicked { step, message });
    }
    drew_inside(t, &audit, step)?;
    parts_apart(t, step)?;
    focus_shown(t, step)?;
    focus_ring(t, &audit, step)?;
    cursor_shown(t, step)?;
    let Some(mut r) = t.replay() else {
        return Ok(());
    };
    if let Some((step, message)) = r.escaped.clone() {
        return Err(Violation::Panicked { step, message });
    }
    repeatable(t, &r, step)?;
    crossing(&mut r, step)?;
    modal_traps(&mut r, step)?;
    tab_back(&mut r, step)?;
    tab_round(&mut r, step)?;
    wheel(&mut r, step)?;
    entered_elsewhere(&mut r, step)?;
    // Last, as its Set changes what the others would look at.
    keyed(&mut r, step)
}

/// Draws a frame of `t` while the tree notes what each leaf writes.
fn audited_frame(t: &mut TestApp) -> Audit {
    t.kernel.tree.audit = Some(Audit::default());
    // Kept so a copy draws it too: a frame may deliver what was posted.
    if let Some(recipe) = &mut t.recipe {
        recipe.steps.push(Step::Frame);
    }
    let drawn = catch_unwind(AssertUnwindSafe(|| t.draw()));
    let audit = t.kernel.tree.audit.take().unwrap_or_default();
    if let Err(payload) = drawn
        && t.escaped.is_none()
    {
        t.escaped = Some((t.steps, crate::wrappers::message(&*payload)));
    }
    audit
}

/// Nothing drawn outside the rect of the container drawing it.
fn drew_inside(t: &TestApp, audit: &Audit, step: usize) -> Result<(), Violation> {
    match audit.outside.first() {
        Some((id, rect, cell)) => Err(Violation::DrewOutside {
            step,
            path: model::path(&t.kernel.tree, *id),
            rect: *rect,
            cell: *cell,
        }),
        None => Ok(()),
    }
}

/// No two parts one leaf named as it drew share a cell.
fn parts_apart(t: &TestApp, step: usize) -> Result<(), Violation> {
    let tree = &t.kernel.tree;
    match crate::parts::overlapping(t.kernel.parts(t.view)) {
        Some((a, b)) => Err(Violation::PartsOverlap {
            step,
            first: (model::path(tree, a.node), a.id),
            second: (model::path(tree, b.node), b.id),
            cells: a.shows.intersection(b.shows),
        }),
        None => Ok(()),
    }
}

/// Focus is on a container that's shown, that can take it, and inside
/// the open modal; or with no modal open, on nothing.
fn focus_shown(t: &TestApp, step: usize) -> Result<(), Violation> {
    let tree = &t.kernel.tree;
    let root = model::view_root(t);
    let modal = model::top_modal(t);
    let open = &t.kernel.views[t.view].focus.modals;
    if let Some(shut) = model::modals(t)
        .into_iter()
        .find(|shown| !open.iter().any(|(modal, _)| modal == shown))
    {
        return Err(Violation::Modal {
            step,
            path: model::path(tree, shut),
            problem: "it shows and isn't open".to_owned(),
        });
    }
    let Some(focus) = model::focus(t) else {
        return match modal {
            Some(modal) => Err(Violation::Modal {
                step,
                path: model::path(tree, modal),
                problem: "it's open and nothing has focus".to_owned(),
            }),
            None => Ok(()),
        };
    };
    let path = model::path(tree, focus);
    let wrong = |problem: &str| {
        Err(Violation::Focus {
            step,
            path: path.clone(),
            problem: problem.to_owned(),
        })
    };
    let Some(node) = tree.get(focus) else {
        return wrong("it's gone");
    };
    let trail = model::focus_trail(t);
    if trail.last() != Some(&root) {
        return wrong("it's not in the view");
    }
    if trail.iter().any(|id| tree.node(*id).hidden) {
        return wrong("it's hidden");
    }
    let at = model::path_of(t, &trail).unwrap_or(crate::placing::VIEW);
    if !model::room(t, (focus, at)) {
        return wrong("its layout gave it no room");
    }
    if trail
        .iter()
        .skip(1)
        .any(|id| tree.node(*id).failed.is_some())
    {
        return wrong("it's inside a failed container");
    }
    if !(node.focusable || node.modal || node.failed.is_some()) {
        return wrong("it can't take focus");
    }
    match modal {
        Some(modal) if !trail.contains(&modal) => Err(Violation::Modal {
            step,
            path: model::path(tree, modal),
            problem: format!("it's open and focus is outside it, on {path}"),
        }),
        _ => Ok(()),
    }
}

/// Leaves draw focus when, and only when, the nearest focusable above
/// them is the focused container.
fn focus_ring(t: &TestApp, audit: &Audit, step: usize) -> Result<(), Violation> {
    let tree = &t.kernel.tree;
    let focus = model::focus(t);
    // A view that lost the window's focus draws none.
    let blurred = !t.kernel.has_window_focus(t.view);
    for (id, near, focused) in &audit.drawn {
        let path = || model::path(tree, *id);
        let should = !blurred && near.is_some() && *near == focus;
        if *focused != should {
            return Err(Violation::FocusRing {
                step,
                path: path(),
                problem: format!(
                    "drawn {}focused, focus is on {:?}",
                    if *focused { "" } else { "un" },
                    focus.map(|focus| model::path(tree, focus))
                ),
            });
        }
        // The nearest focusable at or above it, as far as its own tree
        // goes. In a shared container, one above its placement may be
        // the nearest instead.
        let mut at = Some(*id);
        let mut mine = None;
        let mut top = *id;
        while let Some(here) = at {
            let Some(node) = tree.get(here) else {
                break;
            };
            if node.focusable {
                mine = Some(here);
                break;
            }
            top = here;
            at = node.parent;
        }
        let shared = mine.is_none() && tree.is_holder(top);
        if !shared && mine != *near {
            return Err(Violation::FocusRing {
                step,
                path: path(),
                problem: format!(
                    "drawn as under {:?}, its nearest focusable is {:?}",
                    near.map(|near| model::path(tree, near)),
                    mine.map(|mine| model::path(tree, mine))
                ),
            });
        }
    }
    Ok(())
}

/// The terminal's cursor shows only in a view with the window's focus,
/// on a cell of the screen where what's on top, as a click finds it, is
/// the focused container or under it.
fn cursor_shown(t: &mut TestApp, step: usize) -> Result<(), Violation> {
    let Some(cursor) = t.kernel.cursor(t.view) else {
        return Ok(());
    };
    let cell = (cursor.x, cursor.y);
    let wrong = |problem: String| {
        Err(Violation::Cursor {
            step,
            cell,
            problem,
        })
    };
    if !t.kernel.has_window_focus(t.view) {
        return wrong("the view lost the window's focus".to_owned());
    }
    let Some(focus) = model::focus(t) else {
        return wrong("nothing has focus".to_owned());
    };
    if !t
        .buf
        .area
        .contains(ratatui_core::layout::Position::new(cell.0, cell.1))
    {
        return wrong("it's off the screen".to_owned());
    }
    let root = model::view_root(t);
    let viewport = t.kernel.views[t.view].viewport;
    let hit = t.kernel.tree.hit_view(root, cell.0, cell.1, viewport);
    // Looking lays shared containers out where the pointer is, as a
    // click does. They go back to where they count.
    t.kernel.tree.put_holders_back(root, viewport);
    let tree = &t.kernel.tree;
    let hit = hit.unwrap_or_default();
    let near = hit
        .iter()
        .copied()
        .find(|id| tree.get(*id).is_some_and(|node| node.focusable));
    if near == Some(focus) {
        return Ok(());
    }
    wrong(format!(
        "{} is on top there, not under the focused {}",
        hit.first()
            .map_or_else(|| "nothing".to_owned(), |id| model::path(tree, *id)),
        model::path(tree, focus)
    ))
}

/// The app built again and given the same steps shows the same.
fn repeatable(t: &TestApp, r: &TestApp, step: usize) -> Result<(), Violation> {
    if let Some(problem) = difference(&t.screen(), &r.screen()) {
        return Err(Violation::NotRepeatable { step, problem });
    }
    if t.focused() != r.focused() {
        return Err(Violation::NotRepeatable {
            step,
            problem: format!("focus on {:?}, then on {:?}", t.focused(), r.focused()),
        });
    }
    Ok(())
}

/// Another width and back shows what it showed.
fn crossing(r: &mut TestApp, step: usize) -> Result<(), Violation> {
    let (width, height) = (r.buf.area.width, r.buf.area.height);
    let other = if width < 100 { 140 } else { 60 };
    let (screen, focus) = (r.screen(), r.focused());
    let moved = moved_scrolls(&r.kernel.tree);
    let anchors = anchors(&r.kernel.tree);
    probe(r, Step::Resize(other, height))?;
    probe(r, Step::Resize(width, height))?;
    // Each scroll still mounted wants the row it wanted, even one whose
    // rows are off screen, where the screen can't tell.
    for (id, want) in anchors {
        if let Some(now) = r.kernel.tree.scroll_want(id)
            && now != want
        {
            return Err(Violation::Crossing {
                step,
                width: other,
                problem: format!(
                    "{} wanted row {} and {} in, now row {} and {} in",
                    model::path(&r.kernel.tree, id),
                    want.0,
                    want.1,
                    now.0,
                    now.1
                ),
            });
        }
    }
    // The other width can shrink an outer scroll's window, and a scroll
    // in a row that leaves it mounts again at its top, as one scrolled
    // out and back does. Its rows' state is kept, its offset isn't.
    if let Some(problem) = difference(&screen, &r.screen())
        && !moved
            .iter()
            .any(|(path, id)| r.kernel.tree.find(path).is_some_and(|now| now != *id))
    {
        return Err(Violation::Crossing {
            step,
            width: other,
            problem,
        });
    }
    if focus != r.focused() {
        return Err(Violation::Crossing {
            step,
            width: other,
            problem: format!("focus was on {focus:?}, now on {:?}", r.focused()),
        });
    }
    Ok(())
}

/// Where each scroll wants to be: a row and how far into it.
fn anchors(tree: &Tree) -> Vec<(NodeId, (u64, u64))> {
    tree.nodes()
        .filter_map(|(id, _)| Some((id, tree.scroll_want(id)?)))
        .collect()
}

/// The scrolls moved off their start, by path.
fn moved_scrolls(tree: &Tree) -> HashMap<String, NodeId> {
    tree.nodes()
        .map(|(id, _)| id)
        .filter(|id| {
            tree.scroll_offset(*id)
                .is_some_and(|(offset, _)| offset > 0)
                || tree.scroll_want(*id).is_some_and(|want| want != (0, 0))
        })
        .map(|id| (model::path(tree, id), id))
        .collect()
}

/// Keyed rows show the same state after their siblings move. A Set
/// first gives every row state a fresh one wouldn't have, so a row
/// mounted again on the move shows it.
fn keyed(r: &mut TestApp, step: usize) -> Result<(), Violation> {
    if keyed_labels(&r.kernel.tree).is_empty() {
        return Ok(());
    }
    // Not a multiple of 5, which grows and shrinks the lists, and even,
    // so modals stay open and nothing kept alive hides.
    probe(r, Step::Signal(Signal::Set(2)))?;
    let before = keyed_labels(&r.kernel.tree);
    probe(r, Step::Signal(Signal::Reorder(moving(step as u64 + 1))))?;
    let after = keyed_labels(&r.kernel.tree);
    for (path, text) in &before {
        if let Some(now) = after.get(path)
            && now != text
        {
            return Err(Violation::KeyedState {
                step,
                path: path.clone(),
                before: text.clone(),
                after: now.clone(),
            });
        }
    }
    Ok(())
}

/// The first reorder from `n` up that moves rows in a keyed list of
/// any length the samples make.
fn moving(n: u64) -> u64 {
    (n..n + 1000)
        .find(|n| {
            (2..=7).all(|len| {
                let mut order: Vec<u64> = (0..len).collect();
                super::compose::shuffle(&mut order, *n);
                order.iter().copied().ne(0..len)
            })
        })
        .unwrap_or(n)
}

/// The text of each keyed row's label, by path, for the rows that
/// render now. One put aside while it had no room shows its state once
/// it has some.
fn keyed_labels(tree: &Tree) -> HashMap<String, String> {
    tree.nodes()
        .filter_map(|(id, _)| {
            let label = label(tree, id).filter(|label| label.keyed)?;
            if tree.asleep(tree.owner(id)) {
                return None;
            }
            Some((model::path(tree, id), label.text.clone()))
        })
        .collect()
}

/// The label node `id` draws, when it's one of the test kit's.
fn label(tree: &Tree, id: NodeId) -> Option<&Label> {
    match &tree.get(id)?.kind {
        NodeKind::Leaf(draw) => draw.as_any().downcast_ref::<Label>(),
        _ => None,
    }
}

/// With a modal open, a click or a wheel notch outside it changes
/// nothing. Tried on the first cell outside it, a cell whose click
/// would focus something outside it, and a cell over a scrolling
/// container outside it, so the probe can't miss on an inert cell.
fn modal_traps(r: &mut TestApp, step: usize) -> Result<(), Violation> {
    let Some(modal) = model::top_modal(r) else {
        return Ok(());
    };
    let paint = Paint::new(r);
    let tree = &r.kernel.tree;
    let outside = |x: u16, y: u16| {
        paint
            .at(x, y)
            .filter(|trail| !trail.contains(&modal))
            .map(<[NodeId]>::to_vec)
    };
    let mut cells: Vec<(u16, u16)> = Vec::new();
    let mut add = |found: Option<(u16, u16)>| {
        if let Some(cell) = found
            && !cells.contains(&cell)
        {
            cells.push(cell);
        }
    };
    add(paint.cells().find(|(x, y)| outside(*x, *y).is_some()));
    add(paint.cells().find(|(x, y)| {
        outside(*x, *y).is_some_and(|trail| model::click_target(tree, &trail, None).is_some())
    }));
    add(paint.cells().find(|(x, y)| {
        outside(*x, *y).is_some_and(|trail| model::scroller_in(tree, &trail).is_some())
    }));
    let path = model::path(tree, modal);
    for (x, y) in cells {
        for event in [Step::Click(x, y), Step::Wheel { x, y, down: true }] {
            let (screen, focus) = (r.screen(), r.focused());
            probe(r, event.clone())?;
            if difference(&screen, &r.screen()).is_some() || focus != r.focused() {
                return Err(Violation::Modal {
                    step,
                    path,
                    problem: format!("{event:?} outside it changed what's behind"),
                });
            }
        }
    }
    Ok(())
}

/// Shift+Tab right after Tab goes back to the stop Tab left: each moves
/// one place along the same list of stops (docs/kernel/events-and-focus.md).
/// Only from a stop of that list, as focus clicked in where a shared
/// container's controls aren't stops goes on from there instead, and
/// only when Tab stays in the scope it was in. A press that looked
/// through as many windows of a list as one may can have gone past a
/// stop the other finds, so it proves nothing.
fn tab_back(r: &mut TestApp, step: usize) -> Result<(), Violation> {
    let Some(before) = model::focus_key(r) else {
        return Ok(());
    };
    let scope = model::scope(r, model::focus(r));
    if !model::stop_keys(r, scope).contains(&before) {
        return Ok(());
    }
    let rows = row_stops(r, &model::stop_keys(r, scope));
    probe(r, Step::Key(KeyCode::Tab, Mods::NONE))?;
    // Into a focus scope or a modal, Tab and Shift+Tab stay in there.
    if looked_out(r) || model::focus(r).is_none() || model::scope(r, model::focus(r)) != scope {
        return Ok(());
    }
    probe(r, Step::Key(KeyCode::BackTab, Mods::NONE))?;
    let got = model::focus_key(r);
    if looked_out(r) || got.as_ref() == Some(&before) {
        return Ok(());
    }
    // A row that left the window and mounted again started afresh, and
    // may hold other stops than it did (docs/kernel/large-data.md).
    let now = row_stops(r, &model::stop_keys(r, model::scope(r, model::focus(r))));
    let afresh = rows.iter().any(|(path, id, stops)| {
        let again = now.iter().find(|(at, ..)| at == path);
        again.is_none_or(|(_, was, held)| was != id && held != stops)
    });
    if afresh {
        return Ok(());
    }
    Err(Violation::BackTab {
        step,
        path: before,
        got,
    })
}

/// The rows of scrolling containers mounted now, each by path with its
/// node and the keys of `stops` it holds.
fn row_stops(r: &TestApp, stops: &[String]) -> Vec<(String, NodeId, Vec<String>)> {
    let tree = &r.kernel.tree;
    let mut found = Vec::new();
    for (_, scroller) in tree.nodes().filter(|(_, node)| node.scroll.is_some()) {
        for row in &scroller.children {
            let path = model::path(tree, *row);
            let held = stops
                .iter()
                .filter(|key| key.split(" < ").any(|at| at == path))
                .cloned()
                .collect();
            found.push((path, *row, held));
        }
    }
    found
}

/// Whether the last Tab looked through as many windows of a list as one
/// press may.
fn looked_out(r: &TestApp) -> bool {
    r.kernel.last_tab.looked_out
}

/// A stop Tab made: the focused container's path, and its key, which
/// tells it apart from the same control at another placement.
#[derive(Clone, PartialEq)]
struct Stopped {
    path: String,
    key: String,
}

/// The paths of `round`, for a message.
fn paths(round: &[Stopped]) -> Vec<&str> {
    round.iter().map(|stop| stop.path.as_str()).collect()
}

/// Tab goes round every stop in the scope once, in order, each shown
/// when it gets focus; a click on each focuses it; Enter and a click on
/// a button do the same; Shift+Tab goes back round the same way.
fn tab_round(r: &mut TestApp, step: usize) -> Result<(), Violation> {
    let started = model::focus(r);
    let mut stops: Vec<Stopped> = Vec::new();
    // Each stop with the scope Tab was in there: a shared container
    // placed outside a scope and in it too is a stop of each, and only
    // the same stop in the same scope closes a round.
    let mut keys: Vec<(String, model::At)> = Vec::new();
    let mut first: Option<String> = None;
    let mut tried = HashSet::new();
    // The node each stop was when Tab reached it.
    let mut ids: HashMap<String, NodeId> = HashMap::new();
    // The first time Tab comes back to a stop is taken as the round. A
    // row scrolled out of a list and mounted again starts over with
    // fresh state, so when that round fails and a stop was mounted
    // again, Tab goes on until it has gone round twice the same way,
    // see `repeated`, and that round is judged.
    let mut first_try = true;
    // The rows mounted at each stop, and whether a press looked through
    // as many windows of a list as one may, which can pass a stop by.
    let mut sets: Vec<HashSet<NodeId>> = Vec::new();
    let mut looked: Vec<bool> = Vec::new();
    // Whether a press passed over a row that failed as it drew. Mounted
    // again such a row starts afresh, so it may hold stops when the round
    // is judged that Tab rightly passed over.
    let mut drew_failure = false;
    // The rows mounted when the first Tab went where it went, and the
    // first focusable among them.
    let mut first_rows = HashSet::new();
    let mut first_want: Option<String> = None;
    for _ in 0..TAB_LIMIT {
        probe(r, Step::Key(KeyCode::Tab, Mods::NONE))?;
        let tree = &r.kernel.tree;
        let Some(focus) = model::focus(r) else {
            let scope = model::scope(r, None);
            return match model::focusables(r, scope).first() {
                Some(missed) => Err(Violation::TabOrder {
                    step,
                    path: model::path(tree, *missed),
                    problem: "Tab focused nothing though this can take focus".to_owned(),
                }),
                None => Ok(()),
            };
        };
        let path = model::path(tree, focus);
        let stopped = Stopped {
            path: path.clone(),
            key: model::focus_key(r).unwrap_or_default(),
        };
        if first.is_none() {
            first = Some(path.clone());
            first_rows = mounted_rows(tree);
            first_want = model::focusables(r, model::scope(r, None))
                .first()
                .map(|id| model::path(tree, *id));
        }
        let key = (stopped.key.clone(), model::scope(r, Some(focus)));
        let looked_now = looked_out(r);
        drew_failure |= r.kernel.last_tab.drew_failure;

        if first_try && let Some(at) = keys.iter().position(|seen| *seen == key) {
            let round = stops[at..].to_vec();
            let strict = !looked[at..].contains(&true) && !looked_now;
            let shifted = !same_rows(&sets[at..], &mounted_rows(&r.kernel.tree));
            let judged = judge_round(r, step, (&round, 0), (strict, !drew_failure))
                .and_then(|()| first_stop(r, step, started, first.as_deref()));
            if judged.is_ok() || !(remounted(&r.kernel.tree, &ids) || shifted) {
                return judged;
            }
            first_try = false;
            // Shift+Tab may have moved focus, the next stops start over.
            stops.clear();
            keys.clear();
            sets.clear();
            looked.clear();
            continue;
        }
        ids.entry(path.clone()).or_insert(focus);
        let first_visit = tried.insert(path.clone());
        if first_visit {
            press_enter(r, step, focus)?;
        }
        let paint = Paint::new(r);
        if paint.shown(focus).is_none() {
            return Err(Violation::Focus {
                step,
                path,
                problem: "after Tab focus is here and none of it shows".to_owned(),
            });
        }
        // A click that opened a modal sent focus into it: the round
        // Tab was going ends there, and the first Tab is held to what
        // was there when it went.
        if first_visit && click(r, step, focus, &paint)? {
            return first_stop_then(step, started, first.as_deref(), first_want.as_deref());
        }
        stops.push(stopped);
        keys.push(key);
        sets.push(mounted_rows(&r.kernel.tree));
        looked.push(looked_now);
        if !first_try && let Some(len) = repeated(&keys) {
            let from = stops.len() - len;
            let round = stops[from..].to_vec();
            let strict = !looked[from..].contains(&true);
            judge_round(r, step, (&round, round.len() - 1), (strict, !drew_failure))?;
            // Rows mounted since may have moved where the first Tab would
            // go now, so it's held to the rows there were then.
            if first_rows != mounted_rows(&r.kernel.tree) {
                return first_stop_then(step, started, first.as_deref(), first_want.as_deref());
            }
            return first_stop(r, step, started, first.as_deref());
        }
    }
    Err(Violation::TabOrder {
        step,
        path: stops
            .last()
            .map(|stop| stop.path.clone())
            .unwrap_or_default(),
        problem: format!("no round after {TAB_LIMIT} presses"),
    })
}

/// [`first_stop`] against `want`, the first focusable among the rows
/// mounted when the first Tab went to `first`.
fn first_stop_then(
    step: usize,
    started: Option<NodeId>,
    first: Option<&str>,
    want: Option<&str>,
) -> Result<(), Violation> {
    match (started, first, want) {
        (None, Some(first), Some(want)) if first != want => Err(Violation::TabOrder {
            step,
            path: want.to_owned(),
            problem: format!("the first Tab from no focus went to {first}"),
        }),
        _ => Ok(()),
    }
}

/// Whether every set in `sets` is `now`.
fn same_rows(sets: &[HashSet<NodeId>], now: &HashSet<NodeId>) -> bool {
    sets.iter().all(|set| set == now)
}

/// The rows of scrolling containers mounted now.
fn mounted_rows(tree: &Tree) -> HashSet<NodeId> {
    tree.nodes()
        .filter(|(_, node)| node.scroll.is_some())
        .flat_map(|(_, node)| node.children.iter().copied())
        .collect()
}

/// Whether a stop Tab made is now gone or another node, so it was
/// mounted again while Tab went round.
fn remounted(tree: &Tree, ids: &HashMap<String, NodeId>) -> bool {
    ids.iter().any(|(path, id)| tree.find(path) != Some(*id))
}

/// With nothing focused before, the first Tab goes to the first
/// focusable of the scope. A stop that's no longer mounted, a row Tab
/// mounted and scrolled away from since, can't be placed and passes.
fn first_stop(
    r: &TestApp,
    step: usize,
    started: Option<NodeId>,
    first: Option<&str>,
) -> Result<(), Violation> {
    let (None, Some(first)) = (started, first) else {
        return Ok(());
    };
    let tree = &r.kernel.tree;
    if tree.find(first).is_none() {
        return Ok(());
    }
    let scope = model::scope(r, None);
    match model::focusables(r, scope).first() {
        Some(want) if model::path(tree, *want) != first => Err(Violation::TabOrder {
            step,
            path: model::path(tree, *want),
            problem: format!("the first Tab from no focus went to {first}"),
        }),
        _ => Ok(()),
    }
}

/// How long the round at the end of `stops` is once Tab went round it
/// twice the same way. Coming back to a stop isn't always enough: a row scrolled
/// out of a list and mounted again starts over with fresh state, so the
/// first time round may differ from the rest.
fn repeated<T: PartialEq>(stops: &[T]) -> Option<usize> {
    let n = stops.len();
    (1..=n / 2).find(|len| stops[n - 2 * len..n - len] == stops[n - len..])
}

/// Counts what `focus` shows, when it's a button.
fn count(r: &TestApp, focus: NodeId) -> Option<u64> {
    label(&r.kernel.tree, focus).and_then(|label| label.count)
}

/// With focus on a button, Enter adds one to it.
fn press_enter(r: &mut TestApp, step: usize, focus: NodeId) -> Result<(), Violation> {
    let Some(before) = count(r, focus) else {
        return Ok(());
    };
    probe(r, Step::Key(KeyCode::Enter, Mods::NONE))?;
    let after = count(r, focus);
    if after == Some(before + 1) {
        return Ok(());
    }
    Err(Violation::ClickEnter {
        step,
        path: model::path(&r.kernel.tree, focus),
        problem: format!("Enter took it from {before} to {after:?}"),
    })
}

/// A click on `focus`, which has focus, leaves focus there, and on a
/// button adds one as Enter does. `true` when the click opened a modal,
/// a menu's button say, which rightly takes focus.
fn click(r: &mut TestApp, step: usize, focus: NodeId, paint: &Paint) -> Result<bool, Violation> {
    let path = model::path(&r.kernel.tree, focus);
    let modal = model::top_modal(r);
    // Through the placements focus went in by: a click through another
    // one moves focus there, out of a scope Tab was in say.
    let tree = &r.kernel.tree;
    let through: Vec<NodeId> = model::focus_trail(r)
        .into_iter()
        .filter(|id| matches!(tree.node(*id).kind, NodeKind::Mount(_)))
        .collect();
    let Some(cell) = paint.cell_through(tree, focus, modal, &through) else {
        // Covered by what's drawn over it, nothing to click.
        return Ok(false);
    };
    let before = count(r, focus);
    probe(r, Step::Click(cell.0, cell.1))?;
    if model::top_modal(r) != modal {
        return Ok(true);
    }
    if model::focus(r) != Some(focus) {
        return Err(Violation::ClickTab {
            step,
            path,
            cell,
            got: r.focused(),
        });
    }
    if let Some(before) = before {
        let after = count(r, focus);
        if after != Some(before + 1) {
            return Err(Violation::ClickEnter {
                step,
                path,
                problem: format!("Enter added one, a click took it from {before} to {after:?}"),
            });
        }
    }
    click_parts(r, step, focus, &through)
}

/// A click on each part drawn inside `focus`, where nothing else is on
/// top, leaves focus there, and on a button adds one as Enter does.
/// `true` when a click opened a modal, as [`click`] has it.
fn click_parts(
    r: &mut TestApp,
    step: usize,
    focus: NodeId,
    through: &[NodeId],
) -> Result<bool, Violation> {
    let paint = Paint::new(r);
    let modal = model::top_modal(r);
    let tree = &r.kernel.tree;
    let cells: Vec<(crate::PartId, (u16, u16))> = r
        .kernel
        .parts(r.view)
        .iter()
        .filter(|part| tree.trail(None, part.node).contains(&focus))
        .filter_map(|part| {
            let cell = (part.shows.x, part.shows.y);
            let trail = paint.at(cell.0, cell.1)?;
            let reaches = model::click_target(tree, trail, modal) == Some(focus)
                && trail.first() == Some(&part.node)
                && through.iter().all(|mount| trail.contains(mount));
            reaches.then_some((part.id, cell))
        })
        .collect();
    let path = model::path(tree, focus);
    for (part, cell) in cells {
        let before = count(r, focus);
        probe(r, Step::Click(cell.0, cell.1))?;
        if model::top_modal(r) != modal {
            return Ok(true);
        }
        if model::focus(r) != Some(focus) {
            return Err(Violation::ClickTab {
                step,
                path,
                cell,
                got: r.focused(),
            });
        }
        if let Some(before) = before {
            let after = count(r, focus);
            if after != Some(before + 1) {
                return Err(Violation::ClickEnter {
                    step,
                    path,
                    problem: format!(
                        "Enter added one, a click on part {part:?} took it from {before} to {after:?}"
                    ),
                });
            }
        }
    }
    Ok(false)
}

/// [`judge`] the round Tab made, focus at its stop `at`, then when
/// `strict` go [`back_round`] it.
fn judge_round(
    r: &mut TestApp,
    step: usize,
    (round, at): (&[Stopped], usize),
    (strict, whole): (bool, bool),
) -> Result<(), Violation> {
    judge(r, step, round, (strict, whole))?;
    if strict {
        back_round(r, step, round, at)?;
    }
    Ok(())
}

/// The round Tab made, `round`, holds only stops of the scope, and when
/// `whole`, every one. When `strict`, it stops once at each, in order:
/// the stops don't depend on which rows are mounted, so only a press that
/// looked through as many windows of a list as one may can pass one by.
fn judge(
    r: &TestApp,
    step: usize,
    round: &[Stopped],
    (strict, whole): (bool, bool),
) -> Result<(), Violation> {
    let tree = &r.kernel.tree;
    let mut seen = HashSet::new();
    if let Some(twice) = round
        .iter()
        .find(|stop| !seen.insert(&stop.key))
        .filter(|_| strict)
    {
        return Err(Violation::TabOrder {
            step,
            path: twice.path.clone(),
            problem: format!(
                "Tab stopped here twice in one round, at {}: {:?}",
                twice.key,
                paths(round)
            ),
        });
    }
    let scope = model::scope(r, model::focus(r));
    let expected = model::stop_keys(r, scope);
    // Every stop still in view is one of the scope's. A modal with
    // nothing in it, or a failed box, keeps focus when there's nothing to
    // Tab to. In view: a shared container whose placements all went with
    // the window is still there, but nowhere to place.
    let mounted = model::in_view(r);
    let holding = |stop: &Stopped| {
        expected.is_empty()
            && round.len() == 1
            && tree
                .find(&stop.path)
                .is_some_and(|id| tree.node(id).modal || tree.node(id).failed.is_some())
    };
    let standing = |stop: &Stopped| stop.key.split(" < ").all(|path| mounted.contains(path));
    if let Some(stray) = round
        .iter()
        .find(|stop| standing(stop) && !expected.contains(&stop.key) && !holding(stop))
    {
        return Err(Violation::TabOrder {
            step,
            path: stray.path.clone(),
            problem: format!(
                "Tab stopped here, at {}, which isn't a stop of {}: {:?}",
                stray.key,
                model::path(tree, scope.0),
                paths(round)
            ),
        });
    }
    let mut places = Vec::with_capacity(expected.len());
    for key in &expected {
        match round.iter().position(|stop| stop.key == *key) {
            Some(at) => places.push(at),
            None if !whole => {}
            None => {
                return Err(Violation::TabOrder {
                    step,
                    path: key.split(" < ").next().unwrap_or_default().to_owned(),
                    problem: format!("Tab never reached it at {key}, it went {:?}", paths(round)),
                });
            }
        }
    }
    // In order the places only go down once, where the round started,
    // counting the way back from the last to the first.
    let downs = places.windows(2).filter(|pair| pair[1] < pair[0]).count()
        + usize::from(places.len() > 1 && places[0] < places[places.len() - 1]);
    if downs > 1 && strict {
        return Err(Violation::TabOrder {
            step,
            path: model::path(tree, scope.0),
            problem: format!("the stops are {expected:?}, Tab went {:?}", paths(round)),
        });
    }
    Ok(())
}

/// Shift+Tab from `round[at]`, where focus is, goes back through
/// `round` the way Tab came: the full round back is the round forward
/// reversed.
fn back_round(r: &mut TestApp, step: usize, round: &[Stopped], at: usize) -> Result<(), Violation> {
    let len = round.len();
    for back in 1..=len {
        probe(r, Step::Key(KeyCode::BackTab, Mods::NONE))?;
        if looked_out(r) {
            return Ok(());
        }
        let want = &round[(at + 2 * len - back) % len];
        let got = model::focus_key(r);
        if got.as_ref() != Some(&want.key) {
            return Err(Violation::BackTab {
                step,
                path: want.key.clone(),
                got,
            });
        }
    }
    Ok(())
}

/// Focus clicked into a shared container at a placement other than the
/// one it counts at goes through the container's own focusables first,
/// in order, with Tab and back with Shift+Tab, staying at that
/// placement, then leaves from that placement. Tried at each placement
/// the same size as the counted one, outside scrolling rows, where its
/// first focusable shows.
fn entered_elsewhere(r: &mut TestApp, step: usize) -> Result<(), Violation> {
    if model::top_modal(r).is_some() {
        return Ok(());
    }
    let root = model::view_root(r);
    let paint = Paint::new(r);
    let tries = {
        let tree = &r.kernel.tree;
        let outside_rows = |id: NodeId| {
            let mut at = tree.get(id).and_then(|node| node.parent);
            while let Some(above) = at {
                if tree.node(above).scroll.is_some() {
                    return false;
                }
                at = tree.node(above).parent;
            }
            tree.top(id) == root
        };
        let mut tries = Vec::new();
        let placing = tree.placing(root);
        for (holder, counted) in model::picked(r, (root, crate::placing::VIEW)) {
            if !outside_rows(counted) {
                continue;
            }
            let Some(p) = placing.child(crate::placing::VIEW, counted) else {
                continue;
            };
            let inside = model::focusables(r, (holder, p));
            if inside.is_empty() {
                continue;
            }
            let Some(shared) = tree.holders.get(&holder) else {
                continue;
            };
            let at = tree.node(counted).rect;
            for mount in &tree.shared[shared].mounts {
                let there = tree.node(*mount).rect;
                if *mount == counted
                    || there.width != at.width
                    || there.height != at.height
                    || !outside_rows(*mount)
                {
                    continue;
                }
                if let Some(cell) = paint.cell_through(tree, inside[0], None, &[*mount]) {
                    tries.push((*mount, inside.clone(), cell));
                }
            }
        }
        tries
    };
    for (mount, inside, (x, y)) in tries {
        let at_mount = |r: &TestApp, id: NodeId| {
            model::focus(r) == Some(id) && model::focus_trail(r).contains(&mount)
        };
        let path = |r: &TestApp, id: NodeId| model::path(&r.kernel.tree, id);
        let last = inside.len() - 1;
        // Through and out forward, then through and out back.
        let forward = inside[1..].iter().map(|id| (KeyCode::Tab, *id));
        let back = inside[1..].iter().map(|id| (KeyCode::Tab, *id)).chain(
            inside[..last]
                .iter()
                .rev()
                .map(|id| (KeyCode::BackTab, *id)),
        );
        for (moves, out) in [
            (forward.collect::<Vec<_>>(), KeyCode::Tab),
            (back.collect(), KeyCode::BackTab),
        ] {
            probe(r, Step::Click(x, y))?;
            // Covered by something drawn over it, say: it can't be
            // entered there.
            if !at_mount(r, inside[0]) {
                break;
            }
            // Only some of its controls are stops there, the others having
            // no room where it counts: from one that is, Shift+Tab goes
            // back round the scope's stops, see `back_round`.
            if counts_in_part(r, &inside, mount) {
                break;
            }
            for (key, want) in moves {
                probe(r, Step::Key(key, Mods::NONE))?;
                if !at_mount(r, want) {
                    return Err(Violation::TabOrder {
                        step,
                        path: path(r, want),
                        problem: format!(
                            "{key:?} from inside a shared container entered at {} went to {:?}",
                            path(r, mount),
                            r.focused()
                        ),
                    });
                }
            }
            left_from(r, step, mount, out)?;
        }
    }
    Ok(())
}

/// Whether some of `inside`, but not all, are stops at `mount`.
fn counts_in_part(r: &TestApp, inside: &[NodeId], mount: NodeId) -> bool {
    let root = model::view_root(r);
    let stops = model::stops(r, model::scope(r, model::focus(r)));
    let stop = |id: &NodeId| {
        stops
            .iter()
            .any(|(at, p)| at == id && r.kernel.tree.trail_at(root, *at, *p).contains(&mount))
    };
    let here = inside.iter().filter(|id| stop(id)).count();
    here > 0 && here < inside.len()
}

/// `key` from the end of a shared container focus went into at `mount`
/// goes on from `mount`: to the next focusable after it in the scope's
/// order, or the one before it, wrapping round. A press that mounts or
/// drops rows can't be judged from the order before it, so it passes.
fn left_from(r: &mut TestApp, step: usize, mount: NodeId, key: KeyCode) -> Result<(), Violation> {
    let focused = model::focus(r);
    let rows = mounted_rows(&r.kernel.tree);
    let want = {
        let tree = &r.kernel.tree;
        let placing = tree.placing(model::view_root(r));
        let scope = model::scope(r, focused);
        let order = model::shown(r, scope);
        let Some(at) = order.iter().position(|(id, _)| *id == mount) else {
            return Ok(());
        };
        // On from the placement: what it shows is the container focus
        // leaves, even where that container's controls are stops.
        let placed = placing.child(order[at].1, mount);
        let stops: Vec<(usize, NodeId)> = model::stops(r, scope)
            .into_iter()
            .filter(|(id, p)| Some(*id) != focused && placed.is_none_or(|q| !placing.under(*p, q)))
            .filter_map(|stop| Some((order.iter().position(|at| *at == stop)?, stop.0)))
            .collect();
        let found = if key == KeyCode::Tab {
            stops
                .iter()
                .find(|(place, _)| *place > at)
                .or(stops.first())
        } else {
            stops
                .iter()
                .rev()
                .find(|(place, _)| *place < at)
                .or(stops.last())
        };
        found.map(|(_, id)| *id)
    };
    probe(r, Step::Key(key, Mods::NONE))?;
    let Some(want) = want else {
        return Ok(());
    };
    if mounted_rows(&r.kernel.tree) != rows || model::focus(r) == Some(want) {
        return Ok(());
    }
    Err(Violation::TabOrder {
        step,
        path: model::path(&r.kernel.tree, want),
        problem: format!(
            "{key:?} out of a shared container entered at {} went to {:?}",
            model::path(&r.kernel.tree, mount),
            r.focused()
        ),
    })
}

/// The wheel over a scrolling container and the page keys in it reach
/// the same end showing the same rows, and the wheel back up shows the
/// rows Home does.
fn wheel(r: &mut TestApp, step: usize) -> Result<(), Violation> {
    let Some((focus, cell, scroller)) = wheel_target(r) else {
        return Ok(());
    };
    probe(r, Step::Click(cell.0, cell.1))?;
    if model::focus(r) != Some(focus) {
        // The Tab round reports that.
        return Ok(());
    }
    let path = model::path(&r.kernel.tree, scroller);
    let wrong = |problem: String| {
        Err(Violation::Wheel {
            step,
            path: path.clone(),
            problem,
        })
    };
    let offset = |r: &TestApp| r.kernel.tree.scroll_offset(scroller).unwrap_or_default();
    // A modal in a row the keys bring into the window opens and takes
    // the keys from there: what they do next isn't the scroll's.
    let modal = model::top_modal(r);
    let opened = |r: &TestApp| model::top_modal(r) != modal;
    probe(r, Step::Key(KeyCode::Home, Mods::NONE))?;
    if offset(r).0 != 0 {
        // A field takes Home and the page keys for its own text, as a
        // text box does in a browser: the scroll never hears them.
        if keys_taken_below(r, scroller) {
            return Ok(());
        }
        return wrong(format!("Home left it at {}", offset(r).0));
    }
    if opened(r) {
        return Ok(());
    }
    let top = shown_rows(r, scroller);
    for _ in 0..=WHEEL_ROWS {
        let (at, end) = offset(r);
        if at >= end {
            break;
        }
        probe(r, Step::Key(KeyCode::PageDown, Mods::NONE))?;
        if opened(r) {
            return Ok(());
        }
        if offset(r).0 <= at {
            if keys_taken_below(r, scroller) {
                return Ok(());
            }
            return wrong(format!("PageDown stopped at {at} of {end}"));
        }
    }
    let by_keys = shown_rows(r, scroller);
    probe(r, Step::Key(KeyCode::Home, Mods::NONE))?;
    for down in [true, false] {
        for _ in 0..=WHEEL_ROWS {
            let (at, end) = offset(r);
            if (down && at >= end) || (!down && at == 0) {
                break;
            }
            let Some((x, y)) = wheel_cell(r, scroller) else {
                return Ok(());
            };
            let rows = shown_rows(r, scroller);
            probe(r, Step::Wheel { x, y, down })?;
            // By what shows, not the offset: rows above measured for the
            // first time as they mount move the offset, the scroll keeps
            // the row at the top where it is.
            if shown_rows(r, scroller) == rows {
                return wrong(format!("the wheel stopped at {at} of {end}"));
            }
        }
        let want = if down { &by_keys } else { &top };
        let got = shown_rows(r, scroller);
        if *want != got {
            let how = if down { "PageDown to the end" } else { "Home" };
            return wrong(format!("the wheel shows {got:?}, {how} showed {want:?}"));
        }
    }
    Ok(())
}

/// The rows of `scroller` that show, each with where on screen, where
/// in the scroller and from where in it. Rows, not the screen, as a row
/// scrolled out and back is mounted again with fresh state.
fn shown_rows(r: &TestApp, scroller: NodeId) -> Vec<(String, Rect, Rect, (u16, u16))> {
    let paint = Paint::new(r);
    let tree = &r.kernel.tree;
    tree.get(scroller)
        .map(|node| node.children.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(|row| {
            let node = tree.node(*row);
            // Which part of a row taller than the viewport shows too.
            let from = node.shown.map_or((0, 0), |shown| shown.from);
            // A scroller cut by one round it can move its rows while what
            // shows of them on screen stays the same size and place.
            let on = node.shown.map_or(node.rect, |shown| shown.on);
            Some((model::path(tree, *row), paint.shown(*row)?, on, from))
        })
        .collect()
}

/// A focusable to click whose nearest scrolling container above it, and
/// inside any open modal, can go a few pages, where to click it, and
/// that container.
fn wheel_target(r: &TestApp) -> Option<(NodeId, (u16, u16), NodeId)> {
    let paint = Paint::new(r);
    let tree = &r.kernel.tree;
    let modal = model::top_modal(r);
    model::focusables(r, (model::view_root(r), crate::placing::VIEW))
        .into_iter()
        .find_map(|focus| {
            let cell = paint.cell_for(tree, focus, modal)?;
            // Keys go up from the focusable, so only a scroller above it
            // hears the page keys, not one inside it. An open modal stops
            // keys and the wheel, so not one above that either.
            let trail = paint.at(cell.0, cell.1)?;
            let upto = trail.iter().position(|id| *id == focus)?;
            let from = modal
                .and_then(|modal| trail.iter().position(|id| *id == modal))
                .unwrap_or(0);
            let scroller = model::scroller_in(tree, trail.get(from..=upto)?)?;
            let (_, end) = tree.scroll_offset(scroller)?;
            (end > 0 && end <= WHEEL_ROWS).then_some((focus, cell, scroller))
        })
}

/// Whether something between the focus and `scroller` takes keys of
/// its own, so a key that didn't scroll may have been its to take.
fn keys_taken_below(r: &TestApp, scroller: NodeId) -> bool {
    let tree = &r.kernel.tree;
    r.kernel.views[r.view]
        .focus
        .trail
        .iter()
        .take_while(|id| **id != scroller)
        .any(|id| tree.get(*id).is_some_and(|node| node.on_key().is_some()))
}

/// A cell over `scroller` where it's the nearest scrolling container.
fn wheel_cell(r: &TestApp, scroller: NodeId) -> Option<(u16, u16)> {
    let paint = Paint::new(r);
    let tree = &r.kernel.tree;
    let modal = model::top_modal(r);
    let rect = paint.shown(scroller)?;
    (rect.top()..rect.bottom())
        .flat_map(|y| (rect.left()..rect.right()).map(move |x| (x, y)))
        .find(|(x, y)| {
            paint.at(*x, *y).is_some_and(|trail| {
                model::scroller_in(tree, trail) == Some(scroller)
                    && modal.is_none_or(|modal| trail.contains(&modal))
            })
        })
}

/// Does `step` to a copy, a panic that gets out a violation.
fn probe(r: &mut TestApp, step: Step) -> Result<(), Violation> {
    r.apply(step);
    match r.escaped.clone() {
        Some((step, message)) => Err(Violation::Panicked { step, message }),
        None => Ok(()),
    }
}

/// The first line two screens differ on, `None` when they're the same.
fn difference(before: &str, after: &str) -> Option<String> {
    if before == after {
        return None;
    }
    let (mut a, mut b) = (before.lines(), after.lines());
    for row in 0.. {
        match (a.next(), b.next()) {
            (None, None) => break,
            (x, y) if x != y => {
                return Some(format!(
                    "row {row}: {:?} then {:?}",
                    x.unwrap_or(""),
                    y.unwrap_or("")
                ));
            }
            _ => {}
        }
    }
    Some("trailing rows".to_owned())
}
