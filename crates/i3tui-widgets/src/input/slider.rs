//! A number on a slider: `━━━━●──── 40`, from its least to its most by
//! a step. Left and Right (`h`, `l`) move it a step, `PageUp` and `PageDown`
//! ten, Home and End to its ends; a click on the track sets it there.

use i3tui_tiles::{Chord, Key, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use super::{FieldInput, Value, chosen_style};

/// How many cells the number after the track is given at least.
const NUMBER_ROOM: u16 = 6;

/// A number from `min` to `max` by `step`, on a slider.
#[derive(Debug, Clone, PartialEq)]
pub struct SliderInput {
    min: f64,
    max: f64,
    step: f64,
    at: f64,
}

impl SliderInput {
    /// From `min` to `max` by `step` (a step not above 0 is one
    /// hundredth of the range), at `min`.
    #[must_use]
    pub fn new(min: f64, max: f64, step: f64) -> Self {
        // An end that is not a number is 0, an infinite one the largest
        // finite: a slider's ends are drawn and stepped between.
        let (min, max) = (
            crate::num::saturate(min).unwrap_or(0.0),
            crate::num::saturate(max).unwrap_or(0.0),
        );
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        let step = if step > 0.0 && step.is_finite() {
            step
        } else {
            (crate::num::span(min, max) / 100.0).max(f64::EPSILON)
        };
        Self {
            min,
            max,
            step,
            at: min,
        }
    }

    /// At `at`, held to the range and put on a step.
    #[must_use]
    pub fn at(mut self, at: f64) -> Self {
        self.set(at);
        self
    }

    /// Its number.
    #[must_use]
    pub const fn number(&self) -> f64 {
        self.at
    }

    /// Set to `at`, held to the range and put on the nearest step; at
    /// or past an end, that end, on a step or not.
    pub fn set(&mut self, at: f64) {
        // NaN gets through a clamp, and an infinity has no step to sit on.
        if !at.is_finite() {
            return;
        }
        if at >= self.max {
            self.at = self.max;
            return;
        }
        let steps = ((at - self.min) / self.step).round();
        self.at = (self.min + steps * self.step).clamp(self.min, self.max);
    }

    /// Moved `steps` steps (back when negative), from the step it is on
    /// or, off one (at the most), the step it passes first.
    pub fn nudge(&mut self, steps: f64) {
        let now = (self.at - self.min) / self.step;
        let on = if (now - now.round()).abs() < 1e-9 {
            now.round()
        } else if steps < 0.0 {
            now.ceil()
        } else {
            now.floor()
        };
        self.set(self.min + (on + steps) * self.step);
    }

    /// How far along it is, 0 to 1.
    fn along(&self) -> f64 {
        crate::num::fraction(self.at, self.min, self.max)
    }

    /// The track's cells in `area`: all but the number's room.
    fn track(area: Rect) -> u16 {
        area.width.saturating_sub(NUMBER_ROOM + 1).max(1)
    }

    /// The number as shown: whole when the step is whole, else with as
    /// many places as the step and the start have (0.25 is never 0.2).
    fn shown(&self) -> String {
        let room = usize::from(NUMBER_ROOM);
        if self.step.fract() == 0.0 && self.min.fract() == 0.0 {
            crate::num::fit(self.at, 0, room)
        } else {
            let places = decimals(self.step).max(decimals(self.min)).max(1);
            crate::num::fit(self.at, places, room)
        }
    }
}

/// How many decimal places `x` has, up to six.
fn decimals(x: f64) -> usize {
    let mut scaled = x.abs();
    for places in 0..6 {
        if (scaled - scaled.round()).abs() < 1e-9 * scaled.max(1.0) {
            return places;
        }
        scaled *= 10.0;
    }
    6
}

impl FieldInput for SliderInput {
    fn key(&mut self, chord: Chord) -> bool {
        // A Ctrl or Alt chord is a line's editing key (Ctrl+h deletes),
        // not this input's.
        if chord.ctrl || chord.alt || chord.modifier {
            return false;
        }
        match chord.key {
            Key::Right | Key::Char('l') => self.nudge(1.0),
            Key::Left | Key::Char('h') => self.nudge(-1.0),
            Key::PageUp => self.nudge(10.0),
            Key::PageDown => self.nudge(-10.0),
            Key::Home => self.set(self.min),
            Key::End => self.set(self.max),
            _ => return false,
        }
        true
    }

    fn value(&self, _label: &str) -> Result<Value, String> {
        Ok(Value::Number(self.at))
    }

    fn click(&mut self, at: Position, area: Rect) -> bool {
        let track = Self::track(area);
        let along = at.x.saturating_sub(area.x);
        if along >= track {
            return false;
        }
        let share = if track > 1 {
            f64::from(along) / f64::from(track - 1)
        } else {
            0.0
        };
        // Between the ends, never past either: `max - min` overflows when
        // they span most of an f64.
        self.set(self.min * (1.0 - share) + self.max * share);
        true
    }

    fn draw(&self, area: Rect, theme: &Theme, focused: bool, buf: &mut Buffer) -> Option<Position> {
        if area.width == 0 || area.height == 0 {
            return None;
        }
        let ascii = theme.glyphs.cursor.is_ascii();
        let (done, knob, left) = if ascii {
            ("=", "O", "-")
        } else {
            ("━", "●", "─")
        };
        let track = Self::track(area);
        let knob_at = u16::try_from(crate::num::cells(self.along(), usize::from(track - 1)))
            .unwrap_or(track - 1);
        let style = chosen_style(theme, focused);
        for x in 0..track {
            let (mark, mark_style) = match x.cmp(&knob_at) {
                std::cmp::Ordering::Less => (done, style),
                std::cmp::Ordering::Equal => (knob, style),
                std::cmp::Ordering::Greater => (left, theme.dim()),
            };
            crate::put_in(buf, area, (area.x + x, area.y), mark, 1, mark_style);
        }
        let number = self.shown();
        crate::put_in(
            buf,
            area,
            (area.x + track + 1, area.y),
            &number,
            usize::from(NUMBER_ROOM),
            style,
        );
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_steps_within_its_range_and_a_click_sets_it_where_it_lands() {
        let mut volume = SliderInput::new(0.0, 100.0, 5.0).at(42.0);
        assert!((volume.number() - 40.0).abs() < 1e-9, "on a step");
        volume.key(Chord::plain(Key::Right));
        volume.key(Chord::plain(Key::PageUp));
        assert!((volume.number() - 95.0).abs() < 1e-9);
        volume.key(Chord::plain(Key::PageUp));
        assert_eq!(volume.value("V"), Ok(Value::Number(100.0)), "held");
        // 21 cells: a track of 14 and the number's 7.
        let area = Rect::new(2, 0, 21, 1);
        assert!(volume.click(Position::new(2, 0), area));
        assert_eq!(volume.number(), 0.0, "the track's start");
        assert!(volume.click(Position::new(2 + 13, 0), area));
        assert_eq!(volume.number(), 100.0, "its end");
        assert!(!volume.click(Position::new(2 + 15, 0), area), "the number");
        let theme = Theme::default();
        let mut buf = Buffer::empty(Rect::new(0, 0, 24, 1));
        volume.draw(area, &theme, false, &mut buf);
        assert_eq!(buf[(15, 0)].symbol(), "●", "the knob at the end");
        assert_eq!(buf[(17, 0)].symbol(), "1");
    }
}
