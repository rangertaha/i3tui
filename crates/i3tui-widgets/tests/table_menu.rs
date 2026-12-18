//! Clicks on the table menu's lines.
use i3tui_tiles::{Chord, Key, Theme};
use i3tui_widgets::table::{Event, Source, Tab, Table};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use serde_json::json;

fn screen(table: &mut Table, width: u16, height: u16) -> Vec<String> {
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    table.render(area, &mut buf);
    (0..height)
        .map(|y| (0..width).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect()
}

fn at(lines: &[String], needle: &str) -> Position {
    let Some(y) = lines.iter().position(|line| line.contains(needle)) else {
        panic!("{needle} drawn: {lines:#?}");
    };
    let x = lines[y][..lines[y].find(needle).unwrap_or(0)]
        .chars()
        .count();
    Position::new(u16::try_from(x).unwrap_or(0), u16::try_from(y).unwrap_or(0))
}

#[test]
fn a_click_on_the_second_source_picks_it() {
    let mut table = Table::new(Theme::default());
    assert_eq!(
        table.apply(&json!({"schema": {"columns": [{"key": "a"}]}}), "09:00:00"),
        Ok(())
    );
    table.set_input(vec!["JSON lines to: feed".to_owned()]);
    table.set_sources(vec![
        Source {
            name: "tail".to_owned(),
            detail: "pid 7".to_owned(),
            script: None,
            in_pane: false,
        },
        Source {
            name: "market.py".to_owned(),
            detail: "pid 9".to_owned(),
            script: None,
            in_pane: true,
        },
    ]);
    table.open_menu(Tab::Input);
    let lines = screen(&mut table, 80, 16);
    table.click(at(&lines, "● market.py"));
    table.key(Chord::plain(Key::Enter));
    assert_eq!(
        table.take_events(),
        vec![Event::Source {
            source: 1,
            edit: false
        }],
        "Enter on the source clicked"
    );
}

#[test]
fn a_click_on_a_scrolled_columns_list_hides_the_column_clicked() {
    let columns: Vec<_> = (0..30)
        .map(|n| json!({"key": format!("c{n:02}"), "name": format!("Col{n:02}")}))
        .collect();
    let mut table = Table::new(Theme::default());
    assert_eq!(
        table.apply(&json!({"schema": {"columns": columns}}), "09:00:00"),
        Ok(())
    );
    table.open_menu(Tab::Columns);
    // Down to the 26th column: the list scrolls.
    for _ in 0..25 {
        table.key(Chord::plain(Key::Char('j')));
    }
    let lines = screen(&mut table, 72, 16);
    let menu: Vec<String> = lines.iter().skip(4).cloned().collect();
    assert!(
        !menu.iter().any(|line| line.contains("Col00")),
        "scrolled: {lines:#?}"
    );
    let first_shown = menu
        .iter()
        .find_map(|line| {
            let at = line.find("Col")?;
            Some(line[at..at + 5].to_owned())
        })
        .unwrap_or_default();
    let mut spot = at(&menu, &first_shown);
    spot.y += 4;
    table.click(spot);
    let key = format!("c{}", &first_shown[3..]);
    assert!(
        table.model().is_hidden(&key),
        "clicked {first_shown}; hidden instead: {:?}",
        table
            .model()
            .order()
            .iter()
            .filter(|k| table.model().is_hidden(k))
            .collect::<Vec<_>>()
    );
}

#[test]
fn shifted_letters_in_the_menu_are_not_their_lower_case_keys() {
    let mut table = Table::new(Theme::default());
    assert_eq!(
        table.apply(&json!({"schema": {"columns": [{"key": "a"}]}}), "09:00:00"),
        Ok(())
    );
    assert_eq!(
        table.apply(
            &json!({"alert": {"level": "warn", "text": "halted"}}),
            "09:01:00"
        ),
        Ok(())
    );
    table.open_menu(Tab::Alerts);
    // Shift+c is C: not c, which clears the alerts.
    table.key(Chord::plain(Key::Char('c')).shifted());
    assert_eq!(table.model().alerts.len(), 1, "C cleared the alerts");
    // Nor are Shift+q and Shift+m q and m, which close the menu.
    table.key(Chord::plain(Key::Char('q')).shifted());
    table.key(Chord::plain(Key::Char('m')).shifted());
    assert!(table.has_popup(), "Q or M closed the menu");
}

#[test]
fn the_actions_list_scrolls_to_the_one_on_and_a_click_runs_the_one_shown() {
    let keys = ['b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'l', 'n'];
    let actions: Vec<_> = keys
        .iter()
        .map(|key| json!({"key": key.to_string(), "name": format!("Act{key}")}))
        .collect();
    let mut table = Table::new(Theme::default());
    assert_eq!(
        table.apply(
            &json!({"schema": {"columns": [{"key": "t"}], "actions": actions}}),
            "09:00:00"
        ),
        Ok(())
    );
    assert_eq!(
        table.apply(&json!({"rows": [{"key": "r", "t": "x"}]}), "09:00:00"),
        Ok(())
    );
    table.key(Chord::plain(Key::Char('j')));
    table.key(Chord::plain(Key::Char('a')));
    // Down to the last action, more than the popup has rows for.
    for _ in 1..keys.len() {
        table.key(Chord::plain(Key::Char('j')));
    }
    let lines = screen(&mut table, 40, 8);
    let spot = at(&lines, "n - Actn");
    table.click(spot);
    let ran: Vec<char> = table
        .take_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Action { action, .. } => Some(action),
            _ => None,
        })
        .collect();
    assert_eq!(ran, ['n'], "the action clicked");
}

#[test]
fn the_alerts_tab_in_a_short_table_draws_inside_it() {
    let mut table = Table::new(Theme::default());
    assert_eq!(
        table.apply(&json!({"schema": {"columns": [{"key": "a"}]}}), "09:00:00"),
        Ok(())
    );
    table.open_menu(Tab::Alerts);
    // The table at the bottom of the screen, no row below it to draw on.
    for height in 1..=4 {
        let lines = screen(&mut table, 40, height);
        assert_eq!(lines.len(), usize::from(height));
    }
}
