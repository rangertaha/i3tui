//! What is drawn: the screen at 80 by 24 as snapshots, and the colours
//! that tell the focused pane and the focused container.

use i3tui_tiles::Theme;
use i3tui_tiles::testing::Driver as _;
use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::support::{manager, manager_with, ok, press, screen, terminal, type_in};

/// Draws `m` at 80 by 24 and holds the screen to the snapshot `name`.
fn snapshot(name: &str, m: &mut i3tui_tiles::Manager) {
    let terminal = terminal(m, 80, 24);
    insta::assert_snapshot!(name, terminal.backend());
}

/// The colour of the cell at `x`, `y` of what `m` draws at 80 by 24.
fn colour_at(m: &mut i3tui_tiles::Manager, x: u16, y: u16) -> Option<Color> {
    terminal(m, 80, 24).backend().buffer()[(x, y)].style().fg
}

/// The background of the cell at `x`, `y`.
fn background_at(m: &mut i3tui_tiles::Manager, x: u16, y: u16) -> Option<Color> {
    terminal(m, 80, 24).backend().buffer()[(x, y)].style().bg
}

/// Whether the cell at `x`, `y` is underlined.
fn underlined_at(m: &mut i3tui_tiles::Manager, x: u16, y: u16) -> bool {
    terminal(m, 80, 24).backend().buffer()[(x, y)]
        .modifier
        .contains(ratatui::style::Modifier::UNDERLINED)
}

#[test]
fn a_session_starts_empty_with_the_picker() {
    let mut m = manager();
    m.start();
    snapshot("start", &mut m);
}

#[test]
fn panes_are_tiled_in_splits_with_titles_and_the_scope_line() {
    let mut m = manager();
    press(
        &mut m,
        "$mod+Return $mod+Return $mod+v $mod+Return i a b $mod+Escape",
    );
    snapshot("tiling", &mut m);
}

#[test]
fn tabs_take_a_line_and_a_stack_a_line_a_pane() {
    let mut m = manager();
    press(
        &mut m,
        "$mod+Return $mod+Return $mod+v $mod+Return $mod+Return $mod+w $mod+h",
    );
    press(&mut m, "$mod+b $mod+Return $mod+Return Shift+s");
    snapshot("tabs_and_stack", &mut m);
}

#[test]
fn a_carousel_shows_one_pane_between_its_neighbours_titles() {
    let mut m = manager();
    // Four panes, a carousel of them, the second open.
    press(&mut m, "$mod+Return $mod+Return $mod+Return $mod+Return");
    assert!(m.run("layout carousel").is_ok());
    press(&mut m, "$mod+h $mod+h");
    snapshot("carousel", &mut m);
    // It turns: right twice, the fourth open; its left column holds the
    // three before it, its right none.
    press(&mut m, "$mod+l $mod+l");
    snapshot("carousel_turned", &mut m);
}

#[test]
fn a_carousels_open_card_is_boxed_all_round() {
    for config in ["", "focus_border box"] {
        let mut m = manager_with(config);
        press(&mut m, "$mod+Return $mod+Return $mod+Return $mod+Return");
        assert!(m.run("layout carousel").is_ok());
        press(&mut m, "$mod+h $mod+h");
        let rows: Vec<Vec<char>> = crate::support::screen(&mut m, 80, 14)
            .lines()
            .map(|row| row.chars().collect())
            .collect();
        // The open card: three fifths of 80 wide, in the middle.
        let (left, right) = (16, 63);
        let at = |x: usize, y: usize| rows[y].get(x).copied().unwrap_or(' ');
        assert!("┌╭".contains(at(left, 1)), "{config}: {}", at(left, 1));
        assert!("┐╮".contains(at(right, 1)), "{config}: {}", at(right, 1));
        assert!("└╰".contains(at(left, 13)), "{config}: {}", at(left, 13));
        assert!("┘╯".contains(at(right, 13)), "{config}: {}", at(right, 13));
        for y in 2..13 {
            assert_eq!(at(left, y), '│', "{config}: row {y}");
        }
    }
}

#[test]
fn a_long_pane_name_stops_short_of_its_top_right_corner() {
    for config in [
        "",
        "focus_lines heavy",
        "focus_lines double",
        "focus_border box",
    ] {
        for label in [
            "a name much longer than the pane is wide, past its corner",
            "日本語日本語日本語日本語日本語日本語日本語日本語",
        ] {
            let mut m = manager_with(config);
            press(&mut m, "$mod+Return $mod+Return $mod+h");
            ok(m.run(&format!("label {label}")), "a label");
            // Two panes side by side, 25 wide each: the left one's top
            // right corner at 24.
            let terminal = terminal(&mut m, 50, 10);
            let corner = terminal.backend().buffer()[(24, 1)].symbol().to_owned();
            assert!(
                "┐╮┓╗┬┳╦".contains(corner.as_str()) && corner != " ",
                "{config} {label}: {corner:?}"
            );
        }
    }
}

#[test]
fn a_timer_counts_over_the_whole_screen() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    assert!(m.run("timer -10m ./script.sh").is_ok());
    snapshot("timer", &mut m);
}

#[test]
fn a_fullscreen_pane_takes_the_whole_tiling() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return $mod+f");
    snapshot("fullscreen", &mut m);
}

#[test]
fn stats_floats_over_the_tiling() {
    let mut m = manager();
    press(
        &mut m,
        "$mod+Return $mod+Return $mod+h $mod+l $mod+h i 1 2 $mod+Escape Space s s",
    );
    snapshot("stats", &mut m);
}

#[test]
fn the_map_lists_every_workspace_over_the_tiling() {
    let mut m = manager_with("workspace 2 mail\n");
    press(
        &mut m,
        "$mod+Return $mod+Return $mod+v $mod+Return $mod+2 $mod+g",
    );
    snapshot("map", &mut m);
}

/// A screen too short for a status line of its own: the mode stays on
/// the bar, so it shows somewhere.
#[test]
fn on_a_screen_too_short_for_the_status_line_the_mode_stays_on_the_bar() {
    let mut m = crate::support::plain_manager();
    press(&mut m, "$mod+Return");
    let shown = screen(&mut m, 60, 4);
    let bar = shown.split('\n').next().unwrap_or_default();
    assert!(bar.ends_with(" C"), "{shown}");
    let tall = screen(&mut m, 60, 24);
    let bar = tall.split('\n').next().unwrap_or_default();
    assert!(!bar.ends_with(" C"), "the status line says it: {tall}");
}

#[test]
fn a_status_line_of_their_own_without_the_mode_leaves_it_on_the_bar() {
    let Ok(config) = crate::support::parse_i3("statusline path | program\n") else {
        panic!("it reads")
    };
    let mut m = i3tui_tiles::Manager::new(config, Box::new(crate::support::Registry));
    press(&mut m, "$mod+Return");
    let shown = screen(&mut m, 60, 24);
    let bar = shown.split('\n').next().unwrap_or_default();
    assert!(bar.ends_with(" C"), "the mode, said somewhere: {shown}");
}

/// As a person gets it: one status line for the screen at its foot,
/// the mode written whole on a wide screen, its program at the right; the
/// command line on the row below, `:` typed there with the status line kept above.
#[test]
fn the_screen_s_status_line_is_right_above_the_command_line() {
    let mut m = crate::support::plain_manager();
    press(&mut m, "$mod+Return $mod+Return $mod+v $mod+Return");
    let shown = screen(&mut m, 120, 24);
    let rows: Vec<&str> = shown.split('\n').collect();
    assert!(
        !rows[0].ends_with(" C"),
        "the mode is not on the bar: {shown}"
    );
    assert!(rows[22].starts_with(" Command  "), "{shown}");
    assert!(
        !rows[22].contains('>'),
        "not where the pane is, unless asked: {shown}"
    );
    assert!(
        rows[22].ends_with(" Table"),
        "its program at the right: {shown}"
    );
    assert!(
        !rows[23].starts_with(':'),
        "the command line idle, a message on it at most: {shown}"
    );
    // Narrow, its first letter.
    let narrow = screen(&mut m, 60, 24);
    assert!(
        narrow
            .split('\n')
            .nth(22)
            .is_some_and(|row| row.starts_with(" C  ") && !row.contains('>')),
        "{narrow}"
    );
    press(&mut m, "colon");
    type_in(&mut m, "zzzz");
    let typed = screen(&mut m, 120, 24);
    let rows: Vec<&str> = typed.split('\n').collect();
    assert!(
        rows[23].starts_with(":zzzz"),
        "typed on its own row: {typed}"
    );
    assert!(
        rows[22].ends_with(" Table"),
        "the status line kept above: {typed}"
    );
}

#[test]
fn the_command_line_takes_the_bar_s_place_with_completions_below() {
    let mut m = manager();
    press(&mut m, "$mod+Return colon");
    type_in(&mut m, "lay");
    snapshot("cmdline", &mut m);
}

#[test]
fn the_leader_s_panel_sits_above_the_command_line() {
    let mut m = manager();
    press(&mut m, "$mod+Return Space");
    snapshot("leader", &mut m);
}

#[test]
fn help_and_settings_are_lists_over_the_tiling() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return ?");
    snapshot("help", &mut m);
    press(&mut m, "Escape $mod+a Space s comma");
    snapshot("settings", &mut m);
}

#[test]
fn a_binding_mode_shows_on_the_bar_and_its_keys_on_the_command_line() {
    let mut m = manager_with("bar {\n  position bottom\n}\n");
    press(&mut m, "$mod+Return $mod+r");
    snapshot("mode_with_the_bar_at_the_bottom", &mut m);
}

#[test]
fn a_small_screen_is_drawn_without_a_panic() {
    let mut m = manager();
    press(
        &mut m,
        "$mod+Return $mod+Return $mod+v $mod+Return $mod+w Space s s $mod+g",
    );
    for (width, height) in [(1, 1), (2, 2), (10, 3), (20, 5), (40, 8)] {
        let _ = terminal(&mut m, width, height);
    }
    assert_eq!(
        m.shown(Rect::new(0, 0, 80, 24)).len(),
        3,
        "pane 1, the tab showing and the floating one"
    );
}

#[test]
fn colours_tell_the_focused_pane_every_line_of_it_one_colour() {
    let theme = Theme::default();
    let mut m = manager();
    m.set_borders(i3tui_tiles::Outline::All);
    // h[1* 2]: pane 1's right line is the only line (none at the screen's
    // edges), all of it in the accent: no edge marked apart.
    press(&mut m, "$mod+Return $mod+Return $mod+h");
    for y in [1, 10, 20] {
        assert_eq!(
            colour_at(&mut m, 39, y),
            Some(theme.focused.colour()),
            "pane 1's line, row {y}"
        );
    }
    // A split asked for marks nothing: no row underlined.
    press(&mut m, "$mod+v i j");
    assert!(!underlined_at(&mut m, 20, 23), "its last row as it is");
}

#[test]
fn the_panes_of_a_focused_container_are_outlined_as_one() {
    let theme = Theme::default();
    let mut m = manager();
    m.set_borders(i3tui_tiles::Outline::All);
    press(&mut m, "$mod+Return $mod+Return $mod+v $mod+Return $mod+a");
    assert_eq!(
        colour_at(&mut m, 39, 1),
        Some(theme.unfocused.colour()),
        "pane 1, outside it"
    );
    // Pane 2 at the top right has no line; pane 3's top line is in it.
    let Some(y) = (2..24u16).find(|y| symbol_at(&mut m, 60, *y) == "─") else {
        panic!("pane 3's top line: {}", screen(&mut m, 80, 24));
    };
    assert_eq!(
        colour_at(&mut m, 60, y),
        Some(theme.scope.colour()),
        "pane 3, inside it"
    );
}

#[test]
fn the_config_s_colours_are_the_ones_drawn() {
    let mut m = manager_with("client.focused #ff0000\nclient.unfocused #00ff00\n");
    m.set_borders(i3tui_tiles::Outline::All);
    // h[1 2* 3]: pane 1's right line unfocused, pane 2's focused.
    press(&mut m, "$mod+Return $mod+Return $mod+Return $mod+h");
    // Their first rows: below them the focused one's is the indicator.
    assert_eq!(colour_at(&mut m, 26, 1), Some(Color::Rgb(0, 0xff, 0)));
    assert_eq!(colour_at(&mut m, 52, 1), Some(Color::Rgb(0xff, 0, 0)));
}

/// The symbol drawn at `x`, `y` on an 80 by 24 screen.
fn symbol_at(m: &mut i3tui_tiles::Manager, x: u16, y: u16) -> String {
    let terminal = terminal(m, 80, 24);
    terminal.backend().buffer()[(x, y)].symbol().to_owned()
}

#[test]
fn by_default_the_focused_pane_alone_is_outlined_in_the_accent() {
    let theme = Theme::default();
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return $mod+Return");
    // h[1 2 3*]: pane 2's right line is pane 3's left edge, so it is the
    // outline; pane 1's right line is faint. Its colour shows the focus,
    // the lines' weight kept, on the terminal's own background.
    // At the screen's top no top lines; at its right edge none.
    assert_eq!(symbol_at(&mut m, 52, 1), "│", "{}", screen(&mut m, 80, 24));
    assert_eq!(colour_at(&mut m, 52, 5), Some(theme.focused.colour()));
    assert_eq!(symbol_at(&mut m, 52, 5), "│");
    assert_eq!(symbol_at(&mut m, 79, 5), " ", "no line at the edge");
    assert_eq!(symbol_at(&mut m, 26, 5), "│", "pane 1's: faint");
    assert_eq!(colour_at(&mut m, 26, 5), Some(theme.unfocused.colour()));
    assert_eq!(background_at(&mut m, 52, 5), Some(Color::Reset));
    // The titles stay: pane 1's name on its line.
    assert!(screen(&mut m, 80, 24).contains("Table 1"));
}

#[test]
fn the_focus_s_lines_are_heavy_by_default_or_thin_or_double_as_set() {
    // h[1 2 3*]: pane 3's left line is the focus's, pane 1's right one
    // another's.
    let keys = "$mod+Return $mod+Return $mod+Return";
    let theme = Theme::default();
    for (config, focus) in [
        ("", "┃"),
        ("focus_lines heavy\n", "┃"),
        ("focus_lines double\n", "║"),
        ("focus_lines thin\n", "│"),
    ] {
        let mut m = if config.is_empty() {
            crate::support::plain_manager()
        } else {
            manager_with(config)
        };
        press(&mut m, keys);
        let shown = screen(&mut m, 80, 24);
        assert_eq!(symbol_at(&mut m, 52, 5), focus, "{config}{shown}");
        assert_eq!(
            colour_at(&mut m, 52, 5),
            Some(theme.focused.colour()),
            "{config}"
        );
        assert_eq!(
            symbol_at(&mut m, 26, 5),
            "│",
            "another's thin: {config}{shown}"
        );
    }
    assert!(crate::support::parse_i3("focus_lines thick\n").is_err());
}

#[test]
fn lines_are_rounded_or_square_or_sit_on_their_cells_edge() {
    // h[1 v[2 3]]: pane 3's top line, pane 1's right line.
    let keys = "$mod+Return $mod+Return $mod+v $mod+Return";
    // lines rounded, the default: box drawing, pane 3's top line joined
    // to pane 1's right line where they meet.
    let mut m = manager();
    press(&mut m, keys);
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains("├───") && !shown.contains('▔'), "{shown}");
    assert_eq!(symbol_at(&mut m, 39, 5), "│");
    // A floating pane's corners rounded (its top left one its grip).
    press(&mut m, "$mod+Shift+space");
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains('╮') && shown.contains('╯'), "{shown}");
    // lines edge: the top line on its row's top, the right line on its
    // column's inner side.
    let mut m = manager_with("lines edge\n");
    press(&mut m, keys);
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains("▔▔▔") && !shown.contains('─'), "{shown}");
    assert_eq!(symbol_at(&mut m, 39, 5), "▏");
    // lines middle: box drawing, as it was.
    let mut m = manager_with("lines middle\n");
    press(&mut m, keys);
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains("───") && !shown.contains('▔'), "{shown}");
    assert_eq!(symbol_at(&mut m, 39, 5), "│");
}

#[test]
fn a_focused_container_is_outlined_round_its_whole_area() {
    let theme = Theme::default();
    let mut m = manager();
    // h[1 v[2 3]], the v container focused: its outline goes round both,
    // the line between them faint.
    press(&mut m, "$mod+Return $mod+Return $mod+v $mod+Return $mod+a");
    let shown = screen(&mut m, 80, 24);
    assert_eq!(
        colour_at(&mut m, 39, 5),
        Some(theme.scope.colour()),
        "its left: {shown}"
    );
    // At the screen's top and right edge it has no lines of its own.
    assert_eq!(
        colour_at(&mut m, 60, 13),
        Some(theme.unfocused.colour()),
        "between its panes: faint"
    );
}

#[test]
fn a_mode_s_line_is_thin_in_the_mode_s_colour() {
    let theme = Theme::default();
    let mut m = manager();
    // v[1 2*] in INPUT: pane 2's top line thin, in INPUT's colour.
    press(&mut m, "$mod+Return $mod+v $mod+Return i");
    let shown = screen(&mut m, 80, 24);
    let Some(row) = shown.lines().skip(2).position(|line| line.starts_with('─')) else {
        panic!("pane 2's top line: {shown}");
    };
    let y = u16::try_from(row + 2).unwrap_or(0);
    assert_eq!(symbol_at(&mut m, 40, y), "─", "{shown}");
    assert_eq!(colour_at(&mut m, 40, y), Some(theme.indicator.colour()));
}

#[test]
fn tabs_go_at_the_top_left_bottom_or_right() {
    for (side, name) in [
        ("bottom", "tabs_at_the_bottom"),
        ("right", "tabs_at_the_right"),
    ] {
        let mut m = manager();
        press(&mut m, "$mod+Return $mod+Return $mod+Return");
        assert!(m.run(&format!("layout tabbed {side}")).is_ok());
        snapshot(name, &mut m);
    }
    // top and left: the tabbed and tabbed v there were.
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return");
    assert!(m.run("layout tabbed top").is_ok());
    assert_eq!(crate::shape::now(m.tree()), "h[t[1 2*]]");
    assert!(m.run("layout tabbed left").is_ok());
    assert_eq!(crate::shape::now(m.tree()), "h[T[1 2*]]");
}

/// Three rows, each with lines to preview.
struct Previewed;

impl i3tui_tiles::ChooserSource for Previewed {
    fn title(&self) -> String {
        "Find".to_owned()
    }

    fn rows(&mut self, text: &str) -> Vec<i3tui_tiles::Choice> {
        ["alpha", "beta", "gamma"]
            .iter()
            .filter(|name| name.contains(text.trim()))
            .map(|name| i3tui_tiles::Choice {
                id: (*name).to_owned(),
                label: (*name).to_owned(),
                note: "a row".to_owned(),
                ticked: false,
                tone: i3tui_tiles::Tone::Plain,
                chip: String::new(),
            })
            .collect()
    }

    fn preview(&mut self, id: &str) -> Vec<String> {
        vec![format!("▶ {id}"), "  and what is around it".to_owned()]
    }

    fn tabs(&self) -> Vec<String> {
        vec!["Rows".to_owned(), "Other".to_owned()]
    }

    fn total(&mut self) -> Option<usize> {
        Some(3)
    }

    fn pick(&mut self, _: Vec<String>) -> i3tui_tiles::Outcome {
        i3tui_tiles::Outcome::Handled
    }
}

#[test]
fn a_finder_floats_in_the_middle_its_prompt_below_its_preview_beside() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    m.choose(Box::new(Previewed));
    type_in(&mut m, "a");
    snapshot("finder", &mut m);
}

#[test]
fn the_explorer_shows_a_tree_and_offers_a_files_path_to_insert() {
    let root = std::env::temp_dir().join(format!("i3tui-explorer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src/core")).unwrap_or_else(|err| panic!("{err}"));
    for file in [
        "README.md",
        "src/main.rs",
        "src/core/util.rs",
        "my notes.txt",
    ] {
        std::fs::write(root.join(file), "").unwrap_or_else(|err| panic!("{err}"));
    }
    let mut m = manager();
    press(&mut m, "$mod+Return");
    m.explore(root.clone());
    crate::support::read_disk(&mut m);
    let shown = screen(&mut m, 100, 30);
    // Folders first, then files, a guide before each.
    let src = shown.find("├─▸ src").unwrap_or_else(|| panic!("{shown}"));
    let readme = shown.find("README.md").unwrap_or_else(|| panic!("{shown}"));
    assert!(src < readme, "{shown}");
    // Down to src, open it: its folder and file under it.
    press(&mut m, "j l");
    crate::support::read_disk(&mut m);
    let shown = screen(&mut m, 100, 30);
    assert!(
        shown.contains("▾ src") && shown.contains("main.rs") && shown.contains("▸ core"),
        "{shown}"
    );
    // A filter: util, found under src/core.
    press(&mut m, "slash");
    type_in(&mut m, "util");
    crate::support::read_disk(&mut m);
    press(&mut m, "Return");
    let shown = screen(&mut m, 100, 30);
    // As the system writes a path: src\core\util.rs on Windows.
    let found = std::path::Path::new("src").join("core").join("util.rs");
    assert!(shown.contains(&found.display().to_string()), "{shown}");
    // Enter on it: what to insert, each form of its path.
    press(&mut m, "Return");
    let shown = screen(&mut m, 100, 30);
    assert!(shown.contains("Insert into the terminal"), "{shown}");
    assert!(
        shown.contains("1. BASENAME: util") && shown.contains("3. FILENAME: util.rs"),
        "{shown}"
    );
    // The full path, as far as the box shows it (a long temp folder, as
    // macOS has, is cut at its edge), quoted where the shell needs it
    // (a Windows path's backslashes).
    let path = root.join(&found).display().to_string();
    let said = shown
        .lines()
        .find_map(|line| line.split_once("4. PATH: "))
        .map(|(_, rest)| {
            let said = rest.split('│').next().unwrap_or_default().trim_end();
            said.strip_prefix('\'').unwrap_or(said)
        })
        .unwrap_or_default();
    assert!(said.len() > 8 && path.starts_with(said), "{shown}");
    // 3: the filename typed into the pane, the explorer gone.
    press(&mut m, "3");
    assert!(!m.overlay_open());
    // A filter that finds nothing: Enter on no row closes it, as every
    // finder closes.
    m.explore(root.clone());
    crate::support::read_disk(&mut m);
    press(&mut m, "slash");
    type_in(&mut m, "zzqqxx");
    crate::support::read_disk(&mut m);
    press(&mut m, "Return Return");
    assert!(!m.overlay_open(), "{}", screen(&mut m, 100, 30));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_start_hint_greets_until_a_first_mod_key_and_hints_off_silences_it() {
    // Off by default; `hints on` asks for it.
    let mut m = crate::support::manager_with("hints on\n");
    let first = crate::support::screen(&mut m, 80, 24);
    let last = first.lines().last().unwrap_or_default().to_owned();
    // The menu's name as the bar shows it, not a name of its own.
    let menu = first
        .lines()
        .next()
        .and_then(|bar| bar.split_whitespace().next())
        .unwrap_or_default()
        .to_owned();
    assert!(
        last.contains("types into the pane")
            && last.contains(&format!("click {menu} for the menu")),
        "{first}"
    );
    crate::support::press(&mut m, "$mod+Return");
    let after = crate::support::screen(&mut m, 80, 24);
    assert!(
        !after.contains("for the menu"),
        "gone after a $mod key: {after}"
    );

    let mut quiet = crate::support::manager_with("hints off\n");
    let shown = crate::support::screen(&mut quiet, 80, 24);
    assert!(!shown.contains("for the menu"), "{shown}");
    let mut default = crate::support::manager();
    let shown = crate::support::screen(&mut default, 80, 24);
    assert!(!shown.contains("for the menu"), "off by default: {shown}");
}

#[test]
fn the_tour_goes_a_step_at_a_time_as_each_is_done() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    // Started from the command line, as from HELP's item.
    press(&mut m, "colon");
    type_in(&mut m, "tour");
    press(&mut m, "Return");
    let line = |m: &mut i3tui_tiles::Manager| {
        screen(m, 100, 24)
            .lines()
            .last()
            .unwrap_or_default()
            .to_owned()
    };
    let first = line(&mut m);
    assert!(
        first.contains("tour 1/5") && first.contains(":open"),
        "{first}"
    );
    // A key that is not the step leaves it where it is.
    press(&mut m, "$mod+2 $mod+1");
    assert!(line(&mut m).contains("tour 1/5"));
    assert_eq!(m.tour(), Some(0));
    for (keys, next) in [
        ("$mod+Return", 1),
        ("$mod+v", 2),
        ("$mod+h", 3),
        ("$mod+2", 4),
    ] {
        press(&mut m, keys);
        assert_eq!(m.tour(), Some(next), "{keys}");
    }
    // Another mode is not INPUT.
    press(&mut m, "$mod+r");
    assert_eq!(m.tour(), Some(4), "RESIZE does not end it");
    press(&mut m, "Escape");
    assert_eq!(m.tour(), Some(4), "nor going back to COMMAND");
    // The way back from INPUT named as bound there: a key, never `:`.
    let step = line(&mut m);
    assert!(step.contains("Alt+Escape back to COMMAND"), "{step}");
    press(&mut m, "i");
    assert_eq!(m.tour(), None, "done");
    let done = line(&mut m);
    assert!(done.contains("tour done"), "{done}");
}

#[test]
fn a_step_that_did_nothing_leaves_the_tour_where_it_is() {
    let mut m = manager();
    assert!(m.run("tour").is_ok());
    press(&mut m, "$mod+Return $mod+v");
    assert_eq!(m.tour(), Some(2));
    press(&mut m, "$mod+k");
    assert_eq!(m.message(), Some("No pane up"));
    assert_eq!(m.tour(), Some(2), "no pane up: the focus did not move");
    press(&mut m, "$mod+Return $mod+k");
    assert_eq!(m.tour(), Some(3), "it moved");
}

/// The height a `rows` pane was handed, as it wrote it.
fn rows_drawn(m: &mut i3tui_tiles::Manager) -> Option<u16> {
    let drawn = screen(m, 80, 24);
    let at = drawn.find("rows:")?;
    drawn[at + 5..]
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

#[test]
fn every_pane_holds_its_status_line_s_row_whether_it_says_anything_or_not() {
    // A pane's size never hangs on what it says or on the focus: a
    // terminal is never resized by either.
    let mut quiet = manager();
    ok(quiet.run("open rows"), "a quiet pane");
    let mut saying = manager();
    ok(saying.run("open rows-saying"), "a pane with a status");
    let (Some(quiet_rows), Some(saying_rows)) = (rows_drawn(&mut quiet), rows_drawn(&mut saying))
    else {
        panic!("both panes drew");
    };
    assert_eq!(quiet_rows, saying_rows, "the same row held by both");
    // `statusbars focused` (off by default) takes a row.
    let Ok(config) = crate::support::parse_i3("mode_chip off\nstatusbars focused\n") else {
        panic!("statusbars focused reads");
    };
    quiet.set_config(config);
    assert_eq!(rows_drawn(&mut quiet), Some(quiet_rows - 1));
}

#[test]
fn each_container_round_the_focus_is_outlined_a_shade_fainter() {
    let theme = Theme::default();
    // Each node by its place, as node_numbers on shows it.
    let mut m = manager_with("node_numbers on\n");
    // h[1 v[2 h[3 4*]]]: pane 4 in the accent, h[3 4] round it, v[2 …]
    // round that, each fainter.
    press(
        &mut m,
        "$mod+Return $mod+Return $mod+v $mod+Return $mod+b $mod+Return",
    );
    assert_ne!(
        colour_at(&mut m, 60, 1),
        Some(theme.unfocused.colour()),
        "in TERM too"
    );
    // In COMMAND, where it climbs (`a`), the same.
    press(&mut m, "$mod+Escape");
    let shown = screen(&mut m, 80, 24);
    let four = colour_at(&mut m, 70, 13);
    let inner = colour_at(&mut m, 45, 13);
    let outer = colour_at(&mut m, 60, 1);
    assert_eq!(four, Some(theme.focused.colour()), "pane 4: {shown}");
    assert_ne!(inner, Some(theme.unfocused.colour()), "h[3 4]: {shown}");
    assert_ne!(outer, Some(theme.unfocused.colour()), "v[2 …]: {shown}");
    assert_ne!(inner, outer, "a shade a level: {shown}");
    assert_eq!(
        colour_at(&mut m, 20, 1),
        Some(theme.unfocused.colour()),
        "pane 1, round nothing focused: {shown}"
    );
    // Climbing: the focused container in the scope's colour, its own
    // container round it still a shade.
    press(&mut m, "a");
    assert_eq!(
        colour_at(&mut m, 45, 13),
        Some(theme.scope.colour()),
        "h[3 4] focused"
    );
    assert_ne!(
        colour_at(&mut m, 60, 1),
        Some(theme.unfocused.colour()),
        "v[2 …] round it"
    );
}

#[test]
fn a_layout_takes_the_container_in_scope_only() {
    // h[1 v[2 3]]: a carousel set from pane 3 is the v container's, in
    // its half; pane 1 stays as it was, beside it.
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return $mod+v $mod+Return");
    let before = screen(&mut m, 80, 24);
    ok(m.run("layout carousel"), "a carousel");
    let after = screen(&mut m, 80, 24);
    let left = |shown: &str| -> Vec<String> {
        shown
            .lines()
            .skip(1)
            .take(22)
            .map(|line| line.chars().take(39).collect())
            .collect()
    };
    assert_eq!(left(&before), left(&after), "pane 1's half: {after}");
    assert_ne!(before, after, "the right half changed: {after}");
    // Climbed to the h container: the carousel there takes the whole.
    press(&mut m, "$mod+a $mod+a");
    ok(m.run("layout carousel"), "a carousel of the whole");
    let whole = screen(&mut m, 80, 24);
    assert_ne!(left(&after), left(&whole), "now pane 1's half too: {whole}");
}

/// The panes, each shown as it draws in the preview.
struct PanesPreviewed;

impl i3tui_tiles::ChooserSource for PanesPreviewed {
    fn title(&self) -> String {
        "Find Panes".to_owned()
    }

    fn rows(&mut self, _: &str) -> Vec<i3tui_tiles::Choice> {
        ["1", "2"]
            .iter()
            .map(|n| i3tui_tiles::Choice {
                id: (*n).to_owned(),
                label: format!("1 › Table {n}"),
                note: format!("pane {n}"),
                ticked: false,
                tone: i3tui_tiles::Tone::Plain,
                chip: String::new(),
            })
            .collect()
    }

    fn preview(&mut self, _: &str) -> Vec<String> {
        vec!["  lines, where the pane cannot be drawn".to_owned()]
    }

    fn preview_pane(&mut self, id: &str) -> Option<u32> {
        id.parse().ok()
    }

    fn preview_title(&self) -> String {
        "Pane Preview".to_owned()
    }

    fn pick(&mut self, _: Vec<String>) -> i3tui_tiles::Outcome {
        i3tui_tiles::Outcome::Handled
    }
}

#[test]
fn the_pane_search_previews_the_pane_as_it_draws() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return");
    m.choose(Box::new(PanesPreviewed));
    let shown = screen(&mut m, 80, 24);
    assert!(
        !shown.contains("lines, where the pane cannot be drawn"),
        "the pane itself, not its lines: {shown}"
    );
    snapshot("pane_search", &mut m);
}

#[test]
fn an_overlay_over_an_empty_workspace_is_drawn_inside_a_smaller_screen() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let _ = screen(&mut m, 80, 24);
    // The pane gone: its line was the last frame's, far down.
    ok(m.run("kill"), "kill");
    ok(m.run("menu"), "menu");
    let shown = screen(&mut m, 40, 10);
    assert!(
        shown.lines().count() <= 10,
        "drawn within the screen: {shown}"
    );
}

#[test]
fn in_input_the_start_hint_says_the_way_back_not_the_way_in() {
    let mut m = crate::support::manager_with("hints on\n");
    crate::support::press(&mut m, "i");
    assert_eq!(m.mode(), i3tui_tiles::INPUT_MODE);
    let shown = crate::support::screen(&mut m, 80, 24);
    let last = shown.lines().last().unwrap_or_default().to_owned();
    assert!(
        !last.contains("types into the pane") && last.contains("back to COMMAND"),
        "{shown}"
    );
}

#[test]
fn every_overlay_s_chip_is_in_the_indicator_whatever_its_word() {
    // A palette whose modes' colour is not its indicator.
    let Some(theme) = Theme::named("amber") else {
        panic!("the amber palette");
    };
    assert_ne!(theme.mode.colour(), theme.indicator.colour());
    for (command, word) in [("cmdline", "PROMPT"), ("help", "HELP")] {
        let mut m = manager();
        m.set_theme(theme);
        press(&mut m, "$mod+Return");
        assert!(m.run(command).is_ok(), "{command}");
        assert_eq!(m.chip(), word, "{command}");
        // The command line takes the status line's place: no chip there.
        if command == "cmdline" {
            continue;
        }
        // On the bar, right of the time: its first letter alone.
        let letter = word.chars().next().unwrap_or(' ');
        let drawn = terminal(&mut m, 80, 24);
        let buffer = drawn.backend().buffer();
        let found = (0..24u16).find_map(|y| {
            let row: String = (0..80u16)
                .map(|x| buffer[(x, y)].symbol().to_owned())
                .collect();
            // The bar's last cell, its ground, after it.
            row.ends_with(&format!(" {letter}  ")).then_some((77, y))
        });
        let Some((x, y)) = found else {
            panic!("{word} on the bar");
        };
        assert_eq!(
            buffer[(x, y)].style().bg,
            Some(theme.indicator.colour()),
            "{word}"
        );
    }
}

#[test]
fn an_edge_lit_when_the_last_pane_closes_stops_drawing_again() {
    let mut m = crate::support::manager();
    crate::support::press(&mut m, "$mod+Return");
    let _ = m.run("focus left");
    let _ = crate::support::screen(&mut m, 80, 24);
    assert!(m.animating(), "the edge lit");
    let _ = m.run("kill");
    std::thread::sleep(i3tui_tiles::EDGE_FLASH + std::time::Duration::from_millis(50));
    let _ = crate::support::screen(&mut m, 80, 24);
    assert!(!m.animating(), "no pane left to light");
}

#[test]
fn an_edge_lit_past_its_time_asks_for_the_frame_that_clears_it() {
    let mut m = crate::support::manager();
    crate::support::press(&mut m, "$mod+Return");
    let _ = m.run("focus left");
    assert!(crate::support::screen(&mut m, 80, 24).contains('\u{258f}'));
    std::thread::sleep(i3tui_tiles::EDGE_FLASH + std::time::Duration::from_millis(50));
    assert!(m.animating(), "still on the screen");
    let shown = crate::support::screen(&mut m, 80, 24);
    assert!(!shown.contains('\u{258f}'), "{shown}");
    assert!(!m.animating());
}

#[test]
fn a_focus_key_with_no_pane_that_way_lights_that_edge_while_held() {
    let column = |shown: &str, x: usize| -> String {
        shown
            .lines()
            .skip(2)
            .take(5)
            .filter_map(|row| row.chars().nth(x))
            .collect()
    };
    let mut m = crate::support::manager();
    crate::support::press(&mut m, "Return Return");
    let calm = crate::support::screen(&mut m, 80, 24);
    assert!(!calm.contains('\u{2595}'), "{calm}");
    // Right from the right pane: no pane that way, the focus stays
    // (`focus_wrapping no`), and the right edge is lit.
    let right = m.tree().focused();
    crate::support::press(&mut m, "l");
    assert_eq!(m.tree().focused(), right, "no wrapping by default");
    let lit = crate::support::screen(&mut m, 80, 24);
    assert_eq!(column(&lit, 79), "\u{2595}".repeat(5), "{lit}");
    assert!(m.animating(), "drawn again until it goes");
    // Left: a pane that way, nothing lit.
    crate::support::press(&mut m, "h");
    let moved = crate::support::screen(&mut m, 80, 24);
    assert!(!moved.contains('\u{2595}'), "{moved}");
    // Left from the left pane: its left edge; let go, it goes.
    crate::support::press(&mut m, "h");
    let left = crate::support::screen(&mut m, 80, 24);
    assert_eq!(column(&left, 0), "\u{258f}".repeat(5), "{left}");
    std::thread::sleep(i3tui_tiles::EDGE_FLASH + std::time::Duration::from_millis(50));
    let gone = crate::support::screen(&mut m, 80, 24);
    assert!(!column(&gone, 0).contains('\u{258f}'), "{gone}");
    assert!(!m.animating());
    // With `focus_wrapping yes`, i3's: round to the far side, the edge
    // crossed lit all the same.
    let mut m = crate::support::manager_with("focus_wrapping yes\n");
    crate::support::press(&mut m, "Return Return");
    let right = m.tree().focused();
    crate::support::press(&mut m, "l");
    assert_ne!(m.tree().focused(), right, "wrapped");
    let lit = crate::support::screen(&mut m, 80, 24);
    assert_eq!(column(&lit, 79), "\u{2595}".repeat(5), "{lit}");
}

#[test]
fn focus_border_box_closes_every_pane_and_the_focused_one_s_box_is_whole() {
    let theme = Theme::default();
    // A pane alone: boxed on all four sides, its corners rounded; its
    // foot on the tiling's last row, the command line's when it says
    // something.
    let mut m = manager_with("focus_border box\n");
    press(&mut m, "$mod+Return");
    // Nothing said: the tiling shows through the command line's row.
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    assert_eq!(symbol_at(&mut m, 0, 1), "╭", "{shown}");
    assert_eq!(symbol_at(&mut m, 79, 1), "╮", "{shown}");
    assert_eq!(symbol_at(&mut m, 0, 23), "╰", "{shown}");
    assert_eq!(symbol_at(&mut m, 79, 23), "╯", "{shown}");
    assert_eq!(
        colour_at(&mut m, 0, 10),
        Some(theme.focused.colour()),
        "{shown}"
    );
    // h[1* 2]: pane 1's box in the accent, the line it shares with pane 2
    // one line, joined to the tiling's top and foot.
    press(&mut m, "$mod+Return $mod+h");
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    let Some(x) = shown
        .lines()
        .nth(10)
        .and_then(|row| row.chars().skip(1).position(|c| c == '│'))
        .and_then(|at| u16::try_from(at + 1).ok())
    else {
        panic!("the line between them: {shown}");
    };
    assert_eq!(symbol_at(&mut m, x, 1), "┬", "{shown}");
    assert_eq!(symbol_at(&mut m, x, 23), "┴", "{shown}");
    for (at, y) in [(0, 10), (x, 10), (x / 2, 1), (x / 2, 23)] {
        assert_eq!(
            colour_at(&mut m, at, y),
            Some(theme.focused.colour()),
            "{at},{y}: {shown}"
        );
    }
    assert_eq!(
        colour_at(&mut m, 79, 10),
        Some(theme.unfocused.colour()),
        "pane 2's right: {shown}"
    );
    // The focus moving resizes nothing: the lines stay where they are.
    press(&mut m, "$mod+l");
    let _ = m.run("nop");
    let moved = screen(&mut m, 80, 24);
    assert_eq!(symbol_at(&mut m, x, 10), "│", "{moved}");
    assert_eq!(
        colour_at(&mut m, 79, 10),
        Some(theme.focused.colour()),
        "{moved}"
    );
    assert_eq!(
        colour_at(&mut m, 60, 23),
        Some(theme.focused.colour()),
        "{moved}"
    );
    assert_eq!(
        colour_at(&mut m, 0, 10),
        Some(theme.unfocused.colour()),
        "{moved}"
    );
}

#[test]
fn focus_border_lines_the_default_leaves_the_tiling_s_edges_bare() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let shown = screen(&mut m, 80, 24);
    assert_eq!(symbol_at(&mut m, 0, 10), " ", "{shown}");
    assert_eq!(symbol_at(&mut m, 79, 10), " ", "{shown}");
}

#[test]
fn a_menu_s_selected_row_is_in_client_selected_the_focus_in_client_focused() {
    let mut m = manager_with("client.selected #ff0000\n");
    press(&mut m, "$mod+Return $mod+Return ?");
    let buffer = terminal(&mut m, 80, 24).backend().buffer().clone();
    // The red set, darkened as far as the row's text needs to read.
    let red = |colour: Option<Color>| matches!(colour, Some(Color::Rgb(r, g, b)) if r > 0x40 && g < r / 3 && b < r / 3);
    let rows = (0..24u16)
        .filter(|y| red(buffer[(12, *y)].style().bg))
        .count();
    assert_eq!(rows, 1, "one row selected: {}", screen(&mut m, 80, 24));
    // The focused pane's colour is the focus's, untouched.
    assert_eq!(Theme::of(m.config()).focused, Theme::default().focused);
}

#[test]
fn the_focused_pane_s_title_is_a_chip_in_its_mode_s_colour_the_others_plain() {
    let theme = Theme::default();
    // h[1 2*], boxed so both have a top line to name them on.
    // A title shows a name given (`label`), never the program's.
    let mut m = manager_with("focus_border box\n");
    press(&mut m, "$mod+Return");
    ok(m.run("label alpha"), "label alpha");
    press(&mut m, "$mod+Return");
    ok(m.run("label beta"), "label beta");
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    let row = shown.lines().nth(1).unwrap_or_default();
    let at = |name: &str| {
        row.find(name)
            .map(|byte| row[..byte].chars().count())
            .and_then(|x| u16::try_from(x).ok())
            .unwrap_or_else(|| panic!("{name} on the top line: {shown}"))
    };
    let (one, two) = (at("alpha"), at("beta"));
    // Each name at its pane's left edge, over the corner: " alpha ".
    assert_eq!(one, 1, "{shown}");
    assert_eq!(symbol_at(&mut m, 0, 1), " ", "no corner before it: {shown}");
    assert_eq!(
        background_at(&mut m, two, 1),
        Some(theme.focused.colour()),
        "{shown}"
    );
    assert_ne!(
        background_at(&mut m, one, 1),
        Some(theme.focused.colour()),
        "{shown}"
    );
    // In INPUT: INPUT's colour.
    press(&mut m, "i");
    assert_eq!(
        background_at(&mut m, two, 1),
        Some(theme.indicator.colour()),
        "{shown}"
    );
}

#[test]
fn a_pane_with_no_top_line_shows_the_mode_s_letter_on_the_line_left_of_it() {
    // h[1 2*], the default lines: only the one between them.
    let mut m = manager_with("mode_chip on\n");
    press(&mut m, "$mod+Return");
    press(&mut m, "$mod+Return");
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    let row: Vec<char> = shown.lines().nth(1).unwrap_or_default().chars().collect();
    let line = shown
        .lines()
        .nth(3)
        .unwrap_or_default()
        .chars()
        .position(|c| c == '│')
        .unwrap_or_else(|| panic!("the line between them: {shown}"));
    // The leftmost on its own first cell, the other on its line's top.
    assert_eq!(row[0], 'C', "{shown}");
    assert_eq!(row[line], 'C', "{shown}");
    let at = u16::try_from(line).unwrap_or(0);
    assert_eq!(
        background_at(&mut m, at, 1),
        Some(Theme::default().focused.colour()),
        "the focused pane's a chip: {shown}"
    );
    ok(m.run("set mode_chip off"), "set mode_chip off");
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    assert!(
        !shown.lines().nth(1).unwrap_or_default().contains('C'),
        "{shown}"
    );
}

#[test]
fn each_pane_s_corner_shows_the_mode_s_letter_and_mode_chip_off_none() {
    let theme = Theme::default();
    // h[alpha beta*], boxed so both have a top line.
    let mut m = manager_with("focus_border box\nmode_chip on\n");
    press(&mut m, "$mod+Return");
    ok(m.run("label alpha"), "label alpha");
    press(&mut m, "$mod+Return");
    ok(m.run("label beta"), "label beta");
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    let row = shown.lines().nth(1).unwrap_or_default();
    // COMMAND's C in each pane's top left corner, its name right of it.
    assert!(row.starts_with("C alpha "), "{shown}");
    let two = row
        .find("C beta ")
        .unwrap_or_else(|| panic!("beta's corner: {shown}"));
    let two = u16::try_from(row[..two].chars().count()).unwrap_or(0);
    // The focused pane's letter a chip in the mode's colour.
    assert_eq!(
        background_at(&mut m, two, 1),
        Some(theme.focused.colour()),
        "{shown}"
    );
    assert_ne!(
        background_at(&mut m, 0, 1),
        Some(theme.focused.colour()),
        "{shown}"
    );
    // Off: the corner and the name back where they were.
    ok(m.run("set mode_chip off"), "set mode_chip off");
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    assert!(
        shown
            .lines()
            .nth(1)
            .unwrap_or_default()
            .starts_with(" alpha "),
        "{shown}"
    );
}

#[test]
fn name_chip_off_shows_no_pane_s_name() {
    let mut m = manager_with("focus_border box\n");
    press(&mut m, "$mod+Return");
    ok(m.run("label alpha"), "label alpha");
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    assert!(
        shown.lines().nth(1).unwrap_or_default().contains("alpha"),
        "{shown}"
    );
    ok(m.run("set name_chip off"), "set name_chip off");
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    assert!(
        !shown.lines().nth(1).unwrap_or_default().contains("alpha"),
        "{shown}"
    );
    assert_eq!(symbol_at(&mut m, 0, 1), "╭", "the corner back: {shown}");
}

#[test]
fn a_pane_put_again_shows_in_both_places_the_smaller_cropped() {
    let mut m = manager();
    // h[1 v[2 place]]: pane 1 put again below pane 2, a smaller place.
    press(&mut m, "$mod+Return $mod+Return $mod+v");
    press(&mut m, "$mod+h $mod+g y Escape $mod+l $mod+g p Return");
    let place = crate::support::some(m.tree().focused(), "the place");
    assert_eq!(m.tree().panes().len(), 3);
    let shown = screen(&mut m, 80, 24);
    // Its name, the pane's, on both: one pane, two places.
    assert_eq!(shown.matches("Table 1").count(), 2, "{shown}");
    // The wheel sideways (or with Shift) pans the smaller one, not the
    // bigger, which sizes the pane.
    assert!(m.state().places.contains_key(&place));
}

#[test]
fn a_pane_under_tabs_shows_the_mode_s_letter_in_its_own_corner() {
    // h[1 t[2 3*]]: 3 under its tabs, right of 1.
    let mut m = manager_with("mode_chip on\n");
    press(&mut m, "$mod+Return $mod+Return");
    ok(m.run("split h"), "split h");
    press(&mut m, "$mod+Return");
    ok(m.run("layout tabbed"), "layout tabbed");
    let _ = m.run("nop");
    let shown = screen(&mut m, 80, 24);
    assert_eq!(crate::shape::now(m.tree()), "h[1 t[2 3*]]");
    // Its top line, under the tabs: the letter in its own corner, the
    // line left of it kept whole.
    let row: Vec<char> = shown.lines().nth(2).unwrap_or_default().chars().collect();
    let Some(corner) = row.iter().position(|c| *c == 'C') else {
        panic!("the letter on the top line: {shown}");
    };
    assert!(corner > 0, "{shown}");
    assert_eq!(row.get(corner + 1), Some(&'─'), "in its corner: {shown}");
    assert!(
        matches!(row[corner - 1], '│' | '├' | '┤' | '┼'),
        "the line left of it kept: {shown}"
    );
}

#[test]
fn a_screen_made_too_short_for_the_focused_pane_s_inside_gives_no_cursor() {
    // Drawn whole first: its cursor where it types.
    let mut m = manager_with("focus_border box\n");
    press(&mut m, "$mod+Return");
    let draw = |m: &mut i3tui_tiles::Manager, width: u16, height: u16| {
        let area = Rect::new(0, 0, width, height);
        let mut buf = ratatui::buffer::Buffer::empty(area);
        m.render(area, &mut buf)
    };
    assert!(draw(&mut m, 80, 24).is_some(), "a cursor where it types");
    // Too short for an inside: none, never the one of the bigger screen.
    for height in [3, 2] {
        let cursor = draw(&mut m, 80, height);
        assert!(
            cursor.is_none_or(|at| at.y < height),
            "{cursor:?} at {height} rows"
        );
        assert_eq!(cursor, None, "no inside at {height} rows");
    }
}

#[test]
fn a_stats_pane_narrower_than_its_values_never_writes_past_its_edge() {
    let mut m = manager_with("compact off\n");
    for _ in 0..5 {
        press(&mut m, "$mod+Return");
    }
    ok(m.run("stats"), "stats");
    press(&mut m, "$mod+Shift+space");
    // In the middle: a pane beside it on its right.
    press(&mut m, "$mod+Shift+h $mod+Shift+h $mod+Shift+h");
    for width in [50, 60, 70] {
        let _ = screen(&mut m, width, 24);
        let at = m
            .shown(Rect::new(0, 0, width, 24))
            .into_iter()
            .find(|(id, _)| Some(*id) == m.tree().focused())
            .map(|(_, at)| at);
        let Some(at) = at else {
            panic!("the stats pane shown at {width}");
        };
        // The pane beside it (to its right), a table drawn empty: none
        // of the stats pane's values written on it.
        let area = Rect::new(0, 0, width, 24);
        let mut buf = ratatui::buffer::Buffer::empty(area);
        let _ = m.render(area, &mut buf);
        for y in at.y..at.bottom() {
            let past: String = (at.right()..width.min(at.right() + 6))
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect();
            assert!(!past.contains('%'), "row {y} at {width}: {past:?}");
        }
    }
}

/// By default no pane says the mode in its corner (the status line
/// does); a floating pane's corner is a blank chip, in the mode's colour
/// when focused, to drag it by.
#[test]
fn a_floating_pane_s_grip_is_a_blank_chip_and_no_corner_says_the_mode() {
    let mut m = crate::support::plain_manager();
    press(&mut m, "$mod+Return $mod+Return $mod+Shift+f");
    assert!(m.run("label Float").is_ok());
    let terminal = terminal(&mut m, 80, 24);
    let buffer = terminal.backend().buffer();
    let shown = screen(&mut m, 80, 24);
    let (row, at) = shown
        .lines()
        .enumerate()
        .skip(1)
        .find_map(|(row, line)| {
            line.find("Float")
                .map(|at| (row, line[..at].chars().count()))
        })
        .unwrap_or_else(|| panic!("the float's title: {shown}"));
    let grip = &buffer[(
        u16::try_from(at - 1).unwrap_or(0),
        u16::try_from(row).unwrap_or(0),
    )];
    assert_eq!(grip.symbol(), " ", "no letter: {shown}");
    assert_ne!(grip.bg, Color::Reset, "a chip: {shown}");
    // The tiled pane's corner says nothing either.
    assert!(
        !shown.lines().nth(1).unwrap_or_default().starts_with('C'),
        "{shown}"
    );
}

#[test]
fn a_colour_on_the_terminal_s_own_is_not_said_to_be_too_faint() {
    let config = crate::support::some(
        i3tui_tiles::Config::parse("client.text transparent\nclient.muted none\n").ok(),
        "the config reads",
    );
    let theme = i3tui_tiles::Theme::of(&config);
    assert_eq!(theme.contrast_issue(i3tui_tiles::Role::Text), None);
    assert_eq!(theme.contrast_issue(i3tui_tiles::Role::Muted), None);
}

/// Two rows, one with a chip of wide characters.
struct Chipped;

impl i3tui_tiles::ChooserSource for Chipped {
    fn title(&self) -> String {
        "Find".to_owned()
    }

    fn rows(&mut self, _: &str) -> Vec<i3tui_tiles::Choice> {
        [("alpha", "日本"), ("bravo", "ok")]
            .iter()
            .map(|(name, chip)| i3tui_tiles::Choice {
                id: (*name).to_owned(),
                label: (*name).to_owned(),
                note: String::new(),
                ticked: false,
                tone: i3tui_tiles::Tone::Plain,
                chip: (*chip).to_owned(),
            })
            .collect()
    }

    fn pick(&mut self, _: Vec<String>) -> i3tui_tiles::Outcome {
        i3tui_tiles::Outcome::Handled
    }
}

#[test]
fn a_wide_chip_is_padded_by_cells_so_the_labels_line_up() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    m.choose(Box::new(Chipped));
    let terminal = crate::support::terminal(&mut m, 100, 30);
    let buffer = terminal.backend().buffer();
    // The column `word` starts at, on whatever row it is drawn.
    let column = |word: &str| -> u16 {
        let first = word.chars().next().map(String::from).unwrap_or_default();
        for y in 0..30u16 {
            for x in 0..100u16 {
                let here: String = (x..(x + 5).min(100))
                    .map(|x| buffer[(x, y)].symbol())
                    .collect();
                if buffer[(x, y)].symbol() == first && here == word {
                    return x;
                }
            }
        }
        panic!("{word} is drawn");
    };
    assert_eq!(column("alpha"), column("bravo"));
}

#[test]
fn an_overlay_on_a_tiny_screen_gives_no_cursor_off_it() {
    let draw = |m: &mut i3tui_tiles::Manager, width: u16, height: u16| {
        let area = Rect::new(0, 0, width, height);
        let mut buf = ratatui::buffer::Buffer::empty(area);
        m.render(area, &mut buf)
    };
    for (command, width, height) in [
        ("cmdline", 1, 1),
        ("help", 2, 2),
        ("help", 3, 30),
        ("picker commands", 3, 30),
    ] {
        let mut m = manager();
        let _ = m.run(command);
        let cursor = draw(&mut m, width, height);
        assert!(
            cursor.is_none_or(|at| at.x < width && at.y < height),
            "{command} at {width}x{height}: {cursor:?}"
        );
    }
}

/// `colour` as a corner has it: halfway to white.
fn lifted(colour: Color) -> Color {
    i3tui_theme::mix(colour, Color::Rgb(255, 255, 255), 50)
}

const CORNERS: [&str; 4] = ["┌", "┐", "└", "┘"];

#[test]
fn a_pane_s_corners_are_brighter_than_its_lines_focused_or_not() {
    let theme = Theme::default();
    for focus in ["heavy", "double", "thin"] {
        let mut m = manager_with(&format!(
            "lines middle\nfocus_border box\nfocus_lines {focus}\n"
        ));
        press(&mut m, "$mod+Return $mod+Return");
        let drawn = terminal(&mut m, 80, 24);
        let buf = drawn.backend().buffer();
        let mut seen = std::collections::BTreeSet::new();
        for y in 0..24 {
            for x in 0..80 {
                let cell = &buf[(x, y)];
                if CORNERS.contains(&cell.symbol()) {
                    let of = [theme.focused.colour(), theme.unfocused.colour()]
                        .into_iter()
                        .position(|line| cell.fg == lifted(line));
                    assert!(of.is_some(), "{focus} {x},{y}: {:?}", cell.fg);
                    seen.insert(of);
                } else if ["┬", "┴", "┳", "┻"].contains(&cell.symbol()) {
                    assert_eq!(cell.fg, theme.focused.colour(), "a join as its line");
                }
            }
        }
        assert_eq!(seen.len(), 2, "both panes have corners: {focus}");
    }
}

#[test]
fn the_focus_moving_changes_no_corner_s_shape() {
    for focus in ["heavy", "double"] {
        let mut m = manager_with(&format!(
            "lines middle\nfocus_border box\nfocus_lines {focus}\nstatusbars screen\n"
        ));
        press(&mut m, "$mod+Return $mod+Return");
        let turns = |m: &mut i3tui_tiles::Manager| -> Vec<(u16, u16, String)> {
            let drawn = terminal(m, 80, 24);
            let buf = drawn.backend().buffer();
            (0..24)
                .flat_map(|y| (0..80).map(move |x| (x, y)))
                .map(|(x, y)| (x, y, buf[(x, y)].symbol().to_owned()))
                .filter(|(.., symbol)| "┌┐└┘├┤┬┴┼┏┓┗┛┣┫┳┻╋╔╗╚╝╠╣╦╩╬".contains(symbol.as_str()))
                .collect()
        };
        let right = turns(&mut m);
        assert_eq!(
            right.len(),
            6,
            "four corners and two joins: {}",
            screen(&mut m, 80, 24)
        );
        assert!(
            right.iter().all(|(.., s)| "┌┐└┘┬┴".contains(s.as_str())),
            "all thin: {right:?}"
        );
        ok(m.run("focus left"), "it runs");
        assert_eq!(turns(&mut m), right, "{focus}");
        ok(m.run("focus parent"), "it runs");
        assert_eq!(turns(&mut m), right, "the container: {focus}");
    }
}

#[test]
fn a_floating_pane_s_corners_are_bright_and_thin() {
    let mut m = manager_with("lines middle\nfocus_lines heavy\n");
    press(&mut m, "$mod+Return $mod+Return");
    ok(m.run("floating toggle"), "it runs");
    let drawn = terminal(&mut m, 80, 24);
    let buf = drawn.backend().buffer();
    let corners: Vec<_> = buf
        .content()
        .iter()
        .filter(|cell| CORNERS.contains(&cell.symbol()))
        .map(|cell| cell.fg)
        .collect();
    // The top left one is on the grip, in the grip's own colours.
    assert_eq!(corners.len(), 4);
    assert_eq!(corners[1..], [lifted(Theme::default().focused.colour()); 3]);
}

/// The backgrounds drawn, and how many cells are on each.
fn grounds(m: &mut i3tui_tiles::Manager) -> std::collections::HashMap<Color, usize> {
    let drawn = terminal(m, 80, 24);
    let mut grounds = std::collections::HashMap::new();
    for cell in drawn.backend().buffer().content() {
        *grounds.entry(cell.bg).or_default() += 1;
    }
    grounds
}

#[test]
fn what_floats_is_shaded_and_the_panes_are_not() {
    let panel = Theme::default().panel.colour();
    let mut m = manager_with("client.tabs #010203\n");
    press(&mut m, "$mod+Return $mod+Return");
    assert_eq!(grounds(&mut m).get(&panel), None, "tiled panes alone");
    ok(m.run("floating toggle"), "it runs");
    let float = grounds(&mut m).get(&panel).copied().unwrap_or(0);
    assert!(float > 100, "the floating pane, {float} cells");
    ok(m.run("floating toggle"), "it runs");
    assert_eq!(grounds(&mut m).get(&panel), None, "tiled again");
    ok(m.run("help"), "it runs");
    let help = grounds(&mut m).get(&panel).copied().unwrap_or(0);
    assert!(help > 100, "help, {help} cells");
    press(&mut m, "Escape");
    ok(m.run("timer 5m"), "it runs");
    assert_eq!(
        grounds(&mut m).get(&panel),
        None,
        "the timer takes the screen"
    );
}

#[test]
fn a_transparent_panel_leaves_what_floats_on_the_panes_ground() {
    let panel = Theme::default().panel.colour();
    let mut m = manager_with("client.panel transparent\nclient.tabs #010203\n");
    press(&mut m, "$mod+Return $mod+Return");
    ok(m.run("floating toggle"), "it runs");
    ok(m.run("help"), "it runs");
    assert_eq!(grounds(&mut m).get(&panel), None);
}
