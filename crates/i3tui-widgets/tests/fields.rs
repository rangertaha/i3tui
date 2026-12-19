//! A record's fields keep their lines in sight: no blank rows below while
//! lines above are hidden.
mod host;

use i3tui_tiles::{NoApp, Theme};
use i3tui_widgets::fields::{FieldList, Layout};

fn fields() -> FieldList<NoApp> {
    let fields = (0..20)
        .map(|n| (format!("f{n}"), format!("v{n}")))
        .collect();
    FieldList::new(fields, Layout::List, Theme::default())
}

#[test]
fn a_pane_grown_shows_the_fields_above_again() {
    let mut manager = host::host(fields(), None);
    let _ = host::screen(&mut manager, 60, 8);
    host::press(&mut manager, "i");
    for _ in 0..19 {
        host::press(&mut manager, "j");
        let _ = host::screen(&mut manager, 60, 8);
    }
    let screen = host::screen(&mut manager, 60, 40).join("\n");
    assert!(screen.contains("v0"), "{screen}");
    assert!(screen.contains("v19"), "{screen}");
}

#[test]
fn a_layout_with_fewer_lines_shows_its_first_line() {
    let mut manager = host::host(fields(), None);
    let _ = host::screen(&mut manager, 60, 16);
    host::press(&mut manager, "i");
    for _ in 0..19 {
        host::press(&mut manager, "j");
        let _ = host::screen(&mut manager, 60, 16);
    }
    host::press(&mut manager, "z v");
    let screen = host::screen(&mut manager, 60, 16).join("\n");
    assert!(screen.contains("v0"), "{screen}");
}
