//! Live bars: a made-up market ticks the newest candle every 100 ms and
//! starts a new one every 500 ms, sent from a thread of its own through
//! a `Live` handle. At the newest bar the view follows them; pan back
//! and it stays put, `End` follows again. `make live`; `h` `l` pan,
//! `+` `-` zoom, `c` the crosshair, `q` quits.
//!
//! shot: 100x30

#[path = "../support/walk.rs"]
mod walk;

use std::thread;
use std::time::Duration;

use i3tui_app::App;
use i3tui_charts::{FinanceChart, Live, Pane, Series};
use walk::Walk;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut walk = Walk::new(3);
    let bars = walk.bars(120);
    let live = Live::new();
    let sender = live.clone();
    thread::spawn(move || {
        loop {
            let mut bar = walk.bar();
            sender.update("eth", bar);
            for _ in 0..4 {
                thread::sleep(Duration::from_millis(100));
                bar = walk.tick(bar);
                sender.update("eth", bar);
            }
            thread::sleep(Duration::from_millis(100));
        }
    });
    let chart = FinanceChart::new()
        .title("ETH 1m, live")
        .autofocus(true)
        .live(live)
        .pane(
            Pane::new()
                .share(4)
                .series(Series::candlestick("eth").data(bars)),
        )
        .pane(Pane::new().series(Series::volume("vol").of("eth")));
    App::builder().root(chart).run()?;
    Ok(())
}
