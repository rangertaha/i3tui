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
        "Strip", "Fill", "Para", "VLine", "Frame", "Ends", "TextLine", "Layers", "Choices",
        "Toasts",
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
    // no stops of their own to go round. A table's menu is a modal, which
    // may hold Tab.
    let passes_on = [
        "base.rs",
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

/// The events of docs/extend/contract.md: an `on_` method is one of these.
const EVENTS: &[&str] = &[
    "on_press",
    "on_change",
    "on_select",
    "on_submit",
    "on_choose",
    "on_open",
    "on_close",
    "on_cancel",
    "on_error",
    "on_copy",
    "on_key",
    "on_event",
];

/// `on_` methods from before the contract, each with what it becomes.
/// The list only shrinks: one brought to the contract comes off it, and
/// the test fails while it's still listed.
const EVENTS_NOT_YET: &[(&str, &str, &str)] = &[
    ("accordion.rs", "on_toggle", "on_change"),
    ("alert.rs", "on_dismiss", "on_close"),
    ("candles.rs", "on_cursor", "on_select"),
    ("chart.rs", "on_cursor", "on_select"),
    ("date_picker.rs", "on_time", "on_change"),
    ("file_browser.rs", "on_open", "on_submit"),
    ("form.rs", "on_invalid", "on_error"),
    ("list.rs", "on_pick", "on_submit"),
    ("modal.rs", "on_answer", "on_submit"),
    ("select.rs", "on_search", "on_event"),
    ("stepper.rs", "on_done", "on_submit"),
    ("table.rs", "on_overflow", "overflow"),
    ("table.rs", "on_pick", "on_submit"),
    ("toast.rs", "on_dismiss", "on_close"),
    ("tooltip.rs", "on_focus", "open_on_focus"),
    ("tree.rs", "on_activate", "on_submit"),
];

/// Each `pub fn on_…(` as (file, name).
fn event_methods() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (file, text) in code() {
        for line in text.lines() {
            let Some(rest) = line.trim_start().strip_prefix("pub fn on_") else {
                continue;
            };
            let name: String = rest
                .chars()
                .take_while(|c| *c == '_' || c.is_ascii_alphanumeric())
                .collect();
            out.push((file.clone(), format!("on_{name}")));
        }
    }
    out
}

#[test]
fn events_are_named_as_the_contract_says() {
    let mut wrong = Vec::new();
    for (file, name) in event_methods() {
        let old = EVENTS_NOT_YET
            .iter()
            .any(|(f, n, _)| *f == file && *n == name);
        if !EVENTS.contains(&name.as_str()) && !old {
            wrong.push(format!("{file}: {name}"));
        }
    }
    none(
        "events not in docs/extend/contract.md (on_press, on_change, on_select, on_submit, …)",
        &wrong,
    );
}

#[test]
fn events_brought_to_the_contract_come_off_the_old_list() {
    let methods = event_methods();
    let gone: Vec<String> = EVENTS_NOT_YET
        .iter()
        .filter(|(file, name, _)| !methods.iter().any(|(f, n)| f == file && n == name))
        .map(|(file, name, now)| format!("{file}: {name} (now {now}?): take it off EVENTS_NOT_YET"))
        .collect();
    none("old event names no longer there", &gone);
}

/// The options of docs/extend/contract.md: each, wherever it's offered,
/// takes the same.
#[test]
fn shared_options_take_the_same_everywhere() {
    let shapes = [
        (
            "variant",
            "pub fn variant(mut self, variant: Variant) -> Self {",
        ),
        (
            "border",
            "pub fn border(mut self, border: Border) -> Self {",
        ),
        (
            "title",
            "pub fn title(mut self, title: impl Into<String>) -> Self {",
        ),
        ("id", "pub fn id(mut self, id: impl Into<String>) -> Self {"),
        (
            "disabled",
            "pub fn disabled(mut self, disabled: bool) -> Self {",
        ),
    ];
    let mut wrong = Vec::new();
    for (file, text) in code() {
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            for (name, shape) in shapes {
                if line.starts_with(&format!("pub fn {name}(")) && line != shape {
                    wrong.push(format!("{file}:{}: {line} (the contract: {shape})", n + 1));
                }
            }
        }
    }
    none("shared options taking something else", &wrong);
}

/// Every public component has `key` and `hidden`, from `common_options!`.
#[test]
fn public_components_have_the_common_options() {
    // Containers that place other components rather than being one.
    let not_components = ["Layers", "Toasts"];
    let mut wrong = Vec::new();
    for (file, text) in code() {
        for line in text.lines() {
            let Some(rest) = line.strip_prefix("impl From<") else {
                continue;
            };
            let Some(name) = rest.strip_suffix("> for Element {") else {
                continue;
            };
            let public = text.contains(&format!("pub struct {name} {{"))
                || text.contains(&format!("pub struct {name};"));
            if public && !not_components.contains(&name) && !text.contains("common_options!()") {
                wrong.push(format!("{file}: {name}"));
            }
        }
    }
    none("public components without common_options!()", &wrong);
}
