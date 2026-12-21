# Badge

A small label or count, drawn inline next to text or in a title.

## Example

![Badge drawn in the i3tui theme](../img/components/badge.svg)

```text
Inbox  I:12    Errors  E:3    build  passing    v0.1.0 
```

```rust
# use i3tui::components::Badge;
# use i3tui::kernel::Text;
# use i3tui::layout::{Col, Row};
# use i3tui::theme::Variant;
# let _ =
Row::new()
    .child(Col::auto().child(Text::new("Inbox")))
    .child(Col::auto().child(Badge::count(12).variant(Variant::Info)))
    .child(Col::auto().child(Text::new("  Errors")))
    .child(Col::auto().child(Badge::count(3).variant(Variant::Danger)))
# ;
```

![Drawn by the code](../img/shots/component-badge.svg)

Each sits in a `Col::auto()`, so the row puts them side by side at their own widths.

A count badge is a letter, a colon and the number, on a block of the variant's colour. The letter says what the number is, so it still reads with no colour. A text badge is just its words on the block.

## Variants

Every variant takes its colour from the theme's palette. A count also has a letter, so it reads the same with no colour; a text badge is only its words.

| variant | letter before a count | use it for |
|---|---|---|
| `Variant::Primary` | none, bold | the main thing on the screen |
| `Variant::Secondary` | none | something that matters less |
| `Variant::Success` | `S` | done, saved, healthy |
| `Variant::Danger` | `E` | failed, removed, can't undo |
| `Variant::Warning` | `W` | needs a look |
| `Variant::Info` | `I` | for your information |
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

## Examples

<!-- examples: made by make screenshots from the component's examples -->

### counts

Badge counts: a letter of your own, none at all, and counts climbing 7 a second past their max.

![badge counts](../img/examples/badge-counts.png)

`make preview C=badge E=counts`, or `make counts` in `crates/i3tui-components/examples/badge/`.

### variants

Badge in each variant: a count, whose letter comes from the variant, and a text badge, which is only its words.

![badge variants](../img/examples/badge-variants.png)

`make preview C=badge E=variants`, or `make variants` in `crates/i3tui-components/examples/badge/`.

<!-- /examples -->

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Badge::new(s)` | `impl Into<String>` |  | a text badge |
| `Badge::count(n)` | `u64` |  | a count, `12` (`I:12` as Info), and `99+` past 99 |
| `.variant(v)` | `Variant` | `Secondary` | colour and glyph |
| `.letter(c)` | `char` | the variant's | the letter before a count, `None` for just the number |
| `.max(n)` | `u64` | `99` | the number past which it shows `n+` |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

A badge is the same at every width: a letter, a colon and a number, or a few words, on its block. It never wraps. When its row is too narrow it's the last thing to be cut, and the text beside it is truncated with `…` first.

:::{admonition} Not built yet
:class: planned
Cutting the text beside a badge before the badge needs a row that knows to. The grid's `Row` doesn't do it yet, so place the badge in a column of its own.
:::

Here it sits at the right of a list row, at `Xs` and at `Md`. The long name is cut to keep the badge whole.

![badge list xs](../img/components/badge-list-xs.svg)

<!-- svg: badge-list-xs -->
```text
┌──────────────────────────────────┐
│ Inbox                       I:12 │
│ Errors                       E:3 │
│ deploy-production-eu-west…   E:3 │
│ build                    passing │
│                                  │
└──────────────────────────────────┘
```

![badge list md](../img/components/badge-list-md.svg)

<!-- svg: badge-list-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Inbox                                                                                       I:12 │
│ Errors                                                                                       E:3 │
│ deploy-production-eu-west-1-canary                                                           E:3 │
│ build                                                                                    passing │
│ release                                                                                   v0.1.0 │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

A count badge in the Navbar says where something needs a look, and the bar keeps it when the links fold at `Md`.

![badge with navbar md](../img/components/badge-with-navbar-md.svg)

<!-- svg: badge-with-navbar-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ sysmon    Overview  Processes  Disks  Alerts  E:3   Logs  W:7                      ⟳ 2s  ? help  │
│                                                                                                  │
│ Overview                                                                                         │
│ CPU 42 %   load 1.20 0.98 0.80                                                                   │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

A text badge in a Table column carries the state next to its name. At `Sm` the table keeps the columns that fit, and the badge stays whole.

![badge with table sm](../img/components/badge-with-table-sm.svg)

<!-- svg: badge-with-table-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ PID ▾    NAME             CPU %   STATE                  │
│ 1204    firefox           12.4    run                    │
│ 877     cargo              8.1    run                    │
│ 33      systemd            0.0    sleep                  │
│ 4410    rust-analyzer      3.2    run                    │
│ 5120    sshd               0.0    sleep                  │
│ 5 of 312                                                 │
└──────────────────────────────────────────────────────────┘
```

Counts beside rows of a List, and one on a tab. Names are cut before the badge is.

![badge with nav tabs xs](../img/components/badge-with-nav-tabs-xs.svg)

<!-- svg: badge-with-nav-tabs-xs -->
```text
┌──────────────────────────────────┐
│  Mail  Sent Spam  4              │
│                                  │
│  general                   I:12  │
│  random                          │
│  releases                   E:1  │
│  design                     U:3  │
│  ops                             │
│                                  │
│ 5 channels                       │
│                                  │
└──────────────────────────────────┘
```

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

No meaning rests on colour alone: a count keeps its letter and a text badge its words. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. ctm's bar marks a workspace that needs a look as `2✗3`; here that's `2 E:3`, the badge on red.
