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
# use i3tui::components::FileViewer;
# use i3tui::kernel::Element;
# fn readme() -> Element {
FileViewer::new().path("README.md")
# .into()
# }
```

Drawn by the code:

![Drawn by the code](../img/shots/component-file-viewer.svg)

## Parts

A border with the file name in it, the body, and one shaded bar with the kind, the size and the keys. The keys only show when there's room.

## Kinds

The viewer picks a view by the file's kind:

| kind | view |
|---|---|
| `md` | [Markdown reader](markdown.md) |
| `csv`, `tsv` | [Table](table.md) |
| `json` | [Inspector](inspector.md) |
| `log` | [Log view](log-view.md) |
| `zip`, `tar` | the members, listed from the archive's own headers |
| `tar.gz`, `tgz`, `gz` | its size, and that it's listed once unpacked |
| `png`, `jpg`, `gif`, `webp` | the picture, drawn as an [Image](image.md), with the `images` feature |
| anything else that's text | lines with numbers, coloured by kind with the `highlight` feature |
| binary | the size, the kind and the first bytes in hex |

A file is read off the UI thread, through the same bounded reader a [File browser](file-browser.md)'s preview uses: at most its first 8 MiB, and a last line says when it was cut, under a log, a table or Markdown too. Only a file is opened. A pipe, a socket or a device never is, as opening a named pipe waits for a writer.

:::{admonition} Not built yet
:class: planned
Reading big files in pages, so a 2 GB log opens as fast as a small one and all of it can be read, isn't built yet.
:::

A text file, with numbers and colours by kind:

![file viewer text](../img/components/file-viewer-text.svg)

<!-- svg: file-viewer-text -->
```text
┌─ main.rs ────────────────────────────────────────────────────────────┐
│   1  use i3tui::prelude::*;                                          │
│   2                                                                  │
│   3  fn main() -> Result<()> {                                       │
│   4      let app = App::new("hello");                                │
│   5      app.run(|cx| {                                              │
│   6          Text::new("Hello, i3tui").into()                        │
│   7      })                                                          │
│   8  }                                                               │
│ RUST   1.2 KB                                             jk g G w ⎋ │
└──────────────────────────────────────────────────────────────────────┘
```

A table:

![file viewer csv](../img/components/file-viewer-csv.svg)

<!-- svg: file-viewer-csv -->
```text
┌─ files.csv ──────────────────────────────────────────────────────────┐
│ NAME          SIZE     MODIFIED                                      │
│ build.sh      1.2 KB   2026-12-17 09:31                              │
│ Cargo.toml    1.9 KB   2026-12-17 11:40                              │
│ README.md     2.1 KB   2026-12-17 12:05                              │
│ deploy.log    48 KB    2026-12-17 14:12                              │
│ notes.txt     0.3 KB   2026-12-16 18:44                              │
│                                                                      │
│                                                                      │
│ CSV   412 B                                                 jk g G ⎋ │
└──────────────────────────────────────────────────────────────────────┘
```

JSON, as an inspector:

![file viewer json](../img/components/file-viewer-json.svg)

<!-- svg: file-viewer-json -->
```text
┌─ files.json ─────────────────────────────────────────────────────────┐
│ ▾ {} files                                                           │
│ │   count: 5                                                         │
│ │ ▾ [] items (5)                                                     │
│ │ │ ▾ {} 0                                                           │
│ │ │ │   name: "build.sh"                                             │
│ │ │ │   size: 1229                                                   │
│ │ │ ▸ {} 1                                                           │
│ │ │ ▸ {} 2                                                           │
│ JSON   612 B                                                hjkl y ⎋ │
└──────────────────────────────────────────────────────────────────────┘
```

A log:

![file viewer log](../img/components/file-viewer-log.svg)

<!-- svg: file-viewer-log -->
```text
┌─ server.log ─────────────────────────────────────────────────────────┐
│ 12:01:04 INFO  server listening on :8080                             │
│ 12:01:09 WARN  slow query 812 ms                                     │
│ 12:01:11 ERROR connect db.local:5432 refused                         │
│ 12:01:12 INFO  retrying in 2 s                                       │
│ 12:01:14 INFO  connected                                             │
│                                                                      │
│                                                                      │
│                                                                      │
│ LOG   2.0 GB                                              jk g G f ⎋ │
└──────────────────────────────────────────────────────────────────────┘
```

A binary file, as its size, kind and first bytes in hex:

![file viewer binary](../img/components/file-viewer-binary.svg)

<!-- svg: file-viewer-binary -->
```text
┌─ i3tui ──────────────────────────────────────────────────────────────┐
│ 00000000  7f 45 4c 46 02 01 01 00  |.ELF....|                        │
│ 00000008  00 00 00 00 00 00 00 00  |........|                        │
│ 00000010  03 00 3e 00 01 00 00 00  |..>.....|                        │
│ 00000018  40 10 00 00 00 00 00 00  |@.......|                        │
│ 00000020  40 00 00 00 00 00 00 00  |@.......|                        │
│                                                                      │
│                                                                      │
│                                                                      │
│ BINARY   ELF 64-bit  14.2 MB                                jk g G ⎋ │
└──────────────────────────────────────────────────────────────────────┘
```

A file it can't read shows the error where the text would be, and the border takes the danger colour:

![file viewer error](../img/components/file-viewer-error.svg)

<!-- svg: file-viewer-error -->
```text
┌─ secure ─────────────────────────────────────────────────────────────┐
│                                                                      │
│ can't read /var/log/secure                                           │
│ permission denied (os error 13)                                      │
│                                                                      │
│ Esc to close                                                         │
│                                                                      │
│                                                                      │
│                                                                      │
│ TEXT                                                               ⎋ │
└──────────────────────────────────────────────────────────────────────┘
```

## Following a file browser

Give it `.follow_bus()` and it listens on the bus for `FileSelected` and `FileOpen`, and shows whatever file was picked last:

```rust
# use i3tui::components::{FileBrowser, FileViewer};
# use i3tui::layout::{Col, Row};
# fn side_by_side() -> Row {
Row::new()
    .child(Col::new(5).child(FileBrowser::new("~/projects/i3tui")))
    .child(Col::new(7).child(FileViewer::new().follow_bus()))
# }
```

`.follow_on::<FileOpen>()` follows only opens, so moving the cursor doesn't change what it shows. Without `.follow_bus()` it shows only the path you give it.

## Openers

:::{admonition} Not built yet
:class: planned
Nothing in this section is built yet.
:::

An opener says what opening a kind of file does. Register them in code, in a module, or in the config:

```rust,compile_fail
reg.opener("md", Opener::view(Reader::new));
reg.opener(["png", "jpg", "gif"], Opener::run("xdg-open %f"));
reg.opener("rs", Opener::run("$EDITOR %f"));
```

```text
open md        view reader
open png jpg   run "xdg-open %f"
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
| `.follow_bus()` | | off | show the last `FileSelected` or `FileOpen` on the bus |
| `.follow_on::<E>()` | | | follow only that event |
| `.line_numbers(b)` | `bool` | `true` | numbers on text files |
| `.wrap(b)` | `bool` | `false` | wrap long lines |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
`.view(kind, v)`, a view of your own for a kind in this viewer only, isn't built yet.
:::

## Responsive

Below `Md` the bar drops the keys and the size, then shortens the kind to its first letter. The file name in the border is cut in the middle so the extension stays.

`Xs`, 36 columns: the kind is a letter, and the name is cut in the middle.

![file viewer xs](../img/components/file-viewer-xs.svg)

<!-- svg: file-viewer-xs -->
```text
┌─ release-notes-…final-draft.md ──┐
│ # Release notes                  │
│                                  │
│ Build fast, responsive terminal  │
│ apps out of containers.          │
│                                  │
│ - A kernel that holds a tree of  │
│   containers                     │
│ - A 12-column grid and six       │
│   breakpoints                    │
│ - A theme every component uses   │
│ M                                │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the kind in full, no size, no keys.

![file viewer sm](../img/components/file-viewer-sm.svg)

<!-- svg: file-viewer-sm -->
```text
┌─ release-notes-2026-12-17-final-draft.md ────────────────┐
│ # Release notes 2026-12-17                               │
│                                                          │
│ Build fast, responsive terminal apps out of containers.  │
│                                                          │
│ - A kernel that holds a tree of containers               │
│ - A 12-column grid and six breakpoints                   │
│ - A theme every component draws from                     │
│                                                          │
│ ## Fixes                                                 │
│ - Focus stays put when a tab closes                      │
│ MARKDOWN                                                 │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the size and the keys come back.

![file viewer md](../img/components/file-viewer-md.svg)

<!-- svg: file-viewer-md -->
```text
┌─ release-notes-2026-12-17-final-draft.md ────────────────────────────────────────────────────────┐
│ # Release notes 2026-12-17                                                                       │
│                                                                                                  │
│ Build fast, responsive terminal apps out of containers.                                          │
│                                                                                                  │
│ - A kernel that holds a tree of containers                                                       │
│ - A 12-column grid and six breakpoints                                                           │
│ - A theme every component draws from                                                             │
│                                                                                                  │
│ ## Fixes                                                                                         │
│ - Focus stays put when a tab closes                                                              │
│ MARKDOWN   2.1 KB                                                                     jk g G w ⎋ │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same bar, and more of the file.

![file viewer lg](../img/components/file-viewer-lg.svg)

<!-- svg: file-viewer-lg -->
```text
┌─ release-notes-2026-12-17-final-draft.md ────────────────────────────────────────────────────────────────────────────────────────────────┐
│ # Release notes 2026-12-17                                                                                                               │
│                                                                                                                                          │
│ Build fast, responsive terminal apps out of containers.                                                                                  │
│                                                                                                                                          │
│ - A kernel that holds a tree of containers                                                                                               │
│ - A 12-column grid and six breakpoints                                                                                                   │
│ - A theme every component draws from                                                                                                     │
│                                                                                                                                          │
│ ## Fixes                                                                                                                                 │
│ - Focus stays put when a tab closes                                                                                                      │
│                                                                                                                                          │
│ ## Known issues                                                                                                                          │
│ - Wide tables scroll sideways                                                                                                            │
│ MARKDOWN   2.1 KB                                                                                                             jk g G w ⎋ │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

At `Lg`, beside a [File browser](file-browser.md) with `.follow_bus()`. The browser has focus, and the viewer shows the file under its cursor.

![file viewer with file browser lg](../img/components/file-viewer-with-file-browser-lg.svg)

<!-- svg: file-viewer-with-file-browser-lg -->
```text
┌──────────────────────────────────────────┐┌─ release-notes-2026-12-17-final-draft.md ────────────────────────────────────────────────────┐
│ ▮ ../                                    ││ # Release notes 2026-12-17                                                                   │
│ ▮ docs/                                  ││                                                                                              │
│ ▮ build.sh                               ││ Build fast, responsive terminal apps out of containers.                                      │
│▌▮ release-notes-…draft.md                ││                                                                                              │
│ ▮ Cargo.toml                             ││ - A kernel that holds a tree of containers                                                   │
│ ▮ README.md                              ││ - A 12-column grid and six breakpoints                                                       │
│                                          ││ - A theme every component draws from                                                         │
│                                          ││                                                                                              │
│                                          ││ ## Fixes                                                                                     │
│                                          ││ - Focus stays put when a tab closes                                                          │
│                                          ││                                                                                              │
│ ~/projects/i3tui                     4/9 ││ MARKDOWN   2.1 KB                                                                 jk g G w ⎋ │
└──────────────────────────────────────────┘└──────────────────────────────────────────────────────────────────────────────────────────────┘
```

At `Md`, under a [Breadcrumb](breadcrumb.md) with the file's path.

![file viewer with breadcrumb md](../img/components/file-viewer-with-breadcrumb-md.svg)

<!-- svg: file-viewer-with-breadcrumb-md -->
```text
 ~ › projects › i3tui › docs › release-notes-2026-12-17-final-draft.md                              
┌─ release-notes-2026-12-17-final-draft.md ────────────────────────────────────────────────────────┐
│ # Release notes 2026-12-17                                                                       │
│                                                                                                  │
│ Build fast, responsive terminal apps out of containers.                                          │
│                                                                                                  │
│ - A kernel that holds a tree of containers                                                       │
│ - A 12-column grid and six breakpoints                                                           │
│ - A theme every component draws from                                                             │
│                                                                                                  │
│ ## Fixes                                                                                         │
│ - Focus stays put when a tab closes                                                              │
│ MARKDOWN   2.1 KB                                                                     jk g G w ⎋ │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| key | does |
|---|---|
| `j` `k` | scroll a line |
| `PageDown` `PageUp`, `Ctrl+f` `Ctrl+b` | scroll a page |
| `g g`, `G` | top, bottom |
| `w` | wrap on or off |
| `Esc` | close it, when it was opened over something |
| `/`, `n`, `N` | search the file; the next and last match |

The views it picks bring their own keys, a Table's, an Inspector's, a Log view's, and `w` and `Esc` reach the viewer from any of them.

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, isn't built yet.
:::

<!-- actions: FileViewer -->
`FileViewer`'s actions, remapped in `[keys.fileviewer]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `down` | `j`, `Down` | a line down |
| `up` | `k`, `Up` | a line up |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the top |
| `last` | `G`, `End` | the end |
| `wrap` | `w` | wrap long lines or not |
| `search` | `/` | search |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
| `close` | `Esc` | clear the search, or close the file |
<!-- /actions -->

## Mouse

The wheel scrolls.

:::{admonition} Not built yet
:class: planned
Dragging the scroll thumb to move through the file isn't built yet.
:::

## Events

| callback | gets | when |
|---|---|---|
| `on_close` | `&Path` | it was closed with `Esc` |
| `on_error` | `&io::Error` | the file couldn't be read; it shows the error instead |

## Accessibility

Text files dump as text. Anything else is described by its name, kind and size.

## Made from

New in i3tui, in place of ctm-widgets' `preview`. The views it picks are the existing components linked above, and a file is read by `i3tui_content::preview`, as a browser's preview is, and an image by `i3tui_content::image`.
