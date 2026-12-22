//! Markers and price lines: buys where the close crosses up through its
//! 20-bar average, sells where it crosses down, an entry line at the
//! last buy and a stop under it. `make markers`; `h` `l` pan, `+` `-`
//! zoom, `c` the crosshair, `q` quits.
//!
//! shot: 100x30

#[path = "../support/walk.rs"]
mod walk;

use i3tui_app::App;
use i3tui_charts::{FinanceChart, Marker, PriceLine, Series};
use i3tui_theme::Tone;
use walk::{Walk, average};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bars = Walk::new(11).bars(300);
    let sma = average(&bars, 20);
    let mut markers = Vec::new();
    let mut entry = None;
    for pair in sma.windows(2) {
        let close = |time| {
            bars.iter()
                .find(|bar| bar.time == time)
                .map(|bar| bar.close.get())
        };
        let (Some(was), Some(now)) = (close(pair[0].time), close(pair[1].time)) else {
            continue;
        };
        let (mean_was, mean_now) = (pair[0].close.get(), pair[1].close.get());
        if was <= mean_was && now > mean_now {
            markers.push(Marker::below(pair[1].time, '▲').text("B").tone(Tone::Buy));
            entry = Some(now);
        } else if was >= mean_was && now < mean_now {
            markers.push(Marker::above(pair[1].time, '▼').text("S").tone(Tone::Sell));
        }
    }
    let mut candles = Series::candlestick("eth").data(&bars).markers(markers);
    if let Some(entry) = entry {
        candles = candles
            .price_line(PriceLine::new(entry).title("entry").dashed(false))
            .price_line(PriceLine::new(entry * 0.99).title("stop").tone(Tone::Sell));
    }
    let chart = FinanceChart::new()
        .title("ETH 1m")
        .autofocus(true)
        .series(candles)
        .series(Series::line("sma").title("SMA 20").data(sma));
    App::builder().root(chart).run()?;
    Ok(())
}
