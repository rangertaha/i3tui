//! The one way a line is cut into words and a name is read from them or
//! written back, for a command and a config line alike.
//!
//! A word is cut at spaces, a word in double quotes kept whole
//! ([`words`]). A name is the text its words span, one pair of quotes
//! around the whole of it taken off, and inside them `\"` read as `"`
//! and `\\` as `\` ([`text_of`]). [`arg`] writes a name so that it
//! reads back as itself: bare when it can be, else quoted ([`quote`]).

use std::borrow::Cow;

/// `line` split at spaces, as i3 reads a line: a word in quotes is one,
/// spaces and all (`mode "my resize"`), its quotes kept. In the quotes a
/// `\` takes the character after it, so `\"` ends no word, as
/// [`unquote`] reads it.
pub(crate) fn words(line: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut rest = line.trim_start();
    while !rest.is_empty() {
        let end = if let Some(quoted) = rest.strip_prefix('"') {
            // To the quote that ends a word: one before a space or the end.
            let mut escaped = false;
            quoted
                .char_indices()
                .find(|&(at, c)| {
                    let ends = c == '"' && !escaped && {
                        let after = &quoted[at + 1..];
                        after.is_empty() || after.starts_with(char::is_whitespace)
                    };
                    escaped = c == '\\' && !escaped;
                    ends
                })
                .map_or_else(
                    || rest.find(char::is_whitespace).unwrap_or(rest.len()),
                    |(at, _)| at + 2,
                )
        } else {
            rest.find(char::is_whitespace).unwrap_or(rest.len())
        };
        words.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    words
}

/// The text of `src` that `part` spans, as written, spaces and quotes
/// kept: `part` words of `src` as [`words`] cut it (`exec printf 'a  b'`
/// keeps its two spaces). The words joined by one space when they are
/// not of `src`.
pub(crate) fn span<'a>(src: &'a str, part: &[&str]) -> Cow<'a, str> {
    let (Some(first), Some(last)) = (part.first(), part.last()) else {
        return Cow::Borrowed("");
    };
    let base = src.as_ptr().addr();
    let start = first.as_ptr().addr().wrapping_sub(base);
    let end = last
        .as_ptr()
        .addr()
        .wrapping_sub(base)
        .wrapping_add(last.len());
    match src.get(start..end) {
        Some(text) if start <= end => Cow::Borrowed(text),
        _ => Cow::Owned(part.join(" ")),
    }
}

/// The name words `part` of `src` give: as written ([`span`]), trimmed,
/// and read by [`unquote`]. The one reader of a name, the command
/// line's and the config's alike.
pub(crate) fn text_of(src: &str, part: &[&str]) -> String {
    unquote(span(src, part).trim()).into_owned()
}

/// `text` without the one pair of quotes around the whole of it, and
/// inside them `\"` read as `"` and `\\` as `\` (i3's escapes; any other
/// `\` is kept). Text that is not one quoted whole ([`unquoted`]) is
/// itself.
pub(crate) fn unquote(text: &str) -> Cow<'_, str> {
    let inner = unquoted(text);
    if inner.len() == text.len() {
        return Cow::Borrowed(text);
    }
    let (mut out, mut chars) = (String::with_capacity(inner.len()), inner.chars().peekable());
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next @ ('"' | '\\')) = chars.peek()
        {
            out.push(next);
            chars.next();
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

/// `text` without the one pair of quotes around the whole of it, when it
/// has them: `"a;b"` is `a;b`, `say "hi"` is itself.
///
/// A pair of quotes comes off only when no quote inside is unescaped
/// (`"a; b"`, `"say \"hi\""`); `"a" "b"` and `"my "big" one"` are words
/// quoted each, kept as written.
#[must_use]
pub fn unquoted(text: &str) -> &str {
    let one_whole = |inner: &str| {
        let mut escaped = false;
        inner.chars().all(|c| {
            let ok = c != '"' || escaped;
            escaped = c == '\\' && !escaped;
            ok
        })
    };
    text.strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .filter(|inner| one_whole(inner))
        .unwrap_or(text)
}

/// `text` in quotes, its `\` and `"` escaped: what [`unquote`] reads back
/// as `text`. The one way a name is quoted.
pub(crate) fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', r"\\").replace('"', r#"\""#))
}

/// `text` written as a name that reads back as itself, on a command line,
/// in a chain and in a config file: bare when it reads so, else in
/// quotes with its `\` and `"` escaped. For a host writing a config line
/// (`workspace 2 NAME`) as i3tui writes a command's name.
#[must_use]
pub fn arg(text: &str) -> Cow<'_, str> {
    arg_unless(text, |_| false)
}

/// As [`arg`], for a name that is one word where it is written (`mode
/// NAME {`, `pane NAME {`, `mode NAME` as i3 writes it): quoted where it
/// holds a space too.
#[must_use]
pub fn word_arg(text: &str) -> Cow<'_, str> {
    arg_unless(text, |text| text.contains(char::is_whitespace))
}

/// As [`arg`], quoted too where `also` says the bare text would read
/// otherwise where it is written (a timer's line taken for a span).
pub(crate) fn arg_unless(text: &str, also: impl Fn(&str) -> bool) -> Cow<'_, str> {
    // A name starting with a word i3 reads after a workspace's name as
    // its own line (`workspace 2 output HDMI`) would name no workspace.
    let i3s = text
        .split_whitespace()
        .next()
        .is_some_and(crate::i3::read_after_a_name);
    if reads_bare(text, true) && !also(text) && !i3s {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(quote(text))
    }
}

/// As [`arg`], for a text that takes the rest of the line (`notify`'s),
/// whose `;` no chain cuts: bare with one too.
pub(crate) fn rest_arg(text: &str) -> Cow<'_, str> {
    if reads_bare(text, false) {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(quote(text))
    }
}

/// Whether `text` written bare reads back as itself, and leaves what is
/// written after it on the line as it was. Nothing at its ends a reader
/// trims, no quote or `\` (one would open a string or take the next
/// character, the next part of a chain's too), no `;` or `,` where `cut`
/// (a chain is cut there), and nothing a config file reads otherwise: a
/// `#` alone as a word starts a comment ([`crate::config::uncommented`]),
/// and a `'` at a word's start opens a string the comments are looked for
/// past.
fn reads_bare(text: &str, cut: bool) -> bool {
    let opens_single = text.char_indices().any(|(at, c)| {
        c == '\''
            && text[..at]
                .chars()
                .next_back()
                .is_none_or(|b| b.is_whitespace() || b == '=')
    });
    let cuts = cut && text.contains([';', ',']);
    let reads_otherwise = text.contains(['"', '\\']) || cuts || opens_single;
    !text.is_empty()
        && text.trim() == text
        && !reads_otherwise
        && crate::config::uncommented(text) == text
}

/// How a part of a chain follows the one before it, as i3 reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Joint {
    /// After a `;`, or first: a command of its own, with criteria of its
    /// own or none.
    Semicolon,
    /// After a `,`: run on what the criteria before it matched.
    Comma,
}

/// `text` cut at each `;` and `,` outside double quotes ([`DoubleQuotes`]:
/// a `\` takes the character after it, `\"` no quote, `\;` no cut), each
/// part trimmed and with the joint before it, the empty ones left out (a
/// `;` among the joints around one wins). Single quotes keep no `;`, as
/// in i3: `exec sh -c 'a; b'` is cut; `exec sh -c "a; b"` is not.
pub(crate) fn chain(text: &str) -> Vec<(Joint, &str)> {
    let (mut cut, mut from, mut quotes) = (Vec::new(), 0, DoubleQuotes::default());
    let mut before = Joint::Semicolon;
    for (at, c) in text.char_indices() {
        if quotes.read(c) == Quoting::Plain && matches!(c, ';' | ',') {
            cut.push((before, &text[from..at]));
            before = if c == ';' {
                Joint::Semicolon
            } else {
                Joint::Comma
            };
            from = at + 1;
        }
    }
    cut.push((before, &text[from..]));
    let (mut parts, mut joint) = (Vec::new(), Joint::Semicolon);
    for (before, part) in cut {
        if before == Joint::Semicolon {
            joint = Joint::Semicolon;
        }
        let part = part.trim();
        if !part.is_empty() {
            parts.push((joint, part));
            joint = Joint::Comma;
        }
    }
    parts
}

/// The parts of [`chain`], without their joints.
pub(crate) fn chained(text: &str) -> Vec<&str> {
    chain(text).into_iter().map(|(_, part)| part).collect()
}

/// What a character of a line is to its double quotes ([`DoubleQuotes`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Quoting {
    /// Outside them, as it is: the one kind a `;` or `,` cuts at or a
    /// `#` starts a comment at.
    Plain,
    /// A quote that ends a string.
    Closes,
    /// Any other: in a string, a quote opening one, a `\` or the
    /// character it takes.
    Held,
}

/// Double quotes as a line's reading tells them, the one rule the chain's
/// cut ([`chained`]) and the config's comments
/// ([`crate::config::uncommented`]) share, as the shell an `exec` line
/// goes to reads them: a `"` opens a string and the next ends it; a `\`,
/// in one or outside, takes the character after it as it is (`"a \" b"`
/// is one string, `\"` opens none).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DoubleQuotes {
    open: bool,
    escaped: bool,
}

impl DoubleQuotes {
    /// What `c`, the line's next character, is.
    pub(crate) fn read(&mut self, c: char) -> Quoting {
        if self.escaped {
            self.escaped = false;
            return Quoting::Held;
        }
        match c {
            '\\' => {
                self.escaped = true;
                Quoting::Held
            }
            '"' if self.open => {
                self.open = false;
                Quoting::Closes
            }
            '"' => {
                self.open = true;
                Quoting::Held
            }
            _ if self.open => Quoting::Held,
            _ => Quoting::Plain,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_written_by_arg_reads_back_as_itself() {
        for name in [
            "a", "a b", " a", "a;b", "a\"b", "\"a\"", "a\\", "#", "a # b", "'x", "x=' # y'", "",
            "don't", "é ü", "a,b", "a, b", ",",
        ] {
            let line = format!("label {}", arg(name));
            let words = words(&line);
            assert_eq!(text_of(&line, &words[1..]), name, "{line}");
        }
        assert_eq!(arg("don't"), "don't", "an apostrophe opens no string");
        assert_eq!(arg("a b"), "a b");
    }

    #[test]
    fn a_chain_is_cut_at_each_semicolon_and_comma_and_knows_which() {
        use Joint::{Comma, Semicolon};
        assert_eq!(
            chain(r#"[class="a, b"] kill, focus left; open , ; kill,,open"#),
            vec![
                (Semicolon, r#"[class="a, b"] kill"#),
                (Comma, "focus left"),
                (Semicolon, "open"),
                (Semicolon, "kill"),
                (Comma, "open"),
            ]
        );
        assert_eq!(chained(r"exec a\, b, kill"), vec![r"exec a\, b", "kill"]);
    }
}
