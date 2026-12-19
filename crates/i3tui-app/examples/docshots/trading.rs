//! The trading example's desk as `docs/img/shots/app-trading.svg`: the
//! example's own screen, fed by its own market from a fixed seed, at a
//! fixed time, with the clock stood still. So it comes out the same each
//! run, and changes only when the desk or the market does.

#[path = "../trading/desk.rs"]
mod desk;
#[path = "../trading/market.rs"]
mod market;

use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use i3tui_components::{Feed, Look, Notifications, Overlays};
use i3tui_fdc3::{Channel, Fdc3};
use i3tui_kernel::{Event, Kernel, KeyCode, KeyEvent, Mods, Provider, ViewId, Viewport};
use i3tui_theme::{Role, Theme};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::Color;
use serde_json::{Value, json};

use desk::Sources;
use market::{Alert, Board, Market};

/// The picture's name, and what it shows.
const NAME: &str = "app-trading";
const TITLE: &str = "The trading example: a desk of quotes, depth, candles, news and an order ticket on one FDC3 channel";

/// Its size in cells.
const WIDTH: u16 = 160;
const HEIGHT: u16 = 45;

/// Writes the picture into `root`, unless `wanted` names others only.
pub fn write(root: &Path, wanted: &[String]) {
    if !wanted.is_empty() && !wanted.iter().any(|name| name == NAME) {
        return;
    }
    let path = root.join(format!("{NAME}.svg"));
    match std::fs::write(&path, super::bare_svg(&draw(), TITLE, true)) {
        Ok(()) => println!("docs/img/shots/{NAME}.svg"),
        Err(why) => eprintln!("{}: {why}", path.display()),
    }
}

/// The desk five minutes into a session from 14:30, on Nvidia. The
/// market's last step lands after its snapshot, so the prices it moved
/// flash. A buy on the ladder is held as a dry run, and an alert is up.
fn draw() -> Buffer {
    let fed = fed();
    let theme = Theme::default();
    let mut kernel = Kernel::new();
    kernel.set_clock(Arc::new(|| Duration::ZERO));
    for added in [
        kernel.module(Fdc3::default().channel(Channel::Red)),
        kernel.module(Overlays),
        kernel.module(Notifications::new()),
    ] {
        if let Err(why) = added {
            eprintln!("{NAME}: {why}");
        }
    }
    // Still, so the tape shows its first screenful.
    let look = Look {
        plain: false,
        still: true,
    };
    let desk = desk::desk(fed.sources);
    let root = Provider::new(theme.clone()).child(Provider::new(look).child(desk));
    let view = kernel.add_view(
        root.into(),
        Viewport {
            width: WIDTH,
            height: HEIGHT,
        },
    );
    let mut buffer = Buffer::empty(Rect::new(0, 0, WIDTH, HEIGHT));
    frame_until(&mut kernel, view, &mut buffer, |text| {
        text.contains("Oracle") && text.contains(&fed.newest)
    });
    // The quotes take the focus once they have rows, asking each 20 ms.
    for n in 1..=10 {
        kernel.advance(Duration::from_millis(20 * n));
        kernel.frame(view, &mut buffer);
    }
    for go in fed.gates {
        let _ = go.send(());
    }
    frame_until(&mut kernel, view, &mut buffer, |text| {
        text.contains('▲') || text.contains('▼')
    });
    alt(&mut kernel, view, &mut buffer, '4');
    press(&mut kernel, view, &mut buffer, KeyCode::Char('b'));
    alt(&mut kernel, view, &mut buffer, '2');
    for _ in 0..20 {
        if !kernel.needs_frame() {
            break;
        }
        kernel.frame(view, &mut buffer);
    }
    let mut buffer = Buffer::empty(Rect::new(0, 0, WIDTH, HEIGHT));
    kernel.frame(view, &mut buffer);
    let (ground, text) = (ground(&theme), theme.colour(Role::Text));
    for cell in &mut buffer.content {
        if cell.bg == Color::Reset {
            cell.bg = ground;
        }
        if cell.fg == Color::Reset {
            cell.fg = text;
        }
    }
    buffer
}

/// The desk's feeds, the gates that let each one's last step through,
/// and the start of the newest headline, to wait for.
struct Fed {
    sources: Sources,
    gates: Vec<mpsc::Sender<()>>,
    newest: String,
}

/// The market from a fixed seed, five minutes on, as the desk's feeds.
fn fed() -> Fed {
    let started = chrono::NaiveDate::from_ymd_opt(2026, 12, 19)
        .and_then(|d| d.and_hms_opt(14, 30, 0))
        .unwrap_or_default();
    let mut market = Market::new(7, started);
    let mut alerts = 0;
    for _ in 0..1199 {
        alerts += market.step(0.25).alerts.len();
    }
    let snapshot = Snapshot {
        watch: lines(&[Market::watch_schema(), market.quotes()]),
        quotes: lines(&[Market::quote_schema(), market.quotes()]),
        depth: lines(&[Market::depth_schema(), market.depth()]),
        news: lines(&[Market::news_schema(), market.news()]),
    };
    // The newest headline, cut to what fits a narrow pane.
    let news = market.news();
    let newest: String = news["rows"]
        .as_array()
        .and_then(|rows| rows.last())
        .and_then(|row| row["headline"].as_str())
        .unwrap_or("")
        .chars()
        .take(12)
        .collect();
    let moves = market.step(0.25);
    let then = Then {
        quotes: lines(&[json!({"upsert": moves.quotes})]),
        depth: lines(&[
            json!({"upsert": moves.depth}),
            json!({"remove": moves.gone}),
        ]),
        news: if moves.news.is_empty() {
            Vec::new()
        } else {
            lines(&[json!({"upsert": moves.news})])
        },
    };
    let mut board = Board::of(&market);
    board.alerts = alerts + 1;
    let alert = Alert {
        level: "warn",
        symbol: "TSLA",
        text: format!(
            "TSLA down {:.2}% on the day",
            market.stock("TSLA").map_or(0.0, |s| -s.change())
        ),
    };

    let mut gates = Vec::new();
    let mut feed = |now: &[u8], then: &[u8]| {
        let (go, wait) = mpsc::channel();
        gates.push(go);
        Feed::json_lines(Later {
            now: Cursor::new(now.to_vec()),
            then: Cursor::new(then.to_vec()),
            wait: Some(wait),
        })
    };
    let sources = Sources {
        watch: feed(&snapshot.watch, &then.quotes),
        quotes: feed(&snapshot.quotes, &then.quotes),
        tape: feed(&snapshot.quotes, &then.quotes),
        ticket: feed(&snapshot.quotes, &then.quotes),
        depth: feed(&snapshot.depth, &then.depth),
        // Rows from code are there on the first frame.
        candles: Feed::rows(market.candle_rows()),
        news: feed(&snapshot.news, &then.news),
        orders: None,
        board: Arc::new(Mutex::new(board)),
        alerts: Arc::new(Mutex::new(vec![alert])),
        symbol: "NVDA".to_owned(),
    };

    Fed {
        sources,
        gates,
        newest,
    }
}

/// What each feed starts with: a schema and a snapshot.
struct Snapshot {
    watch: Vec<u8>,
    quotes: Vec<u8>,
    depth: Vec<u8>,
    news: Vec<u8>,
}

/// What each feed sends once the snapshots are drawn: the last step.
struct Then {
    quotes: Vec<u8>,
    depth: Vec<u8>,
    news: Vec<u8>,
}

/// `values` as JSON lines.
fn lines(values: &[Value]) -> Vec<u8> {
    let mut text = String::new();
    for value in values {
        text.push_str(&value.to_string());
        text.push('\n');
    }
    text.into_bytes()
}

/// A feed that sends its first lines at once and the rest only once
/// told to, so the two land in frames of their own every time.
struct Later {
    now: Cursor<Vec<u8>>,
    then: Cursor<Vec<u8>>,
    wait: Option<mpsc::Receiver<()>>,
}

impl Read for Later {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.now.read(buf)?;
        if read > 0 {
            return Ok(read);
        }
        if let Some(wait) = self.wait.take() {
            let _ = wait.recv();
        }
        self.then.read(buf)
    }
}

/// A key, then a frame.
fn press(kernel: &mut Kernel, view: ViewId, buffer: &mut Buffer, key: KeyCode) {
    kernel.event(view, Event::Key(KeyEvent::new(key, Mods::NONE)));
    kernel.frame(view, buffer);
}

/// `Alt` and `c`, then frames until a pane asking for the focus has it.
fn alt(kernel: &mut Kernel, view: ViewId, buffer: &mut Buffer, c: char) {
    kernel.event(view, Event::Key(KeyEvent::new(KeyCode::Char(c), Mods::ALT)));
    for _ in 0..4 {
        kernel.frame(view, buffer);
    }
}

/// Draws frames until the screen's text is `ready`, for the feeds read
/// on other threads to land.
fn frame_until(
    kernel: &mut Kernel,
    view: ViewId,
    buffer: &mut Buffer,
    ready: impl Fn(&str) -> bool,
) {
    for _ in 0..1_000_000 {
        kernel.frame(view, buffer);
        let text: String = buffer.content.iter().map(Cell::symbol).collect();
        if ready(&text) {
            return;
        }
        std::thread::yield_now();
    }
}

/// The theme's ground, or the docs' dark one when it leaves it to the
/// terminal.
fn ground(theme: &Theme) -> Color {
    match theme.colour(Role::Ground) {
        Color::Reset => Color::Rgb(0x0b, 0x0f, 0x14),
        colour => colour,
    }
}
