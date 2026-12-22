# Divider

A line between things: across, between sections of a page or a card, or down, between two columns. It can carry a word or two in it, a section's name.

![Drawn by the code](../img/shots/component-divider.svg)

## Example

```text
Disks
──────────────────────────────── Mounted ─────────────────────────────────
/      61 / 120 GB
/home  410 / 900 GB
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ Total ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
```

```rust
# use i3tui::components::{Divider, TextAlign};
# use i3tui::kernel::Text;
# use i3tui::layout::{Col, Row};
# let _ =
Row::new()
    .child(Col::new(12).child(Text::new("Disks")))
    .child(Col::new(12).child(Divider::new().text("Mounted")))
    .child(Col::new(12).child(Text::new("/      61 / 120 GB")))
    .child(Col::new(12).child(Text::new("/home  410 / 900 GB")))
    .child(Col::new(12).child(Divider::new().strong(true).text("Total")))
# ;
```

A line across runs the width it's given and is one row tall. A line down, `Divider::vertical()`, is one cell wide and runs the height it's given, so put it in a row beside what it divides.

## Kinds

| kind | looks like | use it for |
|---|---|---|
| `Divider::new()` | `──────` in the lines' colour sunk into the ground | between sections that belong together |
| `.strong(true)` | `━━━━━━` in the lines' full colour, its words bold | a break that matters, a total |
| `.inset(true)` | two cells clear at each end, a row at each end down | inside a card or a list, so it doesn't meet the border |
| `.text("Logs")` | `── Logs ──` | naming the section below it |
| `.align(TextAlign::Start)` | `── Logs ──────` | a heading at the left |
| `.align(TextAlign::End)` | `────── Logs ──` | a note at the right |

The glyphs are the card's: `Border::Plain`'s for a muted line, `Border::Heavy`'s for a strong one.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Divider::new()` | | | a line across |
| `Divider::vertical()` | | | a line down, one cell wide |
| `.text(t)` | `impl Into<String>` | none | words in the line, a space either side; down, a letter a row |
| `.align(a)` | `TextAlign` | `Center` | where the words go: `Start`, `Center` or `End` |
| `.strong(on)` | `bool` | `false` | a heavy line in the lines' full colour, its words bold |
| `.inset(on)` | `bool` | `false` | a margin at each end |

Plus the [common options](../extend/contract.md#options-every-component-has).

Words longer than the line are cut with `…`.

## Keys

None: it only shows.

## Accessibility

With `NO_COLOR` the line keeps its glyphs and its words their places; a strong line is still heavy, so it reads apart from a muted one without colour.

## Made from

New in i3tui, after MUI's Divider.
