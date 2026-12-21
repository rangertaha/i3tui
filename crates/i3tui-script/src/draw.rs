//! A [`Node`] as i3tui components, and where its clicks go.

use std::rc::Rc;

use i3tui_components::{
    Button, Card, Column, Gauge, Headings, List, ListItem, Progress, Sparks, StreamTable,
};
use i3tui_kernel::{Children, Component, Cx, Element, Layout, Limits, Size, Stack, Text};
use i3tui_theme::{Variant, use_theme};
use ratatui_core::layout::Rect;
use ratatui_core::style::{Modifier, Style};
use serde_json::{Map, Value};

use crate::node::{Node, Part, Tone};

/// A click on a part that means something: a button or a list's line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The part's id, or its kind (`buttons`, `list`) when it has none.
    pub id: String,
    /// What was clicked.
    pub picked: Picked,
}

/// What a click picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// A button, by its label.
    Label(String),
    /// A list's line, by its number from 0.
    Line(usize),
}

type OnHit = Rc<dyn Fn(Hit)>;

/// `node` as components; a click on a button or a list's line goes to
/// `on_hit`.
pub fn element(node: &Node, on_hit: impl Fn(Hit) + 'static) -> Element {
    let on_hit: OnHit = Rc::new(on_hit);
    part(node, &on_hit)
}

fn part(node: &Node, on_hit: &OnHit) -> Element {
    let id = |kind: &str| node.id.clone().unwrap_or_else(|| kind.to_owned());
    match &node.part {
        Part::Text { text, tone } => i3tui_kernel::element(
            Lines,
            LinesProps {
                text: text.clone(),
                tone: *tone,
            },
        ),
        Part::Rows(parts) => split(parts, false, on_hit),
        Part::Cols(parts) => split(parts, true, on_hit),
        Part::Card { inside, title } => {
            let card = Card::new().child(part(inside, on_hit));
            if title.is_empty() {
                card.into()
            } else {
                card.title(title.clone()).into()
            }
        }
        Part::Gauge {
            value,
            label,
            min,
            max,
            unit,
            warn,
            danger,
            falling,
        } => {
            let mut gauge = Gauge::new(label, *min, *max).unit(unit);
            if let Some(at) = warn {
                gauge = gauge.warn_at(*at);
            }
            if let Some(at) = danger {
                gauge = gauge.danger_at(*at);
            }
            if *falling {
                gauge = gauge.falling();
            }
            Progress::gauge(gauge.at(*value)).into()
        }
        Part::Progress { done, label } => {
            let bar = done.map_or_else(Progress::indeterminate, |done| Progress::new(done / 100.0));
            bar.label(label.clone()).into()
        }
        Part::Sparkline { values, label } => Sparks::new(values).label(label.clone()).into(),
        Part::List { items, selected } => list(items, *selected, id("list"), on_hit),
        Part::Table { rows, headings } => table(rows, headings),
        Part::Buttons {
            labels,
            chosen,
            right,
        } => buttons(labels, *chosen, *right, &id("buttons"), on_hit),
    }
}

/// Lines to pick from; a pick says its line's number.
fn list(items: &[String], selected: Option<usize>, id: String, on_hit: &OnHit) -> Element {
    let items = items
        .iter()
        .enumerate()
        .map(|(i, item)| ListItem::new(item.clone()).key(i));
    let mut list = List::new(items);
    if let Some(i) = selected {
        list = list.selected(i);
    }
    let on_hit = Rc::clone(on_hit);
    list.on_event(move |event| {
        let line = event.row.as_deref().and_then(|row| row.parse().ok());
        if let (true, Some(line)) = (event.event == "pick", line) {
            on_hit(Hit {
                id: id.clone(),
                picked: Picked::Line(line),
            });
        }
    })
    .into()
}

/// Buttons in a line, a cell apart, the chosen one primary; a press says
/// its label.
fn buttons(
    labels: &[String],
    chosen: Option<usize>,
    right: bool,
    id: &str,
    on_hit: &OnHit,
) -> Element {
    let mut parts: Vec<(Share, Element)> = Vec::new();
    if right {
        parts.push((Share::Fill, Text::new("").into()));
    }
    for (i, label) in labels.iter().enumerate() {
        if i > 0 {
            parts.push((Share::Cells(1), Text::new("").into()));
        }
        let variant = if chosen == Some(i) {
            Variant::Primary
        } else {
            Variant::Secondary
        };
        let on_hit = Rc::clone(on_hit);
        let (id, label) = (id.to_owned(), label.clone());
        let button = Button::new(label.clone())
            .variant(variant)
            .on_press(move || {
                on_hit(Hit {
                    id: id.clone(),
                    picked: Picked::Label(label.clone()),
                });
            });
        parts.push((Share::Own, button.into()));
    }
    laid_out(parts, true)
}

/// A table of text cells: headings as given, or numbered.
fn table(rows: &[Vec<String>], headings: &[String]) -> Element {
    let width = rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(headings.len());
    let names: Vec<String> = (0..width)
        .map(|i| {
            headings
                .get(i)
                .cloned()
                .unwrap_or_else(|| (i + 1).to_string())
        })
        .collect();
    let columns: Vec<Column> = names.iter().map(Column::new).collect();
    let keys: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    let rows = rows.iter().map(|row| {
        let mut object = Map::new();
        for (key, cell) in keys.iter().zip(row) {
            object.insert(key.clone(), Value::String(cell.clone()));
        }
        Value::Object(object)
    });
    // Headings a script gave always show; numbered ones only with focus.
    let shown = if headings.is_empty() {
        Headings::WhenFocused
    } else {
        Headings::Always
    };
    StreamTable::new(columns).rows(rows).headings(shown).into()
}

/// How much of its parent's rows or columns a part takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Share {
    /// As many cells as it asks for.
    Cells(u16),
    /// What it measures.
    Own,
    /// A share of what is left.
    Fill,
}

/// A part's share when it doesn't say: text, gauges, bars, sparklines
/// and buttons their own; lists, tables, cards, rows and columns what's
/// left.
const fn share_of(node: &Node) -> Share {
    if let Some(cells) = node.size {
        return Share::Cells(cells);
    }
    match node.part {
        Part::Text { .. }
        | Part::Gauge { .. }
        | Part::Progress { .. }
        | Part::Sparkline { .. }
        | Part::Buttons { .. } => Share::Own,
        _ => Share::Fill,
    }
}

fn split(parts: &[Node], across: bool, on_hit: &OnHit) -> Element {
    laid_out(
        parts
            .iter()
            .map(|node| (share_of(node), part(node, on_hit)))
            .collect(),
        across,
    )
}

fn laid_out(parts: Vec<(Share, Element)>, across: bool) -> Element {
    let shares = parts.iter().map(|(share, _)| *share).collect();
    let mut stack = Stack::new();
    for (_, element) in parts {
        stack = stack.child(element);
    }
    Element::from(stack).layout(Split { shares, across })
}

/// Parts one after another, down or across, each taking its [`Share`].
#[derive(Clone, Debug, PartialEq, Eq)]
struct Split {
    shares: Vec<Share>,
    across: bool,
}

impl Split {
    /// Each part's cells along the split, in `length`.
    fn lengths(&self, limits: Limits, children: &mut Children<'_>, length: u16) -> Vec<u16> {
        let mut lengths: Vec<u16> = (0..children.len())
            .map(
                |i| match self.shares.get(i).copied().unwrap_or(Share::Own) {
                    Share::Cells(n) => n,
                    Share::Own => {
                        let size = children.measure(i, limits);
                        if self.across { size.width } else { size.height }
                    }
                    Share::Fill => 0,
                },
            )
            .collect();
        let used = lengths.iter().fold(0u16, |sum, n| sum.saturating_add(*n));
        let fills: Vec<usize> = (0..children.len())
            .filter(|i| self.shares.get(*i) == Some(&Share::Fill))
            .collect();
        if let Ok(count) = u16::try_from(fills.len())
            && count > 0
        {
            let left = length.saturating_sub(used);
            for (n, i) in fills.iter().enumerate() {
                let extra = u16::try_from(n).is_ok_and(|n| n < left % count);
                lengths[*i] = left / count + u16::from(extra);
            }
        }
        lengths
    }
}

impl Layout for Split {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let item = Limits {
            min: Size::default(),
            max: limits.max,
        };
        let mut size = Size::default();
        for i in 0..children.len() {
            let child = children.measure(i, item);
            if self.across {
                size.width = size.width.saturating_add(child.width);
                size.height = size.height.max(child.height);
            } else {
                size.height = size.height.saturating_add(child.height);
                size.width = size.width.max(child.width);
            }
        }
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let limits = Limits {
            min: Size::default(),
            max: Size {
                width: area.width,
                height: area.height,
            },
        };
        let length = if self.across { area.width } else { area.height };
        let lengths = self.lengths(limits, children, length);
        let mut at = 0u16;
        for n in lengths {
            let n = n.min(length.saturating_sub(at));
            out.push(if self.across {
                Rect::new(area.x + at, area.y, n, area.height)
            } else {
                Rect::new(area.x, area.y + at, area.width, n)
            });
            at = at.saturating_add(n);
        }
    }
}

/// Lines of text in a tone, coloured from the theme.
struct Lines;

#[derive(Clone, Debug, PartialEq)]
struct LinesProps {
    text: String,
    tone: Tone,
}

impl Component for Lines {
    type Props = LinesProps;

    fn render(&self, cx: &mut Cx, props: &LinesProps) -> Element {
        let roles = use_theme(cx).roles();
        let style = match props.tone {
            Tone::Plain => Style::default().fg(roles.text.colour()),
            Tone::Dim => Style::default().fg(roles.muted.colour()),
            Tone::Bold => Style::default()
                .fg(roles.text.colour())
                .add_modifier(Modifier::BOLD),
            Tone::Ok => Style::default().fg(roles.ok.colour()),
            Tone::Warn => Style::default().fg(roles.warning.colour()),
            Tone::Danger => Style::default().fg(roles.danger.colour()),
            Tone::Info => Style::default().fg(roles.info.colour()),
        };
        let lines = props
            .text
            .lines()
            .map(|line| (Share::Cells(1), Text::new(line).style(style).into()))
            .collect();
        laid_out(lines, false)
    }
}
