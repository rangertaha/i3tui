# Offcanvas

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

A panel that slides over the screen from an edge, for navigation or details you open and close.

## Example

![Offcanvas drawn in the i3tui theme](../img/components/offcanvas.svg)

```text
  Conversations                                  
    general              alice  hi all           
    random               bob    morning          
    releases                                     
                                                 
                                                 
```

```rust,compile_fail
let open = cx.use_state(|| false);

Offcanvas::new(conversations())
    .title("Conversations")
    .edge(Edge::Left)
    .width(24)
    .open(open.get())
    .on_close(move || open.set(false))
```

## Variants

It takes no variant. It's a Tron panel drawn over the content, a dark fill with a thin glowing edge, and what's behind it is dimmed. The row you're on glows.

Left is the default, the one above. The other three edges:

`Edge::Right`, the panel on the right.

![offcanvas right](../img/components/offcanvas-right.svg)

<!-- svg: offcanvas-right -->
```text
┌──────────────────────────────────────────────────────────┐
│                                                          │
│alice  hi all                      Conversations          │
│bob    morning                     general                │
│alice  ship it?                    random                 │
│carol  on it                       releases               │
│bob    green                       design                 │
│alice  thanks                      ops                    │
│                                   support                │
│                                                          │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

`Edge::Top`, a strip across the top. Set its height with `.height(n)`.

![offcanvas top](../img/components/offcanvas-top.svg)

<!-- svg: offcanvas-top -->
```text
┌──────────────────────────────────────────────────────────┐
│                                                          │
│   Conversations                                          │
│   general   random   releases   design                   │
│   ops       support                                      │
│                                                          │
│ alice  hi all                                            │
│ bob    morning                                           │
│ alice  ship it?                                          │
└──────────────────────────────────────────────────────────┘
```

`Edge::Bottom`, a strip across the bottom.

![offcanvas bottom](../img/components/offcanvas-bottom.svg)

<!-- svg: offcanvas-bottom -->
```text
┌──────────────────────────────────────────────────────────┐
│ alice  hi all                                            │
│ bob    morning                                           │
│ alice  ship it?                                          │
│                                                          │
│   Conversations                                          │
│   general   random   releases   design                   │
│   ops       support                                      │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.title(s)` | `impl Into<String>` | none | on its border |
| `.edge(e)` | `Edge` | `Left` | `Left`, `Right`, `Top`, `Bottom` |
| `.width(n)` / `.height(n)` | `u16` | `30` / `10` | its size in cells, capped at 90 % of the screen |
| `.open(b)` | `bool` | `false` | shown or not |
| `.backdrop(b)` | `bool` | `true` | dims what's under it and closes on a click there |
| `.draggable(b)` | `bool` | `true` | can be moved with the mouse or `$mod+Shift+hjkl` |

Plus the [common options](../kernel/composition.md#common-options).

## Moving

It floats, so you can drag it by its title or border with the left mouse button, or move it with `$mod+Shift+hjkl`. Dragged away from its edge, it stays where you drop it until it closes; `$mod+Shift+c` slides it back. See [Floating](../layout/floating.md#moving).

## Responsive

Below `Sm` it takes the full width (or height, for `Top` and `Bottom`), so it covers the screen and there's no backdrop to show. It's usually paired with `.hidden_below(Md)` on a sidebar, so the sidebar moves into an Offcanvas on small screens.

Dragging works at every size, but a full-width panel has nowhere to go until you resize.

`Xs`, 36 columns: the panel fills the screen.

![offcanvas xs](../img/components/offcanvas-xs.svg)

<!-- svg: offcanvas-xs -->
```text
  Conversations                     
  general                           
  random                            
  releases                          
  design                            
  ops                               
  support                           
                                    
```

`Sm`, 60 columns: the panel keeps its width and the dimmed content shows beside it. A click there closes it.

![offcanvas sm](../img/components/offcanvas-sm.svg)

<!-- svg: offcanvas-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│                                                          │
│   Conversations          alice  hi all                   │
│   general                bob    morning                  │
│   random                 alice  ship it?                 │
│   releases               carol  on it                    │
│   design                 bob    green                    │
│   ops                    alice  thanks                   │
│   support                                                │
│                                                          │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the same panel with its keys in a bar. A sidebar paired with it is shown in place instead, so you'd rarely open it here.

![offcanvas md](../img/components/offcanvas-md.svg)

<!-- svg: offcanvas-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                  │
│   Conversations                alice  hi all                                                     │
│   general                      bob    morning                                                    │
│   random                       alice  ship it?                                                   │
│   releases                     carol  on it                                                      │
│   design                       bob    green                                                      │
│   ops                          alice  thanks                                                     │
│                                                                                                  │
│   jk ⏎ Esc                                                                                       │
│                                                                                                  │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the panel stays at its width, so more of the content shows beside it.

![offcanvas lg](../img/components/offcanvas-lg.svg)

<!-- svg: offcanvas-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                                                          │
│   Conversations                12:01 alice  hi all                                                                                       │
│   general                      12:02 bob    morning                                                                                      │
│   random                       12:04 alice  ship it?                                                                                     │
│   releases                     12:05 carol  on it, rebasing                                                                              │
│   design                       12:09 bob    green                                                                                        │
│   ops                          12:10 alice  thanks                                                                                       │
│                                                                                                                                          │
│   jk ⏎ Esc                                                                                                                               │
│                                                                                                                                          │
│                                                                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

`Sm`: a Navbar over a chat, with the conversations in an Offcanvas. It sits on the left at its own width, and the chat behind it is dimmed. Each conversation in the list carries a Badge with its unread count.

![offcanvas with navbar sm](../img/components/offcanvas-with-navbar-sm.svg)

<!-- svg: offcanvas-with-navbar-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ chat   Inbox   Mentions                           ≡ menu │
│  Conversations                                           │
│  general         U:12    alice  hi all                   │
│  random                  bob    morning                  │
│  releases         U:3    alice  ship it?                 │
│  design                  carol  on it                    │
│  ops              U:1    bob    green                    │
│                          alice  thanks                   │
└──────────────────────────────────────────────────────────┘
```

`Md`: a settings panel on the right over a file list. The panel holds a Select, two Checks and two Buttons as a Form would, and focus stays inside it until it closes. The list behind it is dimmed.

![offcanvas with form md](../img/components/offcanvas-with-form-md.svg)

<!-- svg: offcanvas-with-form-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ files   Browse   Search                                                               ⚙ settings │
│┌─ i3tui ────────────────────────────────────────────────  Settings                               ┐
││ NAME                                 SIZE                                                       │
││ Cargo.toml                           1.2 KB              Theme                                  │
││ README.md                            2.1 KB              ┌─────────────────────────────────┐    │
││ src/                                      -              │ bootstrap-dark                ▾ │    │
││ docs/                                     -              └─────────────────────────────────┘    │
││ tests/                                    -                                                     │
││ target/                                   -              [x] Show hidden files                  │
││                                                          [ ] Confirm before delete              │
││                                                                                                 │
││                                                                                Cancel   Save    │
│└────────────────────────────────────────────────────────                                         ┘
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Xs`, tall: the Offcanvas takes the whole screen, so the conversations are the only thing there. A List group fills it and a Button closes it.

![offcanvas with list group tall xs](../img/components/offcanvas-with-list-group-tall-xs.svg)

<!-- svg: offcanvas-with-list-group-tall-xs -->
```text
  Conversations                     
  general                     U:12  
  random                            
  releases                     U:3  
  design                            
  ops                          U:1  
  support                           
  books                             
  music                        U:7  
  jobs                              
  team                         U:2  
  lunch                             
                                    
               Close                
                                    
```

## Keys

| keys | does |
|---|---|
| `Esc` | close it |
| `Tab` | the next focusable inside; focus stays inside while it's open |
| `:` | the command line, this component's commands first |

## Events

| callback | gets | when |
|---|---|---|
| `on_close` | nothing | `Esc` or a click on the backdrop |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui, on the `Floating` layout from i3tui-layout (ctm's floating panes).
