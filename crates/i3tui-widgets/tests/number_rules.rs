//! Numbers a widget shows go through `num`, the one formatter that never
//! prints `-0`, `NaN` or `inf` and rolls units over, and numbers it
//! scales go through `num`'s saturating helpers. This reads the crate's
//! sources and fails on an `f64` formatted, cast, summed or ranged by
//! hand, the ways those bugs came in before.
//!
//! A line that has to do one of these says why on the line or the one
//! above: `// number: why`.

use std::path::{Path, PathBuf};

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
    let marker = "// number:";
    line.find(marker)
        .is_some_and(|at| !line[at + marker.len()..].trim().is_empty())
}

/// Whether `code` holds a `format!` spec with a precision or an
/// exponent: `{:.2}`, `{x:.places$}`, `{:.*}`, `{:e}`.
fn formats_a_float(code: &str) -> bool {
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
        let inside = &rest[..close];
        if rest[close..].starts_with('}')
            && let Some((name, spec)) = inside.split_once(':')
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
        {
            let precision = spec.contains('.');
            let exponent = spec.ends_with('e') || spec.ends_with('E');
            if precision || exponent {
                return true;
            }
        }
        rest = &rest[close..];
    }
    false
}

/// What is wrong with `code` (a line's code, its comment cut off), if
/// anything.
fn broken(code: &str) -> Option<&'static str> {
    if formats_a_float(code) {
        return Some(
            "an f64 formatted by hand: use num::fixed, number, plain, compact, short, size, percent, rate or duration",
        );
    }
    let casts = [
        " as f64",
        ".round() as ",
        ".floor() as ",
        ".ceil() as ",
        ".trunc() as ",
    ];
    if casts.iter().any(|cast| code.contains(cast)) {
        return Some("a cast by hand: use num::of_count, to_usize, to_u64, to_i64 or cells");
    }
    if code.contains("sum::<f64>") || code.contains("let total: f64") {
        return Some("an f64 sum by hand: use num::sum, which drops NaN and never overflows");
    }
    let folds = [
        "fold(f64::INFINITY",
        "fold(f64::NEG_INFINITY",
        "fold(0.0, f64::max)",
        "fold(0.0_f64, f64::max)",
        "fold((f64::MAX, f64::MIN)",
    ];
    if folds.iter().any(|fold| code.contains(fold)) {
        return Some("a range by hand: use num::range, which drops values that are not finite");
    }
    None
}

/// A line's code, its comment cut off (roughly: a `//` in a string
/// cuts it too, which only ever misses something).
fn code_of(line: &str) -> &str {
    line.find("//").map_or(line, |at| &line[..at])
}

/// Every line under `src` breaking a rule, `num.rs` aside: file, line
/// number, why.
fn breaks(src: &Path) -> Vec<String> {
    let mut files = Vec::new();
    sources(src, &mut files);
    files.sort();
    let mut found = Vec::new();
    for file in files {
        if file.ends_with("num.rs") {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        let mut above = "";
        let mut in_tests = false;
        for (n, line) in source.lines().enumerate() {
            let trimmed = line.trim_start();
            // A module's tests write numbers as they like.
            in_tests |= trimmed.starts_with("#[cfg(test)]");
            let comment = trimmed.starts_with("//");
            let marked_above = above.trim_start().starts_with("//") && opted_out(above);
            if !in_tests
                && !comment
                && !opted_out(line)
                && !marked_above
                && let Some(why) = broken(code_of(line))
            {
                let name = file.strip_prefix(src).unwrap_or(&file);
                found.push(format!(
                    "src/{}:{}: {why}\n    {}",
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
fn numbers_are_shown_and_scaled_through_num_alone() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let found = breaks(&src);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_rules_catch_what_they_are_for() {
    for code in [
        r#"format!("{value:.2}")"#,
        r#"format!("{:.1}/s", rate)"#,
        r#"format!("{price:.decimals$}")"#,
        r#"format!("{:.*}", 2, x)"#,
        r#"format!("{total:.1e}")"#,
        "let n = count as f64;",
        "let at = (x * 8.0).round() as usize;",
        "let total: f64 = values.iter().sum();",
        "values.iter().sum::<f64>()",
        "let most = values.iter().copied().fold(0.0, f64::max);",
        "let low = ys.iter().copied().fold(f64::INFINITY, f64::min);",
    ] {
        assert!(broken(code).is_some(), "missed: {code}");
    }
    for code in [
        r#"format!("{year:04}-{month:02}")"#,
        r#"format!("{name} {shown}")"#,
        r#"format!("{:>digits$}", row + 1)"#,
        r#"format!("{{:.2}}")"#,
        "let n = u64::from(count);",
        "crate::num::fixed(price, 2)",
    ] {
        assert_eq!(broken(code), None, "caught: {code}");
    }
    assert!(opted_out(r#"format!("{x:.2}") // number: why"#));
    assert!(!opted_out(r#"format!("{x:.2}") // number:"#));
}
