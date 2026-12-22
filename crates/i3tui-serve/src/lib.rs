//! Any [`DataSource`] served as the REST service a
//! [`RestSource`](i3tui_components::RestSource) asks, by the one contract
//! both read from [`i3tui_components::rest`]:
//!
//! | request | answer |
//! |---|---|
//! | `GET /rows?sort=&dir=&q=&f.<col>=&offset=&limit=` | `200`, `{"rows": [...], "total": N}` |
//! | `PATCH /rows/{key}`, the changed fields | `200`, the row as saved |
//! | `POST /rows`, the row | `201`, the row as added, keyed |
//! | `DELETE /rows/{key}` | `204` |
//!
//! An error is `{"error": "why"}`: `400` for a request that can't be
//! read, `404` for a path that names no rows, `405` for a method the
//! path doesn't take, `422` for a change the source refuses and `500`
//! for a query it can't answer.
//!
//! It's blocking, a request at a time on the thread that runs it, with
//! no runtime: a service for examples, tests and tools, or a small one in
//! front of a database.
//!
//! ```no_run
//! use i3tui_components::MemorySource;
//! use serde_json::json;
//!
//! let rows = MemorySource::new([json!({"key": "1", "name": "Ada"})]);
//! i3tui_serve::serve("127.0.0.1:8080", rows)?;
//! # Ok::<(), std::io::Error>(())
//! ```

use std::io::{self, Read};
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::Arc;

use i3tui_components::{DataSource, RestApi, rest::Route};
use serde_json::{Map, Value};
use tiny_http::{Header, Method, Request, Response};

/// The most a request's body may hold.
const MOST: u64 = 16 * 1024 * 1024;

/// Serves `source` on `addr` by the default contract, until the listener
/// fails.
///
/// # Errors
///
/// When `addr` can't be listened on.
pub fn serve(addr: impl ToSocketAddrs, source: impl DataSource) -> io::Result<()> {
    Server::bind(addr, source)?.run();
    Ok(())
}

/// A source listened for on an address. [`Server::run`] answers until
/// [`Server::stop`], so share it in an `Arc` to stop it from another
/// thread.
pub struct Server {
    http: tiny_http::Server,
    source: Arc<dyn DataSource>,
    api: RestApi,
}

impl Server {
    /// Listens on `addr` for `source`'s rows. Port 0 takes a free one,
    /// which [`Server::addr`] says.
    ///
    /// # Errors
    ///
    /// When `addr` can't be listened on.
    pub fn bind(addr: impl ToSocketAddrs, source: impl DataSource) -> io::Result<Self> {
        Self::shared(addr, Arc::new(source))
    }

    /// The same, for a source other code holds too.
    ///
    /// # Errors
    ///
    /// When `addr` can't be listened on.
    pub fn shared(addr: impl ToSocketAddrs, source: Arc<dyn DataSource>) -> io::Result<Self> {
        let http = tiny_http::Server::http(addr).map_err(io::Error::other)?;
        Ok(Self {
            http,
            source,
            api: RestApi::default(),
        })
    }

    /// Another path or other parameter names: the same `RestApi` the
    /// client is given.
    #[must_use]
    pub fn api(mut self, api: RestApi) -> Self {
        self.api = api;
        self
    }

    /// The address it listens on, the port a port 0 got.
    #[must_use]
    pub fn addr(&self) -> Option<SocketAddr> {
        self.http.server_addr().to_ip()
    }

    /// Answers requests one at a time until [`Server::stop`].
    pub fn run(&self) {
        for request in self.http.incoming_requests() {
            self.respond(request);
        }
    }

    /// Ends [`Server::run`], once the request it's on is answered.
    pub fn stop(&self) {
        self.http.unblock();
    }

    fn respond(&self, mut request: Request) {
        let mut body = String::new();
        let read = request
            .as_reader()
            .take(MOST)
            .read_to_string(&mut body)
            .map_err(|e| Reply::error(400, &format!("the body can't be read: {e}")));
        let reply = match read {
            Ok(_) => answer(
                &self.api,
                self.source.as_ref(),
                request.method().as_str(),
                request.url(),
                &body,
            ),
            Err(reply) => reply,
        };
        let mut response = Response::from_string(reply.body).with_status_code(reply.status);
        if let Ok(json) = Header::from_bytes("Content-Type", "application/json") {
            response = response.with_header(json);
        }
        // A client that's gone needs no answer.
        let _ = request.respond(response);
    }
}

/// A status and a body, as [`answer`] gives them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// The HTTP status.
    pub status: u16,
    /// The JSON answered, empty for `204`.
    pub body: String,
}

impl Reply {
    fn ok(status: u16, body: String) -> Self {
        Self { status, body }
    }

    fn error(status: u16, message: &str) -> Self {
        Self {
            status,
            body: RestApi::error_body(message),
        }
    }
}

/// What the service answers `method` on `url` (its path and query
/// string) with `body`, asking `source`: the whole contract, without
/// the socket.
#[must_use]
pub fn answer(
    api: &RestApi,
    source: &dyn DataSource,
    method: &str,
    url: &str,
    body: &str,
) -> Reply {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let Some(route) = api.route(path) else {
        return Reply::error(404, &format!("no rows at {path}"));
    };
    let method = method.parse::<Method>().ok();
    match (method, route) {
        (Some(Method::Get), Route::Rows) => match api.parse_query(query) {
            Ok(query) => match source.query(&query) {
                Ok(page) => Reply::ok(200, RestApi::page_body(&page)),
                Err(why) => Reply::error(500, &why),
            },
            Err(why) => Reply::error(400, &why),
        },
        (Some(Method::Patch), Route::Row(key)) => {
            match serde_json::from_str::<Map<String, Value>>(body) {
                Ok(changes) => saved(200, source.update(&key, &changes)),
                Err(e) => Reply::error(400, &format!("the changes aren't an object: {e}")),
            }
        }
        (Some(Method::Post), Route::Rows) => match serde_json::from_str::<Value>(body) {
            Ok(row) => saved(201, source.insert(&row)),
            Err(e) => Reply::error(400, &format!("the row isn't JSON: {e}")),
        },
        (Some(Method::Delete), Route::Row(key)) => match source.delete(&key) {
            Ok(()) => Reply::ok(204, String::new()),
            Err(why) => Reply::error(422, &why),
        },
        (_, Route::Rows) => Reply::error(405, &format!("{path} takes GET and POST")),
        (_, Route::Row(_)) => Reply::error(405, &format!("{path} takes PATCH and DELETE")),
    }
}

/// A changed or added row as answered, or why the source refused it.
fn saved(status: u16, row: Result<Value, String>) -> Reply {
    match row {
        Ok(row) => Reply::ok(status, row.to_string()),
        Err(why) => Reply::error(422, &why),
    }
}
