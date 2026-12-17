# Large and streaming data

Any container can hold more than fits on screen: a million log lines, a table with ten million rows, a chat history that goes back years, or a feed that never stops. Only what you can see is rendered, and memory stays inside a budget you set.

## Scrolling, for every container

```rust
Container::new().scroll(Scroll::Vertical).children(rows)
```

| `Scroll` | does |
|---|---|
| `None` | the default: children get the rect they're given |
| `Vertical`, `Horizontal`, `Both` | content can be larger than the rect; the container keeps an offset |

A scrolling container mounts only the children inside its viewport, plus a margin above and below (`.overscan(rows)`, 2 screens by default). Children scrolled far out of view are unmounted, unless they hold `use_persisted` state or have focus. Scroll position, the scrollbar and the keys (arrows, PageUp, PageDown, Home, End, `g g`, `G`, wheel) come with it.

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

## Streams

A source with `changes()` streams. New items are applied once per frame, however many arrive.

| option | default | does |
|---|---|---|
| `.follow(true)` | on for logs | stays at the bottom as rows arrive, like `tail -f` |
| `.keep(n)` | unlimited | keeps the newest `n` items in a ring; older ones drop off |
| `.on_overflow(Policy)` | `Coalesce` | what to do when items arrive faster than frames: `Coalesce` (apply all at the next frame), `DropOldest`, `Sample(n)` |

Scrolling up while following pauses following and shows a Badge with the count of new rows. `End` or `G` goes back to following.

The stream is read off the UI thread. A flood of items never delays a key press.

## Rows of different heights

Wrapped text and expanded rows have different heights. The kernel keeps a height index (a Fenwick tree of row heights), so going from a scroll position to a row and back is O(log n). Rows not measured yet use an estimate, corrected when they're drawn, and the view doesn't jump when an estimate is corrected.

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
