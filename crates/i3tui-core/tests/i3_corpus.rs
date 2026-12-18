//! i3's stock config and the lines of its user's guide, each looked up in
//! the table of i3's lines (`i3tui_core::i3`) and read as the table says:
//! a supported line reads with no issue, an unused one is listed, a
//! refused one is an error with the table's reason. Every entry of the
//! table is one some line of them is.

use std::collections::BTreeMap;

use i3tui_core::config::Config;
use i3tui_core::i3::{self, Entry, Place, Support};

const STOCK: &str = include_str!("fixtures/i3/config");
const GUIDE: &str = include_str!("fixtures/i3/userguide");

/// A line of a corpus, where it is, and the variables set before it.
struct Line {
    place: Place,
    text: String,
    vars: Vec<String>,
    with_vars: String,
}

/// `text`'s lines that say something, each with its place.
fn lines(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut places = Vec::new();
    let mut vars: BTreeMap<String, String> = BTreeMap::new();
    let mut var_lines = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "}" {
            places.pop();
            continue;
        }
        let place = places.last().copied().unwrap_or(Place::Top);
        // The longest name first, so `$ws1` is never read out of `$ws10`.
        let mut with_vars = line.to_owned();
        for (name, value) in vars.iter().rev() {
            with_vars = with_vars.replace(name.as_str(), value);
        }
        out.push(Line {
            place,
            text: line.to_owned(),
            vars: var_lines.clone(),
            with_vars,
        });
        let words: Vec<&str> = line.split_whitespace().collect();
        let value_at = match words.as_slice() {
            ["set", name, ..] if name.starts_with('$') && *name != "$mod" => Some(2),
            ["set_from_resource", name, _, _, ..] if name.starts_with('$') => Some(3),
            _ => None,
        };
        if let Some(at) = value_at {
            vars.insert(words[1].to_owned(), words[at..].join(" "));
            var_lines.push(line.to_owned());
        }
        if line.ends_with('{') {
            places.push(match words.first().copied() {
                Some("mode") => Place::Mode,
                Some("bar") => Place::Bar,
                _ => Place::BarColours,
            });
        }
    }
    out
}

/// `line` in a text of its own: the variables before it, the blocks it
/// is in around it, and one it opens closed. With the line's number.
fn alone(line: &Line) -> (String, usize) {
    let mut text: Vec<String> = line.vars.clone();
    let (open, close): (&[&str], &[&str]) = match line.place {
        Place::Top => (&[], &[]),
        Place::Mode => (&["mode \"corpus\" {"], &["}"]),
        Place::Bar => (&["bar {"], &["}"]),
        Place::BarColours => (&["bar {", "colors {"], &["}", "}"]),
    };
    text.extend(open.iter().map(|it| (*it).to_owned()));
    text.push(line.text.clone());
    let number = text.len();
    if line.text.ends_with('{') {
        text.push("}".to_owned());
    }
    text.extend(close.iter().map(|it| (*it).to_owned()));
    (text.join("\n"), number)
}

fn every_line() -> Vec<Line> {
    let mut all = lines(STOCK);
    all.extend(lines(GUIDE));
    all
}

#[test]
fn every_line_of_i3_s_is_one_the_table_has() {
    for line in every_line() {
        let hits = i3::classify(line.place, &line.with_vars);
        assert!(!hits.is_empty(), "not in the table: {}", line.text);
    }
}

#[test]
fn every_line_reads_as_the_table_says() {
    for line in every_line() {
        let hits = i3::classify(line.place, &line.with_vars);
        let (text, number) = alone(&line);
        let read = Config::parse(&text);
        let on_line = |config: &Config| -> Vec<String> {
            config
                .issues()
                .into_iter()
                .filter(|(at, _)| *at == number)
                .map(|(_, why)| why)
                .collect()
        };
        match i3::support(&hits) {
            Some(Support::Supported) => match read {
                Ok(config) => {
                    let issues = on_line(&config);
                    assert!(issues.is_empty(), "{}: {issues:?}", line.text);
                }
                Err(err) => panic!("{}: {err}", line.text),
            },
            Some(Support::Unused(why)) => match read {
                // A bar's colours are listed with their block.
                Ok(config) if line.place == Place::BarColours => {
                    assert!(on_line(&config).is_empty(), "{}", line.text);
                }
                Ok(config) => {
                    let issues = on_line(&config);
                    assert!(
                        config
                            .ignored
                            .iter()
                            .any(|(at, said)| *at == number && said.contains(why)),
                        "{}: listed {issues:?}",
                        line.text
                    );
                }
                Err(err) => panic!("{}: {err}", line.text),
            },
            Some(Support::Refused(why)) => match read {
                Err(err) => {
                    assert_eq!(err.line, number, "{}: {err}", line.text);
                    assert!(err.why.contains(why), "{}: {err}", line.text);
                }
                Ok(_) => panic!("{} reads, and the table refuses it", line.text),
            },
            None => panic!("not in the table: {}", line.text),
        }
    }
}

#[test]
fn i3_s_stock_config_loads_whole() {
    let config = Config::load(STOCK);
    assert!(config.skipped.is_empty(), "{:?}", config.skipped);
    let chord = "$mod+Return".parse().unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        config
            .binding(i3tui_core::config::DEFAULT_MODE, &chord)
            .map(ToString::to_string),
        Some("host exec i3-sensible-terminal".to_owned())
    );
    let resize = "Left".parse().unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        config.binding("resize", &resize).map(ToString::to_string),
        Some("resize shrink width".to_owned())
    );
    let number = "$mod+Shift+3".parse().unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        config
            .binding(i3tui_core::config::DEFAULT_MODE, &number)
            .map(ToString::to_string),
        Some("move container to workspace 3".to_owned())
    );
}

#[test]
fn every_entry_of_the_table_is_a_line_of_i3_s() {
    let mut seen_directives: Vec<(Place, Entry)> = Vec::new();
    let mut seen: Vec<Entry> = Vec::new();
    for line in every_line() {
        let words: Vec<&str> = line.with_vars.split_whitespace().collect();
        if let Some(entry) = i3::directive(line.place, &words) {
            seen_directives.push((line.place, *entry));
        }
        seen.extend(
            i3::classify(line.place, &line.with_vars)
                .into_iter()
                .copied(),
        );
    }
    for (place, entry) in i3::DIRECTIVES {
        assert!(
            seen_directives.contains(&(*place, *entry)),
            "no line is {place:?} {}",
            entry.pattern
        );
    }
    // i3tui's own, kept from i3's `workspace` catch-all.
    let own = ["workspace predicted|new|previous"];
    for entry in i3::COMMANDS.iter().chain(i3::KEYS) {
        assert!(
            own.contains(&entry.pattern) || seen.contains(entry),
            "no line is {}",
            entry.pattern
        );
    }
}

#[test]
fn a_supported_command_of_i3_s_reads_and_one_not_does_not() {
    for line in every_line() {
        let words: Vec<&str> = line.with_vars.split_whitespace().collect();
        let Some(("bindsym", rest)) = words.split_first().map(|(a, b)| (*a, b)) else {
            continue;
        };
        if line.place == Place::Bar {
            continue;
        }
        let command = rest
            .iter()
            .skip_while(|word| word.starts_with("--"))
            .skip(1)
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        let hits = i3::classify(line.place, &line.with_vars);
        let read = command.parse::<i3tui_core::command::Command>();
        match i3::support(&hits) {
            Some(Support::Supported) => assert!(read.is_ok(), "{command}: {read:?}"),
            _ if i3::key(
                rest.iter()
                    .find(|w| !w.starts_with("--"))
                    .copied()
                    .unwrap_or(""),
            )
            .is_some() => {}
            _ => {
                let err = read.err().map(|err| err.to_string());
                assert!(
                    err.as_deref().is_some_and(|err| err.contains("i3's")),
                    "{command}: {err:?}"
                );
            }
        }
    }
}
