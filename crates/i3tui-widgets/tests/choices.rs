//! A radio group keeps its choice until another option is picked.
use i3tui_widgets::choice::{Choices, Pick};

#[test]
fn space_on_the_chosen_radio_keeps_it_chosen() {
    let mut level = Choices::new(["error", "warn", "info"], Pick::One);
    level.step(1);
    level.toggle();
    assert_eq!(level.chosen(), ["warn"]);
    level.toggle();
    assert_eq!(level.chosen(), ["warn"], "a second Space keeps it");
    level.step(1);
    level.toggle();
    assert_eq!(level.chosen(), ["info"], "picking another moves it");
    level.choose_all(false);
    assert_eq!(level.chosen(), Vec::<&str>::new(), "n still clears it");
}

#[test]
fn space_on_a_chosen_check_still_takes_it_off() {
    let mut tags = Choices::new(["a", "b"], Pick::Many);
    tags.toggle();
    tags.toggle();
    assert_eq!(tags.chosen(), Vec::<&str>::new());
}
