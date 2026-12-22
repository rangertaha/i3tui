//! A `RestSource` against a real server on a free local port, the two
//! ends of one contract: every call goes over HTTP and back.

use std::sync::Arc;
use std::thread;

use i3tui_components::{DataSource, Dir, MemorySource, Query, RestApi, RestSource};
use i3tui_serve::Server;
use serde_json::{Map, Value, json};

/// A server over a few people, running on its own thread, and its URL.
fn people(api: RestApi) -> (Arc<Server>, String) {
    let rows = MemorySource::new([
        json!({"key": "1", "name": "Ada", "born": 1815, "city": "London"}),
        json!({"key": "2", "name": "Alan", "born": 1912, "city": "London"}),
        json!({"key": "3", "name": "Grace", "born": 1906, "city": "New York"}),
        json!({"key": "4", "name": "Edsger", "born": 1930, "city": "Rotterdam"}),
        json!({"key": "a/b", "name": "Slash", "born": 2000, "city": "Paris"}),
    ]);
    let server = match Server::bind("127.0.0.1:0", rows) {
        Ok(server) => Arc::new(server.api(api)),
        Err(e) => panic!("a local port: {e}"),
    };
    let Some(addr) = server.addr() else {
        panic!("the port bound");
    };
    let running = Arc::clone(&server);
    thread::spawn(move || running.run());
    (server, format!("http://{addr}"))
}

fn names(source: &RestSource, query: &Query) -> Vec<String> {
    let page = match source.query(query) {
        Ok(page) => page,
        Err(e) => panic!("{e}"),
    };
    page.rows
        .iter()
        .map(|r| r["name"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn changes(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

#[test]
fn a_query_is_sorted_filtered_searched_and_paged_over_http() {
    let (_server, url) = people(RestApi::default());
    let source = RestSource::new(url);
    let by_born = Query {
        sort: Some(("born".into(), Dir::Desc)),
        limit: 10,
        ..Query::default()
    };
    assert_eq!(
        names(&source, &by_born),
        ["Slash", "Edsger", "Alan", "Grace", "Ada"]
    );
    let in_london = Query {
        filters: vec![("city".into(), "lond".into())],
        limit: 10,
        ..Query::default()
    };
    assert_eq!(names(&source, &in_london), ["Ada", "Alan"]);
    let searched = Query {
        search: "new york".into(),
        limit: 10,
        ..Query::default()
    };
    assert_eq!(names(&source, &searched), ["Grace"]);
    let page = source.query(&by_born.window(1, 2));
    assert_eq!(page.as_ref().map(|p| p.total), Ok(5));
    assert_eq!(
        page.map(|p| p.rows.iter().map(|r| r["key"].clone()).collect::<Vec<_>>()),
        Ok(vec![json!("4"), json!("2")])
    );
}

#[test]
fn changes_additions_and_deletions_go_over_http() {
    let (_server, url) = people(RestApi::default());
    let source = RestSource::new(url);
    let saved = source.update("1", &changes(&json!({"name": "Ada Lovelace"})));
    assert_eq!(saved.map(|r| r["name"].clone()), Ok(json!("Ada Lovelace")));
    // A key with a slash in it is encoded into the path and back.
    let saved = source.update("a/b", &changes(&json!({"born": 2001})));
    assert_eq!(saved.map(|r| r["born"].clone()), Ok(json!(2001)));
    let added = source.insert(&json!({"name": "Barbara", "city": "Boston"}));
    assert_eq!(added.map(|r| r["key"].clone()), Ok(json!("6")));
    assert_eq!(source.delete("2"), Ok(()));
    let all = Query {
        sort: Some(("name".into(), Dir::Asc)),
        limit: 10,
        ..Query::default()
    };
    assert_eq!(
        names(&source, &all),
        ["Ada Lovelace", "Barbara", "Edsger", "Grace", "Slash"]
    );
}

#[test]
fn errors_come_back_as_short_messages() {
    let (_server, url) = people(RestApi::default());
    let source = RestSource::new(&url);
    assert_eq!(
        source.update("99", &changes(&json!({"name": "x"}))),
        Err("422 no row 99".into())
    );
    assert_eq!(
        source.update("1", &changes(&json!({"key": "9"}))),
        Err("422 key is the key, it can't change".into())
    );
    assert_eq!(source.delete("99"), Err("422 no row 99".into()));
    assert_eq!(
        source.insert(&json!({"key": "1"})),
        Err("422 there's already a row 1".into())
    );
    // The client asked at a path the server doesn't have.
    let lost = RestSource::new(&url).path("/nothing");
    assert_eq!(
        lost.query(&Query::default()).map(|p| p.total),
        Err("404 no rows at /nothing".into())
    );
}

#[test]
fn a_service_that_is_not_there_says_so() {
    // A port bound and let go: nothing listens there now.
    let addr = match std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()) {
        Ok(addr) => addr,
        Err(e) => panic!("a local port: {e}"),
    };
    let source = RestSource::new(format!("http://{addr}"));
    let error = source.query(&Query::default()).err().unwrap_or_default();
    assert!(error.starts_with("can't reach the service:"), "{error}");
}

#[test]
fn both_ends_take_the_same_other_names() {
    let api = RestApi::default()
        .path("/api/people")
        .sort_param("order_by")
        .dir_param("order")
        .search_param("search")
        .filter_prefix("")
        .offset_param("skip")
        .limit_param("take");
    let (_server, url) = people(api.clone());
    let source = RestSource::new(url).api(api);
    let query = Query {
        sort: Some(("name".into(), Dir::Desc)),
        filters: vec![("city".into(), "london".into())],
        limit: 10,
        ..Query::default()
    };
    assert_eq!(names(&source, &query), ["Alan", "Ada"]);
    assert_eq!(source.delete("3"), Ok(()));
}

#[test]
fn a_stopped_server_returns_from_run() {
    let server = match Server::bind("127.0.0.1:0", MemorySource::new([])) {
        Ok(server) => Arc::new(server),
        Err(e) => panic!("a local port: {e}"),
    };
    let running = Arc::clone(&server);
    let run = thread::spawn(move || running.run());
    server.stop();
    assert!(run.join().is_ok());
}
