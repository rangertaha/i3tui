//! `Range`: a slider for a number. See docs/forms/range.md.

use std::ops::RangeInclusive;

use i3tui_kernel::{Callback, Canvas, Draw, DrawCx, Element, Limits, PartId, Size, element};
use i3tui_rows::num::{self, Finite};
use i3tui_theme::Variant;
use ratatui_core::style::{Modifier, Style};

use crate::base::{Common, common_options};
use crate::form::Field;
use i3tui_kernel::KeyAction;

/// A slider for a number between a least and a most.
#[derive(Clone)]
pub struct Range {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    least: Finite,
    most: Finite,
    value: Finite,
    step: Finite,
    label: Option<String>,
    unit: Option<String>,
    show_value: bool,
    variant: Variant,
    on_change: Option<Callback<f64>>,
}

impl Range {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("less", &["h", "Left"], "a step down"),
        KeyAction::new("more", &["l", "Right"], "a step up"),
        KeyAction::new("less-10", &["PageDown"], "ten steps down"),
        KeyAction::new("more-10", &["PageUp"], "ten steps up"),
        KeyAction::new("least", &["Home"], "the least"),
        KeyAction::new("most", &["End", "G"], "the most"),
    ];

    /// A slider from the least to the most of `bounds`. A NaN least is
    /// 0, a NaN most the least, and an infinity the largest finite
    /// number.
    #[must_use]
    pub fn new(bounds: RangeInclusive<f64>) -> Self {
        let (least, most) = bounds.into_inner();
        let least = Finite::or(least, Finite::ZERO);
        let most = Finite::or(most, least).max(least);
        Self {
            props: Props {
                least,
                most,
                value: least,
                step: Finite::ONE,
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

    /// Where it is. The least by default, and a NaN keeps it there.
    #[must_use]
    pub fn value(mut self, value: f64) -> Self {
        self.props.value = Finite::or(value, self.props.least);
        self
    }

    /// How far a key moves it. 1 by default. A step that isn't a number
    /// or is zero keeps the one it had.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        if let Some(step) = Finite::new(step).filter(|s| !s.is_zero()) {
            self.props.step = step.abs();
        }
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

/// The track's part, which a click or drag on it reads.
const TRACK: PartId = PartId::named("track");

/// The track: `├`, the done part, the knob, the rest, `┤`.
#[derive(Clone, Debug, PartialEq)]
struct Track {
    /// Where the knob is, 0 to 1.
    at: f64,
    knob: &'static str,
    done: Style,
    rest: Style,
}

impl Draw for Track {
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        let area = c.area();
        let mut c = c.part(TRACK, area);
        if area.width < 3 || area.height == 0 {
            return;
        }
        let inner = area.width - 2;
        let knob = knob_cell(self.at, inner);
        c.cell((0, 0), "├", self.rest);
        for i in 0..inner {
            let (glyph, style) = match i.cmp(&knob) {
                std::cmp::Ordering::Equal if cx.focused() => {
                    (self.knob, self.done.add_modifier(Modifier::REVERSED))
                }
                std::cmp::Ordering::Equal => (self.knob, self.done),
                std::cmp::Ordering::Less => ("─", self.done),
                std::cmp::Ordering::Greater => ("─", self.rest),
            };
            c.cell((1 + i, 0), glyph, style);
        }
        c.cell((area.width - 1, 0), "┤", self.rest);
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 1,
        })
    }
}

/// The cell of `inner` the knob sits on for `at`, 0 to 1.
fn knob_cell(at: f64, inner: u16) -> u16 {
    let last = inner.saturating_sub(1);
    u16::try_from(num::cells(at, usize::from(last))).unwrap_or(last)
}

/// `value` written with as many decimals as `step` has, never `-0`.
fn number(value: Finite, step: Finite) -> String {
    num::fixed(value.get(), num::places_of(step.get()))
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent, MouseEvent, MouseKind};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Variant;

    use super::{Finite, Props, Track, num, number};
    use crate::base::{Column, Flow, Grow, Skin, Strip, bold, fire, step};
    use crate::field::use_field;

    pub(super) struct Range;

    impl Component for Range {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Range::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let value = crate::base::use_follow_remote(cx, &p.value, i3tui_rows::number_of);
            let focused = cx.use_focus().shown();
            let v = value.get().clamp_to(p.least, p.most);
            let shown = number(v, p.step);
            let field = use_field(cx, p.label.as_deref(), &shown, None);
            let label = field.label(p.label.as_deref());
            let colour = skin.variant(p.variant);
            let mut done = skin.ink(colour);
            if p.variant == Variant::Primary {
                done = done.patch(bold());
            }
            let track = Track {
                at: num::fraction(v.get(), p.least.get(), p.most.get()),
                knob: if p.variant == Variant::Secondary {
                    "○"
                } else {
                    "●"
                },
                done,
                rest: skin.muted(),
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
            let (least, most, by) = (p.least, p.most, p.step);
            let change = p.on_change.clone();
            let go = move |to: Finite| {
                // Kept on a step from the least, so keys never leave it
                // between; the most is reached though no step ends on it.
                let to = if to >= most {
                    most
                } else {
                    (least + (to - least).round_to(by)).clamp_to(least, most)
                };
                if to != value.get() {
                    value.set(to);
                    fire(change.as_ref(), to.get());
                }
            };
            // A step back from a most no step ends on is the last step
            // under it, never the one before that.
            let back = move |now: Finite| {
                let on = least + (now - least).round_to(by);
                if on < now && now == most {
                    on
                } else {
                    now.steps(by, -1)
                }
            };
            let on_key = {
                let go = go.clone();
                move |key: &KeyEvent| {
                    let now = value.get();
                    let to = match key.code {
                        KeyCode::PageUp if key.mods.is_empty() => now.steps(by, 10),
                        KeyCode::PageDown if key.mods.is_empty() => now.steps(by, -10),
                        _ => match step(key) {
                            Some(crate::base::Step::Back) => back(now),
                            Some(crate::base::Step::On) => now.steps(by, 1),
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
                if let Some(way) = crate::base::turned(focused, mouse) {
                    let now = value.get();
                    go(if way < 0 { back(now) } else { now.steps(by, 1) });
                    return Handled::Yes;
                }
                let hit = mouse.hit.filter(|hit| hit.part == super::TRACK);
                match (mouse.kind, hit) {
                    (MouseKind::Down | MouseKind::Drag, Some(hit)) if hit.rect.width > 2 => {
                        let inner = f64::from((hit.rect.width - 3).max(1));
                        let off = f64::from(hit.local.0.saturating_sub(1));
                        let at = num::fraction(off, 0.0, inner);
                        go(least + Finite::lossy(at) * (most - least));
                        Handled::Yes
                    }
                    _ => Handled::No,
                }
            };
            el.focusable(true).on_key(on_key).on_mouse(on_mouse)
        }
    }
}
