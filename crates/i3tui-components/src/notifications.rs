//! Notifications: the notification centre, where every toast and alert
//! that went by is kept, grouped by where it came from. See
//! docs/components/notifications.md.
//!
//! Notifications are rows in Table's change format, kept in the rows'
//! model the way a Table's rows are. A toast, an alert, a [`Notified`]
//! event and a stream's `{"notify": ..}` lines all become rows there, so
//! they take the one path, and the centre's list is worked out again
//! only when the rows or the view change.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::rc::Rc;
use std::time::Duration;

use i3tui_fdc3::Channel;
use i3tui_kernel::{Callback, Coalesce, Cx, Element, Module, Registry, element};
use i3tui_theme::Variant;
use serde_json::{Value, json};

use crate::base::Slot;
use crate::plot::Broadcast;
use crate::rows::Feed;

/// How much a notification matters, always drawn as its word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Level {
    /// Failed, refused, down.
    Error,
    /// Needs a look.
    Warning,
    /// For your information.
    #[default]
    Info,
    /// Finished, saved, healthy.
    Done,
}

impl Level {
    /// Its word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warning => "WARNING",
            Self::Info => "INFO",
            Self::Done => "DONE",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warn",
            Self::Info => "info",
            Self::Done => "done",
        }
    }

    fn named(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "error" | "danger" | "err" => Self::Error,
            "warn" | "warning" => Self::Warning,
            "done" | "ok" | "success" => Self::Done,
            _ => Self::Info,
        }
    }

    /// The level a toast or an alert of `variant` is kept at.
    pub(crate) fn of(variant: Variant) -> Self {
        match variant {
            Variant::Danger => Self::Error,
            Variant::Warning => Self::Warning,
            Variant::Success => Self::Done,
            _ => Self::Info,
        }
    }
}

/// How the centre lists them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Group {
    /// Grouped by where they came from.
    #[default]
    Source,
    /// One list by time.
    None,
}

/// A notification was raised. Send it from anywhere below the centre
/// and the centre keeps it; with no centre it goes nowhere.
#[derive(Clone, Debug, PartialEq)]
pub struct Notified {
    /// How much it matters.
    pub level: Level,
    /// Where it came from.
    pub source: String,
    /// What it says.
    pub text: String,
    /// The FDC3 context it carries, if any.
    pub context: Option<Value>,
}

impl Notified {
    /// A notification from `source` saying `text`.
    #[must_use]
    pub fn new(level: Level, source: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            level,
            source: source.into(),
            text: text.into(),
            context: None,
        }
    }

    /// The context it carries.
    #[must_use]
    pub fn context(mut self, context: Value) -> Self {
        self.context = Some(context);
        self
    }
}

/// The cursor moved to a notification. One a frame, the latest.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationSelected {
    /// Its id.
    pub id: String,
    /// Where it came from.
    pub source: String,
    /// Its context, if it has one.
    pub context: Option<Value>,
}

impl Coalesce for NotificationSelected {}

/// A notification was picked, with `Enter`.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationPicked {
    /// Its id.
    pub id: String,
    /// Where it came from.
    pub source: String,
    /// Its context, if it has one.
    pub context: Option<Value>,
}

/// Notifications were marked read or unread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationsRead {
    /// Their ids.
    pub ids: Vec<String>,
    /// Read, or unread again.
    pub state: bool,
}

/// Notifications were cleared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationsCleared {
    /// Their ids.
    pub ids: Vec<String>,
}

/// A source was muted or unmuted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceMuted {
    /// The source.
    pub source: String,
    /// Until when, in seconds since 1970, or none for unmuted.
    pub until: Option<i64>,
}

/// The centre's store, shared by everything below it.
struct Shared {
    fed: Rc<RefCell<crate::rows::Fed>>,
    /// Muted sources, until a time in seconds since 1970.
    muted: RefCell<HashMap<String, i64>>,
    /// Toasts each muted source held back.
    held: RefCell<HashMap<String, usize>>,
    keep: usize,
    /// Counts the changes, so the list and the count are worked out
    /// again only when there's been one.
    version: Cell<u64>,
    unread: Cell<(u64, usize)>,
    bump: Callback<()>,
    toggle: Callback<Option<bool>>,
}

/// The nearest centre, from [`use_notifications`]. With no centre above,
/// what you push goes nowhere and nothing is unread.
///
/// It carries the store's version, so a change is a new value and what
/// reads it, a badge of the count say, draws again.
#[derive(Clone)]
pub struct Notices(Option<Rc<Shared>>, u64);

impl PartialEq for Notices {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b) && self.1 == other.1,
            (None, None) => true,
            _ => false,
        }
    }
}

fn now_secs() -> i64 {
    chrono::Local::now().timestamp()
}

impl Notices {
    /// Keeps a notification. Its source muted, it's kept but held back
    /// from popping, and this says so with `false`.
    #[must_use]
    pub fn push(&self, notice: &Notified) -> bool {
        let Some(shared) = &self.0 else { return true };
        let row = json!({
            "level": notice.level.name(),
            "source": notice.source,
            "text": notice.text,
            "at": now_secs(),
            "read": false,
            "context": notice.context,
        });
        let now = chrono::Local::now().format("%H:%M:%S").to_string();
        shared
            .fed
            .borrow_mut()
            .apply(&json!({"upsert": [row]}), &now);
        shared.trim();
        shared.changed();
        let muted = shared.is_muted(&notice.source);
        if muted {
            *shared
                .held
                .borrow_mut()
                .entry(notice.source.clone())
                .or_insert(0) += 1;
        }
        !muted
    }

    /// How many are unread, past the muted sources.
    #[must_use]
    pub fn unread(&self) -> usize {
        self.0.as_ref().map_or(0, |s| s.unread())
    }

    /// Opens the centre, or closes it.
    pub fn toggle(&self) {
        if let Some(shared) = &self.0 {
            shared.toggle.call(None);
        }
    }
}

impl Shared {
    fn changed(&self) {
        self.version.set(self.version.get().wrapping_add(1));
        self.bump.call(());
    }

    fn is_muted(&self, source: &str) -> bool {
        self.muted
            .borrow()
            .get(source)
            .is_some_and(|until| *until > now_secs())
    }

    fn unread(&self) -> usize {
        let version = self.version.get();
        let (seen, n) = self.unread.get();
        if seen == version && version > 0 {
            return n;
        }
        // Sorted first, so a row the feed just brought is counted.
        let mut fed = self.fed.borrow_mut();
        fed.model.resort();
        let model = &fed.model;
        let n = (0..model.len())
            .filter_map(|i| model.sorted_row(i))
            .filter(|r| r.cells.get("read") != Some(&Value::Bool(true)))
            .filter(|r| !self.is_muted(r.cells.get("source").and_then(Value::as_str).unwrap_or("")))
            .count();
        self.unread.set((version, n));
        n
    }

    /// Drops the oldest read ones past the most kept, then the oldest.
    fn trim(&self) {
        let mut fed = self.fed.borrow_mut();
        let over = fed.model.len().saturating_sub(self.keep);
        if over == 0 {
            return;
        }
        fed.model.resort();
        let model = &fed.model;
        let mut rows: Vec<(bool, i64, String)> = (0..model.len())
            .filter_map(|i| model.sorted_row(i))
            .map(|r| {
                (
                    r.cells.get("read") != Some(&Value::Bool(true)),
                    r.cells.get("at").and_then(Value::as_i64).unwrap_or(0),
                    r.key.clone(),
                )
            })
            .collect();
        rows.sort();
        let gone: Vec<String> = rows.into_iter().take(over).map(|(_, _, k)| k).collect();
        let now = chrono::Local::now().format("%H:%M:%S").to_string();
        fed.apply(&json!({ "remove": gone }), &now);
    }
}

/// The nearest centre's store.
pub fn use_notifications(cx: &mut Cx) -> Notices {
    cx.use_context::<Notices>().unwrap_or(Notices(None, 0))
}

/// The notification centre. Add it as a module after `Overlays`, or put
/// it around your root with [`Notifications::around`].
#[derive(Clone)]
pub struct Notifications {
    props: Props,
}

#[derive(Clone, PartialEq)]
struct Props {
    feed: Feed,
    keep: usize,
    group: Group,
    mute_for: Duration,
    broadcast: Broadcast,
    channel: Option<Channel>,
}

impl Default for Notifications {
    fn default() -> Self {
        Self::new()
    }
}

impl Notifications {
    /// The centre, keeping the newest 500.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                feed: Feed::rows([]),
                keep: 500,
                group: Group::Source,
                mute_for: Duration::from_secs(3600),
                broadcast: Broadcast::OnPick,
                channel: None,
            },
        }
    }

    /// How many to keep. 500 by default.
    #[must_use]
    pub fn keep(mut self, n: usize) -> Self {
        self.props.keep = n.max(1);
        self
    }

    /// Grouped by source, or one list by time. By source by default.
    #[must_use]
    pub fn group(mut self, group: Group) -> Self {
        self.props.group = group;
        self
    }

    /// How long `m` mutes a source. An hour by default.
    #[must_use]
    pub fn mute_for(mut self, d: Duration) -> Self {
        self.props.mute_for = d;
        self
    }

    /// Notifications as JSON lines, one a line:
    /// `{"notify": {"level": "warn", "source": "disk", "text": "..."}}`.
    #[must_use]
    pub fn json_lines(mut self, reader: impl Read + Send + 'static) -> Self {
        self.props.feed = Feed::json_lines(Notify::new(reader));
        self
    }

    /// The FDC3 channel contexts go out and come in on.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.props.channel = Some(channel);
        self
    }

    /// When a notification's context goes out. On pick by default.
    #[must_use]
    pub fn broadcast(mut self, broadcast: Broadcast) -> Self {
        self.props.broadcast = broadcast;
        self
    }

    /// The centre around `root`: what's below can push to it, and
    /// `$mod+n` opens it over the page.
    #[must_use]
    pub fn around(self, root: impl Into<Element>) -> Element {
        let props = CentreProps {
            props: self.props.clone(),
            child: Slot::new(vec![root.into()]),
        };
        let channel = props.props.channel.clone();
        crate::rows::on_channel(element(imp::Centre, props), channel)
    }

    /// A badge of the unread count, `U:5`, for a bar.
    #[must_use]
    pub fn badge() -> Element {
        element(imp::Unread, ())
    }
}

impl Module for Notifications {
    fn name(&self) -> &'static str {
        "notifications"
    }

    fn register(&self, reg: &mut Registry) {
        reg.wrap_root(|root| Notifications::new().around(root));
    }
}

#[derive(Clone, PartialEq)]
struct CentreProps {
    props: Props,
    child: Slot,
}

/// A reader of `{"notify": ..}` lines that gives Table changes, each
/// stamped with when it was read. Other lines go through as they are.
struct Notify<R> {
    inner: BufReader<R>,
    out: Vec<u8>,
    at: usize,
}

impl<R: Read> Notify<R> {
    fn new(reader: R) -> Self {
        Self {
            inner: BufReader::new(reader),
            out: Vec::new(),
            at: 0,
        }
    }
}

impl<R: Read> Read for Notify<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.at >= self.out.len() {
            let mut line = Vec::new();
            if self.inner.read_until(b'\n', &mut line)? == 0 {
                return Ok(0);
            }
            self.out = match serde_json::from_slice::<Value>(&line) {
                Ok(Value::Object(o)) if o.contains_key("notify") => {
                    let n = &o["notify"];
                    let row = json!({
                        "level": Level::named(n["level"].as_str().unwrap_or("info")).name(),
                        "source": n["source"].as_str().unwrap_or("app"),
                        "text": n["text"].as_str().unwrap_or(""),
                        "at": n["at"].as_i64().unwrap_or_else(now_secs),
                        "read": false,
                        "context": n.get("context"),
                    });
                    let mut bytes = serde_json::to_vec(&json!({"upsert": [row]})).unwrap_or(line);
                    bytes.push(b'\n');
                    bytes
                }
                _ => line,
            };
            self.at = 0;
        }
        let n = buf.len().min(self.out.len() - self.at);
        buf[..n].copy_from_slice(&self.out[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

mod imp {
    use std::cell::{Cell, RefCell};
    use std::collections::{BTreeMap, HashMap};
    use std::rc::Rc;

    use i3tui_fdc3::Context;
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, Provider, Stack, Stream, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;
    use serde_json::{Value, json};

    use super::{
        CentreProps, Group, Level, Notices, NotificationPicked, NotificationSelected,
        NotificationsCleared, NotificationsRead, Notified, Shared, SourceMuted, now_secs,
        use_notifications,
    };
    use crate::badge::Badge;
    use crate::base::{Shrink, Skin, bold, put, put_fit, width};
    use crate::kbd::use_mod_key;
    use crate::layer::{Anchor, Floating, Place, Want, Z, panel, use_layer};
    use crate::plot::{Broadcast, Painted, use_channel};
    use crate::rows::{Taps, use_feed};

    use std::fmt::Write as _;

    pub(super) struct Centre;
    pub(super) struct Unread;
    struct Panel;

    fn schema() -> Value {
        json!({"columns": [{"key": "level"}, {"key": "source"}, {"key": "text"}, {"key": "at", "type": "number"}, {"key": "read", "type": "bool"}]})
    }

    impl Component for Centre {
        type Props = CentreProps;

        fn render(&self, cx: &mut Cx, c: &CentreProps) -> Element {
            let p = &c.props;
            let fed = use_feed(
                cx,
                &p.feed,
                Some(&schema()),
                Stream::default(),
                &Taps::default(),
            );
            let open = cx.use_state(|| false);
            let tick = cx.use_state(|| 0u64);
            let bump = cx.use_callback(move |()| tick.update(|t| *t = t.wrapping_add(1)));
            let toggle =
                cx.use_callback(move |to: Option<bool>| open.set(to.unwrap_or(!open.get())));
            let keep = p.keep;
            let shared = cx.use_memo((), || {
                Rc::new(Shared {
                    fed: Rc::clone(&fed),
                    muted: RefCell::default(),
                    held: RefCell::default(),
                    keep,
                    version: Cell::new(0),
                    unread: Cell::new((u64::MAX, 0)),
                    bump,
                    toggle: toggle.clone(),
                })
            });
            // What the feed brought, kept to the most and counted once.
            let touched = {
                let mut fed = fed.borrow_mut();
                !matches!(fed.model.take_touched(), i3tui_rows::Touched::Rows(ref k) if k.is_empty())
            };
            if touched {
                shared.trim();
                let _ = fed.borrow_mut().model.take_touched();
                shared.version.set(shared.version.get().wrapping_add(1));
            }
            let notices = Notices(Some(Rc::clone(&shared)), shared.version.get());
            let m = use_mod_key(cx);
            let layer = use_layer(cx);
            let mut provider = Provider::new(notices.clone());
            for child in c.child.iter() {
                provider = provider.child(child.key("page"));
            }
            let mut stack = Stack::new().child(provider);
            if open.get() {
                let skin = Skin::of(cx);
                let width = if skin.bp < Breakpoint::Md {
                    Want::Fill
                } else {
                    Want::Cells(64)
                };
                let content = i3tui_kernel::element(
                    Panel,
                    PanelProps {
                        notices: notices.clone(),
                        group: p.group,
                        mute_for: i64::try_from(p.mute_for.as_secs()).unwrap_or(3600),
                        broadcast: p.broadcast,
                        version: shared.version.get(),
                        tick: tick.get(),
                    },
                );
                let mut floating = Floating::new(
                    panel(&skin, skin.glow(), content),
                    Place {
                        anchor: Anchor::Edge(crate::layer::Edge::Right),
                        width,
                        height: Want::Fill,
                    },
                );
                floating.modal = true;
                // What's behind is dimmed, and a click on it closes the centre.
                floating.backdrop = true;
                let close = toggle.clone();
                floating.on_backdrop = Some(i3tui_kernel::Callback::new(move |()| {
                    close.call(Some(false));
                }));
                stack = stack.child(layer.show(Z::Panel, floating));
            } else {
                stack = stack.child(layer.hide());
            }
            let push = notices.clone();
            Element::from(stack)
                .on_key(move |key: &KeyEvent| {
                    if m.held(key) && matches!(key.code, KeyCode::Char('n')) {
                        toggle.call(None);
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                })
                .on::<Notified>(move |n| {
                    let _ = push.push(n);
                    Handled::Yes
                })
        }
    }

    impl Component for Unread {
        type Props = ();

        fn render(&self, cx: &mut Cx, (): &()) -> Element {
            let n = use_notifications(cx).unread();
            Badge::count(n as u64).letter('U').into()
        }
    }

    #[derive(Clone, PartialEq)]
    struct PanelProps {
        notices: Notices,
        group: Group,
        mute_for: i64,
        broadcast: Broadcast,
        version: u64,
        tick: u64,
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Note {
        key: String,
        level: Level,
        source: String,
        text: String,
        at: i64,
        read: bool,
        context: Option<Value>,
    }

    #[derive(Clone, Debug, PartialEq)]
    enum Item {
        Header {
            source: String,
            unread: usize,
            muted: bool,
            held: usize,
            folded: bool,
        },
        Note(Note),
    }

    /// What the person is doing to it.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Looking {
        at: usize,
        top: usize,
        flat: Option<bool>,
        folded: Option<Vec<String>>,
        show_muted: bool,
        typing: Option<String>,
        query: Option<String>,
        asking: bool,
        g: bool,
    }

    fn level_role(level: Level) -> Role {
        match level {
            Level::Error => Role::Danger,
            Level::Warning => Role::Warning,
            Level::Info => Role::Info,
            Level::Done => Role::Ok,
        }
    }

    fn when(at: i64) -> String {
        let Some(t) = chrono::DateTime::from_timestamp(at, 0) else {
            return String::new();
        };
        let t = t.with_timezone(&chrono::Local);
        if t.date_naive() == chrono::Local::now().date_naive() {
            t.format("%H:%M").to_string()
        } else {
            t.format("%-d %b").to_string()
        }
    }

    impl Component for Panel {
        type Props = PanelProps;

        #[allow(
            clippy::too_many_lines,
            clippy::many_single_char_names,
            clippy::similar_names
        )]
        fn render(&self, cx: &mut Cx, p: &PanelProps) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focus = cx.use_focus();
            cx.use_effect((), move |()| focus.request());
            let emit = cx.emitter();
            let (desktop, _) = use_channel(cx);
            let looking = cx.use_state(Looking::default);
            let mut look = looking.get();
            let Some(shared) = p.notices.0.clone() else {
                return leaf(Painted::blank(area));
            };
            let notes: Vec<Note> = {
                let mut fed = shared.fed.borrow_mut();
                fed.model.resort();
                let model = &fed.model;
                (0..model.len())
                    .filter_map(|i| model.sorted_row(i))
                    .map(|r| Note {
                        key: r.key.clone(),
                        level: Level::named(
                            r.cells
                                .get("level")
                                .and_then(Value::as_str)
                                .unwrap_or("info"),
                        ),
                        source: r
                            .cells
                            .get("source")
                            .and_then(Value::as_str)
                            .unwrap_or("app")
                            .to_owned(),
                        text: r
                            .cells
                            .get("text")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        at: r.cells.get("at").and_then(Value::as_i64).unwrap_or(0),
                        read: r.cells.get("read") == Some(&Value::Bool(true)),
                        context: r.context.clone(),
                    })
                    .collect()
            };
            let flat = look.flat.unwrap_or(p.group == Group::None);
            let muted: HashMap<String, i64> = shared.muted.borrow().clone();
            let now = now_secs();
            let is_muted = |s: &str| muted.get(s).is_some_and(|u| *u > now);
            let query = look
                .query
                .clone()
                .or_else(|| look.typing.clone())
                .filter(|q| !q.is_empty())
                .map(|q| q.to_lowercase());
            let matches = |n: &Note| {
                query.as_ref().is_none_or(|q| {
                    n.text.to_lowercase().contains(q) || n.source.to_lowercase().contains(q)
                })
            };
            let folded: Vec<String> = look.folded.clone().unwrap_or_else(|| {
                let mut sources: Vec<String> = notes
                    .iter()
                    .map(|n| n.source.clone())
                    .filter(|s| is_muted(s))
                    .collect();
                sources.dedup();
                sources
            });
            let mut items: Vec<Item> = Vec::new();
            if flat {
                let mut list: Vec<&Note> = notes
                    .iter()
                    .filter(|n| matches(n) && (look.show_muted || !is_muted(&n.source)))
                    .collect();
                list.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.key.cmp(&a.key)));
                items.extend(list.into_iter().cloned().map(Item::Note));
            } else {
                let mut groups: BTreeMap<String, Vec<&Note>> = BTreeMap::new();
                for n in notes.iter().filter(|n| matches(n)) {
                    groups.entry(n.source.clone()).or_default().push(n);
                }
                let mut ordered: Vec<(String, Vec<&Note>)> = groups.into_iter().collect();
                for (_, list) in &mut ordered {
                    list.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.key.cmp(&a.key)));
                }
                ordered.sort_by(|a, b| {
                    is_muted(&a.0).cmp(&is_muted(&b.0)).then_with(|| {
                        let newest = |l: &Vec<&Note>| l.first().map_or(0, |n| n.at);
                        newest(&b.1).cmp(&newest(&a.1))
                    })
                });
                let held = shared.held.borrow();
                for (source, list) in ordered {
                    let fold = folded.contains(&source) && query.is_none();
                    items.push(Item::Header {
                        unread: list.iter().filter(|n| !n.read).count(),
                        muted: is_muted(&source),
                        held: held.get(&source).copied().unwrap_or(0),
                        folded: fold,
                        source,
                    });
                    if !fold {
                        items.extend(list.into_iter().cloned().map(Item::Note));
                    }
                }
            }
            look.at = look.at.min(items.len().saturating_sub(1));
            let unread = shared.unread();
            let kept = notes.len();

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            if whole.height < 3 {
                return leaf(painted);
            }
            // The title.
            let title_style = skin.ink(skin.glow()).patch(bold());
            let mut x = whole.x
                + put(
                    buf,
                    whole,
                    whole.x,
                    whole.y,
                    "NOTIFICATIONS",
                    whole.width,
                    title_style,
                );
            let badge = format!(" U:{unread} ");
            let badge_style = if skin.look.plain {
                crate::base::focus_style()
            } else {
                skin.block(skin.role(Role::Warning))
            };
            x += 3;
            put(buf, whole, x, whole.y, &badge, width(&badge), badge_style);
            if skin.bp >= Breakpoint::Sm {
                let how = if flat { "by time" } else { "by source" };
                put(
                    buf,
                    whole,
                    whole.right().saturating_sub(width(how)),
                    whole.y,
                    how,
                    width(how),
                    skin.muted(),
                );
            }
            // The rows, kept so the cursor's is in view.
            let list_r = Rect::new(
                whole.x,
                whole.y + 1,
                whole.width,
                whole.height.saturating_sub(2),
            );
            let rows = usize::from(list_r.height);
            if look.at < look.top {
                look.top = look.at;
            } else if look.at >= look.top + rows {
                look.top = look.at + 1 - rows;
            }
            for (i, item) in items.iter().enumerate().skip(look.top).take(rows) {
                let y = list_r.y + u16::try_from(i - look.top).unwrap_or(0);
                let on = i == look.at;
                let row = Rect::new(list_r.x, y, list_r.width, 1);
                let base = if on {
                    buf.set_style(row, skin.cursor());
                    skin.cursor()
                } else {
                    Style::new()
                };
                match item {
                    Item::Header {
                        source,
                        unread,
                        muted,
                        held,
                        folded,
                    } => {
                        let mut said = format!("{}  ", source.to_uppercase());
                        if *muted {
                            let _ = write!(said, "muted, {held} held back");
                        } else {
                            let _ = write!(said, "{unread} unread");
                        }
                        put_fit(
                            buf,
                            row,
                            (row.x, y),
                            &said,
                            row.width.saturating_sub(3),
                            Shrink::End,
                            base.patch(skin.muted()).patch(bold()),
                        );
                        let mark = if *folded { "▸" } else { "▾" };
                        put(
                            buf,
                            row,
                            row.right().saturating_sub(2),
                            y,
                            mark,
                            1,
                            base.patch(skin.muted()),
                        );
                    }
                    Item::Note(n) => {
                        let weight = if n.read { Style::new() } else { bold() };
                        let mut x = row.x + 1;
                        x += put(
                            buf,
                            row,
                            x,
                            y,
                            if n.read { "  " } else { "● " },
                            2,
                            base.patch(skin.ink(skin.glow())),
                        );
                        let word = format!("{:<8}", n.level.word());
                        x += put(
                            buf,
                            row,
                            x,
                            y,
                            &word,
                            8,
                            base.patch(skin.ink(skin.role(level_role(n.level))))
                                .patch(bold()),
                        );
                        x += put(
                            buf,
                            row,
                            x,
                            y,
                            &format!("{:<7}", when(n.at)),
                            7,
                            base.patch(skin.muted()),
                        );
                        if flat {
                            x += put(
                                buf,
                                row,
                                x,
                                y,
                                &format!("{:<8}", n.source),
                                8,
                                base.patch(skin.muted()),
                            );
                        }
                        put_fit(
                            buf,
                            row,
                            (x, y),
                            &n.text,
                            row.right().saturating_sub(x),
                            Shrink::End,
                            base.patch(skin.text()).patch(weight),
                        );
                    }
                }
            }
            // The bar.
            let bar_y = whole.bottom() - 1;
            let bar = Rect::new(whole.x, bar_y, whole.width, 1);
            let band = if skin.look.plain {
                Style::new()
            } else {
                skin.ground(skin.band())
            };
            buf.set_style(bar, band);
            let said = if look.asking {
                format!("Clear {kept} notifications?  y n")
            } else if let Some(t) = &look.typing {
                format!("/ {t}▏")
            } else {
                format!("{unread} unread  {kept} kept")
            };
            let w = put(
                buf,
                bar,
                bar.x + 1,
                bar_y,
                &said,
                bar.width,
                band.patch(skin.text()),
            );
            let keys = "jk ␣ ⏎ r x m t /";
            if skin.bp >= Breakpoint::Md && bar.width > w + width(keys) + 4 {
                put(
                    buf,
                    bar,
                    bar.right() - width(keys) - 1,
                    bar_y,
                    keys,
                    width(keys),
                    band.patch(skin.muted()),
                );
            }
            if look != looking.get() {
                looking.set(look.clone());
            }

            let items = Rc::new(items);
            let broadcast = p.broadcast;
            let mute_for = p.mute_for;
            let write = {
                let shared = Rc::clone(&shared);
                move |change: Value| {
                    let now = chrono::Local::now().format("%H:%M:%S").to_string();
                    shared.fed.borrow_mut().apply(&change, &now);
                    shared.changed();
                }
            };
            // The notes a row stands for: itself, or its group's.
            let under = {
                let items = Rc::clone(&items);
                move |at: usize| -> Vec<Note> {
                    match items.get(at) {
                        Some(Item::Note(n)) => vec![n.clone()],
                        Some(Item::Header { source, .. }) => items
                            .iter()
                            .filter_map(|i| match i {
                                Item::Note(n) if n.source == *source => Some(n.clone()),
                                _ => None,
                            })
                            .collect(),
                        None => Vec::new(),
                    }
                }
            };
            let all_keys: Vec<String> = notes.iter().map(|n| n.key.clone()).collect();
            let source_at = {
                let items = Rc::clone(&items);
                move |at: usize| -> Option<String> {
                    match items.get(at)? {
                        Item::Note(n) => Some(n.source.clone()),
                        Item::Header { source, .. } => Some(source.clone()),
                    }
                }
            };
            let select = {
                let items = Rc::clone(&items);
                let desktop = desktop.clone();
                move |at: usize| {
                    if let Some(Item::Note(n)) = items.get(at) {
                        emit.emit_latest(NotificationSelected {
                            id: n.key.clone(),
                            source: n.source.clone(),
                            context: n.context.clone(),
                        });
                        if broadcast == Broadcast::OnSelect
                            && let Some(c) =
                                n.context.clone().and_then(|c| Context::try_from(c).ok())
                        {
                            desktop.broadcast(c);
                        }
                    }
                }
            };
            let toggle = shared.toggle.clone();
            let m = use_mod_key(cx);
            let on_key = move |key: &KeyEvent| {
                let mut look = looking.get();
                if m.held(key) && key.code == KeyCode::Char('n') {
                    toggle.call(Some(false));
                    return Handled::Yes;
                }
                if look.asking {
                    if key.code == KeyCode::Char('y') {
                        write(json!({ "remove": all_keys }));
                        emit.emit(NotificationsCleared {
                            ids: all_keys.clone(),
                        });
                    }
                    look.asking = false;
                    looking.set(look);
                    return Handled::Yes;
                }
                if let Some(typed) = look.typing.as_mut() {
                    match key.code {
                        KeyCode::Esc => look.typing = None,
                        KeyCode::Enter => look.query = look.typing.take().filter(|t| !t.is_empty()),
                        KeyCode::Backspace => {
                            typed.pop();
                        }
                        KeyCode::Char(c) if key.mods.is_empty() || key.mods == Mods::SHIFT => {
                            typed.push(c);
                            look.at = 0;
                        }
                        _ => return Handled::No,
                    }
                    looking.set(look);
                    return Handled::Yes;
                }
                let half = (rows / 2).max(1);
                let ctrl = key.mods == Mods::CTRL;
                if !key.mods.is_empty() && key.mods != Mods::SHIFT && !ctrl {
                    return Handled::No;
                }
                let before = look.at;
                let g = key.code == KeyCode::Char('g');
                match key.code {
                    KeyCode::Char('d') if ctrl => {
                        look.at = (look.at + half).min(items.len().saturating_sub(1));
                    }
                    KeyCode::Char('u') if ctrl => look.at = look.at.saturating_sub(half),
                    _ if ctrl => return Handled::No,
                    KeyCode::Esc if look.query.is_some() => look.query = None,
                    KeyCode::Esc => toggle.call(Some(false)),
                    KeyCode::Char('j') | KeyCode::Down => {
                        look.at = (look.at + 1).min(items.len().saturating_sub(1));
                    }
                    KeyCode::Char('k') | KeyCode::Up => look.at = look.at.saturating_sub(1),
                    KeyCode::Char('g') if look.g => look.at = 0,
                    KeyCode::Char('g') => {}
                    KeyCode::Char('G') => look.at = items.len().saturating_sub(1),
                    KeyCode::Char(' ') => {
                        if let Some(source) = source_at(look.at) {
                            let list = look.folded.get_or_insert_with(|| folded.clone());
                            if list.contains(&source) {
                                list.retain(|s| *s != source);
                            } else {
                                list.push(source.clone());
                                // The cursor goes to the folded group's header.
                                if let Some(h) = items.iter().position(
                                    |i| matches!(i, Item::Header { source: s, .. } if *s == source),
                                ) {
                                    look.at = h;
                                }
                            }
                        }
                    }
                    KeyCode::Enter => {
                        if let Some(Item::Note(n)) = items.get(look.at) {
                            emit.emit(NotificationPicked {
                                id: n.key.clone(),
                                source: n.source.clone(),
                                context: n.context.clone(),
                            });
                            if broadcast != Broadcast::Never
                                && let Some(c) =
                                    n.context.clone().and_then(|c| Context::try_from(c).ok())
                            {
                                desktop.broadcast(c);
                            }
                        }
                    }
                    KeyCode::Char('r') => {
                        let notes = under(look.at);
                        let state = notes.iter().any(|n| !n.read);
                        let ids: Vec<String> = notes.iter().map(|n| n.key.clone()).collect();
                        let rows: Vec<Value> = ids
                            .iter()
                            .map(|k| json!({"key": k, "read": state}))
                            .collect();
                        write(json!({ "upsert": rows }));
                        emit.emit(NotificationsRead { ids, state });
                    }
                    KeyCode::Char('R') => {
                        let rows: Vec<Value> = all_keys
                            .iter()
                            .map(|k| json!({"key": k, "read": true}))
                            .collect();
                        write(json!({ "upsert": rows }));
                        emit.emit(NotificationsRead {
                            ids: all_keys.clone(),
                            state: true,
                        });
                    }
                    KeyCode::Char('x') => {
                        let ids: Vec<String> = under(look.at).into_iter().map(|n| n.key).collect();
                        write(json!({ "remove": ids }));
                        emit.emit(NotificationsCleared { ids });
                    }
                    KeyCode::Char('X') => look.asking = true,
                    KeyCode::Char('m') => {
                        if let Some(source) = source_at(look.at) {
                            let until = now_secs() + mute_for;
                            shared.muted.borrow_mut().insert(source.clone(), until);
                            shared.changed();
                            emit.emit(SourceMuted {
                                source,
                                until: Some(until),
                            });
                        }
                    }
                    KeyCode::Char('u') => {
                        if let Some(source) = source_at(look.at) {
                            shared.muted.borrow_mut().remove(&source);
                            shared.held.borrow_mut().remove(&source);
                            shared.changed();
                            emit.emit(SourceMuted {
                                source,
                                until: None,
                            });
                        }
                    }
                    KeyCode::Char('M') => look.show_muted = !look.show_muted,
                    KeyCode::Char('t') => look.flat = Some(!flat),
                    KeyCode::Char('/') => look.typing = Some(String::new()),
                    KeyCode::Char('n' | 'N') if look.query.is_some() => {
                        let fwd = key.code == KeyCode::Char('n');
                        let n = items.len();
                        if n > 0 {
                            let notes_at: Vec<usize> = (0..n)
                                .filter(|i| matches!(items[*i], Item::Note(_)))
                                .collect();
                            look.at = if fwd {
                                notes_at
                                    .iter()
                                    .find(|i| **i > look.at)
                                    .or(notes_at.first())
                                    .copied()
                                    .unwrap_or(0)
                            } else {
                                notes_at
                                    .iter()
                                    .rev()
                                    .find(|i| **i < look.at)
                                    .or(notes_at.last())
                                    .copied()
                                    .unwrap_or(0)
                            };
                        }
                    }
                    _ => return Handled::No,
                }
                look.g = g && !look.g;
                if look.at != before {
                    select(look.at);
                }
                looking.set(look);
                Handled::Yes
            };
            leaf(painted).focusable(true).on_key(on_key)
        }
    }
}
