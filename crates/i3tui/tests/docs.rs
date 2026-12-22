//! The docs against the code. Every page's Rust blocks are compiled by
//! `src/docs.rs`, so these check what that can't: that every page is
//! listed there, that a block for what isn't built yet is fenced and
//! marked as such, and that the theme names and settings a page offers
//! are the code's own.
//!
//! A part of a page that shows what isn't built yet starts with
//!
//! ```text
//! :::{admonition} Not built yet
//! :class: planned
//! ```
//!
//! Right under a heading, the box covers that heading's section, the
//! whole page under the title. Anywhere else it covers down to the next
//! heading. Planned code is fenced
//! `rust,compile_fail`, so it fails here once it compiles and the box
//! has to go.

#![cfg(feature = "tiling")]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The marker's first two lines.
const MARKER: &str = ":::{admonition} Not built yet";
const MARKER_CLASS: &str = ":class: planned";

/// The fences a Rust block may have. `ignore` isn't one: a block nothing
/// compiles can drift from the code unseen.
const RUST_FENCES: [&str; 3] = ["rust", "rust,no_run", "rust,compile_fail"];

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

/// Every page outside `docs/kernel/` and `docs/charts/`, by its path
/// under `docs/`. The kernel's pages are the kernel crate's to check,
/// the charts' the charts crate's.
fn pages() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut dirs = vec![docs()];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            panic!("{} reads", dir.display());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(rel) = path.strip_prefix(docs()) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            if rel == "kernel" || rel == "charts" || rel.starts_with('_') {
                continue;
            }
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "md") {
                let Ok(text) = fs::read_to_string(&path) else {
                    panic!("{rel} reads");
                };
                found.push((rel, text));
            }
        }
    }
    found.sort();
    found
}

/// One line of a page, with what the parse knows of it.
struct Line<'a> {
    text: &'a str,
    /// The fence's info string, for a line inside a code block.
    code: Option<&'a str>,
    /// Whether a "Not built yet" box covers it.
    planned: bool,
}

/// A code block's fence: its info string, and where it starts.
struct Fence<'a> {
    info: &'a str,
    line: usize,
    planned: bool,
}

/// The page's lines and code fences, each marked covered or not.
fn read(text: &str) -> (Vec<Line<'_>>, Vec<Fence<'_>>) {
    let mut lines = Vec::new();
    let mut fences = Vec::new();
    // The open code fence: its backticks and info string.
    let mut open: Option<(&str, &str)> = None;
    // Covered until a heading at this level or above.
    let mut covered: Option<usize> = None;
    let mut heading = 0;
    // Whether anything but blank lines came since the last heading.
    let mut said = false;
    for (at, text) in text.lines().enumerate() {
        let trimmed = text.trim_start();
        if let Some((ticks, info)) = open {
            if trimmed.starts_with(ticks) && trimmed.trim_matches('`').is_empty() {
                open = None;
            } else {
                lines.push(Line {
                    text,
                    code: Some(info),
                    planned: covered.is_some(),
                });
                continue;
            }
        } else if let Some(rest) = trimmed.strip_prefix("```") {
            let ticks = &trimmed[..3 + rest.len() - rest.trim_start_matches('`').len()];
            let info = trimmed[ticks.len()..].trim();
            open = Some((ticks, info));
            fences.push(Fence {
                info,
                line: at + 1,
                planned: covered.is_some(),
            });
        } else if text.starts_with('#') {
            let level = text.chars().take_while(|c| *c == '#').count();
            if text[level..].starts_with(' ') {
                heading = level;
                said = false;
                if covered.is_some_and(|under| level <= under) {
                    covered = None;
                }
            }
        } else if text == MARKER {
            covered = Some(if said { 6 } else { heading.max(1) });
        }
        if !text.trim().is_empty() && !text.starts_with('#') {
            said = true;
        }
        lines.push(Line {
            text,
            code: None,
            planned: covered.is_some(),
        });
    }
    (lines, fences)
}

/// The pages `src/docs.rs` lists.
fn listed() -> BTreeSet<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/docs.rs");
    let Ok(text) = fs::read_to_string(&path) else {
        panic!("src/docs.rs reads");
    };
    text.lines()
        .filter_map(|line| line.split_once("=> \""))
        .filter_map(|(_, rest)| rest.split_once('"'))
        .map(|(page, _)| page.to_owned())
        .collect()
}

#[test]
fn every_page_with_rust_blocks_is_compiled() {
    let with_rust: BTreeSet<String> = pages()
        .into_iter()
        .filter(|(_, text)| {
            read(text)
                .1
                .iter()
                .any(|fence| fence.info.starts_with("rust"))
        })
        .map(|(page, _)| page)
        .collect();
    let listed = listed();
    let missing: Vec<&String> = with_rust.difference(&listed).collect();
    let extra: Vec<&String> = listed.difference(&with_rust).collect();
    assert!(
        missing.is_empty(),
        "pages with Rust blocks that src/docs.rs doesn't compile: {missing:?}"
    );
    assert!(
        extra.is_empty(),
        "pages in src/docs.rs with no Rust blocks: {extra:?}"
    );
}

#[test]
fn every_fence_says_what_it_is() {
    let mut wrong = Vec::new();
    for (page, text) in pages() {
        for fence in read(&text).1 {
            let at = format!("{page}:{}", fence.line);
            if fence.info.is_empty() {
                // rustdoc compiles a bare fence as Rust.
                wrong.push(format!("{at}: a bare fence, say `text`"));
            } else if fence.info.starts_with("rust") && !RUST_FENCES.contains(&fence.info) {
                wrong.push(format!(
                    "{at}: `{}`, not one of {RUST_FENCES:?}",
                    fence.info
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn planned_code_is_under_a_not_built_yet_box() {
    let mut wrong = Vec::new();
    for (page, text) in pages() {
        let (lines, fences) = read(&text);
        for fence in fences {
            if fence.info == "rust,compile_fail" && !fence.planned {
                wrong.push(format!(
                    "{page}:{}: planned code with no \"Not built yet\" box before it in its section",
                    fence.line
                ));
            }
        }
        for (at, pair) in lines.windows(2).enumerate() {
            let (first, second) = (pair[0].text, pair[1].text);
            if first.starts_with(":::")
                && first.contains("Not built yet")
                && pair[0].code.is_none()
                && (first != MARKER || second != MARKER_CLASS)
            {
                wrong.push(format!(
                    "{page}:{}: the box is written `{MARKER}` then `{MARKER_CLASS}`",
                    at + 1
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The names a line offers as a theme to choose: `theme NAME` as the
/// config writes it, `.theme("NAME")`, `base = "NAME"`, and `NAME` in
/// code next to the word theme (the `NAME` theme, theme `NAME`).
fn theme_names(line: &Line<'_>) -> Vec<String> {
    let name = |word: &str| {
        let word = word.trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '-'));
        (!word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
        .then(|| word.to_owned())
    };
    let mut names = Vec::new();
    let text = line.text;
    let quoted = |after: &str| {
        text.match_indices(after)
            .filter_map(|(at, _)| text[at + after.len()..].split('"').next())
            .filter_map(name)
            .collect::<Vec<_>>()
    };
    names.extend(quoted(".theme(\""));
    names.extend(quoted("theme.set(\""));
    names.extend(quoted("base = \""));
    if line.code.is_some() {
        // A config line: `theme NAME`, or `:set theme NAME`.
        let words: Vec<&str> = text.split_whitespace().collect();
        let words = match words.as_slice() {
            [":set", rest @ ..] => rest,
            all => all,
        };
        if let ["theme", value, rest @ ..] = words
            && rest.first().is_none_or(|word| word.starts_with('#'))
        {
            names.extend(name(value));
        }
        return names;
    }
    // Prose: each `code` span, and the words either side of it.
    let parts: Vec<&str> = text.split('`').collect();
    for (at, span) in parts.iter().enumerate().skip(1).step_by(2) {
        let before = parts[at - 1].trim_end();
        let after = parts.get(at + 1).copied().unwrap_or("");
        // A link's target after the span: [`name`](page.md) theme.
        let after = after
            .strip_prefix("](")
            .and_then(|rest| rest.split_once(')'))
            .map_or(after, |(_, rest)| rest);
        let words = span.split_whitespace().collect::<Vec<_>>();
        match words.as_slice() {
            ["theme", value] | [":set", "theme", value] => names.extend(name(value)),
            [one]
                if after.trim_start().starts_with("theme")
                    || before.ends_with("theme")
                    || before.ends_with("theme,") =>
            {
                names.extend(name(one));
            }
            _ => {}
        }
    }
    names
}

#[test]
fn the_themes_offered_are_the_codes_own() {
    let known: BTreeSet<&str> = i3tui::tiles::THEMES.into_iter().collect();
    let mut wrong = Vec::new();
    for (page, text) in pages() {
        let (lines, _) = read(&text);
        for (at, line) in lines.iter().enumerate() {
            if line.planned {
                continue;
            }
            for name in theme_names(line) {
                if !known.contains(name.as_str()) {
                    wrong.push(format!(
                        "{page}:{}: theme `{name}` isn't one of {known:?}; mark it \"Not built yet\" or fix it",
                        at + 1
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_theme_page_lists_every_theme() {
    let Some((_, text)) = pages()
        .into_iter()
        .find(|(page, _)| page == "customize/theme.md")
    else {
        panic!("customize/theme.md is there");
    };
    let (lines, _) = read(&text);
    // The built-in table's names, outside the boxes.
    let listed: BTreeSet<String> = lines
        .iter()
        .filter(|line| !line.planned && line.code.is_none() && line.text.starts_with("| `"))
        .filter_map(|line| line.text.split('|').nth(1))
        .flat_map(|cell| {
            cell.split('`')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let known: BTreeSet<String> = i3tui::tiles::THEMES
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(listed, known, "customize/theme.md's built-in themes");
}

#[test]
fn the_settings_named_are_the_codes_own() {
    let known: BTreeSet<&str> = i3tui::tiles::Config::default()
        .settings()
        .iter()
        .map(|setting| setting.name)
        .collect();
    let mut wrong = Vec::new();
    for (page, text) in pages() {
        let (lines, _) = read(&text);
        for (at, line) in lines.iter().enumerate() {
            if line.planned {
                continue;
            }
            let spans: Vec<&str> = if line.code.is_some() {
                vec![line.text.trim()]
            } else {
                line.text.split('`').skip(1).step_by(2).collect()
            };
            for span in spans {
                let mut words = span.split_whitespace();
                if words.next() != Some(":set") {
                    continue;
                }
                if let Some(name) = words.next()
                    && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                    && !known.contains(name)
                {
                    wrong.push(format!("{page}:{}: no setting `{name}`", at + 1));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every picture and link in the README that points into the repo names a
/// file or folder that's there, since GitHub shows a broken one as is.
#[test]
fn the_readme_s_pictures_and_links_are_there() {
    let root = docs().join("..");
    let Ok(readme) = fs::read_to_string(root.join("README.md")) else {
        panic!("no README.md at {}", root.display());
    };
    let mut targets = Vec::new();
    for (open, close) in [("](", ")"), ("src=\"", "\""), ("href=\"", "\"")] {
        let mut rest = readme.as_str();
        while let Some(at) = rest.find(open) {
            rest = &rest[at + open.len()..];
            let end = rest.find(close).unwrap_or(rest.len());
            targets.push(rest[..end].to_owned());
            rest = &rest[end..];
        }
    }
    let missing: Vec<&String> = targets
        .iter()
        .filter(|t| !t.contains("://") && !t.starts_with('#') && !t.starts_with("mailto:"))
        .filter(|t| !root.join(t.split('#').next().unwrap_or(t)).exists())
        .collect();
    assert!(
        missing.is_empty(),
        "README points at what isn't there: {missing:?}"
    );
}

/// A table cell's backticked items in order, `X1` to `X9` read as each
/// one between, the digits counted up.
fn cell_items(cell: &str) -> Vec<String> {
    let parts: Vec<&str> = cell.split('`').collect();
    let mut items: Vec<String> = Vec::new();
    // Odd parts are inside backticks, even ones between them.
    for (at, part) in parts.iter().enumerate().skip(1).step_by(2) {
        let between = parts.get(at - 1).copied().unwrap_or_default();
        let last = items.last().cloned();
        if between.trim() == "to"
            && let Some(first) = last
        {
            let digits = |text: &str| {
                let split = text.trim_end_matches(|c: char| c.is_ascii_digit()).len();
                let (stem, number) = text.split_at(split);
                Some((stem.to_owned(), number.parse::<u32>().ok()?))
            };
            if let (Some((stem, from)), Some((end_stem, to))) = (digits(&first), digits(part))
                && stem == end_stem
            {
                items.extend((from + 1..=to).map(|n| format!("{stem}{n}")));
                continue;
            }
        }
        items.push((*part).to_owned());
    }
    items
}

/// The rows of the table on `text` whose header starts with `header`: each
/// row's first and second cells, split into their items.
fn table_rows(text: &str, header: &str) -> Vec<(Vec<String>, Vec<String>)> {
    let mut rows = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with(header) {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if !line.starts_with('|') {
            break;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').collect();
        if cells.first().is_some_and(|cell| cell.starts_with("---")) {
            continue;
        }
        if let [keys, commands, ..] = cells.as_slice() {
            rows.push((cell_items(keys), cell_items(commands)));
        }
    }
    rows
}

/// The keys page and the default config on Linux: `os win` adds Alt+t,
/// which the page says in words.
fn keys_page() -> (String, i3tui_core::config::Config) {
    let Ok(text) = fs::read_to_string(docs().join("customize/keys.md")) else {
        panic!("customize/keys.md reads");
    };
    let mut config = i3tui_core::config::Config::default();
    assert!(config.extend("os nix\n").is_ok());
    (text, config)
}

/// A command the keys page names.
fn page_command(text: &str) -> i3tui_core::command::Command {
    match text.parse() {
        Ok(command) => command,
        Err(err) => panic!("`{text}` on the keys page is no command: {err}"),
    }
}

/// Every key under the leader, by its path (`l v`), with what it runs or
/// its group as `+name`.
fn leader_paths(
    at: &str,
    keys: &std::collections::BTreeMap<i3tui_core::keys::Key, i3tui_core::config::Leader>,
    all: &mut Vec<(String, String)>,
) {
    use i3tui_core::config::Leader;
    for (key, leader) in keys {
        let path = if at.is_empty() {
            key.to_string()
        } else {
            format!("{at} {key}")
        };
        match leader {
            Leader::Group(name, under) => {
                all.push((
                    path.clone(),
                    format!("+{}", name.clone().unwrap_or_default()),
                ));
                leader_paths(&path, under, all);
            }
            Leader::Run(command) => all.push((path, command.to_string())),
        }
    }
}

/// The keys page's Alt keys are the default config's `$mod` layer, both
/// ways: every key it binds, and nothing it doesn't.
#[test]
fn the_keys_page_s_alt_keys_are_the_default_config_s() {
    use i3tui_core::command::Command;
    use i3tui_core::config::DEFAULT_MODE;
    use i3tui_core::keys::Chord;

    let (text, config) = keys_page();
    let bound: Vec<(Chord, Command)> = config
        .modes
        .get(DEFAULT_MODE)
        .into_iter()
        .flatten()
        .filter(|(chord, command)| chord.modifier && *command != Command::Nop)
        .cloned()
        .collect();
    let mut shown: Vec<(Chord, Command)> = Vec::new();
    for (keys, commands) in table_rows(&text, "| Alt key |") {
        assert_eq!(keys.len(), commands.len(), "{keys:?} and {commands:?}");
        for (key, said) in keys.iter().zip(&commands) {
            let written = key.replacen("Alt+", "$mod+", 1);
            let Ok(chord) = written.parse::<Chord>() else {
                panic!("`{key}` on the keys page is no key");
            };
            shown.push((chord.normal(), page_command(said)));
        }
    }
    let mut wrong = Vec::new();
    for (chord, command) in &bound {
        if !shown.contains(&(*chord, command.clone())) {
            wrong.push(format!("the Alt keys' table lacks {chord} `{command}`"));
        }
    }
    for (chord, command) in &shown {
        if !bound.contains(&(*chord, command.clone())) {
            wrong.push(format!(
                "the default config doesn't bind {chord} to `{command}`"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // The app key, as the page gives it.
    let app = config.app_key.map(|chord| chord.to_string());
    assert_eq!(app.as_deref(), Some("Ctrl+]"), "the default app key");
    assert!(text.contains("app_key Ctrl+bracketright   # the default"));
}

/// The keys page's leader table is the default config's leader, both ways.
#[test]
fn the_keys_page_s_leader_keys_are_the_default_config_s() {
    use i3tui_core::keys::Key;

    let (text, config) = keys_page();
    let mut tree = Vec::new();
    leader_paths("", &config.leader, &mut tree);
    let mut listed = Vec::new();
    for (keys, commands) in table_rows(&text, "| leader key |") {
        assert_eq!(keys.len(), commands.len(), "{keys:?} and {commands:?}");
        for (path, said) in keys.iter().zip(&commands) {
            let said = if said.starts_with('+') {
                said.clone()
            } else {
                page_command(said).to_string()
            };
            let path: Vec<String> = path
                .split(' ')
                .map(|key| match key.parse::<Key>() {
                    Ok(key) => key.to_string(),
                    Err(err) => panic!("`{key}` on the keys page is no leader key: {err}"),
                })
                .collect();
            listed.push((path.join(" "), said));
        }
    }
    let mut wrong = Vec::new();
    for found in &tree {
        if !listed.contains(found) {
            wrong.push(format!(
                "the leader's table lacks {} `{}`",
                found.0, found.1
            ));
        }
    }
    for found in &listed {
        if !tree.contains(found) {
            wrong.push(format!("the leader has no {} `{}`", found.0, found.1));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
