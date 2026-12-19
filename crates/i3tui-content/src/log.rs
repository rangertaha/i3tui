//! A log line's level and its time, read from its first words, the way
//! most loggers write them: `12:01:04 INFO server listening`,
//! `[warn] slow query`, `level=debug msg=…`.
//!
//! ```
//! use i3tui_content::log::{Level, parse};
//!
//! assert_eq!(Level::of_line("ERROR payment refused"), Level::Error);
//! let line = parse("12:01:09 WARN  slow query 812 ms");
//! assert_eq!((line.time, line.level, line.text), (Some("12:01:09"), Level::Warn, "slow query 812 ms"));
//! ```

/// A line's level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// Something failed.
    Error,
    /// Something to look at.
    Warn,
    /// What happened.
    Info,
    /// For finding why.
    Debug,
    /// Everything.
    Trace,
}

impl Level {
    /// The levels, the most urgent first.
    pub const ALL: [Self; 5] = [
        Self::Error,
        Self::Warn,
        Self::Info,
        Self::Debug,
        Self::Trace,
    ];

    /// Its tag, five wide.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN ",
            Self::Info => "INFO ",
            Self::Debug => "DEBUG",
            Self::Trace => "TRACE",
        }
    }

    /// Its name in lower case, as a field says it: `error`, `warn`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }

    /// The key that shows or hides it: `e`, `w`, `i`, `d`, `t`.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::Error => 'e',
            Self::Warn => 'w',
            Self::Info => 'i',
            Self::Debug => 'd',
            Self::Trace => 't',
        }
    }

    /// The level a word names (`err`, `warning`, `fatal`), case ignored.
    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "err" | "error" | "fatal" | "crit" | "critical" => Some(Self::Error),
            "warn" | "warning" => Some(Self::Warn),
            "info" | "notice" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            "trace" => Some(Self::Trace),
            _ => None,
        }
    }

    /// The level a line names in its first words (`ERROR`, `[warn]`,
    /// `level=debug`); info when none.
    #[must_use]
    pub fn of_line(line: &str) -> Self {
        let head: String = line.chars().take(40).collect(); // not drawn: words to read a level from
        head.split(|c: char| !c.is_alphanumeric())
            .find_map(Self::of_word)
            .unwrap_or(Self::Info)
    }

    /// Its bit in a set of levels.
    #[must_use]
    pub const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// A log line read: its time, if it starts with one, its level, and the
/// rest of what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parsed<'a> {
    /// The time it starts with: `12:01:04`, `2026-12-17T12:01:04Z`.
    pub time: Option<&'a str>,
    /// Its level, info when it names none.
    pub level: Level,
    /// What it says, past its time and its level word.
    pub text: &'a str,
}

/// `line` read into its time, level and text.
#[must_use]
pub fn parse(line: &str) -> Parsed<'_> {
    let mut rest = line.trim_start();
    let mut time = None;
    if let Some(first) = rest.split_whitespace().next()
        && looks_like_time(first)
    {
        time = Some(first);
        rest = rest[first.len()..].trim_start();
    }
    if let Some(word) = rest.split_whitespace().next() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let bare = bare.strip_prefix("level=").unwrap_or(bare);
        if let Some(level) = Level::of_word(bare) {
            return Parsed {
                time,
                level,
                text: rest[word.len()..].trim_start(),
            };
        }
    }
    Parsed {
        time,
        level: Level::of_line(rest),
        text: rest,
    }
}

/// Whether `word` reads as a time: digits with `:` between, perhaps a
/// date before them.
fn looks_like_time(word: &str) -> bool {
    let colons = word.matches(':').count();
    colons >= 1
        && word.chars().next().is_some_and(|c| c.is_ascii_digit())
        && word
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ':' | '.' | '-' | 'T' | 'Z' | '+' | ','))
}
