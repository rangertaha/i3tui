# Log view

Log lines as they arrive, with levels you can show or hide, a filter, and follow mode.

## Example

![Log view drawn in the i3tui theme](../img/components/log-view.svg)

```text
12:01:04 INFO  server listening on :8080
12:01:09 WARN  slow query 812 ms
12:01:11 ERROR connect db.local:5432 refused
12:01:12 INFO  retrying in 2 s
─────────────────────────────── following ─ e w i ─
```

```rust
LogView::new(lines)          // a feed from i3tui-data
    .follow(true)
    .levels(Levels::INFO_UP)
```

## Variants

Levels use the theme's meanings: error is `danger`, warn `warning`, info `info`, debug and trace `muted`. The level word is always drawn, so it reads without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `LogView::new(source)` | `impl Into<Lines>` |  | a feed or a `Vec` of lines |
| `.follow(b)` | `bool` | `true` | stays at the end as lines arrive |
| `.levels(l)` | `Levels` | all | levels shown |
| `.max_lines(n)` | `usize` | `100_000` | older lines are dropped past it |
| `.wrap(b)` | `bool` | `false` | long lines wrap |

## Responsive

Below `Sm` the time column drops. Lines are virtualized; a burst of thousands of lines a second is drawn once per frame.

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp` | a page down, up |
| `f` | follow the end, or not |
| `e`, `w`, `i`, `d`, `t` | that level shown, or not |
| `/` | keep the lines holding a text |
| `Esc` | every line, no filter |

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `&Line` | the cursor moved |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `logview`.
