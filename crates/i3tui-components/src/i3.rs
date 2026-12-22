//! What the components that watch i3 or sway share: the windows read
//! from its tree, and a name quoted for a command.

use serde_json::Value;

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
    /// Whether it has the focus.
    pub focused: bool,
}

impl Window {
    /// How its row reads: the workspace, the class, the title.
    #[must_use]
    pub fn row(&self) -> String {
        format!("{}  {}  {}", self.workspace, self.class, self.title)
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
            focused: node.get("focused").and_then(Value::as_bool) == Some(true),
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

/// `name` in double quotes, as an i3 command takes a name with spaces,
/// `;` or `,` in it: `workspace "2: web"`.
pub(crate) fn quoted(name: &str) -> String {
    let mut out = String::new();
    out.push('"');
    for c in name.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::{quoted, windows_in};

    #[test]
    fn a_name_is_quoted_with_its_quotes_escaped() {
        assert_eq!(quoted("2: web"), r#""2: web""#);
        assert_eq!(quoted(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    #[test]
    fn the_focused_window_says_so() {
        let tree = serde_json::json!({"type": "workspace", "name": "1", "nodes": [
            {"id": 1, "name": "a", "window": 5, "focused": false},
            {"id": 2, "name": "b", "app_id": "foot", "focused": true},
        ]});
        let focused: Vec<bool> = windows_in(&tree).iter().map(|w| w.focused).collect();
        assert_eq!(focused, [false, true]);
    }
}
