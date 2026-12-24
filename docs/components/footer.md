# Footer

The bar along the bottom of an app or a card, the counterpart of the [Navbar](navbar.md): text and links at the left, the centre and the right, the keys that matter, a line to type in, and a small line under it.

![Drawn by the code](../img/shots/component-footer.svg)

## Example

```text
 sysmon  q quit  ? help        Status  Docs                        v0.2.0
                         © 2026 sysmon authors
```

```rust
# use i3tui::components::{Footer, Link};
# use i3tui::kernel::Text;
# let _ =
Footer::new()
    .left(Text::new("sysmon"))
    .hint("q", "quit")
    .hint("?", "help")
    .center(Link::new("Status").on_press(|| { /* show it */ }))
    .center(Link::to("Docs", "https://example.com/docs"))
    .right(Text::new("v0.2.0"))
    .small("© 2026 sysmon authors")
# ;
```

The left starts at the left edge, the centre is centred on the row, and the right ends at the right edge, two cells between each part. The bar is a shaded row on the theme's `bar` colour; `Variant::Light` or `Variant::Dark` give it another ground.

Each key hint is the key, bold in the accent, then what it does, muted, as the tiling's status line shows them. They follow the left's content.

## A line to type in

Give it `on_submit`, `on_change`, `value`, `placeholder` or `open_on` and it holds a line, as nvim's command line, after the left's content and taking the row up to the next side shown:

```text
 news  search, or : for a command                         / search  enter open
 news  :feed market▏                                      / search  enter open
```

```rust
# use i3tui::components::Footer;
# use i3tui::kernel::Text;
# let _ =
Footer::new()
    .left(Text::new("news"))
    .placeholder("search, or : for a command")
    .open_on(':')
    .open_on('/')
    .on_change(|_line| { /* filter as it's typed */ })
    .on_submit(|_line| { /* run ":feed market", or keep "/port" */ })
# ;
```

`:` opens it from anywhere in the app, wherever focus is, and is typed into it as its first character, so what you're given says how it was opened. A key a focused component takes first never opens it: a focused Input types its `:`. `open_on` picks the keys instead, `/` for a search say; once any is given, `:` opens it only if given too.

Open, it holds focus and keys as a modal does. `Enter` sends it to `on_submit` and closes it; `Esc` clears it and closes it, and so does rubbing out its last character, as nvim's; either way `on_cancel` hears it. Closed, focus goes back where it was, and the line shows what it holds, or the placeholder, muted. A click on it opens it as it is. `value("")` empties it from outside, after a command ran say. Its caret stays drawn, open or closed and with the terminal's focus or without, so you can always see where typing goes; the terminal's own cursor joins it while it's open.

`command` gives it commands to offer. Typing `:` lists them in a small box over the line, as wide as they need, and each letter narrows it to those starting so; `Tab` or `Down` puts the next in the line, `Shift+Tab` or `Up` the one before, and `Enter` sends it:

```text
 ┌───────────────────────────────────┐
 │ feeds   go to FEEDS         Alt-4 │
 │ find    search for words        / │
 │ follow  follow or unfollow it   f │
 └───────────────────────────────────┘
 :f▏                                                     / search  enter open
```

```rust
# use i3tui::components::Footer;
# let _ =
Footer::new()
    .command_keys("feeds", "go to FEEDS", "Alt-4")
    .command_keys("find", "search for words", "/")
    .command_keys("follow", "follow or unfollow it", "f")
# ;
```

`command_keys` is `command` with the keys that do the same thing, shown muted at the right of its row.

The box shows while the word after `:` is all that's typed; a space after it, or a word that's a command whole, hides it.

It hears its key through [`on_key_unhandled`](../kernel/events-and-focus.md#where-a-key-goes): only keys nothing on focus's way took reach it.

## The mode

`.mode_badge(true)` shows what keys mean now at the far left, by the [key mode](../kernel/keys.md#modes) of what has the focus. It changes by itself:

| letter | mode | variant |
|---|---|---|
| `N` | normal | `Primary` |
| `V` | visual | `Warning` |
| `I` | input | `Success` |
| `C` | command, while the footer's own line is open too | `Info` |
| `R` | resize | `Danger` |

```rust
# use i3tui::components::Footer;
# let _ =
Footer::new()
    .mode_badge(true)
    .hint("q", "quit")
# ;
```

An app with modes of its own gives the text and the colour with `.mode("REC", Variant::Danger)`, which wins when both are given.

## Narrow

When the row is short the right gives way first, then the centre. The left always shows: its key hints drop from the last, each whole or not at all, then what's left is cut at the right edge.

```text
 sysmon  q quit  ? help        Status  Docs                        v0.2.0
 sysmon  q quit  ? help   Status  Docs
 sysmon  q quit
```

A side given way gets no room, so Tab passes the links in it.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.left(e)` | `impl Into<Element>` | | content after the left's: a `Text`, a [`Link`](link.md), a badge |
| `.center(e)` | `impl Into<Element>` | | content after the centre's |
| `.right(e)` | `impl Into<Element>` | | content after the right's |
| `.hint(key, does)` | `(impl Into<String>, impl Into<String>)` | | a key and what it does, after the left's content |
| `.small(t)` | `impl Into<String>` | none | a muted line under the bar, centred: a copyright, a version |
| `.variant(v)` | `Variant` | none | `Light` or `Dark`, the bar's ground |
| `.cut_corners(on)` | `bool` | `false` | its top right corner cut on a diagonal: `╲` on the top line, else `◣` |
| `.border_top(on)` | `bool` | `false` | a thin line over the bar in the glow lifted toward white: the footer reaches one row up and underlines that row, text and all, so lay it over the last row of what's above and the bar stays one row |
| `.mode(text, variant)` | `String`, `Variant` | none | the mode the app is in, `N` or `V` say, at the far left on the variant's colour; empty shows none |
| `.mode_badge(on)` | `bool` | `false` | what keys mean now, at the far left: the [key mode's](../kernel/keys.md#modes) letter on a colour of its own, following the mode by itself; a mode given with `.mode` shows in its place |
| `.placeholder(t)` | `impl Into<String>` | none | shown, muted, while the line is empty |
| `.value(t)` | `impl Into<String>` | | what the line holds, set from outside |
| `.open_on(key)` | `char` | `:` | a key that opens the line from anywhere; give several for several |
| `.command(name, does)` | `impl Into<String>` ×2 | none | a command `:` offers as it's typed, and what it does |

Any of the line's options, or its events, gives it the line.

Plus the [common options](../extend/contract.md#options-every-component-has).

With a small line it's two rows tall, else one.

## Keys

Each [`Link`](link.md) in it takes the focus with Tab and follows with Enter. With a line:

| key | action | does |
|---|---|---|
| `:` | `open` | open the line, wherever focus is (`open_on` picks others) |
| `Enter` | `submit` | send the line and close it |
| `Esc` | `cancel` | clear the line and close it |
| `Tab`, `Down` | `next` | the next command offered |
| `Shift+Tab`, `Up` | `previous` | the one before |

Open, the line edits as an [Input](../forms/input.md) does.

## Events

| event | when | value |
|---|---|---|
| `on_change` | the line changed, the key that opened it first | the line |
| `on_submit` | `Enter` | the line |
| `on_cancel` | `Esc`, or the last character rubbed out | |

`on_event` hears `change` and `submit` with the line, and `cancel` with `"esc"`. Each link says its own (`on_press`, `on_open`).

## Accessibility

With `NO_COLOR` the bar has no ground and the parts keep their places; the mode badge is its letter in bold; key hints keep their bold, and links their underline.

## Made from

New in i3tui, after MUI's footers. Put it last in your layout, or in a [Card](card.md)'s footer.
