//! The runtime's components: the units panel, a unit's detail, the
//! source badge, the bar's failed count and a script run. See
//! docs/components/units-panel.md and the pages beside it.

use std::time::Duration;

use i3tui_kernel::{Cx, Element, Handled, KeyAction, KeyCode, Stack, Text, component, element};
use i3tui_runtime::{Link, RunId, State, Stream, UnitInfo, UseRuntime};
use i3tui_theme::Variant;
use serde_json::{Value, json};

use crate::base::{Column, Common, Grow, Skin, Strip, bold, clicked, common_options, focus_style};
use crate::layer::Edge;
use crate::{
    Action, Button, Column as TableColumn, LogView, Offcanvas, Progress, Sparks, StreamTable,
    Toast, use_toasts,
};

/// How long a unit's been up, the way the panel writes it: `12s`,
/// `3m 12s`, `2h 05m`, `3d 4h`.
#[must_use]
pub fn uptime(up: Duration) -> String {
    let s = up.as_secs();
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {:02}s", s / 60, s % 60),
        3600..86_400 => format!("{}h {:02}m", s / 3600, s / 60 % 60),
        _ => format!("{}d {}h", s / 86_400, s / 3600 % 24),
    }
}

/// The colour of a unit's state on a chip.
const fn state_variant(info: &UnitInfo) -> Variant {
    match info.state {
        State::Running => Variant::Success,
        State::Starting | State::Stopping => Variant::Info,
        State::Failed if info.retrying => Variant::Warning,
        State::Failed => Variant::Danger,
        State::Stopped => Variant::Secondary,
    }
}

/// A unit's state as a chip says it: `failed, retrying` while it waits
/// to start again.
fn state_word(info: &UnitInfo) -> String {
    if info.state == State::Failed && info.retrying {
        "retrying".to_owned()
    } else {
        info.state.name().to_owned()
    }
}

/// The panel's row of a unit.
fn row(info: &UnitInfo) -> Value {
    let mut row = json!({
        "key": info.name,
        "unit": info.name,
        "kind": info.kind.name(),
        "state": state_word(info),
        "up": info.uptime.map(uptime).unwrap_or_default(),
        "restarts": info.restarts,
        "users": info.users.join(", "),
    });
    match info.state {
        State::Failed => row["highlight"] = json!("warn"),
        State::Starting | State::Stopping => row["highlight"] = json!("info"),
        _ => {}
    }
    row
}

/// Every unit of the runtime in a `StreamTable`: its kind, state, up time,
/// restarts and the components that use it, grouped by kind. Its actions
/// start, stop, restart and reload a unit, and `l` or Enter opens its
/// [`UnitDetail`] in a panel at the right.
pub struct UnitsPanel {
    props: PanelProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct PanelProps {
    title: String,
    open: Option<String>,
}

impl Default for UnitsPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl UnitsPanel {
    /// The panel of the runtime above.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: PanelProps {
                title: "Units".to_owned(),
                open: None,
            },
            common: Common::default(),
        }
    }

    /// The title on its bar. `Units` by default.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = title.into();
        self
    }

    /// Opens the detail of `unit` as it mounts, as the docs' picture does.
    #[must_use]
    pub fn open(mut self, unit: impl Into<String>) -> Self {
        self.props.open = Some(unit.into());
        self
    }

    common_options!();
}

impl From<UnitsPanel> for Element {
    fn from(panel: UnitsPanel) -> Self {
        panel.common.apply(component(units_panel, panel.props))
    }
}

fn units_panel(cx: &mut Cx, props: &PanelProps) -> Element {
    let rt = cx.use_runtime();
    // The up time column counts on.
    cx.use_tick(Duration::from_secs(1));
    let start = props.open.clone();
    let open = cx.use_state(move || start);
    let rows: Vec<Value> = rt.units().iter().map(row).collect();
    let on_rt = rt.clone();
    let table = StreamTable::new([
        TableColumn::new("Unit").fill(),
        TableColumn::new("Kind").width(8).priority(3),
        TableColumn::new("State").width(10),
        TableColumn::new("Up").width(8).priority(2),
        TableColumn::number("Restarts").width(8).priority(2),
        TableColumn::new("Users").priority(4),
    ])
    .rows(rows)
    .title(props.title.clone())
    .group_by("kind")
    .action('s', Action::new("Start"))
    .action('x', Action::new("Stop"))
    .action('r', Action::new("Restart"))
    .action('u', Action::new("Reload").when("kind", "plug-in"))
    .action('l', Action::new("Logs"))
    .on_event(move |event| {
        let Some(name) = event.row.as_deref() else {
            return;
        };
        let unit = on_rt.unit(name);
        match (event.event.as_str(), event.action.as_deref()) {
            ("action", Some("s")) => unit.start(),
            ("action", Some("x")) => unit.stop(),
            ("action", Some("r")) => unit.restart(),
            ("action", Some("u")) => unit.reload(),
            ("action", Some("l")) | ("pick", _) => open.set(Some(name.to_owned())),
            _ => {}
        }
    });
    let shown = open.get();
    let detail = Offcanvas::new(match &shown {
        Some(name) => Element::from(UnitDetail::new(name.clone())),
        None => Text::new("").into(),
    })
    .title(shown.clone().unwrap_or_default())
    .edge(Edge::Right)
    .width(72)
    .open(shown.is_some())
    .on_close(move || open.set(None));
    Stack::new().child(table).child(detail).into()
}

/// One unit up close: its state and health, a Sparks of its output rate,
/// its config section, its restart history and a Log view of its output.
pub struct UnitDetail {
    props: DetailProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct DetailProps {
    name: String,
}

impl UnitDetail {
    /// The detail of the unit `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            props: DetailProps { name: name.into() },
            common: Common::default(),
        }
    }

    common_options!();
}

impl From<UnitDetail> for Element {
    fn from(detail: UnitDetail) -> Self {
        detail.common.apply(component(unit_detail, detail.props))
    }
}

/// How many history events the detail shows, the newest.
const HISTORY: usize = 5;

fn unit_detail(cx: &mut Cx, props: &DetailProps) -> Element {
    let skin = Skin::of(cx);
    let rt = cx.use_runtime();
    cx.use_tick(Duration::from_secs(1));
    let unit = rt.unit(&props.name);
    let Some(info) = unit.info() else {
        return Strip::new()
            .fit(format!("no unit {}", props.name), skin.muted())
            .into();
    };
    let mut health = Strip::new()
        .seg(format!("{} ", info.name), skin.text().patch(bold()))
        .seg(format!("{}  ", info.kind), skin.muted())
        .seg(
            format!(" {} ", state_word(&info)),
            skin.block(chip_colour(&skin, state_variant(&info))),
        );
    if let Some(up) = info.uptime {
        health = health.seg(format!("  up {}", uptime(up)), skin.text());
    }
    health = health.seg(format!("  {} restarts", info.restarts), skin.text());
    if let Some(exit) = &info.last_exit {
        health = health.fit(format!("  last {exit}"), skin.muted());
    }
    let mut rows: Vec<Element> = vec![health.into()];
    if !info.spec.description.is_empty() {
        rows.push(
            Strip::new()
                .fit(info.spec.description.clone(), skin.muted())
                .into(),
        );
    }
    rows.push(
        Sparks::new(
            info.rate_history
                .iter()
                .map(|n| n.get())
                .collect::<Vec<_>>(),
        )
        .label("lines/s")
        .last_value(true)
        .into(),
    );
    rows.push(heading(&skin, "Config"));
    if info.spec.section.trim().is_empty() {
        rows.push(Strip::new().fit("set up in code", skin.muted()).into());
    }
    for line in info
        .spec
        .section
        .lines()
        .filter(|line| !line.trim().is_empty())
    {
        rows.push(Strip::new().fit(line.to_owned(), skin.text()).into());
    }
    rows.push(heading(&skin, "History"));
    if info.history.is_empty() {
        rows.push(Strip::new().fit("nothing yet", skin.muted()).into());
    }
    let older = info.history.len().saturating_sub(HISTORY);
    for event in info.history.iter().skip(older) {
        rows.push(
            Strip::new()
                .seg(format!("{:>8} ago  ", uptime(event.ago)), skin.muted()) // ascii: a time
                .fit(event.what.clone(), skin.text())
                .into(),
        );
    }
    let lines: Vec<String> = unit
        .logs()
        .into_iter()
        .map(|line| match line.stream {
            Stream::System => format!("-- {}", line.text),
            Stream::Out | Stream::Err => line.text,
        })
        .collect();
    rows.push(Element::from(LogView::new(lines).title("Log").follow(true)).hint(Grow));
    Column::of(rows)
}

fn heading(skin: &Skin, text: &str) -> Element {
    Strip::new()
        .seg(text.to_owned(), skin.text().patch(bold()))
        .into()
}

/// A chip's ground: the shade for Secondary, else the variant's colour.
fn chip_colour(skin: &Skin, variant: Variant) -> ratatui_core::style::Color {
    match variant {
        Variant::Secondary => skin.shade(),
        v => skin.variant(v),
    }
}

/// The widest a source badge gets: `disconnected` with a space either
/// side.
pub(crate) const BADGE_MOST: u16 = 14;

/// A small chip any component fed by a unit can show: `live`,
/// `restarting` or `disconnected`, from the unit's state. Enter or a click
/// opens the unit's [`UnitDetail`].
pub struct SourceBadge {
    props: SourceProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct SourceProps {
    unit: String,
}

impl SourceBadge {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new(
        "open",
        &["Enter", "Space"],
        "open or close the unit's detail",
    )];

    /// The badge of the unit `unit`.
    #[must_use]
    pub fn new(unit: impl Into<String>) -> Self {
        Self {
            props: SourceProps { unit: unit.into() },
            common: Common::default(),
        }
    }

    common_options!();
}

impl From<SourceBadge> for Element {
    fn from(badge: SourceBadge) -> Self {
        badge.common.apply(element(imp::SourceBadge, badge.props))
    }
}

fn source_badge(cx: &mut Cx, props: &SourceProps) -> Element {
    let skin = Skin::of(cx);
    let rt = cx.use_runtime();
    let open = cx.use_state(|| false);
    let link = rt
        .unit(&props.unit)
        .info()
        .map_or(Link::Disconnected, |info| info.link());
    let variant = match link {
        Link::Live => Variant::Success,
        Link::Restarting => Variant::Warning,
        Link::Disconnected => Variant::Danger,
    };
    #[cfg(test)]
    if crate::sourced::hidden() {
        return crate::sourced::Ghost(i3tui_text::cells::width(link.word()).get() + 2).into();
    }
    let chip = Element::from(
        Strip::new()
            .seg(
                format!(" {} ", link.word()),
                skin.block(skin.variant(variant)),
            )
            .focus(focus_style()),
    )
    .focusable(true)
    .on_key(move |key| {
        if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
            open.set(!open.get());
            Handled::Yes
        } else {
            Handled::No
        }
    });
    let chip = clicked(chip, move || open.set(!open.get()));
    let detail = Offcanvas::new(UnitDetail::new(props.unit.clone()))
        .title(props.unit.clone())
        .edge(Edge::Right)
        .width(72)
        .open(open.get())
        .on_close(move || open.set(false));
    // The detail's keys are its own, out of reach of the badge's remaps.
    let detail = Element::from(detail).keys_apart();
    Stack::new().child(chip).child(detail).into()
}

/// The bar's chip of failed units: `2 failed` in the danger colour, and
/// nothing while every unit is fine. Enter or a click opens the
/// [`UnitsPanel`] in a panel at the right.
pub struct FailedUnits {
    props: FailedProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct FailedProps {
    always: bool,
}

impl Default for FailedUnits {
    fn default() -> Self {
        Self::new()
    }
}

impl FailedUnits {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new(
        "open",
        &["Enter", "Space"],
        "open or close the units panel",
    )];

    /// The chip of the runtime above.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: FailedProps { always: false },
            common: Common::default(),
        }
    }

    /// Shows `0 failed` too, in the shade, so the bar keeps its place.
    #[must_use]
    pub fn always(mut self, always: bool) -> Self {
        self.props.always = always;
        self
    }

    common_options!();
}

impl From<FailedUnits> for Element {
    fn from(chip: FailedUnits) -> Self {
        chip.common.apply(element(imp::FailedUnits, chip.props))
    }
}

fn failed_units(cx: &mut Cx, props: &FailedProps) -> Element {
    let skin = Skin::of(cx);
    let rt = cx.use_runtime();
    let open = cx.use_state(|| false);
    let failed = rt.failed();
    if failed == 0 && !props.always && !open.get() {
        return Text::new("").into();
    }
    let colour = if failed == 0 {
        skin.shade()
    } else {
        skin.variant(Variant::Danger)
    };
    let chip = Element::from(
        Strip::new()
            .seg(format!(" {failed} failed "), skin.block(colour))
            .focus(focus_style()),
    )
    .focusable(true)
    .on_key(move |key| {
        if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
            open.set(!open.get());
            Handled::Yes
        } else {
            Handled::No
        }
    });
    let chip = clicked(chip, move || open.set(!open.get()));
    let panel = Offcanvas::new(UnitsPanel::new())
        .title("Units")
        .edge(Edge::Right)
        .width(80)
        .open(open.get())
        .on_close(move || open.set(false));
    // The panel's keys are its own, out of reach of the chip's remaps.
    let panel = Element::from(panel).keys_apart();
    Stack::new().child(chip).child(panel).into()
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element};

    use super::{FailedProps, SourceProps};

    pub(super) struct SourceBadge;

    impl Component for SourceBadge {
        type Props = SourceProps;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::SourceBadge::KEYS;

        fn render(&self, cx: &mut Cx, p: &SourceProps) -> Element {
            super::source_badge(cx, p)
        }
    }

    pub(super) struct FailedUnits;

    impl Component for FailedUnits {
        type Props = FailedProps;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::FailedUnits::KEYS;

        fn render(&self, cx: &mut Cx, p: &FailedProps) -> Element {
            super::failed_units(cx, p)
        }
    }
}

/// A button that runs a script, then its progress while it runs, then a
/// toast when it's done, which the notification centre keeps. Progress
/// comes from the script's `{"progress": 0.4, "message": "…"}` lines;
/// without them the bar just moves.
pub struct ScriptRun {
    props: RunProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct RunProps {
    unit: String,
    label: String,
    args: Vec<String>,
    running: Option<RunId>,
}

impl ScriptRun {
    /// Runs the script unit `unit`, its name on the button.
    #[must_use]
    pub fn new(unit: impl Into<String>) -> Self {
        let unit = unit.into();
        Self {
            props: RunProps {
                label: unit.clone(),
                unit,
                args: Vec::new(),
                running: None,
            },
            common: Common::default(),
        }
    }

    /// The button's label. The unit's name by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = label.into();
        self
    }

    /// Arguments after the script's own.
    #[must_use]
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.props.args = args.into_iter().map(Into::into).collect();
        self
    }

    /// Follows the run `id` as it mounts, one started elsewhere.
    #[must_use]
    pub const fn follow(mut self, id: RunId) -> Self {
        self.props.running = Some(id);
        self
    }

    common_options!();
}

impl From<ScriptRun> for Element {
    fn from(run: ScriptRun) -> Self {
        run.common.apply(component(script_run, run.props))
    }
}

fn script_run(cx: &mut Cx, props: &RunProps) -> Element {
    let rt = cx.use_runtime();
    let toasts = use_toasts(cx);
    let first = props.running;
    let running = cx.use_state(move || first);
    let unit = rt.unit(&props.unit);
    let info = running.get().and_then(|id| unit.run_info(id));
    let done = info.as_ref().filter(|run| run.done).cloned();
    let name = props.unit.clone();
    cx.use_effect(done.as_ref().map(|run| run.id), move |id| {
        let (Some(_), Some(run)) = (id, done) else {
            return;
        };
        let (text, variant) = if run.ok() {
            (format!("{name} done"), Variant::Success)
        } else {
            let exit = run.exit.clone().unwrap_or_else(|| "ended".to_owned());
            (format!("{name} failed: {exit}"), Variant::Danger)
        };
        toasts.push(Toast::new(text).variant(variant).source(name.clone()));
        running.set(None);
    });
    if let Some(run) = info.filter(|run| !run.done) {
        let bar = match run.progress {
            Some(done) => Progress::new(done.get()),
            None => Progress::indeterminate(),
        };
        let mut bar = bar.label(props.label.clone()).variant(Variant::Primary);
        if let Some(message) = run.message {
            bar = bar.detail(message);
        }
        return bar.into();
    }
    let args = props.args.clone();
    Button::new(props.label.clone())
        .variant(Variant::Primary)
        .on_press(move || {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            if let Some(id) = unit.run(&args) {
                running.set(Some(id));
            }
        })
        .into()
}
