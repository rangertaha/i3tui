//! Timeline: spans and points along a time axis, a row each. See
//! docs/components/timeline.md.

use chrono::NaiveDateTime;
use i3tui_kernel::{Callback, Element, KeyAction, element};
use i3tui_theme::Variant;

use crate::base::{Common, common_options};
use crate::card::Border;

/// Something that took a while, or a point in time, on a row of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    key: Option<String>,
    label: String,
    start: NaiveDateTime,
    end: Option<NaiveDateTime>,
    variant: Option<Variant>,
    note: Option<String>,
}

impl Span {
    /// `label` from `start` to `end`.
    #[must_use]
    pub fn new(label: &str, start: NaiveDateTime, end: NaiveDateTime) -> Self {
        Self {
            key: None,
            label: label.to_owned(),
            start: start.min(end),
            end: Some(start.max(end)),
            variant: None,
            note: None,
        }
    }

    /// `label` at one time, drawn as a `│`.
    #[must_use]
    pub fn at(label: &str, time: NaiveDateTime) -> Self {
        Self {
            end: None,
            ..Self::new(label, time, time)
        }
    }

    /// Its colour. The theme's text by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = Some(variant);
        self
    }

    /// A word after it, like `passed`, so it reads without colour.
    #[must_use]
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// What holds the cursor on it as the spans change. Its label by
    /// default.
    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    fn key_text(&self) -> &str {
        self.key.as_deref().unwrap_or(&self.label)
    }

    fn last(&self) -> NaiveDateTime {
        self.end.unwrap_or(self.start)
    }
}

/// Spans along a time axis, one row each, with a cursor.
#[derive(Clone)]
pub struct Timeline {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    spans: Vec<Span>,
    window: Option<(NaiveDateTime, NaiveDateTime)>,
    now: bool,
    now_at: Option<NaiveDateTime>,
    title: Option<String>,
    border: Border,
    on_select: Option<Callback<usize>>,
}

impl Timeline {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the span below"),
        KeyAction::new("prev", &["k", "Up"], "the span above"),
        KeyAction::new("pan-back", &["h"], "pan back in time"),
        KeyAction::new("pan-on", &["l"], "pan on in time"),
        KeyAction::new("zoom-in", &["+", "="], "zoom in"),
        KeyAction::new("zoom-out", &["-"], "zoom out"),
        KeyAction::new("search", &["/"], "search the spans"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("clear", &["Esc"], "clear the search"),
    ];

    /// The spans and points, a row each, in order.
    #[must_use]
    pub fn new(spans: impl IntoIterator<Item = Span>) -> Self {
        Self {
            props: Props {
                spans: spans.into_iter().collect(),
                window: None,
                now: true,
                now_at: None,
                title: None,
                border: Border::Auto,
                on_select: None,
            },
            common: Common::default(),
        }
    }

    /// The range shown. From the spans by default.
    #[must_use]
    pub fn window(mut self, from: NaiveDateTime, to: NaiveDateTime) -> Self {
        self.props.window = Some((from.min(to), from.max(to)));
        self
    }

    /// A `│` at the current time. On by default.
    #[must_use]
    pub fn now(mut self, now: bool) -> Self {
        self.props.now = now;
        self
    }

    /// The time the `│` stands at, in place of the clock's, for a replay.
    #[must_use]
    pub fn now_at(mut self, time: NaiveDateTime) -> Self {
        self.props.now_at = Some(time);
        self
    }

    /// Its name, in its top line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Called with the row the cursor moved to.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.props.on_select = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Timeline> for Element {
    fn from(timeline: Timeline) -> Self {
        timeline
            .common
            .apply(element(imp::Timeline, timeline.props))
    }
}

/// How the person is looking at it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Looking {
    /// The cursor's span, by its key, and its place for when it goes.
    cursor: Option<String>,
    place: usize,
    /// The window zoomed or panned to.
    window: Option<(NaiveDateTime, NaiveDateTime)>,
    query: String,
    typing: bool,
    /// The first row in view.
    top: crate::reading::Scroll,
}

/// The window: the code's, else the spans' with a little room.
fn window(p: &Props) -> Option<(NaiveDateTime, NaiveDateTime)> {
    if p.window.is_some() {
        return p.window;
    }
    let from = p.spans.iter().map(|s| s.start).min()?;
    let to = p.spans.iter().map(Span::last).max()?;
    let room = ((to - from) / 20).max(chrono::TimeDelta::minutes(1));
    Some((from, crate::plot::moved(to, room)))
}

mod imp {
    use chrono::{NaiveDateTime, TimeDelta};
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, leaf};
    use i3tui_layout::Breakpoint;
    use i3tui_rows::num;
    use i3tui_theme::{Role, Variant};
    use ratatui_core::layout::Rect;

    use super::{Looking, Props, Span, window};
    use crate::base::{Shrink, Skin, bold, fire, put, put_fit};
    use crate::plot::{Boxed, Painted, keys_line, moved, time_text, time_ticks};
    use i3tui_text::cells::width;

    pub(super) struct Timeline;

    /// Spans whose label or note has `query`, in lower case.
    fn matches(spans: &[Span], query: &str) -> Vec<usize> {
        let query = query.to_lowercase();
        spans
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.label.to_lowercase().contains(&query)
                    || s.note
                        .as_deref()
                        .is_some_and(|n| n.to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect()
    }

    impl Component for Timeline {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Timeline::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
            let looking = cx.use_state(Looking::default);
            let mut look = looking.get();
            let narrow = skin.bp < Breakpoint::Sm;
            let wide = skin.bp >= Breakpoint::Md;
            let at = look
                .cursor
                .as_deref()
                .and_then(|k| p.spans.iter().position(|s| s.key_text() == k))
                .unwrap_or_else(|| look.place.min(p.spans.len().saturating_sub(1)));
            look.place = at;

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let muted = skin.muted();
            let now = p.now.then(|| p.now_at.unwrap_or_else(|| skin.zone.now()));

            let range = look.window.or_else(|| window(p));
            let bar = u16::from(wide || look.typing || !look.query.is_empty());
            let label_room = if narrow {
                0
            } else {
                p.spans
                    .iter()
                    .map(|s| width(&s.label).get())
                    .max()
                    .unwrap_or(0)
                    // Half the width at most, the rest is the axis's.
                    .min(inner.width / 2)
                    + 3
            };
            let axis = Rect::new(
                inner.x + 1 + label_room,
                inner.y,
                inner.width.saturating_sub(2 + label_room),
                1,
            );
            let per = if narrow { 2 } else { 1 };
            let room = usize::from(inner.height.saturating_sub(1 + bar)) / per;
            // The cursor's row kept in view.
            let top = look.top.view(at, room, p.spans.len());

            if let (Some((from, to)), true) = (range, axis.width > 2) {
                let span = (to - from).num_seconds().max(1);
                let cols = axis.width.saturating_sub(1);
                let col = |t: NaiveDateTime| -> Option<u16> {
                    let off = (t - from).num_seconds();
                    (0..=span).contains(&off).then(|| {
                        let share = num::of_count(u64::try_from(off).unwrap_or(0))
                            / num::of_count(u64::try_from(span).unwrap_or(1));
                        u16::try_from(num::cells(share, usize::from(cols))).unwrap_or(0)
                    })
                };
                // The axis: a round step with room for each time.
                let gap = if narrow { 10 } else { 9 };
                let mut free = axis.x;
                for t in time_ticks(from, to, cols, gap) {
                    let Some(x) = col(t) else { break };
                    let x = axis.x + x;
                    let text = time_text(t, span);
                    if x >= free && x + width(&text).get() <= inner.right() {
                        put(buf, inner, x, axis.y, &text, width(&text).get(), muted);
                        free = x + width(&text).get() + 1;
                    }
                }
                let now_x = now.and_then(col).map(|x| axis.x + x);
                for (n, s) in p.spans.iter().enumerate().skip(top).take(room) {
                    let row = u16::try_from((n - top) * per).unwrap_or(0);
                    let y = inner.y + 1 + row;
                    let lane = y + u16::from(narrow);
                    let style = s.variant.map_or_else(
                        || skin.text(),
                        |v| {
                            let ink = skin.ink(skin.variant(v));
                            if v == Variant::Primary {
                                ink.patch(bold())
                            } else {
                                ink
                            }
                        },
                    );
                    if let Some(x) = now_x {
                        for y in y..=lane {
                            put(buf, inner, x, y, "│", 1, muted);
                        }
                    }
                    let first = col(s.start.max(from)).unwrap_or(0);
                    let last = col(s.last().min(to)).unwrap_or(cols);
                    let (x0, x1) = (axis.x + first, axis.x + last);
                    let visible = s.last() >= from && s.start <= to;
                    let mut after = x1 + 1;
                    if visible {
                        if s.end.is_none() || x1 <= x0 {
                            put(buf, inner, x0, lane, "│", 1, style);
                        } else {
                            put(buf, inner, x0, lane, "├", 1, style);
                            for x in x0 + 1..x1 {
                                put(buf, inner, x, lane, "─", 1, style);
                            }
                            put(buf, inner, x1, lane, "┤", 1, style);
                        }
                    }
                    let cursor = n == at;
                    let label_style = if cursor && focused {
                        skin.ink(skin.glow()).patch(bold())
                    } else {
                        skin.text()
                    };
                    let note = s.note.clone().unwrap_or_default();
                    if narrow {
                        // The label and its note above the span, from where
                        // it starts, kept on screen.
                        let text = format!("{}  {note}", s.label).trim_end().to_owned();
                        let w = width(&text).get();
                        let x = x0.min(inner.right().saturating_sub(w + 1)).max(inner.x + 1);
                        put(buf, inner, x, y, &s.label, w, label_style);
                        if !note.is_empty() {
                            let nx = x + width(&s.label).get() + 2;
                            put(buf, inner, nx, y, &note, width(&note).get(), style);
                        }
                    } else {
                        let room = label_room.saturating_sub(3);
                        let at = (inner.x + 1, y);
                        put_fit(buf, inner, at, &s.label, room, Shrink::End, label_style);
                        if visible && !note.is_empty() {
                            after += 2;
                            put(buf, inner, after, lane, &note, width(&note).get(), style);
                        }
                    }
                    if cursor {
                        let mark = if skin.look.plain { ">" } else { "▌" };
                        put(buf, whole, inner.x, y, mark, 1, skin.ink(skin.glow()));
                    }
                }
                // The scrollbar, when the rows don't all fit.
                let h = room * per;
                if let Some((at_y, len)) = crate::reading::thumb_in(p.spans.len(), top, room, h) {
                    let x = inner.right().saturating_sub(1);
                    for r in 0..h {
                        let on = (at_y..at_y + len).contains(&r);
                        let y = inner.y + 1 + u16::try_from(r).unwrap_or(0);
                        let (glyph, style) = if on {
                            ("┃", skin.ink(skin.glow()))
                        } else {
                            ("│", skin.ink(skin.role(Role::Unfocused)))
                        };
                        put(buf, inner, x, y, glyph, 1, style);
                    }
                }
                if bar > 0 {
                    let y = inner.bottom() - 1;
                    if look.typing || !look.query.is_empty() {
                        let caret = if look.typing { "▏" } else { "" };
                        let text = format!("/ {}{caret}", look.query);
                        put(buf, inner, inner.x + 1, y, &text, inner.width, skin.text());
                    } else if let Some(n) = now {
                        let text = format!("now {}", n.format("%H:%M"));
                        put(buf, inner, inner.x + 1, y, &text, inner.width, muted);
                    }
                    let keys = "j k  h l  + -";
                    if wide && !look.typing {
                        let x = inner.right().saturating_sub(width(keys).get());
                        keys_line(buf, inner, (x, y), keys, &skin);
                    }
                }
            } else if inner.height > 0 {
                put(
                    buf,
                    inner,
                    inner.x + 1,
                    inner.y,
                    "nothing yet",
                    inner.width,
                    muted,
                );
            }
            let typing = look.typing;
            if look != looking.get() {
                looking.set(look);
            }

            let spans: Vec<Span> = p.spans.clone();
            let base = window(p);
            let on_select = p.on_select.clone();
            let on_key = move |key: &KeyEvent| {
                let mut look = looking.get();
                let at = look
                    .cursor
                    .as_deref()
                    .and_then(|k| spans.iter().position(|s| s.key_text() == k))
                    .unwrap_or(look.place);
                let go = |look: &mut Looking, to: usize| {
                    if let Some(s) = spans.get(to) {
                        look.cursor = Some(s.key_text().to_owned());
                        look.place = to;
                        if to != at {
                            fire(on_select.as_ref(), to);
                        }
                    }
                };
                if look.typing {
                    match key.code {
                        KeyCode::Esc => {
                            look.typing = false;
                            look.query.clear();
                        }
                        KeyCode::Enter => look.typing = false,
                        KeyCode::Backspace => {
                            look.query.pop();
                        }
                        KeyCode::Char(c) if key.mods.is_empty() || key.mods == Mods::SHIFT => {
                            look.query.push(c);
                            if let Some(first) = matches(&spans, &look.query).first() {
                                go(&mut look, *first);
                            }
                        }
                        _ => return Handled::No,
                    }
                    looking.set(look);
                    return Handled::Yes;
                }
                if !key.mods.is_empty() && key.mods != Mods::SHIFT {
                    return Handled::No;
                }
                let Some((from, to)) = look.window.or(base) else {
                    return Handled::No;
                };
                let len = to - from;
                match key.code {
                    KeyCode::Char('j') | KeyCode::Down => {
                        go(&mut look, (at + 1).min(spans.len().saturating_sub(1)));
                    }
                    KeyCode::Char('k') | KeyCode::Up => go(&mut look, at.saturating_sub(1)),
                    KeyCode::Char('h') => {
                        look.window = Some((moved(from, -(len / 4)), moved(to, -(len / 4))));
                    }
                    KeyCode::Char('l') => {
                        look.window = Some((moved(from, len / 4), moved(to, len / 4)));
                    }
                    KeyCode::Char('+' | '=') => {
                        // No closer than two minutes, so the window never turns over.
                        if len > TimeDelta::minutes(2) {
                            let quarter = (len / 4)
                                .max(TimeDelta::minutes(1))
                                .min(len / 2 - TimeDelta::minutes(1));
                            look.window = Some((moved(from, quarter), moved(to, -quarter)));
                        }
                    }
                    KeyCode::Char('-') => {
                        look.window = Some((moved(from, -(len / 2)), moved(to, len / 2)));
                    }
                    KeyCode::Char('/') => {
                        look.typing = true;
                        look.query.clear();
                    }
                    KeyCode::Char('n' | 'N') if !look.query.is_empty() => {
                        let found = matches(&spans, &look.query);
                        let next = if key.code == KeyCode::Char('n') {
                            found.iter().find(|i| **i > at).or_else(|| found.first())
                        } else {
                            found
                                .iter()
                                .rev()
                                .find(|i| **i < at)
                                .or_else(|| found.last())
                        };
                        if let Some(i) = next {
                            go(&mut look, *i);
                        }
                    }
                    KeyCode::Esc if !look.query.is_empty() => look.query.clear(),
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            leaf(painted).focusable(true).on_key(on_key).typing(typing)
        }
    }
}
