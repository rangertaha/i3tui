def code(cursor=True):
    h = [("@0-6", "fg " + MUTED, r) for r in range(1, 9)]
    h += [("use", "bold " + INFO, 1), ("fn", "bold " + INFO, 3), ("let", "bold " + INFO, 4),
          ("Result", "fg " + SCOPE, 3), ("App", "fg " + SCOPE, 4), ("Text", "fg " + SCOPE, 6),
          ('"hello"', "fg " + OK, 4), ('"Hello, i3tui"', "fg " + OK, 6)]
    return h
PAGE_HINTS = {
    "editor": code() + [("a", "chip " + TRON, 4), (" NORMAL ", "chip " + MODE, 9), ("src/main.rs", "bold " + TEXT, 9),
                        ("+", "bold " + WARNING, 9), ("rust", "fg " + MUTED, 9), ("4:9  ⏎ : /", "fg " + MUTED, 9)],
    "editor-search": code() + [("app", "bold " + MATCH, 4), ("app", "bold " + MATCH, 5), ("/", "fg " + MUTED, 9),
                               ("_", "chip " + TRON, 9), ("_", "fg " + TRON, 9), ("2 of 2  n N ⎋", "fg " + MUTED, 9)],
}
PAGE_BAND_HINTS = {"editor": [4, 9], "editor-search": [9]}
PAGE_FIELD_HINTS = {"editor-search": [9]}
PAGE_BOX_HINTS = {"editor": [(0, FOCUSED)], "editor-search": [(0, FOCUSED)]}
