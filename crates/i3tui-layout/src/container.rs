//! `Container`, the outer box of a page. See docs/layout/containers.md.

use i3tui_kernel::{Children, Component, Cx, Element, Layout, Limits, Size, element};
use ratatui_core::layout::Rect;

use crate::column::stack_down;
use crate::slot::Slot;
use crate::{Breakpoint, Breakpoints, use_breakpoint, use_breakpoints};

/// The outer box of a page. Its children go one under another inside
/// its padding, and the last one takes the height that's left.
///
/// A fluid container takes the full width. A fixed one is capped at
/// 4 cells under the width its breakpoint starts at, and centred.
pub struct Container {
    children: Vec<Element>,
    /// The breakpoint it's capped from, `None` when it's fluid.
    fixed_from: Option<Breakpoint>,
    padding: u16,
}

impl Container {
    /// A fluid container, the full width.
    #[must_use]
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            fixed_from: None,
            padding: 1,
        }
    }

    /// A container capped at its breakpoint's width, the full width at
    /// `Xs`.
    #[must_use]
    pub fn fixed() -> Self {
        Self::fixed_from(Breakpoint::Sm)
    }

    /// Fluid below `bp` and capped from `bp` up.
    #[must_use]
    pub fn fixed_from(bp: Breakpoint) -> Self {
        Self {
            fixed_from: Some(bp.max(Breakpoint::Sm)),
            ..Self::new()
        }
    }

    /// Cells of padding on the left and the right, 1 unless you set it.
    #[must_use]
    pub fn padding(mut self, cells: u16) -> Self {
        self.padding = cells;
        self
    }

    /// Adds a child, under the ones before it.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }
}

impl Default for Container {
    fn default() -> Self {
        Self::new()
    }
}

impl From<Container> for Element {
    fn from(container: Container) -> Self {
        element(
            imp::Container,
            Props {
                children: Slot::new(container.children),
                fixed_from: container.fixed_from,
                padding: container.padding,
            },
        )
    }
}

#[derive(Clone, PartialEq)]
struct Props {
    children: Slot,
    fixed_from: Option<Breakpoint>,
    padding: u16,
}

/// The widest a fixed container gets at `bp`, `None` for the full width.
fn cap(fixed_from: Option<Breakpoint>, bp: Breakpoint, points: &Breakpoints) -> Option<u16> {
    let from = fixed_from?;
    (bp >= from).then(|| points.start(bp).saturating_sub(4))
}

mod imp {
    use super::{Component, Cx, Element, Props, Sheet, cap, use_breakpoint, use_breakpoints};

    /// Named for its path segment.
    pub(super) struct Container;

    impl Component for Container {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let bp = use_breakpoint(cx);
            let points = use_breakpoints(cx);
            props.children.stack().layout(Sheet {
                max: cap(props.fixed_from, bp, &points),
                padding: props.padding,
            })
        }
    }
}

/// Children one under another in a centred box at most `max` wide,
/// inside `padding` cells on each side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sheet {
    max: Option<u16>,
    padding: u16,
}

impl Sheet {
    fn inner(self, area: Rect) -> Rect {
        let width = self.max.map_or(area.width, |max| max.min(area.width));
        let x = area.x + (area.width - width) / 2;
        let pad = self.padding.min(width / 2);
        Rect::new(x + pad, area.y, width - 2 * pad, area.height)
    }
}

impl Layout for Sheet {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let inner = self.inner(Rect::new(0, 0, limits.max.width, limits.max.height));
        let mut height = 0u16;
        for i in 0..children.len() {
            let child = children.measure(
                i,
                Limits {
                    min: Size::default(),
                    max: Size {
                        width: inner.width,
                        height: limits.max.height,
                    },
                },
            );
            height = height.saturating_add(child.height);
        }
        limits.clamp(Size {
            width: limits.max.width,
            height,
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        stack_down(self.inner(area), children, out);
    }
}
