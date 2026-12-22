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
        let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
        let spacing = p.spacing;
        let view = cx.use_state(|| View {
            time: TimeScale::new().spacing(spacing),
            log: false,
            drag: None,
            cross: None,
        });
        let seen = cx.use_ref(Seen::default);
        let v = view.get();
        let c = Colours::of(&skin);
        let mut painted = Painted::blank(area);
        let whole = painted.cells.area;
        let inner = boxed.draw(&mut painted.cells, whole, focused);
        let panes = resolve_panes(&p.panes);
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
                f.labels.iter().map(|(_, l)| l.clone()).chain(newest)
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

/// Draws each pane's crosshair, series and axis, the lines between the
/// panes, then the time axis and the crosshair's labels on the axes.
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
    let mut turn = 0;
    for ((rect, fitted), pane) in laid.frame.panes.iter().zip(&laid.panes).zip(panes) {
        let series = &pane.series;
        let first = turn;
        turn += series.len();
        if rect.bottom() < laid.frame.panes.last().map_or(0, |last| last.y) {
            draw::pane_line(buf, (x, cols, rect.bottom()), laid.frame.axis, c);
        }
        let Some(fitted) = fitted else { continue };
        let place = |scale| Place {
            times,
            time: &v.time,
            range: range.clone(),
            scale,
            size: (rect.width, rect.height),
        };
        let mut surface = Cells::new(buf, *rect);
        if let Some(col) = cross_x {
            surface.down(col, "┊", c.muted);
        }
        let cross_row = v
            .cross
            .map(|cross| cross.y)
            .filter(|y| (rect.y..rect.bottom()).contains(y));
        if let Some(y) = cross_row {
            surface.rule(f64::from(y - rect.y), "┈", c.muted);
        }
        for (at, one) in series.iter().enumerate() {
            if let Some(scale) = fitted.scales.of(one.kind()) {
                paint::series(&mut surface, one, first + at, &place(scale), c);
            }
        }
        let axis = laid.frame.axis_of(*rect);
        draw::price_axis(buf, axis, &fitted.labels, c);
        let main = main(series);
        let newest = main.and_then(|one| Some((fitted.scales.of(one.kind())?, Last::of(one)?)));
        if let Some((scale, last)) = newest {
            draw::last_price(buf, axis, &scale, &last, fitted.step, c);
        }
        if let Some(y) = cross_row {
            draw::cross_price(buf, (axis, y), &fitted.scales, fitted.step, c);
        }
    }
    if let Some(y) = laid.frame.time {
        draw::time_axis(buf, (x, cols, y), (times, &v.time, &range), c);
        if let (Some(col), Some(cross)) = (cross_x, v.cross) {
            draw::cross_time(buf, (x, cols, y + 1), x + col, cross.time, c);
        }
    }
}
