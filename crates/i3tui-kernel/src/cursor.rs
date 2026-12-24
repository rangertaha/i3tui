//! The terminal's cursor: where a focused leaf is typing, and the window's
//! focus that hides it.
//!
//! A leaf calls [`Canvas::cursor_at`] as it draws. The kernel keeps the
//! last request a focused leaf made in a frame, and the host reads it
//! with [`Kernel::cursor`] to put the terminal's own cursor there. After
//! drawing, the kernel drops the request when:
//!
//! - the cell is outside what the leaf may write, or scrolled out of view
//! - an overlay drawn after the leaf, and not around it, covers the cell
//! - the view lost the window's focus ([`Event::FocusLost`])
//!
//! [`Event::FocusLost`]: crate::Event::FocusLost
//! [`Canvas::cursor_at`]: crate::Canvas::cursor_at

use std::cell::Cell;

use crate::canvas::ToScreen;
use crate::kernel::{Kernel, ViewId, Viewport};
#[cfg(test)]
use crate::testing::plant::{Fault, planted};
use crate::tree::{NodeId, Tree};

/// How the terminal draws its cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorShape {
    /// A thin bar between cells, for text being typed.
    #[default]
    Bar,
    /// The whole cell, as vim's normal mode.
    Block,
    /// A line under the cell, as vim's replace mode.
    Underline,
}

/// Where the terminal's cursor goes, in the buffer's cells, and its shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cursor {
    /// Column.
    pub x: u16,
    /// Row.
    pub y: u16,
    /// How it's drawn.
    pub shape: CursorShape,
}

/// A leaf's request for the cursor, kept until the frame ends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Request {
    pub(crate) cursor: Cursor,
    /// The leaf that asked, `None` for a canvas no leaf of the tree
    /// draws on.
    pub(crate) node: Option<NodeId>,
}

thread_local! {
    /// The request the frame being drawn holds. A frame draws on one
    /// thread from start to end, so one slot does. A leaf may draw a
    /// kernel of its own, whose frame keeps the outer one's aside until
    /// it ends.
    static SET: Cell<Option<Request>> = const { Cell::new(None) };
}

/// Starts a draw pass with no cursor set.
pub(crate) fn begin() {
    SET.with(|set| set.set(None));
}

/// The request the pass holds, if any.
pub(crate) fn take() -> Option<Request> {
    SET.with(Cell::take)
}

/// Puts back what [`take`] took before a frame began, the request of a
/// frame drawing this one inside a leaf.
pub(crate) fn restore(outer: Option<Request>) {
    SET.with(|set| set.set(outer));
}

/// Asks for the cursor at `x`, `y` of the buffer leaf `node` draws into,
/// mapped to the frame's cell by `to_screen`. A cell the frame doesn't
/// show sets nothing.
pub(crate) fn request(
    to_screen: ToScreen,
    node: Option<NodeId>,
    x: u16,
    y: u16,
    shape: CursorShape,
) {
    if let Some((x, y)) = to_screen.map(x, y) {
        let cursor = Cursor { x, y, shape };
        SET.with(|set| set.set(Some(Request { cursor, node })));
    }
}

impl Tree {
    /// The cursor the frame drawing the view rooted at `root` asked for,
    /// if it shows: not when the view is `blurred`, nor when an overlay
    /// drawn after the leaf, and not around it, has something on the
    /// cell. A request outside the leaf's cells, or scrolled away, was
    /// never kept.
    pub(crate) fn resolve_cursor(
        &mut self,
        root: NodeId,
        viewport: Viewport,
        blurred: bool,
    ) -> Option<Cursor> {
        let Request { cursor, node } = take()?;
        if blurred {
            return None;
        }
        // Most views have no overlay, and then nothing more to look at.
        let looks = !self.overlay_nodes.is_empty();
        #[cfg(test)]
        let looks = looks && !planted(Fault::CursorThroughOverlay);
        let (Some(node), true) = (node, looks) else {
            return Some(cursor);
        };
        let overlays = self.overlays(root);
        let trail = self.trail(Some(root), node);
        // The leaf is drawn with the innermost overlay around it, or
        // under them all when there's none.
        let drawn_in = trail
            .iter()
            .find(|id| self.get(**id).is_some_and(|node| node.overlay.is_some()));
        let after = drawn_in
            .and_then(|id| overlays.iter().position(|at| at == id))
            .map_or(0, |at| at + 1);
        let covered = overlays[after..].iter().any(|id| {
            !trail.contains(id)
                && self
                    .hit_overlay(*id, cursor.x, cursor.y, viewport)
                    .is_some()
        });
        (!covered).then_some(cursor)
    }
}

impl Kernel {
    /// Where `view`'s last frame put the terminal's cursor. None when no
    /// focused leaf set one, or the view lost the focus.
    #[must_use]
    pub fn cursor(&self, view: ViewId) -> Option<Cursor> {
        self.views.get(view).and_then(|view| view.cursor)
    }

    /// Whether `view` has the window's focus: true until a
    /// [`Event::FocusLost`] and again after a [`Event::FocusGained`].
    ///
    /// [`Event::FocusLost`]: crate::Event::FocusLost
    /// [`Event::FocusGained`]: crate::Event::FocusGained
    #[must_use]
    pub fn has_window_focus(&self, view: ViewId) -> bool {
        self.views.get(view).is_some_and(|view| !view.blurred)
    }

    /// Notes that `view` gained or lost the window's focus. Its next frame
    /// draws focus, or none, and sets a cursor, or none, and
    /// [`crate::Cx::use_focus`] in it says so too.
    pub(crate) fn window_focus(&mut self, id: ViewId, focused: bool) {
        if let Some(view) = self.views.get_mut(id)
            && view.blurred == focused
        {
            view.blurred = !focused;
            view.drawn_at = None;
            if !focused {
                view.cursor = None;
            }
            // What renders by its focus renders again, with it or without.
            let watching: Vec<_> = view
                .focus
                .trail
                .iter()
                .copied()
                .filter(|node| self.tree.get(*node).is_some_and(|node| node.watches_focus))
                .collect();
            let window: Vec<_> = self
                .tree
                .nodes()
                .filter(|(_, node)| node.watches_window)
                .map(|(id, _)| id)
                .collect();
            for node in watching.into_iter().chain(window) {
                self.tree.mark_dirty(node, crate::Why::Context);
            }
            self.share_focus();
        }
    }
}
