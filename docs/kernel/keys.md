# Keys across the tree

One set of keys works at every level of the component tree. Neovim's keys work inside a component: modes, motions, and *count verb* actions. i3's keys work between components: focus, move, resize, and up and down the tree. `$mod` is Alt, as in the [tiling module](../customize/keys.md#the-alt-keys).

```text
App            workspaces   (the app's tabs)         Alt-1…9, gt gT
 └ Window      containers   (list, drawer, footer)   Alt-h/j/k/l, Ctrl-w, Alt-a
    └ Component  buffer     (table, tabs, form)       [ ]  z  g
       └ Item    line/word  (row, cell, field, tab)   h j k l, w b, gg G
```

`h j k l` and the arrows are both: they move inside a component, and at its edge they go on to what's next to it.

The kernel has a key only when nothing else took it: not the focused component, nor any container on its way up, nor an `on_key_unhandled`, nor a module's keymap ([Where a key goes](events-and-focus.md#where-a-key-goes)). So a table's own `h`, a field's typing and the tiling module's Alt keys always come first. An app gets the rest with no code.

`Kernel::set_tree_keys(false)` turns all the kernel's keys off, for a host with its own use for what no component took. In a tiling pane it's `ComponentPane::tree_keys(false)`.

## Modes

`Kernel::key_mode(view)` says what keys mean now, as one of `KeyMode`'s five:

| mode | badge | comes from |
|---|---|---|
| `Normal` | `N` | the default: keys move and act |
| `Visual` | `V` | a container on the focus's way with `.key_mode(KeyMode::Visual)`, a table choosing rows say |
| `Input` | `I` | a container on the focus's way with `.typing(true)` or `.key_mode(KeyMode::Input)` |
| `Command` | `C` | `.key_mode(KeyMode::Command)`, for a command line |
| `Resize` | `R` | `Alt-r`, until `Esc` or `Enter` |

The outermost container on the focus's way that sets a mode wins, so a command line made of a text field is `Command`, not `Input`. When none does, the view's mode name decides ([`Kernel::set_mode`](views.md)): `visual`, `insert` or `input`, `command`. Resize mode is the view's mode `resize`.

A component shows the mode with `cx.use_key_mode()`. It renders again each time the mode changes:

```rust
fn badge(cx: &mut Cx, (): &()) -> Element {
    Text::new(format!(" {} ", cx.use_key_mode().badge())).into()
}
```

A component that chooses says so while it does, and the badge follows:

```rust
Element::from(rows).key_mode(choosing.then_some(KeyMode::Visual))
```

## Between containers

| keys | does |
|---|---|
| `h` `j` `k` `l`, or an arrow, at a component's edge | the focus that way through the tree |
| `Alt-h` `Alt-j` `Alt-k` `Alt-l`, or Alt and an arrow | the same from anywhere in the component |
| `Ctrl-w h` `Ctrl-w j` `Ctrl-w k` `Ctrl-w l` | the same, Neovim's way |
| `Ctrl-w w`, `Ctrl-w W` | the next stop, the one before, as Tab and Shift-Tab |
| `Ctrl-w p` | back to the last place |
| `Alt-a` | up to the container round the focus that takes it |
| `Alt-Shift-a` | back down: where the focus was inside, else the first thing in it |
| `Alt-r` | resize mode |

A move that way walks the tree, as i3's does:

1. **Up**, from the focus to the first container round it with something that way, level with it.
2. **Down** into that. Of things side by side along the move the nearest is entered. Of things across it, the one the focus was last in, or on the first visit the one level with where it came from.

With nothing further out that way it stays. What's behind an open modal is never gone to: in a modal it works inside the modal.

So on a row of [tabs](../components/nav-tabs.md) `h` and `l` go along the tabs, `j` goes into the tab, back to where you were in it, and `k` goes to what's above the tabs. `k` from the top of the tab comes back to the row.

### At a component's edge

`j` on a list's last row has nowhere to go in the list, so it goes on to what's below it, and `h` in a table's first column to what's on the left. It needs no code: a component that names the key for a move (`h` and `Left` both), takes it, changes no state and calls nothing is at its edge. It works in Normal mode only, so choosing rows or typing never leaves.

A component that draws again whatever the key did says so itself, and one that keeps the focus though nothing changed says that:

```rust
match key.code {
    KeyCode::Char('j') | KeyCode::Down if at == last => Handled::edge(),
    KeyCode::Char('l') | KeyCode::Right if !folds => Handled::stay(),
    // …
}
```

`h` and `l` stay in a Tree, an Inspector and a table with nested rows, where they fold. With the tree's keys off nothing leaves, and the key still counts as taken.

`Kernel::focus_toward(view, Dir::Right)`, `focus_parent` and `focus_child` do the same from code. Each says whether it moved.

### Resize mode

In resize mode `h j k l` aren't typed anywhere. Each is told as `Resize(Dir)` to the focus and up through the containers it's in, until one takes it: narrower, shorter, taller, wider. `Esc` or `Enter` leave the mode. Any other key goes nowhere while in it, so a stray `d` deletes nothing.

```rust
Element::from(panel).on(move |r: &Resize| {
    match r.0 {
        Dir::Left => narrower.call(()),
        Dir::Right => wider.call(()),
        _ => return Handled::No,
    }
    Handled::Yes
})
```

## Tabs from inside them

| keys | does |
|---|---|
| `gt`, `gT` | the next tab, the one before, round at the ends |
| `3gt`, `2gT` | the third tab, two tabs back |
| `]`, `[` | the next tab, the one before |

They go to the innermost tabs round the focus, wherever in them it is. A table takes `g` for `gg` and the digits for its counts, so the kernel notes both as they go by, and `gt` works in a table while `gg` and `5j` stay the table's. Only the last key has to be left over: a [Calendar](../components/calendar.md) takes `t` for today, so in one use `]`. Where keys are typed, a field or a table's search, they're characters.

A digit that picked something, a tab on the tab row say, is no count for `[` and `]`, but it's one for `gt`.

`Tabs` and `Nav` take them with no code. Tabs of your own hear a `TabMove`:

```rust
Element::from(panes).on(move |to: &TabMove| {
    if let Some(i) = to.from(at, n) {
        pick.call(i);
    }
    Handled::Yes
})
```

`cx.use_tab_keys()` says whether they come to the component now, to show them only while they work.

`z` and the other `g` keys are each component's own: only a table knows its folds, its rows and what `gx` would open.

## The jump list

Each view keeps where the focus has been, up to 100 places, as Neovim's jump list does. Every move the person makes is noted: a click, Tab, `Alt-l`, a focus request from a key.

| keys | does |
|---|---|
| `Ctrl-o` | back to where the focus was |
| `Ctrl-i` | on again |

A place that's gone is skipped. Most terminals send `Ctrl-i` as Tab, and tell them apart only with the kitty keyboard protocol, so there it's Tab. `Kernel::jump_back` and `jump_ahead` do it from code.

## Marks

| keys | does |
|---|---|
| `m` and a letter | marks where the focus is |
| `'` and the letter | the focus back to the mark |

Each view has its own marks, one for each letter, and `a` isn't `A`. A jump to a mark goes into the jump list, so `Ctrl-o` goes back from it. A mark whose place is gone, or is behind an open modal, does nothing. A component with its own `m` or `'` keeps it. Once the kernel has the `m` or `'`, the letter goes nowhere else, and `Esc` drops it.

`Kernel::set_mark(view, 'a')` and `jump_to_mark(view, 'a')` do it from code. Each says whether it did.

## The last action again

`.` does the last action again, where the focus is now. It goes only to a component of the kind that took the action, as the same key may do something else in another.

An action is a key a component took that isn't a move, so it works with no code in the component. The moves are the keys below that move, choose, search, scroll or fold, and `Esc`. A copy, an undo and a redo aren't done again either, as in Neovim: after `u`, `.` does what was undone. A component whose key means something else says so where it names its keys:

```rust
KeyAction::new("lap", &["l"], "a lap, counting up").acts(),
KeyAction::new("today", &["t"], "today").moves(),
KeyAction::new("buy", &["b"], "buy at the price").once(),
```

`.once()` is for what must never be done by a slip: `.` sends no order in a Ladder or an OrderTicket.

It has to name a sequence, `d d` say, for `.` to do the whole of it.

A key typed in a field, or taken in an open modal, is no action, and `.` does nothing there. So an action that asks first asks again, and `.` never answers it. A count does it that many times, `3.` say, each by what the one before changed, and stops at the first that asks. With no count it's done as it was, its own count too.

`Kernel::repeat_last(view, times)` does it from code, with `0` as it was done.

## Counts

Digits typed in Normal mode that nothing took make a count. The next key comes as if it had been pressed that many times, `5` then `j` say. It's the same `KeyEvent::repeat` that a key held down faster than frames are drawn gives, so every handler that moves by `repeat` takes a count with no code. `0` is a count only after another digit, so it's still free for "first column". `Esc` drops the count. `Kernel::pending_count(view)` says what's typed so far, for a footer to show.

## Inside a component

These are Neovim's. Components take them as their own keys, so they show in the footer and in [the help](../components/footer.md):

| keys | does |
|---|---|
| `j` `k`, `h` `l` | row down, up; cell left, right; on a fold, close or open it |
| `w` `b`, `0` `$` | next, previous column; first, last |
| `gg` `G` | first, last row |
| `Ctrl-d` `Ctrl-u`, `Ctrl-f` `Ctrl-b` | half a page, a page |
| `zz` `zt` `zb` | the cursor row to the middle, top, bottom |
| `za` `zo` `zc` `zR` `zM` | folds |
| `v`, `V`, `Ctrl-v` | Visual: rows, the group, a block of cells |
| `/`, `n` `N`, `*` | filter; next, previous match; more like the value under the cursor |
| `Enter`, `Esc` | open or go in; back out, or close the innermost thing |

### Verbs

One letter is one verb in every component. In Visual mode it acts on all the rows chosen.

| key | verb | key | verb |
|---|---|---|---|
| `Enter` | open, pick | `y` `yy` | copy the selection, the row |
| `o` `O` | new below, new | `p` | paste |
| `e` | edit in a form | `d` `dd` | delete, after asking |
| `i` `a` | edit the field in place | `u` `Ctrl-r` | undo, redo |
| `r` | reload | `.` | the last action again |
| `s` | share (FDC3 broadcast) | `gx` | open outside |
| `f` | follow, unfollow | `K` | details on what's under the cursor |

### Input mode

`Ctrl-a` `Ctrl-e` go to the start or the end. `Ctrl-w` deletes a word, `Ctrl-u` deletes to the start. `Tab` completes, or goes to the next field. `Ctrl-x Ctrl-e` opens the field in `$EDITOR`. `Esc` goes to Normal and stays in the form, so `j` `k` walk its fields.

:::{admonition} Not built yet
:class: planned
The kernel part above is built: the modes, the moves between containers, resize mode, `gt` `gT` `[` `]` for tabs, the jump list, marks, `.` and counts. The keys inside a component, the verbs and the input keys are the design every component is moving to, one at a time: [DataTable](../components/data-table.md#keys) has them, but for `e`, `s` (there it sorts), `gx`, `K` and deleting all the rows chosen. [StreamTable](../components/table.md#keys) has the moves, `y y`, `z z`, `z t`, `z b` and `*`; its rows come from a feed, so none of the verbs that change them. [List](../components/list.md#keys) and [LogView](../components/log-view.md#keys) have the moves, `y y` and visual mode's `y`. [Tree](../components/tree.md#keys), [Inspector](../components/inspector.md#keys) and [Diff](../components/diff.md#keys) have the moves with `z z`, `z t` and `z b`; [Markdown](../components/markdown.md#keys) and [FileViewer](../components/file-viewer.md#keys), with no cursor, only the moves. The others still have their own, listed on their pages.
:::
