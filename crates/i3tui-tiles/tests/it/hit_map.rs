//! The hit map: a click lands on what the last draw put under it.
//!
//! Drawing records each place a click means something, and the mouse
//! only looks points up there. For random layouts, bars and overlays at
//! random sizes, every area recorded is on the screen and a click at
//! each of its corners reaches it (or what was drawn over it there),
//! and the mouse code never lays anything out again.

use std::path::Path;

use i3tui_tiles::{Event, Manager};
use proptest::prelude::*;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use crate::support::{manager_with, press, some};

/// Commands that shape a layout, a step each.
pub(crate) const STEPS: &[&str] = &[
    "open",
    "open",
    "open",
    "split h",
    "split v",
    "layout tabbed",
    "layout stacking",
    "layout toggle split",
    "explode",
    "implode",
    "set borders focus",
    "floating toggle",
    "focus left",
    "focus right",
    "focus up",
    "focus parent",
    "fullscreen toggle",
    "workspace 2",
    "workspace 1",
    "open vtabs",
    "open stats",
    "open metrics",
    "monitor",
];

/// Ways to open each overlay, `None` for none open.
pub(crate) const OVERLAYS: &[Option<&str>] = &[
    None,
    Some("menu"),
    Some("menu workspace"),
    Some("picker"),
    Some("map"),
    Some("settings"),
    Some("help"),
    Some("leader"),
    Some("timer 5m"),
    Some("notices"),
    Some("cmdline"),
    Some("cmdline layo"),
    Some("@choose"),
    Some("@kill"),
];

/// The step `name`, by its place in [`STEPS`].
pub(crate) fn step(name: &str) -> usize {
    match STEPS.iter().position(|step| *step == name) {
        Some(at) => at,
        None => panic!("{name} is a step"),
    }
}

/// A layout to build: the config's lines, the steps, the overlay.
#[derive(Debug, Clone)]
pub(crate) struct Shape {
    pub(crate) config: String,
    pub(crate) steps: Vec<usize>,
    pub(crate) overlay: usize,
}

/// The configs tried: the bar at either end, a status line or none, the
/// mode's letter in the corners or not.
const CONFIGS: &[&str] = &[
    "",
    "bar {\n  position bottom\n}",
    "statusbars screen\nmode_chip on",
    "bar {\n  position bottom\n}\nstatusbars screen",
    "mode_chip on\nname_chip off",
    "confirm_kill on",
];

pub(crate) fn shape() -> impl Strategy<Value = Shape> {
    (
        0..CONFIGS.len(),
        proptest::collection::vec(0..STEPS.len(), 0..14),
        0..OVERLAYS.len(),
    )
        .prop_map(|(config, steps, overlay)| Shape {
            config: CONFIGS[config].to_owned(),
            steps,
            overlay,
        })
}

/// The manager `shape` builds, its overlay open.
pub(crate) fn build(shape: &Shape) -> Manager {
    let mut m = manager_with(&shape.config);
    for step in &shape.steps {
        let _ = m.command(STEPS[*step]);
    }
    match OVERLAYS[shape.overlay] {
        None => {}
        Some("@choose") => {
            press(&mut m, "Ctrl+o");
        }
        Some("@kill") => {
            let _ = m.command("kill");
        }
        Some(command) => {
            let _ = m.command(command);
        }
    }
    m
}

/// `m` drawn on a screen of `width` by `height`: the buffer and the
/// cursor.
pub(crate) fn draw(m: &mut Manager, width: u16, height: u16) -> (Buffer, Option<Position>) {
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    let cursor = m.render(area, &mut buf);
    (buf, cursor)
}

/// How many cases a property runs: `PROPTEST_CASES` when set, for a
/// longer hunt, else `default`.
pub(crate) fn cases(default: u32) -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(default)
}

fn corners(area: Rect) -> [Position; 4] {
    let (right, bottom) = (area.right() - 1, area.bottom() - 1);
    [
        Position::new(area.x, area.y),
        Position::new(right, area.y),
        Position::new(area.x, bottom),
        Position::new(right, bottom),
    ]
}

fn press_at(at: Position) -> Event {
    Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: at.x,
        row: at.y,
        modifiers: KeyModifiers::NONE,
    })
}

/// Every area on the screen; at each corner the one drawn on top there
/// is what a click reaches; a click on a pane's corner focuses it.
fn check(shape: &Shape, width: u16, height: u16) -> Result<(), TestCaseError> {
    let mut m = build(shape);
    let _ = draw(&mut m, width, height);
    let screen = Rect::new(0, 0, width, height);
    let areas = m.hit_areas();
    for hit in &areas {
        prop_assert!(!hit.area.is_empty(), "{hit:?} is empty");
        prop_assert_eq!(
            hit.area.intersection(screen),
            hit.area,
            "{:?} runs off the screen",
            hit
        );
        for corner in corners(hit.area) {
            let top = areas
                .iter()
                .filter(|other| other.area.contains(corner))
                .max_by_key(|other| other.z);
            prop_assert_eq!(
                m.hit_at(corner),
                top.map(|top| top.target.clone()),
                "at {:?}",
                corner
            );
            let Some(top) = top else { continue };
            // A pane's own corner, nothing over it: a click there
            // focuses it (no overlay to take it).
            if top.z == hit.z
                && hit.target.starts_with("Pane(")
                && OVERLAYS[shape.overlay].is_none()
            {
                let mut again = build(shape);
                let _ = draw(&mut again, width, height);
                let _ = again.update(press_at(corner));
                prop_assert_eq!(again.tree().focused(), hit.pane, "a click at {:?}", corner);
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(48),
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_click_at_any_corner_of_what_was_drawn_reaches_it(
        shape in shape(),
        width in 1u16..140,
        height in 1u16..48,
    ) {
        check(&shape, width, height)?;
    }
}

/// A mouse event of kind `kind` (0 to 6) at `at`.
fn mouse_event(kind: u8, at: Position, shift: bool) -> Event {
    let kind = match kind {
        0 => MouseEventKind::Down(MouseButton::Left),
        1 => MouseEventKind::Down(MouseButton::Right),
        2 => MouseEventKind::Drag(MouseButton::Left),
        3 => MouseEventKind::Drag(MouseButton::Right),
        4 => MouseEventKind::Up(MouseButton::Left),
        5 => MouseEventKind::ScrollDown,
        _ => MouseEventKind::ScrollUp,
    };
    let modifiers = if shift {
        KeyModifiers::SHIFT
    } else {
        KeyModifiers::NONE
    };
    Event::Mouse(MouseEvent {
        kind,
        column: at.x,
        row: at.y,
        modifiers,
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(32),
        ..ProptestConfig::default()
    })]

    /// Presses, drags, releases and the wheel anywhere, a draw between
    /// each: nothing panics and the pool stays in step.
    #[test]
    fn any_mouse_on_any_layout_keeps_the_manager_whole(
        shape in shape(),
        width in 1u16..120,
        height in 1u16..40,
        events in proptest::collection::vec((0u8..7, 0u16..120, 0u16..40, any::<bool>()), 1..40),
    ) {
        let mut m = build(&shape);
        let _ = draw(&mut m, width, height);
        for (kind, x, y, shift) in events {
            let at = Position::new(x % width, y % height);
            let _ = m.update(mouse_event(kind, at, shift));
            let _ = draw(&mut m, width, height);
        }
        if let Err(why) = m.check_consistent() {
            return Err(TestCaseError::fail(why));
        }
    }
}

/// A tabbed container beside a split, the line between them held and
/// dragged: the line moves where the mouse goes, as it was drawn.
#[test]
fn a_line_beside_tabs_moves_with_the_mouse() {
    let mut m = manager_with("");
    for command in [
        "open",
        "open",
        "split v",
        "open",
        "layout tabbed",
        "focus parent",
    ] {
        let _ = m.command(command);
    }
    let _ = m.command("focus left");
    let _ = draw(&mut m, 80, 20);
    let borders: Vec<_> = m
        .hit_areas()
        .into_iter()
        .filter(|hit| hit.target.contains("across: true"))
        .collect();
    assert!(!borders.is_empty(), "a line down between the two");
    let line = borders[0].area;
    let from = Position::new(line.x, line.y + line.height / 2);
    let _ = m.update(press_at(from));
    let _ = m.update(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Drag(MouseButton::Left),
        column: from.x + 10,
        row: from.y,
        modifiers: KeyModifiers::NONE,
    }));
    let _ = draw(&mut m, 80, 20);
    let moved = m
        .hit_areas()
        .into_iter()
        .find(|hit| hit.target.contains("across: true"))
        .map(|hit| hit.area.x);
    assert_eq!(moved, Some(from.x + 10), "the line where the mouse let it");
}

/// A floating pane over an exploded container's outline: a click on it
/// there is the floating pane's, drawn on top, never the outline's
/// under it.
#[test]
fn a_floating_pane_over_an_exploded_outline_takes_the_click() {
    let mut m = manager_with("");
    for command in [
        "open",
        "open",
        "split v",
        "open",
        "explode",
        "open",
        "floating toggle",
    ] {
        let _ = m.command(command);
    }
    let float = some(m.tree().focused(), "the floating pane");
    let target = format!("Pane({float:?})");
    let _ = draw(&mut m, 60, 20);
    let areas = m.hit_areas();
    let Some(over) = areas
        .iter()
        .filter(|hit| hit.target == target)
        .map(|hit| hit.area)
        .next()
    else {
        panic!("the floating pane drawn");
    };
    let Some(at) = areas
        .iter()
        .filter(|hit| hit.target.starts_with("Group("))
        .flat_map(|hit| hit.area.positions())
        .find(|at| over.contains(*at) && m.hit_at(*at).as_ref() == Some(&target))
    else {
        panic!("an outline under the floating pane's inside");
    };
    let _ = m.command("focus left");
    let _ = draw(&mut m, 60, 20);
    let _ = m.update(press_at(at));
    assert_eq!(m.tree().focused(), Some(float), "the click at {at:?}");
}

/// A screen one row high, a pane's mode letter set on the row past it:
/// no target is recorded past the screen.
#[test]
fn no_target_is_recorded_past_the_screen() {
    let shape = Shape {
        config: "statusbars screen\nmode_chip on".to_owned(),
        steps: vec![step("open vtabs"), step("floating toggle")],
        overlay: 0,
    };
    let mut m = build(&shape);
    let _ = draw(&mut m, 4, 1);
    let screen = Rect::new(0, 0, 4, 1);
    for hit in m.hit_areas() {
        assert_eq!(hit.area.intersection(screen), hit.area, "{hit:?}");
    }
}

/// The mouse code: the module that reads presses, and every overlay's
/// `click`. None of it may lay out or measure what was drawn again.
#[test]
fn mouse_code_only_reads_the_hit_map() {
    const FORBIDDEN: &[&str] = &[
        "crate::layout",
        "place(",
        "place_subtree(",
        "drawn_span(",
        "Rect::new(",
        ".inner(",
        "floating(",
        "overlay(",
        "panel_area(",
        "forms_area(",
        "Screen::",
        "row_at(",
        "at.y -",
        "at.x -",
        ".contains(at)",
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut bodies = vec![(
        "manager/mouse.rs".to_owned(),
        read(&root.join("manager/mouse.rs")),
    )];
    for entry in walk(&root.join("chrome")) {
        let text = read(&entry);
        let name = entry.display().to_string();
        for body in click_bodies(&text) {
            bodies.push((name.clone(), body));
        }
    }
    let mut found = Vec::new();
    for (name, body) in &bodies {
        for (n, line) in body.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for word in FORBIDDEN {
                if code.contains(word) {
                    found.push(format!(
                        "{name}: `{word}` in line {}: {}",
                        n + 1,
                        line.trim()
                    ));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "mouse code works out geometry instead of reading the hit map:\n{}",
        found.join("\n")
    );
}

fn read(path: &Path) -> String {
    match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => panic!("{}: {err}", path.display()),
    }
}

/// Every `.rs` file under `dir`.
fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    files
}

/// The bodies of every `fn click(` in `text`, to its closing brace.
fn click_bodies(text: &str) -> Vec<String> {
    let mut bodies = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("fn click(") {
        let from = &rest[at..];
        let mut depth = 0usize;
        let mut end = from.len();
        let mut opened = false;
        for (i, c) in from.char_indices() {
            match c {
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' => {
                    depth = depth.saturating_sub(1);
                    if opened && depth == 0 {
                        end = i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        bodies.push(from[..end].to_owned());
        rest = &from[end..];
    }
    bodies
}

/// The map's preview of the node on is the map's: a click there keeps
/// the map open (it was a click off it, which closed it), and the
/// preview's cells are recorded as the overlay's.
#[test]
fn a_click_on_the_map_s_preview_keeps_the_map_open() {
    let mut m = manager_with("");
    for command in ["open", "open", "split v", "open", "map"] {
        let _ = m.command(command);
    }
    let _ = draw(&mut m, 80, 30);
    let top = Position::new(10, 3);
    assert_eq!(
        m.hit_at(top).as_deref(),
        Some("Overlay(Inside)"),
        "{:?}",
        m.hit_areas()
    );
    let _ = m.update(press_at(top));
    assert!(m.overlay_open(), "the map stays open");
}

/// The bar and the screen's status line are recorded where drawn: a
/// click off their chips is on them, never on what is under them.
#[test]
fn the_bar_and_the_status_line_are_recorded_where_drawn() {
    let mut m = manager_with("statusbars screen");
    let _ = m.command("open");
    let _ = draw(&mut m, 60, 20);
    assert_eq!(m.hit_at(Position::new(40, 0)).as_deref(), Some("Bar"));
    assert_eq!(m.hit_at(Position::new(0, 0)).as_deref(), Some("Menu"));
    assert_eq!(m.hit_at(Position::new(30, 18)).as_deref(), Some("Status"));
}
