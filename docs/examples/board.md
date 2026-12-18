# Kanban board

A board of columns holding Cards. You move a Card with keys or by dragging it with the mouse. It shows off keyed children (a Card keeps its state when it moves), mouse drag, and the Carousel layout taking over on narrow screens.

## The screen

At 100 columns (md), all four columns:

```text
 Board  i3tui 0.1                                    n new  m move  / find  ? help                  
────────────────────────────────────────────────────────────────────────────────────────────────────
┌─ To do 4 ─────────────┐┏━ Doing 2 ━━━━━━━━━━━━━┓┌─ Review 1 ────────────┐┌─ Done 9 ──────────────┐
│  ┌───────────────────┐│┃ ▶┌───────────────────┐┃│  ┌───────────────────┐││  ┌───────────────────┐│
│  │ Breakpoint context││┃  │ Hooks: use_effect │┃│  │ Rename crates     │││  │ Import history    ││
│  │ kernel · M        ││┃  │ kernel · L        │┃│  │ infra · S         │││  │ infra · S         ││
│  └───────────────────┘│┃  └───────────────────┘┃│  └───────────────────┘││  └───────────────────┘│
│  ┌───────────────────┐│┃  ┌───────────────────┐┃│                       ││  ┌───────────────────┐│
│  │ Grid gutters      ││┃  │ Docs site         │┃│                       ││  │ CI                ││
│  │ layout · S        ││┃  │ docs · M          │┃│                       ││  │ infra · S         ││
│  └───────────────────┘│┃  └───────────────────┘┃│                       ││  └───────────────────┘│
│  ┌───────────────────┐│┃                       ┃│                       ││                       │
│  │ Palette from TOML ││┃                       ┃│                       ││                       │
│  │ theme · S         ││┃                       ┃│                       ││                       │
│  └───────────────────┘│┃                       ┃│                       ││                       │
│                       │┃                       ┃│                       ││                       │
│                       │┃                       ┃│                       ││                       │
└───────────────────────┘┗━━━━━━━━━━━━━━━━━━━━━━━┛└───────────────────────┘└───────────────────────┘
```

At 60 columns (sm), a Carousel shows two columns at a time, `h` and `l` slide it:

```text
 Board  i3tui 0.1                    n new  ? help          
────────────────────────────────────────────────────────────
┏━ Doing 2 ━━━━━━━━━━━━━━━━━━┓┌─ Review 1 ─────────────────┐
┃ ▶┌────────────────────────┐┃│  ┌────────────────────────┐│
┃  │ Hooks: use_effect      │┃│  │ Rename crates          ││
┃  │ kernel · L             │┃│  │ infra · S              ││
┃  └────────────────────────┘┃│  └────────────────────────┘│
┃  ┌────────────────────────┐┃│                            │
┃  │ Docs site              │┃│                            │
┃  │ docs · M               │┃│                            │
┃  └────────────────────────┘┃│                            │
┃                            ┃│                            │
┃                            ┃│                            │
┃                            ┃│                            │
┃                            ┃│                            │
┃                            ┃│                            │
┃                            ┃│                            │
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛└────────────────────────────┘
          ‹ To do      ● ● ○ ○      Done ›                  
```

At 40 columns (xs), one column at a time:

```text
 Board                      n  ?        
────────────────────────────────────────
┏━ Doing 2 ━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃ ▶┌──────────────────────────────────┐┃
┃  │ Hooks: use_effect                │┃
┃  │ kernel · L                       │┃
┃  └──────────────────────────────────┘┃
┃  ┌──────────────────────────────────┐┃
┃  │ Docs site                        │┃
┃  │ docs · M                         │┃
┃  └──────────────────────────────────┘┃
┃                                      ┃
┃                                      ┃
┃                                      ┃
┃                                      ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
  ‹ To do     ○ ● ○ ○     Review ›      
```

At lg and up a Card detail pane opens on the right when you press `Enter`. At xl it stays open.

## Container tree

```text
App
└── Container (fluid)
    ├── Navbar
    └── Row.below(Md, Carousel::show(2)).below(Sm, Carousel::show(1))
        ├── Column "To do"   ── Card (key = task id) …
        ├── Column "Doing"   ── Card …
        ├── Column "Review"  ── Card …
        └── Column "Done"    ── Card …
```

## Code sketch

```rust
fn board(cx: &mut Cx, store: &BoardStore) -> Element {
    let board = cx.use_feed(store.watch());           // saved to disk on tokio
    let dragging = cx.use_state(|| None::<TaskId>);

    let columns = board.latest().columns().map(|col| {
        let id = col.id;
        component(column, (col.clone(), dragging))
            .key(id)
            .on_drop(move |task: TaskId| store.move_task(task, id))
    });

    Container::fluid()
        .child(Navbar::new().brand("Board").text(board.latest().name()))
        .child(
            Row::new()
                .layout(Split::h())
                .below(Md, Carousel::show(2))
                .below(Sm, Carousel::show(1))
                .children(columns),
        )
        .into()
}

fn column(cx: &mut Cx, (col, dragging): &(Column, State<Option<TaskId>>)) -> Element {
    let dragging = *dragging;
    Card::new()
        .title(format!("{} {}", col.name, col.tasks.len()))
        .children(col.tasks.iter().map(|t| {
            let id = t.id;
            Card::new()
                .key(id)                                  // keeps focus and state when it moves
                .title(&t.title)
                .footer(Badge::new(&t.tag).variant(Variant::Secondary))
                .draggable(true)
                .on::<Dragged>(move |_| { dragging.set(Some(id)); Handled::No })
                .on_key('m', move |_| dragging.set(Some(id)))
        }))
        .into()
}
```

## Keys

| key | does |
|---|---|
| `h`, `l` | move between columns (slide the Carousel below md) |
| `j`, `k` | move between Cards |
| `m` then `h`/`l` | move the Card to the next column, `Enter` to drop |
| mouse drag | move the Card |
| `n` | new Card in this column |
| `Enter` | open the Card |
| `/` | find a Card |

## State and data

- The board lives in a store that saves to disk on tokio. Moves apply to the screen at once and are written after.
- Which Card is being moved is state at the root, so any column can take the drop.
- Each Card is keyed by its task id, so focus follows it to its new column.

## Speed

- A move changes two columns, so two containers re-render. The rest of the board is untouched.
- Dragging redraws only the Card under the pointer and the drop target.
- Saving happens off the UI thread; a slow disk never delays the move you see.

## Uses

Navbar, Row, Card, Badge, Carousel, Split. Modules: layout, theme, widgets, data, app.
