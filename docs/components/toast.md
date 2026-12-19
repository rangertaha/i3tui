# Toast

A short notice in a corner that goes away by itself. It's a one line Tron panel, a dark fill with a thin glowing edge in its variant's colour.

## Example

![Toast drawn in the i3tui theme](../img/components/toast.svg)

```text
                                                                      
                                      DONE  Pushed main to origin     
                                                                      
                                                                      
                                      WARNING  2 files had conflicts  
                                                                      
```

```rust
# use i3tui::components::{Toast, use_toasts};
# use i3tui::kernel::{Cx, Element, Text};
# use i3tui::theme::Variant;
# fn pushed(cx: &mut Cx, _: &()) -> Element {
let toasts = use_toasts(cx);

toasts.push(Toast::new("Pushed main to origin").variant(Variant::Success));
toasts.push(Toast::new("2 files had conflicts").variant(Variant::Warning).sticky(true));
# Text::new("").into()
# }
```

![Drawn by the code](../img/shots/component-toast.svg)

`use_toasts` gives the queue of the nearest `Toasts`. Put one around your app's root, or add the `Overlays` module, which does that for every view ([Modal](modal.md#over-the-whole-screen)). With no `Toasts` above, what you push goes nowhere.

## Variants
A toast is one line with one coloured word. The word says what kind it is, so it reads the same with no colour.

| variant | word | use it for |
|---|---|---|
| `Variant::Primary` | `NOTE` in Tron cyan | the main thing on the screen |
| `Variant::Secondary` | `NOTE` muted | something that matters less |
| `Variant::Success` | `DONE` | done, saved, healthy |
| `Variant::Danger` | `ERROR` | failed, removed, can't undo |
| `Variant::Warning` | `WARNING` | needs a look |
| `Variant::Info` | `INFO` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

![toast variants](../img/components/toast-variants.svg)

<!-- svg: toast-variants -->
```text
                                              
  NOTE  Press $mod+x to dismiss               
                                              
                                              
  NOTE  Synced 2 minutes ago                  
                                              
                                              
  DONE  Pushed main to origin                 
                                              
                                              
  ERROR  Push rejected, the remote is ahead   
                                              
                                              
  WARNING  2 files had conflicts              
                                              
                                              
  INFO  Fetching in the background            
                                              
```

With `NO_COLOR` set, the word stays.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Toast::new(s)` | `impl Into<String>` |  | the message |
| `.variant(v)` | `Variant` | `Info` | colour and word |
| `.timeout(d)` | `Duration` | `4 s` | how long it stays |
| `.sticky(b)` | `bool` | `false` | stays until dismissed |
| `.action(e)` | `Element` | none | one control at the right, such as a button |
| `.on_dismiss(f)` | `impl Fn()` | none | called when it goes away |
| `.draggable(b)` | `bool` | `true` | can be moved with the mouse or `$mod+Shift+hjkl` |
| `Toasts::corner(c)` | `Corner` | `BottomRight` | where they stack |
| `Toasts::max(n)` | `usize` | `4` | older ones fold into `+n more` |

`ToastQueue::dismiss()` dismisses the newest toast.

:::{admonition} Not built yet
:class: planned
`.draggable(b)` waits on [Floating](../layout/floating.md), and isn't built yet.
:::

Plus the [common options](../kernel/composition.md#common-options).

## Moving

:::{admonition} Not built yet
:class: planned
Moving a toast waits on [Floating](../layout/floating.md), so none of this section is built yet.
:::

A toast floats, so you can drag it with the left mouse button, or move it with `$mod+Shift+hjkl` while it's focused. A toast you've moved stays until you close it, instead of going away by itself. See [Floating](../layout/floating.md#moving).

## Responsive
Toasts are at most 40 cells wide, and full width below `Sm`. They stack from the corner, and past `.max` the older ones fold into `+n more`. They never cover the focused element's cursor row: they move to the other corner instead.

`Xs`, 36 columns: the toast takes the full width, at the bottom.

![toast xs](../img/components/toast-xs.svg)

<!-- svg: toast-xs -->
```text
~/projects/i3tui                    
  crates/            12  2026-12-17…
  docs/              31  2026-12-17…
  examples/           3  2026-12-16…
  build.sh       1.2 KB  2026-12-17…
  Cargo.lock    41.2 KB  2026-12-17…
                                    
  DONE  Pushed main to origin       
                                    
```

`Sm`, 60 columns: 40 cells wide, in the bottom right corner.

![toast sm](../img/components/toast-sm.svg)

<!-- svg: toast-sm -->
```text
~/projects/i3tui                                            
  crates/            12  2026-12-17 20:14                   
  docs/              31  2026-12-17 21:02                   
  examples/           3  2026-12-16 18:22                   
  build.sh       1.2 KB  2026-12-17 09:31                   
  Cargo.lock    41.2 KB  2026-12-17 10:02                   
                                                            
                      DONE  Pushed main to origin           
                                                            
```

`Md`, 100 columns: the same width, and a second toast stacks above the first.

![toast md](../img/components/toast-md.svg)

<!-- svg: toast-md -->
```text
~/projects/i3tui                                                                                    
  crates/            12  2026-12-17 20:14                                                           
  docs/              31  2026-12-17 21:02                                                           
  examples/           3  2026-12-16 18:22                                                           
  build.sh       1.2 KB  2026-12-17 09:31                                                           
  Cargo.lock    41.2 KB  2026-12-17 10:02                                                           
                                                                                                    
                                                              DONE  Pushed main to origin           
                                                                                                    
                                                                                                    
                                                              WARNING  2 files had conflicts        
                                                                                                    
```

`Lg`, 140 columns: the cursor is on the last row, so the toast has moved to the top right.

![toast lg](../img/components/toast-lg.svg)

<!-- svg: toast-lg -->
```text
                                                                                                                                            
                                                                                                      DONE  Pushed main to origin           
                                                                                                                                            
~/projects/i3tui                                                                                                                            
  crates/            12  2026-12-17 20:14                                                                                                   
  docs/              31  2026-12-17 21:02                                                                                                   
  examples/           3  2026-12-16 18:22                                                                                                   
  build.sh       1.2 KB  2026-12-17 09:31                                                                                                   
  Cargo.lock    41.2 KB  2026-12-17 10:02                                                                                                   
▌  Cargo.toml     1.9 KB  2026-12-17 11:40                                                                                                  
```

Tall and narrow: the stack grows upward, and the older ones fold into `+2 more`.

![toast tall xs](../img/components/toast-tall-xs.svg)

<!-- svg: toast-tall-xs -->
```text
~/projects/i3tui                    
  crates/            12  2026-12-17…
  docs/              31  2026-12-17…
  examples/           3  2026-12-16…
  build.sh       1.2 KB  2026-12-17…
  Cargo.lock    41.2 KB  2026-12-17…
  Cargo.toml     1.9 KB  2026-12-17…
  README.md      2.1 KB  2026-12-17…
  rust-toolchain.toml  2026-12-10 0…
  LICENSE        1.1 KB  2026-11-02…
  deny.toml      0.4 KB  2026-11-02…
  .gitignore     0.2 KB  2026-11-02…
  target/            -   2026-12-17…
                            +2 more 
                                    
  DONE  Pushed main to origin       
                                    
                                    
  WARNING  2 files had conflicts    
                                    
                                    
  ERROR  Push rejected, the remot…  
                                    
```

:::{admonition} Not built yet
:class: planned
Moving to the other corner, off the focused element's cursor row, isn't built yet: a component can't see where the cursor is.
:::

## With other components

A toast can hold a Button, its `.action(e)`. A press on `Retry` runs the action again, and `toasts.dismiss()` in it closes the toast. At `Md`, over a list of files.

![toast with button md](../img/components/toast-with-button-md.svg)

<!-- svg: toast-with-button-md -->
```text
~/projects/i3tui                                                                                    
  crates/            12  2026-12-17 20:14                                                           
  docs/              31  2026-12-17 21:02                                                           
  examples/           3  2026-12-16 18:22                                                           
  build.sh       1.2 KB  2026-12-17 09:31                                                           
  Cargo.lock    41.2 KB  2026-12-17 10:02                                                           
                                                                                                    
                                              ERROR  Push rejected, the remote is ahead     Retry   
                                                                                                    
```

A toast floats above everything, a Modal too. At `Lg`, the modal and the screen behind it are dimmed, the toast isn't.

![toast with modal lg](../img/components/toast-with-modal-lg.svg)

<!-- svg: toast-with-modal-lg -->
```text
~/projects/i3tui                                                                                                                            
  crates/        12   2026-12-17 20:14                                                                                                      
  docs/          31   2026-12-17 21:02    Delete 3 files?                                                                                   
  examples/       3   2026-12-16 18:22                                                                                                      
  build.sh    1.2 KB  2026-12-17 09:31    They'll go to the trash. You can get them back from                                               
  Cargo.lock 41.2 KB  2026-12-17 10:02    there.                                                                                            
  Cargo.toml  1.9 KB  2026-12-17 11:40                                                                                                      
  README.md   2.1 KB  2026-12-17 12:05                                           Cancel    Delete                                           
  LICENSE     1.1 KB  2026-11-02 16:30                                                                                                      
  deny.toml   0.4 KB  2026-11-02 16:30                                                                                                      
  target/         -   2026-12-17 21:40                                                                                                      
  scripts/        6   2026-12-01 09:00                                                                DONE  Pushed main to origin           
  tests/         14   2026-12-12 15:10                                                                                                      
```

## Keys

| keys | does |
|---|---|
| `$mod+x` | dismiss the newest toast; it's an app binding, so it works wherever focus is |
| `:` | the command line, this component's commands first |

A toast never takes focus, so your typing goes where it was going.

:::{admonition} Not built yet
:class: planned
`$mod+x`, dismissing the newest toast wherever focus is, and `:`, the command line, aren't built yet. Call `ToastQueue::dismiss()` from a key of your own for now.
:::

## Events

| callback | gets | when |
|---|---|---|
| `on_dismiss` | nothing | it went away, by time or by key |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `toast`.
