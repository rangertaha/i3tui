//! Charts for i3tui, drawn in terminal cells.
//!
//! [`FinanceChart`] draws bars over time the way lightweight-charts
//! does: candlesticks, OHLC bars, lines, areas, baselines, histograms
//! and volume on a time scale that pans and zooms and follows the newest
//! bar, and a price scale fitted to the bars in view. Series are drawn
//! on a surface of cells, braille for lines and blocks for columns.
//!
//! ```
//! use chrono::NaiveDate;
//! use i3tui_charts::{FinanceChart, Ohlc, Series};
//! use i3tui_kernel::Element;
//!
//! let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap_or_default();
//! let bars: Vec<Ohlc> = (0..60)
//!     .map(|i| {
//!         let time = day.and_hms_opt(9, i, 0).unwrap_or_default();
//!         let open = 100.0 + f64::from(i % 7);
//!         Ohlc::new(time, open, open + 2.0, open - 1.0, open + 1.0)
//!     })
//!     .collect();
//! let chart: Element = FinanceChart::new()
//!     .title("ETH 1m")
//!     .series(Series::candlestick("eth").data(bars))
//!     .into();
//! ```

mod chart;
mod draw;
mod edges;
mod frame;
mod input;
mod legend;
mod live;
mod marker;
mod paint;
mod pane;
mod scale;
mod series;
mod surface;
mod view;

pub use chart::FinanceChart;
pub use edges::{EdgeChart, Picked, Side};
pub use i3tui_components::{Feed, Ohlc};
pub use live::Live;
pub use marker::{Marker, Position, PriceLine};
pub use pane::Pane;
pub use scale::{Anchor, PriceScale, SPACINGS, TimeScale};
pub use series::{Kind, MOST_BARS, Series, Updated, point};

/// The docs' charts pages, so `cargo test --doc` compiles their Rust
/// blocks.
#[cfg(doctest)]
mod docs {
    #[doc = include_str!("../../../docs/charts/edge-chart.md")]
    mod edge_chart {}
    #[doc = include_str!("../../../docs/charts/finance-chart.md")]
    mod finance_chart {}
}
