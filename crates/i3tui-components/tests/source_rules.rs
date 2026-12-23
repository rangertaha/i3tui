//! Bug classes that came back before, each kept to one place. This reads
//! the crate's sources and fails when one shows up somewhere else.
//!
//! - A scrollbar's thumb comes from `reading::thumb`, so a tiny bar can't
//!   underflow in one of them.
//! - An axis's labels come from `plot::value_ticks` and `time_ticks`,
//!   never a loop that steps until it passes the end, which a step too
//!   small to move a huge value never does.
//! - Dates move through `date_picker::days_after` and `days_before`, held
//!   at the ends of time instead of panicking.
//! - Lines are read by `rows::read_line`, never more than its cap held.
//! - Files are read through `i3tui_content`'s bounded readers.
//! - A program runs from `term.rs` only, as a path and its arguments,
//!   never a line handed to a shell.
//! - A cursor is kept in view by a `reading::Scroll` or a `rows::Window`,
//!   which keep the view as you left it through a resize, so a resize
//!   there and back shows the same rows.
//! - What a component gives you goes through `Common::apply`, so
//!   `.on::<E>()` on it catches what it emits.
//! - A number is written through `i3tui_rows::num`, never a format's
//!   own decimals or exponent, which write `-0` and `NaN`.
//! - A cell or a typed number is read by `i3tui_rows::number_of` or
//!   `Finite`'s `parse`, never `as_f64` or `parse::<f64>`, which take
//!   `nan` and `inf` as numbers.
//! - A component that moves Tab among stops of its own does it through
//!   `base::TabTo`, which lets Tab out past the ends, so it's no trap.
//! - A terminal's cursor is in cells, and goes to and from the bytes of
//!   its line only through `col_of` and `bytes_at`, as a wide letter
//!   takes two cells.
//! - A card's word that its child sits alone in its lines is read through
//!   `card::framed`, which checks the rect too, so it never reaches a
//!   grandchild that shares the card.

// Bytes here are bytes: headers, digits and source offsets, nothing drawn.
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};

#[path = "support/contract.rs"]
#[allow(dead_code, unused_imports, unused_macros)]
mod contract;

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

/// Each source file under `src`, its path from there and its code, the
/// tests at its end cut off.
fn code() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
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
                .strip_prefix(&src)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            (name, text)
        })
        .collect()
}

/// Lines of code (comments cut off) holding `needle`, outside `allowed`
/// files and lines the `keep` test lets through.
fn found(needle: &str, allowed: &[&str], keep: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    for (name, text) in code() {
        if allowed.contains(&name.as_str()) {
            continue;
        }
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if code.contains(needle) && !keep(code) {
                out.push(format!("{name}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    out
}

fn none(what: &str, found: &[String]) {
    assert!(found.is_empty(), "{what}:\n{}", found.join("\n"));
}

#[test]
fn scrollbar_thumbs_come_from_one_place() {
    none(
        "a thumb worked out by hand, use reading::thumb",
        &found("- len)", &["reading.rs"], |_| false),
    );
}

#[test]
fn dates_move_without_panicking() {
    none(
        "a date moved by hand, use date_picker::days_after or days_before",
        &found("Days::new(", &["date_picker.rs"], |line| {
            line.contains("checked_add_days") || line.contains("checked_sub_days")
        }),
    );
}

#[test]
fn lines_are_read_by_the_bounded_reader() {
    for needle in ["read_until(", ".read_line(", ".lines()"] {
        let hits = found(needle, &["rows/feed.rs"], |line| {
            // Lines of text already in memory.
            needle == ".lines()" && !line.contains("reader")
        });
        none("a line read without a cap, use rows::read_line", &hits);
    }
}

#[test]
fn files_are_read_through_the_bounded_readers() {
    for needle in ["fs::read_to_string", "fs::read(", "File::open"] {
        none(
            "a file read whole, use i3tui_content::preview::head",
            &found(needle, &[], |_| false),
        );
    }
}

#[test]
fn programs_run_from_one_place_as_path_and_arguments() {
    for needle in ["CommandBuilder::new", "Command::new"] {
        none(
            "a program started outside term.rs",
            &found(needle, &["term.rs"], |_| false),
        );
    }
    none(
        "a line for a shell to read",
        &found("\"-c\"", &[], |_| false),
    );
}

#[test]
fn components_sit_under_the_element_you_get() {
    // Parts drawn inside other components, never given to you.
    let inner = [
        "Strip", "Fill", "Para", "VLine", "HLine", "Frame", "Ends", "TextLine", "Layers",
        "Choices", "Toasts",
    ];
    let mut bad = Vec::new();
    for (name, text) in code() {
        let mut rest = text.as_str();
        while let Some(at) = rest.find("impl From<") {
            rest = &rest[at + "impl From<".len()..];
            let Some(close) = rest.find('>') else { break };
            let ty = rest[..close].trim();
            if !rest[close..].starts_with("> for Element") || inner.contains(&ty) {
                continue;
            }
            let body_end = rest.find("\n}\n").unwrap_or(rest.len());
            if !rest[..body_end].contains(".apply(") {
                bad.push(format!("{name}: {ty}"));
            }
        }
    }
    none("a component's element not made by Common::apply", &bad);
}

#[test]
fn cursors_are_kept_in_view_by_one_helper() {
    none(
        "a cursor kept in view by hand, use reading::Scroll",
        // A terminal scrolls by its scrollback.
        &found("+ 1 - ", &["reading.rs", "terminal.rs"], |_| false),
    );
    // A heatmap draws from the week it keeps and never stores one back.
    none(
        "a view's top stored from in_view, keep it in a reading::Scroll",
        &found("in_view(", &["reading.rs", "heatmap.rs"], |_| false),
    );
}

#[test]
fn axis_labels_come_from_the_bounded_helpers() {
    for needle in [">= lo - ", "while tick <", "while price >", "while label >"] {
        none(
            "an axis stepped by hand, use plot::value_ticks or time_ticks",
            &found(needle, &["plot.rs"], |_| false),
        );
    }
}

#[test]
fn numbers_are_written_through_num() {
    let in_format = |line: &str| line.contains("format!(") || line.contains("write!(");
    let mut hits = found(":.", &[], |line| !in_format(line));
    for exponent in [":e}", ":E}"] {
        hits.extend(found(exponent, &[], |line| !in_format(line)));
    }
    none(
        "a number written by a format's decimals, use i3tui_rows::num",
        &hits,
    );
}

#[test]
fn numbers_are_read_by_the_row_parser() {
    // A number already drawn, read back to write it shorter; and seconds
    // since 1970, which serde never gives as NaN.
    let allowed = ["base.rs", "sourced.rs"];
    let mut hits = found("parse::<f64>", &allowed, |_| false);
    hits.extend(found(".as_f64()", &allowed, |_| false));
    none(
        "a number read as a raw f64, use i3tui_rows::number_of or Finite's parse",
        &hits,
    );
}

#[test]
fn tab_among_own_stops_lets_tab_out() {
    // These send Tab on, to a program or out of the component, and keep
    // no stops of their own to go round. A table's menu and the footer's
    // line are modals, which may hold Tab: the line goes round the
    // commands it offers.
    let passes_on = [
        "autocomplete/imp.rs",
        "base.rs",
        "footer.rs",
        "rows/menu.rs",
        "term.rs",
        "reading.rs",
        "select.rs",
        "tag_input.rs",
    ];
    let hits: Vec<String> = code()
        .into_iter()
        .filter(|(name, text)| {
            !passes_on.contains(&name.as_str())
                && text.contains("KeyCode::BackTab")
                && !text.contains("TabTo::from")
        })
        .map(|(name, _)| name)
        .collect();
    none(
        "Tab goes round stops of its own by hand, use base::TabTo",
        &hits,
    );
}

#[test]
fn a_terminal_turns_cells_to_bytes_in_one_place() {
    let hits: Vec<String> = code()
        .into_iter()
        .filter(|(name, _)| name == "terminal.rs")
        .flat_map(|(name, text)| {
            text.lines()
                .enumerate()
                .filter(|(_, line)| {
                    let code = line.split("//").next().unwrap_or("");
                    code.contains("graphemes(true).skip(")
                        || code.contains("graphemes(true).take(")
                        || code.contains("graphemes(true).count()")
                })
                .map(|(n, line)| format!("{name}:{}: {}", n + 1, line.trim()))
                .collect::<Vec<_>>()
        })
        .collect();
    none(
        "a cell column taken as a count of letters, use col_of or bytes_at",
        &hits,
    );
}

#[test]
fn only_a_focused_control_turns_its_value_with_the_wheel() {
    // These scroll what they show with the wheel, the way a page would.
    // A control that turns a value with it goes through base::turned.
    let scrollers = [
        "base.rs",
        "calendar.rs",
        "data_table/mod.rs",
        "date_picker.rs",
        "graph.rs",
        "heatmap.rs",
        "kanban.rs",
        "ladder.rs",
        "list.rs",
        "log_view.rs",
        "menu.rs",
        "reading.rs",
        "rows/engine.rs",
        "terminal.rs",
        "ticker_tape.rs",
    ];
    none(
        "a wheel read by hand, use base::turned for a value",
        &found("MouseKind::ScrollUp", &scrollers, |_| false),
    );
}

#[test]
fn a_card_lends_its_framing_and_provides_none() {
    // A card lends its one child what it needs with Element::lend, one
    // hop, so nothing further down reads a card above it as its own.
    let gone = |code: &str| {
        code.split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word == "Framed" || word == "CardBadge")
    };
    none(
        "a card's framing given as context, lend it",
        &found("Framed", &[], |code| !gone(code))
            .into_iter()
            .chain(found("CardBadge", &[], |code| !gone(code)))
            .collect::<Vec<_>>(),
    );
}

#[test]
fn clicks_find_their_part_through_the_kernel() {
    // A leaf names its pieces with Canvas::part and a container with
    // Element::part, so a click reads MouseEvent::hit and a panel is
    // placed by Cx::use_part. No rect kept by hand from the last draw.
    let spot = |code: &str| {
        code.split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word == "Spot")
    };
    none(
        "a rect kept by hand from the last draw, name a part instead",
        &found("Spot", &[], |code| !spot(code)),
    );
}

/// Component tests that don't call `contract!` yet: each comes off as its
/// component has its pass (docs/extend/contract.md, "Its own files").
const CONTRACT_NOT_TESTED_YET: &[&str] = &[
    "data_table",
    "date_picker",
    "file_browser",
    "image",
    "list",
    "select",
    "stepper",
    "table",
    "timer",
    "toast",
    "units",
];

#[test]
fn the_contract_is_kept_in_every_file() {
    none(
        "breaks docs/extend/contract.md",
        &contract::broken_in(&contract::every_file()),
    );
}

#[test]
fn the_contracts_rules_are_kept_in_every_component() {
    none(
        "breaks docs/extend/contract.md",
        &contract::rules_broken_in(&contract::every_file()),
    );
    none("kept now, still listed", &contract::rules_kept_but_listed());
}

#[test]
fn events_brought_to_the_contract_come_off_the_old_list() {
    let events = contract::events_in(&contract::every_file());
    let gone: Vec<String> = contract::EVENTS_NOT_YET
        .iter()
        .filter(|(file, name, _)| !events.iter().any(|(f, n)| f == file && n == name))
        .map(|(file, name, now)| format!("{file}: {name} (now {now}?): take it off EVENTS_NOT_YET"))
        .collect();
    none("old event names no longer there", &gone);
}

/// A component's own tests check the contract: `tests/NAME.rs` calls
/// `contract!`.
#[test]
fn each_components_tests_check_the_contract() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut missing = Vec::new();
    let mut listed_but_done = Vec::new();
    let Ok(entries) = std::fs::read_dir(root.join("tests")) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned) else {
            continue;
        };
        let component = root.join("src").join(format!("{name}.rs")).exists()
            || root.join("src").join(&name).join("mod.rs").exists();
        if !component || path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let checks = std::fs::read_to_string(&path).is_ok_and(|t| t.contains("contract!("));
        let excused = CONTRACT_NOT_TESTED_YET.contains(&name.as_str());
        if !checks && !excused {
            missing.push(format!("tests/{name}.rs"));
        }
        if checks && excused {
            listed_but_done.push(format!("{name}: take it off CONTRACT_NOT_TESTED_YET"));
        }
    }
    none("component tests without contract!(\"NAME\", …)", &missing);
    none("components that check it now", &listed_but_done);
}
