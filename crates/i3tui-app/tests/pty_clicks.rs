//! A click as a terminal sends it: SGR mouse bytes written to the app
//! through a pty, read by crossterm and the runner's own reader, and the
//! screen it draws read back. The test runs itself in the pty, as the
//! `app` test with `I3TUI_PTY_CHILD` set.
#![cfg(unix)]
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use i3tui_app::App;
use i3tui_components::{Border, Card, List, ListItem, RuntimeUi};
use i3tui_kernel::{Cx, Element, Text, component};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

/// Set in the child, which then runs the app.
const CHILD: &str = "I3TUI_PTY_CHILD";

/// How long the screen gets to show what's waited for.
const PATIENCE: Duration = Duration::from_secs(30);

fn page(cx: &mut Cx, _: &()) -> Element {
    let picked = cx.use_state(String::new);
    let on = picked;
    let list = List::new(["Apple", "Banana", "Cherry", "Damson"].map(ListItem::new))
        .border(Border::None)
        .on_select(move |key| on.set(format!("row {key}")));
    let card = Card::new()
        .title("Fruit")
        .child(list)
        .child(Text::new(format!("picked {}", picked.get())));
    // The quit dialog, closed, is over it in a stack of its own.
    card.into()
}

/// The app the pty runs. It does nothing outside the pty.
#[test]
fn app() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let ran = App::builder()
        .module(RuntimeUi)
        .root(component(page, ()))
        .run();
    assert!(ran.is_ok(), "{ran:?}");
}

#[test]
fn a_click_s_bytes_through_a_pty_pick_a_row() {
    let pty = native_pty_system();
    let size = PtySize {
        rows: 12,
        cols: 60,
        pixel_width: 0,
        pixel_height: 0,
    };
    let pair = match pty.openpty(size) {
        Ok(pair) => pair,
        Err(why) => panic!("a pty: {why}"),
    };
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(why) => panic!("this test's binary: {why}"),
    };
    let mut command = CommandBuilder::new(exe);
    command.args(["--exact", "app", "--nocapture", "--test-threads=1"]);
    command.env(CHILD, "1");
    command.env("TERM", "xterm-256color");
    let mut child = match pair.slave.spawn_command(command) {
        Ok(child) => child,
        Err(why) => panic!("the app starts: {why}"),
    };
    drop(pair.slave);
    let (Ok(mut reader), Ok(writer)) = (pair.master.try_clone_reader(), pair.master.take_writer())
    else {
        panic!("the pty's two ends");
    };
    let writer = Arc::new(Mutex::new(writer));
    let (Some(rows), Some(cols)) = (NonZeroU16::new(size.rows), NonZeroU16::new(size.cols)) else {
        unreachable!("the size is set above");
    };
    let screen = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 0)));
    let (shown, answer) = (Arc::clone(&screen), Arc::clone(&writer));
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n) = reader.read(&mut chunk) {
            if n == 0 {
                break;
            }
            let bytes = &chunk[..n];
            // crossterm asks what the terminal is before it reads keys.
            // A terminal answers, so this one does.
            if bytes.windows(3).any(|w| w == b"\x1b[c") {
                let mut to = answer.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = to.write_all(b"\x1b[?62c");
            }
            shown
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .process(bytes);
        }
    });
    let text = || {
        screen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .screen()
            .contents()
    };
    let mut wait_for = |what: &str| {
        let deadline = Instant::now() + PATIENCE;
        while !text().contains(what) {
            if Instant::now() > deadline {
                let _ = child.kill();
                panic!("the screen never showed {what:?}:\n{}", text());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let send = |bytes: &[u8]| {
        let mut to = writer.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(to.write_all(bytes).is_ok(), "written to the pty");
    };
    wait_for("Cherry");
    // Cherry is the third row under the card's top line: 1-based column
    // 5, row 4. A press, then a release.
    send(b"\x1b[<0;5;4M\x1b[<0;5;4m");
    wait_for("▌Cherry");
    wait_for("picked row");
    // Ctrl+C, which the runner's quit takes when nothing else does.
    send(b"\x03");
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("the app never quit:\n{}", text());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
