//! The finance chart: bars over time as lightweight-charts draws them, in
//! terminal cells. See docs/charts/finance-chart.md.

use i3tui_components::Border;
use i3tui_components::extend::Common;
use i3tui_kernel::{Element, KeyAction, element};

use crate::scale::TimeScale;
use crate::series::Series;

/// A finance chart: series of bars over time on a shared time scale,
/// panned and zoomed, a price scale fitted to the bars in view down the
/// right.
#[derive(Clone)]
pub struct FinanceChart {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    pub(crate) series: Vec<Series>,
    pub(crate) title: Option<String>,
    pub(crate) border: Border,
    pub(crate) spacing: u16,
    pub(crate) log: bool,
}

impl Default for FinanceChart {
    fn default() -> Self {
        Self::new()
    }
}

impl FinanceChart {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("back", &["h", "Left"], "back in time"),
        KeyAction::new("on", &["l", "Right"], "on in time"),
        KeyAction::new("zoom-in", &["+", "="], "wider bars"),
        KeyAction::new("zoom-out", &["-"], "narrower bars"),
        KeyAction::new("newest", &["End"], "the newest bar, followed as bars come"),
        KeyAction::new("oldest", &["Home"], "the oldest bar"),
        KeyAction::new("log", &["L"], "the price scale log or linear"),
    ];

    /// An empty chart: give it series.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                series: Vec::new(),
                title: None,
                border: Border::Auto,
                spacing: TimeScale::new().bar_spacing(),
                log: false,
            },
            common: Common::default(),
        }
    }

    /// A series on it, drawn over those before it.
    #[must_use]
    pub fn series(mut self, series: Series) -> Self {
        self.props.series.push(series);
        self
    }

    /// The price scale as logarithms, so equal moves in percent are
    /// equal heights. `L` flips it.
    #[must_use]
    pub fn log(mut self, log: bool) -> Self {
        self.props.log = log;
        self
    }

    /// The cells from one bar to the next as it starts: 1, 2, 3, 4, 6,
    /// 8, 12 or 16, the nearest of them. 2 by default.
    #[must_use]
    pub fn bar_spacing(mut self, cells: u16) -> Self {
        self.props.spacing = TimeScale::new().spacing(cells).bar_spacing();
        self
    }

    /// Its name, in its top line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    i3tui_components::common_options!();
}

impl From<FinanceChart> for Element {
    fn from(chart: FinanceChart) -> Self {
        chart.common.apply(element(imp::FinanceChart, chart.props))
    }
}

mod imp {
    use std::rc::Rc;

    use chrono::NaiveDateTime;
    use i3tui_components::extend::{Boxed, Painted, Skin, put};
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, Ref,
        State, leaf,
    };
    use i3tui_text::cells::width;
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;

    use super::Props;
    use crate::draw::{self, Colours, Last, Place, Scales};
    use crate::frame::Frame;
    use crate::paint;
    use crate::scale::TimeScale;
    use crate::series::{Series, resolve};
    use crate::surface::Cells;

    /// The series whose newest value a pane's axis shows: its first price
    /// series, else its first.
    fn main(series: &[Series]) -> Option<&Series> {
        series
            .iter()
            .find(|s| !s.kind().is_volume())
            .or_else(|| series.first())
    }

    pub(super) struct FinanceChart;

    /// How the person is looking at it.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct View {
        time: TimeScale,
        /// The price scale flipped from the one given, by `L`.
        log: bool,
        /// A drag's start: its column and the time scale then.
        drag: Option<(u16, TimeScale)>,
    }

    /// What the last frame laid out, for the handlers.
    #[derive(Default)]
    struct Seen {
        frame: Frame,
        times: Rc<[NaiveDateTime]>,
    }

    /// The frame laid out for this render, and each pane's scale.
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

    impl Component for FinanceChart {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::FinanceChart::KEYS;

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
            });
            let seen = cx.use_ref(Seen::default);
            let v = view.get();
            let colours = Colours::of(&skin);
            let mut painted = Painted::blank(area);
            let whole = painted.cells.area;
            let inner = boxed.draw(&mut painted.cells, whole, focused);
            let series = resolve(&p.series);
            let times: Rc<[NaiveDateTime]> = draw::timeline(series.iter()).into();
            let laid = lay_out(inner, &series, p.log != v.log, &v, &times);
            if times.is_empty() {
                let text = "no bars yet";
                put(
                    &mut painted.cells,
                    inner,
                    inner.x + 1,
                    inner.y,
                    text,
                    inner.width,
                    colours.muted,
                );
            } else {
                paint(&mut painted.cells, &laid, &series, &v, &times, &colours);
            }
            *seen.borrow_mut() = Seen {
                frame: laid.frame,
                times,
            };
            leaf(painted)
                .focusable(true)
                .on_key(on_key(view, seen.clone()))
                .on_mouse(on_mouse(view, seen))
        }
    }

    /// Lays the chart out in `inner`: the axis as wide as its widest
    /// label, found again until it holds, as the labels follow the bars
    /// the room leaves in view.
    fn lay_out(
        inner: Rect,
        series: &[Series],
        log: bool,
        v: &View,
        times: &[NaiveDateTime],
    ) -> Laid {
        let mut axis = 4;
        let mut tries = 0;
        loop {
            let frame = Frame::new(inner, &[1], axis);
            let (_, cols) = frame.columns();
            let range = v.time.visible(times, cols);
            let panes: Vec<Option<Fitted>> = frame
                .panes
                .iter()
                .map(|rect| {
                    let scales = draw::fit(series, times, &range, log);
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
            let last = main(series).and_then(Last::of);
            let widest = panes
                .iter()
                .flatten()
                .flat_map(|f| {
                    let newest = last.map(|last| last.text(f.step));
                    f.labels.iter().map(|(_, l)| l.clone()).chain(newest)
                })
                .map(|text| width(&text).get())
                .max()
                .unwrap_or(1);
            // The axis's line, a space, the label and a space, so the
            // last price's block fits round it.
            let want = widest + 3;
            tries += 1;
            if want <= axis || tries >= 4 {
                return Laid { frame, panes };
            }
            axis = want;
        }
    }

    /// Draws each pane's series and axis, then the time axis.
    fn paint(
        buf: &mut Buffer,
        laid: &Laid,
        series: &[Series],
        v: &View,
        times: &[NaiveDateTime],
        c: &Colours,
    ) {
        let (x, cols) = laid.frame.columns();
        let range = v.time.visible(times, cols);
        for (rect, fitted) in laid.frame.panes.iter().zip(&laid.panes) {
            let Some(fitted) = fitted else { continue };
            let place = |scale| Place {
                times,
                time: &v.time,
                range: range.clone(),
                scale,
                size: (rect.width, rect.height),
            };
            let mut surface = Cells::new(buf, *rect);
            for (turn, one) in series.iter().enumerate() {
                if let Some(scale) = fitted.scales.of(one.kind()) {
                    paint::series(&mut surface, one, turn, &place(scale), c);
                }
            }
            draw::price_axis(buf, *rect, laid.frame.axis, &fitted.labels, c);
            let main = main(series);
            let newest = main.and_then(|one| Some((fitted.scales.of(one.kind())?, Last::of(one)?)));
            if let Some((scale, last)) = newest {
                let pane = (*rect, laid.frame.axis);
                draw::last_price(buf, pane, &scale, &last, fitted.step, c);
            }
        }
        if let Some(y) = laid.frame.time {
            draw::time_axis(buf, (x, cols, y), (times, &v.time, &range), c);
        }
    }

    fn on_key(view: State<View>, seen: Ref<Seen>) -> impl Fn(&KeyEvent) -> Handled {
        move |key: &KeyEvent| {
            if !(key.mods.is_empty() || key.mods == Mods::SHIFT) {
                return Handled::No;
            }
            let seen = seen.borrow();
            let (_, cols) = seen.frame.columns();
            let times = &seen.times[..];
            let mut v = view.get();
            let step = (v.time.slots(cols) / 8).max(1);
            match key.code {
                KeyCode::Char('h') | KeyCode::Left => v.time.pan(-step, times, cols),
                KeyCode::Char('l') | KeyCode::Right => v.time.pan(step, times, cols),
                KeyCode::Char('+' | '=') => v.time.zoom(true, None, times, cols),
                KeyCode::Char('-') => v.time.zoom(false, None, times, cols),
                KeyCode::End => v.time.newest(),
                KeyCode::Home => v.time.oldest(times, cols),
                KeyCode::Char('L') => v.log = !v.log,
                _ => return Handled::No,
            }
            view.set(v);
            Handled::Yes
        }
    }

    fn on_mouse(view: State<View>, seen: Ref<Seen>) -> impl Fn(&MouseEvent) -> Handled {
        move |mouse: &MouseEvent| {
            let seen = seen.borrow();
            let (left, cols) = seen.frame.columns();
            let times = &seen.times[..];
            let mut v = view.get();
            // Its column in the plots, held at their edges past them.
            let x = mouse.x.saturating_sub(mouse.area.x).saturating_sub(left);
            match mouse.kind {
                MouseKind::ScrollUp | MouseKind::ScrollDown => {
                    let up = mouse.kind == MouseKind::ScrollUp;
                    if mouse.mods.contains(Mods::CTRL) {
                        v.time
                            .zoom(up, Some(x.min(cols.saturating_sub(1))), times, cols);
                    } else {
                        let step = (v.time.slots(cols) / 6).max(1) * i64::from(mouse.repeat.max(1));
                        v.time.pan(if up { -step } else { step }, times, cols);
                    }
                }
                MouseKind::Down => v.drag = Some((x, v.time)),
                MouseKind::Drag => {
                    let Some((from, start)) = v.drag else {
                        return Handled::No;
                    };
                    let spacing = i64::from(start.bar_spacing().max(1));
                    let bars = (i64::from(from) - i64::from(x)) / spacing;
                    v.time = start;
                    v.time.pan(bars, times, cols);
                }
                MouseKind::Up => v.drag = None,
                MouseKind::Move => return Handled::No,
            }
            view.set(v);
            Handled::Yes
        }
    }
}
