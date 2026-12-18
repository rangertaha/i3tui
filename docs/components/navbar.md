# Navbar

The bar across the top of an app: its name, links to its main views, and a place for actions on the right.

## Example

![Navbar drawn in the i3tui theme](../img/components/navbar.svg)

```text
 sysmon   Overview  Processes  Disks  Network            ⟳ 2s  ? help
```

```rust
let view = cx.use_state(|| View::Overview);

Navbar::new()
    .brand("sysmon")
    .link("Overview", view.get() == View::Overview, move || view.set(View::Overview))
    .link("Processes", view.get() == View::Processes, move || view.set(View::Processes))
    .link("Disks", view.get() == View::Disks, move || view.set(View::Disks))
    .end(Text::new("⟳ 2s  ? help").muted())
```

## Variants

`Variant::Dark` (default on light themes) and `Variant::Light` (default on dark ones) set the bar's ground. The active link is underlined, so it reads without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.brand(s)` | `impl Into<String>` | none | the app's name, bold, at the left |
| `.link(label, active, f)` | `(&str, bool, impl Fn())` |  | a link |
| `.end(e)` | `Element` | none | content at the right |
| `.collapse_below(bp)` | `Breakpoint` | `Md` | where links fold into a menu |
| `.position(p)` | `Position` | `Top` | `Top` or `Bottom` |

## Responsive

Below its collapse breakpoint the links fold into a `≡` menu button that opens them as an Offcanvas. The brand and the end content stay.

## Keys

| keys | does |
|---|---|
| `Alt+1`…`Alt+9` | the nth link |
| `Alt+m` | open the folded menu, when collapsed |

## Events

| callback | gets | when |
|---|---|---|
| link callbacks | nothing | a link was chosen |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. When an app has both, the Navbar takes the top row and the status bar moves to the bottom.
