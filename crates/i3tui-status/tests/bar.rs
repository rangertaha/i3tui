//! The bar end to end from the library: a config read, its blocks
//! built, the JSON stream read as i3bar reads it, and a click sent in
//! as i3bar sends it.
#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "tests write as they like")]

use std::io::{self, BufReader, Write};
use std::os::unix::fs::PermissionsExt as _;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use i3tui_status::blocks::{Env, Sys, build};
use i3tui_status::config::Config;
use i3tui_status::engine::Engine;
use i3tui_status::protocol::{Header, read_clicks};
use i3tui_theme::Theme;
use serde_json::Value;

/// Hands each line written to a channel.
struct Lines {
    tx: mpsc::Sender<String>,
    partial: Vec<u8>,
}

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.partial.extend_from_slice(bytes);
        while let Some(at) = self.partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=at).collect();
            self.tx
                .send(String::from_utf8_lossy(&line).trim_end().to_owned())
                .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn next(rx: &mpsc::Receiver<String>) -> String {
    rx.recv_timeout(Duration::from_secs(10)).unwrap()
}

/// The next status line whose block `name` says `text`.
fn until_block(rx: &mpsc::Receiver<String>, name: &str, text: &str) -> Value {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        let Ok(line) = rx.recv_timeout(Duration::from_millis(200)) else {
            continue;
        };
        // Each line after the first starts with a comma.
        let line: Value = serde_json::from_str(line.trim_start_matches(',')).unwrap();
        let found = line
            .as_array()
            .unwrap()
            .iter()
            .any(|block| block["name"] == name && block["full_text"].as_str() == Some(text));
        if found {
            return line;
        }
    }
    panic!("no line with {name} saying {text:?}");
}

#[test]
fn the_bar_writes_i3bar_s_stream_and_takes_its_clicks() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("button");
    std::fs::write(&script, "#!/bin/sh\necho \"pressed ${BUTTON:-none}\"\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/laptop");
    let config = Config::read(&format!(
        r#"
        theme = "amber"
        [[block]]
        kind = "script"
        name = "button"
        command = [{script:?}]
        [[block]]
        kind = "battery"
        [[block]]
        kind = "load"
        format = "{{one}}"
        "#,
    ))
    .unwrap();
    let env = Env {
        sys: Sys::at(fixtures),
        runtime: i3tui_runtime::Runtime::new(),
    };
    let engine = Engine::new(build(&config.blocks, &env).unwrap());
    let handle = engine.handle();
    let (tx, rx) = mpsc::channel();
    let theme = Theme::named("amber").unwrap();
    let running = std::thread::spawn(move || {
        i3tui_status::bar(
            engine,
            theme,
            Lines {
                tx,
                partial: Vec::new(),
            },
        )
    });

    let header = Header::read(&next(&rx)).unwrap();
    assert_eq!(header, Header::OURS);
    assert_eq!(next(&rx), "[");
    let line = until_block(&rx, "button", "pressed none");
    let blocks = line.as_array().unwrap();
    let names: Vec<&str> = blocks.iter().map(|b| b["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["button", "battery", "load"]);
    assert_eq!(blocks[1]["full_text"], "BAT 15% 1:30");
    // Low and discharging: the theme's warning colour.
    assert!(blocks[1]["color"].as_str().unwrap().starts_with('#'));
    assert_eq!(blocks[2]["full_text"], "0.52");
    assert!(blocks[2].get("color").is_none());

    // i3bar's clicks: the opening bracket, then a line each.
    let clicks = "[\n{\"name\":\"button\",\"button\":3,\"x\":5,\"y\":6}\n,{\"name\":\"nothing\",\"button\":1}\n";
    read_clicks(BufReader::new(clicks.as_bytes()), &handle);
    until_block(&rx, "button", "pressed 3");

    handle.end();
    assert!(running.join().unwrap().is_ok());
}
