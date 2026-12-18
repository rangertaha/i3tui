//! A manager with one pane of a widget, keys pressed as a person does
//! and the screen read back.
#![allow(dead_code)]

use std::borrow::Cow;

use i3tui_tiles::widget::Widget;
use i3tui_tiles::{
    Act, Chord, Component, Components, Config, Event, Key, Keymaps, Manager, Outcome, PaneCtx,
    PaneView,
};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};

/// Called after each action the pane's widget did.
pub(crate) type After<W> = Box<dyn FnMut(&mut W)>;

/// A widget as the one pane: `after` runs once it did an action, as an
/// app that hands it new data does.
pub(crate) struct Pane<W> {
    pub(crate) widget: W,
    after: Option<After<W>>,
}

impl<W: Widget> Component for Pane<W> {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("Widget")
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, pane: &PaneView<'_>) {
        self.widget.render(area, buf, pane);
    }

    fn keymaps(&self) -> Keymaps {
        self.widget.keymaps()
    }

    fn act(&mut self, act: &Act, pane: &mut PaneCtx<'_>) -> Outcome {
        let outcome = self.widget.act(act, pane);
        if let Some(after) = self.after.as_mut() {
            after(&mut self.widget);
        }
        outcome
    }

    fn cursor(&self) -> Option<Position> {
        self.widget.cursor()
    }
}

struct Host<W> {
    made: Option<Pane<W>>,
}

impl<W: Widget + 'static> Components for Host<W> {
    fn names(&self) -> Vec<String> {
        vec!["widget".to_owned()]
    }

    fn default_name(&self) -> String {
        "widget".to_owned()
    }

    fn title(&self, _name: &str) -> Option<String> {
        Some("Widget".to_owned())
    }

    fn create(
        &mut self,
        _name: &str,
        _saved: Option<&serde_json::Value>,
    ) -> Option<Box<dyn Component>> {
        self.made
            .take()
            .map(|pane| Box::new(pane) as Box<dyn Component>)
    }
}

/// A manager with `widget` open in its one pane, focused, over i3's
/// keys: `i` goes into the pane, Escape back out.
pub(crate) fn host<W: Widget + 'static>(widget: W, after: Option<After<W>>) -> Manager {
    let Ok(config) = Config::parse("keys i3\nstatusbars off\nconfirm_kill off\n") else {
        panic!("the config reads");
    };
    let mut manager = Manager::new(
        config,
        Box::new(Host {
            made: Some(Pane { widget, after }),
        }),
    );
    assert!(manager.open(Some("widget")).is_some(), "the pane opens");
    manager
}

/// The key event a terminal sends for `chord`.
fn event(chord: Chord) -> KeyEvent {
    let mut mods = KeyModifiers::NONE;
    if chord.modifier || chord.alt {
        mods |= KeyModifiers::ALT;
    }
    if chord.ctrl {
        mods |= KeyModifiers::CONTROL;
    }
    if chord.shift {
        mods |= KeyModifiers::SHIFT;
    }
    let code = match chord.key {
        Key::Char(c) if chord.shift => KeyCode::Char(c.to_ascii_uppercase()),
        Key::Char(c) => KeyCode::Char(c),
        Key::Space => KeyCode::Char(' '),
        Key::Enter => KeyCode::Enter,
        Key::Esc => KeyCode::Esc,
        Key::Tab if chord.shift => KeyCode::BackTab,
        Key::Tab => KeyCode::Tab,
        Key::Backspace => KeyCode::Backspace,
        Key::Delete => KeyCode::Delete,
        Key::Up => KeyCode::Up,
        Key::Down => KeyCode::Down,
        Key::Left => KeyCode::Left,
        Key::Right => KeyCode::Right,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
        other => panic!("no key event for {other:?}"),
    };
    KeyEvent::new(code, mods)
}

/// Presses `keys`, written as bindings are and split at spaces.
pub(crate) fn press(manager: &mut Manager, keys: &str) {
    for text in keys.split_whitespace() {
        let Ok(chord) = text.parse::<Chord>() else {
            panic!("{text} is a key");
        };
        manager.update(Event::Key(event(chord)));
    }
}

/// Types `text`, a key a character.
pub(crate) fn type_in(manager: &mut Manager, text: &str) {
    for c in text.chars() {
        let code = KeyCode::Char(c);
        let mods = if c.is_ascii_uppercase() {
            KeyModifiers::SHIFT
        } else {
            KeyModifiers::NONE
        };
        manager.update(Event::Key(KeyEvent::new(code, mods)));
    }
}

/// The screen, `width` by `height`, its rows' ends trimmed.
pub(crate) fn screen(manager: &mut Manager, width: u16, height: u16) -> Vec<String> {
    let Ok(mut terminal) =
        ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height));
    assert!(terminal.draw(|frame| manager.view(frame)).is_ok());
    let buffer = terminal.backend().buffer();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}
