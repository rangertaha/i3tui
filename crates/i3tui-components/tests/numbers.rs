//! Every numeric component fed the numbers that broke things before: NaN,
//! the infinities, -0, the ends of the f64 range, tiny ones and whole
//! numbers past 2^53. At each width from one cell up nothing may panic,
//! show `NaN`, `inf` or `-0`, or cut a number into another one, and the
//! kernel's own checks must pass.

mod fuzzing;

use std::time::Duration;

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use fuzzing::{bad_number, run};
use i3tui_components::{
    Candles, Chart, ChartKind, Column, Feed, Gauge, Heatmap, Ladder, Look, Ohlc, OrderTicket,
    Progress, Range, Series, Sparks, StreamTable, TickerTape, Treemap,
};
use i3tui_kernel::testing::{Step, TestApp};
use i3tui_kernel::{Element, KeyCode, Mods, Provider};
use i3tui_theme::{Theme, Variant};
use serde_json::{Value, json};

/// 2^53 + 1: the first whole number an f64 can't hold.
const PAST_EXACT: u64 = 9_007_199_254_740_993;

/// A number whose digits a cut would change, so a cut is seen.
const MARKED: f64 = 987_654.321;

fn probes() -> Vec<f64> {
    vec![
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -0.0,
        0.0,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        1e-300,
        -1e-9,
        // As near 2^53 + 1 as an f64 gets.
        9_007_199_254_740_992.0,
        MARKED,
        -MARKED,
    ]
}

/// The same numbers as JSON, with whole numbers past 2^53 that only a
/// JSON integer holds exactly, and ones sent as text.
fn json_probes() -> Vec<Value> {
    let mut all: Vec<Value> = probes().into_iter().map(|n| json!(n)).collect();
    all.extend([
        json!(PAST_EXACT),
        json!(u64::MAX),
        json!(i64::MIN),
        json!("NaN"),
        json!("inf"),
        json!("-0"),
        json!("1e400"),
        json!(" 12 "),
    ]);
    all
}

fn noon() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 19)
        .and_then(|d| d.and_hms_opt(12, 0, 0))
        .unwrap_or_default()
}

/// A screen word that's `MARKED` cut short: it starts like it, reads as
/// a number, and is smaller than it by more than rounding. A larger one
/// is another number, like a price times a quantity.
fn cut_number(screen: &str) -> Option<String> {
    for word in screen.split(|c: char| c.is_whitespace() || "│|()[]/".contains(c)) {
        let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-');
        let size = word.trim_start_matches('-');
        if !size.starts_with("98") {
            continue;
        }
        let (body, scale) = match size.char_indices().next_back() {
            Some((at, 'k')) => (&size[..at], 1e3),
            Some((at, 'M')) => (&size[..at], 1e6),
            _ => (size, 1.0),
        };
        let Ok(read) = body.replace(',', "").parse::<f64>() else {
            continue;
        };
        if read * scale < MARKED * 0.949 {
            return Some(word.to_owned());
        }
    }
    None
}

/// `root` drawn at each width, after keys that step and page a value, and
/// checked: the kernel's checks, nothing bad and no number cut.
fn check(name: &str, root: impl Fn() -> Element) {
    let keys = vec![
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Key(KeyCode::End, Mods::NONE),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Advance(Duration::from_millis(1500)),
    ];
    for width in [1u16, 3, 6, 10, 16, 30, 60, 120] {
        if let Err(why) = run(root(), (width, 12, keys.clone())) {
            panic!("{name} at {width} wide: {why}");
        }
        let t = TestApp::new(
            Provider::new(Theme::default())
                .child(
                    Provider::new(Look {
                        plain: false,
                        still: true,
                    })
                    .child(root()),
                )
                .into(),
        )
        .size(width, 12);
        let screen = t.screen();
        assert_eq!(
            bad_number(&screen),
            None,
            "{name} at {width} wide:\n{screen}"
        );
        assert_eq!(
            cut_number(&screen),
            None,
            "{name} at {width} wide:\n{screen}"
        );
    }
}

#[test]
fn ranges_and_bars() {
    for v in probes() {
        for w in probes() {
            check(&format!("range {v} {w}"), || {
                Range::new(v..=w).value(v).step(w).unit("s").into()
            });
        }
        check(&format!("progress {v}"), || {
            Progress::new(v).label("x").detail("y").into()
        });
        check(&format!("stacked {v}"), || {
            Progress::new(0.5)
                .stacked(&[(v, Variant::Primary), (0.25, Variant::Danger)])
                .into()
        });
        check(&format!("gauge {v}"), || {
            Progress::gauge(Gauge::new("g", -v, v).unit("%").warn_at(v).at(v)).into()
        });
    }
}

#[test]
fn charts() {
    let at = |m: i64| noon() + TimeDelta::minutes(m);
    for v in probes() {
        let points = vec![(at(0), v), (at(1), 1.0), (at(2), v), (at(3), MARKED)];
        check(&format!("sparks {v}"), || {
            Sparks::new([v, 1.0, MARKED, v])
                .last_value(true)
                .max(v)
                .into()
        });
        for kind in [ChartKind::Line, ChartKind::Bars] {
            check(&format!("chart {v}"), || {
                Chart::new()
                    .kind(kind)
                    .series(Series::new("a", points.clone()))
                    .y_range(v, MARKED)
                    .into()
            });
        }
        check(&format!("candles {v}"), || {
            let bars = [
                Ohlc::new(at(0), v, v, v, v).volume(v),
                Ohlc::new(at(1), MARKED, MARKED, 1.0, v).volume(1.0),
                Ohlc::new(at(2), 1.0, v, MARKED, 2.0).volume(v),
            ];
            Candles::new(bars).volume(true).into()
        });
        check(&format!("treemap {v}"), || {
            Treemap::new([(v, v), (1.0, MARKED), (MARKED, -0.0)])
                .weight(|i| i.0)
                .change(|i| i.1)
                .into()
        });
    }
}

#[test]
fn fed_by_rows() {
    for v in json_probes() {
        let quotes = || {
            Feed::rows([
                json!({"key": "AAA", "bid": v, "ask": MARKED, "last": v, "change": v}),
                json!({"key": "BBB", "bid": 1, "ask": 2, "last": MARKED, "change": -0.0}),
            ])
        };
        check(&format!("table {v}"), || {
            StreamTable::new([Column::new("key"), Column::number("last")])
                .rows([
                    json!({"key": "a", "last": v}),
                    json!({"key": "b", "last": MARKED}),
                    json!({"key": "c", "last": PAST_EXACT}),
                ])
                .into()
        });
        check(&format!("ticker {v}"), || {
            TickerTape::quotes(quotes()).into()
        });
        check(&format!("ticket {v}"), || {
            OrderTicket::new("AAA").quote(quotes()).into()
        });
        check(&format!("ladder {v}"), || {
            Ladder::new("AAA")
                .feed(Feed::rows([
                    json!({"side": "bid", "price": v, "size": v}),
                    json!({"side": "ask", "price": MARKED, "size": 3}),
                    json!({"side": "trade", "price": v, "size": PAST_EXACT}),
                ]))
                .into()
        });
    }
    for v in probes() {
        check(&format!("ticket tick {v}"), || {
            OrderTicket::new("AAA").tick(v).band(v).into()
        });
        check(&format!("ladder tick {v}"), || {
            Ladder::new("AAA").tick(v).into()
        });
    }
    check("heatmap", || {
        Heatmap::days([(noon().date(), u64::MAX), (noon().date(), u64::MAX)]).into()
    });
}

#[test]
fn a_whole_number_past_2_53_shows_every_digit() {
    let t = TestApp::new(
        StreamTable::new([Column::number("id")])
            .rows([json!({"key": "a", "id": PAST_EXACT})])
            .into(),
    )
    .size(40, 6);
    assert!(t.screen().contains("9007199254740993"), "{}", t.screen());
}

#[test]
fn the_cut_check_sees_a_cut() {
    assert!(cut_number("x 9876 y").is_some());
    assert!(cut_number("98,765").is_some());
    assert!(cut_number("987654.32 987,654 988k 987.7k").is_none());
}
