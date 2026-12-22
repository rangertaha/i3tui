# History

What was typed, run, pasted or done, found again. A History keeps entries, newest first, and opens as a finder: results above a search line, a preview of the one you're on beside them, and tabs for each kind. `Enter` hands the entry back to where it came from.

## Example

![History drawn in the i3tui theme](../img/components/history.svg)

```text
 ~/projects/i3tui $ cargo                                                                           
  RESULTS                                                 PREVIEW                                   
                                                          cargo clippy --workspace -- -D warnings   
                                                                                                    
                                                          typed in pane 1, yesterday 17:02          
                                                          not run: Enter was never pressed          
                                                                                                    
  cargo test -p i3tui-kernel --t…         cmd       8 s   Enter    paste it in the terminal         
  cargo fmt && cargo test                 cmd     2 min   Ctrl+⏎   run it there                     
  cargo build --release             E:1   cmd     3 min   Delete   forget it                        
  cargo test --release perf_gate…         cmd       1 h                                             
  cargo clippy --workspace -- -D…        line yesterday                                             
                                                                                                    
  > cargo                                     5 / 214                                               
                                                                                                    
  ALL  COMMANDS  LINES  PASTES  SNIPPETS                                                            
                                                                                                    
```

```rust
# use i3tui::components::{History, HistoryPicked, Kind};
# use i3tui::kernel::{Cx, Element, Handled};
# struct Terminal;
# impl Terminal { fn send(&self, _: &str) {} }
# fn finder(cx: &mut Cx, terminal: Terminal) -> Element {
Element::from(
    History::of(&cx.use_persisted("input-history", Vec::new))
        .kinds([Kind::Command, Kind::Line, Kind::Paste, Kind::Snippet]),
)
.on::<HistoryPicked>(move |e| { terminal.send(&e.entry.text); Handled::Yes })
# }
```

Drawn by the code, with `cargo` typed and the cursor on an older entry:

![Drawn by the code](../img/shots/component-history.svg)

## Parts

Two Tron panels, and a bar of tabs under them.

:::{admonition} Not built yet
:class: planned
Opening on its own over a dimmed screen isn't built yet. Put it in a [Dialog](dialog.md) to float it over what's behind.
:::

- **Results**, newest at the bottom, next to where you type, as in a shell's `Ctrl+r` or fzf. Each entry shows its text, cut with `…` when long, then its kind and how long ago. A command that failed has its exit code as a badge, `E:1`. Matched letters are orange, and the one you're on glows.
- **The search line** under them: what you've typed and how many entries match out of how many there are, `5 / 214`.
- **The preview** on the right: the whole entry, where and when it came from, whether it ran and how it ended, and what the keys will do with it.
- **The tabs**: `ALL` and one per kind. A kind is whatever your app records: the terminal's are commands, lines, pastes and snippets; an app might keep pages visited, actions run, or searches.

## Where it comes from

A History is a component over a list of entries, so anything can have one. Your app adds entries with `history.push(Entry::new(Kind::Action, "Deleted 3 files"))`, and they're kept with the app's [persisted state](../kernel/persistence.md).

```rust
# use i3tui::components::{Entry, History, Kind};
# use i3tui::kernel::Cx;
# fn deleted(cx: &mut Cx) {
let store = cx.use_persisted("input-history", Vec::new);
History::of(&store).push(Entry::new(Kind::Action, "Deleted 3 files"));
# }
```

:::{admonition} Not built yet
:class: planned
These aren't built yet:

- The [Terminal](terminal.md#history) keeping the commands you run and what you type, with its `Ctrl+r` and `:history` opening this.
- The [Editor](editor.md), the [File browser](file-browser.md) and the `:` command line keeping what you searched for and ran, for their own `/` and `:` to step back through with `Up`.
:::

Matching is fuzzy, like every `/` in i3tui: letters in order, not together, best first, with recent and often-used entries ahead of old ones.

## What it never keeps

- A line that starts with a space, the way shells' `ignorespace` works.
- Entries your app marks private, `Entry::new(..).private()`.
- Anything older than `.keep_for(d)` or past `.limit(n)`, oldest first.

`Delete` forgets the entry you're on.

:::{admonition} Not built yet
:class: planned
Never keeping what's typed while a program has echo turned off, like a password at a `sudo` or `ssh` prompt, comes with the Terminal. `:history clear`, forgetting them all, or one kind, `:history clear pastes`, isn't built yet.
:::

## Variants

It takes no variant.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `History::of(store)` | a persisted `Vec<Entry>` |  | the entries |
| `.kinds(k)` | `impl IntoIterator<Item = Kind>` | the kinds found | the tabs, in order |
| `.limit(n)` | `usize` | `10_000` | entries kept, the oldest go first |
| `.keep_for(d)` | `Duration` | forever | entries older than this go |
| `.preview(b)` | `bool` | `true` | the preview panel |
| `.dedupe(b)` | `bool` | `true` | the same text once, at its newest |
| `.now_at(t)` | `i64` | the clock | the time ages are told from, in seconds since 1970 |
| `.on_close(f)` | `Fn()` | none | called on `Esc` |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

Below `Md` the preview goes and its first line shows under the results. Below `Sm` the tabs become the current kind's name with `‹ ›`, and the details after each entry shorten to its age.

## Keys

| keys | does |
|---|---|
| type | search |
| `Up`, `Down`, `Ctrl+p`, `Ctrl+n` | the entry before, after |
| `Tab`, `Shift+Tab` | the next, last kind; past either end, out of it |
| `Enter` | hand it back: paste it into the terminal, put it in the search or command line |
| `Ctrl+o` | run it, for commands |
| `Delete` | forget it |
| `Esc` | close, nothing changed |

<!-- actions: History -->
`History`'s actions, remapped in `[keys.history]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `older` | `Up`, `Ctrl-p` | the entry above, older |
| `newer` | `Down`, `Ctrl-n` | the entry below, newer |
| `pick` | `Enter` | hand the entry back |
| `run` | `Ctrl-o`, `Ctrl-Enter` | run the command |
| `forget` | `Delete` | forget the entry |
| `close` | `Esc` | close it |
<!-- /actions -->

## Mouse

A click picks an entry, a double click hands it back, and a click on a tab shows that kind.

## Events

| event | carries | when |
|---|---|---|
| `HistoryPicked` | `entry`, `how` (paste, run, insert) | `Enter`, `Ctrl+o` or a double click |
| `HistoryForgot` | `entry` or `kind` | `Delete` or `:history clear` |

Only built when something listens.

## Accessibility

Each entry's kind and how it ended are words, `cmd`, `line`, `E:1`, never only a colour. The preview says in words what `Enter` will do.

## Made from

imux's input-history finder.
