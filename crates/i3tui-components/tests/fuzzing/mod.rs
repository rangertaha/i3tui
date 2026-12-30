//! What the fuzz tests share: random text, numbers, times, keys and
//! scripts, and the run that checks a component after one.

// Each test crate uses only some of these.
#![allow(dead_code)]

use std::time::Duration;

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use i3tui_components::Look;
use i3tui_kernel::testing::compose::{Violation, check};
use i3tui_kernel::testing::{Step, TestApp};
use i3tui_kernel::{Element, KeyCode, Mods, Provider};
use i3tui_theme::Theme;
use proptest::prelude::*;

/// Text that has broken drawing before: empty, wide, joined, combining,
/// control characters, and long.
pub(crate) fn text() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        // Typed text that says `inf` or `nan` isn't a number gone wrong.
        "[a-z ]{1,12}".prop_filter("reads as a broken number", |s| bad_number(s).is_none()),
        Just("漢字かな交じり文".to_owned()),
        Just("👍🏽👨‍👩‍👧 ok".to_owned()),
        Just("e\u{301}a\u{308}\u{200b}".to_owned()),
        Just("tab\there\x1b[31mred\r\n".to_owned()),
        Just("x".repeat(400)),
        Just("مرحبا".to_owned()),
    ]
}

/// Numbers that have broken drawing before.
pub(crate) fn number() -> impl Strategy<Value = f64> {
    prop_oneof![
        Just(f64::NAN),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
        Just(-0.0),
        Just(0.0),
        Just(f64::MAX),
        Just(f64::MIN),
        Just(f64::MIN_POSITIVE),
        Just(-1e-9),
        Just(1e300),
        -1e6..1e6f64,
        -1.0..1.0f64,
    ]
}

/// A time near a fixed noon, or one far off.
pub(crate) fn time() -> impl Strategy<Value = NaiveDateTime> {
    let noon = NaiveDate::from_ymd_opt(2026, 12, 19)
        .and_then(|d| d.and_hms_opt(12, 0, 0))
        .unwrap_or_default();
    prop_oneof![
        (-600i64..600).prop_map(move |m| noon + TimeDelta::minutes(m)),
        Just(NaiveDateTime::MIN),
        Just(NaiveDateTime::MAX),
        Just(noon),
    ]
}

pub(crate) fn date() -> impl Strategy<Value = NaiveDate> {
    prop_oneof![
        (0i64..800).prop_map(
            |d| NaiveDate::from_ymd_opt(2026, 1, 1).unwrap_or_default() + TimeDelta::days(d)
        ),
        Just(NaiveDate::MIN),
        Just(NaiveDate::MAX),
    ]
}

pub(crate) fn key() -> impl Strategy<Value = Step> {
    let code = prop_oneof![
        Just(KeyCode::Up),
        Just(KeyCode::Down),
        Just(KeyCode::Left),
        Just(KeyCode::Right),
        Just(KeyCode::Home),
        Just(KeyCode::End),
        Just(KeyCode::PageUp),
        Just(KeyCode::PageDown),
        Just(KeyCode::Enter),
        Just(KeyCode::Esc),
        Just(KeyCode::Tab),
        Just(KeyCode::BackTab),
        Just(KeyCode::Backspace),
        Just(KeyCode::Delete),
        Just(KeyCode::Char(' ')),
        Just(KeyCode::Char('/')),
        Just(KeyCode::Char('?')),
        Just(KeyCode::Char('m')),
        prop::sample::select(
            "hjklgGnNdyuzZoOxXsSaAcCvVrRpPeEfFtTbBwWiIqQ+-=<>[]{}.,:;*%$0123456789"
                .chars()
                .collect::<Vec<_>>()
        )
        .prop_map(KeyCode::Char),
    ];
    let mods = prop_oneof![
        4 => Just(Mods::NONE),
        1 => Just(Mods::SHIFT),
        1 => Just(Mods::CTRL),
        1 => Just(Mods::ALT),
    ];
    (code, mods).prop_map(|(c, m)| Step::Key(c, m))
}

pub(crate) fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        6 => key(),
        2 => (0u16..130, 0u16..45).prop_map(|(x, y)| Step::Click(x, y)),
        1 => (0u16..130, 0u16..45, any::<bool>()).prop_map(|(x, y, down)| Step::Wheel { x, y, down }),
        1 => (0u16..130, 0u16..45).prop_map(|(w, h)| Step::Resize(w, h)),
        1 => text().prop_map(Step::Type),
        1 => (1u64..5000).prop_map(|ms| Step::Advance(Duration::from_millis(ms))),
        1 => any::<bool>().prop_map(Step::WindowFocus),
    ]
}

/// A script: a starting size and what's done.
pub(crate) fn script() -> impl Strategy<Value = (u16, u16, Vec<Step>)> {
    (
        prop_oneof![Just(0u16), Just(1), Just(2), 0u16..130],
        prop_oneof![Just(0u16), Just(1), Just(2), 0u16..45],
        prop::collection::vec(step(), 0..24),
    )
}

/// Words on the screen that are a number gone wrong: NaN, inf, or a
/// zero with a minus.
pub(crate) fn bad_number(screen: &str) -> Option<String> {
    let mut last = "";
    for word in screen.split(|c: char| c.is_whitespace() || "│|()[]/,".contains(c)) {
        // As Rust writes them: `NaN`, `inf`, `-inf`. `INF`, a log's `INFO`
        // cut short, isn't one.
        let alpha: String = word
            .trim_start_matches(['-', '+'])
            .chars()
            .take_while(|c| c.is_alphabetic())
            .collect();
        if matches!(
            alpha.as_str(),
            "NaN" | "nan" | "inf" | "infinity" | "Infinity"
        ) {
            return Some(word.to_owned());
        }
        // `+3 -0` counts lines added and taken away, and `@@ -0,0` is a
        // hunk at the start of an empty file.
        let counted = last == "@@"
            || (last.starts_with('+') && last[1..].chars().all(|c| c.is_ascii_digit()));
        last = word;
        if let Some(rest) = word.strip_prefix('-').filter(|_| !counted) {
            let digits: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
                .collect();
            if !digits.is_empty()
                && digits.chars().any(|c| c.is_ascii_digit())
                && digits.chars().all(|c| matches!(c, '0' | '.' | ','))
            {
                return Some(word.to_owned());
            }
        }
    }
    None
}

thread_local! {
    /// Set while a script runs, when a panic is caught and kept.
    static STEPPING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Sets `STEPPING` back however a run ends, a panic included, so
/// proptest's report of it prints.
struct Stepped;

impl Drop for Stepped {
    fn drop(&mut self) {
        STEPPING.with(|s| s.set(false));
    }
}

/// A known gap a run lets by.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gap {
    /// It reads files on a thread of its own: built again, it may not have
    /// read them yet, so a second build drawing another screen isn't a
    /// fault; nor is a click landing on a part the read just drew inside
    /// it.
    Reading,
    /// A resize there and back may move its view. A terminal rewraps what
    /// it holds at each width, so its scrollback moves by nature, and a
    /// folder is read again after a resize.
    Crossing,
    /// A click on a button moves the focus elsewhere on purpose: a press
    /// on a form's submit goes to the first field that failed, and a
    /// stepper's Back on the second step turns itself off.
    ClickMovesFocus,
}

/// Runs `root` through the script and checks it, a resize there and back
/// included, down to a cell wide.
pub(crate) fn run(root: Element, script: (u16, u16, Vec<Step>)) -> Result<(), TestCaseError> {
    run_with(root, script, &[])
}

/// [`run`], letting by the gaps in `allow`.
pub(crate) fn run_with(
    root: Element,
    (w, h, steps): (u16, u16, Vec<Step>),
    allow: &[Gap],
) -> Result<(), TestCaseError> {
    // A panic in a step is caught and reported with the case, so it
    // needn't print. Proptest's own report still does.
    static QUIET: std::sync::Once = std::sync::Once::new();
    QUIET.call_once(|| {
        let shown = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !STEPPING.with(std::cell::Cell::get) {
                shown(info);
            }
        }));
    });
    STEPPING.with(|s| s.set(true));
    let stepped = Stepped;
    let look = Look {
        plain: false,
        still: true,
    };
    let root: Element = Provider::new(Theme::default())
        .child(Provider::new(look).child(root))
        .into();
    let mut t = TestApp::new(root).size(w, h);
    for step in steps {
        t.apply(step);
    }
    let checked = check(&mut t);
    drop(stepped);
    let checked = checked.or_else(|v| match &v {
        // Built again it hadn't read as much, or there was no room to draw
        // what it read, so nothing of it takes the focus.
        Violation::NotRepeatable { .. } | Violation::ClickTab { got: None, .. }
            if allow.contains(&Gap::Reading) =>
        {
            Ok(())
        }
        // What it read landed between the look and the click, and drew a
        // part of its own inside it, which the click found.
        Violation::ClickTab {
            path,
            got: Some(got),
            ..
        } if allow.contains(&Gap::Reading) && got.starts_with(&format!("{path}/")) => Ok(()),
        Violation::Crossing { .. } if allow.contains(&Gap::Crossing) => Ok(()),
        Violation::ClickTab { .. } if allow.contains(&Gap::ClickMovesFocus) => Ok(()),
        _ => Err(v),
    });
    if let Err(v) = checked {
        return Err(TestCaseError::fail(format!("{v}\n{}", t.screen())));
    }
    // What the kernel draws in place of a container that rendered
    // itself again and again in one frame.
    if t.screen().contains("render loop") {
        return Err(TestCaseError::fail(format!(
            "a render loop\n{}",
            t.screen()
        )));
    }
    if let Some(word) = bad_number(&t.screen()) {
        return Err(TestCaseError::fail(format!(
            "drew {word:?}\n{}",
            t.screen()
        )));
    }
    Ok(())
}

pub(crate) fn config() -> ProptestConfig {
    ProptestConfig {
        // PROPTEST_CASES set runs more, for a longer hunt.
        cases: if std::env::var_os("PROPTEST_CASES").is_some() {
            ProptestConfig::default().cases
        } else {
            48
        },
        // A case that failed is kept beside the test, in a
        // `.proptest-regressions` file to commit, and tried first after.
        ..ProptestConfig::default()
    }
}
