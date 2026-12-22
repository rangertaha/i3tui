//! Candlesticks: five hours of minute bars from a made-up market.
//! `make candles`; `h` `l` pan, `+` `-` zoom, `L` log scale, `q` quits.
//!
//! shot: 100x30

#[path = "../support/walk.rs"]
mod walk;

use i3tui_app::App;
use i3tui_charts::{FinanceChart, Series};
use walk::Walk;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bars = Walk::new(7).bars(300);
    let chart = FinanceChart::new()
        .title("ETH 1m")
        .autofocus(true)
        .series(Series::candlestick("eth").data(bars));
    App::builder().root(chart).run()?;
    Ok(())
}
