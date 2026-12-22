# Footer

The bar along the bottom of an app or a card, the counterpart of the [Navbar](navbar.md): text and links at the left, the centre and the right, the keys that matter, and a small line under it.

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

Plus the [common options](../extend/contract.md#options-every-component-has).

With a small line it's two rows tall, else one.

## Keys

None of its own. Each [`Link`](link.md) in it takes the focus with Tab and follows with Enter.

## Events

None of its own: each link says its own (`on_press`, `on_open`).

## Accessibility

With `NO_COLOR` the bar has no ground and the parts keep their places; key hints keep their bold, and links their underline.

## Made from

New in i3tui, after MUI's footers. Put it last in your layout, or in a [Card](card.md)'s footer.
