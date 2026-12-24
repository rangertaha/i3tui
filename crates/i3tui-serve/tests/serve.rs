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

/// A service on a free port that gives each request's answer from
/// `answer`, told its method and path, and the requests it had.
fn canned(answer: fn(&str) -> String) -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{BufRead as _, BufReader, Read as _, Write as _};
    let listener = match std::net::TcpListener::bind("127.0.0.1:0") {
        Ok(listener) => listener,
        Err(e) => panic!("a local port: {e}"),
    };
    let url = match listener.local_addr() {
        Ok(addr) => format!("http://{addr}"),
        Err(e) => panic!("the port bound: {e}"),
    };
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(&mut stream);
            let mut first = String::new();
            let _ = reader.read_line(&mut first);
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
            let _ = reader.read_exact(&mut vec![0; length]);
            let request = first.trim().trim_end_matches(" HTTP/1.1").to_owned();
            let said = answer(&request);
            if let Ok(mut log) = log.lock() {
                log.push(request);
            }
            let _ = stream.write_all(said.as_bytes());
        }
    });
    (url, asked)
}

fn ok_json(body: &str) -> String {
    let length = body.len();
    format!("HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}")
}

/// A 302 followed turned each change into a read: it worked, saved
/// nothing, and the table said it was done.
#[test]
fn a_change_answered_with_a_redirect_is_not_taken_for_saved() {
    let (url, asked) = canned(|request| match request.split_once(' ') {
        Some((_, path)) if !path.starts_with("/new") => format!(
            "HTTP/1.1 302 Found\r\nlocation: /new{path}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        ),
        Some((_, path)) if path.contains('?') => {
            ok_json(r#"{"rows": [{"key": "1", "name": "Ada"}], "total": 1}"#)
        }
        _ => ok_json(r#"{"key": "1", "name": "Ada"}"#),
    });
    let source = RestSource::new(url);
    // Reading follows it, as before.
    let ten = Query {
        limit: 10,
        ..Query::default()
    };
    assert_eq!(names(&source, &ten), ["Ada"]);
    if let Ok(mut asked) = asked.lock() {
        asked.clear();
    }
    let refused = |path: &str| Err(format!("302 not saved: the rows have moved to /new{path}"));
    let name = json!({"name": "Grace"});
    assert_eq!(source.update("1", &changes(&name)), refused("/rows/1"));
    assert_eq!(source.insert(&name), refused("/rows"));
    assert_eq!(source.delete("1"), refused("/rows/1").map(|_: Value| ()));
    let asked = asked.lock().map(|a| a.clone()).unwrap_or_default();
    assert_eq!(asked, ["PATCH /rows/1", "POST /rows", "DELETE /rows/1"]);
}

/// Saved with a 204 and nothing in it, it was said to have failed.
#[test]
fn a_change_saved_without_a_word_gives_the_row_as_it_is() {
    let (url, _) = canned(|request| {
        if request.starts_with("PATCH") {
            "HTTP/1.1 204 No Content\r\nconnection: close\r\n\r\n".to_owned()
        } else {
            ok_json(r#"{"key": "1", "name": "Grace"}"#)
        }
    });
    let saved = RestSource::new(url).update("1", &changes(&json!({"name": "Grace"})));
    assert_eq!(saved.map(|r| r["name"].clone()), Ok(json!("Grace")));
}

/// A service that gives two rows at a time left the rest of a page blank.
#[test]
fn rows_a_service_caps_are_asked_for_till_the_page_is_whole() {
    let (url, asked) = canned(|request| {
        let from: usize = request
            .split(['?', '&'])
            .find_map(|p| p.strip_prefix("offset="))
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let rows: Vec<Value> = (from..5.min(from + 2)).map(|n| json!({"key": n})).collect();
        ok_json(&json!({"rows": rows, "total": 5}).to_string())
    });
    let ten = Query {
        limit: 10,
        ..Query::default()
    };
    let page = RestSource::new(url).query(&ten).unwrap_or_default();
    let keys: Vec<Value> = page.rows.iter().map(|r| r["key"].clone()).collect();
    assert_eq!(keys, [json!(0), json!(1), json!(2), json!(3), json!(4)]);
    assert_eq!(asked.lock().map_or(0, |a| a.len()), 3);
}

/// A row added and answered with nothing read as refused, and was added
/// again.
#[test]
fn a_row_added_and_answered_with_nothing_is_added() {
    let (url, _asked) = canned(|request| {
        if request.starts_with("POST") {
            "HTTP/1.1 201 Created\r\nlocation: /rows/7\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_owned()
        } else {
            ok_json(r#"{"key": "7", "name": "Ada"}"#)
        }
    });
    let row = RestSource::new(url).insert(&json!({"name": "Ada"}));
    assert_eq!(row, Ok(json!({"key": "7", "name": "Ada"})));
}
