# File viewer

Shows one file, with the view that fits its kind. It's its own widget: a file browser tells it what to show through events, but you can put it anywhere and give it a path yourself.

## Example

![File viewer drawn in the i3tui theme](../img/components/file-viewer.svg)

<!-- svg: file-viewer -->
```text
┌─ README.md ──────────────────────────────────────────────────────────┐
│ # i3tui                                                              │
│                                                                      │
│ Build fast, responsive terminal apps out of containers.              │
│                                                                      │
│ - A kernel that holds a tree of containers                           │
│ - A 12-column grid and six breakpoints                               │
│ - A theme every component draws from                                 │
│ MARKDOWN  2.1 KB                                            jk g G ⎋ │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
FileViewer::new().path("README.md")
```

## Parts

A border with the file name in it, the body, and one shaded bar with the kind, the size and the keys. The keys only show when there's room.

## Kinds

The viewer picks a view by the file's kind:

| kind | view |
|---|---|
| `md` | [Markdown reader](markdown.md) |
| `png`, `jpg`, `gif`, `webp` | [Image](image.md) |
| `csv`, `tsv` | [Table](table.md) |
| `json` | [Inspector](inspector.md) |
| `log` | [Log view](log-view.md) |
| anything else that's text | lines with numbers, highlighted by kind |
| binary | the size, the kind and the first bytes in hex |

Big files are read in pages off the UI thread, so a 2 GB log opens as fast as a small one.

## Following a file browser

Give it `.follow()` and it listens on the bus for `FileSelected` and `FileOpen`, and shows whatever file was picked last:

```rust
Split::h()
    .child(FileBrowser::new("~/projects/i3tui"))
    .child(FileViewer::new().follow())
```

`.follow_on::<FileOpen>()` follows only opens, so moving the cursor doesn't change what it shows. Without `.follow()` it shows only the path you give it.

## Openers

An opener says what opening a kind of file does. Register them in code, in a module, or in the config:

```rust
reg.opener("md", Opener::view(Reader::new));
reg.opener(["png", "jpg", "gif"], Opener::view(Image::new));
reg.opener("rs", Opener::run("$EDITOR %f"));
```

```
open md        view reader
open png jpg   view image
open rs        run "$EDITOR %f"
open *         run "xdg-open %f"
```

`view` shows the file in a File viewer, wherever the app puts one: beside the browser, in a new tab, or over the browser until `Esc`. `run` runs a command, with the same `%f`, `%s`, `%d` as `:` commands in the file browser. The first opener that matches wins. With none, the system's opener runs, and if there isn't one a Toast says so. A Rune plugin can register openers too.

## Variants

It takes no variant.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.path(p)` | `impl AsRef<Path>` | none | the file to show |
| `.follow()` | | off | show the last `FileSelected` or `FileOpen` on the bus |
| `.follow_on::<E>()` | | | follow only that event |
| `.view(kind, v)` | `&str`, `View` | | use this view for a kind, in this viewer only |
| `.line_numbers(b)` | `bool` | `true` | numbers on text files |
| `.wrap(b)` | `bool` | `false` | wrap long lines |

## Responsive

Below `Md` the bar drops the keys and the size, then shortens the kind to its first letter. The file name in the border is cut in the middle so the extension stays.

## Keys

| key | does |
|---|---|
| `j` `k` | scroll a line |
| `PgDn` `PgUp` | scroll a page |
| `g` `G` | top, bottom |
| `w` | wrap on or off |
| `Esc` | close it, when it was opened over something |

## Mouse

The wheel scrolls. Dragging the scroll thumb moves through the file.

## Events

| callback | gets | when |
|---|---|---|
| `on_close` | `&Path` | it was closed with `Esc` |
| `on_error` | `&io::Error` | the file couldn't be read; it shows the error instead |

## Accessibility

Text files dump as text. Images use their alt text, or the file name.

## Made from

New in i3tui. The views it picks are the existing components linked above.
