# Layouts

*Screen · from i3tui*

Containers lay out their children as i3's do: split beside (`b`, then a
new pane) or below (`s`), tabbed (`w`), stacking (`S`), and `e` turns a
split's way. i3tui adds two of its own, and folds:

![a tabbed container](../../img/shots/tabbed.svg)

![a stacking container](../../img/shots/stacked.svg)

| command | layout |
|---|---|
| `layout splith`, `layout splitv` | side by side, one under another |
| `layout tabbed`, `layout tabbed v` | one child shown, the others as tabs across the top, or down the side |
| `layout stacking` | one child shown, the others' titles stacked above it |
| `layout cards` | i3tui's: each child a card |
| `layout carousel` | i3tui's: one child at a time, turned through |
| `collapse`, `expand` (`zc`, `zo`, `za`) | a split folded into tabs and back, as a fold in Neovim |
| `collapse all`, `expand all` (`zM`, `zR`) | every container of the workspace folded, or unfolded |
| `explode toggle` | every pane of the workspace shown at once, each container boxed and named, to see the tree's shape |

![explode: the tree's shape shown](../../img/shots/explode.svg)

[Layouts](layouts.md) walks through them with the keys.
