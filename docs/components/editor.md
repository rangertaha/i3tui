# Editor

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

A text file, open for editing in a pane: your Neovim by default, or a built-in editor with line numbers, syntax colours, vim keys or plain ones, search, and files of any size.

## Example

![Editor drawn in the i3tui theme](../img/components/editor.svg)

```text
┌──────────────────────────────────────────────────────────────────────┐
│   1  use i3tui::prelude::*;                                          │
│   2                                                                  │
│   3  fn main() -> Result<()> {                                       │
│   4      let app = App::new("hello");                                │
│   5      app.run(|cx| {                                              │
│   6          Text::new("Hello, i3tui").into()                        │
│   7      })                                                          │
│   8  }                                                               │
│ NORMAL  src/main.rs +  rust                               4:9  ⏎ : / │
└──────────────────────────────────────────────────────────────────────┘
```

```rust,compile_fail
Editor::open("src/main.rs")
    .on::<FileSaved>(|e| { toast(format!("saved {}", e.path.display())); Handled::No })
```

## Parts

A border, the body with line numbers, and one shaded bar. The bar shows the mode, the file's name with `+` when it has changes you haven't saved, its language, and where the cursor is as `line:column`. The line the cursor is on is shaded. The keys show at `Md` and wider.

It's the editor a [File browser](file-browser.md) opener hands a file to: `open rs view editor`.

## Neovim by default

The Editor is your Neovim, with your config, your plugins and your keys. Whatever editor is chosen, Neovim by default or the one in the config, if it isn't installed or won't start, the Editor opens in our own built-in editor instead and the app says so once in a Toast. An Editor always opens. You can pick another editor per Editor, or let the person pick in the config:

```rust,compile_fail
Editor::open("src/main.rs")                         // Neovim, or the built-in editor without it
Editor::builtin("src/main.rs")                      // always the built-in editor
Editor::program("vim", "src/main.rs")               // vim, nano, helix, kakoune, ...; ours if it's missing
Editor::from_env("src/main.rs")                     // $VISUAL, then $EDITOR, then ours
```

```text
editor nvim           # the default; or: vim, nano, builtin, env. Missing? Ours.
```

Neovim is run headless, `nvim --embed`, and i3tui talks to it over Neovim's own UI protocol, the way Neovim's graphical front ends do. i3tui draws Neovim's screen itself, so there's no terminal in between: it takes the theme's colours where your colour scheme doesn't set them, resizes with the pane, and tells the app what Neovim is doing. `BufWritePost` becomes `FileSaved`, a mode change becomes `ModeChanged`, and the cursor and text changes become `CursorMoved` and `TextChanged`, the same events as the built-in editor. Neovim's own status line and command line show as Neovim draws them, and the pane's border says `NVIM`.

![editor nvim](../img/components/editor-nvim.svg)

<!-- svg: editor-nvim -->
```text
┌─ nvim  src/main.rs ────────────────────────────────────────── NVIM ──┐
│   1 use i3tui::prelude::*;                                           │
│   2                                                                  │
│   3 fn main() -> Result<()> {                                        │
│   4     let app = App::new("hello");                                 │
│   5     app.run(|cx| {                                               │
│   6         Text::new("Hello, i3tui").into()                         │
│   7     })                                                           │
│   8 }                                                                │
│ NORMAL  main.rs [+]                                     rust  4:9    │
│ :w                                                                   │
└──────────────────────────────────────────────────────────────────────┘
```

vim, nano or anything else runs inside a [Terminal](terminal.md), so every program that works in a terminal works here. The terminal's modes apply: `$mod+Esc` takes you to command mode to scroll, search or copy, and the border says `TERMINAL`, `COMMAND` or `VISUAL`. The app learns about saves by watching the file, so `FileSaved` still comes; modes and the cursor aren't known.

![editor nano](../img/components/editor-nano.svg)

<!-- svg: editor-nano -->
```text
┌─ nano  notes.txt ──────────────────────────────────────── TERMINAL ──┐
│  GNU nano 8.2               notes.txt               Modified         │
│                                                                      │
│ Release on Friday.                                                   │
│ Push main first, then develop.                                       │
│ Pages on a tag only.                                                 │
│                                                                      │
│                                                                      │
│ ^G Help    ^O Write Out ^W Where Is  ^K Cut       ^T Execute         │
│ ^X Exit    ^R Read File ^\ Replace   ^U Paste     ^J Justify         │
└──────────────────────────────────────────────────────────────────────┘
```

Whichever editor it is:

- `$mod` keys stay the app's, so `$mod+h` still moves focus out of Neovim or nano. Every other key goes to the editor, `:` and `/` included, which are the editor's own command line and search.
- A [File browser](file-browser.md) opener sends files to it the same way, `open rs view editor`, and `Editor::open_in(path)` opens another file in the one that's running. Neovim gets it over its protocol; other programs start again with the new file.
- Closing ends the program. If it has changes it hasn't saved, it's asked first, the way it would ask you; nothing is closed behind its back.
- Its own config is used as is: your `init.lua`, `.vimrc` or `.nanorc`. `.args([...])` passes more, like `--clean` for a known state.

The rest of this page, from Modes down, describes the built-in editor, the one you get with `Editor::builtin` or without Neovim.

## Modes

With vim keys, the default, it starts in `NORMAL`. `i`, `a` or `o` go to `INSERT`, `v` to `VISUAL`, and `Esc` back. The mode sits at the left of the bar in the mode colour. With `.vim(false)` there are no modes: you type, arrows move, and `Ctrl+s` saves.

`/` searches the file, like the file browser's `/`: the bar turns into an input box, the matches are marked in orange as you type, and the bar says which match you're on.

![editor search](../img/components/editor-search.svg)

<!-- svg: editor-search -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│   1  use i3tui::prelude::*;                                          │
│   2                                                                  │
│   3  fn main() -> Result<()> {                                       │
│   4      let app = App::new("hello");                                │
│   5      app.run(|cx| {                                              │
│   6          Text::new("Hello, i3tui").into()                        │
│   7      })                                                          │
│   8  }                                                               │
│ / app_                                                 2 of 2  n N ⎋ │
└──────────────────────────────────────────────────────────────────────┘
```

`:` opens the same command line as the file browser, with `:w`, `:q`, `:wq` and the commands your app adds.

## Variants

It takes no variant. Syntax colours come from the theme: keywords in `info`, strings in `ok`, types in `scope`, comments in `muted`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Editor::open(path)` | `impl AsRef<Path>` |  | a file, in Neovim, or the built-in editor without it |
| `Editor::builtin(path)` / `Editor::program(cmd, path)` / `Editor::from_env(path)` | | | the built-in editor, another program, or `$VISUAL` / `$EDITOR` |
| `.args(a)` | `impl IntoIterator<Item = &str>` | none | more arguments for Neovim or the program |
| `Editor::new(text)` | `impl Into<String>` |  | text that isn't a file yet |
| `.vim(b)` | `bool` | `true` | vim keys and modes, or plain keys |
| `.language(l)` | `&str` | from the extension | which syntax colours |
| `.line_numbers(n)` | `LineNumbers` | `Absolute` | `Absolute`, `Relative` or `Off` |
| `.wrap(b)` | `bool` | `false` | wrap long lines |
| `.tab_width(n)` | `u8` | `4` | spaces a tab takes |
| `.read_only(b)` | `bool` | `false` | can be read, searched and copied, not changed |

Plus the [common options](../kernel/composition.md#common-options).

## Large files

The text is kept in pieces, so a change in a 2 GB log costs the same as in a small file. Only what's on screen, and a little around it, gets syntax colours, worked out off the UI thread. A language's rules load the first time a file of it opens, from a file compiled ahead of time, so an app with the Editor in it starts as fast as one without. A file still loading shows what it has so far.

## Responsive

Below `Md` the bar drops the keys and the language, and the line numbers take the fewest columns they can. Below `Sm` the line numbers go and the file's name is cut in the middle. The mode stays at every size.

`Xs`, 36 columns: no line numbers, the name cut in the middle, the mode and the position.

![editor xs](../img/components/editor-xs.svg)

<!-- svg: editor-xs -->
```text
┌──────────────────────────────────┐
│ use i3tui::prelude::*;           │
│                                  │
│ fn main() -> Result<()> {        │
│     let app = App::new("hello"); │
│     app.run(|cx| {               │
│         Text::new("Hi").into()   │
│     })                           │
│ }                                │
│ NORMAL  crates/i3…/main.rs + 4:9 │
└──────────────────────────────────┘
```

`Sm`, 60 columns: line numbers one column wide, the full name, no language and no keys.

![editor sm](../img/components/editor-sm.svg)

<!-- svg: editor-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ 1 use i3tui::prelude::*;                                 │
│ 2                                                        │
│ 3 fn main() -> Result<()> {                              │
│ 4     let app = App::new("hello");                       │
│ 5     app.run(|cx| {                                     │
│ 6         Text::new("Hello, i3tui").into()               │
│ 7     })                                                 │
│ 8 }                                                      │
│ NORMAL  crates/i3tui-widgets/src/main.rs +           4:9 │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: wider line numbers, the language and the keys.

![editor md](../img/components/editor-md.svg)

<!-- svg: editor-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│   1  use i3tui::prelude::*;                                                                      │
│   2                                                                                              │
│   3  fn main() -> Result<()> {                                                                   │
│   4      let app = App::new("hello");                                                            │
│   5      app.run(|cx| {                                                                          │
│   6          Text::new("Hello, i3tui").into()                                                    │
│   7      })                                                                                      │
│   8  }                                                                                           │
│ NORMAL  crates/i3tui-widgets/src/main.rs +  rust                                      4:9  ⏎ : / │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same bar, and more of the file at once.

![editor lg](../img/components/editor-lg.svg)

<!-- svg: editor-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│   1  use i3tui::prelude::*;                                                                                                              │
│   2                                                                                                                                      │
│   3  fn main() -> Result<()> {                                                                                                           │
│   4      let app = App::new("hello");                                                                                                    │
│   5      app.run(|cx| {                                                                                                                  │
│   6          Text::new("Hello, i3tui").into()                                                                                            │
│   7      })                                                                                                                              │
│   8  }                                                                                                                                   │
│   9                                                                                                                                      │
│  10  #[cfg(test)]                                                                                                                        │
│  11  mod tests {                                                                                                                         │
│  12      use super::*;                                                                                                                   │
│  13                                                                                                                                      │
│  14      #[test]                                                                                                                         │
│ NORMAL  crates/i3tui-widgets/src/main.rs +  rust                                                                              4:9  ⏎ : / │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

The search line at `Xs` has no keys, only the count of matches:

![editor search xs](../img/components/editor-search-xs.svg)

<!-- svg: editor-search-xs -->
```text
┌──────────────────────────────────┐
│ use i3tui::prelude::*;           │
│                                  │
│ fn main() -> Result<()> {        │
│     let app = App::new("hello"); │
│     app.run(|cx| {               │
│         Text::new("Hi").into()   │
│     })                           │
│ }                                │
│ / app                     2 of 2 │
└──────────────────────────────────┘
```

A tall, narrow editor is the `Xs` one with more lines, so it has no picture of its own.

### Every mode

`INSERT` is the same screen with the cursor where you type and the keys for leaving it:

![editor insert](../img/components/editor-insert.svg)

<!-- svg: editor-insert -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│   1  use i3tui::prelude::*;                                          │
│   2                                                                  │
│   3  fn main() -> Result<()> {                                       │
│   4      let app = App::new("hello");                                │
│   5      app.run(|cx| {                                              │
│   6          Text::new("Hello, i3tui").into()                        │
│   7      })                                                          │
│   8  }                                                               │
│ INSERT  src/main.rs +  rust                                4:33  Esc │
└──────────────────────────────────────────────────────────────────────┘
```

`VISUAL` marks what you've selected:

![editor visual](../img/components/editor-visual.svg)

<!-- svg: editor-visual -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│   1  use i3tui::prelude::*;                                          │
│   2                                                                  │
│   3  fn main() -> Result<()> {                                       │
│   4      let app = App::new("hello");                                │
│   5      app.run(|cx| {                                              │
│   6          Text::new("Hello, i3tui").into()                        │
│   7      })                                                          │
│   8  }                                                               │
│ VISUAL  src/main.rs +  rust                            4:30  y d Esc │
└──────────────────────────────────────────────────────────────────────┘
```

With `.vim(false)` there are no modes, so the bar has no mode chip:

![editor plain](../img/components/editor-plain.svg)

<!-- svg: editor-plain -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│   1  use i3tui::prelude::*;                                          │
│   2                                                                  │
│   3  fn main() -> Result<()> {                                       │
│   4      let app = App::new("hello");                                │
│   5      app.run(|cx| {                                              │
│   6          Text::new("Hello, i3tui").into()                        │
│   7      })                                                          │
│   8  }                                                               │
│ src/main.rs +  rust                                      4:9  Ctrl+s │
└──────────────────────────────────────────────────────────────────────┘
```

`:` turns the bar into a command line, with the commands that match listed above it:

![editor command](../img/components/editor-command.svg)

<!-- svg: editor-command -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│   1  use i3tui::prelude::*;                                          │
│   2                                                                  │
│   3  fn main() -> Result<()> {                                       │
│   4      let app = App::new("hello");                                │
│ w           run(|cx| {                                               │
│ wa          Text::new("Hello, i3tui").into()                         │
│ wq                                                                   │
│   8  }                                                               │
│ : w                                                        Tab ⏎ Esc │
└──────────────────────────────────────────────────────────────────────┘
```

## With other components

At `Lg`, beside a [File browser](file-browser.md) in the tiling module's panes, under the status bar from [Chrome](chrome.md). Picking a file in the browser opens it in the editor.

![editor with file browser lg](../img/components/editor-with-file-browser-lg.svg)

<!-- svg: editor-with-file-browser-lg -->
```text
 MENU  1 [2] 3                                                                                                                       12:04  
┌──────────────────────────────────────────┐┌──────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▮ ../                                    ││   1  use i3tui::prelude::*;                                                                  │
│ ▮ crates/                                ││   2                                                                                          │
│ ▮ docs/                                  ││   3  fn main() -> Result<()> {                                                               │
│ ▮ build.sh                               ││   4      let app = App::new("hello");                                                        │
│ ▮ main.rs                                ││   5      app.run(|cx| {                                                                      │
│ ▮ lib.rs                                 ││   6          Text::new("Hello, i3tui").into()                                                │
│ ▮ Cargo.toml                             ││   7      })                                                                                  │
│                                          ││   8  }                                                                                       │
│                                          ││ INSERT  src/main.rs +  rust                                                        4:33  Esc │
│ ~/projects/i3tui/src                 5/9 │└──────────────────────────────────────────────────────────────────────────────────────────────┘
└──────────────────────────────────────────┘                                                                                                
```

At `Sm`, with a [Toast](toast.md) that says the file was saved. It floats over the top right corner of the text.

![editor with toast sm](../img/components/editor-with-toast-sm.svg)

<!-- svg: editor-with-toast-sm -->
```text
 MENU  1 [2] 3                                       12:04  
┌──────────────────────────────────────────────────────────┐
│ 1 use i3tui::prelude::*;           ┌───────────────────┐ │
│ 2                                  │ saved src/main.rs │ │
│ 3 fn main() -> Result<()> {        └───────────────────┘ │
│ 4     let app = App::new("hello");                       │
│ 5     app.run(|cx| {                                     │
│ 6         Text::new("Hello, i3tui").into()               │
│ 7     })                                                 │
│ 8 }                                                      │
│ NORMAL  src/main.rs                                  4:9 │
└──────────────────────────────────────────────────────────┘
```

At `Xs`, under [Nav tabs](nav-tabs.md), one tab for each open file.

![editor with nav tabs xs](../img/components/editor-with-nav-tabs-xs.svg)

<!-- svg: editor-with-nav-tabs-xs -->
```text
 main.rs │ lib.rs │ tests.rs        
─────────┴────────┴─────────────────
┌──────────────────────────────────┐
│ use i3tui::prelude::*;           │
│                                  │
│ fn main() -> Result<()> {        │
│     let app = App::new("hi");▏   │
│     app.run(|cx| {               │
│         Text::new("Hi").into()   │
│     })                           │
│ }                                │
│ INSERT  main.rs +           4:30 │
└──────────────────────────────────┘
```

## Keys

With vim keys:

| keys | does |
|---|---|
| `h j k l`, `w b e`, `0 $`, `g g`, `G` | move |
| `i`, `a`, `o`, `O` | insert before, after, on a new line below, above |
| `v`, `V` | select, select lines |
| `d`, `y`, `p` | cut, copy, paste; `d d` and `y y` take the line |
| `u`, `Ctrl+r` | undo, redo |
| `/`, `n`, `N` | search, the next and last match |
| `:` | the command line |
| `Ctrl+s` | save, in any mode |
| `Esc` | back to `NORMAL` |

## Mouse

A click puts the cursor there. A drag selects. The wheel scrolls. A double click selects a word.

## Events

| event | carries | when |
|---|---|---|
| `TextChanged` | `path`, `version` | the text changed |
| `FileSaved` | `path` | it was saved |
| `ModeChanged` | `from`, `to` | vim mode changed |
| `CursorMoved` | `line`, `column` | the cursor moved |
| `ActionDenied` | `action`, `path`, `reason` | a save or change was refused, like for a read-only file |

## Accessibility

The mode is a word, not only a colour. The cursor is a block in its own colour. Syntax colours are never the only thing that marks an error: the line number of a line with a problem gets a mark too.

## Made from

New in i3tui. [Textarea](../forms/textarea.md) is the field you put in a form; Editor is the pane for a file, on the same text engine.
