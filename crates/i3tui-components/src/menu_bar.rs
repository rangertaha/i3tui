//! `MenuBar`: a bar of menus along the top, each dropping its items under
//! it, a deeper one cascading to the side. See docs/components/menu-bar.md.

use std::rc::Rc;

use i3tui_kernel::{Callback, Element, KeyAction, element};

use crate::base::{Common, Reporter, Slot, common_options};
use crate::menu::MenuItem;

/// What a menu holds, by the path to it: the title's place, then the
/// place of each item opened on the way.
#[derive(Clone)]
struct Items(Rc<ItemsFn>);

/// What a menu holds, asked with its path.
type ItemsFn = dyn Fn(&[usize]) -> Vec<MenuItem>;

impl PartialEq for Items {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A bar of menus along the top of what it holds: each title drops its
/// menu under it, an item that opens more cascades another beside it. Each
/// item shows its key; its underlined letter picks it.
///
/// What a menu holds is asked for as it opens, by its path: the title's
/// place, then the place of each item opened on the way, so a deep tree
/// is only read where it's opened.
///
/// ```
/// use i3tui_components::{MenuBar, MenuItem};
///
/// let bar = MenuBar::new(["File", "View"])
///     .items(|path: &[usize]| match path {
///         [0] => vec![MenuItem::new("Open").hint("o"), MenuItem::new("Recent").more(true)],
///         [0, 1] => vec![MenuItem::new("notes.md")],
///         _ => vec![MenuItem::new("Zoom").hint("z")],
///     })
///     .on_submit(|path: Vec<usize>| println!("{path:?}"));
/// ```
pub struct MenuBar {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    titles: Vec<String>,
    current: Option<usize>,
    open: Option<usize>,
    items: Option<Items>,
    end: String,
    body: Slot,
    collapse: Option<std::time::Duration>,
    icon: String,
    on_open: Option<Callback<Option<usize>>>,
    on_submit: Option<Callback<Vec<usize>>>,
    report: Reporter,
}

impl MenuBar {
    /// What it does from the keyboard while a menu is open.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the item below"),
        KeyAction::new("prev", &["k", "Up"], "the item above"),
        KeyAction::new("pick", &["Enter"], "pick it, or open its menu"),
        KeyAction::new("in", &["l", "Right"], "open its menu, or the next one"),
        KeyAction::new("out", &["h", "Left"], "back a menu, or the one before"),
        KeyAction::new("along", &["]", "["], "the next or the one before"),
        KeyAction::new("close", &["Esc"], "back a menu, or close it"),
        KeyAction::new(
            "letter",
            &["a-z"],
            "pick the item with that letter underlined",
        ),
    ];

    /// A bar of menus titled `titles`, left to right.
    #[must_use]
    pub fn new<S: Into<String>>(titles: impl IntoIterator<Item = S>) -> Self {
        Self {
            props: Props {
                titles: titles.into_iter().map(Into::into).collect(),
                current: None,
                open: None,
                items: None,
                end: String::new(),
                body: Slot::new(Vec::new()),
                collapse: None,
                icon: "☰".to_owned(),
                on_open: None,
                on_submit: None,
                report: Reporter::default(),
            },
            common: Common::default(),
        }
    }

    /// What each menu holds, by its path: `[title]`, `[title, item]`, …
    #[must_use]
    pub fn items(mut self, f: impl Fn(&[usize]) -> Vec<MenuItem> + 'static) -> Self {
        self.props.items = Some(Items(Rc::new(f)));
        self
    }

    /// The title whose menu is open, if one is; told by `on_open`.
    #[must_use]
    pub const fn open(mut self, open: Option<usize>) -> Self {
        self.props.open = open;
        self
    }

    /// The title that's where you are: bold.
    #[must_use]
    pub const fn current(mut self, current: Option<usize>) -> Self {
        self.props.current = current;
        self
    }

    /// Text at the bar's right end, muted.
    #[must_use]
    pub fn end(mut self, end: impl Into<String>) -> Self {
        self.props.end = end.into();
        self
    }

    /// `after` the terminal loses the window's focus, its titles slide
    /// right to left into the icon at its left; the focus coming back (or
    /// a click on the icon) brings them out again. Off by default.
    #[must_use]
    pub const fn collapse_after(mut self, after: std::time::Duration) -> Self {
        self.props.collapse = Some(after);
        self
    }

    /// The icon the titles slide into: `☰` by default.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.props.icon = icon.into();
        self
    }

    /// What's under the bar, the menus open over it.
    #[must_use]
    pub fn body(mut self, body: impl Into<Element>) -> Self {
        self.props.body = Slot::new(vec![body.into()]);
        self
    }

    /// Called with the title to open, or `None` to close: a click on a
    /// title, a move along, Esc, a pick.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(Option<usize>) + 'static) -> Self {
        self.props.on_open = Some(Callback::new(f));
        self
    }

    /// Called with the path of the item picked: the title's place, then
    /// each item's on the way, the picked one last.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(Vec<usize>) + 'static) -> Self {
        self.props.on_submit = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<MenuBar> for Element {
    fn from(mut bar: MenuBar) -> Self {
        bar.props.report = bar.common.reporter();
        bar.common.apply(element(imp::MenuBar, bar.props))
    }
}

/// Where each title starts, as ` TITLE ` blocks one after another.
fn starts(titles: &[String]) -> Vec<u16> {
    let mut x = 0u16;
    titles
        .iter()
        .map(|t| {
            let at = x;
            let w = i3tui_text::cells::width(t).get();
            x = x.saturating_add(w.saturating_add(2));
            at
        })
        .collect()
}

/// The title at column `x`, if one is there.
fn title_at(titles: &[String], x: u16) -> Option<usize> {
    let xs = starts(titles);
    titles.iter().enumerate().find_map(|(i, t)| {
        let w = i3tui_text::cells::width(t).get() + 2;
        (x >= xs[i] && x < xs[i].saturating_add(w)).then_some(i)
    })
}

/// A menu's width: its widest item, label, key and room, within 18 to 40.
fn panel_width(items: &[MenuItem]) -> u16 {
    let w = items.iter().map(MenuItem::width).max().unwrap_or(10);
    u16::try_from(w).unwrap_or(u16::MAX).clamp(18, 40)
}

/// Where a menu `w` wide that cascades from one at `bx`, `bw` wide, goes
/// on a screen `wide` across: to its right; with no room there, to its
/// left; with room on neither, the side that hides less of it.
fn cascade(bx: u16, bw: u16, w: u16, wide: u16) -> u16 {
    let right = bx.saturating_add(bw);
    if right.saturating_add(w) <= wide {
        return right;
    }
    if bx >= w {
        return bx - w;
    }
    // Over it either way: by this much on the left, this on the right.
    let left_over = w - bx;
    let right_over = right.saturating_add(w).saturating_sub(wide);
    if left_over <= right_over {
        0
    } else {
        wide.saturating_sub(w)
    }
}

/// The first row of `len` shown in `room` rows with the cursor on `at`.
fn top_for(at: usize, room: usize, len: usize) -> usize {
    if room == 0 || len <= room {
        return 0;
    }
    at.saturating_sub(room - 1).min(len - room)
}

mod imp {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    use i3tui_kernel::{
        Canvas, Children, Component, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, Layout,
        Limits, MouseEvent, MouseKind, Size, Stack, leaf,
    };
    use i3tui_text::cells::{CellStr, width};
    use i3tui_theme::Role;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Modifier, Style};
    use unicode_segmentation::UnicodeSegmentation;

    use super::{Props, cascade, panel_width, starts, title_at, top_for};
    use crate::base::{Skin, fire};
    use crate::menu::{Looks, MenuItem, Rows};

    pub(super) struct MenuBar;

    /// How long the titles take to slide into the icon.
    const SLIDE: std::time::Duration = std::time::Duration::from_millis(250);

    /// A frame while they slide.
    const FRAME: std::time::Duration = std::time::Duration::from_millis(16);

    /// An open menu: its items, cursor, first row shown, and its column,
    /// row and size.
    type Open = (Vec<MenuItem>, usize, usize, (u16, u16, u16, u16));

    /// The bar's one row.
    #[derive(Clone, PartialEq)]
    struct Row {
        titles: Vec<String>,
        open: Option<usize>,
        current: Option<usize>,
        end: String,
        ground: Style,
        title: Style,
        here: Style,
        lit: Style,
        muted: Style,
        /// Cells before the titles: the icon's, none without one.
        lead: u16,
        /// How far the titles have slid into the icon.
        shift: u16,
        icon: String,
    }

    impl Draw for Row {
        fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
            let area = c.area();
            for x in 0..area.width {
                c.cell((x, 0), " ", self.ground);
            }
            let xs = starts(&self.titles);
            // Each title cell by cell, slid left by `shift`, the ones
            // under the icon not drawn.
            for (i, (t, x)) in self.titles.iter().zip(xs).enumerate() {
                let style = if self.open == Some(i) {
                    self.lit
                } else if self.current == Some(i) {
                    self.here
                } else {
                    self.title
                };
                let block = format!(" {t} ");
                let mut at = (self.lead + x).saturating_sub(self.shift);
                let mut skip = self.shift.saturating_sub(self.lead + x);
                for (n, ch) in block.graphemes(true).enumerate() {
                    let wide = width(ch).get();
                    if skip > 0 {
                        // One cut in two leaves its place empty.
                        at += wide.saturating_sub(skip);
                        skip = skip.saturating_sub(wide);
                        continue;
                    }
                    if at.saturating_add(wide) > area.width {
                        break;
                    }
                    if at >= self.lead {
                        let style = if n == 1 {
                            style.add_modifier(Modifier::UNDERLINED)
                        } else {
                            style
                        };
                        c.cell((at, 0), ch, style);
                    }
                    at += wide;
                }
            }
            if self.lead > 0 {
                c.text((0, 0), &CellStr::new(&format!(" {}", self.icon)), self.here);
            }
            let w = width(&self.end).get();
            let titles_end = (self.lead
                + self.titles.iter().map(|t| width(t).get() + 2).sum::<u16>())
            .saturating_sub(self.shift);
            // Only where it clears the titles, never over them.
            if !self.end.is_empty() && w + 1 < area.width && area.width - w - 1 > titles_end {
                c.text(
                    (area.width - w - 1, 0),
                    &CellStr::new(&self.end),
                    self.muted,
                );
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            limits.clamp(Size {
                width: limits.max.width,
                height: 1,
            })
        }
    }

    /// Under the open menus, over the body: takes a click, draws nothing.
    #[derive(Clone, PartialEq)]
    struct Backdrop;

    impl Draw for Backdrop {
        fn draw(&self, _: &mut Canvas<'_>, _: &DrawCx) {}
    }

    /// Where each child goes: the bar on the top row, the body under it,
    /// each open menu at its place, cut at the bottom.
    #[derive(Clone, PartialEq)]
    struct Placed {
        /// Each menu's column, row and size, from the top left.
        panels: Vec<(u16, u16, u16, u16)>,
    }

    impl Layout for Placed {
        fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
            limits.max
        }

        fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
            let bar = Rect::new(area.x, area.y, area.width, area.height.min(1));
            out.push(bar);
            out.push(Rect::new(
                area.x,
                area.y + bar.height,
                area.width,
                area.height - bar.height,
            ));
            for i in 2..children.len() {
                let Some(&(x, y, w, h)) = self.panels.get(i - 2) else {
                    out.push(Rect::new(area.x, area.y, 0, 0));
                    continue;
                };
                let x = x.min(area.width.saturating_sub(w));
                let w = w.min(area.width);
                let h = h.min(area.height.saturating_sub(y));
                out.push(Rect::new(area.x + x, area.y + y, w, h));
            }
        }
    }

    impl Component for MenuBar {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::MenuBar::KEYS;

        #[allow(clippy::many_single_char_names, clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let looks = Looks::of(&skin);
            let area = cx.use_area();
            let (wide, high) = (area.width, area.height);
            // When the terminal lost the window's focus, and how far the
            // titles have slid into the icon since. With it back, they're
            // out at once.
            let now = cx.now();
            let window = cx.use_window_focus();
            let left = cx.use_state(|| None::<std::time::Duration>);
            // A click on the icon shows them; with the focus still away
            // they fold again `after` that.
            let touched = cx.use_state(|| false);
            if window || touched.get() {
                touched.set(false);
                if left.get().is_some() {
                    left.set(None);
                }
            } else if left.get().is_none() {
                left.set(Some(now));
            }
            let total: u16 = p
                .titles
                .iter()
                .map(|t| i3tui_text::cells::width(t).get() + 2)
                .sum();
            let lead = if p.collapse.is_some() {
                i3tui_text::cells::width(&p.icon).get() + 2
            } else {
                0
            };
            let (shift, waiting, sliding) = match p.collapse {
                Some(after) if p.open.is_none() && left.get().is_some() => {
                    let idle = now.saturating_sub(left.get().unwrap_or(now));
                    if idle < after {
                        (0, true, false)
                    } else if skin.look.still {
                        (total + lead, false, false)
                    } else {
                        // In whole milliseconds, so the slide ends exactly.
                        let gone = idle.saturating_sub(after).as_millis();
                        let slide = SLIDE.as_millis().max(1);
                        let full = u128::from(total + lead);
                        let shift =
                            u16::try_from(gone.min(slide) * full / slide).unwrap_or(u16::MAX);
                        (shift, false, gone < slide)
                    }
                }
                _ => (0, false, false),
            };
            cx.use_tick_when(std::time::Duration::from_millis(250), waiting);
            cx.use_tick_when(FRAME, sliding);
            // The cursor in each menu open, the first under the title.
            let levels = cx.use_state(Vec::<usize>::new);
            let was = cx.use_ref(|| None::<usize>);
            let cache =
                cx.use_ref(|| Rc::new(RefCell::new(HashMap::<Vec<usize>, Vec<MenuItem>>::new())));
            let cache = Rc::clone(&cache.borrow());
            if *was.borrow() != p.open {
                *was.borrow_mut() = p.open;
                cache.borrow_mut().clear();
                levels.set(if p.open.is_some() {
                    vec![0]
                } else {
                    Vec::new()
                });
            }
            let at: Vec<usize> = if p.open.is_some() {
                let l = levels.get();
                if l.is_empty() { vec![0] } else { l }
            } else {
                Vec::new()
            };
            let items_of = {
                let items = p.items.clone();
                let cache = Rc::clone(&cache);
                move |path: &[usize]| -> Vec<MenuItem> {
                    if let Some(found) = cache.borrow().get(path) {
                        return found.clone();
                    }
                    let found = items.as_ref().map_or_else(Vec::new, |f| (f.0)(path));
                    cache.borrow_mut().insert(path.to_vec(), found.clone());
                    found
                }
            };
            // Each open menu: its items, cursor, first row shown and place.
            let mut menus: Vec<Open> = Vec::new();
            if let Some(title) = p.open {
                let mut path = vec![title];
                let mut x = lead + starts(&p.titles).get(title).copied().unwrap_or(0);
                let mut y = 1u16;
                // The menu before: its column and width.
                let mut before: Option<(u16, u16)> = None;
                for (depth, &on) in at.iter().enumerate() {
                    let items = items_of(&path);
                    if items.is_empty() {
                        break;
                    }
                    let on = on.min(items.len() - 1);
                    let room = usize::from(high.saturating_sub(y));
                    let top = top_for(on, room, items.len());
                    let w = panel_width(&items);
                    let h = u16::try_from(items.len()).unwrap_or(u16::MAX);
                    if let Some((bx, bw)) = before {
                        x = cascade(bx, bw, w, wide);
                    }
                    menus.push((items, on, top, (x, y, w, h)));
                    before = Some((x, w));
                    if depth + 1 < at.len() {
                        y = y.saturating_add(u16::try_from(on - top).unwrap_or(0));
                        path.push(on);
                    }
                }
            }
            // Fired with a path: the title, then each cursor.
            let path_of = {
                let open = p.open;
                move |levels: &[usize]| -> Vec<usize> {
                    let mut v = vec![open.unwrap_or(0)];
                    v.extend_from_slice(levels);
                    v
                }
            };
            let titles = p.titles.len();
            let on_open = p.on_open.clone();
            let on_submit = p.on_submit.clone();
            let open = p.open;
            let sender = p.report.sender(cx);
            let shown: Vec<(Vec<MenuItem>, usize)> = menus
                .iter()
                .map(|(items, on, _, _)| (items.clone(), *on))
                .collect();
            // What Enter does on the cursor of the deepest menu.
            let enter = {
                let (levels, on_open, on_submit, shown) =
                    (levels, on_open.clone(), on_submit.clone(), shown.clone());
                let sender = sender.clone();
                Rc::new(move |cascade: bool| -> bool {
                    let mut l = levels.get();
                    if l.is_empty() {
                        l.push(0);
                    }
                    let Some((items, _)) = shown.get(l.len() - 1) else {
                        return false;
                    };
                    // The cursor as it is now, not as this frame drew it:
                    // a letter moves it and picks at once.
                    let on = l
                        .last()
                        .copied()
                        .unwrap_or(0)
                        .min(items.len().saturating_sub(1));
                    if let Some(last) = l.last_mut() {
                        *last = on;
                    }
                    let Some(item) = items.get(on) else {
                        return false;
                    };
                    if item.opens_more() {
                        l.push(0);
                        levels.set(l);
                        return true;
                    }
                    if cascade || !item.pickable() {
                        return false;
                    }
                    let path = path_of(&l);
                    sender.send("pick", path.clone());
                    fire(on_submit.as_ref(), path);
                    fire(on_open.as_ref(), None);
                    true
                })
            };
            let go = {
                move |to: usize| {
                    let mut l = levels.get();
                    if let Some(last) = l.last_mut() {
                        *last = to;
                    } else {
                        l.push(to);
                    }
                    levels.set(l);
                }
            };
            let along = {
                let on_open = on_open.clone();
                move |forward: bool| {
                    let Some(open) = open else { return };
                    let next = if forward {
                        (open + 1) % titles.max(1)
                    } else {
                        (open + titles.max(1) - 1) % titles.max(1)
                    };
                    fire(on_open.as_ref(), Some(next));
                }
            };
            let key_menus = shown.clone();
            let (key_levels, key_enter, key_go, key_along, key_close) = (
                levels,
                Rc::clone(&enter),
                go,
                along.clone(),
                on_open.clone(),
            );
            let row = Row {
                titles: p.titles.clone(),
                open: p.open,
                current: p.current,
                end: p.end.clone(),
                ground: looks.ground,
                title: looks
                    .ground
                    .patch(skin.muted())
                    .add_modifier(Modifier::BOLD),
                here: looks.ground.patch(skin.text()).add_modifier(Modifier::BOLD),
                lit: skin.cursor().add_modifier(Modifier::BOLD),
                muted: looks.ground.patch(skin.ink(skin.role(Role::Muted))),
                lead,
                shift,
                icon: p.icon.clone(),
            };
            let click_titles = p.titles.clone();
            let click_open = on_open.clone();
            let click_pick = on_submit.clone();
            let click_items = items_of.clone();
            let bar = leaf(row).on_click(move |mouse: &MouseEvent| {
                let Some((x, _)) = mouse.local() else {
                    return Handled::No;
                };
                if mouse.kind != MouseKind::Down {
                    return Handled::No;
                }
                touched.set(true);
                if x < lead {
                    // The icon: the titles slide back out.
                    return Handled::Yes;
                }
                let Some(i) = title_at(&click_titles, (x - lead) + shift) else {
                    return Handled::No;
                };
                if click_items(&[i]).is_empty() {
                    // Nothing to drop: the title is what's picked.
                    fire(click_open.as_ref(), None);
                    fire(click_pick.as_ref(), vec![i]);
                } else {
                    fire(
                        click_open.as_ref(),
                        if open == Some(i) { None } else { Some(i) },
                    );
                }
                Handled::Yes
            });
            let mut stack = Stack::new().child(bar.key("bar"));
            stack = stack.child(match p.body.iter().next() {
                Some(body) => body.key("body"),
                None => Element::from(i3tui_kernel::Text::new("")).key("body"),
            });
            let mut panels = Vec::new();
            if p.open.is_some() {
                // A click anywhere but a menu closes it.
                panels.push((0, 1, wide, high.saturating_sub(1)));
                let close = on_open.clone();
                stack = stack.child(
                    leaf(Backdrop)
                        .on_click(move |_: &MouseEvent| {
                            fire(close.as_ref(), None);
                            Handled::Yes
                        })
                        .key("backdrop"),
                );
            }
            for (depth, (items, on, top, place)) in menus.into_iter().enumerate() {
                panels.push(place);
                let len = items.len();
                let (levels, enter) = (levels, Rc::clone(&enter));
                let rows =
                    leaf(Rows::new(items, on, top, looks)).on_click(move |mouse: &MouseEvent| {
                        let Some((_, y)) = mouse.local() else {
                            return Handled::No;
                        };
                        let i = top + usize::from(y);
                        if mouse.kind != MouseKind::Down || i >= len {
                            return Handled::No;
                        }
                        let mut l = levels.get();
                        l.truncate(depth + 1);
                        if let Some(last) = l.last_mut() {
                            *last = i;
                        }
                        levels.set(l);
                        // Picked as the new cursor's next frame would.
                        let enter = Rc::clone(&enter);
                        enter(false);
                        Handled::Yes
                    });
                stack = stack.child(rows.key(format!("menu-{depth}")));
            }
            // Heard on the way to the focus, or here when nothing has it.
            let keys: Rc<dyn Fn(&KeyEvent) -> Handled> = Rc::new(move |key: &KeyEvent| {
                if open.is_none() {
                    return Handled::No;
                }
                let plain = key.mods.is_empty() || key.mods == i3tui_kernel::Mods::SHIFT;
                if !plain {
                    return Handled::No;
                }
                let l = key_levels.get();
                let depth = l.len().max(1);
                let (len, on) = key_menus
                    .get(depth - 1)
                    .map_or((0, 0), |(items, on)| (items.len(), *on));
                let last = len.saturating_sub(1);
                match key.code {
                    KeyCode::Down | KeyCode::Char('j') => key_go((on + 1).min(last)),
                    KeyCode::Up | KeyCode::Char('k') => key_go(on.saturating_sub(1)),
                    KeyCode::Home => key_go(0),
                    KeyCode::End | KeyCode::Char('G') => key_go(last),
                    KeyCode::Enter => {
                        key_enter(false);
                    }
                    KeyCode::Right | KeyCode::Char('l') => {
                        if !key_enter(true) {
                            key_along(true);
                        }
                    }
                    KeyCode::Left | KeyCode::Char('h') => {
                        if depth > 1 {
                            let mut l = l;
                            l.pop();
                            key_levels.set(l);
                        } else {
                            key_along(false);
                        }
                    }
                    KeyCode::Char(']') => key_along(true),
                    KeyCode::Char('[') => key_along(false),
                    KeyCode::Esc => {
                        if depth > 1 {
                            let mut l = l;
                            l.pop();
                            key_levels.set(l);
                        } else {
                            fire(key_close.as_ref(), None);
                        }
                    }
                    KeyCode::Char(c) => {
                        let Some((items, _)) = key_menus.get(depth - 1) else {
                            return Handled::No;
                        };
                        let marks = crate::menu::letters(items);
                        let lower = c.to_ascii_lowercase();
                        let Some(i) = marks
                            .iter()
                            .position(|m| m.is_some_and(|(_, m)| m.to_ascii_lowercase() == lower))
                        else {
                            // Not one of its letters: the app's, as `\`.
                            return Handled::No;
                        };
                        key_go(i);
                        key_enter(false);
                    }
                    _ => return Handled::No,
                }
                Handled::Yes
            });
            Element::from(stack)
                .layout(Placed { panels })
                .on_key_capture({
                    let keys = Rc::clone(&keys);
                    move |key: &KeyEvent| keys(key)
                })
                .on_key(move |key: &KeyEvent| keys(key))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_sit_one_after_another() {
        let titles: Vec<String> = ["FILE", "VIEW"].map(String::from).into();
        assert_eq!(starts(&titles), [0, 6]);
        assert_eq!(title_at(&titles, 0), Some(0));
        assert_eq!(title_at(&titles, 5), Some(0));
        assert_eq!(title_at(&titles, 6), Some(1));
        assert_eq!(title_at(&titles, 12), None);
    }

    #[test]
    fn a_cascade_without_room_on_the_right_opens_on_the_left() {
        assert_eq!(cascade(0, 20, 18, 100), 20);
        assert_eq!(cascade(60, 40, 30, 100), 30);
        // Neither side has room: the one that hides less of it.
        assert_eq!(cascade(35, 40, 40, 100), 0);
        assert_eq!(cascade(5, 40, 30, 60), 30);
    }

    #[test]
    fn the_cursor_stays_in_view() {
        assert_eq!(top_for(0, 5, 3), 0);
        assert_eq!(top_for(9, 5, 20), 5);
        assert_eq!(top_for(19, 5, 20), 15);
    }
}
