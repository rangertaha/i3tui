# Key cap

Keys drawn as small key shapes. `Ctrl+s` becomes a chip for `Ctrl`, a `+`, and a chip for `s`. It's for help, hints and docs, anywhere you tell someone what to press.

## Example

![Key caps drawn in the i3tui theme](../img/components/kbd.svg)

```text
┌─ shortcuts ──────────────────────────────────────────────────────────┐
│ DOES                  KEYS                     WRITTEN AS            │
│                                                                      │
│ Save the file          Ctrl  +  s              Ctrl+s                │
│ Split right            Alt  +  b               $mod+b                │
│ Go to the top          g    g                  g g                   │
│ Open the picker        Alt  +  Space    Space  $mod+Space Space      │
│ Quit                   :    q    ⏎             : q Enter             │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::{Card, Kbd};
# use i3tui::kernel::Element;
# fn shortcuts() -> Element {
Card::new().title("shortcuts")
    .child(Kbd::new("Ctrl+s"))
    .child(Kbd::new("$mod+b"))
    .child(Kbd::new("g g"))
    .child(Kbd::new("$mod+Space Space"))
    .child(Kbd::new(": q Enter"))
# .into()
# }
```

Drawn by the code, each row a line of text with its keys:

![Drawn by the code](../img/shots/component-kbd.svg)

The pictures draw `$mod` as `Alt`, with the default `$mod`. See [`$mod`](#mod) for the other ways.

## Parts

- **Cap**: one key as a chip, a single-colour block in a muted shade with the key's name in text colour. It has a space of padding each side, so `s` is three cells wide.
- **Plus**: `+` between the caps of a chord, in muted text, with a space each side. Keys you hold together.
- **Gap**: two spaces between the steps of a sequence. Keys you press one after another.
- **No border**: a cap is a chip, not a box, so `.border(Border::None)` changes nothing, and it never takes focus. A panel full of caps follows [Borders on or off](../customize/look.md#borders-on-or-off) like any other component.

The caps are one row tall, so they sit in a line of text without changing its height. They're chips, not boxes, because borders only go around components.

## Writing a key

Write keys the way the keymap files do. `Kbd::new` reads one binding:

| you write | it draws | means |
|---|---|---|
| `Ctrl+s` | `Ctrl + s` | hold `Ctrl`, press `s` |
| `Ctrl+Shift+s` | `Ctrl + Shift + s` | hold both, press `s` |
| `g g` | `g  g` | press `g`, then `g` |
| `$mod+Space l h` | `Alt + Space  l  h` | the leader, then `l`, then `h`, with the default `$mod` |
| `Ctrl+a r` | `Ctrl + a  r` | a prefix, then `r` |
| `Enter`, `Esc`, `Tab` | `⏎`, `Esc`, `⇥` | the key by that name |

Names are `Ctrl`, `Alt`, `Shift`, `Super`, `Space`, `Enter`, `Esc`, `Tab`, `Backspace`, `Up`, `Down`, `Left`, `Right`, `F1` to `F12`, and any single character. `Enter`, `Tab`, `Backspace` and the arrows draw as symbols, `⏎ ⇥ ⌫ ↑ ↓ ← →`, since those are short and everyone knows them. `.symbols(false)` spells them out. `Shift+h` is drawn as written. It isn't turned into `H`, since a vim `H` and `Shift+h` are the same key press and the keymap says which one it means.

:::{admonition} Not built yet
:class: planned
`Kbd::action`, a cap read from the keymap, isn't built yet. Write the binding with `Kbd::new` for now.
:::

To show what a key does right now, ask the keymap and not your own text: `Kbd::action("split-h")` draws whatever `split-h` is bound to, so it's never out of date when someone rebinds it. An action with more than one binding draws the first, and `Kbd::action("split-h").all()` draws them all with `or` between. An action with no binding draws `unbound` in muted text, which is a reminder and not an error.

## `$mod`

`$mod` is set by the config, and nobody should have to know what it is. A cap shows what it is today: `Alt` by default, `Super` or whatever the config says, or its prefix. The app says which with a `Provider` of `ModKey::new("Super")`, and every cap under it follows.

```rust
# use i3tui::components::{Kbd, ModKey};
# use i3tui::kernel::{Element, Provider};
# fn help() -> Element {
Provider::new(ModKey::new("Ctrl+a"))
    .child(Kbd::new("$mod+Shift+h"))   // Ctrl + a, then Shift + h
# .into()
# }
```

![kbd mod](../img/components/kbd-mod.svg)

<!-- svg: kbd-mod -->
```text
┌─ $mod as it is set ──────────────────────────────────────────────────┐
│ SET                 WRITTEN         DRAWN                            │
│                                                                      │
│ set $mod Alt        $mod+Shift+h     Alt  +  Shift  +  h             │
│ set $mod Super      $mod+Shift+h     Super  +  Shift  +  h           │
│ set $mod Ctrl+a     $mod+Shift+h     Ctrl  +  a     Shift  +  h      │
│ set $mod Ctrl+a     $mod+r           Ctrl  +  a     r                │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

A prefix, like tmux's, is a chord pressed first, so it draws as its own step: `$mod+Shift+h` with `set $mod Ctrl+a` is `Ctrl + a`, then `Shift + h`. The picture shows the four ways.

:::{admonition} Not built yet
:class: planned
Pointing at a cap to see what `$mod` is isn't built yet.
:::

Pointing at a cap that came from `$mod` says `$mod is Alt` in the bar, for anyone who wrote the config and wonders why the help has changed.

## Chords and sequences

A chord is keys held together, and `+` joins them. A sequence is keys pressed one after another, and a gap separates them. A leader key is a sequence that starts with the leader, so `$mod+Space l h` is the chord `Alt + Space`, with the default `$mod`, then `l`, then `h`.

While someone is partway through a sequence, the caps for the keys already pressed are lit, Tron cyan with dark text, and the line says so in words. It's the leader panel and the sequence hints in the chrome that do this.

![kbd pending](../img/components/kbd-pending.svg)

<!-- svg: kbd-pending -->
```text
┌─ keys ───────────────────────────────────────────────────────────────┐
│ g pressed, waiting for the next key                                  │
│                                                                      │
│  g    g     top                                                      │
│  g    e     end                                                      │
│  g    d     definition                                               │
│                                                                      │
│ Esc cancels  ·  it cancels itself after 1.5 seconds                  │
└──────────────────────────────────────────────────────────────────────┘
```

The lit cap isn't the only sign. The words `g pressed, waiting for the next key` say it, so it reads with no colour. `Esc` cancels, and so does waiting 1.5 seconds.

## Where it's used

- **Help** in the chrome draws the keys of every command as caps, read from the keymaps as they are.
- **The menu and the picker** show each item's key at the right.
- **The leader panel** shows what the next key does.
- **Docs and tooltips**, anywhere a line of text says what to press.
- **Bars**: see below.

A bar is already a shaded band, and a chip is a shade on a shade, so it wouldn't show. In a bar, keys are drawn bare, as muted symbols like `hjkl ⏎ /`, and only at `Md` and wider. That's `.bare(true)`, and the bars set it themselves. Everywhere else, keys are caps.

## Variants

It takes no variant. The cap's colour is one muted shade, so a help screen full of them stays quiet. The picture shows the kinds:

![kbd variants](../img/components/kbd-variants.svg)

<!-- svg: kbd-variants -->
```text
┌─ kinds ──────────────────────────────────────────────────────────────┐
│                                                                      │
│ caps         Ctrl  +  s                       Kbd::new("Ctrl+s")     │
│ compact      Ctrl+s                           .compact(true)         │
│ bare         Ctrl+s                           .bare(true)            │
│ pressed      Ctrl  +  s                       .lit(true)             │
│ sequence     g    g                           Kbd::seq("g g")        │
│ symbols      ⏎    ⇥    ⌫    ↑                 .symbols(true)         │
│ words        Enter    Tab    Backspace    Up  .symbols(false)        │
└──────────────────────────────────────────────────────────────────────┘
```

- **Caps**: the default, a chip for each key.
- **Compact**: one chip for the whole chord, `Ctrl+s`, for narrow places. It's chosen by itself at `Xs`, and when a row is too wide for separate caps.
- **Bare**: no chip, muted text, for bars.
- **Pressed**: the chip lit in Tron cyan with dark text, for a key being pressed or already pressed in a sequence. It's decoration, never the only sign. A help screen that lights a key says so in words too.
- **Symbols or words**: `⏎` or `Enter`. Symbols are the default, and `.symbols(false)` is for fonts without them.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Kbd::new(s)` | `impl Into<String>` | | the binding to draw, a chord, or a sequence with spaces |
| `Kbd::seq(s)` | `impl Into<String>` | | the same, said where a sequence reads better |
| `.compact(b)` | `bool` | `false` | one chip for each chord |
| `.bare(b)` | `bool` | `false` | muted text with no chip, for bars |
| `.lit(b)` | `bool` | `false` | the chip lit, for a pressed key |
| `.symbols(b)` | `bool` | `true` | `⏎ ⇥ ⌫` and arrows, or the words |
| `.clickable(b)` | `bool` | `false` | a click sends `KbdClicked` |

Plus the [common options](../kernel/composition.md#common-options). `ModKey::new(s)` in a `Provider` says what `$mod` is, `Alt` by default.

:::{admonition} Not built yet
:class: planned
`Kbd::action(name)` and `.all()`, caps read from the keymap with every binding, aren't built yet.
:::

It isn't a container you move, so it has no `.draggable`. The panel it's in is, and the panel moves with `$mod+Shift+hjkl`.

## Responsive

It's inline, so it never lays itself out. A parent decides where it goes. What changes is how it's drawn, and so the help screen in these pictures changes with the width.

`Xs`, 36 columns: compact, one chip a chord, and one column.

![kbd xs](../img/components/kbd-xs.svg)

<!-- svg: kbd-xs -->
```text
                                    
                                    
   KEYS                             
   Split right             Alt+b    
   Save                   Ctrl+s    
   Top                    g    g    
   Picker     Alt+Space    Space    
   Quit              :    q    ⏎    
   Help                        ?    
                                    
                                    
```

`Sm`, 60 columns: separate caps with a `+` between, and a muted column that says how each key is written in the config.

![kbd sm](../img/components/kbd-sm.svg)

<!-- svg: kbd-sm -->
```text
                                                            
                                                            
   KEYS                                                     
                                                            
   Split right   Alt  +  b                $mod+b            
   Split down    Alt  +  v                $mod+v            
   Save          Ctrl  +  s               Ctrl+s            
   Top           g    g                   g g               
   Picker        Alt  +  Space    Space   $mod+Space Space  
   Quit          :    q    ⏎              : q Enter         
   Help          ?                        ?                 
                                                            
                                                            
```

`Md`, 100 columns: two columns of rows.

![kbd md](../img/components/kbd-md.svg)

<!-- svg: kbd-md -->
```text
                                                                                                    
                                                                                                    
   KEYS                                                                                             
                                                                                                    
   Split right       Alt  +  b                      Save               Ctrl  +  s                   
   Split down        Alt  +  v                      Go to the top      g    g                       
   Close pane        Alt  +  q                      Open the picker    Alt  +  Space    Space       
   Full screen       Alt  +  f                      Quit               :    q    ⏎                  
   Next pane         Alt  +  l                      Help               ?                            
                                                                                                    
                                                                                                    
```

`Lg`, 140 columns: three columns, with a name for each group.

![kbd lg](../img/components/kbd-lg.svg)

<!-- svg: kbd-lg -->
```text
                                                                                                                                            
                                                                                                                                            
   KEYS                                                                                                                                     
                                                                                                                                            
   PANES                                         FILES                                         MOVE                                         
   Split right      Alt  +  b                    Save             Ctrl  +  s                   Top              g    g                      
   Split down       Alt  +  v                    Open             Ctrl  +  o                   Bottom           G                           
   Close pane       Alt  +  q                    Picker           Alt  +  Space    Space       Next pane        Alt  +  l                   
   Full screen      Alt  +  f                    Find             /                            Command line     :                           
                                                                                                                                            
                                                                                                                                            
                                                                                                                                            
```

A row that doesn't fit its column drops to compact caps by itself, and then to bare muted text.

## With other components

A [List](list.md) in a [Card](card.md), with the keys at the right of each row, at `Sm`. The selected row has its `▌` and the caps keep their shade.

![kbd with list sm](../img/components/kbd-with-list-sm.svg)

<!-- svg: kbd-with-list-sm -->
```text
┌─ layout ─────────────────────────────────────────────────┐
│                                                          │
│  Split right               Alt  +  b                     │
│▌ Split down                Alt  +  v                     │
│  Close pane                Alt  +  q                     │
│  Full screen               Alt  +  f                     │
│  Save layout               Alt  +  Space    l    s       │
│ 2 of 5                                                   │
└──────────────────────────────────────────────────────────┘
```

The chrome's [help](chrome.md) at `Md`, floating over the panes as a Tron panel, with the match lit. The keys at the bottom, `⏎ run` and `Esc close`, are bare since they're part of the panel's own bar.

![kbd with help md](../img/components/kbd-with-help-md.svg)

<!-- svg: kbd-with-help-md -->
```text
  test result: ok. 48 passed; 0 failed                                                              
  ~/pr                                                                                              
  12:0   help                                                                                       
  12:0   / split                                                                   2 of 214         
  test                                                                                              
  ~/pr   split horizontal                         tiling           Alt  +  Space    l    h          
  12:0   split vertical                           tiling           Alt  +  Space    l    v          
  12:0                                                                                              
  test                                                                                              
  ~/pr                                                                                              
  12:0   ⏎ run                                                                  Esc close           
  12:0                                                                                              
  test result: ok. 48 passed; 0 failed                                                              
  ~/projects/i3tui $                                                                                
```

A [Dialog](dialog.md) at `Xs`. Under each button, the key that answers it.

![kbd with modal xs](../img/components/kbd-with-modal-xs.svg)

<!-- svg: kbd-with-modal-xs -->
```text
  AAPL   Apple     188.77           
                                    
  Delete 3 files?                   
                                    
  They go to the trash.             
                                    
   Cancel   Delete                  
    Esc        ⏎                    
                                    
                                    
                                    
  NVDA   Nvidia    120.63           
```

## Keys

None. A cap shows a key, it doesn't take one, and it never has the focus or sits in the tab order.

## Mouse

A click does nothing unless `.clickable(true)` is set. Then it sends `KbdClicked` with the binding, and your app does what the key would, which helps on a touch screen or a remote session with no keyboard, and a hint bar becomes a row of buttons.

:::{admonition} Not built yet
:class: planned
Pointing at a cap that came from `$mod` to see what `$mod` is, and a click sending the key to the focused container by itself, aren't built yet.
:::


## Events

| event | carries | when |
|---|---|---|
| `KbdClicked` | `keys` | a `.clickable(true)` cap was clicked |

Only built when something listens, like every component's events. There's nothing to stream and nothing to send as a context. A cap shows what the keymap says and is drawn again when the keymap, `$mod` or the theme changes.

## Accessibility

A cap is its key's name as text, so it reads with no colour, and the screen reader gets it as words: `Control plus S`, `G, then G`, `Alt plus Shift plus L`. An unbound action says `unbound`. A pressed cap is lit and also named in the line around it, so the colour is never the whole message.

## Made from

ctm's chrome, where the help, the menu, the picker and the leader panel draw their keys.
