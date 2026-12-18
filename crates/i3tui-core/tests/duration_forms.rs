//! A duration reads with spaces between its parts.

use std::time::Duration;

use i3tui_core::duration::parse;

#[test]
fn spaces_between_the_parts_of_a_duration_are_read() {
    assert_eq!(parse("1h 30m"), Ok(Duration::from_mins(90)));
    assert_eq!(parse("1h  30m 15s"), Ok(Duration::from_secs(5415)));
    assert_eq!(parse("1 h 30 m"), Ok(Duration::from_mins(90)));
    assert_eq!(parse("2m\t30.5s"), Ok(Duration::from_millis(150_500)));
}

#[test]
fn garbage_with_spaces_is_still_refused() {
    for bad in ["1 30m", "1h 30", "1h x", "h 30m", "1h 30m x", "1 2"] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn timeoutlen_reads_a_time_with_spaces_between_its_parts() {
    let read = |line: &str| i3tui_core::config::Config::parse(line).map(|config| config.timeoutlen);
    assert_eq!(read("timeoutlen 1s 500ms\n"), Ok(1500));
    assert_eq!(read("timeoutlen 1 s\n"), Ok(1000));
    assert_eq!(read("timeoutlen 250\n"), Ok(250));
    assert!(read("timeoutlen 1 2\n").is_err());
}

#[test]
fn a_mode_s_timeout_reads_a_time_with_spaces_between_its_parts() {
    let Ok(config) = i3tui_core::config::Config::parse(
        "mode \"x\" --timeout 1m 30s --colour #e0a030 {\n bindsym q mode \"default\"\n}\n",
    ) else {
        panic!("the mode reads");
    };
    let options = config.mode_options.get("x").copied().unwrap_or_default();
    assert_eq!(options.timeout, Some(Duration::from_secs(90)));
    assert!(options.colour.is_some());
}
