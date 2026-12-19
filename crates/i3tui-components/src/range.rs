//! `Range`: a slider for a number. See docs/forms/range.md.

use std::ops::RangeInclusive;

use i3tui_kernel::{Callback, Draw, DrawCx, Element, Limits, Size, element};
use i3tui_theme::Variant;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Modifier, Style};

use crate::base::{Common, Shared, common_options, put};
use crate::form::Field;

/// A slider for a number between a least and a most.
#[derive(Clone)]
pub struct Range {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    least: f64,
    most: f64,
    value: f64,
    step: f64,
    label: Option<String>,
    unit: Option<String>,
    show_value: bool,
    variant: Variant,
    on_change: Option<Callback<f64>>,
}

impl Range {
    /// A slider from the least to the most of `bounds`.
    #[must_use]
    pub fn new(bounds: RangeInclusive<f64>) -> Self {
        // NaN is never equal to itself, so a prop holding it reads as
        // changed on every render and the slider renders without end.
        let (least, most) = bounds.into_inner();
        let least = if least.is_nan() { 0.0 } else { least };
        let most = if most.is_nan() { least } else { most };
        Self {
            props: Props {
                least,
                most: most.max(least),
                value: least,
                step: 1.0,
                label: None,
                unit: None,
                show_value: true,
                variant: Variant::Primary,
                on_change: None,
            },
            common: Common::default(),
        }
    }

    /// A slider tied to one field of a form's value.
    #[must_use]
    pub fn bind(field: Field<f64>, bounds: RangeInclusive<f64>) -> Self {
        let at = field.get();
        Self::new(bounds).value(at).on_change(move |v| field.set(v))
    }

    /// Where it is. The least by default.
    #[must_use]
    pub fn value(mut self, value: f64) -> Self {
        self.props.value = if value.is_nan() {
            self.props.least
        } else {
            value
        };
        self
    }

    /// How far a key moves it. 1 by default.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.props.step = step;
        self
    }

    /// Text before the track, or above it below `Sm`.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Text after the number, like `s`.
    #[must_use]
    pub fn unit(mut self, unit: &str) -> Self {
        self.props.unit = Some(unit.to_owned());
        self
    }

    /// The number at the right. On by default.
    #[must_use]
    pub fn show_value(mut self, show: bool) -> Self {
        self.props.show_value = show;
        self
    }

    /// The done part's colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// Called with the value when it moves.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Range> for Element {
    fn from(range: Range) -> Self {
        range.common.apply(element(imp::Range, range.props))
    }
}

/// The track: `├`, the done part, the knob, the rest, `┤`.
#[derive(Clone, Debug, PartialEq)]
struct Track {
    /// Where the knob is, 0 to 1.
    at: f64,
    knob: &'static str,
    done: Style,
    rest: Style,
    spot: Shared<Rect>,
}

impl Draw for Track {
    fn draw(&self, area: Rect, buf: &mut Buffer, cx: &DrawCx) {
        self.spot.set(area);
        if area.width < 3 || area.height == 0 {
            return;
        }
        let inner = area.width - 2;
        let knob = knob_cell(self.at, inner);
        let y = area.y;
        put(buf, area, area.x, y, "├", 1, self.rest);
        for i in 0..inner {
            let (glyph, style) = match i.cmp(&knob) {
                std::cmp::Ordering::Equal if cx.focused() => {
                    (self.knob, self.done.add_modifier(Modifier::REVERSED))
                }
                std::cmp::Ordering::Equal => (self.knob, self.done),
                std::cmp::Ordering::Less => ("─", self.done),
                std::cmp::Ordering::Greater => ("─", self.rest),
            };
            put(buf, area, area.x + 1 + i, y, glyph, 1, style);
        }
        put(buf, area, area.right() - 1, y, "┤", 1, self.rest);
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 1,
        })
    }
}

/// The cell of `inner` the knob sits on for `at`, 0 to 1.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn knob_cell(at: f64, inner: u16) -> u16 {
    let last = f64::from(inner.saturating_sub(1));
    (at.clamp(0.0, 1.0) * last).round() as u16
}

/// `value` written with as many decimals as `step` has, never `-0`.
fn number(value: f64, step: f64) -> String {
    let text = format!("{step}");
    let places = text.split_once('.').map_or(0, |(_, d)| d.len());
    i3tui_rows::num::fixed(value, places)
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent, MouseEvent, MouseKind};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Variant;

    use super::{Props, Track, number};
    use crate::base::{Column, Flow, Grow, Shared, Skin, Strip, bold, fire, step, use_follow};
    use crate::field::use_field;

    pub(super) struct Range;

    impl Component for Range {
        type Props = Props;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let value = use_follow(cx, &p.value);
            let spot = cx
                .use_ref(Shared::<ratatui_core::layout::Rect>::default)
                .borrow()
                .clone();
            let v = value.get().clamp(p.least, p.most);
            let shown = number(v, p.step);
            let field = use_field(cx, p.label.as_deref(), &shown, None);
            let label = field.label(p.label.as_deref());
            let span = p.most - p.least;
            let colour = skin.variant(p.variant);
            let mut done = skin.ink(colour);
            if p.variant == Variant::Primary {
                done = done.patch(bold());
            }
            let track = Track {
                at: if span > 0.0 {
                    (v - p.least) / span
                } else {
                    0.0
                },
                knob: if p.variant == Variant::Secondary {
                    "○"
                } else {
                    "●"
                },
                done,
                rest: skin.muted(),
                spot: spot.clone(),
            };
            let mut tail = String::new();
            if p.show_value {
                tail = format!("  {shown}");
                if let Some(unit) = &p.unit {
                    tail.push(' ');
                    tail.push_str(unit);
                }
            }
            if skin.look.plain
                && let Some(word) = p.variant.word()
            {
                tail = format!("{tail}  {word}");
            }
            let track_el: Element = i3tui_kernel::leaf(track);
            let mut row = vec![track_el.hint(Grow)];
            if !tail.is_empty() {
                row.push(Strip::new().seg(tail, skin.text()).into());
            }
            let above = skin.bp < Breakpoint::Sm;
            let el = match label {
                Some(label) if above => Column::of([
                    Strip::new().fit(label, skin.text()).into(),
                    Flow::row(0).of(row),
                ]),
                Some(label) => {
                    let mut all = vec![Strip::new().seg(format!("{label}  "), skin.text()).into()];
                    all.extend(row);
                    Flow::row(0).of(all)
                }
                None => Flow::row(0).of(row),
            };
            let (least, most, by) = (p.least, p.most, p.step.abs().max(f64::EPSILON));
            let change = p.on_change.clone();
            let go = move |to: f64| {
                // Kept on a step from the least, so keys never leave it between.
                let steps = ((to - least) / by).round();
                let to = (least + steps * by).clamp(least, most);
                if (to - value.get()).abs() > f64::EPSILON {
                    value.set(to);
                    fire(change.as_ref(), to);
                }
            };
            let on_key = {
                let go = go.clone();
                move |key: &KeyEvent| {
                    let now = value.get();
                    let to = match key.code {
                        KeyCode::PageUp if key.mods.is_empty() => now + by * 10.0,
                        KeyCode::PageDown if key.mods.is_empty() => now - by * 10.0,
                        _ => match step(key) {
                            Some(crate::base::Step::Back) => now - by,
                            Some(crate::base::Step::On) => now + by,
                            Some(crate::base::Step::First) => least,
                            Some(crate::base::Step::Last) => most,
                            None => return Handled::No,
                        },
                    };
                    go(to);
                    Handled::Yes
                }
            };
            let on_mouse = move |mouse: &MouseEvent| {
                let rect = spot.get();
                match mouse.kind {
                    MouseKind::Down | MouseKind::Drag
                        if rect.width > 2
                            && mouse.y == rect.y
                            && mouse.x >= rect.x
                            && mouse.x < rect.right() =>
                    {
                        let inner = f64::from(rect.width - 3).max(1.0);
                        let at = f64::from(mouse.x.saturating_sub(rect.x + 1)).min(inner) / inner;
                        go(least + at * (most - least));
                        Handled::Yes
                    }
                    MouseKind::ScrollUp => {
                        go(value.get() + by);
                        Handled::Yes
                    }
                    MouseKind::ScrollDown => {
                        go(value.get() - by);
                        Handled::Yes
                    }
                    _ => Handled::No,
                }
            };
            el.focusable(true).on_key(on_key).on_mouse(on_mouse)
        }
    }
}
