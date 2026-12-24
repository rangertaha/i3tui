//! [`RestSource`]: a [`DataSource`] that asks a service over HTTP, by
//! the contract in [`rest`](super::rest).

use std::time::Duration;

use serde_json::{Map, Value};
use ureq::Agent;
use ureq::http::Response;

use super::rest::{RestApi, Route};
use super::source::{DataSource, Page, Query};

/// The most an answer may hold, so a broken service can't fill memory.
const MOST: u64 = 64 * 1024 * 1024;

/// How long a request may take, unless [`RestSource::timeout`] says.
const TIMEOUT: Duration = Duration::from_secs(10);

/// Rows that live in a REST service: each call is a request on the
/// table's own thread, and an error the status and the service's word
/// on it, `404 no row 9`.
#[derive(Clone, Debug)]
pub struct RestSource {
    base: String,
    api: RestApi,
    agent: Agent,
}

impl RestSource {
    /// The service at `base`, `http://localhost:8080` or one with a path
    /// of its own, `https://example.com/api`; the rows are at its
    /// `/rows`.
    #[must_use]
    pub fn new(base: impl Into<String>) -> Self {
        let base: String = base.into();
        Self {
            base: base.trim_end_matches('/').to_owned(),
            api: RestApi::default(),
            agent: agent(TIMEOUT),
        }
    }

    /// Another path or other parameter names: the same `RestApi` a
    /// server is given.
    #[must_use]
    pub fn api(mut self, api: RestApi) -> Self {
        self.api = api;
        self
    }

    /// The rows' path, `/rows` by default.
    #[must_use]
    pub fn path(mut self, path: &str) -> Self {
        self.api = self.api.path(path);
        self
    }

    /// How long a request may take before it's given up, 10 s by default.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.agent = agent(timeout);
        self
    }

    /// The URL of what `route` names.
    fn url(&self, route: &Route) -> String {
        match route {
            Route::Rows => format!("{}{}", self.base, self.api.rows_path()),
            Route::Row(key) => format!("{}{}", self.base, self.api.row_path(key)),
        }
    }
}

/// An agent that hands back every answer, an error status too, so its
/// body can say why.
fn agent(timeout: Duration) -> Agent {
    let config = Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(timeout));
    // ring lacks the post-quantum key exchange rustls now warns of; it
    // still speaks TLS 1.2 and 1.3, and builds in seconds.
    #[cfg(feature = "rest-tls")]
    #[allow(deprecated)]
    let config = config.tls_config(
        ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(std::sync::Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .build(),
    );
    config.build().into()
}

/// The answer's body when its status says it worked, else the status
/// and the service's word on why. A change isn't sent on where a redirect
/// points: a 301 or 302 followed turns it into a read, which works and
/// saves nothing.
fn body(answer: Result<Response<ureq::Body>, ureq::Error>) -> Result<String, String> {
    let mut answer = answer.map_err(|e| format!("can't reach the service: {e}"))?;
    let status = answer.status().as_u16();
    if answer.status().is_redirection() {
        let to = answer.headers().get("location");
        let to = to.and_then(|to| to.to_str().ok()).unwrap_or("elsewhere");
        return Err(format!("{status} not saved: the rows have moved to {to}"));
    }
    let text = answer
        .body_mut()
        .with_config()
        .limit(MOST)
        .read_to_string()
        .map_err(|e| format!("{status} the answer can't be read: {e}"))?;
    if answer.status().is_success() {
        Ok(text)
    } else {
        Err(RestApi::read_error(status, &text))
    }
}

/// The row in an answer.
fn row(text: &str) -> Result<Value, String> {
    serde_json::from_str::<Map<String, Value>>(text)
        .map(Value::Object)
        .map_err(|e| format!("the answer isn't a row: {e}"))
}

impl RestSource {
    /// One answer to `query`.
    fn page(&self, query: &Query) -> Result<Page, String> {
        let url = format!(
            "{}?{}",
            self.url(&Route::Rows),
            self.api.query_string(query)
        );
        RestApi::read_page(&body(self.agent.get(&url).call())?)
    }

    /// The row just added, at the address the service gave: a path of its
    /// own or a whole one. `None` when it can't be read there.
    fn added(&self, at: &str) -> Option<Value> {
        let url = if at.starts_with('/') {
            let host = self.base.find("://").map_or(0, |i| i + 3);
            let end = self.base[host..].find('/').map(|i| host + i);
            format!(
                "{}{at}",
                end.map_or(self.base.as_str(), |end| &self.base[..end])
            )
        } else if at.starts_with(&format!("{}/", self.base)) {
            at.to_owned()
        } else {
            return None;
        };
        row(&body(self.agent.get(&url).call()).ok()?).ok()
    }
}

impl DataSource for RestSource {
    fn query(&self, query: &Query) -> Result<Page, String> {
        let mut page = self.page(query)?;
        // A service may give fewer rows at a time than asked for: the rest
        // is asked for till it's all there, or it gives none.
        while page.rows.len() < query.limit {
            let next = query.offset.saturating_add(page.rows.len());
            if next >= page.total {
                break;
            }
            let more = self.page(&query.window(next, query.limit - page.rows.len()))?;
            page.total = more.total;
            if more.rows.is_empty() {
                break;
            }
            page.rows.extend(more.rows);
        }
        page.rows.truncate(query.limit);
        Ok(page)
    }

    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        let sent = Value::Object(changes.clone()).to_string();
        let answer = self
            .agent
            .patch(&self.url(&Route::Row(key.to_owned())))
            .config()
            .max_redirects(0)
            .build()
            .header("content-type", "application/json")
            .send(sent);
        let text = body(answer)?;
        if text.trim().is_empty() {
            // Saved, with nothing said (a 204): the row as it is now.
            let url = self.url(&Route::Row(key.to_owned()));
            return row(&body(self.agent.get(&url).call())?);
        }
        row(&text)
    }

    fn insert(&self, added: &Value) -> Result<Value, String> {
        let answer = self
            .agent
            .post(&self.url(&Route::Rows))
            .config()
            .max_redirects(0)
            .build()
            .header("content-type", "application/json")
            .send(added.to_string());
        let at = answer
            .as_ref()
            .ok()
            .and_then(|a| a.headers().get("location"));
        let at = at.and_then(|at| at.to_str().ok()).map(str::to_owned);
        let text = body(answer)?;
        if text.trim().is_empty() {
            // Added, with nothing said of it: as the service has it, else
            // as it was sent.
            let kept = at.and_then(|at| self.added(&at));
            return Ok(kept.unwrap_or_else(|| added.clone()));
        }
        row(&text)
    }

    fn delete(&self, key: &str) -> Result<(), String> {
        body(
            self.agent
                .delete(&self.url(&Route::Row(key.to_owned())))
                .config()
                .max_redirects(0)
                .build()
                .call(),
        )
        .map(drop)
    }
}
