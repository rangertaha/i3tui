//! Every config, state and data file is read through `i3tui_text::file`,
//! bounded and never waiting on a pipe. A plain `fs::read` of a path a
//! person can point somewhere reads a 10 GB file whole, or waits for ever
//! on a named pipe put in its place. This reads the crates' sources and
//! fails on a plain read outside the one reader.
//!
//! A line that reads something no person points at (`/proc/self/statm`,
//! the book's own pages) says so on the line or the one above:
//! `// not a user path: why`. A `#[cfg(test)]` module, inline or in its
//! own file, is a test's and isn't looked at.

use std::path::{Path, PathBuf};

/// The crates held to the rule.
const HELD: &[&str] = &[
    "i3tui-app",
    "i3tui-content",
    "i3tui-core",
    "i3tui-fdc3",
    "i3tui-kernel",
    "i3tui-layout",
    "i3tui-rows",
    "i3tui-text",
    "i3tui-theme",
    "i3tui-tiles",
    "i3tui-widgets",
];

/// The crates looked at and listed, not yet held to it: a crate being
/// moved over goes here for a while.
const LISTED: &[&str] = &[];

/// Ways of reading a file that skip the one reader.
const PLAIN: &[&str] = &[
    "fs::read(",
    "read_to_string(",
    "File::open(",
    "ImageReader::open(",
    ".read(true)",
];

const MARKER: &str = "// not a user path:";

/// Every `.rs` file under `dir`.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Whether `line` carries the opt-out, with a reason after it.
fn opted_out(line: &str) -> bool {
    line.find(MARKER)
        .is_some_and(|at| !line[at + MARKER.len()..].trim().is_empty())
}

/// The lines of `text` outside its `#[cfg(test)]` modules, with their
/// numbers, and the files of those declared `mod name;`.
fn outside_tests(text: &str) -> (Vec<(usize, &str)>, Vec<String>) {
    let lines: Vec<&str> = text.lines().collect();
    let (mut kept, mut test_files) = (Vec::new(), Vec::new());
    let mut at = 0;
    while at < lines.len() {
        let next = lines.get(at + 1).map_or("", |line| line.trim());
        if lines[at].trim() == "#[cfg(test)]" && next.starts_with("mod ") {
            if let Some(name) = next
                .strip_prefix("mod ")
                .and_then(|rest| rest.strip_suffix(';'))
            {
                test_files.push(format!("{}.rs", name.trim()));
                at += 2;
                continue;
            }
            // Skip to the brace that closes the module.
            let mut depth = 0usize;
            at += 1;
            while at < lines.len() {
                let code = lines[at].split("//").next().unwrap_or_default();
                let closes = code.matches('}').count();
                depth = (depth + code.matches('{').count()).saturating_sub(closes);
                at += 1;
                if depth == 0 && closes > 0 {
                    break;
                }
            }
            continue;
        }
        kept.push((at, lines[at]));
        at += 1;
    }
    (kept, test_files)
}

/// The plain reads in crate `name`'s sources, as `file:line: text`.
fn plain_reads(name: &str) -> Vec<String> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let src = crates.join(name).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    files.sort();
    let texts: Vec<(PathBuf, String)> = files
        .into_iter()
        .filter_map(|path| Some((path.clone(), std::fs::read_to_string(&path).ok()?)))
        .collect();
    let mut tests_only: Vec<PathBuf> = Vec::new();
    for (path, text) in &texts {
        let folder = path.parent().unwrap_or(&src);
        for file in outside_tests(text).1 {
            tests_only.push(folder.join(file));
        }
    }
    let mut found = Vec::new();
    for (path, text) in &texts {
        if path.ends_with("i3tui-text/src/file.rs") || tests_only.contains(path) {
            continue;
        }
        let (kept, _) = outside_tests(text);
        for (index, &(at, line)) in kept.iter().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if !PLAIN.iter().any(|plain| code.contains(plain)) {
                continue;
            }
            let above = index.checked_sub(1).map(|up| kept[up].1);
            if opted_out(line) || above.is_some_and(opted_out) {
                continue;
            }
            let shown = path.strip_prefix(&crates).unwrap_or(path);
            found.push(format!("{}:{}: {}", shown.display(), at + 1, line.trim()));
        }
    }
    found
}

#[test]
fn every_file_is_read_through_the_one_reader() {
    let found: Vec<String> = HELD.iter().flat_map(|name| plain_reads(name)).collect();
    assert!(
        found.is_empty(),
        "a file read without i3tui_text::file (or say `{MARKER} why`):\n{}",
        found.join("\n")
    );
}

/// The crates not yet held to the rule, listed so their reads can be
/// moved over. Run with `--nocapture` to see the list.
#[test]
fn the_crates_not_yet_held_are_listed() {
    for name in LISTED {
        for read in plain_reads(name) {
            eprintln!("not yet through i3tui_text::file: {read}");
        }
    }
}
