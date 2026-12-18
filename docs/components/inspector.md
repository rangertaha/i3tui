# Inspector

Any JSON or serde value as a tree you can open, read and copy from.

## Example

![Inspector drawn in the i3tui theme](../img/components/inspector.svg)

```text
▾ {} response
│   status: 200
│ ▾ [] items (3)
│ │ ▸ {} 0
│ │ ▸ {} 1
│ │ ▸ {} 2
│   took_ms: 41
```

```rust
Inspector::new(serde_json::to_value(&response)?)
    .title("response")
```

## Variants

Value types use theme roles: strings `ok`, numbers `info`, `null` `muted`. The value's own form (quotes, `{}`, `[]`) carries the type without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Inspector::new(v)` | `serde_json::Value` |  | the value |
| `.title(s)` | `impl Into<String>` | none | the root's name |
| `.open_depth(n)` | `usize` | `1` | levels open at first |

## Responsive

Long strings truncate with `…`; open one with `Return` to read it whole.

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp` | a page down, up |
| `l`, `Return` | open it |
| `h` | close it, or up to its parent |
| `z Shift+r` | open everything |
| `z Shift+m` | close everything |
| `y` | copy its value as JSON |
| `Shift+y` | copy its path |

## Events

| callback | gets | when |
|---|---|---|
| `on_copy` | `String` | a value or path was copied |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `inspector`.
