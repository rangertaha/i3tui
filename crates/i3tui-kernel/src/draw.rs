//! Leaves: containers with no children that draw themselves.

use std::any::{Any, TypeId};
use std::rc::Rc;
use std::time::Duration;

use ratatui_core::buffer::{Buffer, CellWidth};
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;
use ratatui_core::text::Span;
use unicode_width::UnicodeWidthStr;

use crate::cursor::ToScreen;
use crate::element::{Element, ElementKind};
use crate::layout::{Limits, Size};
use crate::short_name;

/// What a leaf may read while it draws.
pub struct DrawCx {
    now: Duration,
    area: Rect,
    focused: bool,
    to_screen: ToScreen,
}

impl DrawCx {
    /// Drawing straight into the frame's buffer.
    pub(crate) fn new(now: Duration, area: Rect, focused: bool) -> Self {
        Self::mapped(now, area, focused, ToScreen::frame(area))
    }

    /// Drawing into a buffer whose cells map to the frame's by `to_screen`.
    pub(crate) fn mapped(now: Duration, area: Rect, focused: bool, to_screen: ToScreen) -> Self {
        Self {
            now,
            area,
            focused,
            to_screen,
        }
    }

    pub(crate) fn to_screen(&self) -> ToScreen {
        self.to_screen
    }

    /// Whether the view being drawn has focus on this leaf, or on the
    /// nearest focusable above it. Unlike [`Focus::has`] it's per view,
    /// so a shared container shows focus only where it has it. Use this
    /// to draw focus.
    ///
    /// [`Focus::has`]: crate::Focus::has
    #[must_use]
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// Time since the kernel started, as [`Kernel::advance`] last said.
    ///
    /// [`Kernel::advance`]: crate::Kernel::advance
    #[must_use]
    pub fn now(&self) -> Duration {
        self.now
    }

    /// Where this leaf is drawn.
    #[must_use]
    pub fn area(&self) -> Rect {
        self.area
    }
}

/// A leaf that draws itself into its rect.
///
/// `draw` runs every frame, so it must not allocate or read the clock.
pub trait Draw: 'static {
    /// Draws into `area` of `buf`.
    fn draw(&self, area: Rect, buf: &mut Buffer, cx: &DrawCx);

    /// The size it wants inside `limits`. All of it, unless it says otherwise.
    fn measure(&self, limits: Limits) -> Size {
        limits.max
    }
}

/// A [`Draw`] behind `dyn`, compared by its type and value.
pub(crate) trait AnyDraw: 'static {
    fn identity(&self) -> TypeId;
    fn name(&self) -> &'static str;
    fn as_any(&self) -> &dyn Any;
    fn eq_dyn(&self, other: &dyn AnyDraw) -> bool;
    fn draw(&self, area: Rect, buf: &mut Buffer, cx: &DrawCx);
    fn measure(&self, limits: Limits) -> Size;
}

impl<D: Draw + PartialEq> AnyDraw for D {
    fn identity(&self) -> TypeId {
        TypeId::of::<D>()
    }

    fn name(&self) -> &'static str {
        short_name(std::any::type_name::<D>())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn eq_dyn(&self, other: &dyn AnyDraw) -> bool {
        other.as_any().downcast_ref::<D>() == Some(self)
    }

    fn draw(&self, area: Rect, buf: &mut Buffer, cx: &DrawCx) {
        Draw::draw(self, area, buf, cx);
    }

    fn measure(&self, limits: Limits) -> Size {
        Draw::measure(self, limits)
    }
}

/// A leaf as an element.
pub fn leaf<D: Draw + PartialEq + Clone>(d: D) -> Element {
    Element::new(ElementKind::Leaf(Rc::new(d)))
}

/// One line of text, cut with `…` when it doesn't fit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text {
    text: String,
    style: Style,
}

impl Text {
    /// Text with the default style.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: Style::default(),
        }
    }

    /// This text in `style`.
    #[must_use]
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// The line drawn: the first, since a Text is one row.
    fn line(&self) -> &str {
        self.text.lines().next().unwrap_or("")
    }
}

impl Draw for Text {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        if area.is_empty() {
            return;
        }
        let line = self.line();
        let max = usize::from(area.width);
        if line.width() <= max {
            buf.set_stringn(area.x, area.y, line, max, self.style);
            return;
        }
        // Keep what fits in all but the last cell, which gets the `…`.
        // Cut by slicing, not by building a string, so a frame allocates nothing.
        // Grapheme by grapheme, as the buffer draws: char by char an emoji
        // made of several is cut in two, and one with a variation selector
        // counts a cell short.
        let room = max - 1;
        let (mut used, mut end) = (0, 0);
        for grapheme in Span::raw(line).styled_graphemes(Style::default()) {
            let width = usize::from(grapheme.symbol.cell_width());
            if used + width > room {
                break;
            }
            used += width;
            // The grapheme is a slice of `line`: where it ends in it.
            end = grapheme.symbol.as_ptr().addr() - line.as_ptr().addr() + grapheme.symbol.len();
        }
        buf.set_stringn(area.x, area.y, &line[..end], room, self.style);
        // `used <= room < area.width`, so it fits in a u16.
        let x = area.x + u16::try_from(used).unwrap_or(0);
        buf.set_stringn(x, area.y, "…", 1, self.style);
    }

    fn measure(&self, limits: Limits) -> Size {
        let width = u16::try_from(self.line().width()).unwrap_or(u16::MAX);
        limits.clamp(Size { width, height: 1 })
    }
}

impl From<Text> for Element {
    fn from(text: Text) -> Self {
        leaf(text)
    }
}

#[cfg(test)]
mod tests {
    use super::{Draw, Text};
    use crate::layout::{Limits, Size};

    fn limits(width: u16, height: u16) -> Limits {
        Limits {
            min: Size::default(),
            max: Size { width, height },
        }
    }

    #[test]
    fn text_measures_its_width_in_cells_on_one_row() {
        assert_eq!(
            Text::new("ab宽").measure(limits(10, 5)),
            Size {
                width: 4,
                height: 1
            }
        );
        assert_eq!(Text::new("abcdef").measure(limits(3, 5)).width, 3);
    }
}
