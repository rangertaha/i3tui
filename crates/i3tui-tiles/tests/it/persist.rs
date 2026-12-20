//! The state file: written whole, read back, and set aside when it does
//! not read.

use i3tui_tiles::StateError;
use i3tui_tiles::persist::{LARGEST, Loaded, load, save};
use i3tui_tiles::testing::Driver as _;

use crate::shape::now;
use crate::support::{manager, press};

#[test]
fn a_saved_session_is_read_back() {
    let Ok(folder) = tempfile::tempdir() else {
        panic!("a folder for the test");
    };
    let path = folder.path().join("nested").join("state.json");
    assert!(matches!(load(&path), Ok(Loaded::Missing)));
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return");
    assert!(save(&path, &m.state()).is_ok(), "the folder is made");
    let Ok(Loaded::Session(state)) = load(&path) else {
        panic!("the session reads back");
    };
    assert_eq!(now(&state.tree), "h[1 2*]");
    let names: Vec<String> = std::fs::read_dir(path.parent().unwrap_or(folder.path()))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["state.json"], "nothing is left beside it");
}

#[test]
fn a_file_that_does_not_read_is_set_aside_and_named() {
    let Ok(folder) = tempfile::tempdir() else {
        panic!("a folder for the test");
    };
    let path = folder.path().join("state.json");
    assert!(std::fs::write(&path, "{\"version\": 1, \"tree\": 7}").is_ok());
    let Ok(Loaded::SetAside { to, why }) = load(&path) else {
        panic!("the file is set aside");
    };
    assert!(matches!(why, StateError::Unreadable { line: 1, .. }));
    assert_eq!(
        to.file_name().and_then(|name| name.to_str()),
        Some("state.json.unreadable")
    );
    assert!(to.exists() && !path.exists());
    assert!(
        matches!(load(&path), Ok(Loaded::Missing)),
        "the next save starts afresh"
    );
}

#[test]
#[cfg(unix)]
fn a_saved_session_is_the_person_s_alone() {
    use std::os::unix::fs::PermissionsExt;
    let Ok(folder) = tempfile::tempdir() else {
        panic!("a folder for the test");
    };
    let path = folder.path().join("state.json");
    let mut m = manager();
    press(&mut m, "$mod+Return");
    // Over an old one any could read, too.
    assert!(std::fs::write(&path, "{}").is_ok());
    assert!(std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).is_ok());
    assert!(save(&path, &m.state()).is_ok());
    let mode = std::fs::metadata(&path).map(|meta| meta.permissions().mode() & 0o777);
    assert_eq!(mode.ok(), Some(0o600));
}

/// `text`, a saved session with one pane, its pane put `depth`
/// containers down a chain under its workspace's root.
fn nested(text: &str, depth: usize) -> String {
    use serde_json::{Value, json};
    let Ok(mut doc) = serde_json::from_str::<Value>(text) else {
        panic!("the session is JSON");
    };
    let Some(nodes) = doc["tree"]["nodes"].as_array_mut() else {
        panic!("the arena is a list of slots");
    };
    // Slot 1 the root, slot 2 its pane; the chain goes in after them.
    let first = nodes.len();
    let key = |idx: usize| json!({ "idx": idx, "version": 1 });
    for level in 0..depth {
        let idx = first + level;
        let parent = if level == 0 { 1 } else { idx - 1 };
        let child = if level + 1 == depth { 2 } else { idx + 1 };
        nodes.push(json!({
            "value": {
                "parent": key(parent),
                "weight": 1.0,
                "kind": { "container": {
                    "layout": if level % 2 == 0 { "splitv" } else { "splith" },
                    "children": [key(child)],
                    "focus": 0, "label": null, "last_split": null,
                } },
            },
            "version": 1,
        }));
    }
    nodes[1]["value"]["kind"]["container"]["children"] = json!([key(first)]);
    nodes[2]["value"]["parent"] = key(first + depth - 1);
    doc.to_string()
}

#[test]
fn a_session_nested_too_deep_is_set_aside_as_one_that_does_not_read() {
    let Ok(folder) = tempfile::tempdir() else {
        panic!("a folder for the test");
    };
    let path = folder.path().join("state.json");
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let Some(text) = m.state().to_json() else {
        panic!("the session is JSON");
    };
    // A chain a few deep reads: the fixture is a session i3tui takes.
    assert!(std::fs::write(&path, nested(&text, 3)).is_ok());
    assert!(
        matches!(load(&path), Ok(Loaded::Session(_))),
        "three deep reads"
    );
    assert!(std::fs::write(&path, nested(&text, 1000)).is_ok());
    let Ok(Loaded::SetAside { to, why }) = load(&path) else {
        panic!("the file is set aside");
    };
    assert!(
        matches!(&why, StateError::Tree(invalid) if invalid.0.contains("deep")),
        "{why}"
    );
    assert!(to.exists() && !path.exists());
}

#[test]
fn a_save_that_fails_leaves_no_part_behind() {
    let Ok(folder) = tempfile::tempdir() else {
        panic!("a folder for the test");
    };
    // The name taken by a folder with something in it: the rename over
    // it is refused once the part is written.
    let path = folder.path().join("state.json");
    assert!(std::fs::create_dir_all(path.join("inside")).is_ok());
    let mut m = manager();
    press(&mut m, "$mod+Return");
    assert!(save(&path, &m.state()).is_err(), "the save says it failed");
    assert!(
        !folder.path().join("state.json.part").exists(),
        "the part is taken away"
    );
}

#[test]
fn a_restored_session_names_its_new_workspaces_as_the_config_does() {
    // A tree read back from a file holds no names of the config's.
    let mut m = crate::support::manager_with("workspace 5 mail\n");
    press(&mut m, "$mod+Return");
    let Some(text) = m.state().to_json() else {
        panic!("a session is JSON");
    };
    let Ok(read) = i3tui_tiles::State::from_json(&text) else {
        panic!("its JSON reads back");
    };
    let mut again = crate::support::manager_with("workspace 5 mail\n");
    assert!(again.restore(read).is_ok());
    press(&mut again, "$mod+5");
    assert_eq!(
        again.tree().workspace(5).map(|ws| ws.name.as_str()),
        Some("mail")
    );
}

#[test]
fn a_restored_session_keeps_the_layout_set_on_an_empty_workspace() {
    // The config's `workspace_layout` is no part of the JSON: read back,
    // the empty workspace keeps the split set on it, not the config's.
    let config = "workspace_layout tabbed\n";
    let mut m = crate::support::manager_with(config);
    m.start();
    let _ = m.run("split h");
    let Some(text) = m.state().to_json() else {
        panic!("a session is JSON");
    };
    let Ok(read) = i3tui_tiles::State::from_json(&text) else {
        panic!("its JSON reads back");
    };
    let mut again = crate::support::manager_with(config);
    assert!(again.restore(read).is_ok());
    let _ = m.run("open");
    let _ = again.run("open");
    assert_eq!(now(again.tree()), now(m.tree()));
}

#[test]
fn a_session_that_deletes_a_pane_twice_does_not_read() {
    // Put would show the pane twice, and the next save would not read.
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return $mod+Return");
    let _ = m.run("delete");
    let Some(text) = m.state().to_json() else {
        panic!("a session is JSON");
    };
    let key = "\"deleted\": [";
    let (Some(start), Some(end)) = (text.find(key), text.rfind(']')) else {
        panic!("the session holds what was deleted");
    };
    let shapes = &text[start + key.len()..end];
    let doubled = format!(
        "{}{shapes},{shapes}{}",
        &text[..start + key.len()],
        &text[end..]
    );
    assert!(matches!(
        i3tui_tiles::State::from_json(&doubled),
        Err(StateError::Panes)
    ));
}

/// Sessions to damage: splits, tabs, a stack, a float, a second
/// workspace, a pane deleted and a label.
fn sessions() -> Vec<serde_json::Value> {
    [
        "$mod+Return",
        "$mod+Return $mod+Return $mod+v $mod+Return $mod+w",
        "$mod+Return $mod+Return $mod+s $mod+Shift+space $mod+2 $mod+Return",
        "$mod+Return $mod+Return $mod+Return $mod+e $mod+1 $mod+Shift+2",
    ]
    .iter()
    .map(|keys| {
        let mut m = manager();
        press(&mut m, keys);
        let _ = m.run("label mine");
        let _ = m.run("layout tabbed");
        let text = m.state().to_json().unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    })
    .collect()
}

/// Every value in `value`, by the keys and places that reach it.
fn paths(value: &serde_json::Value, at: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    out.push(at.clone());
    let children: Vec<(String, &serde_json::Value)> = match value {
        serde_json::Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), v)).collect(),
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(n, v)| (n.to_string(), v))
            .collect(),
        _ => Vec::new(),
    };
    for (key, child) in children {
        at.push(key);
        paths(child, at, out);
        at.pop();
    }
}

/// The value at `path`, its parent's key or place last.
fn parent_of<'a>(
    value: &'a mut serde_json::Value,
    path: &[String],
) -> Option<(&'a mut serde_json::Value, String)> {
    let (last, above) = path.split_last()?;
    let mut parent = value;
    for key in above {
        parent = match parent {
            serde_json::Value::Object(map) => map.get_mut(key)?,
            serde_json::Value::Array(items) => items.get_mut(key.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some((parent, last.clone()))
}

/// `value` with the value at `path` damaged one way: taken out, made
/// another small number, null, text, or doubled.
fn damage(value: &mut serde_json::Value, path: &[String], how: u8, number: u64) {
    let Some((parent, key)) = parent_of(value, path) else {
        return;
    };
    let new = match how {
        1 => serde_json::json!(number),
        2 => serde_json::Value::Null,
        3 => serde_json::json!("x"),
        4 => serde_json::json!(-1),
        _ => {
            match parent {
                serde_json::Value::Object(map) => {
                    map.remove(&key);
                }
                serde_json::Value::Array(items) => {
                    if let Ok(at) = key.parse::<usize>()
                        && at < items.len()
                    {
                        if how == 5 {
                            let copy = items[at].clone();
                            items.insert(at, copy);
                        } else {
                            items.remove(at);
                        }
                    }
                }
                _ => {}
            }
            return;
        }
    };
    match parent {
        serde_json::Value::Object(map) => {
            map.insert(key, new);
        }
        serde_json::Value::Array(items) => {
            if let Some(slot) = key.parse::<usize>().ok().and_then(|at| items.get_mut(at)) {
                *slot = new;
            }
        }
        _ => {}
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(256))]

    /// A session file damaged in a few places is read and checked
    /// without a panic: refused, or restored and drawn.
    #[test]
    fn a_damaged_session_is_refused_or_restored_never_a_panic(
        which in 0usize..4,
        hurts in proptest::collection::vec((proptest::prelude::any::<usize>(), 0u8..7, 0u64..12), 1..4),
        cut in proptest::option::of(proptest::prelude::any::<usize>()),
    ) {
        let mut value = sessions().swap_remove(which);
        for (at, how, number) in hurts {
            let mut all = Vec::new();
            paths(&value, &mut Vec::new(), &mut all);
            let path = &all[at % all.len()];
            damage(&mut value, path, how, number);
        }
        let mut text = serde_json::to_string_pretty(&value).unwrap_or_default();
        if let Some(cut) = cut {
            let mut at = cut % (text.len() + 1);
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            text.truncate(at);
        }
        if let Ok(state) = i3tui_tiles::State::from_json(&text) {
            let mut m = manager();
            if m.restore(state).is_ok() {
                let _ = i3tui_tiles::testing::draw(&mut m, 60, 12);
                let saved = m.state().to_json().unwrap_or_default();
                proptest::prop_assert!(
                    i3tui_tiles::State::from_json(&saved).is_ok(),
                    "a damaged session restored saves one that reads:\n{text}"
                );
            }
        }
    }
}

/// A session restored into a fresh manager saves the JSON it was read
/// from. Where a level of the model was is the session's alone, and a
/// restore begins in none, so it is never stored.
#[test]
fn a_restored_session_saves_as_it_was_saved() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return $mod+h $mod+2 $mod+Return");
    let Some(saved) = m.state().to_json() else {
        panic!("the session writes");
    };
    let Ok(read) = i3tui_tiles::State::from_json(&saved) else {
        panic!("the session reads back");
    };
    let mut fresh = manager();
    assert!(fresh.restore(read).is_ok());
    assert_eq!(fresh.state().to_json().as_deref(), Some(saved.as_str()));
}

/// A number the model learned reads back as the number written, never
/// one a bit off, so a session saved and restored again and again does
/// not drift.
#[test]
fn a_number_written_to_the_session_reads_back_the_same() {
    for number in [
        1.035_603_268_443_398_5e-6_f64,
        0.1,
        1.0 / 3.0,
        9.999_947_685_534_196e-7,
    ] {
        let text = serde_json::to_string(&number).unwrap_or_default();
        let read: f64 = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(read.to_bits(), number.to_bits(), "{text}");
    }
}

/// A focus key run into the edge lights that edge of the pane. A
/// session restored over it gives that pane's id to a pane of its own,
/// which is never drawn lit.
#[test]
fn a_restore_draws_no_edge_lit_in_the_session_it_replaced() {
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return");
    let Ok(saved) = i3tui_tiles::State::from_json(&m.state().to_json().unwrap_or_default()) else {
        panic!("the session reads back");
    };
    press(&mut m, "$mod+l");
    assert!(m.restore(saved.clone()).is_ok());
    let mut fresh = manager();
    assert!(fresh.restore(saved).is_ok());
    let (over, _) = i3tui_tiles::testing::draw(&mut m, 40, 8);
    let (anew, _) = i3tui_tiles::testing::draw(&mut fresh, 40, 8);
    assert_eq!(over, anew);
}

#[test]
fn a_state_file_too_big_is_refused_not_read() {
    let Ok(folder) = tempfile::tempdir() else {
        panic!("a folder for the test");
    };
    let path = folder.path().join("state.json");
    let made = std::fs::File::create(&path).and_then(|file| file.set_len(LARGEST + 1));
    assert!(made.is_ok(), "{made:?}");
    let loaded = load(&path);
    assert!(
        loaded
            .as_ref()
            .is_err_and(|err| err.kind() == std::io::ErrorKind::FileTooLarge),
        "{loaded:?}"
    );
    assert!(path.exists(), "it's left where it is");
}

#[test]
#[cfg(unix)]
fn a_pipe_at_the_state_file_is_refused_not_waited_on() {
    let Ok(folder) = tempfile::tempdir() else {
        panic!("a folder for the test");
    };
    let pipe = folder.path().join("state.json");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    if !made.is_ok_and(|done| done.success()) {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let at = pipe.clone();
    std::thread::spawn(move || {
        let _ = tx.send(load(&at).is_err());
    });
    let refused = rx.recv_timeout(std::time::Duration::from_secs(5));
    if refused.is_err() {
        // Let the reader go before failing.
        let _ = std::fs::OpenOptions::new().write(true).open(&pipe);
    }
    assert_eq!(refused, Ok(true), "it waited on the pipe");
}
