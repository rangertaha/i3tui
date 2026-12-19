//! Programs start in two places only, across every crate: a unit's
//! program in the runtime's `process.rs`, and a Terminal's in the
//! components' `term.rs`. Each runs a path and its arguments, never a
//! line handed to a shell. This reads every crate's sources and fails
//! when a program starts anywhere else.

use std::path::{Path, PathBuf};

/// Where a program may start, by path under `crates/`.
const STARTERS: [&str; 2] = [
    "i3tui-runtime/src/process.rs",
    "i3tui-components/src/term.rs",
];

/// Fixed programs with fixed arguments, nothing from a config or a user
/// in them.
const FIXED: [&str; 1] = [
    // `git status` for the bar's branch, read as it is.
    "i3tui-tiles/src/git.rs",
];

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
fn programs_start_in_one_of_two_places() {
    assert!(code().len() > 50, "the sources weren't found");
    let allowed: Vec<&str> = STARTERS.iter().chain(&FIXED).copied().collect();
    for needle in ["Command::new", "CommandBuilder::new", "process::Command"] {
        let hits = found(needle, &allowed);
        assert!(
            hits.is_empty(),
            "a program started outside the runtime's process.rs and term.rs:\n{}",
            hits.join("\n")
        );
    }
}

#[test]
fn nothing_hands_a_line_to_a_shell() {
    for needle in ["\"-c\"", "\"/C\""] {
        let hits = found(needle, &[]);
        assert!(hits.is_empty(), "a line for a shell:\n{}", hits.join("\n"));
    }
}
