//! The quit dialog around an app: what it asks, its keys, and where focus
//! goes after.
#![allow(clippy::unwrap_used, reason = "tests")]

use i3tui_components::{Button, Card, Input, Overlays, QuitAsk};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Kernel, KeyCode, Mods, Provider};
use i3tui_runtime::Runtime;

fn app(rt: &Runtime, root: impl Into<Element>) -> TestApp {
    let mut kernel = Kernel::new();
    kernel.module(Overlays).unwrap();
    let root: Element = Provider::new(rt.clone()).child(QuitAsk::new(root)).into();
    let mut t = TestApp::from_kernel(kernel, root).size(80, 20);
    t.frame();
    t
}

fn form() -> Element {
    Card::new()
        .child(Button::new("One"))
        .child(Input::new("").placeholder("name"))
        .child(Button::new("Three"))
        .into()
}

#[test]
fn stay_gives_focus_back_and_a_second_quit_quits() {
    let rt = Runtime::new();
    let mut t = app(&rt, form());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    let before = t.focused();
    assert!(before.as_deref().is_some_and(|p| p.contains("Input")));
    let work = rt.begin("fills.csv", "upload");
    assert!(rt.ask_quit());
    t.frame();
    assert!(t.screen().contains("fills.csv  upload"), "{}", t.screen());
    // Esc is Stay, and typing goes back where it was.
    t.press(KeyCode::Esc);
    assert!(!rt.asking() && !rt.quit_confirmed());
    assert_eq!(t.focused(), before);
    t.press(KeyCode::Char('q'));
    assert!(t.screen().contains("q▏"), "{}", t.screen());
    // Asked again, a q in the dialog quits.
    assert!(rt.ask_quit());
    t.frame();
    t.press_with(KeyCode::Char('c'), Mods::CTRL);
    assert!(rt.quit_confirmed());
    drop(work);
}
