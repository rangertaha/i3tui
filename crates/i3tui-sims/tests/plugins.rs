//! The plug-ins under a runtime: a `rust:` source each, a market that
//! floods held to the connector's inbox, and a broker that answers.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

use std::time::{Duration, Instant};

use i3tui_runtime::{INBOX_BYTES, INBOX_LINES, Incoming, Runtime};
use i3tui_sims::{BrokerPlugin, Config, Market, MarketPlugin, write};
use serde_json::{Value, json};

fn until(mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    f()
}

#[test]
fn a_market_flooding_as_fast_as_it_can_stays_in_the_inbox() {
    let rt = Runtime::new();
    let config = Config {
        fast: true,
        ..Config::default()
    };
    rt.offer("market", MarketPlugin::new(config));
    rt.add_source("market", "rust:market").unwrap();
    let lines = rt.source("market").subscribe();
    rt.unit("market").start();
    // Read nothing until it's far past the cap.
    assert!(until(|| lines.waiting() >= INBOX_LINES));
    std::thread::sleep(Duration::from_millis(300));
    rt.stop_all();
    assert!(lines.waiting() <= INBOX_LINES);
    let (mut count, mut bytes, mut skipped, mut steps) = (0, 0, false, Vec::new());
    while let Some(item) = lines.recv_timeout(Duration::from_millis(50)) {
        match item {
            Incoming::Line(line) => {
                count += 1;
                bytes += line.len();
                let v: Value = serde_json::from_str(&line).unwrap();
                if v["topic"] == "clock" {
                    steps.push(v["step"].as_u64().unwrap());
                }
            }
            Incoming::Skipped(_) => skipped = true,
        }
    }
    assert!(count <= INBOX_LINES, "{count} lines waited");
    assert!(bytes <= INBOX_BYTES);
    assert!(skipped, "nothing was said to be dropped");
    // The oldest went, the newest stayed, in order.
    assert!(steps.windows(2).all(|w| w[0] < w[1]));
    assert!(steps[0] > 0, "the first steps were kept");
}

#[test]
fn the_market_plugin_writes_what_the_market_does() {
    let rt = Runtime::new();
    let config = Config {
        fast: true,
        steps: 50,
        ..Config::default()
    };
    rt.offer("market", MarketPlugin::new(config.clone()));
    rt.add_source("market", "rust:market").unwrap();
    let lines = rt.source("market").subscribe();
    rt.unit("market").start();
    let mut want = Market::open(&config);
    let mut expected: Vec<String> = want.snapshot().iter().map(write).collect();
    while want.steps() < 50 {
        expected.extend(want.step().0.iter().map(write));
    }
    let mut got = Vec::new();
    while got.len() < expected.len() {
        match lines.recv_timeout(Duration::from_secs(20)) {
            Some(Incoming::Line(line)) => got.push(line.to_string()),
            Some(Incoming::Skipped(why)) => panic!("skipped {why}"),
            None => break,
        }
    }
    rt.stop_all();
    assert_eq!(got, expected);
}

#[test]
fn the_broker_plugin_takes_an_order_and_fills_it() {
    let rt = Runtime::new();
    let config = Config {
        speed: 20.0,
        ..Config::default()
    };
    rt.offer("broker", BrokerPlugin::new(config));
    rt.add_source("broker", "rust:broker").unwrap();
    let source = rt.source("broker/orders");
    let orders = source.subscribe();
    rt.unit("broker").start();
    assert!(until(|| {
        source
        .send(&json!({"event": "order", "symbol": "NVDA", "side": "buy", "type": "market", "qty": 100}))
        .is_ok()
    }));
    let mut statuses = Vec::new();
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end && !statuses.contains(&"filled".to_owned()) {
        let Some(item) = orders.recv_timeout(Duration::from_millis(200)) else {
            continue;
        };
        if let Some(Ok(line)) = orders.read(item) {
            for row in line["upsert"].as_array().into_iter().flatten() {
                statuses.push(row["status"].as_str().unwrap_or("").to_owned());
            }
        }
    }
    rt.stop_all();
    assert_eq!(statuses, ["working", "filled"]);
}
