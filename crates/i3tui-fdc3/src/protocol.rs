//! The wire between the desktop agent and its apps: JSON lines, one
//! message a line, shaped like FDC3's Desktop Agent Communication
//! Protocol (DACP).
//!
//! Every message is `{"type": ..., "payload": {...}, "meta": {...}}`. A
//! request's meta has a `requestUuid`; its response has the same, a
//! `responseUuid` of its own, and the request's type with `Request`
//! changed to `Response`. An event pushed to an app has an `eventUuid`.
//! A failed request is answered with `payload.error`, FDC3's name for
//! the error where it has one (`NoAppsFound`, `NoChannelFound`).
//!
//! A connection is one app instance, and its first message is a `hello`
//! with its app id:
//!
//! ```json
//! {"type":"hello","payload":{"appId":"charts"},"meta":{"requestUuid":"1","timestamp":"2026-01-02T03:04:05.000Z"}}
//! ```
//!
//! ```
//! use i3tui_fdc3::protocol::{Body, Message};
//!
//! let line = r#"{"type":"joinUserChannelRequest","payload":{"channelId":"fdc3.channel.1"},"meta":{"requestUuid":"7","timestamp":"2026-01-02T03:04:05.000Z"}}"#;
//! let message = Message::parse(line)?;
//! assert!(matches!(message.body, Body::JoinUserChannelRequest(_)));
//! assert_eq!(message.meta.request_uuid.as_deref(), Some("7"));
//! # Ok::<(), i3tui_fdc3::protocol::ProtocolError>(())
//! ```

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Context;

/// The FDC3 version spoken.
pub const FDC3_VERSION: &str = "2.2";

/// The most bytes of one line on the wire. A longer one is refused, and
/// the connection that sent it is closed.
pub const LONGEST_LINE: usize = 2 << 20;

/// The biggest context taken, as JSON bytes.
pub const BIGGEST_CONTEXT: usize = 1 << 20;

/// Who an app instance is: its app's id and, for one running, the
/// agent's id for it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppIdentifier {
    /// The app's id, its name in the app directory.
    pub app_id: String,
    /// The instance's id, given by the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
}

/// What an app is shown as: who it is and its title.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppMetadata {
    /// The app's id.
    pub app_id: String,
    /// The instance's id, for one running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    /// Its title, from the app directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// How a channel is shown.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayMetadata {
    /// Its name (`Red`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its colour, `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// A channel as the wire tells it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelInfo {
    /// Its id (`fdc3.channel.1`, an app channel's name).
    pub id: String,
    /// `user`, `app` or `private`.
    #[serde(rename = "type")]
    pub kind: String,
    /// How it's shown, for a user channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_metadata: Option<DisplayMetadata>,
}

/// An intent's name and how it's shown.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentMetadata {
    /// The intent (`ViewChart`).
    pub name: String,
    /// What it's shown as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

/// An intent and the apps that handle it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppIntent {
    /// The intent.
    pub intent: IntentMetadata,
    /// The apps, those running first.
    pub apps: Vec<AppMetadata>,
}

/// Where a raise went.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentResolutionInfo {
    /// The instance that took it.
    pub source: AppIdentifier,
    /// The intent it took it as.
    pub intent: String,
}

/// What a handler gave back: a context, a channel, or neither for none.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentResultInfo {
    /// A context.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<Context>,
    /// A channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<ChannelInfo>,
}

/// What the agent supports.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OptionalFeatures {
    /// Events say the app they came from.
    #[serde(rename = "OriginatingAppMetadata")]
    pub originating_app_metadata: bool,
    /// Apps join and leave user channels themselves.
    #[serde(rename = "UserChannelMembershipAPIs")]
    pub user_channel_membership_apis: bool,
    /// Bridged to other desktop agents.
    #[serde(rename = "DesktopAgentBridging")]
    pub desktop_agent_bridging: bool,
}

/// The agent, as `getInfo` tells it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImplementationMetadata {
    /// [`FDC3_VERSION`].
    pub fdc3_version: String,
    /// `i3tui`.
    pub provider: String,
    /// The crate's version.
    pub provider_version: String,
    /// What it supports.
    pub optional_features: OptionalFeatures,
    /// The app asking.
    pub app_metadata: AppMetadata,
}

/// A payload with nothing in it, `{}`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Empty {}

/// A response's payload that carries nothing but, when it failed, why.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Done {
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `hello`: the first message on a connection, who the app is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    /// The app's id.
    pub app_id: String,
}

/// `helloResponse`: the instance's identity.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloResponse {
    /// The app and the instance id given it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_identifier: Option<AppIdentifier>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `broadcastRequest`: a context broadcast on a channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastRequest {
    /// The channel: an id, a user channel's name, or an app channel's.
    pub channel_id: String,
    /// The context.
    pub context: Context,
}

/// `addContextListenerRequest`: contexts on a channel wanted.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddContextListenerRequest {
    /// The channel; none for whichever user channel the app is on.
    #[serde(default)]
    pub channel_id: Option<String>,
    /// The context type; none for any.
    #[serde(default)]
    pub context_type: Option<String>,
}

/// A listener added: its id.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ListenerAdded {
    /// The listener's id, to unsubscribe it by.
    #[serde(
        rename = "listenerUUID",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub listener_uuid: Option<String>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// A listener taken away, by its id.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Unsubscribe {
    /// The listener's id.
    #[serde(rename = "listenerUUID")]
    pub listener_uuid: String,
}

/// `getCurrentChannelResponse`: the user channel the app is on.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentChannel {
    /// The channel; none when on none.
    #[serde(default)]
    pub channel: Option<ChannelInfo>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `joinUserChannelRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinUserChannelRequest {
    /// The user channel, by id or name.
    pub channel_id: String,
}

/// `getUserChannelsResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserChannels {
    /// The user channels, in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_channels: Option<Vec<ChannelInfo>>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `getCurrentContextRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetCurrentContextRequest {
    /// The channel.
    pub channel_id: String,
    /// The type; none for the newest of any.
    #[serde(default)]
    pub context_type: Option<String>,
}

/// `getCurrentContextResponse`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentContext {
    /// The newest context asked for; none when there's none.
    #[serde(default)]
    pub context: Option<Context>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `raiseIntentRequest`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaiseIntentRequest {
    /// The intent.
    pub intent: String,
    /// The context.
    pub context: Context,
    /// The app, or the instance, to raise it to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<AppIdentifier>,
}

/// `raiseIntentResponse`: where it went, or the apps to choose from.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaiseIntentResponse {
    /// Where it went.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent_resolution: Option<IntentResolutionInfo>,
    /// Several take it: raise it again naming one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_intent: Option<AppIntent>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `raiseIntentResultResponse`: what the handler gave back, later.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaiseIntentResult {
    /// The result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent_result: Option<IntentResultInfo>,
    /// Why there's none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `addIntentListenerRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddIntentListenerRequest {
    /// The intent.
    pub intent: String,
    /// The context types it takes, an i3tui addition. Left out, the app
    /// directory's for this app and intent, else any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_types: Option<Vec<String>>,
}

/// `intentResultRequest`: a handler's result for a raise.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentResultRequest {
    /// The `intentEvent`'s `eventUuid`.
    #[serde(default)]
    pub intent_event_uuid: String,
    /// The `intentEvent`'s `raiseIntentRequestUuid`.
    pub raise_intent_request_uuid: String,
    /// The result; empty for none.
    #[serde(default)]
    pub intent_result: IntentResultInfo,
    /// Why the handler has none, an i3tui addition: passed to the raiser
    /// as the `raiseIntentResultResponse`'s error, in place of a result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `findIntentRequest`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindIntentRequest {
    /// The intent.
    pub intent: String,
    /// The context it would be raised with; none for any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<Context>,
    /// The result type wanted. Read, not yet matched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_type: Option<String>,
}

/// `findIntentResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindIntentResponse {
    /// The intent and the apps that take it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_intent: Option<AppIntent>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `openRequest`: an app from the directory started.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenRequest {
    /// The app.
    pub app: AppIdentifier,
    /// A context for its first listener of that type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<Context>,
}

/// `openResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenResponse {
    /// The app started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_identifier: Option<AppIdentifier>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `getInfoResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    /// The agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implementation_metadata: Option<ImplementationMetadata>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `broadcastEvent`: a context for the app's listeners.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastEvent {
    /// The channel it was broadcast on; none for one handed to an app
    /// opened with it.
    #[serde(default)]
    pub channel_id: Option<String>,
    /// The context.
    pub context: Context,
    /// Who broadcast it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub originating_app: Option<AppIdentifier>,
}

/// `intentEvent`: a raise for the app's handler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentEvent {
    /// The intent.
    pub intent: String,
    /// The context.
    pub context: Context,
    /// Who raised it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub originating_app: Option<AppIdentifier>,
    /// What to answer with, in `intentResultRequest`.
    pub raise_intent_request_uuid: String,
}

/// `channelChangedEvent`: the app was put on another user channel.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelChangedEvent {
    /// The channel now; none for none.
    #[serde(default)]
    pub new_channel_id: Option<String>,
}

/// The `type`s and their payloads, one list: the enum, its wire names
/// and [`Body::kind`].
macro_rules! bodies {
    ($($(#[$doc:meta])* $name:ident($payload:ty) = $wire:literal,)*) => {
        /// A message's `type` and `payload`.
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(tag = "type", content = "payload")]
        pub enum Body {
            $($(#[$doc])* #[serde(rename = $wire)] $name($payload),)*
        }

        impl Body {
            /// Every `type` there is.
            pub const KINDS: &'static [&'static str] = &[$($wire),*];

            /// Its `type`.
            #[must_use]
            pub const fn kind(&self) -> &'static str {
                match self {
                    $(Self::$name(_) => $wire,)*
                }
            }
        }
    };
}

bodies! {
    /// Who the app is: the first message on a connection.
    Hello(Hello) = "hello",
    /// The instance's identity.
    HelloResponse(HelloResponse) = "helloResponse",
    /// A context broadcast.
    BroadcastRequest(BroadcastRequest) = "broadcastRequest",
    /// The broadcast done.
    BroadcastResponse(Done) = "broadcastResponse",
    /// A context listener added.
    AddContextListenerRequest(AddContextListenerRequest) = "addContextListenerRequest",
    /// Its id.
    AddContextListenerResponse(ListenerAdded) = "addContextListenerResponse",
    /// A context listener taken away.
    ContextListenerUnsubscribeRequest(Unsubscribe) = "contextListenerUnsubscribeRequest",
    /// Taken away.
    ContextListenerUnsubscribeResponse(Done) = "contextListenerUnsubscribeResponse",
    /// The user channel the app is on.
    GetCurrentChannelRequest(Empty) = "getCurrentChannelRequest",
    /// It.
    GetCurrentChannelResponse(CurrentChannel) = "getCurrentChannelResponse",
    /// A user channel joined.
    JoinUserChannelRequest(JoinUserChannelRequest) = "joinUserChannelRequest",
    /// Joined.
    JoinUserChannelResponse(Done) = "joinUserChannelResponse",
    /// The user channel left.
    LeaveCurrentChannelRequest(Empty) = "leaveCurrentChannelRequest",
    /// Left.
    LeaveCurrentChannelResponse(Done) = "leaveCurrentChannelResponse",
    /// The user channels.
    GetUserChannelsRequest(Empty) = "getUserChannelsRequest",
    /// They.
    GetUserChannelsResponse(UserChannels) = "getUserChannelsResponse",
    /// A channel's newest context.
    GetCurrentContextRequest(GetCurrentContextRequest) = "getCurrentContextRequest",
    /// It.
    GetCurrentContextResponse(CurrentContext) = "getCurrentContextResponse",
    /// An intent raised.
    RaiseIntentRequest(RaiseIntentRequest) = "raiseIntentRequest",
    /// Where it went.
    RaiseIntentResponse(RaiseIntentResponse) = "raiseIntentResponse",
    /// What came back.
    RaiseIntentResultResponse(RaiseIntentResult) = "raiseIntentResultResponse",
    /// An intent handled.
    AddIntentListenerRequest(AddIntentListenerRequest) = "addIntentListenerRequest",
    /// Its id.
    AddIntentListenerResponse(ListenerAdded) = "addIntentListenerResponse",
    /// An intent no longer handled.
    IntentListenerUnsubscribeRequest(Unsubscribe) = "intentListenerUnsubscribeRequest",
    /// Taken away.
    IntentListenerUnsubscribeResponse(Done) = "intentListenerUnsubscribeResponse",
    /// A handler's result.
    IntentResultRequest(IntentResultRequest) = "intentResultRequest",
    /// Passed on.
    IntentResultResponse(Done) = "intentResultResponse",
    /// The apps an intent would go to.
    FindIntentRequest(FindIntentRequest) = "findIntentRequest",
    /// They.
    FindIntentResponse(FindIntentResponse) = "findIntentResponse",
    /// An app started.
    OpenRequest(OpenRequest) = "openRequest",
    /// Started.
    OpenResponse(OpenResponse) = "openResponse",
    /// The agent.
    GetInfoRequest(Empty) = "getInfoRequest",
    /// It.
    GetInfoResponse(Info) = "getInfoResponse",
    /// A context for the app's listeners.
    BroadcastEvent(BroadcastEvent) = "broadcastEvent",
    /// A raise for the app's handler.
    IntentEvent(IntentEvent) = "intentEvent",
    /// The app put on another user channel.
    ChannelChangedEvent(ChannelChangedEvent) = "channelChangedEvent",
}

/// A message's `meta`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// A request's id, and its response's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_uuid: Option<String>,
    /// A response's own id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_uuid: Option<String>,
    /// An event's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_uuid: Option<String>,
    /// Who sent a request. The agent goes by the connection, not this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<AppIdentifier>,
    /// When it was sent, ISO 8601 in UTC.
    #[serde(default)]
    pub timestamp: String,
}

/// One message.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// Its `type` and `payload`.
    pub body: Body,
    /// Its `meta`.
    pub meta: Meta,
}

/// Why a line isn't a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolError {
    /// The line's `type`, when it had one.
    pub kind: Option<String>,
    /// Its `meta.requestUuid`, when it had one.
    pub request_uuid: Option<String>,
    /// What's wrong.
    pub why: String,
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            Some(kind) => write!(f, "{kind}: {}", self.why),
            None => f.write_str(&self.why),
        }
    }
}

impl std::error::Error for ProtocolError {}

impl ProtocolError {
    /// The line answering the request that didn't read, when it was a
    /// request: its type's response with the error, and its id.
    #[must_use]
    pub fn answer(&self, response_uuid: &str) -> Option<String> {
        let kind = response_kind(self.kind.as_deref()?)?;
        let line = json!({
            "type": kind,
            "payload": { "error": self.why },
            "meta": {
                "requestUuid": self.request_uuid,
                "responseUuid": response_uuid,
                "timestamp": timestamp(),
            },
        });
        Some(line.to_string())
    }
}

/// The response's type for request type `kind`: `fooRequest` is
/// answered by `fooResponse`, `hello` by `helloResponse`.
#[must_use]
pub fn response_kind(kind: &str) -> Option<String> {
    if kind == "hello" {
        return Some("helloResponse".to_owned());
    }
    kind.strip_suffix("Request")
        .filter(|stem| !stem.is_empty())
        .map(|stem| format!("{stem}Response"))
}

impl Message {
    /// The message `line` holds.
    pub fn parse(line: &str) -> Result<Self, ProtocolError> {
        let fail = |kind: Option<String>, request: Option<String>, why: String| ProtocolError {
            kind,
            request_uuid: request,
            why,
        };
        let value: Value = serde_json::from_str(line.trim_end())
            .map_err(|error| fail(None, None, format!("not JSON: {error}")))?;
        let Value::Object(mut object) = value else {
            return Err(fail(None, None, "not a JSON object".to_owned()));
        };
        let request = object
            .get("meta")
            .and_then(|meta| meta.get("requestUuid"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let Some(kind) = object
            .get("type")
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return Err(fail(None, request, "no \"type\"".to_owned()));
        };
        if !Body::KINDS.contains(&kind.as_str()) {
            return Err(fail(Some(kind.clone()), request, format!("no type {kind}")));
        }
        let meta = match object.remove("meta") {
            Some(meta) => serde_json::from_value(meta).map_err(|error| {
                fail(
                    Some(kind.clone()),
                    request.clone(),
                    format!("meta: {error}"),
                )
            })?,
            None => Meta::default(),
        };
        let payload = object.remove("payload").unwrap_or_else(|| json!({}));
        let body = serde_json::from_value(json!({ "type": kind, "payload": payload }))
            .map_err(|error| fail(Some(kind.clone()), request, error.to_string()))?;
        Ok(Self { body, meta })
    }

    /// It as one line of JSON, without the newline.
    #[must_use]
    pub fn to_line(&self) -> String {
        // Every payload is a struct of strings, lists and contexts, which
        // always serialize; the fallback only keeps a panic path out.
        let mut value = serde_json::to_value(&self.body).unwrap_or_else(|_| json!({}));
        if let Value::Object(object) = &mut value {
            object.insert(
                "meta".to_owned(),
                serde_json::to_value(&self.meta).unwrap_or_else(|_| json!({})),
            );
        }
        value.to_string()
    }

    /// A request, with id `request_uuid`.
    #[must_use]
    pub fn request(body: Body, request_uuid: String) -> Self {
        Self {
            body,
            meta: Meta {
                request_uuid: Some(request_uuid),
                timestamp: timestamp(),
                ..Meta::default()
            },
        }
    }

    /// The response to request `request_uuid`, with id `response_uuid`.
    #[must_use]
    pub fn response(body: Body, request_uuid: Option<String>, response_uuid: String) -> Self {
        Self {
            body,
            meta: Meta {
                request_uuid,
                response_uuid: Some(response_uuid),
                timestamp: timestamp(),
                ..Meta::default()
            },
        }
    }

    /// An event, with id `event_uuid`.
    #[must_use]
    pub fn event(body: Body, event_uuid: String) -> Self {
        Self {
            body,
            meta: Meta {
                event_uuid: Some(event_uuid),
                timestamp: timestamp(),
                ..Meta::default()
            },
        }
    }

    /// Its `type`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.body.kind()
    }

    /// Why it failed, for a response that did.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        let error = match &self.body {
            Body::HelloResponse(p) => &p.error,
            Body::BroadcastResponse(p)
            | Body::ContextListenerUnsubscribeResponse(p)
            | Body::JoinUserChannelResponse(p)
            | Body::LeaveCurrentChannelResponse(p)
            | Body::IntentListenerUnsubscribeResponse(p)
            | Body::IntentResultResponse(p) => &p.error,
            Body::AddContextListenerResponse(p) | Body::AddIntentListenerResponse(p) => &p.error,
            Body::GetCurrentChannelResponse(p) => &p.error,
            Body::GetUserChannelsResponse(p) => &p.error,
            Body::GetCurrentContextResponse(p) => &p.error,
            Body::RaiseIntentResponse(p) => &p.error,
            Body::RaiseIntentResultResponse(p) => &p.error,
            Body::FindIntentResponse(p) => &p.error,
            Body::OpenResponse(p) => &p.error,
            Body::GetInfoResponse(p) => &p.error,
            _ => return None,
        };
        error.as_deref()
    }
}

/// Makes the ids messages carry: shaped as version-4 UUIDs, from a seed
/// of the time and the process, and a count. Unique, not secret.
#[derive(Debug, Clone)]
pub struct Uuids {
    state: u64,
}

impl Default for Uuids {
    fn default() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        // The low 64 bits are the ones that change.
        #[allow(clippy::cast_possible_truncation)]
        let seed = (nanos as u64) ^ (u64::from(std::process::id()) << 32);
        Self { state: seed }
    }
}

impl Uuids {
    /// The next id.
    pub fn next_uuid(&mut self) -> String {
        let high = self.step();
        let low = self.step();
        // Version 4 and the variant bits, as a UUID has them.
        let high = (high & 0xffff_ffff_ffff_0fff) | 0x0000_0000_0000_4000;
        let low = (low & 0x3fff_ffff_ffff_ffff) | 0x8000_0000_0000_0000;
        format!(
            "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
            high >> 32,
            (high >> 16) & 0xffff,
            high & 0xffff,
            low >> 48,
            low & 0xffff_ffff_ffff
        )
    }

    /// splitmix64.
    const fn step(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// Now, as ISO 8601 in UTC to the millisecond: `2026-01-02T03:04:05.006Z`.
#[must_use]
pub fn timestamp() -> String {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    timestamp_at(since.as_secs(), since.subsec_millis())
}

/// `secs` after 1970 and `millis`, as ISO 8601 in UTC.
fn timestamp_at(secs: u64, millis: u32) -> String {
    let days = secs / 86_400;
    let rest = secs % 86_400;
    let (year, month, day) = civil(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// The date `days` after 1970-01-01 (Howard Hinnant's days-to-civil).
const fn civil(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_iso_dates() {
        assert_eq!(timestamp_at(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(timestamp_at(951_782_400, 7), "2000-02-29T00:00:00.007Z");
        assert_eq!(timestamp_at(1_767_323_045, 6), "2026-01-02T03:04:05.006Z");
    }

    #[test]
    // A UUID's groups are counted in hex digits, bytes, never drawn.
    #[allow(clippy::disallowed_methods)]
    fn uuids_differ_and_look_like_uuids() {
        let mut uuids = Uuids::default();
        let (a, b) = (uuids.next_uuid(), uuids.next_uuid());
        assert_ne!(a, b);
        assert_eq!(
            a.split('-').map(str::len).collect::<Vec<_>>(),
            [8, 4, 4, 4, 12]
        );
        assert_eq!(a.as_bytes()[14], b'4');
    }

    #[test]
    fn responses_are_named_for_their_requests() {
        assert_eq!(response_kind("hello").as_deref(), Some("helloResponse"));
        assert_eq!(
            response_kind("openRequest").as_deref(),
            Some("openResponse")
        );
        assert_eq!(response_kind("broadcastEvent"), None);
        assert_eq!(response_kind("Request"), None);
    }
}
