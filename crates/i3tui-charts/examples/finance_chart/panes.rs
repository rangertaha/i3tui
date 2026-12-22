//! Panes: candles and a 20-bar average over the volume, and under that
//! how far the close is from the average, as a histogram. The three
//! share one time scale. `make panes`; `h` `l` pan, `+` `-` zoom, `c`
//! the crosshair, `q` quits.
//!
//! shot: 100x30

#[path = "../support/walk.rs"]
mod walk;

use i3tui_app::App;
use i3tui_charts::{FinanceChart, Pane, Series, point};
use walk::{Walk, average};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bars = Walk::new(5).bars(300);
    let sma = average(&bars, 20);
    let gap: Vec<_> = sma
        .iter()
        .filter_map(|mean| {
            let bar = bars.iter().find(|bar| bar.time == mean.time)?;
            Some(point(mean.time, bar.close.get() - mean.close.get()))
        })
        .collect();
    let chart = FinanceChart::new()
        .title("ETH 1m")
        .autofocus(true)
        .pane(
            Pane::new()
                .share(3)
                .series(Series::candlestick("eth").data(&bars))
                .series(Series::line("sma").title("SMA 20").data(sma)),
        )
        .pane(Pane::new().series(Series::volume("vol").of("eth")))
        .pane(Pane::new().series(Series::histogram("gap").title("from SMA").data(gap)));
    App::builder().root(chart).run()?;
    Ok(())
}
