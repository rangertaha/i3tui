//! A List row's fields that aren't shown, opened as levels: Tron panels
//! that slide in from the right over the rows. A field holding an object
//! or an array opens the next level. The level behind the open one
//! narrows to a short name, and the ones before it to one-cell strips.

use std::collections::HashMap;
use std::time::Duration;

use i3tui_kernel::{
    Canvas, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, Limits, Mods, MouseEvent, Size,
    Stack, leaf,
};
use i3tui_rows::{Model, Row, Tone, inside, number_of, shown};
use i3tui_theme::Role;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Modifier, Style};
use serde_json::{Map, Value};

use crate::base::{Shrink, Skin, bold, use_frame, write, write_fit};
use crate::drawer::Drawer;
use crate::layer::{Anchor, Floating, INSET, Panel, Place, Want, Z, use_layer};
use crate::list::Numbers;
use crate::rows::marks::{
    FLASH, SLIDE, alert_tone, field_text, flash, opens, sign_tone, slide_in, styling, text_tone,
    trend_tone,
};
use i3tui_text::cells::width;

/// Narrower than this (`Sm`), the open level covers all but the strips.
const SMALL: u16 = 60;

/// The cells the level behind the open one keeps, enough for a short
/// name.
const BEHIND: u16 = 12;

/// The fewest cells the open level gets when strips crowd it out.
const LEAST_TOP: u16 = 8;

/// The smallest area levels are drawn in, across and down.
const LEAST: (u16, u16) = (10, 3);

/// The `(x, width)` of each level, the List's own rows first, in
/// `width` cells. The open level is last.
///
/// The open level takes `top_need`, kept between half and 90% of the
/// width, and the level behind it what's left past the strips. Below
/// `Sm` the open level takes all but the strips. When the level behind
/// would get fewer than 12 cells, the oldest strips fold into one `…`
/// strip at x 0, which every folded level shares.
pub(crate) fn layout(
    width: u16,
    levels: usize,
    top_need: u16,
    _behind_need: u16,
) -> Vec<(u16, u16)> {
    if levels == 0 || width == 0 {
        return Vec::new();
    }
    if levels == 1 {
        return vec![(0, width)];
    }
    let n = u16::try_from(levels).unwrap_or(u16::MAX);
    let small = width < SMALL;
    let most = u16::try_from(u32::from(width) * 9 / 10).unwrap_or(width);
    let top_w = if small {
        width.saturating_sub(n - 1)
    } else {
        top_need.clamp(width / 2, most)
    };
    let rest = width - top_w;
    let mut strips = n - 2;
    let behind_w = if small {
        // Too many strips for a small List: fold them so the open level
        // keeps a few cells.
        while width.saturating_sub(strips + 1) < LEAST_TOP && strips > 1 {
            strips -= 1;
        }
        1
    } else {
        while rest.saturating_sub(strips) < BEHIND && strips > 1 {
            strips -= 1;
        }
        rest.saturating_sub(strips)
    };
    let folded = n - 2 - strips;
    let mut out: Vec<(u16, u16)> = (0..n - 2).map(|i| (i.saturating_sub(folded), 1)).collect();
    let behind_x = strips.min(width);
    let behind_w = behind_w.min(width - behind_x);
    out.push((behind_x, behind_w));
    let top_x = behind_x + behind_w;
    out.push((top_x, width - top_x));
    out
}

/// One level: a row's hidden fields, or a field's object or array.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Level {
    /// Its part of the breadcrumb: the row's name, then each field's.
    title: String,
    /// The field it shows, from the row, outermost first. Empty for the
    /// row's own fields.
    path: Vec<String>,
    /// What it shows as of the last frame.
    value: Value,
    /// The entry the cursor is on.
    cursor: usize,
}

/// Where a level was drawn, for clicks.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    /// Its place in the stack.
    level: usize,
    x: u16,
    width: u16,
    /// The line of its first entry shown, and that entry.
    first_y: u16,
    first: usize,
    /// How many entries it showed.
    count: usize,
    fold: bool,
}

/// The levels open on a List, kept between frames.
#[derive(Default)]
pub(crate) struct Levels {
    stack: Vec<Level>,
    /// The key of the row they show.
    row: String,
    /// The labels of the row's fields, by key.
    labels: HashMap<String, String>,
    /// Entries that changed, by their path from the row, with which way
    /// a number moved and when.
    flashes: HashMap<Vec<String>, (Option<bool>, Duration)>,
    /// When the open level opened, for its slide. None until the next
    /// frame stamps it, so a slide starts on the frame's clock.
    opened: Option<Duration>,
    /// The open level as last drawn.
    shown: Option<Pane>,
    /// The level that was open, drawn under the one sliding in.
    under: Option<Pane>,
    /// The cells the List's own rows kept before a level opened, held
    /// while it slides in.
    before: Option<u16>,
    /// A level that closed, and when once a frame stamps it, while it
    /// slides out.
    leaving: Option<(Pane, Option<Duration>)>,
    placed: Vec<Drawn>,
    /// The cells the List's own rows kept last frame.
    base: Option<u16>,
    /// The cells the List draws its own rows in this frame.
    collapsed: Option<u16>,
    /// Entry lines the open level showed last frame, for page moves.
    lines: usize,
    /// The last frame's time, for what handlers do between frames.
    now: Duration,
}

/// What a key did to the levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Took {
    /// Nothing: the List may use it.
    No,
    /// The levels used it.
    Yes,
    /// It asks for the actions on the field under the open level's
    /// cursor.
    Actions,
}

/// The field under the open level's cursor.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Here {
    /// From the row, outermost first.
    pub(crate) path: Vec<String>,
    pub(crate) value: Value,
    /// The path in words: `NVDA › author › desk`.
    pub(crate) title: String,
    /// Its line as last drawn, from the List's inside top left.
    pub(crate) spot: Option<Rect>,
}

impl Levels {
    pub(crate) fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    /// The key of the row open, while one is.
    pub(crate) fn row(&self) -> Option<&str> {
        self.is_open().then_some(self.row.as_str())
    }

    /// The cells the List's own rows keep while levels are open, for
    /// clicks.
    pub(crate) fn base(&self) -> Option<u16> {
        self.base
    }

    /// The cells the List draws its own rows in. While a level slides in
    /// they stay as they were, so it slides over them.
    pub(crate) fn collapsed(&self) -> Option<u16> {
        self.collapsed
    }

    /// A level opened: it slides in from the next frame, over what was
    /// drawn before.
    fn opening(&mut self) {
        self.opened = None;
        self.leaving = None;
        self.under.clone_from(&self.shown);
        self.before = self.base;
    }

    /// Shows row `key` in place of the open one, when the List's cursor
    /// moved there. Nothing slides, and flashes keep going.
    pub(crate) fn follow(&mut self, model: &Model, key: &str, shown: &[String]) {
        let opened = self.opened;
        let flashes = std::mem::take(&mut self.flashes);
        let (under, before) = (self.under.take(), self.before);
        if self.open(model, key, shown) {
            self.opened = opened;
            self.flashes = flashes;
            self.under = under;
            self.before = before;
        }
    }

    /// Opens row `key`'s fields not shown as level 1, closing the rest.
    /// A row with none opens nothing, and closes what's open.
    pub(crate) fn open(&mut self, model: &Model, key: &str, shown: &[String]) -> bool {
        let field = own_field(shown);
        let fields = model.get(key).map(|row| (hidden(model, row, field), row));
        let Some(((map, labels), row)) = fields.filter(|((map, _), _)| !map.is_empty()) else {
            self.close();
            return false;
        };
        self.stack = vec![Level {
            title: row_title(row, shown),
            path: Vec::new(),
            value: Value::Object(map),
            cursor: 0,
        }];
        key.clone_into(&mut self.row);
        self.labels = labels;
        self.flashes.clear();
        self.opening();
        true
    }

    /// Closes every level, the open one sliding out.
    pub(crate) fn close(&mut self) {
        if self.is_open() {
            self.stack.clear();
            self.leaving = self.shown.take().map(|pane| (pane, None));
        }
    }

    /// Closes the open level, sliding it out.
    fn back(&mut self) {
        self.stack.pop();
        self.leaving = self.shown.take().map(|pane| (pane, None));
    }

    /// Opens the entry under the open level's cursor as the next level,
    /// if it's an object or an array with something in it.
    pub(crate) fn enter(&mut self) -> bool {
        let Some(top) = self.stack.last() else {
            return false;
        };
        let Some((key, value)) = entries(&top.value)
            .into_iter()
            .nth(top.cursor)
            .filter(|(_, v)| opens(v))
            .map(|(k, v)| (k, v.clone()))
        else {
            return false;
        };
        let title = if top.path.is_empty() {
            self.labels
                .get(&key)
                .cloned()
                .unwrap_or_else(|| key.clone())
        } else {
            key.clone()
        };
        let mut path = top.path.clone();
        path.push(key);
        self.stack.push(Level {
            title,
            path,
            value,
            cursor: 0,
        });
        self.opening();
        true
    }

    /// Opens the field at `path` from the row as the next level, if a
    /// level shows the field it's in. The levels after that one close.
    pub(crate) fn open_path(&mut self, path: &[String]) -> bool {
        let Some((key, outer)) = path.split_last() else {
            return false;
        };
        let Some(level) = self.stack.iter().position(|l| l.path == outer) else {
            return false;
        };
        let Some(at) = entries(&self.stack[level].value)
            .iter()
            .position(|(k, _)| k == key)
        else {
            return false;
        };
        self.stack.truncate(level + 1);
        self.stack[level].cursor = at;
        self.enter()
    }

    /// Puts level `level`'s cursor on `entry`, closing the levels after
    /// it, and opens the entry if it holds more.
    fn pick(&mut self, level: usize, entry: usize) {
        if level >= self.stack.len() {
            return;
        }
        self.stack.truncate(level + 1);
        if let Some(top) = self.stack.last_mut() {
            let last = entries(&top.value).len().saturating_sub(1);
            top.cursor = entry.min(last);
        }
        self.enter();
    }

    /// The field under the open level's cursor, while one is open.
    pub(crate) fn here(&self, model: &Model) -> Option<Here> {
        let level = self.stack.len().checked_sub(1)?;
        let top = &self.stack[level];
        let (key, value) = entries(&top.value).into_iter().nth(top.cursor)?;
        let title = format!(
            "{} › {}",
            self.breadcrumb(level),
            self.name(level, &key, model)
        );
        let spot = self
            .placed
            .iter()
            .find(|d| d.level == level && !d.fold)
            .and_then(|d| {
                let line = top.cursor.checked_sub(d.first).filter(|l| *l < d.count)?;
                let y = d.first_y.saturating_add(u16::try_from(line).ok()?);
                Some(Rect::new(d.x, y, d.width, 1))
            });
        let mut path = top.path.clone();
        path.push(key);
        Some(Here {
            path,
            value: value.clone(),
            title,
            spot,
        })
    }

    /// A key while levels are open: the open level takes it.
    pub(crate) fn key(&mut self, key: &KeyEvent) -> Took {
        let none = key.mods.is_empty();
        let plain = none || key.mods == Mods::SHIFT;
        let ctrl = key.mods == Mods::CTRL;
        let page = self.lines.max(1);
        let Some(top) = self.stack.last_mut() else {
            return Took::No;
        };
        let last = entries(&top.value).len().saturating_sub(1);
        let at = top.cursor;
        let to = match key.code {
            KeyCode::Char('j') | KeyCode::Down if none => Some(at.saturating_add(1)),
            KeyCode::Char('k') | KeyCode::Up if none => Some(at.saturating_sub(1)),
            KeyCode::Char('d') if ctrl => Some(at.saturating_add((page / 2).max(1))),
            KeyCode::Char('u') if ctrl => Some(at.saturating_sub((page / 2).max(1))),
            KeyCode::Char('f') if ctrl => Some(at.saturating_add(page)),
            KeyCode::Char('b') if ctrl => Some(at.saturating_sub(page)),
            KeyCode::PageDown if none => Some(at.saturating_add(page)),
            KeyCode::PageUp if none => Some(at.saturating_sub(page)),
            KeyCode::Home if none => Some(0),
            KeyCode::End if none => Some(last),
            KeyCode::Char('G') if plain => Some(last),
            _ => None,
        };
        if let Some(to) = to {
            crate::base::note_edge(at, to.min(last));
            top.cursor = to.min(last);
            return Took::Yes;
        }
        match key.code {
            // A leaf has nothing to open, so Enter asks for its actions.
            KeyCode::Enter if none => {
                if self.enter() {
                    Took::Yes
                } else {
                    Took::Actions
                }
            }
            KeyCode::Char('a') if none => Took::Actions,
            KeyCode::Esc | KeyCode::Char('h') if none => {
                self.back();
                Took::Yes
            }
            _ => Took::No,
        }
    }

    /// A click at `(x, y)` from the List's inside top left, past its own
    /// rows.
    pub(crate) fn click(&mut self, x: u16, y: u16) {
        let Some(d) = self
            .placed
            .iter()
            .rev()
            .find(|d| x >= d.x && x - d.x < d.width)
            .copied()
        else {
            return;
        };
        let line = usize::from(y.saturating_sub(d.first_y));
        if d.fold {
            self.stack.truncate(d.level + 1);
        } else if y >= d.first_y && line < d.count {
            self.pick(d.level, d.first + line);
        } else if d.level + 1 < self.stack.len() {
            self.stack.truncate(d.level + 1);
        }
    }

    /// A right-click at `(x, y)`: puts the cursor on the entry there,
    /// closing the levels after its own, without opening it. Says
    /// whether an entry was there.
    pub(crate) fn point(&mut self, x: u16, y: u16) -> bool {
        let Some(d) = self
            .placed
            .iter()
            .rev()
            .find(|d| x >= d.x && x - d.x < d.width)
            .copied()
        else {
            return false;
        };
        let line = usize::from(y.saturating_sub(d.first_y));
        if d.fold || y < d.first_y || line >= d.count || d.level >= self.stack.len() {
            return false;
        }
        self.stack.truncate(d.level + 1);
        if let Some(top) = self.stack.last_mut() {
            let last = entries(&top.value).len().saturating_sub(1);
            top.cursor = (d.first + line).min(last);
        }
        true
    }

    /// The wheel over the open level moves its cursor.
    pub(crate) fn wheel(&mut self, down: bool, rows: usize) {
        if let Some(top) = self.stack.last_mut() {
            let last = entries(&top.value).len().saturating_sub(1);
            top.cursor = if down {
                top.cursor.saturating_add(rows).min(last)
            } else {
                top.cursor.saturating_sub(rows)
            };
        }
    }

    /// Reads the open row again: values that changed flash, a level
    /// whose field went closes, and every level closes if the row went.
    pub(crate) fn refresh(&mut self, model: &Model, shown: &[String], now: Duration) {
        let field = own_field(shown);
        self.now = now;
        self.flashes
            .retain(|_, (_, at)| now.saturating_sub(*at) < FLASH);
        if self.stack.is_empty() {
            return;
        }
        let Some(row) = model.get(&self.row) else {
            self.close();
            return;
        };
        let (map, labels) = hidden(model, row, field);
        if map.is_empty() {
            self.close();
            return;
        }
        self.labels = labels;
        self.stack[0].title = row_title(row, shown);
        let mut value = Value::Object(map);
        let mut i = 0;
        loop {
            let level = &mut self.stack[i];
            flash_changes(&mut self.flashes, &level.path, &level.value, &value, now);
            level.value = value;
            level.cursor = level
                .cursor
                .min(entries(&level.value).len().saturating_sub(1));
            i += 1;
            if i >= self.stack.len() {
                break;
            }
            let seg = self.stack[i].path.last().cloned().unwrap_or_default();
            let Some(next) =
                inside(&self.stack[i - 1].value, std::slice::from_ref(&seg)).filter(|v| opens(v))
            else {
                self.stack.truncate(i);
                break;
            };
            value = next.clone();
        }
    }

    /// Starts what opened or closed since the last frame sliding on this
    /// frame's clock, and drops slides that are done. Says whether the
    /// open level is sliding in.
    fn stamp(&mut self, still: bool) -> bool {
        let now = self.now;
        if self.is_open() && self.opened.is_none() {
            self.opened = Some(now);
        }
        if let Some((_, at @ None)) = &mut self.leaving {
            *at = Some(now);
        }
        let age = |at: Option<Duration>| now.saturating_sub(at.unwrap_or(now));
        if still
            || self
                .leaving
                .as_ref()
                .is_some_and(|(_, at)| age(*at) >= SLIDE)
        {
            self.leaving = None;
        }
        let entering = self.is_open() && !still && age(self.opened) < SLIDE;
        if !entering {
            self.under = None;
        }
        entering
    }

    /// What to draw this frame over an inside `size` across and down.
    /// [`Levels::base`] and [`Levels::collapsed`] then say where the
    /// List's own rows end.
    pub(crate) fn stage(
        &mut self,
        skin: &Skin,
        size: Rect,
        model: &Model,
        numbers: Numbers,
        red_up: bool,
    ) -> Stage {
        let now = self.now;
        let still = skin.look.still;
        let entering = self.stamp(still);
        let age = |at: Option<Duration>| now.saturating_sub(at.unwrap_or(now));
        self.placed.clear();
        self.base = None;
        self.collapsed = None;
        let tiny = size.width < LEAST.0 || size.height < LEAST.1;
        // Its Drawer slides it out.
        let leaving = self
            .leaving
            .as_ref()
            .filter(|_| !tiny)
            .map(|(pane, _)| pane.clone());
        let mut sliding = leaving.is_some();
        if self.stack.is_empty() || tiny {
            self.shown = None;
            return Stage {
                behind: Vec::new(),
                open: None,
                leaving,
                dim: 0,
                sliding,
                flashing: !self.flashes.is_empty(),
            };
        }
        let look = Look::of(skin, model, &self.row, red_up, numbers);
        let n = self.stack.len() + 1;
        let top = self.stack.len() - 1;
        let need = self.need(top, &look, model);
        let rects = layout(size.width, n, need, 0);
        self.base = rects.first().map(|r| r.1);
        self.collapsed = if entering { self.before } else { self.base };
        let folds = rects.iter().filter(|r| **r == (0, 1)).count();
        let mut behind = Vec::new();
        for (level, &(x, w)) in rects.iter().enumerate().skip(1).map(|(i, r)| (i - 1, r)) {
            let fold = folds > 1 && (x, w) == (0, 1);
            let newest_fold = fold && rects.get(level + 2) != Some(&(0, 1));
            if fold && !newest_fold {
                continue;
            }
            let kind = if level == top {
                Kind::Open
            } else if fold {
                Kind::Fold
            } else if w <= 1 {
                Kind::Strip
            } else {
                Kind::Narrow
            };
            let rect = Rect::new(x, 0, w, size.height);
            let pane = self.pane(level, rect, kind, &look, model);
            let mut drawn = Drawn {
                level,
                x,
                width: w,
                first_y: pane.first_y(),
                first: pane.first,
                count: pane.rows.len(),
                fold,
            };
            if kind == Kind::Open {
                self.lines = pane.lines;
                self.shown = Some(pane.clone());
                // Its Drawer slides it in; clicks land where it's drawn,
                // sliding or not.
                let shift = if entering {
                    sliding = true;
                    slide_in(age(self.opened), w)
                } else {
                    0
                };
                drawn.x = x.saturating_add(shift);
                drawn.width = w.saturating_sub(shift);
                self.placed.push(drawn);
                // The level that was open stays under it until it's in.
                let under = self.under.clone().into_iter();
                return Stage {
                    behind: behind.into_iter().chain(under).collect(),
                    dim: if entering { size.width } else { x },
                    open: Some(pane),
                    leaving,
                    sliding,
                    flashing: !self.flashes.is_empty(),
                };
            }
            self.placed.push(drawn);
            behind.push(pane);
        }
        Stage {
            behind,
            open: None,
            leaving,
            dim: 0,
            sliding,
            flashing: !self.flashes.is_empty(),
        }
    }

    /// The cells level `level` wants open: its widest `name  value` and
    /// its title, with its inset.
    fn need(&self, level: usize, look: &Look<'_>, model: &Model) -> u16 {
        let lvl = &self.stack[level];
        let list = entries(&lvl.value);
        let digits = look.digits(list.len());
        let names = list
            .iter()
            .map(|(k, _)| width(&self.name(level, k, model)).get())
            .max()
            .unwrap_or(0);
        let values = list
            .iter()
            .map(|(_, v)| width(&field_text(Some(v), "—")).get())
            .max()
            .unwrap_or(0);
        let row = digits + names + 2 + values + 2;
        let title = width(&self.breadcrumb(level)).get();
        row.max(title).saturating_add(INSET.0 * 2)
    }

    /// An entry's name: a row field's label, else its key or index.
    fn name(&self, level: usize, key: &str, model: &Model) -> String {
        if level == 0 {
            if let Some(label) = self.labels.get(key) {
                return label.clone();
            }
            if let Some(column) = model.column(key) {
                return column.name.clone();
            }
        }
        key.to_owned()
    }

    /// The path to level `level` in words: `NVDA › author`.
    fn breadcrumb(&self, level: usize) -> String {
        self.stack[..=level]
            .iter()
            .map(|l| l.title.as_str())
            .collect::<Vec<_>>()
            .join(" › ")
    }

    /// Level `level` drawn as `kind` in `rect`.
    fn pane(&self, level: usize, rect: Rect, kind: Kind, look: &Look<'_>, model: &Model) -> Pane {
        let lvl = &self.stack[level];
        let list = entries(&lvl.value);
        let open = kind == Kind::Open;
        let alert = (level == 0).then(|| look.alert.clone()).flatten();
        // The edges take the first and last lines, the title the next.
        let lines = usize::from(rect.height.saturating_sub(3 + u16::from(alert.is_some())));
        let first = if lines == 0 {
            0
        } else {
            lvl.cursor.saturating_sub(lines - 1)
        };
        let digits = if open { look.digits(list.len()) } else { 0 };
        let mut rows = Vec::new();
        for (i, (key, value)) in list.iter().enumerate().skip(first).take(lines) {
            let cursor = i == lvl.cursor;
            let (tone, trend) = if level == 0 {
                field_tone(model, &self.row, key, value)
            } else {
                (None, None)
            };
            // A field's tone colours its text only. Grounds come from a
            // flash and the cursor.
            let mut style = tone.map_or(look.text, |t| look.skin_tone(t).0);
            let mut ground = None;
            let mut name_style = if tone.is_some() { style } else { look.muted };
            if !open {
                name_style = style;
            }
            let mut path = lvl.path.clone();
            path.push(key.clone());
            let mut flashed = false;
            if let Some(&(dir, _)) = self.flashes.get(&path)
                && let Some(flash) = flash(look.skin, dir, tone, look.red_up)
            {
                style = flash;
                name_style = flash;
                ground = Some(flash);
                flashed = true;
            }
            // The cursor's ground wins over a flash, which keeps its text.
            if cursor {
                let keep = |s: Style| match s.fg.filter(|_| tone.is_some() || flashed) {
                    Some(fg) => look.chosen.fg(fg),
                    None => look.chosen,
                };
                style = keep(style);
                name_style = keep(name_style);
                ground = Some(look.chosen);
            }
            let number = match look.numbers {
                Numbers::Off => String::new(),
                _ if !open => String::new(),
                Numbers::On => (i + 1).to_string(),
                Numbers::Relative if cursor => (i + 1).to_string(),
                Numbers::Relative => i.abs_diff(lvl.cursor).to_string(),
            };
            let arrow = trend.filter(|_| open).map(|up| {
                let (style, _) = look.skin_tone(trend_tone(up));
                (if up { "▲" } else { "▼" }, style)
            });
            rows.push(PaneRow {
                number,
                name: self.name(level, key, model),
                value: if open {
                    field_text(Some(value), "—")
                } else {
                    String::new()
                },
                name_style,
                style,
                ground,
                arrow,
                cursor,
            });
        }
        let name_w = rows.iter().map(|r| width(&r.name).get()).max().unwrap_or(0);
        let value_w = rows
            .iter()
            .map(|r| width(&r.value).get())
            .max()
            .unwrap_or(0);
        Pane {
            level,
            rect,
            shift: 0,
            kind,
            title: if open {
                self.breadcrumb(level)
            } else {
                lvl.title.clone()
            },
            alert,
            rows,
            first,
            lines,
            digits,
            name_w,
            value_w,
            panel: look.panel.clone(),
            title_style: look.title,
            muted: look.muted,
            bar: look.bar,
        }
    }
}

/// The row's fields that aren't shown, schema fields first in schema
/// order, then the rest by name, and the schema's labels by key.
fn hidden(
    model: &Model,
    row: &Row,
    field: Option<&str>,
) -> (Map<String, Value>, HashMap<String, String>) {
    let skip = |key: &str| styling(key) || key == "key" || Some(key) == field;
    let mut map = Map::new();
    let mut labels = HashMap::new();
    for column in model.columns() {
        if skip(&column.key) {
            continue;
        }
        if let Some(value) = row.cells.get(&column.key) {
            map.insert(column.key.clone(), value.clone());
            labels.insert(column.key.clone(), column.name.clone());
        }
    }
    let mut rest: Vec<(&String, &Value)> = row
        .cells
        .iter()
        .filter(|(key, _)| !skip(key) && !map.contains_key(*key))
        .collect();
    rest.sort_by(|a, b| a.0.cmp(b.0));
    for (key, value) in rest {
        map.insert(key.clone(), value.clone());
    }
    (map, labels)
}

/// The row's own field the List shows, when it's one. A field inside
/// another hides nothing from the levels.
pub(crate) fn own_field(shown: &[String]) -> Option<&str> {
    match shown {
        [one] => Some(one),
        _ => None,
    }
}

/// The row's name in a breadcrumb: the field the List shows, nested or
/// not, else its key.
fn row_title(row: &Row, path: &[String]) -> String {
    i3tui_rows::value_at(row, path)
        .map(|v| shown(Some(v)))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| row.key.clone())
}

/// An object's fields or an array's items, by key or index.
fn entries(value: &Value) -> Vec<(String, &Value)> {
    match value {
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        _ => Vec::new(),
    }
}

/// Marks each of `new`'s entries that differs from `old`'s, a number
/// with the way it moved.
fn flash_changes(
    flashes: &mut HashMap<Vec<String>, (Option<bool>, Duration)>,
    path: &[String],
    old: &Value,
    new: &Value,
    now: Duration,
) {
    for (key, value) in entries(new) {
        let Some(was) = inside(old, std::slice::from_ref(&key)).filter(|was| *was != value) else {
            continue;
        };
        let dir = match (number_of(was), number_of(value)) {
            (Some(a), Some(b)) => {
                let o = b.cmp(&a);
                o.is_ne().then(|| o.is_gt())
            }
            _ => None,
        };
        let mut at = path.to_vec();
        at.push(key);
        flashes.insert(at, (dir, now));
    }
}

/// A row field's tone, and the way its trend last moved.
fn field_tone(model: &Model, row: &str, key: &str, value: &Value) -> (Option<Tone>, Option<bool>) {
    let Some(column) = model.column(key) else {
        return (None, None);
    };
    let trend = column.trend.then(|| model.tick_of(row, key)).flatten();
    let sign = || column.sign.then(|| sign_tone(value)).flatten();
    (text_tone(trend, sign, || column.tone), trend)
}

/// The styles a frame's levels share.
struct Look<'a> {
    skin: &'a Skin,
    red_up: bool,
    numbers: Numbers,
    text: Style,
    muted: Style,
    title: Style,
    bar: Style,
    chosen: Style,
    panel: Panel,
    alert: Option<(String, Style)>,
}

impl<'a> Look<'a> {
    fn of(skin: &'a Skin, model: &Model, row: &str, red_up: bool, numbers: Numbers) -> Self {
        let alert = model
            .alerts
            .iter()
            .rev()
            .find(|a| a.row.as_deref() == Some(row))
            .map(|a| {
                let (text, ground) = skin.tone(alert_tone(&a.level), red_up);
                (a.text.clone(), ground.map_or(text, |g| g.patch(text)))
            });
        Self {
            skin,
            red_up,
            numbers,
            text: skin.text(),
            muted: skin.muted(),
            title: skin.ink(skin.role(Role::Title)).patch(bold()),
            bar: skin.ink(skin.glow()),
            chosen: skin.cursor(),
            panel: Panel::new(skin, skin.glow()),
            alert,
        }
    }

    fn skin_tone(&self, tone: Tone) -> (Style, Option<Style>) {
        self.skin.tone(tone, self.red_up)
    }

    /// The width of the numbers for `len` entries, with their gap.
    fn digits(&self, len: usize) -> u16 {
        if self.numbers == Numbers::Off {
            0
        } else {
            width(&len.max(1).to_string()).get() + 1
        }
    }
}

/// How a level is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The open level: a panel of `name  value` rows.
    Open,
    /// The level behind it: a panel of names.
    Narrow,
    /// One cell of its rows' colours.
    Strip,
    /// One `…` cell for the oldest levels folded together.
    Fold,
}

/// One entry as drawn.
#[derive(Clone, Debug, PartialEq)]
struct PaneRow {
    number: String,
    name: String,
    value: String,
    name_style: Style,
    style: Style,
    ground: Option<Style>,
    arrow: Option<(&'static str, Style)>,
    cursor: bool,
}

/// One level as drawn.
#[derive(Clone, Debug, PartialEq)]
struct Pane {
    /// Its place in the stack.
    level: usize,
    /// From the List's inside top left.
    rect: Rect,
    /// Cells it's pushed right, sliding.
    shift: u16,
    kind: Kind,
    title: String,
    alert: Option<(String, Style)>,
    /// The entries in view, from entry `first`.
    rows: Vec<PaneRow>,
    first: usize,
    /// Entry lines it has room for.
    lines: usize,
    digits: u16,
    name_w: u16,
    value_w: u16,
    panel: Panel,
    title_style: Style,
    muted: Style,
    bar: Style,
}

impl Pane {
    /// The line of its first entry.
    fn first_y(&self) -> u16 {
        2 + u16::from(self.alert.is_some())
    }

    fn draw(&self, c: &mut Canvas<'_>) {
        let area = c.area();
        let full = Rect::new(
            area.x
                .saturating_add(self.rect.x)
                .saturating_add(self.shift),
            area.y.saturating_add(self.rect.y),
            self.rect.width,
            self.rect.height,
        );
        if full.intersection(area).is_empty() {
            return;
        }
        // From here on it draws in its own cells, from its top left.
        let mut c = c.within(full);
        let clip = c.area();
        let full = Rect::new(0, 0, full.width, full.height);
        let y0 = full.y + self.first_y();
        match self.kind {
            Kind::Fold => {
                write(&mut c, (full.x, full.y + 1), "…", 1, self.muted);
                return;
            }
            Kind::Strip => {
                for (row, y) in self.rows.iter().zip(y0..) {
                    match row.ground {
                        Some(ground) => write(&mut c, (full.x, y), " ", 1, ground),
                        None => write(&mut c, (full.x, y), "▍", 1, row.style),
                    };
                }
                return;
            }
            Kind::Open | Kind::Narrow => {}
        }
        self.panel.paint(&mut c);
        let open = self.kind == Kind::Open;
        let inset = if open { INSET.0 } else { 1 };
        let left = full.x.saturating_add(inset);
        let right = full.right().saturating_sub(inset);
        let room = right.saturating_sub(left);
        let inner = Rect::new(
            full.x + 1,
            full.y,
            full.width.saturating_sub(2),
            full.height,
        );
        let bottom = full.bottom().saturating_sub(1);
        write_fit(
            &mut c,
            (left, full.y + 1),
            &self.title,
            room,
            Shrink::End,
            self.title_style,
        );
        if let Some((text, style)) = &self.alert {
            let band = Rect::new(inner.x, full.y + 2, inner.width, 1).intersection(clip);
            c.style(band, *style);
            write_fit(&mut c, (left, full.y + 2), text, room, Shrink::End, *style);
        }
        let name_w = if self.name_w + 2 + self.value_w <= room.saturating_sub(self.digits + 2) {
            self.name_w
        } else {
            self.name_w.min(room / 2)
        };
        for (row, y) in self.rows.iter().zip(y0..bottom) {
            if let Some(ground) = row.ground {
                c.style(
                    Rect::new(inner.x, y, inner.width, 1).intersection(clip),
                    ground,
                );
            }
            if row.cursor && open {
                write(&mut c, (inner.x, y), "▌", 1, self.bar);
            }
            if open {
                self.draw_entry(&mut c, row, (left, right, y), name_w);
            } else {
                write_fit(
                    &mut c,
                    (left, y),
                    &row.name,
                    room,
                    Shrink::End,
                    row.name_style,
                );
            }
        }
    }

    /// An open level's entry on line `y`, between `left` and `right`.
    fn draw_entry(
        &self,
        c: &mut Canvas<'_>,
        row: &PaneRow,
        (left, right, y): (u16, u16, u16),
        name_w: u16,
    ) {
        let mut x = left;
        if self.digits > 0 {
            let pad = (self.digits - 1).saturating_sub(width(&row.number).get());
            write(c, (x + pad, y), &row.number, self.digits, self.muted);
            x = x.saturating_add(self.digits);
        }
        let mut end = right;
        if let Some((arrow, style)) = row.arrow {
            end = end.saturating_sub(2);
            write(c, (end + 1, y), arrow, 1, style);
        }
        let nw = name_w.min(end.saturating_sub(x));
        write_fit(c, (x, y), &row.name, nw, Shrink::End, row.name_style);
        x = x.saturating_add(nw + 2);
        let vw = end.saturating_sub(x);
        write_fit(c, (x, y), &row.value, vw, Shrink::End, row.style);
    }
}

/// Every level drawn this frame, over the List's inside.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stage {
    behind: Vec<Pane>,
    open: Option<Pane>,
    leaving: Option<Pane>,
    /// Cells from the left that dim, behind the open level.
    dim: u16,
    sliding: bool,
    flashing: bool,
}

impl Stage {
    fn is_empty(&self) -> bool {
        self.open.is_none() && self.leaving.is_none()
    }
}

impl Draw for Stage {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        for pane in &self.behind {
            pane.draw(c);
        }
        if self.dim > 0 {
            c.style(
                Rect::new(0, 0, self.dim, area.height),
                Style::new().add_modifier(Modifier::DIM),
            );
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.max
    }
}

/// The levels as an overlay over `at`, the List's inside on screen, with
/// `click` and `wheel` on it: those behind drawn where they are, the open
/// one and one closing each in a Drawer of its own, keyed by its depth,
/// that slides it in or out. It ticks only while a level slides or a
/// value flashes.
pub(crate) fn render_levels(
    cx: &mut Cx,
    at: Rect,
    mut stage: Stage,
    click: impl Fn(&MouseEvent) -> Handled + 'static,
    wheel: impl Fn(&MouseEvent) -> Handled + 'static,
) -> Element {
    let layer = use_layer(cx);
    let every = Duration::from_millis(if stage.sliding { 33 } else { 100 });
    let _ = use_frame(cx, every, !(stage.sliding || stage.flashing));
    if stage.is_empty() || at.is_empty() {
        return layer.hide();
    }
    let drawer = |pane: &Pane, open: bool| -> Element {
        let width = pane.rect.width;
        let here = Pane {
            rect: Rect::new(0, 0, width, pane.rect.height),
            shift: 0,
            ..pane.clone()
        };
        Element::from(
            Drawer::new(leaf(Alone(here)))
                .cells(width)
                .passive(true)
                .bare(true)
                .open(open),
        )
        .key(format!("level {}", pane.level))
    };
    let (open, leaving) = (stage.open.take(), stage.leaving.take());
    let mut el = Stack::new().child(leaf(stage));
    if let Some(pane) = &open {
        el = el.child(drawer(pane, true));
    }
    if let Some(pane) = &leaving {
        el = el.child(drawer(pane, false));
    }
    let el = Element::from(el).on_click(click).on_mouse(wheel);
    let place = Place {
        anchor: Anchor::Over(at),
        width: Want::Fill,
        height: Want::Fill,
    };
    layer.show(Z::Panel, Floating::new(el, place))
}

/// One level drawn alone, in its Drawer.
#[derive(Clone, Debug, PartialEq)]
struct Alone(Pane);

impl Draw for Alone {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        self.0.draw(c);
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.max
    }
}
