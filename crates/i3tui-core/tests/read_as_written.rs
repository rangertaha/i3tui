//! A config reads as its lines written plainly: an os block of the system
//! as its lines in its place, another system's as nothing, `:set` as the
//! `setting` line kept for it, and a loaded config as the lines that
//! read. Each holds for configs made from real lines, many at a time.

use i3tui_core::config::Config;

/// Lines that read at the top level, a few of them blocks: keys bound
/// over each other, Alt and `$mod`, keypad keys, presets, variables and
/// settings.
const LINES: &[&str] = &[
    "bindsym $mod+h kill",
    "bindsym $mod+h focus left",
    "bindsym Mod1+h split v",
    "bindsym $mod+t nop",
    "bindsym Mod1+t nop",
    "bindsym Mod1+F9 kill",
    "set $mod Ctrl+a",
    "set $mod Alt",
    "bindsym $mod+KP_Subtract kill",
    "bindsym $mod+minus fullscreen toggle",
    "bindsym Ctrl+KP_Add split h",
    "bindsym Ctrl+plus layout tabbed",
    "keys simple",
    "keys i3",
    "set $t chart",
    "bindsym $mod+u open $t",
    "hints on",
    "hints off",
    "theme amber",
    "numbers on",
    "mode \"x\" {\n    bindsym a kill\n    bindsym a split h\n}",
    "bindsym bracketright e errors next",
    "bindsym Mod1+g g focus left",
    "leader g kill",
    "exec nm-applet",
    "workspace 2 mail",
    "setting hints off",
    "setting theme mono",
    "timer {\n    duration -25m\n}",
    "passthrough vim $mod+h",
];

/// Lines that do not read, the first opening a block that goes with it.
const BAD: &[&str] = &[
    "mode \"y\" --timeout soon {\n    bindsym b kill\n}",
    "nope",
    "bindsym $mod+q nosuch",
    "theme nosuch",
];

/// Lines given at run time.
const GIVEN: &[&str] = &[
    "bindsym $mod+h layout stacking",
    "bindsym $mod+y kill",
    "os nix {\n    bindsym $mod+t kill\n}",
    "os mac {\n    bindsym $mod+t open\n}",
];

const SETTINGS: &[(&str, &str)] = &[
    ("hints", "on"),
    ("theme", "light"),
    ("numbers", "off"),
    ("os", "mac"),
    ("os", "win"),
    ("os", "nix"),
];

const SYSTEMS: [&str; 3] = ["nix", "mac", "win"];

/// A small random number maker, the same numbers each run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(below).unwrap_or(1)).unwrap_or(0)
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.roll(from.len())]
    }
}

/// A run of lines in a config: in an os block for one system, or not.
struct Run {
    os: Option<&'static str>,
    lines: Vec<&'static str>,
}

/// Runs of lines from `pool`, some in os blocks.
fn runs(dice: &mut Dice, pool: &[&'static str]) -> Vec<Run> {
    (0..=dice.roll(4))
        .map(|_| Run {
            os: [None, Some("nix"), Some("mac"), Some("win")][dice.roll(4)],
            lines: (0..=dice.roll(4)).map(|_| dice.pick(pool)).collect(),
        })
        .collect()
}

/// `runs` as a config, its os blocks as written; with `plain`, as if
/// written for system `plain`: its blocks' lines plainly in their place,
/// other systems' gone. Each line is where it is either way.
fn text(runs: &[Run], plain: Option<&str>) -> String {
    let mut out = String::new();
    for run in runs {
        let shown = match (run.os, plain) {
            (Some(os), Some(system)) => os == system,
            _ => true,
        };
        let block = plain.is_none() && run.os.is_some();
        if block {
            out.push_str("os ");
            out.push_str(run.os.unwrap_or_default());
            out.push_str(" {\n");
        } else if run.os.is_some() {
            out.push('\n');
        }
        for line in &run.lines {
            if shown {
                out.push_str(line);
                out.push('\n');
            } else {
                out.push_str(&"\n".repeat(line.lines().count()));
            }
        }
        if run.os.is_some() {
            out.push_str(if block { "}\n" } else { "\n" });
        }
    }
    out
}

/// What a config does, without the lists of the lines it did not use:
/// an os block's keys are not said to be bound twice over a line before
/// it, and the block's own lines are counted.
fn does(config: Result<Config, String>) -> Result<Config, String> {
    config.map(|mut config| {
        config.doubled.clear();
        config.lines_read = 0;
        config
    })
}

fn parse(text: &str) -> Result<Config, String> {
    Config::parse(text).map_err(|err| err.to_string())
}

#[test]
fn an_os_block_reads_as_its_lines_written_plainly_in_its_place() {
    let mut dice = Dice(0x5eed_0001);
    for case in 0..300 {
        let runs = runs(&mut dice, LINES);
        let blocks = text(&runs, None);
        for system in SYSTEMS {
            let plain = text(&runs, Some(system));
            // The system written first: the blocks after it, and before
            // the next line, are read for it.
            let read = does(parse(&format!("os {system}\n{blocks}")));
            let want = does(parse(&format!("os {system}\n{plain}")));
            assert_eq!(read, want, "{case}: on {system}:\n{blocks}\nas\n{plain}");
            // Set at run time.
            let set = |text: &str| parse(text).and_then(|config| config.with_setting("os", system));
            assert_eq!(
                does(set(&blocks)),
                does(set(&plain)),
                "{case}: set to {system}:\n{blocks}"
            );
        }
    }
}

#[test]
fn texts_read_one_after_another_read_as_one_with_run_time_lines_after_them() {
    let mut dice = Dice(0x5eed_0002);
    // Lines that keep nothing from one text to the next of their own: no
    // `$mod` set, no keypad key, no variable.
    let alone: Vec<&str> = LINES
        .iter()
        .copied()
        .filter(|line| !line.contains("$mod Ctrl") && !line.contains("$mod Alt"))
        .filter(|line| !line.contains("KP_") && !line.contains("$t"))
        .collect();
    for case in 0..300 {
        let first = text(&runs(&mut dice, LINES), None);
        let second = text(&runs(&mut dice, LINES), None);
        let given = dice.pick(GIVEN);
        let (name, value) = SETTINGS[dice.roll(SETTINGS.len())];
        // Lines given at run time read after every text, given before
        // the second text or after it.
        let mut early = parse(&first).unwrap_or_else(|err| panic!("{case}: {err}"));
        assert_eq!(early.extend_lines(given), Ok(()), "{case}: {given}");
        let mut early = early
            .with_setting(name, value)
            .unwrap_or_else(|err| panic!("{case}: {err}"));
        assert_eq!(early.extend(&second), Ok(()), "{case}: {second}");
        let mut late = parse(&first).unwrap_or_else(|err| panic!("{case}: {err}"));
        assert_eq!(late.extend(&second), Ok(()), "{case}: {second}");
        assert_eq!(late.extend_lines(given), Ok(()), "{case}: {given}");
        let late = late
            .with_setting(name, value)
            .unwrap_or_else(|err| panic!("{case}: {err}"));
        assert_eq!(early, late, "{case}:\n{first}\nthen\n{second}");

        // Two texts of such lines read as one.
        let first = text(&runs(&mut dice, &alone), None);
        let second = text(&runs(&mut dice, &alone), None);
        let mut two = parse(&first).unwrap_or_else(|err| panic!("{case}: {err}"));
        assert_eq!(two.extend(&second), Ok(()), "{case}: {second}");
        let one = parse(&format!("{first}{second}"));
        let lists = |config: Result<Config, String>| {
            does(config).map(|mut config| {
                config.ignored.clear();
                config
            })
        };
        assert_eq!(
            lists(Ok(two)),
            lists(one),
            "{case}:\n{first}\nthen\n{second}"
        );
    }
}

#[test]
fn a_setting_set_reads_as_the_setting_line_kept_for_it() {
    let mut dice = Dice(0x5eed_0003);
    for case in 0..300 {
        let text = text(&runs(&mut dice, LINES), None);
        let (name, value) = SETTINGS[dice.roll(SETTINGS.len())];
        let set = parse(&text).and_then(|config| config.with_setting(name, value));
        let kept = parse(&format!("{text}setting {name} {value}\n"));
        assert_eq!(does(set), does(kept), "{case}: {name} {value} over\n{text}");
    }
}

#[test]
fn a_loaded_config_reads_as_its_lines_that_read() {
    let mut dice = Dice(0x5eed_0004);
    let mut pool: Vec<&'static str> = LINES.to_vec();
    pool.extend(BAD);
    for case in 0..300 {
        let runs = runs(&mut dice, &pool);
        let written = text(&runs, None);
        // The bad lines left out, each line where it was.
        let good: Vec<Run> = runs
            .iter()
            .map(|run| Run {
                os: run.os,
                lines: run.lines.iter().map(|line| blank_if_bad(line)).collect(),
            })
            .collect();
        let good = text(&good, None);
        let loaded = Config::load(&written);
        let parsed = parse(&good).unwrap_or_else(|err| panic!("{case}: {err}\n{good}"));
        let bare = |mut config: Config| {
            config.skipped.clear();
            config.ignored.clear();
            config.doubled.clear();
            config.lines_read = 0;
            config
        };
        assert_eq!(
            bare(loaded.clone()),
            bare(parsed.clone()),
            "{case}:\n{written}"
        );
        // Each bad line said, at its first line, whatever system its
        // block is for.
        let said: Vec<usize> = loaded.skipped.iter().map(|(line, _)| *line).collect();
        assert_eq!(said, bad_lines(&written), "{case}:\n{written}");
        // On another system too.
        for system in SYSTEMS {
            let loaded = loaded.with_setting("os", system);
            let parsed = parsed.with_setting("os", system);
            assert_eq!(
                loaded.map(bare),
                parsed.map(bare),
                "{case}: on {system}:\n{written}"
            );
        }
    }
}

/// `line`, or blank lines in its place if it is one of [`BAD`].
fn blank_if_bad(line: &'static str) -> &'static str {
    const BLANKS: [&str; 4] = ["", "\n", "\n\n", "\n\n\n"];
    if BAD.contains(&line) {
        BLANKS[line.lines().count() - 1]
    } else {
        line
    }
}

/// The numbers of the lines of `text` that start one of [`BAD`].
fn bad_lines(text: &str) -> Vec<usize> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let bad = BAD.iter().find(|bad| {
            let rows: Vec<&str> = bad.lines().collect();
            lines.get(at..at + rows.len()) == Some(&rows[..])
        });
        match bad {
            Some(bad) => {
                found.push(at + 1);
                at += bad.lines().count();
            }
            None => at += 1,
        }
    }
    found
}
