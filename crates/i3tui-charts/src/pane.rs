//! A pane: a stack of series with a price scale of its own, sharing the
//! chart's time scale with the panes above and below it.

use crate::series::Series;

/// One of a chart's stacked panes: its series, its share of the height
/// and its price scale.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    pub(crate) series: Vec<Series>,
    pub(crate) share: u16,
    pub(crate) log: bool,
}

impl Default for Pane {
    fn default() -> Self {
        Self::new()
    }
}

impl Pane {
    /// An empty pane with a share of 1.
    #[must_use]
    pub fn new() -> Self {
        Self {
            series: Vec::new(),
            share: 1,
            log: false,
        }
    }

    /// A series in it, drawn over those before it.
    #[must_use]
    pub fn series(mut self, series: Series) -> Self {
        self.series.push(series);
        self
    }

    /// Its share of the chart's height against the other panes': a pane
    /// of 3 over one of 1 takes three quarters. 0 counts as 1.
    #[must_use]
    pub fn share(mut self, share: u16) -> Self {
        self.share = share.max(1);
        self
    }

    /// Its price scale as logarithms, so equal moves in percent are
    /// equal heights.
    #[must_use]
    pub fn log(mut self, log: bool) -> Self {
        self.log = log;
        self
    }

    /// Its series.
    #[must_use]
    pub fn all(&self) -> &[Series] {
        &self.series
    }
}
