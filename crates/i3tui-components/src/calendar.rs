//! Calendar: a month, a week or an agenda with events in it. See
//! docs/components/calendar.md.
//!
//! Events are rows in `StreamTable`'s change format, keyed by their id and fed
//! the way a `StreamTable` is, so events from code and a live source take the
//! same path. Each day keeps the ids that fall on it, kept up as rows
//! change, so a frame only reads the days it draws.

use std::io::Read;
use std::rc::Rc;

use chrono::Weekday;
use futures_core::Stream;
use i3tui_fdc3::{Channel, Context};
use i3tui_kernel::{Coalesce, Element, element};
use i3tui_theme::Tone;
use serde_json::{Value, json};

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::date_picker::{Date, DateTime};
use crate::plot::{Broadcast, Given};
use crate::rows::{Feed, on_channel};
use i3tui_kernel::KeyAction;

/// The view a calendar shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    /// A month of days, a week to a row.
    #[default]
    Month,
    /// Seven columns of hours.
    Week,
    /// The events as a list, a day at a time.
    Agenda,
}

impl View {
    fn word(self) -> &'static str {
        match self {
            Self::Month => "MONTH",
            Self::Week => "WEEK",
            Self::Agenda => "AGENDA",
        }
    }
}

/// How an event's kind is drawn: a letter in the month, a word
/// elsewhere, and a colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    letter: String,
    word: String,
    paint: Paint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Paint {
    Muted,
    Tone(Tone),
    Rgb(u8, u8, u8),
}

impl Kind {
    /// A kind drawn as `letter` in the month and `word` elsewhere, muted
    /// until you give it a colour.
    #[must_use]
    pub fn new(letter: impl Into<String>, word: impl Into<String>) -> Self {
        Self {
            letter: letter.into(),
            word: word.into(),
            paint: Paint::Muted,
        }
    }

    /// Its colour, a tone of the colour code.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.paint = Paint::Tone(tone);
        self
    }

    /// Its colour, as red, green and blue.
    #[must_use]
    pub fn rgb(mut self, r: u8, g: u8, b: u8) -> Self {
        self.paint = Paint::Rgb(r, g, b);
        self
    }
}

/// The five kinds every calendar knows.
fn kinds() -> Vec<(String, Kind)> {
    vec![
        ("meeting".into(), Kind::new("M", "MEETING").tone(Tone::Info)),
        (
            "deadline".into(),
            Kind::new("D", "DEADLINE").tone(Tone::Alert),
        ),
        ("release".into(), Kind::new("R", "RELEASE").tone(Tone::Up)),
        (
            "focus".into(),
            Kind::new("F", "FOCUS").rgb(0xb4, 0x8c, 0xff),
        ),
        ("other".into(), Kind::new("O", "OTHER")),
    ]
}

/// One event: a title, a kind, and a time or a whole day.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    id: String,
    title: String,
    kind: String,
    start: Option<DateTime>,
    end: Option<DateTime>,
    date: Option<Date>,
    place: Option<String>,
    who: Option<String>,
}

impl Event {
    /// An event with an id of its own, a title and a kind's name, like
    /// `meeting`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            kind: kind.into(),
            start: None,
            end: None,
            date: None,
            place: None,
            who: None,
        }
    }

    /// When it starts and ends.
    #[must_use]
    pub fn at(mut self, start: DateTime, end: DateTime) -> Self {
        self.start = Some(start);
        self.end = Some(end);
        self
    }

    /// The whole of `date`, with no times.
    #[must_use]
    pub fn all_day(mut self, date: Date) -> Self {
        self.date = Some(date);
        self
    }

    /// Where it is.
    #[must_use]
    pub fn place(mut self, place: impl Into<String>) -> Self {
        self.place = Some(place.into());
        self
    }

    /// Who's in it.
    #[must_use]
    pub fn who(mut self, who: impl Into<String>) -> Self {
        self.who = Some(who.into());
        self
    }

    fn row(&self) -> Value {
        let time = |t: Option<DateTime>| t.map(|t| t.format("%Y-%m-%dT%H:%M").to_string());
        json!({
            "key": self.id,
            "title": self.title,
            "kind": self.kind,
            "start": time(self.start),
            "end": time(self.end),
            "date": self.date.map(|d| d.format("%Y-%m-%d").to_string()),
            "place": self.place,
            "who": self.who,
        })
    }
}

/// The cursor moved to an event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventSelected {
    /// The event's id.
    pub id: String,
}

impl Coalesce for EventSelected {}

/// An event was opened, with `Enter` or a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventOpened {
    /// The event's id.
    pub id: String,
}

/// The view, or the days it shows, changed. A source uses it to load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarRangeChanged {
    /// The view.
    pub view: View,
    /// The first day shown.
    pub from: Date,
    /// The last day shown.
    pub to: Date,
}

type MakeContext = Given<dyn Fn(Date, Date, &[String]) -> Context>;

/// A month, a week or an agenda with events in it.
pub struct Calendar {
    events: Vec<Event>,
    props: Props,
    channel: Option<Channel>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    feed: Feed,
    view: View,
    kinds: Rc<Vec<(String, Kind)>>,
    title: Option<String>,
    date: Option<Date>,
    today: Option<Date>,
    week_starts: Weekday,
    hours: (u8, u8),
    broadcast: Broadcast,
    context: Option<MakeContext>,
    border: Border,
}

impl Calendar {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("left", &["h", "Left"], "the day before"),
        KeyAction::new("right", &["l", "Right"], "the day after"),
        KeyAction::new("down", &["j", "Down"], "a week on, or the next event"),
        KeyAction::new("up", &["k", "Up"], "a week back, or the event before"),
        KeyAction::new(
            "month-back",
            &["H"],
            "a month back, a week in the week view",
        ),
        KeyAction::new("month-on", &["L"], "a month on, a week in the week view"),
        KeyAction::new("today", &["t"], "today").moves(),
        KeyAction::new("month", &["m"], "the month"),
        KeyAction::new("week", &["w"], "the week"),
        KeyAction::new("agenda", &["a"], "the agenda").moves(),
        KeyAction::new("view", &["v"], "the next view"),
        KeyAction::new("open", &["Enter"], "open the event, or the day's events"),
        KeyAction::new("close", &["Esc"], "close what's open"),
    ];

    fn of(view: View) -> Self {
        Self {
            events: Vec::new(),
            props: Props {
                feed: Feed::rows([]),
                view,
                kinds: Rc::new(kinds()),
                title: None,
                date: None,
                today: None,
                week_starts: Weekday::Sun,
                hours: (8, 18),
                broadcast: Broadcast::OnPick,
                context: None,
                border: Border::Auto,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// Opens on a month.
    #[must_use]
    pub fn month() -> Self {
        Self::of(View::Month)
    }

    /// Opens on a week of hours.
    #[must_use]
    pub fn week() -> Self {
        Self::of(View::Week)
    }

    /// Opens on the agenda.
    #[must_use]
    pub fn agenda() -> Self {
        Self::of(View::Agenda)
    }

    /// The events you hold.
    #[must_use]
    pub fn events(mut self, events: impl IntoIterator<Item = Event>) -> Self {
        self.events.extend(events);
        self
    }

    /// Events that arrive live, in `StreamTable`'s change format, keyed by id:
    /// rows with a `title`, a `kind`, a `start` and an `end`, or a
    /// `date` for a whole day.
    #[must_use]
    pub fn feed(mut self, feed: Feed) -> Self {
        self.props.feed = feed;
        self
    }

    /// Events as JSON lines, one change a line.
    #[must_use]
    pub fn json_lines(self, reader: impl Read + Send + 'static) -> Self {
        self.feed(Feed::json_lines(reader))
    }

    /// Events from a stream of changes.
    #[must_use]
    pub fn stream(self, stream: impl Stream<Item = Value> + Send + 'static) -> Self {
        self.feed(Feed::stream(stream))
    }

    /// A kind's letter, word and colour, by the name events give.
    #[must_use]
    pub fn kind(mut self, name: impl Into<String>, kind: Kind) -> Self {
        let name = name.into();
        let kinds = Rc::make_mut(&mut self.props.kinds);
        match kinds.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = kind,
            None => kinds.insert(kinds.len().saturating_sub(1), (name, kind)),
        }
        self
    }

    /// The name on the border.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// The day it opens on. Today by default.
    #[must_use]
    pub fn date(mut self, date: Date) -> Self {
        self.props.date = Some(date);
        self
    }

    /// The day marked as today. The clock's by default.
    #[must_use]
    pub fn today(mut self, date: Date) -> Self {
        self.props.today = Some(date);
        self
    }

    /// The first column. Sunday by default.
    #[must_use]
    pub fn week_starts(mut self, day: Weekday) -> Self {
        self.props.week_starts = day;
        self
    }

    /// The hours the week shows, from `from` up to `to`. 8 to 18 by
    /// default.
    #[must_use]
    pub fn hours(mut self, from: u8, to: u8) -> Self {
        let from = from.min(23);
        self.props.hours = (from, to.clamp(from + 1, 24));
        self
    }

    /// The FDC3 channel days go out and come in on.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    /// When a day goes out on the channel. On pick by default.
    #[must_use]
    pub fn broadcast(mut self, broadcast: Broadcast) -> Self {
        self.props.broadcast = broadcast;
        self
    }

    /// The context a day goes out as, from its first and last day and
    /// the ids of its events. An `fdc3.timeRange` by default.
    #[must_use]
    pub fn context(mut self, f: impl Fn(Date, Date, &[String]) -> Context + 'static) -> Self {
        self.props.context = Some(Given(Rc::new(f)));
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    common_options!();
}

impl From<Calendar> for Element {
    fn from(cal: Calendar) -> Self {
        let Calendar {
            events,
            mut props,
            channel,
            common,
        } = cal;
        if !events.is_empty() {
            props.feed = Feed::rows(events.iter().map(Event::row));
        }
        common.apply(on_channel(element(imp::Calendar, props), channel))
    }
}

mod imp {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, HashMap};
    use std::fmt::Write as _;
    use std::rc::Rc;

    use chrono::{Datelike, Days, NaiveTime, Timelike};
    use i3tui_fdc3::Context;
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, Stream,
        leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_rows::{Model, Row, Touched};
    use i3tui_theme::Role;
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::{Position, Rect};
    use ratatui_core::style::{Color, Style};
    use serde_json::{Value, json};

    use super::{CalendarRangeChanged, EventOpened, EventSelected, Kind, Paint, Props, View};
    use crate::base::{Shrink, Skin, bold, put, put_fit};
    use crate::date_picker::{Date, DateTime};
    use crate::heatmap::{DayPicked, DaySelected, day_of, months, week_of};
    use crate::plot::{Boxed, Broadcast, Painted, use_channel};
    use crate::rows::{Taps, use_feed};
    use i3tui_text::cells::width;

    pub(super) struct Calendar;

    /// One event as drawn.
    #[derive(Clone, Debug, PartialEq)]
    struct Ev {
        id: String,
        title: String,
        kind: String,
        start: Option<DateTime>,
        end: Option<DateTime>,
        day: Date,
        place: String,
        who: String,
    }

    impl Ev {
        fn of(row: &Row) -> Option<Self> {
            let text = |k: &str| match row.cells.get(k) {
                Some(Value::String(s)) => s.clone(),
                _ => String::new(),
            };
            let time = |k: &str| {
                let t = text(k);
                DateTime::parse_from_str(&t, "%Y-%m-%dT%H:%M")
                    .or_else(|_| DateTime::parse_from_str(&t, "%Y-%m-%dT%H:%M:%S"))
                    .ok()
            };
            let start = time("start");
            let day = start
                .map(|s| s.date())
                .or_else(|| Date::parse_from_str(&text("date"), "%Y-%m-%d").ok())?;
            Some(Self {
                id: row.key.clone(),
                title: text("title"),
                kind: text("kind"),
                start,
                end: time("end"),
                day,
                place: text("place"),
                who: text("who"),
            })
        }

        /// Sorts a day: whole days first, then by when they start.
        fn order(&self) -> (Option<NaiveTime>, String) {
            (self.start.map(|s| s.time()), self.id.clone())
        }

        fn time_text(&self) -> String {
            match self.start {
                Some(s) => s.format("%H:%M").to_string(),
                None => "all day".into(),
            }
        }

        fn length(&self) -> String {
            let (Some(s), Some(e)) = (self.start, self.end) else {
                return String::new();
            };
            let mins = (e - s).num_minutes().max(0);
            match (mins / 60, mins % 60) {
                (0, m) => format!("{m}m"),
                (h, 0) => format!("{h}h"),
                (h, m) => format!("{h}h{m:02}"),
            }
        }
    }

    /// The events, and each day's ids in order.
    #[derive(Default)]
    struct Kept {
        events: HashMap<String, Ev>,
        days: BTreeMap<Date, Vec<String>>,
    }

    impl Kept {
        fn remove(&mut self, id: &str) {
            if let Some(old) = self.events.remove(id)
                && let Some(ids) = self.days.get_mut(&old.day)
            {
                ids.retain(|i| i != id);
                if ids.is_empty() {
                    self.days.remove(&old.day);
                }
            }
        }

        fn put(&mut self, ev: Ev) {
            self.remove(&ev.id);
            let day = ev.day;
            let order = ev.order();
            self.events.insert(ev.id.clone(), ev);
            let ids = self.days.entry(day).or_default();
            let at = ids
                .iter()
                .position(|i| self.events.get(i).is_some_and(|e| e.order() > order))
                .unwrap_or(ids.len());
            ids.insert(at, order.1);
        }

        fn of_day(&self, day: Date) -> Vec<&Ev> {
            self.days
                .get(&day)
                .map(|ids| ids.iter().filter_map(|i| self.events.get(i)).collect())
                .unwrap_or_default()
        }
    }

    fn schema() -> Value {
        json!({"columns": [
            {"key": "title"}, {"key": "kind"}, {"key": "start"}, {"key": "end"},
            {"key": "date"}, {"key": "place"}, {"key": "who"},
        ]})
    }

    /// What the person is doing to it.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Looking {
        day: Option<Date>,
        view: Option<View>,
        /// The event the cursor is on in the day, once the day's picked.
        event: Option<usize>,
        /// The event the cursor was drawn on: its day, place and id.
        on: Option<(Date, usize, String)>,
        /// The event shown in its panel.
        open: Option<String>,
        /// The first hour row in the week, scrolled.
        hour: Option<u8>,
    }

    /// What a click lands on.
    #[derive(Clone, Debug, PartialEq)]
    enum Hit {
        Day(Date),
        Event(Date, usize),
        Back,
        On,
        Chip,
    }

    struct Ink<'a> {
        skin: &'a Skin,
        kinds: &'a [(String, Kind)],
    }

    impl Ink<'_> {
        fn kind(&self, name: &str) -> &Kind {
            let found = self.kinds.iter().find(|(n, _)| n == name);
            match found.or_else(|| self.kinds.iter().find(|(n, _)| n == "other")) {
                Some((_, k)) => k,
                None => &self.kinds[self.kinds.len() - 1].1,
            }
        }

        fn colour(&self, kind: &Kind) -> Color {
            match kind.paint {
                Paint::Muted => self.skin.role(Role::Muted),
                Paint::Tone(t) => self.skin.theme().tone(t, false).text.colour(),
                Paint::Rgb(r, g, b) => Color::Rgb(r, g, b),
            }
        }

        fn letter(&self, name: &str) -> Style {
            let kind = self.kind(name);
            if self.skin.look.plain {
                crate::base::focus_style()
            } else {
                self.skin.block(self.colour(kind))
            }
        }

        fn word(&self, name: &str) -> Style {
            self.skin.ink(self.colour(self.kind(name))).patch(bold())
        }
    }

    fn band(skin: &Skin) -> Style {
        if skin.look.plain {
            Style::new()
        } else {
            skin.ground(skin.band())
        }
    }

    fn today_style(skin: &Skin) -> Style {
        if skin.look.plain {
            crate::base::focus_style()
        } else {
            skin.block(skin.role(Role::Indicator))
        }
    }

    fn picked_style(skin: &Skin) -> Style {
        if skin.look.plain {
            crate::base::focus_style()
        } else {
            let white = Color::Rgb(0xff, 0xff, 0xff);
            Style::new().bg(white).fg(i3tui_theme::on(white))
        }
    }

    /// The top bar: the arrows, what's shown, and the view's chip.
    fn top_bar(
        buf: &mut Buffer,
        r: Rect,
        said: &str,
        view: View,
        skin: &Skin,
        hits: &mut Vec<(Rect, Hit)>,
    ) {
        let b = band(skin);
        buf.set_style(r, b);
        put(buf, r, r.x + 1, r.y, "<<", 2, b.patch(skin.text()));
        hits.push((Rect::new(r.x + 1, r.y, 2, 1), Hit::Back));
        let w = put(
            buf,
            r,
            r.x + 5,
            r.y,
            said,
            r.width.saturating_sub(5),
            b.patch(skin.text()).patch(bold()),
        );
        put(buf, r, r.x + 7 + w, r.y, ">>", 2, b.patch(skin.text()));
        hits.push((Rect::new(r.x + 7 + w, r.y, 2, 1), Hit::On));
        let chip = format!(" {} ", view.word());
        let cw = width(&chip).get();
        let x = r.right().saturating_sub(cw + 1);
        if x > r.x + 9 + w {
            let style = if skin.look.plain {
                crate::base::focus_style()
            } else {
                skin.block(skin.role(Role::Focused)).patch(bold())
            };
            put(buf, r, x, r.y, &chip, cw, style);
            hits.push((Rect::new(x, r.y, cw, 1), Hit::Chip));
        }
    }

    /// The bottom bar: what's picked in words, then the legend and keys
    /// where there's room.
    fn bottom_bar(
        buf: &mut Buffer,
        r: Rect,
        said: &str,
        tail: &[(String, String)],
        ink: &Ink<'_>,
        keys: &str,
    ) {
        let skin = ink.skin;
        let b = band(skin);
        buf.set_style(r, b);
        let mut x = r.x
            + 1
            + put(
                buf,
                r,
                r.x + 1,
                r.y,
                said,
                r.width.saturating_sub(1),
                b.patch(skin.text()),
            );
        if skin.bp >= Breakpoint::Md {
            for (name, word) in tail {
                let piece = 2 + width(word).get() + 2;
                if x + piece + 1 >= r.right() {
                    break;
                }
                x += 2;
                let kind = ink.kind(name);
                x += put(buf, r, x, r.y, &kind.letter, 1, ink.letter(name));
                x += put(
                    buf,
                    r,
                    x,
                    r.y,
                    &format!(" {word}"),
                    width(word).get() + 1,
                    b.patch(skin.muted()),
                );
            }
            let kw = width(keys).get();
            let kx = r.right().saturating_sub(kw + 1);
            if kx > x + 2 {
                put(buf, r, kx, r.y, keys, kw, b.patch(skin.muted()));
            }
        }
    }

    impl Component for Calendar {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Calendar::KEYS;

        #[allow(
            clippy::too_many_lines,
            clippy::many_single_char_names,
            clippy::similar_names
        )]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let fed = use_feed(
                cx,
                &p.feed,
                Some(&schema()),
                Stream::default(),
                &Taps::default(),
            );
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::default())))
                .borrow()
                .clone();
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let (desktop, heard) = use_channel(cx);
            let emit = cx.emitter();
            let me = cx.path().to_owned();
            let looking = cx.use_state(Looking::default);
            let mut look = looking.get();
            let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
            // The latest first hour the week can scroll to, as drawn.
            let last_first = std::cell::Cell::new(23u8);
            {
                let mut fed = fed.borrow_mut();
                let model: &mut Model = &mut fed.model;
                let mut st = kept.borrow_mut();
                match model.take_touched() {
                    Touched::All => {
                        *st = Kept::default();
                        model.resort();
                        for n in 0..model.len() {
                            if let Some(ev) = model.sorted_row(n).and_then(Ev::of) {
                                st.put(ev);
                            }
                        }
                    }
                    Touched::Rows(keys) => {
                        for key in keys {
                            match model.get(&key).and_then(Ev::of) {
                                Some(ev) => st.put(ev),
                                None => st.remove(&key),
                            }
                        }
                    }
                }
            }
            let today = p.today.unwrap_or_else(|| skin.zone.today());
            if let Some(day) = heard.as_ref().and_then(day_of) {
                look.day = Some(day);
                look.event = None;
                look.open = None;
            }
            let day = look.day.unwrap_or_else(|| p.date.unwrap_or(today));
            look.day = Some(day);
            let asked = look.view.unwrap_or(p.view);
            // A month of seven columns doesn't fit below `Sm`.
            let view = if asked == View::Month && skin.bp < Breakpoint::Sm {
                View::Agenda
            } else {
                asked
            };
            let range = match view {
                View::Month => {
                    let first = day.with_day(1).unwrap_or(day);
                    let start = week_of(first, p.week_starts);
                    let weeks = ((months(first, 1) - start).num_days() + 6) / 7;
                    (
                        start,
                        crate::date_picker::days_after(
                            start,
                            u64::try_from(weeks * 7 - 1).unwrap_or(41),
                        ),
                    )
                }
                View::Week => {
                    let start = week_of(day, p.week_starts);
                    (start, crate::date_picker::days_after(start, 6))
                }
                View::Agenda => (day, crate::date_picker::days_after(day, 31)),
            };
            cx.use_effect((view, range), move |(view, (from, to))| {
                emit.emit(CalendarRangeChanged {
                    view: *view,
                    from: *from,
                    to: *to,
                });
            });
            let st = kept.borrow();
            // The cursor stays on its event as others come and go before it.
            if let Some(i) = look.event {
                let ids: Vec<&String> = st.of_day(day).into_iter().map(|e| &e.id).collect();
                if let Some((d, at, id)) = &look.on
                    && (*d, *at) == (day, i)
                {
                    look.event = ids
                        .iter()
                        .position(|there| *there == id)
                        .or_else(|| ids.len().checked_sub(1).map(|last| i.min(last)));
                }
                look.on = look
                    .event
                    .and_then(|i| ids.get(i).map(|id| (day, i, (*id).clone())));
            } else {
                look.on = None;
            }
            let ink = Ink {
                skin: &skin,
                kinds: &p.kinds,
            };
            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let inner = boxed.draw(buf, buf.area, focused);
            let mut hits: Vec<(Rect, Hit)> = Vec::new();
            // The open event's panel: what's under it isn't clicked.
            let mut over: Option<Rect> = None;
            let legend: Vec<(String, String)> = p
                .kinds
                .iter()
                .filter(|(n, _)| n != "other")
                .map(|(n, k)| (n.clone(), k.word.to_lowercase()))
                .collect();
            let day_events = st.of_day(day);
            let count = day_events.len();
            let mut bottom = format!(
                "{}  {count} event{}",
                day.format("%a %-d %b %Y"),
                if count == 1 { "" } else { "s" }
            );
            if day == today {
                bottom.push_str("  TODAY");
            }
            if inner.height < 4 || inner.width < 10 {
                drop(st);
                return leaf(painted);
            }
            let top_r = Rect::new(inner.x, inner.y, inner.width, 1);
            let bottom_r = Rect::new(inner.x, inner.bottom() - 1, inner.width, 1);
            let body = Rect::new(inner.x, inner.y + 1, inner.width, inner.height - 2);
            match view {
                View::Month => {
                    let first = day.with_day(1).unwrap_or(day);
                    let start = week_of(first, p.week_starts);
                    let next = months(first, 1);
                    let weeks = u16::try_from(((next - start).num_days() + 6) / 7)
                        .unwrap_or(6)
                        .max(1);
                    top_bar(
                        buf,
                        top_r,
                        &day.format("%B %Y").to_string(),
                        View::Month,
                        &skin,
                        &mut hits,
                    );
                    // The weekdays.
                    let wd = Rect::new(body.x, body.y, body.width, 1);
                    buf.set_style(wd, band(&skin));
                    let col = (body.width.saturating_sub(1) / 7).max(3);
                    for d in 0..7u16 {
                        let name = (crate::date_picker::days_after(start, u64::from(d)))
                            .format("%a")
                            .to_string();
                        put(
                            buf,
                            wd,
                            body.x + 1 + d * col,
                            body.y,
                            &name,
                            col,
                            band(&skin).patch(skin.muted()).patch(bold()),
                        );
                    }
                    let grid_h = body.height.saturating_sub(1);
                    let week_h = (grid_h / weeks).max(1);
                    for w in 0..weeks {
                        for d in 0..7u16 {
                            let date = crate::date_picker::days_after(start, u64::from(w * 7 + d));
                            let x = body.x + 1 + d * col;
                            let y = body.y + 1 + w * week_h;
                            let cell = Rect::new(x, y, col, week_h).intersection(body);
                            if cell.is_empty() {
                                continue;
                            }
                            hits.push((cell, Hit::Day(date)));
                            let number = date.day().to_string();
                            let style = if date == day {
                                picked_style(&skin)
                            } else if date == today {
                                today_style(&skin)
                            } else if date.month() == first.month() {
                                skin.text()
                            } else {
                                skin.muted()
                            };
                            put(buf, cell, x, y, &number, col, style);
                            let evs = st.of_day(date);
                            let room = usize::from(week_h.saturating_sub(1));
                            let more = evs.len() > room;
                            let shown = if more {
                                room.saturating_sub(1)
                            } else {
                                evs.len()
                            };
                            // From the first, or as far on as the cursor is.
                            let picked = look.event.filter(|_| date == day);
                            let top = picked.map_or(0, |at| (at + 1).saturating_sub(shown));
                            let top = top.min(evs.len() - shown);
                            let from_top = evs.iter().enumerate().skip(top).take(shown);
                            for (row, (i, ev)) in from_top.enumerate() {
                                let ey = y + 1 + u16::try_from(row).unwrap_or(0);
                                let kind = ink.kind(&ev.kind);
                                let on = date == day && look.event == Some(i);
                                put(buf, cell, x, ey, &kind.letter, 1, ink.letter(&ev.kind));
                                let style = if on { skin.cursor() } else { skin.text() };
                                if on {
                                    buf.set_style(
                                        Rect::new(x + 1, ey, col.saturating_sub(1), 1)
                                            .intersection(cell),
                                        style,
                                    );
                                }
                                put_fit(
                                    buf,
                                    cell,
                                    (x + 2, ey),
                                    &ev.title,
                                    col.saturating_sub(3),
                                    Shrink::End,
                                    style,
                                );
                                hits.push((Rect::new(x, ey, col, 1), Hit::Event(date, i)));
                            }
                            if more {
                                let ey = y + 1 + u16::try_from(shown).unwrap_or(0);
                                put(
                                    buf,
                                    cell,
                                    x,
                                    ey,
                                    &format!("+{} more", evs.len() - shown),
                                    col.saturating_sub(1),
                                    skin.muted(),
                                );
                            }
                        }
                    }
                    bottom_bar(buf, bottom_r, &bottom, &legend, &ink, "hjkl H L t v");
                }
                View::Week => {
                    let start = week_of(day, p.week_starts);
                    let end = crate::date_picker::days_after(start, 6);
                    let said = format!("{} to {}", start.format("%-d"), end.format("%-d %b %Y"));
                    top_bar(buf, top_r, &said, View::Week, &skin, &mut hits);
                    let gutter = 6u16;
                    let col = (body.width.saturating_sub(gutter + 1) / 7).max(3);
                    let head = Rect::new(body.x, body.y, body.width, 1);
                    for d in 0..7u16 {
                        let date = crate::date_picker::days_after(start, u64::from(d));
                        let x = body.x + gutter + 1 + d * col;
                        let style = if date == day {
                            picked_style(&skin)
                        } else if date == today {
                            today_style(&skin)
                        } else {
                            skin.muted().patch(bold())
                        };
                        put(
                            buf,
                            head,
                            x,
                            body.y,
                            &date.format("%a %-d").to_string(),
                            col,
                            style,
                        );
                        hits.push((Rect::new(x, body.y, col, 1), Hit::Day(date)));
                    }
                    // The all-day events, in rows of their own over the hours:
                    // as many as the fullest day has, three at most.
                    let all_day = |date: Date| -> Vec<(usize, &Ev)> {
                        let evs = st.of_day(date).into_iter().enumerate();
                        evs.filter(|(_, ev)| ev.start.is_none()).collect()
                    };
                    let most = (0..7)
                        .map(|d| all_day(crate::date_picker::days_after(start, d)).len())
                        .max()
                        .unwrap_or(0);
                    let lanes = u16::try_from(most)
                        .unwrap_or(3)
                        .min(3)
                        .min(body.height.saturating_sub(2));
                    let grid = body.y + 1 + lanes;
                    let rows = body.height.saturating_sub(1 + lanes);
                    let (from_h, to_h) = p.hours;
                    let span = u16::from(to_h - from_h);
                    let last_top = 24u16.saturating_sub(rows.min(span).max(1));
                    last_first.set(u8::try_from(last_top).unwrap_or(23));
                    let first_hour = look.hour.unwrap_or(from_h).min(23);
                    let first_hour = u16::from(first_hour).min(last_top);
                    for r in 0..rows {
                        let hour = first_hour + r;
                        if hour >= 24 {
                            break;
                        }
                        put(
                            buf,
                            body,
                            body.x + 1,
                            grid + r,
                            &format!("{hour:02}:00"),
                            gutter,
                            skin.muted(),
                        );
                    }
                    let mut selected: Option<&Ev> = None;
                    if lanes > 0 {
                        put(
                            buf,
                            body,
                            body.x,
                            body.y + 1,
                            "all day",
                            gutter + 1,
                            skin.muted(),
                        );
                    }
                    for d in 0..7u16 {
                        let date = crate::date_picker::days_after(start, u64::from(d));
                        let x = body.x + gutter + 1 + d * col;
                        let evs = all_day(date);
                        // More than fit: scrolled to the cursor's.
                        let at = evs
                            .iter()
                            .position(|(i, _)| date == day && look.event == Some(*i));
                        let skip = at.map_or(0, |at| (at + 1).saturating_sub(usize::from(lanes)));
                        for ((i, ev), y) in evs.into_iter().skip(skip).zip(body.y + 1..grid) {
                            let on = date == day && look.event == Some(i);
                            if on {
                                selected = Some(ev);
                            }
                            let style = if on { skin.cursor() } else { skin.text() };
                            let cell = Rect::new(x, y, col.saturating_sub(1), 1);
                            buf.set_style(cell.intersection(body), style);
                            let kind = ink.kind(&ev.kind);
                            put(buf, body, x, y, &kind.letter, 1, ink.letter(&ev.kind));
                            let room = col.saturating_sub(3);
                            put_fit(buf, body, (x + 2, y), &ev.title, room, Shrink::End, style);
                            hits.push((cell, Hit::Event(date, i)));
                        }
                    }
                    for d in 0..7u16 {
                        let date = crate::date_picker::days_after(start, u64::from(d));
                        let x = body.x + gutter + 1 + d * col;
                        let mut evs: Vec<_> = st.of_day(date).into_iter().enumerate().collect();
                        // The cursor's last, over one that starts in its hour.
                        evs.sort_by_key(|(i, _)| date == day && look.event == Some(*i));
                        for (i, ev) in evs {
                            let Some(s) = ev.start else { continue };
                            let sh = u16::try_from(s.hour()).unwrap_or(0);
                            let eh = ev.end.map_or(sh + 1, |e| {
                                if e.date() > s.date() {
                                    return 24;
                                }
                                let h = u16::try_from(e.hour()).unwrap_or(0);
                                if e.minute() > 0 { h + 1 } else { h }
                            });
                            let on = date == day && look.event == Some(i);
                            if on {
                                selected = Some(ev);
                            }
                            for hour in sh..eh.max(sh + 1) {
                                let Some(r) = hour.checked_sub(first_hour).filter(|r| *r < rows)
                                else {
                                    continue;
                                };
                                let y = grid + r;
                                let cell = Rect::new(x, y, col.saturating_sub(1), 1);
                                let style = if on {
                                    skin.cursor()
                                } else if skin.look.plain {
                                    Style::new()
                                } else {
                                    skin.ground(
                                        skin.theme().blended(ink.colour(ink.kind(&ev.kind))),
                                    )
                                };
                                buf.set_style(cell.intersection(body), style);
                                if hour == sh {
                                    for at in cell.intersection(body).positions() {
                                        buf[at].set_symbol(" ");
                                    }
                                    let kind = ink.kind(&ev.kind);
                                    put(buf, body, x, y, &kind.letter, 1, ink.letter(&ev.kind));
                                    put_fit(
                                        buf,
                                        body,
                                        (x + 2, y),
                                        &ev.title,
                                        col.saturating_sub(3),
                                        Shrink::End,
                                        style,
                                    );
                                }
                                hits.push((cell, Hit::Event(date, i)));
                            }
                        }
                    }
                    let said = match selected {
                        Some(ev) => {
                            let mut said = format!(
                                "{}  {}  {}  {}",
                                ink.kind(&ev.kind).word,
                                ev.title,
                                ev.day.format("%a %-d %b"),
                                ev.time_text()
                            );
                            if let Some(end) = ev.end {
                                let _ = write!(said, " to {}", end.format("%H:%M"));
                            }
                            said
                        }
                        None => bottom.clone(),
                    };
                    bottom_bar(buf, bottom_r, &said, &[], &ink, "hjkl H L t v");
                }
                View::Agenda => {
                    top_bar(
                        buf,
                        top_r,
                        &day.format("%B %Y").to_string(),
                        View::Agenda,
                        &skin,
                        &mut hits,
                    );
                    let mut y = body.y;
                    // At `Xs` a strip of the week's days, the day picked lit.
                    if skin.bp < Breakpoint::Sm && body.height > 4 {
                        let start = week_of(day, p.week_starts);
                        let mut x = body.x + 1;
                        for d in 0..7u64 {
                            let date = crate::date_picker::days_after(start, d);
                            let n = format!("{:>2}", date.day()); // ascii: a day of the month
                            let style = if date == day {
                                picked_style(&skin)
                            } else if date == today {
                                today_style(&skin)
                            } else {
                                skin.muted()
                            };
                            put(buf, body, x, y, &n, 2, style);
                            hits.push((Rect::new(x, y, 2, 1), Hit::Day(date)));
                            x += 4;
                        }
                        y += 1;
                    }
                    let wide = skin.bp >= Breakpoint::Sm;
                    for (date, ids) in st.days.range(day..) {
                        if y >= body.bottom() {
                            break;
                        }
                        let mut head = date.format("%a %-d %b").to_string().to_uppercase();
                        if *date == today {
                            head.push_str("   TODAY");
                        }
                        put(
                            buf,
                            body,
                            body.x + 1,
                            y,
                            &head,
                            body.width,
                            skin.ink(skin.role(Role::Title)).patch(bold()),
                        );
                        y += 1;
                        // The cursor's event kept in view, past the first
                        // ones of a day too long for the pane.
                        let room = usize::from(body.bottom().saturating_sub(y));
                        let skip = look
                            .event
                            .filter(|_| *date == day)
                            .map_or(0, |i| (i + 1).saturating_sub(room.max(1)));
                        for (i, id) in ids.iter().enumerate().skip(skip) {
                            if y >= body.bottom() {
                                break;
                            }
                            let Some(ev) = st.events.get(id) else {
                                continue;
                            };
                            let on = *date == day && look.event == Some(i);
                            let row = Rect::new(body.x, y, body.width, 1);
                            if on {
                                buf.set_style(row, skin.cursor());
                                put(buf, body, body.x, y, "▌", 1, skin.cursor());
                            }
                            let base = if on { skin.cursor() } else { skin.text() };
                            let mut x = body.x + 2;
                            x += put(buf, body, x, y, &format!("{:<8}", ev.time_text()), 8, base); // ascii: a time
                            if wide {
                                let word = &ink.kind(&ev.kind).word;
                                x += put(
                                    buf,
                                    body,
                                    x,
                                    y,
                                    &i3tui_text::cells::CellStr::new(word).pad(10),
                                    10,
                                    if on { base } else { ink.word(&ev.kind) },
                                );
                            } else {
                                let kind = ink.kind(&ev.kind);
                                x += put(buf, body, x, y, &kind.letter, 1, ink.letter(&ev.kind));
                                x += 1;
                            }
                            let len = ev.length();
                            let room = body.right().saturating_sub(x + width(&len).get() + 2);
                            put_fit(buf, body, (x, y), &ev.title, room, Shrink::End, base);
                            put(
                                buf,
                                body,
                                body.right().saturating_sub(width(&len).get() + 1),
                                y,
                                &len,
                                width(&len).get(),
                                base.patch(skin.muted()),
                            );
                            hits.push((row, Hit::Event(*date, i)));
                            y += 1;
                        }
                    }
                    bottom_bar(buf, bottom_r, &bottom, &[], &ink, "jk H L t v");
                }
            }
            // The event opened, in a panel beside its day.
            if let Some(ev) = look.open.as_ref().and_then(|id| st.events.get(id)) {
                let kind = ink.kind(&ev.kind);
                let mut lines = vec![
                    (ev.title.clone(), skin.text().patch(bold())),
                    (kind.word.clone(), ink.word(&ev.kind)),
                    (
                        match (ev.start, ev.end) {
                            (Some(s), Some(e)) => format!(
                                "{}  {} to {}",
                                ev.day.format("%a %-d %b"),
                                s.format("%H:%M"),
                                e.format("%H:%M")
                            ),
                            (Some(s), None) => {
                                format!("{}  {}", ev.day.format("%a %-d %b"), s.format("%H:%M"))
                            }
                            _ => format!("{}  all day", ev.day.format("%a %-d %b")),
                        },
                        skin.text(),
                    ),
                ];
                if !ev.place.is_empty() {
                    lines.push((format!("where  {}", ev.place), skin.text()));
                }
                if !ev.who.is_empty() {
                    lines.push((format!("who    {}", ev.who), skin.text()));
                }
                lines.push(("Esc close".into(), skin.muted()));
                let w = lines
                    .iter()
                    .map(|(l, _)| width(l).get())
                    .max()
                    .unwrap_or(10)
                    .saturating_add(4)
                    .min(inner.width);
                let h = u16::try_from(lines.len()).unwrap_or(4) + 2;
                // Beside the event's cell, on whichever side has room.
                let near = hits
                    .iter()
                    .find(|(_, hit)| matches!(hit, Hit::Event(d, i) if *d == ev.day && look.event == Some(*i)))
                    .map_or(body, |(r, _)| *r);
                let x = if near.right() + w <= inner.right() {
                    near.right()
                } else {
                    near.x.saturating_sub(w).max(inner.x)
                };
                let y = near.y.min(inner.bottom().saturating_sub(h));
                let panel = Rect::new(x, y, w, h).intersection(inner);
                over = Some(panel);
                let ground = if skin.look.plain {
                    Style::new()
                } else {
                    skin.ground(skin.shade())
                };
                buf.set_style(panel, ground);
                for yy in panel.top()..panel.bottom() {
                    for xx in panel.left()..panel.right() {
                        if let Some(c) = buf.cell_mut((xx, yy)) {
                            c.set_symbol(" ");
                        }
                    }
                }
                let edge = skin.ink(skin.glow()).patch(ground);
                for yy in panel.top()..panel.bottom() {
                    put(buf, panel, panel.x, yy, "▏", 1, edge);
                    put(buf, panel, panel.right() - 1, yy, "▕", 1, edge);
                }
                for (i, (line, style)) in lines.iter().enumerate() {
                    let yy = panel.y + 1 + u16::try_from(i).unwrap_or(0);
                    put(
                        buf,
                        panel,
                        panel.x + 2,
                        yy,
                        line,
                        panel.width.saturating_sub(4),
                        style.patch(ground),
                    );
                }
            }
            drop(st);
            if look != looking.get() {
                looking.set(look.clone());
            }

            let kept_h = Rc::clone(&kept);
            let broadcast = p.broadcast;
            let make = p.context.clone();
            let week_starts = p.week_starts;
            let send = {
                let desktop = desktop.clone();
                move |day: Date, ids: &[String]| {
                    let (from, to) = if view == View::Week {
                        let start = week_of(day, week_starts);
                        (start, crate::date_picker::days_after(start, 6))
                    } else {
                        (day, day)
                    };
                    let context = if let Some(f) = &make {
                        Some((f.0)(from, to, ids))
                    } else {
                        let next = to.succ_opt().unwrap_or(to);
                        Context::from_json(json!({
                            "type": "fdc3.timeRange",
                            "startTime": format!("{}T00:00:00Z", from.format("%Y-%m-%d")),
                            "endTime": format!("{}T00:00:00Z", next.format("%Y-%m-%d")),
                        }))
                        .ok()
                    };
                    if let Some(context) = context {
                        desktop.broadcast(context);
                    }
                }
            };
            let count_of = {
                let kept = Rc::clone(&kept);
                move |day: Date| kept.borrow().days.get(&day).map_or(0, Vec::len) as u64
            };
            let ids_of = {
                let kept = Rc::clone(&kept);
                move |day: Date| kept.borrow().days.get(&day).cloned().unwrap_or_default()
            };
            let select = {
                let (send, count_of, me) = (send.clone(), count_of.clone(), me.clone());
                let ids_of = ids_of.clone();
                move |day: Date| {
                    emit.emit_latest(DaySelected {
                        date: day,
                        count: count_of(day),
                        from: me.clone(),
                    });
                    if broadcast == Broadcast::OnSelect {
                        send(day, &ids_of(day));
                    }
                }
            };
            let pick = {
                let (send, count_of) = (send.clone(), count_of.clone());
                move |day: Date| {
                    emit.emit(DayPicked {
                        date: day,
                        count: count_of(day),
                        from: me.clone(),
                    });
                    if broadcast != Broadcast::Never {
                        send(day, &ids_of(day));
                    }
                }
            };
            let event_id = move |day: Date, i: usize| -> Option<String> {
                kept_h
                    .borrow()
                    .days
                    .get(&day)
                    .and_then(|ids| ids.get(i).cloned())
            };
            let hours_from = p.hours.0;
            let last_first_k = last_first.get();
            let kept_a = Rc::clone(&kept);
            let (select_k, pick_k, event_k, count_k) = (
                select.clone(),
                pick.clone(),
                event_id.clone(),
                count_of.clone(),
            );
            let on_key = move |key: &KeyEvent| {
                if !key.mods.is_empty() && key.mods != Mods::SHIFT {
                    return Handled::No;
                }
                let mut look = looking.get();
                let at = look.day.unwrap_or(today);
                let n = usize::try_from(count_k(at)).unwrap_or(0);
                let mut to: Option<Date> = None;
                // The agenda's `j` and `k` run on through the days.
                if view == View::Agenda
                    && matches!(
                        key.code,
                        KeyCode::Char('j' | 'k') | KeyCode::Down | KeyCode::Up
                    )
                {
                    let down = matches!(key.code, KeyCode::Char('j') | KeyCode::Down);
                    let days = &kept_a.borrow().days;
                    let next = match (look.event, down) {
                        (Some(i), true) if i + 1 < n => Some((at, i + 1)),
                        (None, true) if n > 0 => Some((at, 0)),
                        (Some(i), false) if i > 0 => Some((at, i - 1)),
                        (_, true) => days
                            .range(at.succ_opt().unwrap_or(at)..)
                            .next()
                            .map(|(d, _)| (*d, 0)),
                        (_, false) => days
                            .range(..at)
                            .next_back()
                            .map(|(d, ids)| (*d, ids.len().saturating_sub(1))),
                    };
                    if let Some((d, i)) = next {
                        if d != at {
                            select_k(d);
                        }
                        look.day = Some(d);
                        look.event = Some(i);
                        look.open = None;
                        if let Some(id) = days.get(&d).and_then(|ids| ids.get(i)) {
                            emit.emit_latest(EventSelected { id: id.clone() });
                        }
                    }
                    let open = look.open.is_some();
                    looking.set(look);
                    return if open { Handled::stay() } else { Handled::Yes };
                }
                match (key.code, look.event) {
                    (KeyCode::Esc, _) if look.open.is_some() => look.open = None,
                    (KeyCode::Esc, Some(_)) => look.event = None,
                    (KeyCode::Char('j') | KeyCode::Down, Some(i))
                        if view != View::Month || i + 1 < n =>
                    {
                        if i + 1 >= n {
                            return if look.open.is_some() {
                                Handled::stay()
                            } else {
                                Handled::edge()
                            };
                        }
                        look.event = Some(i + 1);
                    }
                    (KeyCode::Char('k') | KeyCode::Up, Some(i)) if i > 0 => {
                        look.event = Some(i - 1);
                    }
                    (KeyCode::Enter, Some(i)) => {
                        if let Some(id) = event_k(at, i) {
                            emit.emit(EventOpened { id: id.clone() });
                            look.open = Some(id);
                        }
                    }
                    (KeyCode::Enter, None) => {
                        pick_k(at);
                        if n > 0 {
                            look.event = Some(0);
                            if let Some(id) = event_k(at, 0) {
                                emit.emit_latest(EventSelected { id });
                            }
                        }
                    }
                    (KeyCode::Char('h') | KeyCode::Left, _) => to = at.pred_opt(),
                    (KeyCode::Char('l') | KeyCode::Right, _) => to = at.succ_opt(),
                    (KeyCode::Char('j') | KeyCode::Down, _) => match view {
                        View::Week => {
                            // No further than the week can scroll, so the
                            // first `k` after scrolls back.
                            let most = last_first_k;
                            look.hour =
                                Some(look.hour.unwrap_or(hours_from).saturating_add(1).min(most));
                        }
                        _ => to = at.checked_add_days(Days::new(7)),
                    },
                    (KeyCode::Char('k') | KeyCode::Up, _) => match view {
                        View::Week => {
                            look.hour = Some(look.hour.unwrap_or(hours_from).saturating_sub(1));
                        }
                        _ => to = at.checked_sub_days(Days::new(7)),
                    },
                    (KeyCode::Char('H'), _) => {
                        to = if view == View::Week {
                            at.checked_sub_days(Days::new(7))
                        } else {
                            Some(months(at, -1))
                        };
                    }
                    (KeyCode::Char('L'), _) => {
                        to = if view == View::Week {
                            at.checked_add_days(Days::new(7))
                        } else {
                            Some(months(at, 1))
                        };
                    }
                    (KeyCode::Char('t'), _) => to = Some(today),
                    (KeyCode::Char('m'), _) => look.view = Some(View::Month),
                    (KeyCode::Char('w'), _) => look.view = Some(View::Week),
                    (KeyCode::Char('a'), _) => look.view = Some(View::Agenda),
                    (KeyCode::Char('v'), _) => {
                        look.view = Some(match view {
                            View::Month => View::Week,
                            View::Week => View::Agenda,
                            View::Agenda => View::Month,
                        });
                    }
                    _ => return Handled::No,
                }
                if let Some(i) = look.event
                    && let Some(id) = event_k(at, i)
                {
                    emit.emit_latest(EventSelected { id });
                }
                if let Some(day) = to.filter(|d| *d != at) {
                    look.day = Some(day);
                    look.event = None;
                    look.open = None;
                    select_k(day);
                }
                looking.set(look);
                Handled::Yes
            };
            let hits = Rc::new(hits);
            let on_mouse = move |mouse: &MouseEvent| {
                let mut look = looking.get();
                let at = look.day.unwrap_or(today);
                match mouse.kind {
                    MouseKind::Down => {
                        let (Some(x), Some(y)) =
                            (mouse.x.checked_sub(area.x), mouse.y.checked_sub(area.y))
                        else {
                            return Handled::No;
                        };
                        if over.is_some_and(|r| r.contains(Position::new(x, y))) {
                            return Handled::Yes;
                        }
                        let hit = hits
                            .iter()
                            .rev()
                            .find(|(r, _)| r.contains(Position::new(x, y)))
                            .map(|(_, h)| h.clone());
                        match hit {
                            Some(Hit::Day(d)) => {
                                look.day = Some(d);
                                look.event = None;
                                look.open = None;
                                select(d);
                                pick(d);
                            }
                            Some(Hit::Event(d, i)) => {
                                look.day = Some(d);
                                look.event = Some(i);
                                if let Some(id) = event_id(d, i) {
                                    emit.emit(EventOpened { id: id.clone() });
                                    look.open = Some(id);
                                }
                            }
                            Some(Hit::Back | Hit::On) => {
                                let by = if hit == Some(Hit::Back) { -1 } else { 1 };
                                let to = months(at, by);
                                look.day = Some(to);
                                look.event = None;
                                look.open = None;
                                select(to);
                            }
                            Some(Hit::Chip) => {
                                look.view = Some(match view {
                                    View::Month => View::Week,
                                    View::Week => View::Agenda,
                                    View::Agenda => View::Month,
                                });
                            }
                            None => return Handled::No,
                        }
                    }
                    MouseKind::ScrollUp | MouseKind::ScrollDown => {
                        let back = mouse.kind == MouseKind::ScrollUp;
                        let month = mouse.mods.contains(Mods::SHIFT);
                        let to = match (month, back) {
                            (true, true) => months(at, -1),
                            (true, false) => months(at, 1),
                            (false, true) => at.checked_sub_days(Days::new(7)).unwrap_or(at),
                            (false, false) => at.checked_add_days(Days::new(7)).unwrap_or(at),
                        };
                        look.day = Some(to);
                        look.event = None;
                        look.open = None;
                        select(to);
                    }
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .on_mouse(on_mouse)
        }
    }
}
