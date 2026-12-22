# QR code

A QR code drawn with half blocks, two modules to a cell. It's for what you'd rather scan than type: pairing a phone, sharing a link, setting up two-factor. When the pane is too small to scan, it says so in words and draws nothing.

## Example

![QR code drawn in the i3tui theme](../img/components/qr-code.svg)

```text
┌─ pair phone ─────────────────────────────────────────────────────────┐
│█████████████████████████████████                                     │
│█████████████████████████████████                                     │
│████ ▄▄▄▄▄ █  ▀▄█▄ █▄█ ▄▄▄▄▄ ████   Pair your phone                   │
│████ █   █ █▀▄▄█▀▀▄▄▀█ █   █ ████                                     │
│████ █▄▄▄█ ██▀▀▄   ▀▀█ █▄▄▄█ ████   Open the camera app and point     │
│████▄▄▄▄▄▄▄█▄█ █▄█▄▀ █▄▄▄▄▄▄▄████   it at the code.                   │
│████▄█▀  ▄▄█▄ █▀▀ ██▄▀▄█ ▄▀ ▀████                                     │
│████▀▀▀ ▄▀▄▄▀▄ ▀ ▄█▄  ▄█▄█▄▀█████   https://i3.dev/p/7Q2K9M           │
│████  ▄ █ ▄▀█▄ ▄ ██▄ ▀██ ▄ ▄▀████                                     │
│████ █▀▀▀▀▄▄  █▀ ▄ ▄▄▄      █████   level M  ·  25 x 25 modules       │
│██████▄█▄▄▄█ ▀█▄█▀ █▄█ ██▀▄▄ ████   expires in 4:12                   │
│████ ▄▄▄▄▄ ██▄▄  ▀▄ ▄▄▄██ ▄█ ████                                     │
│████ █   █ █▀▀▄█▄▄▄ ████▀▄█▄█████                                     │
│████ █▄▄▄█ █▀▄█ ▄▄█▀▄ █ ██▀ █████    Copy   Save   Done               │
│████▄▄▄▄▄▄▄██▄█▄█▄███▄█▄▄█▄█▄████                                     │
│█████████████████████████████████                                     │
│█████████████████████████████████                                     │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use std::time::Duration;
# use i3tui::components::qr::{Level, Qr, QrExpired};
# use i3tui::kernel::{Element, Handled};
# fn refresh_pairing() {}
# fn pair() -> Element {
Element::from(
    Qr::new("https://i3.dev/p/7Q2K9M")
        .level(Level::M)
        .caption("Pair your phone\nOpen the camera app and point it at the code.")
        .expires(Duration::from_secs(5 * 60)),
)
.on::<QrExpired>(|_| { refresh_pairing(); Handled::No })
# }
```

Drawn by the code, focused:

![Drawn by the code](../img/shots/component-qr-code.svg)

`Level`, `Invert` and the events live in `i3tui::components::qr`, since a log's `Level` has the short name.

## Parts

The code, with its quiet zone, and a caption you choose.

- **Finder squares**: the three big squares in the corners. A phone finds the code by them.
- **Modules**: the small squares that hold the data. Each is one column wide and half a row tall, which is close to square in most fonts, because a cell is about twice as tall as it is wide. A `▀`, `▄` or `█` holds two of them, one above the other.
- **Quiet zone**: four modules of empty border all round. A scanner needs it to tell where the code stops, so it's drawn even when it looks like wasted room.
- **Caption**: one or two lines under or beside the code, in your words. Anything else in the pane, like buttons or a countdown, comes from other components around it.
- **No border**: with `.border(Border::None)` the code's name goes to its parent's top line or its bar. It has no rows to pick, so focus shows by the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

A code is `17 + 4 x version` modules each way. Version 1 is 21 x 21 and version 2 is 25 x 25. The quiet zone adds eight, so a version 2 code takes 33 columns and 17 rows. The rows come out odd, so the last half row is quiet zone too.

## Light on dark, and why

A QR code is dark modules on a light ground. Scanners expect that. Many phone cameras read a light code on a dark ground too, but not all do, and some read it as a different, wrong code. On a dark terminal a code drawn the obvious way, in light characters on the dark ground, is exactly that inverted one.

So the code is drawn the way a printed one looks. The light parts, the quiet zone included, are filled with a light colour, and the dark modules are the terminal's own ground showing through. It's a light square sitting on the dark screen, the same on every dark theme. The light colour is fixed, not themed, because contrast is what makes it scan.

On a light terminal theme the ground is already light, so the code is drawn with dark modules instead. `.invert(Invert::Auto)` picks by the theme's ground, which is the default. `Always` and `Never` force it, for a theme the app can't tell.

## Error correction

A code carries extra data so it still reads when part of it is hidden or dirty. You choose how much. More correction means a bigger code for the same text.

| level | can be lost | use it for |
|---|---|---|
| `L` | 7 % | a clean screen, close up, when you want the smallest code |
| `M` | 15 % | the default |
| `Q` | 25 % | a screen with glare or fingerprints |
| `H` | 30 % | a code that's printed, or read from across a room |

![qr levels](../img/components/qr-levels.svg)

<!-- svg: qr-levels -->
```text
┌─ level M ───────────────────────┐┌─ level H ─────────────────────────────┐
│█████████████████████████████████││█████████████████████████████████████  │
│█████████████████████████████████││█████████████████████████████████████  │
│████ ▄▄▄▄▄ █  ▀▄█▄ █▄█ ▄▄▄▄▄ ████││████ ▄▄▄▄▄ ████▄▄ ██▀█▄ ▄█ ▄▄▄▄▄ ████  │
│████ █   █ █▀▄▄█▀▀▄▄▀█ █   █ ████││████ █   █ █▀ █ █▀▀▀█▀▄ ██ █   █ ████  │
│████ █▄▄▄█ ██▀▀▄   ▀▀█ █▄▄▄█ ████││████ █▄▄▄█ █  █████▀  █▄▄█ █▄▄▄█ ████  │
│████▄▄▄▄▄▄▄█▄█ █▄█▄▀ █▄▄▄▄▄▄▄████││████▄▄▄▄▄▄▄█ ▀ ▀▄▀ ▀▄▀▄▀▄█▄▄▄▄▄▄▄████  │
│████▄█▀  ▄▄█▄ █▀▀ ██▄▀▄█ ▄▀ ▀████││█████▀▀ ▀█▄▄  ▀▄█ █▀██▄ ▄▄ █▀█▀▄▄████  │
│████▀▀▀ ▄▀▄▄▀▄ ▀ ▄█▄  ▄█▄█▄▀█████││█████▄▄ ██▄█▄ ██▀▄█ █▀█▀ █ ▀█▀  █████  │
│████  ▄ █ ▄▀█▄ ▄ ██▄ ▀██ ▄ ▄▀████││█████▀▄▀▄▄▄▄ █▄█▀▄▀█▀▄▄▄▄  ▀▀ █ ▄████  │
│████ █▀▀▀▀▄▄  █▀ ▄ ▄▄▄      █████││████▄▄▄▄▄▄▄▄█▀▄█▀  ▄ ▀▄ █ ▀▀ █▄█▀████  │
│██████▄█▄▄▄█ ▀█▄█▀ █▄█ ██▀▄▄ ████││█████ █▄ █▄ █ ▄▄▄▄▄▄▄ ▀▄ ▀▄ █▄█ ▀████  │
│████ ▄▄▄▄▄ ██▄▄  ▀▄ ▄▄▄██ ▄█ ████││████▀   ▄▄▄▄██ ▀▄▄▀ ▀  ▄▄▄ ▀ ▄▄ ▄████  │
│████ █   █ █▀▀▄█▄▄▄ ████▀▄█▄█████││██████▄█▄▄▄█▀█▀▄ █▀▀█  █▄█ █▀▀   ████  │
│████ █▄▄▄█ █▀▄█ ▄▄█▀▄ █ ██▀ █████││████ ▄▄▄▄▄ ██▄▀██▀ ▄█ ▄▄▄▄▄ ▀ ▄ █████  │
│████▄▄▄▄▄▄▄██▄█▄█▄███▄█▄▄█▄█▄████││████ █   █ ██▀ ▀█ █ ▀▄█▀█▀██▄▄▄▄ ████  │
│█████████████████████████████████││████ █▄▄▄█ █▀█▄ █  ▀▀██▄▀ ▄██ █ ▀████  │
│█████████████████████████████████││████▄▄▄▄▄▄▄█▄▄▄████▄▄█████▄█▄█▄██████  │
│ 25 x 25  ·  15 % can be lost    ││█████████████████████████████████████  │
│ the default                     ││█████████████████████████████████████  │
│                                 ││29 x 29  ·  30 % can be lost           │
└─────────────────────────────────┘└───────────────────────────────────────┘
```

The same link at `M` and at `H`. The `H` code has more modules, so it's bigger. It's the smallest version that holds the text at that level, and `.min_version(v)` makes it bigger still.

How much text fits depends on the level. At version 2 it's 32 bytes at `L`, 26 at `M`, 20 at `Q` and 14 at `H`. The default limit is version 10, 57 x 57, which fits 213 bytes at `M` and takes 65 columns by 33 rows. Past that the pane says `TOO LONG` and draws nothing. Raise the limit with `.max_version(v)` if you have the room.

## Too small to scan

A code that's squeezed, scaled or cut off doesn't scan, and one that almost scans is worse than none. So the code is drawn whole at its size, or not at all. When the pane is smaller than the code needs, it says so in words:

![qr small](../img/components/qr-small.svg)

<!-- svg: qr-small -->
```text
┌─ pair phone ───────────────────────────────────┐
│                                                │
│ TOO SMALL                                      │
│ This code needs 33 x 17 cells.                 │
│ This pane has 48 x 7.                          │
│                                                │
│ Make the pane bigger, or press z.              │
│                                                │
└────────────────────────────────────────────────┘
```

It says how many cells the code needs and how many the pane has. Colour isn't the message: `TOO SMALL` and `TOO LONG` are words.

:::{admonition} Not built yet
:class: planned
`z`, the code over the whole screen, and the double size it uses there, aren't built yet.
:::

`z` opens the code over the whole screen, which is usually enough. When the screen is too small as well, the message says that.

A code is drawn at one of two sizes. Single size is one column by half a row to a module. Double size is two columns by one row, which is twice as big each way, so a version 2 code takes 66 columns by 33 rows. The full-screen view uses double size when the screen has the room and single size when it doesn't.

## What to use it for

| use | what's in the code |
|---|---|
| pairing a phone or another device | a link with a one-time token, with `.expires(d)` so an old one stops |
| sharing a link or a file | a URL on the local network, as `i3tui share` does |
| two-factor setup | an `otpauth://` link; show the key as text too, for people with no camera |
| joining Wi-Fi | `WIFI:T:WPA;S:name;P:password;;` |
| a contact or a place | a vCard or a `geo:` link |

![qr totp](../img/components/qr-totp.svg)

<!-- svg: qr-totp -->
```text
┌─ two-factor setup ───────────────────────────────────────────────────┐
│█████████████████████████████████████████████                         │
│█████████████████████████████████████████████                         │
│████ ▄▄▄▄▄ █  █▄█▄█▄██▀██▄██ ▄█ ▀█ ▄▄▄▄▄ ████  Set up two-factor      │
│████ █   █ █▀█ ▄▀▄▄ ▀▄▄▀ █▀  ▀█▀▀█ █   █ ████                         │
│████ █▄▄▄█ ██▄▄▀▀  ▄▀▄▀█▄▄███ ▄ ▀█ █▄▄▄█ ████  1  Scan the code       │
│████▄▄▄▄▄▄▄█▄█ █▄▀ ▀▄▀▄▀ █▄▀ ▀▄█ █▄▄▄▄▄▄▄████  2  Type the 6 digits   │
│██████▀▀ ▀▄ █▄ ▄▀▄▄█▄▀██▀▀█▄█▀█ ▀▀▄ ▀█▄ ▄████     it shows            │
│████▄██ ▄ ▄▄  ▄▀ █▄▀ ▀▀▀▄█▀▄▀▀▄ ▄█▀█▀▄▄ ▄████                         │
│████▀█ █▀█▄  ▄█▀█ ▀▀ ██ ▀ ▄███▀  ▄▄▀▀█▀▄▄████                         │
│█████▄▀███▄▄▀▄██ █▀ ▀  ▀ ██ █▀▀▄▀▀▄▄  ██ ████  No camera? Type this:  │
│████  ▀▄▄ ▄▄▄▄      ▄▄▀▄ ▄▄█  ▄▄▀ ▄ ▀ █▄▀████  JBSW Y3DP EHPK 3PXP    │
│████▀█▀▀█ ▄ █▄  █▀█ ▄▄█▄ ▀▀▄ ▀█▀█ ▀▀▄▄▄▄█████                         │
│████▄█ ▄▀█▄ █ ▀▄ ▄▄▀█ ▀▀▄▄▀     █████▀▀ ▀████                         │
│████▀█▄█▄ ▄█▄▄█▄ ▀▀▄▄▄▀▄███ ▄  ▄▄█   █ ▄ ████  level M  ·  37 x 37    │
│████ ▀ ███▄▄▀▀▄ ▀▀ █ ▀█▀█ █▄▄▀ ▄▀▀▄▄ ▄▄▀ ████                         │
│████ ▀ ▄ ▄▄▀▄▄███▄ █ ▀▄ ▄▀▀▀▄█ ▄▄▄ ▀▀▄█▀▄████                         │
│████▄█▄▄██▄█ █▄▄▀█ █ ▀▄ ▀█▄▀▀  █▄█ █▀▄▄ ▀████                         │
│████ ▄▄▄▄▄ █  ▀▀▄ ██ ▄ ▀ ▀▀▀▄▄     ▀█  ▀ ████   Copy key              │
│████ █   █ █▄▀██▄▄██ ▀▄█▀ █▀▄█  █ █▀ ▀▀▄▀████                         │
│████ █▄▄▄█ ███ ▄ ▄█ ▀ ▄ █▄██▄ ▀███ ▀█▄ █ ████   Done                  │
│████▄▄▄▄▄▄▄█▄▄█▄▄██▄█▄▄█▄▄█▄█▄█▄█▄█▄▄▄█▄▄████                         │
│█████████████████████████████████████████████                         │
│█████████████████████████████████████████████                         │
└──────────────────────────────────────────────────────────────────────┘
```

A two-factor code is a secret. The terminal keeps what it draws in its scrollback, so give the code `.secret(true)`: it clears when the pane loses focus and after `.expires(d)`, and shows `HIDDEN` and the key to press until you ask for it again. It's never written to a log, and it only goes out as `QrCopied` when you press `c`.

## Live

:::{admonition} Not built yet
:class: planned
A code fed by a source, `.expose`, and `.from_context` aren't built yet. Give the Qr new text and it draws the new code.
:::

A code that changes, like a pairing code that rotates every few minutes, takes its text from a source, and `expires` draws the countdown and replaces the code when it runs out. A line from a source sets the data:

```text
{"data":"https://i3.dev/p/H4X1WQ","level":"M","expires_s":300}
```

```rust,compile_fail
Qr::new("")
    .source(pairing_tokens)     // JSON lines like the one above
    .expose("pair")
```

With `.expose(name)` a program outside the app can set the data and read what happens to it through the control socket: `i3tui set pair data "https://..."`, `i3tui stream pair events`. A new line is drawn at the next frame, however many arrive, so a fast source never queues work.

### Context

It doesn't send an FDC3 context, since a code isn't something you pick. It can follow one: `.from_context(|ctx| ...)` turns a context arriving on its channel into the text to show, so picking a contact in a table can show that contact's card ([FDC3](../fdc3/index.md)).

## Variants

It takes no variant. The modules are dark and the ground is light, and that doesn't change with the theme, so that every phone can read it. What changes is the level, the version, and whether it's inverted for a light terminal.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Qr::new(data)` | `impl Into<String>` | | the text in the code |
| `.level(l)` | `Level` | `M` | error correction: `L`, `M`, `Q`, `H` |
| `.min_version(v)` | `u8` | smallest that fits | make the code bigger than it has to be |
| `.max_version(v)` | `u8` | `10` | the biggest code it will draw; past it, `TOO LONG` |
| `.quiet(n)` | `u8` | `4` | modules of quiet zone; the spec says four, and less may not scan |
| `.invert(i)` | `Invert` | `Auto` | `Auto`, `Always`, `Never`, for a light or dark terminal |
| `.caption(s)` | `impl Into<String>` | none | the text beside or under the code |
| `.secret(b)` | `bool` | `false` | hide on blur and after the timeout, show on a key |
| `.expires(d)` | `Duration` | none | counts down, then says `EXPIRED` and emits `QrExpired` |
| `.title(s)` | `impl Into<String>` | none | the name in its top line |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
`.source(s)`, `.from_context(f)`, `.expose(name)` and `.draggable(b)` aren't built yet.
:::

## Responsive

The code is drawn at the size it takes. It never shrinks, so what changes with the width is what's around it: the caption, the buttons and the facts. Below the code's own width the message replaces it.

`Xs`, 36 columns: the code fills the pane and a caption goes under it. A version 2 code is 33 columns, so it just fits. A bigger code says `TOO SMALL` at this width, so keep the link short or open it with `z`.

![qr xs](../img/components/qr-xs.svg)

<!-- svg: qr-xs -->
```text
┌─ pair ───────────────────────────┐
│█████████████████████████████████ │
│█████████████████████████████████ │
│████ ▄▄▄▄▄ █  ▀▄█▄ █▄█ ▄▄▄▄▄ ████ │
│████ █   █ █▀▄▄█▀▀▄▄▀█ █   █ ████ │
│████ █▄▄▄█ ██▀▀▄   ▀▀█ █▄▄▄█ ████ │
│████▄▄▄▄▄▄▄█▄█ █▄█▄▀ █▄▄▄▄▄▄▄████ │
│████▄█▀  ▄▄█▄ █▀▀ ██▄▀▄█ ▄▀ ▀████ │
│████▀▀▀ ▄▀▄▄▀▄ ▀ ▄█▄  ▄█▄█▄▀█████ │
│████  ▄ █ ▄▀█▄ ▄ ██▄ ▀██ ▄ ▄▀████ │
│████ █▀▀▀▀▄▄  █▀ ▄ ▄▄▄      █████ │
│██████▄█▄▄▄█ ▀█▄█▀ █▄█ ██▀▄▄ ████ │
│████ ▄▄▄▄▄ ██▄▄  ▀▄ ▄▄▄██ ▄█ ████ │
│████ █   █ █▀▀▄█▄▄▄ ████▀▄█▄█████ │
│████ █▄▄▄█ █▀▄█ ▄▄█▀▄ █ ██▀ █████ │
│████▄▄▄▄▄▄▄██▄█▄█▄███▄█▄▄█▄█▄████ │
│█████████████████████████████████ │
│█████████████████████████████████ │
│ scan to pair  ·  level M         │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the code at the left, a title, the link without its scheme, and the buttons at the right.

![qr sm](../img/components/qr-sm.svg)

<!-- svg: qr-sm -->
```text
┌─ pair phone ─────────────────────────────────────────────┐
│█████████████████████████████████                         │
│█████████████████████████████████                         │
│████ ▄▄▄▄▄ █  ▀▄█▄ █▄█ ▄▄▄▄▄ ████   Pair your phone       │
│████ █   █ █▀▄▄█▀▀▄▄▀█ █   █ ████                         │
│████ █▄▄▄█ ██▀▀▄   ▀▀█ █▄▄▄█ ████   Point the camera at   │
│████▄▄▄▄▄▄▄█▄█ █▄█▄▀ █▄▄▄▄▄▄▄████   the code.             │
│████▄█▀  ▄▄█▄ █▀▀ ██▄▀▄█ ▄▀ ▀████                         │
│████▀▀▀ ▄▀▄▄▀▄ ▀ ▄█▄  ▄█▄█▄▀█████   i3.dev/p/7Q2K9M       │
│████  ▄ █ ▄▀█▄ ▄ ██▄ ▀██ ▄ ▄▀████                         │
│████ █▀▀▀▀▄▄  █▀ ▄ ▄▄▄      █████   level M  ·  4:12 left │
│██████▄█▄▄▄█ ▀█▄█▀ █▄█ ██▀▄▄ ████                         │
│████ ▄▄▄▄▄ ██▄▄  ▀▄ ▄▄▄██ ▄█ ████                         │
│████ █   █ █▀▀▄█▄▄▄ ████▀▄█▄█████                         │
│████ █▄▄▄█ █▀▄█ ▄▄█▀▄ █ ██▀ █████    Copy   Save   Done   │
│████▄▄▄▄▄▄▄██▄█▄█▄███▄█▄▄█▄█▄████                         │
│█████████████████████████████████                         │
│█████████████████████████████████                         │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the whole link, the instructions and the keys.

![qr md](../img/components/qr-md.svg)

<!-- svg: qr-md -->
```text
┌─ pair phone ─────────────────────────────────────────────────────────────────────────────────────┐
│█████████████████████████████████                                                                 │
│█████████████████████████████████                                                                 │
│████ ▄▄▄▄▄ █  ▀▄█▄ █▄█ ▄▄▄▄▄ ████   Pair your phone                                               │
│████ █   █ █▀▄▄█▀▀▄▄▀█ █   █ ████                                                                 │
│████ █▄▄▄█ ██▀▀▄   ▀▀█ █▄▄▄█ ████   Open the camera app and point it at the code. The phone asks  │
│████▄▄▄▄▄▄▄█▄█ █▄█▄▀ █▄▄▄▄▄▄▄████   before it joins.                                              │
│████▄█▀  ▄▄█▄ █▀▀ ██▄▀▄█ ▄▀ ▀████                                                                 │
│████▀▀▀ ▄▀▄▄▀▄ ▀ ▄█▄  ▄█▄█▄▀█████   https://i3.dev/p/7Q2K9M                                       │
│████  ▄ █ ▄▀█▄ ▄ ██▄ ▀██ ▄ ▄▀████                                                                 │
│████ █▀▀▀▀▄▄  █▀ ▄ ▄▄▄      █████   level M  ·  25 x 25 modules  ·  expires in 4:12               │
│██████▄█▄▄▄█ ▀█▄█▀ █▄█ ██▀▄▄ ████                                                                 │
│████ ▄▄▄▄▄ ██▄▄  ▀▄ ▄▄▄██ ▄█ ████                                                                 │
│████ █   █ █▀▀▄█▄▄▄ ████▀▄█▄█████                                                                 │
│████ █▄▄▄█ █▀▄█ ▄▄█▀▄ █ ██▀ █████    Copy   Save   Done                                           │
│████▄▄▄▄▄▄▄██▄█▄█▄███▄█▄▄█▄█▄████                                                                 │
│█████████████████████████████████   c copy  s save  z full screen                                 │
│█████████████████████████████████                                                                 │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
The facts at the far right at `Lg`, and the whole caption under the code in a tall pane, aren't built yet. Below the width for a caption beside it, the code takes one line under it.
:::

`Lg`, 140 columns: the facts about the code at the far right, its size, its level and how long it has left.

![qr lg](../img/components/qr-lg.svg)

<!-- svg: qr-lg -->
```text
┌─ pair phone ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│█████████████████████████████████                                                                                                         │
│█████████████████████████████████                                                                                                         │
│████ ▄▄▄▄▄ █  ▀▄█▄ █▄█ ▄▄▄▄▄ ████   Pair your phone                                                    DATA                               │
│████ █   █ █▀▄▄█▀▀▄▄▀█ █   █ ████                                                                      bytes        23                    │
│████ █▄▄▄█ ██▀▀▄   ▀▀█ █▄▄▄█ ████   Open the camera app and point it at the code. The phone asks       version      2                     │
│████▄▄▄▄▄▄▄█▄█ █▄█▄▀ █▄▄▄▄▄▄▄████   before it joins.                                                   modules      25 x 25               │
│████▄█▀  ▄▄█▄ █▀▀ ██▄▀▄█ ▄▀ ▀████                                                                      level        M                     │
│████▀▀▀ ▄▀▄▄▀▄ ▀ ▄█▄  ▄█▄█▄▀█████   https://i3.dev/p/7Q2K9M                                            cells        33 x 17               │
│████  ▄ █ ▄▀█▄ ▄ ██▄ ▀██ ▄ ▄▀████                                                                      expires in   4:12                  │
│████ █▀▀▀▀▄▄  █▀ ▄ ▄▄▄      █████                                                                                                         │
│██████▄█▄▄▄█ ▀█▄█▀ █▄█ ██▀▄▄ ████                                                                                                         │
│████ ▄▄▄▄▄ ██▄▄  ▀▄ ▄▄▄██ ▄█ ████                                                                                                         │
│████ █   █ █▀▀▄█▄▄▄ ████▀▄█▄█████                                                                                                         │
│████ █▄▄▄█ █▀▄█ ▄▄█▀▄ █ ██▀ █████    Copy   Save   Done                                                                                   │
│████▄▄▄▄▄▄▄██▄█▄█▄███▄█▄▄█▄█▄████                                                                                                         │
│█████████████████████████████████   c copy  s save  z full screen                                                                         │
│█████████████████████████████████                                                                                                         │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow, 36 columns by 27 rows: the text goes under the code, so there's room for the instructions and the buttons.

![qr tall xs](../img/components/qr-tall-xs.svg)

<!-- svg: qr-tall-xs -->
```text
┌─ pair ───────────────────────────┐
│█████████████████████████████████ │
│█████████████████████████████████ │
│████ ▄▄▄▄▄ █  ▀▄█▄ █▄█ ▄▄▄▄▄ ████ │
│████ █   █ █▀▄▄█▀▀▄▄▀█ █   █ ████ │
│████ █▄▄▄█ ██▀▀▄   ▀▀█ █▄▄▄█ ████ │
│████▄▄▄▄▄▄▄█▄█ █▄█▄▀ █▄▄▄▄▄▄▄████ │
│████▄█▀  ▄▄█▄ █▀▀ ██▄▀▄█ ▄▀ ▀████ │
│████▀▀▀ ▄▀▄▄▀▄ ▀ ▄█▄  ▄█▄█▄▀█████ │
│████  ▄ █ ▄▀█▄ ▄ ██▄ ▀██ ▄ ▄▀████ │
│████ █▀▀▀▀▄▄  █▀ ▄ ▄▄▄      █████ │
│██████▄█▄▄▄█ ▀█▄█▀ █▄█ ██▀▄▄ ████ │
│████ ▄▄▄▄▄ ██▄▄  ▀▄ ▄▄▄██ ▄█ ████ │
│████ █   █ █▀▀▄█▄▄▄ ████▀▄█▄█████ │
│████ █▄▄▄█ █▀▄█ ▄▄█▀▄ █ ██▀ █████ │
│████▄▄▄▄▄▄▄██▄█▄█▄███▄█▄▄█▄█▄████ │
│█████████████████████████████████ │
│█████████████████████████████████ │
│                                  │
│ Pair your phone                  │
│ Point the camera at the code.    │
│ https://i3.dev/p/7Q2K9M          │
│ level M  ·  4:12 left            │
│                                  │
│  Copy   Save   Done              │
│                                  │
└──────────────────────────────────┘
```

## With other components

A pairing code in a Modal. It floats, so it's a Tron panel, and the table behind it is dimmed. At `Sm` it uses the panel's width for the code and puts the buttons under it.

![qr with modal sm](../img/components/qr-with-modal-sm.svg)

<!-- svg: qr-with-modal-sm -->
```text
SYMBOL NAME            BID      ASK     LAST  CHG %         
AAPL   Ap                                                   
MSFT   Mi  Pair your phone                                  
NVDA   Nv    █████████████████████████████████              
SYMBOL NA    █████████████████████████████████              
AAPL   Ap    ████ ▄▄▄▄▄ █  ▀▄█▄ █▄█ ▄▄▄▄▄ ████              
MSFT   Mi    ████ █   █ █▀▄▄█▀▀▄▄▀█ █   █ ████              
NVDA   Nv    ████ █▄▄▄█ ██▀▀▄   ▀▀█ █▄▄▄█ ████              
SYMBOL NA    ████▄▄▄▄▄▄▄█▄█ █▄█▄▀ █▄▄▄▄▄▄▄████              
AAPL   Ap    ████▄█▀  ▄▄█▄ █▀▀ ██▄▀▄█ ▄▀ ▀████              
MSFT   Mi    ████▀▀▀ ▄▀▄▄▀▄ ▀ ▄█▄  ▄█▄█▄▀█████              
NVDA   Nv    ████  ▄ █ ▄▀█▄ ▄ ██▄ ▀██ ▄ ▄▀████              
SYMBOL NA    ████ █▀▀▀▀▄▄  █▀ ▄ ▄▄▄      █████              
AAPL   Ap    ██████▄█▄▄▄█ ▀█▄█▀ █▄█ ██▀▄▄ ████              
MSFT   Mi    ████ ▄▄▄▄▄ ██▄▄  ▀▄ ▄▄▄██ ▄█ ████              
NVDA   Nv    ████ █   █ █▀▀▄█▄▄▄ ████▀▄█▄█████              
SYMBOL NA    ████ █▄▄▄█ █▀▄█ ▄▄█▀▄ █ ██▀ █████              
AAPL   Ap    ████▄▄▄▄▄▄▄██▄█▄█▄███▄█▄▄█▄█▄████              
MSFT   Mi    █████████████████████████████████              
NVDA   Nv    █████████████████████████████████              
SYMBOL NA  level M  ·  4:12 left                            
AAPL   Ap   Copy   Done                                     
MSFT   Mi                                                   
NVDA   Nvidia      120.62   120.63   120.63   0.27          
```

A code beside a [Terminal](terminal.md) in two tiled panes, at `Lg`. The shell started the share and the code is for the phone. The code's pane has the focus, so its border is green.

![qr with terminal lg](../img/components/qr-with-terminal-lg.svg)

<!-- svg: qr-with-terminal-lg -->
```text
┌─ shell ────────────────────────────────────────────────────────────┐┌─ share ────────────────────────────────────────────────────────────┐
│ $ i3tui share ./report.pdf --qr                                    ││█████████████████████████████████                                   │
│ serving report.pdf on http://192.168.1.20:8080                     ││█████████████████████████████████                                   │
│ scan the code on the same Wi-Fi, it stops after one download       ││████ ▄▄▄▄▄ █  ▀▄█▄ █▄█ ▄▄▄▄▄ ████  Share report.pdf                 │
│                                                                    ││████ █   █ █▀▄▄█▀▀▄▄▀█ █   █ ████                                   │
│ GET /report.pdf 200                                                ││████ █▄▄▄█ ██▀▀▄   ▀▀█ █▄▄▄█ ████  Scan it on the same Wi-Fi.       │
│ done, 1 download                                                   ││████▄▄▄▄▄▄▄█▄█ █▄█▄▀ █▄▄▄▄▄▄▄████                                   │
│ $                                                                  ││████▄█▀  ▄▄█▄ █▀▀ ██▄▀▄█ ▄▀ ▀████  http://192.168.1.20:8080         │
│                                                                    ││████▀▀▀ ▄▀▄▄▀▄ ▀ ▄█▄  ▄█▄█▄▀█████                                   │
│                                                                    ││████  ▄ █ ▄▀█▄ ▄ ██▄ ▀██ ▄ ▄▀████  level M  ·  one download         │
│                                                                    ││████ █▀▀▀▀▄▄  █▀ ▄ ▄▄▄      █████                                   │
│                                                                    ││██████▄█▄▄▄█ ▀█▄█▀ █▄█ ██▀▄▄ ████                                   │
│                                                                    ││████ ▄▄▄▄▄ ██▄▄  ▀▄ ▄▄▄██ ▄█ ████                                   │
│                                                                    ││████ █   █ █▀▀▄█▄▄▄ ████▀▄█▄█████                                   │
│                                                                    ││████ █▄▄▄█ █▀▄█ ▄▄█▀▄ █ ██▀ █████   Copy   Stop                     │
│                                                                    ││████▄▄▄▄▄▄▄██▄█▄█▄███▄█▄▄█▄█▄████                                   │
│                                                                    ││█████████████████████████████████                                   │
│                                                                    ││█████████████████████████████████                                   │
│                                                                    ││                                                                    │
│                                                                    ││                                                                    │
└────────────────────────────────────────────────────────────────────┘└────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `c` | copy the text to the clipboard |
| `s` | save the code as an image, SVG or PNG |
| `z` | open it over the whole screen, and close it again |
| `r` | show it again after `HIDDEN` or `EXPIRED`, when the source can make a new one |
| `v` | flip light and dark, for when a phone won't read it |
| `:` | the command line: `qr copy`, `qr save pair.png`, `qr level H` |

:::{admonition} Not built yet
:class: planned
`s`, `z` and `:` aren't built yet.
:::

`/` isn't used, since the code holds one text and there's nothing to search. A button next to it, like `Copy`, is its own component with its own keys.

<!-- actions: Qr -->
`Qr`'s actions, remapped in `[keys.qr]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `copy` | `c` | copy what it holds |
| `invert` | `v` | swap dark and light |
| `reveal` | `r` | show it again |
<!-- /actions -->

## Mouse

A click copies the text, like `c`. The wheel does nothing.

## Events

| event | carries | when |
|---|---|---|
| `QrShown` | `data`, `version`, `level` | a code was drawn for new text, or after it was hidden |
| `QrCopied` | `data` | the text was copied |
| `QrExpired` | `data` | `.expires(d)` ran out |

Events go up the tree and to the bus, and are only built when something listens, like every component's events.

:::{admonition} Not built yet
:class: planned
`QrSaved`, when the image was saved, isn't built yet.
:::


## Accessibility

The code isn't something a screen reader can read, so the text it holds is there as words, and so is the state: `QR code for https://i3.dev/p/7Q2K9M, level M, expires in 4 minutes 12 seconds`. `TOO SMALL`, `TOO LONG`, `HIDDEN` and `EXPIRED` are words, so a state is never colour alone. The fallback for someone with no camera is the caption: put the plain key or link in it, as the two-factor picture does.

## Made from

A small QR encoder inside i3tui, with no dependency, and half blocks the way [Timer](timer.md) draws its digits.
