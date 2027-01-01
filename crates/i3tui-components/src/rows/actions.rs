//! The small panel of actions on a List's row, or on a field of it in a
//! level, and the form an action asks for first. One panel serves both.
//! See the Actions part of docs/components/table.md.

use std::collections::HashMap;

use i3tui_kernel::{
    Callback, Canvas, Component, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, Limits,
    Mods, MouseEvent, MouseKind, Size, element, leaf,
};
use i3tui_rows::num::Finite;
use i3tui_rows::{Action, ActionState, FieldKind, FieldSpec, Model, Row, Tone, shown};
use i3tui_theme::Role;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;
use serde_json::{Map, Value, json};

use crate::base::{Shrink, Skin, bold, write, write_fit};
use crate::check::{Check, Radio};
use crate::date_picker::{Date, DatePicker};
use crate::form::{Field, Form, FormState};
use crate::input::{Input, InputKind};
use crate::range::Range;
use crate::rows::marks::opens;
use crate::select::Select;
use crate::textarea::Textarea;
use i3tui_text::cells::width;

/// What the actions are on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    /// A row, by key.
    Row(String),
    /// A field of a row: its path from the row, outermost first, and its
    /// value when the panel opened.
    Field {
        row: String,
        path: Vec<String>,
        value: Value,
    },
}

impl Target {
    /// The key of the row it is, or is in.
    pub(crate) fn row(&self) -> &str {
        match self {
            Self::Row(row) | Self::Field { row, .. } => row,
        }
    }
}

/// What an action does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Does {
    /// `y`: copies the value.
    Copy,
    /// `f`: shows only the rows whose field is this value, or that have
    /// the field.
    Filter,
    /// `s`: sorts by the field, or by its count.
    Sort,
    /// `d`: shows the field on the rows.
    Show,
    /// `e`: edits a leaf, through a one-field form.
    Edit,
    /// `o`: opens an object or an array as the next level.
    Open,
    /// One the schema declares.
    Schema(Action),
}

/// One action in the panel.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub(crate) key: char,
    pub(crate) label: String,
    pub(crate) does: Does,
    /// A toggle's or a cycle's state on the row when the panel opened.
    state: Option<String>,
}

/// The keys the panel moves with, which no action takes.
const MOVES: [char; 2] = ['j', 'k'];

/// The keys the built in field actions take, and the panel's own moves.
const TAKEN: [char; 8] = ['y', 'f', 's', 'd', 'e', 'o', 'j', 'k'];

/// Why `action` is left out of a panel, if its key is one of `taken`.
/// `on` names what it's on, a row or a field's path.
fn clash(action: &Action, taken: &[char], on: &str) -> Option<String> {
    taken.contains(&action.key).then(|| {
        format!(
            "action {} on {on} has key {}, which is kept for moving",
            action.name, action.key
        )
    })
}

/// An action whose form is open.
#[derive(Clone, Debug, PartialEq)]
struct Asked {
    entry: Entry,
    /// Its fields, each beginning with the row's cell where it says
    /// `from`.
    fields: Vec<FieldSpec>,
}

/// What a key or a click on the panel did.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    /// Nothing: the List may use the key.
    No,
    /// The panel used it and stays.
    Held,
    /// The panel closed.
    Close,
    /// Runs this action, with no form.
    Run(Entry),
}

/// An actions panel open on a List, kept between frames.
pub(crate) struct Actions {
    pub(crate) target: Target,
    title: String,
    entries: Vec<Entry>,
    on: usize,
    /// What it opens beside, on screen.
    at: Rect,
    /// The row's cells, for the fields that begin with one.
    cells: HashMap<String, Value>,
    asked: Option<Asked>,
    /// Whether the form was sent after its row went: kept open, saying so.
    pub(crate) gone: bool,
    /// Counts the forms opened, so each starts fresh.
    forms: u64,
    /// Why schema actions were left out of it, for the List to count.
    pub(crate) skipped: Vec<String>,
}

impl Actions {
    /// Row `key`'s actions, from the schema. None when it has none. It
    /// can be empty, when none is offered on the row or every one was
    /// left out.
    pub(crate) fn row(model: &Model, key: &str, title: String, at: Rect) -> Option<Self> {
        if model.left_out.actions || model.actions.is_empty() {
            return None;
        }
        let row = model.get(key)?;
        let mut entries = Vec::new();
        let mut skipped = Vec::new();
        for action in &model.actions {
            if let Some(why) = clash(action, &MOVES, "the rows") {
                skipped.push(why);
            } else if action.offered(row) {
                entries.push(schema_entry(action, row));
            }
        }
        let target = Target::Row(key.to_owned());
        let mut actions = Self::new(target, title, entries, at, row.cells.clone());
        actions.skipped = skipped;
        Some(actions)
    }

    /// The actions on field `path` of row `row`: the built in ones, then
    /// the schema's for the field.
    pub(crate) fn field(
        model: &Model,
        row: &str,
        path: Vec<String>,
        value: Value,
        title: String,
        at: Rect,
    ) -> Option<Self> {
        let found = model.get(row)?;
        let nested = matches!(value, Value::Object(_) | Value::Array(_));
        // A field's column is its outermost key. Its edit and its schema
        // actions are for that field itself, not for what's inside it.
        let column = path
            .first()
            .and_then(|key| model.column(key))
            .filter(|_| path.len() == 1);
        let built = |key: char, label: &str, does: Does| Entry {
            key,
            label: label.to_owned(),
            does,
            state: None,
        };
        let mut entries = vec![built('y', "Copy", Does::Copy)];
        if nested {
            entries.push(built('f', "Rows that have it", Does::Filter));
            entries.push(built('s', "Sort by its count", Does::Sort));
        } else if !value.is_null() {
            // A null matches no row, so there's nothing to filter by.
            entries.push(built('f', "Rows with this value", Does::Filter));
            entries.push(built('s', "Sort by it", Does::Sort));
        } else {
            entries.push(built('s', "Sort by it", Does::Sort));
        }
        entries.push(built('d', "Show it on the rows", Does::Show));
        if !nested && column.is_some_and(|c| c.editable) {
            entries.push(built('e', "Edit", Does::Edit));
        }
        if opens(&value) {
            entries.push(built('o', "Open", Does::Open));
        }
        let mut skipped = Vec::new();
        let on = path.join(".");
        for action in column.map(|c| c.actions.as_slice()).unwrap_or_default() {
            if let Some(why) = clash(action, &TAKEN, &on) {
                skipped.push(why);
            } else if action.offered(found) {
                entries.push(schema_entry(action, found));
            }
        }
        let target = Target::Field {
            row: row.to_owned(),
            path,
            value,
        };
        let mut actions = Self::new(target, title, entries, at, found.cells.clone());
        actions.skipped = skipped;
        Some(actions)
    }

    fn new(
        target: Target,
        title: String,
        entries: Vec<Entry>,
        at: Rect,
        cells: HashMap<String, Value>,
    ) -> Self {
        Self {
            target,
            title,
            entries,
            on: 0,
            at,
            cells,
            asked: None,
            gone: false,
            forms: 0,
            skipped: Vec::new(),
        }
    }

    /// Whether it has no action to show.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether a form is open, taking the keys.
    pub(crate) fn asking(&self) -> bool {
        self.asked.is_some()
    }

    /// The action whose form was sent, closing the form.
    pub(crate) fn take_asked(&mut self) -> Option<Entry> {
        self.asked.take().map(|asked| asked.entry)
    }

    /// A key while the panel is open: an action's key or Enter runs it,
    /// `j`, `k` and the arrows move, Esc closes.
    pub(crate) fn key(&mut self, key: &KeyEvent) -> Step {
        let none = key.mods.is_empty();
        let plain = none || key.mods == Mods::SHIFT;
        let last = self.entries.len().saturating_sub(1);
        match key.code {
            KeyCode::Esc if none => Step::Close,
            KeyCode::Char('j') | KeyCode::Down if none => {
                self.on = (self.on + 1).min(last);
                Step::Held
            }
            KeyCode::Char('k') | KeyCode::Up if none => {
                self.on = self.on.saturating_sub(1);
                Step::Held
            }
            KeyCode::Enter if none => self.pick(self.on),
            KeyCode::Char(c) if plain => match self.entries.iter().position(|e| e.key == c) {
                Some(at) => self.pick(at),
                None => Step::Held,
            },
            _ => Step::No,
        }
    }

    /// Runs entry `at`: at once, or its form first.
    pub(crate) fn pick(&mut self, at: usize) -> Step {
        let Some(entry) = self.entries.get(at).cloned() else {
            return Step::Held;
        };
        self.on = at;
        let fields = match &entry.does {
            // A toggle or a cycle flips at once.
            Does::Schema(action) if action.state == ActionState::Run => action.fields.clone(),
            Does::Edit => match &self.target {
                Target::Field { value, .. } => vec![edit_field(&self.title, value)],
                Target::Row(_) => Vec::new(),
            },
            _ => Vec::new(),
        };
        if fields.is_empty() {
            return Step::Run(entry);
        }
        let fields = fields
            .into_iter()
            .map(
                |spec| match spec.from.as_ref().and_then(|key| self.cells.get(key)) {
                    Some(cell) => FieldSpec {
                        default: Some(shown(Some(cell))),
                        ..spec
                    },
                    None => spec,
                },
            )
            .collect();
        self.forms = self.forms.wrapping_add(1);
        self.asked = Some(Asked { entry, fields });
        self.gone = false;
        Step::Held
    }

    /// What the panel draws this frame.
    pub(crate) fn shown(&self, area: Rect) -> Shown {
        Shown {
            title: self.title.clone(),
            rows: self
                .entries
                .iter()
                .map(|e| {
                    let right = match &e.state {
                        Some(state) => format!("{}  {state}", e.key),
                        None => e.key.to_string(),
                    };
                    (e.label.clone(), right)
                })
                .collect(),
            lit: self
                .entries
                .iter()
                .map(|e| match e.state.as_deref() {
                    Some("on") => Some(true),
                    Some("off") => Some(false),
                    _ => None,
                })
                .collect(),
            on: self.on,
            at: crate::layer::on_screen(self.at, area),
            form: self.asked.as_ref().map(|asked| AskedForm {
                title: if self.gone {
                    format!("Not sent, {} is gone", self.title)
                } else {
                    format!("{}  {}", asked.entry.label, self.title)
                },
                fields: asked.fields.clone(),
                serial: self.forms,
            }),
        }
    }
}

/// A schema action as a panel entry, with its state on `row`.
fn schema_entry(action: &Action, row: &Row) -> Entry {
    Entry {
        key: action.key,
        label: action.name.clone(),
        does: Does::Schema(action.clone()),
        state: action.state_of(row),
    }
}

/// The one field an edit's form has, `value`, holding what's there now
/// and labelled by the path to it in words.
fn edit_field(label: &str, value: &Value) -> FieldSpec {
    let text = shown(Some(value));
    let kind = match value {
        Value::Number(_) => FieldKind::Number {
            min: None,
            max: None,
        },
        Value::Bool(_) => FieldKind::Bool,
        _ if text.contains('\n') => FieldKind::Text,
        _ => FieldKind::String,
    };
    FieldSpec {
        name: "value".to_owned(),
        label: label.to_owned(),
        kind,
        required: false,
        message: None,
        default: Some(text),
        from: None,
    }
}

/// The text `y` copies: a leaf as shown, an object or an array as JSON.
pub(crate) fn copy_text(value: &Value) -> String {
    match value {
        Value::Object(_) | Value::Array(_) => value.to_string(),
        other => shown(Some(other)),
    }
}

/// A form being filled, as the panel shows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AskedForm {
    title: String,
    fields: Vec<FieldSpec>,
    serial: u64,
}

/// The panel as drawn: its title, each action's label and key, the one
/// the cursor is on, where it opens, and the form open, if any.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    title: String,
    rows: Vec<(String, String)>,
    lit: Vec<Option<bool>>,
    on: usize,
    at: Rect,
    form: Option<AskedForm>,
}

#[derive(Clone, PartialEq)]
struct Props {
    shown: Option<Shown>,
    on_pick: Callback<usize>,
    on_close: Callback<()>,
    on_send: Callback<Value>,
}

/// The actions panel for `shown`, or nothing. A click on an action calls
/// `on_pick` with its place, a click away or a form cancelled calls
/// `on_close`, and a form sent calls `on_send` with its values.
pub(crate) fn actions_panel(
    shown: Option<Shown>,
    on_pick: Callback<usize>,
    on_close: Callback<()>,
    on_send: Callback<Value>,
) -> Element {
    // Closed, it's hidden, so it doesn't sit over the List's rows and
    // take their clicks.
    let closed = shown.is_none();
    element(
        imp::Panel,
        Props {
            shown,
            on_pick,
            on_close,
            on_send,
        },
    )
    .hidden(closed)
}

/// The actions as drawn, one a line under the title, each key at the
/// right.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Lines {
    title: String,
    rows: Vec<(String, String)>,
    /// Rows lit green for on and red for off.
    lit: Vec<Option<bool>>,
    on: usize,
    title_style: Style,
    text: Style,
    key: Style,
    chosen: Style,
    /// On's text and ground, and off's.
    lit_on: (Style, Option<Style>),
    lit_off: (Style, Option<Style>),
}

impl Lines {
    /// `rows` under `title`, the one at `on` chosen, in `skin`'s colours.
    pub(super) fn of(skin: &Skin, title: String, rows: Vec<(String, String)>, on: usize) -> Self {
        Self {
            title,
            rows,
            lit: Vec::new(),
            on,
            title_style: skin.ink(skin.role(Role::Title)).patch(bold()),
            text: skin.text(),
            key: skin.ink(skin.glow()),
            chosen: skin.cursor(),
            lit_on: skin.tone(Tone::Up, false),
            lit_off: (skin.muted(), skin.tone(Tone::Down, false).1),
        }
    }

    /// Lights each row green for on, red for off, by `lit`.
    pub(super) fn lit(mut self, lit: Vec<Option<bool>>) -> Self {
        self.lit = lit;
        self
    }

    /// As a leaf, a click on a row calling `on_pick` with its place,
    /// `start` more than its line under the title.
    pub(super) fn leaf(self, start: usize, on_pick: Callback<usize>) -> Element {
        leaf(self).on_click(move |mouse: &MouseEvent| {
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            // The title takes the first line.
            let line = mouse.y.saturating_sub(mouse.area.y);
            if let Some(at) = line.checked_sub(1) {
                on_pick.call(start + usize::from(at));
            }
            Handled::Yes
        })
    }
}

impl Draw for Lines {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        write_fit(
            c,
            (area.x, area.y),
            &self.title,
            area.width,
            Shrink::End,
            self.title_style,
        );
        for (i, ((label, key), y)) in self.rows.iter().zip(area.y + 1..area.bottom()).enumerate() {
            let line = Rect::new(area.x, y, area.width, 1);
            let lit = self.lit.get(i).copied().flatten();
            let (text, key_style) = if i == self.on {
                c.style(line, self.chosen);
                (self.chosen, self.chosen)
            } else if let Some(on) = lit {
                let (text, ground) = if on { self.lit_on } else { self.lit_off };
                if let Some(ground) = ground {
                    c.style(line, ground);
                }
                (text, text)
            } else {
                (self.text, self.key)
            };
            let kw = width(key).get();
            let kx = line.right().saturating_sub(kw);
            write(c, (kx, y), key, kw, key_style);
            let room = kx.saturating_sub(line.x).saturating_sub(2);
            write_fit(c, (line.x, y), label, room, Shrink::End, text);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let rows = self
            .rows
            .iter()
            .map(|(label, key)| {
                width(label)
                    .get()
                    .saturating_add(width(key).get())
                    .saturating_add(4)
            })
            .max()
            .unwrap_or(0);
        let lines = u16::try_from(self.rows.len()).unwrap_or(u16::MAX);
        limits.clamp(Size {
            width: rows.max(width(&self.title).get()),
            height: lines.saturating_add(1),
        })
    }
}

/// What a form's fields hold while it's filled, each kind in its own
/// list, by the field's place.
#[derive(Clone, Debug, Default, PartialEq)]
struct Answers {
    text: Vec<String>,
    on: Vec<bool>,
    at: Vec<f64>,
    pick: Vec<usize>,
    picks: Vec<Vec<usize>>,
}

impl Answers {
    /// Each field's value to begin with, from its `default`.
    fn of(fields: &[FieldSpec], zone: i3tui_theme::Zone) -> Self {
        let mut answers = Self::default();
        for spec in fields {
            let default = spec.default.clone().unwrap_or_default();
            let place = |options: &[String]| options.iter().position(|o| *o == default);
            answers.on.push(default == "true");
            answers.at.push(match spec.kind {
                // What it shows is what it sends: held to its range.
                FieldKind::Slider { min, max, .. } => default
                    .parse::<Finite>()
                    .unwrap_or(min)
                    .clamp_to(min, max)
                    .get(),
                _ => 0.0,
            });
            answers.pick.push(match &spec.kind {
                FieldKind::Choice(options) | FieldKind::Radio(options) => {
                    place(options).unwrap_or(0)
                }
                _ => 0,
            });
            answers.picks.push(match &spec.kind {
                FieldKind::Checks(options) => {
                    // A list of options as JSON, or one option.
                    let named = serde_json::from_str::<Vec<String>>(&default)
                        .unwrap_or_else(|_| vec![default.clone()]);
                    named
                        .iter()
                        .filter_map(|n| options.iter().position(|o| o == n))
                        .collect()
                }
                _ => Vec::new(),
            });
            answers.text.push(match spec.kind {
                FieldKind::Date { first, last } => {
                    let day = read_day(&default).unwrap_or_else(|| zone.today());
                    let day = first.and_then(day_of).map_or(day, |first| day.max(first));
                    let day = last.and_then(day_of).map_or(day, |last| day.min(last));
                    day.format("%Y-%m-%d").to_string()
                }
                _ => default,
            });
        }
        answers
    }

    /// The values sent, by each field's name.
    fn values(&self, fields: &[FieldSpec]) -> Value {
        let mut out = Map::new();
        for (i, spec) in fields.iter().enumerate() {
            let text = self.text.get(i).cloned().unwrap_or_default();
            let pick = self.pick.get(i).copied().unwrap_or(0);
            let value = match &spec.kind {
                FieldKind::String
                | FieldKind::Text
                | FieldKind::Password { .. }
                | FieldKind::Date { .. } => json!(text),
                FieldKind::Number { .. } => number_value(&text),
                FieldKind::Choice(options) | FieldKind::Radio(options) => {
                    options.get(pick).map_or(Value::Null, |o| json!(o))
                }
                FieldKind::Bool => json!(self.on.get(i).copied().unwrap_or(false)),
                FieldKind::Slider { .. } => json!(self.at.get(i).copied().unwrap_or(0.0)),
                FieldKind::Checks(options) => {
                    let chosen = self.picks.get(i).map(Vec::as_slice).unwrap_or_default();
                    json!(
                        chosen
                            .iter()
                            .filter_map(|n| options.get(*n))
                            .collect::<Vec<_>>()
                    )
                }
            };
            out.insert(spec.name.clone(), value);
        }
        Value::Object(out)
    }
}

/// A number typed: a whole one as an integer, else a finite float, else
/// null.
fn number_value(text: &str) -> Value {
    let text = text.trim();
    if let Ok(n) = text.parse::<i64>() {
        return json!(n);
    }
    text.parse::<Finite>().map_or(Value::Null, |n| json!(n))
}

/// A day as `2026-12-13`.
fn read_day(text: &str) -> Option<Date> {
    Date::parse_from_str(text.trim(), "%Y-%m-%d").ok()
}

/// The day `days` after 1970-01-01.
fn day_of(days: i64) -> Option<Date> {
    Date::from_ymd_opt(1970, 1, 1)?.checked_add_signed(chrono::TimeDelta::try_days(days)?)
}

/// Field `i` of one of the answers' lists, for a control's `bind`.
fn slot<V: Clone + Default + 'static>(
    form: &FormState<Answers>,
    list: fn(&mut Answers) -> &mut Vec<V>,
    i: usize,
) -> Field<V> {
    form.field(move |answers| {
        let all = list(answers);
        if all.len() <= i {
            all.resize_with(i + 1, V::default);
        }
        &mut all[i]
    })
}

/// `form` with the control for field `i`, `spec`, added.
fn add_field(
    form: Form<Answers>,
    state: &FormState<Answers>,
    i: usize,
    spec: &FieldSpec,
    zone: i3tui_theme::Zone,
) -> Form<Answers> {
    let label = spec.label.clone();
    let message = spec.message.clone();
    let text = slot(state, |a| &mut a.text, i);
    match &spec.kind {
        FieldKind::String => form.field(label, Input::bind(text).required(spec.required)),
        FieldKind::Password { least } => {
            let least = *least;
            let input = Input::bind(text)
                .kind(InputKind::Password)
                .required(spec.required)
                .validate(move |typed| {
                    // not drawn: a passphrase's length
                    if typed.chars().count() >= least {
                        Ok(())
                    } else {
                        Err(message
                            .clone()
                            .unwrap_or_else(|| format!("Use at least {least} characters.")))
                    }
                });
            form.field(label, input)
        }
        FieldKind::Text => {
            let begin = text.get();
            form.field(label, Textarea::new(begin).on_change(move |t| text.set(t)))
        }
        FieldKind::Number { min, max } => {
            let (min, max) = (min.unwrap_or(Finite::MIN), max.unwrap_or(Finite::MAX));
            let input = Input::bind(text)
                .kind(InputKind::Number)
                .required(spec.required)
                .validate(move |typed| {
                    let typed = typed.trim();
                    // `nan` and `inf` read as floats but aren't numbers.
                    match typed.parse::<Finite>() {
                        _ if typed.is_empty() => Ok(()),
                        Ok(n) if n >= min && n <= max => Ok(()),
                        _ => Err(message
                            .clone()
                            .unwrap_or_else(|| "Use a number in range.".into())),
                    }
                });
            form.field(label, input)
        }
        FieldKind::Choice(options) => form.field(
            label,
            Select::bind(slot(state, |a| &mut a.pick, i), options.clone()),
        ),
        FieldKind::Radio(options) => {
            let radio = Radio::bind(
                slot(state, |a| &mut a.pick, i),
                options.iter().map(String::as_str),
            );
            form.field(label, radio)
        }
        FieldKind::Bool => form.field_bare(Check::bind(slot(state, |a| &mut a.on, i), &label)),
        FieldKind::Slider { min, max, step } => {
            let mut range = Range::bind(slot(state, |a| &mut a.at, i), min.get()..=max.get());
            if *step > Finite::ZERO {
                range = range.step(step.get());
            }
            form.field(label, range)
        }
        FieldKind::Checks(options) => {
            let picks = slot(state, |a| &mut a.picks, i);
            let select = Select::new(options.clone())
                .multi(true)
                .chosen(picks.get())
                .on_choose(move |chosen| picks.set(chosen));
            form.field(label, select)
        }
        FieldKind::Date { first, last } => {
            let begin = read_day(&text.get()).unwrap_or_else(|| zone.today());
            let mut picker = DatePicker::new(begin)
                .on_change(move |day: Date| text.set(day.format("%Y-%m-%d").to_string()));
            if let Some(day) = first.and_then(day_of) {
                picker = picker.min(day);
            }
            if let Some(day) = last.and_then(day_of) {
                picker = picker.max(day);
            }
            form.field(label, picker)
        }
    }
}

#[derive(Clone, PartialEq)]
struct FormProps {
    form: AskedForm,
    on_close: Callback<()>,
    on_send: Callback<Value>,
}

mod imp {
    use super::{
        Answers, Component, Cx, Element, FormProps, Lines, Props, Skin, add_field, element,
    };
    use crate::base::fire;
    use crate::dialog::Dialog;
    use crate::form::{Form, UseForm};
    use crate::layer::{Anchor, Floating, Place, Placement, Want, Z, panel, use_layer};

    /// The widest the panel grows.
    const WIDEST: u16 = 48;

    pub(super) struct Panel;

    impl Component for Panel {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let layer = use_layer(cx);
            let Some(shown) = &p.shown else {
                return layer.hide();
            };
            if let Some(form) = &shown.form {
                let props = FormProps {
                    form: form.clone(),
                    on_close: p.on_close.clone(),
                    on_send: p.on_send.clone(),
                };
                // A fresh key each time, so a form's values start over.
                return element(AskForm, props).key(form.serial);
            }
            let lines = Lines::of(&skin, shown.title.clone(), shown.rows.clone(), shown.on)
                .lit(shown.lit.clone());
            let content = lines.leaf(0, p.on_pick.clone());
            let place = Place {
                anchor: Anchor::Beside(shown.at, Placement::Below),
                width: Want::Measure(WIDEST),
                height: Want::Measure(u16::MAX),
            };
            let mut floating = Floating::new(panel(&skin, skin.glow(), content), place);
            floating.backdrop = true;
            floating.dim = false;
            floating.on_backdrop = Some(p.on_close.clone());
            layer.show(Z::Panel, floating)
        }
    }

    /// An action's form in a modal. `Ctrl+s` or its button sends it.
    struct AskForm;

    impl Component for AskForm {
        type Props = FormProps;

        fn render(&self, cx: &mut Cx, p: &FormProps) -> Element {
            let fields = p.form.fields.clone();
            let zone = i3tui_theme::use_zone(cx);
            let state = cx.use_form(Answers::of(&fields, zone));
            let (send, close) = (p.on_send.clone(), p.on_close.clone());
            let named = fields.clone();
            let mut form = Form::new(&state)
                .submit("Send")
                .cancel("Cancel")
                .on_submit(move |answers: Answers| send.call(answers.values(&named)))
                .on_cancel(move || fire(Some(&close), ()));
            for (i, spec) in fields.iter().enumerate() {
                form = add_field(form, &state, i, spec, zone);
            }
            Dialog::<()>::new("")
                .title(p.form.title.clone())
                .open(true)
                .child(form)
                .into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_outside_its_range_is_sent_as_it_shows() {
        let field = |kind, default: &str| FieldSpec {
            name: "f".to_owned(),
            label: "F".to_owned(),
            kind,
            required: false,
            message: None,
            default: Some(default.to_owned()),
            from: None,
        };
        let finite = |n: &str| n.parse::<Finite>().unwrap_or(Finite::ZERO);
        let slider = FieldKind::Slider {
            min: finite("0"),
            max: finite("10"),
            step: finite("1"),
        };
        // 2030-01-01 and the end of that February.
        let days = FieldKind::Date {
            first: Some(21_915),
            last: Some(21_973),
        };
        let fields = [
            field(slider, "50"),
            field(days.clone(), ""),
            field(days.clone(), "2031-05-05"),
            field(days, "2030-02-03"),
        ];
        let answers = Answers::of(&fields, i3tui_theme::Zone::default());
        assert_eq!(answers.at[0], 10.0);
        assert_eq!(
            answers.text[1..],
            ["2030-01-01", "2030-02-28", "2030-02-03"]
        );
    }
}
