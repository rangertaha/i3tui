//! Log view: log lines as they arrive, on the rows' engine, with levels
//! you show or hide, a filter and follow mode. See
//! docs/components/log-view.md.

use std::io::{BufRead, BufReader, Read};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use futures_core::Stream;
use i3tui_content::log::{Level, parse};
use i3tui_kernel::{Element, KeyAction, element};
use serde_json::{Value, json};

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::rows::{Feed, FeedSource};

/// Which levels a [`LogView`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Levels(u8);

impl Levels {
    /// Every level.
    pub const ALL: Self = Self(0b1_1111);
    /// Errors, warnings and info: no debug or trace.
    pub const INFO_UP: Self = Self(0b111);
    /// Errors and warnings.
    pub const WARN_UP: Self = Self(0b11);
    /// Errors alone.
    pub const ERRORS: Self = Self(0b1);

    /// Whether `level` shows.
    #[must_use]
    pub const fn shows(self, level: Level) -> bool {
        self.0 & level.bit() != 0
    }

    /// These with `level` shown or hidden.
    #[must_use]
    pub const fn with(self, level: Level, on: bool) -> Self {
        if on {
            Self(self.0 | level.bit())
        } else {
            Self(self.0 & !level.bit())
        }
    }

    fn toggled(self, level: Level) -> Self {
        Self(self.0 ^ level.bit())
    }
}

impl Default for Levels {
    fn default() -> Self {
        Self::ALL
    }
}

/// One log line, as `on_select` hears it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    /// The time it started with, if it had one.
    pub time: Option<String>,
    /// Its level.
    pub level: Level,
    /// What it says.
    pub text: String,
}

/// Where a log view's lines come from, before `max_lines` is known.
enum Source {
    Lines(Vec<String>),
    Stream(FeedSource<Pin<Box<dyn Stream<Item = String> + Send>>>),
    Reader(FeedSource<Box<dyn BufRead + Send>>),
    Feed(Feed),
}

/// Log lines as they arrive, with levels you show or hide, a filter, and
/// follow mode.
pub struct LogView {
    source: Source,
    props: Props,
    common: Common,
}

/// What hears the line the cursor moved to.
type OnLine = Rc<dyn Fn(&LogLine)>;

#[derive(Clone)]
pub(crate) struct Props {
    feed: Feed,
    follow: bool,
    levels: Levels,
    max_lines: usize,
    title: Option<String>,
    border: Border,
    on_select: Option<OnLine>,
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        self.feed == other.feed
            && self.follow == other.follow
            && self.levels == other.levels
            && self.max_lines == other.max_lines
            && self.title == other.title
            && self.border == other.border
            && match (&self.on_select, &other.on_select) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

/// The fields a log line is a row of.
pub(crate) fn schema() -> Value {
    json!({
        "columns": [
            { "key": "time" },
            { "key": "level" },
            { "key": "text", "display": true },
        ],
        "menu": false,
        "actions": false,
        "status": false,
    })
}

/// `line`, the `n`th, as a row.
fn row_of(n: u64, line: &str) -> Value {
    let line = i3tui_content::text::printable(line);
    let read = parse(&line);
    json!({
        "key": n,
        "time": read.time,
        "level": read.level.name(),
        "text": read.text,
    })
}

impl LogView {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("down", &["j", "Down"], "the line below"),
        KeyAction::new("up", &["k", "Up"], "the line above, and stop following"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up, and stop following"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new(
            "page-up",
            &["PageUp", "Ctrl-b"],
            "a page up, and stop following",
        ),
        KeyAction::new("first", &["Home", "g g"], "the first line"),
        KeyAction::new("last", &["G", "End"], "the last line"),
        KeyAction::new("top", &["H"], "the top row in view"),
        KeyAction::new("middle", &["M"], "the middle row in view"),
        KeyAction::new("bottom", &["L"], "the bottom row in view"),
        KeyAction::new("centre", &["z z"], "scroll the row to the middle"),
        KeyAction::new("to-top", &["z t"], "scroll the row to the top"),
        KeyAction::new("to-bottom", &["z b"], "scroll the row to the bottom"),
        KeyAction::new("visual", &["v"], "choose the rows from here as you move"),
        KeyAction::new("yank", &["y"], "in visual mode, copy the rows chosen"),
        KeyAction::new("copy-row", &["y y"], "copy the row"),
        KeyAction::new("follow", &["f"], "follow new lines or not"),
        KeyAction::new("errors", &["e"], "show errors or not"),
        KeyAction::new("warnings", &["w"], "show warnings or not"),
        KeyAction::new("info", &["i"], "show info or not"),
        KeyAction::new("debug", &["d"], "show debug or not"),
        KeyAction::new("trace", &["t"], "show trace or not"),
        KeyAction::new("pick", &["Enter"], "pick the line"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("clear", &["Esc"], "show every level and clear the search"),
    ];

    /// These lines, read for their time and level.
    #[must_use]
    pub fn new(lines: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::from_source(Source::Lines(lines.into_iter().map(Into::into).collect()))
    }

    /// Lines as `stream` gives them.
    #[must_use]
    pub fn stream(stream: impl Stream<Item = String> + Send + 'static) -> Self {
        Self::from_source(Source::Stream(FeedSource::new(Box::pin(stream))))
    }

    /// Lines read from `reader` as they come, off the UI thread: a
    /// child's output, a socket, a file being written.
    #[must_use]
    pub fn reader(reader: impl Read + Send + 'static) -> Self {
        Self::from_source(Source::Reader(FeedSource::new(Box::new(BufReader::new(
            reader,
        )))))
    }

    /// Rows from a feed in `StreamTable`'s change format, each with a `level`, a
    /// `text` and perhaps a `time`. Keeping it under `max_lines` is the
    /// feed's.
    #[must_use]
    pub fn feed(feed: Feed) -> Self {
        Self::from_source(Source::Feed(feed))
    }

    fn from_source(source: Source) -> Self {
        Self {
            source,
            props: Props {
                feed: Feed::rows([]),
                follow: true,
                levels: Levels::ALL,
                max_lines: 100_000,
                title: None,
                border: Border::Auto,
                on_select: None,
            },
            common: Common::default(),
        }
    }

    /// Stays at the end as lines arrive. On by default.
    #[must_use]
    pub fn follow(mut self, follow: bool) -> Self {
        self.props.follow = follow;
        self
    }

    /// The levels shown. All by default.
    #[must_use]
    pub fn levels(mut self, levels: Levels) -> Self {
        self.props.levels = levels;
        self
    }

    /// Older lines are dropped past this many. 100,000 by default.
    #[must_use]
    pub fn max_lines(mut self, n: usize) -> Self {
        self.props.max_lines = n.clamp(1, i3tui_rows::MOST_ROWS);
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

    /// Called with the line the cursor moved to.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(&LogLine) + 'static) -> Self {
        self.props.on_select = Some(Rc::new(f));
        self
    }

    common_options!();
}

impl From<LogView> for Element {
    fn from(log: LogView) -> Self {
        let LogView {
            source,
            mut props,
            common,
        } = log;
        let max = props.max_lines;
        props.feed = match source {
            Source::Lines(lines) => {
                let skip = lines.len().saturating_sub(max);
                Feed::rows(
                    lines
                        .iter()
                        .enumerate()
                        .skip(skip)
                        .map(|(n, line)| row_of(u64::try_from(n).unwrap_or(u64::MAX), line)),
                )
            }
            Source::Stream(stream) => Feed::stream(Lines::new(Inner::Stream(stream), max)),
            Source::Reader(reader) => Feed::stream(Lines::new(Inner::Reader(reader), max)),
            Source::Feed(feed) => feed,
        };
        common.apply(element(imp::LogView, props))
    }
}

/// The longest line a log view keeps, from a reader or a stream. A
/// longer one is dropped and says so, so the lines kept cost at most
/// this many bytes each.
pub const LONGEST_LOG_LINE: usize = 64 << 10;

/// Where the lines are read from.
enum Inner {
    Stream(FeedSource<Pin<Box<dyn Stream<Item = String> + Send>>>),
    Reader(FeedSource<Box<dyn BufRead + Send>>),
}

/// Text lines as the rows' changes: each an upsert keyed by its number,
/// and the oldest removed in a batch once there are more than the most
/// kept, so dropping a line costs about the same as adding one.
struct Lines {
    stream: Option<Pin<Box<dyn Stream<Item = String> + Send>>>,
    reader: Option<Box<dyn BufRead + Send>>,
    source: Option<Inner>,
    next: u64,
    oldest: u64,
    most: u64,
    remove: Option<Value>,
}

impl Lines {
    fn new(source: Inner, most: usize) -> Self {
        Self {
            stream: None,
            reader: None,
            source: Some(source),
            next: 0,
            oldest: 0,
            most: u64::try_from(most).unwrap_or(u64::MAX),
            remove: None,
        }
    }

    /// The line read as a change, the oldest queued to go when there are
    /// too many.
    fn take(&mut self, line: &str) -> Value {
        let n = self.next;
        self.next += 1;
        // A sixteenth over the most before a batch goes, so each removal
        // is paid for by many lines.
        let slack = (self.most / 16).max(1);
        if self.next - self.oldest > self.most + slack {
            let to = self.next - self.most;
            let keys: Vec<u64> = (self.oldest..to).collect();
            self.oldest = to;
            self.remove = Some(json!({ "remove": keys }));
        }
        json!({ "upsert": [row_of(n, line)] })
    }
}

impl Stream for Lines {
    type Item = Value;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Value>> {
        let this = self.get_mut();
        if let Some(remove) = this.remove.take() {
            return Poll::Ready(Some(remove));
        }
        match this.source.take() {
            Some(Inner::Stream(s)) => this.stream = s.take_source(),
            Some(Inner::Reader(r)) => this.reader = r.take_source(),
            None => {}
        }
        if let Some(stream) = this.stream.as_mut() {
            // Bytes: a cap on a line kept.
            #[allow(clippy::disallowed_methods)]
            return match stream.as_mut().poll_next(cx) {
                Poll::Ready(Some(line)) if line.len() > LONGEST_LOG_LINE => {
                    Poll::Ready(Some(this.take("[a line too long to keep was dropped]")))
                }
                Poll::Ready(Some(line)) => Poll::Ready(Some(this.take(&line))),
                Poll::Ready(None) => Poll::Ready(None),
                Poll::Pending => Poll::Pending,
            };
        }
        if let Some(reader) = this.reader.as_mut() {
            // This runs on the feed's own thread, so a read may block.
            let mut line = Vec::new();
            return match i3tui_text::line::read_line(reader.as_mut(), &mut line, LONGEST_LOG_LINE) {
                Ok(crate::rows::LineRead::End) | Err(_) => Poll::Ready(None),
                Ok(crate::rows::LineRead::TooLong) => {
                    Poll::Ready(Some(this.take("[a line too long to keep was dropped]")))
                }
                Ok(crate::rows::LineRead::Line) => {
                    let line = String::from_utf8_lossy(&line);
                    Poll::Ready(Some(this.take(line.trim_end_matches(['\n', '\r']))))
                }
            };
        }
        Poll::Ready(None)
    }
}

mod imp {
    use i3tui_content::log::Level;
    use i3tui_kernel::{
        Callback, Component, Cx, Element, Handled, KeyCode, KeyEvent, KeyMode, Mods, MouseEvent,
        Stream, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_rows::{Model, Row};
    use i3tui_theme::Role;
    use ratatui_core::layout::Rect;
    use serde_json::{Value, json};

    use super::{LogLine, Props, schema};
    use crate::base::{Shrink, Skin, bold, put, put_fit};
    use crate::plot::{Boxed, Painted, keys_line};
    use crate::reading::{hit_style, put_marked, scrollbar};
    use crate::rows::{
        Ctl, Filter, Found, Host, Kept, Order, Tab, Taps, Wiring, find, settle, shown_order,
        use_rows,
    };
    use i3tui_text::cells::width;

    pub(super) struct LogView;

    /// What only a log view keeps.
    struct Own {
        follow: bool,
        follow_given: bool,
        levels: super::Levels,
        levels_given: super::Levels,
    }

    impl Host for Own {
        const TABS: &'static [Tab] = &[];

        fn order<'a>(
            &'a self,
            found: Option<&'a Found>,
            model: &'a mut Model,
        ) -> Box<dyn Order + 'a> {
            Box::new(shown_order(model, found))
        }

        fn key(ctl: &Ctl<Self>, key: &KeyEvent) -> Option<Handled> {
            if let Some(handled) = ctl.two_keys(key) {
                return Some(handled);
            }
            let none = key.mods.is_empty();
            let plain = none || key.mods == Mods::SHIFT;
            let control = key.mods == Mods::CTRL;
            let mut kept = ctl.kept.borrow_mut();
            // What leaves the end stops following, and the engine moves.
            // Drawn paused at once, whether or not the engine moves.
            let leaves = match key.code {
                KeyCode::Char('k' | 'v') | KeyCode::Up | KeyCode::PageUp | KeyCode::Home => none,
                // The second of `g g`: the first may be for `g t`.
                KeyCode::Char('g') => none && kept.g,
                KeyCode::Char('u' | 'b') => control,
                KeyCode::Char('H' | 'M') => plain,
                KeyCode::Char('n' | 'N') => plain && !kept.query.is_empty(),
                _ => false,
            };
            if leaves {
                kept.own.follow = false;
                drop(kept);
                ctl.redraw();
                return None;
            }
            if !none {
                return None;
            }
            match key.code {
                KeyCode::Char('f') => kept.own.follow = !kept.own.follow,
                KeyCode::Char(c @ ('e' | 'w' | 'i' | 'd' | 't')) => {
                    let level = Level::ALL
                        .into_iter()
                        .find(|l| l.letter() == c)
                        .unwrap_or(Level::Info);
                    kept.own.levels = kept.own.levels.toggled(level);
                    kept.win.fall_back(0);
                }
                KeyCode::Esc if kept.own.levels != super::Levels::ALL || !kept.query.is_empty() => {
                    kept.own.levels = super::Levels::ALL;
                    kept.query.clear();
                }
                // Sorting, actions and the menu aren't a log's.
                KeyCode::Char('s' | 'a' | 'm' | ' ') => return Some(Handled::No),
                _ => return None,
            }
            drop(kept);
            ctl.redraw();
            Some(Handled::Yes)
        }

        fn sort(_ctl: &Ctl<Self>) {}

        fn picked(_ctl: &Ctl<Self>, _key: &str) {}

        fn title(_kept: &Kept<Self>, row: &Row) -> String {
            text_of(row, "text")
        }

        fn menu_row(_ctl: &Ctl<Self>, _tab: Tab, _at: usize, _shift: Option<bool>) {}
    }

    fn text_of(row: &Row, field: &str) -> String {
        row.cells
            .get(field)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    }

    fn level_of(row: &Row) -> Level {
        row.cells
            .get("level")
            .and_then(Value::as_str)
            .and_then(Level::of_word)
            .unwrap_or(Level::Info)
    }

    fn line_of(row: &Row) -> LogLine {
        LogLine {
            time: row
                .cells
                .get("time")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned),
            level: level_of(row),
            text: text_of(row, "text"),
        }
    }

    impl Component for LogView {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::LogView::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let zone = skin.zone;
            let schema = schema();
            let wiring = Wiring {
                feed: &p.feed,
                id: None,
                schema: Some(&schema),
                // Its lines roll as they're read (`max_lines`).
                keep: None,
                buffer: Stream::default(),
                taps: &Taps::default(),
                events_to: None,
                on_event: None,
                on_pick: None,
            };
            let frame = use_rows(cx, &wiring, None, || Own {
                follow: p.follow,
                follow_given: p.follow,
                levels: p.levels,
                levels_given: p.levels,
            });
            let focused = frame.focus.shown();
            let title = p.title.clone();
            let boxed_title = {
                let kept = frame.kept.borrow();
                let mut t = title.clone().unwrap_or_default();
                if !kept.query.is_empty() {
                    t.push_str("  filtered");
                } else if kept.own.levels != super::Levels::ALL {
                    t.push_str("  ");
                    for level in Level::ALL.iter().filter(|l| kept.own.levels.shows(**l)) {
                        t.push(level.letter());
                        t.push(' ');
                    }
                    t.push_str("only");
                }
                t
            };
            let boxed = Boxed::new(cx, &skin, p.border, Some(&boxed_title));
            let area = frame.area;

            let mut guard = frame.fed.borrow_mut();
            let model = &mut guard.model;
            let mut guard_kept = frame.kept.borrow_mut();
            let st = &mut *guard_kept;
            if st.own.follow_given != p.follow {
                st.own.follow_given = p.follow;
                st.own.follow = p.follow;
            }
            if st.own.levels_given != p.levels {
                st.own.levels_given = p.levels;
                st.own.levels = p.levels;
            }
            // The levels shown are the engine's filter, kept up as lines
            // come like a search.
            let levels = st.own.levels;
            st.filter = (levels != super::Levels::ALL).then(|| {
                let shown = Level::ALL.iter().filter(|l| levels.shows(**l));
                let mut any_of: Vec<Value> = shown.map(|l| json!(l.name())).collect();
                if any_of.is_empty() {
                    // Every level off: no line's level is this.
                    any_of.push(Value::Null);
                }
                Filter {
                    path: vec!["level".to_owned()],
                    value: None,
                    any_of,
                    between: None,
                }
            });
            st.sort_model(model, false);
            let touched = model.take_touched();
            let zoned = crate::rows::Times {
                keys: vec!["time".to_owned()],
                zone,
            };
            find(model, st, &touched, &zoned);

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let typing = st.typing;
            let choosing = st.visual.is_some();
            let searching = typing || !st.query.is_empty();
            let bar = 1 + u16::from(searching);
            let rows_h = inner.height.saturating_sub(bar);
            let height = usize::from(rows_h);
            // Following, the cursor stays on the last line.
            if st.own.follow {
                let order = st.own.order(st.found.as_ref(), model);
                let n = order.len();
                if n > 0 {
                    st.win.go(&*order, n - 1);
                }
            }
            let (view, n, moved) = settle(st, model, None, height, 0);
            let top = usize::try_from(view.top.max(0)).unwrap_or(0);
            let scroll = n > height;
            let row_w = inner.width.saturating_sub(u16::from(scroll));
            let times = skin.bp >= Breakpoint::Sm;
            let query = st.query.to_lowercase();
            let hit = hit_style(&skin);
            let muted = skin.muted();
            for (place, y) in (top..n).zip(inner.y..inner.y + rows_h) {
                let row = match &st.found {
                    Some(found) => found.keys.get(place).and_then(|k| model.get(k)),
                    None => model.sorted_row(place),
                };
                let Some(row) = row else { continue };
                let rect = Rect::new(inner.x, y, row_w, 1);
                let cursor = place == view.cursor && !st.own.follow;
                if cursor {
                    // As a list's: the same glow, focused or not.
                    buf.set_style(rect, skin.cursor());
                    let mark = if skin.look.plain { ">" } else { "▌" };
                    put(buf, rect, inner.x, y, mark, 1, skin.ink(skin.glow()));
                }
                if choosing && st.checked.contains(&row.key) {
                    buf.set_style(rect, skin.cursor());
                }
                let mut x = inner.x + 1;
                let line = line_of(row);
                if times && let Some(time) = &line.time {
                    // In the zone shown, when it says where it was.
                    let time = crate::rows::time_text(&Value::from(time.as_str()), zone)
                        .unwrap_or_else(|| time.clone());
                    x += put(buf, rect, x, y, &format!("{time} "), row_w, muted);
                }
                let colour = match line.level {
                    Level::Error => skin.role(Role::Danger),
                    Level::Warn => skin.role(Role::Warning),
                    Level::Info => skin.role(Role::Info),
                    Level::Debug | Level::Trace => skin.role(Role::Muted),
                };
                let tag = skin.ink(colour).patch(bold());
                x += put(buf, rect, x, y, line.level.tag(), 5, tag);
                x += 1;
                let room = rect.right().saturating_sub(x + 1);
                if query.is_empty() {
                    put_fit(
                        buf,
                        rect,
                        (x, y),
                        &line.text,
                        room,
                        Shrink::End,
                        skin.text(),
                    );
                } else {
                    let marks = found(&line.text, &query);
                    let text = if width(&line.text).get() > room {
                        format!(
                            "{}…",
                            i3tui_text::cells::CellStr::new(&line.text)
                                .cut(room.saturating_sub(1))
                                .as_str()
                        )
                    } else {
                        line.text.clone()
                    };
                    put_marked(buf, rect, (x, y), &text, room, skin.text(), &marks, hit);
                }
            }
            if scroll {
                scrollbar(
                    buf,
                    Rect::new(inner.x, inner.y, inner.width, rows_h),
                    (n, top),
                    &skin,
                );
            }
            if inner.height > 0 {
                let y = inner.bottom() - 1;
                if searching {
                    let mut line = String::from("/ ");
                    line.push_str(&st.query);
                    let caret = if st.typing { "▏" } else { "" };
                    let typed_y = y.saturating_sub(1);
                    let used = put(
                        buf,
                        inner,
                        inner.x + 1,
                        typed_y,
                        &line,
                        inner.width,
                        skin.text(),
                    );
                    put(
                        buf,
                        inner,
                        inner.x + 1 + used,
                        typed_y,
                        caret,
                        1,
                        skin.ink(skin.glow()),
                    );
                    let count = format!("{n} of {} lines  ⏎ ⎋", model.len());
                    put(buf, inner, inner.x + 1, y, &count, inner.width, muted);
                } else {
                    let on: Vec<String> = Level::ALL
                        .iter()
                        .take(3)
                        .filter(|l| st.own.levels.shows(**l))
                        .map(|l| l.letter().to_string())
                        .collect();
                    let text = if st.own.follow {
                        format!("following  {}", on.join(" "))
                    } else {
                        "paused  f follows the end".to_owned()
                    };
                    let state = if st.own.follow {
                        muted
                    } else {
                        skin.ink(skin.role(Role::Warning))
                    };
                    put(buf, inner, inner.x + 1, y, &text, inner.width, state);
                    let keys = if skin.bp >= Breakpoint::Lg || inner.width >= 98 {
                        "jk f e w i d t / ⎋"
                    } else {
                        "f e w i / ⎋"
                    };
                    if skin.bp >= Breakpoint::Md {
                        let kx = inner.right().saturating_sub(width(keys).get() + 1);
                        keys_line(buf, inner, (kx, y), keys, &skin);
                    }
                }
            }
            let selected = moved.and_then(|key| model.get(&key)).map(line_of);
            drop(guard_kept);
            drop(guard);
            if let (Some(line), Some(f)) = (selected, &p.on_select) {
                f(&line);
            }
            // The engine tells a move by key: the line is read back here.
            let on_select = p.on_select.clone().map(|f| {
                let fed = std::rc::Rc::clone(&frame.fed);
                Callback::new(move |key: String| {
                    let line = fed.borrow().model.get(&key).map(line_of);
                    if let Some(line) = line {
                        f(&line);
                    }
                })
            });
            let ctl = frame.ctl(on_select.as_ref(), None, false);
            let (keys, wheel) = (ctl.clone(), ctl);
            leaf(painted)
                .focusable(true)
                .typing(typing)
                .key_mode(choosing.then_some(KeyMode::Visual))
                .on_key(move |key: &KeyEvent| keys.key(key))
                .on_mouse(move |mouse: &MouseEvent| {
                    let handled = wheel.wheel(mouse);
                    if handled == Handled::Yes && mouse.kind == i3tui_kernel::MouseKind::ScrollUp {
                        wheel.kept.borrow_mut().own.follow = false;
                    }
                    handled
                })
        }
    }

    /// Where `query` (lower case) is in `text`, case ignored, as byte
    /// ranges.
    #[allow(clippy::disallowed_methods)]
    fn found(text: &str, query: &str) -> Vec<(usize, usize)> {
        let lower = text.to_lowercase();
        if lower.len() != text.len() {
            return Vec::new();
        }
        lower
            .match_indices(query)
            .map(|(at, m)| (at, at + m.len()))
            .collect()
    }
}
