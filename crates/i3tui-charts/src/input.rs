//! The finance chart's keys and mouse: pan, zoom and the crosshair, and
//! what the crosshair hits.

use i3tui_components::Ohlc;
use i3tui_components::extend::Sender;
use i3tui_kernel::{Callback, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, Ref, State};

use crate::scale::TimeScale;
use crate::view::{Cross, Seen, View};

/// What the handlers share: the view they change, what the last frame
/// laid out, and where a bar the crosshair moves onto goes.
#[derive(Clone)]
pub(crate) struct Handlers {
    pub(crate) view: State<View>,
    pub(crate) seen: Ref<Seen>,
    pub(crate) on_select: Option<Callback<Ohlc>>,
    pub(crate) sender: Sender,
}

impl Seen {
    /// The crosshair the mouse at `(x, y)`, in the chart's own cells,
    /// puts on a bar: none off the panes or where no bar is.
    pub(crate) fn hit(&self, time: &TimeScale, (x, y): (u16, u16)) -> Option<Cross> {
        let (left, cols) = self.frame.columns();
        self.frame.pane_at(y)?;
        let index = time.index_at(x.checked_sub(left)?, &self.times, cols)?;
        Some(Cross {
            time: *self.times.get(index)?,
            y,
            keys: false,
        })
    }

    /// The crosshair's row moved `by` rows, over the line between two
    /// panes, held in the panes.
    fn row_by(&self, y: u16, up: bool) -> u16 {
        let step = |y: u16, n: u16| {
            if up {
                y.checked_sub(n)
            } else {
                y.checked_add(n)
            }
        };
        [1, 2]
            .into_iter()
            .filter_map(|n| step(y, n))
            .find(|to| self.frame.pane_at(*to).is_some())
            .unwrap_or(y)
    }
}

impl Handlers {
    /// Shows `v`. When the crosshair moved onto another bar, says which
    /// bar of the first series is there.
    fn set(&self, v: View) {
        let was = self.view.get().cross.map(|c| c.time);
        self.view.set(v);
        let Some(time) = v.cross.map(|c| c.time).filter(|t| Some(*t) != was) else {
            return;
        };
        let bar = self
            .seen
            .borrow()
            .main
            .as_ref()
            .and_then(|s| s.at(time).copied());
        if let Some(bar) = bar {
            crate::chart::selected(self.on_select.as_ref(), &self.sender, bar);
        }
    }
}

/// The crosshair moved `by` bars, the view panned to keep it in sight.
fn cross_by(v: &mut View, seen: &Seen, by: i64) {
    let Some(mut cross) = v.cross else { return };
    let (_, cols) = seen.frame.columns();
    let times = &seen.times[..];
    let Ok(at) = times.binary_search(&cross.time) else {
        return;
    };
    let last = i64::try_from(times.len()).unwrap_or(i64::MAX) - 1;
    let to = (i64::try_from(at).unwrap_or(0) + by).clamp(0, last.max(0));
    let Some(time) = usize::try_from(to).ok().and_then(|i| times.get(i)) else {
        return;
    };
    cross.time = *time;
    v.cross = Some(cross);
    let range = v.time.visible(times, cols);
    let (start, end) = (
        i64::try_from(range.start).unwrap_or(0),
        i64::try_from(range.end).unwrap_or(0),
    );
    if to < start {
        v.time.pan(to - start, times, cols);
    } else if to >= end {
        v.time.pan(to - end + 1, times, cols);
    }
}

/// The crosshair on the keys, on the newest bar in view, halfway down
/// the first pane.
fn cross_on(v: &mut View, seen: &Seen) {
    let (_, cols) = seen.frame.columns();
    let range = v.time.visible(&seen.times, cols);
    let time = range.end.checked_sub(1).and_then(|i| seen.times.get(i));
    let pane = seen.frame.panes.first();
    if let (Some(time), Some(pane)) = (time, pane) {
        v.cross = Some(Cross {
            time: *time,
            y: pane.y + pane.height / 2,
            keys: true,
        });
    }
}

pub(crate) fn on_key(h: Handlers) -> impl Fn(&KeyEvent) -> Handled {
    move |key: &KeyEvent| {
        if !(key.mods.is_empty() || key.mods == Mods::SHIFT) {
            return Handled::No;
        }
        let seen = h.seen.borrow();
        let (_, cols) = seen.frame.columns();
        let times = &seen.times[..];
        let mut v = h.view.get();
        let step = (v.time.slots(cols) / 8).max(1);
        let keys = v.cross.is_some_and(|c| c.keys);
        match key.code {
            KeyCode::Char('h') | KeyCode::Left if keys => cross_by(&mut v, &seen, -1),
            KeyCode::Char('l') | KeyCode::Right if keys => cross_by(&mut v, &seen, 1),
            KeyCode::Char('k') | KeyCode::Up if keys => {
                v.cross = v.cross.map(|c| Cross {
                    y: seen.row_by(c.y, true),
                    ..c
                });
            }
            KeyCode::Char('j') | KeyCode::Down if keys => {
                v.cross = v.cross.map(|c| Cross {
                    y: seen.row_by(c.y, false),
                    ..c
                });
            }
            KeyCode::Char('h') | KeyCode::Left => v.time.pan(-step, times, cols),
            KeyCode::Char('l') | KeyCode::Right => v.time.pan(step, times, cols),
            KeyCode::Char('c') if keys => v.cross = None,
            KeyCode::Char('c') => cross_on(&mut v, &seen),
            KeyCode::Esc if v.cross.is_some() => v.cross = None,
            KeyCode::Char('+' | '=') => v.time.zoom(true, None, times, cols),
            KeyCode::Char('-') => v.time.zoom(false, None, times, cols),
            KeyCode::End => v.time.newest(),
            KeyCode::Home => v.time.oldest(times, cols),
            KeyCode::Char('L') => v.log = !v.log,
            _ => return Handled::No,
        }
        drop(seen);
        h.set(v);
        Handled::Yes
    }
}

pub(crate) fn on_mouse(h: Handlers) -> impl Fn(&MouseEvent) -> Handled {
    move |mouse: &MouseEvent| {
        let seen = h.seen.borrow();
        let (left, cols) = seen.frame.columns();
        let times = &seen.times[..];
        let mut v = h.view.get();
        // Where it is in the chart's own cells, held at its edges past
        // them, and its column in the plots.
        let local = (
            mouse.x.saturating_sub(mouse.area.x),
            mouse.y.saturating_sub(mouse.area.y),
        );
        let x = local.0.saturating_sub(left);
        match mouse.kind {
            MouseKind::ScrollUp | MouseKind::ScrollDown => {
                let up = mouse.kind == MouseKind::ScrollUp;
                if mouse.mods.contains(Mods::CTRL) {
                    let at = x.min(cols.saturating_sub(1));
                    v.time.zoom(up, Some(at), times, cols);
                } else {
                    let step = (v.time.slots(cols) / 6).max(1) * i64::from(mouse.repeat.max(1));
                    v.time.pan(if up { -step } else { step }, times, cols);
                }
                v.cross = seen.hit(&v.time, local).or(v.cross.filter(|c| c.keys));
            }
            MouseKind::Down => {
                v.drag = Some((x, v.time));
                v.cross = None;
            }
            MouseKind::Drag => {
                let Some((from, start)) = v.drag else {
                    return Handled::No;
                };
                let spacing = i64::from(start.bar_spacing().max(1));
                let bars = (i64::from(from) - i64::from(x)) / spacing;
                v.time = start;
                v.time.pan(bars, times, cols);
            }
            MouseKind::Up => {
                v.drag = None;
                v.cross = seen.hit(&v.time, local);
            }
            MouseKind::Move => v.cross = seen.hit(&v.time, local),
        }
        drop(seen);
        h.set(v);
        Handled::Yes
    }
}

pub(crate) fn on_hover(h: Handlers) -> impl Fn(bool) {
    move |over: bool| {
        let mut v = h.view.get();
        if !over && v.cross.is_some_and(|c| !c.keys) {
            v.cross = None;
            h.set(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
    use ratatui_core::layout::Rect;

    use super::*;
    use crate::frame::Frame;

    fn times(n: i64) -> Rc<[NaiveDateTime]> {
        let start = NaiveDate::from_ymd_opt(2026, 12, 21)
            .and_then(|d| d.and_hms_opt(9, 0, 0))
            .unwrap_or_default();
        (0..n).map(|i| start + TimeDelta::minutes(i)).collect()
    }

    fn seen(n: i64) -> Seen {
        Seen {
            frame: Frame::new(Rect::new(1, 1, 48, 20), &[3, 1], 8),
            times: times(n),
            main: None,
        }
    }

    #[test]
    fn the_crosshair_hits_the_bar_whose_slot_holds_the_mouse() {
        let seen = seen(100);
        let scale = TimeScale::new();
        // Plots from column 1, 40 wide: 20 bars, 80 to 99.
        let hit = seen.hit(&scale, (1 + 39, 5));
        assert_eq!(hit.map(|c| c.time), seen.times.get(99).copied());
        let hit = seen.hit(&scale, (1, 5));
        assert_eq!(hit.map(|c| c.time), seen.times.get(80).copied());
        assert_eq!(hit.map(|c| c.y), Some(5));
    }

    #[test]
    fn the_crosshair_misses_off_the_panes() {
        let seen = seen(100);
        let scale = TimeScale::new();
        // Left of the plots, on the axis, on the legend, on the line
        // between the panes and on the time axis.
        assert_eq!(seen.hit(&scale, (0, 5)), None);
        assert_eq!(seen.hit(&scale, (45, 5)), None);
        assert_eq!(seen.hit(&scale, (10, 1)), None);
        let gap = seen.frame.panes[0].bottom();
        assert_eq!(seen.hit(&scale, (10, gap)), None);
        assert_eq!(seen.hit(&scale, (10, gap + 1)).map(|c| c.y), Some(gap + 1));
        assert_eq!(
            seen.frame.time.and_then(|y| seen.hit(&scale, (10, y))),
            None
        );
    }

    #[test]
    fn the_crosshair_misses_slots_with_no_bar() {
        let seen = seen(5);
        let scale = TimeScale::new();
        // 5 bars at the right of 20 slots.
        assert_eq!(seen.hit(&scale, (2, 5)), None);
        assert!(seen.hit(&scale, (39, 5)).is_some());
    }

    #[test]
    fn its_row_steps_over_the_line_between_panes() {
        let seen = seen(5);
        let first = seen.frame.panes[0];
        let below = seen.row_by(first.bottom() - 1, false);
        assert_eq!(below, first.bottom() + 1);
        assert_eq!(seen.row_by(below, true), first.bottom() - 1);
        assert_eq!(seen.row_by(first.y, true), first.y);
    }
}
