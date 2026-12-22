//! The drawer: Ctrl+O slides it over the list. It has a search line of
//! its own, matched as the list is, and tabs that Tab goes through:
//! programs, i3tui's programs, snippets and history (see [`crate::tabs`]).
//! Enter ends the menu with the row picked; Esc slides it away.

use std::path::PathBuf;
use std::rc::Rc;

use i3tui_kernel::{
    Callback, Canvas, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, Ref, State, component,
    leaf,
};
use i3tui_runtime::{Program, Runtime};
use i3tui_text::Editor;
use i3tui_theme::use_theme;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::history::Record;
use crate::matching::{Found, find};
use crate::menu::{Action, Answer, Line, Looks, Outcome, Setup, Typed, action, press, scrolled};

/// What picking a row in the drawer does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Prints this on stdout, as a dmenu pick is.
    Print(String),
    /// Starts this program, apart from the menu.
    Launch(Program),
    /// Opens a directory app through the FDC3 agent on `socket`, or
    /// starts `start` when no agent answers.
    Open {
        /// The app's name in the directory.
        app: String,
        /// Its command, for when no agent runs.
        start: Option<Program>,
        /// The agent's socket.
        socket: Option<PathBuf>,
    },
    /// Raises `intent` at `app` through the agent, the context made
    /// from `with` for `kind`.
    Raise {
        /// The app that takes it.
        app: String,
        /// The intent.
        intent: String,
        /// The context type it takes, empty for any.
        kind: String,
        /// What was typed after the `:`.
        with: String,
        /// The agent's socket.
        socket: Option<PathBuf>,
    },
    /// Prints a user channel's id, or broadcasts on it the context made
    /// from `with` when there's any.
    Channel {
        /// The channel's id.
        id: String,
        /// What was typed after the `:`.
        with: String,
        /// The agent's socket.
        socket: Option<PathBuf>,
    },
}

impl Act {
    /// This, given what was typed after the search line's `:`.
    #[must_use]
    pub fn given(self, text: &str) -> Self {
        match self {
            Self::Raise {
                app,
                intent,
                kind,
                socket,
                ..
            } => Self::Raise {
                app,
                intent,
                kind,
                with: text.to_owned(),
                socket,
            },
            Self::Channel { id, socket, .. } => Self::Channel {
                id,
                with: text.to_owned(),
                socket,
            },
            other => other,
        }
    }
}

/// A row of the drawer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What it's called.
    pub label: String,
    /// Muted beside it: a comment, a folder, a snippet's first line.
    pub detail: String,
    /// What picking it does.
    pub act: Act,
    /// What the history keeps of it, when anything.
    pub record: Option<Record>,
}

impl Entry {
    /// The text the search matches: the label, and the detail after two
    /// spaces when there's one, as the row draws them.
    #[must_use]
    pub fn search(&self) -> String {
        if self.detail.is_empty() {
            self.label.clone()
        } else {
            format!("{}  {}", self.label, self.detail)
        }
    }
}

/// A tab of the drawer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    /// Its name, on the tabs' line.
    pub name: String,
    /// Its rows, in order.
    pub entries: Vec<Entry>,
    /// Muted in place of the rows when there are none: how to get some.
    pub empty: String,
    /// Each row's [`Entry::search`].
    search: Vec<String>,
    /// The search stops at a `:`, what's after it given to the pick.
    colon: bool,
}

impl Tab {
    /// The tab `name` with these rows, `empty` shown when there are none.
    #[must_use]
    pub fn new(name: &str, entries: Vec<Entry>, empty: &str) -> Self {
        let search = entries.iter().map(Entry::search).collect();
        Self {
            name: name.to_owned(),
            entries,
            empty: empty.to_owned(),
            search,
            colon: false,
        }
    }

    /// The search stops at a `:`, and what's typed after it is given to
    /// the row picked: an intent's context, what goes on a channel.
    #[must_use]
    pub const fn colon(mut self) -> Self {
        self.colon = true;
        self
    }

    /// `text` as this tab searches it, and what's given to a pick.
    pub(crate) fn split<'a>(&self, text: &'a str) -> (&'a str, &'a str) {
        match text.split_once(':') {
            Some((search, given)) if self.colon => (search.trim(), given.trim()),
            _ => (text, ""),
        }
    }
}

/// The drawer's inside, for a [`i3tui_components::Drawer`]: it takes the
/// focus while `open`, leaves its answer in `answer` as the menu ends,
/// and calls `close` on Ctrl+G or Ctrl+O. Esc it leaves to the drawer.
pub(crate) fn panel(
    setup: Rc<Setup>,
    answer: Answer,
    open: bool,
    close: impl Fn() + 'static,
) -> Element {
    component(
        inside,
        Props {
            setup,
            answer,
            open,
            close: Callback::new(move |()| close()),
        },
    )
}

#[derive(Clone)]
struct Props {
    setup: Rc<Setup>,
    answer: Answer,
    open: bool,
    close: Callback<()>,
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.setup, &other.setup)
            && self.answer.same(&other.answer)
            && self.open == other.open
            && self.close == other.close
    }
}

fn inside(cx: &mut Cx, p: &Props) -> Element {
    let theme = use_theme(cx);
    let plain = i3tui_components::use_look(cx).plain;
    let runtime = cx.use_context::<Runtime>();
    let focus = cx.use_focus();
    let holds = cx.use_focus_holds();
    // The drawer asks for the focus as it opens; it's this that types.
    cx.use_effect((p.open, holds), move |(open, holds): &(bool, bool)| {
        if *open && !*holds {
            focus.request();
        }
    });
    let area = cx.use_area();
    let query = cx.use_ref(|| Editor::line(""));
    let edits = cx.use_state(|| 0u64);
    let tab = cx.use_state(|| 0usize);
    let cursor = cx.use_state(|| 0usize);
    let top = cx.use_ref(|| 0usize);

    let setup = Rc::clone(&p.setup);
    let at = tab.get().min(setup.drawer.len().saturating_sub(1));
    let (typed, before, after) = crate::menu::split(&query.borrow());
    let (text, given) = setup
        .drawer
        .get(at)
        .map_or((typed.as_str(), ""), |t| t.split(&typed));
    let (text, given) = (text.to_owned(), given.to_owned());
    let found = {
        let setup = Rc::clone(&setup);
        cx.use_memo((at, text.clone()), move || {
            let search = setup.drawer.get(at).map_or(&[][..], |t| &t.search[..]);
            Rc::new(find(&text, search, setup.insensitive))
        })
    };
    let room = usize::from(area.height.saturating_sub(2));
    let on = cursor.get().min(found.len().saturating_sub(1));
    let first = scrolled(*top.borrow(), on, room, found.len());
    *top.borrow_mut() = first;

    let looks = Looks::of(&theme, plain);
    let shown = setup.drawer.get(at);
    let entries = shown.map_or(&[][..], |t| &t.entries[..]);
    let rows = found
        .iter()
        .enumerate()
        .skip(first)
        .take(room)
        .filter_map(|(i, f)| {
            let entry = entries.get(f.index)?;
            Some(Line::new(
                &entry.label,
                &entry.detail,
                f.hits.clone(),
                i == on,
            ))
        })
        .collect();
    let tabs = setup
        .drawer
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let style = if i == at { looks.cursor } else { looks.muted };
            (format!(" {} ", t.name), style)
        })
        .collect();
    let view = View {
        typed: Typed {
            prompt: "search:".to_owned(),
            before,
            after,
            right: vec![(format!("{}/{}", found.len(), entries.len()), looks.muted)],
        },
        tabs,
        rows,
        empty: shown
            .filter(|t| t.entries.is_empty())
            .map(|t| t.empty.clone())
            .unwrap_or_default(),
        looks,
    };
    let keys = Keys {
        setup,
        answer: p.answer.clone(),
        runtime,
        close: p.close.clone(),
        query,
        edits,
        tab,
        cursor,
        found,
        given,
        page: room,
    };
    let pasted = keys.clone();
    leaf(view)
        .focusable(true)
        .on_key(move |key| keys.key(key))
        .on_paste(move |text| pasted.paste(text))
}

/// The drawer's state, as each key changes it.
#[derive(Clone)]
struct Keys {
    setup: Rc<Setup>,
    answer: Answer,
    runtime: Option<Runtime>,
    close: Callback<()>,
    query: Ref<Editor>,
    edits: State<u64>,
    tab: State<usize>,
    cursor: State<usize>,
    /// What matches now, in the tab it's on.
    found: Rc<Vec<Found>>,
    /// What's typed after the `:`, in a tab that takes it.
    given: String,
    /// The rows a page is.
    page: usize,
}

impl Keys {
    fn key(&self, key: &KeyEvent) -> Handled {
        let tabs = self.setup.drawer.len().max(1);
        let last = self.found.len().saturating_sub(1);
        let on = self.cursor.get().min(last);
        let times = usize::from(key.repeat.max(1));
        let page = self.page.max(1);
        match action(key, true) {
            Action::Pick | Action::Typed => self.pick(on),
            // Esc is the drawer's: it slides it away.
            Action::Cancel if key.code == KeyCode::Esc => return Handled::No,
            Action::Cancel if key.code == KeyCode::Char('c') => self.end(Outcome::Cancelled),
            Action::Cancel | Action::Drawer => self.close.call(()),
            Action::Down => self.cursor.set(on.saturating_add(times).min(last)),
            Action::Up => self.cursor.set(on.saturating_sub(times)),
            Action::PageDown => self.cursor.set(on.saturating_add(page).min(last)),
            Action::PageUp => self.cursor.set(on.saturating_sub(page)),
            Action::First => self.cursor.set(0),
            Action::Last => self.cursor.set(last),
            Action::NextMode => self.turn(1, tabs),
            Action::PrevMode => self.turn(tabs - 1, tabs),
            Action::Complete => {}
            Action::Edit => {
                if let Some(press) = press(key) {
                    let took = self.query.borrow_mut().press(press);
                    if took {
                        self.edited();
                    }
                }
            }
        }
        Handled::Yes
    }

    fn turn(&self, step: usize, tabs: usize) {
        self.tab.set((self.tab.get() + step) % tabs);
        self.cursor.set(0);
    }

    fn paste(&self, text: &str) -> Handled {
        self.query.borrow_mut().insert(&crate::menu::flat(text));
        self.edited();
        Handled::Yes
    }

    fn edited(&self) {
        self.cursor.set(0);
        self.edits.update(|n| *n = n.wrapping_add(1));
    }

    fn pick(&self, on: usize) {
        let entry = self.found.get(on).and_then(|found| {
            let tab = self.setup.drawer.get(self.tab.get())?;
            tab.entries.get(found.index).cloned()
        });
        if let Some(mut entry) = entry {
            entry.act = entry.act.given(&self.given);
            self.end(Outcome::Drawer(entry));
        }
    }

    fn end(&self, outcome: Outcome) {
        self.answer.set(outcome);
        if let Some(runtime) = &self.runtime {
            runtime.quit_anyway();
        }
    }
}

/// Everything the drawer draws, in one leaf.
#[derive(Debug, Clone, PartialEq)]
struct View {
    typed: Typed,
    /// The tabs' names, the one it's on lit.
    tabs: Vec<(String, Style)>,
    rows: Vec<Line>,
    /// In place of the rows when the tab has none.
    empty: String,
    looks: Looks,
}

impl Draw for View {
    fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        self.typed.draw(c, area, self.looks);
        if area.height < 2 {
            return;
        }
        let y = area.y + 1;
        let mut x = area.x + 1;
        for (name, style) in &self.tabs {
            if x >= area.right() {
                break;
            }
            let cut = i3tui_text::cells::CellStr::new(name).cut(area.right() - x);
            x += u16::from(c.text((x, y), &cut, *style));
        }
        let below = area.y + 2..area.bottom();
        if self.rows.is_empty() && !self.empty.is_empty() && !below.is_empty() {
            let at = Rect::new(area.x, area.y + 2, area.width, 1);
            Line::new(&self.empty, "", Vec::new(), false).draw(c, at, self.looks.muted());
            return;
        }
        for (y, line) in below.zip(&self.rows) {
            line.draw(c, Rect::new(area.x, y, area.width, 1), self.looks);
        }
    }
}
