//! Programs start in one place only, across every crate: the runtime's
//! `process.rs`, a unit's, a Terminal's in its pseudo-terminal and a
//! fixed command's like `git status`. Each runs a path and its
//! arguments, never a line handed to a shell, and each is held as an
//! `OwnedChild`, whose drop ends its process group. This reads every
//! crate's sources and fails when a program starts anywhere else, or
//! starts there without the owned handle.

use std::path::{Path, PathBuf};

/// Where a program may start, by path under `crates/`.
const STARTER: &str = "i3tui-runtime/src/process.rs";

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            // A test module in a file of its own is a test, like the tail
            // cut off the others.
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name != "tests.rs" && !name.ends_with("_tests.rs") {
                out.push(path);
            }
        }
    }
}

/// Each crate's source files, by path under `crates/`, the tests at
/// their end cut off and test modules left out.
fn code() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&crates).into_iter().flatten().flatten() {
        sources(&entry.path().join("src"), &mut files);
    }
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let text = match text.find("#[cfg(test)]\nmod tests") {
                Some(at) => text[..at].to_owned(),
                None => text,
            };
            let name = path
                .strip_prefix(&crates)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            (name, text)
        })
        .collect()
}

fn found(needle: &str, allowed: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, text) in code() {
        if allowed.contains(&name.as_str()) {
            continue;
        }
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if code.contains(needle) {
                out.push(format!("{name}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    out
}

#[test]
fn programs_start_in_one_place() {
    assert!(code().len() > 50, "the sources weren't found");
    for needle in [
        "Command::new",
        "CommandBuilder::new",
        "process::Command",
        "spawn_command(",
        "native_pty_system",
        "process::Child",
    ] {
        let hits = found(needle, &[STARTER]);
        assert!(
            hits.is_empty(),
            "a program started outside the runtime's process.rs:\n{}",
            hits.join("\n")
        );
    }
}

/// Each program the starter starts is handed to `OwnedChild::own` as it
/// starts, so nothing holds a bare child that a drop would leave running.
#[test]
fn every_program_started_is_owned() {
    let (_, text) = code()
        .into_iter()
        .find(|(name, _)| name == STARTER)
        .unwrap_or_else(|| panic!("{STARTER} wasn't found"));
    let count = |needle: &str| {
        text.lines()
            .filter(|line| line.split("//").next().unwrap_or("").contains(needle))
            .count()
    };
    let spawned = count(".spawn()?") + count("spawn_command(");
    assert!(spawned >= 2, "the starts weren't found");
    assert_eq!(
        spawned,
        count("OwnedChild::own("),
        "a program started in {STARTER} isn't held as an OwnedChild"
    );
    assert!(
        text.contains("impl Drop for OwnedChild"),
        "OwnedChild lost the drop that ends its group"
    );
    assert!(
        text.contains("check_no_io(\"a program started\")"),
        "the starter lost its check against starting a program in a frame"
    );
}

#[test]
fn nothing_hands_a_line_to_a_shell() {
    for needle in ["\"-c\"", "\"/C\""] {
        let hits = found(needle, &[]);
        assert!(hits.is_empty(), "a line for a shell:\n{}", hits.join("\n"));
    }
}
