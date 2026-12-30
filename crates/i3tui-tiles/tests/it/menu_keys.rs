//! The menu by the keyboard: across the drop-downs both ways, Up and
//! Down on its bar, and its letters underlined where they are drawn.

use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{Component, Components, Manager, MenuEntry};
use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::style::Modifier;

use crate::support::{Registry, manager, press, screen, terminal};

fn click(m: &mut Manager, column: u16, row: u16) {
    let _ = terminal(m, 80, 24);
    m.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

/// Where `text` is on the screen, in cells: its column and row.
fn find(shown: &str, text: &str) -> (u16, u16) {
    shown
        .lines()
        .enumerate()
        .find_map(|(row, line)| {
            line.find(text).map(|at| {
                let column = i3tui_text::cells::width(&line[..at]);
                (column.get(), u16::try_from(row).unwrap_or(0))
            })
        })
        .unwrap_or_else(|| panic!("no {text} on the screen: {shown}"))
}

/// The menu open, WORKSPACES dropped down.
fn workspaces() -> Manager {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    click(&mut m, 1, 0);
    let shown = screen(&mut m, 80, 24);
    let (x, y) = find(&shown, "WORKSPACES");
    click(&mut m, x + 1, y);
    assert!(screen(&mut m, 80, 24).contains("Rename"), "dropped down");
    m
}

#[test]
fn left_in_a_drop_down_drops_the_menu_before() {
    let mut m = workspaces();
    // Across to MODES, then back.
    press(&mut m, "j l");
    assert!(screen(&mut m, 80, 24).contains("RESIZE"), "MODES");
    press(&mut m, "h");
    let shown = screen(&mut m, 80, 24);
    assert!(
        shown.contains("Rename") && !shown.contains("RESIZE"),
        "WORKSPACES dropped down again: {shown}"
    );
}

#[test]
fn up_on_the_bar_drops_its_menu_down_and_never_moves_across() {
    let mut m = workspaces();
    // Back to the bar, on WORKSPACES.
    press(&mut m, "Escape");
    assert!(!screen(&mut m, 80, 24).contains("Rename"), "on the bar");
    press(&mut m, "Up");
    assert!(
        screen(&mut m, 80, 24).contains("Rename"),
        "WORKSPACES dropped down"
    );
}

/// The test host, with a menu of its own on the bar whose title has a
/// wide glyph before its letter.
struct Wide;

impl Components for Wide {
    fn names(&self) -> Vec<String> {
        Registry.names()
    }

    fn default_name(&self) -> String {
        Registry.default_name()
    }

    fn title(&self, name: &str) -> Option<String> {
        Registry.title(name)
    }

    fn create(
        &mut self,
        name: &str,
        saved: Option<&serde_json::Value>,
    ) -> Option<Box<dyn Component>> {
        Registry.create(name, saved)
    }

    fn menu(&self) -> Vec<(String, Vec<MenuEntry>)> {
        vec![(
            "🙂ZED".to_owned(),
            vec![MenuEntry {
                label: "Detach".to_owned(),
                key: String::new(),
                action: ":host detach".to_owned(),
            }],
        )]
    }
}

#[test]
fn a_letter_after_a_wide_glyph_is_underlined_where_it_is_drawn() {
    let mut m = Manager::new(crate::support::i3_config(), Box::new(Wide));
    press(&mut m, "$mod+Return");
    click(&mut m, 1, 0);
    let terminal = terminal(&mut m, 80, 24);
    let buffer = terminal.backend().buffer();
    let Some((x, y)) = (0..24u16)
        .flat_map(|y| (0..79u16).map(move |x| (x, y)))
        .find(|&(x, y)| buffer[(x, y)].symbol() == "Z" && buffer[(x + 1, y)].symbol() == "E")
    else {
        panic!("ZED on the bar");
    };
    assert!(
        buffer[(x, y)].modifier.contains(Modifier::UNDERLINED),
        "Z underlined"
    );
    assert!(
        !buffer[(x - 1, y)].modifier.contains(Modifier::UNDERLINED),
        "not the space before it"
    );
}

#[test]
fn a_click_on_a_dimmed_item_leaves_the_menu_open() {
    // A pane typed into from the start: no key of its goes to NORMAL.
    let mut m = manager();
    assert!(m.open(Some("typed")).is_some());
    click(&mut m, 1, 0);
    let shown = screen(&mut m, 80, 24);
    // The first of PANE's own, not the bar's title.
    let (x, y) = find(&shown, "MODES            ");
    click(&mut m, x + 1, y);
    let shown = screen(&mut m, 80, 24);
    let (x, y) = find(&shown, "NORMAL");
    click(&mut m, x + 1, y);
    assert!(m.overlay_open(), "nothing to pick at {x},{y}: {shown}");
    click(&mut m, 70, 20);
    assert!(!m.overlay_open(), "a click off it closes it");
}
