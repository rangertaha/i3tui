# File browser

Browse folders five ways: a navigator of Miller columns, columns of names, a detailed list, a tree, or a grid of folder tiles. Switch with `v`, or keys `1` to `5`.

## Example

![File browser drawn in the i3tui theme](../img/components/file-browser.svg)

```text
┌────────────────────────────────────────────────────────────────────┐
│ ▮ projects/  │ ▮ i3tui/       │ README.md  2.1 KiB                 │
│▌▮ i3tui/     │   ▮ crates/    │ # i3tui                            │
│ ▮ imux/      │ ▌ ▮ docs/      │                                    │
│ ▮ exfil/     │   ▮ Cargo.toml │ A microkernel for                  │
│              │   ▮ README.md  │ terminal UIs.                      │
│ ~/projects/i3tui                                        hjkl ⏎ / v │
└────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::{FileBrowser, View};
# use i3tui::kernel::Element;
# use std::path::{Path, PathBuf};
# fn open_file(_: &Path) {}
# fn files(start_dir: PathBuf) -> Element {
FileBrowser::new(start_dir)
    .view(View::Navigator)
    .preview(true)
    .hidden_files(false)
    .on_open(move |path| open_file(path))
# .into()
# }
```

Drawn by the code, focused, at `Md`:

![Drawn by the code](../img/shots/component-file-browser.svg)

## Parts

A file browser has three parts, top to bottom:

- **Border** around the whole thing.
- **Body**: the view, one of the five below.
- **Bar**: one row that's the status bar or the input line.
  - As the status bar it shows the path. The view needs no name, you can see which one it is. The keys for the view sit at the right as bare symbols, `hjkl ⏎ / v`, only when the browser is at least `Md` wide.
  - Type `/` and it turns into an input box: the bar takes the field's darker ground, a muted `/` sits at the left, and the cursor is a cyan block. A name filters the body as you type; a path that starts with `~`, `/` or `./` is somewhere to go, with `Tab` to complete it and `Enter` to go. `Esc` gives the status bar back.

![file browser narrow](../img/components/file-browser-narrow.svg)

Typing `/` hides the status. A path that starts with `~`, `/` or `./` is somewhere to go: `Tab` completes it and `Enter` goes there.

![file browser input](../img/components/file-browser-input.svg)

<!-- svg: file-browser-input -->
```text
┌────────────────────────────────────────────────────────────────────┐
│ ▮ projects/  │ ▮ i3tui/       │ README.md  2.1 KiB                 │
│▌▮ i3tui/     │   ▮ crates/    │ # i3tui                            │
│ ▮ imux/      │ ▌ ▮ docs/      │                                    │
│ ▮ exfil/     │   ▮ Cargo.toml │ A microkernel for                  │
│              │   ▮ README.md  │ terminal UIs.                      │
│ /  ~/Projects/GH/i3tui/crates/i3tui-ker_                           │
└────────────────────────────────────────────────────────────────────┘
```

<!-- svg: file-browser-narrow -->
```text
┌──────────────────────────────────────┐
│▌▮ crates/                            │
│                                      │
│                                      │
│                                      │
│ /  cra_                              │
└──────────────────────────────────────┘
```

Narrow, with `/cra` typed: the bar has turned into the input line, and the body shows only the names that match.

## Kinds

Every entry has a small coloured mark before its name that says what it is, so you can tell a folder from a file, and one kind of file from another, at a glance:

| kind | colour |
|---|---|
| folder | `info` |
| `.rs` | `warning` |
| `.md` | `scope` |
| `.toml`, `.lock` | `ok` |
| `.py` | `series.3` |
| `.sh`, executables | `ok` |
| anything else | `muted` |

Names are coloured too: folders in `info`, programs (anything executable) in `ok`, the rest in `text`.

By default folders get a square and files a dot, so the shape tells you which is which and the colour tells you the kind. Pick another with `.kind_mark(KindMark::Dot)`:

| `KindMark` | draws | works on |
|---|---|---|
| `Shapes` (default) | `■` folders, `●` files | any terminal with a Unicode font |
| `Dot` | `●` | any terminal with a Unicode font |
| `Square` | `■` | everything, the Linux text console and old Windows consoles too |
| `Bar` | `▎` | any terminal with a Unicode font |
| `Cell` | a coloured space | everything |
| `None` | nothing | |

With `NO_COLOR` the mark is left out and folders keep their trailing `/`.

:::{admonition} Not built yet
:class: planned
These aren't built yet: changing the colours with `.kinds(Kinds::default().set("rs", Role::Rule1))` or in the theme file under `[file_kinds]`, picking the mark with `file_kind_mark dot` in the config, and `Square` for everything on a terminal whose font has no `●` or `▎`, such as the Linux text console or an old Windows console.
:::

## Finding

`/` filters the folder by name as you type: the names here that match, fuzzily, best first, matched letters in bold orange. `Enter` opens the one the cursor's on.

:::{admonition} Not built yet
:class: planned
The rest of this section isn't built yet.
:::

`/` finds the way zoxide does. Type a few letters and the matches show in the view you're in, ranked:

- **Folders you've been to**, from anywhere, ranked by how often and how lately you went there. The words you type must show up in the path in order, and the last one must match the last folder, so `i3 wid` finds `~/Projects/GH/i3tui/crates/i3tui-widgets` but not a path where `wid` only shows up halfway. Case doesn't matter.
- **Here**: names in the current folder that match, fuzzily.

![file browser find](../img/components/file-browser-find.svg)

<!-- svg: file-browser-find -->
```text
┌────────────────────────────────────────────────────────────────────┐
│  SCORE  NAME                                      PERMS            │
│▌ 92.0  ▮ ~/Projects/GH/i3tui/crates/i3tui-widgets/ drwxr-xr-x      │
│  31.5  ▮ ~/Projects/GH/i3tui/docs/widgets/         drwxr-xr-x      │
│   8.0  ▮ ~/P…/i3tui/target/doc/i3tui_widgets/      drwxr-x---      │
│   0.5  ▮ ~/Downloads/i3tui-widgets-demo/           drwx------      │
│    -   ▮ i3tui-widgets/                  here      drwxr-xr-x      │
│    -   ▮ i3-widgets.sh                   here      -rwxr-xr-x      │
│ /  i3 wid_                                                   4 + 2 │
└────────────────────────────────────────────────────────────────────┘
```

The matches keep the view's shape and its colours, kind marks, folder and program names, and the list's permissions included: the list above gains a `SCORE` column, the tree below keeps the lines that match, in the folders open, and the folders they are in, the navigator puts them in its middle column with the preview beside it, columns flow them down, and folder shows them as tiles. Matched letters are bold orange, scores muted, and the bar counts the matches: `4 + 2`, folders you've been to and names here.

![file browser find tree](../img/components/file-browser-find-tree.svg)

<!-- svg: file-browser-find-tree -->
```text
┌────────────────────────────────────────────────────────────────────┐
│ ▾ ▮ ~/                                                             │
│ │ ▾ ▮ Projects/GH/i3tui/                                           │
│ │ │ ▾ ▮ crates/                                                    │
│ │ │ │▌▮ i3tui-widgets/                                  92.0       │
│ │ │ ▾ ▮ docs/                                                      │
│ │ │ │ ▮ widgets/                                        31.5       │
│ │ │ ▸ ▮ target/                                          8.0       │
│ │ │   ▮ i3-widgets.sh                                   here       │
│ │ ▾ ▮ Downloads/                                                   │
│ │ │ ▮ i3tui-widgets-demo/                                0.5       │
│ /  i3 wid_                                                   4 + 2 │
└────────────────────────────────────────────────────────────────────┘
```

| keys | do |
|---|---|
| `↑` `↓`, `Ctrl+p` `Ctrl+n` | the previous or next match |
| `Tab` | complete the selected match into the box |
| `Enter` | go there; it counts as a visit |
| `Esc` | back to where you were |

A visit adds to a folder's score, and the score counts for less as it ages: a visit in the last hour counts four times, in the last day twice, in the last week half, older a quarter. Scores that add up past 10,000 are scaled down so old folders fade out. The history is kept by the host in its data folder (the kernel does no I/O), one line a folder, and `.import_zoxide(true)` starts it from your zoxide database.

## Commands

:::{admonition} Not built yet
:class: planned
Nothing in this section is built yet.
:::

`:` turns the bar into a command line, the way ranger and vim do it. It runs:

- the built-in commands: `cd`, `mkdir`, `touch`, `rename`, `copy`, `move`, `delete`, `chmod`, `open-with`, `sort`, `hidden`, `view`
- your own, from the config or a module
- Rune scripts, from plugins

As you type, a small dark panel with a glowing edge just above the bar lists the names of the commands that match, nothing more. It is only as wide as the longest name, so the body stays in view beside it. The best one shows as muted text after the cursor. `Tab` takes it, and `Tab` again goes to the next. Once the name is in, `Tab` completes its arguments: paths, flags, and the values a command says it takes.

![file browser command](../img/components/file-browser-command.svg)

<!-- svg: file-browser-command -->
```text
┌────────────────────────────────────────────────────────────────────┐
│ ▮ projects/  │ ▮ i3tui/       │ README.md  2.1 KiB                 │
│ ▮ i3tui/     │   ▮ crates/    │ # i3tui                            │
│ rename       │   ▮ docs/      │                                    │
│ rename-all   │   ▮ Cargo.toml │ A microkernel for                  │
│ render-docs  │   ▮ README.md  │ terminal UIs.                      │
│ :  ren▁ame                                               Tab ⏎ Esc │
└────────────────────────────────────────────────────────────────────┘
```

Your own commands, in the config:

```text
command touch-today  "touch %d/$(date +%F).md"
command mkpy         "mkdir -p %d/%1 && touch %d/%1/__init__.py"   # %1: the first argument
command open-in-tab  :open-tab %f
```

`%f` is the entry under the cursor, `%s` the selected entries, `%d` the current folder, and `%1`, `%2` the arguments you type. A command that starts with `:` runs another i3tui command; anything else runs in the shell, off the UI thread, with its output in a Toast when it's short or a log pane when it's long.

From a module, or a Rune plugin:

```rust,compile_fail
reg.command("render-docs", "run docs/build.rn on %d")
    .args([Arg::path("FOLDER").default("%d")])
    .run(|cx, args| cx.spawn_script("docs/build.rn", args));
```

`Esc` closes the line and gives the status bar back; `↑` and `↓` on an empty line go through the commands you ran before.

## Views

| view | key | what you see | good for |
|---|---|---|---|
| `View::Navigator` | `1` | Miller columns: the parent, the current folder and a preview; `h` and `l` walk up and down the tree | moving around fast |
| `View::Columns` | `2` | the current folder's names flowing down a column and on into the next, like `ls -C`; `j k` move down and up, `h l` to the next or last column | a big folder at a glance |
| `View::List` | `3` | a row per entry with size, modified and permissions; `s` sorts by the next column | the newest, the largest, who can write |
| `View::Tree` | `4` | the folder as a tree you open and close in place | the shape of a project |
| `View::Folder` | `5` | a grid of tiles, one per entry | browsing by eye |

`v` goes to the next view. The cursor stays on the same entry when you switch, and when you go back up to a folder it's on the folder you came from.

:::{admonition} Not built yet
:class: planned
Each view remembering its own scroll isn't built yet: they share one.
:::

List and Columns always start with `../`, the folder above. Open it with `Enter` or a click to go up, the same as `h`. At `/` it isn't there.

### Scrolling

Every view scrolls. When there are more entries than fit, a thin scrollbar shows at the body's right edge: a muted track `│` and a cyan thumb `┃` whose size and place say how much you see and where you are. The status bar adds the position, `1/24`. The wheel, `PageUp` and `PageDown`, `Ctrl+d` and `Ctrl+u`, `g g` and `G` move through it, and a folder of a hundred thousand entries scrolls as fast as one of ten: only the rows in view are drawn ([Large and streaming data](../kernel/large-data.md)).

### Navigator

The example above.

The preview column shows what the cursor is on, by what it holds:

- a folder: its names, folders first with a trailing `/`, hidden ones left out
- a `.json` file: laid out, one key a line
- a `.zip` or `.tar`: its members and their sizes, read from the archive's own headers, with a top line that says how many there are
- a `.gz`, `.tgz` or `.tar.gz`: that it's compressed, and its size
- other text: highlighted by its kind
- an image: the picture in half blocks, with the `images` feature, shrunk once when it's read so moving the cursor stays fast
- a binary file: `binary` and its size
- a broken link, a pipe, a socket or a device: a line that says there's nothing to show

A preview never reads a whole file. Text and JSON come from the file's first 64 KiB, at most 10,000 lines of up to 1,024 cells each, and a last line says when some was cut. JSON that's bigger than that or nested more than 64 deep shows as plain text. An archive lists at most 10,000 members and reads at most 32 MiB to find them; when it stops early, the top line says why. A byte-order mark at the start of a file isn't shown. Sizes read `812 B`, `3.4 KiB`, `1.2 MiB`, in the unit they round to, so 1,023.95 KiB reads `1.0 MiB`.

### Columns

Names run down the first column, then on into the next. They aren't rows: only the name under the cursor is marked. A name too long for its column is cut with `…` before its extension, so `component_….rs` still says what it is.

:::{admonition} Not built yet
:class: planned
The whole name showing in the status bar when the cursor is on a cut one isn't built yet, here or in the folder view.
:::


![file browser columns](../img/components/file-browser-columns.svg)

<!-- svg: file-browser-columns -->
```text
┌────────────────────────────────────────────────────────────────────┐
│ ▮ ../           ▮ draw.rs       ▮ hooks.rs      ▮ sample.rs       ┃│
│ ▮ bus.rs        ▮ element.rs    ▮ layout.rs     ▮ scroll.rs       ┃│
│ ▮ callback.rs   ▮ emit.rs       ▮ lib.rs        ▮ sender.rs       ┃│
│ ▮ componen….rs  ▮ event_bu….rs  ▮ module.rs     ▮ shared.rs       ┃│
│ ▮ context.rs    ▮ focus.rs      ▮ persist.rs    ▮ testing_….rs    ┃│
│ ▮ cx.rs         ▮ height_i….rs  ▮ reconcil….rs  ▮ tree.rs         ┃│
│ ~/projects/i3tui/crates/i3tui-kernel/src  1/25          hjkl ⏎ / v │
└────────────────────────────────────────────────────────────────────┘
```

### List

![file browser list](../img/components/file-browser-list.svg)

<!-- svg: file-browser-list -->
```text
┌────────────────────────────────────────────────────────────────────┐
│   NAME ▾            SIZE   MODIFIED          PERMS                 │
│ ▮ ../                  -   2026-12-17 21:40  drwxr-xr-x            │
│ ▮ crates/              -   2026-12-17 20:14  drwxr-xr-x            │
│▌▮ docs/                -   2026-12-17 21:02  drwxr-xr-x            │
│ ▮ build.sh        1.2 KiB  2026-12-17 09:31  -rwxr-xr-x            │
│ ▮ Cargo.toml      1.9 KiB  2026-12-17 11:40  -rw-r--r--            │
│ ▮ README.md       2.1 KiB  2026-12-17 12:05  -rw-------            │
│ ~/projects/i3tui                                      hjkl ⏎ / v s │
└────────────────────────────────────────────────────────────────────┘
```

### Permissions

The list's `PERMS` column colours each letter: `d` folder in `info`, `l` link in `scope`, `r` read in yellow, `w` write in `danger`, `x` run in `ok`, `-` in `muted`. A file only its owner can read, like `README.md` above, stands out by what's missing. On Windows the column shows the read-only and hidden flags instead.

### Tree

![file browser tree](../img/components/file-browser-tree.svg)

<!-- svg: file-browser-tree -->
```text
┌────────────────────────────────────────────────────────────────────┐
│ ▾ ▮ i3tui/                                                         │
│ │ ▸ ▮ crates/                                                      │
│ │ ▾ ▮ docs/                                                        │
│ │ │ ▸ ▮ components/                                                │
│ │ │ ▌ ▮ index.md                                                   │
│ │ │   ▮ conf.py                                                    │
│ │   ▮ Cargo.toml                                                   │
│ ~/projects/i3tui                                      hjkl ⏎ / v ␣ │
└────────────────────────────────────────────────────────────────────┘
```

### Folder

A grid of dark tiles with thin edges, one per entry, each two rows tall: the name at the left, then at the right the size, or for a folder just the number of entries in it. Every tile has its top right corner cut. Files have a dim teal edge and folders a cyan one. The selected tile is edged in the cursor's cyan, on its ground.

:::{admonition} Not built yet
:class: planned
A folder's second layer, a back sheet half a row above and one column to the right, the glow, and the corner cut two cells across with the diagonals from Unicode's legacy computing set, aren't built yet.
:::

A name too long for one line wraps onto a second, after a `_` or `-`, or before the extension, where it can. If it's too long for two, the second line shows its end after `…`, so you still see how it starts and its extension. The whole name of the selected tile shows in the status bar.

![file browser folder long](../img/components/file-browser-folder-long.svg)

<!-- svg: file-browser-folder-long -->
```text
┌────────────────────────────────────────────────────────────────────┐
│                                                                    │
│  component_      event_bubb      snapshots/      reconcile_        │
│  registry/       …oalescing/                     …hildren.rs       │
│           12               8              31         14.2 KiB      │
│                                                                    │
│                                                                    │
│  virtual_li      testing_co      2026-12-17      build_rele        │
│  …t_index.rs     …tations.rs     …n-notes.md     …tifacts.sh       │
│       9.8 KiB        22.1 KiB        48.0 KiB         3.3 KiB      │
│                                                                    │
│                                                                    │
│  lib.rs                                                            │
│                                                                    │
│       1.1 KiB                                                      │
│ ~/projects/i3tui/crates/i3tui-kernel  virtual_list_height_index.rs │
└────────────────────────────────────────────────────────────────────┘
```

![file browser folder](../img/components/file-browser-folder.svg)

<!-- svg: file-browser-folder -->
```text
┌────────────────────────────────────────────────────────────────────┐
│                                                                   ┃│
│  crates/         docs/           examples/       build.sh         ┃│
│                                                                   ││
│            7               6               3          1.2 KiB     ││
│                                                                   ││
│ ~/projects/i3tui  2/9                                   hjkl ⏎ / v │
└────────────────────────────────────────────────────────────────────┘
```

## Variants

:::{admonition} Not built yet
:class: planned
Nothing in this section is built yet. The browser takes no variant.
:::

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

## Options

| builder method | type | default | does |
|---|---|---|---|
| `FileBrowser::new(dir)` | `impl Into<PathBuf>` |  | where it starts |
| `.preview(b)` | `bool` | `true` | the right column previews the selected file |
| `.hidden_files(b)` | `bool` | `false` | dot files shown |
| `.on_open(f)` | `Fn(&Path)` | none | called with the path when you open a file |
| `.columns(n)` | `u8` | `3` | how many Miller columns the navigator shows at `Lg` and up |
| `.view(v)` | `View` | `Navigator` | which view it opens in |
| `.kind_mark(m)` | `KindMark` | `Shapes` | the mark before each name: `Shapes`, `Dot`, `Square`, `Bar`, `Cell`, `None` |
| `.sort(by)` | `SortBy` | `Name` | the list's sort: `Name`, `Size`, `Modified`, `Kind` |
| `.home(dir)` | `impl Into<PathBuf>` | `$HOME` | the folder `~` stands for |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
These options aren't built yet:

| builder method | type | default | does |
|---|---|---|---|
| `.history(store)` | `impl History` | none | where visits are kept for `/`; the host gives one |
| `.import_zoxide(b)` | `bool` | `false` | start the history from zoxide's database |
:::

## Responsive

The same browser at four widths. The cursor stays on the same entry as you resize, and nothing is lost.

Below `Md`, two things shrink so the names keep the room:

- **The path** is cut from the middle with `…`, keeping `~/` or `/` and as many of the last folders as fit: `~/P…/i3tui-widgets/src`.
- **Long names** are cut before their extension, so the kind still shows: `component_….rs`. The whole name shows in the status bar when the cursor is on it.

`Xs`, 36 columns: one column, the current folder, scrolled to the first of 24 entries. The path is cut from the middle, long names are cut before their extension, and there's no room for keys.

![file browser xs](../img/components/file-browser-xs.svg)

<!-- svg: file-browser-xs -->
```text
┌──────────────────────────────────┐
│▌▮ button_group.rs               ┃│
│ ▮ component_registry_and_….rs   ││
│ ▮ event_bubbling_and_coal….rs   ││
│ ▮ lib.rs                        ││
│ ~/P…/i3tui-widgets/src     1/24  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the current folder and a preview of the selected file. A long path keeps its last folders.

![file browser sm](../img/components/file-browser-sm.svg)

<!-- svg: file-browser-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│▌▮ button_gro….rs│ button_group.rs  2.4 KiB               │
│ ▮ component_….rs│                                        │
│ ▮ event_bubb….rs│ pub struct ButtonGroup {               │
│ ▮ lib.rs        │     buttons: Vec<Button>,              │
│                 │ }                                      │
│ ~/Projects/GH/i3tui/crates/i3tui-widgets/src             │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the parent, the current folder and the next level down, with how many entries each holds. The keys show.

![file browser md](../img/components/file-browser-md.svg)

<!-- svg: file-browser-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▮ projects/       │ ▮ crates/         │ ▮ i3tui-kernel/      7                                   │
│▌▮ i3tui/          │▌▮ docs/           │ ▮ i3tui-tiles/      31                                   │
│ ▮ imux/           │ ▮ Cargo.toml      │ ▮ i3tui-widgets/    44                                   │
│ ▮ exfil/          │ ▮ README.md       │ ▮ i3tui-data/        9                                   │
│                   │                   │ ▮ i3tui-app/        12                                   │
│ ~/projects/i3tui/crates                                                               hjkl ⏎ / v │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: four columns, the last a wide preview of the selected file with its size and date.

![file browser lg](../img/components/file-browser-lg.svg)

<!-- svg: file-browser-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▮ GH/              │ ▮ projects/       │ ▮ crates/         │ README.md  2.1 KiB 2026-12-17 12:05                                         │
│ ▮ Documents/       │▌▮ i3tui/          │ ▮ docs/           │                                                                             │
│ ▮ Downloads/       │ ▮ imux/           │ ▮ Cargo.toml      │ # i3tui                                                                     │
│▌▮ Projects/        │ ▮ exfil/          │▌▮ README.md       │                                                                             │
│ ▮ Pictures/        │                   │                   │ A microkernel for terminal UIs. Everything on                               │
│                    │                   │                   │ screen is a container.                                                      │
│ ~/Projects/GH/i3tui/README.md   6                                                                                             hjkl ⏎ / v │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

The navigator shows three columns at `Md` and up, two at `Sm` (no parent) and one below. Columns and Folder reflow to the width. List drops the kind column below `Md` and the modified column below `Sm`. Tree is the same at every width. Folders and previews are read off the UI thread, and a slow disk shows `reading…`, never a frozen screen. A folder opened in the tree is read when it opens.

### Every view at every size

The navigator's sizes are above. The other four views at the same widths:

#### Columns

`Xs`, 36 columns.

![file browser columns xs](../img/components/file-browser-columns-xs.svg)

<!-- svg: file-browser-columns-xs -->
```text
┌──────────────────────────────────┐
│ ▮ ../           ▮ draw.rs       ┃│
│ ▮ bus.rs        ▮ element.rs    ┃│
│ ▮ callback.rs   ▮ emit.rs       ┃│
│ ▮ componen….rs  ▮ event_bu….rs  ││
│ ▮ context.rs    ▮ focus.rs      ││
│ ▮ cx.rs         ▮ height_i….rs  ││
│ ~/p…/i3tui-kernel/src  1/25      │
└──────────────────────────────────┘
```

`Sm`, 60 columns.

![file browser columns sm](../img/components/file-browser-columns-sm.svg)

<!-- svg: file-browser-columns-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ ▮ ../           ▮ draw.rs       ▮ hooks.rs              ┃│
│ ▮ bus.rs        ▮ element.rs    ▮ layout.rs             ┃│
│ ▮ callback.rs   ▮ emit.rs       ▮ lib.rs                ┃│
│ ▮ componen….rs  ▮ event_bu….rs  ▮ module.rs             ┃│
│ ▮ context.rs    ▮ focus.rs      ▮ persist.rs            ││
│ ▮ cx.rs         ▮ height_i….rs  ▮ reconcil….rs          ││
│ ~/projects/i3tui/crates/i3tui-kernel/src  1/25           │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns.

![file browser columns md](../img/components/file-browser-columns-md.svg)

<!-- svg: file-browser-columns-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▮ ../              ▮ cx.rs            ▮ focus.rs         ▮ module.rs        ▮ sender.rs          │
│ ▮ bus.rs           ▮ draw.rs          ▮ height_index.rs  ▮ persist.rs       ▮ shared.rs          │
│ ▮ callback.rs      ▮ element.rs       ▮ hooks.rs         ▮ reconcile_k….rs  ▮ testing_com….rs    │
│ ▮ component_r….rs  ▮ emit.rs          ▮ layout.rs        ▮ sample.rs        ▮ tree.rs            │
│ ▮ context.rs       ▮ event_bubbl….rs  ▮ lib.rs           ▮ scroll.rs        ▮ virtual_list.rs    │
│                                                                                                  │
│ ~/projects/i3tui/crates/i3tui-kernel/src                                              hjkl ⏎ / v │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns.

![file browser columns lg](../img/components/file-browser-columns-lg.svg)

<!-- svg: file-browser-columns-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▮ ../              ▮ context.rs       ▮ emit.rs          ▮ hooks.rs         ▮ persist.rs       ▮ sender.rs        ▮ virtual_list.rs      │
│ ▮ bus.rs           ▮ cx.rs            ▮ event_bubbl….rs  ▮ layout.rs        ▮ reconcile_k….rs  ▮ shared.rs                               │
│ ▮ callback.rs      ▮ draw.rs          ▮ focus.rs         ▮ lib.rs           ▮ sample.rs        ▮ testing_com….rs                         │
│ ▮ component_r….rs  ▮ element.rs       ▮ height_index.rs  ▮ module.rs        ▮ scroll.rs        ▮ tree.rs                                 │
│                                                                                                                                          │
│                                                                                                                                          │
│ ~/projects/i3tui/crates/i3tui-kernel/src                                                                                      hjkl ⏎ / v │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

#### List

`Xs`, 36 columns.

![file browser list xs](../img/components/file-browser-list-xs.svg)

<!-- svg: file-browser-list-xs -->
```text
┌──────────────────────────────────┐
│   NAME ▾                   SIZE  │
│ ▮ ../                         - ┃│
│ ▮ crates/                     - ┃│
│▌▮ docs/                       - ┃│
│ ▮ examples/                   - ││
│ ▮ build.sh               1.2 KiB││
│ ~/projects/i3tui  3/10           │
└──────────────────────────────────┘
```

`Sm`, 60 columns.

![file browser list sm](../img/components/file-browser-list-sm.svg)

<!-- svg: file-browser-list-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│   NAME ▾                       SIZE  PERMS               │
│ ▮ ../                             -  drwxr-xr-x         ┃│
│ ▮ crates/                         -  drwxr-xr-x         ┃│
│▌▮ docs/                           -  drwxr-xr-x         ┃│
│ ▮ examples/                       -  drwxr-xr-x         ││
│ ▮ build.sh                   1.2 KiB -rwxr-xr-x         ││
│ ~/projects/i3tui  3/10                                   │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns.

![file browser list md](../img/components/file-browser-list-md.svg)

<!-- svg: file-browser-list-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│   NAME ▾                       SIZE  MODIFIED            PERMS                                   │
│ ▮ ../                             -  2026-12-17 21:40    drwxr-xr-x                             ┃│
│ ▮ crates/                         -  2026-12-17 20:14    drwxr-xr-x                             ┃│
│▌▮ docs/                           -  2026-12-17 21:02    drwxr-xr-x                             ┃│
│ ▮ examples/                       -  2026-12-16 18:22    drwxr-xr-x                             ││
│ ▮ build.sh                   1.2 KiB 2026-12-17 09:31    -rwxr-xr-x                             ││
│ ~/projects/i3tui  3/10                                                              hjkl ⏎ / v s │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns.

![file browser list lg](../img/components/file-browser-list-lg.svg)

<!-- svg: file-browser-list-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│   NAME ▾                   KIND          SIZE  MODIFIED            PERMS                                                                 │
│ ▮ ../                      dir              -  2026-12-17 21:40    drwxr-xr-x                                                           ┃│
│ ▮ crates/                  dir              -  2026-12-17 20:14    drwxr-xr-x                                                           ┃│
│▌▮ docs/                    dir              -  2026-12-17 21:02    drwxr-xr-x                                                           ┃│
│ ▮ examples/                dir              -  2026-12-16 18:22    drwxr-xr-x                                                           ││
│ ▮ build.sh                 shell       1.2 KiB 2026-12-17 09:31    -rwxr-xr-x                                                           ││
│ ~/projects/i3tui  3/10                                                                                                      hjkl ⏎ / v s │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

#### Tree

`Xs`, 36 columns.

![file browser tree xs](../img/components/file-browser-tree-xs.svg)

<!-- svg: file-browser-tree-xs -->
```text
┌──────────────────────────────────┐
│ ▾ ▮ i3tui/                       │
│ │ ▸ ▮ crates/                    │
│ │ ▾ ▮ docs/                      │
│ │ │ ▸ ▮ components/              │
│ │ │ ▌ ▮ index.md                 │
│ │ │   ▮ conf.py                  │
│ ~/projects/i3tui                 │
└──────────────────────────────────┘
```

`Sm`, 60 columns.

![file browser tree sm](../img/components/file-browser-tree-sm.svg)

<!-- svg: file-browser-tree-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ ▾ ▮ i3tui/                                               │
│ │ ▸ ▮ crates/                                            │
│ │ ▾ ▮ docs/                                              │
│ │ │ ▸ ▮ components/                                      │
│ │ │ ▌ ▮ index.md                                         │
│ │ │   ▮ conf.py                                          │
│ ~/projects/i3tui                                         │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns.

![file browser tree md](../img/components/file-browser-tree-md.svg)

<!-- svg: file-browser-tree-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▾ ▮ i3tui/                                                                                       │
│ │ ▸ ▮ crates/                                                                                    │
│ │ ▾ ▮ docs/                                                                                      │
│ │ │ ▸ ▮ components/                                                                              │
│ │ │ ▌ ▮ index.md                                                                                 │
│ │ │   ▮ conf.py                                                                                  │
│ ~/projects/i3tui                                                                    hjkl ⏎ / v ␣ │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns.

![file browser tree lg](../img/components/file-browser-tree-lg.svg)

<!-- svg: file-browser-tree-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▾ ▮ i3tui/                                                                                                                               │
│ │ ▸ ▮ crates/                                                                                                                            │
│ │ ▾ ▮ docs/                                                                                                                              │
│ │ │ ▸ ▮ components/                                                                                                                      │
│ │ │ ▌ ▮ index.md                                                                                                                         │
│ │ │   ▮ conf.py                                                                                                                          │
│ ~/projects/i3tui                                                                                                            hjkl ⏎ / v ␣ │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

#### Folder

`Xs`, 36 columns.

![file browser folder xs](../img/components/file-browser-folder-xs.svg)

<!-- svg: file-browser-folder-xs -->
```text
┌──────────────────────────────────┐
│                                 ┃│
│  crates/         docs/          ││
│                                 ││
│            7               6    ││
│                                 ││
│                                 ││
│ ~/projects/i3tui  2/9            │
└──────────────────────────────────┘
```

`Sm`, 60 columns.

![file browser folder sm](../img/components/file-browser-folder-sm.svg)

<!-- svg: file-browser-folder-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│                                                         ┃│
│  crates/         docs/           examples/              ┃│
│                                                         ││
│            7               6               3            ││
│                                                         ││
│                                                         ││
│ ~/projects/i3tui  2/9                                    │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns.

![file browser folder md](../img/components/file-browser-folder-md.svg)

<!-- svg: file-browser-folder-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                 ┃│
│  crates/         docs/           examples/       build.sh        Cargo.lock      Cargo.toml     ┃│
│                                                                                                 ┃│
│            7               6               3          1.2 KiB        41.2 KiB         1.9 KiB   ┃│
│                                                                                                 ││
│                                                                                                 ││
│ ~/projects/i3tui  2/9                                                                 hjkl ⏎ / v │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns.

![file browser folder lg](../img/components/file-browser-folder-lg.svg)

<!-- svg: file-browser-folder-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                                                         ┃│
│  crates/         docs/           examples/       build.sh        Cargo.lock      Cargo.toml      CHANGELOG       README.md              ┃│
│                                                                                                  .md                                    ┃│
│            7               6               3          1.2 KiB        41.2 KiB         1.9 KiB         3.4 KiB         2.1 KiB           ┃│
│                                                                                                                                         ┃│
│                                                                                                                                         ││
│ ~/projects/i3tui  2/9                                                                                                         hjkl ⏎ / v │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

A pane that's taller than it is wide, like a sidebar or a phone held upright, gets the same views laid out downwards. A cell is about twice as tall as it is wide, so tall means rows times two is more than columns. These are 36 columns by 30 rows.

#### Navigator

The navigator stacks: the current folder on top, the selected entry's preview below, under a shaded header.

![file browser tall navigator xs](../img/components/file-browser-tall-navigator-xs.svg)

<!-- svg: file-browser-tall-navigator-xs -->
```text
┌──────────────────────────────────┐
│ ▮ ../                            │
│ ▮ crates/                        │
│▌▮ docs/                          │
│ ▮ examples/                      │
│ ▮ build.sh                       │
│ ▮ Cargo.lock                     │
│ ▮ Cargo.toml                     │
│ ▮ CHANGELOG.md                   │
│ ▮ README.md                      │
│ ▮ rust-toolchain.toml            │
│                                  │
│ docs/  4 folders, 3 files        │
│                                  │
│ ▮ components/                    │
│ ▮ examples/                      │
│ ▮ kernel/                        │
│ ▮ layout/                        │
│ ▮ conf.py                        │
│ ▮ index.md                       │
│ ▮ requirements.txt               │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│ ~/projects/i3tui  3/10           │
└──────────────────────────────────┘
```

#### Columns

Columns becomes one long column, so a folder of 25 fits without scrolling.

![file browser tall columns xs](../img/components/file-browser-tall-columns-xs.svg)

<!-- svg: file-browser-tall-columns-xs -->
```text
┌──────────────────────────────────┐
│ ▮ ../                            │
│ ▮ bus.rs                         │
│ ▮ callback.rs                    │
│ ▮ component_registry.rs          │
│ ▮ context.rs                     │
│ ▮ cx.rs                          │
│ ▮ draw.rs                        │
│ ▮ element.rs                     │
│ ▮ emit.rs                        │
│ ▮ event_bubbling.rs              │
│ ▮ focus.rs                       │
│ ▮ height_index.rs                │
│ ▮ hooks.rs                       │
│ ▮ layout.rs                      │
│ ▮ lib.rs                         │
│ ▮ module.rs                      │
│ ▮ persist.rs                     │
│ ▮ reconcile_keys.rs              │
│ ▮ sample.rs                      │
│ ▮ scroll.rs                      │
│ ▮ sender.rs                      │
│ ▮ shared.rs                      │
│ ▮ testing_compose.rs             │
│ ▮ tree.rs                        │
│ ▮ virtual_list.rs                │
│                                  │
│ ~/p…/i3tui-kernel/src  17/25     │
└──────────────────────────────────┘
```

#### List

List keeps the name and the permissions, and shows more rows.

![file browser tall list xs](../img/components/file-browser-tall-list-xs.svg)

<!-- svg: file-browser-tall-list-xs -->
```text
┌──────────────────────────────────┐
│   NAME ▾             PERMS       │
│ ▮ ../                drwxr-xr-x  │
│ ▮ crates/            drwxr-xr-x  │
│▌▮ docs/              drwxr-xr-x  │
│ ▮ examples/          drwxr-xr-x  │
│ ▮ build.sh           -rwxr-xr-x  │
│ ▮ Cargo.lock         -rw-r--r--  │
│ ▮ Cargo.toml         -rw-r--r--  │
│ ▮ CHANGELOG.md       -rw-r--r--  │
│ ▮ README.md          -rw-------  │
│ ▮ rust-toolc….toml  -rw-r--r--  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│ ~/projects/i3tui  3/10           │
└──────────────────────────────────┘
```

#### Tree

Tree shows more of the project at once.

![file browser tall tree xs](../img/components/file-browser-tall-tree-xs.svg)

<!-- svg: file-browser-tall-tree-xs -->
```text
┌──────────────────────────────────┐
│ ▾ ▮ i3tui/                       │
│ │ ▾ ▮ crates/                    │
│ │ │ ▸ ▮ i3tui-app/               │
│ │ │ ▸ ▮ i3tui-core/              │
│ │ │ ▸ ▮ i3tui-data/              │
│ │ │ ▾ ▮ i3tui-kernel/            │
│ │ │ │ ▸ ▮ src/                   │
│ │ │ │ ▸ ▮ tests/                 │
│ │ │ │   ▮ Cargo.toml             │
│ │ │ ▸ ▮ i3tui-tiles/             │
│ │ │ ▸ ▮ i3tui-widgets/           │
│ │ ▾ ▮ docs/                      │
│ │ │ ▸ ▮ components/              │
│ │ │ ▸ ▮ kernel/                  │
│ │ │ ▌ ▮ index.md                 │
│ │ │   ▮ conf.py                  │
│ │ ▸ ▮ examples/                  │
│ │   ▮ build.sh                   │
│ │   ▮ Cargo.lock                 │
│ │   ▮ Cargo.toml                 │
│ │   ▮ CHANGELOG.md               │
│ │   ▮ README.md                  │
│ │   ▮ rust-toolchain.toml        │
│                                  │
│                                  │
│                                  │
│ ~/p…/i3tui/docs/index.md  15/23  │
└──────────────────────────────────┘
```

#### Folder

Folder lays its tiles two wide, running down.

![file browser tall folder xs](../img/components/file-browser-tall-folder-xs.svg)

<!-- svg: file-browser-tall-folder-xs -->
```text
┌──────────────────────────────────┐
│                                  │
│  crates/         docs/           │
│                                  │
│            7               6     │
│                                  │
│                                  │
│  examples/       build.sh        │
│                                  │
│            3          1.2 KiB    │
│                                  │
│                                  │
│  Cargo.lock      Cargo.toml      │
│                                  │
│      41.2 KiB         1.9 KiB    │
│                                  │
│                                  │
│  CHANGELOG       README.md       │
│  .md                             │
│       3.4 KiB         2.1 KiB    │
│                                  │
│                                  │
│  rust-toolc                      │
│  …chain.toml                     │
│         88 B                     │
│                                  │
│                                  │
│ ~/projects/i3tui                 │
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp`, `Ctrl+f`, `Ctrl+b` | a page down, up |
| `l`, `Enter` | into it; a file, opened |
| `h` | up a level |
| `r` | read it again |
| `z h` | hidden files shown, or not |
| `v` | the next view |
| `1` … `5` | navigator, columns, list, tree, folder |
| `s` | the list's next sort column |
| `Space` | in the tree, open or close a folder |
| `/` | the input line: a name filters, a path goes there |
| `Esc` | the status bar back |

:::{admonition} Not built yet
:class: planned
`:`, the command line with completion, isn't built yet.
:::

<!-- actions: FileBrowser -->
`FileBrowser`'s actions, remapped in `[keys.filebrowser]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `down` | `j`, `Down` | the entry below |
| `up` | `k`, `Up` | the entry above |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the first entry |
| `last` | `G`, `End` | the last entry |
| `open` | `Enter` | open it |
| `right` | `l`, `Right` | open it, or the next column |
| `left` | `h`, `Left` | close it, or go up |
| `parent` | `Backspace` | the folder above |
| `toggle` | `Space` | open or close a folder |
| `view` | `v` | the next view |
| `navigator` | `1` | the navigator view |
| `columns` | `2` | the columns view |
| `list` | `3` | the list view |
| `tree` | `4` | the tree view |
| `tiles` | `5` | the folder view, in tiles |
| `sort` | `s` | sort by the next field, in the list |
| `hidden` | `z`, `z h` | then h show hidden files or not |
| `reload` | `r` | read the folder again |
| `search` | `/` | find by name, or type a path |
| `clear` | `Esc` | clear the search |
<!-- /actions -->

## Opening files

The browser doesn't show files. It says which file you picked and leaves the showing to others, like a [File viewer](file-viewer.md) or your own handler:

| you | the browser emits |
|---|---|
| select a file: one click, or the cursor lands on it | `FileSelected { path, kind }` |
| open a file: a double click, `Enter` or `l` | `FileOpen { path, kind, how }` |

Both go up through the browser's ancestors first, so your app catches them with `.on::<FileSelected>()` and `.on::<FileOpen>()`. What nothing handles goes on to the bus, where a File viewer or an opener picks it up. Folders never emit these, they open in place.

```rust
# use i3tui::components::{FileBrowser, FileOpen};
# use i3tui::kernel::{Element, Handled};
# fn files() -> Element {
Element::from(FileBrowser::new("~/projects/i3tui"))
    .on::<FileOpen>(|e| { eprintln!("opened {}", e.path.display()); Handled::No })
# }
```

Return `Handled::No` to let it go on to the bus as well.

## Mouse

| where | click | double-click |
|---|---|---|
| a folder | opens it in place: the tree unfolds it under itself (a second click folds it), the other views show it where they are | |
| a file | selects it and shows its preview | opens it, as `Enter` does |
| the navigator's parent column | goes to that folder | |
| a folder in the status bar's path | goes up to it | |
| a match under `/`, a name in the `:` panel | takes it, as `Enter` does | |
| the scrollbar | jumps there; drag the thumb to scroll | |
| the list's column header | sorts by that column; again reverses | |

Nothing opens in a new pane or window. `h` or `Backspace` goes back, with the cursor where it was. The wheel moves the cursor. Clicking also moves focus to the browser, as it does for any container.

:::{admonition} Not built yet
:class: planned
These aren't built yet: a click on the navigator's parent column, on a folder in the status bar's path, on the scrollbar or on the list's column header, the mouse's back button, the wheel scrolling the column under the pointer rather than the cursor, and a right click opening the `:` panel.
:::

## Events

Everything you do in the browser emits an event: moving, opening, finding, running a command, changing a file. An action that's refused emits one too, so your app always hears about it. An event with nobody listening for it isn't built at all, so this costs nothing until you subscribe.

Each event goes up through the browser's ancestors and then to the bus, like `FileOpen` above. Catch one kind with `.on::<FolderEntered>()`.

| action | event | carries |
|---|---|---|
| the cursor lands on a file | `FileSelected` | `path`, `kind` |
| open a file | `FileOpen` | `path`, `kind`, `how` |
| open a folder | `FolderEntered` | `path` |
| go up, `h` or `../` | `FolderLeft` | `from`, `to` |
| read it again, `r` | `FolderReloaded` | `path`, `entries` |
| change the view | `ViewChanged` | `from`, `to` |
| sort the list | `SortChanged` | `by`, `reversed` |
| show or hide dot files | `HiddenToggled` | `shown` |
| filter or find with `/` | `FindChanged` | `query`, `matches` |
| go to a path with `/` | `PathJumped` | `from`, `to` |
| anything that was refused | `ActionDenied` | `action`, `path`, `reason` |

:::{admonition} Not built yet
:class: planned
These events, and `FileEvent`, an enum with a variant per row, to catch every kind with `.on::<FileEvent>()`, aren't built yet:

| action | event | carries |
|---|---|---|
| run a `:` command | `CommandRun` | `name`, `args`, `paths` |
| `mkdir`, `touch` | `FileCreated` | `path`, `kind` |
| `rename` | `FileRenamed` | `from`, `to` |
| `copy` | `FileCopied` | `from`, `to` |
| `move` | `FileMoved` | `from`, `to` |
| `delete` | `FileDeleted` | `paths`, `trashed` |
| `chmod` | `PermsChanged` | `path`, `from`, `to` |
:::

### Refused actions

When an action can't happen, nothing changes and the browser emits `ActionDenied` instead of the action's own event. Today the one action that can be refused is opening a folder, `FileAction::Open`. The `reason` says why:

| reason | when |
|---|---|
| `Permission` | the system said no: no read, write or run permission on the file or its folder |
| `ReadOnly` | the disk or the folder is mounted read-only |
| `Locked` | another program holds the file |
| `Policy` | your app said no, with `.allow(...)` |

The bar says it in one line, with one word in the `danger` colour. It goes back to the path on the next key.

![file browser denied](../img/components/file-browser-denied.svg)

<!-- svg: file-browser-denied -->
```text
┌────────────────────────────────────────────────────────────────────┐
│   NAME ▾            SIZE   MODIFIED          PERMS                 │
│ ▮ ../                  -   2026-12-17 21:40  drwxr-xr-x            │
│ ▮ crates/              -   2026-12-17 20:14  drwxr-xr-x            │
│▌▮ secrets/             -   2026-12-17 08:02  d---------            │
│ ▮ build.sh        1.2 KiB  2026-12-17 09:31  -rwxr-xr-x            │
│ ▮ Cargo.toml      1.9 KiB  2026-12-17 11:40  -rw-r--r--            │
│ ▮ README.md       2.1 KiB  2026-12-17 12:05  -rw-------            │
│ DENIED  can't open secrets/, no read permission                    │
└────────────────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
`.allow(...)` and `.read_only()` aren't built yet, nor are the actions they'd allow.
:::

Your app decides what's allowed with `.allow(...)`. A denied action still emits `ActionDenied`, with `reason: Policy`, so you can log it or explain it:

```rust,compile_fail
FileBrowser::new("~/projects/i3tui")
    .allow(Action::Delete, false)                 // no deleting here
    .allow(Action::Rename, |p: &Path| !p.starts_with("crates"))
    .on::<ActionDenied>(|e| {
        audit.push(format!("{:?} {} {:?}", e.action, e.path.display(), e.reason));
        Handled::No
    })
```

`.read_only()` is `.allow(...)` turned off for every action that changes a file. Moving around, opening and finding are always allowed.

## Accessibility

No meaning rests on colour alone: a folder's name ends in `/` and the permissions are letters. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `miller`, `preview` and `tree`. The navigator is `miller`'s columns, and it keeps a cursor in each folder you've been to, as `miller` did. Folders, links and previews are read by `i3tui_content`'s `paths` and `preview`, images by its `image`, and the tree by its `tree`, which the widgets use too.
