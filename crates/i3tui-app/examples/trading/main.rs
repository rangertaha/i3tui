//! A trading desk on one FDC3 channel: a watchlist, quotes, a depth
//! ladder, candles, an order ticket, news and a ticker tape, with alerts
//! as toasts the notification centre keeps. Pick a symbol in the
//! watchlist, the quotes, the news or the tape and every pane turns to it.
//!
//! Everything live comes from two simulators named in `trading.toml`:
//! the `market` source sends quotes, the book, candles, news and alerts,
//! and the `broker` source takes the ladder's and the ticket's orders
//! and sends back their status, fills and positions. Each pane names its
//! source in its own section. They're the Python simulators in
//! `examples/sims`, run as services, or the same ones built in, as
//! `rust:market` and `rust:broker`.
//!
//! `Alt+1` to `Alt+6` focus a pane, `Tab` goes round them, `Enter` or a
//! click picks a row. On the ladder `b` and `s` buy and sell at the
//! cursor, and in the ticket `Ctrl+s` sends. `Alt+n` opens the
//! notification centre, `Alt+u` the units panel, and `q` or `Ctrl+c`
//! quits, asking first while a script runs.
//!
//! The sources, services, scripts and plug-ins in `trading.toml` run as
//! units: the simulators and their sources start with the desk, and the
//! rest start from the units panel.

mod desk;
// The docs' picture feeds the desk from its own market, in market.rs.
#[allow(dead_code, reason = "the docs' picture reads the rest")]
mod market;
mod units;

use std::io;
use std::sync::{Arc, PoisonError};
use std::thread;
use std::time::Duration;

use i3tui_app::App;
use i3tui_components::{Feed, Notifications, Overlays, RuntimeUi};
use i3tui_fdc3::{Channel, Fdc3};
use i3tui_runtime::{Incoming, Runtime};
use i3tui_sims::{BrokerPlugin, Config as SimConfig, MarketPlugin};
use serde_json::Value;

use desk::{Alerts, Shared, Sources};
use market::Alert;

fn main() {
    if let Err(why) = run() {
        eprintln!("trading: {why}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let board: Shared = Arc::default();
    let alerts: Alerts = Arc::default();
    let rt = Runtime::new();
    // The simulators built in, for `rust:market` and `rust:broker` in
    // trading.toml. They load only when a source names them, and they
    // match the Python ones' flags there.
    let sims = SimConfig {
        seed: 7,
        ..SimConfig::default()
    };
    rt.offer("market", MarketPlugin::new(sims.clone()));
    rt.offer("broker", BrokerPlugin::new(sims));
    market_to_board(&rt, &board, &alerts);

    // Left as no rows, a pane is fed by the source its section names.
    let sources = Sources {
        watch: Feed::rows([]),
        quotes: Feed::rows([]),
        tape: Feed::source("market/quotes"),
        ticket: Feed::rows([]),
        depth: Feed::rows([]),
        candles: Feed::rows([]),
        news: Feed::rows([]),
        orders: Some("broker".to_owned()),
        board: Arc::clone(&board),
        alerts: Arc::clone(&alerts),
        symbol: "NVDA".to_owned(),
    };

    App::builder()
        .runtime(rt)
        .config(
            i3tui_config::Lookup::new("trading")
                .beside(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/trading")),
        )
        .module(Fdc3::default().channel(Channel::Red))
        .module(Overlays)
        .module(Notifications::new())
        .module(RuntimeUi)
        .plugin("alerts", units::AlertsPlugin)
        .root(units::with_panel(desk::desk(sources)))
        .run()
        .map_err(io::Error::other)
}

/// Keeps the bar up from the market: each symbol's quote, the clock, and
/// the alerts, which go up as toasts. It reads the source on a thread of
/// its own, as any pane does.
fn market_to_board(rt: &Runtime, board: &Shared, alerts: &Alerts) {
    rt.register_user("market", "bar");
    let lines = rt.source("market").subscribe();
    let (board, alerts) = (Arc::clone(board), Arc::clone(alerts));
    thread::spawn(move || {
        loop {
            let Some(item) = lines.recv_timeout(Duration::from_secs(1)) else {
                continue;
            };
            // Read whole: a subscriber's read takes the topic out.
            let Incoming::Line(text) = item else {
                continue;
            };
            let Ok(line) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            match line["topic"].as_str() {
                Some("quotes") => {
                    let mut board = board.lock().unwrap_or_else(PoisonError::into_inner);
                    let rows = line["rows"].as_array().or(line["upsert"].as_array());
                    for row in rows.into_iter().flatten() {
                        take_quote(&mut board, row);
                    }
                }
                Some("clock") => {
                    let time = line["time"].as_str().unwrap_or("");
                    let clock = time.split_once('T').map_or(time, |(_, t)| t);
                    clock.clone_into(
                        &mut board.lock().unwrap_or_else(PoisonError::into_inner).clock,
                    );
                }
                Some("alerts") => {
                    let alert = &line["alert"];
                    let level = match alert["level"].as_str() {
                        Some("error") => "error",
                        Some("warn") => "warn",
                        _ => "info",
                    };
                    let text = alert["text"].as_str().unwrap_or("").to_owned();
                    board.lock().unwrap_or_else(PoisonError::into_inner).alerts += 1;
                    alerts
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(Alert {
                            level,
                            symbol: "",
                            text,
                        });
                }
                _ => {}
            }
        }
    });
}

/// One quote row into the board. An upsert carries no name, so the one
/// the snapshot gave stays.
fn take_quote(board: &mut market::Board, row: &Value) {
    let number = |key: &str| {
        row[key]
            .as_str()
            .and_then(|n| n.parse().ok())
            .unwrap_or_default()
    };
    let Some(symbol) = row["key"].as_str() else {
        return;
    };
    let entry = board
        .quotes
        .entry(symbol.to_owned())
        .or_insert_with(|| (symbol.to_owned(), 0.0, 0.0));
    if let Some(name) = row["name"].as_str() {
        name.clone_into(&mut entry.0);
    }
    entry.1 = number("last");
    entry.2 = number("change");
}
