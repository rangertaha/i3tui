//! The terminal's cursor: where a focused leaf is typing, and the window's
//! focus that hides it.
//!
//! A leaf calls [`Canvas::cursor_at`] as it draws. The kernel keeps the
//! last one a frame set, and the host reads it with [`Kernel::cursor`] to
//! put the terminal's own cursor there. A view that lost the focus
//! ([`Event::FocusLost`]) draws no focus at all, so it sets no cursor.
//!
//! [`Event::FocusLost`]: crate::Event::FocusLost
//! [`Canvas::cursor_at`]: crate::Canvas::cursor_at

use std::cell::Cell;

use crate::canvas::ToScreen;
use crate::draw::DrawCx;
use crate::kernel::{Kernel, ViewId};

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

thread_local! {
    /// The cursor the frame being drawn set. A frame draws on one thread
    /// from start to end, so one slot does. A leaf may draw a kernel of
    /// its own, whose frame keeps the outer one's aside until it ends.
    static SET: Cell<Option<Cursor>> = const { Cell::new(None) };
}

/// Starts a draw pass with no cursor set.
pub(crate) fn begin() {
    SET.with(|set| set.set(None));
}

/// The cursor the pass set, if any.
pub(crate) fn take() -> Option<Cursor> {
    SET.with(Cell::take)
}

/// Puts back what [`take`] took before a frame began, the cursor of a
/// frame drawing this one inside a leaf.
pub(crate) fn restore(outer: Option<Cursor>) {
    SET.with(|set| set.set(outer));
}

/// Asks for the cursor at `x`, `y` of the buffer a leaf draws into,
/// mapped to the frame's cell by `to_screen`. A cell the frame doesn't
/// show sets nothing.
pub(crate) fn request(to_screen: ToScreen, x: u16, y: u16, shape: CursorShape) {
    if let Some((x, y)) = to_screen.map(x, y) {
        SET.with(|set| set.set(Some(Cursor { x, y, shape })));
    }
}

impl DrawCx {
    /// Puts the terminal's cursor at `x`, `y`, in buffer cells, drawn as
    /// `shape`. Only a focused leaf sets it, and only inside its own area
    /// where it shows, so a leaf can call it whatever its focus. The last
    /// call in a frame wins. It does what [`Canvas::cursor_at`] does, in
    /// the buffer's cells.
    ///
    /// [`Canvas::cursor_at`]: crate::Canvas::cursor_at
    pub fn set_cursor(&self, x: u16, y: u16, shape: CursorShape) {
        let area = self.area();
        let inside = x >= area.x && x < area.right() && y >= area.y && y < area.bottom();
        if !self.focused() || !inside {
            return;
        }
        request(self.to_screen(), x, y, shape);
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
            for node in watching {
                self.tree.mark_dirty(node, crate::Why::Context);
            }
            self.share_focus();
        }
    }
}
