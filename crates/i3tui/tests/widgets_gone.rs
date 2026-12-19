//! The widgets crate is gone, and stays gone: no crate depends on a crate
//! named `i3tui-widgets`, and no page sends you to `i3tui::widgets`.
//! Components replaced it, hosted in tiling panes by `ComponentPane`.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every file under `dir` whose extension is one of `kinds`.
fn files(dir: &Path, kinds: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, kinds, out);
        } else if path
            .extension()
            .is_some_and(|ext| kinds.iter().any(|kind| ext == *kind))
        {
            out.push(path);
        }
    }
}

/// Whether a manifest's line names the crate as a dependency: as a key
/// (`i3tui-widgets = ...`, `i3tui-widgets.workspace = true`), a table
/// (`[dependencies.i3tui-widgets]`) or a renamed one's package.
fn names_it(line: &str) -> bool {
    let line = line.trim();
    let key = line
        .split(['=', '.'])
        .next()
        .unwrap_or_default()
        .trim()
        .trim_matches('"');
    key == "i3tui-widgets"
        || line.ends_with(".i3tui-widgets]")
        || line.replace(' ', "").contains("package=\"i3tui-widgets\"")
}

#[test]
fn no_crate_depends_on_a_crate_named_i3tui_widgets() {
    let mut manifests = vec![root().join("Cargo.toml")];
    let Ok(crates) = fs::read_dir(root().join("crates")) else {
        panic!("the crates folder reads");
    };
    manifests.extend(
        crates
            .flatten()
            .map(|entry| entry.path().join("Cargo.toml"))
            .filter(|path| path.exists()),
    );
    assert!(manifests.len() > 5, "{manifests:?}");
    let mut found = Vec::new();
    for manifest in &manifests {
        let text = fs::read_to_string(manifest).unwrap_or_default();
        for (n, line) in text.lines().enumerate() {
            if names_it(line) {
                found.push(format!("{}:{}: {line}", manifest.display(), n + 1));
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_check_finds_each_way_a_manifest_names_it() {
    for line in [
        "i3tui-widgets = { workspace = true }",
        "i3tui-widgets.workspace = true",
        "\"i3tui-widgets\" = \"0.1\"",
        "[dependencies.i3tui-widgets]",
        "widgets = { package = \"i3tui-widgets\", version = \"0.1\" }",
    ] {
        assert!(names_it(line), "{line}");
    }
    for line in ["i3tui-components = \"0.1\"", "# i3tui-widgets was here"] {
        assert!(!names_it(line), "{line}");
    }
}

#[test]
fn no_page_names_the_facade_s_widgets_module() {
    let mut pages = Vec::new();
    files(&root().join("docs"), &["md", "rst"], &mut pages);
    pages.push(root().join("README.md"));
    assert!(pages.len() > 50, "{}", pages.len());
    let found: Vec<String> = pages
        .iter()
        .filter(|page| {
            fs::read_to_string(page)
                .unwrap_or_default()
                .contains("i3tui::widgets")
        })
        .map(|page| page.display().to_string())
        .collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}
