//! What every component shares, so each one is a thin builder on top.
//!
//! - [`Skin`] is what a render reads from the tree: the theme, the
//!   breakpoint and the [`Look`], turned into styles.
//! - [`Strip`] is the leaf most of them draw with: one row of styled
//!   pieces, one of which gives way with `…` when the row is short.
//! - [`Flow`] lays children out in a row, wrapped or not, and [`Grow`]
//!   marks the child that takes what's left.
//! - [`step`], [`is_press`] and [`clicked`] are the keys and the mouse,
//!   and [`fire`] calls a callback prop.
//! - [`use_frame`] is a frame count for what moves.
//! - [`Column`] stacks children one under another, [`Para`] wraps text,
//!   and [`Panel`], [`Dim`] and [`Place`] draw what floats.
//! - [`Shared`] is a cell a leaf writes as it draws, so a handler can
//!   read where it was drawn, and [`use_follow`] is a prop the component
//!   also moves itself.
//!
//! A component is a builder that turns into `element(imp::Name, props)`.
//! Its render reads a `Skin`, builds leaves and containers, and puts its
//! handlers on what it returns. Text is measured grapheme by grapheme, as
//! the buffer draws it, never by chars.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use i3tui_kernel::{
    Callback, Canvas, Children, Cx, Draw, DrawCx, Element, Handled, Key, KeyCode, KeyEvent, Layout,
    Limits, Mods, MouseEvent, MouseKind, Size, Stack, State,
};
use i3tui_layout::{Breakpoint, use_breakpoint};
use i3tui_rows::num;
use i3tui_text::cells::{CellStr, width};
use i3tui_theme::{Role, Theme, Tone, Variant, on, use_theme};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::{Position, Rect};
use ratatui_core::style::{Color, Modifier, Style};

/// How the terminal wants things drawn, past the theme. Give one with a
/// `Provider` to override the environment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Look {
    /// No colour (`NO_COLOR`): components keep their words, brackets and
    /// weight, and focus shows reversed.
    pub plain: bool,
    /// No motion (`I3TUI_REDUCED_MOTION=1`): spinners and shimmers stand
    /// still.
    pub still: bool,
}

impl Look {
    /// What the environment says, read once per process.
    #[must_use]
    pub fn from_env() -> Self {
        static LOOK: OnceLock<Look> = OnceLock::new();
        *LOOK.get_or_init(|| {
            let on = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty() && v != "0");
            Look {
                // NO_COLOR counts whatever it's set to, as no-color.org says.
                plain: std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
                still: on("I3TUI_REDUCED_MOTION"),
            }
        })
    }
}

/// The nearest provided [`Look`], else the environment's.
pub fn use_look(cx: &mut Cx) -> Look {
    cx.use_context::<Look>().unwrap_or_else(Look::from_env)
}

/// What a component's render reads from the tree around it.
pub struct Skin {
    theme: Theme,
    /// The breakpoint of the screen it's on.
    pub bp: Breakpoint,
    /// How the terminal wants things drawn.
    pub look: Look,
    /// The zone times are shown in.
    pub zone: i3tui_theme::Zone,
}

impl Skin {
    /// Reads the theme, the breakpoint and the look. It calls hooks, so
    /// call it at the top of a render.
    pub fn of(cx: &mut Cx) -> Self {
        Self {
            theme: use_theme(cx),
            bp: use_breakpoint(cx),
            look: use_look(cx),
            zone: i3tui_theme::use_zone(cx),
        }
    }

    /// The theme, for what isn't a role, like the colour code's tones.
    #[must_use]
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// This, with up and down in blue and orange.
    pub(crate) fn blue_orange(mut self) -> Self {
        self.theme = self.theme.blue_orange();
        self
    }

    pub(crate) fn variant(&self, variant: Variant) -> Color {
        self.theme.variant(variant)
    }

    /// The theme's colour for `role`.
    #[must_use]
    pub fn role(&self, role: Role) -> Color {
        self.theme.colour(role)
    }

    /// The dark ground behind a button that isn't chosen, or a bar's rest.
    pub(crate) fn shade(&self) -> Color {
        self.role(Role::Tabs)
    }

    /// The ground of what floats over the rest.
    pub(crate) fn floating(&self) -> Color {
        self.role(Role::Panel)
    }

    /// The ground of a footer band.
    pub(crate) fn band(&self) -> Color {
        self.role(Role::Heading)
    }

    /// Text in `colour`, no colour when plain.
    #[must_use]
    pub fn ink(&self, colour: Color) -> Style {
        if self.look.plain {
            Style::new()
        } else {
            Style::new().fg(colour)
        }
    }

    /// A block of `colour`, its text in whatever reads on it.
    #[must_use]
    pub fn block(&self, colour: Color) -> Style {
        if self.look.plain {
            Style::new()
        } else if colour == Color::Reset {
            // The terminal's own colour, whatever it is: the theme's text
            // reads on it, where white or black may not.
            Style::new().bg(colour).fg(self.role(Role::Text))
        } else {
            Style::new().bg(colour).fg(on(colour))
        }
    }

    /// A ground of `colour` under the theme's text.
    pub(crate) fn ground(&self, colour: Color) -> Style {
        if self.look.plain {
            Style::new()
        } else {
            Style::new().bg(colour).fg(self.role(Role::Text))
        }
    }

    /// Text in the theme's text colour.
    #[must_use]
    pub fn text(&self) -> Style {
        self.ink(self.role(Role::Text))
    }

    /// Text in the theme's muted colour.
    #[must_use]
    pub fn muted(&self) -> Style {
        self.ink(self.role(Role::Muted))
    }

    /// Tron cyan, the glow of what floats and of where you are.
    pub(crate) fn glow(&self) -> Color {
        self.role(Role::Scope)
    }

    /// A tone of the colour code as text and a ground. Without colour,
    /// an alert is bold and the rest plain.
    #[must_use]
    pub fn tone(&self, tone: Tone, red_up: bool) -> (Style, Option<Style>) {
        if self.look.plain {
            let text = if tone == Tone::Alert {
                bold()
            } else {
                Style::new()
            };
            return (text, None);
        }
        let c = self.theme.tone(tone, red_up);
        let mut text = Style::from(c.text);
        if c.bold {
            text = text.add_modifier(Modifier::BOLD);
        }
        (text, c.ground.map(Style::from))
    }

    /// The row you're on in any list: bright cyan text on the dark cyan
    /// of the cursor's row, "you are here" as look.md has it. Reversed
    /// when there's no colour.
    #[must_use]
    pub fn cursor(&self) -> Style {
        if self.look.plain {
            focus_style()
        } else {
            Style::new()
                .bg(self.role(Role::Column))
                .fg(self.glow())
                .add_modifier(Modifier::BOLD)
        }
    }

    /// What's chosen in a bar, like Navbar's active tab: a green ground
    /// under bright text, reversed when there's no colour.
    pub(crate) fn chosen(&self) -> Style {
        if self.look.plain {
            focus_style()
        } else {
            Style::new()
                .bg(self.role(Role::Selected))
                .fg(self.glow())
                .add_modifier(Modifier::BOLD)
        }
    }

    /// A ground in a variant's colour where one means something, for
    /// Light and Dark, which only change the ground.
    pub(crate) fn surface(&self, variant: Variant) -> Option<Style> {
        let palette = self.theme.palette();
        let colour = match variant {
            Variant::Light => palette.light,
            Variant::Dark => palette.dark,
            _ => return None,
        };
        Some(self.block(colour.into()))
    }
}

/// How focus is drawn on a piece: reversed, so it shows without colour.
pub(crate) fn focus_style() -> Style {
    Style::new().add_modifier(Modifier::REVERSED)
}

/// Bold, for Primary and for what's current when there's no colour.
pub(crate) fn bold() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}

/// What any component takes besides its own options: the contract's
/// (docs/extend/contract.md).
#[derive(Clone, Default)]
pub struct Common {
    /// Keeps its state when its siblings move.
    pub key: Option<Key>,
    /// Not drawn, and takes no room.
    pub hidden: bool,
    /// Its name: its events say they come from it, and the app config's
    /// `[components.<id>]` is its section. Its path when none.
    pub id: Option<String>,
    /// Takes the focus as it first shows.
    pub autofocus: bool,
    /// Whether it's disabled, and who shows it.
    pub disabled: Disabled,
    /// Where its events go.
    pub events: Events,
}

/// Whether a component is disabled, and who shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Disabled {
    /// Not disabled.
    #[default]
    No,
    /// Covered: dimmed, its keys and clicks stopped.
    Covered,
    /// The component shows it and stops input itself.
    Own,
}

impl Common {
    /// Whether it's disabled, for a component that handles that itself:
    /// the shared cover is then left off.
    pub fn take_disabled(&mut self) -> bool {
        if self.disabled == Disabled::Covered {
            self.disabled = Disabled::Own;
        }
        self.disabled == Disabled::Own
    }

    /// What its render needs to send its events: where they go and its
    /// id.
    #[must_use]
    pub fn reporter(&self) -> Reporter {
        Reporter {
            events: self.events.clone(),
            id: self.id.clone(),
        }
    }

    /// The element you get for component `el`. Events start at the
    /// emitter's parent, so `el` goes one container down: `.on::<E>()`
    /// on what you get then catches what the component emits.
    #[must_use]
    pub fn apply(self, mut el: Element) -> Element {
        let disabled = self.disabled == Disabled::Covered;
        // A keymap can remap this one's keys alone, by its id.
        if let Some(id) = &self.id {
            el = el.keys_id(id.as_str());
        }
        // One with an id can be set from outside, by a host through a
        // `Remote`.
        let mut el: Element = if self.autofocus || disabled || self.id.is_some() {
            i3tui_kernel::element(
                Wrapped,
                WrappedProps {
                    child: Slot::new(vec![el]),
                    autofocus: self.autofocus,
                    disabled,
                    id: self.id.clone(),
                },
            )
        } else {
            i3tui_kernel::Stack::new().child(el).into()
        };
        if let Some(key) = self.key {
            el = el.key(key);
        }
        el.hidden(self.hidden)
    }
}

/// What the components in a pane tell its host about it: given with a
/// [`Provider`](i3tui_kernel::Provider) above them, by the tiling pane
/// they're in, which lists the keys in its help. A linked Terminal fills
/// it with its program's keys.
#[derive(Clone, Default)]
pub struct PaneNotes(Rc<std::cell::RefCell<Vec<(String, String)>>>);

impl PartialEq for PaneNotes {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl PaneNotes {
    /// The keys the pane takes now, each with what it does.
    #[must_use]
    pub fn keys(&self) -> Vec<(String, String)> {
        self.0.borrow().clone()
    }

    /// Says the pane now takes `keys`, each with what it does.
    pub fn set_keys(&self, keys: Vec<(String, String)>) {
        *self.0.borrow_mut() = keys;
    }
}

/// What a host has set of the components below it, by id: given with a
/// [`Provider`](i3tui_kernel::Provider), each component with that
/// `.id(..)` takes it. A value goes to a component that has one (an
/// input's text); focus and hidden to any.
#[derive(Clone, Default)]
pub struct Remote(std::sync::Arc<std::collections::BTreeMap<String, RemoteSet>>);

impl PartialEq for Remote {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What's been set of one component.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RemoteSet {
    value: Option<RemoteValue>,
    /// The focus asked for, and how many times, so asking again counts.
    focus: Option<u64>,
    hidden: Option<bool>,
}

/// One component's part of what's been set since: what [`Remote::since`]
/// gives.
#[cfg_attr(not(all(unix, feature = "terminal")), allow(dead_code))]
pub(crate) struct RemoteChange {
    pub(crate) id: String,
    pub(crate) value: Option<serde_json::Value>,
    pub(crate) focus: Option<bool>,
    pub(crate) hidden: Option<bool>,
}

/// A value set from outside, lent to the component below its wrapper.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RemoteValue {
    pub(crate) value: serde_json::Value,
    /// Each set its own, so setting the same value again shows it again.
    pub(crate) seq: u64,
}

impl Remote {
    /// What's been set here since `before`, by id: each value, focus or
    /// hiding that's new, as a host sends them on.
    #[cfg_attr(not(all(unix, feature = "terminal")), allow(dead_code))]
    pub(crate) fn since(&self, before: &Self) -> Vec<RemoteChange> {
        self.0
            .iter()
            .filter_map(|(id, now)| {
                let was = before.0.get(id).cloned().unwrap_or_default();
                let change = RemoteChange {
                    id: id.clone(),
                    value: (now.value != was.value)
                        .then(|| now.value.as_ref().map(|v| v.value.clone()))
                        .flatten(),
                    focus: (now.focus != was.focus && now.focus.is_some()).then_some(true),
                    hidden: (now.hidden != was.hidden).then_some(now.hidden).flatten(),
                };
                (change.value.is_some() || change.focus.is_some() || change.hidden.is_some())
                    .then_some(change)
            })
            .collect()
    }

    /// This, with the component `id` set: its value, the focus when
    /// `focus` is true, and whether it's hidden. What isn't given is left
    /// as it was.
    #[must_use]
    pub fn set(
        &self,
        id: &str,
        value: Option<serde_json::Value>,
        focus: Option<bool>,
        hidden: Option<bool>,
    ) -> Self {
        let mut all = (*self.0).clone();
        let seq = all
            .values()
            .filter_map(|s| s.value.as_ref().map(|v| v.seq))
            .chain(all.values().filter_map(|s| s.focus))
            .max()
            .unwrap_or(0)
            + 1;
        let one = all.entry(id.to_owned()).or_default();
        if let Some(value) = value {
            one.value = Some(RemoteValue { value, seq });
        }
        if focus == Some(true) {
            one.focus = Some(seq);
        }
        if let Some(hidden) = hidden {
            one.hidden = Some(hidden);
        }
        Self(std::sync::Arc::new(all))
    }
}

/// A component with focus asked for as it shows, or covered while it's
/// disabled: dimmed, its keys and clicks stopped, Tab still passing. One
/// with an id takes what a [`Remote`] above it sets.
struct Wrapped;

#[derive(Clone, PartialEq)]
struct WrappedProps {
    child: Slot,
    autofocus: bool,
    disabled: bool,
    id: Option<String>,
}

impl i3tui_kernel::Component for Wrapped {
    type Props = WrappedProps;

    fn render(&self, cx: &mut Cx, p: &WrappedProps) -> Element {
        // Asks for the focus, never watches it: watching would render it,
        // and all under it, again at each move of the focus.
        let focus = cx.focus_asker();
        // Once it has room: a request for what has none goes to the next
        // that has, or nowhere. In a drawer, once it's slid in.
        let roomy = !cx.use_area().is_empty();
        let sliding = cx
            .use_context::<crate::drawer::Sliding>()
            .is_some_and(|s| s.0);
        cx.use_effect(p.autofocus && roomy && !sliding, move |on: &bool| {
            if *on {
                focus.request_when_ready();
            }
        });
        let set = match &p.id {
            Some(id) => cx
                .use_context::<Remote>()
                .and_then(|remote| remote.0.get(id).cloned())
                .unwrap_or_default(),
            None => RemoteSet::default(),
        };
        cx.use_effect(set.focus, move |asked: &Option<u64>| {
            if asked.is_some() {
                focus.request();
            }
        });
        // What a card lends goes to the first component below it, this
        // wrapper: passed on, so the component still knows it sits alone
        // in the card.
        let lined = cx.use_lent::<crate::card::Lined>();
        let mut stack = Stack::new();
        for child in p.child.iter() {
            let child = match &lined {
                Some(lined) => child.clone().lend(lined.clone()),
                None => child.clone(),
            };
            // One lent value an element: the set value on a stack of its
            // own around it. The stack is there before a value is set too,
            // so the first set doesn't mount the component again and lose
            // what it holds.
            let own = Element::from(Stack::new().child(child));
            stack = stack.child(match &set.value {
                Some(value) => own.lend(value.clone()),
                None => own,
            });
        }
        if set.hidden == Some(true) {
            let hidden: Element = stack.into();
            return hidden.hidden(true);
        }
        if !p.disabled {
            return stack.into();
        }
        let cover: Element = Stack::new().child(i3tui_kernel::leaf(Dimmed)).into();
        let cover = cover.on_click(|_| Handled::Yes).on_mouse(|_| Handled::Yes);
        let stack: Element = stack.child(cover).into();
        stack.on_key_capture(|key| match key.code {
            KeyCode::Tab | KeyCode::BackTab => Handled::No,
            _ => Handled::Yes,
        })
    }
}

/// Dims what's under it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Dimmed;

impl Draw for Dimmed {
    fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
        let area = Rect::new(0, 0, c.area().width, c.area().height);
        c.style(area, Style::new().add_modifier(Modifier::DIM));
    }
}

/// What happened in a component, as one value for every component: the
/// stream `on_event` and `events_to` give, for scripts, logs and hosts
/// that don't know the component's own types.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ComponentEvent {
    /// The component's `.id(..)`, or its path in the tree
    /// (`Card/List#hosts`) when it has none.
    pub id: String,
    /// What happened: `press`, `change`, `select`, `submit`, `choose`,
    /// `open`, `close`, `cancel`, `error` or `copy`, the contract's
    /// events without their `on_`.
    pub event: &'static str,
    /// What its closure gets, as JSON: a number, text, a list. Null for
    /// none.
    pub value: serde_json::Value,
}

type Sink = Rc<dyn Fn(&ComponentEvent)>;

/// The contract's events, without their `on_`.
const CONTRACT_EVENTS: [&str; 10] = [
    "press", "change", "select", "submit", "choose", "open", "close", "cancel", "error", "copy",
];

/// Every event of every component below it, as well as each one's own
/// `on_event`: given with a [`Provider`](i3tui_kernel::Provider) at an
/// app's root, it's how the app hears all its components at once, to send
/// them to the host it's shown in, a log or a script.
#[derive(Clone)]
pub struct EventTap(Rc<dyn Fn(&ComponentEvent)>);

impl PartialEq for EventTap {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl EventTap {
    /// A tap calling `f` with each event.
    pub fn new(f: impl Fn(&ComponentEvent) + 'static) -> Self {
        Self(Rc::new(f))
    }
}

/// Where a component's [`ComponentEvent`]s go: the `on_event` closures
/// and `events_to` writers it was given.
#[derive(Clone, Default)]
pub struct Events(Rc<Vec<Sink>>);

impl PartialEq for Events {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Events {
    /// Sends each event to `sink` too.
    pub fn add(&mut self, sink: impl Fn(&ComponentEvent) + 'static) {
        let mut sinks: Vec<Sink> = self.0.iter().cloned().collect();
        sinks.push(Rc::new(sink));
        self.0 = Rc::new(sinks);
    }

    /// A sender for this render, saying its events come from `id`, else
    /// from the component's path.
    pub(crate) fn sender(&self, cx: &Cx, id: Option<&str>) -> Sender {
        let sinks = match cx.peek_context::<EventTap>() {
            Some(tap) => {
                let mut sinks: Vec<Sink> = self.0.iter().cloned().collect();
                sinks.push(tap.0);
                Rc::new(sinks)
            }
            None => Rc::clone(&self.0),
        };
        Sender {
            id: Rc::from(id.unwrap_or_else(|| cx.path())),
            sinks,
        }
    }
}

/// A component's event sinks and id, kept in its props.
#[derive(Clone, Default, PartialEq)]
pub struct Reporter {
    events: Events,
    id: Option<String>,
}

impl Reporter {
    /// A sender for this render's handlers.
    #[must_use]
    pub fn sender(&self, cx: &Cx) -> Sender {
        self.events.sender(cx, self.id.as_deref())
    }
}

/// Sends a component's events, from a handler.
#[derive(Clone)]
pub struct Sender {
    id: Rc<str>,
    sinks: Rc<Vec<Sink>>,
}

impl Sender {
    /// Whether anything hears its events.
    #[must_use]
    pub fn listening(&self) -> bool {
        !self.sinks.is_empty()
    }

    /// Tells each sink that `event`, one of the contract's, happened in
    /// `inner`, a component inside this one that's elsewhere (a linked
    /// program's): its id says this one's, then `inner`. An event the
    /// contract hasn't is left.
    #[cfg_attr(not(all(unix, feature = "terminal")), allow(dead_code))]
    pub(crate) fn send_inner(&self, inner: &str, event: &str, value: serde_json::Value) {
        let Some(event) = CONTRACT_EVENTS.iter().find(|known| **known == event) else {
            return;
        };
        let event = ComponentEvent {
            id: format!("{}/{inner}", self.id),
            event,
            value,
        };
        for sink in self.sinks.iter() {
            sink(&event);
        }
    }

    /// Tells each sink `event` happened, with `value`.
    pub fn send(&self, event: &'static str, value: impl serde::Serialize) {
        if self.sinks.is_empty() {
            return;
        }
        let event = ComponentEvent {
            id: self.id.to_string(),
            event,
            value: serde_json::to_value(value).unwrap_or_default(),
        };
        for sink in self.sinks.iter() {
            sink(&event);
        }
    }
}

/// The contract's options on a builder with a `common` field: `key`,
/// `hidden`, `id`, `autofocus`, `disabled`, `on_event` and `events_to`.
/// `common_options!(own events)` leaves the last two to a component that
/// has its own from before the contract.
#[macro_export]
macro_rules! common_options {
    () => {
        $crate::common_options!(own events);

        /// Gives each of its events, as one `ComponentEvent` for every
        /// component, to `f`: for scripts, logs and hosts.
        #[must_use]
        pub fn on_event(mut self, f: impl Fn(&$crate::ComponentEvent) + 'static) -> Self {
            self.common.events.add(f);
            self
        }

        /// Writes each of its events to `w` as a line of JSON:
        /// `{"id":"…","event":"change","value":3}`.
        #[must_use]
        pub fn events_to(mut self, w: impl std::io::Write + 'static) -> Self {
            let w = std::cell::RefCell::new(w);
            self.common.events.add(move |event| {
                if let Ok(line) = $crate::extend::serde_json::to_string(event) {
                    let mut w = w.borrow_mut();
                    let _ = writeln!(w, "{line}");
                    let _ = w.flush();
                }
            });
            self
        }
    };
    (own events) => {
        /// Its name: what its events say they come from, and its section,
        /// `[components.<id>]`, in the app config. Its path in the tree
        /// when none.
        #[must_use]
        pub fn id(mut self, id: impl Into<String>) -> Self {
            self.common.id = Some(id.into());
            self
        }

        /// Takes the focus as it first shows.
        #[must_use]
        pub fn autofocus(mut self, autofocus: bool) -> Self {
            self.common.autofocus = autofocus;
            self
        }

        /// Drawn dimmed, and takes no keys or clicks; Tab passes it.
        #[must_use]
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.common.disabled = if disabled {
                $crate::extend::Disabled::Covered
            } else {
                $crate::extend::Disabled::No
            };
            self
        }

        /// Keeps its state when its siblings move.
        #[must_use]
        pub fn key(mut self, key: impl Into<$crate::extend::Key>) -> Self {
            self.common.key = Some(key.into());
            self
        }

        /// Not drawn, and takes no room, when `hidden`. It keeps its state.
        #[must_use]
        pub fn hidden(mut self, hidden: bool) -> Self {
            self.common.hidden = hidden;
            self
        }
    };
}
pub(crate) use crate::common_options;

/// Elements as props, equal only to themselves: elements can't be
/// compared, so a component holding them renders again whenever its
/// parent gives it new ones.
#[derive(Clone, Default)]
pub(crate) struct Slot(pub(crate) Rc<Vec<Element>>);

impl PartialEq for Slot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Slot {
    pub(crate) fn new(children: Vec<Element>) -> Self {
        Self(Rc::new(children))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = Element> + '_ {
        self.0.iter().cloned()
    }
}

/// Where Tab takes a component that keeps its own `n` stops, from `at`.
/// Past either end Tab goes on out of it, as only a modal traps focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabTo {
    /// To this stop of its own.
    Stop(usize),
    /// Out, with this stop where the same way of Tab comes back in.
    Out(usize),
}

impl TabTo {
    /// Tab from `at` of `n` stops, forward or back.
    pub(crate) fn from(at: usize, n: usize, forward: bool) -> Self {
        let last = n.saturating_sub(1);
        match (forward, at.min(last)) {
            (true, at) if at < last => Self::Stop(at + 1),
            (true, _) => Self::Out(0),
            (false, 0) => Self::Out(last),
            (false, at) => Self::Stop(at - 1),
        }
    }
}

/// Calls `on` with `value`, if it's set.
pub(crate) fn fire<T: 'static>(on: Option<&Callback<T>>, value: T) {
    if let Some(on) = on {
        on.call(value);
    }
}

/// A move through a row of things, as the keys say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Back,
    On,
    First,
    Last,
}

/// The move `key` asks for: `h`/Left, `l`/Right, Home, End or `G`.
pub(crate) fn step(key: &KeyEvent) -> Option<Step> {
    if !(key.mods.is_empty() || key.mods == Mods::SHIFT) {
        return None;
    }
    match key.code {
        KeyCode::Char('h') | KeyCode::Left => Some(Step::Back),
        KeyCode::Char('l') | KeyCode::Right => Some(Step::On),
        KeyCode::Home => Some(Step::First),
        KeyCode::End | KeyCode::Char('G') => Some(Step::Last),
        _ => None,
    }
}

impl Step {
    /// Where index `at` of `len` goes, kept inside. At the end already,
    /// it's the component's edge.
    pub(crate) fn from(self, at: usize, len: usize) -> usize {
        let last = len.saturating_sub(1);
        let to = match self {
            Self::Back => at.saturating_sub(1),
            Self::On => (at + 1).min(last),
            Self::First => 0,
            Self::Last => last,
        };
        note_edge(at, to);
        to
    }
}

/// Says a move is at the component's edge when it goes from `at` to `to`
/// and that's no way at all, so the focus goes on through the tree.
pub(crate) fn note_edge(at: usize, to: usize) {
    if at == to {
        let _ = i3tui_kernel::Handled::edge();
    }
}

/// The move `key` asks for down a column: `k`/Up, `j`/Down, Home, End
/// or `G`.
pub(crate) fn line_step(key: &KeyEvent) -> Option<Step> {
    if !(key.mods.is_empty() || key.mods == Mods::SHIFT) {
        return None;
    }
    match key.code {
        KeyCode::Char('k') | KeyCode::Up => Some(Step::Back),
        KeyCode::Char('j') | KeyCode::Down => Some(Step::On),
        KeyCode::Home => Some(Step::First),
        KeyCode::End | KeyCode::Char('G') => Some(Step::Last),
        _ => None,
    }
}

/// A wheel notch that turns a control's value: `1` up, `-1` down. `None`
/// for anything else, and while the control hasn't focus, so the wheel
/// over a slider or a field you're only passing scrolls the page.
pub(crate) fn turned(focused: bool, mouse: &MouseEvent) -> Option<i8> {
    match mouse.kind {
        MouseKind::ScrollUp if focused => Some(1),
        MouseKind::ScrollDown if focused => Some(-1),
        _ => None,
    }
}

/// Whether `key` presses what has focus: Enter or Space.
pub(crate) fn is_press(key: &KeyEvent) -> bool {
    key.mods.is_empty() && matches!(key.code, KeyCode::Enter | KeyCode::Char(' '))
}

/// Whether `key` is the plain character `c`.
pub(crate) fn is_char(key: &KeyEvent, c: char) -> bool {
    key.code == KeyCode::Char(c) && (key.mods.is_empty() || key.mods == Mods::SHIFT)
}

/// `el`, running `f` when it's clicked.
pub(crate) fn clicked(el: Element, f: impl Fn() + 'static) -> Element {
    el.on_click(move |mouse: &MouseEvent| {
        if mouse.kind == MouseKind::Down {
            f();
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

/// Frames of `every` since the kernel started, for what moves. Asks for
/// a tick only while it moves: still, it's always frame 0. Call it in a
/// component of its own, so what doesn't move never ticks.
pub(crate) fn use_frame(cx: &mut Cx, every: Duration, still: bool) -> u64 {
    let every = every.max(Duration::from_millis(1));
    let now = cx.use_tick_when(every, !still);
    if still {
        0
    } else {
        u64::try_from(now.as_millis() / every.as_millis()).unwrap_or(0)
    }
}

/// Writes `text` at `x`, `y` in at most `room` cells, only where it's
/// inside `area` and the buffer. Gives the cells written.
pub fn put(
    buf: &mut Buffer,
    area: Rect,
    x: u16,
    y: u16,
    text: &str,
    room: u16,
    style: Style,
) -> u16 {
    let inside = area.intersection(buf.area);
    if !inside.contains(Position::new(x, y)) {
        return 0;
    }
    let room = room.min(inside.right() - x);
    // A number cut short reads as another number, `-0.42` as `-0`, so one
    // with no room for all of it is written shorter (fewer places, then
    // `k`, `M`), or as `…`, and text cut inside one ends before it.
    let refit;
    let text = if width(text) <= room {
        text
    } else if room > 0 && numeric(text) {
        refit = shorter_number(text, room);
        &refit
    } else {
        unsplit(text, room)
    };
    CellStr::new(text).draw(buf, (x, y), room, style).get()
}

/// [`put`] on a canvas: writes `text` at local `x`, `y` in at most
/// `room` cells, a number too wide written shorter. Gives the cells
/// written.
pub(crate) fn write(
    c: &mut Canvas<'_>,
    (x, y): (u16, u16),
    text: &str,
    room: u16,
    style: Style,
) -> u16 {
    let area = c.area();
    if x >= area.width || y >= area.height {
        return 0;
    }
    let room = room.min(area.width - x);
    let refit;
    let text = if width(text) <= room {
        text
    } else if room > 0 && numeric(text) {
        refit = shorter_number(text, room);
        &refit
    } else {
        unsplit(text, room)
    };
    c.text((x, y), &CellStr::new(text), style).get()
}

/// `text`, a number as drawn ([`numeric`]), written again in `room`
/// cells by [`num::fit`]: rounded to fewer places or put in thousands,
/// never cut. A `%` after it stays.
fn shorter_number(text: &str, room: u16) -> String {
    let text = text.trim();
    let (body, percent) = match text.strip_suffix('%') {
        Some(body) => (body, "%"),
        None => (text, ""),
    };
    let (body, scale) = match body.char_indices().next_back() {
        Some((at, unit @ ('k' | 'M' | 'G' | 'T' | 'P' | 'E'))) => {
            let power = "kMGTPE".find(unit).unwrap_or(0) + 1;
            (&body[..at], 1000f64.powi(i32::try_from(power).unwrap_or(1)))
        }
        _ => (body, 1.0),
    };
    let plain: String = body
        .chars()
        .filter(|c| *c != ',')
        .map(|c| if c == '\u{2212}' { '-' } else { c })
        .collect();
    // Bytes: the places are ASCII digits, a byte each.
    #[allow(clippy::disallowed_methods)]
    let places = plain.split_once('.').map_or(0, |(_, after)| after.len());
    let room = usize::from(room).saturating_sub(width(percent).count());
    match plain.parse::<f64>() {
        Ok(value) if room > 0 => {
            let places = if scale > 1.0 { 1 } else { places };
            let fitted = num::fit(value * scale, places, room);
            if fitted == "…" {
                fitted
            } else {
                format!("{fitted}{percent}")
            }
        }
        _ => "…".to_owned(),
    }
}

/// The longest start of `text` in `room` cells that doesn't end inside a
/// number.
fn unsplit(text: &str, room: u16) -> &str {
    let in_number = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | '%');
    let (kept, rest) = CellStr::new(text).split(room);
    let kept = kept.as_str();
    let split = kept.chars().next_back().is_some_and(in_number)
        && rest.chars().next().is_some_and(in_number);
    if split {
        kept.trim_end_matches(in_number)
    } else {
        kept
    }
}

/// Whether `text` is a number as drawn: a sign, digits with `.` or `,`,
/// and at most one unit or `%` after, like `-0.42`, `1,204`, `3.1k`.
pub(crate) fn numeric(text: &str) -> bool {
    let text = text.trim();
    let body = text.strip_prefix(['-', '+', '−']).unwrap_or(text);
    let body = body
        .strip_suffix(['%', 'k', 'M', 'G', 'T', 'P', 'E'])
        .unwrap_or(body);
    body.chars().any(|c| c.is_ascii_digit())
        && body
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

/// How a piece gives way when its row is too short.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shrink {
    /// It keeps its width, and what's past the edge is cut off.
    #[default]
    No,
    /// Cut at the end with `…`.
    End,
    /// Cut with `…` before its extension, so `name….rs` still says
    /// what kind of file it is.
    KeepExt,
}

/// Writes `text` in `room` cells, cut with `…` the way `shrink` says
/// when it's wider. Gives the cells written.
pub(crate) fn put_fit(
    buf: &mut Buffer,
    area: Rect,
    (x, y): (u16, u16),
    text: &str,
    room: u16,
    shrink: Shrink,
    style: Style,
) -> u16 {
    if width(text) <= room || shrink == Shrink::No || room == 0 || numeric(text) {
        return put(buf, area, x, y, text, room, style);
    }
    let ext = match shrink {
        Shrink::KeepExt => text
            .rfind('.')
            .filter(|at| *at > 0)
            .map(|at| &text[at..])
            .filter(|ext| width(ext).get() + 2 <= room),
        _ => None,
    };
    let ext = ext.unwrap_or("");
    let keep = room - 1 - width(ext).get();
    let mut used = put(
        buf,
        area,
        x,
        y,
        CellStr::new(text).cut(keep).as_str(),
        keep,
        style,
    );
    used += put(buf, area, x + used, y, "…", 1, style);
    used + put(
        buf,
        area,
        x + used,
        y,
        CellStr::new(ext).last(width(ext).get()).as_str(),
        width(ext).get(),
        style,
    )
}

/// [`put_fit`] on a canvas, at local `x`, `y`.
pub(crate) fn write_fit(
    c: &mut Canvas<'_>,
    (x, y): (u16, u16),
    text: &str,
    room: u16,
    shrink: Shrink,
    style: Style,
) -> u16 {
    if width(text) <= room || shrink == Shrink::No || room == 0 || numeric(text) {
        return write(c, (x, y), text, room, style);
    }
    let ext = match shrink {
        Shrink::KeepExt => text
            .rfind('.')
            .filter(|at| *at > 0)
            .map(|at| &text[at..])
            .filter(|ext| width(ext).get() + 2 <= room),
        _ => None,
    };
    let ext = ext.unwrap_or("");
    let keep = room - 1 - width(ext).get();
    let cut = CellStr::new(text).cut(keep);
    let mut used = write(c, (x, y), cut.as_str(), keep, style);
    used += write(c, (x + used, y), "…", 1, style);
    let tail = CellStr::new(ext).last(width(ext).get());
    used + write(c, (x + used, y), tail.as_str(), width(ext).get(), style)
}

/// A box's lines as look.md draws them: thin lines and sharp corners,
/// each corner the line's colour lifted halfway to white.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Outline {
    /// Corners top-left, top-right, bottom-left, bottom-right, then the
    /// across and down lines.
    pub(crate) glyphs: [&'static str; 6],
    pub(crate) lines: Style,
    pub(crate) corners: Style,
}

impl Outline {
    /// Lines in `lines`, with bright corners.
    pub(crate) fn new(skin: &Skin, glyphs: [&'static str; 6], lines: Style) -> Self {
        let corners = match lines.fg {
            Some(colour) if !skin.look.plain => lines.fg(skin.theme().lifted(colour)),
            _ => lines,
        };
        Self {
            glyphs,
            lines,
            corners,
        }
    }

    /// A fixed container's lines: `colour` blended most of the way into
    /// the ground, so they sit back.
    pub(crate) fn container(skin: &Skin, glyphs: [&'static str; 6], colour: Color) -> Self {
        Self::new(skin, glyphs, skin.ink(skin.theme().blended(colour)))
    }

    /// A focused container's lines, in `focused` green.
    pub(crate) fn focused(skin: &Skin, glyphs: [&'static str; 6]) -> Self {
        Self::new(skin, glyphs, skin.ink(skin.role(Role::Focused)))
    }

    /// Draws the box around the edge of `c`. A box one line tall draws
    /// only its top.
    pub(crate) fn draw(&self, c: &mut Canvas<'_>) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        let [tl, tr, bl, br, across, down] = self.glyphs;
        let (right, bottom) = (area.width - 1, area.height - 1);
        for x in 0..=right {
            c.cell((x, 0), across, self.lines);
            if bottom > 0 {
                c.cell((x, bottom), across, self.lines);
            }
        }
        for y in 0..=bottom {
            c.cell((0, y), down, self.lines);
            c.cell((right, y), down, self.lines);
        }
        c.cell((0, 0), tl, self.corners);
        c.cell((right, 0), tr, self.corners);
        if bottom > 0 {
            c.cell((0, bottom), bl, self.corners);
            c.cell((right, bottom), br, self.corners);
        }
    }
}

/// Where a row's content sits when it's narrower than the row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Align {
    #[default]
    Start,
    Center,
    End,
}

impl Align {
    /// How far content `used` cells wide moves in, of `room`.
    fn offset(self, used: u16, room: u16) -> u16 {
        let left = room.saturating_sub(used);
        match self {
            Self::Start => 0,
            Self::Center => left / 2,
            Self::End => left,
        }
    }
}

/// One piece of a [`Strip`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seg {
    text: String,
    style: Style,
    shrink: Shrink,
}

/// One row of styled pieces: the leaf most components draw with. When
/// the row is short, the first piece that shrinks gives way first, and
/// what still doesn't fit is cut at the right edge.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Strip {
    segs: Vec<Seg>,
    ground: Option<Style>,
    focus: Option<Style>,
}

impl Strip {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Adds a piece that keeps its width.
    pub(crate) fn seg(self, text: impl Into<String>, style: Style) -> Self {
        self.piece(text, style, Shrink::No)
    }

    /// Adds a piece that gives way with `…`.
    pub(crate) fn fit(self, text: impl Into<String>, style: Style) -> Self {
        self.piece(text, style, Shrink::End)
    }

    pub(crate) fn piece(mut self, text: impl Into<String>, style: Style, shrink: Shrink) -> Self {
        self.segs.push(Seg {
            text: text.into(),
            style,
            shrink,
        });
        self
    }

    /// A style over the whole row, under the pieces.
    pub(crate) fn ground(mut self, style: Style) -> Self {
        self.ground = Some(style);
        self
    }

    /// A style laid over every piece while it has focus.
    pub(crate) fn focus(mut self, style: Style) -> Self {
        self.focus = Some(style);
        self
    }

    fn used(&self) -> u16 {
        self.segs
            .iter()
            .fold(0u16, |sum, seg| sum.saturating_add(width(&seg.text).get()))
    }
}

impl Draw for Strip {
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        let focus = self.focus.filter(|_| cx.focused());
        let lay = |style: Style| focus.map_or(style, |f| style.patch(f));
        if let Some(ground) = self.ground {
            c.style(area, lay(ground));
        }
        let used = self.used();
        let mut over = used.saturating_sub(area.width);
        let mut x = 0;
        for seg in &self.segs {
            let room = area.width.saturating_sub(x);
            if room == 0 {
                break;
            }
            let wide = width(&seg.text).get();
            let fits = if seg.shrink != Shrink::No && over > 0 {
                let keep = wide.saturating_sub(over);
                over = 0;
                keep
            } else {
                wide
            };
            let style = lay(seg.style);
            x += write_fit(c, (x, 0), &seg.text, fits.min(room), seg.shrink, style);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: self.used(),
            height: 1,
        })
    }
}

impl From<Strip> for Element {
    fn from(strip: Strip) -> Self {
        i3tui_kernel::leaf(strip)
    }
}

/// A ground of one style over its whole rect, like a footer's band.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fill(pub(crate) Style);

impl Draw for Fill {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        c.style(c.area(), self.0);
    }
}

impl From<Fill> for Element {
    fn from(fill: Fill) -> Self {
        i3tui_kernel::leaf(fill)
    }
}

/// Marks the child of a [`Flow`] that takes the room the others leave,
/// and gives it back first when the row is short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Grow;

/// Children side by side at the widths they measure, `gap` cells apart.
/// Wrapped, a child that doesn't fit starts the next line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flow {
    pub(crate) gap: u16,
    pub(crate) align: Align,
    pub(crate) wrap: bool,
}

impl Flow {
    pub(crate) fn row(gap: u16) -> Self {
        Self {
            gap,
            ..Self::default()
        }
    }

    pub(crate) fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub(crate) fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// `children` in a stack placed by this flow.
    pub(crate) fn of(self, children: impl IntoIterator<Item = Element>) -> Element {
        Element::from(children.into_iter().fold(Stack::new(), Stack::child)).layout(self)
    }

    /// Each shown child's size, `None` for a hidden one.
    fn sizes(children: &mut Children<'_>, max: Size) -> Vec<Option<Size>> {
        let limits = Limits {
            min: Size::default(),
            max,
        };
        (0..children.len())
            .map(|i| (!children.hidden(i)).then(|| children.measure(i, limits)))
            .collect()
    }

    /// The children on each line, as ranges of indices, for `room` cells.
    fn lines(self, sizes: &[Option<Size>], room: u16) -> Vec<(usize, usize)> {
        let mut lines = Vec::new();
        let (mut start, mut used, mut any) = (0, 0u16, false);
        for (i, size) in sizes.iter().enumerate() {
            let Some(size) = size else { continue };
            let next = if any {
                used.saturating_add(self.gap).saturating_add(size.width)
            } else {
                size.width
            };
            if self.wrap && any && next > room {
                lines.push((start, i));
                start = i;
                used = size.width;
            } else {
                used = next;
            }
            any = true;
        }
        lines.push((start, sizes.len()));
        lines
    }

    /// Cells the shown children of `from..to` take, gaps included, and
    /// the tallest of them.
    fn span(self, sizes: &[Option<Size>], (from, to): (usize, usize)) -> (u16, u16) {
        let shown = sizes[from..to].iter().flatten();
        let count = u16::try_from(shown.clone().count()).unwrap_or(u16::MAX);
        let width = shown
            .clone()
            .fold(0u16, |sum, s| sum.saturating_add(s.width))
            .saturating_add(self.gap.saturating_mul(count.saturating_sub(1)));
        let height = shown.map(|s| s.height).max().unwrap_or(0);
        (width, height)
    }
}

impl Layout for Flow {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let sizes = Self::sizes(children, limits.max);
        let mut size = Size::default();
        for line in self.lines(&sizes, limits.max.width) {
            let (width, height) = self.span(&sizes, line);
            size.width = size.width.max(width);
            size.height = size.height.saturating_add(height);
        }
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let sizes = Self::sizes(
            children,
            Size {
                width: area.width,
                height: area.height,
            },
        );
        let mut rects = vec![Rect::ZERO; sizes.len()];
        let mut y = area.y;
        for line in self.lines(&sizes, area.width) {
            let (used, height) = self.span(&sizes, line);
            let grow = (line.0..line.1)
                .find(|i| sizes[*i].is_some() && children.hint::<Grow>(*i).is_some());
            let (mut x, give, take) = match grow {
                Some(_) => (
                    area.x,
                    area.width.saturating_sub(used),
                    used.saturating_sub(area.width),
                ),
                None => (area.x + self.align.offset(used, area.width), 0, 0),
            };
            let height = if self.wrap { height } else { area.height };
            for i in line.0..line.1 {
                let Some(size) = sizes[i] else { continue };
                let wide = if Some(i) == grow {
                    (size.width + give).saturating_sub(take)
                } else {
                    size.width
                };
                rects[i] = Rect::new(x, y, wide, height);
                x = x.saturating_add(wide).saturating_add(self.gap);
            }
            y = y.saturating_add(height);
        }
        out.extend(rects);
    }
}

/// A value a leaf writes as it draws and a handler reads, like where the
/// leaf was drawn. Equal only to itself, so a new one draws again.
#[derive(Debug, Default)]
pub(crate) struct Shared<T: Copy>(Rc<Cell<T>>);

impl<T: Copy> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T: Copy> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: Copy> Shared<T> {
    pub(crate) fn get(&self) -> T {
        self.0.get()
    }

    pub(crate) fn set(&self, value: T) {
        self.0.set(value);
    }
}

/// A prop the component also moves itself, like the tab shown: the
/// state follows the prop whenever the prop changes, and stays where
/// the component put it otherwise.
pub(crate) fn use_follow<T: Clone + PartialEq + 'static>(cx: &mut Cx, prop: &T) -> State<T> {
    let state = cx.use_state(|| prop.clone());
    let seen = cx.use_ref(|| prop.clone());
    if *seen.borrow() != *prop {
        *seen.borrow_mut() = prop.clone();
        state.set(prop.clone());
    }
    state
}

/// [`use_follow`], and what a host sets of the component through a
/// [`Remote`] too, read with `read`: the state follows whichever changed
/// last, the prop or the host's value.
pub(crate) fn use_follow_remote<T: Clone + PartialEq + 'static>(
    cx: &mut Cx,
    prop: &T,
    read: impl Fn(&serde_json::Value) -> Option<T>,
) -> State<T> {
    let state = use_follow(cx, prop);
    let remote = cx.use_lent::<RemoteValue>();
    let seen = cx.use_ref(|| 0u64);
    if let Some(remote) = remote
        && remote.seq != *seen.borrow()
    {
        *seen.borrow_mut() = remote.seq;
        if let Some(value) = read(&remote.value) {
            state.set(value);
        }
    }
    state
}

/// Text a host set, the first render after each set: for a component
/// with an editor of its own. A hook: call it at the top of a render.
pub(crate) fn use_remote_text(cx: &mut Cx) -> Option<String> {
    let remote = cx.use_lent::<RemoteValue>();
    let seen = cx.use_ref(|| 0u64);
    let remote = remote.filter(|r| r.seq != *seen.borrow())?;
    *seen.borrow_mut() = remote.seq;
    Some(match &remote.value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    })
}

/// A host's value as a place in a list: a whole number.
pub(crate) fn remote_index(value: &serde_json::Value) -> Option<usize> {
    value.as_u64().and_then(|n| usize::try_from(n).ok())
}

/// Children one under another, each as tall as it measures and as wide
/// as the column. A child marked [`Grow`] takes the rows the others
/// leave, and gives them back first when the column is short.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Column;

impl Column {
    /// `children` in a stack placed by a column.
    pub(crate) fn of(children: impl IntoIterator<Item = Element>) -> Element {
        Element::from(children.into_iter().fold(Stack::new(), Stack::child)).layout(Self)
    }

    fn heights(children: &mut Children<'_>, max: Size) -> Vec<u16> {
        let limits = Limits {
            min: Size::default(),
            max,
        };
        (0..children.len())
            .map(|i| {
                if children.hidden(i) {
                    0
                } else {
                    children.measure(i, limits).height
                }
            })
            .collect()
    }
}

impl Layout for Column {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let item = Limits {
            min: Size::default(),
            max: limits.max,
        };
        let mut size = Size::default();
        for i in 0..children.len() {
            if children.hidden(i) {
                continue;
            }
            let child = children.measure(i, item);
            size.width = size.width.max(child.width);
            size.height = size.height.saturating_add(child.height);
        }
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let heights = Self::heights(
            children,
            Size {
                width: area.width,
                height: area.height,
            },
        );
        let used = heights.iter().fold(0u16, |sum, h| sum.saturating_add(*h));
        let grow = (0..children.len())
            .find(|i| !children.hidden(*i) && children.hint::<Grow>(*i).is_some());
        let mut y = area.y;
        for (i, h) in heights.iter().enumerate() {
            let h = if Some(i) == grow {
                (h + area.height.saturating_sub(used))
                    .saturating_sub(used.saturating_sub(area.height))
            } else {
                *h
            };
            let h = h.min(area.bottom().saturating_sub(y));
            out.push(Rect::new(area.x, y, area.width, h));
            y = y.saturating_add(h);
        }
    }
}

/// Text wrapped to its width, cut with `…` past `max_lines`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Para {
    text: String,
    style: Style,
    max_lines: u16,
}

impl Para {
    pub(crate) fn new(text: impl Into<String>, style: Style) -> Self {
        Self {
            text: text.into(),
            style,
            max_lines: u16::MAX,
        }
    }

    pub(crate) fn max_lines(mut self, n: u16) -> Self {
        self.max_lines = n.max(1);
        self
    }

    fn lines(&self, cells: u16) -> Vec<String> {
        let mut lines: Vec<String> = CellStr::new(&self.text)
            .wrap(cells)
            .map(String::from)
            .collect();
        let max = usize::from(self.max_lines);
        if lines.len() > max {
            lines.truncate(max);
            if let Some(last) = lines.last_mut() {
                *last = CellStr::new(last).fit(cells).into_string();
            }
        }
        lines
    }
}

impl Draw for Para {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let area = c.area();
        for (line, y) in self.lines(area.width).iter().zip(0..area.height) {
            write(c, (0, y), line, area.width, self.style);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let lines = self.lines(limits.max.width);
        let wide = lines.iter().map(|l| width(l).get()).max().unwrap_or(0);
        limits.clamp(Size {
            width: wide,
            height: u16::try_from(lines.len()).unwrap_or(u16::MAX),
        })
    }
}

impl From<Para> for Element {
    fn from(para: Para) -> Self {
        i3tui_kernel::leaf(para)
    }
}

/// A line down its whole rect, like the divider beside vertical tabs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VLine(pub(crate) Style);

impl Draw for VLine {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        for y in 0..c.area().height {
            c.cell((0, y), "│", self.0);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: 1,
            height: 1,
        })
    }
}

impl From<VLine> for Element {
    fn from(line: VLine) -> Self {
        i3tui_kernel::leaf(line)
    }
}

/// A line across its whole rect, thin, as under a row of tabs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HLine(pub(crate) Style);

impl Draw for HLine {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        for x in 0..c.area().width {
            c.cell((x, 0), "─", self.0);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 1,
        })
    }
}

impl From<HLine> for Element {
    fn from(line: HLine) -> Self {
        i3tui_kernel::leaf(line)
    }
}

/// Its one child at most this many cells wide, at the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cap(pub(crate) u16);

impl Cap {
    /// `child` at most `cells` wide.
    pub(crate) fn of(cells: u16, child: Element) -> Element {
        Element::from(Stack::new().child(child)).layout(Self(cells))
    }

    /// `child` at most `cells` wide, or as wide as it's given. It's
    /// wrapped either way, so a change of cap doesn't mount it again and
    /// lose its focus.
    pub(crate) fn upto(cells: Option<u16>, child: Element) -> Element {
        Self::of(cells.unwrap_or(u16::MAX), child)
    }
}

impl Layout for Cap {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let max = Size {
            width: limits.max.width.min(self.0),
            height: limits.max.height,
        };
        let size = children.measure(
            0,
            Limits {
                min: Size::default(),
                max,
            },
        );
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(
            area.x,
            area.y,
            area.width.min(self.0),
            area.height,
        ));
    }
}

/// Its first child when there are at least this many cells across, else
/// its second. The other gets no room, so Tab passes over it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ByWidth {
    cells: u16,
    /// Set to whether the second one was placed, for a handler to read.
    narrow: Option<Shared<bool>>,
}

impl ByWidth {
    /// `wide` from `cells` across, `narrow` below.
    pub(crate) fn of(cells: u16, wide: Element, narrow: Element) -> Element {
        Self::watched(cells, wide, narrow, None)
    }

    /// Like [`ByWidth::of`], writing to `flag` which one it placed.
    pub(crate) fn watched(
        cells: u16,
        wide: Element,
        narrow: Element,
        flag: Option<Shared<bool>>,
    ) -> Element {
        Element::from(Stack::new().child(wide).child(narrow)).layout(Self {
            cells,
            narrow: flag,
        })
    }

    fn pick(&self, room: u16) -> usize {
        usize::from(room < self.cells)
    }
}

impl Layout for ByWidth {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let i = self.pick(limits.max.width);
        let size = children.measure(
            i,
            Limits {
                min: Size::default(),
                max: limits.max,
            },
        );
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let i = self.pick(area.width);
        if let Some(flag) = &self.narrow {
            flag.set(i == 1);
        }
        for n in 0..2 {
            out.push(if n == i {
                area
            } else {
                Rect::new(area.x, area.y, 0, 0)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;

    use super::{Shrink, numeric, put, put_fit};

    #[test]
    fn a_number_is_never_cut_into_another() {
        for text in ["-0.42", "1,204", "3.1k", "+12%", "7"] {
            assert!(numeric(text), "{text}");
        }
        for text in ["1/11", "12:00", "2026-12-19", "v0.9", "", "-", "a1"] {
            assert!(!numeric(text), "{text}");
        }
        let area = Rect::new(0, 0, 10, 1);
        let drawn = |text: &str, room: u16| {
            let mut buf = Buffer::empty(area);
            put(&mut buf, area, 0, 0, text, room, Style::new());
            (0..10)
                .map(|x| buf[(x, 0)].symbol().to_owned())
                .collect::<String>()
                .trim_end()
                .to_owned()
        };
        // Rounded or put in thousands, never cut to `-0.` or `1234`.
        assert_eq!(drawn("-0.42", 4), "-0.4");
        assert_eq!(drawn("-0.42", 3), "0");
        assert_eq!(drawn("123456.78", 6), "123457");
        assert_eq!(drawn("1,234,567", 5), "1.2M");
        assert_eq!(drawn("12.5%", 3), "12%");
        assert_eq!(drawn("123456", 1), "…");
        let mut buf = Buffer::empty(area);
        put_fit(
            &mut buf,
            area,
            (0, 0),
            "-1234.5",
            3,
            Shrink::End,
            Style::new(),
        );
        let shown: String = (0..4).map(|x| buf[(x, 0)].symbol().to_owned()).collect();
        assert_eq!(shown, "-1k ");
    }
}
