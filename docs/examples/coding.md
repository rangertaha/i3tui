# Coding

A small IDE on the folder you start it in. A file tree, your editor, the file's git diff, a Markdown preview, a search across the files, a build log and your shell, all on one screen when there's room.

It's built. Run it from the repo:

```text
make example NAME=coding
```

That roots it at the repo. To work on another folder, build it once and run it from there:

```text
cargo build -p i3tui-app --example coding
cd ~/projects/orbit && ~/src/i3tui/target/debug/examples/coding
```

Drawn by the code, on a made-up project. `src/app.rs` is open in the built-in editor, its diff is on the right over the last builds, and the tests just passed in the shell:

![Coding: files, an editor on a Rust file, its diff, the build log and a shell](../img/shots/app-coding.svg)

## The panes

| pane | what it is |
|---|---|
| Files | a `Tree` of the folder. Changed files are yellow with git's letter after them, new ones green, and a folder with changes in it gets a dot. `Enter` opens a file |
| Search | an `Input` for the search line, and the hits in a `List`. `Enter` on a hit opens its file |
| Editor | an `Editor` on the file you opened: your `$VISUAL` or `$EDITOR` in a terminal, else the built-in one |
| Diff | a `Diff` of the file against the last commit, staged changes too |
| Preview | a `Markdown` reader, when the file is `.md` |
| Build | a `Log view` of the last builds, each line with its time and level |
| Terminal | a `Terminal` running your `$SHELL` in the folder |

The bar on top has the folder, the branch and how the last build went. When a build ends a toast says so, and the `Notifications` centre keeps it. `Alt+n` opens the centre.

## At each width

The panes sit in the 12-column grid, and the breakpoints move them.

- **lg and up**, 140 columns: the files and search on the left, the editor or the preview under a tab row in the middle, the diff over the build log on the right, and the terminal along the bottom.
- **md**, 100 columns: the files and search on the left. The editor, diff, preview and build log are four tabs beside them, and the terminal is along the bottom.
- **sm and xs**, under 100: one pane at a time, every pane a tab in a row along the top.

Every pane stays mounted as it narrows and widens. One that isn't shown is hidden, so your shell and your editor keep running. The terminal is squashed to no rows rather than hidden, so what your shell printed is still there when you come back.

## Keys

| key | what it does |
|---|---|
| `Alt+1` to `Alt+7` | go to the files, search, editor, diff, preview, build log or terminal |
| `Alt+m` | build: `cargo build` with a `Cargo.toml`, `make` with a `Makefile` |
| `Alt+r` | ask git again, for the diff and the tree's marks |
| `Alt+n` | open or close the notification centre |
| `Enter` | in the tree, open the file; in the search line, search |
| `q` | quit, from the tree or anywhere that doesn't take the key |

The editor and the terminal take every other key, `q` and `Ctrl+c` too, so `Alt+1` is how you get back to the tree. Each pane's own keys are on its page.

## Git and files

Git runs as a program with its arguments, never through a shell, always in the folder, and only on paths inside it. A path that leads out of the folder by a link is refused. A repo's config can name programs for git to run, so the app turns off the ones a read could start, and the diff runs with `--no-ext-diff` and `--no-textconv`.

- The diff is `git diff HEAD -- <file>`. Before the first commit it's `git diff -- <file>`.
- The search is `git grep`, plain text and any case, untracked files included. Outside a repo it searches the folder with `--no-index`. It keeps the first 500 hits.
- The tree's marks come from `git status`.

What git prints is read up to a cap. The tree reads a folder through the same bounded listing the file browser uses, and the preview reads a file through the file viewer's bounded read, the first 64 KiB. Hidden files and `target` are left out of the tree.

Git, the search and the build all run on threads of their own and post what they found back to the app, so a big repo never holds up a key.

## Good to know

- Opening another file starts a new editor. Save before you do.
- The build runs one at a time. Its output goes to the log a line at a time as it comes.
- With `$EDITOR` unset it's the built-in editor, `Ctrl+s` saves. A save asks git again, so the diff keeps up.

## The code

`crates/i3tui-app/examples/coding/`:

| file | what's in it |
|---|---|
| `main.rs` | the app on `App::builder`, with `Overlays` and the notification centre |
| `ide.rs` | the root component: what's open, what's shown, the keys, the threads |
| `layout.rs` | where each pane goes at each width, the bar and the keys line |
| `files.rs` | the tree's nodes and git's marks |
| `git.rs` | the diff, the search and the status |
| `build.rs` | the build, run off the UI thread |

The picture is drawn by `crates/i3tui-app/examples/docshots/coding.rs`, with the same `layout.rs` and fixed content in it.
