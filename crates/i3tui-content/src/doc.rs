//! Lines of styled text: plain, or read from Markdown, wrapped between
//! words to a width and searched.
//!
//! [`Document`] is the model: its lines, each spans of text and a
//! [`Role`] (plain, a heading, emphasis, code, a quote, a link…), so it
//! is drawn in any theme. [`Document::plain`] makes one of text;
//! [`Document::markdown`] (with the `markdown` feature) of `CommonMark`,
//! read with pulldown-cmark: headings, emphasis, inline and block code,
//! lists, quotes, links with their address after, rules.
//!
//! ```
//! use i3tui_content::doc::{Document, found_in};
//!
//! let doc = Document::plain("one two\nthree");
//! assert_eq!(doc.wrapped(5).len(), 3);
//! assert_eq!(found_in("two", &doc.lines[0].text()), vec![(4, 7)]);
//! ```

use crate::text;

/// What a span of text is: how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Plain text.
    Plain,
    /// A heading, its level.
    Heading(u8),
    /// Emphasis.
    Emphasis,
    /// Strong emphasis.
    Strong,
    /// Code, inline or in a block.
    Code,
    /// A quote.
    Quote,
    /// A link's text.
    Link,
    /// A link's address, a list's mark, a rule: around the text.
    Muted,
    /// A colour of its own (highlighted code), red, green, blue.
    Colour(u8, u8, u8),
}

/// A line: its spans, each a text and its role.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    /// Its spans.
    pub spans: Vec<(String, Role)>,
}

impl Line {
    /// The line's text, its spans joined.
    #[must_use]
    pub fn text(&self) -> String {
        self.spans.iter().map(|(text, _)| text.as_str()).collect()
    }

    /// Adds `text` in `role`, joined to the last span when it's in the
    /// same role.
    pub fn push(&mut self, text: &str, role: Role) {
        if text.is_empty() {
            return;
        }
        match self.spans.last_mut() {
            Some((last, was)) if *was == role => last.push_str(text),
            _ => self.spans.push((text.to_owned(), role)),
        }
    }
}

/// A document: lines of styled spans.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    /// Its lines.
    pub lines: Vec<Line>,
}

impl Document {
    /// `text`, a line a line, plain.
    #[must_use]
    pub fn plain(text: &str) -> Self {
        Self {
            lines: text
                .lines()
                .map(|line| Line {
                    spans: if line.is_empty() {
                        Vec::new()
                    } else {
                        vec![(line.to_owned(), Role::Plain)]
                    },
                })
                .collect(),
        }
    }

    /// `CommonMark` `text`, read with pulldown-cmark.
    #[cfg(feature = "markdown")]
    #[must_use]
    pub fn markdown(text: &str) -> Self {
        markdown::read(text)
    }

    /// The lines it takes at `width` cells, wrapped between words: each
    /// the spans of one row, and the line it is of. Each grapheme is read
    /// at most twice, so a line of any length wraps in time to its length.
    #[must_use]
    pub fn wrapped(&self, width: usize) -> Vec<(usize, Line)> {
        let width = width.max(1);
        let mut rows = Vec::new();
        for (at, line) in self.lines.iter().enumerate() {
            let line = shown(line);
            let mut row = Line::default();
            let mut used = 0;
            for (text, role) in &line.spans {
                for word in text.split_inclusive(' ') {
                    let wide = text::width(word);
                    if used + wide.min(width) > width && used > 0 {
                        rows.push((at, std::mem::take(&mut row)));
                        used = 0;
                    }
                    if used + wide <= width {
                        row.push(word, *role);
                        used += wide;
                        continue;
                    }
                    // A word longer than a row, cut between graphemes, in
                    // one pass. A grapheme wider than a row gets a row of
                    // its own.
                    let mut start = 0;
                    for (from, _, cells) in text::grapheme_indices(word) {
                        if used > 0 && used + cells > width {
                            row.push(&word[start..from], *role);
                            rows.push((at, std::mem::take(&mut row)));
                            used = 0;
                            start = from;
                        }
                        used += cells;
                    }
                    row.push(&word[start..], *role);
                }
            }
            rows.push((at, row));
        }
        rows
    }
}

/// Cells between tab stops.
const TAB: usize = 8;

/// `line` as drawn: tabs out to the next stop, control characters gone.
/// A tab is a cell wide to `width()` but draws as nothing, which would
/// leave stale cells and put search marks off by one.
#[must_use]
pub fn shown(line: &Line) -> std::borrow::Cow<'_, Line> {
    if !line
        .spans
        .iter()
        .any(|(text, _)| text.chars().any(char::is_control))
    {
        return std::borrow::Cow::Borrowed(line);
    }
    let mut out = Line::default();
    let mut used = 0;
    for (text, role) in &line.spans {
        let mut span = String::with_capacity(text.len());
        for c in text.chars() {
            if c == '\t' {
                let pad = TAB - (used + text::width(&span)) % TAB;
                span.extend(std::iter::repeat_n(' ', pad));
            } else if !c.is_control() {
                span.push(c);
            }
        }
        used += text::width(&span);
        out.push(&span, *role);
    }
    std::borrow::Cow::Owned(out)
}

/// Where `wanted` is in `text`, by smart case (case ignored when it is
/// all lower case): each place's byte range, none overlapping. What a
/// search finds and what it marks, read one way.
pub fn found_in(wanted: &str, text: &str) -> Vec<(usize, usize)> {
    if wanted.is_empty() {
        return Vec::new();
    }
    let fold = !wanted.chars().any(char::is_uppercase);
    let at = |from: usize| -> Option<usize> {
        let mut rest = text[from..].chars();
        let mut len = 0;
        for want in wanted.chars() {
            let have = rest.next()?;
            let same = if fold {
                have.to_lowercase().eq(want.to_lowercase())
            } else {
                have == want
            };
            if !same {
                return None;
            }
            len += have.len_utf8();
        }
        Some(from + len)
    };
    let mut found = Vec::new();
    let mut from = 0;
    while from < text.len() {
        if let Some(end) = at(from) {
            found.push((from, end));
            from = end;
        } else {
            from += text[from..].chars().next().map_or(1, char::len_utf8);
        }
    }
    found
}

/// `CommonMark` read into a document.
#[cfg(feature = "markdown")]
mod markdown {
    use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

    use super::{Document, Line, Role};

    /// `text`'s document: a block's lines, a blank line between blocks.
    pub(super) fn read(text: &str) -> Document {
        let mut reading = Reading::default();
        for event in Parser::new(text) {
            reading.take(event);
        }
        reading.end_line();
        while reading
            .lines
            .last()
            .is_some_and(|line| line.spans.is_empty())
        {
            reading.lines.pop();
        }
        Document {
            lines: reading.lines,
        }
    }

    #[derive(Default)]
    struct Reading {
        lines: Vec<Line>,
        line: Line,
        roles: Vec<Role>,
        /// Each open list: its next number, or none for bullets.
        lists: Vec<Option<u64>>,
        quote: usize,
        in_code: bool,
        /// The link being read: its address, and its text so far.
        link: Option<(String, String)>,
    }

    impl Reading {
        fn role(&self) -> Role {
            if self.in_code {
                return Role::Code;
            }
            self.roles.last().copied().unwrap_or(if self.quote > 0 {
                Role::Quote
            } else {
                Role::Plain
            })
        }

        fn end_line(&mut self) {
            if !self.line.spans.is_empty() {
                self.lines.push(std::mem::take(&mut self.line));
            }
        }

        fn blank(&mut self) {
            self.end_line();
            if self.lines.last().is_some_and(|line| !line.spans.is_empty()) {
                self.lines.push(Line::default());
            }
        }

        /// A quote's bar, one a quote it is in.
        fn bar(&mut self) {
            if self.quote > 0 {
                self.line.push(&"│ ".repeat(self.quote), Role::Muted);
            }
        }

        /// A line begun: a quote's bar, a list item's indent.
        fn lead(&mut self) {
            if self.line.spans.is_empty() {
                self.bar();
                if !self.lists.is_empty() {
                    self.line.push(&"  ".repeat(self.lists.len()), Role::Plain);
                }
            }
        }

        fn text(&mut self, text: &str) {
            for (at, part) in text.split('\n').enumerate() {
                if at > 0 {
                    // A code block's empty line is one of its lines.
                    if self.in_code && self.line.spans.is_empty() {
                        self.lines.push(Line::default());
                    }
                    self.end_line();
                }
                if !part.is_empty() {
                    self.lead();
                    let role = self.role();
                    self.line.push(part, role);
                    if let Some((_, text)) = self.link.as_mut() {
                        text.push_str(part);
                    }
                }
            }
        }

        fn take(&mut self, event: Event<'_>) {
            match event {
                Event::Start(tag) => self.start(tag),
                Event::End(tag) => self.end(tag),
                Event::Text(text) => self.text(&text),
                Event::Code(code) => {
                    self.lead();
                    self.line.push(&code, Role::Code);
                }
                Event::SoftBreak => self.text(" "),
                Event::HardBreak => self.end_line(),
                Event::Rule => {
                    self.blank();
                    self.lines.push(Line {
                        spans: vec![("─".repeat(24), Role::Muted)],
                    });
                    self.lines.push(Line::default());
                }
                _ => {}
            }
        }

        fn start(&mut self, tag: Tag<'_>) {
            match tag {
                Tag::Heading { level, .. } => {
                    self.blank();
                    let level = match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        _ => 3,
                    };
                    self.roles.push(Role::Heading(level));
                }
                Tag::Emphasis => self.roles.push(Role::Emphasis),
                Tag::Strong => self.roles.push(Role::Strong),
                Tag::BlockQuote(_) => {
                    self.blank();
                    self.quote += 1;
                }
                Tag::CodeBlock(_) => {
                    self.blank();
                    self.in_code = true;
                }
                Tag::List(first) => {
                    if self.lists.is_empty() {
                        self.blank();
                    } else {
                        self.end_line();
                    }
                    self.lists.push(first);
                }
                Tag::Item => {
                    self.end_line();
                    let depth = self.lists.len().saturating_sub(1);
                    let mark = match self.lists.last_mut() {
                        Some(Some(n)) => {
                            let mark = format!("{n}. ");
                            *n += 1;
                            mark
                        }
                        _ => "• ".to_owned(),
                    };
                    self.bar();
                    self.line.push(&"  ".repeat(depth), Role::Plain);
                    self.line.push(&mark, Role::Muted);
                }
                Tag::Link { dest_url, .. } => {
                    self.roles.push(Role::Link);
                    self.link = Some((dest_url.to_string(), String::new()));
                }
                Tag::Paragraph if self.lists.is_empty() => self.blank(),
                _ => {}
            }
        }

        fn end(&mut self, tag: TagEnd) {
            match tag {
                TagEnd::Heading(_) => {
                    self.roles.pop();
                    self.blank();
                }
                TagEnd::Emphasis | TagEnd::Strong => {
                    self.roles.pop();
                }
                TagEnd::BlockQuote(_) => {
                    self.quote = self.quote.saturating_sub(1);
                    self.blank();
                }
                TagEnd::CodeBlock => {
                    self.in_code = false;
                    self.blank();
                }
                TagEnd::List(_) => {
                    self.lists.pop();
                    if self.lists.is_empty() {
                        self.blank();
                    }
                }
                TagEnd::Item => self.end_line(),
                TagEnd::Link => {
                    self.roles.pop();
                    // Its address after it, unless its text is the address.
                    if let Some((url, text)) = self.link.take()
                        && url != text
                    {
                        self.line.push(&format!(" ({url})"), Role::Muted);
                    }
                }
                TagEnd::Paragraph => {
                    if self.lists.is_empty() {
                        self.blank();
                    } else {
                        self.end_line();
                    }
                }
                _ => {}
            }
        }
    }
}
