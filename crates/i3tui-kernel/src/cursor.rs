//! The terminal's cursor: where a focused leaf is typing, and the window's
//! focus that hides it.
//!
//! A leaf calls [`DrawCx::set_cursor`] as it draws. The kernel keeps the
//! last one a frame set, and the host reads it with [`Kernel::cursor`] to
//! put the terminal's own cursor there. A view that lost the focus
//! ([`Event::FocusLost`]) draws no focus at all, so it sets no cursor.
//!
//! [`Event::FocusLost`]: crate::Event::FocusLost

use std::cell::Cell;

use ratatui_core::layout::Rect;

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

/// How cells of the buffer a leaf draws into map to the frame's buffer.
/// A leaf cut by a scroll draws into a scratch buffer of its own, at
/// other coordinates, and only part of it is copied out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ToScreen {
    /// Added to a cell of the buffer drawn into to give the frame's cell.
    shift: (i32, i32),
    /// The frame's cells a leaf's drawing ends up in.
    clip: Rect,
}

impl ToScreen {
    /// Drawing straight into the frame's buffer, shown within `clip`.
    pub(crate) fn frame(clip: Rect) -> Self {
        Self {
            shift: (0, 0),
            clip,
        }
    }

    /// The frame's cell for `x`, `y`, `None` when it isn't shown.
    fn map(self, x: u16, y: u16) -> Option<(u16, u16)> {
        let x = u16::try_from(i32::from(x) + self.shift.0).ok()?;
        let y = u16::try_from(i32::from(y) + self.shift.1).ok()?;
        let clip = self.clip;
        (x >= clip.x && x < clip.right() && y >= clip.y && y < clip.bottom()).then_some((x, y))
    }

    /// `rect`, in the buffer drawn into, as the frame's cells.
    fn rect(self, rect: Rect) -> Rect {
        let x = i32::from(rect.x) + self.shift.0;
        let y = i32::from(rect.y) + self.shift.1;
        let (Ok(left), Ok(top)) = (u16::try_from(x.max(0)), u16::try_from(y.max(0))) else {
            return Rect::default();
        };
        // What starts left of or above the frame loses that part.
        let width = rect
            .width
            .saturating_sub(u16::try_from(-x.min(0)).unwrap_or(u16::MAX));
        let height = rect
            .height
            .saturating_sub(u16::try_from(-y.min(0)).unwrap_or(u16::MAX));
        Rect::new(left, top, width, height)
    }

    /// Drawing into a buffer whose cell `from` is copied to this one's
    /// `on`, along with the cells after it that fit in `on`.
    pub(crate) fn copied(self, from: (u16, u16), on: Rect) -> Self {
        Self {
            shift: (
                self.shift.0 + i32::from(on.x) - i32::from(from.0),
                self.shift.1 + i32::from(on.y) - i32::from(from.1),
            ),
            clip: self.clip.intersection(self.rect(on)),
        }
    }

    /// Only what lands in `area` of the buffer drawn into shows.
    pub(crate) fn within(self, area: Rect) -> Self {
        Self {
            clip: self.clip.intersection(self.rect(area)),
            ..self
        }
    }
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

impl DrawCx {
    /// Puts the terminal's cursor at `x`, `y`, in buffer cells, drawn as
    /// `shape`. Only a focused leaf sets it, and only inside its own area
    /// where it shows, so a leaf can call it whatever its focus. The last
    /// call in a frame wins.
    pub fn set_cursor(&self, x: u16, y: u16, shape: CursorShape) {
        let area = self.area();
        let inside = x >= area.x && x < area.right() && y >= area.y && y < area.bottom();
        if !self.focused() || !inside {
            return;
        }
        // A leaf cut by a scroll draws into a buffer of its own.
        if let Some((x, y)) = self.to_screen().map(x, y) {
            SET.with(|set| set.set(Some(Cursor { x, y, shape })));
        }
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
