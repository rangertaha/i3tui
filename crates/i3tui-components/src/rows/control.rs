//! Commands from code to a List or a `StreamTable`: what a person would
//! do with keys, said by name, for a host that drives the table (a pane's
//! `:` commands, a saved view put back). See [`TableControl`].

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use i3tui_kernel::StreamSender;
use serde_json::{Value, json};

use super::engine::{Ctl, Filter, Host};
use super::out::ListEvent;
use crate::list::Dir;

/// A program feeding a table, on the menu's Sources tab.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Input {
    pub(crate) name: String,
    pub(crate) detail: String,
    /// Marked `●`: it runs where the person can see it.
    pub(crate) live: bool,
}

#[derive(Default)]
struct Inner {
    /// The table's end, once it has rendered.
    sender: Option<StreamSender<Value>>,
    /// Sent before it rendered, or while it couldn't take them.
    waiting: Vec<Value>,
}

/// Drives a table from code, from any thread. Give a clone to
/// `.control(c)` and send it commands, each a JSON object:
///
/// - `{"sort": "price"}`: the next sort by that column, down, up, then off
/// - `{"hide": "price"}`: hides the column, or shows it again
/// - `{"menu": "columns"}`: opens the menu on that tab (`columns`, `sort`,
///   `view`, `sources`)
/// - `{"go": context}`: the cursor to the row with that FDC3 context
/// - `{"between": {"field", "from", "to"}}`: only the rows whose field is
///   from one to the other, both in: times as times, numbers as numbers.
///   `{"between": null}` shows them all again
/// - `{"view": {"order", "hidden", "sort"}}`: a view put back, as the
///   `columns` and `sort` events gave it
/// - `{"notes": [["Feed", "imux stream -p 3 feed"], ...]}`: lines above the
///   facts on the menu's Sources tab
/// - `{"inputs": [{"name", "detail", "live"}, ...]}`: the programs feeding
///   it, listed on the Sources tab. `Enter` on one sends a `source` event
///   with its place as `value`, and `e` the same with `state` `edit`
///
/// A column the table doesn't have is passed over.
#[derive(Clone, Default)]
pub struct TableControl(Arc<Mutex<Inner>>);

impl TableControl {
    /// A control not yet given to a table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends `command`. It never blocks: one sent before the table first
    /// renders waits for it.
    pub fn send(&self, command: Value) {
        let mut inner = self.lock();
        let refused = match &inner.sender {
            Some(sender) => sender.send(command).err(),
            None => Some(command),
        };
        inner.waiting.extend(refused);
    }

    /// The table's end, given once, and what waited for it.
    pub(crate) fn connect(&self, sender: StreamSender<Value>) -> Vec<Value> {
        let mut inner = self.lock();
        if inner.sender.is_none() {
            inner.sender = Some(sender);
        }
        std::mem::take(&mut inner.waiting)
    }
}

impl PartialEq for TableControl {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for TableControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TableControl")
    }
}

impl<H: Host> Ctl<H> {
    /// Does `command`, a [`TableControl`]'s.
    pub(crate) fn command(&self, command: &Value) {
        if let Some(key) = command["sort"].as_str() {
            self.sort_step(key);
        }
        if let Some(key) = command["hide"].as_str() {
            self.hide(key);
        }
        if command["view"].is_object() {
            self.put_view(&command["view"]);
        }
        if let Some(tab) = command["menu"].as_str() {
            self.menu_on(tab);
        }
        if let Some(notes) = command["notes"].as_array() {
            self.kept.borrow_mut().notes = notes
                .iter()
                .map(|note| {
                    let part = |n: usize| note[n].as_str().unwrap_or_default().to_owned();
                    match note.as_str() {
                        Some(text) => (text.to_owned(), String::new()),
                        None => (part(0), part(1)),
                    }
                })
                .collect();
            self.redraw();
        }
        if let Some(inputs) = command["inputs"].as_array() {
            self.kept.borrow_mut().inputs = inputs
                .iter()
                .map(|input| Input {
                    name: input["name"].as_str().unwrap_or_default().to_owned(),
                    detail: input["detail"].as_str().unwrap_or_default().to_owned(),
                    live: input["live"].as_bool() == Some(true),
                })
                .collect();
            self.redraw();
        }
        if let Some(between) = command.get("between") {
            self.between(between);
        }
        let go = &command["go"];
        if !go.is_null() {
            self.kept.borrow_mut().follow = Some(go.clone());
            self.redraw();
        }
    }

    /// Keeps the rows `between` takes in, or with null, all of them.
    fn between(&self, between: &Value) {
        let field = between["field"].as_str().filter(|f| !f.is_empty());
        let (from, to) = (&between["from"], &between["to"]);
        let mut kept = self.kept.borrow_mut();
        kept.filter = match field {
            Some(field) if !from.is_null() && !to.is_null() => Some(Filter {
                path: field.split('.').map(str::to_owned).collect(),
                value: None,
                any_of: Vec::new(),
                between: Some((from.clone(), to.clone())),
            }),
            _ => None,
        };
        kept.win.fall_back(0);
        drop(kept);
        self.redraw();
    }

    fn has_column(&self, key: &str) -> bool {
        self.fed.borrow().model.column(key).is_some()
    }

    /// Down, up, then off.
    fn sort_step(&self, key: &str) {
        if !self.has_column(key) {
            return;
        }
        let next = {
            let mut kept = self.kept.borrow_mut();
            let on = kept
                .sort
                .as_ref()
                .filter(|(path, _)| path.len() == 1 && path[0] == key)
                .map(|(_, dir)| *dir);
            kept.sort = match on {
                None => Some((vec![key.to_owned()], Dir::Desc)),
                Some(Dir::Desc) => Some((vec![key.to_owned()], Dir::Asc)),
                Some(Dir::Asc) => None,
            };
            kept.sort.clone()
        };
        self.sorted(next);
    }

    fn hide(&self, key: &str) {
        if !self.has_column(key) {
            return;
        }
        let event = {
            let mut fed = self.fed.borrow_mut();
            fed.model.toggle_hidden(key);
            columns_event(&fed.model)
        };
        self.emit(event);
        self.redraw();
    }

    fn put_view(&self, view: &Value) {
        let sort = view["sort"]["column"].as_str().map(|column| {
            let dir = if view["sort"]["up"].as_bool() == Some(true) {
                Dir::Asc
            } else {
                Dir::Desc
            };
            (vec![column.to_owned()], dir)
        });
        self.fed.borrow_mut().model.set_view(view);
        self.kept.borrow_mut().sort = sort;
        self.redraw();
    }

    fn menu_on(&self, name: &str) {
        let Some(tab) = H::TABS
            .iter()
            .copied()
            .find(|tab| tab.label().eq_ignore_ascii_case(name))
        else {
            return;
        };
        if self.kept.borrow().menu.is_none() {
            self.open_menu();
        }
        if let Some(menu) = self.kept.borrow_mut().menu.as_mut() {
            menu.show_tab(tab);
        }
        self.redraw();
    }
}

/// The `columns` event: their order, and those hidden.
pub(crate) fn columns_event(model: &i3tui_rows::Model) -> ListEvent {
    let hidden: Vec<&String> = model
        .order()
        .iter()
        .filter(|k| model.is_hidden(k))
        .collect();
    ListEvent {
        event: "columns".to_owned(),
        values: Some(json!({ "order": model.order(), "hidden": hidden })),
        ..ListEvent::default()
    }
}
