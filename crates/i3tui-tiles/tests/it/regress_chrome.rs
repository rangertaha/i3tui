//! Regressions in the chrome and drawing: each test holds a bug the bug
//! hunt of 2026-11-28 found and that is fixed, its comment saying what went
//! wrong.

use i3tui_text::cells::{CellStr, width};

use i3tui_tiles::testing::Driver as _;

use crate::shape::now;
use crate::support::{manager, manager_with, press, screen, terminal, type_in};

/// Emoji with VS16: one char of width 1 plus a selector of width 0, a
/// two-cell glyph as a string.
const HEART: &str = "\u{2764}\u{FE0F}";

#[test]
fn hunt_fit_never_gives_more_cells_than_asked() {
    let text = HEART.repeat(6);
    for cells in 0..=12 {
        let cut = CellStr::new(&text).fit(cells);
        assert!(
            width(&cut) <= cells,
            "fit({text:?}, {cells}) = {cut:?}, {} cells",
            width(&cut)
        );
    }
}

#[test]
fn hunt_bar_with_an_emoji_status_on_a_narrow_screen() {
    let mut m = manager();
    m.set_status(HEART.repeat(10));
    m.set_clock(HEART.repeat(10));
    for w in 1..=30 {
        let _ = screen(&mut m, w, 5);
    }
}

#[test]
fn hunt_picker_ctrl_u_empties_the_query() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+d");
    type_in(&mut m, "zzz");
    assert!(screen(&mut m, 80, 24).contains("nothing matches"));
    press(&mut m, "Ctrl+u");
    let shown = screen(&mut m, 80, 24);
    assert!(
        !shown.contains("nothing matches"),
        "Ctrl+u empties the picker's line: {shown}"
    );
}

#[test]
fn hunt_leader_panel_stays_off_the_bar_on_a_one_line_screen() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    press(&mut m, "space");
    assert!(m.overlay_open());
    let shown = screen(&mut m, 80, 1);
    let line = shown.lines().next().unwrap_or_default();
    assert!(
        !line.contains("SPC"),
        "the tiling has no rows; the panel is drawn over the bar: {shown:?}"
    );
}

#[test]
fn hunt_leader_panel_on_a_screen_of_no_rows_under_a_bar_at_the_foot() {
    for h in 0..=2 {
        let mut m = manager_with("bar {\n position bottom\n}");
        press(&mut m, "$mod+Return space");
        assert!(m.overlay_open());
        let _ = terminal(&mut m, 80, h);
    }
}

#[test]
fn hunt_every_overlay_on_every_tiny_screen() {
    let opens = [
        "$mod+d", "$mod+g", "space", "n", "question", "colon", "comma", "$mod+o",
    ];
    for open in opens {
        for w in 0..=14 {
            for h in 0..=6 {
                let mut m = manager();
                press(&mut m, "$mod+Return $mod+Return $mod+w");
                assert!(m.run(&format!("label 日本{HEART}語")).is_ok());
                m.set_status(format!("時計{HEART}"));
                m.set_clock(format!("時計{HEART}"));
                press(&mut m, open);
                type_in(&mut m, "t");
                let _ = terminal(&mut m, w, h);
            }
        }
    }
}

#[test]
fn hunt_map_escape_from_a_floating_origin() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return $mod+Shift+space");
    let before = (m.tree().current(), now(m.tree()), m.tree().focused());
    press(&mut m, "$mod+g Up Up Escape");
    assert_eq!(
        (m.tree().current(), now(m.tree()), m.tree().focused()),
        before
    );
    press(&mut m, "$mod+g");
    type_in(&mut m, "table 1");
    press(&mut m, "Escape");
    assert_eq!(
        (m.tree().current(), now(m.tree()), m.tree().focused()),
        before
    );
}

#[test]
fn hunt_map_escape_after_visiting_an_empty_workspace() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+2");
    let before = (m.tree().current(), now(m.tree()));
    press(&mut m, "$mod+g Up Up Down Down Escape");
    assert_eq!((m.tree().current(), now(m.tree())), before);
}

#[test]
fn hunt_many_tabs_on_a_narrow_screen() {
    let mut m = manager();
    press(
        &mut m,
        "$mod+Return $mod+Return $mod+Return $mod+Return $mod+Return $mod+w",
    );
    for w in 1..=12 {
        let _ = terminal(&mut m, w, 6);
    }
}

/// The widths `count` panes side by side share, weights alone:
/// compacting off (on, the focused part opens).
fn widths(count: usize, width: u16) -> Vec<u16> {
    let mut m = crate::support::manager_with("compact off");
    for _ in 0..count {
        press(&mut m, "$mod+Return");
    }
    m.shown(ratatui::layout::Rect::new(0, 0, width, 10))
        .iter()
        .map(|(_, area)| area.width)
        .collect()
}

fn spread(widths: &[u16]) -> u16 {
    widths.iter().max().copied().unwrap_or(0) - widths.iter().min().copied().unwrap_or(0)
}

#[test]
fn hunt_ten_equal_panes_in_thirty_cells_are_all_shown_at_their_minimum() {
    // Rounding once squeezed one out; now each pane is at least its
    // minimum (a cell inside, and its right line): two cells.
    let shown = widths(10, 21);
    assert_eq!(shown.len(), 10, "every pane is shown: {shown:?}");
    assert!(shown.iter().all(|width| *width >= 2), "{shown:?}");
    // Too small for every minimum: the focused pane alone.
    assert_eq!(widths(10, 19).len(), 1);
}

#[test]
fn hunt_seven_equal_panes_in_eighty_cells_share_evenly() {
    let shown = widths(7, 80);
    assert!(spread(&shown) <= 1, "equal weights: {shown:?}");
}

/// Round eleven: at 7 columns the bar cut the time to ` 2`, read as a
/// workspace's chip. The time is drawn whole, or not at all.
#[test]
fn hunt_bar_time_is_whole_or_gone() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    m.set_clock("23:45");
    for w in 1..=30 {
        let shown = screen(&mut m, w, 3);
        let bar = shown.lines().next().unwrap_or_default();
        assert!(
            bar.contains("23:45") || !bar.contains(['2', '3', '4', '5', ':']),
            "{w} columns: {bar:?}"
        );
    }
}

/// The cell after the last digit on the line of `screen` holding `what`:
/// a screen line has one symbol a cell.
fn last_digit_at(screen: &str, what: &str) -> Option<usize> {
    let line = screen.lines().find(|line| line.contains(what))?;
    line.chars()
        .enumerate()
        .filter(|(_, c)| c.is_ascii_digit())
        .map(|(at, _)| at + 1)
        .last()
}

/// Names were padded by characters: a wide one pushed its numbers right
/// by a cell for each wide character.
#[test]
fn metrics_keeps_its_columns_under_a_wide_pane_name() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    assert!(m.run("label 日本語の表").is_ok());
    assert!(m.run("metrics").is_ok());
    for _ in 0..3 {
        let _ = screen(&mut m, 160, 50);
    }
    let shown = screen(&mut m, 160, 50);
    let pane = last_digit_at(&shown, "pane.日");
    assert!(pane.is_some(), "{shown}");
    assert_eq!(pane, last_digit_at(&shown, "frame.layout"), "{shown}");
}

/// A pane whose marks have a legend, one of them a wide glyph.
struct Burning;

impl i3tui_tiles::Component for Burning {
    fn title(&self) -> std::borrow::Cow<'_, str> {
        std::borrow::Cow::Borrowed("Burning")
    }

    fn render(
        &mut self,
        _: ratatui::layout::Rect,
        _: &mut ratatui::buffer::Buffer,
        _: &i3tui_tiles::PaneView<'_>,
    ) {
    }

    fn legend(&self) -> Vec<(String, String)> {
        vec![
            ("🔥".to_owned(), "burning item".to_owned()),
            ("x".to_owned(), "burning other".to_owned()),
        ]
    }
}

/// The test host, its default pane [`Burning`]; a menu of two huge titles.
struct Hosted;

impl i3tui_tiles::Components for Hosted {
    fn names(&self) -> Vec<String> {
        vec!["burning".to_owned()]
    }

    fn default_name(&self) -> String {
        "burning".to_owned()
    }

    fn title(&self, _: &str) -> Option<String> {
        Some("Burning".to_owned())
    }

    fn create(
        &mut self,
        _: &str,
        _: Option<&serde_json::Value>,
    ) -> Option<Box<dyn i3tui_tiles::Component>> {
        Some(Box::new(Burning))
    }

    fn menu(&self) -> Vec<(String, Vec<i3tui_tiles::MenuEntry>)> {
        let entry = i3tui_tiles::MenuEntry {
            label: "Detach".to_owned(),
            key: String::new(),
            action: ":host detach".to_owned(),
        };
        vec![
            ("Z".repeat(40_000), vec![entry.clone()]),
            ("Z".repeat(40_000), vec![entry]),
        ]
    }
}

fn hosted() -> i3tui_tiles::Manager {
    let mut m = i3tui_tiles::Manager::new(crate::support::i3_config(), Box::new(Hosted));
    press(&mut m, "$mod+Return");
    m
}

/// Help padded a mark by characters: what a wide one means started a
/// cell to the right of the others.
#[test]
fn help_lines_up_what_a_wide_mark_means() {
    let mut m = hosted();
    assert!(m.run("help").is_ok());
    type_in(&mut m, "burning");
    let shown = screen(&mut m, 100, 30);
    let at = |what: &str| {
        shown
            .lines()
            .filter(|line| line.contains("     Burning"))
            .find_map(|line| line.find(what).map(|at| line[..at].chars().count()))
    };
    assert!(at("burning item").is_some(), "{shown}");
    assert_eq!(at("burning item"), at("burning other"), "{shown}");
}

/// Huge host menu titles overflowed the bar's width summed in a u16.
#[test]
fn the_menu_draws_huge_host_titles() {
    let mut m = hosted();
    assert!(m.run("menu").is_ok());
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains("ZZZ"), "{shown}");
}

/// A finder with a huge tab label.
struct HugeTab;

impl i3tui_tiles::ChooserSource for HugeTab {
    fn title(&self) -> String {
        "Find".to_owned()
    }

    fn rows(&mut self, _: &str) -> Vec<i3tui_tiles::Choice> {
        Vec::new()
    }

    fn tabs(&self) -> Vec<String> {
        vec!["T".repeat(70_000), "b".to_owned()]
    }

    fn pick(&mut self, _: Vec<String>) -> i3tui_tiles::Outcome {
        i3tui_tiles::Outcome::Handled
    }
}

/// A tab's place past the line's end overflowed a u16.
#[test]
fn a_finder_draws_a_huge_tab_label() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    m.choose(Box::new(HugeTab));
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains("Results"), "{shown}");
}

#[test]
fn an_open_stats_pane_takes_a_theme_chosen_after_it() {
    let mut m = manager();
    let _ = m.run("open");
    let _ = m.run("stats");
    let Some(tron) = i3tui_tiles::Theme::named("tron") else {
        panic!("tron is a theme");
    };
    let Some(light) = i3tui_tiles::Theme::named("light") else {
        panic!("light is a theme");
    };
    let in_tron = |m: &mut i3tui_tiles::Manager| {
        let shown = terminal(m, 100, 30);
        shown
            .backend()
            .buffer()
            .content()
            .iter()
            .filter(|cell| cell.fg == tron.focused.colour() || cell.fg == tron.ok.colour())
            .count()
    };
    m.set_theme(tron);
    assert!(in_tron(&mut m) > 0, "drawn in tron");
    m.set_theme(light);
    assert_eq!(in_tron(&mut m), 0);
}

/// On a screen one row high the command line is the bar's row: the
/// menu's line that says what an item does was drawn there in the muted
/// colour with no ground of its own, so it took the bar's selected tab
/// under it, neon on neon.
#[test]
fn the_menu_s_teaching_line_has_its_own_ground_on_a_one_row_screen() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let _ = m.run("menu");
    for width in [10, 18, 40] {
        let (buf, _) = i3tui_tiles::testing::draw(&mut m, width, 1);
        let faint = i3tui_tiles::testing::faint_text(&buf, m.theme());
        assert!(faint.is_empty(), "{width} wide:\n{}", faint.join("\n"));
    }
}

/// Settings' label and a colour's hex are typed in a row of the list:
/// each gave a cursor but never said which line it was typing in, so
/// the cursor showed with no line to hold it to. The line is recorded
/// where the input is drawn now, the one way to get a cursor.
#[test]
fn a_label_or_a_hex_typed_in_settings_holds_the_cursor_to_its_row() {
    for keys in ["Return", "Tab Return"] {
        let mut m = manager();
        press(&mut m, "$mod+Return");
        let _ = m.run("settings");
        press(&mut m, keys);
        for (width, height) in [(60, 20), (10, 2)] {
            let (_, cursor) = i3tui_tiles::testing::draw(&mut m, width, height);
            let screen = ratatui::layout::Rect::new(0, 0, width, height);
            if let Err(why) = i3tui_tiles::testing::check_cursor(&m, screen, cursor) {
                panic!("{keys} at {width}x{height}: {why}");
            }
            assert!(
                width < 20 || cursor.is_some(),
                "{keys}: a cursor to type at"
            );
        }
    }
}

/// A pane's mode letter sits on the line left of it. With a compact
/// pane there, that cell is filled in the lines' colour, and the letter,
/// drawn in the same colour with no ground of its own, vanished.
#[test]
fn a_mode_letter_beside_a_compact_pane_reads() {
    let mut m = manager_with("mode_chip on");
    press(&mut m, "$mod+Return $mod+Return");
    let _ = m.run("split v");
    let _ = m.run("open");
    let _ = m.run("focus down");
    // Narrow enough that the first pane is compact, a column or two.
    let (buf, _) = i3tui_tiles::testing::draw(&mut m, 20, 16);
    let faint = i3tui_tiles::testing::faint_text(&buf, m.theme());
    assert!(faint.is_empty(), "{}", faint.join("\n"));
}

/// Settings' Colours tab drew its swatches from the theme it opened
/// over, so a theme set while it was open (a config read again) showed
/// the old colours until a key was pressed.
#[test]
fn the_colours_tab_shows_a_theme_set_while_it_is_open() {
    use i3tui_tiles::testing::{colours, draw, stale_cells, tagged};
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let _ = m.run("settings");
    press(&mut m, "Tab");
    let _ = draw(&mut m, 60, 20);
    m.set_theme(tagged(3));
    let (buf, _) = draw(&mut m, 60, 20);
    let stale = stale_cells(&buf, &colours(&i3tui_tiles::Theme::default()));
    assert!(stale.is_empty(), "{}", stale.join("\n"));
}

/// Round 4: a pane's row put in the `:` line by Tab, then the pane closed
/// behind the menu. Enter ran the top row for what was typed, another
/// pane's, as round 3 had fixed only for a row moved onto.
#[test]
fn hunt_a_tab_completed_pane_closed_behind_the_menu_runs_nothing() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return $mod+Return");
    let panes = m.tree().panes();
    let last = panes[panes.len() - 1];
    let name = m.pane_name(last);
    let typed: String = name.chars().take(name.chars().count() - 1).collect();
    press(&mut m, "colon");
    type_in(&mut m, &typed);
    // Tab until the line holds the last pane's name.
    for _ in 0..8 {
        press(&mut m, "Tab");
        if screen(&mut m, 100, 30).contains(&format!(":{name}")) {
            break;
        }
    }
    assert!(
        screen(&mut m, 100, 30).contains(&format!(":{name}")),
        "{name}"
    );
    m.close_pane(last);
    let before = now(m.tree());
    press(&mut m, "Return");
    assert_eq!(now(m.tree()), before, "nothing opened or focused");
}

/// Round 5: two panes with one name, the `:` line Tab-completed to one of
/// them, then one of the two closed behind the menu. A row was found
/// again by its text, so Enter focused the other pane of that name even
/// when the one chosen was the one closed.
#[test]
fn hunt_two_panes_of_one_name_are_told_apart_after_a_close() {
    let mut changed = 0;
    for close in [1, 2] {
        let mut m = manager();
        press(&mut m, "$mod+Return $mod+Return $mod+Return");
        let panes = m.tree().panes();
        for pane in &panes[1..] {
            assert!(m.focus_pane(*pane));
            assert!(m.run("label dup").is_ok());
        }
        assert!(m.focus_pane(panes[0]));
        press(&mut m, "colon");
        type_in(&mut m, "du");
        press(&mut m, "Tab");
        assert!(screen(&mut m, 100, 30).contains(":dup"));
        m.close_pane(panes[close]);
        let before = m.tree().focused();
        press(&mut m, "Return");
        if m.tree().focused() != before {
            changed += 1;
        }
    }
    // The one chosen is focused when the other closed, nothing when it
    // was the one closed.
    assert_eq!(changed, 1, "focus moved in both runs");
}

/// Help's line is typed in from the first frame: drawn as components,
/// its prompt placed a cursor only where focus was, and nothing held it
/// there, so help showed no cursor at all.
#[test]
fn help_s_line_has_a_cursor_from_its_first_frame() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    assert!(m.run("help").is_ok());
    let (_, cursor) = i3tui_tiles::testing::draw(&mut m, 80, 24);
    assert!(cursor.is_some(), "a cursor to type at");
}

/// Each role's swatch in the Colours tab is drawn in that role's colour.
#[test]
fn each_swatch_in_the_colours_tab_is_its_role_s_colour() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    assert!(m.run("settings").is_ok());
    press(&mut m, "Tab");
    let (buf, _) = i3tui_tiles::testing::draw(&mut m, 100, 30);
    let text = i3tui_tiles::Role::Text;
    let want = m.theme().colour(text);
    let found = (0..buf.area.height).find_map(|y| {
        let line: String = (0..buf.area.width)
            .map(|x| buf[(x, y)].symbol().to_owned())
            .collect();
        let at = line.find("███ text ")?;
        let x = u16::try_from(line[..at].chars().count()).ok()?;
        Some(buf[(x, y)].fg)
    });
    assert_eq!(found, Some(want));
}

/// The leader's panel grown by Tab once it was up: drawn on until it is
/// at its height, never left cut short.
#[test]
fn a_panel_that_grows_is_drawn_until_it_has() {
    let mut m = crate::support::manager();
    m.set_smooth(true);
    crate::support::press(&mut m, "$mod+Return space");
    let settled = |m: &mut i3tui_tiles::Manager| {
        for _ in 0..200 {
            let shown = crate::support::screen(m, 80, 24);
            if !m.animating() {
                return shown;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("it never came to rest");
    };
    let _ = settled(&mut m);
    crate::support::press(&mut m, "f");
    let short = settled(&mut m);
    crate::support::press(&mut m, "BackSpace");
    let grown = settled(&mut m);
    assert_ne!(short, grown);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(crate::support::screen(&mut m, 80, 24), grown);
}

/// One left midway by the client that saw it (detached) is not waited on
/// for ever: nothing draws it to its end.
#[test]
fn a_panel_no_longer_drawn_comes_to_rest() {
    let mut m = crate::support::manager();
    m.set_smooth(true);
    crate::support::press(&mut m, "$mod+Return space");
    let _ = crate::support::screen(&mut m, 80, 24);
    assert!(m.animating());
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert!(!m.animating());
}
