//! i3's config lines and commands, each as i3tui takes it: supported,
//! read and not used (listed in [`crate::config::Config::ignored`] with
//! why), or refused with why.
//!
//! The config reader and the command parser look a line up here before
//! anything else reads it, so a line of i3's is used whole, or said not
//! to be, never taken half. A test reads i3's stock config and the lines
//! of its user's guide against these tables.
//!
//! A pattern is words, each matched in turn: a word as written, `a|b`
//! one of those, `*` any one word, a word ending in `*` any word starting
//! so (`client.*`), `<n>` a workspace's number (1 to 10, quoted or not),
//! `<n…>` a word starting with one (`"2: www"`). `...` last takes the
//! rest of the line, none too. The first entry that matches is the one.
//!
//! ```
//! use i3tui_core::i3::{self, Place, Support};
//!
//! let hits = i3::classify(Place::Top, "bindsym $mod+x floating enable");
//! assert!(matches!(i3::support(&hits), Some(Support::Unused(_))));
//! let hits = i3::classify(Place::Top, "bindsym $mod+f fullscreen toggle");
//! assert_eq!(i3::support(&hits), Some(Support::Supported));
//! ```

use crate::command::number_of_workspace;
use crate::lex;

/// What i3tui does with a line of i3's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// Read and used.
    Supported,
    /// Read and not used, for this reason: listed with it, the rest of
    /// the config read.
    Unused(&'static str),
    /// Not read, for this reason: an error, as a line that does not read.
    Refused(&'static str),
}

/// Where a config line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The top level.
    Top,
    /// A `mode NAME {` block.
    Mode,
    /// A `bar {` block.
    Bar,
    /// A bar's `colors {` block.
    BarColours,
}

/// One kind of line of i3's, by its pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The words it matches.
    pub pattern: &'static str,
    /// What i3tui does with it.
    pub support: Support,
}

const fn yes(pattern: &'static str) -> Entry {
    Entry {
        pattern,
        support: Support::Supported,
    }
}

const fn unused(pattern: &'static str, why: &'static str) -> Entry {
    Entry {
        pattern,
        support: Support::Unused(why),
    }
}

const fn refused(pattern: &'static str, why: &'static str) -> Entry {
    Entry {
        pattern,
        support: Support::Refused(why),
    }
}

const ONE_SCREEN: &str = "a terminal has one screen";
const LINES: &str = "a pane's lines are set with lines, focus_border and focus_lines";
const GAPS: &str = "panes share their lines, with no gap between";
const MOUSE: &str = "a pane is moved with the keys, or its top line dragged";
const WINDOWS: &str = "a pane is no X11 window for a rule to match";
const NO_MARKS: &str = "there are no marks: a pane is found by its number or its label";
const TITLE: &str = "a pane's title is its label: label NAME";
const SCRATCHPAD: &str = "there is no scratchpad";
const NUMBERED: &str = "a workspace here is its number, 1 to 10: workspace number N";
const I3BAR: &str = "i3bar's: the app sets the bar's text";
const BAR_COLOURS: &str = "i3bar's: the theme colours the bar";

/// The config's lines at the top level, a `mode` block, a `bar` block
/// and a bar's `colors` block.
pub const DIRECTIVES: &[(Place, Entry)] = &[
    // A terminal sends no Super or Hyper key.
    (
        Place::Top,
        unused(
            "set $mod Mod2|Mod3|Mod4|Mod5",
            "a terminal sends no Super key: $mod stays as it was",
        ),
    ),
    (Place::Top, yes("set * ...")),
    // With no X resources, the fallback is the value.
    (Place::Top, yes("set_from_resource * * * ...")),
    (
        Place::Top,
        refused(
            "set_from_resource ...",
            "a terminal has no X resources: give the fallback value",
        ),
    ),
    (Place::Top, yes("bindsym ...")),
    (Place::Mode, yes("bindsym ...")),
    (
        Place::Top,
        unused("bindcode ...", "a terminal sends no key codes"),
    ),
    (
        Place::Mode,
        unused("bindcode ...", "a terminal sends no key codes"),
    ),
    (Place::Top, yes("mode ...")),
    (Place::Top, yes("bar {")),
    (Place::Top, unused("font ...", "a terminal has one font")),
    (
        Place::Top,
        unused("exec|exec_always ...", "a config starts no program"),
    ),
    (
        Place::Top,
        unused("for_window|assign|no_focus ...", WINDOWS),
    ),
    (
        Place::Top,
        unused(
            "floating_modifier|tiling_drag|floating_minimum_size|floating_maximum_size ...",
            MOUSE,
        ),
    ),
    (
        Place::Top,
        unused(
            "focus_follows_mouse ...",
            "a pane takes the focus on a click",
        ),
    ),
    (
        Place::Top,
        unused("mouse_warping ...", "a terminal has no pointer to move"),
    ),
    (
        Place::Top,
        unused(
            "default_border|default_floating_border|new_window|new_float|hide_edge_borders|smart_borders ...",
            LINES,
        ),
    ),
    (Place::Top, unused("gaps|smart_gaps ...", GAPS)),
    (
        Place::Top,
        unused(
            "focus_on_window_activation|popup_during_fullscreen|force_display_urgency_hint ...",
            "no program's window asks for the focus here",
        ),
    ),
    (
        Place::Top,
        unused(
            "include ...",
            "include reads files only as a config file is read",
        ),
    ),
    (
        Place::Top,
        unused("ipc-socket|ipc_socket ...", "there is no i3 IPC here"),
    ),
    (
        Place::Top,
        unused("force_xinerama|disable_randr15 ...", ONE_SCREEN),
    ),
    (Place::Top, unused("show_marks ...", NO_MARKS)),
    (Place::Top, unused("title_align ...", TITLE)),
    (
        Place::Top,
        yes("default_orientation horizontal|vertical|auto"),
    ),
    (
        Place::Top,
        yes("workspace_layout default|stacking|stacked|tabbed"),
    ),
    (
        Place::Top,
        yes("focus_wrapping yes|no|on|off|workspace|force"),
    ),
    (Place::Top, yes("force_focus_wrapping yes|no|on|off")),
    (
        Place::Top,
        yes("workspace_auto_back_and_forth yes|no|on|off"),
    ),
    (Place::Top, unused("workspace * output ...", ONE_SCREEN)),
    (Place::Top, unused("workspace * gaps ...", GAPS)),
    (
        Place::Top,
        unused(
            "client.focused_inactive|client.focused_tab_title|client.urgent|client.placeholder ...",
            "a pane has no part it colours",
        ),
    ),
    (Place::Top, yes("client.* ...")),
    (Place::Bar, yes("position top|bottom")),
    (Place::Bar, unused("colors {", BAR_COLOURS)),
    (
        Place::Bar,
        unused(
            "status_command|i3bar_command|socket_path|tray_output|tray_padding|separator_symbol|workspace_buttons|workspace_min_width|strip_workspace_numbers|strip_workspace_name|binding_mode_indicator|hidden_state|modifier|mode|id|output|font|padding|height|verbose|bindsym ...",
            I3BAR,
        ),
    ),
    (
        Place::BarColours,
        unused(
            "background|statusline|separator|focused_background|focused_statusline|focused_separator|focused_workspace|active_workspace|inactive_workspace|urgent_workspace|binding_mode ...",
            BAR_COLOURS,
        ),
    ),
];

/// i3's commands, as a key binds them or the command line reads them.
/// i3tui's own forms that an entry of i3's would take are here too,
/// supported, before it.
pub const COMMANDS: &[Entry] = &[
    // Criteria pick X11 windows: `[class="Firefox"] focus`. The
    // commands after a `,` run on what they matched, so they're these too.
    unused("[* ...", WINDOWS),
    yes("exec * ..."),
    yes("nop ..."),
    yes("exit"),
    yes("kill"),
    // The pane's program is its window and its client both.
    yes("kill window|client"),
    yes("open"),
    yes("split h|v|horizontal|vertical"),
    unused(
        "split t|toggle",
        "split h or split v names the way the next pane opens",
    ),
    yes("layout default|splith|splitv|stacked|stacking|tabbed"),
    yes("layout toggle split"),
    unused(
        "layout toggle ...",
        "layout toggle split turns a split; layout NAME sets any other",
    ),
    unused("focus output ...", ONE_SCREEN),
    yes("focus left|right|up|down|parent|child|floating|tiling|mode_toggle|next|prev"),
    yes("focus next|prev sibling"),
    // `move`'s words that say nothing are taken off first ([`plain`]).
    unused("move scratchpad", SCRATCHPAD),
    unused("scratchpad ...", SCRATCHPAD),
    unused(
        "move --no-auto-back-and-forth ...",
        "workspace_auto_back_and_forth says for every workspace key",
    ),
    yes("move workspace <n>"),
    yes("move workspace number <n…> ..."),
    unused(
        "move workspace back_and_forth|next|prev|next_on_output|prev_on_output|current",
        "a pane is sent to a workspace by its number: move container to workspace N",
    ),
    unused("move workspace to output ...", ONE_SCREEN),
    refused("move workspace ...", NUMBERED),
    unused("move output ...", ONE_SCREEN),
    unused("move mark ...", NO_MARKS),
    unused(
        "move position|absolute ...",
        "a floating pane is moved with the keys or the mouse, not to a place",
    ),
    yes("move left|right|up|down"),
    yes("move left|right|up|down * px|ppt"),
    unused(
        "swap ...",
        "panes swap places by moving: move left, right, up, down",
    ),
    unused(
        "sticky ...",
        "a floating pane is its workspace's, as a tiled one is",
    ),
    yes("workspace <n>"),
    yes("workspace number <n…> ..."),
    yes("workspace back_and_forth|next|prev|next_on_output|prev_on_output"),
    // i3tui's own.
    yes("workspace predicted|new|previous"),
    unused(
        "workspace --no-auto-back-and-forth ...",
        "workspace_auto_back_and_forth says for every workspace key",
    ),
    refused("workspace ...", NUMBERED),
    yes("rename workspace to * ..."),
    unused(
        "rename workspace ...",
        "rename workspace to NAME names the one showing; a workspace line names any",
    ),
    yes("resize grow|shrink width|height|left|right|up|down ..."),
    unused(
        "resize set ...",
        "a pane is sized by growing or shrinking it: resize grow width",
    ),
    yes("floating toggle"),
    unused(
        "floating enable|disable",
        "floating toggle floats a pane or tiles it again; nothing keeps which to set",
    ),
    yes("fullscreen"),
    // `global` is across screens, and a terminal has one.
    yes("fullscreen toggle"),
    yes("fullscreen toggle global"),
    yes("fullscreen global"),
    unused(
        "fullscreen enable|disable ...",
        "fullscreen toggle puts a pane over the screen or back; nothing keeps which to set",
    ),
    yes("mode * ..."),
    unused("reload", "the app reads its config again itself"),
    unused("restart", "the app is started again by you"),
    unused("mark|unmark ...", NO_MARKS),
    unused("title_format|title_window_icon ...", TITLE),
    unused("border ...", LINES),
    unused("gaps ...", GAPS),
    unused(
        "bar ...",
        "the bar is the app's own, placed by its config block",
    ),
    unused("shmlog|debuglog ...", "i3's own logs"),
    unused("append_layout ...", "i3's layout files are not read"),
];

/// How i3 chains commands on a line. Each command of a chain is looked
/// up in [`COMMANDS`] too, and a line is used only when all of them are.
pub const CHAINS: &[Entry] = &[
    // A criteria block before `a` is `a`'s alone.
    yes("a; b"),
    // `b` runs on what the criteria before `a` matched.
    yes("a, b"),
];

/// Keys a binding names that no terminal sends, matched by any part of
/// the key as written (`Mod4+Return`, `XF86AudioMute`).
pub const KEYS: &[Entry] = &[
    unused("XF86*", "a terminal sends no media keys"),
    unused("button*", "a mouse button is not bound here"),
    unused(
        "Mod2|Mod3|Mod4|Mod5",
        "a terminal sends no Super key: bind it with $mod",
    ),
];

/// The flags of i3's `bindsym` before its key: a terminal sends no key's
/// release, so `--release` binds the press; `--whole-window`, `--border`
/// and `--exclude-titlebar` say where a mouse button is pressed, which a
/// key has not; `--to-code` picks a keyboard layout, the terminal's.
pub const BINDSYM_FLAGS: &[&str] = &[
    "--release",
    "--whole-window",
    "--border",
    "--exclude-titlebar",
    "--to-code",
];

/// Whether `word` matches pattern word `pattern`.
fn word_matches(pattern: &str, word: &str) -> bool {
    pattern.split('|').any(|alt| match alt {
        "*" => true,
        "<n>" => number_of_workspace(lex::unquoted(word)).is_some(),
        "<n…>" => {
            let name = lex::unquoted(word);
            let digits = name
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(name.len());
            number_of_workspace(&name[..digits]).is_some()
        }
        _ => match alt.strip_suffix('*') {
            Some(start) if !start.is_empty() => word.starts_with(start),
            _ => alt == word,
        },
    })
}

/// Whether `words` match `pattern`.
fn matches(pattern: &str, words: &[&str]) -> bool {
    let mut words = words.iter();
    for part in pattern.split(' ') {
        if part == "..." {
            return true;
        }
        match words.next() {
            Some(word) if word_matches(part, word) => {}
            _ => return false,
        }
    }
    words.next().is_none()
}

/// Whether a config line naming something with a name that starts with
/// `word`, the name written bare, reads as one of i3's lines instead:
/// `workspace 2 output HDMI` puts a workspace on a monitor, it names
/// none. Any word a pattern has right after a `*`.
pub(crate) fn read_after_a_name(word: &str) -> bool {
    DIRECTIVES.iter().any(|(_, entry)| {
        let parts: Vec<&str> = entry.pattern.split(' ').collect();
        parts.windows(2).any(|pair| {
            pair[0] == "*" && !matches!(pair[1], "*" | "...") && word_matches(pair[1], word)
        })
    })
}

/// The entry config line `words` at `place` is, if it is one of i3's.
#[must_use]
pub fn directive(place: Place, words: &[&str]) -> Option<&'static Entry> {
    DIRECTIVES
        .iter()
        .find(|(at, entry)| *at == place && matches(entry.pattern, words))
        .map(|(_, entry)| entry)
}

/// The entry command `words` is, if it is one of i3's.
#[must_use]
pub fn command(words: &[&str]) -> Option<&'static Entry> {
    let words = plain(words);
    COMMANDS.iter().find(|entry| matches(entry.pattern, &words))
}

/// `words` with `move`'s words that say nothing taken off: i3 skips
/// `window`, `container` and `to` after `move`, as many and in any order
/// (`move window to workspace 3`, `move to workspace 3`, `move workspace
/// 3`). A `--no-auto-back-and-forth` among them is kept, first. The one
/// form the table and the command parser match.
pub(crate) fn plain<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let ["move", rest @ ..] = words else {
        return words.to_vec();
    };
    let noise = rest
        .iter()
        .take_while(|word| {
            matches!(
                **word,
                "window" | "container" | "to" | "--no-auto-back-and-forth"
            )
        })
        .count();
    let mut out = vec!["move"];
    if rest[..noise].contains(&"--no-auto-back-and-forth") {
        out.push("--no-auto-back-and-forth");
    }
    out.extend_from_slice(&rest[noise..]);
    out
}

/// The entry key `key` is, by the first of its parts that no terminal
/// sends, with that part: none when a terminal sends it.
#[must_use]
pub fn key(key: &str) -> Option<(&str, &'static Entry)> {
    key.split('+').find_map(|part| {
        let entry = KEYS
            .iter()
            .find(|entry| word_matches(entry.pattern, part))?;
        Some((part, entry))
    })
}

/// `bindsym`'s words after it, its flags taken off: the key and the
/// command's words.
pub(crate) fn bindsym<'a, 'b>(words: &'b [&'a str]) -> Option<(&'a str, &'b [&'a str])> {
    let mut words = words;
    while let [flag, rest @ ..] = words
        && BINDSYM_FLAGS.contains(flag)
    {
        words = rest;
    }
    let (key, command) = words.split_first()?;
    Some((*key, command))
}

/// Each command of chain `text` (as [`crate::command::parts`] cuts it)
/// with the entry [`command`] looks it up by. A part after a `,` runs on
/// what the criteria before it matched, as i3 runs it, so it's looked up
/// with them: `[class="x"] kill, focus left` is two commands for X11
/// windows. A `;` drops them.
pub(crate) fn chain(text: &str) -> Vec<(&str, Option<&'static Entry>)> {
    let mut criteria = false;
    crate::command::links(text)
        .into_iter()
        .map(|(joint, part)| {
            if joint == lex::Joint::Semicolon {
                criteria = false;
            }
            let mut words = lex::words(part);
            if part.starts_with('[') {
                criteria = true;
            } else if criteria {
                words.insert(0, "[");
            }
            (part, self::command(&words))
        })
        .collect()
}

/// What of a binding of `key` to `command` (the text) i3tui does not
/// use: the key's entry, or the first part of the command's whose entry
/// is not supported, with that part as written.
pub(crate) fn binding(key: &str, command: &str) -> Option<(String, &'static Entry)> {
    if let Some((part, entry)) = self::key(key) {
        return Some((part.to_owned(), entry));
    }
    chain(command).into_iter().find_map(|(part, entry)| {
        let entry = entry?;
        (entry.support != Support::Supported).then(|| (part.to_owned(), entry))
    })
}

/// The entries config line `line` (its variables put in) at `place`
/// hits: its own, then for a `bindsym` its key's, or each part of its
/// command's. None when it, or a part of its command, is none of i3's.
#[must_use]
pub fn classify(place: Place, line: &str) -> Vec<&'static Entry> {
    let words = lex::words(line);
    let Some(entry) = directive(place, &words) else {
        return Vec::new();
    };
    let mut hits = vec![entry];
    if words.first() == Some(&"bindsym") && entry.support == Support::Supported {
        let Some((key, command)) = bindsym(&words[1..]) else {
            return Vec::new();
        };
        if let Some((_, entry)) = self::key(key) {
            hits.push(entry);
            return hits;
        }
        for (_, entry) in chain(&lex::span(line, command)) {
            match entry {
                Some(entry) => hits.push(entry),
                None => return Vec::new(),
            }
        }
    }
    hits
}

/// What i3tui does with a line that hits `entries` ([`classify`]): the
/// first that is not supported says, else it is supported. None for none.
#[must_use]
pub fn support(entries: &[&Entry]) -> Option<Support> {
    let first = entries.first()?;
    Some(
        entries
            .iter()
            .map(|entry| entry.support)
            .find(|support| *support != Support::Supported)
            .unwrap_or(first.support),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_matches_its_words_and_no_more() {
        assert!(matches("floating toggle", &["floating", "toggle"]));
        assert!(!matches("floating toggle", &["floating", "toggle", "x"]));
        assert!(matches("layout toggle ...", &["layout", "toggle"]));
        assert!(matches("workspace <n>", &["workspace", "\"10\""]));
        assert!(!matches("workspace <n>", &["workspace", "11"]));
        assert!(matches(
            "workspace number <n…> ...",
            &["workspace", "number", "\"2: www\""]
        ));
        assert!(matches("client.* ...", &["client.focused", "#000000"]));
        assert!(matches("[* ...", &["[class=\"x\"]", "kill"]));
    }

    #[test]
    fn a_comma_keeps_the_criteria_before_it_and_a_semicolon_drops_them() {
        let entries = |text: &str| -> Vec<_> {
            chain(text)
                .into_iter()
                .map(|(_, entry)| entry.map(|entry| entry.support))
                .collect()
        };
        let windows = Some(Support::Unused(WINDOWS));
        let yes = Some(Support::Supported);
        assert_eq!(
            entries(r#"[class="x"] kill, focus left"#),
            [windows, windows]
        );
        assert_eq!(entries(r#"[class="x"] kill; focus left"#), [windows, yes]);
        assert_eq!(
            entries(r#"[class="x"] kill, focus left; open, kill"#),
            [windows, windows, yes, yes]
        );
        // A bound chain is used when each command of it is.
        let line = "bindsym $mod+x exec a, focus left";
        assert_eq!(support(&classify(Place::Top, line)), yes);
        let line = "bindsym $mod+x focus left, floating enable";
        assert!(matches!(
            support(&classify(Place::Top, line)),
            Some(Support::Unused(_))
        ));
    }

    /// Each line `pattern` matches, its open words given values i3 takes.
    fn lines_of(pattern: &str) -> Vec<String> {
        let mut lines = vec![String::new()];
        for part in pattern.split(' ') {
            let options: Vec<String> = match part {
                "..." => ["", "3", "10 px or 10 ppt"].map(str::to_owned).to_vec(),
                "*" => vec!["3".to_owned()],
                "<n>" => ["3", "\"10\""].map(str::to_owned).to_vec(),
                "<n…>" => ["2", "\"2: www\""].map(str::to_owned).to_vec(),
                _ => part
                    .split('|')
                    .map(|alt| {
                        alt.strip_suffix('*')
                            .map_or(alt.to_owned(), |s| format!("{s}x"))
                    })
                    .collect(),
            };
            lines = lines
                .iter()
                .flat_map(|line| options.iter().map(move |o| format!("{line} {o}")))
                .collect();
        }
        lines
            .into_iter()
            .map(|line| line.trim().to_owned())
            .collect()
    }

    #[test]
    fn a_command_the_table_supports_reads_and_one_it_does_not_is_refused() {
        let mut wrong = Vec::new();
        for entry in COMMANDS {
            for line in lines_of(entry.pattern) {
                // A line an entry before this one takes is that one's.
                let Some(hit) = command(&lex::words(&line)) else {
                    continue;
                };
                let reads = line.parse::<crate::command::Command>().is_ok();
                if reads != (hit.support == Support::Supported) {
                    wrong.push(format!("{line} ({}): reads {reads}", hit.pattern));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn i3tui_s_own_commands_are_taken_by_no_entry_of_i3_s_that_refuses_them() {
        for text in [
            "workspace predicted",
            "workspace new",
            "workspace previous",
            "fullscreen global",
            "move container left",
            "layout cards",
            "layout tabbed bottom",
            "move container to workspace 3",
            "mode --once open",
        ] {
            let entry = command(&lex::words(text));
            assert!(
                entry.is_none_or(|entry| entry.support == Support::Supported),
                "{text}: {entry:?}"
            );
        }
    }
}
