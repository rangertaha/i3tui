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
    // i3tui-menu's `-c` is dmenu's flag for centred, and i3tui-status's
    // the config file's, not a shell's.
    for needle in ["\"-c\"", "\"/C\""] {
        let hits = found(
            needle,
            &["i3tui-menu/src/args.rs", "i3tui-status/src/args.rs"],
        );
        assert!(hits.is_empty(), "a line for a shell:\n{}", hits.join("\n"));
    }
}

/// The files that hold what's fed from outside: sources, feeds, logs,
/// notices, tasks, the runtime's units, the loop's input, and the FDC3
/// agents and the daemon's connections.
const FED: [&str; 15] = [
    "i3tui-runtime/src/",
    "i3tui-components/src/rows/feed.rs",
    "i3tui-components/src/rows/out.rs",
    "i3tui-components/src/log_view.rs",
    "i3tui-components/src/notifications.rs",
    "i3tui-components/src/toast.rs",
    "i3tui-components/src/history.rs",
    "i3tui-components/src/term.rs",
    "i3tui-kernel/src/instrument.rs",
    "i3tui-tiles/src/manager/notices.rs",
    "i3tui-tiles/src/chrome/typed.rs",
    "i3tui-fdc3/src/",
    "i3tui-fdc3-agent/src/",
    "i3tui-rows/src/tasks.rs",
    "i3tui-app/src/turn.rs",
];

/// Collections that grow as they're fed. A `String` is one value, so
/// it's held to a size where it's read, by the line reader.
const GROWING: [&str; 5] = ["Vec<", "VecDeque<", "HashMap<", "BTreeMap<", "HashSet<"];

/// Words a field's comment uses to say what holds it to a size.
const SAYS_WHY: [&str; 9] = [
    "at most",
    "as many as",
    "the last",
    "past [",
    "past it",
    "one per",
    "bounded",
    "capped",
    "one a",
];

/// A struct field, by its name and type, with the comment above it.
struct Field {
    at: String,
    ty: String,
    comment: String,
}

/// The fields of every struct in `text`.
fn fields(name: &str, text: &str) -> Vec<Field> {
    let mut out = Vec::new();
    let mut inside = false;
    let mut comment = String::new();
    for (n, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if !inside {
            inside =
                trimmed.contains("struct ") && trimmed.ends_with('{') && !trimmed.contains("=>");
            comment.clear();
            continue;
        }
        if trimmed == "}" && !line.starts_with("        ") {
            inside = false;
            continue;
        }
        if trimmed.starts_with("//") {
            comment.push_str(trimmed);
            comment.push(' ');
            continue;
        }
        if trimmed.starts_with("#[") {
            continue;
        }
        if let Some((field, ty)) = trimmed.split_once(':')
            && field.split_whitespace().count() <= 2
            && trimmed.ends_with(',')
        {
            out.push(Field {
                at: format!("{name}:{}: {trimmed}", n + 1),
                ty: ty.to_owned(),
                comment: comment.to_lowercase(),
            });
        }
        comment.clear();
    }
    out
}

/// A field fed from outside is held in one of the bounded types (a ring,
/// a queue, a byte budget, a bounded map), or its comment says what keeps
/// it to a size. A bare `Vec` or `String` that a source, a program or a
/// log fills is how memory ran out before.
#[test]
fn buffers_fed_from_outside_are_bounded() {
    let mut found = Vec::new();
    let mut seen = 0;
    for (name, text) in code() {
        if !FED.iter().any(|fed| name.starts_with(fed)) {
            continue;
        }
        seen += 1;
        for field in fields(&name, &text) {
            // A public field is a value handed out, an event or a
            // snapshot, made from what's kept. Keys from the code, like
            // a metric's name, are as many as the code names.
            let handed_out = field
                .at
                .split(": ")
                .nth(1)
                .is_some_and(|f| f.starts_with("pub "));
            let grows = GROWING.iter().any(|g| field.ty.contains(g))
                && !field.ty.contains("&'static str")
                && !handed_out;
            let bounded = ["Ring<", "Queue<", "BoundedMap<", "ByteBudget"]
                .iter()
                .any(|b| field.ty.contains(b));
            let said = SAYS_WHY.iter().any(|w| field.comment.contains(w));
            if grows && !bounded && !said {
                found.push(field.at);
            }
        }
    }
    assert!(seen >= FED.len(), "the fed files weren't found");
    assert!(
        found.is_empty(),
        "a field that grows as it's fed, with no bounded type and no comment on what bounds it:\n{}",
        found.join("\n")
    );
}
