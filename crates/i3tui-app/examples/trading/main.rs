//! A trading desk on one FDC3 channel: a watchlist, quotes, a depth
//! ladder, candles, an order ticket, news and a ticker tape, with alerts
//! as toasts the notification centre keeps. Pick a symbol in the
//! watchlist, the quotes, the news or the tape and every pane turns to it.
//!
//! The market is simulated here. A thread walks twelve prices and writes
//! Table changes as JSON lines, a schema, a snapshot, then upserts, one
//! pipe for each component that reads them. Orders go nowhere: the ladder
//! and the ticket only say what they'd have sent.
//!
//! `Alt+1` to `Alt+6` focus a pane, `Tab` goes round them, `Enter` or a
//! click picks a row. On the ladder `b` and `s` buy and sell at the
//! cursor, and in the ticket `Ctrl+s` sends. `Alt+n` opens the
//! notification centre, `Alt+u` the units panel, and `q` or `Ctrl+c`
//! quits, asking first while a script runs.
//!
//! The services, scripts and plug-ins in `trading.toml` run as units: a
//! stand-in market starts with the desk, and the rest start from the
//! units panel.

mod desk;
mod market;
mod units;

use std::io::{self, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use i3tui_app::App;
use i3tui_components::{Feed, Notifications, Overlays, RuntimeUi};
use i3tui_fdc3::{Channel, Fdc3};
use serde_json::{Value, json};

use desk::{Alerts, Shared, Sources};
use market::{Board, Market};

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
    let board: Shared = Arc::new(Mutex::new(Board::of(&market)));
    let alerts: Alerts = Arc::default();

    let mut pipes = Pipes::default();
    let sources = Sources {
        watch: pipes.feed(Line::Watch)?,
        quotes: pipes.feed(Line::Quotes)?,
        tape: pipes.feed(Line::Quotes)?,
        ticket: pipes.feed(Line::Quotes)?,
        depth: pipes.feed(Line::Depth)?,
        news: pipes.feed(Line::News)?,
        board: Arc::clone(&board),
        alerts: Arc::clone(&alerts),
        symbol: "NVDA".to_owned(),
    };
    thread::spawn(move || trade(market, &mut pipes, &board, &alerts));

    App::builder()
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

/// What a pipe carries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    /// Quotes, with the watchlist's schema.
    Watch,
    /// Quotes, with the Table's schema.
    Quotes,
    /// Every stock's book.
    Depth,
    /// Headlines.
    News,
}

/// The pipes the market writes to, each a component's feed.
#[derive(Default)]
struct Pipes(Vec<(Line, io::PipeWriter)>);

impl Pipes {
    /// A new pipe carrying `line`, and the feed reading it.
    fn feed(&mut self, line: Line) -> io::Result<Feed> {
        let (reader, writer) = io::pipe()?;
        self.0.push((line, writer));
        Ok(Feed::json_lines(reader))
    }

    /// Writes `change` to every pipe carrying `line`. Quotes go to the
    /// watchlist's pipe too.
    fn send(&mut self, line: Line, change: &Value) -> io::Result<()> {
        let text = format!("{change}\n");
        for (carries, pipe) in &mut self.0 {
            if *carries == line || (line == Line::Quotes && *carries == Line::Watch) {
                pipe.write_all(text.as_bytes())?;
            }
        }
        Ok(())
    }

    /// Writes `change` to the pipes carrying `line` only, not the
    /// watchlist's: a schema each reads its own of.
    fn send_only(&mut self, line: Line, change: &Value) -> io::Result<()> {
        let text = format!("{change}\n");
        for (carries, pipe) in &mut self.0 {
            if *carries == line {
                pipe.write_all(text.as_bytes())?;
            }
        }
        Ok(())
    }
}

/// Runs the market until the app goes and its pipes close.
fn trade(mut market: Market, pipes: &mut Pipes, board: &Shared, alerts: &Alerts) -> io::Result<()> {
    pipes.send_only(Line::Watch, &Market::watch_schema())?;
    pipes.send_only(Line::Quotes, &Market::quote_schema())?;
    pipes.send(Line::Quotes, &market.quotes())?;
    pipes.send(Line::Depth, &Market::depth_schema())?;
    pipes.send(Line::Depth, &market.depth())?;
    pipes.send(Line::News, &Market::news_schema())?;
    pipes.send(Line::News, &market.news())?;
    let mut last = Instant::now();
    loop {
        thread::sleep(STEP);
        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();
        let moves = market.step(dt);
        if !moves.quotes.is_empty() {
            pipes.send(Line::Quotes, &json!({"upsert": moves.quotes}))?;
        }
        if !moves.depth.is_empty() {
            pipes.send(Line::Depth, &json!({"upsert": moves.depth}))?;
        }
        if !moves.gone.is_empty() {
            pipes.send(Line::Depth, &json!({"remove": moves.gone}))?;
        }
        if !moves.news.is_empty() {
            pipes.send(Line::News, &json!({"upsert": moves.news}))?;
        }
        if !moves.old_news.is_empty() {
            pipes.send(Line::News, &json!({"remove": moves.old_news}))?;
        }
        {
            let mut board = board.lock().unwrap_or_else(PoisonError::into_inner);
            board.update(&market);
            board.alerts += moves.alerts.len();
        }
        alerts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(moves.alerts);
    }
}
