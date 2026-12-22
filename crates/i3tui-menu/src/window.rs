//! The window mode, rofi's `window`: the i3 or sway windows, the one
//! picked focused. [`Windows`] is what it needs of the window manager;
//! [`I3`] gives it over i3's IPC socket, sway's too.

use serde_json::Value;

use crate::mode::{Choice, Mode, Picked};

/// A window, as the window manager's tree has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// The container's id, to focus it by (`[con_id=…] focus`).
    pub id: i64,
    /// Its title.
    pub title: String,
    /// Its class or app id, shown before the title.
    pub class: String,
    /// The workspace it's on.
    pub workspace: String,
}

impl Window {
    /// How its row reads: the workspace, the class, the title.
    #[must_use]
    pub fn row(&self) -> String {
        format!("{}  {}  {}", self.workspace, self.class, self.title)
    }
}

/// What the window mode needs of the window manager.
pub trait Windows {
    /// Every window, in the tree's order.
    ///
    /// # Errors
    ///
    /// The window manager couldn't be asked.
    fn list(&mut self) -> Result<Vec<Window>, String>;

    /// Focuses the window `id`.
    ///
    /// # Errors
    ///
    /// The window manager refused it, or couldn't be asked.
    fn focus(&mut self, id: i64) -> Result<(), String>;
}

/// i3 or sway, asked over its IPC socket.
#[cfg(unix)]
pub struct I3(i3tui_runtime::i3::Client);

#[cfg(unix)]
impl I3 {
    /// Connects to the running i3 or sway.
    ///
    /// # Errors
    ///
    /// Neither is running, or its socket couldn't be found.
    pub fn connect() -> Result<Self, String> {
        i3tui_runtime::i3::Client::connect()
            .map(Self)
            .map_err(|why| format!("i3: {why}"))
    }
}

#[cfg(unix)]
impl Windows for I3 {
    fn list(&mut self) -> Result<Vec<Window>, String> {
        let tree = self.0.tree().map_err(|why| format!("i3: {why}"))?;
        Ok(windows_in(&tree))
    }

    fn focus(&mut self, id: i64) -> Result<(), String> {
        let outcomes = self
            .0
            .run_command(&format!("[con_id={id}] focus"))
            .map_err(|why| format!("i3: {why}"))?;
        match outcomes.into_iter().find(|outcome| !outcome.success) {
            Some(failed) => Err(failed
                .error
                .unwrap_or_else(|| "i3 refused the focus".to_owned())),
            None => Ok(()),
        }
    }
}

/// Every window in an i3 or sway tree, in its order: a node with an X
/// window (i3, Xwayland) or an app id (sway), on the workspace above it.
/// A bar docked outside every workspace isn't one.
#[must_use]
pub fn windows_in(tree: &Value) -> Vec<Window> {
    let mut found = Vec::new();
    walk(tree, "", &mut found);
    found
}

/// [`windows_in`] from `node` down, on workspace `workspace`.
fn walk(node: &Value, workspace: &str, found: &mut Vec<Window>) {
    let text = |key: &str| node.get(key).and_then(Value::as_str);
    let workspace = if text("type") == Some("workspace") {
        text("name").unwrap_or(workspace)
    } else {
        workspace
    };
    let x_window = node.get("window").is_some_and(|w| !w.is_null());
    let app_id = text("app_id").filter(|id| !id.is_empty());
    if let (Some(id), true) = (
        node.get("id").and_then(Value::as_i64),
        (x_window || app_id.is_some()) && !workspace.is_empty(),
    ) {
        let class = node
            .pointer("/window_properties/class")
            .and_then(Value::as_str)
            .or(app_id)
            .unwrap_or_default();
        found.push(Window {
            id,
            title: text("name").unwrap_or_default().to_owned(),
            class: class.to_owned(),
            workspace: workspace.to_owned(),
        });
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            walk(child, workspace, found);
        }
    }
}

/// The window mode over a window manager `W`.
#[derive(Debug)]
pub struct WindowMode<W> {
    windows: W,
    /// What [`Mode::items`] listed, so a pick knows its window by place,
    /// two with one title told apart.
    listed: Vec<Window>,
}

impl<W: Windows> WindowMode<W> {
    /// The windows `windows` gives.
    pub const fn new(windows: W) -> Self {
        Self {
            windows,
            listed: Vec::new(),
        }
    }
}

impl<W: Windows> Mode for WindowMode<W> {
    fn name(&self) -> &str {
        "window"
    }

    fn items(&mut self) -> Result<Vec<String>, String> {
        self.listed = self.windows.list()?;
        Ok(self.listed.iter().map(Window::row).collect())
    }

    /// A row focuses its window; what's typed focuses the first window
    /// whose row is it, and is refused when none is.
    fn pick(&mut self, choice: &Choice) -> Result<Picked, String> {
        let window = match choice {
            Choice::Row { index, .. } => self.listed.get(*index),
            Choice::Typed(text) => self.listed.iter().find(|w| w.row() == *text),
        };
        let window = window.ok_or_else(|| format!("no window {:?}", choice.text()))?;
        self.windows.focus(window.id)?;
        Ok(Picked::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        focused: Vec<i64>,
    }

    impl Windows for Fake {
        fn list(&mut self) -> Result<Vec<Window>, String> {
            Ok([(1, "term"), (2, "term")]
                .map(|(id, class)| Window {
                    id,
                    title: "~".into(),
                    class: class.into(),
                    workspace: "1".into(),
                })
                .to_vec())
        }

        fn focus(&mut self, id: i64) -> Result<(), String> {
            self.focused.push(id);
            Ok(())
        }
    }

    #[test]
    fn a_pick_focuses_its_own_window_of_two_alike() {
        let mut mode = WindowMode::new(Fake::default());
        assert_eq!(mode.items().map(|rows| rows.len()), Ok(2));
        let second = Choice::Row {
            index: 1,
            text: "1  term  ~".into(),
        };
        assert_eq!(mode.pick(&second), Ok(Picked::Done));
        assert_eq!(mode.windows.focused, [2]);
        assert!(mode.pick(&Choice::Typed("nope".into())).is_err());
    }

    #[test]
    fn windows_come_from_i3_and_sway_trees_on_their_workspaces() {
        let tree = serde_json::json!({
            "type": "root", "nodes": [{
                "type": "output", "nodes": [{
                    "type": "dockarea", "nodes": [
                        {"id": 3, "type": "con", "name": "i3bar", "window": 9,
                         "window_properties": {"class": "i3bar"}}
                    ]
                }, {
                    "type": "workspace", "name": "2: web", "nodes": [
                        {"id": 7, "type": "con", "name": "news", "window": 4194,
                         "window_properties": {"class": "firefox"}, "nodes": []},
                        {"id": 8, "type": "con", "name": "split", "window": null, "nodes": [
                            {"id": 9, "type": "con", "name": "~", "app_id": "foot", "nodes": []}
                        ]}
                    ],
                    "floating_nodes": [
                        {"id": 10, "type": "floating_con", "name": "calc", "window": 5,
                         "window_properties": {"class": "xcalc"}}
                    ]
                }]
            }]
        });
        let rows: Vec<String> = windows_in(&tree).iter().map(Window::row).collect();
        assert_eq!(
            rows,
            [
                "2: web  firefox  news",
                "2: web  foot  ~",
                "2: web  xcalc  calc"
            ]
        );
        assert_eq!(
            windows_in(&tree).iter().map(|w| w.id).collect::<Vec<_>>(),
            [7, 9, 10]
        );
    }
}
