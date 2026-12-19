//! `ThemeProvider` and the `ThemeSwitch` it gives.

#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::Cell;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Handled, KeyCode, State, Text, component};
use i3tui_theme::{Theme, ThemeProvider, ThemeSwitch, use_theme};

fn named(name: &str) -> Theme {
    Theme::named(name).unwrap_or_else(|| panic!("{name} is built in"))
}

fn label(theme: &Theme) -> &'static str {
    ["i3tui", "tron", "bootstrap-light"]
        .into_iter()
        .find(|name| *theme == named(name))
        .unwrap_or("other")
}

fn shows(cx: &mut Cx, _: &()) -> Element {
    let theme = use_theme(cx);
    let switch = cx.use_context::<ThemeSwitch>();
    Element::from(Text::new(label(&theme)))
        .focusable(true)
        .on_key(move |key| {
            let Some(switch) = switch else {
                return Handled::No;
            };
            match key.code {
                KeyCode::Char('l') => switch.set("bootstrap-light"),
                KeyCode::Char('x') => switch.set("no such theme"),
                _ => return Handled::No,
            }
            Handled::Yes
        })
}

thread_local! {
    static GIVEN: Cell<Option<State<&'static str>>> = const { Cell::new(None) };
}

fn host(cx: &mut Cx, _: &()) -> Element {
    let given = cx.use_state(|| "i3tui");
    GIVEN.with(|g| g.set(Some(given)));
    ThemeProvider::new(named(given.get()))
        .child(component(shows, ()))
        .into()
}

#[test]
fn a_switch_changes_the_theme_until_the_given_one_changes() {
    let mut t = TestApp::new(component(host, ())).size(20, 1);
    assert_eq!(t.screen(), "i3tui");
    assert!(t.mounted("root/host/shows"), "it adds nothing to paths");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('x'));
    assert_eq!(t.screen(), "i3tui", "an unknown name changes nothing");
    t.press(KeyCode::Char('l'));
    assert_eq!(t.screen(), "bootstrap-light");
    let given = GIVEN.with(Cell::get).unwrap_or_else(|| unreachable!());
    given.set("tron");
    t.frame();
    assert_eq!(t.screen(), "tron", "a new theme from above wins");
}
