//! Every version of the simulators, fed the same seed and the same
//! orders, writes the same lines, byte for byte. Each version is a row
//! of [`VERSIONS`]: Rune goes in as one more when it's built.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::unnecessary_wraps,
    reason = "tests, and every version has one shape"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use i3tui_sims::{Broker, Config, Market, SplitMix64, write};
use serde_json::{Value, json};

/// One run of both simulators.
struct Run {
    name: &'static str,
    config: Config,
}

/// A version: how it gives the market's lines and the broker's, or
/// `None` when it can't run here, with the reason.
struct Version {
    name: &'static str,
    market: fn(&Config) -> Result<Vec<String>, String>,
    broker: fn(&Config, &Path) -> Result<Vec<String>, String>,
}

const VERSIONS: [Version; 2] = [
    Version {
        name: "rust",
        market: rust_market,
        broker: rust_broker,
    },
    Version {
        name: "python",
        market: python_market,
        broker: python_broker,
    },
];

fn rust_market(config: &Config) -> Result<Vec<String>, String> {
    let mut market = Market::open(config);
    let mut lines: Vec<String> = market.snapshot().iter().map(write).collect();
    while market.steps() < config.steps {
        lines.extend(market.step().0.iter().map(write));
    }
    Ok(lines)
}

fn rust_broker(config: &Config, script: &Path) -> Result<Vec<String>, String> {
    let mut broker = Broker::new(config);
    let text = std::fs::read_to_string(script).map_err(|e| e.to_string())?;
    for line in text.lines() {
        if let Ok(event) = serde_json::from_str::<Value>(line) {
            broker.receive(event);
        }
    }
    let mut lines: Vec<String> = broker.snapshot().iter().map(write).collect();
    while broker.market().steps() < config.steps {
        lines.extend(broker.step().0.iter().map(write));
    }
    Ok(lines)
}

/// The Python simulators' folder.
fn sims() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../i3tui-app/examples/sims")
}

/// The flags `config` stands for.
fn flags(config: &Config) -> Vec<String> {
    let mut args = vec![
        "--fast".to_owned(),
        "--seed".to_owned(),
        config.seed.to_string(),
        "--steps".to_owned(),
        config.steps.to_string(),
        "--volatility".to_owned(),
        config.volatility.to_string(),
    ];
    if !config.symbols.is_empty() {
        args.push("--symbols".to_owned());
        args.push(config.symbols.join(","));
    }
    args
}

fn python(script: &str, args: &[String]) -> Result<Vec<String>, String> {
    let out = Command::new("python3")
        .arg(sims().join(script))
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("python3 isn't here to run: {e}"))?;
    assert!(
        out.status.success(),
        "{script} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect())
}

fn python_market(config: &Config) -> Result<Vec<String>, String> {
    python("market.py", &flags(config))
}

fn python_broker(config: &Config, script: &Path) -> Result<Vec<String>, String> {
    let mut args = flags(config);
    args.push("--script".to_owned());
    args.push(script.display().to_string());
    python("broker.py", &args)
}

/// An order script for `config`: every check passed and failed, every
/// form, every type and time in force, amends and cancels good and bad,
/// and things that aren't events at all. Drawn from its own generator,
/// so it's the same each run.
fn script(config: &Config, events: u64) -> String {
    let market = Market::new(config);
    let opens: Vec<(String, i64)> = market
        .stocks()
        .iter()
        .map(|s| (s.symbol.clone(), s.last))
        .collect();
    let mut rng = SplitMix64::new(0x5EED);
    // One of each reject first, whatever the draws below give.
    let mut out = String::new();
    let (symbol, open) = opens[0].clone();
    #[allow(clippy::cast_precision_loss, reason = "small numbers")]
    let at = |ticks: i64| ticks as f64 / 100.0;
    for (k, v) in [
        ("symbol", json!("ZZZZ")),
        ("side", json!("hold")),
        ("type", json!("peg")),
        ("tif", json!("gtd")),
        ("qty", json!(0)),
        ("qty", json!(200_000)),
        ("price", json!(-1.0)),
        ("price", json!(at(open) + 0.005)),
        ("price", json!(at(open * 2))),
        ("qty", json!(100_000)),
    ] {
        let mut event = json!({"event": "order", "symbol": symbol, "side": "buy", "qty": 100, "type": "limit", "price": at(open), "step": 1});
        event[k] = v;
        out.push_str(&write(&event));
        out.push('\n');
    }
    let wrong_way = json!({"event": "order", "symbol": symbol, "side": "buy", "qty": 100, "type": "stop", "price": at(open * 95 / 100), "step": 1});
    out.push_str(&write(&wrong_way));
    out.push('\n');
    let mut step = 1;
    let mut orders = 0;
    for _ in 0..events {
        step += rng.between(0, 9);
        let mut event = random_event(&mut rng, &opens, orders);
        if event.get("event").and_then(Value::as_str) == Some("order") {
            orders += 1;
        }
        // Most go at a step, a few at the first one there is.
        if let Some(map) = event.as_object_mut()
            && !rng.chance(30)
        {
            map.insert("step".to_owned(), json!(step));
        }
        out.push_str(&write(&event));
        out.push('\n');
    }
    out
}

fn pick<'a, T>(rng: &mut SplitMix64, from: &'a [T]) -> &'a T {
    &from[usize::try_from(rng.below(from.len() as u64)).unwrap()]
}

#[allow(clippy::cast_precision_loss, reason = "small numbers")]
fn random_event(rng: &mut SplitMix64, opens: &[(String, i64)], orders: u64) -> Value {
    let roll = rng.below(100);
    let id = || json!(format!("o{}", 1 + orders.saturating_sub(5)));
    if roll < 12 {
        let mut amend = json!({"event": "amend", "id": format!("o{}", rng.between(1, orders.max(1).cast_signed() + 2))});
        if rng.chance(600) {
            amend["qty"] = pick(
                rng,
                &[
                    json!(300),
                    json!(5000),
                    json!(0),
                    json!(200_000),
                    json!(1.5),
                ],
            )
            .clone();
        }
        if rng.chance(600) {
            let (_, open) = pick(rng, opens);
            amend["price"] = json!((open + rng.between(-150, 150)) as f64 / 100.0);
        }
        return amend;
    }
    if roll < 22 {
        let id = if rng.chance(800) {
            id()
        } else {
            pick(rng, &[json!("o99999"), json!(5), Value::Null]).clone()
        };
        return json!({"event": "cancel", "id": id, "price": 1.0});
    }
    if roll < 25 {
        return pick(
            rng,
            &[
                json!({"event": "pick", "row": "NVDA"}),
                json!([1, 2]),
                json!("text"),
                json!({"no": "event"}),
            ],
        )
        .clone();
    }
    random_order(rng, opens)
}

/// A new order in one of the three forms, right or wrong.
#[allow(clippy::cast_precision_loss, reason = "small numbers")]
fn random_order(rng: &mut SplitMix64, opens: &[(String, i64)]) -> Value {
    let (symbol, open) = pick(rng, opens).clone();
    let symbol = if rng.chance(30) {
        "ZZZZ".to_owned()
    } else {
        symbol
    };
    let side = *pick(rng, &["buy", "sell", "buy", "sell", "hold"]);
    let kind = *pick(rng, &["limit", "limit", "market", "stop", "peg"]);
    let tif = *pick(rng, &["day", "day", "gtc", "ioc", "fok", "gtd"]);
    let qty = if rng.chance(850) {
        json!(rng.between(1, 30) * 100)
    } else {
        pick(
            rng,
            &[
                json!(0),
                json!(-5),
                json!(200_000),
                json!(1.5),
                json!("100"),
                json!(100_000),
            ],
        )
        .clone()
    };
    let offset = match (kind, side) {
        ("stop", "buy") => rng.between(1, 80),
        ("stop", _) => -rng.between(1, 80),
        _ => rng.between(-60, 60),
    };
    let price = if rng.chance(900) {
        json!((open + offset) as f64 / 100.0)
    } else {
        pick(
            rng,
            &[
                json!(-1.0),
                json!(2_000_000),
                json!(120.005),
                json!("120.00"),
                json!(open as f64 / 80.0),
                json!(open / 100),
            ],
        )
        .clone()
    };
    match rng.below(3) {
        // A ladder's.
        0 => json!({"event": "order", "symbol": symbol, "side": side, "price": price, "qty": qty}),
        // An order ticket's.
        1 => {
            let mut details = json!({
                "side": side,
                "quantity": qty,
                "orderType": kind,
                "timeInForce": tif,
                "product": {"type": "fdc3.instrument", "id": {"ticker": symbol}},
            });
            match kind {
                "limit" => details["limitPrice"] = price,
                "stop" => details["stopPrice"] = price,
                _ => {}
            }
            json!({"event": "order", "order": {"type": "fdc3.order", "details": details}})
        }
        _ => {
            json!({"event": "order", "symbol": symbol, "side": side, "qty": qty, "type": kind, "price": price, "tif": tif})
        }
    }
}

/// Where the first difference is, said so a person can find it.
fn first_difference(a: &[String], b: &[String]) -> Option<String> {
    for (n, (x, y)) in a.iter().zip(b).enumerate() {
        if x != y {
            return Some(format!("line {}:\n  {x}\n  {y}", n + 1));
        }
    }
    (a.len() != b.len()).then(|| format!("{} lines against {}", a.len(), b.len()))
}

fn runs() -> Vec<Run> {
    vec![
        Run {
            name: "the defaults",
            config: Config {
                steps: 3000,
                ..Config::default()
            },
        },
        Run {
            name: "a big seed, an unknown symbol and more volatility",
            config: Config {
                seed: 12_345_678_901_234_567_890,
                symbols: vec!["NVDA".to_owned(), "FOO".to_owned(), "TSLA".to_owned()],
                volatility: 9,
                steps: 2000,
                ..Config::default()
            },
        },
    ]
}

#[test]
fn every_version_writes_the_same_lines() {
    let dir = tempfile::tempdir().unwrap();
    let mut compared = 0;
    for run in runs() {
        let file = dir.path().join(format!("{}.jsonl", run.config.seed));
        std::fs::write(&file, script(&run.config, run.config.steps / 4)).unwrap();
        let mut want: Option<(&str, Vec<String>, Vec<String>)> = None;
        for version in &VERSIONS {
            let lines = (version.market)(&run.config)
                .and_then(|m| (version.broker)(&run.config, &file).map(|b| (m, b)));
            let (market, broker) = match lines {
                Ok(lines) => lines,
                Err(why) => {
                    eprintln!("skipped the {} version: {why}", version.name);
                    continue;
                }
            };
            match &want {
                None => want = Some((version.name, market, broker)),
                Some((first, m, b)) => {
                    if let Some(at) = first_difference(m, &market) {
                        panic!(
                            "{}: {first} and {} markets differ at {at}",
                            run.name, version.name
                        );
                    }
                    if let Some(at) = first_difference(b, &broker) {
                        panic!(
                            "{}: {first} and {} brokers differ at {at}",
                            run.name, version.name
                        );
                    }
                    compared += m.len() + b.len();
                }
            }
        }
    }
    if compared > 0 {
        assert!(compared >= 10_000, "only {compared} lines compared");
        eprintln!("{compared} lines the same in every version");
    }
}

#[test]
fn the_script_reaches_every_reject_and_every_status() {
    let run = &runs()[0];
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("orders.jsonl");
    std::fs::write(&file, script(&run.config, run.config.steps / 4)).unwrap();
    let broker = rust_broker(&run.config, &file).unwrap().join("\n");
    let market = rust_market(&run.config).unwrap();
    assert!(market.len() + broker.lines().count() >= 10_000);
    for said in [
        "unknown symbol",
        "side should be buy or sell",
        "type should be market, limit or stop",
        "time in force should be day, gtc, ioc or fok",
        "quantity should be a whole number above 0",
        "quantity is over 100000",
        "price should be above 0 and at most 1000000",
        "price isn't on a tick",
        "price is more than 10% from the last",
        "order value is over 10000000",
        "a buy stop should be above the last, a sell stop below",
        "no live order",
        "\"status\":\"working\"",
        "\"status\":\"part-filled\"",
        "\"status\":\"filled\"",
        "\"status\":\"cancelled\"",
        "\"tif\":\"ioc\"",
        "\"tif\":\"fok\"",
        "\"type\":\"stop\"",
        "\"topic\":\"positions\"",
        "\"realized\":",
    ] {
        assert!(broker.contains(said), "the script never gives {said}");
    }
}
