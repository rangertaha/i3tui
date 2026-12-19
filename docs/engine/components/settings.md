# Settings

*Overlays · from i3tui*

`Space s ,`: two tabs. Node: the focused node's settings (a pane's
label, context channel, line numbers and status bar; a container's
layout, label and size). Colours: every role with a swatch, its hex and
its contrast, changed with the result shown at once. `Tab` changes tab.

![the settings of the focused pane](../../img/shots/settings.svg)

![the settings' colours](../../img/shots/colours.svg)

On Colours, `Enter` edits a role's hex, or takes `transparent` for the
terminal's own colour, as the config's `client.ROLE transparent` does.
`t` goes through the named
themes and `r` puts a role back to its theme's colour. Nothing is kept
until `Ctrl+s`, which keeps the colours for the session.

A paste goes in only while you name a label or type a hex, its first
line only. The settings of a pane close if that pane ends.
