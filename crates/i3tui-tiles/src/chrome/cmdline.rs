//! The command line, as nvim has it.
//!
//! It is on the focused pane's status line (`statusline.rs`), else the
//! tiling's last row, shown only while in use (`render.rs`).
//! `:` types a command there, with completions in a menu above it, as
//! narrow as nvim's: the picker's entries by name, those beginning with
//! what is typed first, and what the focused pane completes the line to.
//! With nothing typed they are ordered by what usually follows the last
//! command, the likeliest first, each with its probability; Enter runs
//! one only once moved onto, else it closes the line. Text that is
//! a whole command (`workspace 3`) is offered first, whether or not the
//! menu lists it. Tab and Shift+Tab, and Down and Up once something is
//! typed, put the next completion (the one before) in the line; on an
//! empty line Up and Down step through the lines run before, until Tab
//! completes the line recalled.
//!
//! A pane with an input box of its own (an iterm) has it on its last
//! row instead ([`CmdLine::in_pane`]): the same line, drawn where the
//! typing is.

use super::Canvas;
use ratatui::layout::{Position, Rect};

use super::hosted::{Hosted, Outbox};
use super::picker::{Does, Item, items};
use super::typed::{Choice, Typed};
use super::{Flow, Overlay, fuzzy, typing_nav};
use crate::app::App;
use crate::command::PickerTab;
use crate::keys::{Chord, Key};
use crate::layout::Screen;
use crate::manager::{Manager, Spot};
use crate::text::cells;
use crate::theme::Theme;
use i3tui_components::{Border, List, ListItem};
use i3tui_kernel::{Children, Cx, Element, Layout, Limits, Size, Stack, component};
use i3tui_theme::{Role, use_theme};
use ratatui::style::Style;

/// The command line while a command is typed.
#[derive(Default)]
pub(crate) struct CmdLine {
    /// The line, its step through the history and its completion.
    text: Typed,
    /// Its menu and line, as components, and where the menu is.
    hosted: Option<Hosted<CmdView, usize>>,
    menu: Rect,
    /// The pane whose last row it is on, when a pane asked for it there
    /// ([`crate::Outcome::CommandLine`]); else the status line.
    pane: Option<crate::tree::PaneId>,
}

impl CmdLine {
    /// How many completions the menu shows.
    const ROWS: usize = 12;
    /// How wide the menu is at least.
    const NARROWEST: u16 = 24;

    /// The line with `typed` typed already, and a space after it.
    pub(crate) fn typed(typed: &str) -> Self {
        if typed.is_empty() {
            return Self::default();
        }
        // One space after it, to go on typing: never a second.
        Self {
            text: Typed::of(&format!("{} ", typed.trim_end())),
            ..Self::default()
        }
    }

    /// The line on pane `pane`'s last row, `typed` typed already, as it
    /// is (no space added): a pane's input box handing its `:` over.
    pub(crate) fn in_pane(pane: crate::tree::PaneId, typed: &str) -> Self {
        Self {
            text: Typed::of(typed),
            pane: Some(pane),
            ..Self::default()
        }
    }

    /// The menu's row lit: the completion in the line, else the first.
    /// Found by its completion in `matches` as they are now, so rows
    /// that came or went above it never move it to another.
    fn lit(&self, matches: &[(Item, Vec<usize>, f64)]) -> usize {
        self.text.completed_row(&completions(matches)).unwrap_or(0)
    }

    /// The completions for what is typed: the entry, the characters of
    /// its name that matched, and how likely it is to follow the last
    /// command.
    fn matches<A: App>(&self, manager: &Manager<A>) -> Vec<(Item, Vec<usize>, f64)> {
        let typed = self.text.base().text();
        let query = typed.trim();
        let next = manager.model().commands.next();
        // By the command an entry runs, which is how the chain names it.
        let likely = |item: &Item| match &item.does {
            Does::Run(command) => {
                let name = command.to_string();
                next.iter()
                    .find(|(followed, _)| *followed == name)
                    .map_or(0.0, |(_, p)| *p)
            }
            Does::Focus(_) => 0.0,
        };
        let mut offered: Vec<Item> = items(manager)
            .into_iter()
            .filter(|item| item.tab != PickerTab::Open || !query.is_empty())
            .collect();
        if !query.is_empty() {
            offered.extend(settings(manager, typed.trim_start()));
        }
        let mut found: Vec<(Item, Vec<usize>, f64)> =
            fuzzy::filter(query, offered, |item| &item.label)
                .into_iter()
                .map(|(item, matched)| {
                    let p = likely(&item);
                    (item, matched.hits, p)
                })
                .collect();
        if query.is_empty() {
            found.sort_by(|a, b| b.2.total_cmp(&a.2));
        } else {
            // What begins with what is typed first, then what has a word
            // beginning so, then the rest as they matched.
            let lower = query.to_lowercase();
            let rank = |item: &Item| {
                let label = item.label.to_lowercase();
                if label.starts_with(&lower) {
                    0
                } else if label
                    .split_whitespace()
                    .any(|word| word.starts_with(&lower))
                {
                    1
                } else {
                    2
                }
            };
            found.sort_by_key(|(item, _, _)| rank(item));
            // The focused pane's own completions of the line (a
            // command's arguments).
            let own = manager
                .tree()
                .focused()
                .map(|pane| manager.pane_complete(pane, typed))
                .unwrap_or_default();
            for line in own.into_iter().rev() {
                // One the entries offer already (a command's name, as its
                // entry completes it: `zap ` for one taking more).
                if found
                    .iter()
                    .any(|(item, _, _)| completion(item).trim_end() == line.trim_end())
                {
                    continue;
                }
                let item = Item {
                    tab: PickerTab::Commands,
                    label: line.clone(),
                    note: "this pane".to_owned(),
                    does: crate::chrome::picker::Does::Run(crate::command::Command::CommandLine(
                        line.clone(),
                    )),
                    completes: Some(line),
                };
                found.insert(0, (item, Vec::new(), 0.0));
            }
        }
        if !query.is_empty()
            && let Ok(command) = manager.resolve(query)
            && !found
                .iter()
                .any(|(item, _, _)| item.does == Does::Run(command.clone()))
        {
            let whole = Item {
                tab: PickerTab::Commands,
                label: command.to_string(),
                note: String::new(),
                does: Does::Run(command),
                completes: None,
            };
            found.insert(0, (whole, Vec::new(), 0.0));
        }
        // The host's completions of its commands' arguments (`trigger
        // deploy env=`), first of all, before the line as it is.
        if !query.is_empty() {
            for item in host_completions(manager, typed).into_iter().rev() {
                found.insert(0, (item, Vec::new(), 0.0));
            }
        }
        // One row a name: the launcher's `chat` and the host's are one
        // to whoever types it.
        let mut seen = std::collections::HashSet::new();
        found.retain(|(item, _, _)| seen.insert(item.label.clone()));
        found.truncate(Self::ROWS);
        found
    }
}

/// The host's completions of `line` (its commands' arguments), as
/// entries.
fn host_completions<A: App>(manager: &Manager<A>, line: &str) -> Vec<Item> {
    manager
        .host_complete(line)
        .into_iter()
        .map(|(line, note)| Item {
            tab: PickerTab::Commands,
            label: line.clone(),
            note,
            does: Does::Run(crate::command::Command::CommandLine(line.clone())),
            completes: Some(line),
        })
        .collect()
}

/// What a row of the menu says of `item`, short: what it does, as the
/// line is read. A pane's own command, its terminal's description; one
/// of the config's that runs another listed, `= that` (`noh` is
/// `= nohl`); a component, what it opens; the host's, what it does; a
/// command of i3tui's, its key.
fn short_note(item: &Item, listed: &[(Item, Vec<usize>, f64)]) -> String {
    let note = item.note.as_str();
    let note = note.strip_prefix("this pane · ").unwrap_or(note);
    let note = note.strip_suffix(" · default").unwrap_or(note);
    // `pane nohl`: the config's name for a command listed itself.
    if let Some(name) = note.strip_prefix("pane ")
        && listed.iter().any(|(other, _, _)| {
            other.label.split_whitespace().next() == Some(name) && other.label != item.label
        })
    {
        return format!("= {name}");
    }
    note.to_owned()
}

/// The settings `:set` changes, each with its value now: `set NAME`
/// (Tab puts `set NAME ` in the line); once a setting's name is typed,
/// `set NAME VALUE` for each value it takes, the one it has marked.
fn settings<A: App>(manager: &Manager<A>, query: &str) -> Vec<Item> {
    let item = |label: String, note: String, line: &str, completes| Item {
        tab: PickerTab::Commands,
        label,
        note,
        does: Does::Run(crate::command::Command::Set(line.to_owned())),
        completes,
    };
    let mut out = Vec::new();
    for setting in manager.config().settings() {
        let named = format!("set {} ", setting.name);
        if query.starts_with(&named) {
            for choice in setting.choices {
                let now = if *choice == setting.value { "now" } else { "" };
                out.push(item(
                    format!("set {} {choice}", setting.name),
                    now.to_owned(),
                    &format!("{} {choice}", setting.name),
                    None,
                ));
            }
        }
        let choices = if setting.choices.is_empty() {
            String::new()
        } else {
            format!(" · {}", setting.choices.join("|"))
        };
        out.push(item(
            format!("set {}", setting.name),
            format!("{}{choices}", setting.value),
            setting.name,
            Some(named),
        ));
    }
    out
}

/// The text a completion puts in the line: a command's name as it is
/// typed (`gs`, `msg`, `split v`: the label it is listed by, never what
/// it turns into, `pane send …` or `host msg`), else the command an
/// entry runs, as written.
fn completion(item: &Item) -> String {
    if let Some(line) = &item.completes {
        return line.clone();
    }
    match &item.does {
        Does::Run(_) if item.tab == PickerTab::Commands => item.label.clone(),
        Does::Run(command) => command.to_string(),
        Does::Focus(_) => item.label.clone(),
    }
}

/// What Enter does, and the line it runs: the one the history keeps.
enum Enter {
    /// Nothing typed and no row lit: it closes.
    Close,
    /// The line read whole.
    Run(String, crate::command::Command),
    /// The row of the menu lit, or the first.
    Row(String, usize),
    /// A line nothing reads, no row to run in its place.
    Unknown(String),
}

impl CmdLine {
    /// What Enter would do now. The line as shown, read as every way of
    /// running a line reads it (the pane's, the host's, i3tui's:
    /// `Manager::resolve`); a row moved to, or a line none reads, is the
    /// row lit. A row's own line is what runs then (a pane's row, what
    /// was typed for it), so Up and Enter run it again.
    fn entering<A: App>(&self, matches: &[(Item, Vec<usize>, f64)], manager: &Manager<A>) -> Enter {
        let typed = self.text.entered().unwrap_or_default().to_owned();
        let rows = completions(matches);
        // The row moved onto went (a pane closed behind the menu): what
        // was meant is gone, and the row now in its place isn't it.
        if self.text.lost(&rows) {
            return Enter::Close;
        }
        // The same for a row Tab put in the line: the line runs if it
        // reads as a command, and no other row runs for it.
        if self.text.completing() && self.text.completed_row(&rows).is_none() {
            return manager
                .resolve(&typed)
                .map_or(Enter::Close, |command| Enter::Run(typed, command));
        }
        let picked = self.text.picked(&rows);
        // Nothing typed and no row moved onto: the likeliest rows are a
        // guess, never run on a bare Enter (it may be `kill`).
        if typed.is_empty() && picked.is_none() {
            return Enter::Close;
        }
        // The first row is the line typed, or one the host completes it to.
        let is_typed = |row: usize| {
            row == 0
                && matches
                    .first()
                    .is_some_and(|(item, _, _)| completion(item).trim() == typed.trim())
        };
        if picked.is_none_or(is_typed)
            && let Ok(command) = manager.resolve(&typed)
        {
            return Enter::Run(typed, command);
        }
        let row = self.lit(matches);
        match matches.get(row) {
            Some((item, _, _)) => {
                let line = match item.does {
                    Does::Run(_) => completion(item).trim().to_owned(),
                    Does::Focus(_) => typed,
                };
                Enter::Row(line, row)
            }
            None if typed.is_empty() => Enter::Close,
            None => Enter::Unknown(typed),
        }
    }

    /// `line` ran: shown in the line as it runs, and kept in the history
    /// as shown.
    fn ran<A: App>(&mut self, line: &str, manager: &mut Manager<A>) {
        if line != self.text.text() {
            self.text.set(line);
        }
        if let Some(line) = self.text.entered() {
            manager.remember_command(line);
        }
    }

    /// The line Enter would keep in the history now.
    fn would_keep<A: App>(&self, manager: &Manager<A>) -> Option<String> {
        match self.entering(&self.matches(manager), manager) {
            Enter::Close => None,
            Enter::Run(line, _) | Enter::Row(line, _) | Enter::Unknown(line) => {
                Some(line).filter(|line| !line.trim().is_empty())
            }
        }
    }
}

/// The line each row of `matches` puts in, as Tab steps them.
fn completions(matches: &[(Item, Vec<usize>, f64)]) -> Vec<Choice> {
    matches
        .iter()
        .map(|(item, _, _)| {
            let text = completion(item);
            match item.does {
                // Two panes can have one name: a pane's row is the pane.
                Does::Focus(pane) => Choice::keyed(text, format!("pane {pane:?}")),
                Does::Run(_) => Choice::from(text),
            }
        })
        .collect()
}

impl<A: App> Overlay<A> for CmdLine {
    fn kind(&self) -> &'static str {
        "command line"
    }

    /// The `:` line acts on the focus as it runs, whatever pane that is.
    fn closes_with(&self) -> Option<crate::tree::PaneId> {
        None
    }

    fn via(&self) -> i3tui_core::operator::Via {
        i3tui_core::operator::Via::Line
    }

    fn takes_paste(&self) -> bool {
        true
    }

    /// The mark, what is typed, the cursor after it and a cell clear.
    fn on_line(&self, _: &Manager<A>) -> Option<(u16, bool)> {
        let typed = i3tui_text::cells::width(self.text.text()).get();
        self.pane.is_none().then(|| (typed.saturating_add(4), true))
    }

    fn wheel(&mut self, _down: bool, _manager: &mut Manager<A>) -> Flow {
        Flow::Stay
    }

    /// A row of the menu clicked runs, as Enter on it; the wheel over it
    /// scrolls it.
    fn mouse(
        &mut self,
        mouse: ratatui::crossterm::event::MouseEvent,
        manager: &mut Manager<A>,
    ) -> Option<Flow> {
        let on_menu = self
            .menu
            .contains(ratatui::layout::Position::new(mouse.column, mouse.row));
        if !on_menu {
            return None;
        }
        let picked = self.hosted.as_mut()?.mouse(mouse)?;
        if let Some(row) = picked.last() {
            let rows = completions(&self.matches(manager));
            self.text.pick(*row, &rows);
            return Some(self.key(Chord::plain(Key::Enter), manager));
        }
        Some(Flow::Stay)
    }

    /// A click on the line keeps it open; one off it closes it.
    fn click(&mut self, spot: Option<Spot>, _manager: &mut Manager<A>) -> Flow {
        match spot {
            Some(_) => Flow::Stay,
            None => Flow::Close,
        }
    }

    fn pane(&self) -> Option<crate::tree::PaneId> {
        self.pane
    }

    fn line_state(&self, manager: &Manager<A>) -> Option<super::typed::LineState> {
        let rows = completions(&self.matches(manager));
        let mut state = self.text.state(":", &manager.command_history(), rows);
        state.keeps = self.would_keep(manager);
        Some(state)
    }

    fn key(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        let matches = self.matches(manager);
        let rows = completions(&matches);
        let cancel = chord.key == Key::Esc
            || (chord.ctrl && chord.key == Key::Char('c'))
            || (chord.erases() && self.text.text().is_empty());
        if cancel {
            return Flow::Close;
        }
        // vim's command-line keys.
        match (chord.key, chord.ctrl, chord.shift) {
            (Key::Tab, _, shift) => {
                // The line recalled is now one to complete: Up and Down
                // step the completions from here.
                self.text.settle();
                self.text.complete(shift, 0, &rows);
                return Flow::Stay;
            }
            // On an empty line, or one stepped to: the lines run before.
            (Key::Up | Key::Down, false, _) if self.text.is_empty() || self.text.browsing() => {
                let history = manager.command_history();
                self.text.step(chord.key == Key::Up, &history);
                return Flow::Stay;
            }
            // Something typed: the completions, as Tab steps them.
            (Key::Up | Key::Down, false, _) => {
                self.text.complete(chord.key == Key::Up, 0, &rows);
                return Flow::Stay;
            }
            _ => {}
        }
        if chord.key == Key::Enter {
            return match self.entering(&matches, manager) {
                Enter::Close => Flow::Close,
                Enter::Run(line, command) => {
                    self.ran(&line, manager);
                    Flow::Run(command)
                }
                Enter::Row(line, row) => {
                    self.ran(&line, manager);
                    matches
                        .get(row)
                        .map_or(Flow::Close, |(item, _, _)| item.flow())
                }
                Enter::Unknown(line) => {
                    self.ran(&line, manager);
                    // Said as every other way of running one says it.
                    manager.say(crate::command::CommandError(line).to_string());
                    Flow::Close
                }
            };
        }
        if let Some(row) = typing_nav(chord)
            .and_then(|nav| nav.moved(self.lit(&matches), matches.len(), Self::ROWS))
        {
            self.text.pick(row, &rows);
        } else {
            self.text.key(chord);
        }
        Flow::Stay
    }

    fn draw(
        &mut self,
        manager: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        let matches = self.matches(manager);
        // The row moved onto, or completed to, gone from the menu (a pane
        // opened behind it pushed it off the end): none is lit, as Enter
        // runs none in its place, and it's lit again if it comes back.
        let choices = completions(&matches);
        let gone = self.text.lost(&choices)
            || (self.text.completing() && self.text.completed_row(&choices).is_none());
        let lit = (!gone).then(|| self.lit(&matches).min(matches.len().saturating_sub(1)));
        let rows: Vec<CmdRow> = matches
            .iter()
            .map(|(item, hits, p)| {
                let likely = if *p > 0.0 {
                    format!("{:.0}% next · ", p * 100.0)
                } else {
                    String::new()
                };
                CmdRow {
                    label: item.label.clone(),
                    hits: hits.clone(),
                    note: format!("{likely}{}", short_note(item, &matches)),
                }
            })
            .collect();
        // Its row: the pane's last, when a pane asked for it there (and
        // is shown), else the focused pane's status line.
        let line = self
            .pane
            .and_then(|pane| manager.pane_inside(pane))
            .filter(|area| !area.is_empty())
            .map_or(screen.line, |area| {
                Rect::new(area.x, area.y + area.height - 1, area.width, 1)
            });
        // On the status line's row the mark is a `>`, as it is idle there.
        let mark = if screen.one_row() && line == screen.line {
            "> "
        } else {
            ":"
        };
        let height = cells(rows.len()).min(line.y.saturating_sub(screen.tiling.y));
        // Above the input, the focused pane's status line (else the
        // tiling's last row), from where the typing starts, as nvim's: as
        // wide as its rows need, never the whole line.
        let y = line.y - height;
        let tiling = screen.tiling;
        // As wide as the widest label and the widest note beside it.
        let widest = |part: fn(&CmdRow) -> &str| {
            rows.iter()
                .map(|row| i3tui_text::cells::width(part(row)).count())
                .max()
                .unwrap_or(0)
        };
        let needs = widest(|row| &row.label) + 2 + widest(|row| &row.note) + 2;
        let wide = cells(needs).max(Self::NARROWEST).min(tiling.width);
        let x = (line.x + i3tui_text::cells::width(mark).get())
            .min((tiling.x + tiling.width).saturating_sub(wide))
            .max(tiling.x);
        let menu = buf.place(Rect::new(x, y, wide, height));
        let line = buf.place(line);
        let whole = buf.area;
        let at = |r: Rect| Rect::new(r.x - whole.x, r.y - whole.y, r.width, r.height);
        let view = CmdView {
            rows,
            lit,
            menu: at(menu),
            line: at(line),
            mark,
            typed: self.text.text().to_owned(),
            cursor: i3tui_text::cells::width(self.text.split().0).count(),
        };
        // Its own ground: between a row's name and its note nothing is
        // drawn, and the pane beneath would show there.
        for at in menu.positions() {
            let cell = &mut buf[at];
            cell.reset();
            cell.set_bg(theme.ground.colour());
        }
        self.menu = menu;
        let smooth = manager.smooth();
        let hosted = match &mut self.hosted {
            Some(hosted) => {
                hosted.set(view);
                hosted
            }
            None => self.hosted.insert(Hosted::new(CmdView::tree, view)),
        };
        hosted.draw(whole, theme, smooth, buf);
        buf.typing(line);
        hosted.cursor()
    }
}

/// A completion as the menu shows it.
#[derive(Clone, PartialEq)]
struct CmdRow {
    label: String,
    hits: Vec<usize>,
    note: String,
}

/// What the command line shows: the menu above, the typed line.
#[derive(Clone, PartialEq)]
pub(crate) struct CmdView {
    rows: Vec<CmdRow>,
    lit: Option<usize>,
    menu: Rect,
    line: Rect,
    mark: &'static str,
    typed: String,
    cursor: usize,
}

impl CmdView {
    fn tree(&self, out: &Outbox<usize>) -> Element {
        component(cmd_view, (self.clone(), out.clone()))
    }
}

fn cmd_view(cx: &mut Cx, (view, out): &(CmdView, Outbox<usize>)) -> Element {
    let theme = use_theme(cx);
    let items = view.rows.iter().enumerate().map(|(i, row)| {
        let item = ListItem::new(&row.label)
            .key(i.to_string())
            .marked(row.hits.iter().copied());
        if row.note.is_empty() {
            item
        } else {
            item.detail(&row.note)
        }
    });
    let picked = out.clone();
    let list = List::new(items)
        .border(Border::None)
        .selected(view.lit.unwrap_or(0))
        .unlit(view.lit.is_none());
    let list = list.on_pick(move |key| {
        if let Ok(i) = key.parse() {
            picked.send(i);
        }
    });
    let line = component(
        super::finder::typed_line,
        super::finder::Prompt::line(
            view.mark,
            &view.typed,
            view.cursor,
            Style::new().fg(theme.colour(Role::Text)),
            Style::new().fg(theme.colour(Role::Focused)),
        ),
    );
    Element::from(Stack::new().child(list).child(line)).layout(Placed(vec![view.menu, view.line]))
}

/// Each child at its own place.
struct Placed(Vec<Rect>);

impl Layout for Placed {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.clamp(limits.max)
    }

    fn arrange(&self, area: Rect, _: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.extend(
            self.0
                .iter()
                .map(|at| Rect::new(area.x + at.x, area.y + at.y, at.width, at.height)),
        );
    }
}
