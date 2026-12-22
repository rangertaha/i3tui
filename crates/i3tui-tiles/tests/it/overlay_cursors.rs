//! An overlay's cursor is on an item, not a place: rows coming and going
//! under it leave it on what it was on, and Enter or a click acts on the
//! row drawn as the one on.

use i3tui_tiles::testing::Driver as _;
use ratatui::crossterm::event::{MouseButton, MouseEventKind};

use crate::support::{manager, press, screen};

/// Four panes, and the picker's Open tab on the third.
fn picker_on_the_third() -> (i3tui_tiles::Manager, Vec<i3tui_tiles::PaneId>) {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return $mod+Return $mod+Return");
    let panes = m.tree().panes();
    assert_eq!(panes.len(), 4);
    assert!(m.run("picker open").is_ok());
    // The rows run up from the prompt, the first pane by it.
    press(&mut m, "Up Up");
    let _ = screen(&mut m, 80, 24);
    (m, panes)
}

#[test]
fn the_picker_stays_on_its_pane_when_one_above_it_closes() {
    let (mut m, panes) = picker_on_the_third();
    assert!(m.kill_pane(panes[0]));
    assert!(m.overlay_open(), "the picker stays open");
    let _ = screen(&mut m, 80, 24);
    press(&mut m, "Return");
    assert_eq!(m.tree().focused(), Some(panes[2]), "the pane it was on");
}

#[test]
fn a_click_on_a_picker_row_picks_the_pane_drawn_there() {
    let (mut m, panes) = picker_on_the_third();
    // Where the second pane's row was drawn: the rows run up from the
    // prompt, past the frames between, so the second is four lines up.
    let shown = screen(&mut m, 80, 24);
    let lines: Vec<&str> = shown.lines().collect();
    let Some(prompt) = lines.iter().position(|line| line.contains("│> ")) else {
        panic!("the picker's prompt drawn: {shown}");
    };
    let y = prompt - 4;
    let Some(x) = lines[y].chars().position(|c| c == '│') else {
        panic!("the picker's second row drawn: {shown}");
    };
    let row = ratatui::layout::Rect::new(
        u16::try_from(x).unwrap_or_default(),
        u16::try_from(y).unwrap_or_default(),
        1,
        1,
    );
    // The first pane goes before the click lands: no draw between.
    assert!(m.kill_pane(panes[0]));
    let click = |kind| ratatui::crossterm::event::MouseEvent {
        kind,
        column: row.x + 2,
        row: row.y,
        modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
    };
    let _ = m.mouse(click(MouseEventKind::Down(MouseButton::Left)));
    let _ = m.mouse(click(MouseEventKind::Up(MouseButton::Left)));
    assert_eq!(m.tree().focused(), Some(panes[1]), "the pane drawn there");
}

/// Rows a test changes while the chooser is open, as results that
/// arrive do, and the ids picked.
struct Arriving {
    rows: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    picked: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
}

impl i3tui_tiles::ChooserSource for Arriving {
    fn title(&self) -> String {
        "Arriving".to_owned()
    }

    fn rows(&mut self, text: &str) -> Vec<i3tui_tiles::Choice> {
        self.rows
            .borrow()
            .iter()
            .filter(|row| row.contains(text))
            .map(|row| i3tui_tiles::Choice {
                id: row.clone(),
                label: row.clone(),
                note: String::new(),
                ticked: false,
                tone: i3tui_tiles::Tone::Plain,
                chip: String::new(),
            })
            .collect()
    }

    fn pick(&mut self, ids: Vec<String>) -> i3tui_tiles::Outcome {
        self.picked.borrow_mut().extend(ids);
        i3tui_tiles::Outcome::Handled
    }

    fn stale(&self) -> bool {
        true
    }
}

#[test]
fn a_chooser_stays_on_its_row_when_rows_arrive_above_it() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let rows = std::rc::Rc::new(std::cell::RefCell::new(vec![
        "beta".to_owned(),
        "gamma".to_owned(),
        "delta".to_owned(),
    ]));
    let picked = std::rc::Rc::default();
    m.choose(Box::new(Arriving {
        rows: std::rc::Rc::clone(&rows),
        picked: std::rc::Rc::clone(&picked),
    }));
    press(&mut m, "Up");
    let up = screen(&mut m, 60, 16);
    assert!(up.contains(">gamma"), "on gamma: {up}");
    rows.borrow_mut().insert(0, "alpha".to_owned());
    let up = screen(&mut m, 60, 16);
    assert!(up.contains(">gamma"), "still on gamma: {up}");
    press(&mut m, "Return");
    assert_eq!(*picked.borrow(), vec!["gamma".to_owned()]);
}

#[test]
fn the_map_stays_on_its_node_when_a_pane_above_it_closes() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return $mod+Return $mod+Return");
    let panes = m.tree().panes();
    assert!(m.run("map").is_ok());
    // It opens on the focused pane, the fourth: up one to the third.
    press(&mut m, "k");
    let _ = screen(&mut m, 80, 30);
    assert!(m.kill_pane(panes[0]));
    let _ = screen(&mut m, 80, 30);
    press(&mut m, "Return");
    assert!(!m.overlay_open());
    assert_eq!(m.tree().focused(), Some(panes[2]), "the node it was on");
}

mod random {
    //! Each overlay opened, then random keys, filters, clicks on what was
    //! drawn, turns of the wheel, resizes and rows coming and going.
    //! After every step the row on is among the rows drawn and a click
    //! reaches it, and Esc closes it with nothing of it left.

    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_tiles::Manager;
    use i3tui_tiles::testing::Driver as _;
    use i3tui_tiles::testing::{check_cursor, check_hits, check_pool, check_row_on, draw};
    use proptest::prelude::*;
    use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    use ratatui::layout::Rect;

    use super::Arriving;
    use crate::support::{manager, press, type_in};

    /// How each overlay opens.
    const OVERLAYS: &[&str] = &[
        "help",
        "picker launch",
        "picker open",
        "picker commands",
        "map",
        "settings",
        "explore",
        "menu",
        "leader",
        "choose",
        "cmdline",
    ];

    /// Keys that move, filter, tick and turn tabs.
    const KEYS: &[&str] = &[
        "j",
        "k",
        "Down",
        "Up",
        "PageDown",
        "PageUp",
        "Home",
        "End",
        "G",
        "g g",
        "Ctrl+d",
        "Ctrl+u",
        "Tab",
        "Shift+Tab",
        "Left",
        "Right",
        "BackSpace",
        "slash",
        "h",
        "l",
    ];

    /// Text a filter may be given.
    const TYPED: &[&str] = &["a", "e", "s", "pa", "zz", "1"];

    #[derive(Debug, Clone)]
    enum Step {
        Key(usize),
        Type(usize),
        /// A click on the `n`th row drawn, or off every row.
        Click(usize),
        Wheel(bool),
        Resize(u16, u16),
        /// A pane opened behind the overlay, or one closed.
        Open,
        Close(usize),
        /// The chooser's rows: one put first, or the first taken.
        Arrive,
        Leave,
        Enter,
        Esc,
    }

    fn step() -> impl Strategy<Value = Step> {
        prop_oneof![
            6 => (0..KEYS.len()).prop_map(Step::Key),
            // Up and Down move in every list, typing or not.
            3 => prop_oneof![Just(2usize), Just(3usize)].prop_map(Step::Key),
            1 => (0..TYPED.len()).prop_map(Step::Type),
            2 => (0usize..12).prop_map(Step::Click),
            1 => any::<bool>().prop_map(Step::Wheel),
            1 => (20u16..120, 6u16..40).prop_map(|(w, h)| Step::Resize(w, h)),
            1 => Just(Step::Open),
            3 => (0usize..8).prop_map(Step::Close),
            2 => Just(Step::Arrive),
            1 => Just(Step::Leave),
            1 => Just(Step::Enter),
            1 => Just(Step::Esc),
        ]
    }

    /// A folder of folders and files for the explorer.
    fn files() -> tempfile::TempDir {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("a folder to test in");
        };
        for n in 0..12 {
            let sub = dir.path().join(format!("dir{n:02}"));
            std::fs::create_dir_all(&sub).unwrap_or_else(|err| panic!("{err}"));
            for f in 0..3 {
                std::fs::write(sub.join(format!("file{f}.txt")), "")
                    .unwrap_or_else(|err| panic!("{err}"));
            }
            std::fs::write(dir.path().join(format!("top{n:02}.md")), "")
                .unwrap_or_else(|err| panic!("{err}"));
        }
        dir
    }

    struct World {
        m: Manager,
        size: (u16, u16),
        dir: tempfile::TempDir,
        rows: Rc<RefCell<Vec<String>>>,
        arrived: usize,
    }

    impl World {
        /// How many of the overlay's rows are drawn, each a place to click.
        fn row_count(&self) -> usize {
            self.m
                .hit_areas()
                .into_iter()
                .filter(|hit| hit.target.starts_with("Overlay(Row("))
                .count()
        }

        fn open(&mut self, which: &str) {
            match which {
                "explore" => self.m.explore(self.dir.path().to_path_buf()),
                "choose" => self.m.choose(Box::new(Arriving {
                    rows: Rc::clone(&self.rows),
                    picked: Rc::default(),
                })),
                command => {
                    let _ = self.m.run(command);
                }
            }
        }

        fn mouse(&mut self, kind: MouseEventKind, at: (u16, u16)) {
            let _ = self.m.mouse(MouseEvent {
                kind,
                column: at.0,
                row: at.1,
                modifiers: KeyModifiers::NONE,
            });
        }

        fn run(&mut self, step: &Step) {
            match step {
                Step::Key(at) => {
                    press(&mut self.m, KEYS[*at]);
                }
                Step::Type(at) => type_in(&mut self.m, TYPED[*at]),
                Step::Click(nth) => {
                    let rows: Vec<Rect> = self
                        .m
                        .hit_areas()
                        .into_iter()
                        .filter(|hit| hit.target.starts_with("Overlay(Row("))
                        .map(|hit| hit.area)
                        .collect();
                    let at = rows
                        .get(*nth)
                        .map_or((0, self.size.1 - 1), |row| (row.x, row.y));
                    self.mouse(MouseEventKind::Down(MouseButton::Left), at);
                    self.mouse(MouseEventKind::Up(MouseButton::Left), at);
                }
                Step::Wheel(down) => {
                    let kind = if *down {
                        MouseEventKind::ScrollDown
                    } else {
                        MouseEventKind::ScrollUp
                    };
                    self.mouse(kind, (self.size.0 / 2, self.size.1 / 2));
                }
                Step::Resize(w, h) => self.size = (*w, *h),
                Step::Open => {
                    let _ = self.m.open(None);
                }
                Step::Close(nth) => {
                    let panes = self.m.tree().panes();
                    if panes.len() > 1
                        && let Some(pane) = panes.get(nth % panes.len())
                    {
                        let _ = self.m.kill_pane(*pane);
                    }
                }
                Step::Arrive => {
                    self.arrived += 1;
                    self.rows
                        .borrow_mut()
                        .insert(0, format!("new{}", self.arrived));
                }
                Step::Leave => {
                    let mut rows = self.rows.borrow_mut();
                    if !rows.is_empty() {
                        rows.remove(0);
                    }
                }
                Step::Enter => {
                    press(&mut self.m, "Return");
                }
                Step::Esc => {
                    press(&mut self.m, "Escape");
                }
            }
        }
    }

    /// The text of each row drawn, by its place in the list, marks taken
    /// out: what a person reads the row as.
    fn rows_drawn(m: &Manager, buf: &ratatui::buffer::Buffer) -> Vec<(usize, String)> {
        m.hit_areas()
            .into_iter()
            .filter_map(|hit| {
                let row = hit
                    .target
                    .strip_prefix("Overlay(Row(")?
                    .strip_suffix("))")?
                    .parse()
                    .ok()?;
                let text: String = (hit.area.x..hit.area.right())
                    .map(|x| buf[(x, hit.area.y)].symbol().to_owned())
                    .collect();
                let text = text
                    .replace(" ◂ focused", "")
                    .trim_start_matches(|c: char| {
                        c == '>' || c == '+' || c.is_whitespace() || c.is_ascii_digit()
                    })
                    .trim()
                    .to_owned();
                Some((row, text))
            })
            .collect()
    }

    /// The text of the row on, as drawn.
    fn row_on_text(m: &Manager, buf: &ratatui::buffer::Buffer) -> Option<String> {
        let on = m.drawn_row_on()?;
        rows_drawn(m, buf)
            .into_iter()
            .find(|(row, _)| *row == on)
            .map(|(_, text)| text)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(160))]

        #[test]
        fn an_overlay_s_row_on_stays_drawn_and_esc_leaves_nothing(
            which in 0..OVERLAYS.len(),
            steps in prop::collection::vec(step(), 1..30),
        ) {
            let which = OVERLAYS[which];
            let mut world = World {
                m: manager(),
                size: (80, 24),
                dir: files(),
                rows: Rc::new(RefCell::new((0..30).map(|n| format!("row{n:02}")).collect())),
                arrived: 0,
            };
            for _ in 0..6 {
                let _ = world.m.open(None);
            }
            let theme = *world.m.theme();
            world.open(which);
            for (at, step) in steps.iter().enumerate() {
                if !world.m.overlay_open() {
                    world.open(which);
                }
                let was_open = world.m.overlay_open();
                let (w, h) = world.size;
                let (before, _) = draw(&mut world.m, w, h);
                let was_on = row_on_text(&world.m, &before);
                let was_on_a_row = matches!(step, Step::Click(nth) if world.row_count() > *nth);
                world.run(step);
                let (w, h) = world.size;
                let (buf, cursor) = draw(&mut world.m, w, h);
                // Enter in the picker's Open tab goes to the pane drawn
                // as the one on. A launcher row (a component's name, with
                // no workspace) opens a new pane, so it is left out.
                if matches!(step, Step::Enter)
                    && which == "picker open"
                    && let Some(was) = &was_on
                    && was.starts_with("Table ")
                    && was.contains(" workspace ")
                {
                    let name = world
                        .m
                        .tree()
                        .focused()
                        .map(|pane| world.m.pane_name(pane))
                        .unwrap_or_default();
                    prop_assert!(
                        was.starts_with(&format!("{name} ")),
                        "{}, step {}: Enter went to {} from the row {}", which, at, name, was
                    );
                }
                // Rows came or went behind it: the row on is the one it
                // was on, while that one is still drawn.
                if matches!(step, Step::Open | Step::Close(_) | Step::Arrive | Step::Leave)
                    && let Some(was) = was_on
                    && rows_drawn(&world.m, &buf).iter().any(|(_, text)| *text == was)
                {
                    prop_assert_eq!(
                        row_on_text(&world.m, &buf), Some(was),
                        "{}, step {} {:?}: the row on moved off its item", which, at, step
                    );
                }
                let screen = Rect::new(0, 0, w, h);
                let say = |why: String| TestCaseError::fail(format!("{which}, step {at} {step:?}: {why}"));
                check_pool(&world.m).map_err(say)?;
                check_hits(&world.m, screen).map_err(say)?;
                check_cursor(&world.m, screen, cursor).map_err(say)?;
                check_row_on(&world.m).map_err(say)?;
                if was_open && !world.m.overlay_open() {
                    // Closed: nothing of it drawn, and no colours left.
                    prop_assert_eq!(world.m.drawn_row_on(), None, "{}, step {} {:?}: a row on, closed", which, at, step);
                    // Closed by Esc or a click off its rows, nothing ran, so
                    // the theme is as it was. Enter or a row clicked runs
                    // what it shows, and a command may set the theme.
                    let ran_nothing = matches!(step, Step::Esc)
                        || matches!(step, Step::Click(_)) && !was_on_a_row;
                    if ran_nothing {
                        prop_assert_eq!(*world.m.theme(), theme, "{}, step {} {:?}: the theme", which, at, step);
                    }
                }
            }
        }
    }
}
