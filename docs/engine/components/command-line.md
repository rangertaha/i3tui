# Command line

*Overlays · from i3tui*

`:` types a command, as Neovim's command line does, on the focused
pane's status line (else the screen's last row), with completions in a
menu above it: the commands beginning with what is typed first, then
what the focused pane completes the line to. With nothing typed they
come in the order of what usually follows the last command. `Tab` and
`Shift+Tab` (and `Down` and `Up` once something is typed) put the next
completion in the line; on an empty line `Up` and `Down` go through the
lines run before. A line that ran a completion is kept as that
completion (`kil` then Enter keeps `kill`), and `Enter` on a line
recalled runs it as it shows.

![the command line and its completions](../../img/shots/cmdline.svg)

Every key in i3tui runs one of these commands, so anything a key does can
be typed. A component can add its own (`Component::commands`), and the
program its own, which the command line hands it as they are typed.

A pane can also have its command line inside it, on its last row
(`pane-cmdline`, or `Outcome::CommandLine` from a component): the same
completions and history, its own commands first. `Tab` takes the
completion shown, `Shift+Tab` the one before. It closes when its pane
ends or leaves the view.

A paste types into the line, its first line only and a tab as a space,
so a pasted command never runs before you see it.
