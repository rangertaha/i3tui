//! The badge: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=badge` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!("badge", Badge::new("new"));

use i3tui_components::Badge;
use i3tui_theme::Variant;

fn shown(badge: Badge) -> String {
    app(badge, 30, 1).screen().trim().to_owned()
}

/// A count's letter comes from its variant; Primary and Secondary
/// have none.
#[test]
fn a_counts_letter_is_its_variants() {
    for (variant, want) in [
        (Variant::Info, "I:12"),
        (Variant::Danger, "E:12"),
        (Variant::Warning, "W:12"),
        (Variant::Success, "S:12"),
        (Variant::Primary, "12"),
        (Variant::Secondary, "12"),
    ] {
        assert_eq!(
            shown(Badge::count(12).variant(variant)),
            want,
            "{variant:?}"
        );
    }
}

/// A letter given wins over the variant's, and `None` drops it.
#[test]
fn a_letter_given_wins() {
    assert_eq!(shown(Badge::count(4).letter('U')), "U:4");
    assert_eq!(
        shown(Badge::count(4).variant(Variant::Danger).letter(None)),
        "4"
    );
}

/// Past its max a count shows `max+`, up to the largest count there is.
#[test]
fn a_count_past_its_max_shows_plus() {
    assert_eq!(shown(Badge::count(100)), "99+");
    assert_eq!(shown(Badge::count(99)), "99");
    assert_eq!(shown(Badge::count(u64::MAX).max(9).letter('N')), "N:9+");
    assert_eq!(shown(Badge::count(0).max(0)), "0");
}

/// A text badge is only its words, whatever the variant.
#[test]
fn a_text_badge_is_its_words() {
    assert_eq!(
        shown(Badge::new("passing").variant(Variant::Success)),
        "passing"
    );
}
