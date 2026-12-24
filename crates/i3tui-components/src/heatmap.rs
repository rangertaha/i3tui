//! Heatmap: a count for every day, laid out as a calendar, a week to a
//! column. See docs/components/heatmap.md.

use std::collections::BTreeMap;
use std::rc::Rc;

use chrono::{Datelike, Weekday};
use i3tui_fdc3::{Channel, Context};
use i3tui_kernel::{Coalesce, Element, KeyAction, element};
use i3tui_theme::Variant;
use serde_json::json;

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::date_picker::Date;
use crate::plot::{Broadcast, Given};
use crate::rows::on_channel;

/// How counts become the four shades past none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Steps {
    /// By quartile of the days with any, so one huge day doesn't make
    /// the rest look empty.
    #[default]
    Quartiles,
    /// The least count of each shade, lightest first.
    Fixed([u64; 4]),
}

/// The cursor moved to a day. One a frame, the latest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DaySelected {
    /// The day.
    pub date: Date,
    /// Its count.
    pub count: u64,
    /// The path of the component that sent it.
    pub from: String,
}

impl Coalesce for DaySelected {}

/// A day was picked, with `Enter` or a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayPicked {
    /// The day.
    pub date: Date,
    /// Its count.
    pub count: u64,
    /// The path of the component that sent it.
    pub from: String,
}

/// A count for every day as a calendar of squares, each as bright as its
/// day was busy.
#[derive(Clone)]
pub struct Heatmap {
    props: Props,
    channel: Option<Channel>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    days: Rc<BTreeMap<Date, u64>>,
    from: Option<Date>,
    to: Option<Date>,
    title: Option<String>,
    unit: Option<String>,
    steps: Steps,
    week_starts: Weekday,
    variant: Option<Variant>,
    broadcast: Broadcast,
    context: Option<Given<dyn Fn(Date, u64) -> Context>>,
    border: Border,
}

impl Heatmap {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("prev-week", &["h", "Left"], "a week back"),
        KeyAction::new("next-week", &["l", "Right"], "a week on"),
        KeyAction::new("next", &["j", "Down"], "the day after"),
        KeyAction::new("prev", &["k", "Up"], "the day before"),
        KeyAction::new("prev-month", &["H"], "a month back"),
        KeyAction::new("next-month", &["L"], "a month on"),
        KeyAction::new("first", &["g g"], "the first day"),
        KeyAction::new("today", &["G"], "today"),
        KeyAction::new("pick", &["Enter"], "pick the day"),
        KeyAction::new("search", &["/"], "jump to a typed date"),
    ];

    /// A count for each day. Days not given have none, and a day given
    /// twice counts both.
    #[must_use]
    pub fn days(days: impl IntoIterator<Item = (Date, u64)>) -> Self {
        let mut counts = BTreeMap::new();
        for (date, count) in days {
            let n: &mut u64 = counts.entry(date).or_default();
            *n = n.saturating_add(count);
        }
        Self {
            props: Props {
                days: Rc::new(counts),
                from: None,
                to: None,
                title: None,
                unit: None,
                steps: Steps::Quartiles,
                week_starts: Weekday::Sun,
                variant: None,
                broadcast: Broadcast::OnPick,
                context: None,
                border: Border::Auto,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// The first day shown. A year before the last by default.
    #[must_use]
    pub fn from(mut self, date: Date) -> Self {
        self.props.from = Some(date);
        self
    }

    /// The last day shown. Today by default.
    #[must_use]
    pub fn to(mut self, date: Date) -> Self {
        self.props.to = Some(date);
        self
    }

    /// Its name, in its top line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// The word after a count in the bar, like `commits`.
    #[must_use]
    pub fn unit(mut self, unit: &str) -> Self {
        self.props.unit = Some(unit.to_owned());
        self
    }

    /// How counts become shades. Quartiles by default.
    #[must_use]
    pub fn steps(mut self, steps: Steps) -> Self {
        self.props.steps = steps;
        self
    }

    /// The day at the top of each column. Sunday by default.
    #[must_use]
    pub fn week_starts(mut self, day: Weekday) -> Self {
        self.props.week_starts = day;
        self
    }

    /// The scale's colour. Tron cyan by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = Some(variant);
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

    /// The context a day goes out as. An `fdc3.timeRange` over the day by
    /// default.
    #[must_use]
    pub fn context(mut self, f: impl Fn(Date, u64) -> Context + 'static) -> Self {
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

impl From<Heatmap> for Element {
    fn from(heatmap: Heatmap) -> Self {
        let el = on_channel(element(imp::Heatmap, heatmap.props), heatmap.channel);
        heatmap.common.apply(el)
    }
}

/// A day as `fdc3.timeRange`, midnight to midnight.
pub(crate) fn time_range(date: Date) -> Option<Context> {
    let next = date.succ_opt()?;
    let json = json!({
        "type": "fdc3.timeRange",
        "startTime": format!("{}T00:00:00Z", date.format("%Y-%m-%d")),
        "endTime": format!("{}T00:00:00Z", next.format("%Y-%m-%d")),
    });
    Context::from_json(json).ok()
}

/// The day an `fdc3.timeRange` starts on.
pub(crate) fn day_of(context: &Context) -> Option<Date> {
    if !context.is("fdc3.timeRange") {
        return None;
    }
    let start = context.as_json()["startTime"].as_str()?;
    Date::parse_from_str(start.get(..10)?, "%Y-%m-%d").ok()
}

/// The first day of the week holding `date`.
pub(crate) fn week_of(date: Date, starts: Weekday) -> Date {
    let back = (7 + date.weekday().num_days_from_sunday() - starts.num_days_from_sunday()) % 7;
    crate::date_picker::days_before(date, u64::from(back))
}

/// The least count of each of the four shades.
fn bounds(days: &BTreeMap<Date, u64>, from: Date, to: Date, steps: Steps) -> [u64; 4] {
    match steps {
        Steps::Fixed(b) => b,
        Steps::Quartiles => {
            let mut counts: Vec<u64> = days
                .range(from..=to)
                .map(|(_, n)| *n)
                .filter(|n| *n > 0)
                .collect();
            counts.sort_unstable();
            let at = |q: usize| {
                counts
                    .get((counts.len().saturating_sub(1)) * q / 4)
                    .copied()
                    .unwrap_or(1)
            };
            [1, at(1).max(1), at(2).max(1), at(3).max(1)]
        }
    }
}

/// The shade of `count`: 0 for none, 1 to 4.
fn shade(count: u64, bounds: &[u64; 4]) -> usize {
    if count == 0 {
        return 0;
    }
    bounds
        .iter()
        .rposition(|b| count >= *b)
        .map_or(1, |i| i + 1)
}

/// A month on.
pub(crate) fn months(date: Date, by: i32) -> Date {
    let month = date.month0().cast_signed() + by;
    let year = date.year() + month.div_euclid(12);
    let month = u32::try_from(month.rem_euclid(12)).unwrap_or(0) + 1;
    (1..=date.day())
        .rev()
        .find_map(|d| Date::from_ymd_opt(year, month, d))
        .unwrap_or(date)
}

mod imp {
    use chrono::{Datelike, Days};
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::{Role, mix};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Color, Style};

    use super::{
        DayPicked, DaySelected, Props, bounds, day_of, months, shade, time_range, week_of,
    };
    use crate::base::{Skin, put};
    use crate::date_picker::Date;
    use crate::plot::{Boxed, Broadcast, Painted, use_channel};
    use i3tui_text::cells::width;

    pub(super) struct Heatmap;

    /// The cells left of the squares, for the day names.
    const NAMES: u16 = 5;

    /// What the person has done to it.
    #[derive(Clone, Debug, PartialEq)]
    struct Looking {
        cursor: Option<Date>,
        /// The first week in view; none, the newest at the right.
        first: Option<Date>,
        typing: Option<String>,
        g: bool,
    }

    impl Component for Heatmap {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Heatmap::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
            let (desktop, heard) = use_channel(cx);
            let emit = cx.emitter();
            let me = cx.path().to_owned();
            let looking = cx.use_state(|| Looking {
                cursor: None,
                first: None,
                typing: None,
                g: false,
            });
            let mut look = looking.get();
            let today = skin.zone.today();
            let to = p.to.unwrap_or(today);
            let from = p
                .from
                .unwrap_or_else(|| crate::date_picker::days_after(months(to, -12), 1))
                .min(to);
            // A time range heard on the channel moves the cursor, and isn't
            // sent back.
            if let Some(day) = heard
                .as_ref()
                .and_then(day_of)
                .filter(|d| (from..=to).contains(d))
            {
                look.cursor = Some(day);
            }
            let cursor = look.cursor.unwrap_or(to).clamp(from, to);
            let start = week_of(from, p.week_starts);
            let weeks = usize::try_from((week_of(to, p.week_starts) - start).num_days() / 7 + 1)
                .unwrap_or(1);

            let mut painted = Painted::blank(area);
            painted.want = Some(i3tui_kernel::Size {
                width: u16::try_from(weeks * 2)
                    .unwrap_or(u16::MAX)
                    .saturating_add(NAMES + 3),
                height: 10 + 2 * boxed.edge(),
            });
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let fit = usize::from(inner.width.saturating_sub(NAMES + 1) / 2).max(1);
            let cursor_week =
                usize::try_from((week_of(cursor, p.week_starts) - start).num_days() / 7)
                    .unwrap_or(0);
            // The first week in view: the newest at the right, scrolled to
            // keep the cursor in sight.
            let first = look.first.map_or(weeks.saturating_sub(fit), |f| {
                usize::try_from((f - start).num_days() / 7).unwrap_or(0)
            });
            let first = crate::reading::in_view(first, cursor_week, fit, weeks);
            // The week shown first, where a scroll starts from.
            let shown_first = crate::date_picker::days_after(start, 7 * first as u64);

            let colour = p.variant.map_or_else(|| skin.glow(), |v| skin.variant(v));
            let ground = match skin.role(Role::Ground) {
                Color::Reset => Color::Rgb(0x05, 0x07, 0x0a),
                c => c,
            };
            let shades: [Color; 5] = [
                mix(ground, skin.role(Role::Muted), 25),
                mix(ground, colour, 35),
                mix(ground, colour, 55),
                mix(ground, colour, 78),
                colour,
            ];
            let plain_marks = ["·", "░", "▒", "▓", "█"];
            let square = |level: usize| -> (&'static str, Style) {
                if skin.look.plain {
                    (plain_marks[level.min(4)], Style::new())
                } else {
                    ("■", Style::new().fg(shades[level.min(4)]))
                }
            };
            let steps = bounds(&p.days, from, to, p.steps);
            let x0 = inner.x + NAMES;
            let muted = skin.muted();
            // Months along the top, at the week each starts in.
            let mut free = x0;
            for w in first..(first + fit).min(weeks) {
                let week = crate::date_picker::days_after(start, 7 * w as u64);
                let starts = (0..7)
                    .map(|d| crate::date_picker::days_after(week, d))
                    .find(|d| d.day() == 1);
                if let Some(day) = starts.or_else(|| (w == first).then_some(week)) {
                    let x = x0 + u16::try_from((w - first) * 2).unwrap_or(0);
                    let name = day.format("%b").to_string();
                    if x >= free && x + 3 <= inner.right() {
                        put(buf, inner, x, inner.y, &name, 3, muted);
                        free = x + 4;
                    }
                }
            }
            for (row, name) in [(1u16, "Mon"), (3, "Wed"), (5, "Fri")] {
                let offset = (7 + row
                    - u16::try_from(p.week_starts.num_days_from_sunday()).unwrap_or(0))
                    % 7;
                put(
                    buf,
                    inner,
                    inner.x + 1,
                    inner.y + 1 + offset,
                    name,
                    3,
                    muted,
                );
            }
            for w in first..(first + fit).min(weeks) {
                let x = x0 + u16::try_from((w - first) * 2).unwrap_or(0);
                for d in 0..7u16 {
                    let day = crate::date_picker::days_after(start, 7 * w as u64 + u64::from(d));
                    if day < from || day > to {
                        continue;
                    }
                    let count = p.days.get(&day).copied().unwrap_or(0);
                    let (mut glyph, mut style) = square(shade(count, &steps));
                    if day == today {
                        style = skin.ink(skin.role(Role::Indicator));
                    }
                    if day == cursor {
                        style = if skin.look.plain {
                            crate::base::focus_style()
                        } else {
                            Style::new().fg(Color::Rgb(0xff, 0xff, 0xff))
                        };
                        if skin.look.plain {
                            glyph = "■";
                        }
                    }
                    put(buf, inner, x, inner.y + 1 + d, glyph, 1, style);
                }
            }
            // The scrollbar, when the weeks don't all fit.
            let y = inner.y + 8;
            let room = usize::from(inner.right().saturating_sub(x0 + 1));
            if y < inner.bottom()
                && let Some((at, len)) = crate::reading::thumb_in(weeks, first, fit, room)
            {
                for i in 0..room {
                    let on = (at..at + len).contains(&i);
                    let (glyph, style) = if on {
                        ("━", skin.ink(skin.glow()))
                    } else {
                        ("─", skin.ink(skin.role(Role::Unfocused)))
                    };
                    put(
                        buf,
                        inner,
                        x0 + u16::try_from(i).unwrap_or(0),
                        y,
                        glyph,
                        1,
                        style,
                    );
                }
            }
            // The bar: the day and its count in words, and the scale.
            let y = inner.y + 9;
            if y < inner.bottom() {
                let band = if skin.look.plain {
                    Style::new()
                } else {
                    skin.ground(skin.band())
                };
                buf.set_style(Rect::new(inner.x, y, inner.width, 1), band);
                let count = p.days.get(&cursor).copied().unwrap_or(0);
                let mut said = match &look.typing {
                    Some(typed) => format!("/ {typed}▏"),
                    None => format!(
                        "{}  {count}{}",
                        cursor.format("%a %-d %b %Y"),
                        p.unit
                            .as_deref()
                            .map(|u| format!(" {u}"))
                            .unwrap_or_default()
                    ),
                };
                if cursor == today && look.typing.is_none() {
                    said.push_str("  TODAY");
                }
                put(
                    buf,
                    inner,
                    inner.x + 1,
                    y,
                    &said,
                    inner.width,
                    skin.text().patch(band),
                );
                if skin.bp >= Breakpoint::Sm {
                    let w = 5 + 10 + 5;
                    let mut x = inner.right().saturating_sub(w + 1);
                    if x > inner.x + width(&said).get() + 2 {
                        x += put(buf, inner, x, y, "Less ", 5, muted.patch(band));
                        for level in 0..5 {
                            let (glyph, style) = square(level);
                            x += put(buf, inner, x, y, glyph, 1, band.patch(style));
                            x += put(buf, inner, x, y, " ", 1, band);
                        }
                        put(buf, inner, x, y, "More", 4, muted.patch(band));
                    }
                }
            }

            let count_of = {
                let days = p.days.clone();
                move |d: Date| days.get(&d).copied().unwrap_or(0)
            };
            let send = {
                let desktop = desktop.clone();
                let make = p.context.clone();
                let count_of = count_of.clone();
                move |day: Date| {
                    let context = match &make {
                        Some(f) => Some((f.0)(day, count_of(day))),
                        None => time_range(day),
                    };
                    if let Some(context) = context {
                        desktop.broadcast(context);
                    }
                }
            };
            look.cursor = Some(cursor);
            // Not written back: only a scroll asked for moves it, so a pane
            // made wide and narrow again shows the weeks it showed.
            if look != looking.get() {
                looking.set(look.clone());
            }

            let broadcast = p.broadcast;
            let me_key = me.clone();
            let (count_key, send_key) = (count_of.clone(), send.clone());
            let pick = move |day: Date| {
                emit.emit(DayPicked {
                    date: day,
                    count: count_key(day),
                    from: me_key.clone(),
                });
                if broadcast != Broadcast::Never {
                    send_key(day);
                }
            };
            let select = {
                let send = send.clone();
                let me = me.clone();
                let count_of = count_of.clone();
                move |day: Date| {
                    emit.emit_latest(DaySelected {
                        date: day,
                        count: count_of(day),
                        from: me.clone(),
                    });
                    if broadcast == Broadcast::OnSelect {
                        send(day);
                    }
                }
            };
            let (pick_key, select_key) = (pick.clone(), select.clone());
            let typing = look.typing.is_some();
            let on_key = move |key: &KeyEvent| {
                let mut look = looking.get();
                let at = look.cursor.unwrap_or(to);
                if let Some(typed) = look.typing.as_mut() {
                    match key.code {
                        KeyCode::Esc => look.typing = None,
                        KeyCode::Backspace => {
                            typed.pop();
                        }
                        KeyCode::Enter => {
                            if let Ok(day) = Date::parse_from_str(typed.trim(), "%Y-%m-%d") {
                                let day = day.clamp(from, to);
                                look.cursor = Some(day);
                                select_key(day);
                            }
                            look.typing = None;
                        }
                        KeyCode::Char(c) if key.mods.is_empty() || key.mods == Mods::SHIFT => {
                            typed.push(c);
                        }
                        _ => return Handled::No,
                    }
                    looking.set(look);
                    return Handled::Yes;
                }
                if !key.mods.is_empty() && key.mods != Mods::SHIFT {
                    return Handled::No;
                }
                let g = key.code == KeyCode::Char('g');
                let next = match key.code {
                    KeyCode::Char('h') | KeyCode::Left => at.checked_sub_days(Days::new(7)),
                    KeyCode::Char('l') | KeyCode::Right => at.checked_add_days(Days::new(7)),
                    KeyCode::Char('j') | KeyCode::Down => at.succ_opt(),
                    KeyCode::Char('k') | KeyCode::Up => at.pred_opt(),
                    KeyCode::Char('H') => Some(months(at, -1)),
                    KeyCode::Char('L') => Some(months(at, 1)),
                    KeyCode::Char('g') if look.g => Some(from),
                    KeyCode::Char('G') => Some(today.clamp(from, to)),
                    KeyCode::Char('g') => None,
                    KeyCode::Enter => {
                        pick_key(at);
                        return Handled::Yes;
                    }
                    KeyCode::Char('/') => {
                        look.typing = Some(String::new());
                        None
                    }
                    _ => return Handled::No,
                };
                look.g = g && !look.g;
                if let Some(day) = next {
                    let day = day.clamp(from, to);
                    if day != at {
                        look.cursor = Some(day);
                        select_key(day);
                    }
                }
                looking.set(look);
                Handled::Yes
            };
            let day_at = move |mouse: &MouseEvent| -> Option<Date> {
                let x0 = area.x + inner.x + NAMES;
                let y0 = area.y + inner.y + 1;
                let col = mouse.x.checked_sub(x0)?;
                let row = mouse.y.checked_sub(y0)?;
                if col % 2 == 1 || row >= 7 || usize::from(col / 2) >= fit {
                    return None;
                }
                let w = first + usize::from(col / 2);
                let day = crate::date_picker::days_after(start, 7 * w as u64 + u64::from(row));
                (from..=to).contains(&day).then_some(day)
            };
            let last_week = week_of(to, p.week_starts);
            let on_mouse = move |mouse: &MouseEvent| {
                let mut look = looking.get();
                match mouse.kind {
                    MouseKind::Down => {
                        let Some(day) = day_at(mouse) else {
                            return Handled::No;
                        };
                        look.cursor = Some(day);
                        looking.set(look);
                        select(day);
                        pick(day);
                    }
                    MouseKind::Move => {
                        let Some(day) = day_at(mouse).filter(|d| look.cursor != Some(*d)) else {
                            return Handled::No;
                        };
                        look.cursor = Some(day);
                        looking.set(look);
                        select(day);
                    }
                    MouseKind::ScrollUp | MouseKind::ScrollDown => {
                        let back = mouse.kind == MouseKind::ScrollUp;
                        let at = shown_first;
                        let moved = if back {
                            at.checked_sub_days(Days::new(7))
                        } else {
                            at.checked_add_days(Days::new(7))
                        };
                        if let Some(week) = moved.filter(|w| *w >= start && *w <= last_week) {
                            look.first = Some(week);
                            // Scrolled, the cursor comes along into view.
                            let cur = look.cursor.unwrap_or(to);
                            let shift = if back {
                                cur.checked_sub_days(Days::new(7))
                            } else {
                                cur.checked_add_days(Days::new(7))
                            };
                            look.cursor = shift.map(|d| d.clamp(from, to));
                            looking.set(look);
                        }
                    }
                    _ => return Handled::No,
                }
                Handled::Yes
            };
            leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .typing(typing)
                .on_mouse(on_mouse)
        }
    }
}
