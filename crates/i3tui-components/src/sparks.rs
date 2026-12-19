//! Sparks: a one-row chart of recent values, the newest at the right.
//! See docs/components/sparks.md.

use std::rc::Rc;

use i3tui_kernel::{Component, Cx, Draw, DrawCx, Element, Limits, Size, element, leaf};
use i3tui_rows::{num, plot};
use i3tui_theme::Variant;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::base::{Common, Skin, bold, common_options, put, width};

/// The most values kept, more than any terminal is wide.
const MOST: usize = 1024;

/// The fewest cells the last value takes, so a column of Sparks lines up.
const VALUE_ROOM: u16 = 8;

/// A row of bars, one per value, scaled to the highest.
#[derive(Clone)]
pub struct Sparks {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    values: Rc<[f64]>,
    label: Option<String>,
    last_value: bool,
    unit: Option<String>,
    max: Option<f64>,
    variant: Variant,
}

impl Sparks {
    /// `values`, oldest first. Only the newest 1,024 are kept.
    #[must_use]
    pub fn new(values: impl AsRef<[f64]>) -> Self {
        let values = values.as_ref();
        let values = &values[values.len().saturating_sub(MOST)..];
        Self {
            props: Props {
                values: values.into(),
                label: None,
                last_value: false,
                unit: None,
                max: None,
                variant: Variant::Primary,
            },
            common: Common::default(),
        }
    }

    /// Before the bars.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// The newest value after the bars. Off by default.
    #[must_use]
    pub fn last_value(mut self, show: bool) -> Self {
        self.props.last_value = show;
        self
    }

    /// The word after the last value, like `%` or `MB/s`.
    #[must_use]
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.props.unit = Some(unit.into());
        self
    }

    /// The top of the scale. The highest value by default.
    #[must_use]
    pub fn max(mut self, max: f64) -> Self {
        self.props.max = Some(max);
        self
    }

    /// The bars' colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    common_options!();
}

impl From<Sparks> for Element {
    fn from(sparks: Sparks) -> Self {
        sparks.common.apply(element(imp::Sparks, sparks.props))
    }
}

/// The row as drawn.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    values: Rc<[f64]>,
    most: f64,
    label: String,
    value: String,
    bars: Style,
    text: Style,
}

impl Row {
    fn label_room(&self) -> u16 {
        match width(&self.label) {
            0 => 0,
            w => w + 1,
        }
    }

    fn value_room(&self) -> u16 {
        match width(&self.value) {
            0 => 0,
            w => w.max(VALUE_ROOM) + 2,
        }
    }
}

impl Draw for Row {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let y = area.y;
        let label = self.label_room().min(area.width);
        put(buf, area, area.x, y, &self.label, label, self.text);
        let value = self.value_room().min(area.width - label);
        let bars = area.width - label - value;
        // The newest that fit, one a cell, so a narrow row shows a shorter
        // history and never a squeezed one.
        let fit = usize::from(bars).min(self.values.len());
        let shown = &self.values[self.values.len() - fit..];
        let x = area.x + label;
        for (at, v) in (0u16..).zip(shown) {
            put(
                buf,
                area,
                x + at,
                y,
                plot::spark(*v, self.most),
                1,
                self.bars,
            );
        }
        if value > 0 {
            // A number cut short reads as another number, `-0.1` as `-0.`,
            // so one with no room for all of it shows as `…`.
            let w = width(&self.value);
            let (shown, w) = if w <= value {
                (self.value.as_str(), w)
            } else {
                ("…", 1)
            };
            put(buf, area, area.right() - w, y, shown, w, self.text);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let bars = u16::try_from(self.values.len()).unwrap_or(u16::MAX);
        limits.clamp(Size {
            width: self.label_room() + bars.max(1) + self.value_room(),
            height: 1,
        })
    }
}

mod imp {
    use super::{Component, Cx, Element, Props, Row, Skin, Variant, bold, leaf, num};

    pub(super) struct Sparks;

    impl Component for Sparks {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let high = num::range(&p.values).map_or(0.0, |(_, high)| high);
            let most = p
                .max
                .filter(|m| m.is_finite())
                .map_or(high, |m| m.max(high));
            let mut value = String::new();
            if p.last_value
                && let Some(last) = p.values.last()
            {
                value = num::number(*last, 1);
                if let Some(unit) = &p.unit {
                    value = format!("{value} {unit}");
                }
            }
            // With no colour the variant's word says what it means.
            if skin.look.plain
                && let Some(word) = p.variant.word()
            {
                value = if value.is_empty() {
                    word.to_owned()
                } else {
                    format!("{value} {word}")
                };
            }
            let mut bars = skin.ink(skin.variant(p.variant));
            if p.variant == Variant::Primary {
                bars = bars.patch(bold());
            }
            leaf(Row {
                values: p.values.clone(),
                most,
                label: p.label.clone().unwrap_or_default(),
                value,
                bars,
                text: skin.text(),
            })
        }
    }
}
