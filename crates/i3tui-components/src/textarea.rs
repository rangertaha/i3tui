//! `Textarea`: several lines of text, with vim's keys when you want them.
//! See docs/forms/textarea.md.

use i3tui_kernel::{Callback, Draw, DrawCx, Element, Limits, Size, element};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Modifier, Style};
use unicode_segmentation::UnicodeSegmentation;

use crate::base::{Common, Shared, common_options, put, width};
use crate::field::{Rules, rule_options};

/// Several lines of text.
#[derive(Clone)]
pub struct Textarea {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    text: String,
    label: Option<String>,
    help: Option<String>,
    rows: u16,
    max_rows: u16,
    vim: bool,
    wrap: bool,
    floating: bool,
    rules: Rules,
    on_change: Option<Callback<String>>,
    on_submit: Option<Callback<String>>,
}

impl Textarea {
    /// A text area holding `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            props: Props {
                text: text.into(),
                label: None,
                help: None,
                rows: 3,
                max_rows: 10,
                vim: false,
                wrap: true,
                floating: false,
                rules: Rules::default(),
                on_change: None,
                on_submit: None,
            },
            common: Common::default(),
        }
    }

    /// Text above the box, or on its border below `Sm`.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Muted text under the box.
    #[must_use]
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.props.help = Some(help.into());
        self
    }

    /// Its height at least. 3 by default.
    #[must_use]
    pub fn rows(mut self, rows: u16) -> Self {
        self.props.rows = rows.max(1);
        self
    }

    /// Its height at most, past which it scrolls. 10 by default, half
    /// that below `Sm`.
    #[must_use]
    pub fn max_rows(mut self, rows: u16) -> Self {
        self.props.max_rows = rows.max(1);
        self
    }

    /// Normal and insert modes, with vim's keys.
    #[must_use]
    pub fn vim(mut self, vim: bool) -> Self {
        self.props.vim = vim;
        self
    }

    /// Long lines wrapped to the width. On by default.
    #[must_use]
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.props.wrap = wrap;
        self
    }

    /// The label on the border, saving a row.
    #[must_use]
    pub fn floating(mut self, floating: bool) -> Self {
        self.props.floating = floating;
        self
    }

    /// Called with the text when it changes.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    /// Called with the text on `Ctrl+s`.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_submit = Some(Callback::new(f));
        self
    }

    rule_options!();
    common_options!();
}

impl From<Textarea> for Element {
    fn from(area: Textarea) -> Self {
        area.common.apply(element(imp::Textarea, area.props))
    }
}

/// The screen rows of `line` in `cells`: each one's start and end byte.
/// Breaks after a space where it can, inside a word when it can't.
fn rows_of(line: &str, cells: u16, wrap: bool) -> Vec<(usize, usize)> {
    let cells = cells.max(1);
    if !wrap {
        return vec![(0, line.len())];
    }
    let mut rows = Vec::new();
    let (mut start, mut used, mut space) = (0usize, 0u16, None::<(usize, u16)>);
    for (at, g) in line.grapheme_indices(true) {
        let w = width(g);
        if used + w > cells && at > start {
            match space {
                Some((after, kept)) if after > start => {
                    rows.push((start, after));
                    start = after;
                    used -= kept;
                }
                _ => {
                    rows.push((start, at));
                    start = at;
                    used = 0;
                }
            }
            space = None;
        }
        used += w;
        if g == " " {
            space = Some((at + 1, used));
        }
    }
    rows.push((start, line.len()));
    rows
}

/// Every screen row: its line, start and end byte.
fn screen(lines: &[String], cells: u16, wrap: bool) -> Vec<(usize, usize, usize)> {
    lines
        .iter()
        .enumerate()
        .flat_map(|(row, line)| {
            rows_of(line, cells, wrap)
                .into_iter()
                .map(move |(a, b)| (row, a, b))
        })
        .collect()
}

/// The lines as drawn, wrapped, the cursor on them, a scrollbar when
/// they don't fit.
#[derive(Clone, Debug, PartialEq)]
struct Lines {
    body: Vec<String>,
    cursor: (usize, usize),
    /// A block cursor, for vim's normal mode.
    block: bool,
    wrap: bool,
    min: u16,
    max: u16,
    style: Style,
    bar: Style,
    track: Style,
    thumb: Style,
    top: Shared<usize>,
}

impl Lines {
    /// The rows at `cells`, a column kept for the scrollbar when they
    /// don't fit in `max` rows.
    fn layout(&self, cells: u16) -> (Vec<(usize, usize, usize)>, bool) {
        let rows = screen(&self.body, cells, self.wrap);
        if rows.len() > usize::from(self.max) && cells > 1 {
            (screen(&self.body, cells - 1, self.wrap), true)
        } else {
            (rows, false)
        }
    }
}

impl Draw for Lines {
    #[allow(clippy::many_single_char_names)]
    fn draw(&self, area: Rect, buf: &mut Buffer, cx: &DrawCx) {
        if area.is_empty() {
            return;
        }
        let focused = cx.focused();
        let (rows, _) = self.layout(area.width);
        let h = usize::from(area.height);
        let scroll = rows.len() > h;
        let (crow, cat) = self.cursor;
        let at = rows
            .iter()
            .rposition(|(r, a, _)| *r == crow && *a <= cat)
            .unwrap_or(0);
        let mut top = self.top.get().min(rows.len().saturating_sub(h));
        if at < top {
            top = at;
        } else if at >= top + h {
            top = at + 1 - h;
        }
        self.top.set(top);
        let room = area.width - u16::from(scroll);
        for (i, y) in (top..rows.len().min(top + h)).zip(area.y..) {
            let (row, a, b) = rows[i];
            let line = &self.body[row];
            let mut x = area.x;
            for (off, g) in line[a..b].grapheme_indices(true) {
                if g.contains(char::is_control) {
                    continue;
                }
                let w = width(g);
                if x + w > area.x + room {
                    break;
                }
                let here = focused && row == crow && a + off == cat;
                let style = if here {
                    self.style.add_modifier(Modifier::REVERSED)
                } else {
                    self.style
                };
                put(buf, area, x, y, g, w, style);
                x += w;
            }
            let ends_here =
                row == crow && cat >= b && (i + 1 == rows.len() || rows[i + 1].0 != row);
            if focused && ends_here && x < area.x + room {
                if self.block {
                    put(
                        buf,
                        area,
                        x,
                        y,
                        " ",
                        1,
                        self.style.add_modifier(Modifier::REVERSED),
                    );
                } else {
                    put(buf, area, x, y, "▏", 1, self.bar);
                }
            }
        }
        if scroll {
            let x = area.right() - 1;
            let n = rows.len();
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
        let (rows, _) = self.layout(limits.max.width);
        let n = u16::try_from(rows.len()).unwrap_or(u16::MAX);
        limits.clamp(Size {
            width: limits.max.width,
            height: n.clamp(self.min, self.max.max(self.min)),
        })
    }
}

/// What a vim key is waiting for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Pending {
    count: String,
    op: Option<char>,
    /// A search being typed after `/`.
    search: Option<String>,
}

impl Pending {
    fn times(&self) -> usize {
        self.count.parse().unwrap_or(1)
    }
}

mod imp {
    use std::rc::Rc;

    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent, Ref};
    use i3tui_layout::Breakpoint;
    use i3tui_text::{Motion, TextArea};
    use i3tui_theme::Role;

    use super::{Lines, Pending, Props};
    use crate::base::{Shared, Skin, fire, is_char};
    use crate::field::{CheckFn, Dress, dress, is_ctrl, is_plain, press, use_field};

    pub(super) struct Textarea;

    /// A model that's always typing, or in vim's normal mode.
    fn model(text: &str, vim: bool) -> TextArea {
        if vim {
            TextArea::new(text)
        } else {
            TextArea::typing(text)
        }
    }

    impl Component for Textarea {
        type Props = Props;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_ref(|| model(&p.text, p.vim));
            let seen = cx.use_ref(|| p.text.clone());
            if *seen.borrow() != p.text {
                p.text.clone_into(&mut seen.borrow_mut());
                if area.borrow().text() != p.text {
                    area.borrow_mut().replace_text(&p.text);
                }
            }
            let pending = cx.use_ref(Pending::default);
            let tick = cx.use_state(|| 0u64);
            let top = cx.use_ref(Shared::<usize>::default).borrow().clone();
            let (text, lines, cursor, inserting) = {
                let a = area.borrow();
                (
                    a.text(),
                    a.editor().rows().to_vec(),
                    a.editor().cursor(),
                    a.inserting(),
                )
            };
            let check: Option<CheckFn> = p.rules.any().then(|| {
                let rules = p.rules.clone();
                let now = text.clone();
                Rc::new(move || rules.run(&now)) as CheckFn
            });
            let field = use_field(cx, p.label.as_deref(), &text, check);
            let place = field.place(skin.bp, p.floating);
            let label = field.label(p.label.as_deref());
            let max = if skin.bp < Breakpoint::Sm {
                (p.max_rows / 2).max(p.rows)
            } else {
                p.max_rows
            };
            let chip = if p.vim {
                Some(match &pending.borrow().search {
                    Some(s) => format!("/{s}"),
                    None if inserting => "INSERT".into(),
                    None => "NORMAL".into(),
                })
            } else {
                None
            };
            let drawn = Lines {
                body: lines,
                cursor,
                block: p.vim && !inserting,
                wrap: p.wrap,
                min: p.rows,
                max,
                style: skin.text(),
                bar: skin.ink(skin.glow()),
                track: skin.ink(skin.role(Role::Unfocused)),
                thumb: skin.ink(skin.glow()),
                top,
            };
            let el = dress(
                &skin,
                &Dress {
                    label: label.as_deref(),
                    place,
                    help: p.help.as_deref(),
                    status: &field.status,
                    show_valid: p.rules.show_valid && p.rules.any(),
                    chip,
                },
                i3tui_kernel::leaf(drawn),
            );
            let change = p.on_change.clone();
            let submit = p.on_submit.clone();
            let vim = p.vim;
            let on_paste = {
                let (area, change) = (area.clone(), change.clone());
                move |pasted: &str| {
                    area.borrow_mut().editor_mut().insert(pasted);
                    tick.update(|t| *t = t.wrapping_add(1));
                    fire(change.as_ref(), area.borrow().text());
                    Handled::Yes
                }
            };
            let on_key = move |key: &KeyEvent| {
                if is_ctrl(key, 's') {
                    if submit.is_none() {
                        return Handled::No;
                    }
                    fire(submit.as_ref(), area.borrow().text());
                    return Handled::Yes;
                }
                let before = area.borrow().text();
                let took = if vim && !area.borrow().inserting() {
                    normal(&area, &pending, key)
                } else {
                    typing(&area, key, vim)
                };
                if took == Handled::Yes {
                    tick.update(|t| *t = t.wrapping_add(1));
                    let after = area.borrow().text();
                    if after != before {
                        fire(change.as_ref(), after);
                    }
                }
                took
            };
            el.focusable(true).on_key(on_key).on_paste(on_paste)
        }
    }

    /// A key while typing.
    fn typing(area: &Ref<TextArea>, key: &KeyEvent, vim: bool) -> Handled {
        if is_plain(key, KeyCode::Esc) {
            if !vim {
                return Handled::No;
            }
            area.borrow_mut().normal();
            return Handled::Yes;
        }
        if is_plain(key, KeyCode::Enter) {
            area.borrow_mut().type_char('\n');
            return Handled::Yes;
        }
        let Some(p) = press(key) else {
            return Handled::No;
        };
        let typed = p.typed().is_some();
        if area.borrow_mut().editor_mut().press(p) || typed {
            Handled::Yes
        } else {
            Handled::No
        }
    }

    /// A key in vim's normal mode.
    #[allow(clippy::too_many_lines)]
    fn normal(area: &Ref<TextArea>, pending: &Ref<Pending>, key: &KeyEvent) -> Handled {
        let mut wait = pending.borrow_mut();
        if let Some(search) = &mut wait.search {
            match key.code {
                KeyCode::Esc => wait.search = None,
                KeyCode::Enter => {
                    let pattern = wait.search.take().unwrap_or_default();
                    area.borrow_mut().set_search(&pattern);
                }
                KeyCode::Backspace => {
                    if search.pop().is_none() {
                        wait.search = None;
                    }
                }
                KeyCode::Char(c) if !key.mods.contains(i3tui_kernel::Mods::CTRL) => {
                    search.push(c);
                }
                _ => {}
            }
            return Handled::Yes;
        }
        if is_ctrl(key, 'r') {
            area.borrow_mut().redo();
            *wait = Pending::default();
            return Handled::Yes;
        }
        let motion = match key.code {
            KeyCode::Left => Some(Motion::Left),
            KeyCode::Right => Some(Motion::Right),
            KeyCode::Up => Some(Motion::Up),
            KeyCode::Down => Some(Motion::Down),
            KeyCode::Home => Some(Motion::LineStart),
            KeyCode::End => Some(Motion::LineEnd),
            _ => None,
        };
        let c = match key.code {
            KeyCode::Char(c) if !key.mods.contains(i3tui_kernel::Mods::CTRL) => c,
            _ => {
                let Some(m) = motion else {
                    *wait = Pending::default();
                    return Handled::No;
                };
                area.borrow_mut().motion(m, wait.times());
                *wait = Pending::default();
                return Handled::Yes;
            }
        };
        if c.is_ascii_digit() && (c != '0' || !wait.count.is_empty()) {
            wait.count.push(c);
            return Handled::Yes;
        }
        let times = wait.times();
        let counted = !wait.count.is_empty();
        let op = wait.op.take();
        let mut a = area.borrow_mut();
        let goto = |a: &mut TextArea, line: usize| {
            a.motion(Motion::Top, 1);
            if line > 1 {
                a.motion(Motion::Down, line - 1);
            }
        };
        match (op, c) {
            (Some('g'), 'g') => {
                if counted {
                    goto(&mut a, times);
                } else {
                    a.motion(Motion::Top, 1);
                }
            }
            (Some('d'), 'd') => a.delete_line(times),
            (Some('y'), 'y') => a.yank_line(times),
            (None, 'g' | 'd' | 'y') => {
                wait.op = Some(c);
                return Handled::Yes;
            }
            (None, 'G') => {
                if counted {
                    goto(&mut a, times);
                } else {
                    a.motion(Motion::Bottom, 1);
                }
            }
            (None, 'h') => a.motion(Motion::Left, times),
            (None, 'l') => a.motion(Motion::Right, times),
            (None, 'j') => a.motion(Motion::Down, times),
            (None, 'k') => a.motion(Motion::Up, times),
            (None, 'w') => a.motion(Motion::WordNext, times),
            (None, 'b') => a.motion(Motion::WordBack, times),
            (None, 'e') => a.motion(Motion::WordEnd, times),
            (None, '0') => a.motion(Motion::LineStart, 1),
            (None, '^') => a.motion(Motion::FirstChar, 1),
            (None, '$') => a.motion(Motion::LineEnd, 1),
            (None, 'i') => a.insert(),
            (None, 'a') => a.insert_after(),
            (None, 'I') => a.insert_at(false),
            (None, 'A') => a.insert_at(true),
            (None, 'o') => a.open_line(true),
            (None, 'O') => a.open_line(false),
            (None, 'x') => a.delete_char(times),
            (None, 'D') => a.delete_to_end(),
            (None, 'p') => a.put(true, times),
            (None, 'P') => a.put(false, times),
            (None, 'u') => {
                for _ in 0..times {
                    a.undo();
                }
            }
            (None, 'n') => {
                a.next_match(true);
            }
            (None, 'N') => {
                a.next_match(false);
            }
            (None, '/') => {
                wait.search = Some(String::new());
            }
            _ => {
                *wait = Pending::default();
                // Letters aren't typed in normal mode, but they're still
                // keys for it.
                return if is_char(key, c) {
                    Handled::Yes
                } else {
                    Handled::No
                };
            }
        }
        wait.count.clear();
        Handled::Yes
    }
}
