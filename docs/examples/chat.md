# Chat client

A chat client: a ListGroup of conversations, messages streamed in through a data hook, a Textarea to write in, and an Offcanvas sidebar on narrow screens. It shows off streaming data that arrives faster than frames, a list that grows forever without slowing down, and focus that goes where you expect.

## The screen

At 100 columns (md), the conversation list on the left:

```text
 chat  ● online                                                           3 unread   ? help         
────────────────────────────────────────────────────────────────────────────────────────────────────
┌─ Chats ──────────────────┐┌─ # kernel ───────────────────────────────────────────────────────────┐
│ ▶ # kernel          3    ││ sam      11:02  hooks land today?                                    │
│   # docs                 ││ you      11:03  yes, use_effect is in review                         │
│   @ sam             1    ││ alex     11:04  does a hidden container keep its state?              │
│   @ alex                 ││ you      11:04  yes, until it's unmounted                            │
│   # random               ││ sam      11:05  nice. streaming the reply now…                       │
│                          ││ sam      11:05  the scheduler coalesces the tokens, so▌              │
│                          ││                                                                      │
│                          ││                                                                      │
│                          ││                                                                      │
│                          ││                                                                      │
│                          ││                                                                      │
│                          ││                                                                      │
│                          │└──────────────────────────────────────────────────────────────────────┘
│                          │┏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
│                          │┃ message #kernel                              Enter send  ⇧Enter line ┃
│   + new chat             │┃                                                                      ┃
└──────────────────────────┘┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

At 60 columns (sm), the list moves into an Offcanvas. `≡` or `Ctrl+b` opens it:

```text
 ≡  # kernel            ● online          ? help            
────────────────────────────────────────────────────────────
┌──────────────────────────────────────────────────────────┐
│ sam   hooks land today?                                  │
│ you   yes, use_effect is in review                       │
│ alex  does a hidden container keep                       │
│       its state?                                         │
│ you   yes, until it's unmounted                          │
│ sam   the scheduler coalesces the▌                       │
│                                                          │
│                                                          │
│                                                          │
│                                                          │
│                                                          │
└──────────────────────────────────────────────────────────┘
┏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃ message #kernel                       Enter send         ┃
┃                                                          ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

At 40 columns (xs), here with the Offcanvas open over the chat:

```text
 ≡  # kernel             ?              
────────────────────────────────────────
┏━ Chats ━━━━━━━━━━━━━━━━┓┌────────────┐
┃ ▶ # kernel     3       ┃│ sam  hooks │
┃   # docs               ┃│ you  yes, u│
┃   @ sam        1       ┃│ alex does a│
┃   @ alex               ┃│ you  yes, u│
┃   # random             ┃│ sam  the sc│
┃                        ┃│            │
┃                        ┃│            │
┃                        ┃│            │
┃                        ┃│            │
┃                        ┃│            │
┃                        ┃│            │
┃                        ┃│            │
┗━━━━━━━━━━━━━━━━━━━━━━━━┛└────────────┘
┌──────────────────────────────────────┐
│ message…                 ⏎           │
└──────────────────────────────────────┘
```

At lg and up a member list sits on the right. At xl threads open in a third column.

## Container tree

```text
App
└── Container (fluid)
    ├── Navbar                         ≡ toggle below md
    ├── Row
    │   ├── Col(12).md(4).lg(3) ── ListGroup "Chats"   Offcanvas below md
    │   ├── Col(12).md(8).lg(6)
    │   │   ├── MessageList (virtualized, follows)
    │   │   └── Textarea (grows to 5 lines)
    │   └── Col(lg 3) ── ListGroup "Members"           .hidden_below(Lg)
    └── Toasts
```

## Code sketch

```rust
fn chat(cx: &mut Cx, client: &Client) -> Element {
    let current = cx.use_state(|| client.default_room());
    let sidebar = cx.use_state(|| false);
    let bp = cx.use_context::<Breakpoint>();
    let rooms = cx.use_feed(client.rooms());

    let list = ListGroup::new()
        .children(rooms.latest().iter().map(|r| {
            let id = r.id;
            ListGroupItem::new(&r.name)
                .key(id)
                .active(id == current.get())
                .badge((r.unread > 0).then(|| Badge::new(r.unread.to_string()).variant(Variant::Primary)))
                .on_press(move || { current.set(id); sidebar.set(false); })
        }));

    Container::fluid()
        .child(Navbar::new().brand("chat").toggle(bp < Md, move || sidebar.update(|o| !*o)))
        .child(
            Row::new()
                .child(if bp < Md {
                    Offcanvas::left().open(sidebar.get()).on_close(move || sidebar.set(false)).child(list)
                } else {
                    Col::new(12).md(4).lg(3).child(list)
                })
                .child(Col::new(12).md(8).lg(6).child(component(room, (client.clone(), current.get())).key(current.get())))
                .child(Col::lg(3).child(component(members, current.get())).hidden_below(Lg)),
        )
        .into()
}

fn room(cx: &mut Cx, (client, id): &(Client, RoomId)) -> Element {
    // Messages and streamed tokens arrive on tokio. The feed batches them,
    // so 500 tokens a second is still one re-render per frame.
    let messages = cx.use_feed(client.messages(*id));
    let draft = cx.use_state(String::new);
    cx.counter("messages").add(messages.arrived() as u64);

    Stack::v()
        .child(MessageList::new(messages.clone()).follow(true))
        .child(
            Textarea::new()
                .value(draft.get())
                .max_lines(5)
                .autofocus()
                .on_change(move |s| draft.set(s))
                .on_submit(move |s| { client.send(*id, s); draft.set(String::new()); }),
        )
        .into()
}
```

## Keys

| key | does |
|---|---|
| `Enter` | send |
| `Shift+Enter` | new line |
| `Ctrl+b` | open or close the chat list below md |
| `Ctrl+k` | jump to a chat by name |
| `$mod+Up`, `$mod+Down` | previous, next chat |
| `PageUp`, `PageDown` | scroll messages |
| `Esc` | back to the message box |

## State and data

- The current room and the sidebar are state at the root. Each room is keyed by its id, so its draft and scroll survive switching away and back.
- The connection lives in the client on tokio. Rooms and messages are feeds; sending is a call that returns at once.
- Unread counts come with the rooms feed. Only the item whose count changed re-renders.

## Speed

- Streamed tokens coalesce into one re-render per frame, however fast they come.
- The message list is virtualized: a room with a million messages scrolls like one with ten. Older pages load as you scroll up.
- Typing never waits on the network. The Textarea's state is local and redraws in the next frame.

## Uses

Navbar, ListGroup, Badge, Offcanvas, Stack, MessageList, Textarea, Toast. Modules: layout, theme, widgets, data, app.
