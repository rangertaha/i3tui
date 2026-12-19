# Large and streaming data

Any container can hold more than fits on screen: a million log lines, a table with ten million rows, a chat history that goes back years, or a feed that never stops. Only what you can see is rendered, and memory stays inside a budget you set.

## Scrolling, for every container

```rust
Element::from(rows).scroll(Scroll::Vertical)
```

| `Scroll` | does |
|---|---|
| `None` | the default: children get the rect they're given |
| `Vertical` | children one under another, scrolled up and down |
| `Horizontal` | children side by side, scrolled left and right |
| `Both` | children one under another, each as wide as it wants, scrolled both ways |

A scrolling container places its children one after another along the way it scrolls, each as big as it measures, so its own layout isn't used. A child that doesn't say its size gets one viewport.

It mounts only the children inside its viewport, plus a margin above and below (`.overscan(rows)`, 2 viewports by default). Children scrolled far out of view are unmounted, unless they hold `use_persisted` state, have focus, or hold the place focus is waiting to come back to. One unmounted that way keeps its `use_state`, `use_reducer`, `use_memo` and `use_ref` values for when it's back, for the last 4 windows' worth of rows; its effect cleanups run as it leaves, with that state still there to read, and its effects run again when it mounts. A row that goes from the data takes its state with it, and so does every row when rows are prepended. A row scrolled part way out shows the part that's in view. When focus moves to something scrolled out of view, by Tab, a click or a request, each scrolling container around it scrolls the least it takes to show it whole, or its top when it's taller than the viewport. Rows can change height before the frame is drawn, so it's shown again after each layout of that frame, unless you scroll that container by hand first. Tab and Shift+Tab reach every row in order, mounted or not: the next row is mounted and scrolled to when it's needed, and Tab wraps only past the real first or last row.

The keys come with it: arrows, PageUp and PageDown (a viewport less one row), Home, End, `g g` and `G`. They reach it when focus is on it or inside it and nothing below handled them first, and a held key moves as many rows as it repeated. The wheel scrolls the container under the pointer, focused or not, 3 rows a notch. A container already at its end lets the key or the wheel go on to the one around it.

The offset lives on the container and survives renders. It isn't saved in snapshots yet.

## Lists of any length

```rust
VirtualList::new(10_000_000, |i| Text::new(format!("row {i}")).into())
```

A `VirtualList` makes each row from its index when it's needed, keyed by that index, so ten million rows cost what a hundred do.

| option | default | does |
|---|---|---|
| `.estimate(rows)` | 1 | how tall a row is taken to be until it's drawn |
| `.start_at(Edge)` | `Edge::Top` | which end it opens at |
| `.follow(true)` | off | stays at the bottom as rows are added, until you scroll up |
| `.prepended(count)` | 0 | how many rows were ever added above the first |
| `.focusable_rows(f)` | none | which rows Tab can stop at |

Without `.follow`, a list you've scrolled to its end stays on the rows it shows as rows are added. One that starts at the bottom with no rows yet opens at its end once they come.

Tab looks for the next focusable row in a list by asking `.focusable_rows`, however far it is, and mounts only that row. Without it Tab has to mount rows to look, so one press looks at most 3 windows of a list and then goes on to what's after it. A list Tab looked through and didn't stop in goes back to where it was. Give it to a long list whose focusable rows are far apart.

## Data sources

For data that isn't a list of elements you already have, give the container a source and a row component. The container asks the source only for the rows it needs.

```rust
pub trait Source: Send + Sync + 'static {
    type Item: Clone + Send + 'static;

    /// How many items there are, as far as the source knows.
    fn len(&self) -> Len;
    /// Items in `range`. Can be slow: it runs off the UI thread.
    async fn fetch(&self, range: Range<u64>) -> Result<Vec<Self::Item>>;
    /// Changes: appends, inserts, updates, removals. Optional.
    fn changes(&self) -> Option<Changes<Self::Item>> { None }
}

pub enum Len { Known(u64), AtLeast(u64), Unknown }
```

```rust
List::from_source(log_file("/var/log/syslog"))
    .row(|line: &LogLine| Text::new(&line.text).into())
```

Rows that haven't arrived yet show a `Placeholder` row, and the scrollbar still has the right size when the length is known.

`Len::AtLeast` and `Len::Unknown` give you infinite scroll: reaching the end asks the source for more, and the scrollbar shows `?` for the total.

## Both directions

Infinite scroll works upward too, for history. A chat opens at the newest message and loads older ones as you scroll up, without the view jumping: the kernel keeps the row under your eyes still while rows are added above it.

```rust
List::from_source(history).start_at(Edge::Bottom)
```

With a `VirtualList`, say how many rows went on top with `.prepended(count)`. When the count grows by `n`, the first `n` rows are the new ones, the rows already mounted keep their state under their new index, and the offset moves down by the new rows' height. At the very top the new rows show, there's nothing above to keep still.

## Streams

A source with `changes()` streams. New items are applied once per frame, however many arrive.

| option | default | does |
|---|---|---|
| `.follow(true)` | on for logs | stays at the bottom as rows arrive, like `tail -f` |
| `.keep(n)` | unlimited | keeps the newest `n` items in a ring; older ones drop off |
| `.on_overflow(Policy)` | `Coalesce` | what to do when items arrive faster than frames: `Coalesce` (apply all at the next frame), `DropOldest`, `Sample(n)` (keep one in `n` of those past the buffer, in place of the oldest), `Block` (the producer waits) |
| `.buffer(n)` | `65_536` items | how many items may wait for the next frame before the overflow policy acts |

Scrolling up while following pauses following and shows a Badge with the count of new rows. `End` or `G` goes back to following.

The stream is read off the UI thread and applied once a frame, in one batch. A flood of items never delays a key press. When more than `.buffer(n)` items are waiting, the overflow policy acts: `Block` makes the producer wait, so a fast process slows to the speed you can show instead of filling memory.

Under the source is the kernel's `use_stream`. It gives a sender any thread can send items with, and on each render the items that came since, oldest first:

```rust
let (sender, items) = cx.use_stream::<Line>(Stream::new().buffer(4096).on_overflow(Policy::Block));
```

When the container goes, a producer waiting on it gets its item back. Send to a `Block` stream only from another thread: the thread that draws frames would wait for itself.

## Rows of different heights

Wrapped text and expanded rows have different heights. The kernel keeps a height index (a Fenwick tree of row heights), so going from a scroll position to a row and back is O(log n). Rows not measured yet use an estimate, corrected when they're drawn, and the view doesn't jump when an estimate is corrected. When rows go or move, each row keeps the height it measured, matched by its key.

## In-memory caches

Caching helps in three places, and each one is bounded:

| cache | holds | keyed by | why |
|---|---|---|---|
| page cache | rows fetched from a source, in pages of 256 | source, page | scrolling back doesn't fetch again |
| line cache | rows already laid out and styled: wrapped, highlighted, truncated | row id, row version, width, theme | wrapping and highlighting cost more than drawing |
| layout cache | each container's arrangement | area, props version, children versions | unchanged subtrees are skipped |

All of them share one memory budget:

```rust
App::builder().cache_budget(ByteSize::mib(256))
```

When the budget is full, the least recently seen entries go first, and entries of hidden containers go before visible ones. A source can say it's cheap to read again (`.cache(false)`) and skip the page cache. The data itself, beyond what's cached, stays in the source: a file, a database, a socket.

Caching isn't used for state. State lives in hooks and is never evicted.

## Searching and jumping

`/` in a list asks the source to search (`Source::find`, optional) and jumps to the match without loading what's between. `:1000000` or a scrollbar click jumps straight to a row.

## Instrumentation

Each scrolling container reports rows mounted, rows fetched, fetch time, cache hits and misses, evictions, and items dropped by the overflow policy. See [Instrumentation](instrumentation.md).
