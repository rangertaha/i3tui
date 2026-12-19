# Modal

A dialog over the screen that asks something and waits for an answer. It's a Tron panel: a dark fill with a thin glowing edge and no box lines, its title on the first row.

## Example

![Modal drawn in the i3tui theme](../img/components/modal.svg)

```text
          Delete 3 files?                          
                                                   
          They'll go to the trash. You can get     
          them back from there.                    
                                                   
                             Cancel      Delete    
                                                   
```

```rust
# use i3tui::components::{Answer, Modal};
# use i3tui::kernel::{Cx, Element};
# use i3tui::theme::Variant;
# fn delete() {}
# fn confirm(cx: &mut Cx, _: &()) -> Element {
# let asking = cx.use_state(|| true);
Modal::new("They'll go to the trash. You can get them back from there.")
    .title("Delete 3 files?")
    .variant(Variant::Danger)
    .button("Cancel", Answer::No)
    .button_primary("Delete", Answer::Yes)
    .open(asking.get())
    .on_answer(move |a| { asking.set(false); if a == Answer::Yes { delete() } })
#     .into()
# }
```

![Drawn by the code](../img/shots/component-modal.svg)

## Over the whole screen

A layout cuts what it places to its own rect, so a modal deep in your tree can't draw over the rest of the screen from where it is. `Layers` at the root draws it instead: a modal, an Offcanvas, a Popover or a Tooltip hands its panel to the nearest `Layers` as it renders, and it floats over everything, the newest on top. Add the `Overlays` module, which puts `Layers` and [Toasts](toast.md) around every view's root, or wrap the root yourself:

```rust
# use i3tui::components::{Layers, Toasts};
# use i3tui::kernel::{Element, Text};
# let app = Text::new("files");
let root: Element = Toasts::new(Layers::new(app)).into();
```

With no `Layers` above it, a modal floats over the rect it's given, so it still works last in a `Stack` over what it covers.

## Variants
The variant colours the panel's glowing edge and its last button, the one that answers yes. Every variant also has words in its title and its buttons, so it reads the same with no colour.

| variant | use it for |
|---|---|
| `Variant::Primary` | the main thing on the screen |
| `Variant::Secondary` | something that matters less |
| `Variant::Success` | done, saved, healthy |
| `Variant::Danger` | failed, removed, can't undo |
| `Variant::Warning` | needs a look |
| `Variant::Info` | for your information |
| `Variant::Light` | a quiet surface on a dark theme |
| `Variant::Dark` | a strong surface on a light theme |

![modal variants](../img/components/modal-variants.svg)

<!-- svg: modal-variants -->
```text
  Update available                            
  Version 0.5 is out.                         
                            Later    Update   
                                              
                                              
  Unsaved changes                             
  Leave without saving?                       
                              Stay    Leave   
                                              
                                              
  Delete 3 files?                             
  They'll go to the trash.                    
                           Cancel    Delete   
                                              
                                              
  Backup finished                             
  42 files, 1.2 GB.                           
                                       Done   
                                              
```

With `NO_COLOR` set, the title and the button words carry the rest.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.title(s)` | `impl Into<String>` | none | its first row, bold |
| `.child(e)` | `Element` | none | a body other than text, such as a form |
| `.button(label, v)` / `.button_primary(..)` | `(&str, T)` |  | answers, right to left in reading order |
| `.variant(v)` | `Variant` | `Primary` | the edge and the primary button's colour |
| `.size(s)` | `ModalSize` | `Normal` | `ModalSize::Narrow` 40, `Normal` 60, `Wide` 90 cells wide |
| `.open(b)` | `bool` | `false` | shown or not |
| `.on_answer(f)` | `impl Fn(T)` | none | called with the answer of the button pressed |
| `.draggable(b)` | `bool` | `true` | can be moved with the mouse or `$mod+Shift+hjkl` |
| `.remember_position(b)` | `bool` | `false` | opens where it was last dropped |

:::{admonition} Not built yet
:class: planned
`.draggable(b)` and `.remember_position(b)` wait on [Floating](../layout/floating.md), and aren't built yet.
:::

Plus the [common options](../kernel/composition.md#common-options).

## Moving it

:::{admonition} Not built yet
:class: planned
Moving a modal waits on [Floating](../layout/floating.md), so none of this section is built yet.
:::

A modal floats over the screen, it isn't tiled with the rest. Grab its title or border with the left mouse button and drag it wherever you want, to see what's behind it. While you drag, its border turns Tron cyan and the screen behind it dims.

![modal drag](../img/components/modal-drag.svg)

<!-- svg: modal-drag -->
```text
~/projects/i3tui                                                                
  crates/        12   2026-12-17 20:14                                          
  docs/          31   2026-12-17 21:02                                          
  examples/       3   2026-12-16 18:22                                          
  build.sh    1.2 KB  2026-12-17 0  Delete 3 files?                             
  Cargo.lock 41.2 KB  2026-12-17 1                                              
  Cargo.toml  1.9 KB  2026-12-17 1  They'll go to the trash. You can get        
  README.md   2.1 KB  2026-12-17 1  them back from there.                       
  rust-toolchain.toml 2026-12-10 0                                              
                                                      Cancel     Delete         
                                                                                
                                                                                
```

It can't be dragged off the screen: at least its title stays in view, so you can always grab it again. `$mod+Shift` with `h`, `j`, `k` or `l` moves it a cell from the keyboard, and `$mod+Shift+c` centres it again. It opens centred each time, unless you give it `.remember_position(true)`, and then it opens where you left it. Every floating thing moves this way, see [Floating](../layout/floating.md#moving).

## Responsive
It opens centred and is capped at the screen minus 2 cells each side. It has three sizes, `ModalSize::Narrow` 40 cells wide, `Normal` 60 and `Wide` 90. Below the `Sm` breakpoint, 60 columns, it takes the full width and its buttons stack, the answer you want most on top. The screen behind it is dimmed.

`Xs`, 36 columns: full width, buttons stacked.

![modal xs](../img/components/modal-xs.svg)

<!-- svg: modal-xs -->
```text
~/projects/i3tui                    
  crates/        12   2026-12-17 20:
  Delete 3 files?                   
                                    
  They'll go to the trash. You can  
  get them back from there.         
                                    
   Delete                           
   Cancel                           
                                    
  target/         -   2026-12-17 21:
  scripts/        6   2026-12-01 09:
```

`Sm`, 60 columns: the 40 wide dialog, centred.

![modal sm](../img/components/modal-sm.svg)

<!-- svg: modal-sm -->
```text
~/projects/i3tui                                            
  crates/        12   2026-12-17 20:14                      
  docs/     Delete 3 files?                                 
  examples                                                  
  build.sh  They'll go to the trash. You can get            
  Cargo.lo  them back from there.                           
  Cargo.to                                                  
  README.m                     Cancel    Delete             
  LICENSE                                                   
  deny.toml   0.4 KB  2026-11-02 16:30                      
  target/         -   2026-12-17 21:40                      
```

`Md`, 100 columns: the 60 wide dialog, with the text wrapped to fit it.

![modal md](../img/components/modal-md.svg)

<!-- svg: modal-md -->
```text
~/projects/i3tui                                                                                    
  crates/        12   2026-12-17 20:14                                                              
  docs/          31   Delete 3 files?                                                               
  examples/       3                                                                                 
  build.sh    1.2 KB  They'll go to the trash. You can get them back from                           
  Cargo.lock 41.2 KB  there.                                                                        
  Cargo.toml  1.9 KB                                                                                
  README.md   2.1 KB                                         Cancel    Delete                       
  LICENSE     1.1 KB                                                                                
  deny.toml   0.4 KB  2026-11-02 16:30                                                              
  target/         -   2026-12-17 21:40                                                              
```

`Lg`, 140 columns: the 90 wide dialog. The text fits on one line.

![modal lg](../img/components/modal-lg.svg)

<!-- svg: modal-lg -->
```text
~/projects/i3tui                                                                                                                            
  crates/        12   2026-12-17 20:14                                                                                                      
  docs/          31   202  Delete 3 files?                                                                                                  
  examples/       3   202                                                                                                                   
  build.sh    1.2 KB  202  They'll go to the trash. You can get them back from there.                                                       
  Cargo.lock 41.2 KB  202                                                                                                                   
  Cargo.toml  1.9 KB  202                                                                       Cancel    Delete                            
  README.md   2.1 KB  202                                                                                                                   
  LICENSE     1.1 KB  2026-11-02 16:30                                                                                                      
  deny.toml   0.4 KB  2026-11-02 16:30                                                                                                      
```

## With other components

A Form inside a Modal, at `Md`: an Input, a Select and a Check, and the buttons at the bottom right.

![modal with form md](../img/components/modal-with-form-md.svg)

<!-- svg: modal-with-form-md -->
```text
~/projects/i3tui                                                                                    
  crates/        12   2026-12-17 20:14                                                              
  docs/          31   2  New server                                                                 
  examples/       3   2                                                                             
  build.sh    1.2 KB  2  Name    ┌────────────────────────────────┐                                 
  Cargo.lock 41.2 KB  2          │ db-primary                     │                                 
  Cargo.toml  1.9 KB  2          └────────────────────────────────┘                                 
  README.md   2.1 KB  2  Region  eu-west-1                               ▾                          
  LICENSE     1.1 KB  2  [x] Back up every night                                                    
  deny.toml   0.4 KB  2                                                                             
  target/         -   2                                   Cancel    Create                          
  scripts/        6   2                                                                             
  tests/         14   2026-12-12 15:10                                                              
  benches/        2   2026-12-03 18:45                                                              
```

A Progress bar and a Spinner, at `Sm`. There's one button, Cancel.

![modal with progress sm](../img/components/modal-with-progress-sm.svg)

<!-- svg: modal-with-progress-sm -->
```text
~/projects/i3tui                                            
  crates/        12   2026-12-17 20:14                      
  docs/   Uploading                                         
  exampl                                                    
  build.  ⠋ 3 of 5 files                                    
  Cargo.  64 %                        12.8 / 20 MB          
  Cargo.                                                    
  README                                   Cancel           
  LICENS                                                    
  deny.toml   0.4 KB  2026-11-02 16:30                      
  target/         -   2026-12-17 21:40                      
```

At `Xs`, an Alert in the body and an Input under it, the buttons stacked.

![modal with alert xs](../img/components/modal-with-alert-xs.svg)

<!-- svg: modal-with-alert-xs -->
```text
~/projects/i3tui                    
  crates/        12   2026-12-17 20:
  Rename                            
                                    
  ┃ ERROR  Name already taken       
  ┌──────────────────────────────┐  
  │ build.sh                     │  
  └──────────────────────────────┘  
                                    
  Rename                            
  Cancel                            
                                    
  tests/         14   2026-12-12 15:
  benches/        2   2026-12-03 18:
```

## Keys

| keys | does |
|---|---|
| `Tab`, `Shift+Tab` | the next, previous button |
| `Enter` | press the focused button |
| `Esc` | cancel (the first button's answer) |
| `y`, `n` | yes, no, when the answers are `Answer::Yes` and `Answer::No` |

A click on a button presses it. Focus stays in the modal while it's open, and goes back where it was when it closes.

:::{admonition} Not built yet
:class: planned
`$mod+Shift` with `h`, `j`, `k` or `l`, moving it a cell, `$mod+Shift+c`, centring it again, and `:`, the command line with this component's commands first, aren't built yet.
:::

## Events

| callback | gets | when |
|---|---|---|
| `on_answer` | `T` | a button was pressed |
| `on_move` | `(x, y)` | it was dropped somewhere new |

:::{admonition} Not built yet
:class: planned
`on_move` comes with moving it, and isn't built yet.
:::

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `dialog`.
