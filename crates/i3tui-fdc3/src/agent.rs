//! The desktop agent: the `Fdc3` module, what it keeps, and the bus
//! messages it rides on.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use i3tui_kernel::{Bus, Element, Module, Provider, Ref, Registry};
use i3tui_text::bounded::{BoundedMap, Evict, Ring};

use crate::directory::{AppRecord, Directory, DirectoryError, takes_kind};
use crate::intent::{ContextMeta, IntentChoice, IntentResolution, IntentResult, ResolveError};
use crate::{Channel, Context};

/// The most context types a channel keeps the newest of. A channel
/// flooded with made-up types forgets the oldest.
const MOST_TYPES: usize = 64;

/// The most app and private channels whose contexts are kept. Past it
/// the one broadcast on longest ago is forgotten, so channels made one a
/// raise can't add up for ever. The user channels are always kept.
const MOST_CHANNELS: usize = 256;

/// The most raises held for an app the directory started, waiting for
/// its handler to mount. One that never mounts is dropped, oldest first.
const MOST_PENDING: usize = 32;

/// A handler's code, the newest render's.
pub(crate) type HandlerFn = dyn Fn(&Context, &ContextMeta) -> IntentResult;

/// Picks one of several handlers for a raise, or none to cancel it.
type Resolver = Rc<dyn Fn(&[IntentChoice]) -> Option<usize>>;

/// A context broadcast on a channel. The `Fdc3` module keeps the newest
/// of each type for containers that join later, and every listener on
/// the channel hears it but the one that sent it.
#[derive(Debug, Clone)]
pub struct Broadcast {
    /// The channel.
    pub channel: Channel,
    /// The context.
    pub context: Context,
    /// The sending container's path.
    pub from: Rc<str>,
}

/// A private channel let go: the agent forgets its contexts. Sent by
/// [`crate::ChannelHandle::disconnect`].
#[derive(Debug, Clone)]
pub(crate) struct Disconnected(pub(crate) Channel);

/// An app the directory says to start for a raise nothing running took.
/// Subscribe to it to start the app: the raise is held and given to the
/// first handler of its intent that mounts.
#[derive(Debug, Clone)]
pub struct Launch {
    /// The app.
    pub app: AppRecord,
    /// The intent raised.
    pub intent: String,
    /// The context it was raised with.
    pub context: Context,
}

/// The `Fdc3` module: the desktop agent, its app directory and how it
/// picks between handlers.
///
/// ```
/// use i3tui_fdc3::{Channel, Fdc3};
///
/// let fdc3 = Fdc3::default().channel(Channel::Red);
/// # drop(fdc3);
/// ```
#[derive(Default)]
pub struct Fdc3 {
    directory: Directory,
    error: Option<DirectoryError>,
    resolver: Option<Resolver>,
    channel: Option<Channel>,
}

impl Fdc3 {
    /// Adds the apps in the TOML file at `path`. A file that doesn't load
    /// adds none, and [`Fdc3::directory_error`] says why. An app named as
    /// one added before takes its place ([`Directory::merge`]).
    #[must_use]
    pub fn directory(mut self, path: impl AsRef<Path>) -> Self {
        match Directory::load(path) {
            Ok(found) => self.directory.merge(found),
            Err(error) => self.error = Some(error),
        }
        self
    }

    /// Adds the apps in the TOML file at `path`, or says why it didn't
    /// load.
    pub fn try_directory(mut self, path: impl AsRef<Path>) -> Result<Self, DirectoryError> {
        self.directory.merge(Directory::load(path)?);
        Ok(self)
    }

    /// Adds the apps in `directory`, as [`Directory::merge`] adds them.
    #[must_use]
    pub fn apps(mut self, directory: Directory) -> Self {
        self.directory.merge(directory);
        self
    }

    /// Why the last [`Fdc3::directory`] file didn't load.
    #[must_use]
    pub const fn directory_error(&self) -> Option<&DirectoryError> {
        self.error.as_ref()
    }

    /// Picks the handler when several take a raise: the index of one of
    /// those given, or `None` to cancel it with `UserCancelled`. With no
    /// resolver the first running handler takes it.
    #[must_use]
    pub fn resolver(mut self, f: impl Fn(&[IntentChoice]) -> Option<usize> + 'static) -> Self {
        self.resolver = Some(Rc::new(f));
        self
    }

    /// The channel every container is on until one joins another. With
    /// none they start on no channel.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }
}

impl Module for Fdc3 {
    fn name(&self) -> &'static str {
        "fdc3"
    }

    fn register(&self, reg: &mut Registry) {
        let agent = AgentRef(Rc::new(Agent::new(
            self.directory.clone(),
            self.resolver.clone(),
        )));
        let keeper = agent.clone();
        reg.subscribe(move |sent: &Broadcast, _| keeper.0.remember(&sent.channel, &sent.context));
        let forgetter = agent.clone();
        reg.subscribe(move |gone: &Disconnected, _| forgetter.0.forget(&gone.0));
        reg.provide(agent);
        if let Some(channel) = &self.channel {
            reg.provide(Joined(Some(channel.clone())));
        }
    }
}

/// The channel the containers below are on, as [`OnChannel`] provides
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Joined(pub(crate) Option<Channel>);

/// Puts everything below it on a channel, or on none. A child that's put
/// on another one is on that one.
///
/// ```
/// use i3tui_fdc3::{Channel, OnChannel};
/// use i3tui_kernel::{Element, Text};
///
/// let chart: Element = OnChannel::new(Channel::Red).child(Text::new("AAPL")).into();
/// # drop(chart);
/// ```
pub struct OnChannel {
    channel: Option<Channel>,
    /// As many as the code gives.
    children: Vec<Element>,
}

impl OnChannel {
    /// Everything below on `channel`.
    #[must_use]
    pub const fn new(channel: Channel) -> Self {
        Self {
            channel: Some(channel),
            children: Vec::new(),
        }
    }

    /// Everything below on no channel.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            channel: None,
            children: Vec::new(),
        }
    }

    /// Adds a child. Children stack, each in the full area.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }
}

impl From<OnChannel> for Element {
    fn from(on: OnChannel) -> Self {
        let provider = on
            .children
            .into_iter()
            .fold(Provider::new(Joined(on.channel)), Provider::child);
        Self::from(provider).transparent()
    }
}

/// The agent as the tree is given it.
#[derive(Clone)]
pub(crate) struct AgentRef(pub(crate) Rc<Agent>);

impl PartialEq for AgentRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A mounted handler of an intent.
struct Handler {
    id: u64,
    intent: String,
    /// As many as the handler names.
    contexts: Vec<String>,
    path: String,
    channel: Option<Channel>,
    run: Ref<Rc<HandlerFn>>,
}

/// A raise held for an app the directory started.
struct Pending {
    intent: String,
    context: Context,
    source: String,
}

/// Where a raise can go.
enum Target {
    Running(u64),
    Start(AppRecord),
}

/// What the agent keeps: the newest context of each type on each
/// channel, the mounted intent handlers, and raises waiting for an app.
pub(crate) struct Agent {
    /// The user channels' newest contexts, the last [`MOST_TYPES`]
    /// types each. There are as many as there are user channels.
    users: RefCell<HashMap<Channel, Ring<Context>>>,
    /// The app and private channels', the same. Past [`MOST_CHANNELS`]
    /// the one broadcast on longest ago is forgotten.
    others: RefCell<BoundedMap<Channel, Ring<Context>>>,
    /// One per handler mounted.
    handlers: RefCell<Vec<Handler>>,
    /// The last [`MOST_PENDING`].
    pending: RefCell<Ring<Pending>>,
    directory: Directory,
    resolver: Option<Resolver>,
    next: Cell<u64>,
}

impl Agent {
    fn new(directory: Directory, resolver: Option<Resolver>) -> Self {
        Self {
            users: RefCell::default(),
            others: RefCell::new(BoundedMap::new(MOST_CHANNELS, Evict::LeastRecent)),
            handlers: RefCell::default(),
            pending: RefCell::new(Ring::new(MOST_PENDING)),
            directory,
            resolver,
            next: Cell::new(0),
        }
    }

    /// Keeps `context` as the newest of its type on `channel`.
    fn remember(&self, channel: &Channel, context: &Context) {
        let keep = |kept: &mut Ring<Context>| {
            kept.retain(|old| old.kind() != context.kind());
            kept.push(context.clone());
        };
        if channel.is_user() {
            let mut users = self.users.borrow_mut();
            keep(
                users
                    .entry(channel.clone())
                    .or_insert_with(|| Ring::new(MOST_TYPES)),
            );
            return;
        }
        let mut others = self.others.borrow_mut();
        // A use, so a channel broadcast on stays.
        if let Some(kept) = others.get_mut(channel) {
            keep(kept);
        } else {
            let mut kept = Ring::new(MOST_TYPES);
            keep(&mut kept);
            others.insert(channel.clone(), kept);
        }
    }

    /// Forgets private channel `channel`'s contexts.
    fn forget(&self, channel: &Channel) {
        if matches!(channel, Channel::Private(_)) {
            self.others.borrow_mut().remove(channel);
        }
    }

    /// The newest context of `kind` (`*`: any) on `channel`.
    pub(crate) fn newest(&self, channel: &Channel, kind: &str) -> Option<Context> {
        let find = |kept: &Ring<Context>| kept.iter().rev().find(|c| c.is(kind)).cloned();
        if channel.is_user() {
            return find(self.users.borrow().get(channel)?);
        }
        find(self.others.borrow().get(channel)?)
    }

    /// Mounts a handler, and gives it what was raised for an app the
    /// directory started. Gives its id, to take it out with.
    pub(crate) fn add_handler(
        &self,
        intent: &str,
        contexts: &[String],
        path: &str,
        channel: Option<Channel>,
        run: Ref<Rc<HandlerFn>>,
    ) -> u64 {
        let id = self.next.get();
        self.next.set(id + 1);
        let waiting: Vec<Pending> = {
            let mut pending = self.pending.borrow_mut();
            let (taken, kept): (Vec<Pending>, Vec<Pending>) = pending
                .take_all()
                .into_iter()
                .partition(|p| p.intent == intent && takes_kind(contexts, p.context.kind()));
            for p in kept {
                pending.push(p);
            }
            taken
        };
        // Cloned out, so the handler runs with nothing borrowed.
        let f = Rc::clone(&run.borrow());
        self.handlers.borrow_mut().push(Handler {
            id,
            intent: intent.to_owned(),
            contexts: contexts.to_vec(),
            path: path.to_owned(),
            channel,
            run,
        });
        for held in waiting {
            let meta = ContextMeta {
                intent: held.intent,
                source: held.source,
            };
            let _ = f(&held.context, &meta);
        }
        id
    }

    /// Takes the handler `id` out.
    pub(crate) fn remove_handler(&self, id: u64) {
        self.handlers.borrow_mut().retain(|h| h.id != id);
    }

    /// Where a raise of `intent` (any, when `None`) with `context` can
    /// go: the mounted handlers, else the directory's apps.
    fn targets(&self, intent: Option<&str>, context: &Context) -> Vec<(IntentChoice, Target)> {
        let kind = context.kind();
        let running: Vec<(IntentChoice, Target)> = self
            .handlers
            .borrow()
            .iter()
            .filter(|h| intent.is_none_or(|i| i == h.intent) && takes_kind(&h.contexts, kind))
            .map(|h| {
                let choice = IntentChoice {
                    intent: h.intent.clone(),
                    handler: h.path.clone(),
                    title: h.path.clone(),
                    channel: h.channel.clone(),
                    running: true,
                };
                (choice, Target::Running(h.id))
            })
            .collect();
        if !running.is_empty() {
            return running;
        }
        self.directory
            .handlers(intent, kind)
            .map(|(app, decl)| {
                let choice = IntentChoice {
                    intent: decl.name.clone(),
                    handler: app.name.clone(),
                    title: app.title().to_owned(),
                    channel: None,
                    running: false,
                };
                (choice, Target::Start(app.clone()))
            })
            .collect()
    }

    /// The handlers a raise could go to, without raising.
    pub(crate) fn find(&self, intent: Option<&str>, context: &Context) -> Vec<IntentChoice> {
        self.targets(intent, context)
            .into_iter()
            .map(|(choice, _)| choice)
            .collect()
    }

    /// Raises `intent` (the handler picks, when `None`) with `context`
    /// from the container at `source`.
    pub(crate) fn raise(
        &self,
        intent: Option<&str>,
        context: Context,
        source: &str,
        bus: Bus,
    ) -> Result<IntentResolution, ResolveError> {
        let mut targets = self.targets(intent, &context);
        let at = match targets.len() {
            0 => return Err(ResolveError::NoAppsFound),
            1 => 0,
            _ => match &self.resolver {
                Some(resolver) => {
                    let choices: Vec<IntentChoice> =
                        targets.iter().map(|(choice, _)| choice.clone()).collect();
                    resolver(&choices)
                        .filter(|at| *at < targets.len())
                        .ok_or(ResolveError::UserCancelled)?
                }
                None => 0,
            },
        };
        let (choice, target) = targets.swap_remove(at);
        let meta = ContextMeta {
            intent: choice.intent.clone(),
            source: source.to_owned(),
        };
        let result = match target {
            Target::Running(id) => {
                let run = self
                    .handlers
                    .borrow()
                    .iter()
                    .find(|h| h.id == id)
                    .map(|h| Rc::clone(&h.run.borrow()))
                    .ok_or(ResolveError::IntentDeliveryFailed)?;
                run(&context, &meta)
            }
            Target::Start(app) => {
                let mut pending = self.pending.borrow_mut();
                pending.push(Pending {
                    intent: meta.intent.clone(),
                    context: context.clone(),
                    source: meta.source,
                });
                drop(pending);
                bus.send(Launch {
                    app,
                    intent: meta.intent,
                    context,
                });
                IntentResult::None
            }
        };
        Ok(IntentResolution {
            intent: choice.intent,
            handler: choice.handler,
            result,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent() -> Agent {
        Agent::new(Directory::default(), None)
    }

    fn quote(n: u32) -> Context {
        Context::valuation().value(f64::from(n)).into()
    }

    #[test]
    fn private_channels_are_forgotten_when_let_go_and_never_add_up() {
        let agent = agent();
        agent.remember(&Channel::Private(0), &quote(0));
        assert!(agent.newest(&Channel::Private(0), "*").is_some());
        agent.forget(&Channel::Private(0));
        assert!(agent.newest(&Channel::Private(0), "*").is_none());
        // One a raise, never let go: only the newest are kept.
        agent.remember(&Channel::Red, &quote(1));
        for n in 0..10_000 {
            agent.remember(&Channel::Private(u64::from(n)), &quote(n));
        }
        assert!(agent.others.borrow().len() <= MOST_CHANNELS);
        assert!(agent.newest(&Channel::Private(9_999), "*").is_some());
        assert!(agent.newest(&Channel::Private(0), "*").is_none());
        assert!(
            agent.newest(&Channel::Red, "*").is_some(),
            "a user channel stays"
        );
        // An app channel is shared by name: letting go is for private ones.
        agent.remember(&Channel::App("prices".into()), &quote(2));
        agent.forget(&Channel::App("prices".into()));
        assert!(agent.newest(&Channel::App("prices".into()), "*").is_some());
    }
}
