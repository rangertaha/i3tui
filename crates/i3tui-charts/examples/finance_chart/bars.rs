//! OHLC bars, three cells apart, with a 10-bar average as an area under
//! them. `make bars`; `h` `l` pan, `+` `-` zoom, `q` quits.
//!
//! shot: 100x30

#[path = "../support/walk.rs"]
mod walk;

use i3tui_app::App;
use i3tui_charts::{FinanceChart, Series};
use walk::{Walk, average};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bars = Walk::new(3).bars(240);
    let chart = FinanceChart::new()
        .title("ETH OHLC")
        .autofocus(true)
        .bar_spacing(3)
        .series(Series::area("sma").title("SMA 10").data(average(&bars, 10)))
        .series(Series::bar("eth").data(&bars));
    App::builder().root(chart).run()?;
    Ok(())
}
