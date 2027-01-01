//! `DatePicker`: a day, a day and a time, or a range of days, from a
//! calendar. See docs/forms/date-picker.md.

use std::marker::PhantomData;

use chrono::{Datelike, Months, NaiveTime, TimeDelta};
use i3tui_kernel::{Callback, Element, element};
use i3tui_theme::Variant;

use crate::base::{Common, common_options};
use i3tui_kernel::KeyAction;

/// A day on the calendar.
pub type Date = chrono::NaiveDate;

/// A day and a time of it.
pub type DateTime = chrono::NaiveDateTime;

/// A day a host sent, written `2026-12-22`.
fn day_of(value: &serde_json::Value) -> Option<Date> {
    Date::parse_from_str(value.as_str()?.trim(), "%Y-%m-%d").ok()
}

/// A [`DatePicker`] of one day.
#[derive(Clone, Copy, Debug)]
pub struct Day;

/// A [`DatePicker`] of a first and a last day.
#[derive(Clone, Copy, Debug)]
pub struct Days;

/// One widget for a day, a day and a time, or a range of days.
#[derive(Clone)]
pub struct DatePicker<M = Day> {
    props: Props,
    common: Common,
    mode: PhantomData<M>,
}

#[derive(Clone, PartialEq)]
struct Props {
    from: Date,
    to: Option<Date>,
    label: Option<String>,
    time: bool,
    step: u8,
    min: Option<Date>,
    max: Option<Date>,
    variant: Variant,
    on_day: Option<Callback<Date>>,
    on_days: Option<Callback<(Date, Date)>>,
    on_time: Option<Callback<DateTime>>,
}

impl Props {
    fn new(from: Date, to: Option<Date>) -> Self {
        Self {
            from,
            to,
            label: None,
            time: false,
            step: 5,
            min: None,
            max: None,
            variant: Variant::Primary,
            on_day: None,
            on_days: None,
            on_time: None,
        }
    }
}

/// `n` days after `date`, held at the last date there is instead of
/// panicking. Date arithmetic in the components goes through this and
/// [`days_before`].
pub(crate) fn days_after(date: Date, n: u64) -> Date {
    date.checked_add_days(chrono::Days::new(n))
        .unwrap_or(Date::MAX)
}

/// `n` days before `date`, held at the first date there is.
pub(crate) fn days_before(date: Date, n: u64) -> Date {
    date.checked_sub_days(chrono::Days::new(n))
        .unwrap_or(Date::MIN)
}

/// Today, by the local clock.
#[must_use]
pub fn today() -> Date {
    chrono::Local::now().date_naive()
}

impl DatePicker<Day> {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("pick", &["Enter"], "open it, or pick the day"),
        KeyAction::new(
            "range-pick",
            &["Space"],
            "open it, or pick an end of the range",
        ),
        KeyAction::new(
            "left",
            &["h", "Left"],
            "the day before, a month on the months",
        ),
        KeyAction::new(
            "right",
            &["l", "Right"],
            "the day after, a month on the months",
        ),
        KeyAction::new("up", &["k", "Up"], "a week back, four months on the months"),
        KeyAction::new(
            "down",
            &["j", "Down"],
            "a week on, four months on the months",
        ),
        KeyAction::new(
            "back",
            &["H", "PageUp"],
            "a month back, a year on the months",
        ),
        KeyAction::new("on", &["L", "PageDown"], "a month on, a year on the months"),
        KeyAction::new("today", &["t"], "today"),
        KeyAction::new("months", &["m"], "pick by month"),
        KeyAction::new("last-day", &["d"], "the last day, as a range"),
        KeyAction::new("last-week", &["w"], "the last week, as a range"),
        KeyAction::new("last-month", &["M"], "the last 30 days, as a range"),
        KeyAction::new("close", &["Esc"], "close it, or drop the range's start"),
    ];

    /// A picker with `day` chosen.
    #[must_use]
    pub fn new(day: Date) -> Self {
        Self {
            props: Props::new(day, None),
            common: Common::default(),
            mode: PhantomData,
        }
    }

    /// Called with the day picked.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(Date) + 'static) -> Self {
        self.props.on_day = Some(Callback::new(f));
        self
    }

    /// Called with the day and the time picked, when time is on.
    #[must_use]
    pub fn on_time(mut self, f: impl Fn(DateTime) + 'static) -> Self {
        self.props.on_time = Some(Callback::new(f));
        self
    }

    /// `Enter` on a day goes on to the time.
    #[must_use]
    pub fn time(mut self, time: bool) -> Self {
        self.props.time = time;
        self
    }

    /// Minutes between the times offered. 5 by default.
    #[must_use]
    pub fn step(mut self, minutes: u8) -> Self {
        self.props.step = minutes.clamp(1, 60);
        self
    }
}

impl DatePicker<Days> {
    /// A picker with the days from `from` to `to` chosen.
    #[must_use]
    pub fn range(from: Date, to: Date) -> Self {
        Self {
            props: Props::new(from.min(to), Some(to.max(from))),
            common: Common::default(),
            mode: PhantomData,
        }
    }

    /// Called with the first and last day once both are picked.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn((Date, Date)) + 'static) -> Self {
        self.props.on_days = Some(Callback::new(f));
        self
    }
}

impl<M> DatePicker<M> {
    /// Text above the calendar, or the field.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Days before this are muted and skipped.
    #[must_use]
    pub fn min(mut self, day: Date) -> Self {
        self.props.min = Some(day);
        self
    }

    /// Days after this are muted and skipped.
    #[must_use]
    pub fn max(mut self, day: Date) -> Self {
        self.props.max = Some(day);
        self
    }

    /// The chosen day's colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    common_options!();
}

impl<M> From<DatePicker<M>> for Element {
    fn from(picker: DatePicker<M>) -> Self {
        picker.common.apply(element(imp::DatePicker, picker.props))
    }
}

/// The first and last days a picker with no `min` or `max` goes to: a year
/// of other than four digits does not read back as a date.
const YEAR_1: Option<Date> = Date::from_ymd_opt(1, 1, 1);
const YEAR_9999: Option<Date> = Date::from_ymd_opt(9999, 12, 31);

/// `day` moved by `n` days, kept on the calendar.
fn add_days(day: Date, n: i64) -> Date {
    day.checked_add_signed(TimeDelta::days(n)).unwrap_or(day)
}

/// `day` moved by `n` months, the same day of the month where it can
/// be, so the 31st goes to the 30th in a shorter month.
fn add_months(day: Date, n: i32) -> Date {
    let by = Months::new(n.unsigned_abs());
    if n >= 0 {
        day.checked_add_months(by)
    } else {
        day.checked_sub_months(by)
    }
    .unwrap_or(day)
}

/// The first of `day`'s month.
fn first_of(day: Date) -> Date {
    day.with_day(1).unwrap_or(day)
}

/// `t` moved by `minutes`, round the clock.
fn add_minutes(t: NaiveTime, minutes: i64) -> NaiveTime {
    t.overflowing_add_signed(TimeDelta::minutes(minutes)).0
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A month's grid is this wide: seven days of three cells, less one.
const GRID: u16 = 20;

/// A month in its box is this wide.
const BOXED: u16 = GRID + 4;

/// The field a narrow picker shows, which opens the calendar.
const FIELD: i3tui_kernel::PartId = i3tui_kernel::PartId::named("field");

mod draw {
    use chrono::{Datelike, NaiveTime, Timelike};
    use i3tui_kernel::{Canvas, Draw, DrawCx, Limits, PartId, Size};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Modifier, Style};

    use super::{Date, GRID, MONTHS, add_days, add_months, first_of};
    use crate::base::write;
    use i3tui_text::cells::width;

    /// How a calendar's parts are drawn.
    #[derive(Clone, Debug, PartialEq)]
    pub(super) struct Look {
        pub(super) text: Style,
        pub(super) muted: Style,
        pub(super) bar: Style,
        pub(super) chosen: Style,
        pub(super) between: Style,
        pub(super) focus: Style,
    }

    /// Where a click on a face landed.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Hit {
        Back,
        On,
        Title,
        Day(Date),
        Month(u32),
        Hour,
        Minute,
    }

    /// The bar's `<<`.
    const BACK: PartId = PartId::named("back");
    /// The bar's `>>`.
    const ON: PartId = PartId::named("on");
    /// The bar's title, between the two.
    const TITLE: PartId = PartId::named("title");
    /// A day, indexed by its month's place in the row times 32 plus its
    /// day of the month.
    const DAY: &str = "day";
    /// A month of a year, indexed from 1.
    const MONTH: &str = "month";
    /// The clock's hour column.
    const HOUR: PartId = PartId::named("hour");
    /// The clock's minute column.
    const MINUTE: PartId = PartId::named("minute");

    /// What a click on `part` does, the first month of the row starting
    /// on `first`.
    pub(super) fn hit_of(part: PartId, first: Date) -> Option<Hit> {
        Some(match part {
            BACK => Hit::Back,
            ON => Hit::On,
            TITLE => Hit::Title,
            HOUR => Hit::Hour,
            MINUTE => Hit::Minute,
            PartId { name: DAY, index } => {
                let start = first_of(add_months(first, i32::try_from(index / 32).ok()?));
                Hit::Day(start.with_day(index % 32)?)
            }
            PartId { name: MONTH, index } => Hit::Month(index),
            _ => return None,
        })
    }

    /// One month: its name in a bar, the weekdays, the weeks.
    #[derive(Clone, Debug, PartialEq)]
    pub(super) struct Month {
        pub(super) start: Date,
        /// Its place in the row of months, for its days' parts.
        pub(super) index: u32,
        pub(super) cursor: Option<Date>,
        pub(super) from: Date,
        pub(super) to: Option<Date>,
        pub(super) today: Date,
        pub(super) min: Option<Date>,
        pub(super) max: Option<Date>,
        pub(super) look: Look,
    }

    /// The bar across the top: `<<`, a title in the middle, `>>`. Each
    /// is a part, the arrows three cells wide.
    fn bar(c: &mut Canvas<'_>, title: &str, look: &Look) {
        let w = c.area().width;
        let _ = c.part(BACK, Rect::new(0, 0, 3, 1));
        let _ = c.part(TITLE, Rect::new(3, 0, w.saturating_sub(6), 1));
        let _ = c.part(ON, Rect::new(w.saturating_sub(3), 0, 3, 1));
        c.style(Rect::new(0, 0, w, 1), look.bar);
        write(c, (0, 0), "<<", 2, look.bar);
        let tw = width(title).get();
        write(c, (w.saturating_sub(tw) / 2, 0), title, tw, look.bar);
        write(c, (w.saturating_sub(2), 0), ">>", 2, look.bar);
    }

    impl Month {
        fn off(&self, day: Date) -> bool {
            self.min.is_some_and(|m| day < m) || self.max.is_some_and(|m| day > m)
        }
    }

    impl Draw for Month {
        fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
            let area = c.area();
            if area.height < 2 || area.width < GRID {
                return;
            }
            let start = first_of(self.start);
            let title = format!("{} {}", MONTHS[start.month0() as usize], start.year());
            bar(c, &title, &self.look);
            write(c, (0, 1), "Mo Tu We Th Fr Sa Su", GRID, self.look.muted);
            let lead = u16::try_from(start.weekday().num_days_from_monday()).unwrap_or(0);
            let mut day = start;
            let mut slot = lead;
            while day.month() == start.month() {
                let (week, col) = (slot / 7, slot % 7);
                let y = 2 + week;
                let x = col * 3;
                let mut style = if self.off(day) {
                    self.look.muted
                } else {
                    self.look.text
                };
                let end = self.to.unwrap_or(self.from);
                if day == self.from || day == end {
                    style = style.patch(self.look.chosen);
                } else if self.to.is_some() && day > self.from && day < end {
                    style = style.patch(self.look.between);
                }
                if day == self.today {
                    style = style.add_modifier(Modifier::UNDERLINED);
                }
                if cx.focused() && Some(day) == self.cursor {
                    style = style.patch(self.look.focus);
                }
                let index = self.index * 32 + day.day();
                let mut cell = c.part(PartId::new(DAY, index), Rect::new(x, y, 3, 1));
                write(&mut cell, (0, 0), &format!("{:>2}", day.day()), 2, style); // ascii: a day
                day = add_days(day, 1);
                slot += 1;
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            limits.clamp(Size {
                width: GRID,
                height: 8,
            })
        }
    }

    /// A year's months to pick from.
    #[derive(Clone, Debug, PartialEq)]
    pub(super) struct Year {
        pub(super) cursor: Date,
        pub(super) look: Look,
    }

    impl Draw for Year {
        fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
            let area = c.area();
            if area.height < 4 || area.width < GRID {
                return;
            }
            bar(c, &self.cursor.year().to_string(), &self.look);
            for (i, name) in MONTHS.iter().enumerate() {
                let (row, col) = (i / 4, i % 4);
                let x = u16::try_from(col * 5).unwrap_or(0);
                let y = 1 + u16::try_from(row).unwrap_or(0);
                let on = i == self.cursor.month0() as usize;
                let style = if on && cx.focused() {
                    self.look.text.patch(self.look.focus)
                } else if on {
                    self.look.text.patch(self.look.chosen)
                } else {
                    self.look.text
                };
                let index = u32::try_from(i).unwrap_or(0) + 1;
                let mut cell = c.part(PartId::new(MONTH, index), Rect::new(x, y, 5, 1));
                write(&mut cell, (0, 0), &name[..3], 3, style);
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            limits.clamp(Size {
                width: GRID,
                height: 4,
            })
        }
    }

    /// A day's time: the hour and the minute in two columns, the ones
    /// before and after faint above and below.
    #[derive(Clone, Debug, PartialEq)]
    pub(super) struct Clock {
        pub(super) day: Date,
        pub(super) time: NaiveTime,
        pub(super) step: u32,
        /// The minute column has the keys, else the hour's.
        pub(super) minute: bool,
        pub(super) look: Look,
    }

    impl Draw for Clock {
        fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
            let area = c.area();
            if area.height < 8 || area.width < GRID {
                return;
            }
            let title = self.day.format("%a %d %b").to_string();
            bar(c, &title, &self.look);
            let half = area.width / 2;
            let _ = c.part(HOUR, Rect::new(0, 1, half, area.height - 1));
            let _ = c.part(
                MINUTE,
                Rect::new(half, 1, area.width - half, area.height - 1),
            );
            let (hx, mx, mid) = (7, 13, 4);
            let step = self.step.max(1);
            let minute = self.time.minute();
            for off in -2i32..=2 {
                let y = u16::try_from(i32::from(mid) + off).unwrap_or(mid);
                let h = (i32::try_from(self.time.hour()).unwrap_or(0) + off).rem_euclid(24);
                let m = (i32::try_from(minute).unwrap_or(0)
                    + off * i32::try_from(step).unwrap_or(5))
                .rem_euclid(60);
                let faint = |on: bool| {
                    if off == 0 && on {
                        self.look.text.patch(self.look.focus)
                    } else if off == 0 {
                        self.look.text.add_modifier(Modifier::BOLD)
                    } else {
                        self.look.muted
                    }
                };
                write(c, (hx, y), &format!("{h:02}"), 2, faint(!self.minute));
                write(c, (mx, y), &format!("{m:02}"), 2, faint(self.minute));
            }
            write(c, (hx + 3, mid), ":", 1, self.look.text);
        }

        fn measure(&self, limits: Limits) -> Size {
            limits.clamp(Size {
                width: GRID,
                height: 8,
            })
        }
    }
}

mod imp {
    use chrono::{Datelike, NaiveTime};
    use i3tui_kernel::{
        Callback, Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind,
        Stack,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;
    use ratatui_core::style::Style;

    use super::draw::{Clock, Hit, Look, Month, Year, hit_of};
    use super::{
        BOXED, Date, FIELD, Props, YEAR_1, YEAR_9999, add_days, add_minutes, add_months, day_of,
        first_of,
    };
    use crate::base::{
        ByWidth, Column, Flow, Outline, Shared, Skin, Strip, bold, fire, focus_style,
    };
    use crate::field::{BOX, Frame, TextLine, boxed, is_plain, lines, use_field};
    use crate::layer::{Anchor, Floating, Place, Want, Z, panel, use_layer};

    /// Which face of the box shows.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Face {
        Days,
        Months,
        Time,
    }

    pub(super) struct DatePicker;

    impl Component for DatePicker {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = <super::DatePicker>::KEYS;

        #[allow(clippy::too_many_lines, clippy::many_single_char_names)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let layer = use_layer(cx);
            let range = p.to.is_some();
            // A host sets a day, `"2026-12-22"`, or a range as two.
            let from = crate::base::use_follow_remote(cx, &p.from, |v| match v {
                serde_json::Value::Array(days) => days.first().and_then(day_of),
                day => day_of(day),
            });
            let to = crate::base::use_follow_remote(cx, &p.to, |v| {
                v.as_array().and_then(|days| days.get(1)).map(day_of)
            });
            let cursor = cx.use_state(|| p.to.unwrap_or(p.from));
            // A new date, from code or a host, takes the cursor to it, as
            // the field shows it.
            let (day, end) = (from.get(), to.get());
            let cursor_for = cx.use_ref(|| (day, end));
            if *cursor_for.borrow() != (day, end) {
                *cursor_for.borrow_mut() = (day, end);
                cursor.set(end.unwrap_or(day));
            }
            let face = cx.use_state(|| Face::Days);
            let anchor = cx.use_state(|| None::<Date>);
            let time = cx.use_state(|| NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default());
            let minute = cx.use_state(|| false);
            let digits = cx.use_ref(String::new);
            let open = cx.use_state(|| false);
            let left = cx
                .use_ref(Shared::<crate::reading::Scroll>::default)
                .borrow()
                .clone();
            let shown = match to.get() {
                Some(end) => format!("{} → {}", from.get(), end),
                None => from.get().to_string(),
            };
            let field = use_field(cx, p.label.as_deref(), &shown, None);
            if open.get() && !field.focused {
                open.set(false);
                anchor.set(None);
            }
            let now = skin.zone.today();
            let clamp = {
                let (min, max) = (p.min.or(YEAR_1), p.max.or(YEAR_9999));
                move |d: Date| {
                    let d = min.map_or(d, |m| d.max(m));
                    max.map_or(d, |m| d.min(m))
                }
            };
            let at = clamp(cursor.get());
            let look = Look {
                text: skin.text(),
                muted: skin.muted(),
                bar: if skin.look.plain {
                    bold()
                } else {
                    skin.ground(skin.shade())
                },
                chosen: if skin.look.plain {
                    focus_style()
                } else {
                    skin.block(skin.variant(p.variant))
                },
                between: if skin.look.plain {
                    Style::new().add_modifier(ratatui_core::style::Modifier::DIM)
                } else {
                    Style::new().bg(skin.role(Role::Selected))
                },
                // The day you're on glows, as a list's row does.
                focus: skin.cursor(),
            };
            let months = if !range || skin.bp < Breakpoint::Md {
                1
            } else if skin.bp < Breakpoint::Lg {
                2
            } else {
                3
            };
            let first = match months {
                3 => add_months(first_of(at), -1),
                _ => first_of(at),
            };
            let (end, picking) = match anchor.get() {
                Some(a) => (Some(a.max(at)), a.min(at)),
                None => (to.get(), from.get()),
            };
            let (rest, focus_lines) = lines(&skin, &field.status, false);
            let frame = Frame {
                title: String::new(),
                chip: String::new(),
                lines: Outline::new(&skin, BOX, rest),
                focus: Outline::new(&skin, BOX, focus_lines),
                name: skin.text(),
                chip_style: Style::new(),
            };
            let faces: Vec<Element> = match face.get() {
                Face::Days => (0..months)
                    .map(|i| {
                        let month = Month {
                            start: add_months(first, i),
                            index: u32::try_from(i).unwrap_or(0),
                            cursor: Some(at),
                            from: picking,
                            to: if range { end } else { None },
                            today: now,
                            min: p.min,
                            max: p.max,
                            look: look.clone(),
                        };
                        boxed(frame.clone(), i3tui_kernel::leaf(month))
                    })
                    .collect(),
                Face::Months => vec![boxed(
                    frame.clone(),
                    i3tui_kernel::leaf(Year {
                        cursor: at,
                        look: look.clone(),
                    }),
                )],
                Face::Time => vec![boxed(
                    frame.clone(),
                    i3tui_kernel::leaf(Clock {
                        day: from.get(),
                        time: time.get(),
                        step: u32::from(p.step),
                        minute: minute.get(),
                        look: look.clone(),
                    }),
                )],
            };
            let calendar = Flow::row(2).of(faces);
            let mut wide = Vec::new();
            if let Some(label) = field.label(p.label.as_deref()) {
                wide.push(Strip::new().fit(label, skin.text()).into());
            }
            wide.push(calendar.clone());
            if skin.bp >= Breakpoint::Md {
                let keys = if range {
                    "h l day   j k week   Space pick   d w M last 24 h, 7 d, 30 d   t today"
                } else {
                    "h l day   j k week   Enter pick   m month   t today"
                };
                wide.push(Strip::new().fit(keys, skin.muted()).into());
            }
            let wide = Column::of(wide);

            // Below a month's width: a field, the calendar floating.
            let line = TextLine {
                text: String::new(),
                cursor: 0,
                placeholder: shown.clone(),
                prefix: String::new(),
                style: skin.text(),
                muted: skin.text(),
                bar: skin.ink(skin.glow()),
                right: "▾".into(),
                left,
                keep_caret: None,
            };
            let mut narrow = Vec::new();
            if let Some(label) = field.label(p.label.as_deref()) {
                narrow.push(Strip::new().fit(label, skin.text()).into());
            }
            narrow.push(Element::from(Stack::new().child(boxed(frame, line.into()))).part(FIELD));
            let narrow = Column::of(narrow);
            let floats = if open.get() {
                let place = Place {
                    anchor: Anchor::Center,
                    width: Want::Measure(u16::MAX),
                    height: Want::Measure(u16::MAX),
                };
                let mut floating = Floating::new(panel(&skin, skin.glow(), calendar), place);
                floating.backdrop = true;
                floating.on_backdrop = Some(Callback::new(move |()| {
                    open.set(false);
                    anchor.set(None);
                }));
                layer.show(Z::Panel, floating)
            } else {
                layer.hide()
            };

            let step = i64::from(p.step);
            let (on_day, on_days, on_time) =
                (p.on_day.clone(), p.on_days.clone(), p.on_time.clone());
            let with_time = p.time;
            let go = move |d: Date| cursor.set(clamp(d));
            let pick = move |d: Date| {
                if range {
                    match anchor.get() {
                        None => anchor.set(Some(d)),
                        Some(a) => {
                            anchor.set(None);
                            let (a, b) = (a.min(d), a.max(d));
                            from.set(a);
                            to.set(Some(b));
                            fire(on_days.as_ref(), (a, b));
                            open.set(false);
                        }
                    }
                } else {
                    from.set(d);
                    fire(on_day.as_ref(), d);
                    if with_time {
                        face.set(Face::Time);
                    } else {
                        open.set(false);
                    }
                }
            };
            let last = {
                let on_days = p.on_days.clone();
                move |days: i64| {
                    let (a, b) = (clamp(add_days(now, 1 - days)), clamp(now));
                    anchor.set(None);
                    from.set(a);
                    to.set(Some(b));
                    cursor.set(b);
                    fire(on_days.as_ref(), (a, b));
                }
            };
            let set_time = move |t: NaiveTime| time.set(t);
            let done_time = {
                let on_time = on_time.clone();
                move || {
                    face.set(Face::Days);
                    open.set(false);
                    fire(on_time.as_ref(), from.get().and_time(time.get()));
                }
            };
            let narrow_now = cx.use_ref(Shared::<bool>::default).borrow().clone();
            let on_key = {
                let pick = pick.clone();
                let done_time = done_time.clone();
                let narrow_now = narrow_now.clone();
                let digits_k = digits.clone();
                move |key: &KeyEvent| {
                    // Narrow and closed, the field only opens.
                    if narrow_now.get() && !open.get() {
                        if is_plain(key, KeyCode::Enter) || is_plain(key, KeyCode::Char(' ')) {
                            face.set(Face::Days);
                            open.set(true);
                            return Handled::Yes;
                        }
                        return Handled::No;
                    }
                    let shift = key.mods == Mods::SHIFT;
                    let plain = key.mods.is_empty() || shift;
                    if !plain {
                        return Handled::No;
                    }
                    let typed = matches!(key.code, KeyCode::Char(c) if c.is_ascii_digit());
                    if face.get() != Face::Time || !typed {
                        digits_k.borrow_mut().clear();
                    }
                    let popup = open.get();
                    let at = clamp(cursor.get());
                    match face.get() {
                        Face::Days => match key.code {
                            KeyCode::Char('h') | KeyCode::Left => go(add_days(at, -1)),
                            KeyCode::Char('l') | KeyCode::Right => go(add_days(at, 1)),
                            KeyCode::Char('k') | KeyCode::Up => go(add_days(at, -7)),
                            KeyCode::Char('j') | KeyCode::Down => go(add_days(at, 7)),
                            KeyCode::Char('H') | KeyCode::PageUp => go(add_months(at, -1)),
                            KeyCode::Char('L') | KeyCode::PageDown => go(add_months(at, 1)),
                            KeyCode::Char('t') => go(now),
                            KeyCode::Char('m') => face.set(Face::Months),
                            KeyCode::Enter => pick(at),
                            KeyCode::Char(' ') if range => pick(at),
                            KeyCode::Char('d') if range => last(1),
                            KeyCode::Char('w') if range => last(7),
                            KeyCode::Char('M') if range => last(30),
                            KeyCode::Esc if open.get() => {
                                open.set(false);
                                anchor.set(None);
                            }
                            KeyCode::Esc if anchor.get().is_some() => anchor.set(None),
                            _ => return Handled::No,
                        },
                        Face::Months => match key.code {
                            KeyCode::Char('h') | KeyCode::Left => go(add_months(at, -1)),
                            KeyCode::Char('l') | KeyCode::Right => go(add_months(at, 1)),
                            KeyCode::Char('k') | KeyCode::Up => go(add_months(at, -4)),
                            KeyCode::Char('j') | KeyCode::Down => go(add_months(at, 4)),
                            KeyCode::Char('H') | KeyCode::PageUp => go(add_months(at, -12)),
                            KeyCode::Char('L') | KeyCode::PageDown => go(add_months(at, 12)),
                            KeyCode::Enter | KeyCode::Esc | KeyCode::Char('m') => {
                                face.set(Face::Days);
                            }
                            _ => return Handled::No,
                        },
                        Face::Time => {
                            let t = time.get();
                            let by = if minute.get() { step } else { 60 };
                            match key.code {
                                KeyCode::Char('k') | KeyCode::Up => set_time(add_minutes(t, -by)),
                                KeyCode::Char('j') | KeyCode::Down => set_time(add_minutes(t, by)),
                                KeyCode::Char('+') => set_time(add_minutes(t, step)),
                                KeyCode::Char('-') => set_time(add_minutes(t, -step)),
                                KeyCode::Char('h' | 'l') | KeyCode::Left | KeyCode::Right => {
                                    minute.set(!minute.get());
                                }
                                KeyCode::Char(c) if c.is_ascii_digit() => {
                                    let mut typed = digits_k.borrow_mut();
                                    typed.push(c);
                                    if typed.chars().filter(char::is_ascii_digit).count() == 4 {
                                        let h = typed[..2].parse().unwrap_or(99);
                                        let m = typed[2..].parse().unwrap_or(99);
                                        if let Some(t) = NaiveTime::from_hms_opt(h, m, 0) {
                                            set_time(t);
                                        }
                                        typed.clear();
                                    }
                                }
                                KeyCode::Enter => done_time(),
                                KeyCode::Esc | KeyCode::Backspace => face.set(Face::Days),
                                _ => return Handled::No,
                            }
                        }
                    }
                    // Open over the field, no move leaves: it would close.
                    if popup {
                        return Handled::stay();
                    }
                    Handled::Yes
                }
            };
            let narrow_flag = narrow_now.clone();
            let on_mouse = move |mouse: &MouseEvent| {
                if mouse.kind == MouseKind::ScrollUp || mouse.kind == MouseKind::ScrollDown {
                    if face.get() == Face::Time {
                        let up = mouse.kind == MouseKind::ScrollUp;
                        let by = if minute.get() { step } else { 60 };
                        let t = time.get();
                        time.set(add_minutes(t, if up { -by } else { by }));
                        return Handled::Yes;
                    }
                    return Handled::No;
                }
                if mouse.kind != MouseKind::Down {
                    return Handled::No;
                }
                digits.borrow_mut().clear();
                let hit = mouse.hit.map(|hit| hit.part);
                if narrow_flag.get() && hit == Some(FIELD) {
                    face.set(Face::Days);
                    open.set(!open.get());
                    anchor.set(None);
                    return Handled::Yes;
                }
                let at = clamp(cursor.get());
                let Some(hit) = hit.and_then(|part| hit_of(part, first)) else {
                    return Handled::No;
                };
                let years = face.get() == Face::Months;
                match hit {
                    Hit::Back | Hit::On | Hit::Title if face.get() == Face::Time => {
                        face.set(Face::Days);
                    }
                    Hit::Back => go(add_months(at, if years { -12 } else { -1 })),
                    Hit::On => go(add_months(at, if years { 12 } else { 1 })),
                    Hit::Title => face.set(if years { Face::Days } else { Face::Months }),
                    // One outside `min` and `max` is no day to pick.
                    Hit::Day(d) if clamp(d) != d => {}
                    Hit::Day(d) => {
                        go(d);
                        pick(d);
                    }
                    Hit::Month(m) => {
                        let d = at
                            .with_day(1)
                            .and_then(|d| d.with_month(m))
                            .map_or(at, |d| {
                                let day = at.day();
                                (0..4).find_map(|back| d.with_day(day - back)).unwrap_or(d)
                            });
                        go(d);
                        face.set(Face::Days);
                    }
                    Hit::Hour => minute.set(false),
                    Hit::Minute => minute.set(true),
                }
                Handled::Yes
            };
            let el = ByWidth::watched(BOXED, wide, narrow, Some(narrow_now))
                .focusable(true)
                .on_key(on_key)
                .on_mouse(on_mouse);
            Element::from(Stack::new().child(el).child(floats))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Date, days_after, days_before};

    #[test]
    fn dates_moved_past_the_ends_stay_at_them() {
        assert_eq!(days_after(Date::MAX, 7), Date::MAX);
        assert_eq!(days_before(Date::MIN, 7), Date::MIN);
        assert_eq!(days_after(Date::MIN, u64::MAX), Date::MAX);
    }
}
