//! Footer: the bar along the bottom of an app or a card. See
//! docs/components/footer.md.

use i3tui_kernel::{Children, Element, Layout, Limits, Size, element};
use i3tui_theme::Variant;
use ratatui_core::layout::Rect;

use crate::base::{Common, Slot, common_options};

/// Cells between the sides, and between the parts of one side.
const GAP: u16 = 2;

/// Text and links at the left, the centre and the right of one shaded
/// row, the keys that matter with what they do, and a small line under
/// it, a copyright say. The counterpart of [`Navbar`](crate::Navbar).
/// When the row is short the right gives way first, then the centre;
/// the left always shows, its key hints dropped from the last.
#[derive(Clone)]
pub struct Footer {
    props: Props,
    left: Vec<Element>,
    center: Vec<Element>,
    right: Vec<Element>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    left: Slot,
    center: Slot,
    right: Slot,
    hints: Vec<(String, String)>,
    small: Option<String>,
    variant: Option<Variant>,
}

impl Default for Footer {
    fn default() -> Self {
        Self::new()
    }
}

impl Footer {
    /// An empty bar.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                left: Slot::default(),
                center: Slot::default(),
                right: Slot::default(),
                hints: Vec::new(),
                small: None,
                variant: None,
            },
            left: Vec::new(),
            center: Vec::new(),
            right: Vec::new(),
            common: Common::default(),
        }
    }

    /// Content after the left's: a `Text`, a [`Link`](crate::Link), a
    /// badge.
    #[must_use]
    pub fn left(mut self, part: impl Into<Element>) -> Self {
        self.left.push(part.into());
        self
    }

    /// Content after the centre's, the whole of it centred on the row.
    #[must_use]
    pub fn center(mut self, part: impl Into<Element>) -> Self {
        self.center.push(part.into());
        self
    }

    /// Content after the right's, the last of it at the right edge.
    #[must_use]
    pub fn right(mut self, part: impl Into<Element>) -> Self {
        self.right.push(part.into());
        self
    }

    /// A key and what it does, after the left's content: the key bold in
    /// the accent, what it does muted, as the tiling's hints are.
    #[must_use]
    pub fn hint(mut self, key: impl Into<String>, does: impl Into<String>) -> Self {
        self.props.hints.push((key.into(), does.into()));
        self
    }

    /// A small muted line under the bar, centred: a copyright, a version.
    #[must_use]
    pub fn small(mut self, text: impl Into<String>) -> Self {
        self.props.small = Some(text.into());
        self
    }

    /// The bar's ground: `Light` or `Dark`. The theme's bar colour by
    /// default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = Some(variant);
        self
    }

    common_options!();
}

impl From<Footer> for Element {
    fn from(mut footer: Footer) -> Self {
        footer.props.left = Slot::new(footer.left);
        footer.props.center = Slot::new(footer.center);
        footer.props.right = Slot::new(footer.right);
        footer.common.apply(element(imp::Footer, footer.props))
    }
}

/// The ground over the whole rect, then the left, the centre and the
/// right on the first row, and the small line, if any, on the second.
/// A side that doesn't fit gets no room, so Tab passes its links.
struct Sides {
    small: bool,
}

/// Where each side goes on a row `room` cells wide, given how wide each
/// is: `(x, width)`, `None` for one given way.
fn place(room: u16, left: u16, center: u16, right: u16) -> [Option<(u16, u16)>; 3] {
    let gap = |a: u16, b: u16| if a > 0 && b > 0 { GAP } else { 0 };
    let all = left
        .saturating_add(center)
        .saturating_add(right)
        .saturating_add(gap(left, center.max(right)))
        .saturating_add(gap(center, right));
    let show_right = right > 0 && all <= room;
    let right_x = room.saturating_sub(right);
    let before_right = if show_right {
        right_x.saturating_sub(gap(center.max(left), right))
    } else {
        room
    };
    let after_left = left.saturating_add(gap(left, center));
    let show_center = center > 0 && after_left.saturating_add(center) <= before_right;
    let center_at = show_center.then(|| {
        let ideal = room.saturating_sub(center) / 2;
        let last = before_right.saturating_sub(center);
        (ideal.max(after_left).min(last), center)
    });
    let left_wide = if show_center || show_right {
        left
    } else {
        room
    };
    [
        Some((0, left_wide.min(room))),
        center_at,
        show_right.then_some((right_x, right)),
    ]
}

impl Layout for Sides {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 1 + u16::from(self.small),
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(area);
        // A cell clear at each end, as the navbar keeps.
        let pad = u16::from(area.width > 2);
        let room = area.width.saturating_sub(pad * 2);
        let limits = Limits {
            min: Size::default(),
            max: Size {
                width: room,
                height: 1,
            },
        };
        let mut wide = |i: usize| children.measure(i, limits).width;
        let (left, center, right) = (wide(1), wide(2), wide(3));
        for at in place(room, left, center, right) {
            out.push(match at {
                Some((x, width)) => Rect::new(area.x + pad + x, area.y, width, area.height.min(1)),
                None => Rect::new(area.x, area.y, 0, 0),
            });
        }
        if self.small {
            let below = area.height.saturating_sub(1).min(1);
            out.push(Rect::new(area.x, area.y + 1, area.width, below));
        }
    }
}

mod imp {
    use i3tui_kernel::{Canvas, Component, Cx, Draw, DrawCx, Element, Limits, Size, Stack, leaf};
    use i3tui_text::cells::CellStr;
    use i3tui_theme::Role;
    use ratatui_core::style::Style;

    use super::{GAP, Props, Sides};
    use crate::base::{Align, Fill, Flow, Grow, Skin, Strip, bold};

    pub(super) struct Footer;

    impl Component for Footer {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let ground = if skin.look.plain {
                Style::new()
            } else {
                p.variant
                    .and_then(|v| skin.surface(v))
                    .unwrap_or_else(|| skin.block(skin.role(Role::Bar)))
            };
            let muted = ground.patch(skin.muted());
            let side = |parts: &crate::base::Slot, key: &str| {
                let parts = parts
                    .iter()
                    .enumerate()
                    .map(|(i, el)| el.key(format!("{key}{i}")));
                Flow::row(GAP).of(parts)
            };
            let mut left: Vec<Element> = p
                .left
                .iter()
                .enumerate()
                .map(|(i, el)| el.key(format!("left{i}")))
                .collect();
            if !p.hints.is_empty() {
                let hints = leaf(Hints {
                    pairs: p.hints.clone(),
                    key: ground
                        .patch(skin.ink(skin.role(Role::Focused)))
                        .patch(bold()),
                    does: muted,
                });
                left.push(hints.hint(Grow).key("hints"));
            }
            let mut stack = Stack::new()
                .child(Fill(ground))
                .child(Flow::row(GAP).of(left))
                .child(side(&p.center, "center"))
                .child(side(&p.right, "right"));
            if let Some(small) = &p.small {
                let line = Strip::new().fit(small.clone(), muted);
                stack = stack.child(Flow::row(0).align(Align::Center).of([line.into()]));
            }
            Element::from(stack).layout(Sides {
                small: p.small.is_some(),
            })
        }
    }

    /// Keys, each with what it does after it; a pair that doesn't fit
    /// whole is left off, and those after it.
    #[derive(Clone, PartialEq)]
    struct Hints {
        pairs: Vec<(String, String)>,
        key: Style,
        does: Style,
    }

    impl Hints {
        /// Each pair's width, key and what it does a space apart.
        fn widths(&self) -> impl Iterator<Item = u16> + '_ {
            self.pairs.iter().map(|(key, does)| {
                CellStr::new(key)
                    .width()
                    .get()
                    .saturating_add(1)
                    .saturating_add(CellStr::new(does).width().get())
            })
        }
    }

    impl Draw for Hints {
        fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
            let room = c.area().width;
            let mut x = 0u16;
            for ((key, does), wide) in self.pairs.iter().zip(self.widths()) {
                let start = if x == 0 { 0 } else { x.saturating_add(GAP) };
                if start.saturating_add(wide) > room {
                    break;
                }
                x = start;
                x = x.saturating_add(c.text((x, 0), &CellStr::new(key), self.key).get());
                x = x.saturating_add(c.text((x, 0), &CellStr::new(" "), self.does).get());
                x = x.saturating_add(c.text((x, 0), &CellStr::new(does), self.does).get());
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            let gaps = GAP.saturating_mul(
                u16::try_from(self.pairs.len().saturating_sub(1)).unwrap_or(u16::MAX),
            );
            let width = self.widths().fold(gaps, u16::saturating_add);
            limits.clamp(Size { width, height: 1 })
        }
    }
}
