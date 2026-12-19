//! A pane's command box, as vim's command line but inside the pane:
//! `pane-cmdline` types one of the pane's own commands on its last row,
//! with completions above it (the command line runs them too).
//!
//! `Tab` takes the completion shown and moves on to the next, `Shift+Tab`
//! the one before; `Up` and `Down` step through what was run in panes of
//! its kind, as the command line's do; `Ctrl+r` puts in the value under
//! the pane's cursor; `Enter` runs; `Esc`, `Ctrl+c`, or Backspace on
//! nothing, closes. The app's commands are the global
//! command line's (`:`).

use super::Canvas;
use ratatui::layout::{Position, Rect};

use super::list::{self, Row};
use super::typed::{Choice, Typed};
use super::{Flow, Overlay};
use crate::app::App;
use crate::keys::{Chord, Key};
use crate::layout::Screen;
use crate::manager::{Manager, Spot};
use crate::text::cells;
use crate::theme::Theme;
use crate::tree::PaneId;

/// The box while a command is typed.
pub(crate) struct PaneBox {
    pane: PaneId,
    /// The line, its step through the history and its completion.
    text: Typed,
    /// The completions' first row in view, kept while the one shown is
    /// in sight.
    top: usize,
}

impl PaneBox {
    /// How many completions show.
    const ROWS: usize = 6;

    /// The box of pane `pane`, `typed` in it already (none: empty).
    pub(crate) fn typed(pane: PaneId, typed: &str) -> Self {
        Self {
            pane,
            text: Typed::of(typed),
            top: 0,
        }
    }

    /// The completions of what is typed, or of what the completion in
    /// the line was taken from.
    fn completions<A: App>(&self, manager: &Manager<A>) -> Vec<Choice> {
        let mut found = manager.pane_complete(self.pane, self.text.base().text());
        found.truncate(Self::ROWS);
        found.into_iter().map(Choice::from).collect()
    }

    /// `Tab` (or `Shift+Tab`, `back`): the next completion (the one
    /// before).
    fn take<A: App>(&mut self, back: bool, manager: &Manager<A>) {
        let found = self.completions(manager);
        self.text.complete(back, 0, &found);
    }
}

impl<A: App> Overlay<A> for PaneBox {
    fn kind(&self) -> &'static str {
        "pane box"
    }

    /// Drawn in its pane, it goes with it ([`Overlay::pane`]).
    fn closes_with(&self) -> Option<PaneId> {
        None
    }

    fn via(&self) -> i3tui_core::operator::Via {
        i3tui_core::operator::Via::Line
    }

    fn takes_paste(&self) -> bool {
        true
    }

    fn wheel(&mut self, _down: bool, _manager: &mut Manager<A>) -> Flow {
        Flow::Stay
    }

    /// A completion clicked is put in the line, as Tab puts it; a click
    /// on the box keeps it open; one off it closes it.
    fn click(&mut self, spot: Option<Spot>, manager: &mut Manager<A>) -> Flow {
        match spot {
            Some(Spot::Row(row)) => {
                let found = self.completions(manager);
                self.text.choose(row, &found);
                Flow::Stay
            }
            Some(_) => Flow::Stay,
            None => Flow::Close,
        }
    }

    fn key(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        match chord.key {
            Key::Esc => return Flow::Close,
            Key::Char('c') if chord.ctrl => return Flow::Close,
            _ if chord.erases() && self.text.text().is_empty() => return Flow::Close,
            Key::Enter => {
                // The line as shown is what runs and what is kept.
                if let Some(line) = self.text.entered() {
                    let line = line.to_owned();
                    manager.run_in_pane(self.pane, &line);
                }
                return Flow::Close;
            }
            Key::Tab => {
                self.text.settle();
                self.take(chord.shift, manager);
            }
            // After Tab: the completions, as Tab steps them.
            Key::Up | Key::Down if !chord.ctrl && self.text.completing() => {
                self.take(chord.key == Key::Up, manager);
            }
            Key::Up | Key::Down if !chord.ctrl => {
                let history = manager.pane_history(self.pane);
                self.text.step(chord.key == Key::Up, &history);
            }
            Key::Char('r') if chord.ctrl => {
                if let Some(value) = manager.pane_value(self.pane) {
                    let text = format!("{}{value}", self.text.text());
                    self.text.set(&text);
                }
            }
            _ => {
                self.text.key(chord);
            }
        }
        Flow::Stay
    }

    fn pane(&self) -> Option<PaneId> {
        Some(self.pane)
    }

    fn line_state(&self, manager: &Manager<A>) -> Option<super::typed::LineState> {
        let history = manager.pane_history(self.pane);
        let rows = self.completions(manager);
        Some(
            self.text
                .state(&manager.pane_kind(self.pane), &history, rows),
        )
    }

    fn draw(
        &mut self,
        manager: &Manager<A>,
        _screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        let area = buf.place(manager.pane_inside(self.pane)?);
        if area.is_empty() {
            return None;
        }
        let row = Rect::new(area.x, area.y + area.height - 1, area.width, 1);
        // The completions, above the box, inside the pane.
        let found = self.completions(manager);
        let room = area.height.saturating_sub(1);
        let height = cells(found.len()).min(room);
        if height > 0 {
            let menu = Rect::new(area.x, row.y - height, area.width, height);
            let rows: Vec<Row> = found
                .iter()
                .map(|line| Row::new(line.text.clone(), ""))
                .collect();
            crate::text::clear(buf, menu);
            buf.set_style(menu, theme.on_bar());
            let shown = self.text.completed_row(&found);
            self.top = list::draw(&rows, shown, self.top, menu, theme, buf);
            buf.rows(menu, self.top, rows.len(), shown);
        }
        crate::text::clear(buf, row);
        buf.set_style(row, theme.on_bar());
        Some(list::input(":", &self.text, "", row, theme, buf))
    }
}
