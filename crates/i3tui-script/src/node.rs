//! What a script builds with the `ui` module: a [`Node`], a plain Rust
//! value made by native calls, never written out and read back.

use rune::alloc::fmt::TryWrite;
use rune::runtime::Vec as RuneVec;
use rune::runtime::{Formatter, VmResult};
use rune::{Any, ContextError, Module, Value};

/// A part of a script's pane: text, rows or columns of parts, a card, a
/// gauge, a bar, a sparkline, a list, a table or buttons. Made in a
/// script with `ui::text("…")` and the rest, and finished with its
/// options: `ui::gauge(72).label("disk").unit("%").warn(80)`.
#[derive(Any, Clone, Debug, PartialEq)]
#[rune(item = ::ui)]
pub struct Node {
    pub(crate) part: Part,
    /// Its cells along its parent's rows or columns, when it asks.
    pub(crate) size: Option<u16>,
    /// What its clicks are said to come from; its kind when none.
    pub(crate) id: Option<String>,
}

/// The kinds of part, each with what it shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Part {
    Text {
        text: String,
        tone: Tone,
    },
    Rows(Vec<Node>),
    Cols(Vec<Node>),
    Card {
        inside: Box<Node>,
        title: String,
    },
    Gauge {
        value: f64,
        label: String,
        min: f64,
        max: f64,
        unit: String,
        warn: Option<f64>,
        danger: Option<f64>,
        falling: bool,
    },
    Progress {
        /// From 0 to 100; none sweeps, for busy.
        done: Option<f64>,
        label: String,
    },
    Sparkline {
        values: Vec<f64>,
        label: String,
    },
    List {
        items: Vec<String>,
        selected: Option<usize>,
    },
    Table {
        rows: Vec<Vec<String>>,
        headings: Vec<String>,
    },
    Buttons {
        labels: Vec<String>,
        chosen: Option<usize>,
        right: bool,
    },
}

/// How text is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tone {
    #[default]
    Plain,
    Dim,
    Bold,
    Ok,
    Warn,
    Danger,
    Info,
}

impl Tone {
    fn named(name: &str) -> Self {
        match name {
            "dim" => Self::Dim,
            "bold" => Self::Bold,
            "ok" => Self::Ok,
            "warn" => Self::Warn,
            "danger" => Self::Danger,
            "info" => Self::Info,
            _ => Self::Plain,
        }
    }
}

impl Node {
    const fn of(part: Part) -> Self {
        Self {
            part,
            size: None,
            id: None,
        }
    }

    /// Lines of text.
    #[must_use]
    pub fn text(text: &str) -> Self {
        Self::of(Part::Text {
            text: text.to_owned(),
            tone: Tone::Plain,
        })
    }

    /// Parts one under another.
    #[must_use]
    pub fn rows(parts: Vec<Self>) -> Self {
        Self::of(Part::Rows(parts))
    }

    /// Parts side by side.
    #[must_use]
    pub fn cols(parts: Vec<Self>) -> Self {
        Self::of(Part::Cols(parts))
    }

    /// A part in a card, its title set with [`title`](Self::title).
    #[must_use]
    pub fn card(inside: Self) -> Self {
        Self::of(Part::Card {
            inside: Box::new(inside),
            title: String::new(),
        })
    }

    /// A reading against its range, 0 to 100 unless set.
    #[must_use]
    pub fn gauge(value: f64) -> Self {
        Self::of(Part::Gauge {
            value,
            label: String::new(),
            min: 0.0,
            max: 100.0,
            unit: String::new(),
            warn: None,
            danger: None,
            falling: false,
        })
    }

    /// A bar `done` of 100.
    #[must_use]
    pub fn progress(done: f64) -> Self {
        Self::of(Part::Progress {
            done: Some(done),
            label: String::new(),
        })
    }

    /// A bar sweeping to and fro: busy, for how long not known.
    #[must_use]
    pub fn busy() -> Self {
        Self::of(Part::Progress {
            done: None,
            label: String::new(),
        })
    }

    /// Values as a line of bars, the last on the right.
    #[must_use]
    pub fn sparkline(values: Vec<f64>) -> Self {
        Self::of(Part::Sparkline {
            values,
            label: String::new(),
        })
    }

    /// Lines to pick from; a click says its number.
    #[must_use]
    pub fn list(items: Vec<String>) -> Self {
        Self::of(Part::List {
            items,
            selected: None,
        })
    }

    /// Rows of cells, headed with [`headings`](Self::headings).
    #[must_use]
    pub fn table(rows: Vec<Vec<String>>) -> Self {
        Self::of(Part::Table {
            rows,
            headings: Vec::new(),
        })
    }

    /// Buttons in a line; a click says its label.
    #[must_use]
    pub fn buttons(labels: Vec<String>) -> Self {
        Self::of(Part::Buttons {
            labels,
            chosen: None,
            right: false,
        })
    }

    /// Its cells along its parent's rows or columns.
    #[must_use]
    pub const fn size(mut self, cells: u16) -> Self {
        self.size = Some(cells);
        self
    }

    /// What its clicks say they come from.
    #[must_use]
    pub fn id(mut self, id: &str) -> Self {
        self.id = Some(id.to_owned());
        self
    }

    /// Text's tone: `dim`, `bold`, `ok`, `warn`, `danger` or `info`.
    #[must_use]
    pub fn tone(mut self, name: &str) -> Self {
        if let Part::Text { tone, .. } = &mut self.part {
            *tone = Tone::named(name);
        }
        self
    }

    /// A card's title.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        if let Part::Card { title: own, .. } = &mut self.part {
            title.clone_into(own);
        }
        self
    }

    /// A gauge's, a bar's or a sparkline's label.
    #[must_use]
    pub fn label(mut self, label: &str) -> Self {
        match &mut self.part {
            Part::Gauge { label: own, .. }
            | Part::Progress { label: own, .. }
            | Part::Sparkline { label: own, .. } => label.clone_into(own),
            _ => {}
        }
        self
    }

    /// A gauge's unit (`%`, ` °C`).
    #[must_use]
    pub fn unit(mut self, unit: &str) -> Self {
        if let Part::Gauge { unit: own, .. } = &mut self.part {
            unit.clone_into(own);
        }
        self
    }

    /// A gauge's range.
    #[must_use]
    pub const fn range(mut self, low: f64, high: f64) -> Self {
        if let Part::Gauge { min, max, .. } = &mut self.part {
            *min = low;
            *max = high;
        }
        self
    }

    /// Where a gauge's reading is a warning.
    #[must_use]
    pub const fn warn(mut self, at: f64) -> Self {
        if let Part::Gauge { warn, .. } = &mut self.part {
            *warn = Some(at);
        }
        self
    }

    /// Where a gauge's reading is a danger.
    #[must_use]
    pub const fn danger(mut self, at: f64) -> Self {
        if let Part::Gauge { danger, .. } = &mut self.part {
            *danger = Some(at);
        }
        self
    }

    /// A gauge whose low readings are the bad ones (a battery).
    #[must_use]
    pub const fn falling(mut self) -> Self {
        if let Part::Gauge { falling, .. } = &mut self.part {
            *falling = true;
        }
        self
    }

    /// A list's marked line, or a button group's chosen button.
    #[must_use]
    pub const fn selected(mut self, i: usize) -> Self {
        match &mut self.part {
            Part::List { selected, .. } => *selected = Some(i),
            Part::Buttons { chosen, .. } => *chosen = Some(i),
            _ => {}
        }
        self
    }

    /// A table's headings.
    #[must_use]
    pub fn headings(mut self, names: Vec<String>) -> Self {
        if let Part::Table { headings, .. } = &mut self.part {
            *headings = names;
        }
        self
    }

    /// Buttons on the right.
    #[must_use]
    pub const fn right(mut self) -> Self {
        if let Part::Buttons { right, .. } = &mut self.part {
            *right = true;
        }
        self
    }
}

/// A number from a script: an integer or a float. Anything else is 0.
fn number(value: &Value) -> f64 {
    if let Ok(f) = value.as_float() {
        return f;
    }
    value.as_integer::<i32>().map_or(0.0, f64::from)
}

/// A node a script gave, copied: a value a script still holds (a part
/// kept in its state) is shared, so it's read, not taken.
pub(crate) fn borrowed(value: &Value) -> Result<Node, String> {
    value
        .borrow_ref::<Node>()
        .map(|node| node.clone())
        .map_err(|e| e.to_string())
}

/// Nodes from a script's list, each copied; one that is no part is left
/// out.
fn nodes(parts: &RuneVec) -> Vec<Node> {
    parts.iter().filter_map(|v| borrowed(v).ok()).collect()
}

/// Text from each of a script's list.
fn texts(values: &RuneVec) -> Vec<String> {
    values.iter().map(cell).collect()
}

/// A cell from a script as text: a string, a number or a bool.
fn cell(value: &Value) -> String {
    if let Ok(text) = value.borrow_string_ref() {
        return (*text).to_owned();
    }
    if let Ok(n) = value.as_integer::<i64>() {
        return n.to_string();
    }
    if let Ok(f) = value.as_float() {
        return f.to_string();
    }
    if let Ok(b) = value.as_bool() {
        return b.to_string();
    }
    String::new()
}

/// The `ui` module: `ui::text`, `ui::rows`, `ui::cols`, `ui::card`,
/// `ui::gauge`, `ui::progress`, `ui::busy`, `ui::sparkline`, `ui::list`,
/// `ui::table`, `ui::buttons`, and the options each [`Node`] takes.
///
/// # Errors
///
/// When Rune refuses a function: a name given twice, which is a bug.
pub fn module() -> Result<Module, ContextError> {
    let mut m = Module::with_crate("ui")?;
    m.ty::<Node>()?;
    m.function("text", |text: &str| Node::text(text)).build()?;
    m.function("rows", |parts: &RuneVec| Node::rows(nodes(parts)))
        .build()?;
    m.function("cols", |parts: &RuneVec| Node::cols(nodes(parts)))
        .build()?;
    m.function("card", |inside: &Node| Node::card(inside.clone()))
        .build()?;
    m.function("gauge", |v: Value| Node::gauge(number(&v)))
        .build()?;
    m.function("progress", |v: Value| Node::progress(number(&v)))
        .build()?;
    m.function("busy", Node::busy).build()?;
    m.function("sparkline", |values: &RuneVec| {
        Node::sparkline(values.iter().map(number).collect())
    })
    .build()?;
    m.function("list", |items: &RuneVec| Node::list(texts(items)))
        .build()?;
    m.function("table", |rows: &RuneVec| {
        Node::table(
            rows.iter()
                .map(|row| {
                    row.borrow_ref::<RuneVec>()
                        .map(|row| texts(&row))
                        .unwrap_or_default()
                })
                .collect(),
        )
    })
    .build()?;
    m.function("buttons", |labels: &RuneVec| Node::buttons(texts(labels)))
        .build()?;
    m.associated_function("size", |n: Node, cells: i64| {
        n.size(u16::try_from(cells.max(0)).unwrap_or(u16::MAX))
    })?;
    m.associated_function("id", |n: Node, id: &str| n.id(id))?;
    m.associated_function("tone", |n: Node, tone: &str| n.tone(tone))?;
    m.associated_function("title", |n: Node, title: &str| n.title(title))?;
    m.associated_function("label", |n: Node, label: &str| n.label(label))?;
    m.associated_function("unit", |n: Node, unit: &str| n.unit(unit))?;
    m.associated_function("range", |n: Node, low: Value, high: Value| {
        n.range(number(&low), number(&high))
    })?;
    m.associated_function("warn", |n: Node, at: Value| n.warn(number(&at)))?;
    m.associated_function("danger", |n: Node, at: Value| n.danger(number(&at)))?;
    m.associated_function("falling", Node::falling)?;
    m.associated_function("selected", |n: Node, i: i64| {
        n.selected(usize::try_from(i).unwrap_or(usize::MAX))
    })?;
    m.associated_function("headings", |n: Node, names: &RuneVec| {
        n.headings(texts(names))
    })?;
    m.associated_function("right", Node::right)?;
    m.associated_function(
        &rune::runtime::Protocol::DEBUG_FMT,
        |n: &Node, f: &mut Formatter| -> VmResult<()> { rune::vm_write!(f, "{n:?}") },
    )?;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::{Node, Part, Tone};

    #[test]
    fn options_go_to_the_parts_they_are_for_and_others_ignore_them() {
        let text = Node::text("hi").tone("warn").unit("%");
        assert_eq!(
            text.part,
            Part::Text {
                text: "hi".into(),
                tone: Tone::Warn
            }
        );
        let list = Node::list(vec!["a".into()]).selected(0);
        assert_eq!(
            list.part,
            Part::List {
                items: vec!["a".into()],
                selected: Some(0)
            }
        );
    }

    #[test]
    fn a_tone_not_known_is_plain() {
        let text = Node::text("hi").tone("loud");
        assert!(matches!(
            text.part,
            Part::Text {
                tone: Tone::Plain,
                ..
            }
        ));
    }
}
