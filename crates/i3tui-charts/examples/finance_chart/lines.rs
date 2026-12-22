//! A baseline: a made-up market's closes, up above where the day opened
//! and down below it, the ground between tinted to match.
//! `make lines`; `h` `l` pan, `+` `-` zoom, `q` quits.
//!
//! shot: 100x30

#[path = "../support/walk.rs"]
mod walk;

use i3tui_app::App;
use i3tui_charts::{FinanceChart, Series};
use walk::Walk;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bars = Walk::new(11).bars(240);
    let open = bars.get(120).map_or(100.0, |bar| bar.open.get());
    let chart = FinanceChart::new()
        .title("ETH from the open")
        .autofocus(true)
        .series(Series::baseline("eth", open).data(&bars));
    App::builder().root(chart).run()?;
    Ok(())
}
