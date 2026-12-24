# Kanban

A board of columns with cards in them. A card is a piece of work, a ticket or a task, and it moves from column to column as it gets done: TODO, DOING, DONE, or whatever steps you work through.

## Example

![Kanban drawn in the i3tui theme](../img/components/kanban.svg)

```text
┌─ sprint 14 ──────────────────────────────────────────────────────────┐
│  TODO  3                DOING  2/2   AT LIMIT  DONE  4               │
│ ┌────────────────────┐ ┌────────────────────┐ ┌────────────────────┐ │
│ │▌Fix login loop     │ │ Search history     │ │ Update readme      │ │
│ │  bug   auth        │ │  feature           │ │  docs              │ │
│ │ ana            1/3 │ │ mei            2/4 │ │ mei            2/2 │ │
│ └────────────────────┘ └────────────────────┘ └────────────────────┘ │
│ ┌────────────────────┐ ┌────────────────────┐ ┌────────────────────┐ │
│ │ Export to CSV      │ │ Retry on timeout   │ │ Bump deps          │ │
│ │  feature           │ │  bug   api         │ │  chore             │ │
│ │ raj            0/5 │ │ raj            3/3 │ │ ana            1/1 │ │
│ └────────────────────┘ └────────────────────┘ └────────────────────┘ │
│  +1 more                                       +2 more               │
│ T-14  Fix login loop  TODO  1 of 3                      hjkl ⏎ c / : │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::kanban::{Card, CardMoved, Column, Kanban};
# use i3tui::kernel::{Cx, Element, Handled};
# fn sprint(cx: &mut Cx, tickets: Vec<Card>) -> Element {
# let moved = cx.use_state(|| None::<(String, String)>);
Element::from(
    Kanban::new()
        .title("sprint 14")
        .column(Column::new("todo", "TODO"))
        .column(Column::new("doing", "DOING").limit(2))
        .column(Column::new("done", "DONE"))
        .cards(tickets),                              // impl IntoIterator<Item = Card>
)
.on::<CardMoved>(move |m| { moved.set(Some((m.card.clone(), m.to.clone()))); Handled::No })
# }
```

```rust
# use i3tui::components::kanban::{Card, Label};
# use i3tui::theme::Variant;
# fn ticket() -> Card {
Card::new("T-14", "Fix login loop")
    .column("todo")
    .label(Label::new("bug").variant(Variant::Danger))
    .label("auth")
    .who("ana")
    .done(1, 3)
# }
```

The board's `Card` and `Column` live in `i3tui::components::kanban`, beside the Card container and a StreamTable's Column. Drawn by the code, focused, `DOING` at its limit:

![Drawn by the code](../img/shots/component-kanban.svg)

## Parts

- **Column headers**: each column's name and its count on a shaded band. The focused column's name is a Tron cyan chip. A column with a limit shows `2/2`, and says `AT LIMIT` or `OVER LIMIT` in words when it is.
- **Cards**: a thin box each, in a stack under its header. The card you're on has the cyan selection glow, thin lines and its title bold, and `▌` in front of its title, so it shows with no colour.
- **Title**: the card's first row, bold. Cut with `…` when it's longer than the card.
- **Labels**: a word or two on single-colour blocks, ` bug ` ` auth `. The colour comes from the label's variant, and the word is the label, so nothing rests on the colour.
- **Who and count**: the person at the left of the last row, `nobody` when there isn't one, and a count at the right, `1/3`, the subtasks done of the subtasks there are. Cards can show a count of their own with `.count(s)`.
- **More**: when a column has more cards than fit, `+1 more` under the last one. Scroll the column to reach them.
- **The bar** at the bottom, shaded: the card you're on with its key, its column and its place, and at the right the keys, from `Md` up.
- **No border**: with `.border(Border::None)` the board's name goes to its parent's top line or its bar, and focus shows by the glow on the card you're on, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

## Dragging

Moving cards is what a board is for, so moving them is on by default. Turn it off for a board people only read:

```rust
# use i3tui::components::kanban::Kanban;
# fn read_only() -> Kanban {
Kanban::new().draggable(false)
# }
```

`$mod+Shift+h` and `$mod+Shift+l` move the focused card to the column on the left or right, at the same place down the column, and `$mod+Shift+j` and `$mod+Shift+k` move it down and up inside its column.

A move shows at once, and goes to your app as `CardMoved`. Your app keeps the new order in its state. It refuses a move by giving the card back in its old column, and the card goes back.

:::{admonition} Not built yet
:class: planned
Dragging cards with the mouse isn't built yet, nor `Esc` to put a dragged card back, scrolling at the board's edge, or the kernel's `Dragged` event.
:::

Grab a card with the left mouse button and drag it. A thin Tron cyan line shows where it'll land, the others make room, and the card follows the pointer as a small Tron panel, like anything that's carried. The place it left shows `moving`, so you can see where it came from.

![kanban drag](../img/components/kanban-drag.svg)

<!-- svg: kanban-drag -->
```text
┌─ sprint 14 ──────────────────────────────────────────────────────────┐
│  TODO  3                DOING  1/2             DONE  4               │
│        moving          ┌────────────────────┐ ┌────────────────────┐ │
│                        │ Search history     │ │ Update readme      │ │
│                        │  feature           │ │  docs              │ │
│                        │ mei            2/4 │ │ mei            2/2 │ │
│                        └────────────────────┘ └────────────────────┘ │
│ ┌────────────────────┐ ━━━━━━━━━━━━━━━━━━━━━━ ┌────────────────────┐ │
│ │ Export to CSV      │                        │ Bump deps          │ │
│ │  feature           │    Fix login loop      │  chore             │ │
│ │ raj            0/5 │     bug   auth         │ ana            1/1 │ │
│ └────────────────────┘    ana         1/3     └────────────────────┘ │
│                                                +2 more               │
│ moving Fix login loop  TODO to DOING, place 2       Esc puts it back │
└──────────────────────────────────────────────────────────────────────┘
```

## Column limits

A column can have a limit, the most cards you want in it at once.

![kanban limit](../img/components/kanban-limit.svg)

<!-- svg: kanban-limit -->
```text
┌─ sprint 14 ──────────────────────────────────────────────────────────┐
│  ▸3    TODO  3                DOING  4/3 OVER LIMIT  ▸1    ▸4        │
│       ┌────────────────────┐ ┌────────────────────┐                  │
│   B   │ Fix login loop     │ │ Search history     │   R     D        │
│   A   │  bug   auth        │ │  feature           │   E     O        │
│   C   │ ana            1/3 │ │ mei            2/4 │   V     N        │
│   K   └────────────────────┘ └────────────────────┘   I     E        │
│   L   ┌────────────────────┐ ┌────────────────────┐   E              │
│   O   │ Export to CSV      │ │ Retry on timeout   │   W              │
│   G   │  feature           │ │  bug   api         │                  │
│       │ raj            0/5 │ │ raj            3/3 │                  │
│       └────────────────────┘ └────────────────────┘                  │
│        +1 more                +2 more                                │
│ DOING  4/3  OVER LIMIT                                  hjkl ⏎ c / : │
└──────────────────────────────────────────────────────────────────────┘
```

A column at its limit says `AT LIMIT` in words on its header, in warning colour. One over it says `OVER LIMIT` in danger colour, and the bar says it too, `DOING  4/3  OVER LIMIT`. By default a card can still be dropped on a full column, and the board just says so. `.limits(LimitMode::Block)` refuses instead: the card slides back and `ActionDenied` carries `DOING is at its limit`. A limit comes from the code, `Column::new(..).limit(n)`, or from a source's schema, `"limit": 2`.

:::{admonition} Not built yet
:class: planned
A limit from the config, or set at runtime with `:kanban limit doing 3`, isn't built yet.
:::


## Collapsing

`c` collapses the focused column to a narrow strip with its count and its name down the side, `▸3 BACKLOG`, and expands it again. So does a click on its header; where the columns are tabs, a click shows the tab's column. Collapsed columns keep their counts, and a collapsed column over its limit has a `!` by its count.

:::{admonition} Not built yet
:class: planned
Dropping a card on a strip, and remembering which columns were collapsed for next time, aren't built yet.
:::


## A card opens

`Enter`, or a double click, opens the card in a detail panel on the right: its title, column and place, who, the due date, its labels, its description, its subtasks with `done` and `open`, and its comments.

![kanban detail](../img/components/kanban-detail.svg)

<!-- svg: kanban-detail -->
```text
┌─ sprint 14 ──────────────────────────────────────────────────────────┐
│  TODO  3                 FIX LOGIN LOOP                    T-14      │
│ ┌────────────────────┐   TODO  place 1 of 3      ana  due 20 Dec     │
│ │▌Fix login loop     │    bug   auth                                 │
│ │  bug   auth        │                                               │
│ │ ana            1/3 │   After you log in the app sends you back to  │
│ └────────────────────┘   /login. It only happens on the second try.  │
│ ┌────────────────────┐                                               │
│ │ Export to CSV      │   SUBTASKS  1/3                               │
│ │  feature           │     done   Reproduce it                       │
│ │ raj            0/5 │     open   Find the redirect                  │
│ └────────────────────┘     open   Add a test                         │
│  +1 more                 Esc close   [ ] card   e edit   2 comments  │
│ T-14  Fix login loop  TODO  1 of 3                                   │
└──────────────────────────────────────────────────────────────────────┘
```

The panel sits over the board's right side, and the board behind it is dimmed. `[` and `]` go to the previous and next card without closing it, and `Esc` closes it and gives the focus back to the card. A card's panel shows what `Card::description` and `Card::subtask` give it.

:::{admonition} Not built yet
:class: planned
Comments, dragging the panel by its title, `e` to edit, and `.detail(|card| ...)` for a body of your own aren't built yet.
:::


## Finding

`/` searches the cards' titles. Cards that don't match are hidden, and columns keep their counts, `2 of 3`. `n` and `N` go to the next and last match, and `Esc` clears the search and shows every card again.

:::{admonition} Not built yet
:class: planned
The matched letters in orange, and the `:` command line with `kanban filter @ana`, `kanban limit doing 3`, `kanban collapse done` and `kanban move T-14 doing`, aren't built yet.
:::


## Context

Picking a card, with `Enter` or a click, sends its context out on the board's FDC3 channel, so a table, a chart or another app on the same channel can show the thing the card is about ([FDC3](../fdc3/index.md)). A card carries the context you give it: a ticket, an instrument, a contact.

```rust
# use i3tui::components::kanban::Card;
# use serde_json::json;
# fn ticket() -> Card {
Card::new("T-14", "Fix login loop")
    .context(json!({"type": "acme.ticket", "id": {"key": "T-14"}}))
# }
```

A card with no context sends nothing. `.broadcast(Broadcast::OnSelect)` sends it as the cursor moves too, at most once a frame. It works the other way as well: a context arriving on the channel that matches a card moves the cursor to it, opening its column first if it was collapsed.

## Streaming in and out

A board can be fed by programs, the way a [table](table.md#streaming-in-and-out) is. Cards come in from a feed, an async stream, or JSON lines from a reader.

```rust
# use i3tui::components::kanban::Kanban;
# fn fed(stdout: std::process::ChildStdout) -> Kanban {
Kanban::new().json_lines(stdout)     // a process, a socket, stdin; or .feed(f), .stream(s)
# }
```

A source writes a card by its key. Only the fields it sends change:

```json
{"schema": {"columns": [{"key": "todo", "name": "TODO"}, {"key": "doing", "name": "DOING", "limit": 2}]}}
{"upsert": [{"key": "T-14", "column": "todo", "title": "Fix login loop", "labels": ["bug", "auth"], "who": "ana", "done": 1, "total": 3}]}
{"remove": ["T-9"]}
```

A card that moves goes to its new column at once. When the source sends the card back in its old column, it goes back: a source that refuses a move only has to say where the card is. Changes are applied once a frame, in one batch.

:::{admonition} Not built yet
:class: planned
What the person does going back out, `.events_to(w)` and `.expose(name)`, isn't built yet.
:::

A script outside the app uses `i3tui stream --send sprint feed` and `i3tui stream sprint events`, and in [Rune](../rune/index.md), `board.upsert(#{ key: "T-14", column: "doing" })` and `board.on("CardMoved", |e| ...)`.

```rust,compile_fail
Kanban::new().events_to(tracker_stdin)                      // what you do, as JSON lines
Kanban::new().expose("sprint")                              // for scripts outside the app
```

What the person does comes out the same way, one line each:

```json
{"event": "moved", "card": "T-14", "from": "todo", "to": "doing", "index": 1}
{"event": "opened", "card": "T-14"}
{"event": "collapsed", "column": "backlog", "state": true}
```


## Tasks

`Kanban::tasks(tasks)` shows background work as a board: a card a task, in Running, Done, Failed or Cancelled. Each card has the task's progress, `26/40` or `318 done` with no total, and how it stands in words, why when it failed. The board follows the list as work reports in from its own threads, and it waits on the list, never polls it. `x` asks the task under the cursor to stop, and `Shift+x` takes the finished ones off. Cards don't move by hand.

```rust
# use std::time::Instant;
# use i3tui::components::kanban::{Kanban, Tasks};
# fn board(tasks: &Tasks) -> Kanban {
let export = tasks.start("Export to CSV", Some(40), Instant::now());
std::thread::spawn(move || {
    for done in 1..=40 {
        if export.cancelled() {
            return export.stopped();
        }
        export.set(done, Instant::now());
    }
    export.done();
});
Kanban::tasks(tasks.clone())
# }
```

![Drawn by the code](../img/shots/component-kanban-tasks.svg)

`Tasks`, `TaskHandle` and `TaskState` live in `i3tui::components::kanban`. The model is in `i3tui-rows`.

## Variants

It takes no variant. A card's labels take variants, `Variant::Danger` for `bug`, and each is also its word. A column's limit words take `Warning` and `Danger`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Kanban::new()` | |  | an empty board |
| `Kanban::tasks(t)` | `Tasks` |  | background work as cards, by how it stands |
| `.title(s)` | `impl Into<String>` | none | on the border |
| `.column(c)` | `Column` | none | add a column, left to right |
| `Column::new(key, name)` | `&str`, `&str` |  | a column |
| `Column::new(..).limit(n)` | `usize` | none | the most cards it should hold |
| `Column::collapsed(b)` | `bool` | `false` | starts as a strip |
| `.cards(c)` | `impl IntoIterator<Item = Card>` | none | the cards, each in its `.column(key)` |
| `Card::new(key, title)` | `&str`, `&str` |  | a card |
| `Card::label(l)` | `impl Into<Label>` | none | a label block; `Label::new(s).variant(v)` for a colour |
| `Card::who(s)` | `&str` | `nobody` | the person |
| `Card::done(a, b)` | `usize`, `usize` | none | the count, `a/b` |
| `Card::count(s)` | `impl Into<String>` | none | a count of its own at the right |
| `Card::due(s)` | `impl Into<String>` | none | when it's due, on a fourth row at `Lg` |
| `Card::description(s)` | `impl Into<String>` | none | what it's about, in its panel |
| `Card::subtask(s, done)` | `impl Into<String>`, `bool` | none | a subtask, `done` or `open`, in its panel |
| `Card::context(c)` | `Value` | none | what goes out on the channel when it's picked |
| `.draggable(b)` | `bool` | `true` | cards move by `$mod+Shift+hjkl`; off for a board that's only read |
| `.limits(m)` | `LimitMode` | `Warn` | `LimitMode::Warn` lets a card in and says so, `LimitMode::Block` refuses it |
| `.feed(f)` / `.json_lines(r)` / `.stream(s)` | `Feed` / `impl Read` / `impl Stream` | none | cards from a source |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel cards go out and come in on |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the context on pick, on every select, or never |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
`.detail(f)`, `.events_to(w)` and `.expose(name)` aren't built yet.
:::


## Responsive

A column is at least 22 cells wide. The board shows as many as fit and scrolls sideways for the rest: `h` and `l` move between columns and scroll when they reach an edge.

`Xs`, 36 columns: one column at a time. The column names are tabs along the top, and `h` and `l` switch. A column over its limit says `OVER` on its tab. Cards use the full width.

![kanban xs](../img/components/kanban-xs.svg)

<!-- svg: kanban-xs -->
```text
┌─ sprint 14 ──────────────────────┐
│ TODO 3  DOING 2/2  DONE 4        │
│ ┌──────────────────────────────┐ │
│ │▌Fix login loop               │ │
│ │  bug   auth                  │ │
│ │ ana                      1/3 │ │
│ └──────────────────────────────┘ │
│ ┌──────────────────────────────┐ │
│ │ Export to CSV                │ │
│ │  feature                     │ │
│ │ raj                      0/5 │ │
│ └──────────────────────────────┘ │
│  +1 more                         │
│ T-14  TODO  1 of 3               │
└──────────────────────────────────┘
```

`Sm`, 60 columns: two columns, and the bar says which two.

![kanban sm](../img/components/kanban-sm.svg)

<!-- svg: kanban-sm -->
```text
┌─ sprint 14 ──────────────────────────────────────────────┐
│  TODO  3                     DOING  2/2        AT LIMIT  │
│ ┌─────────────────────────┐ ┌─────────────────────────┐  │
│ │▌Fix login loop          │ │ Search history          │  │
│ │  bug   auth             │ │  feature                │  │
│ │ ana                 1/3 │ │ mei                 2/4 │  │
│ └─────────────────────────┘ └─────────────────────────┘  │
│ ┌─────────────────────────┐ ┌─────────────────────────┐  │
│ │ Export to CSV           │ │ Retry on timeout        │  │
│ │  feature                │ │  bug   api              │  │
│ │ raj                 0/5 │ │ raj                 3/3 │  │
│ └─────────────────────────┘ └─────────────────────────┘  │
│  +1 more                                                 │
│ TODO and DOING of 3  l for DONE                          │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: four columns, and the keys on the bar.

![kanban md](../img/components/kanban-md.svg)

<!-- svg: kanban-md -->
```text
┌─ sprint 14 ──────────────────────────────────────────────────────────────────────────────────────┐
│  BACKLOG  3              TODO  3                 DOING  2/2    AT LIMIT  DONE  4                 │
│ ┌─────────────────────┐ ┌─────────────────────┐ ┌─────────────────────┐ ┌─────────────────────┐  │
│ │ Audit log           │ │▌Fix login loop      │ │ Search history      │ │ Update readme       │  │
│ │  ops                │ │  bug   auth         │ │  feature            │ │  docs               │  │
│ │ mei             0/2 │ │ ana             1/3 │ │ mei             2/4 │ │ mei             2/2 │  │
│ └─────────────────────┘ └─────────────────────┘ └─────────────────────┘ └─────────────────────┘  │
│ ┌─────────────────────┐ ┌─────────────────────┐ ┌─────────────────────┐ ┌─────────────────────┐  │
│ │ Plugin API docs     │ │ Export to CSV       │ │ Retry on timeout    │ │ Bump deps           │  │
│ │  docs               │ │  feature            │ │  bug   api          │ │  chore              │  │
│ │ raj             0/4 │ │ raj             0/5 │ │ raj             3/3 │ │ ana             1/1 │  │
│ └─────────────────────┘ └─────────────────────┘ └─────────────────────┘ └─────────────────────┘  │
│  +1 more                 +1 more                                         +2 more                 │
│ T-14  Fix login loop  TODO  1 of 3                                                  hjkl ⏎ c / : │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: five columns, and each card gets a fourth row with its due date.

![kanban lg](../img/components/kanban-lg.svg)

<!-- svg: kanban-lg -->
```text
┌─ sprint 14 ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│  BACKLOG  3                 TODO  3                    DOING  2/2       AT LIMIT  REVIEW  1                  DONE  4                     │
│ ┌────────────────────────┐ ┌────────────────────────┐ ┌────────────────────────┐ ┌────────────────────────┐ ┌────────────────────────┐   │
│ │ Audit log              │ │▌Fix login loop         │ │ Search history         │ │ Cache the index        │ │ Update readme          │   │
│ │  ops                   │ │  bug   auth            │ │  feature               │ │  feature               │ │  docs                  │   │
│ │ mei                0/2 │ │ ana                1/3 │ │ mei                2/4 │ │ ana                4/4 │ │ mei                2/2 │   │
│ │ due none               │ │ due 20 Dec             │ │ due 19 Dec             │ │ due 17 Dec             │ │ due 12 Dec             │   │
│ └────────────────────────┘ └────────────────────────┘ └────────────────────────┘ └────────────────────────┘ └────────────────────────┘   │
│ ┌────────────────────────┐ ┌────────────────────────┐ ┌────────────────────────┐                            ┌────────────────────────┐   │
│ │ Plugin API docs        │ │ Export to CSV          │ │ Retry on timeout       │                            │ Bump deps              │   │
│ │  docs                  │ │  feature               │ │  bug   api             │                            │  chore                 │   │
│ │ raj                0/4 │ │ raj                0/5 │ │ raj                3/3 │                            │ ana                1/1 │   │
│ │ due none               │ │ due 22 Dec             │ │ due 18 Dec             │                            │ due 11 Dec             │   │
│ └────────────────────────┘ └────────────────────────┘ └────────────────────────┘                            └────────────────────────┘   │
│  +1 more                    +1 more                                                                          +2 more                     │
│ T-14  Fix login loop  TODO  1 of 3                                                                                          hjkl ⏎ c / : │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

A tall `Xs` screen shows more cards of the one column. The tabs stay at the top and the bar at the bottom.

![kanban tall xs](../img/components/kanban-tall-xs.svg)

<!-- svg: kanban-tall-xs -->
```text
┌─ sprint 14 ──────────────────────┐
│ TODO 3  DOING 2/2  DONE 4        │
│ ┌──────────────────────────────┐ │
│ │▌Fix login loop               │ │
│ │  bug   auth                  │ │
│ │ ana                      1/3 │ │
│ └──────────────────────────────┘ │
│ ┌──────────────────────────────┐ │
│ │ Export to CSV                │ │
│ │  feature                     │ │
│ │ raj                      0/5 │ │
│ └──────────────────────────────┘ │
│ ┌──────────────────────────────┐ │
│ │ Pin Rust 1.84                │ │
│ │  chore                       │ │
│ │ nobody                   0/1 │ │
│ └──────────────────────────────┘ │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│ T-14  TODO  1 of 3               │
└──────────────────────────────────┘
```

The detail panel fills the screen below `Sm`, like an Offcanvas does, and the board has no backdrop to show. Dragging a card across columns at `Xs` goes by `$mod+Shift+h` and `$mod+Shift+l`, since only one column is on screen.

## With other components

A board under a [Navbar](navbar.md) with an alerts count as a [Badge](badge.md), and a [Toast](toast.md) when a card moves. The toast floats over the bar.

![kanban with navbar](../img/components/kanban-with-navbar-md.svg)

<!-- svg: kanban-with-navbar-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ sprint 14    Board   List  Calendar                                       alerts  U:2   ? help   │
│  BACKLOG  3              TODO  3                 DOING  2/2    AT LIMIT  DONE  4                 │
│ ┌─────────────────────┐ ┌─────────────────────┐ ┌─────────────────────┐ ┌─────────────────────┐  │
│ │ Audit log           │ │▌Fix login loop      │ │ Search history      │ │ Update readme       │  │
│ │  ops                │ │  bug   auth         │ │  feature            │ │  docs               │  │
│ │ mei             0/2 │ │ ana             1/3 │ │ mei             2/4 │ │ mei             2/2 │  │
│ └─────────────────────┘ └─────────────────────┘ └─────────────────────┘ └─────────────────────┘  │
│ ┌─────────────────────┐ ┌─────────────────────┐ ┌─────────────────────┐ ┌─────────────────────┐  │
│ │ Plugin API docs     │ │ Export to CSV       │ │ Retry on timeout    │ │ Bump deps           │  │
│ │  docs               │ │  feature            │ │  bug   api          │ │  chore              │  │
│ │ raj             0/4 │ │ raj             0/5 │ │ raj             3/3 │ │ ana             1/1 │  │
│ └─────────────────────┘ └─────────────────────┘ └─────────────────────┘ └─────────────────────┘  │
│  +1 more                 +1 more                                         +2 more                 │
│                                                                                                  │
│ T-14  Fix login loop  TODO  1 of 3                        DONE  Moved Fix login loop to DOING    │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

At `Sm`, deleting a card asks first in a [Dialog](dialog.md) with a danger edge. The board behind it is dimmed.

![kanban with modal](../img/components/kanban-with-modal-sm.svg)

<!-- svg: kanban-with-modal-sm -->
```text
┌─ sprint 14 ──────────────────────────────────────────────┐
│  TODO  3                     DOING  2/2                  │
│ ┌─────────────────────────┐ ┌─────────────────────────┐  │
│ │▌Fix login loop          │ │ Search history          │  │
│ │  bug   auth             │ │  feature                │  │
│ │ ana                 1/3 │ │ mei                 2/4 │  │
│ └─────────────────────────┘ └─────────────────────────┘  │
│  +2 more                     +1 more                     │
│           DELETE CARD                                    │
│           T-14 Fix login loop                            │
│           It goes for everyone on the board.             │
│                                                          │
│                          Delete    Cancel                │
│                                                          │
│                                                          │
│ T-14  Fix login loop  TODO  1 of 3                       │
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h j k l`, arrows | move between columns and cards |
| `g g`, `G` | the first card, the last, in the column |
| `1` to `9` | the column by its place |
| `$mod+Shift+h/j/k/l` | move the card: to the column on the left or right, up or down |
| `Enter` | pick the card and open it |
| `e` | edit the card |
| `[`, `]` | in the panel: the previous or next card |
| `c` | collapse or expand the column |
| `x` | on a tasks board, ask the task under the cursor to stop |
| `Shift+x` | on a tasks board, take the finished tasks off |
| `a` | a new card in the column |
| `/`, `n`, `N` | search cards, the next and last match; `n` is the next match once a search is on |
| `:` | the command line: `kanban limit doing 3`, `kanban collapse done`, `kanban filter @ana` |
| `Esc` | close the panel, clear the search |

:::{admonition} Not built yet
:class: planned
`e`, `a` and `:` aren't built yet.
:::

<!-- actions: Kanban -->
`Kanban`'s actions, remapped in `[keys.kanban]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `left` | `h`, `Left` | the column to the left |
| `right` | `l`, `Right` | the column to the right |
| `down` | `j`, `Down` | the card below |
| `up` | `k`, `Up` | the card above |
| `first` | `g g` | the first card |
| `last` | `G` | the last card |
| `column` | `1-9` | the column at that place |
| `open` | `Enter` | open the card |
| `prev-card` | `[` | the card before, while one is open |
| `next-card` | `]` | the card after, while one is open |
| `close` | `Esc` | close the card, or clear the search |
| `collapse` | `c` | fold or unfold the column |
| `cancel` | `x` | stop the task |
| `clear-done` | `X` | take the finished tasks off |
| `search` | `/` | search the cards |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
<!-- /actions -->

## Mouse

Click a card to move to it, and click it again to open it. Click a column header to collapse it. The wheel moves through the column you're on.

:::{admonition} Not built yet
:class: planned
Dragging a card, the column's menu on a right-click, and `Shift` with the wheel aren't built yet.
:::


## Events

| event | carries | when |
|---|---|---|
| `CardSelected` | `card`, `column`, `context` | the cursor moved to a card; coalesced to one a frame |
| `CardOpened` | `card` | `Enter` or a second click |
| `CardMoved` | `card`, `from`, `to`, `index` | a card was moved by key |
| `ColumnCollapsed` | `column`, `state` | a column collapsed or expanded |
| `LimitExceeded` | `column`, `count`, `limit` | a column went over its limit, once |
| `ActionDenied` | `card`, `reason` | a move was refused by a limit |

Like every component's events, they go up the tree and to the bus, and they're only built when something listens. A card picked with a context broadcasts it on the board's FDC3 channel.

## Accessibility

No meaning rests on colour alone. A limit is the words `AT LIMIT` and `OVER LIMIT`, a label is its word, the focused card has `▌` and the focused column a name chip, and a subtask is `done` or `open`. A screen reader gets each card as text: `Fix login loop, TODO, bug and auth, ana, 1 of 3 subtasks done, 1 of 3 in the column`. With `NO_COLOR` the focused card's row is reversed.

## Limits

:::{admonition} Not built yet
:class: planned
These limits aren't built yet.
:::
500 cards per board kept in view (`.keep(n)`), 24 columns, 8 labels on a card, and 1,024 characters of a card's title.

## Made from

New in i3tui, built on [Dragging](../kernel/containers.md#dragging) and [Floating](../layout/floating.md). Its tasks mode stands in for ctm-widgets' `tasks` panel.
