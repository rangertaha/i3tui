//! The hooks a container takes part with: `use_fdc3` to broadcast and
//! raise, and listeners for contexts and intents.

use std::future::{Ready, ready};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use i3tui_kernel::{Bus, Cx};

use crate::agent::{AgentRef, Broadcast, Disconnected, HandlerFn, Joined};
use crate::intent::{ContextMeta, IntentChoice, IntentResolution, IntentResult, ResolveError};
use crate::{Channel, Context};

/// The next private channel's number, unique in the process.
static NEXT_PRIVATE: AtomicU64 = AtomicU64::new(0);

/// What a raise gives: ready at once, so `use_task` takes it, and
/// `into_inner()` reads it where you don't need a future.
pub type Raised = Ready<Result<IntentResolution, ResolveError>>;

/// A container's way into the agent, from [`UseFdc3::use_fdc3`]. Clone
/// it into callbacks.
#[derive(Clone)]
pub struct Desktop {
    agent: Option<AgentRef>,
    bus: Bus,
    channel: Option<Channel>,
    me: Rc<str>,
}

impl Desktop {
    /// The channel this container is on.
    #[must_use]
    pub const fn channel(&self) -> Option<&Channel> {
        self.channel.as_ref()
    }

    /// Broadcasts `context` on this container's channel, to every other
    /// container on it. On no channel it broadcasts nothing.
    pub fn broadcast(&self, context: impl Into<Context>) {
        if let Some(channel) = &self.channel {
            send(self.bus, channel.clone(), context.into(), &self.me);
        }
    }

    /// The newest context of `kind` (`*`: any) on this container's
    /// channel, FDC3's `getCurrentContext`.
    #[must_use]
    pub fn current_context(&self, kind: &str) -> Option<Context> {
        newest(self.agent.as_ref(), self.channel.as_ref()?, kind)
    }

    /// The app channel named `name`, shared by everything that asks for
    /// it by that name.
    #[must_use]
    pub fn app_channel(&self, name: &str) -> ChannelHandle {
        self.handle(Channel::App(name.to_owned()))
    }

    /// A new private channel, for one intent's result stream: give it
    /// back as `IntentResult::Channel`.
    #[must_use]
    pub fn private_channel(&self) -> ChannelHandle {
        self.handle(Channel::Private(
            NEXT_PRIVATE.fetch_add(1, Ordering::Relaxed),
        ))
    }

    fn handle(&self, channel: Channel) -> ChannelHandle {
        ChannelHandle {
            channel,
            bus: self.bus,
            me: Rc::clone(&self.me),
        }
    }

    /// Raises `intent` with `context`. One handler takes it there, of
    /// several the module's resolver picks, and with none running the
    /// app directory says what to start.
    pub fn raise_intent(&self, intent: &str, context: impl Into<Context>) -> Raised {
        ready(self.raise(Some(intent), context.into()))
    }

    /// Raises `context` with no intent named: the handler picked says
    /// which intent it took it as.
    pub fn raise_intent_for_context(&self, context: impl Into<Context>) -> Raised {
        ready(self.raise(None, context.into()))
    }

    /// The handlers a raise of `intent` with `context` could go to.
    #[must_use]
    pub fn find_intent(&self, intent: &str, context: &Context) -> Vec<IntentChoice> {
        self.agent
            .as_ref()
            .map(|agent| agent.0.find(Some(intent), context))
            .unwrap_or_default()
    }

    fn raise(
        &self,
        intent: Option<&str>,
        context: Context,
    ) -> Result<IntentResolution, ResolveError> {
        let agent = self.agent.as_ref().ok_or(ResolveError::NoAgent)?;
        agent.0.raise(intent, context, &self.me, self.bus)
    }
}

/// An app or private channel, from [`Desktop::app_channel`] or
/// [`Desktop::private_channel`].
#[derive(Clone, Debug)]
pub struct ChannelHandle {
    channel: Channel,
    bus: Bus,
    me: Rc<str>,
}

impl ChannelHandle {
    /// The channel.
    #[must_use]
    pub const fn channel(&self) -> &Channel {
        &self.channel
    }

    /// Broadcasts `context` on it, to everything listening but this
    /// container.
    pub fn broadcast(&self, context: impl Into<Context>) {
        send(self.bus, self.channel.clone(), context.into(), &self.me);
    }

    /// Lets a private channel go, FDC3's `disconnect`: the agent forgets
    /// what was broadcast on it. An app channel is shared by name, so
    /// this does nothing to one.
    pub fn disconnect(&self) {
        if matches!(self.channel, Channel::Private(_)) {
            self.bus.send(Disconnected(self.channel.clone()));
        }
    }
}

impl AsRef<Channel> for ChannelHandle {
    fn as_ref(&self) -> &Channel {
        &self.channel
    }
}

/// What a context listener heard: the newest context of its type.
#[derive(Debug, Clone, PartialEq)]
pub struct Listened(Option<Context>);

impl Listened {
    /// The newest context, `None` before any came.
    #[must_use]
    pub fn get(&self) -> Option<Context> {
        self.0.clone()
    }
}

fn send(bus: Bus, channel: Channel, context: Context, me: &Rc<str>) {
    bus.send(Broadcast {
        channel,
        context,
        from: Rc::clone(me),
    });
}

fn newest(agent: Option<&AgentRef>, channel: &Channel, kind: &str) -> Option<Context> {
    agent?.0.newest(channel, kind)
}

/// The FDC3 hooks, on [`Cx`]. Like every hook, call them at the top of a
/// render, in the same order each time.
pub trait UseFdc3 {
    /// A handle to broadcast and raise from, on this container's
    /// channel.
    fn use_fdc3(&mut self) -> Desktop;

    /// The newest context of `kind` (`*`: any) on this container's
    /// channel. A new one renders the container again. It never hears
    /// its own broadcasts.
    fn use_context_listener(&mut self, kind: &str) -> Listened;

    /// [`UseFdc3::use_context_listener`] on `channel`, whatever channel
    /// this container is on.
    fn use_channel_listener(&mut self, channel: &impl AsRef<Channel>, kind: &str) -> Listened;

    /// Handles `intent` for contexts of `contexts` (none: any) while this
    /// container is mounted. `handler` gives the raiser its result.
    fn use_intent_listener<'a>(
        &mut self,
        intent: &str,
        contexts: impl IntoIterator<Item = &'a str>,
        handler: impl Fn(&Context, &ContextMeta) -> IntentResult + 'static,
    );
}

impl UseFdc3 for Cx {
    fn use_fdc3(&mut self) -> Desktop {
        let agent = self.use_context::<AgentRef>();
        let channel = self.use_context::<Joined>().and_then(|joined| joined.0);
        Desktop {
            agent,
            bus: self.use_bus(),
            channel,
            me: Rc::from(self.path()),
        }
    }

    fn use_context_listener(&mut self, kind: &str) -> Listened {
        let desktop = self.use_fdc3();
        listen(self, &desktop, desktop.channel.clone(), kind)
    }

    fn use_channel_listener(&mut self, channel: &impl AsRef<Channel>, kind: &str) -> Listened {
        let desktop = self.use_fdc3();
        listen(self, &desktop, Some(channel.as_ref().clone()), kind)
    }

    fn use_intent_listener<'a>(
        &mut self,
        intent: &str,
        contexts: impl IntoIterator<Item = &'a str>,
        handler: impl Fn(&Context, &ContextMeta) -> IntentResult + 'static,
    ) {
        let desktop = self.use_fdc3();
        let handler: Rc<HandlerFn> = Rc::new(handler);
        let run = self.use_ref(|| Rc::clone(&handler));
        *run.borrow_mut() = handler;
        let contexts: Vec<String> = contexts.into_iter().map(str::to_owned).collect();
        let deps = (
            intent.to_owned(),
            contexts,
            desktop.channel.clone(),
            desktop.me.to_string(),
        );
        let agent = desktop.agent;
        self.use_effect(deps, move |(intent, contexts, channel, path)| {
            let id = agent.as_ref().map(|a| {
                a.0.add_handler(intent, contexts, path, channel.clone(), run)
            });
            move || {
                if let (Some(agent), Some(id)) = (agent, id) {
                    agent.0.remove_handler(id);
                }
            }
        });
    }
}

/// The listener both context hooks share: the newest of `kind` on
/// `channel`, kept with the channel it came on so a container that
/// moves to another channel reads that one's.
fn listen(cx: &mut Cx, desktop: &Desktop, channel: Option<Channel>, kind: &str) -> Listened {
    let agent = desktop.agent.clone();
    let heard = cx.use_state(|| {
        let found = channel
            .as_ref()
            .and_then(|on| newest(agent.as_ref(), on, kind));
        (channel.clone(), found)
    });
    let (on, found) = heard.get();
    let value = if on == channel {
        found
    } else {
        let value = channel
            .as_ref()
            .and_then(|on| newest(agent.as_ref(), on, kind));
        // Kept with the channel it's on now. What it heard on the one
        // before goes stale while it's away, and coming back would show
        // that.
        heard.set((channel.clone(), value.clone()));
        value
    };
    let kind = kind.to_owned();
    let me = Rc::clone(&desktop.me);
    cx.use_subscribe(move |sent: &Broadcast| {
        if channel.as_ref() == Some(&sent.channel) && sent.from != me && sent.context.is(&kind) {
            heard.set((channel.clone(), Some(sent.context.clone())));
        }
    });
    Listened(value)
}
