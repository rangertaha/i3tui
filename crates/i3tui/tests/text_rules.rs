//! Text on the screen is measured in cells, grapheme by grapheme, and
//! only `i3tui_text::cells` does it. Bytes, chars and `format!`'s padding
//! count something else: a wide glyph, an emoji with its variation
//! selector or a flag puts what follows in the wrong column. This reads
//! every crate's sources and examples and fails on the ways that crept
//! back in before. Clippy bans the width functions and a str's len in
//! the drawing crates. This catches what clippy can't name: chars counted
//! or taken, and `format!` padding.
//!
//! A line that has to do one of these (a number padded, a row known to
//! be ASCII, a count that is never drawn) says so on the line or the one
//! above: `// ascii: why` or `// not drawn: why`.

// Bytes here are bytes: headers, digits and source offsets, nothing drawn.
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};

/// Where the one measuring of text lives, under the workspace's `crates`.
const CELLS_RS: &str = "i3tui-text/src/cells.rs";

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
    ["// ascii:", "// not drawn:"].iter().any(|marker| {
        line.find(marker)
            .is_some_and(|at| !line[at + marker.len()..].trim().is_empty())
    })
}

/// A `format!` spec in `inside` (what is between `{` and `}`) that pads
/// to a width, and isn't a number's (`0` fill, or a hex, octal, binary
/// or exponent type).
fn pads(inside: &str) -> bool {
    let Some((name, spec)) = inside.split_once(':') else {
        return false;
    };
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
    {
        return false;
    }
    let spec: Vec<char> = spec.chars().collect();
    let mut at = 0;
    if spec.len() > 1 && matches!(spec[1], '<' | '^' | '>') {
        at = 2;
    } else if spec.first().is_some_and(|c| matches!(c, '<' | '^' | '>')) {
        at = 1;
    }
    while spec.get(at).is_some_and(|c| matches!(c, '+' | '-' | '#')) {
        at += 1;
    }
    if spec.get(at) == Some(&'0') {
        return false;
    }
    let from = at;
    while spec.get(at).is_some_and(char::is_ascii_digit) {
        at += 1;
    }
    let mut width = at > from;
    if !width {
        while spec
            .get(at)
            .is_some_and(|c| c.is_alphanumeric() || *c == '_')
        {
            at += 1;
        }
        width = at > from && spec.get(at) == Some(&'$');
        if width {
            at += 1;
        } else {
            at = from;
        }
    }
    if spec.get(at) == Some(&'.') {
        at += 1;
        while spec
            .get(at)
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '*'))
        {
            at += 1;
        }
    }
    let rest: String = spec[at..].iter().collect();
    let numeric = matches!(
        rest.as_str(),
        "x" | "X" | "o" | "b" | "e" | "E" | "#x" | "#X"
    );
    let a_spec = matches!(rest.as_str(), "" | "?" | "#?") || numeric;
    width && a_spec && !numeric
}

/// Whether `code` holds a `format!` spec padding to a width.
fn has_padding(code: &str) -> bool {
    let mut rest = code;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        if rest.starts_with('{') {
            rest = &rest[1..];
            continue;
        }
        let Some(close) = rest.find(['}', '{']) else {
            return false;
        };
        if rest[close..].starts_with('}') && pads(&rest[..close]) {
            return true;
        }
        rest = &rest[close..];
    }
    false
}

/// What is wrong with `code` (a line's code, its comment cut off), if
/// anything.
fn broken(code: &str) -> Option<&'static str> {
    let rules: [(&str, &str); 7] = [
        ("UnicodeWidthChar", "a char's width: use cells::width"),
        ("UnicodeWidthStr", "unicode-width's width: use cells::width"),
        ("unicode_width::", "unicode-width's width: use cells::width"),
        (
            "styled_graphemes",
            "graphemes by hand: use CellStr::graphemes",
        ),
        (
            ".chars().count()",
            "characters counted: use cells::width or CellStr::col_of",
        ),
        (
            ".chars().take(",
            "cut by characters: use CellStr::cut or fit",
        ),
        (
            ".chars().skip(",
            "cut by characters: use CellStr::last or split",
        ),
    ];
    if let Some((_, why)) = rules.iter().find(|(pattern, _)| code.contains(pattern)) {
        return Some(why);
    }
    if code.contains("char_indices().nth(") {
        return Some("cut by characters: use CellStr::cut or fit");
    }
    if code.contains("cell_width()") {
        return Some("a cell width by hand: use cells::width");
    }
    has_padding(code).then_some("format! pads by characters: use CellStr::pad or align")
}

/// A line's code, its comment cut off (roughly: a `//` in a string
/// cuts it too, which only ever misses something).
fn code_of(line: &str) -> &str {
    line.find("//").map_or(line, |at| &line[..at])
}

/// Every line under `crates` breaking a rule: file, line number, why.
fn breaks(crates: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(crates) else {
        return vec![format!("{} unread", crates.display())];
    };
    for entry in entries.flatten() {
        for part in ["src", "examples"] {
            sources(&entry.path().join(part), &mut files);
        }
    }
    files.sort();
    let mut found = Vec::new();
    for file in files {
        let name = file.strip_prefix(crates).unwrap_or(&file);
        if name == Path::new(CELLS_RS) {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        let mut above = "";
        for (n, line) in source.lines().enumerate() {
            let trimmed = line.trim_start();
            let comment = trimmed.starts_with("//");
            let marked_above = above.trim_start().starts_with("//") && opted_out(above);
            if !comment
                && !opted_out(line)
                && !marked_above
                && let Some(why) = broken(code_of(line))
            {
                found.push(format!(
                    "crates/{}:{}: {why}\n    {}",
                    name.display(),
                    n + 1,
                    trimmed
                ));
            }
            above = line;
        }
    }
    found
}

#[test]
fn text_is_measured_in_cells_by_cells_alone() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let found = breaks(&crates);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_rules_catch_what_they_are_for() {
    for code in [
        r#"format!("{:<8}", name)"#,
        r#"format!("{name:>width$}")"#,
        r#"format!(" {:^w$} ", x)"#,
        r#"format!("{:-^12}", title)"#,
        r#"format!("{:9}", label)"#,
        r#"format!("{:>9.2}", n)"#,
        "use unicode_width::UnicodeWidthStr;",
        "let w = c.width().unwrap_or(0); UnicodeWidthChar::width(c)",
        "let x = text[..at].chars().count();",
        "let cut: String = text.chars().take(5).collect();",
        "match text.char_indices().nth(most) {",
        "for g in span.styled_graphemes(style) {",
    ] {
        assert!(broken(code).is_some(), "missed: {code}");
    }
    for code in [
        r#"format!("{year:04}-{month:02}")"#,
        r#"format!("{byte:02X}")"#,
        r#"format!("{:?} {name} {:.2} {x:#?}", a, b)"#,
        r#"format!("{{:<8}}")"#,
        "Rect { x: 0, y: 1 }",
        "let n = items.len();",
    ] {
        assert_eq!(broken(code), None, "caught: {code}");
    }
    assert!(opted_out(r#"format!("{:>3}", n) // ascii: a number"#));
    assert!(!opted_out(r#"format!("{:>3}", n) // ascii:"#));
}
