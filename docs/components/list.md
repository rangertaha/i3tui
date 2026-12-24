# List

Live rows you watch, search, act on and move through, in little room. Each row shows one field, but carries all of them. They colour the row, open as its properties, and a search reads them. A List takes the same JSON lines as a [Table](table.md), so a feed written for a Table drives a List unchanged.

## Example

![List drawn in the i3tui theme](../img/components/list.svg)

```text
┌──────────────────────────────────────────────────────────────────────┐
│ News                                                               7 │
│ Port strike talks resume                                        new  │
│ Regulator opens probe into carmaker                                  │
│▌Chip maker lifts its guidance                                      ▲ │
│ Minister backs Santos port deal                                      │
│ Dockers walk out over night shifts                                   │
│ Cocoa slips as rain helps the crop                                   │
│ Streaming service adds 9m members                                    │
└──────────────────────────────────────────────────────────────────────┘
```

A news feed. Each row shows its headline. Its sentiment colours it, green up and red down, and a row whose sentiment just moved flashes with `▲` or `▼` at the right. A new article comes in at the top with a `new` tag, and the carmaker probe carries an alert. The List has the focus, so its header shows: the title, and the row count at the far right.

```rust
# use i3tui::components::{Feed, List};
# use i3tui::kernel::Element;
# fn news(source: std::process::ChildStdout, orders: std::process::ChildStdin) -> Element {
List::feed(Feed::json_lines(source))
    .title("News")
    .events_to(orders)
#     .into()
# }
```

The source writes a schema, a snapshot, then changes, one a line:

```json
{"schema": {"title": "News", "columns": [{"key": "headline", "display": true}, {"key": "source"}, {"key": "time", "type": "time"}, {"key": "sentiment", "type": "number", "trend": true, "sign": true}, {"key": "symbols"}, {"key": "author"}, {"key": "summary"}, {"key": "url", "actions": [{"key": "b", "name": "Open in the browser"}]}], "actions": [{"key": "c", "name": "Chart its symbols", "intent": "ViewChart"}]}}
{"rows": [{"key": "n4", "headline": "Regulator opens probe into carmaker", "source": "Reuters", "time": "2026-12-19T09:25:00Z", "sentiment": -0.88, "symbols": ["TSLA"], "author": {"name": "Dara Byrne", "desk": "Dublin"}, "summary": "The probe covers driver assist claims.", "url": "https://reuters.com/p/8840"}]}
{"alert": {"level": "error", "text": "Probe opened", "row": "n4"}}
{"upsert": [{"key": "n3", "sentiment": 0.91}]}
```

Drawn by the code, focused, then with a row's fields open:

![Drawn by the code](../img/shots/component-list.svg)

`make example NAME=list-news` runs it live. A thread writes the lines above, then a new article or a sentiment change every second or so, and a burst of 500 changes to one article every 15 s.

## Parts

- **Header**: a band of the heading shade inside the box, never a rule line. The title is at the left and the row count at the far right, or the matches while you search, as `3/7`. A filter shows after the title. It shows only while the List has the focus.
- **Rows**: one field each, on the pane's own ground. A row's tone colours its text. Only a highlight, an alert, a flash and the cursor give it a ground. The cursor's row is dark cyan with a `▌` at the left.
- **Levels**: `Enter` or a click opens the row's other fields in a panel that slides in from the right, over the rows.
- **Lines**: single and thin, blended into the ground so they sit back, with sharp, bright corners. Focused, they turn green. `Border::Auto` drops them when the List is alone in a container that draws its own.

At the very top, the header pushes the rows down one line, so the newest row stays in sight. Anywhere else it covers the top row, so nothing moves when the focus comes and goes. If the cursor would be under it, the List scrolls one row.

Without the focus the header goes, and only the rows show:

![list unfocused](../img/components/list-unfocused.svg)

<!-- svg: list-unfocused -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ Port strike talks resume                                        new  │
│ Regulator opens probe into carmaker                                  │
│▌Chip maker lifts its guidance                                      ▲ │
│ Minister backs Santos port deal                                      │
│ Dockers walk out over night shifts                                   │
│ Cocoa slips as rain helps the crop                                   │
│ Streaming service adds 9m members                                    │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

## The shown field

A List shows one field of each row. It's the one you give `.show("headline")`, else the schema's field marked `"display": true`, else the first field that isn't the key. `d` on a field, or the menu's View tab, shows another one in its place. An object or an array shows as its count, `{2}` or `[1]`.

## Colour

A List speaks the same colour code as a Table, from one place in the theme, so a rise, a fall or an alert looks the same in both ([The colour code](table.md#the-colour-code)). Only these give a row a ground:

- its `highlight` tone
- an alert on the row: `error` is white on red, `warn` amber, anything else blue
- a toggle's state, green on and red off, the way a Table's does ([Actions with a state](table.md#actions-with-a-state))
- a flash, for 0.8 s
- the cursor, dark cyan, which wins over a flash and takes the flash's text colour

The rest colour the text only:

- a field marked `trend`: when its number changes, the row flashes green going up or red going down, its text takes that colour, and `▲` or `▼` shows at the right
- a field marked `sign`: green above nought, red below

A row that arrives slides in, flashes, and shows a `new` tag at its right for 4 s. `.new_for(Duration)` changes how long, and `Duration::ZERO` turns it off. A snapshot marks nothing as new, only an upsert of a key the List hasn't seen does.

## Properties and levels

`Enter` or a click on a row opens its fields that aren't shown, as `name  value`. Opening it is a pick, so the pick event goes out first.

![list levels](../img/components/list-levels.svg)

<!-- svg: list-levels -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ News       7                                                         │
│ Port strike…   Regulator opens probe into carmaker                   │
│ Regulator op…  Probe opened                                          │
│ Chip maker l…  source     Reuters                                    │
│ Minister bac…  time       2026-12-19T09:25:00Z                       │
│ Dockers walk…  sentiment  -0.88                                      │
│ Cocoa slips…   symbols    [1]                                        │
│ Streaming se…  author     {2}                                        │
│                summary    The probe covers driver assist claims.     │
│                url        https://reuters.com/p/8840                 │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

- The level is live. A changed value flashes in its tone, and an alert on the row shows at the top.
- `j` and `k` move in it.
- An object or an array opens as the next level, with `Enter` or a click. The title is the path, `Regulator opens probe into carmaker › author`.
- `Esc` or `h` goes back a level and slides it out.
- A click on a row behind the open level opens that row. The levels after it close, so you can switch rows without backing out first.

A level is as wide as its longest `name  value` row, never less than half the List and never more than 90%. The level behind it keeps 12 cells, enough for a short name. The ones before that shrink to strips a cell wide, so you can see how deep you are. When even the strips don't fit, the oldest fold into one `…` strip.

![list nested](../img/components/list-nested.svg)

<!-- svg: list-nested -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│                                                                      │
│▍  Regulator opens …   Regulator opens probe into carmaker › author   │
│   Probe opened        name  Dara Byrne                               │
│▍  source              desk  Dublin                                   │
│▍  time                                                               │
│▍  sentiment                                                          │
│▍  symbols                                                            │
│▍  author                                                             │
│   summary                                                            │
│   url                                                                │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

Rows behind the open level show their colour only. They drop their values, `▲` and `▼`, the `new` tag and their numbers, and keep their alert, flash or trend as their colour. Only the open level shows arrows.

## Actions

Rows and fields both have actions, in the same small panel. An action's key or a click runs it, and `Esc` closes the panel.

- On a row, `a` or a right-click shows the row's actions, the schema's `actions`.
- In a level, `a` or a right-click shows the actions on the field under the cursor. `Enter` on a field that's a plain value does too, since there's nothing to open.

![list actions](../img/components/list-actions.svg)

<!-- svg: list-actions -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ News       7                                                         │
│ Port strike…   Regulator opens probe into carmaker › url             │
│ Regulator op…  Copy                                     y            │
│ Chip maker l…  Rows with this value                     f            │
│ Minister bac…  Sort by it                               s            │
│ Dockers walk…  Show it on the rows                      d            │
│ Cocoa slips…   Open in the browser                      b            │
│ Streaming se…                                                        │
│                summary    The probe covers driver assist claims.     │
│                url        https://reuters.com/p/8840                 │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

Every field has these:

| key | does |
|---|---|
| `y` | copies the value, an object or an array as JSON |
| `f` | shows only the rows whose field is this value, or for an object or an array, the rows that have the field |
| `s` | sorts by the field, or by its count; again for the other way |
| `d` | shows the field on the rows in place of the one shown |
| `e` | edits the value, when the schema marks the field `editable` |
| `o` | opens an object or an array, the same as `Enter` |

`Esc` clears a filter. An edit goes out as an event, and the row shows the new value once the source sends it back.

A field's own actions go in its schema entry, the way a Table's row actions do. They can show only for some values with `when`, flip a state with `toggle` or `cycle`, and ask with a form first ([Actions](table.md#actions)):

```json
{"key": "url", "actions": [{"key": "b", "name": "Open in the browser"}]}
```

What goes out is a `field_action` event with the row's key, the path to the field, its value, the action's key, and the form's values. A component can't reach the clipboard or the browser, so for `y` the event carries `values.text`, and the app copies it. The `list-news` example does both: it copies on `y` and opens the url on `b`.

## The menu

`m`, or a right-click on the header, opens the menu. `h`, `l` and the arrows change its tabs, `Tab` goes to the export's path on the Sources tab and back, and `Esc` closes it.

![list menu](../img/components/list-menu.svg)

<!-- svg: list-menu -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ News                                                               7 │
│                                                                 new  │
│   Sort  View  Sources          aker                                  │
│                                                                    ▲ │
│  Sorted by time, newest first                                        │
│  headline                      fts                                   │
│  source                        rop                                   │
│  time                          rs                                    │
│  sentiment                                                           │
│  symbols                                                             │
│  author                                                              │
│  summary                                                             │
│  url                                                                 │
│  Default order             on                                        │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

- **Sort**: the field the List is sorted by, and every field to sort by, hidden ones too.
- **View**: the field shown, row numbers, and how long the `new` tag shows.
- **Sources**: what feeds it, the lines read, the lines skipped and why. Then the exports as csv, json and jsonl. It also counts the schema's actions left out for a key the List keeps, `j` and `k` on a row, and a field's built in keys. `p` types the path, and `Enter` writes every row there, in sort order, with every field.

## Search

`/` starts a search. The rows narrow to those with the text in any field, shown or not, case aside. The header shows what you typed and the matches. `Enter` keeps the search, `n` and `N` go to the next and last match, and `Esc` clears it.

![list search](../img/components/list-search.svg)

<!-- svg: list-search -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ / reuters                                                        3/7 │
│▌Port strike talks resume                                        new  │
│ Regulator opens probe into carmaker                                  │
│ Minister backs Santos port deal                                      │
│                                                                      │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
Fuzzy search, with the letters it matched in orange, isn't built yet. A search finds the text as typed for now.
:::

## Sorting

With no sort set, a List sorts by time if the rows have one, newest on top. The time is the schema's field typed `time`, else a field named `time`, `timestamp` or `ts`. New rows come in at the top. While you're at the very top the view follows them in, so the newest stays in sight. Scrolled away, the rows in view stay put. If the rows have no time, they keep the order they came in.

`.sort_by("sentiment", Dir::Desc)` sorts by any field, shown or not. `s` steps through the fields, each one down, then up, then the next. The sort is kept up as rows change.

```rust
# use std::time::Duration;
# use i3tui::components::{Dir, Feed, List, Numbers};
# fn news(feed: Feed) -> List {
List::feed(feed)
    .show("headline")
    .sort_by("sentiment", Dir::Desc)
    .numbers(Numbers::On)
    .new_for(Duration::from_secs(10))
# }
```

## Row numbers

`.numbers(Numbers::On)` puts each row's place, as you see it now, in a dim column at the left. `Numbers::Relative` counts from the cursor instead, as vim's `relativenumber` does, with the cursor's row showing its own place. They're off by default, and the menu's View tab turns them on and off.

![list numbers](../img/components/list-numbers.svg)

<!-- svg: list-numbers -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ News                                                               7 │
│ 1 Port strike talks resume                                      new  │
│ 2 Regulator opens probe into carmaker                                │
│▌3 Chip maker lifts its guidance                                    ▲ │
│ 4 Minister backs Santos port deal                                    │
│ 5 Dockers walk out over night shifts                                 │
│ 6 Cocoa slips as rain helps the crop                                 │
│ 7 Streaming service adds 9m members                                  │
└──────────────────────────────────────────────────────────────────────┘
```

A count before a motion uses them: `5j` goes five rows down and `12G` goes to row 12. Numbers are places, not ids, so a row's number changes as rows come in and the sort moves it. Levels take the same setting.

:::{admonition} Not built yet
:class: planned
`:12`, going to a row from the command line, and the config line `list_numbers on|relative|off`, which sets the default for every List, aren't built yet.
:::

## Streaming in and out

### In

A List reads a [Feed](#options): rows from code, JSON lines from any reader, or a stream of changes.

```rust
# use i3tui::components::{Feed, List};
# use serde_json::json;
# fn feeds(child: std::process::ChildStdout) -> (List, List) {
let rows = List::feed(Feed::rows([
    json!({"key": "n1", "headline": "Minister backs Santos port deal", "source": "Reuters"}),
    json!({"key": "n2", "headline": "Port strike talks resume", "source": "AP"}),
]));
let lines = List::feed(Feed::json_lines(child));
# (rows, lines)
# }
```

Rows from code with no schema take their fields as its columns, in the order first seen, so these show their headlines. `.schema(json!({...}))` gives one instead, with types, `trend` and actions.

Make a `Feed` once and keep it, in state or a struct, and pass clones of it. Clones share one read, but a `Feed` built again inside a render is a new one, and the read starts over.

`Feed::stream` takes any `Stream<Item = serde_json::Value>`. The changes are a Table's: `schema`, `rows`, `upsert`, `remove`, `alert`, `status` and `clear` ([In](table.md#in)). However fast they come, the screen keeps up:

- Changes are applied once a frame, in one batch, and several upserts of one key in a frame become the last one.
- Only the rows on screen are drawn, and the sort is kept up as rows change.
- The cursor stays on its row by key, wherever the row moves.
- A line that doesn't read is skipped and counted in the menu's Sources tab, and the lines after it still count.

To push changes from your own code, on any thread, `feed_channel()` gives a sender and the stream to feed: `send.send(json!({"upsert": [...]}))` never blocks, what's sent before a frame is in it, and the stream ends when the last sender is dropped. For a StreamTable with `.on_overflow(Policy::Block)` a thread reads it instead, a moment later.

```rust
# use i3tui::components::{Feed, List, feed_channel};
# use serde_json::json;
let (send, changes) = feed_channel();
let list = List::feed(Feed::stream(changes));
std::thread::spawn(move || send.send(json!({"rows": [{"key": "1", "title": "hello"}]})));
```

### Out

`.events_to(writer)` writes every event as a JSON line, the same as a Table's. `.on_event(f)` gets every event in the program, and the other [callbacks](#events) get the ones they're for. The menu exports every row, in sort order.

| event | carries | when |
|---|---|---|
| `pick` | `row`, `context` | `Enter` or a click on a row |
| `action` | `row`, `action`, `values`, `context` | a row's action ran |
| `field_action` | `row`, `path`, `value`, `action`, `values` | a field's action ran |
| `toggled` | `row`, `path`, `action`, `state` | a toggle or a cycle flipped |
| `sort` | `path`, `state` | the sort changed, `asc` or `desc`, or none for the default |

```json
{"event":"pick","row":"n4"}
{"event":"field_action","row":"n4","path":["url"],"value":"https://reuters.com/p/8840","action":"b","values":{}}
```

A row's `context`, an FDC3 context, goes out with its pick. On an FDC3 channel it goes out on the channel too, and a context on the channel moves the cursor to the row about the same thing: one type and a shared id, like a `ticker` ([FDC3](../fdc3/components.md)). That move isn't sent back, so two Lists on one channel never loop. An action that names an `intent` raises it with the row's context.

```rust
# use i3tui::components::{Feed, List};
# use i3tui::fdc3::Channel;
# fn news(feed: Feed) -> List {
List::feed(feed).show("headline").channel(Channel::Red)
# }
```

:::{admonition} Not built yet
:class: planned
None of these are built yet:

- `list.changes()`, the List's changes as they're applied, after a snapshot, so one List can feed another
- a `key` event for a key the List doesn't use
- `.buffer(n)` and an overflow policy for a feed that comes faster than it's read
- typed rows, `List::rows(&quotes)`, and the `Field` builder in place of a schema
- `.expose(name)`, for programs outside the app to feed it through the control socket, as a Table's `.expose` does
- `:`, the command line with the List's commands first

```rust,compile_fail
# use i3tui::components::{Feed, Field, List};
# fn planned(feed: Feed) {
let news = List::feed(feed).buffer(1000).expose("news");
let quotes = List::rows(&[Field::new("last").number().trend(true)]);
let copy = List::feed(Feed::stream(news.changes()));
# }
```
:::

## Built in code

`List::new` takes rows built in code. Each `ListItem` is a row whose shown field is its text, and a badge and a variant are fields it carries.

```rust
# use i3tui::components::{List, ListItem};
# use i3tui::kernel::{Cx, Element};
# #[derive(Clone, PartialEq)]
# struct Channel { id: u64, name: String, unread: u64 }
# fn open(_: &str) {}
# fn channels_list(cx: &mut Cx, _: &()) -> Element {
# let channels = cx.use_state(Vec::<Channel>::new);
# let sel = cx.use_state(String::new);
List::new(channels.get().iter().map(|c| {
    ListItem::new(&c.name).badge(c.unread).key(c.id)
}))
.title("Channels")
.on_select(move |key| sel.set(key.to_owned()))
.on_pick(move |key| open(key))
#     .into()
# }
```

A variant colours the row's text, and its badge takes the same colour and a letter: `S` success, `E` danger, `W` warning, `I` info. Primary and Secondary badges, and a row with no variant, show just the number. A badge of 0 shows nothing.

![list variants](../img/components/list-variants.svg)

<!-- svg: list-variants -->
```text
┌────────────────────────────────────────┐
│ Channels                             6 │
│▌general                            12  │
│ random                              3  │
│ deploy passed                     S:2  │
│ build failed                      E:3  │
│ disk nearly full                  W:1  │
│ new release                       I:4  │
└────────────────────────────────────────┘
```

`.multi(true)` puts a checkbox before every row. `Space` ticks the row under the cursor, and a shaded bar at the bottom counts what's chosen.

![list multi](../img/components/list-multi.svg)

<!-- svg: list-multi -->
```text
┌────────────────────────────────────────┐
│ Channels                             6 │
│ [x] general                        12  │
│ [ ] random                          3  │
│▌[x] deploy passed                 S:2  │
│ [ ] build failed                  E:3  │
│ [ ] disk nearly full              W:1  │
│ [ ] new release                   I:4  │
│ 2 chosen                               │
└────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `List::feed(feed)` | `Feed` |  | rows from a feed |
| `.source(name)` | `impl Into<String>` | none | rows from a [source](../customize/connector.md), its events sent back down it, with a badge |
| `.id(id)` | `impl Into<String>` | none | its config section, where `source = "…"` feeds it when the code gives no rows |
| `List::new(items)` | `impl IntoIterator<Item = ListItem>` |  | rows built in code |
| `.title(t)` | `impl Into<String>` | the schema's | the header's title |
| `.show(field)` | `&str` | `display`, else the first field | the field each row shows |
| `.sort_by(field, dir)` | `&str`, `Dir` | by time, newest first | the sort |
| `.numbers(n)` | `Numbers` | `Off` | row numbers: `Off`, `On` or `Relative` |
| `.new_for(d)` | `Duration` | 4 s | how long a new row's tag shows |
| `.selected(i)` | `usize` | `0` | the place the cursor starts on, once there are rows |
| `.unlit(on)` | `bool` | `false` | lights no row: the cursor keeps its place but isn't shown, as a command line's completions before one is moved onto |
| `.from_bottom(on)` | `bool` | `false` | its rows run up from the bottom, the first on the last line, as a finder lists its matches over its prompt: Up and `k` go to the next row, Down and `j` to the one before, and the heading band stays on top |
| `.multi(b)` | `bool` | `false` | rows can be chosen with `Space` |
| `.keep_last(n)` | `usize` | every row | only the newest `n`, for a feed that runs on: the oldest go together once a sixteenth more have come |
| `.flush(b)` | `bool` | `false` | the same as `.border(Border::None)` |
| `.border(b)` | `Border` | `Auto` | its lines, as a Card's; `Auto` drops them inside a bordered Card |
| `.schema(s)` | `serde_json::Value` | the feed's | the schema, in Table's format, for rows from code |
| `.events_to(w)` | `impl Write + Send` | none | every event as a JSON line |
| `.on_event(f)` | `impl Fn(&ListEvent)` | none | every event, in the program |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel picks go out and contexts come in on |
| `ListItem::variant(v)` | `Variant` | none | the row's colour, and its badge's letter |
| `ListItem::badge(n)` | `u64` | none | a count at the right |
| `ListItem::key(k)` | `impl Into<Key>` | index | keeps its state across reorders |
| `ListItem::marked(places)` | `impl IntoIterator<Item = usize>` | none | the characters at these places (from 0) bold in the accent: the letters a search matched |
| `ListItem::detail(text)` | `impl Into<String>` | none | a word or two at the right, muted: where the row is from, what kind it is. Half the row at most, cut short past that |
| `ListItem::chip(word, variant)` | `impl Into<String>`, `Variant` | none | a word before the text on the variant's colour: a state, `running` or `failed`. Every chip in the list is as wide as the widest, so the texts line up |
| `Feed::rows(rows)` | `impl IntoIterator<Item = Value>` |  | rows from code, as a snapshot; with no schema, their fields are its columns |
| `Feed::json_lines(r)` | `impl Read + Send` |  | one change a line |
| `Feed::stream(s)` | `impl Stream<Item = Value> + Send` |  | changes from any stream |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

Only the rows in view are drawn, so 100,000 rows scroll as fast as 100. When there are more rows than fit, a scrollbar shows just inside the right border. Long text is cut with `…`.

Below `Sm`, 60 cells, the open level covers everything but the strips, since there's no room to read what's behind:

![list xs](../img/components/list-xs.svg)

<!-- svg: list-xs -->
```text
┌──────────────────────────────────┐
│                                  │
│▍  Regulator opens probe into ca… │
│   Probe opened                   │
│▍  source     Reuters             │
│▍  time       2026-12-19T09:25:0… │
│▍  sentiment  -0.88               │
│▍  symbols    [1]                 │
│▍  author     {2}                 │
│   summary    The probe covers d… │
│   url        https://reuters.co… │
│                                  │
└──────────────────────────────────┘
```

## With other components

Inside a Card the List drops its own lines, and the card's title names it:

![list with card xs](../img/components/list-with-card-xs.svg)

<!-- svg: list-with-card-xs -->
```text
┌─ News ───────────────────────────┐
│▌Port strike talks resume    new  │
│ Regulator opens probe into car…  │
│ Chip maker lifts its guidance  ▲ │
│ Minister backs Santos port deal  │
│ Dockers walk out over night sh…  │
│ Cocoa slips as rain helps the…   │
│ Streaming service adds 9m memb…  │
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `G`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp`, `Ctrl+f`, `Ctrl+b` | a page down, up |
| a count, then a motion | `5j` five rows down, `12G` or `12 g g` row 12 |
| `Enter` | pick the row and open its fields |
| `a` | the row's actions |
| `s` | sort by the next field |
| `m` | the menu |
| `/`, `n`, `N` | search, the next match, the last |
| `Esc` | clear the search, then the filter |
| `Space` | choose the row, when multi |
| `z z`, `z t`, `z b` | scroll the cursor's row to the middle, the top, the bottom |
| `H`, `M`, `L` | the top, the middle, the bottom row in view |
| `v` | choose the rows from here as you move; `y` copies them, `Esc` lets them go |
| `y y` | copy the row's text |

In a level:

| keys | does |
|---|---|
| `j`, `k`, arrows | move |
| `Home` | the first field |
| `G`, `End` | the last field |
| `PageDown`, `PageUp` | a page down, up |
| `Enter` | open an object or an array, or a value's actions |
| `a` | the field's actions |
| `Esc`, `h` | back a level |

The cursor is held by its row's key, so it stays on its row as rows come, go or are sorted. If its row goes, the cursor stays at its place, on the row now there.

<!-- actions: List -->
`List`'s actions, remapped in `[keys.list]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `j`, `Down` | the row below |
| `prev` | `k`, `Up` | the row above |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the first row |
| `last` | `End`, `G` | the last row |
| `top` | `H` | the top row in view |
| `middle` | `M` | the middle row in view |
| `bottom` | `L` | the bottom row in view |
| `centre` | `z z` | scroll the row to the middle |
| `to-top` | `z t` | scroll the row to the top |
| `to-bottom` | `z b` | scroll the row to the bottom |
| `visual` | `v` | choose the rows from here as you move |
| `yank` | `y` | in visual mode, copy the rows chosen |
| `copy-row` | `y y` | copy the row |
| `count` | `1-9` | a count before a move |
| `search` | `/` | search |
| `next-match` | `n` | the next match, searching |
| `prev-match` | `N` | the match before, searching |
| `clear` | `Esc` | clear the search or the filter |
| `sort` | `s` | the next sort |
| `pick` | `Enter` | pick the row, or open its level |
| `back` | `h`, `Esc` | back out of an open level |
| `choose` | `Space` | tick the row, when several can be |
| `actions` | `a` | the row's actions |
| `menu` | `m` | the menu |
<!-- /actions -->

## Mouse

- A click on a row moves the cursor there, picks it and opens its fields. A double click does nothing more.
- A click on a field in a level moves there, and opens it if it's an object or an array. A click on a row behind the open level opens that row.
- A right-click on a row shows its actions, on a field its actions, and on the header the menu.
- The wheel moves three rows a notch, in the List or in the level under the pointer.

## Events

| callback | gets | when |
|---|---|---|
| `on_event` | `&ListEvent` | any event in [Out](#out), the same ones `.events_to` writes |
| `on_select` | `&str` | the cursor moved to a row, its key |
| `on_pick` | `&str` | `Enter` or a click picked a row, its key |
| `on_choose` | `Vec<String>` | a check changed, when multi; every chosen row's key in order |

A pick goes to `on_pick` and `on_event`, and to `.events_to`, as [Out](#out) shows.

## Accessibility

No meaning rests on colour alone. A trend has its `▲` or `▼`, a sign its `-`, a new row its `new` tag, an alert its row's words, a toggle `on` or `off`, and the cursor its `▌`. With `NO_COLOR` the header and the chosen bar are reversed. With `I3TUI_REDUCED_MOTION=1` levels and new rows appear without sliding.

## Made from

ctm-widgets' `list`, and the rows behind a Table, from `i3tui-rows`, which a Table will share.
