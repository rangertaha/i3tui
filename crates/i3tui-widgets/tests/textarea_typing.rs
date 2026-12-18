//! Typing into a text area whose app hands it its text back.
mod host;

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_tiles::{NoApp, Theme};
use i3tui_widgets::textarea::{TextArea, TextAreaWidget};

#[test]
fn text_set_while_typing_keeps_each_character_in_order() {
    let widget: TextAreaWidget<NoApp> = TextAreaWidget::new(TextArea::new(""), Theme::default());
    let kept = Rc::new(RefCell::new(String::new()));
    let seen = Rc::clone(&kept);
    // The app keeps the text and hands it back after every key.
    let mut manager = host::host(
        widget,
        Some(Box::new(move |widget: &mut TextAreaWidget<NoApp>| {
            let text = widget.text().text();
            widget.set_text(&text);
            *seen.borrow_mut() = text;
        })),
    );
    host::press(&mut manager, "i i");
    host::type_in(&mut manager, "abc");
    assert_eq!(*kept.borrow(), "abc");
    assert!(
        host::screen(&mut manager, 40, 8)
            .iter()
            .any(|row| row.contains("abc")),
        "the text drawn as typed"
    );
}
