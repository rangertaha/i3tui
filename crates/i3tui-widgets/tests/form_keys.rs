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
