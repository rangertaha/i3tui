PAGE_HINTS = {
    "terminal": [("$", "bold " + FOCUSED, 1), ("$", "bold " + FOCUSED, 8), ("Finished", "bold " + OK, 2), ("Running", "bold " + OK, 3),
                 ("ok", "fg " + OK, 4), ("ok", "fg " + OK, 5), ("ok", "fg " + OK, 6), ("ok", "bold " + OK, 7),
                 ("_", "chip " + TRON, 8), ("_", "fg " + TRON, 8), ("zsh", "bold " + TEXT, 9), ("~/projects/i3tui", "fg " + MUTED, 9),
                 ("120×30", "fg " + MUTED, 9)],
    "terminal-copy": [("$", "bold " + FOCUSED, 1), ("Finished", "bold " + OK, 2), ("Running", "bold " + OK, 3),
                      ("ok", "fg " + OK, 6), ("ok", "bold " + OK, 7), ("$", "bold " + FOCUSED, 8),
                      (" COPY ", "chip " + MODE, 9), ("2 lines", "fg " + MUTED, 9), ("v y / ⎋", "fg " + MUTED, 9)],
}
PAGE_BAND_HINTS = {"terminal": [9], "terminal-copy": [9]}
PAGE_BOX_HINTS = {"terminal": [(0, FOCUSED)], "terminal-copy": [(0, FOCUSED)]}
