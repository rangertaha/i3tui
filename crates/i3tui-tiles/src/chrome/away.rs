//! Since you were away: a card shown when the last session is restored,
//! a line a workspace of what needs attention on it, counted from each
//! pane's own badge (its new rows, its rules matched), filled in as the
//! panes read. Enter on a line goes to that workspace; Esc dismisses it.

use super::Canvas;
use crate::manager::Spot;
use ratatui::layout::Position;

use super::list::{self, Row};
use super::{Flow, NavKeys, Overlay};
use crate::app::App;
use crate::command::{Command, WorkspaceArg};
use crate::keys::{Chord, Key};
use crate::layout::{self, Screen};
use crate::manager::Manager;
use crate::theme::Theme;

/// The card.
#[derive(Default)]
pub(crate) struct Away {
    on: usize,
    /// The first line in view, kept while `on` is in sight.
    top: usize,
}

/// Each workspace with something to say, and its panes' badges.
fn lines<A: App>(manager: &Manager<A>) -> Vec<(u16, String)> {
    manager
        .tree()
        .workspaces()
        .filter_map(|(n, _)| {
            let badges = manager.workspace_badges(n);
            (!badges.is_empty()).then(|| (n, badges.join(" · ")))
        })
        .collect()
}

impl<A: App> Overlay<A> for Away {
    fn kind(&self) -> &'static str {
        "away"
    }

    /// Its keys pass on or close it: a paste goes nowhere.
    fn takes_paste(&self) -> bool {
        false
    }

    fn pane(&self) -> Option<crate::tree::PaneId> {
        None
    }

    fn closes_with(&self) -> Option<crate::tree::PaneId> {
        None
    }

    fn passes_keys_on(&self) -> bool {
        true
    }

    fn key(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        let lines = lines(manager);
        match chord.key {
            Key::Enter => match lines.get(self.on) {
                Some((n, _)) => Flow::Run(Command::Workspace(WorkspaceArg::Number(*n))),
                None => Flow::Close,
            },
            Key::Esc => Flow::Close,
            // Moved as every list moves (j k, the arrows, Ctrl+n Ctrl+p,
            // Home End, the pages).
            _ => match NavKeys::default()
                .read(chord, false)
                .and_then(|nav| nav.moved(self.on, lines.len(), lines.len()))
            {
                Some(on) => {
                    self.on = on;
                    Flow::Stay
                }
                // Nothing needs the card: any other key puts it away and
                // does what it does.
                None => Flow::Pass,
            },
        }
    }

    /// As every finder's: a row goes as Enter does, the card elsewhere
    /// does nothing, outside it is Esc.
    fn click(&mut self, spot: Option<Spot>, manager: &mut Manager<A>) -> Flow {
        match spot {
            Some(Spot::Row(row)) => {
                self.on = row;
                self.key(Chord::plain(Key::Enter), manager)
            }
            Some(_) => Flow::Stay,
            None => Flow::Close,
        }
    }

    fn draw(
        &mut self,
        manager: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        let lines = lines(manager);
        let rows: Vec<Row> = if lines.is_empty() {
            vec![Row::new("nothing new yet", "")]
        } else {
            lines
                .iter()
                .map(|(n, badges)| Row::new(format!("ws {n}  {badges}"), ""))
                .collect()
        };
        self.on = self.on.min(rows.len().saturating_sub(1));
        let height = u16::try_from(rows.len())
            .unwrap_or(u16::MAX)
            .saturating_add(2);
        let area = buf.place(layout::overlay(screen.tiling, 48, height));
        let inner = list::frame("since you were away — Enter goes · Esc", area, theme, buf);
        self.top = list::draw(
            &rows,
            (!lines.is_empty()).then_some(self.on),
            self.top,
            inner,
            theme,
            buf,
        );
        if !lines.is_empty() {
            buf.rows(inner, self.top, lines.len(), Some(self.on));
        }
        None
    }

    fn chip(&self) -> &'static str {
        "AWAY"
    }
}
