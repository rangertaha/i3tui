//! The spec's rules, one at a time: the generator, the walk, the checks,
//! the fills and the positions.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

use i3tui_sims::market::{CANDLE_MS, CANDLES_KEPT, DEPTH};
use i3tui_sims::{Broker, Config, Market, SplitMix64, write};
use serde_json::{Value, json};

#[test]
fn splitmix64_gives_the_published_numbers() {
    let mut rng = SplitMix64::new(0);
    assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(rng.next_u64(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(rng.next_u64(), 0x06C4_5D18_8009_454F);
}

#[test]
fn draws_stay_in_their_bounds_and_follow_next() {
    let mut a = SplitMix64::new(42);
    let mut b = SplitMix64::new(42);
    for _ in 0..10_000 {
        let n = a.between(-3, 3);
        assert!((-3..=3).contains(&n));
        assert_eq!(n, -3 + i64::try_from(b.next_u64() % 7).unwrap());
    }
    let mut c = SplitMix64::new(9);
    let hits = (0..10_000).filter(|_| c.chance(500)).count();
    assert!((4500..5500).contains(&hits), "{hits} in 10000");
    assert_eq!(SplitMix64::new(1).between(5, 5), 5);
}

#[test]
fn the_walk_moves_a_price_at_most_its_span_and_never_under_eleven_ticks() {
    let config = Config {
        volatility: 50,
        ..Config::default()
    };
    let mut market = Market::new(&config);
    for _ in 0..5000 {
        let before: Vec<i64> = market.stocks().iter().map(|s| s.last).collect();
        let moves = market.advance();
        assert!((100..=400).contains(&moves.dt));
        for (i, s) in market.stocks().iter().enumerate() {
            let span = (before[i] * 50 / 10_000).max(1);
            if moves.moved.contains(&i) {
                assert!((s.last - before[i]).abs() <= span || s.last == 11);
                assert_eq!(s.sizes.len(), DEPTH * 2);
                assert!(
                    s.sizes
                        .iter()
                        .all(|z| z % 100 == 0 && (200..=6000).contains(z))
                );
            } else {
                assert_eq!(s.last, before[i], "{} moved without a trade", s.symbol);
            }
            assert!(s.last >= 11);
        }
    }
}

#[test]
fn a_price_on_the_floor_stays_there() {
    let config = Config {
        symbols: vec!["PENNY".to_owned()],
        volatility: 10_000,
        ..Config::default()
    };
    let mut market = Market::new(&config);
    for _ in 0..2000 {
        market.advance();
        assert!(market.stocks()[0].last >= 11);
    }
}

#[test]
fn candles_are_five_seconds_each_open_at_the_last_close_and_keep_120() {
    let market = Market::open(&Config::default());
    for s in market.stocks() {
        assert!(s.candles.len() <= CANDLES_KEPT);
        let mut prev: Option<&i3tui_sims::market::Candle> = None;
        for c in &s.candles {
            assert_eq!(c.start % CANDLE_MS, 0);
            assert!(c.low <= c.open.min(c.close) && c.high >= c.open.max(c.close));
            if let Some(p) = prev {
                assert!(c.start > p.start);
                assert_eq!(c.open, p.close);
            }
            prev = Some(c);
        }
    }
}

#[test]
fn a_seed_gives_one_session_and_another_seed_another() {
    let lines = |seed| {
        let mut m = Market::open(&Config {
            seed,
            ..Config::default()
        });
        let mut out: Vec<String> = m.snapshot().iter().map(write).collect();
        for _ in 0..200 {
            out.extend(m.step().0.iter().map(write));
        }
        out
    };
    assert_eq!(lines(7), lines(7));
    assert_ne!(lines(7), lines(8));
}

#[test]
fn every_step_ends_with_the_clock_and_its_number() {
    let mut m = Market::open(&Config::default());
    let snapshot = m.snapshot();
    assert_eq!(snapshot.last().unwrap()["step"], 0);
    for n in 1..=50 {
        let (lines, _) = m.step();
        let clock = lines.last().unwrap();
        assert_eq!(clock["topic"], "clock");
        assert_eq!(clock["step"], n);
        for line in &lines {
            assert!(line["topic"].is_string(), "{line}");
        }
    }
}

#[test]
fn quotes_carry_prices_as_text_with_two_places() {
    let m = Market::open(&Config::default());
    let quotes = &m.snapshot()[1]["rows"];
    for q in quotes.as_array().unwrap() {
        for key in ["bid", "ask", "last", "change"] {
            let text = q[key].as_str().unwrap();
            let (_, places) = text.split_once('.').unwrap();
            assert_eq!(places.len(), 2, "{key} {text}");
        }
    }
}

/// A broker given `events` for step 1, run one step: its lines.
fn first_step(config: &Config, events: &[Value]) -> (Broker, Vec<Value>) {
    let mut broker = Broker::new(config);
    for e in events {
        broker.receive(e.clone());
    }
    let (lines, _) = broker.step();
    (broker, lines)
}

/// The rows on `topic` in `lines`.
fn rows<'a>(lines: &'a [Value], topic: &str) -> Vec<&'a Value> {
    lines
        .iter()
        .filter(|l| l["topic"] == topic)
        .filter_map(|l| l["upsert"].as_array())
        .flatten()
        .collect()
}

/// The last price, bid size and ask size of `symbol` after step 1.
fn after_step_one(config: &Config, symbol: &str) -> (i64, i64, i64) {
    let (broker, _) = first_step(config, &[]);
    let at = broker.market().find(symbol).unwrap();
    let s = &broker.market().stocks()[at];
    (s.last, s.sizes[0], s.sizes[DEPTH])
}

#[allow(clippy::cast_precision_loss, reason = "small numbers")]
fn price(ticks: i64) -> f64 {
    ticks as f64 / 100.0
}

#[test]
fn each_check_rejects_with_its_reason() {
    let config = Config::default();
    let (last, _, _) = after_step_one(&config, "NVDA");
    let order = |extra: Value| {
        let mut o = json!({"event": "order", "symbol": "NVDA", "side": "buy", "qty": 100, "type": "limit", "price": price(last)});
        for (k, v) in extra.as_object().unwrap() {
            o[k] = v.clone();
        }
        o
    };
    let cases = [
        (order(json!({"symbol": "ZZZZ"})), "unknown symbol"),
        (order(json!({"symbol": 5})), "unknown symbol"),
        (order(json!({"side": "hold"})), "side should be buy or sell"),
        (
            order(json!({"type": "peg"})),
            "type should be market, limit or stop",
        ),
        (
            order(json!({"tif": "gtd"})),
            "time in force should be day, gtc, ioc or fok",
        ),
        (
            order(json!({"qty": 0})),
            "quantity should be a whole number above 0",
        ),
        (
            order(json!({"qty": 1.5})),
            "quantity should be a whole number above 0",
        ),
        (
            order(json!({"qty": "100"})),
            "quantity should be a whole number above 0",
        ),
        (order(json!({"qty": 100_001})), "quantity is over 100000"),
        (
            order(json!({"price": -1.0})),
            "price should be above 0 and at most 1000000",
        ),
        (
            order(json!({"price": 1_000_001})),
            "price should be above 0 and at most 1000000",
        ),
        (order(json!({"price": 120.005})), "price isn't on a tick"),
        (
            order(json!({"price": price(last * 12 / 10)})),
            "price is more than 10% from the last",
        ),
        (
            order(json!({"type": "stop", "price": price(last - 5)})),
            "a buy stop should be above the last, a sell stop below",
        ),
        (
            order(json!({"type": "stop", "side": "sell", "price": price(last + 5)})),
            "a buy stop should be above the last, a sell stop below",
        ),
        (
            order(json!({"qty": 90_000})),
            "order value is over 10000000",
        ),
    ];
    for (event, reason) in cases {
        let (_, lines) = first_step(&config, std::slice::from_ref(&event));
        let row = rows(&lines, "orders")[0];
        assert_eq!(row["status"], "rejected", "{event}");
        assert_eq!(row["reason"], reason, "{event}");
    }
}

#[test]
fn a_rejected_order_keeps_what_read() {
    let (_, lines) = first_step(
        &Config::default(),
        &[json!({"event": "order", "symbol": "NVDA", "side": 3, "qty": 100, "price": 120.0})],
    );
    let row = rows(&lines, "orders")[0];
    assert_eq!(row["symbol"], "NVDA");
    assert_eq!(row["side"], "");
    assert_eq!(row["qty"], 0);
    assert_eq!(row["price"], Value::Null);
}

#[test]
fn events_that_arent_orders_amends_or_cancels_are_ignored() {
    let (_, lines) = first_step(
        &Config::default(),
        &[
            json!({"event": "pick", "row": "NVDA"}),
            json!([1]),
            json!("x"),
        ],
    );
    assert_eq!(rows(&lines, "orders"), Vec::<&Value>::new());
}

#[test]
fn a_market_buy_fills_at_the_ask_up_to_the_inside_size() {
    let config = Config::default();
    let (last, _, ask_size) = after_step_one(&config, "NVDA");
    let qty = ask_size + 100;
    let (_, lines) = first_step(
        &config,
        &[json!({"event": "order", "symbol": "NVDA", "side": "buy", "type": "market", "qty": qty})],
    );
    let fills = rows(&lines, "fills");
    assert_eq!(fills.len(), 1);
    assert_eq!(fills[0]["qty"], ask_size);
    assert_eq!(fills[0]["price"], json!(price(last + 1)));
    let orders = rows(&lines, "orders");
    assert_eq!(orders.last().unwrap()["status"], "part-filled");
    assert_eq!(orders.last().unwrap()["filled"], ask_size);
}

#[test]
fn what_one_order_takes_off_a_level_the_next_cant() {
    let config = Config::default();
    let (_, _, ask_size) = after_step_one(&config, "NVDA");
    let buy = json!({"event": "order", "symbol": "NVDA", "side": "buy", "type": "market", "qty": ask_size});
    let (_, lines) = first_step(&config, &[buy.clone(), buy]);
    let orders = rows(&lines, "orders");
    let last_of = |id: &str| orders.iter().rev().find(|o| o["id"] == id).unwrap()["status"].clone();
    assert_eq!(last_of("o1"), "filled");
    assert_eq!(last_of("o2"), "working");
}

#[test]
fn a_limit_away_from_the_market_waits_and_one_through_it_fills_at_the_market() {
    let config = Config::default();
    let (last, bid_size, _) = after_step_one(&config, "NVDA");
    let (_, lines) = first_step(
        &config,
        &[
            json!({"event": "order", "symbol": "NVDA", "side": "buy", "qty": 100, "price": price(last - 50)}),
            json!({"event": "order", "symbol": "NVDA", "side": "sell", "qty": 100.min(bid_size), "price": price(last - 30)}),
        ],
    );
    let orders = rows(&lines, "orders");
    assert_eq!(
        orders.iter().rev().find(|o| o["id"] == "o1").unwrap()["status"],
        "working"
    );
    let fills = rows(&lines, "fills");
    assert_eq!(fills.len(), 1);
    assert_eq!(fills[0]["order"], "o2");
    assert_eq!(fills[0]["price"], json!(price(last - 1)));
}

#[test]
fn ioc_cancels_what_it_cant_fill_and_fok_fills_all_or_nothing() {
    let config = Config::default();
    let (last, _, ask_size) = after_step_one(&config, "NVDA");
    let (_, lines) = first_step(
        &config,
        &[
            json!({"event": "order", "symbol": "NVDA", "side": "buy", "type": "market", "tif": "ioc", "qty": ask_size + 100}),
            json!({"event": "order", "symbol": "NVDA", "side": "buy", "qty": 100, "tif": "fok", "price": price(last + 5)}),
            json!({"event": "order", "symbol": "NVDA", "side": "buy", "qty": 100, "tif": "ioc", "price": price(last - 50)}),
        ],
    );
    let orders = rows(&lines, "orders");
    let last_of = |id: &str| {
        orders
            .iter()
            .rev()
            .find(|o| o["id"] == id)
            .copied()
            .unwrap()
            .clone()
    };
    let o1 = last_of("o1");
    assert_eq!(o1["status"], "cancelled");
    assert_eq!(o1["filled"], ask_size);
    // The ioc took the whole level, so nothing's left for the fok.
    let o2 = last_of("o2");
    assert_eq!(o2["status"], "cancelled");
    assert_eq!(o2["filled"], 0);
    assert_eq!(last_of("o3")["status"], "cancelled");
}

#[test]
fn a_stop_waits_for_the_last_to_reach_it_then_fills_as_a_market_order() {
    let config = Config::default();
    let (last, _, _) = after_step_one(&config, "NVDA");
    let mut broker = Broker::new(&config);
    broker.receive(json!({"event": "order", "symbol": "NVDA", "side": "buy", "type": "stop", "qty": 100, "price": price(last + 2)}));
    let mut filled_at = None;
    for _ in 0..3000 {
        let (lines, _) = broker.step();
        let at = broker.market().find("NVDA").unwrap();
        let now = broker.market().stocks()[at].last;
        if let Some(fill) = rows(&lines, "fills").first() {
            assert!(now >= last + 2, "filled with the last at {now}");
            assert_eq!(fill["price"], json!(price(now + 1)));
            filled_at = Some(now);
            break;
        }
        assert!(
            now < last + 2 || broker.market().steps() == 1,
            "triggered at {now} but no fill"
        );
    }
    assert!(filled_at.is_some(), "the stop never triggered");
}

#[test]
fn amends_change_a_live_order_and_bad_ones_say_why() {
    let config = Config::default();
    let (last, _, _) = after_step_one(&config, "NVDA");
    let mut broker = Broker::new(&config);
    broker.receive(json!({"event": "order", "symbol": "NVDA", "side": "buy", "qty": 100, "price": price(last - 50), "step": 1}));
    broker.receive(
        json!({"event": "amend", "id": "o1", "qty": 300, "price": price(last - 51), "step": 2}),
    );
    broker.receive(json!({"event": "amend", "id": "o1", "qty": 200_000, "step": 2}));
    broker.receive(json!({"event": "amend", "id": "o9", "qty": 300, "step": 2}));
    broker.receive(json!({"event": "amend", "id": 9, "step": 2}));
    broker.receive(json!({"event": "cancel", "id": "o1", "step": 3}));
    broker.receive(json!({"event": "cancel", "id": "o1", "step": 4}));
    let _ = broker.step();
    let (two, _) = broker.step();
    let amended = rows(&two, "orders")[0];
    assert_eq!(amended["qty"], 300);
    assert_eq!(amended["price"], json!(price(last - 51)));
    let alerts: Vec<&str> = two
        .iter()
        .filter_map(|l| l["alert"]["text"].as_str())
        .collect();
    assert_eq!(
        alerts,
        [
            "amend o1: quantity is over 100000",
            "amend o9: no live order o9",
            "amend ?: no live order ?"
        ]
    );
    let (three, _) = broker.step();
    assert_eq!(rows(&three, "orders")[0]["status"], "cancelled");
    let (four, _) = broker.step();
    assert_eq!(four[0]["alert"]["text"], "cancel o1: no live order o1");
}

#[test]
fn an_amend_cant_take_the_quantity_to_what_is_filled() {
    let config = Config::default();
    let (_, _, ask_size) = after_step_one(&config, "NVDA");
    let mut broker = Broker::new(&config);
    broker.receive(json!({"event": "order", "symbol": "NVDA", "side": "buy", "type": "market", "qty": ask_size + 100, "step": 1}));
    broker.receive(json!({"event": "amend", "id": "o1", "qty": ask_size, "step": 1}));
    let (lines, _) = broker.step();
    // The amend goes before the fills, so it's checked against none filled.
    assert_eq!(rows(&lines, "orders")[1]["qty"], ask_size);
    let mut broker = Broker::new(&config);
    broker.receive(json!({"event": "order", "symbol": "NVDA", "side": "buy", "type": "market", "qty": ask_size + 100, "step": 1}));
    broker.receive(json!({"event": "amend", "id": "o1", "qty": ask_size, "step": 2}));
    let _ = broker.step();
    let (lines, _) = broker.step();
    let said = lines
        .iter()
        .find_map(|l| l["alert"]["text"].as_str())
        .unwrap_or("");
    assert_eq!(
        said,
        format!("amend o1: quantity should be more than the {ask_size} filled")
    );
}

#[test]
fn positions_count_cost_and_pnl_in_whole_ticks() {
    let config = Config::default();
    let mut broker = Broker::new(&config);
    let buy = json!({"event": "order", "symbol": "NVDA", "side": "buy", "type": "market", "qty": 100, "step": 1});
    let sell = json!({"event": "order", "symbol": "NVDA", "side": "sell", "type": "market", "qty": 300, "step": 2});
    broker.receive(buy);
    broker.receive(sell);
    let (one, _) = broker.step();
    let bought = rows(&one, "fills")[0]["price"].as_f64().unwrap();
    let (two, _) = broker.step();
    let fills = rows(&two, "fills");
    let sold = fills[0]["price"].as_f64().unwrap();
    let sold_qty = fills
        .iter()
        .map(|f| f["qty"].as_i64().unwrap())
        .sum::<i64>();
    let pos = rows(&two, "positions")[0];
    assert_eq!(pos["qty"], 100 - sold_qty);
    let realized = ((sold - bought) * 100.0).round() / 100.0 * 100.0;
    assert!(
        (pos["realized"].as_f64().unwrap() - realized).abs() < 1e-4,
        "{pos}"
    );
    // Short now, at the price it sold at.
    if sold_qty > 100 {
        assert_eq!(pos["avg"], json!(sold));
    }
}

#[test]
fn an_event_waits_for_its_step() {
    let mut broker = Broker::new(&Config::default());
    broker.receive(json!({"event": "order", "symbol": "NVDA", "side": "buy", "type": "market", "qty": 100, "step": 3}));
    assert_eq!(rows(&broker.step().0, "orders"), Vec::<&Value>::new());
    assert_eq!(rows(&broker.step().0, "orders"), Vec::<&Value>::new());
    assert_eq!(rows(&broker.step().0, "orders")[0]["id"], "o1");
}

#[test]
fn fills_past_their_cap_take_the_oldest_out() {
    let mut broker = Broker::new(&Config::default());
    for step in 1..=260 {
        broker.receive(json!({"event": "order", "symbol": "AAPL", "side": "buy", "type": "market", "qty": 100, "step": step}));
    }
    let mut removed = Vec::new();
    for _ in 0..260 {
        for line in broker.step().0 {
            if line["topic"] == "fills" && line["remove"].is_array() {
                removed.push(line["remove"][0].clone());
            }
        }
    }
    assert_eq!(removed.len(), 60);
    assert_eq!(removed[0], "f1");
    let snapshot = broker.snapshot();
    assert_eq!(snapshot[3]["rows"].as_array().unwrap().len(), 200);
}
