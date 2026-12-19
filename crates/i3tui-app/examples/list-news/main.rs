//! A news feed in a List, the List page's example. A thread writes JSON
//! lines as a news source would: the schema, a snapshot, then a new
//! article or a sentiment change every second or so. Every 15 s it sends
//! a burst of 500 changes to one article, which the List takes as one
//! change a frame. Past 40 articles the oldest goes.
//!
//! `j` / `k` move, `Enter` or a click opens a row's fields, `a` or a
//! right-click its actions, `/` searches, `s` sorts, `m` the menu.
//! `Ctrl+c` quits.
//!
//! The List runs in the kernel on its own here, with the smallest
//! runner it needs: the terminal's keys and mouse turned into the
//! kernel's events, the right button kept so a right-click opens the
//! actions.

mod news;

use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use i3tui_components::{Feed, Layers, List};
use i3tui_kernel::{
    Children, Draw, DrawCx, Element, Event, Kernel, KeyCode, KeyEvent, Layout, Limits, Mods,
    MouseButton, MouseEvent, MouseKind, Size, Stack, Text, Viewport, leaf,
};
use i3tui_theme::{Role, Theme};
use ratatui::DefaultTerminal;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    self as term, DisableMouseCapture, EnableMouseCapture, KeyEventKind, KeyModifiers,
    MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;
use ratatui::style::Style;
use serde_json::{Value, json};

/// The most articles kept before the oldest is removed.
const MOST: usize = 40;

fn main() {
    if let Err(why) = run() {
        eprintln!("list-news: {why}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let (reader, writer) = io::pipe()?;
    thread::spawn(move || write_news(writer));
    let said = Arc::new(Mutex::new(String::from("nothing yet")));
    let muted = Style::new().fg(Theme::default().colour(Role::Muted));
    let list = List::feed(Feed::json_lines(reader)).events_to(Events {
        said: Arc::clone(&said),
        line: Vec::new(),
    });
    let page = Stack::new()
        .child(
            Text::new(
                " j k move · Enter fields · a actions · / search · s sort · m menu · Ctrl+c quits",
            )
            .style(muted),
        )
        .child(leaf(Said(said)))
        .child(list);
    let root = Layers::new(Element::from(page).layout(Page));

    let mut terminal = ratatui::init();
    // ratatui's hook puts the terminal back on a panic, but leaves the
    // mouse reporting on.
    let restore = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        restore(info);
    }));
    let mouse = execute!(io::stdout(), EnableMouseCapture);
    let ran = mouse.and_then(|()| drive(&mut terminal, root.into()));
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    ran
}

/// Draws `root` and hands it the terminal's events until `Ctrl+c`.
fn drive(terminal: &mut DefaultTerminal, root: Element) -> io::Result<()> {
    let started = Instant::now();
    let mut kernel = Kernel::new();
    let size = terminal.size()?;
    let view = kernel.add_view(
        root,
        Viewport {
            width: size.width,
            height: size.height,
        },
    );
    // An empty List takes no focus, so the snapshot gets 200 ms to land
    // first. Then the List is focused, and its header shows from the start.
    for _ in 0..20 {
        kernel.advance(started.elapsed());
        terminal.draw(|frame| kernel.frame(view, frame.buffer_mut()))?;
        thread::sleep(Duration::from_millis(10));
    }
    kernel.event(view, Event::Key(KeyEvent::new(KeyCode::Tab, Mods::NONE)));
    let mut stale = true;
    loop {
        kernel.advance(started.elapsed());
        if stale || kernel.needs_frame() {
            terminal.draw(|frame| kernel.frame(view, frame.buffer_mut()))?;
            stale = false;
        }
        // A frame each 16 ms while something moves, else at the next tick.
        let wait = if kernel.needs_frame() {
            Duration::from_millis(16)
        } else {
            kernel
                .next_deadline()
                .map_or(Duration::from_millis(100), |due| {
                    due.saturating_sub(started.elapsed())
                        .clamp(Duration::from_millis(1), Duration::from_millis(100))
                })
        };
        if !term::poll(wait)? {
            continue;
        }
        match term::read()? {
            term::Event::Key(key) if key.kind != KeyEventKind::Release => {
                if key.code == term::KeyCode::Char('c')
                    && key.modifiers.contains(KeyModifiers::CONTROL)
                {
                    return Ok(());
                }
                if let Some(code) = key_code(key.code) {
                    let key = KeyEvent::new(code, mods(key.modifiers));
                    kernel.event(view, Event::Key(key));
                }
            }
            term::Event::Mouse(mouse) => {
                if let Some(mouse) = mouse_event(mouse) {
                    kernel.event(view, Event::Mouse(mouse));
                }
            }
            term::Event::Resize(width, height) => {
                kernel.resize(view, Viewport { width, height });
                stale = true;
            }
            _ => {}
        }
    }
}

fn key_code(code: term::KeyCode) -> Option<KeyCode> {
    Some(match code {
        term::KeyCode::Char(c) => KeyCode::Char(c),
        term::KeyCode::Enter => KeyCode::Enter,
        term::KeyCode::Esc => KeyCode::Esc,
        term::KeyCode::Tab => KeyCode::Tab,
        term::KeyCode::BackTab => KeyCode::BackTab,
        term::KeyCode::Backspace => KeyCode::Backspace,
        term::KeyCode::Delete => KeyCode::Delete,
        term::KeyCode::Up => KeyCode::Up,
        term::KeyCode::Down => KeyCode::Down,
        term::KeyCode::Left => KeyCode::Left,
        term::KeyCode::Right => KeyCode::Right,
        term::KeyCode::Home => KeyCode::Home,
        term::KeyCode::End => KeyCode::End,
        term::KeyCode::PageUp => KeyCode::PageUp,
        term::KeyCode::PageDown => KeyCode::PageDown,
        term::KeyCode::F(n) => KeyCode::F(n),
        _ => return None,
    })
}

fn mods(held: KeyModifiers) -> Mods {
    let mut mods = Mods::NONE;
    for (from, to) in [
        (KeyModifiers::SHIFT, Mods::SHIFT),
        (KeyModifiers::CONTROL, Mods::CTRL),
        (KeyModifiers::ALT, Mods::ALT),
        (KeyModifiers::SUPER, Mods::SUPER),
    ] {
        if held.contains(from) {
            mods |= to;
        }
    }
    mods
}

/// The terminal's mouse event as the kernel's, with its button.
fn mouse_event(mouse: term::MouseEvent) -> Option<MouseEvent> {
    let button = |b: term::MouseButton| match b {
        term::MouseButton::Left => MouseButton::Left,
        term::MouseButton::Right => MouseButton::Right,
        term::MouseButton::Middle => MouseButton::Middle,
    };
    let (kind, b) = match mouse.kind {
        MouseEventKind::Down(b) => (MouseKind::Down, button(b)),
        MouseEventKind::Up(b) => (MouseKind::Up, button(b)),
        MouseEventKind::Drag(b) => (MouseKind::Drag, button(b)),
        MouseEventKind::Moved => (MouseKind::Move, MouseButton::Left),
        MouseEventKind::ScrollDown => (MouseKind::ScrollDown, MouseButton::Left),
        MouseEventKind::ScrollUp => (MouseKind::ScrollUp, MouseButton::Left),
        _ => return None,
    };
    let mut event = MouseEvent::new(kind, mouse.column, mouse.row).with_button(b);
    event.mods = mods(mouse.modifiers);
    Some(event)
}

/// A line each for all children but the last, which takes the rest.
struct Page;

impl Layout for Page {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let lines = children.len().saturating_sub(1);
        for (_, y) in (0..lines).zip(area.y..) {
            out.push(Rect::new(area.x, y, area.width, 1));
        }
        let top = u16::try_from(lines).unwrap_or(u16::MAX);
        out.push(Rect::new(
            area.x,
            area.y.saturating_add(top),
            area.width,
            area.height.saturating_sub(top),
        ));
    }
}

/// The List's last event, as it wrote it.
#[derive(Clone)]
struct Said(Arc<Mutex<String>>);

impl PartialEq for Said {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Draw for Said {
    fn draw(&self, area: Rect, buf: &mut Buffer, _: &DrawCx) {
        let said = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let style = Style::new().fg(Theme::default().colour(Role::Muted));
        let text = format!(" events → {said}");
        buf.set_stringn(area.x, area.y, text, usize::from(area.width), style);
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 1,
        })
    }
}

/// Where the List writes its events: each line is kept for [`Said`], and
/// the two actions a host does are done here.
struct Events {
    said: Arc<Mutex<String>>,
    line: Vec<u8>,
}

impl Write for Events {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for &b in bytes {
            if b != b'\n' {
                self.line.push(b);
                continue;
            }
            let line = String::from_utf8_lossy(&self.line).into_owned();
            self.line.clear();
            host(&line);
            *self.said.lock().unwrap_or_else(PoisonError::into_inner) = line;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What the host does for an event: `b` on a url opens it, `y` copies.
/// A component can reach neither the browser nor the clipboard.
fn host(line: &str) {
    let Ok(event) = serde_json::from_str::<Value>(line) else {
        return;
    };
    if event["event"] != "field_action" {
        return;
    }
    match event["action"].as_str() {
        Some("b") if event["path"] == json!(["url"]) => {
            if let Some(url) = event["value"].as_str()
                && i3tui_app::browsable(url).is_ok()
            {
                let _ = open::that_detached(url);
            }
        }
        Some("y") => {
            let tmux = std::env::var_os("TMUX").is_some();
            if let Some(text) = event["values"]["text"].as_str()
                && let Ok(sequence) = i3tui_app::clipboard_sequence(text, tmux)
            {
                let mut out = io::stdout();
                let _ = out
                    .write_all(sequence.as_bytes())
                    .and_then(|()| out.flush());
            }
        }
        _ => {}
    }
}

/// A small random number source, enough to pick what changes next.
struct Dice(u64);

impl Dice {
    fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos());
        // The low bits of the time, never 0, which xorshift can't leave.
        #[allow(clippy::cast_possible_truncation)]
        Self(seed as u64 | 1)
    }

    /// The next number, from 0 to 1.
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        #[allow(clippy::cast_precision_loss)]
        let n = (self.0 >> 11) as f64 / (1u64 << 53) as f64;
        n
    }

    /// One of `0..n`.
    fn pick(&mut self, n: usize) -> usize {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let at = (self.roll() * n as f64) as usize;
        at.min(n.saturating_sub(1))
    }
}

/// The time `seconds` after 09:30, on the snapshot's day.
fn time_at(seconds: u64) -> String {
    let all = 9 * 3600 + 30 * 60 + seconds;
    let (h, m, s) = ((all / 3600) % 24, (all / 60) % 60, all % 60);
    format!("2026-12-19T{h:02}:{m:02}:{s:02}Z")
}

/// Writes the news as JSON lines until the List stops reading.
fn write_news(mut out: impl Write) -> io::Result<()> {
    let started = Instant::now();
    let mut dice = Dice::new();
    for line in [news::schema(), news::snapshot(), news::alert()] {
        writeln!(out, "{line}")?;
    }
    // Keys and sentiments, oldest first.
    let mut kept: VecDeque<(String, f64)> = [
        ("n6", 0.54),
        ("n5", -0.22),
        ("n2", -0.71),
        ("n1", 0.62),
        ("n3", 0.83),
        ("n4", -0.88),
    ]
    .into_iter()
    .map(|(key, s)| (key.to_owned(), s))
    .collect();
    let mut next = 7;
    let mut last_burst = Instant::now();
    loop {
        let wait = 600.0 + dice.roll() * 800.0;
        thread::sleep(Duration::from_secs_f64(wait / 1000.0));
        if last_burst.elapsed() >= Duration::from_secs(15) {
            last_burst = Instant::now();
            let mut at = dice.pick(kept.len());
            // The carmaker keeps its alert and its sentiment.
            if kept[at].0 == "n4" {
                at = (at + 1) % kept.len();
            }
            let key = kept[at].0.clone();
            for n in 0..500 {
                let s = (f64::from(n % 100) / 50.0 - 1.0).clamp(-1.0, 1.0);
                writeln!(out, "{}", json!({"upsert": [{"key": key, "sentiment": s}]}))?;
            }
            kept[at].1 = 0.98;
            writeln!(
                out,
                "{}",
                json!({"upsert": [{"key": key, "sentiment": 0.98}]})
            )?;
            continue;
        }
        if dice.roll() < 0.6 {
            let (headline, source, sentiment, symbols) = news::FRESH[next % news::FRESH.len()];
            let author = news::DESKS[next % news::DESKS.len()];
            let key = format!("n{next}");
            let url = format!("https://{}.com/{key}", source.to_lowercase());
            let time = time_at(started.elapsed().as_secs());
            let row = news::article(
                &key, headline, source, &time, sentiment, symbols, author, "Just in.", &url,
            );
            writeln!(out, "{}", json!({"upsert": [row]}))?;
            kept.push_back((key, sentiment));
            next += 1;
            if kept.len() > MOST
                && let Some((gone, _)) = kept.pop_front()
            {
                writeln!(out, "{}", json!({"remove": [gone]}))?;
            }
        } else {
            let at = dice.pick(kept.len());
            let (key, sentiment) = &mut kept[at];
            // The carmaker keeps its alert and its sentiment.
            if key == "n4" {
                continue;
            }
            let moved = (*sentiment + (dice.roll() - 0.5) * 0.3).clamp(-1.0, 1.0);
            *sentiment = (moved * 100.0).round() / 100.0;
            let line = json!({"upsert": [{"key": key, "sentiment": *sentiment}]});
            writeln!(out, "{line}")?;
        }
    }
}
