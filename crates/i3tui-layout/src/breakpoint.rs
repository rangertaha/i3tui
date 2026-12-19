//! The six breakpoints by terminal width, and how a container reads the
//! one it's drawn at. See docs/layout/breakpoints.md.

use std::fmt;
use std::rc::Rc;

use i3tui_kernel::{Children, Component, Cx, Element, Provider, Viewport, element};

use crate::slot::Slot;

/// A terminal width where a layout can change, smallest first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Breakpoint {
    /// Under `sm`, 60 columns by default.
    #[default]
    Xs,
    /// From `sm`, 60 columns by default.
    Sm,
    /// From `md`, 100 columns by default.
    Md,
    /// From `lg`, 140 columns by default.
    Lg,
    /// From `xl`, 180 columns by default.
    Xl,
    /// From `xxl`, 220 columns by default.
    Xxl,
}

impl Breakpoint {
    /// Every breakpoint, smallest first.
    pub const ALL: [Self; 6] = [Self::Xs, Self::Sm, Self::Md, Self::Lg, Self::Xl, Self::Xxl];

    /// The breakpoint `width` columns fall in.
    #[must_use]
    pub fn of(width: u16, points: &Breakpoints) -> Self {
        Self::ALL
            .into_iter()
            .rev()
            .find(|bp| width >= points.start(*bp))
            .unwrap_or(Self::Xs)
    }

    /// Its short name as the docs and config files write it, `md` say.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Xs => "xs",
            Self::Sm => "sm",
            Self::Md => "md",
            Self::Lg => "lg",
            Self::Xl => "xl",
            Self::Xxl => "xxl",
        }
    }

    /// Its place in [`Breakpoint::ALL`].
    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

impl fmt::Display for Breakpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The width in columns each breakpoint starts at. `Xs` starts at 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Breakpoints {
    /// Where `Sm` starts.
    pub sm: u16,
    /// Where `Md` starts.
    pub md: u16,
    /// Where `Lg` starts.
    pub lg: u16,
    /// Where `Xl` starts.
    pub xl: u16,
    /// Where `Xxl` starts.
    pub xxl: u16,
}

impl Default for Breakpoints {
    fn default() -> Self {
        Self {
            sm: 60,
            md: 100,
            lg: 140,
            xl: 180,
            xxl: 220,
        }
    }
}

impl Breakpoints {
    /// The width `bp` starts at. A breakpoint never starts before a
    /// smaller one: given out of order, it starts where the largest of
    /// those under it does, so widths step up through the breakpoints in
    /// order and never land in a larger one below a smaller one's start.
    #[must_use]
    pub fn start(&self, bp: Breakpoint) -> u16 {
        let given = |bp: Breakpoint| match bp {
            Breakpoint::Xs => 0,
            Breakpoint::Sm => self.sm,
            Breakpoint::Md => self.md,
            Breakpoint::Lg => self.lg,
            Breakpoint::Xl => self.xl,
            Breakpoint::Xxl => self.xxl,
        };
        Breakpoint::ALL[..=bp.index()]
            .iter()
            .map(|bp| given(*bp))
            .max()
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::{Breakpoint, Breakpoints};

    #[test]
    fn breakpoints_given_out_of_order_step_up_in_order() {
        let points = Breakpoints {
            sm: 120,
            md: 100,
            ..Breakpoints::default()
        };
        // Under where Sm starts is Xs, not Md.
        assert_eq!(Breakpoint::of(110, &points), Breakpoint::Xs);
        assert_eq!(Breakpoint::of(130, &points), Breakpoint::Md);
        assert_eq!(points.start(Breakpoint::Md), 120);
        // Whatever the starts, a wider terminal is never a smaller breakpoint.
        let odd = Breakpoints {
            sm: 200,
            md: 30,
            lg: 90,
            xl: 10,
            xxl: 150,
        };
        let mut last = Breakpoint::Xs;
        for width in 0..300 {
            let bp = Breakpoint::of(width, &odd);
            assert!(bp >= last, "{width}");
            assert!(width >= odd.start(bp), "{width}");
            for smaller in Breakpoint::ALL.iter().filter(|b| **b < bp) {
                assert!(odd.start(*smaller) <= width, "{width} {smaller}");
            }
            last = bp;
        }
    }
}

/// The widths provided above this container, or the defaults.
pub fn use_breakpoints(cx: &mut Cx) -> Breakpoints {
    cx.use_context::<Breakpoints>().unwrap_or_default()
}

/// The breakpoint this container is drawn at.
///
/// That's the nearest [`Breakpoint`] provided above it, as [`Responsive`]
/// gives, or else the one the view's width falls in. Without a
/// [`Responsive`] above it, it renders again on every resize, not only
/// when the breakpoint changes. A shared container sees no view, so it
/// gets `Xs` unless a breakpoint is provided to it.
pub fn use_breakpoint(cx: &mut Cx) -> Breakpoint {
    if let Some(bp) = cx.use_context::<Breakpoint>() {
        return bp;
    }
    let points = use_breakpoints(cx);
    cx.use_context::<Viewport>()
        .map_or(Breakpoint::Xs, |viewport| {
            Breakpoint::of(viewport.width, &points)
        })
}

/// The breakpoint a layout places its children at, read the way
/// [`use_breakpoint`] reads it. A change to it lays the container out
/// again, with no render.
#[must_use]
pub fn breakpoint_in(children: &Children<'_>) -> Breakpoint {
    if let Some(bp) = children.context::<Breakpoint>() {
        return bp;
    }
    let points = children.context::<Breakpoints>().unwrap_or_default();
    children
        .context::<Viewport>()
        .map_or(Breakpoint::Xs, |viewport| {
            Breakpoint::of(viewport.width, &points)
        })
}

/// Provides the [`Breakpoint`] of the view's width to everything under it,
/// so `cx.use_context::<Breakpoint>()` reads it. What reads it renders
/// again only when the terminal crosses a breakpoint.
pub struct Responsive {
    root: Element,
}

impl Responsive {
    /// Provides the breakpoint to `root` and everything under it.
    #[must_use]
    pub fn new(root: impl Into<Element>) -> Self {
        Self { root: root.into() }
    }
}

impl From<Responsive> for Element {
    fn from(responsive: Responsive) -> Self {
        // Transparent, so what it wraps keeps its path.
        let root = responsive.root;
        element(imp::Responsive, Slot(Rc::new(vec![root.clone()]))).wrapping(&root)
    }
}

mod imp {
    use super::{Breakpoint, Component, Cx, Element, Provider, Slot, Viewport, use_breakpoints};

    /// Named for its path segment.
    pub(super) struct Responsive;

    impl Component for Responsive {
        type Props = Slot;

        fn render(&self, cx: &mut Cx, slot: &Slot) -> Element {
            let points = use_breakpoints(cx);
            let bp = cx
                .use_context::<Viewport>()
                .map_or(Breakpoint::Xs, |viewport| {
                    Breakpoint::of(viewport.width, &points)
                });
            Element::from(
                slot.0
                    .iter()
                    .cloned()
                    .fold(Provider::new(bp), Provider::child),
            )
            .transparent()
        }
    }
}
