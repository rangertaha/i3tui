//! A finder drawn as components: the prompt in a box titled by what is
//! searched, the results in a List above or below it, the tabs under
//! them and the row on previewed beside them when there's room, laid out
//! as [`super::telescope`] lays its own.
//!
//! The overlay keeps what it finds and how keys move it; the view only
//! shows it, and answers a click or a wheel turn through the outbox: a
//! row picked, the row the wheel moved to, a tab clicked.

use i3tui_components::{Border, Card, List, ListItem, Nav};
use i3tui_kernel::{
    Canvas, Children, CursorShape, Cx, Draw, DrawCx, Element, Layout, Limits, Size, Stack, Text,
    component, leaf,
};
use i3tui_text::cells::CellStr;
use i3tui_theme::{Role, use_theme};
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::hosted::Outbox;
use super::telescope::{Order, PREVIEW_WIDE};

/// What a finder shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FinderView {
    /// What is searched: the prompt's title.
    pub(crate) title: String,
    /// Shown in the prompt while nothing is typed.
    pub(crate) hint: String,
    pub(crate) query: String,
    /// Where the cursor is in the query: the cells of the text before it.
    pub(crate) cursor: usize,
    pub(crate) rows: Vec<FinderRow>,
    /// The row on.
    pub(crate) on: usize,
    /// How many there are in all, for `shown / all`.
    pub(crate) total: usize,
    pub(crate) tabs: Vec<String>,
    pub(crate) tab: usize,
    /// The row on's preview.
    pub(crate) preview: Option<Preview>,
    pub(crate) order: Order,
    /// A line under it all.
    pub(crate) foot: Option<String>,
}

/// A row of results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FinderRow {
    pub(crate) text: String,
    /// The characters of the text a query matched, by their place.
    pub(crate) hits: Vec<usize>,
    /// Muted at the right.
    pub(crate) detail: String,
    /// A word before the text, on the variant's colour.
    pub(crate) chip: Option<(String, i3tui_theme::Variant)>,
    /// The text's colour, when not the usual.
    pub(crate) variant: Option<i3tui_theme::Variant>,
}

/// What the row on looks like, beside the results.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Preview {
    /// Lines under a title.
    Lines(String, Vec<String>),
    /// A pane as it last drew itself, under its name.
    Shot(String, ratatui::buffer::Buffer),
}

/// What the view answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Said {
    /// The row at this place was clicked: picked, as Enter on it.
    Pick(usize),
    /// The wheel moved the row on to this place.
    On(usize),
    /// This tab was clicked.
    Tab(usize),
}

impl FinderView {
    /// Its tree, answering into `out`.
    pub(crate) fn tree(&self, out: &Outbox<Said>) -> Element {
        component(finder, (self.clone(), out.clone()))
    }
}

/// The place a row key names: rows are keyed by their place.
fn place(key: &str) -> Option<usize> {
    key.parse().ok()
}

/// A part not shown: it keeps its place among the children.
fn none() -> Element {
    Element::from(Text::new("")).hidden(true)
}

fn finder(cx: &mut Cx, (view, out): &(FinderView, Outbox<Said>)) -> Element {
    let theme = use_theme(cx);
    let text = Style::new().fg(theme.colour(Role::Text));
    let muted = Style::new().fg(theme.colour(Role::Muted));
    let items = view.rows.iter().enumerate().map(|(i, row)| {
        let mut item = ListItem::new(&row.text)
            .key(i.to_string())
            .marked(row.hits.iter().copied());
        if !row.detail.is_empty() {
            item = item.detail(&row.detail);
        }
        if let Some((word, variant)) = &row.chip {
            item = item.chip(word, *variant);
        }
        if let Some(variant) = row.variant {
            item = item.variant(variant);
        }
        item
    });
    let (picked, moved, tabbed) = (out.clone(), out.clone(), out.clone());
    let list = List::new(items)
        .border(Border::None)
        .selected(view.on)
        .from_bottom(view.order == Order::Up)
        .on_pick(move |key| {
            if let Some(i) = place(key) {
                picked.send(Said::Pick(i));
            }
        })
        .on_select(move |key| {
            if let Some(i) = place(key) {
                moved.send(Said::On(i));
            }
        });
    let results = Card::new().title("Results").padding(0, 0);
    let results = if view.rows.is_empty() {
        results.child(leaf(Nothing {
            up: view.order == Order::Up,
            muted,
        }))
    } else {
        // The whole box: the rows from the bottom sit by the prompt.
        results.child(Element::from(Stack::new().child(list)).layout(Fill))
    };
    let count = format!(" {} / {} ", view.rows.len(), view.total);
    let prompt = Card::new()
        .title(&view.title)
        .padding(0, 0)
        .child(component(
            typed_line,
            Prompt::finder(view, count, text, muted),
        ));
    let tabs: Element = if view.tabs.is_empty() {
        none()
    } else {
        Nav::new(view.tabs.clone())
            .selected(view.tab)
            .on_change(move |i| tabbed.send(Said::Tab(i)))
            .into()
    };
    let preview: Element = match &view.preview {
        Some(Preview::Lines(title, lines)) => Card::new()
            .title(title)
            .padding(0, 0)
            .child(leaf(Lines {
                rows: lines.clone(),
                text,
                marked: text.bg(theme.colour(Role::Tabs)),
            }))
            .into(),
        Some(Preview::Shot(title, shot)) => Card::new()
            .title(title)
            .padding(0, 0)
            .child(leaf(Shot(shot.clone())))
            .into(),
        None => none(),
    };
    let foot: Element = view
        .foot
        .as_ref()
        .map_or_else(none, |foot| leaf(Foot(format!(" {foot}"), muted)));
    Element::from(
        Stack::new()
            .child(results)
            .child(prompt)
            .child(tabs)
            .child(preview)
            .child(foot),
    )
    .layout(Boxes {
        order: view.order,
        tabs: !view.tabs.is_empty(),
        preview: view.preview.is_some(),
        foot: view.foot.is_some(),
    })
}

/// Where each part goes: results, prompt, tabs, preview, foot, in that
/// order of children.
#[derive(Clone, Copy)]
struct Boxes {
    order: Order,
    tabs: bool,
    preview: bool,
    foot: bool,
}

impl Layout for Boxes {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.clamp(limits.max)
    }

    fn arrange(&self, area: Rect, _: &mut Children<'_>, out: &mut Vec<Rect>) {
        let below = u16::from(self.tabs) * 2 + u16::from(self.foot);
        let boxes = Rect::new(
            area.x,
            area.y,
            area.width,
            area.height.saturating_sub(below),
        );
        // Beside the results only where both halves read.
        let shows = self.preview && area.width >= PREVIEW_WIDE;
        let (left, right) = if shows {
            let half = area.width / 2;
            (
                Rect::new(boxes.x, boxes.y, half, boxes.height),
                Rect::new(
                    boxes.x + half + 1,
                    boxes.y,
                    boxes.width - half - 1,
                    boxes.height,
                ),
            )
        } else {
            (boxes, Rect::default())
        };
        let prompt_high = 3.min(left.height);
        let results_high = left.height - prompt_high;
        let (results, prompt) = match self.order {
            Order::Up => (
                Rect::new(left.x, left.y, left.width, results_high),
                Rect::new(left.x, left.y + results_high, left.width, prompt_high),
            ),
            Order::Down => (
                Rect::new(left.x, left.y + prompt_high, left.width, results_high),
                Rect::new(left.x, left.y, left.width, prompt_high),
            ),
        };
        let mut y = boxes.bottom();
        let tabs = if self.tabs {
            y += 2;
            Rect::new(area.x, y - 1, area.width, 1)
        } else {
            Rect::default()
        };
        let foot = if self.foot {
            Rect::new(area.x, y, area.width, 1)
        } else {
            Rect::default()
        };
        out.extend([results, prompt, tabs, right, foot]);
    }
}

/// Its one child given all the room there is.
struct Fill;

impl Layout for Fill {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.clamp(limits.max)
    }

    fn arrange(&self, area: Rect, _: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(area);
    }
}

/// The typed line, holding the focus: a cursor shows only where focus
/// is, and the overlay types into it, whatever was clicked last.
pub(crate) fn typed_line(cx: &mut Cx, prompt: &Prompt) -> Element {
    if !cx.use_focus_holds() {
        cx.focus_asker().request();
    }
    leaf(prompt.clone()).focusable(true)
}

/// The typed line: `> `, the query or its hint, the count at the right.
#[derive(Clone, PartialEq)]
pub(crate) struct Prompt {
    mark: String,
    mark_style: Style,
    query: String,
    cursor: usize,
    hint: String,
    count: String,
    text: Style,
    muted: Style,
}

impl Prompt {
    /// A finder's line: `> `, the query or its hint, the count.
    fn finder(view: &FinderView, count: String, text: Style, muted: Style) -> Self {
        Self {
            mark: "> ".to_owned(),
            mark_style: text,
            query: view.query.clone(),
            cursor: view.cursor,
            hint: view.hint.clone(),
            count,
            text,
            muted,
        }
    }

    /// A line typed after `mark` (the command line's `:`), no hint nor
    /// count.
    pub(crate) fn line(
        mark: &str,
        query: &str,
        cursor: usize,
        text: Style,
        mark_style: Style,
    ) -> Self {
        Self {
            mark: mark.to_owned(),
            mark_style,
            query: query.to_owned(),
            cursor,
            hint: String::new(),
            count: String::new(),
            text,
            muted: text,
        }
    }
}

impl Draw for Prompt {
    fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
        let (text, muted) = (self.text, self.muted);
        let width = c.area().width;
        let count = CellStr::new(&self.count);
        let room = width.saturating_sub(count.width().get());
        let took = c
            .text((0, 0), &CellStr::new(&self.mark), self.mark_style)
            .get();
        let space = usize::from(room.saturating_sub(took));
        // What is around the cursor, of a line longer than its room.
        let (line, cursor, style) = if self.query.is_empty() {
            let hint = CellStr::new(&self.hint).fit(space).to_string();
            (hint, 0, muted)
        } else {
            // Bytes: a place in the text, not on the screen.
            #[allow(clippy::disallowed_methods)]
            let before = CellStr::new(&self.query).cut(self.cursor).as_str().len();
            let (line, cursor) = crate::text::shown_at(&self.query, before, space);
            (line, cursor, text)
        };
        c.text((took, 0), &CellStr::new(&line), style);
        c.text((room, 0), &count, muted);
        let at = took.saturating_add(u16::try_from(cursor).unwrap_or(u16::MAX));
        c.cursor_at((at.min(room.saturating_sub(1)), 0), CursorShape::Bar);
    }
}

/// The preview's lines, one a row: one starting `▶ ` is the row's own,
/// marked across; `  ` before the rest is left off.
#[derive(Clone, PartialEq)]
struct Lines {
    rows: Vec<String>,
    text: Style,
    marked: Style,
}

impl Draw for Lines {
    fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
        let area = c.area();
        let room = usize::from(area.width);
        for (y, line) in (0..area.height).zip(&self.rows) {
            let (line, style) = match line.strip_prefix("▶ ") {
                Some(line) => {
                    c.style(Rect::new(0, y, area.width, 1), self.marked);
                    (line, self.marked)
                }
                None => (line.strip_prefix("  ").unwrap_or(line), self.text),
            };
            let fit = CellStr::new(line).fit(room).to_string();
            c.text((0, y), &CellStr::new(&fit), style);
        }
    }
}

/// A muted line under it all.
#[derive(Clone, PartialEq)]
struct Foot(String, Style);

impl Draw for Foot {
    fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
        let style = self.1;
        let fit = CellStr::new(&self.0)
            .fit(usize::from(c.area().width))
            .to_string();
        c.text((0, 0), &CellStr::new(&fit), style);
    }
}

/// A pane as it last drew itself: its rows from the top, cut to fit.
#[derive(Clone, PartialEq)]
struct Shot(ratatui::buffer::Buffer);

impl Draw for Shot {
    fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
        let area = c.area();
        let mut drawn = ratatui::buffer::Buffer::empty(Rect::new(0, 0, area.width, area.height));
        super::telescope::draw_shot(&self.0, drawn.area, &mut drawn);
        c.copy((0, 0), &drawn);
    }
}

/// What the results say when nothing matches: by the prompt.
#[derive(Clone, PartialEq)]
struct Nothing {
    /// The rows run up from the prompt below them.
    up: bool,
    muted: Style,
}

impl Draw for Nothing {
    fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
        let area = c.area();
        let y = if self.up {
            area.height.saturating_sub(1)
        } else {
            0
        };
        let fit = CellStr::new(" nothing matches")
            .fit(usize::from(area.width))
            .to_string();
        c.text((0, y), &CellStr::new(&fit), self.muted);
    }
}
