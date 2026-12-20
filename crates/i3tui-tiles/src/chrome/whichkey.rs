//! The leader: a which-key panel that slides up above the command line
//! and lists the keys that can follow.
//!
//! A group is marked `+`; Backspace goes back a level; Escape cancels.
//! The keys most likely to follow the last one, by the model's chain of
//! keys, come first.

use super::Canvas;
use std::collections::BTreeMap;

use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};

use super::{Flow, Overlay};
use crate::app::App;
use crate::config::Leader;
use crate::keys::{Chord, Key};
use crate::layout::Screen;
use crate::manager::Manager;
use crate::text::cells;
use crate::theme::Theme;
use i3tui_text::cells::CellStr;

/// The leader's panel: in tabs, the focused pane's keys in its mode
/// (Navigation, Modes, Actions) and the app's (App, the leader's keys
/// pressed after Space so far).
#[derive(Default)]
pub(crate) struct WhichKey {
    path: Vec<Key>,
    /// The focused pane's keys, by tab, each its keys and what it does.
    tabs: Vec<(&'static str, Vec<(String, String)>)>,
    /// The first key of each of the pane's sequences: these go on to it.
    firsts: Vec<Key>,
    /// The tab shown: one of `tabs`, or past them, App.
    on: usize,
    /// Opened by the app key: Esc as the first key goes to COMMAND.
    by_app_key: bool,
}

/// A key as the panel writes it.
fn key_name(key: Key) -> String {
    match key {
        Key::Space => "SPC".to_owned(),
        other => other.to_string(),
    }
}

/// The widest a key's cell grows to, and the narrowest it shrinks to.
const CELL_MOST: u16 = 40;
const CELL_LEAST: u16 = 18;

/// A which-key panel across the whole terminal, above the command line,
/// as neovim's: a rule carrying `title` (the keys pressed so far), then
/// each key that can follow and what it does, in columns as wide as the
/// longest label needs. The leader's, and a pane's after a prefix, an
/// operator or a count. It rises from the command line: `rise`, from 0
/// to 1, is how much of it shows, its top first.
pub(crate) fn panel(
    title: &str,
    rows: &[(String, String)],
    rise: f32,
    screen: &Screen,
    theme: &Theme,
    buf: &mut Canvas<'_>,
) {
    // Above the command line, which shows the keys pending: over the
    // tiling's last row when the screen has no status line of its own.
    let tiling = if screen.line.y >= screen.tiling.y && screen.line.y < screen.tiling.bottom() {
        Rect {
            height: screen.line.y - screen.tiling.y,
            ..screen.tiling
        }
    } else {
        screen.tiling
    };
    let widest = rows
        .iter()
        .map(|(key, label)| {
            i3tui_text::cells::width(key).count() + i3tui_text::cells::width(label).count() + 4
        })
        .max()
        .unwrap_or(0);
    let cell = cells(widest)
        .clamp(CELL_LEAST, CELL_MOST)
        .min(tiling.width.max(1));
    let columns = (tiling.width / cell).max(1);
    let lines = cells(rows.len()).div_ceil(columns).max(1);
    let full = (lines + 1).min(tiling.height);
    // Risen so far: the top rows of the panel, at the bottom of the tiling.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share of a height that fits in u16"
    )]
    let height = ((f32::from(full) * rise.clamp(0.0, 1.0)).ceil() as u16).clamp(1, full.max(1));
    // No tiling rows, no panel: never over the command line's row (nor
    // a row above the tiling's first).
    if full == 0 {
        return;
    }
    let area = buf.place(Rect::new(
        tiling.x,
        tiling.y + tiling.height - height,
        tiling.width,
        height,
    ));
    if area.is_empty() {
        return;
    }
    crate::text::clear(buf, area);
    buf.set_style(area, theme.on_bar());
    // The rule: the panel's own edge, across the terminal.
    let label = format!("─ {title} · Esc cancels · Backspace back ");
    let rule = format!(
        "{label}{}",
        "─".repeat(
            usize::from(area.width).saturating_sub(i3tui_text::cells::width(&label).count())
        )
    );
    let header = Line::from(Span::styled(
        rule,
        Theme::coloured(theme.focused).patch(theme.bar),
    ));
    crate::text::put_line(buf, area.x, area.y, &header, area.width);
    for (index, (key, label)) in rows.iter().enumerate() {
        let index = cells(index);
        let (column, row) = (index % columns, index / columns);
        if row + 1 >= height {
            break;
        }
        let line = Line::from(vec![
            Span::styled(
                format!(" {key} "),
                Theme::coloured(theme.focused).patch(theme.bar),
            ),
            Span::styled(
                CellStr::new(label).fit(
                    usize::from(cell).saturating_sub(i3tui_text::cells::width(key).count() + 3),
                ),
                theme.plain().patch(theme.bar),
            ),
        ]);
        crate::text::put_line(buf, area.x + column * cell, area.y + 1 + row, &line, cell);
    }
}

impl WhichKey {
    /// The panel over the focused pane's keys and the leader's, the
    /// leader's (App) showing first: the same on every pane, the pane's
    /// own a Tab away. The app's alone with no pane focused.
    pub(crate) fn of<A: App>(manager: &Manager<A>) -> Self {
        let Some((_, mode, keymaps)) = manager.focused_keymaps() else {
            return Self::default();
        };
        let Some(binds) = keymaps.mode(&mode).map(|mode| mode.binds.clone()) else {
            return Self::default();
        };
        let listed: Vec<_> = binds
            .iter()
            .filter(|bind| !bind.unlisted)
            .cloned()
            .collect();
        let row = |bind: &crate::keymap::Bind| (bind.keys_text(), bind.help.clone());
        let navigation: Vec<_> = listed
            .iter()
            .filter(|bind| bind.role == crate::keymap::Role::Motion && bind.enters.is_none())
            .map(row)
            .collect();
        let modes: Vec<_> = listed
            .iter()
            .filter(|bind| bind.enters.is_some())
            .map(row)
            .collect();
        let actions: Vec<_> = listed
            .iter()
            .filter(|bind| bind.role != crate::keymap::Role::Motion && bind.enters.is_none())
            .map(row)
            .collect();
        let tabs: Vec<_> = [
            ("Navigation", navigation),
            ("Modes", modes),
            ("Actions", actions),
            ("Marks", manager.focused_legend()),
        ]
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .collect();
        // As the panel reads a key: Shift with a letter, the upper case.
        let firsts = binds
            .iter()
            .filter_map(|bind| bind.keys.first())
            .map(|chord| match chord.key {
                Key::Char(c) if chord.shift => Key::Char(c.to_uppercase().next().unwrap_or(c)),
                key => key,
            })
            .collect();
        let on = tabs.len();
        Self {
            path: Vec::new(),
            tabs,
            firsts,
            on,
            by_app_key: false,
        }
    }

    /// As opened by the app key (`Ctrl+]`): Esc as the next key goes to
    /// COMMAND, from INPUT too, where Alt+Esc may arrive as a plain Esc.
    pub(crate) const fn by_app_key(mut self) -> Self {
        self.by_app_key = true;
        self
    }

    /// Whether the App tab shows: the leader's keys.
    fn on_app(&self) -> bool {
        self.on >= self.tabs.len()
    }

    /// The tab line: each tab's name, the shown one in brackets.
    fn tab_line(&self) -> String {
        if self.tabs.is_empty() {
            return String::new();
        }
        let names = self
            .tabs
            .iter()
            .map(|(name, _)| *name)
            .chain(std::iter::once("App"));
        let shown: Vec<String> = names
            .enumerate()
            .map(|(at, name)| {
                if at == self.on {
                    format!("[{name}]")
                } else {
                    name.to_owned()
                }
            })
            .collect();
        format!(" · {} · Tab", shown.join(" "))
    }

    /// The keys at the level the path leads to.
    fn level<'a, A: App>(&self, manager: &'a Manager<A>) -> Option<&'a BTreeMap<Key, Leader>> {
        let mut at = &manager.config().leader;
        for key in &self.path {
            let Leader::Group(_, keys) = at.get(key)? else {
                return None;
            };
            at = keys;
        }
        Some(at)
    }

    /// The path with `key` after it, as the model's chain of keys names
    /// it: `Space f o`.
    fn chord_text(&self, key: Key) -> String {
        std::iter::once(Key::Space)
            .chain(self.path.iter().copied())
            .chain(std::iter::once(key))
            .map(|key| key.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl<A: App> Overlay<A> for WhichKey {
    fn kind(&self) -> &'static str {
        "leader"
    }

    /// Its keys run bindings: a paste would be read as them.
    fn takes_paste(&self) -> bool {
        false
    }

    fn pane(&self) -> Option<crate::tree::PaneId> {
        None
    }

    fn closes_with(&self) -> Option<crate::tree::PaneId> {
        None
    }

    fn wheel(&mut self, _down: bool, _manager: &mut Manager<A>) -> Flow {
        Flow::Stay
    }

    /// On a pane's tab keys go on to the pane; the leader's own tab keeps
    /// them, Ctrl+c its Esc.
    fn passes_keys_on(&self) -> bool {
        !self.on_app()
    }

    fn rises(&self) -> bool {
        true
    }

    fn key(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        // Tab, Shift+Tab: the next tab, the one before.
        if chord.key == Key::Tab && self.path.is_empty() {
            let count = self.tabs.len() + 1;
            self.on = if chord.shift {
                (self.on + count - 1) % count
            } else {
                (self.on + 1) % count
            };
            return Flow::Stay;
        }
        // Read as a leader line's key is ([`Chord::leader_key`]): Shift
        // with a letter is the upper-case letter (`leader F …` beside
        // `leader f …`). Ctrl+x and `$mod`+x are not `x`, as in the menu,
        // and Shift with a key that is no character is no leader key
        // either (Shift+Up is not Up), as the config refuses it.
        let (key, modified) = match chord.leader_key() {
            Some(key) => (key, false),
            None => (chord.key, true),
        };
        let chord = Chord { key, ..chord };
        // A pane's tab: the leader's own keys first (Space l, Space q);
        // any other key of the pane goes on to it, as if Space had not
        // been pressed.
        if !self.on_app() && !matches!(chord.key, Key::Esc | Key::Backspace) {
            let leader = !modified && manager.config().leader.contains_key(&chord.key);
            if !leader && (modified || self.firsts.contains(&chord.key)) {
                return Flow::Pass;
            }
            self.on = self.tabs.len();
        }
        match chord.key {
            Key::Esc if self.by_app_key && self.path.is_empty() && !modified => {
                return Flow::Run(crate::command::Command::Mode(
                    crate::config::DEFAULT_MODE.to_owned(),
                ));
            }
            Key::Esc => return Flow::Close,
            Key::Backspace => {
                return if self.path.pop().is_some() {
                    Flow::Stay
                } else {
                    Flow::Close
                };
            }
            _ => {}
        }
        let text = self.chord_text(chord.key);
        match self
            .level(manager)
            .filter(|_| !modified)
            .and_then(|keys| keys.get(&chord.key))
            .cloned()
        {
            Some(Leader::Group(..)) => {
                manager.pressed(&text);
                self.path.push(chord.key);
                Flow::Stay
            }
            Some(Leader::Run(command)) => {
                manager.pressed(&text);
                Flow::Run(command)
            }
            None => {
                let keys: Vec<String> = self
                    .path
                    .iter()
                    .copied()
                    .chain(std::iter::once(chord.key))
                    .map(key_name)
                    .collect();
                // A miss, as a key bound to nothing in a mode is.
                manager.operator_missed(&format!("SPC {}", keys.join(" ")));
                // Said with the key that opened it (`Alt+Space` with
                // `keys simple`), SPC where that is Space.
                let lead = manager.leader_key();
                let lead = if lead == "Space" { "SPC" } else { &lead };
                manager.say(format!("{lead} {}: not bound", keys.join(" ")));
                Flow::Close
            }
        }
    }

    fn draw(
        &mut self,
        manager: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        let likely = manager.model().keys.next();
        let chance = |key: Key| {
            let text = self.chord_text(key);
            likely
                .iter()
                .find(|(chord, _)| *chord == text)
                .map_or(0.0, |(_, p)| *p)
        };
        let mut keys: Vec<(Key, &Leader)> = self
            .level(manager)
            .map(|keys| keys.iter().map(|(key, does)| (*key, does)).collect())
            .unwrap_or_default();
        keys.sort_by(|a, b| chance(b.0).total_cmp(&chance(a.0)));
        let path: Vec<String> = self.path.iter().map(|key| key_name(*key)).collect();
        let path = if path.is_empty() {
            String::new()
        } else {
            format!(" {}", path.join(" "))
        };
        let rows: Vec<(String, String)> = keys
            .into_iter()
            .map(|(key, does)| {
                let label = match does {
                    // Its own key beside it, to learn it by.
                    Leader::Run(command) => match manager.direct_key(command) {
                        Some(key) => format!("{command} · {key}"),
                        None => command.to_string(),
                    },
                    Leader::Group(name, _) => format!("+{}", name.as_deref().unwrap_or("…")),
                };
                (key_name(key), label)
            })
            .collect();
        let rows = if self.on_app() {
            rows
        } else {
            self.tabs
                .get(self.on)
                .map(|(_, rows)| rows.clone())
                .unwrap_or_default()
        };
        panel(
            &format!("SPC{path}{}", self.tab_line()),
            &rows,
            manager.panel_rise(),
            screen,
            theme,
            buf,
        );
        None
    }
}
