//! A form in a pane: its own keys, and every other key its field's.
mod host;

use i3tui_tiles::{NoApp, Theme};
use i3tui_widgets::form::{Field, Form, FormWidget};

fn form(fields: Vec<Field>) -> i3tui_tiles::Manager {
    let widget: FormWidget<NoApp> = FormWidget::new(Form::new(fields), Theme::default());
    host::host(widget, None)
}

fn shown(manager: &mut i3tui_tiles::Manager) -> String {
    host::screen(manager, 60, 14).join("\n")
}

#[test]
fn ctrl_r_shows_a_passphrase_typed_in_a_form() {
    let mut manager = form(vec![Field::password("pass", "Passphrase", 0)]);
    host::type_in(&mut manager, "sesame");
    assert!(!shown(&mut manager).contains("sesame"), "typed hidden");
    host::press(&mut manager, "Ctrl+r");
    let screen = shown(&mut manager);
    assert!(screen.contains("sesame"), "shown:\n{screen}");
}

#[test]
fn ctrl_w_and_ctrl_u_edit_a_line_in_a_form() {
    let mut manager = form(vec![Field::text("name", "Name")]);
    host::type_in(&mut manager, "ada lovelace");
    host::press(&mut manager, "Ctrl+w");
    let screen = shown(&mut manager);
    assert!(
        screen.contains("ada") && !screen.contains("lovelace"),
        "the last word gone:\n{screen}"
    );
    host::press(&mut manager, "Ctrl+u");
    host::type_in(&mut manager, "grace");
    let screen = shown(&mut manager);
    assert!(
        screen.contains("grace") && !screen.contains("ada"),
        "the line gone:\n{screen}"
    );
}

#[test]
fn delete_in_a_form_deletes_under_the_cursor() {
    let mut manager = form(vec![Field::text("name", "Name")]);
    host::type_in(&mut manager, "abcx");
    host::press(&mut manager, "Left Delete");
    host::type_in(&mut manager, "d");
    let screen = shown(&mut manager);
    assert!(
        screen.contains("abcd") && !screen.contains("abcdx"),
        "{screen}"
    );
}

#[test]
fn up_in_a_lines_field_goes_to_the_line_above() {
    let mut manager = form(vec![
        Field::text("title", "Title"),
        Field::lines("body", "Body"),
    ]);
    host::press(&mut manager, "Tab");
    host::type_in(&mut manager, "ab");
    host::press(&mut manager, "Enter");
    host::type_in(&mut manager, "cd");
    host::press(&mut manager, "Up");
    host::type_in(&mut manager, "X");
    let screen = shown(&mut manager);
    assert!(screen.contains("abX"), "typed on the line above:\n{screen}");
    // On its first line Up goes on to the field before.
    host::press(&mut manager, "Up");
    host::type_in(&mut manager, "qq");
    let screen = host::screen(&mut manager, 60, 14);
    assert!(
        screen
            .iter()
            .any(|row| row.contains("Title") && row.contains("qq")),
        "typed in the title:\n{}",
        screen.join("\n")
    );
}

#[test]
fn help_lists_a_field_s_own_keys_not_every_letter_passed_to_it() {
    let manager = form(vec![Field::text("name", "Name")]);
    let help: Vec<String> = manager
        .help()
        .into_iter()
        .filter(|row| row.tab == i3tui_tiles::HelpTab::Pane)
        .map(|row| format!("{} {}", row.keys, row.does))
        .collect();
    assert!(
        !help.iter().any(|row| row.starts_with("Ctrl+x ")),
        "{help:#?}"
    );
    assert!(
        help.iter().any(|row| row.starts_with("Ctrl+w ")),
        "{help:#?}"
    );
    assert!(help.len() < 40, "{help:#?}");
}

#[test]
fn which_key_lists_a_field_s_own_keys_not_every_letter_passed_to_it() {
    let mut manager = form(vec![Field::text("name", "Name")]);
    host::press(&mut manager, "$mod+o Tab");
    let screen = host::screen(&mut manager, 160, 50).join("\n");
    assert!(screen.contains("Ctrl+w"), "{screen}");
    assert!(!screen.contains("Ctrl+x"), "{screen}");
    assert!(!screen.contains("Alt+q"), "{screen}");
}

#[test]
fn an_error_stays_while_only_the_cursor_moves() {
    let mut form = Form::new(vec![Field::number("qty", "Qty", 0.0, 9.0)]);
    form.type_str("12");
    assert!(form.submit().is_err());
    assert!(form.key("Left".parse().unwrap_or_else(|_| panic!("Left reads"))));
    assert!(form.fields()[0].error().is_some(), "nothing changed");
    form.key("Delete".parse().unwrap_or_else(|_| panic!("Delete reads")));
    assert_eq!(form.fields()[0].error(), None, "the value changed");
}

#[test]
fn up_and_down_on_a_day_move_between_the_fields() {
    let mut manager = form(vec![
        Field::date("due", "Due", 0),
        Field::text("note", "Note"),
    ]);
    host::press(&mut manager, "Down");
    host::type_in(&mut manager, "qq");
    let screen = host::screen(&mut manager, 60, 14);
    assert!(
        screen
            .iter()
            .any(|row| row.contains("Note") && row.contains("qq")),
        "typed in the note:\n{}",
        screen.join("\n")
    );
    host::press(&mut manager, "Up PageUp");
    let screen = shown(&mut manager);
    assert!(screen.contains("1970-01-02"), "PageUp steps it:\n{screen}");
}

#[test]
fn ctrl_and_alt_chords_leave_a_choice_where_it_is() {
    let mut form = Form::new(vec![
        Field::slider("vol", "Volume", (0.0, 10.0, 1.0), 5.0),
        Field::radio("size", "Size", vec!["s", "m", "l"]),
        Field::checks("tags", "Tags", vec!["a", "b"]),
        Field::select("kind", "Kind", vec!["x", "y"]),
        Field::toggle("on", "On", false),
    ]);
    let Ok(before) = form.submit() else {
        panic!("the form is right as made");
    };
    for at in 0..5 {
        form.go_to(at);
        for key in ["Ctrl+h", "Ctrl+l", "Alt+Left", "Ctrl+Right", "Alt+h"] {
            let Ok(chord) = key.parse() else {
                panic!("{key} reads");
            };
            assert!(!form.key(chord), "{key} on field {at}");
        }
    }
    assert_eq!(form.submit(), Ok(before));
}
