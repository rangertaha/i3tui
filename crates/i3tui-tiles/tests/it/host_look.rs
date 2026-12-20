//! What the host says of the terminal (a glyph set, no colour) lives
//! outside the config, in the manager's [`HostLook`], one of the inputs
//! the theme on screen is made from. A config is only what its texts
//! say: it is read again whole for a reload, a `:set` or a line added,
//! so a field written into one by hand is lost the next time.

use std::path::Path;

use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::testing::draw;
use i3tui_tiles::{Glyphs, HostLook, Manager, Theme};
use ratatui::style::Color;

use crate::support::{i3_config, manager, press};

/// The host's look with every field set away from its default. Built
/// with every field named, so a field added to [`HostLook`] has to be
/// set here, and is then checked by the test below.
fn every_field_set() -> HostLook {
    HostLook {
        glyphs: Some(Glyphs::ASCII),
        no_colour: true,
    }
}

/// Whether `m` still draws with `look`: each of its fields, in the theme
/// and on the screen.
fn check(m: &mut Manager, look: HostLook, after: &str) {
    let HostLook { glyphs, no_colour } = look;
    let theme = *m.theme();
    assert_eq!(m.host_look(), look, "after {after}: the host's look");
    if let Some(glyphs) = glyphs {
        assert_eq!(theme.glyphs, glyphs, "after {after}: the host's glyphs");
    }
    assert_eq!(theme.no_colour, no_colour, "after {after}: no colour");
    if no_colour {
        let (buf, _) = draw(m, 80, 20);
        let coloured: Vec<_> = buf
            .content()
            .iter()
            .filter(|cell| matches!(cell.fg, Color::Rgb(..)) || matches!(cell.bg, Color::Rgb(..)))
            .map(|cell| cell.symbol().to_owned())
            .collect();
        assert!(
            coloured.is_empty(),
            "after {after}: cells drawn in colour under NO_COLOR: {coloured:?}"
        );
    }
}

/// The host's look survives every way the config is made again: a
/// reload, colours kept in Settings › Colours, a setting changed, and
/// the config's own `glyphs` and `theme` set.
#[test]
fn the_host_s_look_survives_every_rebuild_of_the_config() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let look = every_field_set();
    m.set_theme(look.over(Theme::of(m.config())));
    check(&mut m, look, "the host set it");

    m.set_config(i3_config());
    check(&mut m, look, "a reload");

    press(&mut m, "Space s comma Tab t Ctrl+s");
    check(&mut m, look, "Ctrl+s in the Colours tab");
    press(&mut m, "Escape Escape");
    check(&mut m, look, "the Colours tab closed");

    for set in [
        "set statusbars all",
        "set glyphs unicode",
        "set theme light",
        "set os win",
    ] {
        assert!(m.run(set).is_ok(), "{set}");
        check(&mut m, look, set);
    }

    m.set_config(i3_config());
    check(&mut m, look, "a second reload");
}

/// The config's own `glyphs` is drawn when the host says none.
#[test]
fn the_config_s_glyphs_draw_when_the_host_says_none() {
    let mut m = manager();
    assert_eq!(m.theme().glyphs, Glyphs::UNICODE);
    assert!(m.run("set glyphs ascii").is_ok());
    assert_eq!(m.theme().glyphs, Glyphs::ASCII);
    m.set_config(i3_config());
    assert_eq!(m.theme().glyphs, Glyphs::UNICODE, "the file's again");
}

/// A theme the host picks at run time (a `theme light` command of its
/// own) keeps what the host said of the terminal, and leaves the
/// config's `glyphs` working.
#[test]
fn a_theme_the_host_picks_at_run_time_keeps_no_colour_and_the_config_s_glyphs() {
    let mut m = manager();
    m.set_theme(Theme::of(m.config()).without_colour());
    let Some(light) = Theme::named("light") else {
        panic!("the light theme");
    };
    m.set_theme(light);
    assert!(m.theme().no_colour, "still no colour");
    assert!(m.run("set glyphs ascii").is_ok());
    assert_eq!(m.theme().glyphs, Glyphs::ASCII, "the config's glyphs");
    assert!(m.theme().no_colour, "no colour after a setting");

    m.set_host_look(HostLook::default());
    assert!(!m.theme().no_colour, "the host says colour again");
}

/// The theme drawn, handed back, changes nothing: not the theme, not the
/// host's look, and not what a later setting draws. The config's own
/// `glyphs ascii` handed back was taken for the host's, so `set glyphs
/// unicode` drew ASCII from then on.
#[test]
fn the_theme_drawn_handed_back_changes_nothing() {
    let hosts = [
        HostLook::default(),
        every_field_set(),
        HostLook {
            glyphs: None,
            no_colour: true,
        },
    ];
    let later = [
        "set glyphs unicode",
        "set lines edge",
        "set glyphs ascii",
        "set lines rounded",
        "set glyphs unicode",
    ];
    for host in hosts {
        for glyphs in ["ascii", "unicode"] {
            for lines in ["rounded", "middle", "edge"] {
                let made = || {
                    let mut m = manager();
                    m.set_host_look(host);
                    for set in [format!("set glyphs {glyphs}"), format!("set lines {lines}")] {
                        assert!(m.run(&set).is_ok(), "{set}");
                    }
                    m
                };
                let (mut handed, mut plain) = (made(), made());
                let said = format!("{host:?}, glyphs {glyphs}, lines {lines}");
                handed.set_theme(*plain.theme());
                assert_eq!(handed.theme(), plain.theme(), "{said}");
                assert_eq!(handed.host_look(), plain.host_look(), "{said}");
                for set in later {
                    assert!(handed.run(set).is_ok() && plain.run(set).is_ok());
                    assert_eq!(handed.theme(), plain.theme(), "{said}, then {set}");
                }
            }
        }
    }
}

/// A palette the host picks at run time is drawn with the config's
/// `glyphs` and `lines`: `theme light` drew rounded Unicode lines over a
/// config that said ASCII, square ones.
#[test]
fn a_palette_picked_keeps_the_config_s_glyphs_and_lines() {
    let mut m = manager();
    assert!(m.run("set glyphs ascii").is_ok());
    assert!(m.run("set lines middle").is_ok());
    let Some(light) = Theme::named("light") else {
        panic!("the light theme");
    };
    m.set_theme(light);
    assert_eq!(m.theme().glyphs, Glyphs::ASCII);
    assert_eq!(m.theme().line_style, i3tui_tiles::config::Lines::Middle);
    assert_eq!(
        m.theme().focused,
        light.focused,
        "the palette is the host's"
    );
    assert_eq!(m.host_look(), HostLook::default(), "nothing the host said");
}

/// Every `.rs` file under `dir`.
fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The names of the config's fields, read from where it is declared.
fn config_fields(config_rs: &str) -> Vec<String> {
    let Some(start) = config_rs.find("pub struct Config {") else {
        panic!("config.rs declares `pub struct Config {{`");
    };
    let body = &config_rs[start..];
    let end = body.find("\n}").unwrap_or(body.len());
    body[..end]
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub "))
        .filter_map(|field| {
            field
                .split_once(':')
                .map(|(name, _)| name.trim().to_owned())
        })
        .collect()
}

/// No code but the config's reader writes a config's field or builds one
/// field by field: what is written by hand is lost when the config is
/// read again. A host's say goes in [`HostLook`], or in a line it reads.
/// The tests of a crate may build what they like.
#[test]
fn nothing_but_the_reader_writes_a_config_s_fields() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let config_rs = crates.join("i3tui-core/src/config.rs");
    let Ok(text) = std::fs::read_to_string(&config_rs) else {
        panic!("reads {}", config_rs.display());
    };
    let fields = config_fields(&text);
    assert!(fields.len() > 40, "the fields read: {fields:?}");
    let mut files = Vec::new();
    for dir in std::fs::read_dir(&crates).into_iter().flatten().flatten() {
        walk(&dir.path().join("src"), &mut files);
        walk(&dir.path().join("examples"), &mut files);
    }
    let mut found = Vec::new();
    for path in files {
        if path.ends_with("i3tui-core/src/config.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        // A file's own tests, at its end, build what they like.
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        for (at, line) in code.lines().enumerate() {
            let line = line.trim();
            if line.starts_with("//") {
                continue;
            }
            let literal =
                line.contains("..Config::default()") || line.contains("..Config::empty()");
            let written = fields.iter().any(|field| {
                line.split(&format!(".{field}")).skip(1).any(|after| {
                    let after = after.trim_start();
                    let before_ok = line
                        .split(&format!(".{field}"))
                        .next()
                        .is_some_and(|before| before.to_lowercase().ends_with("config"));
                    before_ok
                        && ((after.starts_with('=')
                            && !after.starts_with("==")
                            && !after.starts_with("=>"))
                            || after.starts_with("+=")
                            || after.starts_with("-="))
                })
            });
            if literal || written {
                found.push(format!("{}:{}: {line}", path.display(), at + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "a config's field written by hand, lost when it is read again (say it as a line, or put the host's say in HostLook):\n{}",
        found.join("\n")
    );
}

/// What builds or changes a whole theme. Outside `theme.rs` none is
/// called: the theme on screen is [`i3tui_tiles::shown_theme`] of its
/// inputs, made in one place, so no call can patch part of it.
const BUILDERS: &[&str] = &[
    "shown_theme(",
    "Theme::of(",
    "without_colour(",
    ".with_glyphs(",
    ".with_lines(",
    ".with_colours(",
    ".with_clear(",
    ".over(",
];

/// The theme on screen is made in one place: `Shown::again` in
/// `theme.rs`, the only line that stores it, from the inputs as they
/// are. Nothing else in the crate builds a theme, so a public call can
/// only set an input.
#[test]
fn the_theme_in_force_is_made_one_way() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&root, &mut files);
    assert!(files.len() > 20, "the crate's sources");
    let mut found = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        // A file's own tests, at its end, build what they like.
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        let theme_rs = path.ends_with("src/theme.rs");
        for (at, line) in code.lines().enumerate() {
            let code_line = line.trim();
            if code_line.starts_with("//") {
                continue;
            }
            let said = format!("{}:{}: {code_line}", path.display(), at + 1);
            if theme_rs {
                // In `theme.rs`, the theme is stored once, from `shown_theme`.
                if code_line.starts_with("self.theme =")
                    && code_line != "self.theme = shown_theme(&ThemeInputs {"
                {
                    found.push(said);
                }
            } else if BUILDERS.iter().any(|builder| code_line.contains(builder)) {
                found.push(said);
            }
        }
        if theme_rs {
            let stored = code
                .lines()
                .filter(|line| line.trim().starts_with("self.theme ="))
                .count();
            assert_eq!(stored, 1, "theme.rs stores the theme on screen once");
        }
    }
    assert!(
        found.is_empty(),
        "a theme built or stored outside `Shown::again` (set one of its inputs instead):\n{}",
        found.join("\n")
    );
}
