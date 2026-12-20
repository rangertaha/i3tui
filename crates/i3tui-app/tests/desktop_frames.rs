//! How long the Desktop takes to draw a frame, for the baseline in
//! `crates/i3tui-tiles/tests/baselines/desktop-frames.txt`. It's ignored,
//! as times only mean something in a release build on a quiet machine:
//!
//! ```text
//! CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
//!     cargo test --release -p i3tui-app \
//!     --test desktop_frames -- --ignored --nocapture
//! ```
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

#[path = "../examples/desktop/apps.rs"]
#[allow(dead_code, reason = "the live content is the example's")]
mod apps;
#[path = "../examples/desktop/desk.rs"]
#[allow(dead_code, reason = "the waker is the example's")]
mod desk;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use i3tui_kernel::Timing;
use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{Config, Manager};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use apps::Content;
use desk::{Desk, LAYOUT};

/// Frames timed in each run.
const FRAMES: u32 = 300;

/// The screen, the size of the Desktop's picture.
const SIZE: (u16, u16) = (160, 45);

/// The Desktop as its picture shows it: fixed content, the first
/// workspace, a clock that only moves when told.
fn desktop() -> (Manager, Rc<Cell<Duration>>) {
    let now = Rc::new(Cell::new(Duration::ZERO));
    let read = Rc::clone(&now);
    let desk = Desk {
        content: Content::Fixed,
        clock: Rc::new(move || read.get()),
        wake: None,
    };
    let mut manager = Manager::new(Config::default(), Box::new(desk));
    for line in LAYOUT {
        if let Err(why) = manager.run(line) {
            panic!("`{line}`: {why}");
        }
    }
    manager.set_clock("14:32".to_owned());
    (manager, now)
}

/// Adds one duration to `timing`.
fn record(timing: &mut Timing, len: Duration) {
    timing.min = if timing.count == 0 {
        len
    } else {
        timing.min.min(len)
    };
    timing.max = timing.max.max(len);
    timing.total += len;
    timing.count += 1;
}

/// Times `frames` frames of `manager`. `between` runs before each and
/// gives the screen's width and height.
fn time(
    manager: &mut Manager,
    frames: u32,
    mut between: impl FnMut(&mut Manager, u32) -> (u16, u16),
) -> Timing {
    let mut timing = Timing::default();
    for n in 0..frames {
        let (width, height) = between(manager, n);
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        let started = Instant::now();
        let _ = manager.render(area, &mut buf);
        record(&mut timing, started.elapsed());
    }
    timing
}

fn line(name: &str, timing: Timing) -> String {
    format!(
        "{name:<10} mean {:>8.1?}  min {:>8.1?}  max {:>8.1?}  ({} frames)",
        timing.mean(),
        timing.min,
        timing.max,
        timing.count
    )
}

#[test]
#[ignore = "times mean something only in release, see the top of the file"]
fn desktop_frame_times() {
    let (mut m, now) = desktop();
    // The first frame mounts every pane's tree.
    let first = time(&mut m, 1, |_, _| SIZE);
    let steady = time(&mut m, FRAMES, |_, _| SIZE);
    let ticking = time(&mut m, FRAMES, |_, n| {
        now.set(Duration::from_secs(u64::from(n)));
        SIZE
    });
    let focus = time(&mut m, FRAMES, |m, n| {
        let _ = m.press(if n % 2 == 0 {
            "$mod+Left"
        } else {
            "$mod+Right"
        });
        SIZE
    });
    let resized = time(&mut m, FRAMES, |_, n| {
        (if n % 2 == 0 { 120 } else { 160 }, 45)
    });
    let workspace = time(&mut m, FRAMES, |m, n| {
        let _ = m.run(&format!("workspace {}", n % 3 + 1));
        SIZE
    });
    for (name, timing) in [
        ("first", first),
        ("steady", steady),
        ("ticking", ticking),
        ("focus", focus),
        ("resized", resized),
        ("workspace", workspace),
    ] {
        println!("{}", line(name, timing));
    }
}
