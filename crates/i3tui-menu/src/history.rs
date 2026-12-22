//! Past picks, and the shells' histories.
//!
//! Each pick is a line of the history file: when (seconds since 1970),
//! where it came from, and its text, a tab between them. The file holds
//! the last [`CAP`] picks and is written whole each time, to a file
//! beside it renamed over it, so a menu killed halfway leaves the old
//! one. The run mode's programs go by how often and how lately each was
//! picked, [`frecency`].

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io;
use std::path::Path;

/// The most picks the history file keeps.
pub const CAP: usize = 1000;

/// The most lines taken from the shells' histories together.
pub const SHELL_CAP: usize = 5000;

/// Where a pick came from: what picking it again does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// A dmenu line, printed again.
    Dmenu,
    /// A program and its arguments, run again.
    Run,
    /// A snippet, by name, its text printed.
    Snippet,
    /// An application, by name, started from its .desktop file.
    App,
    /// One of i3tui's programs, by name.
    Program,
}

impl Origin {
    /// How the file and the drawer name it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dmenu => "dmenu",
            Self::Run => "run",
            Self::Snippet => "snippet",
            Self::App => "app",
            Self::Program => "program",
        }
    }

    fn of(name: &str) -> Option<Self> {
        [
            Self::Dmenu,
            Self::Run,
            Self::Snippet,
            Self::App,
            Self::Program,
        ]
        .into_iter()
        .find(|origin| origin.as_str() == name)
    }
}

/// A pick to keep: where from, and its text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Record {
    /// Where it came from.
    pub origin: Origin,
    /// Its text: the line, the command, or the name.
    pub text: String,
}

/// A pick kept, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    /// Seconds since 1970.
    pub at: u64,
    /// What was picked.
    pub record: Record,
}

/// The picks in a history file's text, oldest first. Lines that don't
/// read are left out.
#[must_use]
pub fn parse(text: &str) -> Vec<Past> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            let at = fields.next()?.parse::<u64>().ok()?;
            let origin = Origin::of(fields.next()?)?;
            let text = fields.next()?;
            (!text.is_empty()).then(|| Past {
                at,
                record: Record {
                    origin,
                    text: text.to_owned(),
                },
            })
        })
        .collect()
}

/// The picks in the history file at `path`, oldest first; none when it
/// isn't there or can't be read.
#[must_use]
pub fn read(path: &Path) -> Vec<Past> {
    std::fs::read(path)
        .map(|bytes| parse(&String::from_utf8_lossy(&bytes)))
        .unwrap_or_default()
}

/// `record`, picked at `at`, added to the history file at `path`, the
/// oldest dropped past [`CAP`]. Its folder is made if it isn't there.
///
/// # Errors
///
/// The folder couldn't be made, or the file written or renamed.
pub fn add(path: &Path, record: &Record, at: u64) -> io::Result<()> {
    let mut past = read(path);
    past.push(Past {
        at,
        record: Record {
            origin: record.origin,
            text: record.text.replace(['\n', '\r'], " "),
        },
    });
    let skip = past.len().saturating_sub(CAP);
    let mut text = String::new();
    for kept in &past[skip..] {
        let _ = writeln!(
            text,
            "{}\t{}\t{}",
            kept.at,
            kept.record.origin.as_str(),
            kept.record.text
        );
    }
    write_whole(path, &text)
}

/// `text` written to `path` by way of a file beside it, renamed over it.
fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no folder"))?;
    std::fs::create_dir_all(dir)?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let beside = dir.join(name);
    let written = std::fs::write(&beside, text).and_then(|()| std::fs::rename(&beside, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    written
}

/// The picks again, the latest first, each once.
#[must_use]
pub fn recent(past: &[Past]) -> Vec<Record> {
    let mut seen = HashSet::new();
    past.iter()
        .rev()
        .filter(|kept| seen.insert(&kept.record))
        .map(|kept| kept.record.clone())
        .collect()
}

/// The commands in a zsh history's text, oldest first: plain lines and
/// the extended ones, `: 1700000000:0;command`. A command over several
/// lines (each but the last ending in `\`) is left out.
#[must_use]
pub fn zsh(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut continued = false;
    for line in text.lines() {
        let was = continued;
        continued = line.ends_with('\\');
        if was || continued {
            continue;
        }
        let command = line
            .strip_prefix(": ")
            .and_then(|rest| rest.split_once(';'))
            .filter(|(stamp, _)| stamp.split(':').all(|n| n.parse::<u64>().is_ok()))
            .map_or(line, |(_, command)| command);
        let command = command.trim();
        if !command.is_empty() {
            out.push(command.to_owned());
        }
    }
    out
}

/// The commands in a bash history's text, oldest first, its `#…` time
/// lines left out.
#[must_use]
pub fn bash(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| {
            line.strip_prefix('#')
                .is_none_or(|stamp| stamp.parse::<u64>().is_err())
        })
        .map(str::to_owned)
        .collect()
}

/// The commands in the zsh history at `zsh`, then those in the bash one
/// at `bash`, each the latest first, each once, [`SHELL_CAP`] at most.
#[must_use]
pub fn shells(zsh_file: Option<&Path>, bash_file: Option<&Path>) -> Vec<String> {
    let text = |path: Option<&Path>| {
        path.and_then(|path| std::fs::read(path).ok())
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default()
    };
    let zsh_lines = zsh(&text(zsh_file));
    let bash_lines = bash(&text(bash_file));
    let mut seen = HashSet::new();
    zsh_lines
        .into_iter()
        .rev()
        .chain(bash_lines.into_iter().rev())
        .filter(|command| seen.insert(command.clone()))
        .take(SHELL_CAP)
        .collect()
}

/// What a pick `age` seconds old counts for: a lot this week, less
/// each month after, a little for good.
#[must_use]
pub const fn weight(age: u64) -> u64 {
    const DAY: u64 = 24 * 60 * 60;
    match age / DAY {
        0..4 => 100,
        4..14 => 70,
        14..31 => 50,
        31..90 => 30,
        _ => 10,
    }
}

/// Each program the run mode's picks name (a pick's first word), with
/// the weights of its picks added up, as of `now`.
#[must_use]
pub fn frecency(past: &[Past], now: u64) -> HashMap<String, u64> {
    let mut scores: HashMap<String, u64> = HashMap::new();
    for kept in past.iter().filter(|kept| kept.record.origin == Origin::Run) {
        if let Some(program) = kept.record.text.split_whitespace().next() {
            *scores.entry(program.to_owned()).or_default() += weight(now.saturating_sub(kept.at));
        }
    }
    scores
}

/// `items` with the highest scored first, the rest in their order.
pub fn rank<S: std::hash::BuildHasher>(items: &mut [String], scores: &HashMap<String, u64, S>) {
    items.sort_by_key(|item| std::cmp::Reverse(scores.get(item).copied().unwrap_or(0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(origin: Origin, text: &str) -> Record {
        Record {
            origin,
            text: text.to_owned(),
        }
    }

    #[test]
    fn picks_are_kept_and_read_back() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("a temporary folder");
        };
        let path = dir.path().join("state/i3tui-menu/history");
        assert_eq!(read(&path), []);
        assert!(add(&path, &record(Origin::Run, "firefox --new"), 10).is_ok());
        assert!(add(&path, &record(Origin::Dmenu, "a\tb"), 20).is_ok());
        let past = read(&path);
        assert_eq!(past.len(), 2);
        assert_eq!(past[0].record, record(Origin::Run, "firefox --new"));
        assert_eq!(past[1].at, 20);
        assert_eq!(past[1].record, record(Origin::Dmenu, "a\tb"));
        // Nothing left beside it.
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap_or(dir.path()))
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|e| e.file_name())
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(names, ["history"]);
    }

    #[test]
    fn the_history_keeps_the_last_thousand() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("a temporary folder");
        };
        let path = dir.path().join("history");
        let mut old = String::new();
        for n in 0..CAP + 5 {
            let _ = writeln!(old, "{n}\tdmenu\tline {n}");
        }
        assert!(std::fs::write(&path, old).is_ok());
        assert!(add(&path, &record(Origin::Dmenu, "new"), 9999).is_ok());
        let past = read(&path);
        assert_eq!(past.len(), CAP);
        assert_eq!(past[0].record.text, "line 6");
        assert_eq!(past[CAP - 1].record.text, "new");
    }

    #[test]
    fn lines_that_do_not_read_are_left_out() {
        let past = parse("x\trun\tls\n5\tnope\tls\n5\trun\t\n7\tsnippet\tsig\n");
        assert_eq!(
            past,
            [Past {
                at: 7,
                record: record(Origin::Snippet, "sig")
            }]
        );
    }

    #[test]
    fn recent_is_latest_first_each_once() {
        let past = parse("1\trun\tls\n2\tdmenu\tls\n3\trun\tls\n");
        assert_eq!(
            recent(&past),
            [record(Origin::Run, "ls"), record(Origin::Dmenu, "ls")]
        );
    }

    #[test]
    fn zsh_reads_plain_and_extended_lines() {
        let text = ": 1700000000:0;git status\nls -l\n: 1700000001:12;make \\\n  test\n: 1700000002:0;vim notes\n";
        assert_eq!(zsh(text), ["git status", "ls -l", "vim notes"]);
    }

    #[test]
    fn bash_leaves_out_its_time_lines() {
        assert_eq!(
            bash("#1700000000\nls\n\n#not a time\n"),
            ["ls", "#not a time"]
        );
    }

    #[test]
    fn shells_are_latest_first_each_once() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("a temporary folder");
        };
        let (z, b) = (dir.path().join("z"), dir.path().join("b"));
        assert!(std::fs::write(&z, ": 1:0;ls\n: 2:0;htop\n: 3:0;ls\n").is_ok());
        assert!(std::fs::write(&b, "make\nhtop\n").is_ok());
        assert_eq!(shells(Some(&z), Some(&b)), ["ls", "htop", "make"]);
        assert_eq!(
            shells(None, Some(&dir.path().join("none"))),
            Vec::<String>::new()
        );
    }

    #[test]
    fn frecency_puts_the_often_and_lately_picked_first() {
        const DAY: u64 = 24 * 60 * 60;
        let now = 400 * DAY;
        let past = [
            // Often, long ago.
            (now - 200 * DAY, "gimp"),
            (now - 210 * DAY, "gimp"),
            (now - 220 * DAY, "gimp"),
            // Once, today, with arguments.
            (now - 60, "firefox --private-window"),
            // Twice this month.
            (now - 20 * DAY, "zed"),
            (now - 21 * DAY, "zed"),
        ]
        .map(|(at, text)| Past {
            at,
            record: record(Origin::Run, text),
        });
        let scores = frecency(&past, now);
        assert_eq!(scores.get("firefox"), Some(&100));
        assert_eq!(scores.get("zed"), Some(&100));
        assert_eq!(scores.get("gimp"), Some(&30));
        let mut items: Vec<String> = ["awk", "firefox", "gimp", "make", "zed"]
            .map(str::to_owned)
            .to_vec();
        rank(&mut items, &scores);
        assert_eq!(items, ["firefox", "zed", "gimp", "awk", "make"]);
        // A dmenu pick isn't a program.
        let dmenu = [Past {
            at: now,
            record: record(Origin::Dmenu, "awk"),
        }];
        assert!(frecency(&dmenu, now).is_empty());
    }
}
