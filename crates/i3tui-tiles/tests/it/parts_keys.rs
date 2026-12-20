//! A pane of several widget parts (a stack, tabs) drives the part with
//! the focus by that part's own keys, in that part's own modes.

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::widget::{Axis, Stack, Tabs, Widget, WidgetPane};
use i3tui_tiles::{
    Act, Bind, Component, Components, Config, Keymaps, Manager, ModeMap, Outcome, PaneCtx,
    PaneView, Theme,
};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crate::support::{press, terminal};

type Log = Rc<RefCell<Vec<String>>>;

/// A part that logs every act it gets as `name:action`. It does only
/// the actions its own keys name and ignores the rest, as a widget built
/// on `Actions` does; a key marked to enter a mode puts the pane there.
struct Logs {
    name: &'static str,
    modes: Vec<ModeMap>,
    log: Log,
    /// The mode a click on it puts the pane in, if any.
    click_mode: Option<&'static str>,
}

impl Logs {
    fn new(name: &'static str, modes: Vec<ModeMap>, log: &Log) -> Self {
        Self {
            name,
            modes,
            log: Rc::clone(log),
            click_mode: None,
        }
    }
}

impl Widget for Logs {
    fn click(&mut self, _at: ratatui::layout::Position, pane: &mut PaneCtx<'_>) -> Outcome {
        if let Some(mode) = self.click_mode {
            pane.set_mode(mode);
        }
        Outcome::Handled
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, _view: &PaneView<'_>) {
        buf.set_stringn(
            area.x,
            area.y,
            self.name,
            usize::from(area.width),
            ratatui::style::Style::default(),
        );
    }

    fn keymaps(&self) -> Keymaps {
        Keymaps {
            component: "logs".to_owned(),
            modes: self.modes.clone(),
        }
    }

    fn act(&mut self, act: &Act, pane: &mut PaneCtx<'_>) -> Outcome {
        self.log
            .borrow_mut()
            .push(format!("{}:{}", self.name, act.action));
        let Some(bind) = self
            .modes
            .iter()
            .flat_map(|mode| &mode.binds)
            .find(|bind| bind.action == act.action)
        else {
            return Outcome::Ignored;
        };
        if let Some(mode) = &bind.enters {
            pane.set_mode(mode);
        }
        Outcome::Handled
    }
}

fn normal(binds: impl IntoIterator<Item = Bind>) -> ModeMap {
    ModeMap::new("normal", "NORMAL").binds(binds)
}

/// The panes the tests open, each its own composite of [`Logs`] parts.
struct Parts {
    kind: &'static str,
    log: Log,
}

impl Components for Parts {
    fn names(&self) -> Vec<String> {
        vec![self.kind.to_owned()]
    }

    fn default_name(&self) -> String {
        self.kind.to_owned()
    }

    fn title(&self, _: &str) -> Option<String> {
        Some("Parts".to_owned())
    }

    fn create(&mut self, _: &str, _: Option<&serde_json::Value>) -> Option<Box<dyn Component>> {
        let log = &self.log;
        let a = || Logs::new("A", vec![normal([Bind::act("j", "alpha", "a")])], log);
        let b = || Logs::new("B", vec![normal([Bind::act("j", "beta", "b")])], log);
        // A part that only takes text, as a form does.
        let form = || {
            Logs::new(
                "F",
                vec![
                    ModeMap::new("form", "FORM")
                        .text()
                        .binds([Bind::act("Ctrl+s", "submit", "submit")]),
                ],
                log,
            )
        };
        // A part with a mode taking text, and one with a plain key.
        let edit = || {
            Logs::new(
                "E",
                vec![
                    normal([Bind::act("i", "insert", "type").enters_mode("insert")]),
                    ModeMap::new("insert", "INSERT")
                        .text()
                        .binds([Bind::act("Esc", "normal", "stop").enters_mode("normal")]),
                ],
                log,
            )
        };
        let hit = || Logs::new("C", vec![normal([Bind::act("x", "hit", "hit")])], log);
        let pane: Box<dyn Component> = match self.kind {
            "stack" => Box::new(WidgetPane::new(
                "Parts",
                Stack::new(Axis::Down).part(a()).part(b()),
            )),
            "tabs" => Box::new(WidgetPane::new(
                "Parts",
                Tabs::new(Theme::default()).tab("a", a()).tab("b", b()),
            )),
            "form" => Box::new(WidgetPane::new(
                "Parts",
                Stack::new(Axis::Down).part(form()),
            )),
            "mixed" => Box::new(WidgetPane::new(
                "Parts",
                Stack::new(Axis::Down).part(a()).part(form()),
            )),
            "starts" => {
                let mut starts = edit();
                starts.click_mode = Some("insert");
                Box::new(WidgetPane::new(
                    "Parts",
                    Stack::new(Axis::Down).part(hit()).part(starts),
                ))
            }
            _ => Box::new(WidgetPane::new(
                "Parts",
                Stack::new(Axis::Down).part(edit()).part(hit()),
            )),
        };
        Some(pane)
    }
}

/// A manager with i3's keys and one pane of `kind` open, and its log.
fn open(kind: &'static str) -> (Manager, Log) {
    let log = Log::default();
    let Ok(config) = Config::parse("keys i3\nmode_chip off\nstatusbars off\n") else {
        panic!("reads");
    };
    let mut m = Manager::new(
        config,
        Box::new(Parts {
            kind,
            log: Rc::clone(&log),
        }),
    );
    assert!(m.open(Some(kind)).is_some(), "the pane opens");
    (m, log)
}

/// The focused pane's mode, by its word.
fn mode(m: &Manager) -> String {
    let Some(pane) = m.tree().focused() else {
        panic!("a pane has the focus");
    };
    m.pane_mode(pane).map(|(word, ..)| word).unwrap_or_default()
}

/// A left click at `column`, `row`, on what was last drawn.
fn click(m: &mut Manager, column: u16, row: u16) {
    let _ = terminal(m, 80, 24);
    m.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

#[test]
fn a_key_two_parts_bind_does_what_the_focused_part_binds_it_to() {
    let (mut m, log) = open("stack");
    press(&mut m, "i Tab j");
    assert_eq!(*log.borrow(), ["B:beta"]);
    press(&mut m, "Tab j");
    assert_eq!(*log.borrow(), ["B:beta", "A:alpha"]);
}

#[test]
fn a_key_two_tabs_bind_does_what_the_shown_tab_binds_it_to() {
    let (mut m, log) = open("tabs");
    press(&mut m, "i Tab j");
    assert_eq!(*log.borrow(), ["B:beta"]);
}

#[test]
fn parts_start_in_the_first_mode_of_the_part_with_the_focus() {
    let (mut m, log) = open("form");
    assert_eq!(mode(&m), "FORM");
    press(&mut m, "Ctrl+s");
    assert_eq!(*log.borrow(), ["F:submit"]);
}

#[test]
fn a_part_clicked_is_driven_from_its_own_first_mode() {
    let (mut m, log) = open("edit");
    press(&mut m, "i i");
    assert_eq!(mode(&m), "INSERT");
    // The lower part, under the click.
    click(&mut m, 10, 18);
    assert_eq!(
        mode(&m),
        "NORMAL",
        "the part clicked is in its own first mode"
    );
    press(&mut m, "x Escape");
    assert_eq!(*log.borrow(), ["E:insert", "C:hit"]);
    assert_eq!(mode(&m), "NORMAL");
}

#[test]
fn a_part_gone_to_by_tab_or_mod_j_is_driven_from_its_own_first_mode() {
    let (mut m, log) = open("edit");
    press(&mut m, "i i Escape Tab");
    assert_eq!(mode(&m), "NORMAL");
    press(&mut m, "Tab i $mod+j");
    assert_eq!(mode(&m), "NORMAL", "$mod+j to the next part");
    press(&mut m, "x");
    assert_eq!(*log.borrow(), ["E:insert", "E:normal", "E:insert", "C:hit"]);
}

#[test]
fn tab_leaves_a_part_that_starts_in_a_mode_of_its_own() {
    let (mut m, log) = open("mixed");
    press(&mut m, "i Tab");
    assert_eq!(mode(&m), "FORM");
    press(&mut m, "Tab j");
    assert_eq!(*log.borrow(), ["A:alpha"]);
}

#[test]
fn a_mode_a_part_takes_on_a_click_stays() {
    let (mut m, _log) = open("starts");
    press(&mut m, "i");
    // The lower part, which starts an edit when clicked.
    click(&mut m, 10, 18);
    assert_eq!(mode(&m), "INSERT");
}

#[test]
fn tab_in_a_mode_a_part_entered_leaves_it_where_it_is() {
    // A text area typing: Tab is no key to leave it by.
    let (mut m, log) = open("edit");
    press(&mut m, "i i");
    assert_eq!(mode(&m), "INSERT");
    press(&mut m, "Tab");
    assert_eq!(mode(&m), "INSERT");
    assert_eq!(*log.borrow(), ["E:insert"]);
}
