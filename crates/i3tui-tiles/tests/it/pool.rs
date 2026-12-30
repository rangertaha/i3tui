//! The pool of panes and places, and what is kept beside it: every way a
//! pane or place comes and goes leaves the tables in step with the pool,
//! the session stored reads back, and the host is told each pane's
//! channel by the pane's own id.

use std::collections::BTreeMap;

use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{Manager, PaneId, State, View};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::support::{i3_config, manager, ok, plain_manager, press, screen, some};

fn red() -> String {
    "red".to_owned()
}

/// A pane, yanked and put: the pane and the place showing it again,
/// focused.
fn pane_and_place(m: &mut Manager) -> (PaneId, PaneId) {
    press(m, "Return Return y p");
    let place = some(m.tree().focused(), "the place put");
    let pane = m.shown_pane(place);
    assert_ne!(pane, place, "a place of its own");
    (pane, place)
}

#[test]
fn a_place_hidden_is_forgotten_and_the_session_still_reads() {
    let mut m = plain_manager();
    let (pane, place) = pane_and_place(&mut m);
    assert!(m.hide_pane(place));
    ok(m.check_consistent(), "in step");
    let state = m.state();
    ok(state.check(), "the session reads");
    assert!(!state.places.contains_key(&place));
    assert!(m.pane_title(pane).is_some(), "its pane runs on");
    let mut back = plain_manager();
    let _ = ok(back.restore(state), "restored");
}

#[test]
fn a_place_left_out_of_an_arrangement_taken_is_forgotten() {
    let mut m = plain_manager();
    let (_, place) = pane_and_place(&mut m);
    let empty = m.new_view().arrangement();
    m.take_arrangement(empty);
    ok(m.check_consistent(), "in step");
    let state = m.state();
    ok(state.check(), "the session reads");
    assert!(!state.places.contains_key(&place));
    ok(m.offer(state), "offered");
}

#[test]
fn a_place_s_channel_is_its_pane_s_and_said_by_the_pane_s_id() {
    let mut m = plain_manager();
    let (pane, place) = pane_and_place(&mut m);
    assert!(m.set_pane_channel(place, Some(red())));
    assert_eq!(m.pane_channel(pane), Some("red"));
    assert_eq!(m.take_channel_changes(), vec![(pane, Some(red()))]);
    assert!(m.kill_pane(pane));
    assert_eq!(m.take_channel_changes(), vec![(pane, None)]);
}

#[test]
fn a_layout_added_says_the_channels_its_panes_come_on() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let one = some(m.tree().focused(), "a pane");
    m.set_pane_channel(one, Some(red()));
    let _ = m.take_channel_changes();
    let layout = m.layout();
    let made = ok(m.add_layout(&layout), "added");
    assert_eq!(made.len(), 1);
    let two = some(m.tree().focused(), "the pane made");
    assert_ne!(one, two);
    assert_eq!(m.pane_channel(two), Some("red"));
    assert_eq!(m.take_channel_changes(), vec![(two, Some(red()))]);
}

#[test]
fn a_restore_says_the_channels_it_changed() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let one = some(m.tree().focused(), "a pane");
    let saved = m.state();
    m.set_pane_channel(one, Some(red()));
    assert_eq!(m.take_channel_changes(), vec![(one, Some(red()))]);
    ok(m.offer(saved), "offered");
    let _ = ok(m.run("restore"), "restored");
    assert_eq!(m.pane_channel(one), None);
    assert_eq!(m.take_channel_changes(), vec![(one, None)]);
}

#[test]
fn settings_close_when_a_host_kills_their_pane() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return");
    let two = some(m.tree().focused(), "a pane");
    let _ = ok(m.run("settings"), "opened");
    assert!(m.overlay_open());
    assert!(m.kill_pane(two));
    assert!(!m.overlay_open(), "closed with its pane, no key needed");
    ok(m.check_consistent(), "in step");
}

/// A small, fixed random source: the same seed, the same run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(n.max(1)).unwrap_or(1)).unwrap_or(0)
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> Option<T> {
        (!of.is_empty()).then(|| of[self.roll(of.len())])
    }
}

/// What the host knows of each pane's channel, from what it was told.
type Told = BTreeMap<PaneId, String>;

/// The session as a host with `other` swapped out stores it: that view
/// stored too, what it shows taken out of the unshown.
fn stored(m: &mut Manager, other: &mut View) -> State {
    m.leave_out_gone(other);
    let mut state = m.state();
    let theirs = other.tree().panes();
    state
        .unshown
        .retain(|id| !theirs.iter().any(|shown| m.shown_pane(*shown) == *id));
    if !theirs.is_empty() {
        state.views.insert("other".to_owned(), other.arrangement());
    }
    state
}

/// What a stored session holds, to say why it was refused.
fn said_of(state: &State, other: &View) -> String {
    let deleted: Vec<PaneId> = state
        .deleted
        .iter()
        .flat_map(i3tui_tiles::ops::Shape::panes)
        .collect();
    format!(
        "tree {:?}, other {:?}, panes {:?}, places {:?}, unshown {:?}, deleted {deleted:?}",
        state.tree.panes(),
        other.tree().panes(),
        state.panes.keys().collect::<Vec<_>>(),
        state.places,
        state.unshown,
    )
}

/// Each pane on a channel, as the pool has them now.
fn channels(m: &Manager) -> Told {
    m.all_panes()
        .into_iter()
        .filter_map(|id| Some((id, m.pane_channel(id)?.to_owned())))
        .collect()
}

/// The commands a step runs, `open` the likeliest.
const COMMANDS: [&str; 15] = [
    "open",
    "open",
    "open",
    "kill",
    "yank",
    "put",
    "put before",
    "delete",
    "undo",
    "focus left",
    "focus right",
    "focus down",
    "workspace 1",
    "workspace 2",
    "close workspace",
];

/// One step of the random run, said for when it fails.
fn step(m: &mut Manager, other: &mut View, dice: &mut Dice, saved: &mut Option<State>) -> String {
    let shown = m.tree().panes();
    let live = m.all_panes();
    match dice.roll(20) {
        0..=9 => {
            let command = COMMANDS[dice.roll(COMMANDS.len())];
            let _ = m.run(command);
            command.to_owned()
        }
        10 => {
            let Some(id) = dice.pick(&shown) else {
                return "hide nothing".to_owned();
            };
            m.hide_pane(id);
            format!("hide {id}")
        }
        11 => {
            let unshown = m.unshown(&[&*other]);
            let Some(id) = dice.pick(&unshown) else {
                return "show nothing".to_owned();
            };
            m.show_pane(id, dice.roll(3) == 0);
            format!("show {id}")
        }
        12 => {
            let ids: Vec<PaneId> = shown.iter().chain(&live).copied().collect();
            let Some(id) = dice.pick(&ids) else {
                return "kill nothing".to_owned();
            };
            m.kill_pane(id);
            format!("kill_pane {id}")
        }
        13 => {
            let Some(id) = dice.pick(&shown) else {
                return "no channel".to_owned();
            };
            let channel = [None, Some("red"), Some("blue")][dice.roll(3)].map(str::to_owned);
            m.set_pane_channel(id, channel.clone());
            format!("channel {id} {channel:?}")
        }
        14 => {
            m.swap_view(other);
            m.shown_elsewhere(&[&*other]);
            "swap view".to_owned()
        }
        15 => {
            m.leave_out_gone(other);
            m.take_arrangement(other.arrangement());
            m.shown_elsewhere(&[&*other]);
            "take the other's arrangement".to_owned()
        }
        16 => {
            *saved = Some(stored(m, other));
            "saved".to_owned()
        }
        17 => {
            let layout = m.layout();
            let _ = m.add_layout(&layout);
            "add layout".to_owned()
        }
        18 => {
            let _ = m.run("settings");
            if dice.roll(2) == 0 {
                press(m, "Escape");
            }
            "settings".to_owned()
        }
        _ => {
            let area = Rect::new(0, 0, 60, 16);
            let mut buf = Buffer::empty(area);
            let _ = m.render(area, &mut buf);
            "draw".to_owned()
        }
    }
}

/// Restores `saved` over `m`, as a host does: the other view as stored,
/// and the panes it never heard of on their stored channels, known to
/// it from the file.
fn restore(m: &mut Manager, other: &mut View, saved: &State, told: &mut Told) -> bool {
    let before = m.all_panes();
    if m.restore(saved.clone()).is_err() {
        return false;
    }
    for (id, pane) in &saved.panes {
        if !before.contains(id)
            && !told.contains_key(id)
            && let Some(channel) = &pane.channel
            && m.pane_channel(*id).is_some()
        {
            told.insert(*id, channel.clone());
        }
    }
    // The other view as the session stored it.
    *other = match saved.views.get("other") {
        Some(tree) => m.view_of(tree.clone()),
        None => m.new_view(),
    };
    m.shown_elsewhere(&[&*other]);
    true
}

#[test]
fn every_pool_change_keeps_the_tables_the_session_and_the_host_in_step() {
    for seed in 1..=40_u64 {
        let mut m = plain_manager();
        let mut other = m.new_view();
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut saved: Option<State> = None;
        let mut told = Told::new();
        let mut steps: Vec<String> = Vec::new();
        for _ in 0..150 {
            let said = if dice.roll(25) == 0
                && let Some(state) = saved.clone()
            {
                let restored = restore(&mut m, &mut other, &state, &mut told);
                format!("restore ({restored})")
            } else {
                step(&mut m, &mut other, &mut dice, &mut saved)
            };
            steps.push(said);
            let trail = || format!("seed {seed}: {}", steps.join(", "));
            if let Err(why) = m.check_consistent() {
                panic!("{why}\n{}", trail());
            }
            let state = stored(&mut m, &mut other);
            if let Err(why) = state.check() {
                panic!(
                    "stored, refused: {why:?}: {}\n{}",
                    said_of(&state, &other),
                    trail()
                );
            }
            if dice.roll(3) == 0 {
                for (id, channel) in m.take_channel_changes() {
                    assert_eq!(m.shown_pane(id), id, "said by a place's id\n{}", trail());
                    match channel {
                        Some(channel) => told.insert(id, channel),
                        None => told.remove(&id),
                    };
                }
                assert_eq!(told, channels(&m), "the host's channels\n{}", trail());
            }
        }
    }
}

/// A component that says its cursor is far past any screen.
struct Wild;

impl i3tui_tiles::Component for Wild {
    fn title(&self) -> std::borrow::Cow<'_, str> {
        "wild".into()
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, _pane: &i3tui_tiles::PaneView<'_>) {
        buf.set_string(area.x, area.y, "wild", ratatui::style::Style::default());
    }

    fn cursor(&self) -> Option<ratatui::layout::Position> {
        Some(ratatui::layout::Position::new(u16::MAX, 0))
    }
}

struct Wilds;

impl i3tui_tiles::Components for Wilds {
    fn names(&self) -> Vec<String> {
        vec!["wild".to_owned()]
    }

    fn default_name(&self) -> String {
        "wild".to_owned()
    }

    fn title(&self, _name: &str) -> Option<String> {
        Some("Wild".to_owned())
    }

    fn create(
        &mut self,
        _name: &str,
        _saved: Option<&serde_json::Value>,
    ) -> Option<Box<dyn i3tui_tiles::Component>> {
        Some(Box::new(Wild))
    }
}

#[test]
fn a_cursor_past_the_screen_is_none_in_a_place_drawn_cropped_too() {
    let mut m = Manager::new(i3_config(), Box::new(Wilds));
    // The pane, its place beside it, and a pane under the place: the
    // place is smaller than the pane, so drawn cropped.
    press(&mut m, "Return y p $mod+v Return");
    let place = some(
        m.tree()
            .panes()
            .into_iter()
            .find(|id| m.shown_pane(*id) != *id),
        "a place",
    );
    assert!(m.focus_pane(place));
    let area = Rect::new(0, 0, 80, 24);
    let mut buf = Buffer::empty(area);
    assert_eq!(m.render(area, &mut buf), None);
    assert!(m.focus_pane(m.shown_pane(place)));
    assert_eq!(m.render(area, &mut buf), None);
}

/// A pane and the place showing it are both open until each goes.
#[test]
fn a_pane_and_its_place_are_open_until_they_go() {
    let mut m = plain_manager();
    let (pane, place) = pane_and_place(&mut m);
    assert!(m.is_open(pane) && m.is_open(place));
    assert!(!m.all_panes().contains(&place), "the pool has panes only");
    assert!(m.hide_pane(place));
    assert!(m.is_open(pane) && !m.is_open(place));
}

#[test]
fn after_a_layout_is_added_back_and_forth_goes_where_it_was_added_from() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    assert!(m.run("workspace 2").is_ok());
    press(&mut m, "$mod+Return");
    let layout = m.layout();
    let made = ok(m.add_layout(&layout), "added");
    assert_eq!(made.len(), 2);
    assert_eq!(m.tree().current(), made[0]);
    assert!(m.run("workspace back_and_forth").is_ok());
    assert_eq!(m.tree().current(), 2);
}

#[test]
fn a_pane_floated_and_put_back_has_the_size_it_had() {
    let mut m = manager();
    for _ in 0..3 {
        assert!(m.open(None).is_some(), "the pane opens");
    }
    let pane = some(m.tree().focused(), "a pane");
    let width = |m: &i3tui_tiles::Manager| {
        m.shown(Rect::new(0, 0, 150, 40))
            .iter()
            .find(|(shown, _)| *shown == pane)
            .map(|(_, area)| area.width)
    };
    let _ = screen(&mut m, 150, 40);
    assert!(m.run("resize grow width 20").is_ok());
    let was = width(&m);
    assert!(m.run("floating toggle").is_ok());
    assert!(m.run("floating back").is_ok());
    assert_eq!(width(&m), was);
    // Its share, though the others were sized meanwhile.
    assert!(m.run("floating toggle").is_ok());
    assert!(m.run("focus mode_toggle").is_ok());
    assert!(m.run("resize grow width 20").is_ok());
    assert!(m.run("focus mode_toggle").is_ok());
    assert!(m.run("floating back").is_ok());
    assert_eq!(width(&m), was);
}
