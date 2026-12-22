//! The finance chart: bars over time as lightweight-charts draws them, in
//! terminal cells. See docs/charts/finance-chart.md.

use i3tui_components::extend::{Common, Reporter, Sender};
use i3tui_components::{Border, Ohlc};
use i3tui_kernel::{Callback, Element, KeyAction, element};

use crate::pane::Pane;
use crate::scale::TimeScale;
use crate::series::Series;

/// A finance chart: series of bars over time in stacked panes on one
/// time scale, panned and zoomed, each pane's price scale fitted to the
/// bars in view down the right.
#[derive(Clone)]
pub struct FinanceChart {
    props: Props,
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
            },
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
        chart
            .common
            .apply(element(crate::view::FinanceChart, chart.props))
    }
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
