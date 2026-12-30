//! `Textarea`: several lines of text, with vim's keys when you want them.
//! See docs/forms/textarea.md.

use i3tui_kernel::{Callback, Canvas, CursorShape, Draw, DrawCx, Element, Limits, Size, element};
use ratatui_core::style::{Modifier, Style};
use unicode_segmentation::UnicodeSegmentation;

use crate::base::{Common, Shared, common_options, write};
use crate::field::{Rules, rule_options};
use i3tui_kernel::KeyAction;
use i3tui_text::cells::{Align, CellStr, width};

/// Several lines of text.
#[derive(Clone)]
pub struct Textarea {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // One flag for each way it can be set up.
struct Props {
    text: String,
    label: Option<String>,
    help: Option<String>,
    rows: u16,
    max_rows: u16,
    vim: bool,
    wrap: bool,
    numbers: bool,
    floating: bool,
    rules: Rules,
    on_change: Option<Callback<String>>,
    on_submit: Option<Callback<String>>,
}

impl Textarea {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] =
        &[KeyAction::new("submit", &["Ctrl-s"], "send the text")];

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
                numbers: false,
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

    /// Each line's number down the left, muted, as an editor's: for
    /// code. Off by default.
    #[must_use]
    pub fn line_numbers(mut self, on: bool) -> Self {
        self.props.numbers = on;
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
fn rows_of(line: &str, cells: u16, wrap: bool) -> Vec<(usize, usize)> {
    if !wrap {
        // Bytes: the whole line is one row.
        #[allow(clippy::disallowed_methods)]
        return vec![(0, line.len())];
    }
    CellStr::new(line)
        .rows(cells)
        .into_iter()
        .map(|r| (r.start, r.end))
        .collect()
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
    /// The line numbers' style, when they show.
    numbers: Option<Style>,
    min: u16,
    max: u16,
    style: Style,
    bar: Style,
    track: Style,
    thumb: Style,
    top: Shared<crate::reading::Scroll>,
}

impl Lines {
    /// How wide the line numbers are, a space after them: none when they
    /// don't show.
    fn gutter(&self) -> u16 {
        if self.numbers.is_none() {
            return 0;
        }
        let digits = self.body.len().max(1).ilog10() + 1;
        u16::try_from(digits).unwrap_or(5).max(2) + 1
    }

    /// The rows at `cells`, a column kept for the scrollbar when they
    /// don't fit in `most` rows: whether it is.
    fn layout(&self, cells: u16, most: u16) -> (Vec<(usize, usize, usize)>, bool) {
        let cells = cells.saturating_sub(self.gutter()).max(1);
        let rows = screen(&self.body, cells, self.wrap);
        if rows.len() > usize::from(most) && cells > 1 {
            (screen(&self.body, cells - 1, self.wrap), true)
        } else {
            (rows, false)
        }
    }
}

impl Draw for Lines {
    #[allow(clippy::many_single_char_names)]
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        let focused = cx.focused();
        let shape = if self.block {
            CursorShape::Block
        } else {
            CursorShape::Bar
        };
        let (rows, scroll) = self.layout(area.width, area.height);
        let h = usize::from(area.height);
        let (crow, cat) = self.cursor;
        let at = rows
            .iter()
            .rposition(|(r, a, _)| *r == crow && *a <= cat)
            .unwrap_or(0);
        let mut view = self.top.get();
        let top = view.view_of(self.cursor, at, h, rows.len());
        self.top.set(view);
        let gutter = self.gutter().min(area.width.saturating_sub(1));
        let left = area.x + gutter;
        let room = area.width - gutter - u16::from(scroll);
        // Where the cursor goes, asked for once the buffer's done with.
        let mut asked = None;
        for (i, y) in (top..rows.len().min(top + h)).zip(area.y..) {
            let (row, a, b) = rows[i];
            let line = &self.body[row];
            if let Some(style) = self.numbers
                && a == 0
            {
                let number = (row + 1).to_string();
                let n = CellStr::new(&number).align(gutter.saturating_sub(1), Align::Right);
                write(c, (area.x, y), n.as_str(), gutter.saturating_sub(1), style);
            }
            let mut x = left;
            for (off, g) in line[a..b].grapheme_indices(true) {
                if g.contains(char::is_control) {
                    continue;
                }
                let w = width(g).get();
                if x + w > left + room {
                    break;
                }
                let here = focused && row == crow && a + off == cat;
                if here {
                    asked = Some((x - area.x, y - area.y));
                }
                let style = if here {
                    self.style.add_modifier(Modifier::REVERSED)
                } else {
                    self.style
                };
                write(c, (x, y), g, w, style);
                x += w;
            }
            let ends_here =
                row == crow && cat >= b && (i + 1 == rows.len() || rows[i + 1].0 != row);
            if focused && ends_here && x < left + room {
                asked = Some((x - area.x, y - area.y));
                if self.block {
                    write(
                        c,
                        (x, y),
                        " ",
                        1,
                        self.style.add_modifier(Modifier::REVERSED),
                    );
                } else {
                    write(c, (x, y), "▏", 1, self.bar);
                }
            }
        }
        if scroll && let Some((at, len)) = crate::reading::thumb(rows.len(), top, h) {
            let x = area.right() - 1;
            for (r, y) in (0..h).zip(area.y..) {
                let (glyph, style) = if r >= at && r < at + len {
                    ("┃", self.thumb)
                } else {
                    ("│", self.track)
                };
                write(c, (x, y), glyph, 1, style);
            }
        }
        if let Some(at) = asked {
            c.cursor_at(at, shape);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let (rows, _) = self.layout(limits.max.width, self.max);
        let n = u16::try_from(rows.len()).unwrap_or(u16::MAX);
        limits.clamp(Size {
            width: limits.max.width,
            height: n.clamp(self.min, self.max.max(self.min)),
        })
    }
}

mod imp {
    use std::rc::Rc;

    use i3tui_kernel::{Component, Cx, Element, Handled, KeyEvent};
    use i3tui_layout::Breakpoint;
    use i3tui_text::TextArea;
    use i3tui_theme::Role;

    use super::{Lines, Props};
    use crate::base::{Shared, Skin, fire};
    use crate::field::{CheckFn, Dress, dress, is_ctrl, use_field};
    use crate::vim::{Pending, normal, typing};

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

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Textarea::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_ref(|| model(&p.text, p.vim));
            // Set from outside, by a host: each new set shows.
            if let Some(text) = crate::base::use_remote_text(cx) {
                area.borrow_mut().replace_text(&text);
            }
            let seen = cx.use_ref(|| p.text.clone());
            if *seen.borrow() != p.text {
                p.text.clone_into(&mut seen.borrow_mut());
                if area.borrow().text() != p.text {
                    area.borrow_mut().replace_text(&p.text);
                }
            }
            let pending = cx.use_ref(Pending::default);
            let tick = cx.use_state(|| 0u64);
            let top = cx
                .use_ref(Shared::<crate::reading::Scroll>::default)
                .borrow()
                .clone();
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
                numbers: p.numbers.then(|| skin.muted()),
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
            el.focusable(true)
                .typing(true)
                .on_key(on_key)
                .on_paste(on_paste)
        }
    }
}
