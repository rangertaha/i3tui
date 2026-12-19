//! The book's reference pages that the code already holds the lists of:
//! the commands ([`Command`](crate::command::Command)'s variants, as
//! their docs say them), the settings ([`Config::settings`]) and i3's
//! lines ([`crate::i3`]'s tables). Made by
//! the tests, never by the program: each test fails while its page is
//! out of date, and writes it with `BLESS=1`
//! (`BLESS=1 cargo test -p i3tui-core reference`).

use std::fmt::Write as _;
use std::path::PathBuf;

use crate::config::Config;

/// The book's page `name` (under `docs/reference/`).
fn page(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../docs/reference/{name}"))
}

/// Page `name` checked against `made`, or written with `BLESS=1`.
fn check(name: &str, made: &str) {
    let path = page(name);
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, made).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        return;
    }
    let held = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        held == made,
        "docs/reference/{name} is out of date: BLESS=1 cargo test -p i3tui-core reference"
    );
}

/// A table cell: `|` kept out of the table, lines joined.
fn cell(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}

/// `text` with a capital first letter.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The settings page.
fn settings() -> String {
    let mut out = String::from(
        "# Settings\n\n\
         Each setting is a line of the config (`statusbars focused`), and\n\
         `:set NAME VALUE` changes it while you work (`:set` alone lists them\n\
         with their values now). How the config is read is in\n\
         [the config file](../customize/config.md).\n\n\
         <!-- Made from the code (Config::settings): BLESS=1 cargo test -p i3tui-core reference -->\n\n\
         | setting | does | values | default |\n|---|---|---|---|\n",
    );
    for setting in Config::default().settings() {
        let values = if setting.choices.is_empty() {
            "see what it does".to_owned()
        } else {
            setting
                .choices
                .iter()
                .map(|choice| format!("`{choice}`"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        // A default that is the system's is said so, the same on every
        // system the page is made on.
        let default = match setting.name {
            "os" => "the system the app runs on".to_owned(),
            "glyphs" => "`unicode`; `basic` on `win`".to_owned(),
            _ => format!("`{}`", cell(&setting.value)),
        };
        let _ = writeln!(
            out,
            "| `{}` | {} | {values} | {default} |",
            setting.name,
            capital(&cell(setting.about)),
        );
    }
    out.push_str("\n**Next:** [commands](commands.md), or the [keys](../customize/keys.md).\n");
    out
}

/// Each variant's doc comment of `enum Command` in `source`, joined.
fn command_docs(source: &str) -> Vec<String> {
    let body = source
        .split_once("pub enum Command {")
        .and_then(|(_, rest)| rest.split_once("\n}\n"))
        .map(|(body, _)| body)
        .unwrap_or_default();
    let mut docs = Vec::new();
    let mut doc = String::new();
    for line in body.lines() {
        let line = line.trim();
        if let Some(text) = line.strip_prefix("///") {
            doc.push(' ');
            doc.push_str(text.trim());
        } else if !doc.is_empty() && !line.starts_with("#[") {
            docs.push(doc.trim().to_owned());
            doc.clear();
        }
    }
    docs
}

/// A variant's doc as a row: the forms before the first `: `, what it
/// does after.
fn command_row(doc: &str) -> Option<(String, String)> {
    if !doc.starts_with('`') {
        return None;
    }
    let (forms, does) = doc.split_once(": ").unwrap_or((doc, ""));
    let forms = forms.trim_end_matches('.');
    Some((cell(forms), capital(&cell(does))))
}

/// The commands page.
fn commands() -> String {
    let mut out = String::from(
        "# Commands\n\n\
         Every command of i3tui's own: typed after `:` on the command line,\n\
         bound to a key (`bindsym $mod+f fullscreen toggle`), chained with\n\
         `;` or `,`, or sent from outside through the host. Scripts and extensions add\n\
         their own, listed by `:` and Tab. How the command line works is in\n\
         [the overlays page](../layout/tiling-overlays.md#command-line).\n\n\
         <!-- Made from the code (enum Command's docs): BLESS=1 cargo test -p i3tui-core reference -->\n\n\
         | command | does |\n|---|---|\n",
    );
    for (forms, does) in command_docs(include_str!("command.rs"))
        .iter()
        .filter_map(|doc| command_row(doc))
    {
        let _ = writeln!(out, "| {forms} | {does} |");
    }
    out.push_str(
        "\nVim's names work too, as their vim command does: `:q`, `:qa`, `:sp`,\n\
         `:vs`, `:tabnew`, `:tabnext`, `:bn`, `:Ex` and the rest.\n\n\
         **Next:** [settings](settings.md), or the [keys](../customize/keys.md).\n",
    );
    out
}

/// What a page's row says of a line of i3's at more than its pattern:
/// an example after the pattern, by pattern.
const I3_EXAMPLES: &[(&str, &str)] = &[
    ("[* ...", "`[class=\"Firefox\"] focus`"),
    ("set_from_resource ...", "with no fallback"),
    (
        "layout toggle ...",
        "`layout toggle all`, `layout toggle tabbed split`",
    ),
    ("move workspace <n>", "`move container to workspace 3`"),
    ("move workspace ...", "a name"),
    ("move left|right|up|down", "`move container left`"),
    ("move left|right|up|down * px|ppt", "`move left 20 px`"),
    (
        "workspace number <n…> ...",
        "`workspace number \"2: www\"` is 2",
    ),
    ("workspace ...", "a name"),
    ("rename workspace ...", "any other"),
    ("a; b", "`layout tabbed; mode \"default\"`"),
    ("a, b", "`exec a, focus left`"),
    ("XF86*", "`XF86AudioMute`"),
    ("button*", "`button3`"),
];

/// What a supported line of i3's does beyond what it says, by pattern.
const I3_NOTES: &[(&str, &str)] = &[
    ("set * ...", "`set $mod Mod1` (or `Alt`) makes `$mod` Alt"),
    ("set_from_resource * * * ...", "the fallback is the value"),
    ("bindsym ...", "if its key and each command of it are"),
    ("mode ...", "`mode --pango_markup \"NAME\" {` too"),
    ("exec * ...", "the line runs through the host"),
    ("nop ...", "a comment after it too"),
    (
        "kill window|client",
        "as `kill`: a pane's program is its window and its client both",
    ),
    (
        "move left|right|up|down * px|ppt",
        "the step is i3tui's own",
    ),
    (
        "workspace back_and_forth|next|prev|next_on_output|prev_on_output",
        "`next_on_output` is `next` and `prev_on_output` is `prev`",
    ),
    ("workspace predicted|new|previous", "i3tui's own"),
    (
        "resize grow|shrink width|height|left|right|up|down ...",
        "i3's amounts are read and the step is i3tui's own",
    ),
    (
        "fullscreen toggle global",
        "`global` is across screens, and a terminal has one",
    ),
    ("fullscreen global", "as `fullscreen toggle`"),
    ("a; b", "a criteria block before `a` is `a`'s alone"),
    (
        "a, b",
        "`b` runs on what the criteria before `a` matched, so `[class=\"x\"] kill, focus left` is not used",
    ),
];

/// Why each of `bindsym`'s flags is read and dropped.
const I3_FLAGS: &[(&str, &str)] = &[
    (
        "--release",
        "binds the press: a terminal sends no key releases",
    ),
    (
        "--whole-window",
        "says where a mouse button is pressed, which a key isn't",
    ),
    (
        "--border",
        "says where a mouse button is pressed, which a key isn't",
    ),
    (
        "--exclude-titlebar",
        "says where a mouse button is pressed, which a key isn't",
    ),
    (
        "--to-code",
        "picks a keyboard layout, and the terminal's is the one used",
    ),
];

fn lookup<'a>(table: &[(&str, &'a str)], pattern: &str) -> Option<&'a str> {
    table
        .iter()
        .find(|(at, _)| *at == pattern)
        .map(|(_, text)| *text)
}

/// A pattern of i3's as the page shows it: `<n>` as `N`, criteria as
/// `[CRITERIA]`, and one word of choices before `...` as a list of them.
fn i3_pattern(pattern: &str) -> String {
    let shown = pattern
        .replace("<n…>", "N…")
        .replace("<n>", "N")
        .replace("[* ...", "[CRITERIA] ...");
    let listed = match shown.split(' ').collect::<Vec<_>>().as_slice() {
        [words, "..."] | [words] if words.contains('|') && !words.contains('*') => Some(
            words
                .split('|')
                .map(|word| format!("`{word}`"))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        _ => None,
    };
    let mut out = listed.unwrap_or_else(|| format!("`{}`", cell(&shown)));
    if let Some(example) = lookup(I3_EXAMPLES, pattern) {
        let _ = write!(out, " ({})", cell(example));
    }
    out
}

/// What i3tui does with a line, as the page says it: the table's reason
/// as it is.
fn i3_support(pattern: &str, support: crate::i3::Support) -> String {
    use crate::i3::Support;
    match support {
        Support::Supported => match lookup(I3_NOTES, pattern) {
            Some(note) => format!("supported, {}", cell(note)),
            None => "supported".to_owned(),
        },
        Support::Unused(why) => format!("not used: {}", cell(why)),
        Support::Refused(why) => format!("refused: {}", cell(why)),
    }
}

/// A row of `out`'s table for each of `entries`: its pattern and what
/// i3tui does with it.
fn i3_rows(out: &mut String, entries: &[crate::i3::Entry]) {
    for entry in entries {
        let _ = writeln!(
            out,
            "| {} | {} |",
            i3_pattern(entry.pattern),
            i3_support(entry.pattern, entry.support)
        );
    }
}

/// The i3 lines page.
fn i3() -> String {
    use crate::i3::{self, Place};
    let mut out = String::from(
        "# i3 lines\n\n\
         An i3 config loads as it is. Every line and command of i3's is in one\n\
         table in the code (`i3tui_core::i3`), and each is one of three things:\n\n\
         - supported: read and used\n\
         - not used: read, left out, and listed in `:config issues` with the reason\n  \
         below, the rest of the config read\n\
         - refused: an error, as a line that does not read, with the reason below\n\n\
         A `bindsym` line is looked up by its key and by each command it runs\n\
         (`a; b` and `a, b` are two), so `bindsym $mod+x floating enable` is\n\
         listed as not used. A command typed on the command line is looked up\n\
         the same way. A line is used whole or not at all, never half.\n\n\
         In the patterns, `a|b` is one of those words, `*` any one word,\n\
         `client.*` a word starting so, `N` a workspace's number (1 to 10,\n\
         quoted or not), `N…` a word starting with one (`\"2: www\"`), and `...`\n\
         the rest of the line. The first row that matches is the one.\n\n\
         <!-- Made from the code (i3's tables): BLESS=1 cargo test -p i3tui-core reference -->\n\n\
         ## Config lines\n\n\
         | line | where | what i3tui does |\n|---|---|---|\n",
    );
    let place = |place: &Place| match place {
        Place::Top => "top",
        Place::Mode => "mode",
        Place::Bar => "bar",
        Place::BarColours => "bar's `colors`",
    };
    // A line read alike in more than one place is one row.
    let mut rows: Vec<(&crate::i3::Entry, Vec<&str>)> = Vec::new();
    for (at, entry) in i3::DIRECTIVES {
        match rows.iter_mut().find(|(seen, _)| *seen == entry) {
            Some((_, places)) => places.push(place(at)),
            None => rows.push((entry, vec![place(at)])),
        }
    }
    for (entry, places) in rows {
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            i3_pattern(entry.pattern),
            places.join(", "),
            i3_support(entry.pattern, entry.support)
        );
    }
    out.push_str(
        "\nA line i3 doesn't have, like `theme` or `statusbars`, is one of i3tui's\n\
         own, see [settings](settings.md) and [the config file](../customize/config.md).\n\n\
         ## Commands\n\n\
         These are the commands a `bindsym` runs or the command line reads. A\n\
         few of i3tui's own forms are listed where an i3 row would otherwise\n\
         take them. i3 skips `window`, `container` and `to` after `move`, as\n\
         many as there are and in any order, and so does this table:\n\
         `move container left` is `move left`, and `move window to workspace 3`\n\
         is `move workspace 3`.\n\n\
         | command | what i3tui does |\n|---|---|\n",
    );
    i3_rows(&mut out, i3::COMMANDS);
    out.push_str(
        "\ni3tui's own commands are in [commands](commands.md).\n\n\
         ## Chains\n\n\
         One line can run more than one command. A `;` or `,` inside double\n\
         quotes is the command's own, and a name with one in it is written\n\
         quoted.\n\n\
         | chain | what i3tui does |\n|---|---|\n",
    );
    i3_rows(&mut out, i3::CHAINS);
    out.push_str(
        "\n## Keys\n\n\
         A `bindsym` whose key has one of these parts is not used:\n\n\
         | key | why |\n|---|---|\n",
    );
    for entry in i3::KEYS {
        let why = match entry.support {
            crate::i3::Support::Unused(why) | crate::i3::Support::Refused(why) => why,
            crate::i3::Support::Supported => "",
        };
        let _ = writeln!(out, "| {} | {} |", i3_pattern(entry.pattern), cell(why));
    }
    out.push_str(
        "\n`bindsym`'s flags before the key are read and dropped:\n\n\
         | flag | why |\n|---|---|\n",
    );
    for flag in i3::BINDSYM_FLAGS {
        let why = lookup(I3_FLAGS, flag).unwrap_or_default();
        let _ = writeln!(out, "| `{flag}` | {why} |");
    }
    out.push_str(
        "\n**Next:** [commands](commands.md), or [the config file](../customize/config.md).\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reference_settings_page_is_the_code_s() {
        check("settings.md", &settings());
    }

    #[test]
    fn the_reference_i3_page_is_the_code_s() {
        check("i3.md", &i3());
        // Every word said of a line is said of one the table has, and every
        // flag has its reason.
        let entries: Vec<&crate::i3::Entry> = crate::i3::DIRECTIVES
            .iter()
            .map(|(_, entry)| entry)
            .chain(crate::i3::COMMANDS)
            .chain(crate::i3::CHAINS)
            .chain(crate::i3::KEYS)
            .collect();
        let entry = |pattern: &str| entries.iter().find(|entry| entry.pattern == pattern);
        for (pattern, _) in I3_EXAMPLES {
            assert!(entry(pattern).is_some(), "no entry {pattern}");
        }
        for (pattern, _) in I3_NOTES {
            assert!(
                entry(pattern).is_some_and(|entry| entry.support == crate::i3::Support::Supported),
                "no supported entry {pattern}"
            );
        }
        for flag in crate::i3::BINDSYM_FLAGS {
            assert!(lookup(I3_FLAGS, flag).is_some(), "no reason for {flag}");
        }
        assert_eq!(I3_FLAGS.len(), crate::i3::BINDSYM_FLAGS.len());
    }

    #[test]
    fn the_reference_commands_page_is_the_code_s() {
        let made = commands();
        check("commands.md", &made);
        // Every command word of i3tui's is on it, or is vim's name for one.
        let missing: Vec<&str> = crate::command::WORDS
            .iter()
            .copied()
            .filter(|word| {
                let vim = word.len() <= 3
                    || word.starts_with("tab")
                    || word.starts_with('b')
                    || word.starts_with(|c: char| c.is_uppercase())
                    || [
                        "quit", "quitall", "qall", "qall!", "close", "vsplit", "vnew", "terminal",
                    ]
                    .contains(word);
                let said = ["`", "[", "|"]
                    .iter()
                    .any(|before| made.contains(&format!("{before}{word}")));
                !vim && !said
            })
            .collect();
        assert!(
            missing.is_empty(),
            "commands no doc comment on enum Command says: {missing:?}"
        );
    }
}
