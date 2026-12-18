# Nav and tabs

A row of tabs that switches what's shown below it. `Tabs` is the tabbed layout with labels; `Nav` is the row alone.

## Example

![Nav and tabs drawn in the i3tui theme](../img/components/nav-tabs.svg)

```text
 Status │ Branches │ Log │ Stash
────────┴──────────┴─────┴──────────────────────
 M  src/main.rs
 ?? docs/new.md
```

```rust
Tabs::new()
    .tab("Status", status_view())
    .tab("Branches", branches_view())
    .tab("Log", log_view())
    .tab("Stash", stash_view())
    .selected(0)
```

## Variants

The selected tab takes the variant's colour (default `Primary`) and is drawn open into the content, as above. Without colour the open tab still has no rule under it.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.tab(label, e)` | `(impl Into<String>, Element)` |  | a tab and its content |
| `.selected(i)` | `usize` | `0` | the tab shown |
| `.style(s)` | `TabStyle` | `Tabs` | `Tabs`, `Pills` (`[Log]`), or `Underline` |
| `.vertical(b)` | `bool` | `false` | tabs down the left, like ctm's vertical tabs |
| `.keep_alive(b)` | `bool` | `true` | hidden tabs keep their state |

## Responsive

When the labels don't fit, the row scrolls and shows `‹ ›` at the ends. Vertical tabs turn horizontal below `Sm`.

## Keys

| keys | does |
|---|---|
| `g t`, `Ctrl+PageDown` | the next tab |
| `g Shift+t`, `Ctrl+PageUp` | the tab before |
| `Alt+1`…`Alt+9` | the nth tab |

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `usize` | a tab was chosen |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui, on the `Tabbed` layout from i3tui-layout (ctm's tabbed layout).
