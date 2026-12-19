//! The desktop's panes by name, and the three workspaces it opens with.

use std::sync::Arc;

use i3tui_components::Look;
use i3tui_kernel::{KeyCode, KeyEvent, Mods, Provider};
use i3tui_tiles::component_pane::Clock;
use i3tui_tiles::{Component, ComponentPane, Components, Group};

use super::apps::{self, Content};

/// Each pane: its name, its title and what's in it.
const PANES: [(&str, &str); 9] = [
    ("shell", "shell"),
    ("files", "files"),
    ("editor", "editor"),
    ("notes", "notes"),
    ("logs", "logs"),
    ("inbox", "notifications"),
    ("calendar", "calendar"),
    ("timer", "timer"),
    ("stopwatch", "stopwatch"),
];

/// What the tiling manager opens panes from.
pub(crate) struct Desk {
    pub(crate) content: Content,
    pub(crate) clock: Clock,
    pub(crate) wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Desk {
    fn pane(&self, name: &str) -> Option<ComponentPane> {
        let content = self.content;
        let root = match name {
            "shell" => apps::terminal(content),
            "files" => apps::files(content),
            "editor" => apps::editor(content),
            "notes" => apps::notes(content),
            "logs" => apps::logs(content),
            "inbox" => apps::inbox(content),
            "calendar" => apps::calendar(content),
            "timer" => apps::timer(),
            "stopwatch" => apps::stopwatch(),
            _ => return None,
        };
        let title = self.title(name)?;
        // Fixed content is for a picture: spinners and shimmers stand still.
        let look = Look {
            plain: false,
            still: content == Content::Fixed,
        };
        let mut pane = ComponentPane::new(title, Provider::new(look).child(root))
            .with_clock(self.clock.clone())
            .focus_first();
        if let Some(wake) = self.wake.clone() {
            pane = pane.with_waker(wake);
        }
        Some(if name == "inbox" {
            pane.then(KeyEvent::new(KeyCode::Char('n'), Mods::ALT))
        } else {
            pane
        })
    }
}

impl Components for Desk {
    fn names(&self) -> Vec<String> {
        PANES.iter().map(|(name, _)| (*name).to_owned()).collect()
    }

    fn groups(&self) -> Vec<Group> {
        vec![
            Group::Components {
                title: "Apps".to_owned(),
                names: self.names(),
            },
            Group::Commands,
        ]
    }

    fn default_name(&self) -> String {
        "shell".to_owned()
    }

    fn title(&self, name: &str) -> Option<String> {
        PANES
            .iter()
            .find(|(pane, _)| *pane == name)
            .map(|(_, title)| (*title).to_owned())
    }

    fn create(
        &mut self,
        name: &str,
        _saved: Option<&serde_json::Value>,
    ) -> Option<Box<dyn Component>> {
        self.pane(name)
            .map(|pane| Box::new(pane) as Box<dyn Component>)
    }
}

/// The commands that lay the desktop out. A workspace you go to that has
/// nothing in it starts with a shell, so 2 and 3 build around theirs.
///
/// 1 dev: files, the editor over a shell, the calendar over a timer.
/// 2 ops: the shell and the log as tabs, the notification centre.
/// 3 plan: the notes, a stack of a timer and a stopwatch, and a
/// floating calendar.
pub(crate) const LAYOUT: &[&str] = &[
    "open files",
    "open editor",
    "open calendar",
    "focus left",
    "split v",
    "open shell",
    "focus right",
    "split v",
    "open timer",
    "focus left",
    "focus up",
    "focus left",
    "resize shrink width",
    "focus right",
    "rename workspace to dev",
    "workspace 2",
    "open inbox",
    "focus left",
    "split v",
    "open logs",
    "layout tabbed",
    "rename workspace to ops",
    "workspace 3",
    "open notes",
    "focus left",
    "kill",
    "open timer",
    "split v",
    "open stopwatch",
    "layout stacking",
    "open calendar",
    "floating toggle",
    "rename workspace to plan",
    "workspace 1",
];
