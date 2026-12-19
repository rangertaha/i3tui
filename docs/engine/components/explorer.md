# Explorer

*Overlays · from i3tui*

`Space t e`: the files under the pane's directory as a tree in a
floating box, the filter on its first line, guides and line numbers
relative to the row on, as snacks.nvim draws its explorer. A file picked
opens a list of what to put in the pane (its name, its path from here or
from home, as a URI…), and that is typed into the pane it was opened
from.

A link to a folder opens as a folder. The filter searches the folders
under the root but not through links, so a link back up can't make it
go round. A link to nothing, or round in a loop, is never followed.

While you type in the filter, a paste goes there, its first line only.
The explorer closes if the pane it types into ends.
