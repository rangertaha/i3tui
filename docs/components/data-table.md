# DataTable

Rows that live in a service, asked for a page at a time as you scroll. A table of a million rows holds only the few hundred around the view: the rows in view and half a page either side are fetched in the background, and those not in yet show as `…` until they are. Where a [StreamTable](table.md) takes rows streamed in from scripts, services and plug-ins, a DataTable asks a source for the rows it needs.

## Example

```rust
# use i3tui::components::{Column, DataTable, MemorySource};
# use serde_json::json;
# let _: i3tui::kernel::Element =
DataTable::new(
    [Column::new("Order").key("key"), Column::new("City"), Column::number("Total")],
    MemorySource::new((0..1_000_000).map(|i| {
        json!({"key": format!("ord-{i:07}"), "city": "Lisbon", "total": i % 500})
    })),
)
.page_size(100)
# .into();
```

![Drawn by the code](../img/shots/component-data-table.svg)

## The source

A source answers a `Query` with a `Page`, and takes the edits made in the table. Each call runs on the table's own thread, so it may block on a request or a database.

```rust
# use i3tui::components::{DataSource, Page, Query};
# use serde_json::{Map, Value};
struct Orders;

impl DataSource for Orders {
    fn query(&self, query: &Query) -> Result<Page, String> {
        // query.sort, query.filters, query.search, query.offset, query.limit
        Ok(Page { rows: Vec::new(), total: 0 })
    }
    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        Err(format!("{key} is read-only"))
    }
    fn insert(&self, row: &Value) -> Result<Value, String> {
        Err("read-only".into())
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        Err(format!("{key} is read-only"))
    }
}
```

| field | what |
|---|---|
| `query.sort` | `Some((column key, Dir))`, or `None` for the source's own order |
| `query.filters` | each `(column key, text)` a row's value must contain |
| `query.search` | text any of a row's values must contain, empty for all |
| `query.offset`, `query.limit` | the rows wanted, from 0 |
| `Page.rows` | those rows, each an object with its key field |
| `Page.total` | how many rows match in all, so the table knows the end |

A `Column::time` value is a number of milliseconds since 1970, or text such as `2026-03-01T09:30:00Z`, and shows in the zone the config sets.

An error is a short message: the table shows it in place of the rows that page would have held. `MemorySource` keeps rows in memory and answers as a service would, for tests, examples and sets small enough to hold. It orders only as far as the pages asked for: the first screen of a new sort costs about one pass over the rows, and `G` one more, not a sort of them all.

`RestSource` asks a REST service for them: see [Over HTTP](#over-http).

## Live rows

Rows that change by themselves, a feed's new prices or another table's edit, show without a key pressed. A source says its rows changed through `watch`: it calls what it's given, from any thread, until the `Watch` it gave back is dropped. The table then fetches the pages it holds again, at most once a frame however often it's told, and shows the old rows, not dimmed, until the new ones are in. A source of your own keeps its watchers in a `Watchers`:

```rust
# use i3tui::components::{Changed, DataSource, Page, Query, Watch, Watchers};
# use serde_json::{Map, Value};
struct Orders {
    watchers: Watchers,
}

impl DataSource for Orders {
    # fn query(&self, _: &Query) -> Result<Page, String> { Ok(Page::default()) }
    # fn update(&self, _: &str, _: &Map<String, Value>) -> Result<Value, String> { Err("no".into()) }
    # fn insert(&self, _: &Value) -> Result<Value, String> { Err("no".into()) }
    # fn delete(&self, _: &str) -> Result<(), String> { Err("no".into()) }
    // ...query, update, insert, delete...
    fn watch(&self, changed: Changed) -> Option<Watch> {
        Some(self.watchers.add(changed))
    }
}
// and after each change: self.watchers.changed()
```

`MemorySource` does this, so two tables over one `MemorySource` each see the other's edits. Each keeps its own sort, filter and search: a source keeps the last eight orders asked for, so tables showing it different ways don't sort it again for each other.

`LiveSource` holds rows fed as a [List](list.md) is fed, by the same messages: a `{"schema": ...}`, then `{"rows": [...]}`, `{"upsert": [...]}` and `{"remove": [...]}`, each given to `apply`. Its rows are the feed's, so editing, adding and deleting in the table are refused.

```rust
# use i3tui::components::{Column, DataTable, LiveSource};
# use serde_json::json;
let prices = LiveSource::new();
prices.apply(&json!({"schema": {"columns": ["symbol", {"key": "last", "type": "number"}]}}))?;
prices.apply(&json!({"upsert": [{"key": "AAPL", "symbol": "AAPL", "last": 188.77}]}))?;
let table = DataTable::new([Column::new("Symbol"), Column::number("Last")], prices.clone());
# Ok::<(), String>(())
```

`LiveSource::of(&runtime, "market")` gives the rows of a source of the runtime, a script, service or plug-in, shared: the first asked for reads its lines on a thread of its own, and every other component asking for the same name gets the same rows, so a feed shown in five places is read once. Sorting is done on each table's own thread, never the screen's. Once the last is dropped it reads on for five seconds, or what `.grace(...)` says, so a view closed and opened again finds its rows still there; after that it stops, and the next asked for starts again from the feed.

## Over HTTP

`RestSource` is a source that asks a REST service, a request each call, on the table's own thread. It's behind the `rest` feature of `i3tui-components` (and of `i3tui`); `rest-tls` adds HTTPS.

```rust
# use i3tui::components::{Column, DataTable, RestApi, RestSource};
# use std::time::Duration;
# let _: i3tui::kernel::Element =
DataTable::new(
    [Column::new("Order").key("key"), Column::new("City"), Column::number("Total")],
    RestSource::new("http://localhost:8080/api")
        .api(RestApi::default().path("/orders").search_param("search"))
        .timeout(Duration::from_secs(5)),
)
.editable(true)
# .into();
```

It asks by this contract, the path and the parameter names as `RestApi` sets them:

| request | answer |
|---|---|
| `GET /rows?sort=&dir=&q=&f.<col>=&offset=&limit=` | `{"rows": [...], "total": N}` |
| `PATCH /rows/{key}`, the changed fields as a JSON object | the row as saved |
| `POST /rows`, the row | the row as added, keyed |
| `DELETE /rows/{key}` | anything, with a `2xx` status |

`sort` and `dir` (`asc` or `desc`) are sent only when there's a sort, `q` only when there's a search, and each filter as `f.` and its column's key, `f.city=lis`. `offset` and `limit` always are. Names and values are percent-encoded, a key in a path too.

An answer with a status of 400 or more is an error, shown as its status and the body's `error` or `message` field, or else its first line: `422 stock can't be below zero`. A service that can't be reached says `can't reach the service:` and why.

| builder method | default | does |
|---|---|---|
| `RestSource::new(base)` |  | the service's URL, with a path of its own or not |
| `.api(api)` | `RestApi::default()` | the rows' path and the parameter names, as below |
| `.path(p)` | `/rows` | the rows' path alone |
| `.timeout(d)` | 10 s | how long a request may take |
| `RestApi::path(p)` | `/rows` | the rows' path; a row's is this and its key |
| `.sort_param(n)`, `.dir_param(n)` | `sort`, `dir` | the sort's column and way |
| `.search_param(n)` | `q` | the search |
| `.filter_prefix(p)` | `f.` | before a filtered column's key; empty makes every other parameter a filter |
| `.offset_param(n)`, `.limit_param(n)` | `offset`, `limit` | the window |

### Serving one

The `i3tui-serve` crate turns any `DataSource` into exactly that service, so a table can show rows another process keeps. `serve(addr, source)` serves until the listener fails; `Server` binds first, says the port a port 0 got, and stops. See [A REST service](../extend/serve.md).

```rust,no_run
# use i3tui::components::MemorySource;
# use serde_json::json;
let rows = MemorySource::new([json!({"key": "1", "name": "Ada"})]);
i3tui_serve::serve("127.0.0.1:8080", rows)?;
# Ok::<(), std::io::Error>(())
```

## Examples

### million

`DataTable` over a million orders. Only the pages around the view are fetched, so `G` goes to the last row at once, and sorting, filtering and searching are the source's to do. The rows are made on the table's own thread the first time it asks, so the screen is up at once.

`make preview C=data_table E=million`, or `make million` in `crates/i3tui-components/examples/data_table/`.

### edit

`DataTable` edited in place: Enter, F2 or `i` edits the cell under the cursor, Enter or Tab saves it, Esc leaves it as it was. Each save takes 300 ms, as over a network; the new value shows at once. The stock column takes numbers, and the source refuses one below zero: the cell goes back, red, and the line under the rows says why. Reorder is a yes or no (Space turns it over), Unit a pick of three, and Counted a date.

`make preview C=data_table E=edit`, or `make edit` in `crates/i3tui-components/examples/data_table/`.

### slow

`DataTable` over a slow service: each answer takes 400 ms, as over a bad network. Rows show as `…` until their page is in; hold `j` or `PgDn` to run ahead of it. Sort with `s` and the rows you had stay, dimmed, until the new order comes.

`make preview C=data_table E=slow`, or `make slow` in `crates/i3tui-components/examples/data_table/`.

### live

Two `DataTable`s over one `LiveSource`: forty prices, a few ticking every tenth of a second. The left shows them by symbol, the right by change, and both follow the feed by themselves; each keeps its own sort, search and filter. Tab moves between them.

`make preview C=data_table E=live`, or `make live` in `crates/i3tui-components/examples/data_table/`.

### rest

`DataTable` over HTTP: `i3tui-serve` serves a thousand parts from memory on a free local port, on a thread of its own, and the table asks it through a `RestSource`. Sorting, filtering, searching and edits all go over the socket; stock below zero is refused, and the line under the rows says `422` and why.

`make rest` in `crates/i3tui-components/examples/data_table/`, or `cargo run -p i3tui-components --features rest --example data_table-rest`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `DataTable::new(columns, source)` | `[Column]`, `impl DataSource` |  | the columns, and where the rows live |
| `DataTable::shared(columns, source)` | `[Column]`, `Arc<dyn DataSource>` |  | the same, with a source your code keeps a handle to |
| `.key_field(f)` | `&str` | `key` | the field that keys a row |
| `.page_size(n)` | `usize` | `100` | rows asked for at a time |
| `.keep_pages(n)` | `usize` | `20` | the most pages held; the farthest from the view go first |
| `.sorted_by(key, dir)` | `&str`, `Dir` | none | the order asked of the source |
| `.on_select(f)` | `Fn(String)` | none | Enter on a row, with its key |
| `.start_column(key)` | `&str` | first | the column the cursor starts in |
| `.on_submit(f)` | `Fn(String, String)` | none | Enter on a cell or a click on one, with the row's key and the column's: for columns that lead to different places |
| `.on_cursor(f)` | `Fn(String)` | none | the cursor came to a row, with its key, the first included |
| `.on_position(f)` | `Fn(usize, usize)` | none | the cursor's row, from 1, and the total, as either changes, once the total is known |
| `.on_event(f)` | `Fn(&TableEvent)` | none | called with each `pick`, `copy` and `mode`, as a StreamTable's (see [Events](#events)) |
| `.events_to(w)` | `Write + Send` | none | writes the same events to it, a line of JSON each |
| `.editable(b)` | `bool` | `false` | cells edited in place, each saved to the source as you leave it (see [Editing](#editing)) |
| `.upper_headings(b)` | `bool` | `true` | headings in upper case; `false` shows the columns' names as given |
| `.headings_when_focused(on)` | `bool` | `false` | the headings only while it has the focus; their line stays, blank, so the rows don't move |
| `.bar(on)` | `bool` | `true` | the status line under the rows; off, it shows only while a search or filter is typed, a delete asked, a change refused or chosen rows waited for |
| `.autofocus(b)` | `bool` | `false` | take the focus when first shown, so its keys work without `Tab` first |

Columns are a StreamTable's: text, `Column::number` (right-aligned, 10 wide) and `Column::time` (in the zone the config sets, 19 wide); a column given `.width(n)` keeps it, and the rest share what's left. Three more are for editing (see [Typed cells](#typed-cells)): `Column::check` (yes or no, shown `[x]` and `[ ]`), `Column::date` and `Column::pick(name, options)`.

## Keys

The sort, the filters and the search are the source's to do: the table asks for them in its query, and the source answers with the rows in that order. A search or a filter is asked for when you press Enter, not as you type, so a slow service isn't asked once a letter.

| key | does |
|---|---|
| `j`, `Down` / `k`, `Up` | the next row, the one before |
| `h`, `Left` / `l`, `Right` | the column before, the next |
| `PgDn`, `PgUp` | a screenful down, up |
| `g g`, `Home` / `G`, `End` | the first row, the last |
| `z z`, `z t`, `z b` | scroll the cursor's row to the middle, the top, the bottom |
| `s` | sort by the cursor's column: up, down, then the source's own order |
| `/` | search: type, then Enter asks the source, Esc leaves it as it was |
| `f` | filter the cursor's column by what its values contain |
| `*` | only the rows with the cell's value in the cursor's column; again, all of them |
| `F` | drop the search and every filter |
| `r` | ask the source for the rows again |
| `Backspace` (or `Ctrl+H`), `Delete`, `Left`, `Right`, `Home`, `End`, `Ctrl+W`, `Ctrl+U`, `Ctrl+K`, `Ctrl+Z` | while typing a search or a filter: edit it as in any input box; a paste goes in too |
| `Enter` | `on_select` with the row's key; when editable, edits the cell instead |
| `F2`, `i`, `a` | when editable: edit the cell |
| `y`, `Ctrl+C` / `y y`, `Y` | copy the cell as shown, the row with tabs between its cells |
| `v` | [visual mode](#visual-mode): the rows from here to the cursor are chosen as it moves; it sends a `mode` event, `visual` or `normal` |
| `y` in visual mode | copy the rows chosen, as `Ctrl+C` does, and back to normal |
| `Enter` in visual mode | a pick with the rows chosen, their keys in `values.chosen` and their cells in `values.cells`, and back to normal |
| `Esc` in visual mode | back to normal, nothing chosen |
| `u`, `Ctrl+Z` / `Ctrl+R`, `Ctrl+Y` (or `Ctrl+Shift+Z`) | when editable: take back the last change saved, make it again |
| `o`, `O` | when editable: add a row |
| `Shift` + arrows, `PgUp`, `PgDn`, `Home`, `End` | select cells from where you were; a move without Shift, or `Esc`, lets them go |
| `Ctrl+V`, `V` or `Shift+Space`, `Ctrl+Space` | select cells, whole rows or whole columns from the cursor; moves stretch the selection until `Esc` or the same key again |
| `Ctrl+D` | when editable: fill the selection down from its top row |
| `Delete` with a selection | when editable: empty the selected cells |
| `d d`, `D`, `Delete` | when editable: delete the cursor's row, once `y` answers the question |

The sorted column's heading says `▲` or `▼`, a filtered one `≈`, and the line under the rows says what's searched and filtered. While the source works out a new order, the rows you were looking at stay, dimmed, and the line says the new order is on its way; nothing on screen waits for it.

### Visual mode

`v` chooses whole rows, as in a [StreamTable](table.md#keys): every move, a click and the wheel choose the rows from where it was pressed to the cursor, and the line under the rows counts them. `y` copies them, a line a row with tabs between the cells, `Enter` picks them, and a double click picks those up to the row clicked. `Esc` or `v` again goes back to normal. While it's on, `cx.use_key_mode()` says `Visual`.

It only chooses rows. It never changes one:

- `Enter` picks, on a cell that can be edited too. `F2` and `i` still edit the cursor's cell, and visual mode ends as they do.
- `Ctrl+D` goes half a page down, in an editable table too, and `Space` turns no cell over.
- `Delete`, `D`, `o`, a paste, undo and redo end it first, then mean the cursor's row or cell, as in normal mode. To fill, empty or paste over many cells, [select a range](#selecting-filling-down).
- `V`, `Ctrl+V` and `Ctrl+Space` let the rows go and start a range at the cursor, and `v` lets a range go.
- While a cell, a search or a filter is typed, `v`, `y` and `Enter` belong to it.

Rows are chosen by their place, as the cursor is, so another sort, search or filter ends visual mode, and so does a row this table adds or deletes.

Chosen rows may be on pages the table doesn't hold. `y` and `Enter` never leave them out: nothing is copied or picked, the line under the rows says how many aren't here yet, and their pages are fetched. Once it says they're here, press the key again. More rows than the pages kept can hold (1,900 by default, see `.keep_pages`) are refused, saying how many can be taken.

<!-- actions: DataTable -->
`DataTable`'s actions, remapped in `[keys.datatable]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `j`, `Down` | the row below |
| `prev` | `k`, `Up` | the row above |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the first row, or row n after a count |
| `last` | `End`, `G` | the last row, or row n after a count |
| `top` | `H` | the top row in view |
| `middle` | `M` | the middle row in view |
| `bottom` | `L` | the bottom row in view |
| `centre` | `z z` | scroll the row to the middle |
| `to-top` | `z t` | scroll the row to the top |
| `to-bottom` | `z b` | scroll the row to the bottom |
| `count` | `1-9` | a count before a move |
| `left` | `h`, `Left`, `b` | the column before |
| `right` | `l`, `Right`, `w` | the column after |
| `first-col` | `0`, `^` | the first column |
| `last-col` | `$` | the last column |
| `sort` | `s` | sort by the column |
| `search` | `/` | search |
| `filter` | `f` | filter the column |
| `like` | `*` | only the rows like this cell, or all of them again |
| `clear` | `F` | clear the search and filters |
| `reload` | `r` | fetch the rows again |
| `pick` | `Enter` | pick the row, or edit the cell when editable |
| `visual` | `v` | visual mode: choose the rows from here as you move |
| `yank` | `y` | in visual mode, copy the rows chosen; else the cell or the selection |
| `select-cells` | `Ctrl-v` | select cells from here, till Esc |
| `select-rows` | `V`, `Shift-Space` | select whole rows from here, till Esc |
| `select-columns` | `Ctrl-Space` | select whole columns from here, till Esc |
| `edit` | `F2`, `i`, `a` | edit the cell, when editable |
| `copy` | `Ctrl-c` | copy the cell or the selection |
| `copy-row` | `Y`, `y y` | copy the row, tabs between its cells |
| `undo` | `Ctrl-z`, `u` | take back the last change |
| `fill-down` | `Ctrl-d` | fill the selection down, when editable |
| `add` | `o`, `O` | add a row, when editable |
| `delete` | `D`, `Delete`, `d d` | delete the row, asked first, when editable |
| `redo` | `Ctrl-y`, `Ctrl-Shift-z`, `Ctrl-r` | make the last change again |
<!-- /actions -->

## Editing

With `.editable(true)`, Enter, `F2`, `i` or `a` edits the cell under the cursor, except in the key column: a row's key isn't edited. The line under the rows shows what you type, and the keys of an input box edit it.

| key | does |
|---|---|
| `Enter`, `Down` | save it and go down a row |
| `Up` | save it and go up a row |
| `Tab`, `Shift+Tab` | save it and go to the next cell, the one before; at a row's end, on to the next row, as in a spreadsheet |
| `Esc` | leave it as it was |

### Typed cells

A column's kind says what its cells take, and how one is edited:

| column | shows | edited by | saved as |
|---|---|---|---|
| `Column::new` | the text | typing | a string |
| `Column::number` | the number | typing; a word is refused | a number, or nothing when empty |
| `Column::check` | `[x]` or `[ ]` | `Space` or `Enter` turns it over, no typing | `true` or `false` |
| `Column::date` | `2026-12-22` | typing; anything but a date is refused | the date as `2026-12-22`, or nothing |
| `Column::pick(name, options)` | the option | going through the options: `Space` or `Right` the next, `Left` the one before, a letter the next starting with it; the cell shows `‹M›` meanwhile | the option |

A paste goes by the same rules: `x`, `yes` or `true` fills a yes-or-no cell, and a word that isn't one of a pick column's options is left out, with why.

Leaving a cell you changed asks the source to save it, with `DataSource::update(key, {column: value})` on the table's own thread. The new value shows at once; what the source answers takes its place, so a service that adds or rounds a field is shown as it saved it. A number column takes numbers (empty is no value); anything else is refused before the source is asked. A change the source refuses is taken back: the cell goes red, and the line under the rows says why until the next key.

### Copy, paste and undo

`y` copies the cursor's cell as it shows, `Y` its row with a tab between cells, so either pastes into a spreadsheet. The copy goes on the system clipboard (by OSC 52, so over SSH too) and out as `on_copy`; it works in a table that isn't editable too.

Pasting in an editable table (your terminal's paste, `Ctrl+Shift+V` or `Cmd+V`) fills cells from the cursor's: lines go down, tabs across, as a spreadsheet copies them. Each row pasted into is saved as one change. A cell a column can't take, a word in a number column, or one in the key column or past the last column, is left, and the line under the rows says how many weren't pasted and why.

`Ctrl+Z` takes back the last change saved, a cell or a whole paste, by saving the old values again; `Ctrl+Y` makes it again. The cursor goes to the change's first cell.

### Selecting, filling down

Shift with the arrows (or `PgUp`, `PgDn`, `Home`, `End`) selects a block of cells from where the cursor was, drawn on a ground of its own. `Ctrl+V` starts one at the cursor that the moves then stretch, as vim's block mode does (a terminal that pastes with `Ctrl+V` keeps it: remap `select-cells` there); `V` (or `Shift+Space`) takes whole rows and `Ctrl+Space` whole columns. `Esc`, or the same key again, lets it go. With a selection, `y` copies the block, rows on lines and tabs between cells; a paste starts at its top left; `Ctrl+D` fills each of its columns down from its top row; and `Delete` empties its cells rather than deleting a row. Each is one step `Ctrl+Z` takes back. The key column is never changed.

### Adding and deleting rows

`o` asks the source for a new row (`DataSource::insert` with an empty row, which the source keys and fills in), and `D` or `Delete` asks "delete row KEY?" under the rows: `y` deletes it (`DataSource::delete`), any other key keeps it. Either way the rows are fetched again, as where a row lands depends on the order asked for; the rows shown stay, dimmed, until they're in, and the line under the rows says what was added or deleted, or why the source refused.

Both are steps `Ctrl+Z` takes back: a deleted row comes back as it was, inserted again under its key, and an added row is deleted.

## Mouse

| does | what |
|---|---|
| a click on a heading | sort by it: up, down, off |
| a click on a row | the cursor to that cell |
| the wheel | three rows |
| a heading dragged onto another | moves its column there; let go where it was, it sorts |

## Keeping its layout

Drag a heading onto another to move its column there. `on_layout` says the columns' order and the sort as they are after each change, as a `TableLayout` (`order`, `sort`, `descending`, all serde). Give it back with `.layout(l)` and the table shows as it was left, after a tab switch or a restart:

```rust
# use i3tui::components::{Column, DataTable, MemorySource, TableLayout};
# fn table(source: MemorySource, saved: TableLayout) -> DataTable {
DataTable::new([Column::new("Name"), Column::number("N")], source)
    .layout(saved)
    .on_layout(|layout| println!("{}", serde_json::to_string(&layout).unwrap_or_default()))
# }
```

## Events

| event | value | when |
|---|---|---|
| `on_select` | `String` (the key) | Enter on a row |
| `on_submit` | `(String, String)` (row key, column key) | Enter on a cell, or a click on one |
| `on_copy` | `String` (the text) | `y`, `Ctrl+C` or `Y` copied a cell, a row or what's selected |
| `on_event` | `&TableEvent` | a `pick`, a `copy` or a `mode`, below |
| `on_error` | `Option<String>` (why) | the source failed to give rows, once however many pages failed, and `None` once it gives them again |
| `on_layout` | `TableLayout` | a heading was dragged to another place, or the sort changed |

`on_event` and `events_to` give the events a [StreamTable](table.md#events) does, in the same shape:

```json
{"event":"pick","row":"ord-0000002","path":["city"],"cells":{"city":"Lisbon","total":2}}
{"event":"copy","values":{"text":"Lisbon"}}
{"event":"mode","state":"visual"}
{"event":"mode","state":"normal"}
{"event":"pick","row":"b","path":["city"],"cells":{"city":"Porto"},"values":{"chosen":["a","b"],"cells":[{"city":"Lisbon"},{"city":"Porto"}]}}
```

`cells` is the row without its key. A pick in visual mode calls `on_select` and `on_submit` too, with the cursor's row.

A page the source fails to give shows as empty rows, and why goes on the status line once. With `on_error`, the table leaves the reason to the app, so several tables over one service can share one alert.
