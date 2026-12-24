# Diff

What changed between two texts, line by line and word by word. Unified or side by side, with line numbers, hunks you can fold and a key to jump from change to change. It reads two strings, two files or the output of `git diff`.

## Example

![Diff drawn in the i3tui theme](../img/components/diff.svg)

```text
┌─ diff  src/render.rs ────────────────────────────────────────────────┐
│ ▾ @@ -41,8 +41,9 @@ fn draw                                    +3 -2 │
│   41   41   fn draw(&self, frame: &mut Frame) {                      │
│   42   42       let area = frame.area();                             │
│▌  43      -     let width = area.width - 2;                          │
│        43 +     let width = area.width.saturating_sub(2);            │
│   44   44       let rows = self.rows(width);                         │
│   45   45       for row in rows {                                    │
│   46      -         frame.render(row, area);                         │
│        46 +         frame.render_ref(&row, area);                    │
│   47   47       }                                                    │
│        48 +     frame.flush();                                       │
│   48   49   }                                                        │
│ ▸ @@ -88,6 +89,6 @@ fn layout                         6 lines  +2 -2 │
│ UNIFIED   hunk 1/2  +5 -4                          ]c [c hjkl z s ⏎  │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::{Diff, HunkSelected};
# use i3tui::kernel::{Cx, Element, Handled};
# fn review(cx: &mut Cx) -> Element {
# let open = cx.use_state(|| 0usize);
Element::from(
    Diff::files("src/render.rs.orig", "src/render.rs")
        .title("src/render.rs"),
)
.on::<HunkSelected>(move |h| { open.set(h.new_start); Handled::No })
# }
```

Drawn by the code, focused, after `]c`:

![Drawn by the code](../img/shots/component-diff.svg)

## Parts

- **Hunks**: a run of changed lines with a few unchanged ones around it. Each starts with a shaded row, `▾ @@ -41,8 +41,9 @@ fn draw`, with the name of the function it's in and the count at the right, `+3 -2`.
- **Line numbers**: the old file's, then the new file's, in muted text. A removed line has no new number and an added one has no old number.
- **Signs**: `-` for a removed line, `+` for an added one, a space for an unchanged one. The sign is the first column of the text, so the diff reads the same with no colour.
- **Removed and added lines**: removed in `danger`, added in `ok`.
- **Changed words**: inside a changed line, the words that differ from its other half are a block of colour, dark text on `danger` or `ok`. The rest of the line stays plain. A line that was only added or removed has no marks, the whole line is the change.
- **A fold** for what's unchanged: `··· 38 unchanged lines`, muted. A folded hunk is one shaded row with its count and its `+n -n`.
- **The cursor** is a glowing row, like any list.
- **The bar** at the bottom, shaded: the layout as a cyan chip, `UNIFIED` or `SPLIT`, which hunk you're on, the totals, and at the right the keys, from `Md` up.
- **A file strip** at the left, when the diff has more than one file and there's room: a letter for what happened to each file (`M` changed, `A` added, `D` deleted, `R` renamed), its name and its `+n -n`.
- **No border**: with `.border(Border::None)` it draws no lines, and focus shows by the glowing line you're on. See [Borders on or off](../customize/look.md#borders-on-or-off).

:::{admonition} Not built yet
:class: planned
With no border, the diff's name going to its parent's top line or its bar, and the thin `▏` bar for focus, aren't built yet.
:::

## Where it comes from

```rust
# use i3tui::components::Diff;
# fn sources(old: &str, new: &str, patch_text: &str) -> [Diff; 3] {
# [
Diff::strings(old, new),                         // two strings
Diff::files("a/config.toml", "b/config.toml"),   // two files
Diff::unified(patch_text),                       // a diff you already have
# ]
# }
```

- **Strings** are compared line by line, or word by word when each has one line, like a commit subject.
- **Files** are read when the diff is built, off the UI thread, at most 16 MiB of each, through the same bounded reader a [File browser](file-browser.md)'s preview uses. A pipe, a socket or a device is never opened.
- **A unified diff** you have already, from a file, a pipe, `git diff` or a review tool, is read as it is. A binary file is one row, `binary files differ`. A rename is one file with the letter `R` and both names.

:::{admonition} Not built yet
:class: planned
`Diff::git(args)`, running `git` with your arguments and reading its output as it comes, and `.watch(true)`, reading files again when either changes, aren't built yet.

```rust,compile_fail
Diff::git(["diff", "main..feature"])             // runs git and reads what it prints
```
:::

![diff strings](../img/components/diff-strings.svg)

<!-- svg: diff-strings -->
```text
┌─ diff  subject ──────────────────────────────────────────────────────┐
│ -   Fix off by one in the tab strip when you close the last tab      │
│ +   Fix off by one in the tab bar when you close the first tab       │
│                                                                      │
│ -   Reviewed-by: Alex                                                │
│ +   Reviewed-by: Alex, Sam                                           │
│                                                                      │
│ WORDS   2 lines changed  +2 -2                                       │
└──────────────────────────────────────────────────────────────────────┘
```

Two strings of one line each are shown as words: the two lines, one over the other, with the words that differ marked.

![diff git](../img/components/diff-git.svg)

<!-- svg: diff-git -->
```text
┌─ diff  git diff main..feature ───────────────────────────────────────────────────────────────────┐
│▌M src/render.rs      +5 -4 │ ▾ @@ -41,8 +41,9 @@ fn draw                                   +3 -2 │
│ M src/layout.rs     +12 -3 │   41   41   fn draw(&self, frame: &mut Frame) {                     │
│ A src/minimap.rs       +64 │   42   42       let area = frame.area();                            │
│ D src/old_draw.rs      -31 │   43      -     let width = area.width - 2;                         │
│                            │        43 +     let width = area.width.saturating_sub(2);           │
│ 4 files  +81 -38           │   44   44       let rows = self.rows(width);                        │
│                            │   45   45       for row in rows {                                   │
│                            │   46      -         frame.render(row, area);                        │
│                            │        46 +         frame.render_ref(&row, area);                   │
│                            │   47   47       }                                                   │
│                            │        48 +     frame.flush();                                      │
│                            │   48   49   }                                                       │
│                            │ ▸ @@ -88,6 +89,6 @@ fn layout                        6 lines  +2 -2 │
│                            │                                                                     │
│ UNIFIED   render.rs  hunk 1/2  files 1/4                                   ]c [c ]f [f hjkl z ⏎  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

A git diff with several files: the file strip at the left, the file you're on at the right. `]f` and `[f` move between files, and so do `j` and `k` in the strip.

## Reading a diff

### Words

A changed line is compared with the line it became. Both are cut into words, runs of letters and digits, and each punctuation mark, and the words that aren't in the other line are marked. Whitespace changes at the start of a line show as a mark on the indent. `i` ignores whitespace, so a line that only moved over isn't a change.

Marks are only worked out for the lines on screen, and for lines under 2,000 characters. A longer line is shown as removed and added, without marks.

### Folding

Unchanged runs longer than twice the context are folded, three lines of context are kept by `.context_lines(n)`. A hunk folds on its own as well.

:::{admonition} Not built yet
:class: planned
A file's own row, folding every hunk under it as below, isn't built yet. A diff of several files shows one at a time, with the file strip.
:::

![diff folded](../img/components/diff-folded.svg)

<!-- svg: diff-folded -->
```text
┌─ diff  3 files ──────────────────────────────────────────────────────┐
│▌▾ src/render.rs                                                      │
│     ▸ @@ -41,8 +41,9 @@ fn draw                       8 lines  +3 -2 │
│     ▸ @@ -88,6 +89,6 @@ fn layout                     6 lines  +2 -2 │
│ ▾ src/layout.rs                                                      │
│     ▸ @@ -12,9 +12,14 @@ fn split                     9 lines  +8 -3 │
│ ▸ src/minimap.rs                                     new file  +64   │
│                                                                      │
│                                                                      │
│ UNIFIED   all folded  3 files  +96 -8                zo zc za zR zM  │
└──────────────────────────────────────────────────────────────────────┘
```

`za` folds or opens the hunk you're on, `zc` and `zo` close and open it, `zM` folds every hunk and `zR` opens them all. A fold row shows its count, so you know what you aren't reading. Opening a fold keeps your place.

### Moving by change

`]c` goes to the next change and `[c` to the last, the way Vim's diff mode does. A change is a run of removed or added lines, so it stops once per change and not once per line. At the end of a file it carries on into the next file of a git diff. `]f` and `[f` skip to the next file.

### Large diffs

A diff of a hundred thousand lines opens at once and scrolls at the same speed as a small one.

- The comparison runs on a thread of its own, and the bar says `comparing` until it's done.
- Only the rows on screen are drawn, and the word marks are found only for them, once each.
- A folded hunk costs one row however long it is, and a file's rows are counted once, so the scrollbar and `G` are exact.
- Unchanged runs between hunks are counts, never copies.

:::{admonition} Not built yet
:class: planned
The first hunks showing before the comparison is done, with a percentage in the bar, `comparing 62%`, and a hunk's lines held as ranges of the two texts, built only when drawn, aren't built yet.
:::

## Live

:::{admonition} Not built yet
:class: planned
Nothing in this section is built yet.
:::

A diff can follow its source. With `.watch(true)` it compares again when a file changes, and keeps your place by hunk. A diff read from `git` or a pipe grows as its text arrives: files and hunks appear as they're read, and the last one fills in.

![diff stream](../img/components/diff-stream.svg)

<!-- svg: diff-stream -->
```text
┌─ feed  ← git diff --no-color -p ─────────────────────────────────────┐
│ diff --git a/src/render.rs b/src/render.rs                           │
│ @@ -41,8 +41,9 @@ fn draw                                            │
│ -    let width = area.width - 2;                                     │
│ +    let width = area.width.saturating_sub(2);                       │
└──────────────────────────────────────────────────────────────────────┘
┌─ diff  src/render.rs  live ──────────────────────────────────────────┐
│ ▾ @@ -41,8 +41,9 @@ fn draw                                    +1 -1 │
│   41   41   fn draw(&self, frame: &mut Frame) {                      │
│   42   42       let area = frame.area();                             │
│   43      -     let width = area.width - 2;                          │
│        43 +     let width = area.width.saturating_sub(2);            │
│ UNIFIED   receiving  hunk 1  +1 -1                                   │
└──────────────────────────────────────────────────────────────────────┘
┌─ events  → review.py ────────────────────────────────────────────────┐
│ {"event":"hunk","file":"src/render.rs","add":3,"del":2}              │
│ {"event":"pick","file":"src/render.rs","line":43,"side":"new"}       │
│ {"event":"fold","hunk":2,"state":"closed"}                           │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

What you do streams out as JSON lines to whatever is on the other side, a review script for one, and a script can read the diff's events from outside the app.

```rust,compile_fail
Diff::unified_stream(child.stdout.take().unwrap())    // a process, a socket, stdin
    .events_to(review_stdin)                          // what you do, as JSON lines
    .expose("review")                                 // for programs outside the app
```

```console
$ git diff --no-color -p | i3tui stream --send review feed &
$ i3tui stream review events | ./review.py
```

## Variants

- **Unified**: removed and added lines one under the other, with both line numbers. The default below `Md`.
- **Split**: the old text on the left and the new on the right, with a line between them, in step. A removed line faces its replacement, and a line with no partner leaves the other side blank. Both sides scroll together. The default from `Md`.
- **Words**: for two short texts, the lines one over the other with every difference marked. The default for one-line strings.
- **With files**: the file strip at the left, for a diff of more than one file. Shown from `Lg`, and `f` opens it below that.

`.layout(Layout::Unified)` or `Layout::Split` fixes it, and `s` switches while you read. Auto picks by the width: split needs 48 columns for each side.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Diff::strings(a, b)` | `impl Into<String>` ×2 |  | compare two strings |
| `Diff::files(a, b)` | `impl AsRef<Path>` ×2 |  | compare two files |
| `Diff::unified(text)` | `impl Into<String>` |  | a unified diff you already have |
| `.layout(l)` | `Layout` | `Auto` | `Auto`, `Unified`, `Split` or `Words` |
| `.words(b)` | `bool` | `true` | mark the changed words |
| `.context_lines(n)` | `usize` | `3` | unchanged lines kept around a change |
| `.ignore_space(b)` | `bool` | `false` | ignore whitespace changes |
| `.numbers(b)` | `bool` | `true` | line numbers |
| `.title(s)` | `impl Into<String>` | the file's name | the name in the top line |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |
| `.on_copy(f)` | `Fn(String)` | none | the hunk `y` copied, as a patch |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
These options aren't built yet:

| builder method | type | default | does |
|---|---|---|---|
| `Diff::git(args)` | `impl IntoIterator<Item = &str>` |  | run git and read its diff |
| `Diff::unified_stream(r)` | `impl AsyncRead` |  | a unified diff read as it arrives |
| `.wrap(b)` | `bool` | `false` | wrap long lines instead of cutting them with `…` |
| `.watch(b)` | `bool` | `false` | compare again when a file changes |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel hunks go out and come in on |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the hunk on pick, on every select, or never |
| `.context(f)` | `Fn(&Hunk) -> Context` | `i3tui.diffHunk` | the context a hunk goes out as |
| `.events_to(w)` | `impl AsyncWrite` | none | what you do, as JSON lines |
| `.expose(name)` | `&str` | none | lets programs outside the app read its events through the control socket |
| `.draggable(b)` | `bool` | `false` | can be moved with the mouse or `$mod+Shift+hjkl` |
:::

## Responsive

Below `Md` it's unified, from `Md` it's split, and the bar and the line numbers shorten as the room goes.

`Xs`, 36 columns: unified with one number, the old one for a removed line and the new one for the rest. Long lines are cut with `…`, `h` and `l` scroll them. The bar says the layout, the hunk and the totals, no keys.

![diff xs](../img/components/diff-xs.svg)

<!-- svg: diff-xs -->
```text
┌─ diff  render.rs ────────────────┐
│ ▾ @@ -41,8 +41,9 @@              │
│  41   fn draw(&self, frame: &mut…│
│  42       let area = frame.area(…│
│▌ 43 -     let width = area.width…│
│  43 +     let width = area.width…│
│  44       let rows = self.rows(w…│
│  45       for row in rows {      │
│  46 -         frame.render(row, …│
│  46 +         frame.render_ref(&…│
│  47       }                      │
│  48 +     frame.flush();         │
│  49   }                          │
│ ▸ @@ -88,6 +89,6 @@              │
│ UNIFIED   1/2  +5 -4             │
└──────────────────────────────────┘
```

`Sm`, 60 columns: unified with both numbers. The bar is the same, with no keys.

![diff sm](../img/components/diff-sm.svg)

<!-- svg: diff-sm -->
```text
┌─ diff  src/render.rs ────────────────────────────────────┐
│ ▾ @@ -41,8 +41,9 @@ fn draw                        +3 -2 │
│   41   41   fn draw(&self, frame: &mut Frame) {          │
│   42   42       let area = frame.area();                 │
│▌  43      -     let width = area.width - 2;              │
│        43 +     let width = area.width.saturating_sub(2);│
│   44   44       let rows = self.rows(width);             │
│   45   45       for row in rows {                        │
│   46      -         frame.render(row, area);             │
│        46 +         frame.render_ref(&row, area);        │
│   47   47       }                                        │
│        48 +     frame.flush();                           │
│   48   49   }                                            │
│ ▸ @@ -88,6 +89,6 @@ fn layout                      +2 -2 │
│ UNIFIED   1/2  +5 -4                                     │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: split, 48 columns for each side. A line that doesn't fit is cut with `…`, and both sides scroll with `h` and `l`. The bar shows its keys.

![diff md](../img/components/diff-md.svg)

<!-- svg: diff-md -->
```text
┌─ diff  src/render.rs ────────────────────────────────────────────────────────────────────────────┐
│ ▾ @@ -41,8 +41,9 @@ fn draw                                                                +3 -2 │
│   41   fn draw(&self, frame: &mut Frame) {     │   41   fn draw(&self, frame: &mut Frame) {      │
│   42       let area = frame.area();            │   42       let area = frame.area();             │
│▌  43 -     let width = area.width - 2;         │   43 +     let width = area.width.saturating_su…│
│   44       let rows = self.rows(width);        │   44       let rows = self.rows(width);         │
│   45       for row in rows {                   │   45       for row in rows {                    │
│   46 -         frame.render(row, area);        │   46 +         frame.render_ref(&row, area);    │
│   47       }                                   │   47       }                                    │
│                                                │   48 +     frame.flush();                       │
│   48   }                                       │   49   }                                        │
│ ▸ @@ -88,6 +89,6 @@ fn layout                                                     6 lines  +2 -2 │
│                                                                                                  │
│ SPLIT   hunk 1/2  +5 -4                                                      ]c [c hjkl z s i ⏎  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the file strip at the left of a git diff, and room for both sides of the longest lines. Open hunks and the unchanged runs between them show together.

![diff lg](../img/components/diff-lg.svg)

<!-- svg: diff-lg -->
```text
┌─ diff  5 files ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│▌M src/render.rs      +5 -4  │ ▾ @@ -41,8 +41,9 @@ fn draw                                                                          +3 -2 │
│ M src/layout.rs     +12 -3  │   41   fn draw(&self, frame: &mut Frame) {           │   41   fn draw(&self, frame: &mut Frame) {          │
│ A src/minimap.rs       +64  │   42       let area = frame.area();                  │   42       let area = frame.area();                 │
│ D src/old_draw.rs      -31  │   43 -     let width = area.width - 2;               │   43 +     let width = area.width.saturating_sub(2);│
│ R docs/notes.md      +2 -1  │   44       let rows = self.rows(width);              │   44       let rows = self.rows(width);             │
│                             │   45       for row in rows {                         │   45       for row in rows {                        │
│                             │   46 -         frame.render(row, area);              │   46 +         frame.render_ref(&row, area);        │
│                             │   47       }                                         │   47       }                                        │
│                             │                                                      │   48 +     frame.flush();                           │
│                             │   48   }                                             │   49   }                                            │
│                             │ ··· 38 unchanged lines                                                                                     │
│                             │ ▾ @@ -88,6 +89,6 @@ fn layout                                                                        +2 -2 │
│                             │   88   fn layout(&self, area: Rect) -> Vec<Rect> {   │   89   fn layout(&self, area: Rect) -> Vec<Rect> {  │
│                             │   89       let gap = self.gap;                       │   90       let gap = self.gap;                      │
│                             │   90 -     let n = self.items.len() as u16;          │   91 +     let n = self.items.len().max(1) as u16;  │
│                             │   91       let each = area.width / n;                │   92       let each = area.width / n;               │
│                             │   92 -     (0..n).map(|i| cell(area, i, each - gap))…│   93 +     (0..n).map(|i| cell(area, i, each.satura…│
│                             │   93   }                                             │   94   }                                            │
│                             │                                                                                                            │
│ SPLIT   render.rs  hunk 1/2  +5 -4  file 1/5                                                                     ]c [c ]f [f hjkl z s ⏎  │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

`Xs` wide and tall: still unified. More of the file shows, hunk after hunk, with a fold row between them. The bar stays at the bottom.

![diff tall xs](../img/components/diff-tall-xs.svg)

<!-- svg: diff-tall-xs -->
```text
┌─ diff  render.rs ────────────────┐
│ ▾ @@ -41,8 +41,9 @@              │
│  41   fn draw(&self, frame: &mut…│
│  42       let area = frame.area(…│
│▌ 43 -     let width = area.width…│
│  43 +     let width = area.width…│
│  44       let rows = self.rows(w…│
│  45       for row in rows {      │
│  46 -         frame.render(row, …│
│  46 +         frame.render_ref(&…│
│  47       }                      │
│  48 +     frame.flush();         │
│  49   }                          │
│ ··· 38 unchanged lines           │
│ ▾ @@ -88,6 +89,6 @@              │
│  89   fn layout(&self, area: Rec…│
│  90       let gap = self.gap;    │
│  90 -     let n = self.items.len…│
│  91 +     let n = self.items.len…│
│  92       let each = area.width …│
│  92 -     (0..n).map(|i| cell(ar…│
│  93 +     (0..n).map(|i| cell(ar…│
│  94   }                          │
│                                  │
│ UNIFIED   1/2  +5 -4             │
└──────────────────────────────────┘
```

## With other components

`Sm`: Nav tabs above the diff pick the layout or the file list, with a Badge for how many files changed.

![diff with nav tabs sm](../img/components/diff-with-nav-tabs-sm.svg)

<!-- svg: diff-with-nav-tabs-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ Unified   Split   Files   F:3                            │
│┌─ render.rs ────────────────────────────────────────────┐│
││ ▾ @@ -41,8 +41,9 @@                             +3 -2  ││
││   41   41   fn draw(&self, frame: &mut Frame) {        ││
││   42   42       let area = frame.area();               ││
││   43      -     let width = area.width - 2;            ││
││        43 +     let width = area.width.saturating_sub… ││
││   44   44       let rows = self.rows(width);           ││
││   45   45       for row in rows {                      ││
││   46      -         frame.render(row, area);           ││
││        46 +         frame.render_ref(&row, area);      ││
││   47   47       }                                      ││
││        48 +     frame.flush();                         ││
││   48   49   }                                          ││
││ UNIFIED   1/2  +5 -4                                   ││
│└────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────┘
```

`Md`: a Tree of the changed files beside the diff, under a Navbar. Moving in the Tree changes the file shown, and `⏎` moves focus to the diff. The tree is narrow, so the diff stays unified.

![diff with tree md](../img/components/diff-with-tree-md.svg)

<!-- svg: diff-with-tree-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ review   Changes   Commits   Checks                                                     ? help   │
│┌─ changes ────────────────────┐ ┌─ render.rs ───────────────────────────────────────────────────┐│
││ ▾ src                        │ │ ▾ @@ -41,8 +41,9 @@ fn draw                             +3 -2 ││
││ │ ▾ ui                       │ │   41   41   fn draw(&self, frame: &mut Frame) {               ││
││▌│ │   render.rs            M │ │   42   42       let area = frame.area();                      ││
││ │ │   layout.rs            M │ │▌  43      -     let width = area.width - 2;                   ││
││ │ │   minimap.rs           A │ │        43 +     let width = area.width.saturating_sub(2);     ││
││ │ ▸ core                     │ │   44   44       let rows = self.rows(width);                  ││
││ ▾ docs                       │ │   45   45       for row in rows {                             ││
││ │   notes.md               R │ │   46      -         frame.render(row, area);                  ││
││ ▸ tests                      │ │        46 +         frame.render_ref(&row, area);             ││
││                              │ │   47   47       }                                             ││
││                              │ │        48 +     frame.flush();                                ││
││                              │ │   48   49   }                                                 ││
││ 4 of 9  +83 -38              │ │ UNIFIED   hunk 1/2  +5 -4                     ]c [c hjkl z ⏎  ││
│└──────────────────────────────┘ └───────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`: a Table of commits over a split diff. Moving along the table shows that commit's change to the file.

![diff with table lg](../img/components/diff-with-table-lg.svg)

<!-- svg: diff-with-table-lg -->
```text
┌─ commits  main..feature ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ COMMIT   AUTHOR       WHEN         SUBJECT                                                       FILES      +      -                     │
│▌a41c9e2  rangertaha   2 h          Don't underflow the draw width                                    2    +17     -7                     │
│ 7be03d1  sam          yesterday    Split the layout in even cells                                    3    +41    -12                     │
│ 0c9f6a8  rangertaha   3 days       Add the minimap                                                   4   +120    -18                     │
│ e3d2b05  alex         last week    Rename old_draw to render                                         1     +2     -2                     │
│ Commits  live  1/4                                                                                                      hjkl / : ⏎ d     │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
┌─ diff  a41c9e2  src/render.rs ───────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▾ @@ -41,8 +41,9 @@ fn draw                                                                                                        +3 -2 │
│   41   fn draw(&self, frame: &mut Frame) {                          │   41   fn draw(&self, frame: &mut Frame) {                         │
│   42       let area = frame.area();                                 │   42       let area = frame.area();                                │
│   43 -     let width = area.width - 2;                              │   43 +     let width = area.width.saturating_sub(2);               │
│   44       let rows = self.rows(width);                             │   44       let rows = self.rows(width);                            │
│   45       for row in rows {                                        │   45       for row in rows {                                       │
│   46 -         frame.render(row, area);                             │   46 +         frame.render_ref(&row, area);                       │
│   47       }                                                        │   47       }                                                       │
│                                                                     │   48 +     frame.flush();                                          │
│   48   }                                                            │   49   }                                                           │
│ ▸ @@ -88,6 +89,6 @@ fn layout                                                                                             6 lines  +2 -2 │
│                                                                                                                                          │
│ SPLIT   hunk 1/2  +5 -4  commit 1/4                                                                                    ]c [c hjkl z s ⏎  │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `j`, `k`, arrows | the next and last line |
| `h`, `l` | scroll sideways, both sides together in a split |
| `]c`, `[c` | the next and last change |
| `]f`, `[f` | the next and last file |
| `g g`, `G`, `Ctrl+d`, `Ctrl+u`, `Ctrl+f`, `Ctrl+b` | the first line, the last, half a page down, up, a page down, up |
| `za`, `zo`, `zc` | toggle, open, close the hunk you're on |
| `zR`, `zM` | open every hunk, fold every hunk |
| `s` | switch between unified and split |
| `i` | ignore whitespace, or not |
| `f` | the file strip, or back to the text |
| `Enter` | pick the line |
| `y` | copy the hunk as a patch, to `.on_copy(f)` |
| `/`, `n`, `N` | search the text, the next and last match |
| `z z`, `z t`, `z b` | scroll the cursor's row to the middle, the top, the bottom |

:::{admonition} Not built yet
:class: planned
These keys aren't built yet:

| keys | does |
|---|---|
| `:` | the command line, with `unified`, `split`, `fold`, `unfold`, `next` and `export` first |
| `$mod+Shift+hjkl` | move the diff, when it's draggable |
:::

<!-- actions: Diff -->
`Diff`'s actions, remapped in `[keys.diff]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `down` | `j`, `Down` | the row below |
| `up` | `k`, `Up` | the row above |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the first row |
| `last` | `G`, `End` | the last row |
| `centre` | `z z` | scroll the row to the middle |
| `to-top` | `z t` | scroll the row to the top |
| `to-bottom` | `z b` | scroll the row to the bottom |
| `left` | `h`, `Left` | scroll left |
| `right` | `l`, `Right` | scroll right |
| `forward` | `]`, `] c`, `] f` | then c the next change, f the next file |
| `back` | `[`, `[ c`, `[ f` | then c the change before, f the file before |
| `fold` | `z`, `z a`, `z o`, `z c`, `z R`, `z M` | then a toggle, o open, c fold the hunk, R open all, M fold all |
| `layout` | `s` | split or unified |
| `whitespace` | `i` | ignore whitespace or not |
| `files` | `f` | show or hide the file strip |
| `copy` | `y` | copy the hunk |
| `pick` | `Enter` | pick the line |
| `search` | `/` | search |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
| `clear` | `Esc` | clear the search |
<!-- /actions -->

## Mouse

A click puts the cursor on a line, a double click picks it. Click a hunk's shaded row to fold or open it. The wheel scrolls, `Shift` with the wheel goes sideways, and a split's two sides move together.

:::{admonition} Not built yet
:class: planned
Opening a fold row of unchanged lines, clicking a file in the strip to go to it, dragging the scrollbar's thumb, and marks on its track where the changes are, aren't built yet.
:::

## Events

| event | carries | when |
|---|---|---|
| `HunkSelected` | `file`, `index`, `old_start`, `new_start` | the cursor moved into another hunk; the latest one a frame |
| `LinePicked` | `file`, `side`, `line`, `text` | `Enter` or a double click |
| `FoldChanged` | `file`, `index`, `folded` | a hunk was folded or opened |
| `LayoutChanged` | `layout` | unified and split switched |

Only built when something listens, like every component's events.

:::{admonition} Not built yet
:class: planned
`FileSelected`, the cursor moving into another file of a diff, and a hunk's `context` in `HunkSelected`, aren't built yet.
:::

### Context

:::{admonition} Not built yet
:class: planned
Nothing in this section is built yet.
:::

Moving into a hunk, or picking a line, can send it out as an FDC3 context on the diff's channel, so a Tree, a Log view or another app on the same channel can follow what you're reading ([FDC3](../fdc3/index.md)). A hunk goes out as its own type, with the file and the line ranges on both sides:

```json
{"type": "i3tui.diffHunk", "id": {"path": "src/render.rs"}, "name": "fn draw", "range": {"old": [41, 48], "new": [41, 49]}}
```

It goes out when you pick, and as the cursor moves too if you say `.broadcast(Broadcast::OnSelect)`, at most once a frame. `.context(|hunk| ...)` builds your own. It works the other way as well: an `i3tui.diffHunk` arriving on the channel opens that file and moves the cursor to the hunk, so a diff follows a list of changed files, a build log or a review.

## Accessibility

Every changed line says so with its sign, `-` or `+`, so it reads without colour, and the changed words are a block of colour on top of that, not instead of it. In `i3tui-cb` removed is vermillion and added is sky blue. The bar says the hunk you're on and the totals in words and numbers.

:::{admonition} Not built yet
:class: planned
A screen reader getting a line as `removed, line 43: let width = area.width - 2;` and a fold as `38 unchanged lines folded` isn't built yet.
:::

## Made from

New in i3tui. The comparing, Myers' diff with hunks and word marks, and reading unified diffs back are `i3tui_content::diff`.
