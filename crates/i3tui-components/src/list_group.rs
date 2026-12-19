//! List group: rows you move through and choose from. See
//! docs/components/list-group.md.

use i3tui_kernel::{Callback, Draw, DrawCx, Element, Key, Limits, Size, element};
use i3tui_theme::Variant;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::base::{Common, Shared, Shrink, common_options, put, put_fit, width};
use crate::card::Border;

/// One row of a [`ListGroup`].
#[derive(Clone, Debug, PartialEq)]
pub struct ListItem {
    text: String,
    badge: Option<u64>,
    variant: Option<Variant>,
    key: Option<Key>,
}

impl ListItem {
    /// A row saying `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            badge: None,
            variant: None,
            key: None,
        }
    }

    /// A count at the right. 0 shows none.
    #[must_use]
    pub fn badge(mut self, n: u64) -> Self {
        self.badge = Some(n);
        self
    }

    /// Its text's colour, and its badge's colour and letter.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = Some(variant);
        self
    }

    /// Keeps the cursor and its check on it when rows come, go or are
    /// sorted. Its index by default.
    #[must_use]
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The badge as drawn, ` E:3 `, or nothing.
    fn badge_text(&self) -> String {
        match self.badge {
            Some(n) if n > 0 => {
                let letter = match self.variant {
                    Some(Variant::Success) => Some('S'),
                    Some(Variant::Danger) => Some('E'),
                    Some(Variant::Warning) => Some('W'),
                    Some(Variant::Info) => Some('I'),
                    _ => None,
                };
                match letter {
                    Some(letter) => format!(" {letter}:{n} "),
                    None => format!(" {n} "),
                }
            }
            _ => String::new(),
        }
    }
}

/// A list of rows you move through and choose from. Only the rows in
/// view are drawn, so a long list is as quick as a short one.
#[derive(Clone)]
pub struct ListGroup {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    items: Vec<ListItem>,
    selected: usize,
    multi: bool,
    border: Border,
    on_select: Option<Callback<usize>>,
    on_activate: Option<Callback<usize>>,
    on_choose: Option<Callback<Vec<usize>>>,
}

impl ListGroup {
    /// The rows.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = ListItem>) -> Self {
        Self {
            props: Props {
                items: items.into_iter().collect(),
                selected: 0,
                multi: false,
                border: Border::Auto,
                on_select: None,
                on_activate: None,
                on_choose: None,
            },
            common: Common::default(),
        }
    }

    /// The row the cursor is on at first, and whenever you change it.
    /// 0 by default.
    #[must_use]
    pub fn selected(mut self, i: usize) -> Self {
        self.props.selected = i;
        self
    }

    /// A checkbox before every row, ticked with `Space`, and a count of
    /// what's chosen under them.
    #[must_use]
    pub fn multi(mut self, multi: bool) -> Self {
        self.props.multi = multi;
        self
    }

    /// No border. The same as `.border(Border::None)`.
    #[must_use]
    pub fn flush(mut self, flush: bool) -> Self {
        self.props.border = if flush { Border::None } else { Border::Auto };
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

    /// Called with the row `Enter` was pressed on.
    #[must_use]
    pub fn on_activate(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.props.on_activate = Some(Callback::new(f));
        self
    }

    /// Called with every chosen row, in order, when a check changes.
    #[must_use]
    pub fn on_choose(mut self, f: impl Fn(Vec<usize>) + 'static) -> Self {
        self.props.on_choose = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<ListGroup> for Element {
    fn from(list: ListGroup) -> Self {
        list.common.apply(element(imp::ListGroup, list.props))
    }
}

/// One row as drawn.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    name: String,
    badge: String,
    text: Style,
    badge_style: Style,
    checked: Option<bool>,
}

/// The rows in view, the cursor's highlighted, a scrollbar at the right
/// when they don't all fit.
#[derive(Clone, Debug, PartialEq)]
struct Rows {
    lines: Vec<Row>,
    cursor: usize,
    /// Badges at the start of the row, below `Sm`.
    small: bool,
    badge_w: u16,
    chosen: Style,
    bar: Style,
    track: Style,
    thumb: Style,
    /// The first row in view, kept between frames so the view only moves
    /// when the cursor leaves it.
    top: Shared<usize>,
    spot: Shared<Rect>,
}

impl Draw for Rows {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        self.spot.set(area);
        let n = self.lines.len();
        let h = usize::from(area.height);
        if n == 0 || h == 0 {
            return;
        }
        let mut top = self.top.get().min(n.saturating_sub(h));
        if self.cursor < top {
            top = self.cursor;
        } else if self.cursor >= top + h {
            top = self.cursor + 1 - h;
        }
        self.top.set(top);
        let scroll = n > h;
        let right = area.right() - u16::from(scroll);
        for (r, y) in (top..n.min(top + h)).zip(area.y..) {
            let row = &self.lines[r];
            let on = r == self.cursor;
            if on {
                buf.set_style(Rect::new(area.x, y, right - area.x, 1), self.chosen);
                put(buf, area, area.x, y, "▌", 1, self.bar);
            }
            let lay = |style: Style| if on { style.patch(self.chosen) } else { style };
            let mut x = area.x + 2;
            if let Some(checked) = row.checked {
                let mark = if checked { "[x] " } else { "[ ] " };
                x += put(
                    buf,
                    area,
                    x,
                    y,
                    mark,
                    right.saturating_sub(x),
                    lay(Style::new()),
                );
            }
            let bw = width(&row.badge);
            if self.small {
                if bw > 0 {
                    put(buf, area, x, y, &row.badge, bw, row.badge_style);
                }
                x = x.saturating_add(self.badge_w + 1);
                let room = right.saturating_sub(x);
                put_fit(
                    buf,
                    area,
                    (x, y),
                    &row.name,
                    room,
                    Shrink::End,
                    lay(row.text),
                );
            } else {
                let end = if bw > 0 {
                    right.saturating_sub(bw + 1)
                } else {
                    right
                };
                let room = end.saturating_sub(x).saturating_sub(1);
                put_fit(
                    buf,
                    area,
                    (x, y),
                    &row.name,
                    room,
                    Shrink::End,
                    lay(row.text),
                );
                if bw > 0 {
                    put(buf, area, end, y, &row.badge, bw, row.badge_style);
                }
            }
        }
        if scroll {
            // A thumb as long as the share in view, at least a cell.
            let x = area.right() - 1;
            let len = (h * h / n).max(1);
            let at = (top * h).div_ceil(n).min(h - len);
            for (r, y) in (0..h).zip(area.y..) {
                let (glyph, style) = if r >= at && r < at + len {
                    ("┃", self.thumb)
                } else {
                    ("│", self.track)
                };
                put(buf, area, x, y, glyph, 1, style);
            }
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let wide = self
            .lines
            .iter()
            .map(|r| width(&r.name) + width(&r.badge) + 4)
            .max()
            .unwrap_or(0);
        limits.clamp(Size {
            width: wide,
            height: u16::try_from(self.lines.len()).unwrap_or(u16::MAX),
        })
    }
}

mod imp {
    use i3tui_kernel::{
        Component, Cx, Element, Handled, Key, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::{Role, Variant};

    use super::{Props, Row, Rows};
    use crate::base::{Column, Grow, Shared, Skin, Strip, fire, is_char, is_press, line_step};
    use crate::card::Card;

    pub(super) struct ListGroup;

    impl Component for ListGroup {
        type Props = Props;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let n = p.items.len();
            let keys: Vec<Key> = p
                .items
                .iter()
                .enumerate()
                .map(|(i, item)| item.key.clone().unwrap_or_else(|| Key::from(i)))
                .collect();
            // The cursor by its row's key, and by place when its row goes.
            let held = cx.use_state(|| None::<Key>);
            let place = cx.use_state(|| p.selected);
            let seen = cx.use_ref(|| p.selected);
            if *seen.borrow() != p.selected {
                *seen.borrow_mut() = p.selected;
                place.set(p.selected);
                held.set(None);
            }
            let at = held
                .get()
                .and_then(|k| keys.iter().position(|x| *x == k))
                .unwrap_or_else(|| place.get())
                .min(n.saturating_sub(1));
            let checked = cx.use_state(Vec::<Key>::new);
            let top = cx.use_ref(Shared::<usize>::default).borrow().clone();
            let spot = cx
                .use_ref(Shared::<ratatui_core::layout::Rect>::default)
                .borrow()
                .clone();
            let g = cx.use_ref(|| false);

            let ticks = checked.get();
            let rows: Vec<Row> = p
                .items
                .iter()
                .zip(&keys)
                .map(|(item, key)| {
                    let colour = item.variant.map(|v| skin.variant(v));
                    let badge_colour = match item.variant {
                        None | Some(Variant::Primary | Variant::Secondary) => skin.shade(),
                        Some(v) => skin.variant(v),
                    };
                    Row {
                        name: item.text.clone(),
                        badge: item.badge_text(),
                        text: colour.map_or_else(|| skin.text(), |c| skin.ink(c)),
                        badge_style: skin.block(badge_colour),
                        checked: p.multi.then(|| ticks.contains(key)),
                    }
                })
                .collect();
            let badge_w = rows
                .iter()
                .map(|r| crate::base::width(&r.badge))
                .max()
                .unwrap_or(0);
            let drawn = Rows {
                lines: rows,
                cursor: at,
                small: skin.bp < Breakpoint::Sm,
                badge_w,
                chosen: skin.chosen(),
                bar: skin.ink(skin.glow()),
                track: skin.ink(skin.role(Role::Unfocused)),
                thumb: skin.ink(skin.glow()),
                top: top.clone(),
                spot: spot.clone(),
            };

            let select = p.on_select.clone();
            let go = {
                let keys = keys.clone();
                move |i: usize| {
                    let Some(key) = keys.get(i) else { return };
                    held.set(Some(key.clone()));
                    place.set(i);
                    if i != at {
                        fire(select.as_ref(), i);
                    }
                }
            };
            let choose = p.on_choose.clone();
            let tick = {
                let keys = keys.clone();
                move |i: usize| {
                    let Some(key) = keys.get(i) else { return };
                    let mut now = checked.get();
                    if let Some(pos) = now.iter().position(|k| k == key) {
                        now.remove(pos);
                    } else {
                        now.push(key.clone());
                    }
                    let chosen: Vec<usize> = keys
                        .iter()
                        .enumerate()
                        .filter(|(_, k)| now.contains(k))
                        .map(|(i, _)| i)
                        .collect();
                    checked.set(now);
                    fire(choose.as_ref(), chosen);
                }
            };
            let activate = p.on_activate.clone();
            let multi = p.multi;
            let page = spot.clone();
            let on_key = {
                let go = go.clone();
                move |key: &KeyEvent| {
                    let first_g = is_char(key, 'g') && !*g.borrow();
                    let gg = is_char(key, 'g') && *g.borrow();
                    *g.borrow_mut() = first_g;
                    let h = usize::from(page.get().height.max(1));
                    let last = n.saturating_sub(1);
                    let to = match key.code {
                        _ if gg => Some(0),
                        KeyCode::Char('d') if key.mods == Mods::CTRL => {
                            Some((at + h / 2).min(last))
                        }
                        KeyCode::Char('u') if key.mods == Mods::CTRL => {
                            Some(at.saturating_sub(h / 2))
                        }
                        KeyCode::PageDown if key.mods.is_empty() => Some((at + h).min(last)),
                        KeyCode::PageUp if key.mods.is_empty() => Some(at.saturating_sub(h)),
                        _ => line_step(key).map(|s| s.from(at, n)),
                    };
                    if let Some(i) = to {
                        go(i);
                        return Handled::Yes;
                    }
                    if first_g {
                        return Handled::Yes;
                    }
                    if key.code == KeyCode::Enter && is_press(key) && n > 0 {
                        fire(activate.as_ref(), at);
                        return Handled::Yes;
                    }
                    if multi && is_char(key, ' ') && n > 0 {
                        tick(at);
                        return Handled::Yes;
                    }
                    Handled::No
                }
            };
            let click = {
                let go = go.clone();
                let (spot, top) = (spot.clone(), top.clone());
                move |mouse: &MouseEvent| {
                    let rect = spot.get();
                    if mouse.kind != MouseKind::Down || mouse.y < rect.y {
                        return Handled::No;
                    }
                    let i = top.get() + usize::from(mouse.y - rect.y);
                    if i < n {
                        go(i);
                    }
                    Handled::Yes
                }
            };
            let wheel = move |mouse: &MouseEvent| {
                let rows = usize::from(mouse.repeat.max(1)) * 3;
                match mouse.kind {
                    MouseKind::ScrollDown => go((at + rows).min(n.saturating_sub(1))),
                    MouseKind::ScrollUp => go(at.saturating_sub(rows)),
                    _ => return Handled::No,
                }
                Handled::Yes
            };
            let list = leaf(drawn)
                .focusable(n > 0)
                .on_key(on_key)
                .on_click(click)
                .on_mouse(wheel);
            let mut parts = vec![list.hint(Grow)];
            if p.multi {
                let count = checked.get().iter().filter(|k| keys.contains(k)).count();
                let band = if skin.look.plain {
                    ratatui_core::style::Style::new()
                } else {
                    skin.ground(skin.band())
                };
                parts.push(
                    Strip::new()
                        .seg(format!(" {count} chosen"), skin.muted())
                        .ground(band)
                        .into(),
                );
            }
            Card::new()
                .border(p.border)
                .padding(0, 0)
                .child(Column::of(parts))
                .into()
        }
    }
}
