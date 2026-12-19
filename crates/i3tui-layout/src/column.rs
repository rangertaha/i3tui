//! Children one under another, what a `Col` and a `Container` hold.

use i3tui_kernel::{Children, Layout, Limits, Size};
use ratatui_core::layout::Rect;

/// Children one under another, each as tall as it measures. The last
/// shown child takes what's left, so one child fills its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Column;

impl Layout for Column {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let mut size = Size::default();
        for i in 0..children.len() {
            let child = children.measure(i, limits);
            size.width = size.width.max(child.width);
            size.height = size.height.saturating_add(child.height);
        }
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        stack_down(area, children, out);
    }
}

/// Places `children` one under another in `area`, see [`Column`].
pub(crate) fn stack_down(area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
    let last = (0..children.len()).rev().find(|i| !children.hidden(*i));
    let mut y = area.y;
    for i in 0..children.len() {
        let left = area.bottom().saturating_sub(y);
        if children.hidden(i) {
            out.push(Rect::ZERO);
            continue;
        }
        let height = if Some(i) == last {
            left
        } else {
            let limits = Limits {
                min: Size::default(),
                max: Size {
                    width: area.width,
                    height: left,
                },
            };
            children.measure(i, limits).height.min(left)
        };
        out.push(Rect::new(area.x, y, area.width, height));
        y = y.saturating_add(height);
    }
}
