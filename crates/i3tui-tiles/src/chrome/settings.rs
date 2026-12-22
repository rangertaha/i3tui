//! The settings overlay, in two tabs: Node (the focused node's: a
//! pane's label, context channel, line numbers and status bar; a
//! container's layout, label and size) and Colours
//! (every role's colour, [`super::colours`]). Tab changes tab.

use super::Canvas;
use ratatui::layout::{Position, Rect};

use super::colours::{self, Colours, Shown, Typing};
use super::finder::{FinderRow, FinderView, Said};
use super::hosted::Hosted;
use super::telescope::Order;
use super::{Flow, Input, Overlay};
use crate::app::App;
use crate::keys::{Chord, Key};
use crate::layout::{self, Screen};
use crate::manager::Manager;
use crate::theme::Theme;
use crate::tree::{Layout, NodeId, PaneId};

/// The node the settings are of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// A container.
    Container(NodeId),
    /// A pane.
    Pane(PaneId),
}

/// A setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    Layout,
    Label,
    Size,
    Component,
    Channel,
    Numbers,
    Bar,
}

/// The overlay's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Node,
    Colours,
}

/// The settings overlay.
pub(crate) struct Settings {
    target: Target,
    on: usize,
    /// The label being typed.
    editing: Option<Input>,
    tab: Tab,
    colours: Colours,
    /// The navigation's pending `g`.
    nav: super::NavKeys,
    /// Opened to name the node alone (`label`): Enter or Esc on the
    /// label closes it, as the command line does.
    only_label: bool,
    /// The context channel being picked: the row on (0 none, then each
    /// channel as the host gave them).
    picking: Option<usize>,
    /// It drawn as components, made at its first draw.
    hosted: Option<Hosted<FinderView, Said>>,
}

impl Settings {
    /// How much one key changes a container's weight.
    const SIZE_STEP: f32 = 0.25;

    /// The settings of the focused node; none when nothing has the focus.
    pub(crate) fn of_focused<A: App>(manager: &Manager<A>) -> Option<Self> {
        let tree = manager.tree();
        let target = match tree.scoped_container() {
            Some(node) => Target::Container(node),
            None => Target::Pane(tree.focused()?),
        };
        Some(Self {
            target,
            on: 0,
            editing: None,
            tab: Tab::Node,
            colours: Colours::new(),
            nav: super::NavKeys::default(),
            only_label: false,
            picking: None,
            hosted: None,
        })
    }

    /// These settings with the label being typed: what `label` opens.
    pub(crate) fn editing_label<A: App>(mut self, manager: &Manager<A>) -> Self {
        self.on = self
            .settings()
            .iter()
            .position(|setting| *setting == Setting::Label)
            .unwrap_or(0);
        self.editing = Some(Input::of(&self.label(manager)));
        // Opened to name it (`label`, `n`): done when it is named.
        self.only_label = true;
        self
    }

    fn settings(&self) -> &'static [Setting] {
        match self.target {
            Target::Container(_) => &[Setting::Layout, Setting::Label, Setting::Size],
            Target::Pane(_) => &[
                Setting::Label,
                Setting::Channel,
                Setting::Numbers,
                Setting::Bar,
                Setting::Component,
            ],
        }
    }

    fn label<A: App>(&self, manager: &Manager<A>) -> String {
        match self.target {
            Target::Container(node) => manager
                .tree()
                .container(node)
                .and_then(|con| con.label.clone()),
            Target::Pane(pane) => manager.pane_label(pane),
        }
        .unwrap_or_default()
    }

    fn set_label<A: App>(&self, manager: &mut Manager<A>, text: &str) {
        let label = Some(text.trim().to_owned()).filter(|text| !text.is_empty());
        match self.target {
            Target::Container(node) => manager.tree_mut().label_container(node, label),
            Target::Pane(pane) => manager.set_pane_label(pane, label),
        }
    }

    fn rows<A: App>(&self, manager: &Manager<A>) -> Vec<(String, String)> {
        let tree = manager.tree();
        let or_none = |label: String| {
            if label.is_empty() {
                "(none)".to_owned()
            } else {
                label
            }
        };
        self.settings()
            .iter()
            .map(|setting| match (setting, self.target) {
                (Setting::Layout, Target::Container(node)) => row(
                    "layout",
                    format!(
                        "{} · Enter cycles",
                        tree.container(tree.laid_out_by(node))
                            .map_or("", |con| con.layout.long_name())
                    ),
                ),
                (Setting::Size, Target::Container(node)) => row(
                    "size",
                    format!(
                        "{:.2} · + / - its share",
                        tree.node(node).map_or(1.0, |found| found.weight)
                    ),
                ),
                (Setting::Component, Target::Pane(pane)) => {
                    row("component", manager.pane_title(pane).unwrap_or_default())
                }
                (Setting::Channel, Target::Pane(pane)) => row(
                    "channel",
                    format!(
                        "{} · Enter picks",
                        manager.pane_channel(pane).map_or_else(
                            || "(none)".to_owned(),
                            |id| channel_name(manager, id).to_owned()
                        )
                    ),
                ),
                (Setting::Numbers, Target::Pane(pane)) => row(
                    "line numbers",
                    format!("{} · Enter turns", on_off(manager.numbers_shown(pane))),
                ),
                (Setting::Bar, Target::Pane(pane)) => row(
                    "status bar",
                    format!("{} · Enter turns", on_off(manager.bar_held(pane))),
                ),
                _ => row(
                    "label",
                    format!("{} · Enter edits", or_none(self.label(manager))),
                ),
            })
            .collect()
    }

    /// A key while a context channel is picked: j/k move, Enter puts
    /// the pane on the one picked (or none), Esc goes back.
    fn pick<A: App>(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        let (Some(on), Target::Pane(pane)) = (self.picking, self.target) else {
            return Flow::Stay;
        };
        let count = manager.channels().len() + 1;
        match chord.key {
            Key::Enter | Key::Space => {
                let channel = on
                    .checked_sub(1)
                    .and_then(|at| manager.channels().get(at))
                    .map(|look| look.id.clone());
                manager.set_pane_channel(pane, channel);
                self.picking = None;
            }
            Key::Esc | Key::Char('q') => self.picking = None,
            _ => {
                if let Some(to) = self
                    .nav
                    .read(chord, false)
                    .and_then(|nav| nav.moved(on, count, count))
                {
                    self.picking = Some(to);
                }
            }
        }
        Flow::Stay
    }

    /// What the finder shows: the channels being picked, the node's
    /// settings or the colours.
    fn shown<A: App>(&self, manager: &Manager<A>, theme: &Theme) -> Shown {
        let of = match self.target {
            Target::Container(node) => format!("container {}", manager.container_name(node)),
            Target::Pane(pane) => manager.pane_name(pane),
        };
        if let Some(on) = self.picking {
            let channels = manager.channels();
            let rows = std::iter::once(finder_row("  (none)", "off every channel"))
                .chain(
                    channels
                        .iter()
                        .map(|look| finder_row(&format!("{DOT} {}", look.name), &look.id)),
                )
                .collect();
            let swatches = channels
                .iter()
                .map(|look| {
                    let crate::config::Rgb(r, g, b) = look.colour;
                    (look.name.clone(), ratatui::style::Color::Rgb(r, g, b))
                })
                .collect();
            return Shown {
                rows,
                swatches,
                on,
                title: format!("Context channel · {of}"),
                hint: "j/k · Enter puts it on · Esc".to_owned(),
                typing: None,
            };
        }
        if self.tab == Tab::Colours {
            return self.colours.shown(theme);
        }
        let typing = self.editing.as_ref().map(|input| Typing {
            title: format!("Settings · label of {of}"),
            text: input.text().to_owned(),
            cursor: i3tui_text::cells::width(input.split().0).count(),
            hint: "a name, or nothing to take it away".to_owned(),
            why: None,
        });
        Shown {
            rows: self
                .rows(manager)
                .iter()
                .map(|(label, value)| finder_row(label, value))
                .collect(),
            swatches: Vec::new(),
            on: self.on,
            title: format!("Settings · {of}"),
            hint: "Enter changes · Tab colours · Esc".to_owned(),
            typing,
        }
    }

    /// A key while the label is typed.
    fn edit<A: App>(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        let Some(input) = &mut self.editing else {
            return Flow::Stay;
        };
        match chord.key {
            Key::Enter => {
                let text = input.text().to_owned();
                self.set_label(manager, &text);
                self.editing = None;
                if self.only_label {
                    return Flow::Close;
                }
            }
            Key::Esc => {
                self.editing = None;
                if self.only_label {
                    return Flow::Close;
                }
            }
            _ => {
                input.key(chord);
            }
        }
        Flow::Stay
    }
}

impl<A: App> Overlay<A> for Settings {
    fn kind(&self) -> &'static str {
        "settings"
    }

    fn pane(&self) -> Option<PaneId> {
        None
    }

    fn closed(&mut self, manager: &mut Manager<A>) {
        self.colours.closed(manager);
    }

    fn draft(&self) -> Option<crate::theme::Picks> {
        self.colours.draft()
    }

    /// Only while a label or a colour's hex is typed: elsewhere a
    /// character is a key that does something.
    fn takes_paste(&self) -> bool {
        self.editing.is_some() || (self.tab == Tab::Colours && self.colours.editing())
    }

    fn closes_with(&self) -> Option<PaneId> {
        match self.target {
            Target::Pane(pane) => Some(pane),
            Target::Container(_) => None,
        }
    }

    fn key(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        if self.editing.is_some() {
            return self.edit(chord, manager);
        }
        if self.picking.is_some() {
            return self.pick(chord, manager);
        }
        let typing = self.tab == Tab::Colours && self.colours.editing();
        if chord.key == Key::Tab && !typing {
            self.tab = match self.tab {
                Tab::Node => Tab::Colours,
                Tab::Colours => Tab::Node,
            };
            return Flow::Stay;
        }
        if self.tab == Tab::Colours {
            // Esc or q close, as on the Node tab: nothing typed here.
            if matches!(chord.key, Key::Esc | Key::Char('q')) && !typing {
                return Flow::Close;
            }
            return match self.colours.key(chord, manager) {
                colours::Step::Stay => Flow::Stay,
                colours::Step::Kept => Flow::Close,
            };
        }
        let settings = self.settings();
        let setting = settings.get(self.on).copied();
        match (chord.key, setting, self.target) {
            // q closes as in the explorer and copy mode: nothing typed here.
            (Key::Esc | Key::Char('q'), _, _) => return Flow::Close,
            (Key::Enter | Key::Space, Some(Setting::Layout), Target::Container(node)) => {
                let tree = manager.tree();
                let now = tree
                    .container(tree.laid_out_by(node))
                    .map_or(Layout::SplitH, |con| con.layout);
                let at = Layout::ALL
                    .iter()
                    .position(|layout| *layout == now)
                    .unwrap_or(0);
                if let Err(why) =
                    manager.set_container_layout(node, Layout::ALL[(at + 1) % Layout::ALL.len()])
                {
                    manager.fail(why);
                }
            }
            (Key::Enter | Key::Char('i'), Some(Setting::Label), _) => {
                self.editing = Some(Input::of(&self.label(manager)));
            }
            (Key::Enter | Key::Space, Some(Setting::Channel), Target::Pane(pane)) => {
                let now = manager.pane_channel(pane);
                let at = now
                    .and_then(|id| manager.channels().iter().position(|look| look.id == id))
                    .map_or(0, |at| at + 1);
                self.picking = Some(at);
            }
            (Key::Enter | Key::Space, Some(Setting::Numbers), Target::Pane(pane)) => {
                if manager.tree().focused() == Some(pane) {
                    manager.set_numbers(None);
                }
            }
            (Key::Enter | Key::Space, Some(Setting::Bar), Target::Pane(pane)) => {
                if manager.tree().focused() == Some(pane) {
                    manager.toggle_bar();
                }
            }
            (Key::Char(sign @ ('+' | '=' | '-')), Some(Setting::Size), Target::Container(node)) => {
                let step = if sign == '-' {
                    -Self::SIZE_STEP
                } else {
                    Self::SIZE_STEP
                };
                if let Err(why) = manager.resize_node(node, step) {
                    manager.fail(why);
                }
            }
            _ => {
                if let Some(on) = self
                    .nav
                    .read(chord, false)
                    .and_then(|nav| nav.moved(self.on, settings.len(), settings.len()))
                {
                    self.on = on;
                }
            }
        }
        Flow::Stay
    }

    fn mouse(
        &mut self,
        mouse: ratatui::crossterm::event::MouseEvent,
        manager: &mut Manager<A>,
    ) -> Option<Flow> {
        use ratatui::crossterm::event::{MouseButton, MouseEventKind};
        let said = self.hosted.as_mut().and_then(|hosted| hosted.mouse(mouse));
        let Some(said) = said else {
            return Some(match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    self.key(Chord::plain(Key::Esc), manager)
                }
                _ => Flow::Stay,
            });
        };
        // A row clicked, or the wheel's, is the one on; a tab clicked
        // is shown. Nothing moves while something is typed.
        let typing = self.editing.is_some() || self.colours.editing();
        for said in said {
            match said {
                Said::Pick(row) | Said::On(row) if !typing => match (self.picking, self.tab) {
                    (Some(_), _) => self.picking = Some(row),
                    (None, Tab::Node) => self.on = row.min(self.settings().len().saturating_sub(1)),
                    (None, Tab::Colours) => self.colours.set_on(row),
                },
                Said::Tab(at) if !typing && self.picking.is_none() => {
                    self.tab = if at == 0 { Tab::Node } else { Tab::Colours };
                }
                _ => {}
            }
        }
        Some(Flow::Stay)
    }

    fn draw(
        &mut self,
        manager: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        let shown = self.shown(manager, theme);
        let typing = shown.typing.is_some();
        let tabs = if self.picking.is_some() {
            Vec::new()
        } else {
            vec!["Node".to_owned(), "Colours".to_owned()]
        };
        let total = shown.rows.len();
        let (title, hint, query, cursor, foot) = match shown.typing {
            Some(typed) => (typed.title, typed.hint, typed.text, typed.cursor, typed.why),
            None => (shown.title, shown.hint, String::new(), 0, None),
        };
        let view = FinderView {
            title,
            hint,
            query,
            cursor,
            rows: shown.rows,
            on: shown.on,
            total,
            tabs,
            tab: usize::from(self.tab == Tab::Colours),
            preview: None,
            order: Order::Down,
            foot,
        };
        // Where every finder goes: never half a small screen.
        let area = buf.place(layout::floating(screen.whole()));
        let smooth = manager.smooth();
        let hosted = match &mut self.hosted {
            Some(hosted) => {
                hosted.set(view);
                hosted
            }
            None => self
                .hosted
                .insert(Hosted::new(FinderView::tree, view).opaque()),
        };
        hosted.draw(area, theme, smooth, buf);
        let cursor = hosted.cursor();
        // Each swatch and channel dot in its own colour.
        for (name, colour) in &shown.swatches {
            tint(buf, area, name, *colour);
        }
        let cursor = cursor.filter(|_| typing)?;
        buf.typing(Rect::new(area.x, cursor.y, area.width, 1));
        Some(cursor)
    }
}

/// The name the host gave channel `id`, else the id itself.
fn channel_name<'m, A: App>(manager: &'m Manager<A>, id: &'m str) -> &'m str {
    manager
        .channels()
        .iter()
        .find(|look| look.id == id)
        .map_or(id, |look| look.name.as_str())
}

const fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// The dot before each channel, in its colour.
const DOT: &str = "●";

/// A setting's row: its name, and its value at the right.
fn row(label: impl Into<String>, value: impl Into<String>) -> (String, String) {
    (label.into(), value.into())
}

fn finder_row(text: &str, detail: &str) -> FinderRow {
    FinderRow {
        text: text.to_owned(),
        hits: Vec::new(),
        detail: detail.to_owned(),
        chip: None,
        variant: None,
    }
}

/// Colours the swatch or dot drawn before `name` in `area`: the run of
/// `█` or the `●` just before it, a space between.
fn tint(buf: &mut Canvas<'_>, area: Rect, name: &str, colour: ratatui::style::Color) {
    let name: Vec<char> = name.chars().collect();
    for y in area.y..area.y.saturating_add(area.height) {
        let row: Vec<(u16, String)> = (area.x..area.x.saturating_add(area.width))
            .filter_map(|x| buf.cell((x, y)).map(|cell| (x, cell.symbol().to_owned())))
            .collect();
        let named = |at: usize| {
            name.iter().enumerate().all(|(i, c)| {
                row.get(at + i)
                    .is_some_and(|(_, s)| s.chars().eq(std::iter::once(*c)))
            }) && row.get(at + name.len()).is_none_or(|(_, s)| s == " ")
        };
        for at in 2..row.len() {
            if row[at - 1].1 != " " || !named(at) {
                continue;
            }
            let mut x = at - 1;
            while x > 0 && matches!(row[x - 1].1.as_str(), "█" | DOT) {
                x -= 1;
                if let Some(cell) = buf.cell_mut((row[x].0, y)) {
                    cell.set_fg(colour);
                }
            }
        }
    }
}
