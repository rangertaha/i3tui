//! Numbers are digits alone, and a time has a longest: a sign or a time
//! past a hundred years is refused, never read as something else.

use i3tui_core::command::Command;
use i3tui_core::config::Config;
use i3tui_core::duration;

#[test]
fn a_number_with_a_sign_is_no_number() {
    for text in [
        "focus child +2",
        "scroll up +3",
        "notices go +1",
        "resize grow width +10 px",
    ] {
        assert!(text.parse::<Command>().is_err(), "{text}");
    }
    for line in ["min_width +20", "min_height +5"] {
        assert!(Config::parse(line).is_err(), "{line}");
    }
}

#[test]
fn a_time_past_a_hundred_years_is_refused() {
    assert!(duration::parse("36501d").is_err());
    assert!(duration::parse("5000000000000h").is_err());
    assert!("timer +40000d".parse::<Command>().is_err());
}
