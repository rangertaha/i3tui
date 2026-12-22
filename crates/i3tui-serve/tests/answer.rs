//! The contract's answers without a socket: statuses, bodies and the
//! requests it turns away.

use i3tui_components::{MemorySource, RestApi};
use i3tui_serve::{Reply, answer};
use serde_json::{Value, json};

fn source() -> MemorySource {
    MemorySource::new([
        json!({"key": "1", "name": "Ada"}),
        json!({"key": "2", "name": "Alan"}),
    ])
}

fn ask(method: &str, url: &str, body: &str) -> Reply {
    answer(&RestApi::default(), &source(), method, url, body)
}

fn json_of(reply: &Reply) -> Value {
    serde_json::from_str(&reply.body).unwrap_or(Value::Null)
}

#[test]
fn each_request_answers_its_status_and_body() {
    let page = ask("GET", "/rows?sort=name&dir=desc&limit=1", "");
    assert_eq!(page.status, 200);
    assert_eq!(
        json_of(&page),
        json!({"rows": [{"key": "2", "name": "Alan"}], "total": 2})
    );
    let saved = ask("PATCH", "/rows/1", r#"{"name": "Ada L"}"#);
    assert_eq!(
        (saved.status, json_of(&saved)["name"].clone()),
        (200, json!("Ada L"))
    );
    let added = ask("POST", "/rows", r#"{"name": "Grace"}"#);
    assert_eq!(
        (added.status, json_of(&added)["key"].clone()),
        (201, json!("3"))
    );
    assert_eq!(
        ask("DELETE", "/rows/2", ""),
        Reply {
            status: 204,
            body: String::new()
        }
    );
}

#[test]
fn a_bad_request_is_turned_away_with_why() {
    let cases = [
        ("GET", "/nope", "", 404, "no rows at /nope"),
        (
            "GET",
            "/rows?dir=sideways",
            "",
            400,
            "dir is asc or desc, not sideways",
        ),
        ("GET", "/rows?limit=x", "", 400, "limit is a number, not x"),
        ("PUT", "/rows", "", 405, "/rows takes GET and POST"),
        ("GET", "/rows/1", "", 405, "/rows/1 takes PATCH and DELETE"),
        ("DELETE", "/rows/9", "", 422, "no row 9"),
    ];
    for (method, url, body, status, why) in cases {
        let reply = ask(method, url, body);
        assert_eq!(reply.status, status, "{method} {url}");
        assert_eq!(json_of(&reply), json!({ "error": why }), "{method} {url}");
    }
    let bad = ask("PATCH", "/rows/1", "[1, 2]");
    assert_eq!(bad.status, 400);
    let bad = ask("POST", "/rows", "{");
    assert_eq!(bad.status, 400);
}
