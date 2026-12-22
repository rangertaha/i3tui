//! The finance chart's render: its scales fitted to the room, its panes,
//! axes, crosshair and legend drawn into its cells.

use std::rc::Rc;

use chrono::NaiveDateTime;
use i3tui_components::extend::{Boxed, Painted, Skin, put};
use i3tui_kernel::{Component, Cx, Element, leaf};
use i3tui_text::cells::width;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

use crate::chart::Props;
use crate::draw::{self, Colours, Last, Place, Scales};
use crate::frame::Frame;
use crate::input::{self, Handlers};
use crate::legend;
use crate::live::{Overlay, feed_in, use_live};
use crate::paint;
use crate::pane::Pane;
use crate::scale::TimeScale;
use crate::series::{Series, resolve};
use crate::surface::{Cells, Surface};

pub(crate) struct FinanceChart;

/// How the person is looking at it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    pub(crate) time: TimeScale,
    /// The price scale flipped from the one given, by `L`.
    pub(crate) log: bool,
    /// A drag's start: its column and the time scale then.
    pub(crate) drag: Option<(u16, TimeScale)>,
    /// The crosshair, when it's shown.
    pub(crate) cross: Option<Cross>,
}

/// Where the crosshair is: on a bar's time, at a row of the chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cross {
    pub(crate) time: NaiveDateTime,
    /// Its row, in the chart's own cells.
    pub(crate) y: u16,
    /// Moved by the keys, so the mouse leaving leaves it.
    pub(crate) keys: bool,
}

/// What the last frame laid out, for the handlers.
#[derive(Default)]
pub(crate) struct Seen {
    pub(crate) frame: Frame,
    pub(crate) times: Rc<[NaiveDateTime]>,
    /// The series whose bar the legend and `on_select` give.
    pub(crate) main: Option<Series>,
}

/// The frame laid out for this render, and each pane's scales.
struct Laid {
    frame: Frame,
    panes: Vec<Option<Fitted>>,
}

/// A pane's scales, its labels and the step between them.
struct Fitted {
    scales: Scales,
    labels: Vec<(u16, String)>,
    step: Option<f64>,
}

/// The series whose newest value a pane's axis shows, and whose bar the
/// legend gives: its first price series, else its first.
pub(crate) fn main(series: &[Series]) -> Option<&Series> {
    series
        .iter()
        .find(|s| !s.kind().is_volume())
        .or_else(|| series.first())
}

impl Component for FinanceChart {
    type Props = Props;

    const KEYS: &'static [i3tui_kernel::KeyAction] = crate::chart::FinanceChart::KEYS;

    fn render(&self, cx: &mut Cx, p: &Props) -> Element {
        let skin = Skin::of(cx);
        let area = cx.use_area();
        let focused = cx.use_focus().shown();
        let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref()).badge(p.badged);
        let spacing = p.spacing;
        let view = cx.use_state(|| View {
            time: TimeScale::new().spacing(spacing),
            log: false,
            drag: None,
            cross: None,
        });
        let seen = cx.use_ref(Seen::default);
        let changes = use_live(cx, p.live.as_ref());
        let overlay = cx.use_ref(Overlay::default);
        let v = view.get();
        let c = Colours::of(&skin);
        let mut painted = Painted::blank(area);
        let whole = painted.cells.area;
        let inner = boxed.draw(&mut painted.cells, whole, focused);
        overlay.borrow_mut().apply(changes, &p.panes);
        let mut given = overlay.borrow().lay_over(&p.panes);
        feed_in(&mut given, &p.fed);
        let panes = resolve_panes(&given);
        let series: Vec<Series> = panes.iter().flat_map(|pane| pane.series.clone()).collect();
        let times: Rc<[NaiveDateTime]> = draw::timeline(series.iter()).into();
        let first_log = (p.log || panes.first().is_some_and(|pane| pane.log)) != v.log;
        let laid = lay_out(inner, &panes, first_log, &v, &times);
        let buf = &mut painted.cells;
        if times.is_empty() {
            put(
                buf,
                inner,
                inner.x + 1,
                inner.y,
                "no bars yet",
                inner.width,
                c.muted,
            );
        } else {
            paint(buf, &laid, &panes, &v, &times, &c);
            if let Some(y) = laid.frame.legend {
                let row = Rect::new(inner.x, y, inner.width, 1);
                legend::draw(buf, row, &series, v.cross.map(|x| x.time), &c);
            }
        }
        *seen.borrow_mut() = Seen {
            frame: laid.frame,
            times,
            main: main(&series).cloned(),
        };
        let handlers = Handlers {
            view,
            seen,
            on_select: p.on_select.clone(),
            sender: p.reporter.sender(cx),
        };
        leaf(painted)
            .focusable(true)
            .on_key(input::on_key(handlers.clone()))
            .on_mouse(input::on_mouse(handlers.clone()))
            .on_hover(input::on_hover(handlers))
    }
}

/// `panes` with each series that follows another, in any pane, given
/// that one's bars.
fn resolve_panes(panes: &[Pane]) -> Vec<Pane> {
    let all: Vec<Series> = panes.iter().flat_map(|pane| pane.series.clone()).collect();
    let mut resolved = resolve(&all).into_iter();
    panes
        .iter()
        .map(|pane| Pane {
            series: resolved.by_ref().take(pane.series.len()).collect(),
            ..pane.clone()
        })
        .collect()
}

/// Lays the chart out in `inner`: the axis as wide as its widest label,
/// found again until it holds, as the labels follow the bars the room
/// leaves in view. The first pane's price scale is log when `first_log`
/// says, the others' when they say.
fn lay_out(
    inner: Rect,
    given: &[Pane],
    first_log: bool,
    v: &View,
    times: &[NaiveDateTime],
) -> Laid {
    let shares: Vec<u16> = given.iter().map(|pane| pane.share).collect();
    let mut axis = 4;
    let mut tries = 0;
    loop {
        let frame = Frame::new(inner, &shares, axis);
        let (_, cols) = frame.columns();
        let range = v.time.visible(times, cols);
        let panes: Vec<Option<Fitted>> = frame
            .panes
            .iter()
            .zip(given)
            .enumerate()
            .map(|(at, (rect, pane))| {
                let log = if at == 0 { first_log } else { pane.log };
                let scales = draw::fit(&pane.series, times, &range, log);
                if scales.price.is_none() && scales.volume.is_none() {
                    return None;
                }
                let (labels, step) = draw::labels(&scales, rect.height);
                Some(Fitted {
                    scales,
                    labels,
                    step,
                })
            })
            .collect();
        let widest = panes
            .iter()
            .zip(given)
            .filter_map(|(f, pane)| Some((f.as_ref()?, pane)))
            .flat_map(|(f, pane)| {
                let newest = main(&pane.series)
                    .and_then(Last::of)
                    .map(|last| last.text(f.step));
                let lines = pane
                    .series
                    .iter()
                    .flat_map(Series::price_lines)
                    .map(|line| draw::line_text(line, f.step));
                f.labels
                    .iter()
                    .map(|(_, l)| l.clone())
                    .chain(newest)
                    .chain(lines)
                    .collect::<Vec<_>>()
            })
            .map(|text| width(&text).get())
            .max()
            .unwrap_or(1);
        // The axis's line, a space, the label and a space, so the last
        // price's block fits round it.
        let want = widest + 3;
        tries += 1;
        if want <= axis || tries >= 4 {
            return Laid { frame, panes };
        }
        axis = want;
    }
}

/// What every pane of a frame is drawn with.
struct Ground<'a> {
    times: &'a [NaiveDateTime],
    v: &'a View,
    range: std::ops::Range<usize>,
    /// The crosshair's column in the plots, when it's in view.
    cross_x: Option<u16>,
    frame: &'a Frame,
    c: &'a Colours,
}

/// Draws each pane, the lines between them, then the time axis and the
/// crosshair's time on it.
fn paint(
    buf: &mut Buffer,
    laid: &Laid,
    panes: &[Pane],
    v: &View,
    times: &[NaiveDateTime],
    c: &Colours,
) {
    let (x, cols) = laid.frame.columns();
    let range = v.time.visible(times, cols);
    let cross_x = v.cross.and_then(|cross| {
        let index = times.binary_search(&cross.time).ok()?;
        v.time.x_of(index, times, cols)
    });
    let ground = Ground {
        times,
        v,
        range: range.clone(),
        cross_x,
        frame: &laid.frame,
        c,
    };
    let mut turn = 0;
    for ((rect, fitted), pane) in laid.frame.panes.iter().zip(&laid.panes).zip(panes) {
        if rect.bottom() < laid.frame.panes.last().map_or(0, |last| last.y) {
            draw::pane_line(buf, (x, cols, rect.bottom()), laid.frame.axis, c);
        }
        if let Some(fitted) = fitted {
            paint_pane(buf, &ground, (*rect, fitted), &pane.series, turn);
        }
        turn += pane.series.len();
    }
    if let Some(y) = laid.frame.time {
        draw::time_axis(buf, (x, cols, y), (times, &v.time, &range), c);
        if let (Some(col), Some(cross)) = (cross_x, v.cross) {
            draw::cross_time(buf, (x, cols, y + 1), x + col, cross.time, c);
        }
    }
}

/// Draws one pane in `rect`: the crosshair and the price lines under its
/// series, the markers and the lines' titles over them, then its axis
/// with its labels, the lines' prices, the newest value and the
/// crosshair's price. Its series' colours start at the chart's `first`.
fn paint_pane(
    buf: &mut Buffer,
    g: &Ground<'_>,
    (rect, fitted): (Rect, &Fitted),
    series: &[Series],
    first: usize,
) {
    let c = g.c;
    let place = |scale| Place {
        times: g.times,
        time: &g.v.time,
        range: g.range.clone(),
        scale,
        size: (rect.width, rect.height),
    };
    let cross_row =
        g.v.cross
            .map(|cross| cross.y)
            .filter(|y| (rect.y..rect.bottom()).contains(y));
    let mut surface = Cells::new(buf, rect);
    if let Some(col) = g.cross_x {
        surface.down(col, "┊", c.muted);
    }
    if let Some(y) = cross_row {
        surface.rule(f64::from(y - rect.y), "┈", c.muted);
    }
    // Each series with its place on the chart, colour and scale.
    let drawn: Vec<(&Series, usize, Place<'_>)> = series
        .iter()
        .enumerate()
        .filter_map(|(at, one)| Some((one, first + at, place(fitted.scales.of(one.kind())?))))
        .collect();
    for (one, turn, at) in &drawn {
        paint::price_lines(&mut surface, one, c.series(one, *turn), at, c);
    }
    for (one, turn, at) in &drawn {
        paint::series(&mut surface, one, *turn, at, c);
    }
    for (one, turn, at) in &drawn {
        paint::markers(&mut surface, one, c.series(one, *turn), at, c);
        paint::line_titles(&mut surface, one, c.series(one, *turn), at, c);
    }
    let axis = g.frame.axis_of(rect);
    draw::price_axis(buf, axis, &fitted.labels, c);
    for (one, turn, at) in &drawn {
        for line in one.price_lines() {
            let colour = line
                .tone
                .map_or_else(|| c.series(one, *turn), |tone| c.tone(tone));
            draw::line_label(buf, axis, &at.scale, (line, colour), fitted.step, c);
        }
    }
    let main = main(series);
    let newest = main.and_then(|one| Some((fitted.scales.of(one.kind())?, Last::of(one)?)));
    if let Some((scale, last)) = newest {
        draw::last_price(buf, axis, &scale, &last, fitted.step, c);
    }
    if let Some(y) = cross_row {
        draw::cross_price(buf, (axis, y), &fitted.scales, fitted.step, c);
    }
}
