//! The REST contract a [`RestSource`](super::RestSource) asks by and
//! `i3tui-serve` answers by, kept here so both read it from one place:
//!
//! | request | answer |
//! |---|---|
//! | `GET /rows?sort=&dir=&q=&f.<col>=&offset=&limit=` | `{"rows": [...], "total": N}` |
//! | `PATCH /rows/{key}`, the changed fields | the row as saved |
//! | `POST /rows`, the row | the row as added, keyed |
//! | `DELETE /rows/{key}` | nothing |
//!
//! An error answers `{"error": "why"}` with a status of 400 or more. The
//! path and the parameter names are [`RestApi`]'s to change.

use std::fmt::Write as _;

use serde_json::{Map, Value, json};

use super::source::{Page, Query};
use crate::list::Dir;

/// The rows a query without a `limit` asks for.
pub const DEFAULT_LIMIT: usize = 100;

/// The rows' path and the query's parameter names, the same on both
/// sides. The default is the contract above.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestApi {
    rows: String,
    sort: String,
    dir: String,
    search: String,
    filter: String,
    offset: String,
    limit: String,
}

impl Default for RestApi {
    fn default() -> Self {
        Self {
            rows: "/rows".to_owned(),
            sort: "sort".to_owned(),
            dir: "dir".to_owned(),
            search: "q".to_owned(),
            filter: "f.".to_owned(),
            offset: "offset".to_owned(),
            limit: "limit".to_owned(),
        }
    }
}

/// What a request's path names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// The rows: `/rows`.
    Rows,
    /// One row by its key: `/rows/{key}`.
    Row(String),
}

impl RestApi {
    /// The rows' path, `/rows` by default; a row's is this and its key.
    #[must_use]
    pub fn path(mut self, path: &str) -> Self {
        self.rows = format!("/{}", path.trim_matches('/'));
        if self.rows == "/" {
            self.rows.clear();
        }
        self
    }

    /// The column to sort by, `sort` by default.
    #[must_use]
    pub fn sort_param(mut self, name: impl Into<String>) -> Self {
        self.sort = name.into();
        self
    }

    /// Which way, `asc` or `desc`: `dir` by default.
    #[must_use]
    pub fn dir_param(mut self, name: impl Into<String>) -> Self {
        self.dir = name.into();
        self
    }

    /// The search, `q` by default.
    #[must_use]
    pub fn search_param(mut self, name: impl Into<String>) -> Self {
        self.search = name.into();
        self
    }

    /// What comes before a filtered column's key, `f.` by default, so
    /// `f.city=lis`. Empty makes every other parameter a filter.
    #[must_use]
    pub fn filter_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.filter = prefix.into();
        self
    }

    /// The first row wanted, `offset` by default.
    #[must_use]
    pub fn offset_param(mut self, name: impl Into<String>) -> Self {
        self.offset = name.into();
        self
    }

    /// How many rows, `limit` by default.
    #[must_use]
    pub fn limit_param(mut self, name: impl Into<String>) -> Self {
        self.limit = name.into();
        self
    }

    /// The rows' path.
    #[must_use]
    pub fn rows_path(&self) -> &str {
        if self.rows.is_empty() {
            "/"
        } else {
            &self.rows
        }
    }

    /// The path of the row keyed `key`, the key encoded.
    #[must_use]
    pub fn row_path(&self, key: &str) -> String {
        format!("{}/{}", self.rows, encode(key))
    }

    /// What `path` names, or `None` for neither the rows nor a row.
    #[must_use]
    pub fn route(&self, path: &str) -> Option<Route> {
        let rest = path.strip_prefix(&self.rows)?;
        match rest.trim_end_matches('/') {
            "" => Some(Route::Rows),
            key => {
                let key = key.strip_prefix('/')?;
                (!key.contains('/')).then(|| Route::Row(percent_decoded(key, false)))
            }
        }
    }

    /// `query` as a query string, without the `?`: the sort and the
    /// search only when there are, the window always.
    #[must_use]
    pub fn query_string(&self, query: &Query) -> String {
        let mut pairs: Vec<(String, String)> = Vec::new();
        if let Some((key, dir)) = &query.sort {
            let way = if *dir == Dir::Desc { "desc" } else { "asc" };
            pairs.push((self.sort.clone(), key.clone()));
            pairs.push((self.dir.clone(), way.to_owned()));
        }
        if !query.search.is_empty() {
            pairs.push((self.search.clone(), query.search.clone()));
        }
        for (key, text) in &query.filters {
            pairs.push((format!("{}{key}", self.filter), text.clone()));
        }
        pairs.push((self.offset.clone(), query.offset.to_string()));
        pairs.push((self.limit.clone(), query.limit.to_string()));
        pairs
            .iter()
            .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
            .collect::<Vec<_>>()
            .join("&")
    }

    /// The query a query string asks, a `?` before it or not. A missing
    /// window is the first [`DEFAULT_LIMIT`] rows, a missing `dir` up;
    /// a parameter it doesn't know is left.
    ///
    /// # Errors
    ///
    /// A `dir` that isn't `asc` or `desc`, or an offset or a limit that
    /// isn't a number.
    pub fn parse_query(&self, text: &str) -> Result<Query, String> {
        let mut query = Query {
            limit: DEFAULT_LIMIT,
            ..Query::default()
        };
        let (mut sort, mut dir) = (String::new(), Dir::Asc);
        for pair in text.trim_start_matches('?').split('&') {
            if pair.is_empty() {
                continue;
            }
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            let (name, value) = (decode(name), decode(value));
            if name == self.sort {
                sort = value;
            } else if name == self.dir {
                dir = match value.to_lowercase().as_str() {
                    "asc" => Dir::Asc,
                    "desc" => Dir::Desc,
                    _ => return Err(format!("{} is asc or desc, not {value}", self.dir)),
                };
            } else if name == self.search {
                query.search = value;
            } else if name == self.offset {
                query.offset = number(&self.offset, &value)?;
            } else if name == self.limit {
                query.limit = number(&self.limit, &value)?;
            } else if let Some(key) = name.strip_prefix(&self.filter)
                && !key.is_empty()
            {
                query.filters.push((key.to_owned(), value));
            }
        }
        if !sort.is_empty() {
            query.sort = Some((sort, dir));
        }
        Ok(query)
    }

    /// A page as the service answers it.
    #[must_use]
    pub fn page_body(page: &Page) -> String {
        json!({"rows": page.rows, "total": page.total}).to_string()
    }

    /// The page in a service's answer.
    ///
    /// # Errors
    ///
    /// An answer that isn't `{"rows": [...], "total": N}`.
    pub fn read_page(body: &str) -> Result<Page, String> {
        let mut answer: Map<String, Value> =
            serde_json::from_str(body).map_err(|e| format!("the answer isn't a page: {e}"))?;
        let Some(Value::Array(rows)) = answer.remove("rows") else {
            return Err("the answer has no rows".to_owned());
        };
        let total = answer
            .get("total")
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("the answer has no total")?;
        Ok(Page { rows, total })
    }

    /// An error as the service answers it.
    #[must_use]
    pub fn error_body(message: &str) -> String {
        json!({ "error": message }).to_string()
    }

    /// The short message for an answer of `status` with `body`: the
    /// status and the body's `error` or `message`, else its first line,
    /// else what the status means.
    #[must_use]
    pub fn read_error(status: u16, body: &str) -> String {
        let said = serde_json::from_str::<Value>(body).ok().and_then(|v| {
            ["error", "message"]
                .iter()
                .find_map(|k| v.get(k)?.as_str().map(str::to_owned))
        });
        let message = said
            .or_else(|| {
                body.lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty())
                    // A page or JSON of another shape says nothing in its
                    // first line.
                    .filter(|l| !l.starts_with(['<', '{', '[']))
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| meaning(status).to_owned());
        format!("{status} {message}")
    }
}

/// `value` as a number for the parameter `name`.
fn number(name: &str, value: &str) -> Result<usize, String> {
    value
        .parse()
        .map_err(|_| format!("{name} is a number, not {value}"))
}

/// What a status means, for an answer with nothing in it.
fn meaning(status: u16) -> &'static str {
    match status {
        400 => "bad request",
        401 => "not signed in",
        403 => "forbidden",
        404 => "not found",
        405 => "not allowed",
        409 => "conflict",
        422 => "refused",
        429 => "too many requests",
        500 => "server error",
        502 => "bad gateway",
        503 => "unavailable",
        504 => "timed out",
        _ => "the service failed",
    }
}

/// `text` percent-encoded, all but letters, digits and `-._~`.
#[must_use]
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// `text` percent-decoded, `+` a space; a `%` not followed by two hex
/// digits is kept as it is.
#[must_use]
pub fn decode(text: &str) -> String {
    percent_decoded(text, true)
}

/// `text` percent-decoded. A `+` is a space in a query string (`plus`)
/// and a plus in a path.
fn percent_decoded(text: &str, plus: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (byte, hex) {
            (b'%', Some(value)) => {
                out.push(value);
                at += 3;
            }
            (b'+', _) if plus => {
                out.push(b' ');
                at += 1;
            }
            _ => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{DEFAULT_LIMIT, Page, Query, RestApi, Route, decode, encode};
    use crate::list::Dir;

    fn everything() -> Query {
        Query {
            sort: Some(("born year".into(), Dir::Desc)),
            filters: vec![
                ("city".into(), "São Paulo".into()),
                ("a&b".into(), "x=y".into()),
            ],
            search: "50% off+more".into(),
            offset: 200,
            limit: 100,
        }
    }

    #[test]
    fn a_query_goes_to_a_string_and_back() {
        let api = RestApi::default();
        let query = everything();
        let text = api.query_string(&query);
        assert_eq!(
            text,
            "sort=born%20year&dir=desc&q=50%25%20off%2Bmore&f.city=S%C3%A3o%20Paulo\
             &f.a%26b=x%3Dy&offset=200&limit=100"
        );
        assert_eq!(api.parse_query(&text), Ok(query.clone()));
        assert_eq!(api.parse_query(&format!("?{text}")), Ok(query));
        let plain = Query {
            limit: 50,
            ..Query::default()
        };
        assert_eq!(api.query_string(&plain), "offset=0&limit=50");
        assert_eq!(api.parse_query("offset=0&limit=50"), Ok(plain));
    }

    #[test]
    fn other_names_go_both_ways() {
        let api = RestApi::default()
            .sort_param("order_by")
            .dir_param("order")
            .search_param("search")
            .filter_prefix("")
            .offset_param("skip")
            .limit_param("take");
        let query = everything();
        let text = api.query_string(&query);
        assert!(text.starts_with("order_by=born%20year&order=desc&search="));
        assert!(text.contains("&city=S%C3%A3o%20Paulo&"));
        assert!(text.ends_with("&skip=200&take=100"));
        assert_eq!(api.parse_query(&text), Ok(query));
    }

    #[test]
    fn a_query_string_fills_in_what_it_leaves_out() {
        let api = RestApi::default();
        let query = api.parse_query("").unwrap_or_default();
        assert_eq!(query.limit, DEFAULT_LIMIT);
        assert_eq!(query.offset, 0);
        let sorted = api.parse_query("sort=name&x=1&&f.=3").unwrap_or_default();
        assert_eq!(sorted.sort, Some(("name".into(), Dir::Asc)));
        assert_eq!(sorted.filters, Vec::<(String, String)>::new());
        // A plus is a space, as a form sends it.
        let searched = api.parse_query("q=ada+lovelace").unwrap_or_default();
        assert_eq!(searched.search, "ada lovelace");
    }

    #[test]
    fn a_bad_query_string_says_what_is_wrong() {
        let api = RestApi::default();
        assert_eq!(
            api.parse_query("sort=a&dir=up"),
            Err("dir is asc or desc, not up".into())
        );
        assert_eq!(
            api.parse_query("offset=-1"),
            Err("offset is a number, not -1".into())
        );
        assert_eq!(
            api.parse_query("limit=lots"),
            Err("limit is a number, not lots".into())
        );
    }

    #[test]
    fn paths_name_the_rows_or_a_row() {
        let api = RestApi::default();
        assert_eq!(api.rows_path(), "/rows");
        assert_eq!(api.row_path("a/b c"), "/rows/a%2Fb%20c");
        assert_eq!(api.route("/rows"), Some(Route::Rows));
        assert_eq!(api.route("/rows/"), Some(Route::Rows));
        assert_eq!(
            api.route("/rows/a%2Fb%20c"),
            Some(Route::Row("a/b c".into()))
        );
        assert_eq!(api.route("/rows/a/b"), None);
        assert_eq!(api.route("/rowsy"), None);
        assert_eq!(api.route("/other"), None);
        let api = RestApi::default().path("api/v1/orders/");
        assert_eq!(api.rows_path(), "/api/v1/orders");
        assert_eq!(api.route("/api/v1/orders/7"), Some(Route::Row("7".into())));
        let root = RestApi::default().path("/");
        assert_eq!(root.rows_path(), "/");
        assert_eq!(root.row_path("7"), "/7");
        assert_eq!(root.route("/"), Some(Route::Rows));
        assert_eq!(root.route("/7"), Some(Route::Row("7".into())));
    }

    #[test]
    fn pages_and_errors_read_back() {
        let page = Page {
            rows: vec![json!({"key": "1", "name": "Ada"})],
            total: 40,
        };
        assert_eq!(RestApi::read_page(&RestApi::page_body(&page)), Ok(page));
        assert!(RestApi::read_page(r#"{"rows": []}"#).is_err());
        assert!(RestApi::read_page(r#"{"total": 3}"#).is_err());
        assert!(RestApi::read_page("<html>").is_err());
        let body = RestApi::error_body("no row 9");
        assert_eq!(RestApi::read_error(404, &body), "404 no row 9");
        assert_eq!(
            RestApi::read_error(422, r#"{"message": "too big"}"#),
            "422 too big"
        );
        assert_eq!(
            RestApi::read_error(502, "\n  upstream down\nmore"),
            "502 upstream down"
        );
        assert_eq!(RestApi::read_error(503, ""), "503 unavailable");
        assert_eq!(
            RestApi::read_error(502, "<!DOCTYPE html>\n<html>"),
            "502 bad gateway"
        );
    }

    #[test]
    fn encoding_keeps_what_is_safe_and_decoding_keeps_what_is_odd() {
        assert_eq!(encode("a-b_c.d~e"), "a-b_c.d~e");
        assert_eq!(encode("é"), "%C3%A9");
        assert_eq!(decode("%C3%A9"), "é");
        assert_eq!(decode("100%"), "100%");
        assert_eq!(decode("a+b"), "a b");
        let row = RestApi::default().route("/rows/a+b%20c");
        assert_eq!(row, Some(Route::Row("a+b c".into())), "a path's + is a +");
        assert_eq!(decode("%zz%4"), "%zz%4");
    }
}
