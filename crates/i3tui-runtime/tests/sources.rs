//! Sources against real programs and sockets: each address kind, lines
//! in, events out, reconnects, the caps, and what the config says. Tiny
//! `sh -c` lines stand in for feeds here, and only here.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use i3tui_config::Config;
use i3tui_runtime::{
    Address, INBOX_LINES, Incoming, Kind, LONGEST_SOURCE_LINE, Link, Plugin, PluginCx, Program,
    Runtime, Spec, State, Subscription, TRIES_SHOWN, UnitInfo, Unsent,
};
use serde_json::{Value, json};

/// Waits up to five seconds for `f`, and says whether it came true.
fn until(mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    f()
}

/// The next item, waiting up to five seconds.
fn next(sub: &Subscription) -> Option<Incoming> {
    sub.recv_timeout(Duration::from_secs(5))
}

/// The next line read as JSON, skipping what's left out.
fn next_json(sub: &Subscription) -> Option<Value> {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        let item = sub.recv_timeout(Duration::from_millis(100))?;
        if let Some(Ok(value)) = sub.read(item) {
            return Some(value);
        }
    }
    None
}

/// A source running `line` in `sh`, added from code.
fn sh_source(rt: &Runtime, name: &str, line: &str) {
    let spec = Address::Exec(Program::new("sh").args(["-c", line]))
        .spec()
        .unwrap();
    rt.add(name, spec);
}

#[test]
fn an_exec_source_feeds_lines_in_and_takes_events_out() {
    let rt = Runtime::new();
    sh_source(
        &rt,
        "echo",
        r#"echo '{"status":"live"}'; while read -r l; do echo "$l"; done"#,
    );
    let source = rt.source("echo");
    let lines = source.subscribe();
    rt.unit("echo").start();
    assert_eq!(next_json(&lines), Some(json!({"status": "live"})));
    assert!(until(|| source
        .send(&json!({"event": "pick", "row": "NVDA"}))
        .is_ok()));
    assert_eq!(
        next_json(&lines),
        Some(json!({"event": "pick", "row": "NVDA"}))
    );
    assert_eq!(rt.unit("echo").info().unwrap().kind, Kind::Service);
    rt.stop_all();
}

#[test]
fn an_exec_address_is_no_shell_line() {
    let rt = Runtime::new();
    let spec = Address::parse("exec:echo a;b $(id) `id` |x")
        .unwrap()
        .spec()
        .unwrap();
    assert_eq!(spec.program.args, ["a;b", "$(id)", "`id`", "|x"]);
    rt.add("echo", spec);
    let lines = rt.source("echo").subscribe();
    rt.unit("echo").start();
    assert_eq!(
        next(&lines),
        Some(Incoming::Line("a;b $(id) `id` |x".into()))
    );
    rt.stop_all();
}

/// Reads lines from `stream` into `got` on a thread.
fn collect(stream: impl std::io::Read + Send + 'static, got: &Arc<Mutex<Vec<String>>>) {
    let got = Arc::clone(got);
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { return };
            got.lock().unwrap().push(line);
        }
    });
}

#[test]
fn a_tcp_source_reads_lines_takes_events_and_reconnects() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let rt = Runtime::new();
    rt.add_source("feed", &format!("tcp://127.0.0.1:{port}"))
        .unwrap();
    let source = rt.source("feed");
    let lines = source.subscribe();
    rt.launch();

    let (mut conn, _) = listener.accept().unwrap();
    let got = Arc::new(Mutex::new(Vec::new()));
    collect(conn.try_clone().unwrap(), &got);
    writeln!(conn, r#"{{"status":"live"}}"#).unwrap();
    assert_eq!(next_json(&lines), Some(json!({"status": "live"})));
    assert!(until(|| source.link() == Link::Live));
    source.send(&json!({"event": "order", "qty": 100})).unwrap();
    assert!(until(|| got.lock().unwrap().len() == 1));
    assert_eq!(
        serde_json::from_str::<Value>(&got.lock().unwrap()[0]).unwrap(),
        json!({"event": "order", "qty": 100})
    );

    // The other end goes: it says restarting, and connects again.
    conn.shutdown(std::net::Shutdown::Both).unwrap();
    assert!(until(|| source.link() == Link::Restarting));
    let (mut again, _) = listener.accept().unwrap();
    writeln!(again, r#"{{"status":"back"}}"#).unwrap();
    assert_eq!(next_json(&lines), Some(json!({"status": "back"})));
    let info = rt.unit("feed").info().unwrap();
    assert_eq!(info.kind, Kind::Socket);
    assert!(info.restarts >= 1);
    rt.stop_all();
    assert!(!rt.any_running());
}

#[test]
fn a_unix_source_reads_lines_and_takes_events() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("feed.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let rt = Runtime::new();
    rt.add_source("feed", &format!("unix:{}", path.display()))
        .unwrap();
    let source = rt.source("feed");
    let lines = source.subscribe();
    rt.launch();
    let (mut conn, _) = listener.accept().unwrap();
    let got = Arc::new(Mutex::new(Vec::new()));
    collect(conn.try_clone().unwrap(), &got);
    writeln!(conn, r#"{{"upsert":[{{"key":"a"}}]}}"#).unwrap();
    assert_eq!(next_json(&lines), Some(json!({"upsert": [{"key": "a"}]})));
    assert!(until(|| source.send(&json!({"event": "pick"})).is_ok()));
    assert!(until(|| !got.lock().unwrap().is_empty()));
    rt.stop_all();
}

#[test]
fn a_source_with_nothing_there_tries_again_with_backoff() {
    // A port that was free a moment ago, and likely still is.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let rt = Runtime::new();
    rt.add_source("feed", &format!("tcp://127.0.0.1:{port}"))
        .unwrap();
    let source = rt.source("feed");
    let lines = source.subscribe();
    rt.launch();
    let started = Instant::now();
    assert!(until(|| rt.unit("feed").info().unwrap().attempts >= 3));
    // A quarter second, then half a second, at least.
    assert!(started.elapsed() >= Duration::from_millis(700));
    let info = rt.unit("feed").info().unwrap();
    assert!(info.last_exit.unwrap().starts_with("didn't connect"));
    // Sending to it doesn't wait or pile up.
    assert_eq!(
        source.send(&json!({"event": "x"})),
        Err(Unsent::NotConnected)
    );

    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    let (mut conn, _) = listener.accept().unwrap();
    writeln!(conn, r#"{{"status":"up"}}"#).unwrap();
    assert_eq!(next_json(&lines), Some(json!({"status": "up"})));
    assert!(until(|| source.link() == Link::Live));
    rt.stop_all();
}

#[test]
fn a_source_failing_for_long_says_disconnected_and_keeps_trying() {
    let rt = Runtime::new();
    rt.add_source("gone", "exec:/no/such/feed").unwrap();
    let source = rt.source("gone");
    rt.launch();
    assert!(until(
        || rt.unit("gone").info().unwrap().attempts > TRIES_SHOWN
    ));
    assert_eq!(source.link(), Link::Disconnected);
    let info = rt.unit("gone").info().unwrap();
    assert_eq!(info.state, State::Failed);
    assert!(info.retrying, "it goes on trying");
    rt.stop_all();
}

#[test]
fn the_badge_states_follow_the_unit() {
    let info = |state, retrying, attempts| {
        let mut info = UnitInfo::new("feed", Spec::socket());
        info.state = state;
        info.retrying = retrying;
        info.attempts = attempts;
        info.link()
    };
    assert_eq!(info(State::Running, false, 0), Link::Live);
    assert_eq!(info(State::Starting, false, 0), Link::Restarting);
    assert_eq!(info(State::Failed, true, 1), Link::Restarting);
    assert_eq!(info(State::Failed, true, TRIES_SHOWN), Link::Restarting);
    assert_eq!(
        info(State::Failed, true, TRIES_SHOWN + 1),
        Link::Disconnected
    );
    assert_eq!(info(State::Failed, false, 1), Link::Disconnected);
    assert_eq!(info(State::Stopped, false, 0), Link::Disconnected);
    let rt = Runtime::new();
    assert_eq!(rt.source("nothing").link(), Link::Disconnected);
}

#[test]
fn a_line_past_the_cap_is_skipped_and_the_next_still_comes() {
    let rt = Runtime::new();
    let long = LONGEST_SOURCE_LINE + 100;
    sh_source(
        &rt,
        "big",
        &format!("head -c {long} /dev/zero | tr '\\000' a; echo; echo '{{\"ok\":1}}'; sleep 5"),
    );
    let lines = rt.source("big").subscribe();
    rt.unit("big").start();
    match next(&lines) {
        Some(Incoming::Skipped(why)) => assert!(why.contains("longer than"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(next_json(&lines), Some(json!({"ok": 1})));
    // The log keeps a line cut short, not the whole of it.
    assert!(
        rt.unit("big")
            .logs()
            .iter()
            .all(|line| line.text.len() < 1000)
    );
    rt.stop_all();
}

#[test]
fn a_flood_is_bounded_and_says_what_it_dropped() {
    let rt = Runtime::new();
    sh_source(&rt, "flood", r#"yes '{"upsert":[{"key":"a","n":1}]}'"#);
    let lines = rt.source("flood").subscribe();
    rt.unit("flood").start();
    assert!(until(|| lines.waiting() == INBOX_LINES));
    std::thread::sleep(Duration::from_millis(200));
    assert!(lines.waiting() <= INBOX_LINES);
    match next(&lines) {
        Some(Incoming::Skipped(why)) => assert!(why.contains("dropped"), "{why}"),
        other => panic!("{other:?}"),
    }
    rt.stop_all();
}

#[test]
fn events_out_are_bounded_too() {
    let rt = Runtime::new();
    // It never reads its input, so events wait and the pipe fills.
    sh_source(&rt, "deaf", "sleep 5");
    let source = rt.source("deaf");
    rt.unit("deaf").start();
    assert!(until(|| source.link() == Link::Live));
    let big = json!({"pad": "x".repeat(10_000)});
    let refused = (0..10_000).find_map(|_| source.send(&big).err());
    assert_eq!(refused, Some(Unsent::Full));
    rt.stop_all();
}

/// A `rust:` source: says hello as it loads, and answers each event.
struct Echo;

impl Plugin for Echo {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        cx.emit(&json!({"status": "hello"}));
        let cx = cx.clone();
        std::thread::spawn(move || {
            for _ in 0..500 {
                if let Some(event) = cx.next_event(Duration::from_millis(10)) {
                    cx.emit(&json!({"echo": event}));
                }
            }
        });
        Ok(())
    }
}

#[test]
fn a_rust_source_is_a_plugin_that_emits_and_reads_events() {
    let rt = Runtime::new();
    rt.add_source("echo", "rust:echo").unwrap();
    rt.plugin("echo", Echo);
    let source = rt.source("echo");
    let lines = source.subscribe();
    rt.launch();
    assert_eq!(next_json(&lines), Some(json!({"status": "hello"})));
    assert_eq!(source.link(), Link::Live);
    source.send(&json!({"n": 1})).unwrap();
    assert_eq!(next_json(&lines), Some(json!({"echo": {"n": 1}})));
    rt.stop_all();
    assert_eq!(source.send(&json!({"n": 2})), Err(Unsent::NotConnected));
}

#[test]
fn a_topic_goes_out_with_the_event_and_picks_lines_in() {
    let rt = Runtime::new();
    sh_source(
        &rt,
        "m",
        r#"echo '{"topic":"a","n":1}'; echo '{"topic":"b","n":2}'; while read -r l; do echo "$l"; done"#,
    );
    let b = rt.source("m/b");
    let lines = b.subscribe();
    rt.unit("m").start();
    assert_eq!(next_json(&lines), Some(json!({"n": 2})));
    assert!(until(|| b.send(&json!({"event": "x"})).is_ok()));
    // Sent with its topic, it comes back on it.
    assert_eq!(next_json(&lines), Some(json!({"event": "x"})));
    rt.stop_all();
}

#[test]
fn sources_read_from_the_config_and_rune_is_an_issue() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("app.toml");
    std::fs::write(
        &file,
        r#"
[paths]
data = "data"

[sources]
quotes = "exec:${data}/feed.py --seed 7"
broker = { address = "tcp://127.0.0.1:7002", description = "orders" }
book = "unix:${data}/book.sock"
built = "rust:market"
later = "rune:later.rn"
odd = "ftp://far"
bad = { address = "tcp://127.0.0.1:7002", cwd = "." }
none = { description = "no address" }

[services.market]
run = "${data}/market.py"
"#,
    )
    .unwrap();
    std::fs::create_dir(dir.path().join("data")).unwrap();
    let config = Config::load(i3tui_config::Lookup::new("app").flag(file.display().to_string()));
    let (specs, problems) = i3tui_runtime::read_config(&config);
    let data = dir.path().join("data");
    let quotes = &specs["quotes"];
    assert_eq!(quotes.kind, Kind::Service);
    assert_eq!(
        quotes.program.command,
        data.join("feed.py").display().to_string()
    );
    assert_eq!(quotes.program.args, ["--seed", "7"]);
    assert_eq!(quotes.program.cwd.as_deref(), Some(dir.path()));
    assert!(quotes.start);
    assert_eq!(specs["broker"].kind, Kind::Socket);
    assert_eq!(specs["broker"].description, "orders");
    assert_eq!(
        specs["book"].address,
        Some(Address::Unix(data.join("book.sock")))
    );
    assert_eq!(specs["built"].module.as_deref(), Some("market"));
    assert_eq!(
        specs["market"].program.command,
        data.join("market.py").display().to_string(),
        "${{data}} in a service's run"
    );
    let keys: Vec<&str> = problems.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "sources.bad.cwd",
            "sources.later",
            "sources.none",
            "sources.odd"
        ]
    );
    let later = &problems[1].1;
    assert!(later.contains("aren't built yet"), "{later}");
    assert!(Runtime::new().add_source("x", "rune:x.rn").is_err());
}

#[test]
fn a_late_subscriber_gets_the_lines_since_the_source_started() {
    let rt = Runtime::new();
    sh_source(&rt, "early", r#"echo '{"schema":{"columns":[]}}'; sleep 5"#);
    rt.unit("early").start();
    assert!(until(|| rt
        .unit("early")
        .info()
        .unwrap()
        .rate_history
        .iter()
        .sum::<f64>()
        > 0.0
        || !rt
            .unit("early")
            .logs()
            .iter()
            .all(|l| l.stream == i3tui_runtime::Stream::System)));
    let lines = rt.source("early").subscribe();
    assert_eq!(next_json(&lines), Some(json!({"schema": {"columns": []}})));
    rt.stop_all();
}
