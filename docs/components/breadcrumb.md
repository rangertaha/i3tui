# Breadcrumb

Where you are in a hierarchy, as a row of links you can go back up through.

## Example

![Breadcrumb drawn in the i3tui theme](../img/components/breadcrumb.svg)

```text
~ › projects › i3tui › docs › components
```

```rust
Breadcrumb::new(path.get().components())
    .separator(" › ")
    .on_select(move |depth| path.update(|p| p.truncate(depth)))
```

## Variants

The current item is drawn in the theme's text colour, the ones before it in `muted`. The variant only changes the separator's colour. Without colour the current item is bold.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Breadcrumb::new(items)` | `impl IntoIterator<Item = impl Into<String>>` |  | the path, root first |
| `.separator(s)` | `&str` | `" › "` | between items; `/` is the ASCII fallback |
| `.max_items(n)` | `usize` | `0` (all) | keeps the first and last items and folds the middle into `…` |

## Responsive

When it doesn't fit, middle items fold into `…` first, then the first item. The current item always shows, truncated if it must be.

## Keys

| keys | does |
|---|---|
| `h`, `Left` | the item before |
| `l`, `Right` | the item after |
| `Return` | go to it |

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `usize` (depth) | you picked an item |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. It wraps no ctm widget.
