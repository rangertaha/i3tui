//! Progress: how far a task has got, as a bar with a percentage, or a
//! gauge's reading against its range. See docs/components/progress.md.

use std::time::Duration;

use i3tui_kernel::{Canvas, Component, Cx, Draw, DrawCx, Element, Limits, Size, element, leaf};
use i3tui_layout::Breakpoint;
use i3tui_theme::{Role, Variant};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Modifier, Style};

use crate::base::{Common, Skin, common_options, put, use_frame};
use i3tui_rows::num::{self, Finite};
use i3tui_text::cells::width;

pub use i3tui_rows::gauge::{Gauge, State};

/// A bar with the label, percentage and detail written inside it.
#[derive(Clone)]
pub struct Progress {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    /// `None` for work with no total yet.
    done: Option<Finite>,
    label: Option<String>,
    detail: Option<String>,
    show_percent: bool,
    parts: Vec<(Finite, Variant)>,
    variant: Variant,
    /// A gauge's reading, drawn in place of the bar.
    gauge: Option<Gauge>,
    /// A gauge on two lines: the label and reading over the bar.
    tall: bool,
}

impl Progress {
    /// A bar `done` of the way, from 0.0 to 1.0. Held to that, and a
    /// NaN is none of the way.
    #[must_use]
    pub fn new(done: f64) -> Self {
        Self::of(Some(share(done)))
    }

    /// A gauge: `gauge`'s label, a thin bar to the eighth of a cell and
    /// its reading, coloured by where it stands, ok, warning or danger.
    #[must_use]
    pub fn gauge(gauge: Gauge) -> Self {
        let mut progress = Self::of(Some(share(gauge.fraction())));
        progress.props.gauge = Some(gauge);
        progress
    }

    /// A gauge on two lines: its label and reading over the bar.
    #[must_use]
    pub fn tall(mut self, tall: bool) -> Self {
        self.props.tall = tall;
        self
    }

    /// Moving stripes, for work with no total.
    #[must_use]
    pub fn indeterminate() -> Self {
        Self::of(None)
    }

    fn of(done: Option<Finite>) -> Self {
        Self {
            props: Props {
                done,
                label: None,
                detail: None,
                show_percent: true,
                parts: Vec::new(),
                variant: Variant::Primary,
                gauge: None,
                tall: false,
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
    /// used and cached. Each part is held to 0 to 1 as [`new`](Self::new)
    /// holds the whole.
    #[must_use]
    pub fn stacked(mut self, parts: &[(f64, Variant)]) -> Self {
        self.props.parts = parts.iter().map(|(f, v)| (share(*f), *v)).collect();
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
        let el = if progress.props.gauge.is_some() {
            element(imp::Gauged, progress.props)
        } else if progress.props.done.is_some() {
            element(imp::Progress, progress.props)
        } else {
            // Only the bar with no total moves, so only it ticks.
            element(imp::Stripes, progress.props).pause_when_hidden()
        };
        progress.common.apply(el)
    }
}

/// `f` held to a share, 0 to 1; a NaN none.
fn share(f: f64) -> Finite {
    Finite::lossy(f).clamp_to(Finite::ZERO, Finite::ONE)
}

/// `f` as a whole percentage, rounded down so a bar shows 100 only when done.
fn percent(f: Finite) -> String {
    num::percent(f.get())
}

/// Cells of `total` that `f` of it fills.
fn cells(f: Finite, total: u16) -> u16 {
    let n = num::cells(f.get(), usize::from(total));
    u16::try_from(n).unwrap_or(total).min(total)
}

/// The bar as drawn: filled runs, the text, and how it's coloured.
#[derive(Clone, Debug, PartialEq)]
struct Bar {
    /// Each run's share and colour, in order from the left.
    runs: Vec<(Finite, Color)>,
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
            width(&self.label).get(),
            width(&self.percent).get(),
            width(&self.detail).get(),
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
        stripes: stripes.map(|moved| (moved, i3tui_theme::mix(colour, skin.shade(), 50))),
        label: props.label.clone().unwrap_or_default(),
        percent,
        detail,
        rest: skin.shade(),
        text: skin.role(Role::Text),
        plain: skin.look.plain,
    }
}

/// A gauge as drawn: its label, its bar's cells and its reading.
#[derive(Clone, Debug, PartialEq)]
struct GaugeBar {
    label: String,
    reading: String,
    fraction: f64,
    tall: bool,
    label_style: Style,
    fill: Style,
    track: Style,
}

impl Draw for GaugeBar {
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
        let reading = width(&self.reading).get();
        let (row, from, room) = if self.tall && area.height >= 2 {
            put(
                buf,
                area,
                area.x,
                area.y,
                &self.label,
                area.width,
                self.label_style,
            );
            let at = area.right().saturating_sub(reading).max(area.x);
            put(buf, area, at, area.y, &self.reading, reading, self.fill);
            (area.y + 1, area.x, area.width)
        } else {
            // One line: the label in at most a third, the bar, the reading.
            let label = width(&self.label).get().min(area.width / 3);
            let shown = put(
                buf,
                area,
                area.x,
                area.y,
                &self.label,
                label,
                self.label_style,
            );
            let from = area.x + shown + u16::from(shown > 0);
            let tail = reading + 1;
            let room = area.right().saturating_sub(from).saturating_sub(tail);
            let at = from + room + 1;
            if at < area.right() {
                put(buf, area, at, area.y, &self.reading, reading, self.fill);
            }
            (area.y, from, room)
        };
        let cells = i3tui_rows::gauge::glyphs(self.fraction, usize::from(room));
        for (x, (glyph, filled)) in (from..).zip(cells) {
            let style = if filled { self.fill } else { self.track };
            put(buf, area, x, row, glyph, 1, style);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: if self.tall { 2 } else { 1 },
        })
    }
}

/// A gauge's look from its props. Without colour a warning or a danger
/// says so after the reading.
fn gauge_bar(skin: &Skin, props: &Props, gauge: &Gauge) -> GaugeBar {
    let (role, word) = match gauge.state() {
        State::Ok => (Role::Ok, ""),
        State::Warning => (Role::Warning, " WARNING"),
        State::Danger => (Role::Danger, " ERROR"),
    };
    let mut reading = gauge.reading();
    if skin.look.plain {
        reading.push_str(word);
    }
    let label = props
        .label
        .clone()
        .unwrap_or_else(|| gauge.label().to_owned());
    GaugeBar {
        label,
        reading,
        fraction: gauge.fraction(),
        tall: props.tall,
        label_style: skin.muted(),
        fill: skin.ink(skin.role(role)),
        track: skin.muted(),
    }
}

mod imp {
    use super::{Component, Cx, Duration, Element, Props, Skin, bar, gauge_bar, leaf, use_frame};

    /// A gauge's reading against its range.
    pub(super) struct Gauged;

    impl Component for Gauged {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let skin = Skin::of(cx);
            match &props.gauge {
                Some(gauge) => leaf(gauge_bar(&skin, props, gauge)),
                None => leaf(bar(&skin, props, None)),
            }
        }
    }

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
