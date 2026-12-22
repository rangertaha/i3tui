# Link

Text you follow: it opens a URL in the system's browser, or does something in the app.

![Drawn by the code](../img/shots/component-link.svg)

## Example

```text
The i3tui docs          Report a bug            Count a press
▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔
▏ https://example.com/docs ▕
▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁
```

```rust
# use i3tui::components::Link;
# use i3tui::layout::{Col, Row};
# use i3tui::theme::Variant;
# let _ =
Row::new()
    .child(Col::new(4).child(Link::to("The i3tui docs", "https://example.com/docs")))
    .child(Col::new(4).child(
        Link::to("Report a bug", "https://example.com/issues").variant(Variant::Danger),
    ))
    .child(Col::new(4).child(Link::new("Count a press").on_press(|| { /* count it */ })))
# ;
```

A link is underlined, in the theme's link colour (`info`) or its variant's. Tab gives it the focus, drawn reversed; Enter or a click follows it.

## Where the URL goes

A component can't start a browser itself. The app and each tiling pane provide a [`Browser`](../kernel/context.md) above their components; a link followed puts its URL there, and the host opens it after the event, as a copy reaches the clipboard. Only `http`, `https` and `mailto` URLs open: anything else, a local file say, is not opened.

With no browser above it, as in a test, nothing opens: `on_open` is told the URL, so the app can open it itself. With one, `on_open` isn't called, so the URL never opens twice.

While a link has focus or the pointer rests on it, its URL shows in a [tooltip](tooltip.md) beside it. Like every tooltip it needs a [`Layers`](modal.md#over-the-whole-screen) above it, and room beside it.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Link::new(label)` | `impl Into<String>` | | a link saying `label`, going nowhere yet |
| `Link::to(label, url)` | `(impl Into<String>, impl Into<String>)` | | a link that opens `url` |
| `.url(url)` | `impl Into<String>` | none | the URL it opens |
| `.variant(v)` | `Variant` | none | its colour, the theme's link colour by default |

Plus the [common options](../extend/contract.md#options-every-component-has).

## Keys

| keys | does |
|---|---|
| `Enter` | follow it |

<!-- actions: Link -->
`Link`'s actions, remapped in `[keys.link]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `follow` | `Enter` | follow it |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `.on_press(f)` | nothing | it was followed, by Enter or a click |
| `.on_open(f)` | its URL | it was followed and has a URL, with no host's browser above it to open it |

Its `on_event` stream has `open` with the URL (only with no host's browser, as `on_open`), then `press` with its label.

## Accessibility

With `NO_COLOR` a link keeps its underline, so it reads as a link; its focus shows reversed.

## Made from

New in i3tui, after MUI's Link.
