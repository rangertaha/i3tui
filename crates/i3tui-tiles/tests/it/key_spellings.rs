//! One key, however it is written and however a terminal reports it,
//! fires the same binding on every path that binds a key: `bindsym` in
//! a mode, a sequence's first key, the leader, `map`, `:bind` and a
//! kind of pane's block. Each written form is bound on each path, and
//! each reported form pressed.
//!
//! Every spelling goes through `Chord::normal` on both sides. A path
//! that read keys its own way would fail here for some pair, as Shift
//! with a digit once did on four paths in turn.

use i3tui_tiles::{Event, Manager};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::support::{keys_of, manager_with, press};

const NONE: KeyModifiers = KeyModifiers::NONE;
const SHIFT: KeyModifiers = KeyModifiers::SHIFT;
const ALT: KeyModifiers = KeyModifiers::ALT;
const CTRL: KeyModifiers = KeyModifiers::CONTROL;

/// A path a key is bound on.
#[derive(Debug, Clone, Copy)]
enum Path {
    /// `bindsym` in a mode of its own (`mode "x" { … }`), or in COMMAND
    /// for a `$mod` key.
    Bindsym,
    /// The first key of a sequence, `q` after it.
    Sequence,
    /// A leader key, after Space.
    Leader,
    /// `map probe.normal`, the pane's component's own key.
    Map,
    /// `:bind`, the focused pane's own key.
    Bind,
    /// `pane "table" { bindsym … }`, its kind's key.
    PanePart,
}

/// One key: the config it needs, how it is written, how terminals report
/// it, and the paths it binds on.
struct Spelling {
    name: &'static str,
    config: &'static str,
    /// Pressed before each reported form: the prefix where `$mod` is one.
    prefix: Option<(KeyCode, KeyModifiers)>,
    written: &'static [&'static str],
    reported: &'static [(KeyCode, KeyModifiers)],
    paths: &'static [Path],
}

const PLAIN: &[Path] = &[
    Path::Bindsym,
    Path::Sequence,
    Path::Leader,
    Path::Map,
    Path::Bind,
    Path::PanePart,
];
const MODDED: &[Path] = &[Path::Bindsym, Path::Sequence, Path::Bind, Path::PanePart];

const SPELLINGS: &[Spelling] = &[
    Spelling {
        name: "Shift with a digit",
        config: "",
        prefix: None,
        written: &["Shift+1", "!", "exclam"],
        reported: &[
            (KeyCode::Char('1'), SHIFT),
            (KeyCode::Char('!'), NONE),
            (KeyCode::Char('!'), SHIFT),
        ],
        paths: PLAIN,
    },
    Spelling {
        name: "Shift with a sign",
        config: "",
        prefix: None,
        written: &["Shift+semicolon", ":", "colon"],
        reported: &[
            (KeyCode::Char(';'), SHIFT),
            (KeyCode::Char(':'), NONE),
            (KeyCode::Char(':'), SHIFT),
        ],
        paths: PLAIN,
    },
    Spelling {
        name: "the keypad's plus",
        config: "",
        prefix: None,
        written: &["KP_Add", "plus", "Shift+equal"],
        reported: &[
            (KeyCode::Char('+'), NONE),
            (KeyCode::Char('+'), SHIFT),
            (KeyCode::Char('='), SHIFT),
        ],
        paths: PLAIN,
    },
    Spelling {
        name: "Return and Ctrl+m",
        config: "",
        prefix: None,
        written: &["Return", "KP_Enter"],
        reported: &[(KeyCode::Enter, NONE), (KeyCode::Char('m'), CTRL)],
        paths: PLAIN,
    },
    Spelling {
        name: "an upper-case letter",
        config: "",
        prefix: None,
        written: &["W", "Shift+w", "Shift+W"],
        reported: &[
            (KeyCode::Char('W'), NONE),
            (KeyCode::Char('W'), SHIFT),
            (KeyCode::Char('w'), SHIFT),
        ],
        paths: PLAIN,
    },
    Spelling {
        name: "$mod+Shift+1 with $mod as Alt",
        config: "",
        prefix: None,
        written: &[
            "$mod+Shift+1",
            "Mod1+Shift+1",
            "Alt+Shift+1",
            "Mod1+exclam",
            "Alt+!",
        ],
        reported: &[
            (KeyCode::Char('1'), ALT.union(SHIFT)),
            (KeyCode::Char('!'), ALT),
            (KeyCode::Char('!'), ALT.union(SHIFT)),
        ],
        paths: MODDED,
    },
    Spelling {
        name: "$mod+Shift+1 with a prefix $mod",
        config: "set $mod Ctrl+a\n",
        prefix: Some((KeyCode::Char('a'), CTRL)),
        written: &["$mod+Shift+1"],
        reported: &[
            (KeyCode::Char('1'), SHIFT),
            (KeyCode::Char('!'), NONE),
            (KeyCode::Char('!'), SHIFT),
        ],
        paths: MODDED,
    },
    Spelling {
        name: "Alt+Shift+1 with a prefix $mod",
        config: "set $mod Ctrl+a\n",
        prefix: None,
        written: &["Alt+Shift+1", "Alt+exclam", "Mod1+!"],
        reported: &[
            (KeyCode::Char('1'), ALT.union(SHIFT)),
            (KeyCode::Char('!'), ALT),
            (KeyCode::Char('!'), ALT.union(SHIFT)),
        ],
        paths: MODDED,
    },
    Spelling {
        name: "$mod with a shifted sign",
        config: "",
        prefix: None,
        written: &["$mod+Shift+semicolon", "$mod+colon", "Alt+colon"],
        reported: &[
            (KeyCode::Char(';'), ALT.union(SHIFT)),
            (KeyCode::Char(':'), ALT),
            (KeyCode::Char(':'), ALT.union(SHIFT)),
        ],
        paths: MODDED,
    },
];

/// The config line(s) that bind `written` on `path` to `workspace 3`
/// (the probe's `key:Z` for `map`), with its first spelling taken from
/// COMMAND where COMMAND has it, so the pane's component sees it.
fn config_for(path: Path, written: &str, first: &str) -> String {
    match path {
        Path::Bindsym if written.contains("$mod") || written.contains("Alt") => {
            format!("bindsym {written} workspace 3\n")
        }
        Path::Bindsym => format!("mode \"x\" {{\n    bindsym {written} workspace 3\n}}\n"),
        Path::Sequence if written.contains("$mod") || written.contains("Alt") => {
            format!("bindsym {written} q workspace 3\n")
        }
        Path::Sequence => format!("mode \"x\" {{\n    bindsym {written} q workspace 3\n}}\n"),
        Path::Leader => format!("leader {written} workspace 3\n"),
        Path::Map => format!("bindsym {first} nop\nmap probe.normal {written} key:Z\n"),
        Path::Bind => String::new(),
        Path::PanePart => format!("pane \"table\" {{\n    bindsym {written} workspace 3\n}}\n"),
    }
}

fn send(m: &mut Manager, (code, mods): (KeyCode, KeyModifiers)) {
    m.update(Event::Key(KeyEvent::new(code, mods)));
}

/// Whether pressing `reported` after binding `written` on `path` fired.
fn fires(
    spelling: &Spelling,
    path: Path,
    written: &str,
    reported: (KeyCode, KeyModifiers),
) -> bool {
    let first = spelling.written[0];
    let mut m = manager_with(&format!(
        "{}{}",
        spelling.config,
        config_for(path, written, first)
    ));
    assert!(m.command("open").is_ok());
    let Some(pane) = m.tree().focused() else {
        panic!("a pane is open");
    };
    if let Path::Bind = path {
        assert!(
            m.command(&format!("bind {written} workspace 3")).is_ok(),
            "bind {written}"
        );
    }
    let modded = written.contains("$mod") || written.contains("Alt");
    if matches!(path, Path::Bindsym | Path::Sequence) && !modded {
        assert!(m.command("mode x").is_ok());
    }
    if let Path::Leader = path {
        press(&mut m, "space");
    }
    if let Some(prefix) = spelling.prefix {
        send(&mut m, prefix);
    }
    send(&mut m, reported);
    if let Path::Sequence = path {
        send(&mut m, (KeyCode::Char('q'), NONE));
    }
    match path {
        Path::Map => keys_of(&m, pane).ends_with('Z'),
        _ => m.tree().current() == 3,
    }
}

#[test]
fn every_spelling_of_a_key_fires_on_every_path_from_every_report() {
    let mut missed = Vec::new();
    for spelling in SPELLINGS {
        for path in spelling.paths {
            for written in spelling.written {
                for reported in spelling.reported {
                    if !fires(spelling, *path, written, *reported) {
                        missed.push(format!(
                            "{}: {written} on {path:?}, {reported:?}",
                            spelling.name
                        ));
                    }
                }
            }
        }
    }
    assert!(missed.is_empty(), "missed:\n{}", missed.join("\n"));
}

#[test]
fn a_key_that_arrives_as_another_is_refused_on_every_path() {
    // Ctrl+m arrives as Return, `$mod+!` is written `$mod+Shift+1`, and
    // Shift+question arrives as `?`.
    for written in ["Ctrl+m", "$mod+exclam", "Shift+question"] {
        for line in [
            format!("bindsym {written} workspace 3\n"),
            format!("bindsym {written} q workspace 3\n"),
            format!("map probe.normal {written} kill\n"),
            format!("pane \"table\" {{\n    bindsym {written} workspace 3\n}}\n"),
        ] {
            assert!(
                crate::support::parse_i3(&line).is_err(),
                "{line:?} was taken"
            );
        }
        let mut m = manager_with("");
        assert!(m.command("open").is_ok());
        let _ = m.command(&format!("bind {written} workspace 3"));
        assert!(
            m.message()
                .is_some_and(|said| said.contains("no terminal sends")),
            "bind {written}: {:?}",
            m.message()
        );
    }
}
