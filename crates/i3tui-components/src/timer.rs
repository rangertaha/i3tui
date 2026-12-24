//! Timer: a countdown or a stopwatch in large seven-segment digits. See
//! docs/components/timer.md.
//!
//! The counting and the digits are `i3tui_rows::timer`'s, the ones the
//! timer widget uses. It's told the kernel's clock, so it stands still
//! when the kernel's clock does.

use std::time::{Duration, Instant};

use i3tui_kernel::{Coalesce, Element, element};

use crate::base::{Common, common_options};
use crate::card::Border;
use i3tui_kernel::KeyAction;

/// Whether a timer is running.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimerState {
    /// Counting.
    Running,
    /// Stopped where it was.
    Paused,
    /// A countdown that reached zero.
    Zero,
}

impl TimerState {
    /// Its name, as a tick says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Zero => "zero",
        }
    }
}

/// A countdown reached zero. Once, until it restarts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerZero {
    /// Its caption.
    pub caption: String,
}

/// It passed a mark. Once each, until it restarts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerMark {
    /// The mark: time left counting down, time gone counting up.
    pub mark: Duration,
    /// Its caption.
    pub caption: String,
}

/// It was paused, resumed, restarted, or given time or had it taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerChanged {
    /// Whether it runs now.
    pub state: TimerState,
    /// The time shown, `00:09:42`.
    pub shown: String,
}

/// A lap was taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerLap {
    /// Which lap, from 1.
    pub lap: usize,
    /// The time shown when it was taken.
    pub shown: String,
}

/// Where a running timer is. One a frame, the latest, every
/// [`Timer::every`].
#[derive(Clone, Debug, PartialEq)]
pub struct TimerTick {
    /// The time shown, `00:09:42`.
    pub shown: String,
    /// The time left counting down; none counting up.
    pub left: Option<Duration>,
    /// How much of a countdown is gone, from 0 to 1; none counting up.
    pub fraction: Option<i3tui_rows::num::Finite>,
    /// Whether it runs.
    pub state: TimerState,
}

impl Coalesce for TimerTick {}

/// Which way it counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Down(Duration),
    Up,
}

/// A countdown or a stopwatch in large digits.
pub struct Timer {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    way: Way,
    caption: Option<String>,
    marks: Vec<Duration>,
    tenths: bool,
    every: Duration,
    border: Border,
}

impl Timer {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("toggle", &["Space"], "start or pause it"),
        KeyAction::new("restart", &["r"], "start it again"),
        KeyAction::new("more", &["+", "="], "more time, counting down"),
        KeyAction::new("less", &["-"], "less time, counting down"),
        KeyAction::new("lap", &["l"], "a lap, counting up").acts(),
    ];

    fn with(way: Way) -> Self {
        Self {
            props: Props {
                way,
                caption: None,
                marks: Vec::new(),
                tenths: false,
                every: Duration::from_secs(1),
                border: Border::Auto,
            },
            common: Common::default(),
        }
    }

    /// A countdown from `from`, running from its first frame.
    #[must_use]
    pub fn down(from: Duration) -> Self {
        Self::with(Way::Down(from))
    }

    /// A countdown to `deadline`. One that's gone is at zero.
    #[must_use]
    pub fn until(deadline: Instant) -> Self {
        Self::down(deadline.saturating_duration_since(Instant::now()))
    }

    /// A stopwatch, counting up from zero.
    #[must_use]
    pub fn up() -> Self {
        Self::with(Way::Up)
    }

    /// Its name, on its border and in what it says at zero.
    #[must_use]
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.props.caption = Some(caption.into());
        self
    }

    /// Times left (counting down) or gone (counting up) that each send a
    /// [`TimerMark`] as they pass.
    #[must_use]
    pub fn marks(mut self, marks: impl IntoIterator<Item = Duration>) -> Self {
        self.props.marks = marks.into_iter().collect();
        self
    }

    /// Tenths of a second after the seconds.
    #[must_use]
    pub fn tenths(mut self, tenths: bool) -> Self {
        self.props.tenths = tenths;
        self
    }

    /// How often a running timer sends a [`TimerTick`]. A second by
    /// default.
    #[must_use]
    pub fn every(mut self, every: Duration) -> Self {
        self.props.every = every.max(Duration::from_millis(10));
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

impl From<Timer> for Element {
    fn from(timer: Timer) -> Self {
        timer.common.apply(element(imp::Timer, timer.props))
    }
}

mod imp {
    use std::cell::RefCell;
    use std::fmt::Write as _;
    use std::rc::Rc;
    use std::time::Duration;

    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, MouseEvent, MouseKind, leaf,
    };
    use i3tui_rows::timer::{Digits, Signal, characters, short, size_for};
    use i3tui_theme::Role;
    use ratatui_core::layout::Position;
    use ratatui_core::style::Style;

    use super::{Props, TimerChanged, TimerLap, TimerMark, TimerState, TimerTick, TimerZero, Way};
    use crate::base::{Skin, bold, put};
    use crate::plot::{Boxed, Painted};
    use i3tui_text::cells::width;

    type Count = i3tui_rows::timer::Timer<Duration>;

    pub(super) struct Timer;

    /// What a timer keeps between frames.
    struct State {
        count: Count,
        /// The time shown at each lap.
        laps: Vec<Duration>,
        /// The wall clock when it started, `14:02`.
        since: String,
        /// The last tick sent, counted in `every`s.
        ticked: Option<u128>,
        /// What the keys and the mouse asked for. Handlers can't read the
        /// kernel's clock, so the next frame does it, at its time.
        asked: Vec<Act>,
    }

    /// Something asked of a timer.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Act {
        Toggle,
        Restart,
        More,
        Less,
        Lap,
    }

    impl State {
        fn new(p: &Props, now: Duration, zone: i3tui_theme::Zone) -> Self {
            let mut count = match p.way {
                Way::Down(from) => Count::countdown(from, now),
                Way::Up => Count::stopwatch(now),
            };
            for mark in &p.marks {
                count.signal_at(*mark);
            }
            Self {
                count,
                laps: Vec::new(),
                since: zone.now().format("%H:%M").to_string(),
                ticked: None,
                asked: Vec::new(),
            }
        }

        fn state(&self, now: Duration) -> TimerState {
            if self.count.counts_down() && self.count.shown(now).is_zero() {
                TimerState::Zero
            } else if self.count.running() {
                TimerState::Running
            } else {
                TimerState::Paused
            }
        }
    }

    /// `marks` as a caption lists them: `1:00 and 0:10`.
    fn listed(marks: &[Duration]) -> String {
        let said: Vec<String> = marks.iter().map(|m| short(*m, false, true)).collect();
        match said.as_slice() {
            [] => String::new(),
            [one] => one.clone(),
            [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        }
    }

    impl Component for Timer {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Timer::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let emit = cx.emitter();
            let now = cx.now();
            let state = cx
                .use_ref(|| Rc::new(RefCell::new(State::new(p, now, skin.zone))))
                .borrow()
                .clone();
            let redraw = cx.use_state(|| 0u64);
            let caption = p.caption.clone().unwrap_or_default();
            let title = p.caption.as_deref().unwrap_or("timer");
            let boxed = Boxed::new(cx, &skin, p.border, Some(title));

            let mut st = state.borrow_mut();
            let minute = Duration::from_secs(60);
            for act in std::mem::take(&mut st.asked) {
                match act {
                    Act::Toggle => st.count.toggle(now),
                    Act::Restart => {
                        st.count.restart(now);
                        st.laps.clear();
                    }
                    Act::More => st.count.add(minute, now),
                    Act::Less => st.count.take(minute, now),
                    Act::Lap => {
                        if !st.count.counts_down() {
                            let shown = st.count.shown(now);
                            st.laps.push(shown);
                            emit.emit(TimerLap {
                                lap: st.laps.len(),
                                shown: characters(shown, true, false),
                            });
                        }
                        continue;
                    }
                }
                emit.emit(TimerChanged {
                    state: st.state(now),
                    shown: characters(st.count.shown(now), p.tenths, st.count.counts_down()),
                });
            }
            // Ticked first: reaching zero starts the flash, which this
            // frame then shows as any later one at this moment would.
            for signal in st.count.tick(now) {
                match signal {
                    Signal::Zero => emit.emit(TimerZero {
                        caption: caption.clone(),
                    }),
                    Signal::Mark(mark) => emit.emit(TimerMark {
                        mark,
                        caption: caption.clone(),
                    }),
                }
            }
            let flashing = st.count.flashing(now);
            let running = st.count.running();
            let down = st.count.counts_down();
            // A frame each tenth, each beat of the flash, or each second,
            // and none while it's still.
            let period = if flashing.is_some() {
                Duration::from_millis(250)
            } else if p.tenths {
                Duration::from_millis(100)
            } else {
                Duration::from_secs(1)
            }
            .min(p.every);
            // The count turns at whole periods of what it shows, which a
            // pause or a minute added moves off the tick's own, so it ticks
            // when the next of them comes.
            let period = if flashing.is_some() {
                period
            } else {
                let unit = period.as_nanos().max(1);
                let into = st.count.shown(now).as_nanos() % unit;
                let to_next = match (down, into) {
                    (true, 0) => unit,
                    (true, into) => into,
                    (false, into) => unit - into,
                };
                Duration::from_nanos(u64::try_from(to_next).unwrap_or(u64::MAX))
            };
            let _ = cx.use_tick_when(period, running || flashing.is_some());
            let shown = st.count.shown(now);
            let text = characters(shown, p.tenths, down);
            let timer_state = st.state(now);
            if running {
                let n = now.as_millis() / p.every.as_millis().max(1);
                if st.ticked != Some(n) {
                    st.ticked = Some(n);
                    emit.emit_latest(TimerTick {
                        shown: text.clone(),
                        left: st.count.length().map(|_| shown),
                        fraction: st
                            .count
                            .left_fraction(now)
                            .map(|f| i3tui_rows::num::Finite::ONE - f),
                        state: timer_state,
                    });
                }
            }

            // The line under the digits.
            let zero = timer_state == TimerState::Zero && st.count.at_zero();
            let mut said = String::new();
            if !running && !zero {
                said.push_str("PAUSED  ");
            }
            if zero {
                said.push_str("ZERO");
                if !caption.is_empty() {
                    let _ = write!(said, "  {caption}");
                }
            } else if let Some(length) = st.count.length() {
                let _ = write!(
                    said,
                    "{} left of {}",
                    short(shown, p.tenths, true),
                    short(length, false, true)
                );
            } else {
                let _ = write!(said, "since {}", st.since);
                if let Some(split) = st.laps.last().map(|lap| {
                    let before = st.laps.iter().rev().nth(1).copied().unwrap_or_default();
                    lap.saturating_sub(before)
                }) {
                    let _ = write!(said, "  ·  lap {}", characters(split, true, false));
                }
            }
            if !zero && !p.marks.is_empty() {
                let _ = write!(said, "  ·  marks at {}", listed(&p.marks));
            }

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let inner = boxed.draw(buf, buf.area, focused);
            let digits_colour = match flashing {
                Some(false) => None,
                Some(true) => Some(skin.role(Role::Danger)),
                None if zero => Some(skin.role(Role::Danger)),
                None if !running => Some(skin.role(Role::Muted)),
                None => Some(skin.glow()),
            };
            let digit_style = |c| {
                let s = skin.ink(c);
                if zero && skin.look.plain {
                    s.patch(bold())
                } else {
                    s
                }
            };
            let room_w = usize::from(inner.width.saturating_sub(2));
            // The digits, a blank row and the caption, centred.
            // A blank row above the digits when there's room for one.
            let fits = size_for(&text, room_w, usize::from(inner.height.saturating_sub(3)))
                .or_else(|| size_for(&text, room_w, usize::from(inner.height.saturating_sub(2))));
            if let Some(size) = fits {
                let digits = Digits::new(&text, size);
                let tall = u16::try_from(digits.height()).unwrap_or(0);
                let block = tall + 2;
                let top = inner.y + inner.height.saturating_sub(block).div_ceil(2);
                let left = inner.x
                    + inner
                        .width
                        .saturating_sub(u16::try_from(digits.width()).unwrap_or(0))
                        / 2;
                if let Some(colour) = digits_colour {
                    let style = digit_style(colour);
                    for (dx, dy, symbol) in digits.cells() {
                        let (Ok(dx), Ok(dy)) = (u16::try_from(dx), u16::try_from(dy)) else {
                            continue;
                        };
                        put(buf, inner, left + dx, top + dy, symbol, 1, style);
                    }
                }
                let line = i3tui_text::cells::CellStr::new(&said)
                    .cut(inner.width.saturating_sub(2))
                    .as_str();
                let w = width(line).get();
                let x = inner.x + inner.width.saturating_sub(w) / 2;
                let style = if zero {
                    skin.ink(skin.role(Role::Danger)).patch(bold())
                } else {
                    skin.muted()
                };
                put(buf, inner, x, top + tall + 1, line, w, style);
            } else {
                // No room for digits: the time and the caption as text.
                let mut first = String::new();
                if zero {
                    first.push_str("ZERO  ");
                } else if !running {
                    first.push_str("PAUSED  ");
                }
                let _ = write!(
                    first,
                    "{} {}",
                    short(shown, p.tenths, down),
                    if down { "left" } else { "gone" }
                );
                if !caption.is_empty() {
                    let _ = write!(first, "  {caption}");
                }
                let style = digits_colour.map_or(Style::new(), digit_style);
                let room = inner.width.saturating_sub(2);
                put(buf, inner, inner.x + 1, inner.y, &first, room, style);
                if !p.marks.is_empty() {
                    let marks: Vec<String> =
                        p.marks.iter().map(|m| short(*m, false, true)).collect();
                    let line = format!("marks {}", marks.join(" "));
                    put(
                        buf,
                        inner,
                        inner.x + 1,
                        inner.y + 1,
                        &line,
                        room,
                        skin.muted(),
                    );
                }
            }
            drop(st);

            let ask = {
                let state = Rc::clone(&state);
                move |act: Act| {
                    state.borrow_mut().asked.push(act);
                    redraw.update(|n| *n = n.wrapping_add(1));
                    Handled::Yes
                }
            };
            let on_key = {
                let ask = ask.clone();
                move |key: &KeyEvent| {
                    if !key.mods.is_empty() && key.mods != i3tui_kernel::Mods::SHIFT {
                        return Handled::No;
                    }
                    match key.code {
                        KeyCode::Char(' ') => ask(Act::Toggle),
                        KeyCode::Char('r') => ask(Act::Restart),
                        KeyCode::Char('+' | '=') if down => ask(Act::More),
                        KeyCode::Char('-') if down => ask(Act::Less),
                        KeyCode::Char('l') if !down => ask(Act::Lap),
                        _ => Handled::No,
                    }
                }
            };
            let on_mouse = move |mouse: &MouseEvent| {
                if !area.contains(Position::new(mouse.x, mouse.y)) {
                    return Handled::No;
                }
                match mouse.kind {
                    MouseKind::Down => ask(Act::Toggle),
                    _ => match crate::base::turned(focused && down, mouse) {
                        Some(1) => ask(Act::More),
                        Some(_) => ask(Act::Less),
                        None => Handled::No,
                    },
                }
            };
            leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .on_mouse(on_mouse)
        }
    }
}
