# File manager

A ranger-style file manager. Miller columns are split containers, the preview pane highlights text and draws images, a Breadcrumb shows where you are, a Modal confirms a delete, and Toasts say what happened. It shows off responsive tiling: columns drop away as the screen narrows, and you never lose your place.

## The screen

At 100 columns (md), parent, current and child columns:

```text
 ~ › Projects › i3tui › crates                                         412 GiB free   ? help        
────────────────────────────────────────────────────────────────────────────────────────────────────
┌────────────────────┐┌────────────────────────┐┏━ crates/ ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
│   Documents/       ││   imux/                │┃ ▶ i3tui-kernel/                                  ┃
│ ▶ Projects/        ││ ▶ i3tui/               │┃   i3tui-layout/                                  ┃
│   Downloads/       ││   exfil/               │┃   i3tui-theme/                                   ┃
│   Music/           ││   urlinsane/           │┃   i3tui-widgets/                                 ┃
│   Pictures/        ││                        │┃   i3tui-tiles/                                   ┃
│   .config/         ││                        │┃   Cargo.toml          1.2 KB                     ┃
│                    ││                        │┃   README.md           3.4 KB                     ┃
│                    ││                        │┃                                                  ┃
│                    ││                        │┃                                                  ┃
│                    ││                        │┃                                                  ┃
│                    ││                        │┃                                                  ┃
│                    ││                        │┃                                                  ┃
│                    ││                        │┃                                                  ┃
│                    ││                        │┃                                                  ┃
└────────────────────┘└────────────────────────┘┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
────────────────────────────────────────────────────────────────────────────────────────────────────
 drwxr-xr-x  ranger  7 items   2026-12-17 11:02         y copy  d delete  r rename  / find          
```

At 60 columns (sm), the parent column is hidden:

```text
 … › i3tui › crates                     ? help              
────────────────────────────────────────────────────────────
┌──────────────────────┐┏━ crates/ ━━━━━━━━━━━━━━━━━━━━━━━━┓
│   imux/              │┃ ▶ i3tui-kernel/                  ┃
│ ▶ i3tui/             │┃   i3tui-layout/                  ┃
│   exfil/             │┃   i3tui-theme/                   ┃
│   urlinsane/         │┃   i3tui-widgets/                 ┃
│                      │┃   Cargo.toml  1.2 KB             ┃
│                      │┃                                  ┃
│                      │┃                                  ┃
│                      │┃                                  ┃
│                      │┃                                  ┃
│                      │┃                                  ┃
│                      │┃                                  ┃
└──────────────────────┘┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
────────────────────────────────────────────────────────────
 7 items          y copy  d delete  p preview               
```

At 40 columns (xs), one column, with `‹ back` to go up. Here a Modal confirms a delete over it, and a Toast offers undo:

```text
 crates/                   ‹ back  ?    
────────────────────────────────────────
┌──────────────────────────────────────┐
│   i3tui-kernel/                      │
│   i3tui-layout/                      │
│  ┏━ Delete? ━━━━━━━━━━━━━━━━━━━━━━┓  │
│ ▶┃ Delete Cargo.toml?             ┃  │
│  ┃ It goes to the trash.          ┃  │
│  ┃                                ┃  │
│  ┃   [ Cancel ]  [ Delete ]       ┃  │
│  ┃                                ┃  │
│  ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛  │
│                                      │
└──────────────────────────────────────┘
────────────────────────────────────────
 ▸ Trashed README.md.bak        [undo]  
```

At lg and up a preview pane opens on the right (highlighted text, images through kitty, iTerm2 or sixel, half blocks elsewhere). At xl it shows file details under the preview.

## Container tree

```text
App
└── Container (fluid)
    ├── Breadcrumb                       path, free space
    ├── Split::h()                       Miller columns
    │   ├── Column "parent" (List)       .hidden_below(Md)
    │   ├── Column "current" (List)      focused
    │   ├── Column "child" (List)        .hidden_below(Sm)
    │   └── Preview                      .hidden_below(Lg)
    ├── StatusLine                       mode, size, hints
    ├── Modal "Delete?"                  floating, when open
    └── Toasts                           floating, bottom right
```

## Code sketch

```rust
fn files(cx: &mut Cx, start: &PathBuf) -> Element {
    let cwd = cx.use_state(|| start.clone());
    let cursor = cx.use_state(|| 0usize);
    let confirm = cx.use_state(|| None::<PathBuf>);
    // Listing runs on tokio; the column shows a Placeholder until it lands.
    let dir = cx.use_feed(DirListing::of(cwd.get()));
    let toasts = cx.use_bus::<Toast>();

    let current = List::new(dir.entries())
        .selected(cursor.get())
        .on_change(move |i| cursor.set(i))
        .on_submit(move |e| if e.is_dir() { cwd.set(e.path()) })
        .on_key('d', move |e| confirm.set(Some(e.path())));

    Container::fluid()
        .child(Breadcrumb::path(&cwd.get()).on_press(move |p| cwd.set(p)))
        .child(
            Split::h()
                .child(column(cwd.get().parent()).hidden_below(Md).key("parent"))
                .child(current.key("current"))
                .child(component(child_column, dir.selected(cursor.get())).hidden_below(Sm))
                .child(component(preview, dir.selected(cursor.get())).hidden_below(Lg)),
        )
        .child(
            Modal::new()
                .title("Delete?")
                .open(confirm.get().is_some())
                .body(format!("Delete {}?", confirm.name()))
                .button("Cancel", Variant::Secondary, move || confirm.set(None))
                .button("Delete", Variant::Danger, move || {
                    let path = confirm.take().unwrap();
                    trash(&path);
                    toasts.send(Toast::new(format!("Trashed {}", path.name())).action("undo", Undo::Trash(path)));
                }),
        )
        .into()
}

fn preview(cx: &mut Cx, entry: &Option<Entry>) -> Element {
    let file = cx.use_feed(FilePreview::of(entry.clone()).max_bytes(256 * 1024));
    match file.latest() {
        None => Placeholder::lines(8).into(),
        Some(Preview::Text(t)) => Reader::highlighted(t).into(),
        Some(Preview::Image(img)) => Image::new(img).into(),
        Some(Preview::Dir(d)) => List::new(d.entries()).into(),
    }
}
```

## Keys

| key | does |
|---|---|
| `h`, `l`, `←`, `→` | up a folder, into a folder |
| `j`, `k`, `↑`, `↓` | move |
| `g g`, `G` | first, last |
| `/` | find in this folder |
| `y`, `p` | copy, paste |
| `d` | delete, after the Modal |
| `r` | rename in place |
| `.` | show hidden files |
| `u` | undo the last delete |

## State and data

- The current folder and the cursor are state at the root; each column gets its listing as props.
- Listings and previews are feeds: they read the disk on tokio and come back as events. Moving quickly cancels reads you've already left.
- Each column keeps its cursor by `.key()`, so it survives the column being hidden and shown again.

## Speed

- Previews are capped at 256 KiB and drawn from the visible part only.
- A folder with 100k files lists as fast as one with 10: the List is virtualized.
- Holding `j` coalesces; the preview only loads for where you stop (the feed for a passed entry is dropped before it lands).

## Uses

Breadcrumb, Split, List, Reader, Image, Placeholder, Modal, Toast, StatusLine. Modules: layout, theme, widgets, data, app.
