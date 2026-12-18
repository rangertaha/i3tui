def out(last):
    h = [("$", "bold " + FOCUSED, 1), ("Finished", "bold " + OK, 2), ("Running", "bold " + OK, 3),
         ("ok", "fg " + OK, 4), ("ok", "fg " + OK, 5), ("ok", "fg " + OK, 6), ("ok", "bold " + OK, 7)]
    return h[:last]
TITLE = [("zsh", "bold " + TEXT, 0), ("~/projects/i3tui", "fg " + MUTED, 0)]
PAGE_HINTS = {
    "terminal": out(7) + TITLE + [(" TERMINAL ", "chip " + MODE, 0), ("$", "bold " + FOCUSED, 8), ("_", "chip " + TRON, 8), ("_", "fg " + TRON, 8)],
    "terminal-command-mode": out(7) + TITLE + [("$", "bold " + FOCUSED, 8), ("w", "chip " + TRON, 5), (" COMMAND ", "chip " + MODE, 0)],
    "terminal-visual": [("$", "bold " + FOCUSED, 1), ("Finished", "bold " + OK, 2), ("Running", "bold " + OK, 3),
                        ("ok", "fg " + OK, 6), ("ok", "bold " + OK, 7), ("$", "bold " + FOCUSED, 8)] + TITLE
                       + [(" VISUAL ", "chip " + MODE, 0)],
    "terminal-search": [(" COMMAND ", "chip " + MODE, 0), ("$", "bold " + FOCUSED, 1), ("Finished", "bold " + OK, 2), ("Running", "bold " + OK, 3),
                        ("ok", "bold " + MATCH, 4), ("ok", "bold " + MATCH, 5), ("ok", "fg " + OK, 6), ("ok", "fg " + OK, 7)] + TITLE
                       + [("/", "fg " + MUTED, 8), ("_", "chip " + TRON, 8), ("_", "fg " + TRON, 8), ("2 of 4  n N ⎋", "fg " + MUTED, 8)],
    "terminal-command": [(" COMMAND ", "chip " + MODE, 0), ("$", "bold " + FOCUSED, 1), ("Finished", "bold " + OK, 2), ("Running", "bold " + OK, 3),
                         ("ok", "fg " + OK, 4), ("ok", "fg " + OK, 5)] + TITLE
                        + [(" clear       ", "chip " + TEXT, 6), ("cl", "bold " + MATCH, 7), (" : ", "fg " + MUTED, 8),
                           ("ear", "fg " + MUTED, 8), ("_", "chip " + TRON, 8), ("_", "fg " + TRON, 8), ("Tab ⏎ Esc", "fg " + MUTED, 8)],
}
PAGE_BAND_HINTS = {"terminal-search": [8], "terminal-command": [(6, 14), (7, 14), 8]}
PAGE_FIELD_HINTS = {"terminal-search": [8], "terminal-command": [8]}
PAGE_BOX_HINTS = {n: [(0, FOCUSED)] for n in ("terminal", "terminal-visual", "terminal-command-mode", "terminal-search", "terminal-command")}
