# History

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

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

```rust,compile_fail
History::of(&cx.use_persisted("input-history", Vec::new))
    .kinds([Kind::Command, Kind::Line, Kind::Paste, Kind::Snippet])
    .on::<HistoryPicked>(move |e| { terminal.send(&e.entry.text); Handled::Yes })
```

## Parts

Two Tron panels over a dimmed screen, and a bar of tabs under them.

- **Results**, newest at the bottom, next to where you type, as in a shell's `Ctrl+r` or fzf. Each entry shows its text, cut with `…` when long, then its kind and how long ago. A command that failed has its exit code as a badge, `E:1`. Matched letters are orange, and the one you're on glows.
- **The search line** under them: what you've typed and how many entries match out of how many there are, `5 / 214`.
- **The preview** on the right: the whole entry, where and when it came from, whether it ran and how it ended, and what the keys will do with it.
- **The tabs**: `ALL` and one per kind. A kind is whatever your app records: the terminal's are commands, lines, pastes and snippets; an app might keep pages visited, actions run, or searches.

## Where it comes from

A History is a component over a list of entries, so anything can have one:

- The [Terminal](terminal.md#history) keeps the commands you run and what you type, and its `Ctrl+r` and `:history` open this.
- The [Editor](editor.md), the [File browser](file-browser.md) and the `:` command line keep what you searched for and ran, for their own `/` and `:` to step back through with `Up`.
- Your app adds entries with `history.push(Entry::new(Kind::Action, "Deleted 3 files"))`, and they're kept with the app's [persisted state](../kernel/persistence.md).

Matching is fuzzy, like every `/` in i3tui: letters in order, not together, best first, with recent and often-used entries ahead of old ones.

## What it never keeps

- Anything typed while a program had echo turned off, like a password at a `sudo` or `ssh` prompt.
- A line that starts with a space, the way shells' `ignorespace` works.
- Entries your app marks private, `Entry::new(..).private()`.
- Anything older than `.keep_for(d)` or past `.limit(n)`, oldest first.

`Delete` forgets the entry you're on, and `:history clear` forgets them all, or one kind, `:history clear pastes`.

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

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

Below `Md` the preview goes and its first line shows under the results. Below `Sm` the tabs become the current kind's name with `‹ ›`, and the details after each entry shorten to its age.

## Keys

| keys | does |
|---|---|
| type | search |
| `Up`, `Down`, `Ctrl+p`, `Ctrl+n` | the entry before, after |
| `Tab`, `Shift+Tab` | the next, last kind |
| `Enter` | hand it back: paste it into the terminal, put it in the search or command line |
| `Ctrl+o` | run it, for commands |
| `Delete` | forget it |
| `Esc` | close, nothing changed |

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
