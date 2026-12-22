//! The finance chart: bars over time as lightweight-charts draws them, in
//! terminal cells. See docs/charts/finance-chart.md.

use std::rc::Rc;

use i3tui_components::extend::{Common, Reporter, Sender, Sourcing, use_fed_rows, with_badge};
use i3tui_components::{Border, Feed, Ohlc};
use i3tui_kernel::{Callback, Cx, Element, KeyAction, component, element};

use crate::live::{Fed, Live, fed_bars};
use crate::pane::Pane;
use crate::scale::TimeScale;
use crate::series::Series;

/// A finance chart: series of bars over time in stacked panes on one
/// time scale, panned and zoomed, each pane's price scale fitted to the
/// bars in view down the right.
#[derive(Clone)]
pub struct FinanceChart {
    props: Props,
    sourcing: Sourcing,
    common: Common,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    pub(crate) panes: Vec<Pane>,
    pub(crate) title: Option<String>,
    pub(crate) border: Border,
    pub(crate) spacing: u16,
    pub(crate) log: bool,
    pub(crate) on_select: Option<Callback<Ohlc>>,
    pub(crate) reporter: Reporter,
    pub(crate) live: Option<Live>,
    /// Bars read from its feed's rows.
    pub(crate) fed: Fed,
    /// Fed by a source, so its badge needs room.
    pub(crate) badged: bool,
}

impl Default for FinanceChart {
    fn default() -> Self {
        Self::new()
    }
}

impl FinanceChart {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new(
            "back",
            &["h", "Left"],
            "back in time, or the crosshair a bar back",
        ),
        KeyAction::new(
            "on",
            &["l", "Right"],
            "on in time, or the crosshair a bar on",
        ),
        KeyAction::new("up", &["k", "Up"], "the crosshair a row up"),
        KeyAction::new("down", &["j", "Down"], "the crosshair a row down"),
        KeyAction::new("crosshair", &["c"], "the crosshair on the keys, or off"),
        KeyAction::new("leave", &["Esc"], "the crosshair off"),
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
                panes: Vec::new(),
                title: None,
                border: Border::Auto,
                spacing: TimeScale::new().bar_spacing(),
                log: false,
                on_select: None,
                reporter: Reporter::default(),
                live: None,
                fed: Fed::default(),
                badged: false,
            },
            sourcing: Sourcing::default(),
            common: Common::default(),
        }
    }

    /// A series in its first pane, drawn over those before it.
    #[must_use]
    pub fn series(mut self, series: Series) -> Self {
        match self.props.panes.first_mut() {
            Some(first) => first.series.push(series),
            None => self.props.panes.push(Pane::new().series(series)),
        }
        self
    }

    /// A pane under those before it, sharing their time scale.
    #[must_use]
    pub fn pane(mut self, pane: Pane) -> Self {
        self.props.panes.push(pane);
        self
    }

    /// The first pane's price scale as logarithms, so equal moves in
    /// percent are equal heights. `L` flips it.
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

    /// Bars sent through `live` from any thread, laid over those its
    /// series were given: `Live::update` ticks the newest bar or adds
    /// one, `Live::set_data` puts in new ones. At the newest bar, the
    /// view follows each new one.
    #[must_use]
    pub fn live(mut self, live: Live) -> Self {
        self.props.live = Some(live);
        self
    }

    /// Bars from a feed, a row each in `StreamTable`'s change format: a
    /// `time` (`2026-12-19T14:30:05`, or seconds since 1970), `open`,
    /// `high`, `low` and `close`, a `volume` if you like, and a `series`
    /// with the id of the series it's for, the first series when none.
    /// Each row is updated into its series as `Live::update` does.
    #[must_use]
    pub fn feed(mut self, feed: Feed) -> Self {
        self.sourcing.feed = Some(feed);
        self
    }

    /// Bars from the runtime's source `name`, rows as
    /// [`FinanceChart::feed`] takes them: `market`, or `market/bars` for
    /// its lines on one topic. A badge in the corner says how it's doing.
    #[must_use]
    pub fn source(mut self, name: impl Into<String>) -> Self {
        self.sourcing.feed = Some(Feed::source(name));
        self
    }

    /// Called with the bar of its first series under the crosshair as
    /// the crosshair moves onto it, from the mouse or the keys.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(&Ohlc) + 'static) -> Self {
        self.props.on_select = Some(Callback::new(move |bar: Ohlc| f(&bar)));
        self
    }

    i3tui_components::common_options!();
}

impl From<FinanceChart> for Element {
    fn from(mut chart: FinanceChart) -> Self {
        chart.props.reporter = chart.common.reporter();
        // Its id is the contract's, given with the other shared options.
        chart.sourcing.id.clone_from(&chart.common.id);
        let el = if chart.sourcing.on() {
            component(fed_chart, (chart.props, chart.sourcing))
        } else {
            element(crate::view::FinanceChart, chart.props)
        };
        chart.common.apply(el)
    }
}

/// The chart with the bars read from its feed's rows.
fn fed_chart(cx: &mut Cx, (props, sourcing): &(Props, Sourcing)) -> Element {
    let zone = i3tui_theme::use_zone(cx);
    let (feed, bars) = use_fed_rows(cx, sourcing, |rows| fed_bars(rows, zone));
    let mut props = props.clone();
    props.fed = Rc::new(bars);
    props.badged = feed.source_name().is_some();
    let border = props.border;
    with_badge(
        cx,
        element(crate::view::FinanceChart, props),
        &feed,
        Some(border),
    )
}

/// Tells `on_select` and `on_event` the crosshair moved onto `bar`.
pub(crate) fn selected(on_select: Option<&Callback<Ohlc>>, sender: &Sender, bar: Ohlc) {
    if let Some(on) = on_select {
        on.call(bar);
    }
    let value = serde_json::json!({
        "time": bar.time.format("%Y-%m-%dT%H:%M:%S").to_string(),
        "open": bar.open.get(),
        "high": bar.high.get(),
        "low": bar.low.get(),
        "close": bar.close.get(),
        "volume": bar.volume.get(),
    });
    sender.send("select", value);
}
