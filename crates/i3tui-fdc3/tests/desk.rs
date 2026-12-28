//! The desktop-wide agent's core, fed messages as a host feeds it.

use std::time::{Duration, Instant};

use i3tui_fdc3::protocol::{
    AddContextListenerRequest, AddIntentListenerRequest, AppIdentifier, Body, BroadcastRequest,
    Empty, FindIntentRequest, GetCurrentContextRequest, Hello, IntentResultInfo,
    IntentResultRequest, JoinUserChannelRequest, Message, RaiseIntentRequest,
};
use i3tui_fdc3::{Agent, Context, Directory, Effect, InstanceId, Pick, Start};
use serde_json::json;

/// An agent, a clock and what it last gave back.
struct Desk {
    agent: Agent,
    now: Instant,
    next: u64,
}

impl Desk {
    fn new(agent: Agent) -> Self {
        Self {
            agent,
            now: Instant::now(),
            next: 0,
        }
    }

    /// Sends `body` from instance `from`: what came back.
    fn send(&mut self, from: InstanceId, body: Body) -> Vec<Effect> {
        self.next += 1;
        let message = Message::request(body, format!("r{}", self.next));
        self.agent.handle(from, message, self.now)
    }

    fn hello(&mut self, from: InstanceId, app: &str) {
        let back = self.send(from, Body::Hello(Hello { app_id: app.into() }));
        assert_eq!(kinds(&back, from), ["helloResponse"]);
    }

    fn join(&mut self, from: InstanceId, channel: &str) -> Vec<Effect> {
        let join = JoinUserChannelRequest {
            channel_id: channel.into(),
        };
        self.send(from, Body::JoinUserChannelRequest(join))
    }

    fn listen(&mut self, from: InstanceId, channel: Option<&str>, kind: Option<&str>) {
        let add = AddContextListenerRequest {
            channel_id: channel.map(Into::into),
            context_type: kind.map(Into::into),
        };
        let back = self.send(from, Body::AddContextListenerRequest(add));
        assert_eq!(error(&back, from), None);
    }

    fn broadcast(&mut self, from: InstanceId, channel: &str, context: Context) -> Vec<Effect> {
        let request = BroadcastRequest {
            channel_id: channel.into(),
            context,
        };
        self.send(from, Body::BroadcastRequest(request))
    }

    fn handle(&mut self, from: InstanceId, intent: &str, contexts: &[&str]) -> Vec<Effect> {
        let add = AddIntentListenerRequest {
            intent: intent.into(),
            context_types: Some(contexts.iter().map(|c| (*c).to_owned()).collect()),
        };
        self.send(from, Body::AddIntentListenerRequest(add))
    }

    fn raise(&mut self, from: InstanceId, intent: &str, context: Context) -> Vec<Effect> {
        self.raise_to(from, intent, context, None)
    }

    fn raise_to(
        &mut self,
        from: InstanceId,
        intent: &str,
        context: Context,
        app: Option<AppIdentifier>,
    ) -> Vec<Effect> {
        let raise = RaiseIntentRequest {
            intent: intent.into(),
            context,
            app,
        };
        self.send(from, Body::RaiseIntentRequest(raise))
    }
}

/// The messages for instance `to`.
fn to(effects: &[Effect], to: InstanceId) -> Vec<&Message> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Send { to: at, message } if *at == to => Some(message),
            _ => None,
        })
        .collect()
}

/// Their kinds.
fn kinds(effects: &[Effect], at: InstanceId) -> Vec<&'static str> {
    to(effects, at).iter().map(|m| m.kind()).collect()
}

/// The error in the first message for `at`.
fn error(effects: &[Effect], at: InstanceId) -> Option<String> {
    to(effects, at)
        .first()
        .and_then(|m| m.error())
        .map(str::to_owned)
}

fn instrument(ticker: &str) -> Context {
    Context::instrument().ticker(ticker).into()
}

fn contact(name: &str) -> Context {
    Context::contact().name(name).into()
}

/// The contexts broadcast to `at`.
fn contexts(effects: &[Effect], at: InstanceId) -> Vec<Context> {
    to(effects, at)
        .into_iter()
        .filter_map(|m| match &m.body {
            Body::BroadcastEvent(event) => Some(event.context.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_broadcast_reaches_the_listeners_on_its_channel_only() {
    let mut desk = Desk::new(Agent::new(Directory::default()));
    for (id, app) in [(1, "chart"), (2, "news"), (3, "blotter"), (4, "prices")] {
        desk.hello(id, app);
    }
    desk.join(1, "red");
    desk.listen(1, None, None);
    desk.join(2, "fdc3.channel.6");
    desk.listen(2, None, None);
    desk.listen(3, Some("fdc3.channel.1"), Some("fdc3.contact"));
    desk.listen(4, Some("prices"), None);
    desk.join(3, "red");
    let sent = desk.broadcast(3, "Red", instrument("MSFT"));
    assert_eq!(kinds(&sent, 3), ["broadcastResponse"], "not to itself");
    assert_eq!(contexts(&sent, 1), [instrument("MSFT")]);
    assert!(contexts(&sent, 2).is_empty(), "on blue");
    assert_eq!(contexts(&sent, 4).len(), 0);
    let Body::BroadcastEvent(event) = &to(&sent, 1)[0].body else {
        panic!("a broadcastEvent");
    };
    assert_eq!(event.channel_id.as_deref(), Some("fdc3.channel.1"));
    assert_eq!(
        event.originating_app.as_ref().map(|a| a.app_id.as_str()),
        Some("blotter")
    );
    // A listener of one type hears that type only.
    let sent = desk.broadcast(2, "red", contact("Ada"));
    assert_eq!(contexts(&sent, 3), [contact("Ada")]);
    assert_eq!(contexts(&sent, 1), [contact("Ada")]);
    // An app channel, by name.
    let sent = desk.broadcast(1, "prices", instrument("IBM"));
    assert_eq!(contexts(&sent, 4), [instrument("IBM")]);
    assert_eq!(contexts(&sent, 3).len(), 0);
}

#[test]
fn a_channel_keeps_the_newest_context_of_each_type() {
    let mut desk = Desk::new(Agent::new(Directory::default()));
    desk.hello(1, "chart");
    desk.broadcast(1, "red", instrument("AAPL"));
    desk.broadcast(1, "red", contact("Ada"));
    desk.broadcast(1, "red", instrument("MSFT"));
    let ask = |kind: Option<&str>| {
        Body::GetCurrentContextRequest(GetCurrentContextRequest {
            channel_id: "fdc3.channel.1".into(),
            context_type: kind.map(Into::into),
        })
    };
    let current = |back: &[Effect]| match &to(back, 1)[0].body {
        Body::GetCurrentContextResponse(answer) => answer.context.clone(),
        _ => None,
    };
    let back = desk.send(1, ask(Some("fdc3.instrument")));
    assert_eq!(current(&back), Some(instrument("MSFT")));
    let back = desk.send(1, ask(None));
    assert_eq!(
        current(&back),
        Some(instrument("MSFT")),
        "the newest of any"
    );
    let back = desk.send(1, ask(Some("fdc3.contact")));
    assert_eq!(current(&back), Some(contact("Ada")));
    assert_eq!(
        desk.agent.current_context("blue", None),
        None,
        "each its own"
    );
    assert_eq!(
        desk.agent.current_context("Red", Some("fdc3.contact")),
        Some(contact("Ada"))
    );
}

#[test]
fn joining_a_channel_tells_the_app_and_gives_it_the_newest_contexts() {
    let mut desk = Desk::new(Agent::new(Directory::default()));
    desk.hello(1, "chart");
    desk.hello(2, "blotter");
    desk.broadcast(2, "green", contact("Ada"));
    desk.broadcast(2, "green", instrument("MSFT"));
    desk.listen(1, None, Some("fdc3.instrument"));
    let back = desk.join(1, "Green");
    assert_eq!(
        kinds(&back, 1),
        [
            "joinUserChannelResponse",
            "channelChangedEvent",
            "broadcastEvent"
        ]
    );
    assert_eq!(contexts(&back, 1), [instrument("MSFT")], "of its type");
    assert_eq!(desk.agent.channel_of(1), Some("fdc3.channel.4"));
    let back = desk.send(1, Body::GetCurrentChannelRequest(Empty {}));
    let Body::GetCurrentChannelResponse(answer) = &to(&back, 1)[0].body else {
        panic!("its answer");
    };
    let channel = answer.channel.clone().unwrap_or_default();
    assert_eq!(channel.id, "fdc3.channel.4");
    assert_eq!(channel.kind, "user");
    let back = desk.join(1, "chartreuse");
    assert_eq!(error(&back, 1).as_deref(), Some("NoChannelFound"));
    let back = desk.send(1, Body::LeaveCurrentChannelRequest(Empty {}));
    assert_eq!(
        kinds(&back, 1),
        ["leaveCurrentChannelResponse", "channelChangedEvent"]
    );
    assert_eq!(desk.agent.channel_of(1), None);
    let back = desk.send(1, Body::GetUserChannelsRequest(Empty {}));
    let Body::GetUserChannelsResponse(answer) = &to(&back, 1)[0].body else {
        panic!("its answer");
    };
    assert_eq!(answer.user_channels.as_ref().map(Vec::len), Some(8));
    // The host moves it, as a person does.
    let moved = desk.agent.set_channel(1, Some("green")).unwrap_or_default();
    assert_eq!(contexts(&moved, 1), [instrument("MSFT")]);
}

#[test]
fn a_raise_goes_to_the_running_handler_and_its_result_comes_back() {
    let mut desk = Desk::new(Agent::new(Directory::default()));
    desk.hello(1, "blotter");
    desk.hello(2, "chart");
    desk.handle(2, "ViewChart", &["fdc3.instrument"]);
    let back = desk.raise(1, "ViewChart", contact("Ada"));
    assert_eq!(
        error(&back, 1).as_deref(),
        Some("NoAppsFound"),
        "not that type"
    );
    let back = desk.raise(1, "ViewChart", instrument("MSFT"));
    assert_eq!(kinds(&back, 2), ["intentEvent"]);
    assert_eq!(kinds(&back, 1), ["raiseIntentResponse"]);
    let Body::RaiseIntentResponse(answer) = &to(&back, 1)[0].body else {
        panic!("a response");
    };
    let resolution = answer.intent_resolution.clone().unwrap_or_default();
    assert_eq!(resolution.source.app_id, "chart");
    assert_eq!(resolution.source.instance_id.as_deref(), Some("2"));
    let raise_request = to(&back, 1)[0].meta.request_uuid.clone();
    let Body::IntentEvent(event) = to(&back, 2)[0].body.clone() else {
        panic!("an intentEvent");
    };
    assert_eq!(event.context, instrument("MSFT"));
    assert_eq!(
        event.originating_app.map(|a| a.app_id).as_deref(),
        Some("blotter")
    );
    let result = IntentResultRequest {
        intent_event_uuid: to(&back, 2)[0].meta.event_uuid.clone().unwrap_or_default(),
        raise_intent_request_uuid: event.raise_intent_request_uuid.clone(),
        intent_result: IntentResultInfo {
            context: Some(contact("charted")),
            channel: None,
        },
        error: None,
    };
    // Only its handler answers it.
    let back = desk.send(1, Body::IntentResultRequest(result.clone()));
    assert!(error(&back, 1).is_some());
    let back = desk.send(2, Body::IntentResultRequest(result.clone()));
    assert_eq!(kinds(&back, 2), ["intentResultResponse"]);
    assert_eq!(kinds(&back, 1), ["raiseIntentResultResponse"]);
    assert_eq!(to(&back, 1)[0].meta.request_uuid, raise_request);
    let Body::RaiseIntentResultResponse(answer) = &to(&back, 1)[0].body else {
        panic!("a result");
    };
    assert_eq!(
        answer
            .intent_result
            .as_ref()
            .and_then(|r| r.context.clone()),
        Some(contact("charted"))
    );
    let back = desk.send(2, Body::IntentResultRequest(result));
    assert!(error(&back, 2).is_some(), "once");
    let raised = desk.agent.raised(&event.raise_intent_request_uuid);
    assert_eq!(raised.map(|r| r["done"].clone()), Some(json!(true)));
}

fn charts_directory() -> Directory {
    Directory::from_toml(
        r#"
[[app]]
name = "charts"
title = "Charts"
start = { command = "chart-cli --fdc3" }
intents = [{ name = "ViewChart", contexts = ["fdc3.instrument"] }]
"#,
    )
    .unwrap_or_default()
}

#[test]
fn a_raise_nothing_running_takes_starts_the_directorys_app_and_waits_for_it() {
    let mut desk = Desk::new(Agent::new(charts_directory()));
    desk.hello(1, "blotter");
    let back = desk.raise(1, "ViewChart", instrument("MSFT"));
    let opened: Vec<_> = back
        .iter()
        .filter_map(|e| match e {
            Effect::Open { app, intent } => Some((app.start.clone(), intent.clone())),
            Effect::Send { .. } => None,
        })
        .collect();
    assert_eq!(
        opened,
        [(
            Some(Start::Command("chart-cli --fdc3".into())),
            Some("ViewChart".into())
        )]
    );
    assert!(kinds(&back, 1).is_empty(), "held, unanswered");
    // A raise more waits on the same start.
    let back = desk.raise(1, "ViewChart", instrument("IBM"));
    assert!(back.is_empty(), "no second start: {back:?}");
    // The app comes up and takes the intent: both are its, in order.
    desk.now += Duration::from_secs(5);
    desk.hello(7, "charts");
    let back = desk.send(
        7,
        Body::AddIntentListenerRequest(AddIntentListenerRequest {
            intent: "ViewChart".into(),
            context_types: None,
        }),
    );
    assert_eq!(
        kinds(&back, 7),
        ["addIntentListenerResponse", "intentEvent", "intentEvent"]
    );
    assert_eq!(
        kinds(&back, 1),
        ["raiseIntentResponse", "raiseIntentResponse"]
    );
    let told: Vec<Context> = to(&back, 7)
        .iter()
        .filter_map(|m| match &m.body {
            Body::IntentEvent(event) => Some(event.context.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(told, [instrument("MSFT"), instrument("IBM")]);
}

#[test]
fn a_raise_held_for_an_app_that_never_comes_fails_in_time() {
    let mut desk = Desk::new(Agent::new(charts_directory()));
    desk.hello(1, "blotter");
    desk.raise(1, "ViewChart", instrument("MSFT"));
    assert_eq!(
        desk.agent.expire(desk.now + Duration::from_secs(29)).len(),
        0
    );
    let back = desk.agent.expire(desk.now + Duration::from_secs(30));
    assert_eq!(kinds(&back, 1), ["raiseIntentResponse"]);
    assert_eq!(error(&back, 1).as_deref(), Some("IntentDeliveryFailed"));
    // Too late: a handler that comes now takes nothing.
    desk.now += Duration::from_secs(31);
    desk.hello(7, "charts");
    let back = desk.handle(7, "ViewChart", &[]);
    assert_eq!(kinds(&back, 7), ["addIntentListenerResponse"]);
    // And the next raise starts the app again.
    let back = desk.raise(1, "ViewChart", instrument("IBM"));
    assert!(
        back.iter().any(|e| matches!(e, Effect::Send { to: 7, .. })),
        "7 runs now"
    );
}

#[test]
fn an_app_that_fails_to_start_fails_its_raises() {
    let mut desk = Desk::new(Agent::new(charts_directory()));
    desk.hello(1, "blotter");
    desk.raise(1, "ViewChart", instrument("MSFT"));
    let back = desk.agent.launch_failed("charts");
    assert_eq!(error(&back, 1).as_deref(), Some("IntentDeliveryFailed"));
}

#[test]
fn several_handlers_are_offered_to_the_raiser_or_held_for_the_host() {
    let mut desk = Desk::new(Agent::new(Directory::default()));
    desk.hello(1, "blotter");
    desk.hello(2, "chart");
    desk.hello(3, "chart-pro");
    desk.handle(2, "ViewChart", &[]);
    desk.handle(3, "ViewChart", &["fdc3.instrument"]);
    let back = desk.raise(1, "ViewChart", instrument("MSFT"));
    let Body::RaiseIntentResponse(answer) = &to(&back, 1)[0].body else {
        panic!("a response");
    };
    let apps: Vec<_> = answer
        .app_intent
        .iter()
        .flat_map(|a| a.apps.iter().map(|app| app.app_id.clone()))
        .collect();
    assert_eq!(apps, ["chart", "chart-pro"]);
    // Raised again naming one, it goes there.
    let pro = AppIdentifier {
        app_id: "chart-pro".into(),
        instance_id: None,
    };
    let back = desk.raise_to(1, "ViewChart", instrument("MSFT"), Some(pro));
    assert_eq!(kinds(&back, 3), ["intentEvent"]);
    let gone = AppIdentifier {
        app_id: "chart".into(),
        instance_id: Some("9".into()),
    };
    let back = desk.raise_to(1, "ViewChart", instrument("MSFT"), Some(gone));
    assert_eq!(
        error(&back, 1).as_deref(),
        Some("TargetInstanceUnavailable")
    );

    let mut desk = Desk::new(Agent::new(Directory::default()).resolver(|_| Pick::Hold));
    desk.hello(1, "blotter");
    desk.hello(2, "chart");
    desk.hello(3, "chart-pro");
    desk.handle(2, "ViewChart", &[]);
    desk.handle(3, "ViewChart", &[]);
    let (raised, _) = desk
        .agent
        .raise_intent("ViewChart", instrument("MSFT"), None, desk.now)
        .unwrap_or_else(|why| panic!("{why}"));
    let i3tui_fdc3::RaiseOutcome::Choosing { id, choices } = raised else {
        panic!("held: {raised:?}");
    };
    assert_eq!(choices.len(), 2);
    let back = desk.agent.choose(&id, Some(1), desk.now);
    assert_eq!(kinds(&back, 3), ["intentEvent"]);
    assert_eq!(desk.agent.choose(&id, Some(0), desk.now), [], "once");
}

#[test]
fn an_instance_gone_takes_its_listeners_and_fails_what_it_was_handling() {
    let mut desk = Desk::new(Agent::new(Directory::default()));
    desk.hello(1, "blotter");
    desk.hello(2, "chart");
    desk.join(2, "red");
    desk.listen(2, None, None);
    desk.handle(2, "ViewChart", &[]);
    desk.raise(1, "ViewChart", instrument("MSFT"));
    let back = desk.agent.disconnect(2);
    assert_eq!(kinds(&back, 1), ["raiseIntentResultResponse"]);
    assert_eq!(error(&back, 1).as_deref(), Some("IntentHandlerRejected"));
    let sent = desk.broadcast(1, "red", instrument("IBM"));
    assert_eq!(to(&sent, 2).len(), 0);
    let back = desk.raise(1, "ViewChart", instrument("MSFT"));
    assert_eq!(error(&back, 1).as_deref(), Some("NoAppsFound"));
    assert_eq!(desk.agent.instances().count(), 1);
    // Its number, said hello with again, is a new instance.
    desk.hello(2, "chart");
}

#[test]
fn an_app_says_hello_first_and_its_listeners_are_bounded() {
    let mut desk = Desk::new(Agent::new(Directory::default()));
    let back = desk.join(1, "red");
    assert!(error(&back, 1).is_some_and(|e| e.contains("hello")));
    let back = desk.send(1, Body::Hello(Hello { app_id: " ".into() }));
    assert!(error(&back, 1).is_some());
    desk.hello(1, "chart");
    let back = desk.send(
        1,
        Body::Hello(Hello {
            app_id: "chart".into(),
        }),
    );
    assert!(error(&back, 1).is_some(), "once");
    for _ in 0..i3tui_fdc3::MOST_LISTENERS {
        desk.listen(1, Some("red"), None);
    }
    let add = AddContextListenerRequest::default();
    let back = desk.send(1, Body::AddContextListenerRequest(add));
    assert!(error(&back, 1).is_some(), "past the bound");
    // A line that isn't a message is answered, when it was a request.
    let back = desk.agent.handle_line(
        1,
        r#"{"type":"broadcastRequest","payload":{},"meta":{"requestUuid":"x"}}"#,
        desk.now,
    );
    assert_eq!(kinds(&back, 1), ["broadcastResponse"]);
    assert_eq!(to(&back, 1)[0].meta.request_uuid.as_deref(), Some("x"));
    assert!(error(&back, 1).is_some());
    assert_eq!(desk.agent.handle_line(1, "not json", desk.now).len(), 0);
}

#[test]
fn opening_an_app_starts_it_and_hands_it_the_context() {
    let mut desk = Desk::new(Agent::new(charts_directory()));
    desk.hello(1, "blotter");
    let open = i3tui_fdc3::protocol::OpenRequest {
        app: AppIdentifier {
            app_id: "charts".into(),
            instance_id: None,
        },
        context: Some(instrument("MSFT")),
    };
    let back = desk.send(1, Body::OpenRequest(open));
    assert!(
        back.iter()
            .any(|e| matches!(e, Effect::Open { intent: None, .. }))
    );
    assert_eq!(kinds(&back, 1), ["openResponse"]);
    desk.hello(5, "charts");
    let add = AddContextListenerRequest::default();
    let back = desk.send(5, Body::AddContextListenerRequest(add));
    assert_eq!(contexts(&back, 5), [instrument("MSFT")]);
    let missing = i3tui_fdc3::protocol::OpenRequest::default();
    let back = desk.send(1, Body::OpenRequest(missing));
    assert_eq!(error(&back, 1).as_deref(), Some("AppNotFound"));
}

/// A host with panes: the pane is there before the app in it says hello,
/// by a name of its own.
#[test]
fn a_context_opened_with_waits_for_the_app_not_the_pane_it_runs_in() {
    let mut desk = Desk::new(Agent::new(charts_directory()));
    desk.hello(1, "blotter");
    let open = i3tui_fdc3::protocol::OpenRequest {
        app: AppIdentifier {
            app_id: "charts".into(),
            instance_id: None,
        },
        context: Some(instrument("MSFT")),
    };
    desk.send(1, Body::OpenRequest(open));
    desk.hello(4, "charts");
    assert!(desk.agent.overhear(4).is_ok());
    assert!(desk.agent.overhear(9).is_err(), "no such instance");
    // The pane hears its channel like any listener.
    desk.join(1, "red");
    desk.join(4, "red");
    let back = desk.broadcast(1, "red", instrument("IBM"));
    assert_eq!(contexts(&back, 4), [instrument("IBM")]);
    // Another app has no claim to what was opened; the one started has.
    let add = || Body::AddContextListenerRequest(AddContextListenerRequest::default());
    desk.hello(5, "notes");
    assert_eq!(contexts(&desk.send(5, add()), 5), []);
    desk.hello(6, "my-charts");
    desk.agent.started_for(6, "charts");
    assert_eq!(contexts(&desk.send(6, add()), 6), [instrument("MSFT")]);
    assert_eq!(contexts(&desk.send(6, add()), 6), [], "once");
}

#[test]
fn the_hosts_methods_answer_as_imux_fdc3_does() {
    let mut desk = Desk::new(Agent::new(charts_directory()));
    desk.hello(1, "pane");
    desk.hello(2, "pane");
    let now = desk.now;
    let mut call = |method: &str, params: serde_json::Value| {
        let (answer, effects) = desk.agent.command(method, &params, now);
        (
            answer.unwrap_or_else(|why| json!({ "error": why })),
            effects,
        )
    };
    let (joined, _) = call("fdc3.join", json!({ "instance": 2, "channel": "red" }));
    assert_eq!(joined["channel"], "fdc3.channel.1");
    call("fdc3.join", json!({ "instance": 1, "channel": "red" }));
    let (sent, effects) = call(
        "fdc3.broadcast",
        json!({ "instance": 1, "context": { "type": "fdc3.instrument", "id": { "ticker": "MSFT" } } }),
    );
    assert_eq!(sent["told"], json!([]), "no listener yet");
    assert_eq!(effects.len(), 0);
    let (current, _) = call("fdc3.context", json!({ "channel": "red" }));
    assert_eq!(current["context"]["id"]["ticker"], "MSFT");
    let (channels, _) = call(
        "fdc3.channel.add",
        json!({ "channel": "desk", "colour": "#102030" }),
    );
    let list = channels["channels"].as_array().cloned().unwrap_or_default();
    assert_eq!(list.len(), 9);
    assert_eq!(list[0]["instances"], json!([1, 2]));
    assert_eq!(list[0]["last"], "fdc3.instrument");
    assert_eq!(list[8]["colour"], "#102030");
    let (refused, _) = call("fdc3.channel.add", json!({ "channel": "desk" }));
    assert!(refused["error"].is_string(), "ids are unique");
    let (_, moved) = call(
        "fdc3.channel.remove",
        json!({ "channel": "fdc3.channel.1" }),
    );
    assert_eq!(kinds(&moved, 1), ["channelChangedEvent"], "off it");
    let (added, _) = call(
        "fdc3.intent.add",
        json!({ "instance": 2, "intent": "ViewNews", "contexts": ["fdc3.instrument"] }),
    );
    assert_eq!(added["intent"], "ViewNews");
    let (found, _) = call("fdc3.intents", json!({ "type": "fdc3.instrument" }));
    assert_eq!(found["intents"], json!(["ViewNews"]));
    let (raised, effects) = call(
        "fdc3.raise",
        json!({ "intent": "ViewNews", "context": { "type": "fdc3.instrument" } }),
    );
    assert_eq!(raised["handler"]["instanceId"], "2");
    assert_eq!(kinds(&effects, 2), ["intentEvent"]);
    let id = raised["id"].as_str().unwrap_or_default().to_owned();
    let (result, _) = call(
        "fdc3.result",
        json!({ "id": id, "result": { "type": "fdc3.nothing" } }),
    );
    assert_eq!(result["intent"], "ViewNews");
    let (status, _) = call("fdc3.raised", json!({ "id": id }));
    assert_eq!(status["done"], true);
    assert_eq!(status["result"]["context"]["type"], "fdc3.nothing");
    let (launching, effects) = call(
        "fdc3.raise",
        json!({ "intent": "ViewChart", "context": { "type": "fdc3.instrument" } }),
    );
    assert_eq!(launching["launching"], "charts");
    assert!(effects.iter().any(|e| matches!(e, Effect::Open { .. })));
    let (removed, _) = call("fdc3.intent.remove", json!({ "instance": 2 }));
    assert_eq!(removed["removed"], 1);
    let (none, _) = call("fdc3.nope", json!({}));
    assert!(none["error"].is_string());
}

/// A config read again: its channels taken unless the user's own, a
/// channel gone putting those on it on none.
#[test]
fn starting_channels_change_on_a_reload_unless_the_users_own() {
    use i3tui_core::config::ChannelDef;
    let def = |id: &str, name: &str| ChannelDef {
        id: id.to_owned(),
        name: name.to_owned(),
        colour: i3tui_core::config::Rgb(200, 0, 0),
        description: String::new(),
    };
    let mut desk = Desk::new(Agent::new(Directory::default()));
    desk.hello(1, "chart");
    desk.join(1, "red");
    assert_eq!(desk.agent.channel_of(1), Some("fdc3.channel.1"));
    desk.agent
        .set_starting_channels(vec![def("desk.a", "Alpha"), def("desk.b", "Beta")]);
    let ids: Vec<&str> = desk
        .agent
        .user_channels()
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(ids, ["desk.a", "desk.b"]);
    assert_eq!(desk.agent.channel_of(1), None, "its channel went");
    // None given: FDC3's eight.
    desk.agent.set_starting_channels(Vec::new());
    assert_eq!(desk.agent.user_channels().len(), 8);
    // The user's own stay; a reset goes to the new ones.
    let _ = desk
        .agent
        .change_channels(i3tui_fdc3::ChannelChange::Add(def("mine", "Mine")));
    desk.agent
        .set_starting_channels(vec![def("desk.a", "Alpha")]);
    assert_eq!(desk.agent.user_channels().len(), 9);
    desk.agent.reset_channels();
    assert_eq!(desk.agent.user_channels().len(), 1);
}

/// Asked without a context, every app that handles the intent is found,
/// whatever contexts it takes; with one, those that take it.
#[test]
fn an_intent_is_found_by_its_name_alone() {
    let directory = Directory::from_toml(
        r#"
        [[app]]
        name = "news"
        start = { command = "news" }
        intents = [{ name = "ViewNews", contexts = ["fdc3.instrument"] }]
        "#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mut desk = Desk::new(Agent::new(directory));
    desk.hello(1, "reader");
    desk.hello(2, "asker");
    desk.handle(1, "ViewNews", &["fdc3.contact"]);
    let mut find = |intent: &str, context: Option<Context>| {
        let find = FindIntentRequest {
            intent: intent.into(),
            context,
            result_type: None,
        };
        let back = desk.send(2, Body::FindIntentRequest(find));
        let [Effect::Send { message, .. }] = back.as_slice() else {
            panic!("{back:?}");
        };
        let Body::FindIntentResponse(answer) = &message.body else {
            panic!("{message:?}");
        };
        let apps = answer.app_intent.iter().flat_map(|found| &found.apps);
        apps.map(|app| app.app_id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(find("ViewNews", None), ["reader", "news"]);
    let msft: Context = Context::instrument().ticker("MSFT").into();
    assert_eq!(find("ViewNews", Some(msft)), ["news"]);
    assert_eq!(find("ViewChart", None), [""; 0]);
}
