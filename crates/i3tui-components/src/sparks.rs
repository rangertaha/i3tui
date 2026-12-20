//! Sparks: a one-row chart of recent values, the newest at the right.
//! See docs/components/sparks.md.

use std::rc::Rc;

use i3tui_kernel::{
    Canvas, Component, Cx, Draw, DrawCx, Element, Limits, Size, component, element, leaf,
};
use i3tui_rows::num::{self, Finite};
use i3tui_rows::plot;
use i3tui_theme::Variant;
use ratatui_core::style::Style;

use crate::base::{Common, Skin, bold, common_options, put};
use crate::rows::Feed;
use crate::sourced::{Sourcing, number, use_fed_rows, with_badge};
use i3tui_text::cells::width;

/// The most values kept, more than any terminal is wide.
const MOST: usize = 1024;

/// The fewest cells the last value takes, so a column of Sparks lines up.
const VALUE_ROOM: u16 = 8;

/// A row of bars, one per value, scaled to the highest.
#[derive(Clone)]
pub struct Sparks {
    props: Props,
    sourcing: Sourcing,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    /// None for a gap: a NaN or minus infinity.
    values: Rc<[Option<Finite>]>,
    label: Option<String>,
    last_value: bool,
    unit: Option<String>,
    max: Option<Finite>,
    variant: Variant,
}

impl Sparks {
    /// `values`, oldest first. Only the newest 1,024 are kept. A NaN or
    /// minus infinity is a gap, and infinity a full bar.
    #[must_use]
    pub fn new(values: impl AsRef<[f64]>) -> Self {
        let values = values.as_ref();
        let values = &values[values.len().saturating_sub(MOST)..];
        Self {
            props: Props {
                values: values.iter().map(|v| spark_value(*v)).collect(),
                label: None,
                last_value: false,
                unit: None,
                max: None,
                variant: Variant::Primary,
            },
            sourcing: Sourcing::default(),
            common: Common::default(),
        }
    }

    /// Values from a feed, a row each in Table's change format with a
    /// `value`, in the order the rows came. Only the newest 1,024 show.
    #[must_use]
    pub fn feed(feed: Feed) -> Self {
        let mut sparks = Self::new([]);
        sparks.sourcing.feed = Some(feed);
        sparks
    }

    /// Values from the runtime's source `name`, rows as [`Sparks::feed`]
    /// takes them: `market`, or `market/load` for its lines on one topic.
    /// A badge beside it says how it's doing.
    #[must_use]
    pub fn source(mut self, name: impl Into<String>) -> Self {
        self.sourcing.feed = Some(Feed::source(name));
        self
    }

    /// Its id: `[components.<id>]` in the app config is its section, and
    /// `source = "…"` there feeds it when the code gives no values.
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.sourcing.id = Some(id.into());
        self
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

    /// The top of the scale. The highest value by default, and a NaN
    /// leaves it there.
    #[must_use]
    pub fn max(mut self, max: f64) -> Self {
        self.props.max = Finite::new(max).or(self.props.max);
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
        let el = if sparks.sourcing.on() {
            component(fed_sparks, (sparks.props, sparks.sourcing))
        } else {
            element(imp::Sparks, sparks.props)
        };
        sparks.common.apply(el)
    }
}

/// A value as a spark holds it: a NaN or minus infinity a gap, plus
/// infinity the most there is.
fn spark_value(value: f64) -> Option<Finite> {
    Finite::saturating(value).filter(|_| value != f64::NEG_INFINITY)
}

/// The values read from a feed's rows, oldest first.
fn fed_sparks(cx: &mut Cx, (props, sourcing): &(Props, Sourcing)) -> Element {
    let (feed, values) = use_fed_rows(cx, sourcing, |rows| {
        let values: Vec<Option<Finite>> = rows
            .iter()
            .filter_map(|row| number(row.cells.get("value")).map(Some))
            .collect();
        values
    });
    let mut props = props.clone();
    props.values = values[values.len().saturating_sub(MOST)..].into();
    with_badge(cx, element(imp::Sparks, props), &feed, None)
}

/// The row as drawn.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    values: Rc<[Option<Finite>]>,
    most: Finite,
    label: String,
    value: String,
    bars: Style,
    text: Style,
}

impl Row {
    fn label_room(&self) -> u16 {
        match width(&self.label).get() {
            0 => 0,
            w => w + 1,
        }
    }

    fn value_room(&self) -> u16 {
        match width(&self.value).get() {
            0 => 0,
            w => w.max(VALUE_ROOM) + 2,
        }
    }
}

impl Draw for Row {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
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
                v.map_or(" ", |v| plot::spark(v.get(), self.most.get())),
                1,
                self.bars,
            );
        }
        if value > 0 {
            // A number cut short reads as another number, `-0.1` as `-0.`,
            // so one with no room for all of it shows as `…`.
            let w = width(&self.value).get();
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
    use super::{Component, Cx, Element, Finite, Props, Row, Skin, Variant, bold, leaf, num};

    pub(super) struct Sparks;

    impl Component for Sparks {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            // The highest short of an infinity, so one infinite value is a
            // full bar and the rest keep their scale.
            let values = p.values.iter().flatten().copied();
            let high = values
                .clone()
                .filter(|v| *v < Finite::MAX)
                .max()
                .or_else(|| values.clone().max())
                .unwrap_or_default();
            let most = p.max.map_or(high, |m| m.max(high));
            let mut value = String::new();
            if p.last_value
                && let Some(last) = p.values.last()
            {
                value = last.map_or_else(|| num::GAP.to_owned(), |v| num::number(v, 1));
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
