//! Placeholder: bars that hold a component's shape while its data loads.
//! See docs/components/placeholder.md.

use std::time::Duration;

use i3tui_kernel::{Canvas, Component, Cx, Draw, DrawCx, Element, Limits, Size, element, leaf};
use i3tui_theme::Role;
use ratatui_core::buffer::Buffer;
use ratatui_core::style::Style;

use crate::base::{Common, Skin, common_options, use_frame};

/// Rows of `░` bars in the theme's muted colour.
#[derive(Clone)]
pub struct Placeholder {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    lines: u16,
    widths: Option<Vec<u16>>,
    wave: bool,
}

impl Placeholder {
    /// `n` rows of bars.
    #[must_use]
    pub fn lines(n: u16) -> Self {
        Self {
            props: Props {
                lines: n,
                widths: None,
                wave: true,
            },
            common: Common::default(),
        }
    }

    /// The bars of each row, in cells, two apart: give it the column
    /// widths of what it stands in for. Each row's bars come out a little
    /// shorter or longer, fixed per place in the tree, so it doesn't look
    /// like a grid.
    #[must_use]
    pub fn widths(mut self, widths: &[u16]) -> Self {
        self.props.widths = Some(widths.to_vec());
        self
    }

    /// A slow shimmer, on by default. Reduced motion stops it.
    #[must_use]
    pub fn wave(mut self, wave: bool) -> Self {
        self.props.wave = wave;
        self
    }

    common_options!();
}

impl From<Placeholder> for Element {
    fn from(placeholder: Placeholder) -> Self {
        let el = if placeholder.props.wave {
            element(imp::Shimmer, placeholder.props).pause_when_hidden()
        } else {
            element(imp::Placeholder, placeholder.props)
        };
        placeholder.common.apply(el)
    }
}

/// A number from `seed` and `n` that looks random and never changes.
fn noise(seed: u64, n: u64) -> u64 {
    // splitmix64's finaliser.
    let mut z = seed ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// FNV-1a of a container's path, so its bars stay put between renders.
fn seed(path: &str) -> u64 {
    path.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[derive(Clone, Debug, PartialEq)]
struct Bars {
    lines: u16,
    widths: Option<Vec<u16>>,
    seed: u64,
    /// Where the shimmer is, in cells from the left.
    wave: Option<u16>,
    style: Style,
    shine: Style,
    plain: bool,
}

impl Bars {
    /// How long bar `j` of row `r` is drawn, out of `w`.
    fn length(&self, r: u16, j: usize, w: u16) -> u16 {
        let n = u64::from(r) << 16 | u64::try_from(j).unwrap_or(0);
        let off = u16::try_from(noise(self.seed, n) % u64::from(w / 3 + 1)).unwrap_or(0);
        w - off
    }

    /// Draws one cell of a bar, brighter near the shimmer at `wave`.
    fn cell(&self, buf: &mut Buffer, (x, y): (u16, u16), wave: Option<u16>) {
        let shining = wave.is_some_and(|at| x.abs_diff(at) < 3);
        let (glyph, style) = match (shining, self.plain) {
            (true, true) => ("▒", self.style),
            (true, false) => ("░", self.shine),
            _ => ("░", self.style),
        };
        if let Some(cell) = buf.cell_mut((x, y)) {
            cell.set_symbol(glyph).set_style(style);
        }
    }
}

impl Draw for Bars {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        let area = area.intersection(buf.area);
        let rows = self.lines.min(area.height);
        let wave = self.wave.map(|at| area.x + at % (area.width + 6));
        for r in 0..rows {
            let y = area.y + r;
            if let Some(widths) = &self.widths {
                let mut x = area.x;
                for (j, w) in widths.iter().enumerate() {
                    let end = x.saturating_add(self.length(r, j, *w)).min(area.right());
                    for cx in x..end {
                        self.cell(buf, (cx, y), wave);
                    }
                    x = x.saturating_add(*w).saturating_add(2);
                    if x >= area.right() {
                        break;
                    }
                }
            } else {
                // Between 40 and 90 % of the row.
                let n = noise(self.seed, u64::from(r)) % 51 + 40;
                let len = u16::try_from(u64::from(area.width) * n / 100).unwrap_or(0);
                for cx in area.x..area.x + len {
                    self.cell(buf, (cx, y), wave);
                }
            }
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let width = self.widths.as_ref().map_or(limits.max.width, |widths| {
            let sum = widths.iter().fold(0u16, |s, w| s.saturating_add(*w));
            let gaps = u16::try_from(widths.len().saturating_sub(1)).unwrap_or(0) * 2;
            sum.saturating_add(gaps)
        });
        limits.clamp(Size {
            width,
            height: self.lines,
        })
    }
}

fn bars(cx: &mut Cx, props: &Props, wave: Option<u16>) -> Element {
    let skin = Skin::of(cx);
    leaf(Bars {
        lines: props.lines,
        widths: props.widths.clone(),
        seed: seed(cx.path()),
        wave,
        style: skin.muted(),
        shine: skin.ink(skin.role(Role::Text)),
        plain: skin.look.plain,
    })
}

mod imp {
    use super::{Component, Cx, Duration, Element, Props, Skin, bars, use_frame};

    pub(super) struct Placeholder;

    impl Component for Placeholder {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            bars(cx, props, None)
        }
    }

    /// The bars with a shimmer that moves a cell every 150 ms.
    pub(super) struct Shimmer;

    impl Component for Shimmer {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let still = Skin::of(cx).look.still;
            let n = use_frame(cx, Duration::from_millis(150), still);
            let wave = (!still).then(|| u16::try_from(n % 1024).unwrap_or(0));
            bars(cx, props, wave)
        }
    }
}
