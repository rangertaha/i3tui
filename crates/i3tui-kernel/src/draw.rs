//! Leaves: containers with no children that draw themselves.

use std::any::{Any, TypeId};
use std::rc::Rc;
use std::time::Duration;

use i3tui_text::cells::{CellStr, CellString};
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::canvas::{Canvas, ToScreen};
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
    /// Draws on `c`, the leaf's own cells of the frame.
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx);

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
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx);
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

    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        Draw::draw(self, c, cx);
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
    /// The line drawn, the first of what it was given, measured once so a
    /// frame neither measures nor allocates.
    line: CellString,
    style: Style,
}

impl Text {
    /// Text with the default style. Only its first line is drawn.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let mut text = text.into();
        if let Some(at) = text.find('\n') {
            text.truncate(at);
        }
        if text.ends_with('\r') {
            text.pop();
        }
        Self {
            line: CellString::new(text),
            style: Style::default(),
        }
    }

    /// This text in `style`.
    #[must_use]
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

impl Draw for Text {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        let line = self.line.as_cell_str();
        if line.fits(area.width) {
            c.text((0, 0), &line, self.style);
            return;
        }
        // What fits in all but the last cell, which gets the `…`. A cut is
        // a slice, so a frame allocates nothing.
        let kept = line.cut(area.width - 1);
        let used = c.text((0, 0), &kept, self.style);
        c.text((used.get(), 0), &CellStr::new("…"), self.style);
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: self.line.width().get(),
            height: 1,
        })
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

    #[test]
    fn text_measures_what_the_buffer_draws_and_never_draws_past_its_room() {
        use ratatui_core::buffer::Buffer;
        use ratatui_core::layout::Rect;
        // Lam-alef is one cell to unicode-width as a whole and two as the
        // buffer draws it, a grapheme at a time.
        for line in [
            "لا",
            "a❤\u{fe0f}b",
            "日本語",
            "e\u{301}x",
            "👨\u{200d}👩\u{200d}👧!",
        ] {
            let text = Text::new(line);
            let wide = text.measure(limits(40, 1)).width;
            for room in 0..=wide + 1 {
                let mut buf = Buffer::empty(Rect::new(0, 0, 40, 1));
                let area = Rect::new(0, 0, room, 1);
                let cx = super::DrawCx::new(std::time::Duration::ZERO, area, false);
                let mut c = crate::canvas::Canvas::new(
                    &mut buf,
                    area,
                    crate::canvas::ToScreen::frame(area),
                    false,
                );
                Draw::draw(&text, &mut c, &cx);
                let used = (0..40u16)
                    .rev()
                    .find(|x| !buf[(*x, 0)].symbol().trim().is_empty())
                    .map_or(0, |x| {
                        x + i3tui_text::cells::width(buf[(x, 0)].symbol()).get()
                    });
                if room >= wide {
                    assert_eq!(used, wide, "{line:?} in {room}");
                } else {
                    assert!(used <= room, "{line:?} in {room}: {used}");
                }
            }
        }
    }
}
