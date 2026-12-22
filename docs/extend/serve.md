# A REST service

The `i3tui-serve` crate serves any [`DataSource`](../components/data-table.md#the-source) as the REST service a `RestSource` asks, so a [DataTable](../components/data-table.md) can show and edit rows that another process keeps. Both sides read the contract from one place, `i3tui_components::rest`, so they can't drift apart.

It's blocking: a request at a time on the thread that runs it, with no async runtime. That suits examples, tests, tools, and a small service in front of a database.

```rust,no_run
use std::sync::Arc;
use std::thread;

use i3tui::components::{MemorySource, RestSource};
use i3tui_serve::Server;
use serde_json::json;

let rows = MemorySource::new([json!({"key": "1", "name": "Ada"})]);
let server = Arc::new(Server::bind("127.0.0.1:0", rows)?);
let addr = server.addr().ok_or("no address")?;
let running = Arc::clone(&server);
thread::spawn(move || running.run());

// The other end, as a DataTable is given it.
let source = RestSource::new(format!("http://{addr}"));
# let _ = source;
server.stop();
# Ok::<(), Box<dyn std::error::Error>>(())
```

## The contract

| request | status | answer |
|---|---|---|
| `GET /rows?sort=&dir=&q=&f.<col>=&offset=&limit=` | `200` | `{"rows": [...], "total": N}` |
| `PATCH /rows/{key}`, the changed fields | `200` | the row as saved |
| `POST /rows`, the row | `201` | the row as added, keyed |
| `DELETE /rows/{key}` | `204` | nothing |

A query without `offset` starts at the first row, one without `limit` asks for 100, one without `dir` sorts up, and a parameter it doesn't know is left alone.

An error answers `{"error": "why"}`, the source's own message where it gave one:

| status | when |
|---|---|
| `400` | a query string or a body that can't be read: `dir is asc or desc, not up` |
| `404` | a path that isn't the rows or a row |
| `405` | a method the path doesn't take: `PUT /rows` |
| `422` | the source refused a change, an addition or a deletion |
| `500` | the source couldn't answer a query |

## Options

| item | does |
|---|---|
| `serve(addr, source)` | serves `source` on `addr` until the listener fails |
| `Server::bind(addr, source)` | listens on `addr`; port 0 takes a free one |
| `Server::shared(addr, source)` | the same, for an `Arc<dyn DataSource>` other code holds too |
| `.api(api)` | another path or other parameter names, the same `RestApi` the client is given |
| `.addr()` | the address it listens on |
| `.run()` | answers requests until `.stop()` |
| `.stop()` | ends `.run()`, from another thread |
| `answer(api, source, method, url, body)` | what the service answers a request, without the socket |
