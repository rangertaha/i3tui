//! A trading desk on one FDC3 channel: a watchlist, quotes, a depth
//! ladder, candles, an order ticket, news and a ticker tape, with alerts
//! as toasts the notification centre keeps. Pick a symbol in the
//! watchlist, the quotes, the news or the tape and every pane turns to it.
//!
//! The quotes, the book and the candles come from the `market` source in
//! `trading.toml`, a stand-in program that writes Table changes as JSON
//! lines, and each pane names the source in its own section. Orders from
//! the ladder and the ticket go down the `broker` source, a socket, and
//! its fills come back as toasts. The news, the alerts and the clock are
//! simulated here, on a thread of their own.
//!
//! `Alt+1` to `Alt+6` focus a pane, `Tab` goes round them, `Enter` or a
//! click picks a row. On the ladder `b` and `s` buy and sell at the
//! cursor, and in the ticket `Ctrl+s` sends. `Alt+n` opens the
//! notification centre, `Alt+u` the units panel, and `q` or `Ctrl+c`
//! quits, asking first while a script runs.
//!
//! The sources, services, scripts and plug-ins in `trading.toml` run as
//! units: the market, the broker and its exchange start with the desk,
//! and the rest start from the units panel.

mod desk;
// The docs' picture reads the rest: a snapshot of every feed.
#[allow(dead_code, reason = "the docs' picture reads the rest")]
mod market;
mod units;

use std::io::{self, Write};
use std::sync::{Arc, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use i3tui_app::App;
use i3tui_components::{Feed, Notifications, Overlays, RuntimeUi};
use i3tui_fdc3::{Channel, Fdc3};
use i3tui_runtime::Runtime;
use serde_json::{Value, json};

use desk::{Alerts, Shared, Sources};
use market::Market;

/// How often the market moves.
const STEP: Duration = Duration::from_millis(200);

fn main() {
    if let Err(why) = run() {
        eprintln!("trading: {why}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_secs());
    let market = Market::new(seed, chrono::Local::now().naive_local());
    let board: Shared = Arc::default();
    let alerts: Alerts = Arc::default();
    let rt = Runtime::new();
    quotes_to_board(&rt, &board);

    let (news, writer) = io::pipe()?;
    // Left as no rows, a pane is fed by the source its section names.
    let sources = Sources {
        watch: Feed::rows([]),
        quotes: Feed::rows([]),
        tape: Feed::source("market/quotes"),
        ticket: Feed::rows([]),
        depth: Feed::rows([]),
        candles: Feed::rows([]),
        news: Feed::json_lines(news),
        orders: Some("broker".to_owned()),
        board: Arc::clone(&board),
        alerts: Arc::clone(&alerts),
        symbol: "NVDA".to_owned(),
    };
    thread::spawn(move || trade(market, writer, &board, &alerts));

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

/// Keeps the bar's prices up from the market's quotes, on a thread that
/// reads the source as any pane does.
fn quotes_to_board(rt: &Runtime, board: &Shared) {
    rt.register_user("market", "bar");
    let quotes = rt.source("market/quotes").subscribe();
    let board = Arc::clone(board);
    thread::spawn(move || {
        loop {
            let Some(item) = quotes.recv_timeout(Duration::from_secs(1)) else {
                continue;
            };
            let Some(Ok(change)) = quotes.read(item) else {
                continue;
            };
            let rows = change["rows"].as_array().or(change["upsert"].as_array());
            let mut board = board.lock().unwrap_or_else(PoisonError::into_inner);
            for row in rows.into_iter().flatten() {
                let number = |key: &str| {
                    row[key]
                        .as_str()
                        .and_then(|n| n.parse().ok())
                        .unwrap_or_default()
                };
                if let Some(symbol) = row["symbol"].as_str() {
                    let name = row["name"].as_str().unwrap_or(symbol).to_owned();
                    board
                        .quotes
                        .insert(symbol.to_owned(), (name, number("last"), number("change")));
                }
            }
        }
    });
}

/// Runs the news, the alerts and the clock until the app goes and the
/// news pipe closes.
fn trade(
    mut market: Market,
    mut news: io::PipeWriter,
    board: &Shared,
    alerts: &Alerts,
) -> io::Result<()> {
    let mut send = |change: &Value| writeln!(news, "{change}");
    send(&Market::news_schema())?;
    send(&market.news())?;
    let mut last = Instant::now();
    loop {
        thread::sleep(STEP);
        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();
        let moves = market.step(dt);
        if !moves.news.is_empty() {
            send(&json!({"upsert": moves.news}))?;
        }
        if !moves.old_news.is_empty() {
            send(&json!({"remove": moves.old_news}))?;
        }
        {
            let mut board = board.lock().unwrap_or_else(PoisonError::into_inner);
            board.clock = market.now().format("%H:%M:%S").to_string();
            board.alerts += moves.alerts.len();
        }
        alerts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(moves.alerts);
    }
}
