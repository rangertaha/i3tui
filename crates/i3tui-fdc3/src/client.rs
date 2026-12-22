//! A client of the desktop-wide agent, the `i3tui-fdc3` daemon, on its
//! unix socket. [`Client::connect`] finds none when no agent runs, so an
//! app can fall back to the in-process `Fdc3` module.
//!
//! ```no_run
//! use i3tui_fdc3::{Client, Context};
//!
//! # fn main() -> std::io::Result<()> {
//! match Client::connect("charts")? {
//!     Some(mut agent) => {
//!         let msft: Context = Context::instrument().ticker("MSFT").into();
//!         agent.broadcast("red", &msft)?;
//!     }
//!     None => { /* no agent running: keep to the app's own */ }
//! }
//! # Ok(())
//! # }
//! ```

use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::Context;
use crate::protocol::{
    AddContextListenerRequest, AddIntentListenerRequest, AppIdentifier, AppIntent, Body,
    BroadcastRequest, ChannelInfo, Empty, FindIntentRequest, GetCurrentContextRequest, Hello,
    ImplementationMetadata, IntentEvent, IntentResolutionInfo, IntentResultInfo,
    IntentResultRequest, JoinUserChannelRequest, LONGEST_LINE, Message, OpenRequest,
    RaiseIntentRequest, Unsubscribe, Uuids, response_kind,
};

/// The variable that names the agent's socket, over the default.
pub const SOCKET_VAR: &str = "I3TUI_FDC3_SOCKET";

/// How long a request waits for its answer, unless set.
pub const ANSWER_WAIT: Duration = Duration::from_secs(5);

/// The most messages kept that came while waiting for an answer. Past
/// it the oldest go.
const MOST_QUEUED: usize = 1024;

/// The agent's socket: `$I3TUI_FDC3_SOCKET`, else
/// `$XDG_RUNTIME_DIR/i3tui/fdc3.sock`. None when neither is set.
#[must_use]
pub fn socket_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(SOCKET_VAR).filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|p| !p.is_empty())
        .map(|dir| PathBuf::from(dir).join("i3tui").join("fdc3.sock"))
}

/// A raise answered: where it went, or the apps to choose from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaiseAnswer {
    /// Taken, by this instance. The result comes as a
    /// `raiseIntentResultResponse` with `request` as its `requestUuid`
    /// ([`Client::raise_result`]).
    Resolved {
        /// Where it went.
        resolution: IntentResolutionInfo,
        /// The raise's request id.
        request: String,
    },
    /// Several take it: raise it again naming one.
    Choose(AppIntent),
}

/// One app instance's connection to the agent.
pub struct Client {
    stream: UnixStream,
    identity: AppIdentifier,
    uuids: Uuids,
    /// Bytes read past the last whole line: at most [`LONGEST_LINE`],
    /// past which the connection is refused.
    partial: Vec<u8>,
    /// What came while waiting for an answer: at most [`MOST_QUEUED`].
    queued: VecDeque<Message>,
    wait: Option<Duration>,
}

impl Client {
    /// Connects to the agent at [`socket_path`] as an instance of app
    /// `app_id`. None when there's no socket or nothing answers on it:
    /// no agent runs.
    pub fn connect(app_id: &str) -> io::Result<Option<Self>> {
        let Some(path) = socket_path() else {
            return Ok(None);
        };
        match Self::connect_to(&path, app_id) {
            Ok(client) => Ok(Some(client)),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Connects to the agent at `path` as an instance of app `app_id`.
    pub fn connect_to(path: &Path, app_id: &str) -> io::Result<Self> {
        let stream = UnixStream::connect(path)?;
        let mut client = Self {
            stream,
            identity: AppIdentifier::default(),
            uuids: Uuids::default(),
            partial: Vec::new(),
            queued: VecDeque::new(),
            wait: Some(ANSWER_WAIT),
        };
        let answer = client.request(Body::Hello(Hello {
            app_id: app_id.to_owned(),
        }))?;
        if let Body::HelloResponse(hello) = answer
            && let Some(identity) = hello.app_identifier
        {
            client.identity = identity;
        }
        Ok(client)
    }

    /// Who this instance is, as the agent named it.
    #[must_use]
    pub const fn identity(&self) -> &AppIdentifier {
        &self.identity
    }

    /// How long a request waits for its answer, and [`Client::next_message`] for
    /// a message: none for ever. [`ANSWER_WAIT`] unless set.
    pub const fn set_wait(&mut self, wait: Option<Duration>) {
        self.wait = wait;
    }

    /// Sends `body` as a request and waits for its answer. Whatever else
    /// comes meanwhile is kept for [`Client::next_message`]. An answer with an
    /// error is an `Err` of that error.
    pub fn request(&mut self, body: Body) -> io::Result<Body> {
        let expected = response_kind(body.kind()).unwrap_or_default();
        let uuid = self.uuids.next_uuid();
        self.send(&Message::request(body, uuid.clone()))?;
        let message = self.answer_to(&uuid, &expected)?;
        if let Some(error) = message.error() {
            return Err(io::Error::other(error.to_owned()));
        }
        Ok(message.body)
    }

    /// Waits for the message of type `kind` answering request `uuid`.
    fn answer_to(&mut self, uuid: &str, kind: &str) -> io::Result<Message> {
        let deadline = self.wait.map(|wait| Instant::now() + wait);
        let answers =
            |m: &Message| m.kind() == kind && m.meta.request_uuid.as_deref() == Some(uuid);
        if let Some(at) = self.queued.iter().position(answers)
            && let Some(message) = self.queued.remove(at)
        {
            return Ok(message);
        }
        loop {
            let left = match deadline {
                Some(deadline) => Some(
                    deadline
                        .checked_duration_since(Instant::now())
                        .filter(|left| !left.is_zero())
                        .ok_or_else(|| io::Error::new(ErrorKind::TimedOut, "no answer"))?,
                ),
                None => None,
            };
            let Some(message) = self.read_message(left)? else {
                continue;
            };
            if answers(&message) {
                return Ok(message);
            }
            self.queue(message);
        }
    }

    /// The next message the agent pushed (an event, or a late answer
    /// like a raise's result), waiting as [`Client::set_wait`] says.
    /// None when none came in time.
    pub fn next_message(&mut self) -> io::Result<Option<Message>> {
        if let Some(message) = self.queued.pop_front() {
            return Ok(Some(message));
        }
        self.read_message(self.wait)
    }

    /// Broadcasts `context` on `channel` (an id, a user channel's name,
    /// or an app channel's).
    pub fn broadcast(&mut self, channel: &str, context: &Context) -> io::Result<()> {
        self.request(Body::BroadcastRequest(BroadcastRequest {
            channel_id: channel.to_owned(),
            context: context.clone(),
        }))
        .map(drop)
    }

    /// Joins user channel `channel`, by id or name.
    pub fn join(&mut self, channel: &str) -> io::Result<()> {
        self.request(Body::JoinUserChannelRequest(JoinUserChannelRequest {
            channel_id: channel.to_owned(),
        }))
        .map(drop)
    }

    /// Leaves the user channel it's on.
    pub fn leave(&mut self) -> io::Result<()> {
        self.request(Body::LeaveCurrentChannelRequest(Empty {}))
            .map(drop)
    }

    /// The user channel it's on.
    pub fn current_channel(&mut self) -> io::Result<Option<ChannelInfo>> {
        match self.request(Body::GetCurrentChannelRequest(Empty {}))? {
            Body::GetCurrentChannelResponse(answer) => Ok(answer.channel),
            _ => Ok(None),
        }
    }

    /// The user channels.
    pub fn user_channels(&mut self) -> io::Result<Vec<ChannelInfo>> {
        match self.request(Body::GetUserChannelsRequest(Empty {}))? {
            Body::GetUserChannelsResponse(answer) => Ok(answer.user_channels.unwrap_or_default()),
            _ => Ok(Vec::new()),
        }
    }

    /// The newest context of type `kind` (any, when none) on `channel`.
    pub fn current_context(
        &mut self,
        channel: &str,
        kind: Option<&str>,
    ) -> io::Result<Option<Context>> {
        let body = Body::GetCurrentContextRequest(GetCurrentContextRequest {
            channel_id: channel.to_owned(),
            context_type: kind.map(str::to_owned),
        });
        match self.request(body)? {
            Body::GetCurrentContextResponse(answer) => Ok(answer.context),
            _ => Ok(None),
        }
    }

    /// Listens for contexts of type `kind` (any, when none) on `channel`
    /// (none: the user channel it's on). They come as `broadcastEvent`s
    /// from [`Client::next_message`]. The listener's id.
    pub fn add_context_listener(
        &mut self,
        channel: Option<&str>,
        kind: Option<&str>,
    ) -> io::Result<String> {
        let body = Body::AddContextListenerRequest(AddContextListenerRequest {
            channel_id: channel.map(str::to_owned),
            context_type: kind.map(str::to_owned),
        });
        listener_id(&self.request(body)?)
    }

    /// Stops context listener `uuid`.
    pub fn remove_context_listener(&mut self, uuid: &str) -> io::Result<()> {
        let body = Body::ContextListenerUnsubscribeRequest(Unsubscribe {
            listener_uuid: uuid.to_owned(),
        });
        self.request(body).map(drop)
    }

    /// Handles `intent`, for contexts of `contexts` (none: as the app
    /// directory says, else any). Raises come as `intentEvent`s from
    /// [`Client::next_message`], answered by [`Client::result`]. The listener's
    /// id.
    pub fn add_intent_listener(&mut self, intent: &str, contexts: &[String]) -> io::Result<String> {
        let body = Body::AddIntentListenerRequest(AddIntentListenerRequest {
            intent: intent.to_owned(),
            context_types: (!contexts.is_empty()).then(|| contexts.to_vec()),
        });
        listener_id(&self.request(body)?)
    }

    /// Raises `intent` with `context`, to `app` if named. A raise held
    /// for an app the directory starts waits up to its timeout, so give
    /// [`Client::set_wait`] more than 30 s for one.
    pub fn raise(
        &mut self,
        intent: &str,
        context: &Context,
        app: Option<AppIdentifier>,
    ) -> io::Result<RaiseAnswer> {
        let body = Body::RaiseIntentRequest(RaiseIntentRequest {
            intent: intent.to_owned(),
            context: context.clone(),
            app,
        });
        let uuid = self.uuids.next_uuid();
        self.send(&Message::request(body, uuid.clone()))?;
        let message = self.answer_to(&uuid, "raiseIntentResponse")?;
        if let Some(error) = message.error() {
            return Err(io::Error::other(error.to_owned()));
        }
        match message.body {
            Body::RaiseIntentResponse(answer) => {
                match (answer.intent_resolution, answer.app_intent) {
                    (Some(resolution), _) => Ok(RaiseAnswer::Resolved {
                        resolution,
                        request: uuid,
                    }),
                    (None, Some(app_intent)) => Ok(RaiseAnswer::Choose(app_intent)),
                    (None, None) => Err(io::Error::other("an empty raiseIntentResponse")),
                }
            }
            _ => Err(io::Error::other("not a raiseIntentResponse")),
        }
    }

    /// Waits for the result of raise `request` (from
    /// [`RaiseAnswer::Resolved`]).
    pub fn raise_result(&mut self, request: &str) -> io::Result<IntentResultInfo> {
        let message = self.answer_to(request, "raiseIntentResultResponse")?;
        if let Some(error) = message.error() {
            return Err(io::Error::other(error.to_owned()));
        }
        match message.body {
            Body::RaiseIntentResultResponse(answer) => Ok(answer.intent_result.unwrap_or_default()),
            _ => Ok(IntentResultInfo::default()),
        }
    }

    /// Answers intent event `event` (with id `event_uuid`) with `result`.
    pub fn result(
        &mut self,
        event: &IntentEvent,
        event_uuid: &str,
        result: IntentResultInfo,
    ) -> io::Result<()> {
        let body = Body::IntentResultRequest(IntentResultRequest {
            intent_event_uuid: event_uuid.to_owned(),
            raise_intent_request_uuid: event.raise_intent_request_uuid.clone(),
            intent_result: result,
            error: None,
        });
        self.request(body).map(drop)
    }

    /// Answers intent event `event` (with id `event_uuid`) with no result,
    /// for `why`: the raiser hears it as the result's error.
    pub fn reject(&mut self, event: &IntentEvent, event_uuid: &str, why: &str) -> io::Result<()> {
        let body = Body::IntentResultRequest(IntentResultRequest {
            intent_event_uuid: event_uuid.to_owned(),
            raise_intent_request_uuid: event.raise_intent_request_uuid.clone(),
            intent_result: IntentResultInfo::default(),
            error: Some(why.to_owned()),
        });
        self.request(body).map(drop)
    }

    /// The apps `intent` would go to with `context` (any, when none).
    pub fn find_intent(
        &mut self,
        intent: &str,
        context: Option<&Context>,
    ) -> io::Result<AppIntent> {
        let body = Body::FindIntentRequest(FindIntentRequest {
            intent: intent.to_owned(),
            context: context.cloned(),
            result_type: None,
        });
        match self.request(body)? {
            Body::FindIntentResponse(answer) => Ok(answer.app_intent.unwrap_or_default()),
            _ => Ok(AppIntent::default()),
        }
    }

    /// Starts app `app_id` from the directory, `context` for its first
    /// listener of that type.
    pub fn open(&mut self, app_id: &str, context: Option<&Context>) -> io::Result<AppIdentifier> {
        let body = Body::OpenRequest(OpenRequest {
            app: AppIdentifier {
                app_id: app_id.to_owned(),
                instance_id: None,
            },
            context: context.cloned(),
        });
        match self.request(body)? {
            Body::OpenResponse(answer) => Ok(answer.app_identifier.unwrap_or_default()),
            _ => Ok(AppIdentifier::default()),
        }
    }

    /// The agent, and this instance as it knows it.
    pub fn info(&mut self) -> io::Result<ImplementationMetadata> {
        match self.request(Body::GetInfoRequest(Empty {}))? {
            Body::GetInfoResponse(answer) => Ok(answer.implementation_metadata.unwrap_or_default()),
            _ => Ok(ImplementationMetadata::default()),
        }
    }

    /// Sends one message, a line.
    pub fn send(&mut self, message: &Message) -> io::Result<()> {
        let mut line = message.to_line().into_bytes();
        line.push(b'\n');
        self.stream.write_all(&line)?;
        self.stream.flush()
    }

    /// Keeps a message that came while waiting for another.
    fn queue(&mut self, message: Message) {
        if self.queued.len() >= MOST_QUEUED {
            self.queued.pop_front();
        }
        self.queued.push_back(message);
    }

    /// The next message, waiting up to `wait` (none: for ever). None
    /// when none came in time. A line that doesn't read is skipped.
    fn read_message(&mut self, wait: Option<Duration>) -> io::Result<Option<Message>> {
        let deadline = wait.map(|wait| Instant::now() + wait);
        loop {
            if let Some(end) = self.partial.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.partial.drain(..=end).collect();
                let text = String::from_utf8_lossy(&line);
                if text.trim().is_empty() {
                    continue;
                }
                if let Ok(message) = Message::parse(&text) {
                    return Ok(Some(message));
                }
                continue;
            }
            if self.partial.len() > LONGEST_LINE {
                return Err(io::Error::new(ErrorKind::InvalidData, "a line too long"));
            }
            let left = match deadline {
                Some(deadline) => match deadline.checked_duration_since(Instant::now()) {
                    Some(left) if !left.is_zero() => Some(left),
                    _ => return Ok(None),
                },
                None => None,
            };
            self.stream.set_read_timeout(left)?;
            let mut chunk = [0u8; 8192];
            match self.stream.read(&mut chunk) {
                Ok(0) => {
                    return Err(io::Error::new(
                        ErrorKind::UnexpectedEof,
                        "the agent hung up",
                    ));
                }
                Ok(n) => self.partial.extend_from_slice(&chunk[..n]),
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    return Ok(None);
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }
}

/// A listener's id, from its response.
fn listener_id(body: &Body) -> io::Result<String> {
    match body {
        Body::AddContextListenerResponse(answer) | Body::AddIntentListenerResponse(answer) => {
            answer
                .listener_uuid
                .clone()
                .ok_or_else(|| io::Error::other("no listenerUUID"))
        }
        _ => Err(io::Error::other("not a listener's response")),
    }
}
