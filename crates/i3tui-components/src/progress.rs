//! Progress: how far a task has got, as a bar with a percentage. See
//! docs/components/progress.md.

use std::time::Duration;

use i3tui_kernel::{Component, Cx, Draw, DrawCx, Element, Limits, Size, element, leaf};
use i3tui_layout::Breakpoint;
use i3tui_theme::{Role, Variant};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Modifier, Style};

use crate::base::{Common, Skin, common_options, put, use_frame, width};

/// A bar with the label, percentage and detail written inside it.
#[derive(Clone)]
pub struct Progress {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    /// `None` for work with no total yet.
    done: Option<f64>,
    label: Option<String>,
    detail: Option<String>,
    show_percent: bool,
    parts: Vec<(f64, Variant)>,
    variant: Variant,
}

impl Progress {
    /// A bar `done` of the way, from 0.0 to 1.0.
    #[must_use]
    pub fn new(done: f64) -> Self {
        Self::of(Some(done))
    }

    /// Moving stripes, for work with no total.
    #[must_use]
    pub fn indeterminate() -> Self {
        Self::of(None)
    }

    fn of(done: Option<f64>) -> Self {
        Self {
            props: Props {
                done,
                label: None,
                detail: None,
                show_percent: true,
                parts: Vec::new(),
                variant: Variant::Primary,
            },
            common: Common::default(),
        }
    }

    /// Inside the bar, at the left.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Inside the bar, at the right. Dropped below `Sm`.
    #[must_use]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.props.detail = Some(detail.into());
        self
    }

    /// The percentage after the label. On by default.
    #[must_use]
    pub fn show_percent(mut self, show: bool) -> Self {
        self.props.show_percent = show;
        self
    }

    /// Several bars in one, each part in its own colour, like a disk's
    /// used and cached.
    #[must_use]
    pub fn stacked(mut self, parts: &[(f64, Variant)]) -> Self {
        self.props.parts = parts.to_vec();
        self
    }

    /// The done part's colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    common_options!();
}

impl From<Progress> for Element {
    fn from(progress: Progress) -> Self {
        let el = if progress.props.done.is_some() {
            element(imp::Progress, progress.props)
        } else {
            // Only the bar with no total moves, so only it ticks.
            element(imp::Stripes, progress.props).pause_when_hidden()
        };
        progress.common.apply(el)
    }
}

/// `f` as a whole percentage, rounded down so a bar shows 100 only when done.
fn percent(f: f64) -> String {
    // Inside 0..=100 after the clamp, so the cast loses nothing.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (f.clamp(0.0, 1.0) * 100.0).floor() as u8;
    format!("{n} %")
}

/// Cells of `total` that `f` of it fills.
fn cells(f: f64, total: u16) -> u16 {
    // Inside 0..=total after the clamp.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (f.clamp(0.0, 1.0) * f64::from(total)).round() as u16;
    n.min(total)
}

/// Halfway between two colours, for the dim stripes.
fn mix(a: Color, b: Color) -> Color {
    match (a, b) {
        (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) => Color::Rgb(
            u8::midpoint(r1, r2),
            u8::midpoint(g1, g2),
            u8::midpoint(b1, b2),
        ),
        (a, _) => a,
    }
}

/// The bar as drawn: filled runs, the text, and how it's coloured.
#[derive(Clone, Debug, PartialEq)]
struct Bar {
    /// Each run's share and colour, in order from the left.
    runs: Vec<(f64, Color)>,
    /// Stripes moved this many cells, 0 to 5, and their colour, for a
    /// bar with no total.
    stripes: Option<(u16, Color)>,
    label: String,
    percent: String,
    detail: String,
    rest: Color,
    text: Color,
    plain: bool,
}

impl Draw for Bar {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let row = Rect::new(area.x, area.y, area.width, 1);
        if !self.plain {
            buf.set_style(row, Style::new().bg(self.rest).fg(self.text));
        }
        let mut x = area.x;
        for (share, colour) in &self.runs {
            let n = cells(*share, area.width).min(area.right() - x);
            let run = Rect::new(x, area.y, n, 1);
            let style = if self.plain {
                Style::new().add_modifier(Modifier::REVERSED)
            } else {
                Style::new().bg(*colour).fg(i3tui_theme::on(*colour))
            };
            buf.set_style(run, style);
            x += n;
        }
        if let Some((moved, colour)) = self.stripes
            && !self.plain
        {
            for cx in area.left()..area.right() {
                if (cx - area.x + 6 - moved % 6) % 6 < 2 {
                    buf.set_style(Rect::new(cx, area.y, 1, 1), Style::new().bg(colour));
                }
            }
        }
        self.text_in(area, buf);
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 1,
        })
    }
}

impl Bar {
    /// The label, percentage and detail, each dropped in turn when the
    /// bar is too short: the detail first, then the label.
    fn text_in(&self, area: Rect, buf: &mut Buffer) {
        let room = area.width.saturating_sub(2);
        let (label, pct, detail) = (
            width(&self.label),
            width(&self.percent),
            width(&self.detail),
        );
        let gap = |a: u16, b: u16| if a > 0 && b > 0 { 2 } else { 0 };
        let left = label + gap(label, pct) + pct;
        let show_detail = detail > 0 && left + 2 + detail <= room;
        let show_label = label > 0 && left <= room;
        let y = area.y;
        let mut x = area.x + 1;
        if show_label {
            x += put(buf, area, x, y, &self.label, room, Style::new());
            x += gap(label, pct);
        }
        put(
            buf,
            area,
            x,
            y,
            &self.percent,
            area.right().saturating_sub(x),
            Style::new(),
        );
        if show_detail {
            let at = area.right() - 1 - detail;
            put(buf, area, at, y, &self.detail, detail, Style::new());
        }
    }
}

/// A bar's runs and text from its props.
fn bar(skin: &Skin, props: &Props, stripes: Option<u16>) -> Bar {
    let colour = skin.variant(props.variant);
    let runs = match (props.done, props.parts.is_empty()) {
        (Some(_), false) => props
            .parts
            .iter()
            .map(|(f, v)| (*f, skin.variant(*v)))
            .collect(),
        (Some(f), true) => vec![(f, colour)],
        (None, _) => Vec::new(),
    };
    let percent = match props.done {
        Some(_) if !props.show_percent => String::new(),
        Some(_) if !props.parts.is_empty() => props
            .parts
            .iter()
            .map(|(f, _)| percent(*f))
            .collect::<Vec<_>>()
            .join("  "),
        Some(f) => percent(f),
        None => String::new(),
    };
    let detail = props
        .detail
        .clone()
        .filter(|_| skin.bp >= Breakpoint::Sm)
        .unwrap_or_default();
    Bar {
        runs,
        stripes: stripes.map(|moved| (moved, mix(colour, skin.shade()))),
        label: props.label.clone().unwrap_or_default(),
        percent,
        detail,
        rest: skin.shade(),
        text: skin.role(Role::Text),
        plain: skin.look.plain,
    }
}

mod imp {
    use super::{Component, Cx, Duration, Element, Props, Skin, bar, leaf, use_frame};

    pub(super) struct Progress;

    impl Component for Progress {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let skin = Skin::of(cx);
            leaf(bar(&skin, props, None))
        }
    }

    /// A bar with no total: stripes that move a cell every 100 ms.
    pub(super) struct Stripes;

    impl Component for Stripes {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let skin = Skin::of(cx);
            let n = use_frame(cx, Duration::from_millis(100), skin.look.still);
            let moved = u16::try_from(n % 6).unwrap_or(0);
            leaf(bar(&skin, props, Some(moved)))
        }
    }
}
