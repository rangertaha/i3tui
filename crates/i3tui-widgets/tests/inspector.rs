//! Opening and closing the inspector's containers, and copying a path.
mod host;
use i3tui_widgets::inspector::Inspector;
use serde_json::json;

#[test]
fn opening_every_container_keeps_the_cursor_on_its_member() {
    let mut inspector = Inspector::new(json!({"a": {"x": 1}, "b": 2}));
    inspector.step(2);
    assert_eq!(inspector.path_text(), "b");
    inspector.open_all();
    assert_eq!(inspector.path_text(), "b");
}

/// The effects of `Y` pressed in the pane: `i` first goes into it.
fn copy_path_from(steps: isize) -> (Vec<i3tui_tiles::Effect>, Option<String>) {
    use i3tui_tiles::{Event, NoApp, Theme};
    use i3tui_widgets::inspector::InspectorWidget;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let mut inspector = Inspector::new(json!({"a": {"x": 1}, "b": 2}));
    inspector.step(steps);
    let widget: InspectorWidget<NoApp> = InspectorWidget::new(inspector, Theme::default());
    let mut manager = host::host(widget, None);
    host::press(&mut manager, "i");
    let effects = manager.update(Event::Key(KeyEvent::new(
        KeyCode::Char('Y'),
        KeyModifiers::SHIFT,
    )));
    (effects, manager.message().map(str::to_owned))
}

#[test]
fn copying_the_root_s_path_copies_nothing_and_says_so() {
    let (effects, said) = copy_path_from(0);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, i3tui_tiles::Effect::Copy(_))),
        "{effects:?}"
    );
    assert!(
        said.as_deref().is_some_and(|said| said.contains("no path")),
        "{said:?}"
    );
}

#[test]
fn copying_a_member_s_path_copies_it() {
    let (effects, _) = copy_path_from(2);
    assert!(
        effects.contains(&i3tui_tiles::Effect::Copy("b".to_owned())),
        "{effects:?}"
    );
}
