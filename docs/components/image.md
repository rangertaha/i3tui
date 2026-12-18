# Image

A picture, drawn with the terminal's own graphics where it has them and half blocks where it doesn't.

## Example

![Image drawn in the i3tui theme](../img/components/image.svg)

```text
╭─ logo.png ───────────╮
│ ▄▄▄▄▀▀▀▀▄▄▄▄         │
│ █  i3tui   █         │
│ ▀▀▀▀▄▄▄▄▀▀▀▀         │
╰──────────────────────╯
```

```rust
Image::open("docs/img/logo.png").fit(Fit::Contain)
```

## Variants

It takes no variant.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Image::open(path)` | `impl AsRef<Path>` |  | a PNG, JPEG, GIF or WebP file, read off the UI thread |
| `Image::from_bytes(b)` | `Vec<u8>` |  | an image in memory |
| `.fit(f)` | `Fit` | `Contain` | `Contain`, `Cover`, `Fill` |
| `.protocol(p)` | `Protocol` | `Auto` | `Kitty`, `Iterm2`, `Sixel`, `HalfBlocks` |

## Responsive

It's scaled to its area each time the area changes. The scaled image is cached by size, so resizing back is free.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

Give it `.alt(text)`: the text shows while it loads, when the terminal can't draw it, and in screen readers' text dumps.

## Made from

ctm-widgets' `image` (feature `images`).
