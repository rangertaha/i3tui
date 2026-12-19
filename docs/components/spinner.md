# Spinner

A small animated glyph that says work is going on.

## Example

![Spinner drawn in the i3tui theme](../img/components/spinner.svg)

```text
⠋ Fetching branches…
```

```rust
# use i3tui::components::Spinner;
# use i3tui::theme::Variant;
# let _ =
Spinner::new().label("Fetching branches…").variant(Variant::Primary)
# ;
```

![Drawn by the code](../img/shots/component-spinner.svg)

## Variants

Every variant takes its colour from the theme's palette. Each one also has a word, so it reads the same with no colour.

| variant | word | use it for |
|---|---|---|
| `Variant::Primary` | none, bold | the main thing on the screen |
| `Variant::Secondary` | none | something that matters less |
| `Variant::Success` | `DONE` | done, saved, healthy |
| `Variant::Danger` | `ERROR` | failed, removed, can't undo |
| `Variant::Warning` | `WARNING` | needs a look |
| `Variant::Info` | `INFO` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

With `NO_COLOR` set, the word stays and the border weight carries the rest.

The colour of each variant:

![spinner variants](../img/components/spinner-variants.svg)

<!-- svg: spinner-variants -->
```text
⠋ Primary
⠋ Secondary
⠋ Success
⠋ Danger
⠋ Warning
⠋ Info
```

The three styles, as frames in turn:

![spinner styles](../img/components/spinner-styles.svg)

<!-- svg: spinner-styles -->
```text
Braille  ⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏
Line     | / - \
Dots     ⣾ ⣽ ⣻ ⢿ ⡿ ⣟ ⣯ ⣷
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.label(s)` | `impl Into<String>` | none | after the glyph |
| `.style(s)` | `SpinnerStyle` | `Braille` | `Braille`, `Line` (`|/-\\`, ASCII), `Dots` |
| `.interval(d)` | `Duration` | `80 ms` | time per frame |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive
It's one cell plus its label, and it looks the same at every size. The label is cut with `…` when there's no room, and the glyph always stays. Here it is in a status line at two widths.

`Xs`, 36 columns.

![spinner xs](../img/components/spinner-xs.svg)

<!-- svg: spinner-xs -->
```text
┌─ Git ────────────────────────────┐
│ * main                           │
│   feature/tabs                   │
│                                  │
│ ⠋ Fetching branches from origi…  │
└──────────────────────────────────┘
```

`Md`, 100 columns.

![spinner md](../img/components/spinner-md.svg)

<!-- svg: spinner-md -->
```text
┌─ Git ────────────────────────────────────────────────────────────────────────────────────────────┐
│ * main                                                                                           │
│   feature/tabs                                                                                   │
│                                                                                                  │
│ ⠋ Fetching branches from origin/main and 3 other remotes…                                        │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

The `Sm` and `Lg` pictures would be the same, with more or less of the label.

## With other components

In a Button, while a form saves, at `Xs`. The button's label changes and its block stays Tron cyan. The Card around it holds an Input.

![spinner with button xs](../img/components/spinner-with-button-xs.svg)

<!-- svg: spinner-with-button-xs -->
```text
┌─ New server ─────────────────────┐
│ Name                             │
│ ┌──────────────────────────────┐ │
│ │ db-primary                   │ │
│ └──────────────────────────────┘ │
│                                  │
│             Cancel   ⠋ Creating  │
└──────────────────────────────────┘
```

In a Card's title and in its status bar, at `Md`, beside a List group.

![spinner with card md](../img/components/spinner-with-card-md.svg)

<!-- svg: spinner-with-card-md -->
```text
┌─ Branches ────────────────────────────────────────────────────────────────────────── ⠋ fetching ─┐
│▌ main                    origin/main                                                             │
│  feature/tabs            2 ahead                                                                 │
│  fix/scroll-lag          1 behind                                                                │
│  release/0.4             up to date                                                              │
│ ⠋ Fetching 3 remotes…                                                                hjkl ⏎ / v  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

In a Modal with a Progress bar and a Cancel button, at `Lg`.

![spinner with modal lg](../img/components/spinner-with-modal-lg.svg)

<!-- svg: spinner-with-modal-lg -->
```text
~/projects/i3tui                                                                                                                            
  crates/        12   2026-12-17 20:14                                                                                                      
  docs/          31   2026-12-17 21:02  ┌─ Pushing main ───────────────────────────────────────────┐                                        
  examples/       3   2026-12-16 18:22  │                                                          │                                        
  build.sh    1.2 KB  2026-12-17 09:31  │ ⠋ Sending objects to origin…                             │                                        
  Cargo.lock 41.2 KB  2026-12-17 10:02  │ 64 %                                        12.8 / 20 MB │                                        
  Cargo.toml  1.9 KB  2026-12-17 11:40  │                                                          │                                        
  README.md   2.1 KB  2026-12-17 12:05  │                                                  Cancel  │                                        
  LICENSE     1.1 KB  2026-11-02 16:30  └──────────────────────────────────────────────────────────┘                                        
  deny.toml   0.4 KB  2026-11-02 16:30                                                                                                      
  target/         -   2026-12-17 21:40                                                                                                      
```

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

The label says what's happening. With `I3TUI_REDUCED_MOTION=1` the glyph stays still. A spinner asks the kernel for a timer only while it's on screen, so a hidden spinner costs nothing.

## Made from

ctm-widgets' `spinner`.
