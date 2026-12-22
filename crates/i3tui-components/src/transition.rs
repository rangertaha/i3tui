//! Transitions, as MUI's are: wrappers that bring what they hold in and
//! out over 150 ms. [`Fade`] steps its colours from the ground, [`Slide`]
//! reveals it from an edge, [`Collapse`] grows its height from nothing,
//! pushing what's below down, and [`Grow`] grows it from its middle.
//! With reduced motion (`I3TUI_REDUCED_MOTION`) each just shows or hides.
//! See docs/components/transitions.md.

use i3tui_kernel::{Element, component};

use crate::base::{Common, Slot, common_options};
use crate::layer::Edge;

/// How a transition brings its child in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Fade,
    Slide(Edge),
    Collapse,
    Grow,
}

#[derive(Clone, PartialEq)]
struct Props {
    kind: Kind,
    child: Slot,
    open: bool,
}

impl Props {
    fn new(kind: Kind, child: Element) -> Self {
        Self {
            kind,
            child: Slot::new(vec![child]),
            open: true,
        }
    }
}

macro_rules! transition {
    ($(#[$doc:meta])* $name:ident, $kind:expr) => {
        $(#[$doc])*
        #[derive(Clone)]
        pub struct $name {
            props: Props,
            common: Common,
        }

        impl $name {
            /// `child`, shown: give it `.open(false)` to bring it out.
            #[must_use]
            pub fn new(child: impl Into<Element>) -> Self {
                Self {
                    props: Props::new($kind, child.into()),
                    common: Common::default(),
                }
            }

            /// Brought in while true, out while false. True by default,
            /// so it comes in as it first shows.
            #[must_use]
            pub fn open(mut self, open: bool) -> Self {
                self.props.open = open;
                self
            }

            common_options!();
        }

        impl From<$name> for Element {
            fn from(t: $name) -> Self {
                t.common.apply(component(imp::moving, t.props))
            }
        }
    };
}

transition!(
    /// Fades its child in from the ground colour, and out to it.
    Fade,
    Kind::Fade
);

transition!(
    /// Reveals its child from an edge, the left by default, and hides it
    /// back into it.
    Slide,
    Kind::Slide(Edge::Left)
);

impl Slide {
    /// The edge it comes in from.
    #[must_use]
    pub fn edge(mut self, edge: Edge) -> Self {
        self.props.kind = Kind::Slide(edge);
        self
    }
}

transition!(
    /// Grows its child's height from nothing to all of it, what's below
    /// moving down with it, and shrinks it back.
    Collapse,
    Kind::Collapse
);

transition!(
    /// Grows its child from its middle to its whole size, and shrinks it
    /// back.
    Grow,
    Kind::Grow
);

mod imp {
    use std::time::Duration;

    use i3tui_kernel::{
        Canvas, Children, Cx, Draw, DrawCx, Element, Layout, Limits, Size, Stack, leaf,
    };
    use i3tui_theme::{Role, mix};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Color;

    use super::{Kind, Props};
    use crate::base::Skin;
    use crate::layer::{Edge, nothing};
    use crate::rows::SLIDE;

    /// A frame while it moves.
    const FRAME: Duration = Duration::from_millis(16);

    /// Which way it was last set, and since when it's been moving there.
    struct Motion {
        open: bool,
        since: Option<Duration>,
    }

    /// How much of it shows, in thousandths: 0 out, 1000 all in.
    fn shown(open: bool, age: Option<Duration>) -> u16 {
        let done = age.map_or(1.0, |age| {
            i3tui_rows::num::fraction(age.as_secs_f64(), 0.0, SLIDE.as_secs_f64())
        });
        let part = if open { done } else { 1.0 - done };
        // 0 to 1000 by the fraction's clamp.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let thousandths = (part * 1000.0).round() as u16;
        thousandths.min(1000)
    }

    pub(super) fn moving(cx: &mut Cx, p: &Props) -> Element {
        let skin = Skin::of(cx);
        let now = cx.now();
        // Shown open, it comes in, as it does when opened after.
        let motion = cx.use_ref(|| Motion {
            open: p.open,
            since: (p.open && !skin.look.still).then_some(now),
        });
        let (open, since) = {
            let mut m = motion.borrow_mut();
            if m.open != p.open {
                m.open = p.open;
                m.since = (!skin.look.still).then_some(now);
            }
            if m.since
                .is_some_and(|since| now.saturating_sub(since) >= SLIDE)
            {
                m.since = None;
            }
            (m.open, m.since)
        };
        cx.use_tick_when(FRAME, since.is_some());
        if !open && since.is_none() {
            return nothing();
        }
        let part = shown(open, since.map(|since| now.saturating_sub(since)));
        let mut stack = Stack::new();
        for child in p.child.iter() {
            stack = stack.child(child);
        }
        if p.kind == Kind::Fade && part < 1000 {
            stack = stack.child(leaf(Faded {
                part,
                ground: skin.role(Role::Ground),
                text: skin.role(Role::Text),
            }));
        }
        Element::from(stack).layout(Reveal { kind: p.kind, part })
    }

    /// `cells` cut to `part` thousandths, at least one while any shows.
    fn of(cells: u16, part: u16) -> u16 {
        if part == 0 {
            return 0;
        }
        let cut = u32::from(cells) * u32::from(part) / 1000;
        u16::try_from(cut).unwrap_or(cells).clamp(1, cells.max(1))
    }

    /// Lays its child out as much of it as shows.
    struct Reveal {
        kind: Kind,
        part: u16,
    }

    impl Layout for Reveal {
        fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
            let full = children.measure(0, limits);
            if self.kind == Kind::Collapse {
                // Its room grows with it, so what's below moves.
                return Size {
                    width: full.width,
                    height: of(full.height, self.part),
                };
            }
            full
        }

        fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
            let (w, h) = (of(area.width, self.part), of(area.height, self.part));
            let rect = match self.kind {
                Kind::Fade | Kind::Collapse => area,
                Kind::Slide(Edge::Left) => Rect { width: w, ..area },
                Kind::Slide(Edge::Right) => Rect {
                    x: area.right().saturating_sub(w),
                    width: w,
                    ..area
                },
                Kind::Slide(Edge::Top) => Rect { height: h, ..area },
                Kind::Slide(Edge::Bottom) => Rect {
                    y: area.bottom().saturating_sub(h),
                    height: h,
                    ..area
                },
                Kind::Grow => Rect::new(
                    area.x + (area.width - w) / 2,
                    area.y + (area.height - h) / 2,
                    w,
                    h,
                ),
            };
            out.push(rect);
            // The fade's leaf, over all of it.
            out.push(area);
        }
    }

    /// Over its child while it fades: each colour `part` thousandths of
    /// the way from the ground to its own.
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Faded {
        part: u16,
        ground: Color,
        /// For text in the terminal's own colour.
        text: Color,
    }

    impl Draw for Faded {
        fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
            let area = Rect::new(0, 0, c.area().width, c.area().height);
            let gone = 100 - self.part / 10;
            let (ground, text) = (self.ground, self.text);
            c.recolour(area, |fg, bg| {
                let under = if matches!(bg, Color::Rgb(..)) {
                    bg
                } else {
                    ground
                };
                let fg = if matches!(fg, Color::Rgb(..)) {
                    fg
                } else {
                    text
                };
                (mix(fg, under, gone), bg)
            });
        }
    }
}
