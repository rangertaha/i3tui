# Editor

A text file, open for editing in a pane. Line numbers, syntax colours, vim keys or plain ones, search, and files of any size.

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

```rust
Editor::open("src/main.rs")
    .on::<FileSaved>(|e| { toast(format!("saved {}", e.path.display())); Handled::No })
```

## Parts

A border, the body with line numbers, and one shaded bar. The bar shows the mode, the file's name with `+` when it has changes you haven't saved, its language, and where the cursor is as `line:column`. The line the cursor is on is shaded. The keys show at `Md` and wider.

It's the editor a [File browser](file-browser.md) opener hands a file to: `open rs view editor`.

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
| `Editor::open(path)` | `impl AsRef<Path>` |  | a file, read off the UI thread |
| `Editor::new(text)` | `impl Into<String>` |  | text that isn't a file yet |
| `.vim(b)` | `bool` | `true` | vim keys and modes, or plain keys |
| `.language(l)` | `&str` | from the extension | which syntax colours |
| `.line_numbers(n)` | `LineNumbers` | `Absolute` | `Absolute`, `Relative` or `Off` |
| `.wrap(b)` | `bool` | `false` | wrap long lines |
| `.tab_width(n)` | `u8` | `4` | spaces a tab takes |
| `.read_only(b)` | `bool` | `false` | can be read, searched and copied, not changed |

## Large files

The text is kept in pieces, so a change in a 2 GB log costs the same as in a small file. Only what's on screen, and a little around it, gets syntax colours, worked out off the UI thread. A language's rules load the first time a file of it opens, from a file compiled ahead of time, so an app with the Editor in it starts as fast as one without. A file still loading shows what it has so far.

## Responsive

Below `Md` the bar drops the keys and the language, and the line numbers take the fewest columns they can. Below `Sm` the line numbers go and the file's name is cut in the middle.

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
