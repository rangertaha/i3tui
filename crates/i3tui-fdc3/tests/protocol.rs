//! The wire: every message kind read from a fixture line and written
//! back as the same JSON.

use i3tui_fdc3::protocol::{Body, Message};
use serde_json::Value;

const FIXTURES: &str = include_str!("fixtures/dacp.jsonl");

#[test]
fn every_kind_reads_and_writes_back_as_its_fixture() {
    let mut seen = Vec::new();
    for line in FIXTURES.lines().filter(|l| !l.trim().is_empty()) {
        let message = Message::parse(line).unwrap_or_else(|e| panic!("{e}\n{line}"));
        let written = message.to_line();
        assert!(!written.contains('\n'), "one line");
        let want: Value = serde_json::from_str(line).unwrap_or_default();
        let got: Value = serde_json::from_str(&written).unwrap_or_default();
        assert_eq!(got, want, "{}", message.kind());
        assert_eq!(Message::parse(&written).as_ref(), Ok(&message));
        seen.push(message.kind());
    }
    for kind in Body::KINDS {
        assert!(seen.contains(kind), "no fixture for {kind}");
    }
    assert_eq!(seen.len(), Body::KINDS.len(), "one fixture each");
}

#[test]
fn ids_and_errors_are_read_from_their_places() {
    let lines: Vec<Message> = FIXTURES
        .lines()
        .filter_map(|l| Message::parse(l).ok())
        .collect();
    let first = |kind: &str| lines.iter().find(|m| m.kind() == kind).cloned();
    let unsubscribed = first("contextListenerUnsubscribeResponse");
    assert_eq!(
        unsubscribed.as_ref().and_then(Message::error),
        Some("ListenerNotFound")
    );
    let joined = first("joinUserChannelResponse");
    assert_eq!(joined.as_ref().and_then(Message::error), None);
    assert_eq!(
        joined.and_then(|m| m.meta.response_uuid).as_deref(),
        Some("s6")
    );
    let event = first("intentEvent");
    assert_eq!(
        event
            .as_ref()
            .and_then(|m| m.meta.event_uuid.clone())
            .as_deref(),
        Some("e2")
    );
    let Some(Body::IntentEvent(event)) = event.map(|m| m.body) else {
        panic!("an intentEvent");
    };
    assert_eq!(event.raise_intent_request_uuid, "x1");
    assert_eq!(event.context.id("ticker").as_deref(), Some("MSFT"));
}

#[test]
fn a_line_that_isnt_a_message_says_why_and_how_to_answer_it() {
    for bad in ["", "[1]", "{\"payload\":{}}", "not json"] {
        assert!(Message::parse(bad).is_err(), "{bad}");
    }
    let unknown = Message::parse(r#"{"type":"fooRequest","meta":{"requestUuid":"r"}}"#);
    let Err(error) = unknown else {
        panic!("no type fooRequest");
    };
    let answer: Value =
        serde_json::from_str(&error.answer("s").unwrap_or_default()).unwrap_or_default();
    assert_eq!(answer["type"], "fooResponse");
    assert_eq!(answer["meta"]["requestUuid"], "r");
    assert!(answer["payload"]["error"].is_string());
    // A context with no type isn't one.
    let untyped = r#"{"type":"broadcastRequest","payload":{"channelId":"red","context":{"id":1}}}"#;
    assert!(Message::parse(untyped).is_err());
    // No payload is an empty one, for a request that takes none.
    let bare = Message::parse(r#"{"type":"getInfoRequest","meta":{"requestUuid":"r"}}"#);
    assert!(matches!(bare.map(|m| m.body), Ok(Body::GetInfoRequest(_))));
    // An event isn't answered.
    let event = Message::parse(r#"{"type":"broadcastEvent","payload":{}}"#);
    assert!(event.is_err_and(|e| e.answer("s").is_none()));
}
