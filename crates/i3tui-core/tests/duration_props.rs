//! A duration is read and written one way: what `duration::format`
//! writes reads back as the same duration, a timer's span as the same
//! span, and no text read as one panics or passes the longest.

use std::time::Duration;

use i3tui_core::command::TimerSpan;
use i3tui_core::duration::{self, LONGEST, Unit};
use proptest::prelude::*;

fn time() -> impl Strategy<Value = Duration> {
    let most = u64::try_from(LONGEST.as_nanos()).unwrap_or(u64::MAX);
    prop_oneof![
        (0..=most).prop_map(Duration::from_nanos),
        (0..=most / 1_000_000).prop_map(Duration::from_millis),
        (0..=LONGEST.as_secs()).prop_map(Duration::from_secs),
        Just(LONGEST),
        Just(Duration::ZERO),
    ]
}

/// Text made of what a duration is written with, and what it is not.
fn text() -> impl Strategy<Value = String> {
    prop_oneof![
        "[0-9.]{0,25}(ms|s|m|h|d|y|e|)( [0-9.]{0,25}(ms|s|m|h|d|))?",
        "[0-9.hmsd +\\-eE]{0,30}",
        "\\PC{0,20}",
    ]
}

proptest! {
    #[test]
    fn a_duration_written_reads_back_as_itself(time in time()) {
        let text = duration::format(time);
        prop_assert_eq!(duration::parse(&text), Ok(time), "{}", text);
        for bare in [Unit::Millis, Unit::Minutes] {
            prop_assert_eq!(duration::parse_bare(&text, bare), Ok(time), "{}", text);
        }
    }

    #[test]
    fn no_text_read_as_a_duration_panics_or_passes_the_longest(text in text()) {
        for bare in [Unit::Millis, Unit::Seconds, Unit::Minutes, Unit::Hours, Unit::Days] {
            if let Ok(time) = duration::parse_bare(&text, bare) {
                prop_assert!(time <= LONGEST, "{}", text);
                // And it is written as what reads the same.
                prop_assert_eq!(duration::parse(&duration::format(time)), Ok(time));
            }
        }
    }

    #[test]
    fn a_timer_span_written_reads_back_as_itself(secs in 1..=LONGEST.as_secs(), up: bool) {
        let span = TimerSpan { up, secs };
        let text = span.to_string();
        prop_assert_eq!(TimerSpan::parse(&text), Some(span), "{}", text);
    }

    #[test]
    fn timeoutlen_reads_any_time_it_is_written_as(time in time()) {
        let millis = Duration::from_millis(u64::try_from(time.as_millis()).unwrap_or(u64::MAX));
        let text = format!("timeoutlen {}\n", duration::format(millis));
        let config = i3tui_core::config::Config::parse(&text);
        prop_assert_eq!(
            config.map(|config| config.timeoutlen),
            Ok(u64::try_from(millis.as_millis()).unwrap_or(u64::MAX))
        );
    }
}
