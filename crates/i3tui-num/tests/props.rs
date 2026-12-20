//! The rules the types promise, checked on numbers that broke things
//! before: NaN, infinities, -0, the ends of the range, tiny ones and
//! whole numbers past 2^53.

use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use i3tui_num::{Finite, Number, Value, fit, fixed, plain};
use proptest::prelude::*;

/// Numbers that have gone wrong before, and ordinary ones.
fn raw() -> impl Strategy<Value = f64> {
    prop_oneof![
        Just(f64::NAN),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
        Just(-0.0),
        Just(0.0),
        Just(f64::MAX),
        Just(f64::MIN),
        Just(f64::MIN_POSITIVE),
        Just(-f64::MIN_POSITIVE),
        Just(9_007_199_254_740_992.0),
        Just(9_007_199_254_740_994.0),
        Just(-1e-9),
        Just(1e300),
        -1e6..1e6f64,
        -1.0..1.0f64,
        any::<f64>(),
    ]
}

/// Values a cell can hold, whole numbers past 2^53 among them.
fn value() -> impl Strategy<Value = Value> {
    prop_oneof![
        raw().prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        (0u64..4).prop_map(|n| Value::from((1u64 << 53) + n)),
        any::<bool>().prop_map(Value::from),
        prop_oneof![
            Just("1.10"),
            Just("1.1"),
            Just("007"),
            Just("7"),
            Just(" 12 "),
            Just("NaN"),
            Just("inf"),
            Just("-0"),
            Just("9007199254740993"),
            Just(""),
            Just("abc"),
            Just("Abc"),
        ]
        .prop_map(Value::text),
        Just(Value::Empty),
    ]
}

fn hash_of<T: Hash>(t: &T) -> u64 {
    let mut h = DefaultHasher::new();
    t.hash(&mut h);
    h.finish()
}

/// Whether `text` writes a number as it should: no `-0`, `NaN` or `inf`.
fn written_right(text: &str) -> bool {
    let lower = text.to_lowercase();
    if lower.contains("nan") || lower.contains("inf") {
        return false;
    }
    match text.strip_prefix('-') {
        Some(rest) => !rest.bytes().all(|b| matches!(b, b'0' | b'.')),
        None => true,
    }
}

/// `text` read back as a number, a unit taken in, and half its last
/// digit's worth: how far rounding may have moved it.
fn read_back(text: &str) -> Option<(f64, f64)> {
    let units = [
        ("k", 1e3),
        ("M", 1e6),
        ("G", 1e9),
        ("T", 1e12),
        ("P", 1e15),
        ("E", 1e18),
    ];
    let (body, scale) = units
        .iter()
        .find_map(|(unit, scale)| text.strip_suffix(unit).map(|rest| (rest, *scale)))
        .unwrap_or((text, 1.0));
    let places = body.split_once('.').map_or(0, |(_, after)| after.len());
    let half = scale * 10f64.powi(-i32::try_from(places).unwrap_or(0)) / 2.0;
    body.parse::<f64>().ok().map(|n| (n * scale, half))
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_finite_is_never_nan_inf_or_minus_zero(x in raw()) {
        for f in [Finite::new(x), Finite::saturating(x), Some(Finite::lossy(x))].into_iter().flatten() {
            prop_assert!(f.get().is_finite());
            prop_assert!(!(f.get() == 0.0 && f.get().is_sign_negative()));
            prop_assert!(written_right(&f.to_string()));
        }
        prop_assert_eq!(Finite::new(x).is_some(), x.is_finite());
    }

    #[test]
    fn arithmetic_stays_finite(a in raw(), b in raw(), times in any::<i64>()) {
        let (a, b) = (Finite::lossy(a), Finite::lossy(b));
        for r in [a + b, a - b, a * b, -a, a.steps(b, times), a.round_to(b), a.abs()] {
            prop_assert!(r.get().is_finite());
            prop_assert!(!(r.get() == 0.0 && r.get().is_sign_negative()));
        }
        prop_assert_eq!(a.checked_div(b).is_none(), b.is_zero());
    }

    #[test]
    fn finite_order_is_total_and_agrees_with_eq(a in raw(), b in raw(), c in raw()) {
        let (a, b, c) = (Finite::lossy(a), Finite::lossy(b), Finite::lossy(c));
        prop_assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
        prop_assert_eq!(a == b, a.cmp(&b) == Ordering::Equal);
        if a == b { prop_assert_eq!(hash_of(&a), hash_of(&b)); }
        if a <= b && b <= c { prop_assert!(a <= c); }
        // The order is the numbers' own.
        prop_assert_eq!(a.get().partial_cmp(&b.get()), Some(a.cmp(&b)));
    }

    #[test]
    fn value_order_is_total_and_agrees_with_eq(a in value(), b in value(), c in value()) {
        prop_assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
        prop_assert_eq!(a == b, a.cmp(&b) == Ordering::Equal);
        if a == b { prop_assert_eq!(hash_of(&a), hash_of(&b)); }
        if a <= b && b <= c { prop_assert!(a <= c); }
        let mut all = [a, b, c];
        all.sort();
        prop_assert!(all.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn a_value_is_written_right(v in value()) {
        prop_assert!(written_right(&v.to_string()));
    }

    #[test]
    fn same_is_symmetric(a in value(), b in value()) {
        prop_assert_eq!(a.same(&b), b.same(&a));
        prop_assert!(a.same(&a));
    }

    #[test]
    fn printing_never_cuts_a_number(x in raw(), places in 0usize..6, room in 0usize..24) {
        let text = fit(x, places, room);
        prop_assert!(text.chars().count() <= room.max(1) || text.is_empty());
        prop_assert!(written_right(&text));
        // An exponent is to a tenth by design, and 1.8e308 reads past MAX.
        if let Some((back, half)) = read_back(&text).filter(|_| !text.contains('e')) {
            // Fewer places or a unit round it, by at most half its last
            // digit, but a cut `123456` reads `1234`. Nothing big reads 0.
            let off = (back - x).abs();
            prop_assert!(off <= half * 1.000_001 + x.abs() * 1e-12, "{x} as {text:?}");
            prop_assert!(back != 0.0 || x.abs() < 1.0, "{x} as {text:?}");
        } else {
            prop_assert!(text.is_empty() || text == "…" || text == "—" || text.contains('e'), "{text:?}");
        }
        prop_assert!(written_right(&fixed(x, places)));
        prop_assert!(written_right(&plain(x)));
    }
}

#[test]
fn whole_numbers_past_2_53_stay_apart() {
    let id = 9_007_199_254_740_993_i64;
    let a = Value::from(id);
    let b = Value::from(id - 1);
    assert_ne!(a, b);
    assert!(!a.same(&b));
    assert!(b < a);
    // The f64 nearest the id is the one below it, not it.
    assert!(!a.same(&Value::from(9_007_199_254_740_992.0)));
    assert!(b.same(&Value::from(9_007_199_254_740_992.0)));
    assert_eq!(a.to_string(), "9007199254740993");
    assert_eq!(
        Value::text("9007199254740993").number(),
        Some(Number::Whole(id.into()))
    );
}

#[test]
fn texts_match_as_written_and_numbers_by_value() {
    assert!(!Value::text("1.10").same(&Value::text("1.1")));
    assert!(!Value::text("007").same(&Value::text("7")));
    assert!(Value::text("1").same(&Value::from(1)));
    assert!(Value::from(1).same(&Value::from(1.0)));
    assert!(Value::text("1.10").same(&Value::from(1.1)));
    assert_eq!(Value::from(1), Value::from(1.0));
}

#[test]
fn the_order_is_numbers_flags_text_bad_empty() {
    let mut all = vec![
        Value::Empty,
        Value::from(f64::NAN),
        Value::text("b"),
        Value::text("a"),
        Value::from(true),
        Value::from(false),
        Value::text("10"),
        Value::from(2),
        Value::from(-0.5),
    ];
    all.sort();
    let shown: Vec<String> = all.iter().map(ToString::to_string).collect();
    assert_eq!(
        shown,
        ["-0.5", "2", "10", "false", "true", "a", "b", "—", ""]
    );
}

#[test]
fn minus_zero_reads_zero() {
    assert_eq!(Finite::new(-0.0), Some(Finite::ZERO));
    assert_eq!(Value::from(-0.0), Value::from(0));
    assert_eq!(Value::text("-0").number(), Some(Number::Whole(0)));
    assert_eq!(fixed(-0.004, 2), "0.00");
}

#[test]
fn places_in_a_format_are_places_not_a_cut() {
    let price = Finite::new(119.58).unwrap_or_default();
    assert_eq!(format!("{price:.2}"), "119.58");
    assert_eq!(format!("{price:.0}"), "120");
    assert_eq!(format!("{price:>8.1}|"), "   119.6|");
    assert_eq!(
        format!("{:.2}", Finite::new(-0.001).unwrap_or_default()),
        "0.00"
    );
    assert_eq!(format!("{:.2}", Value::from(7)), "7.00");
    assert_eq!(format!("{:<5}|", Value::from(7)), "7    |");
}
