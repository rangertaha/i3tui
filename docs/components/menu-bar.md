# Menu bar

A bar of menus along the top of what it holds. Each title drops its [Menu](menu.md) under it; an item that opens more cascades another beside it, on the left when there's no room on the right. Each item shows its key, and its underlined letter picks it.

## Example

```rust
# use i3tui::components::{MenuBar, MenuItem};
# use i3tui::kernel::{Cx, Element, Text};
# fn page(cx: &mut Cx, _: &()) -> Element {
let open = cx.use_state(|| None::<usize>);

MenuBar::new(["FILE", "VIEW"])
    .open(open.get())
    .on_open(move |o| open.set(o))
    .items(|path: &[usize]| match path {
        [0] => vec![MenuItem::new("Open").hint("o"), MenuItem::new("Recent").more(true)],
        [0, 1] => vec![MenuItem::new("notes.md"), MenuItem::new("todo.md")],
        _ => vec![MenuItem::new("Zoom").hint("z")],
    })
    .on_submit(|_path| { /* [0, 1, 0]: FILE › Recent › notes.md */ })
    .body(Text::new("the page"))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-menu-bar.svg)

What a menu holds is asked for as it opens, by its path: the title's place, then the place of each item opened on the way. A deep tree is only read where someone opens it, and what's read is kept until the menu closes.

A title with nothing under it is picked as soon as it's clicked, so a bar of plain tabs is a `MenuBar` with no `items`.

It looks like a menu: the tab strip's ground, no border. Titles are bold capitals with their first letter underlined. The open one is the cursor's block, the current one is in the text colour, and the rest are muted.

## Folding into the icon

```rust
# use i3tui::components::MenuBar;
# use std::time::Duration;
MenuBar::new(["ARTICLES", "ENTITIES"]).collapse_after(Duration::from_secs(5))
# ;
```

That long after the terminal loses the window's focus, the titles slide right to left into the `☰` at the bar's left. They come back out as soon as it has the focus again, or on a click on the icon. While the terminal has the focus they never fold. With reduced motion (`I3TUI_REDUCED_MOTION`) they go at once, without the slide.

## Builder

| builder method | type | default | does |
|---|---|---|---|
| `new(titles)` | strings | | the titles, left to right |
| `items(f)` | `Fn(&[usize]) -> Vec<MenuItem>` | none | what each menu holds, by its path |
| `open(i)` | `Option<usize>` | `None` | the title whose menu is open |
| `current(i)` | `Option<usize>` | `None` | the title that's where you are |
| `end(text)` | string | empty | muted text at the right end; never drawn over the titles |
| `body(el)` | element | empty | what's under the bar; the menus open over it |
| `collapse_after(d)` | `Duration` | off | fold the titles into the icon `d` after the terminal loses the focus |
| `icon(s)` | string | `☰` | the icon they fold into |
| `on_open(f)` | `Fn(Option<usize>)` | none | a title to open, or `None` to close |
| `on_submit(f)` | `Fn(Vec<usize>)` | none | the path of the item picked |

## Keys

While a menu is open. Keys go by the bar on their way to the focus, so they work whatever in the body has it. A letter that's no item's goes on to the app.

| key | does |
|---|---|
| `j` `k`, `Down` `Up` | the item below, above |
| `Enter` | pick it, or open its menu |
| `l`, `Right` | open its menu, or the next title's |
| `h`, `Left` | back a menu, or the title before |
| `]` `[` | the next title, the one before |
| `Esc` | back a menu, or close it |
| a letter | pick the item with it underlined |

A click on a title opens or closes its menu; on an item, picks it; anywhere else, closes the menu.
