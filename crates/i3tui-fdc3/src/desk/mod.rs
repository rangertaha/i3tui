//! The desktop-wide agent: the user channels and the contexts on every
//! channel, each app instance's listeners, the intent handlers, raises
//! in flight and the app directory. No kernel and no I/O: a host feeds
//! it messages from its connections and delivers the [`Effect`]s it
//! gives back. The `i3tui-fdc3` daemon serves it on a unix socket, and
//! imux from its own server.
//!
//! ```
//! use std::time::Instant;
//! use i3tui_fdc3::protocol::{Body, BroadcastRequest, Hello, Message};
//! use i3tui_fdc3::{Agent, Context, Directory, Effect};
//!
//! let mut agent = Agent::new(Directory::default());
//! let now = Instant::now();
//! let hello = |app: &str| Message::request(Body::Hello(Hello { app_id: app.into() }), "1".into());
//! agent.handle(1, hello("chart"), now);
//! agent.handle(2, hello("blotter"), now);
//! agent.handle_line(1, r#"{"type":"joinUserChannelRequest","payload":{"channelId":"red"},"meta":{"requestUuid":"2"}}"#, now);
//! agent.handle_line(1, r#"{"type":"addContextListenerRequest","payload":{"channelId":null,"contextType":null},"meta":{"requestUuid":"3"}}"#, now);
//! let sent = agent.handle(2, Message::request(Body::BroadcastRequest(BroadcastRequest {
//!     channel_id: "red".into(),
//!     context: Context::instrument().ticker("MSFT").into(),
//! }), "4".into()), now);
//! assert!(sent.iter().any(|e| matches!(e, Effect::Send { to: 1, message } if message.kind() == "broadcastEvent")));
//! ```

mod channels;
mod command;
mod intents;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use i3tui_core::config::ChannelDef;
use i3tui_text::bounded::Ring;
use serde_json::json;

use crate::directory::{AppRecord, Directory, takes_kind};
use crate::protocol::{
    AddContextListenerRequest, AddIntentListenerRequest, AppIdentifier, AppMetadata, Body,
    BroadcastEvent, ChannelChangedEvent, CurrentChannel, CurrentContext, Done,
    GetCurrentContextRequest, HelloResponse, ImplementationMetadata, Info, ListenerAdded, Message,
    OpenResponse, OptionalFeatures, ProtocolError, RaiseIntentResponse, UserChannels, Uuids,
};
use crate::store::Contexts;
use crate::{Context, ResolveError};

pub use channels::ChannelChange;
pub use intents::RaiseOutcome;

/// An app instance: one connection, by the host's number for it.
pub type InstanceId = u64;

/// The most app instances at once. A hello past it is refused.
pub const MOST_INSTANCES: usize = 1024;

/// The most context listeners, and the most intent listeners, one
/// instance adds. One past it is refused.
pub const MOST_LISTENERS: usize = 256;

/// How long a raise waits for the app the directory started for it to
/// add a listener for the intent, before it fails with
/// `IntentDeliveryFailed`.
pub const LAUNCH_WAIT: Duration = Duration::from_secs(30);

/// The most `openRequest` contexts held for the app opened to take.
const MOST_OPENS: usize = 32;

/// What the host does for the agent.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Sends `message` to instance `to`.
    Send {
        /// The instance.
        to: InstanceId,
        /// The message, a line of [`Message::to_line`] on the wire.
        message: Message,
    },
    /// Starts `app` from the directory, for a raise of `intent` that no
    /// running instance takes, or for an `openRequest`. If it doesn't
    /// start, tell [`Agent::launch_failed`].
    Open {
        /// The app.
        app: AppRecord,
        /// The intent it's started for; none for an open.
        intent: Option<String>,
    },
}

/// A handler a raise could go to, as a resolver sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The intent it handles the context as.
    pub intent: String,
    /// The app, and the instance for one running.
    pub app: AppMetadata,
    /// Whether it's running, not an app the directory would start.
    pub running: bool,
}

/// What a resolver says to a raise several handlers take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// This one of the choices.
    One(usize),
    /// Answer the raiser with the choices, for it to raise again naming
    /// one. FDC3's `appIntent`, and what happens with no resolver.
    Ask,
    /// Hold the raise until the host calls [`Agent::choose`], as a host
    /// that asks the person does.
    Hold,
}

/// Picks among several handlers.
type Resolver = Box<dyn Fn(&[Choice]) -> Pick + Send>;

/// A context listener of an instance.
struct ContextListener {
    uuid: String,
    /// The channel; none for the instance's user channel.
    channel: Option<String>,
    /// The type; none for any.
    kind: Option<String>,
}

/// An intent listener of an instance.
struct IntentListener {
    uuid: String,
    intent: String,
    /// The context types it takes; none for any. As many as the app
    /// names.
    contexts: Vec<String>,
}

/// An app instance, what it listens to and the channel it's on.
struct Instance {
    app: String,
    /// The directory's app a host started it for ([`Agent::started_for`]).
    started_for: Option<String>,
    /// The user channel's id.
    channel: Option<String>,
    /// At most [`MOST_LISTENERS`].
    contexts: Vec<ContextListener>,
    /// At most [`MOST_LISTENERS`].
    intents: Vec<IntentListener>,
}

/// A context an `openRequest` gave, for the app opened to take.
struct Opening {
    app: String,
    context: Context,
    until: Instant,
}

/// The desktop-wide agent. See the module's docs.
pub struct Agent {
    /// At most [`MOST_INSTANCES`]: a hello past it is refused.
    instances: HashMap<InstanceId, Instance>,
    /// The newest context of each type on each channel, bounded as
    /// [`Contexts`] says.
    contexts: Contexts<String>,
    /// The user channels: at most the config's `MOST_CHANNELS`, which
    /// [`ChannelChange::Add`] keeps to.
    channels: Vec<ChannelDef>,
    /// The ones it started with, as many as the host gave.
    starting_channels: Vec<ChannelDef>,
    /// Whether `channels` were changed or loaded since it started.
    own_channels: bool,
    directory: Directory,
    /// At most [`intents::MOST_RAISES`]: the oldest are forgotten.
    raises: Vec<intents::Raise>,
    /// The apps started for raises, until when they're waited for: one
    /// per app in the directory at most.
    starting: HashMap<String, Instant>,
    /// The last [`MOST_OPENS`].
    opens: Ring<Opening>,
    resolver: Option<Resolver>,
    launch_wait: Duration,
    uuids: Uuids,
    /// What the call being made gives back: bounded, as every public
    /// call that fills it empties it.
    outbox: Vec<Effect>,
}

impl Agent {
    /// An agent with the apps in `directory` and FDC3's eight user
    /// channels.
    #[must_use]
    pub fn new(directory: Directory) -> Self {
        let channels = channels::standard();
        Self {
            instances: HashMap::new(),
            contexts: Contexts::default(),
            channels: channels.clone(),
            starting_channels: channels,
            own_channels: false,
            directory,
            raises: Vec::new(),
            starting: HashMap::new(),
            opens: Ring::new(MOST_OPENS),
            resolver: None,
            launch_wait: LAUNCH_WAIT,
            uuids: Uuids::default(),
            outbox: Vec::new(),
        }
    }

    /// Starts with these user channels, not FDC3's eight: a config's.
    /// None given keeps the eight.
    #[must_use]
    pub fn channels(mut self, channels: Vec<ChannelDef>) -> Self {
        if !channels.is_empty() {
            self.channels.clone_from(&channels);
            self.starting_channels = channels;
        }
        self
    }

    /// Picks the handler when several take a raise. With none, the
    /// raiser is answered with the choices ([`Pick::Ask`]).
    #[must_use]
    pub fn resolver(mut self, f: impl Fn(&[Choice]) -> Pick + Send + 'static) -> Self {
        self.resolver = Some(Box::new(f));
        self
    }

    /// How long a raise waits for an app started for it, [`LAUNCH_WAIT`]
    /// unless set.
    #[must_use]
    pub const fn launch_wait(mut self, wait: Duration) -> Self {
        self.launch_wait = wait;
        self
    }

    /// The app directory.
    #[must_use]
    pub const fn directory(&self) -> &Directory {
        &self.directory
    }

    /// Adds the apps in `directory`, as [`Directory::merge`] does.
    pub fn merge_directory(&mut self, directory: Directory) {
        self.directory.merge(directory);
    }

    /// Instance `id` of app `app` joins. What `hello` does, for a host
    /// that knows its instances itself.
    pub fn connect(&mut self, id: InstanceId, app: &str) -> Result<AppIdentifier, String> {
        if app.trim().is_empty() {
            return Err("a hello has an appId".to_owned());
        }
        if self.instances.contains_key(&id) {
            return Err(format!("instance {id} said hello already"));
        }
        if self.instances.len() >= MOST_INSTANCES {
            return Err(format!("{MOST_INSTANCES} app instances already"));
        }
        self.instances.insert(
            id,
            Instance {
                app: app.to_owned(),
                started_for: None,
                channel: None,
                contexts: Vec::new(),
                intents: Vec::new(),
            },
        );
        Ok(self.identity(id))
    }

    /// Instance `id` runs in what the host started for the directory's app
    /// `app`, whatever name it said hello with: a context an `openRequest`
    /// gave that app goes to its listeners too. Say it before it adds one.
    pub fn started_for(&mut self, id: InstanceId, app: &str) {
        if let Some(instance) = self.instances.get_mut(&id) {
            instance.started_for = Some(app.to_owned());
        }
    }

    /// Instance `id` hears every context on its user channel, as with an
    /// `addContextListenerRequest` for any type, but a context an
    /// `openRequest` gave is left for the app's own listener. For a host
    /// whose instance is the place an app runs in, there before the app is.
    /// Gives the listener's id.
    pub fn overhear(&mut self, id: InstanceId) -> Result<String, String> {
        self.listen(id, None, None)
    }

    /// Instance `id` is gone: its listeners with it. A raise it was
    /// handling and hadn't answered fails with `IntentHandlerRejected`.
    pub fn disconnect(&mut self, id: InstanceId) -> Vec<Effect> {
        if self.instances.remove(&id).is_some() {
            self.handler_gone(id);
        }
        self.drain()
    }

    /// The instances, by id.
    pub fn instances(&self) -> impl Iterator<Item = (InstanceId, &str)> {
        self.instances.iter().map(|(id, i)| (*id, i.app.as_str()))
    }

    /// Who instance `id` is.
    #[must_use]
    pub fn identity(&self, id: InstanceId) -> AppIdentifier {
        AppIdentifier {
            app_id: self
                .instances
                .get(&id)
                .map(|i| i.app.clone())
                .unwrap_or_default(),
            instance_id: Some(id.to_string()),
        }
    }

    /// The user channel instance `id` is on.
    #[must_use]
    pub fn channel_of(&self, id: InstanceId) -> Option<&str> {
        self.instances.get(&id)?.channel.as_deref()
    }

    /// The newest context of type `kind` (any, when `None`) on `channel`
    /// (an id, or a user channel's name).
    #[must_use]
    pub fn current_context(&self, channel: &str, kind: Option<&str>) -> Option<Context> {
        let (id, _) = self.channel_key(channel);
        self.contexts.newest(&id, kind.unwrap_or("*"))
    }

    /// Reads `line` from instance `from` and handles it. A line that
    /// isn't a message is answered with an error, when it was a request.
    pub fn handle_line(&mut self, from: InstanceId, line: &str, now: Instant) -> Vec<Effect> {
        match Message::parse(line) {
            Ok(message) => self.handle(from, message, now),
            Err(error) => {
                self.refuse(from, &error);
                self.drain()
            }
        }
    }

    /// Handles `message` from instance `from`: what to send and start.
    pub fn handle(&mut self, from: InstanceId, message: Message, now: Instant) -> Vec<Effect> {
        let request = message.meta.request_uuid;
        let kind = message.body.kind();
        // The answer goes before the events the request made.
        let mark = self.outbox.len();
        let reply = if let Body::Hello(hello) = message.body {
            Some(Body::HelloResponse(
                match self.connect(from, &hello.app_id) {
                    Ok(identity) => HelloResponse {
                        app_identifier: Some(identity),
                        error: None,
                    },
                    Err(error) => HelloResponse {
                        app_identifier: None,
                        error: Some(error),
                    },
                },
            ))
        } else if crate::protocol::response_kind(kind).is_none() {
            // An event or a response sent to the agent: nothing to answer.
            None
        } else if self.instances.contains_key(&from) {
            self.request(from, message.body, request.clone(), now)
                .map(|answer| answer.unwrap_or_else(|why| failed(kind, &why)))
        } else {
            Some(failed(kind, "say hello first, with an appId"))
        };
        if let Some(reply) = reply {
            self.send_response(from, reply, request);
            if let Some(answer) = self.outbox.pop() {
                self.outbox.insert(mark, answer);
            }
        }
        self.drain()
    }

    /// A request from a known instance: its answer, or why it failed;
    /// none when the answer comes later, or it was no request.
    fn request(
        &mut self,
        from: InstanceId,
        body: Body,
        request: Option<String>,
        now: Instant,
    ) -> Option<Result<Body, String>> {
        Some(match body {
            Body::BroadcastRequest(b) => self
                .send_broadcast(Some(from), &b.channel_id, &b.context)
                .map(|_| Body::BroadcastResponse(Done::default())),
            Body::AddContextListenerRequest(r) => self
                .add_context_listener(from, r)
                .map(|uuid| Body::AddContextListenerResponse(listener(uuid))),
            Body::ContextListenerUnsubscribeRequest(r) => self
                .unsubscribe(from, &r.listener_uuid, false)
                .map(|()| Body::ContextListenerUnsubscribeResponse(Done::default())),
            Body::GetCurrentChannelRequest(_) => {
                Ok(Body::GetCurrentChannelResponse(CurrentChannel {
                    channel: self
                        .channel_of(from)
                        .and_then(|id| self.user_channel(id))
                        .map(channels::info),
                    error: None,
                }))
            }
            Body::JoinUserChannelRequest(r) => {
                match self.user_channel(&r.channel_id).map(|c| c.id.clone()) {
                    Some(id) => {
                        self.join(from, Some(id));
                        Ok(Body::JoinUserChannelResponse(Done::default()))
                    }
                    None => Err("NoChannelFound".to_owned()),
                }
            }
            Body::LeaveCurrentChannelRequest(_) => {
                self.join(from, None);
                Ok(Body::LeaveCurrentChannelResponse(Done::default()))
            }
            Body::GetUserChannelsRequest(_) => Ok(Body::GetUserChannelsResponse(UserChannels {
                user_channels: Some(self.channels.iter().map(channels::info).collect()),
                error: None,
            })),
            Body::GetCurrentContextRequest(r) => Ok(self.get_current_context(&r)),
            Body::RaiseIntentRequest(r) => {
                return self
                    .raise(Some(from), request, r, now)
                    .map(|raised| match raised {
                        RaiseOutcome::Asked(app_intent) => {
                            Some(Body::RaiseIntentResponse(RaiseIntentResponse {
                                app_intent: Some(app_intent),
                                ..RaiseIntentResponse::default()
                            }))
                        }
                        // Answered when it reaches its handler.
                        _ => None,
                    })
                    .transpose();
            }
            Body::AddIntentListenerRequest(r) => self
                .add_intent_listener(from, r, now)
                .map(|uuid| Body::AddIntentListenerResponse(listener(uuid))),
            Body::IntentListenerUnsubscribeRequest(r) => self
                .unsubscribe(from, &r.listener_uuid, true)
                .map(|()| Body::IntentListenerUnsubscribeResponse(Done::default())),
            Body::IntentResultRequest(r) => self
                .result(
                    Some(from),
                    &r.raise_intent_request_uuid,
                    r.error.map_or(Ok(r.intent_result), Err),
                )
                .map(|_| Body::IntentResultResponse(Done::default())),
            Body::FindIntentRequest(r) => {
                self.find_intent(&r.intent, r.context.as_ref())
                    .map(|app_intent| {
                        Body::FindIntentResponse(crate::protocol::FindIntentResponse {
                            app_intent: Some(app_intent),
                            error: None,
                        })
                    })
            }
            Body::OpenRequest(r) => self.open(&r.app.app_id, r.context, now).map(|app| {
                Body::OpenResponse(OpenResponse {
                    app_identifier: Some(app),
                    error: None,
                })
            }),
            Body::GetInfoRequest(_) => Ok(Body::GetInfoResponse(self.info(from))),
            _ => return None,
        })
    }

    /// `getCurrentContextRequest`'s answer.
    fn get_current_context(&self, r: &GetCurrentContextRequest) -> Body {
        let kind = r.context_type.as_deref().filter(|k| *k != "*");
        Body::GetCurrentContextResponse(CurrentContext {
            context: self.current_context(&r.channel_id, kind),
            error: None,
        })
    }

    /// `getInfoResponse`'s payload, for instance `from`.
    fn info(&self, from: InstanceId) -> Info {
        let me = self.identity(from);
        Info {
            implementation_metadata: Some(ImplementationMetadata {
                fdc3_version: crate::protocol::FDC3_VERSION.to_owned(),
                provider: "i3tui".to_owned(),
                provider_version: env!("CARGO_PKG_VERSION").to_owned(),
                optional_features: OptionalFeatures {
                    originating_app_metadata: true,
                    user_channel_membership_apis: true,
                    desktop_agent_bridging: false,
                },
                app_metadata: AppMetadata {
                    title: self.directory.app(&me.app_id).map(|a| a.title().to_owned()),
                    app_id: me.app_id,
                    instance_id: me.instance_id,
                },
            }),
            error: None,
        }
    }

    /// Broadcasts `context` on `channel` (an id, a user channel's name,
    /// or an app channel's), from instance `from` if one: kept as the
    /// channel's newest of its type, and sent to every other instance
    /// listening there. The instances it was sent to, with what to send.
    pub fn broadcast(
        &mut self,
        from: Option<InstanceId>,
        channel: &str,
        context: &Context,
    ) -> Result<(Vec<InstanceId>, Vec<Effect>), String> {
        let told = self.send_broadcast(from, channel, context)?;
        Ok((told, self.drain()))
    }

    /// [`Agent::broadcast`], what to send left in the outbox.
    fn send_broadcast(
        &mut self,
        from: Option<InstanceId>,
        channel: &str,
        context: &Context,
    ) -> Result<Vec<InstanceId>, String> {
        check_context(context)?;
        if channel.trim().is_empty() {
            return Err("NoChannelFound".to_owned());
        }
        let (id, user) = self.channel_key(channel);
        self.contexts.remember(&id, user, context);
        let mut told: Vec<InstanceId> = self
            .instances
            .iter()
            .filter(|(at, _)| Some(**at) != from)
            .filter(|(_, instance)| {
                instance.contexts.iter().any(|l| {
                    let on = l.channel.as_deref().or(instance.channel.as_deref());
                    on == Some(id.as_str()) && l.kind.as_deref().is_none_or(|k| context.is(k))
                })
            })
            .map(|(at, _)| *at)
            .collect();
        told.sort_unstable();
        let originating_app = from.map(|from| self.identity(from));
        for to in &told {
            self.send_event(
                *to,
                Body::BroadcastEvent(BroadcastEvent {
                    channel_id: Some(id.clone()),
                    context: context.clone(),
                    originating_app: originating_app.clone(),
                }),
            );
        }
        Ok(told)
    }

    /// Puts instance `id` on user channel `channel` (an id or a name),
    /// or on none, as a host does when the person moves it: it's told
    /// with a `channelChangedEvent`, and its listeners on its user
    /// channel get the channel's newest contexts.
    pub fn set_channel(
        &mut self,
        id: InstanceId,
        channel: Option<&str>,
    ) -> Result<Vec<Effect>, String> {
        if !self.instances.contains_key(&id) {
            return Err(format!("no instance {id}"));
        }
        let channel = match channel {
            Some(name) => Some(
                self.user_channel(name)
                    .map(|c| c.id.clone())
                    .ok_or_else(|| format!("no user channel {name}"))?,
            ),
            None => None,
        };
        self.join(id, channel);
        Ok(self.drain())
    }

    /// Instance `id` joins `channel` (a user channel's id), or leaves.
    fn join(&mut self, id: InstanceId, channel: Option<String>) {
        let Some(instance) = self.instances.get_mut(&id) else {
            return;
        };
        instance.channel.clone_from(&channel);
        let kinds: Vec<Option<String>> = instance
            .contexts
            .iter()
            .filter(|l| l.channel.is_none())
            .map(|l| l.kind.clone())
            .collect();
        self.send_event(
            id,
            Body::ChannelChangedEvent(ChannelChangedEvent {
                new_channel_id: channel.clone(),
            }),
        );
        let Some(channel) = channel else { return };
        // The newest context each listener takes, each once.
        let mut sent: Vec<Context> = Vec::new();
        for kind in kinds {
            if let Some(context) = self
                .contexts
                .newest(&channel, kind.as_deref().unwrap_or("*"))
                && !sent.contains(&context)
            {
                sent.push(context);
            }
        }
        for context in sent {
            self.send_event(
                id,
                Body::BroadcastEvent(BroadcastEvent {
                    channel_id: Some(channel.clone()),
                    context,
                    originating_app: None,
                }),
            );
        }
    }

    /// Adds a context listener for instance `from`: its id.
    fn add_context_listener(
        &mut self,
        from: InstanceId,
        r: AddContextListenerRequest,
    ) -> Result<String, String> {
        let channel = r
            .channel_id
            .filter(|c| !c.trim().is_empty())
            .map(|c| self.channel_key(&c).0);
        let kind = r.context_type.filter(|k| !k.is_empty() && k != "*");
        let uuid = self.listen(from, channel, kind.clone())?;
        // A context an open gave this app, for its first listener of it.
        let instance = self.instances.get(&from);
        let apps = instance.map(|i| (i.app.clone(), i.started_for.clone()));
        let (app, started_for) = apps.unwrap_or_default();
        let mut given = Vec::new();
        self.opens.retain(|open| {
            let its = open.app == app || Some(&open.app) == started_for.as_ref();
            let takes = its && kind.as_deref().is_none_or(|k| open.context.is(k));
            if takes {
                given.push(open.context.clone());
            }
            !takes
        });
        for context in given {
            self.send_event(
                from,
                Body::BroadcastEvent(BroadcastEvent {
                    channel_id: None,
                    context,
                    originating_app: None,
                }),
            );
        }
        Ok(uuid)
    }

    /// Instance `id` listens on `channel` (none: its user channel) for
    /// `kind` (none: any): the listener's id.
    fn listen(
        &mut self,
        id: InstanceId,
        channel: Option<String>,
        kind: Option<String>,
    ) -> Result<String, String> {
        let uuid = self.uuids.next_uuid();
        let instance = self
            .instances
            .get_mut(&id)
            .ok_or_else(|| format!("no instance {id}"))?;
        if instance.contexts.len() >= MOST_LISTENERS {
            return Err(format!("{MOST_LISTENERS} context listeners already"));
        }
        instance.contexts.push(ContextListener {
            uuid: uuid.clone(),
            channel,
            kind,
        });
        Ok(uuid)
    }

    /// Takes listener `uuid` of instance `from` away: an intent one when
    /// `intent`.
    fn unsubscribe(&mut self, from: InstanceId, uuid: &str, intent: bool) -> Result<(), String> {
        let instance = self
            .instances
            .get_mut(&from)
            .ok_or_else(|| format!("no instance {from}"))?;
        let before = instance.contexts.len() + instance.intents.len();
        if intent {
            instance.intents.retain(|l| l.uuid != uuid);
        } else {
            instance.contexts.retain(|l| l.uuid != uuid);
        }
        if instance.contexts.len() + instance.intents.len() == before {
            return Err("ListenerNotFound".to_owned());
        }
        Ok(())
    }

    /// Adds an intent listener for instance `from`: its id. The context
    /// types are those given, else the directory's for the app and
    /// intent, else any. Raises held for an app started for it, that it
    /// takes, go to it now.
    fn add_intent_listener(
        &mut self,
        from: InstanceId,
        r: AddIntentListenerRequest,
        now: Instant,
    ) -> Result<String, String> {
        if r.intent.trim().is_empty() {
            return Err("an intent has a name (\"ViewChart\")".to_owned());
        }
        let app = self
            .instances
            .get(&from)
            .map(|i| i.app.clone())
            .ok_or_else(|| format!("no instance {from}"))?;
        let contexts = r.context_types.unwrap_or_else(|| {
            self.directory
                .app(&app)
                .and_then(|a| a.intents.iter().find(|d| d.name == r.intent))
                .map(|d| d.contexts.clone())
                .unwrap_or_default()
        });
        let uuid = self.uuids.next_uuid();
        let instance = self
            .instances
            .get_mut(&from)
            .ok_or_else(|| format!("no instance {from}"))?;
        if instance.intents.len() >= MOST_LISTENERS {
            return Err(format!("{MOST_LISTENERS} intent listeners already"));
        }
        instance.intents.push(IntentListener {
            uuid: uuid.clone(),
            intent: r.intent.clone(),
            contexts: contexts.clone(),
        });
        self.held_for(from, &r.intent, &contexts, now);
        Ok(uuid)
    }

    /// The channel `text` names: a user channel's id (by its id or name)
    /// and `true`, else an app channel's, as written.
    fn channel_key(&self, text: &str) -> (String, bool) {
        self.user_channel(text)
            .map_or_else(|| (text.to_owned(), false), |c| (c.id.clone(), true))
    }

    /// Answers instance `to`'s request `request` with `body`.
    fn send_response(&mut self, to: InstanceId, body: Body, request: Option<String>) {
        let uuid = self.uuids.next_uuid();
        self.outbox.push(Effect::Send {
            to,
            message: Message::response(body, request, uuid),
        });
    }

    /// Sends instance `to` an event.
    fn send_event(&mut self, to: InstanceId, body: Body) {
        let uuid = self.uuids.next_uuid();
        self.outbox.push(Effect::Send {
            to,
            message: Message::event(body, uuid),
        });
    }

    /// Answers a line that didn't read, when it was a request.
    fn refuse(&mut self, from: InstanceId, error: &ProtocolError) {
        let Some(kind) = error.kind.as_deref() else {
            return;
        };
        let Some(response) = crate::protocol::response_kind(kind) else {
            return;
        };
        let body = serde_json::from_value(json!({
            "type": response,
            "payload": { "error": error.why },
        }));
        if let Ok(body) = body {
            self.send_response(from, body, error.request_uuid.clone());
        }
    }

    /// The effects made by the call ending, taken.
    fn drain(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.outbox)
    }
}

/// The response to a request of `kind` that failed for `why`.
fn failed(kind: &str, why: &str) -> Body {
    let response = crate::protocol::response_kind(kind).unwrap_or_default();
    // Every response's payload reads from one with only an error.
    serde_json::from_value(json!({ "type": response, "payload": { "error": why } }))
        .unwrap_or_else(|_| Body::BroadcastResponse(Done::default()))
}

/// A listener added, as its response's payload.
fn listener(uuid: String) -> ListenerAdded {
    ListenerAdded {
        listener_uuid: Some(uuid),
        error: None,
    }
}

/// Whether `context` is small enough to keep and pass on.
fn check_context(context: &Context) -> Result<(), String> {
    let bytes = serde_json::to_vec(context.as_json()).map_or(0, |bytes| bytes.len());
    if bytes > crate::protocol::BIGGEST_CONTEXT {
        return Err(format!(
            "a context of more than {} MiB",
            crate::protocol::BIGGEST_CONTEXT >> 20
        ));
    }
    if context.kind().is_empty() {
        return Err("a context's type is not empty".to_owned());
    }
    Ok(())
}

/// [`ResolveError`]'s name, as the wire says it.
fn named(error: ResolveError) -> String {
    error.to_string()
}

/// Whether an intent listener takes `intent` with a context of `kind`.
fn takes(listener: &IntentListener, intent: &str, kind: &str) -> bool {
    listener.intent == intent && takes_kind(&listener.contexts, kind)
}
