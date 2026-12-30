//! A yes/no question on the command line's row, asked before closing a
//! pane or a workspace by hand (`confirm_kill on`): `y` closes it; `n`, Esc and every
//! other key keep it, so a stray key never closes anything.
//!
//! The question is drawn as components, hosted on the line: they take the
//! key and answer, and the overlay acts on the answer.

use super::Canvas;
use i3tui_kernel::{Cx, Element, Handled, KeyCode, KeyEvent, Mods, component, leaf};
use ratatui::layout::Position;
use ratatui::style::{Modifier, Style};

use super::hosted::{Hosted, Outbox};
use super::{Flow, Overlay};
use crate::app::App;
use crate::command::Command;
use crate::keys::{Chord, Key};
use crate::layout::Screen;
use crate::manager::Manager;
use crate::theme::Theme;
use crate::tree::PaneId;
use i3tui_text::cells::{CellStr, width};

/// The question, and what `y` runs.
pub(crate) struct Confirm {
    question: String,
    /// The question's components, once it's drawn.
    hosted: Option<Hosted<Question, bool>>,
    /// The command asked about, run whole on `y`.
    command: Command,
    /// The pane focused as it was asked: `y` runs it only while the
    /// focus is still there (a pane that ended, or a popup that took the
    /// focus, never has another pane closed in its place).
    pane: Option<PaneId>,
    /// The pane whose own command it is (`define`), run for that pane
    /// on `y` as it would have run unasked.
    owner: Option<PaneId>,
}

impl Confirm {
    /// Asks `question` about `command`, with `pane` focused, one of
    /// `owner`'s own commands if it says so.
    pub(crate) const fn kill(
        question: String,
        command: Command,
        pane: Option<PaneId>,
        owner: Option<PaneId>,
    ) -> Self {
        Self {
            question,
            hosted: None,
            command,
            pane,
            owner,
        }
    }
}

/// Whether `chord` is `y` (or `Y`), with no other key held.
fn yes(chord: &Chord) -> bool {
    chord.key == Key::Char('y') && !chord.modifier && !chord.ctrl && !chord.alt
}

/// What the question's components show.
#[derive(Clone, PartialEq)]
struct Question(String);

impl Question {
    /// The question, taking the focus as it shows, its answer to any key
    /// `true` for `y` alone.
    fn tree(&self, answer: &Outbox<bool>) -> Element {
        component(asked, (self.clone(), answer.clone()))
    }
}

/// Whether `key` is `y` (or `Y`), with no other key held.
fn is_yes(key: &KeyEvent) -> bool {
    matches!(key.code, KeyCode::Char('y' | 'Y'))
        && !key.mods.contains(Mods::CTRL)
        && !key.mods.contains(Mods::ALT)
        && !key.mods.contains(Mods::SUPER)
}

// A function component takes its props by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn asked(cx: &mut Cx, (question, answer): &(Question, Outbox<bool>)) -> Element {
    let focus = cx.use_focus();
    cx.use_effect((), move |()| focus.request());
    let theme = i3tui_theme::use_theme(cx);
    let style = Style::new()
        .fg(theme.colour(i3tui_theme::Role::Warning))
        .add_modifier(Modifier::BOLD);
    let answer = answer.clone();
    leaf(Line {
        text: question.0.clone(),
        style,
    })
    .focusable(true)
    .on_key(move |key: &KeyEvent| {
        answer.send(is_yes(key));
        Handled::Yes
    })
}

/// The question on its line, the cursor after it.
#[derive(Clone, PartialEq)]
struct Line {
    text: String,
    style: Style,
}

impl i3tui_kernel::Draw for Line {
    fn draw(&self, c: &mut i3tui_kernel::Canvas<'_>, _: &i3tui_kernel::DrawCx) {
        let took = c.text((0, 0), &CellStr::new(&self.text), self.style).get();
        let end = took.min(c.area().width.saturating_sub(1));
        c.cursor_at((end, 0), i3tui_kernel::CursorShape::default());
    }
}

impl<A: App> Overlay<A> for Confirm {
    fn kind(&self) -> &'static str {
        "confirm"
    }

    /// The question and the cursor after it.
    fn on_line(&self, _: &Manager<A>) -> Option<(u16, bool)> {
        Some((width(&self.question).get().saturating_add(2), true))
    }

    fn floats(&self) -> bool {
        false
    }

    /// `y` and `n` answer it: a paste is no answer.
    fn takes_paste(&self) -> bool {
        false
    }

    fn pane(&self) -> Option<PaneId> {
        None
    }

    /// Open with its pane gone, `y` closes nothing: it runs only while
    /// the focus is on the pane it asked about.
    fn closes_with(&self) -> Option<PaneId> {
        None
    }

    fn chip(&self) -> &'static str {
        "CONFIRM"
    }

    fn key(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        // The question's components answer, once drawn; before that, the
        // key as it is.
        let said = self
            .hosted
            .as_mut()
            .and_then(|hosted| hosted.key(chord).last().copied())
            .unwrap_or_else(|| yes(&chord));
        if said {
            if manager.tree().focused() != self.pane {
                manager.say("the focus moved: kept".to_owned());
                return Flow::Close;
            }
            // Asked once: the kills this runs close without asking again.
            manager.kill.confirmed = true;
            manager.kill.owner = self.owner;
            return Flow::Run(self.command.clone());
        }
        manager.say("kept".to_owned());
        Flow::Close
    }

    fn draw(
        &mut self,
        manager: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        let line = buf.place(screen.line);
        buf.typing(line);
        if line.is_empty() {
            return None;
        }
        buf.set_style(line, theme.plain());
        for x in line.x..line.x + line.width {
            buf[(x, line.y)].set_symbol(" ");
        }
        let question = Question(self.question.clone());
        let hosted = self
            .hosted
            .get_or_insert_with(|| Hosted::new(Question::tree, question.clone()));
        hosted.set(question);
        hosted.draw(line, theme, manager.smooth(), buf);
        hosted.cursor().or_else(|| {
            let end = width(&self.question)
                .get()
                .min(line.width.saturating_sub(1));
            Some(Position::new(line.x + end, line.y))
        })
    }
}

#[cfg(test)]
mod tests {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    use super::{Hosted, Question};
    use crate::keys::{Chord, Key};
    use crate::theme::Theme;

    #[test]
    fn its_components_answer_y_yes_and_any_other_key_no() {
        let mut hosted = Hosted::new(Question::tree, Question("Close? y/n".to_owned()));
        let mut buf = Buffer::empty(Rect::new(0, 0, 20, 1));
        hosted.draw(Rect::new(0, 0, 20, 1), &Theme::default(), false, &mut buf);
        assert_eq!(hosted.key(Chord::plain(Key::Char('y'))), vec![true]);
        assert_eq!(hosted.key(Chord::plain(Key::Char('n'))), vec![false]);
        assert_eq!(hosted.key(Chord::plain(Key::Esc)), vec![false]);
        assert!(hosted.cursor().is_some(), "the cursor after the question");
    }
}
