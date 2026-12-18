# Badge

A small label or count, drawn inline next to text or in a title.

## Example

![Badge drawn in the i3tui theme](../img/components/badge.svg)

```text
Inbox  I:12    Errors  E:3    build  passing    v0.1.0 
```

```rust
Row::new()
    .child(Text::new("Inbox "))
    .child(Badge::count(12).variant(Variant::Info))
    .child(Text::new("   Errors "))
    .child(Badge::count(3).variant(Variant::Danger))
```

A count badge is a letter, a colon and the number, on a block of the variant's colour. The letter says what the number is, so it still reads with no colour. A text badge is just its words on the block.

## Variants

Every variant takes its colour from the theme's palette. Each one also has a glyph or word, so it reads the same with no colour.

| variant | glyph | use it for |
|---|---|---|
| `Variant::Primary` | `●` | the main thing on the screen |
| `Variant::Secondary` | `○` | something that matters less |
| `Variant::Success` | `✓` | done, saved, healthy |
| `Variant::Danger` | `✗` | failed, removed, can't undo |
| `Variant::Warning` | `!` | needs a look |
| `Variant::Info` | `i` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

A count badge's letter comes from its variant: `I` info, `E` danger, `W` warning, `S` success. Primary and Secondary have none, so they show just the number. Give your own with `.letter(c)`, like `U:4` for unread.

![badge variants](../img/components/badge-variants.svg)

<!-- svg: badge-variants -->
```text
 I:12    E:3    W:7    S:40    5    9    U:4    E:99+
```

From the left: Info, Danger, Warning, Success, Primary, Secondary, a letter of your own, and a count past its `.max`.

With `NO_COLOR` set, the block goes and the letter and number stay, so `E:3` still says three errors.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Badge::new(s)` | `impl Into<String>` |  | a text badge |
| `Badge::count(n)` | `u64` |  | a count, `I:12`, and `99+` past 99 |
| `.variant(v)` | `Variant` | `Secondary` | colour and glyph |
| `.letter(c)` | `char` | the variant's | the letter before a count, `None` for just the number |
| `.max(n)` | `u64` | `99` | the number past which it shows `n+` |

## Responsive

A badge never wraps. When its row is too narrow it is the last thing to be cut: text beside it is truncated with `…` first.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

No meaning rests on colour alone: a count keeps its letter and a text badge its words. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. ctm's bar marks a workspace that needs a look as `2✗3`; here that's `E:3` on red.
