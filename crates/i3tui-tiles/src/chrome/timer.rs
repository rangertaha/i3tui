//! `:timer`: a [`Timer`] over the whole screen that takes every key and
//! click until it is done, then has its line run where the focused pane
//! runs. The config's `unlock` key, if it names one, stops it early, as
//! three Escapes in a row then do; so does `imux cmd timer cancel` from
//! outside.

use super::Canvas;
use crate::manager::Spot;
use ratatui::layout::Position;

use super::{Flow, Overlay};
use crate::app::App;
use crate::command::Command;
use crate::keys::Chord;
use crate::layout::Screen;
use crate::manager::Manager;
use crate::theme::Theme;
use crate::widget::Timer;

/// The timer over the screen.
pub(crate) struct TimerLock {
    timer: Timer,
    /// The line run when it is done.
    exec: Option<String>,
}

impl TimerLock {
    /// A timer of `timer`, running `exec` when done.
    pub(crate) const fn new(timer: Timer, exec: Option<String>) -> Self {
        Self { timer, exec }
    }
}

impl<A: App> Overlay<A> for TimerLock {
    fn kind(&self) -> &'static str {
        "timer"
    }

    /// It holds every key until it is done: a paste too.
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

    /// Every key is held: the manager stops it on the config's unlock
    /// key or three Escapes before any reaches here.
    fn key(&mut self, _chord: Chord, _manager: &mut Manager<A>) -> Flow {
        Flow::Stay
    }

    fn draw(
        &mut self,
        _manager: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        // The whole screen: it locks it.
        let area = buf.place(screen.whole());
        self.timer.draw(area, buf, theme);
        None
    }

    fn chip(&self) -> &'static str {
        "TIMER"
    }

    fn click(&mut self, _spot: Option<Spot>, _manager: &mut Manager<A>) -> Flow {
        Flow::Stay
    }

    fn stale(&self) -> bool {
        self.timer.changed()
    }

    fn floats(&self) -> bool {
        false
    }

    fn locks(&self) -> bool {
        true
    }

    fn tick(&mut self, manager: &mut Manager<A>) -> Option<Flow> {
        if !self.timer.done() {
            return None;
        }
        let Some(line) = self.exec.take() else {
            manager.say("timer done".to_owned());
            return Some(Flow::Close);
        };
        manager.say(format!("timer done: {line}"));
        Some(Flow::Run(Command::Host(format!("exec {line}"))))
    }
}
