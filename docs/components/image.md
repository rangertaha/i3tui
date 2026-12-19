# Image

A picture drawn with half blocks, two pixels to a cell, its sides kept in proportion. It reads PNG, JPEG, GIF and WebP from a file, or takes pixels you already have. It's behind the `images` feature.

## Example

![Image drawn in the i3tui theme](../img/components/image.svg)

```text
┌─ sunset.png ─────────────────────────────┐
│▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀│
│▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀│
│▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▄▄▄▄▄▄▄▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀│
│▀▀▀▀▀▀▀▀▀▀▀▀▀▀▄████████████▄▀▀▀▀▀▀▀▀▀▀▀▀▀▀│
│▀▀▀▀▀▀▀▀▀▀▀▀▀▀██████████████▀▀▀▀▀▀▀▀▀▀▀▀▀▀│
│▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀│
│▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▄▄▄▄▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀│
│▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀│
└──────────────────────────────────────────┘
```

```rust
# use i3tui::components::Image;
# use i3tui::kernel::Element;
# fn photo() -> Element {
Image::open("sunset.png").alt("the sun going down over the sea")
# .into()
# }
```

Drawn by the code, from pixels made in code:

![Drawn by the code](../img/shots/component-image.svg)

## Parts

Each cell shows two pixels, one above the other: `▀` with the top pixel's colour on the bottom pixel's ground. A cell is about twice as tall as it's wide, so each half is near square, and a picture keeps its shape. Each half is the mean of the pixels it covers, so a big photo shrinks without losing its colours. A see-through pixel leaves the cell as it was. The picture sits in the middle of its area, as big as fits.

## Reading a file

`Image::open(path)` reads the file off the UI thread, through the same bounded reader the [File viewer](file-viewer.md) uses. Until it's read, the alt text shows with `reading…` after it.

- A file over 64 MiB isn't read.
- A pipe, a socket or a device is never opened, as opening a named pipe waits for a writer.
- A picture past 16,384 pixels on a side, or one that would take more than 512 MiB to decode, is refused. A small file can claim a huge size, so the limit is on the decode, not the file.

A file it can't read or decode says why, in the danger colour, in place of the picture.

## Pixels you have

`Image::picture(picture)` takes a `Picture` you made, four bytes a pixel: red, green, blue and alpha.

```rust
# use i3tui::components::{Image, Picture};
# use i3tui::kernel::Element;
# fn swatch() -> Element {
let red = [255, 0, 0, 255].repeat(4 * 4);
Image::picture(Picture::from_rgba(4, 4, red)).alt("a red square")
# .into()
# }
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Image::open(path)` | `impl Into<PathBuf>` |  | a PNG, JPEG, GIF or WebP file |
| `Image::picture(p)` | `Picture` |  | pixels you already have |
| `.alt(s)` | `impl Into<String>` | the file's name | what it shows, in words |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

It draws as big as its area lets it, in proportion, and shrinks with it. A wide area leaves room at the sides, a tall one above and below.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

A picture isn't something a screen reader can read. Give it `.alt(...)` with what it shows. With `NO_COLOR` set it draws no blocks at all, just the alt text and its size, `[a sunset, 64×32]`.

## Made from

`i3tui_content::image`, which the old widgets' image previews read through too, and half blocks the way [QR code](qr-code.md) draws.
