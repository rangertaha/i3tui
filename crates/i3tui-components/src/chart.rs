//! Chart: lines or bars over time, with a cursor to read exact values.
//! See docs/components/chart.md.

use std::rc::Rc;
use std::time::Duration;

use chrono::NaiveDateTime;
use i3tui_kernel::{Callback, Cx, Element, KeyAction, component, element};
use i3tui_rows::num::Finite;
use i3tui_theme::Variant;

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::rows::Feed;
use crate::sourced::{Sourcing, number, time, use_fed_rows, with_badge};

/// The markers that tell series apart without colour, in order.
const MARKERS: [&str; 5] = ["●", "○", "◆", "◇", "▲"];

/// How a chart draws its series.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartKind {
    /// Lines through the points.
    #[default]
    Line,
    /// One bar per point, in the first series' colour.
    Bars,
}

/// One line of `(time, value)` points.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    name: String,
    /// None for a value that isn't a number: a gap.
    points: Rc<[(NaiveDateTime, Option<Finite>)]>,
    variant: Option<Variant>,
}

impl Series {
    /// `name`'s points, put in time order. A value that isn't a number
    /// is a gap, and an infinity the largest finite number.
    #[must_use]
    pub fn new(name: &str, points: impl IntoIterator<Item = (NaiveDateTime, f64)>) -> Self {
        let mut points: Vec<_> = points
            .into_iter()
            .map(|(at, value)| (at, Finite::saturating(value)))
            .collect();
        points.sort_by_key(|(at, _)| *at);
        Self {
            name: name.to_owned(),
            points: points.into(),
            variant: None,
        }
    }

    /// Its colour. The theme's next series colour by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = Some(variant);
        self
    }

    /// The points in `from..=to`, found by a search, so a long series
    /// costs only what's in view.
    fn within(&self, from: NaiveDateTime, to: NaiveDateTime) -> &[(NaiveDateTime, Option<Finite>)] {
        let start = self.points.partition_point(|(at, _)| *at < from);
        let end = self.points.partition_point(|(at, _)| *at <= to);
        &self.points[start..end.max(start)]
    }

    /// Its value at `at`: the last point at or before it.
    fn at(&self, at: NaiveDateTime) -> Option<Finite> {
        let end = self.points.partition_point(|(t, _)| *t <= at);
        end.checked_sub(1).and_then(|i| self.points[i].1)
    }
}

/// The series read from a feed's rows, by field name, after the code's.
fn fed_chart(cx: &mut Cx, (props, sourcing): &(Props, Sourcing)) -> Element {
    let zone = i3tui_theme::use_zone(cx);
    let (feed, series) = use_fed_rows(cx, sourcing, |rows| {
        let mut by_name: std::collections::BTreeMap<&str, Vec<(NaiveDateTime, f64)>> =
            std::collections::BTreeMap::new();
        for row in rows {
            let Some(at) = time(row.cells.get("time"), zone) else {
                continue;
            };
            for (name, cell) in &row.cells {
                if matches!(name.as_str(), "time" | "key" | "symbol") {
                    continue;
                }
                if let Some(value) = number(Some(cell)) {
                    by_name.entry(name).or_default().push((at, value.get()));
                }
            }
        }
        by_name
            .into_iter()
            .map(|(name, points)| Series::new(name, points))
            .collect::<Vec<_>>()
    });
    let mut props = props.clone();
    props.series.extend(series);
    props.fed = feed.source_name().is_some();
    let border = props.border;
    with_badge(cx, element(imp::Chart, props), &feed, Some(border))
}

/// The time under the cursor and the first series' value there.
type AtCursor = (NaiveDateTime, Option<Finite>);

/// Series over time, as lines or bars, with a cursor.
#[derive(Clone)]
pub struct Chart {
    props: Props,
    sourcing: Sourcing,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    series: Vec<Series>,
    kind: ChartKind,
    window: Option<Duration>,
    y_range: Option<(Finite, Finite)>,
    y_label: Option<String>,
    legend: bool,
    border: Border,
    on_cursor: Option<Callback<Option<AtCursor>>>,
    /// Fed by a source, so its badge needs room.
    fed: bool,
}

impl Default for Chart {
    fn default() -> Self {
        Self::new()
    }
}

impl Chart {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("prev", &["h"], "the point before"),
        KeyAction::new("next", &["l"], "the point after"),
        KeyAction::new("zoom-in", &["+", "="], "zoom in"),
        KeyAction::new("zoom-out", &["-"], "zoom out"),
        KeyAction::new("pan-back", &["H"], "pan back in time"),
        KeyAction::new("pan-on", &["L"], "pan on in time"),
        KeyAction::new("reset", &["0"], "back to the whole series"),
        KeyAction::new("bars", &["b"], "switch between line and bars"),
    ];

    /// A chart with no series yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                series: Vec::new(),
                kind: ChartKind::Line,
                window: None,
                y_range: None,
                y_label: None,
                legend: true,
                border: Border::Auto,
                on_cursor: None,
                fed: false,
            },
            sourcing: Sourcing::default(),
            common: Common::default(),
        }
    }

    /// Series from a feed, a row each in `StreamTable`'s change format: a `time`
    /// (`2026-12-19T14:30:05`, or seconds since 1970) and a number for
    /// each series, named by its field. They come after any series given
    /// in code.
    #[must_use]
    pub fn feed(mut self, feed: Feed) -> Self {
        self.sourcing.feed = Some(feed);
        self
    }

    /// Series from the runtime's source `name`, rows as [`Chart::feed`]
    /// takes them: `market`, or `market/volume` for its lines on one
    /// topic. A badge in the corner says how it's doing.
    #[must_use]
    pub fn source(self, name: impl Into<String>) -> Self {
        self.feed(Feed::source(name))
    }

    /// Adds a series.
    #[must_use]
    pub fn series(mut self, series: Series) -> Self {
        self.props.series.push(series);
        self
    }

    /// Lines or bars. Lines by default, and `b` switches.
    #[must_use]
    pub fn kind(mut self, kind: ChartKind) -> Self {
        self.props.kind = kind;
        self
    }

    /// How much time is shown, up to the newest point. All of it by
    /// default.
    #[must_use]
    pub fn window(mut self, window: Duration) -> Self {
        self.props.window = Some(window);
        self
    }

    /// A fixed scale. From the data by default. Ends that aren't both
    /// numbers leave it from the data.
    #[must_use]
    pub fn y_range(mut self, low: f64, high: f64) -> Self {
        if let (Some(low), Some(high)) = (Finite::saturating(low), Finite::saturating(high)) {
            self.props.y_range = Some((low.min(high), low.max(high)));
        }
        self
    }

    /// What the values are, in its top line.
    #[must_use]
    pub fn y_label(mut self, label: impl Into<String>) -> Self {
        self.props.y_label = Some(label.into());
        self
    }

    /// The series and their values under the axis. On by default.
    #[must_use]
    pub fn legend(mut self, legend: bool) -> Self {
        self.props.legend = legend;
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Called with the time under the cursor and the first series' value
    /// there when the cursor moves, none for a gap, and none at all when
    /// the cursor goes.
    #[must_use]
    pub fn on_cursor(
        mut self,
        f: impl Fn(Option<(NaiveDateTime, Option<Finite>)>) + 'static,
    ) -> Self {
        self.props.on_cursor = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Chart> for Element {
    fn from(mut chart: Chart) -> Self {
        // Its id is the contract's, given with the other shared options.
        chart.sourcing.id.clone_from(&chart.common.id);
        let el = if chart.sourcing.on() {
            component(fed_chart, (chart.props, chart.sourcing))
        } else {
            element(imp::Chart, chart.props)
        };
        chart.common.apply(el)
    }
}

/// How the person is looking at it: zoomed, panned, the cursor, and the
/// kind `b` chose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Looking {
    span: Option<chrono::TimeDelta>,
    end: Option<NaiveDateTime>,
    cursor: Option<NaiveDateTime>,
    kind: Option<ChartKind>,
}

/// The window shown: from, to.
fn window(p: &Props, look: &Looking) -> Option<(NaiveDateTime, NaiveDateTime)> {
    let first = p
        .series
        .iter()
        .filter_map(|s| s.points.first())
        .map(|(t, _)| *t)
        .min()?;
    let last = p
        .series
        .iter()
        .filter_map(|s| s.points.last())
        .map(|(t, _)| *t)
        .max()?;
    let all = last - first;
    let given = p.window.and_then(|d| chrono::TimeDelta::from_std(d).ok());
    let span = look
        .span
        .or(given)
        .unwrap_or(all)
        .max(chrono::TimeDelta::seconds(1));
    let end = look.end.unwrap_or(last);
    Some((crate::plot::moved(end, -span), end))
}

mod imp {
    use chrono::{NaiveDateTime, TimeDelta};
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent, leaf};
    use i3tui_layout::Breakpoint;
    use i3tui_rows::num::{self, Finite};
    use i3tui_rows::plot;
    use i3tui_theme::{Role, Variant};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;

    use super::{ChartKind, Looking, MARKERS, Props, Series, window};
    use crate::base::{Skin, bold, fire, put};
    use crate::plot::{
        Boxed, Painted, axis_number, keys_line, moved, tick_places, time_text, time_ticks,
        value_ticks, x_axis, y_axis,
    };
    use i3tui_text::cells::width;

    pub(super) struct Chart;

    /// A series' colour: its variant, else the theme's `series.N`.
    fn colour(skin: &Skin, series: &Series, at: usize) -> Style {
        let c = series.variant.map_or_else(
            || skin.role(Role::Series(u8::try_from(at % 5 + 1).unwrap_or(1))),
            |v| skin.variant(v),
        );
        let style = skin.ink(c);
        if series.variant == Some(Variant::Primary) {
            style.patch(bold())
        } else {
            style
        }
    }

    impl Component for Chart {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Chart::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let small = skin.bp < Breakpoint::Sm;
            let title = p.y_label.as_deref().filter(|_| !small);
            let boxed = Boxed::new(cx, &skin, p.border, title).badge(p.fed);
            let looking = cx.use_state(Looking::default);
            let look = looking.get();
            let kind = look.kind.unwrap_or(p.kind);
            let shown: Vec<&Series> = p.series.iter().take(if small { 1 } else { 5 }).collect();

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let range = window(p, &look);
            let muted = skin.muted();
            let line = skin.ink(skin.theme().blended(skin.role(Role::Unfocused)));

            // The rows under the plot: the axis, its times, the legend and
            // the keys.
            let legend = u16::from(p.legend && !p.series.is_empty());
            let keys = u16::from(skin.bp >= Breakpoint::Md);
            let times = u16::from(!small);
            let below = 1 + times + legend + keys;
            let plot_h = inner.height.saturating_sub(below);

            if let (Some((from, to)), true) = (range, plot_h > 0) {
                let in_view: Vec<&[(NaiveDateTime, Option<Finite>)]> =
                    shown.iter().map(|s| s.within(from, to)).collect();
                let values: Vec<f64> = in_view
                    .iter()
                    .flat_map(|pts| pts.iter().filter_map(|(_, v)| v.map(Finite::get)))
                    .collect();
                let (low, high) = p.y_range.map_or_else(
                    || {
                        let (lo, hi) = num::range(&values).unwrap_or((0.0, 1.0));
                        (Finite::lossy(lo).min(Finite::ZERO).get(), hi)
                    },
                    |(low, high)| (low.get(), high.get()),
                );
                let rows = usize::from(plot_h);
                let most = if rows <= 6 { rows } else { rows.div_ceil(2) };
                let (lo, hi, step) = plot::ticks(low, high, most.max(2));
                let labels: Vec<(u16, String)> = value_ticks(lo, hi, step, rows)
                    .into_iter()
                    .map(|label| {
                        let row = plot::on_grid(label, lo, hi, rows);
                        (u16::try_from(row).unwrap_or(0), axis_number(label, step))
                    })
                    .collect();
                let room = labels
                    .iter()
                    .map(|(_, l)| width(l).get())
                    .max()
                    .unwrap_or(1)
                    + 2;
                let plot = Rect::new(
                    inner.x + room + 1,
                    inner.y,
                    inner.width.saturating_sub(room + 1),
                    plot_h,
                );
                y_axis(buf, plot, room, &labels, (muted, line));
                let span = (to - from).num_seconds().max(1);
                let cols = usize::from(plot.width);
                let column = |at: NaiveDateTime| {
                    let off = (at - from).num_seconds().clamp(0, span);
                    let share = num::of_count(u64::try_from(off).unwrap_or(0))
                        / num::of_count(u64::try_from(span).unwrap_or(1));
                    num::cells(share, cols.saturating_sub(1))
                };
                // The cursor's column, dim, under the lines.
                if let Some(c) = look.cursor.filter(|c| (from..=to).contains(c)) {
                    let x = plot.x + u16::try_from(column(c)).unwrap_or(0);
                    for y in plot.y..plot.bottom() {
                        put(buf, plot, x, y, "┊", 1, muted);
                    }
                }
                match kind {
                    ChartKind::Line => {
                        // The last series first, so the first is on top.
                        for (at, pts) in in_view.iter().enumerate().rev() {
                            let style = colour(&skin, shown[at], at);
                            // One value a column: the last point in it.
                            let mut each: Vec<Option<f64>> = vec![None; cols];
                            for (t, v) in pts.iter().filter_map(|(t, v)| Some((t, v.as_ref()?))) {
                                // No column at all when the plot has no width.
                                if let Some(slot) = each.get_mut(column(*t)) {
                                    *slot = Some(v.get());
                                }
                            }
                            let mut was: Option<usize> = None;
                            let started = pts.first().map_or(cols, |(t, _)| column(*t));
                            for (x, value) in each.iter().enumerate().skip(started) {
                                let row = match value {
                                    Some(v) => plot::on_grid(*v, lo, hi, rows),
                                    None => match was {
                                        Some(r) => r,
                                        None => continue,
                                    },
                                };
                                let x = plot.x + u16::try_from(x).unwrap_or(0);
                                let y = |r: usize| plot.y + u16::try_from(r).unwrap_or(0);
                                match was {
                                    Some(prev) if row < prev => {
                                        put(buf, plot, x, y(prev), "┘", 1, style);
                                        for r in row + 1..prev {
                                            put(buf, plot, x, y(r), "│", 1, style);
                                        }
                                        put(buf, plot, x, y(row), "┌", 1, style);
                                    }
                                    Some(prev) if row > prev => {
                                        put(buf, plot, x, y(prev), "┐", 1, style);
                                        for r in prev + 1..row {
                                            put(buf, plot, x, y(r), "│", 1, style);
                                        }
                                        put(buf, plot, x, y(row), "└", 1, style);
                                    }
                                    _ => {
                                        put(buf, plot, x, y(row), "─", 1, style);
                                    }
                                }
                                was = Some(row);
                            }
                        }
                    }
                    ChartKind::Bars => {
                        if let Some(pts) = in_view.first() {
                            let style = shown.first().map_or(muted, |s| colour(&skin, s, 0));
                            let bars = cols.div_ceil(3);
                            let mut each: Vec<Option<f64>> = vec![None; bars];
                            for (t, v) in pts.iter().filter_map(|(t, v)| Some((t, v.as_ref()?))) {
                                let at = (column(*t) / 3).min(bars.saturating_sub(1));
                                if let Some(slot) = each.get_mut(at) {
                                    *slot = Some(v.get());
                                }
                            }
                            for (n, value) in each.iter().enumerate() {
                                let Some(v) = value else { continue };
                                let halves = num::cells(num::fraction(*v, lo, hi), rows * 2);
                                let x = plot.x + u16::try_from(n * 3).unwrap_or(0);
                                for r in 0..halves.div_ceil(2) {
                                    let glyph = if r * 2 + 1 == halves {
                                        "▄▄"
                                    } else {
                                        "██"
                                    };
                                    let y = plot.bottom() - 1 - u16::try_from(r).unwrap_or(0);
                                    put(buf, plot, x, y, glyph, 2, style);
                                }
                            }
                        }
                    }
                }
                // The time axis: a round step with room for its labels.
                let ticks: Vec<(u16, String)> = time_ticks(from, to, plot.width, 10)
                    .into_iter()
                    .map(|at| (u16::try_from(column(at)).unwrap_or(0), time_text(at, span)))
                    .collect();
                x_axis(buf, whole, plot, &ticks, !small, (muted, line));

                // The legend: each series' value at the cursor, else its last.
                let mut y = plot.bottom() + 1 + times;
                if legend > 0 {
                    let mut x = inner.x + 1;
                    for (at, series) in shown.iter().enumerate() {
                        let value = match look.cursor {
                            Some(c) => series.at(c),
                            None => series.points.iter().rev().find_map(|(_, v)| *v),
                        };
                        let marker = MARKERS[at % MARKERS.len()];
                        let name = format!(" {} ", series.name);
                        // The value on its own, so a cut never makes it
                        // another number, to the axis's places or one.
                        let places = tick_places(step).max(1);
                        let value =
                            value.map_or_else(|| num::GAP.to_owned(), |v| num::number(v, places));
                        x += put(buf, inner, x, y, marker, 1, colour(&skin, series, at));
                        x += put(buf, inner, x, y, &name, width(&name).get(), skin.text());
                        x += put(buf, inner, x, y, &value, width(&value).get(), skin.text()) + 3;
                    }
                    y += 1;
                }
                if keys > 0 {
                    keys_line(buf, inner, (inner.x + 1, y), "hl + - 0 b", &skin);
                }
            } else if inner.height > 0 {
                put(
                    buf,
                    inner,
                    inner.x + 1,
                    inner.y,
                    "no points yet",
                    inner.width,
                    muted,
                );
            }

            let series: Vec<Series> = p.series.clone();
            let window_of = {
                let p = p.clone();
                move |look: &Looking| window(&p, look)
            };
            let on_cursor = p.on_cursor.clone();
            let base_kind = p.kind;
            let on_key = move |key: &KeyEvent| {
                if !key.mods.is_empty() && key.mods != i3tui_kernel::Mods::SHIFT {
                    return Handled::No;
                }
                let mut look = looking.get();
                let Some((from, to)) = window_of(&look) else {
                    return Handled::No;
                };
                let first = series.first();
                let times: &[(NaiveDateTime, Option<Finite>)] = first.map_or(&[], |s| &s.points);
                let span = to - from;
                match key.code {
                    KeyCode::Char('h' | 'l') => {
                        let back = key.code == KeyCode::Char('h');
                        let at = look.cursor.unwrap_or(to);
                        let i = times.partition_point(|(t, _)| *t < at);
                        let to_i = if look.cursor.is_none() {
                            times.partition_point(|(t, _)| *t <= to).checked_sub(1)
                        } else if back {
                            i.checked_sub(1)
                        } else {
                            let on = times.get(i).is_some_and(|(t, _)| *t == at);
                            Some(i + usize::from(on)).filter(|i| *i < times.len())
                        };
                        let Some((t, v)) = to_i.and_then(|i| times.get(i)) else {
                            return Handled::Yes;
                        };
                        look.cursor = Some(*t);
                        if *t < from || *t > to {
                            look.end = Some(moved(*t, span / 2));
                        }
                        fire(on_cursor.as_ref(), Some((*t, *v)));
                    }
                    KeyCode::Char('+' | '=') => {
                        let centre = look.cursor.unwrap_or(to);
                        let half = (span / 4).max(TimeDelta::seconds(1));
                        look.span = Some(half * 2);
                        look.end = Some(moved(centre, half));
                    }
                    KeyCode::Char('-') => {
                        look.span = Some(span.checked_mul(2).unwrap_or(TimeDelta::MAX));
                        look.end = Some(moved(to, span / 2));
                    }
                    KeyCode::Char('H' | 'L') => {
                        let by = span / 4;
                        let end = if key.code == KeyCode::Char('H') {
                            moved(to, -by)
                        } else {
                            moved(to, by)
                        };
                        look.end = Some(end);
                    }
                    KeyCode::Char('0') => {
                        let had = look.cursor.is_some();
                        look = Looking {
                            kind: look.kind,
                            ..Looking::default()
                        };
                        if had {
                            fire(on_cursor.as_ref(), None);
                        }
                    }
                    KeyCode::Char('b') => {
                        look.kind = Some(match look.kind.unwrap_or(base_kind) {
                            ChartKind::Line => ChartKind::Bars,
                            ChartKind::Bars => ChartKind::Line,
                        });
                    }
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            leaf(painted).focusable(true).on_key(on_key)
        }
    }
}
