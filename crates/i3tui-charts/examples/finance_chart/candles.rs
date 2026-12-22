//! Candlesticks: five hours of minute bars from a made-up market, a
//! 20-bar average over them and the volume along the bottom.
//! `make candles`; `h` `l` pan, `+` `-` zoom, `L` log scale, `q` quits.
//!
//! shot: 100x30

#[path = "../support/walk.rs"]
mod walk;

use i3tui_app::App;
use i3tui_charts::{FinanceChart, Series};
use walk::{Walk, average};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bars = Walk::new(7).bars(300);
    let chart = FinanceChart::new()
        .title("ETH 1m")
        .autofocus(true)
        .series(Series::candlestick("eth").data(&bars))
        .series(Series::line("sma").title("SMA 20").data(average(&bars, 20)))
        .series(Series::volume("vol").of("eth"));
    App::builder().root(chart).run()?;
    Ok(())
}
