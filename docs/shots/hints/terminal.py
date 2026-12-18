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
PAGE_HINTS["terminal-history"] = [(" COMMAND ", "chip " + MODE, 0), ("zsh", "bold " + TEXT, 0), ("~/projects/i3tui", "fg " + MUTED, 0),
    ("$", "bold " + FOCUSED, 1), ("Finished", "bold " + OK, 2), ("Running", "bold " + OK, 3),
    ("cargo t", "bold " + MATCH, 5), ("cargo t", "bold " + MATCH, 6), ("cargo t", "bold " + MATCH, 7),
    ("@41-42", "bold " + DANGER, 5), ("@41-42", "bold " + OK, 6), ("@41-42", "bold " + OK, 7), ("@41-42", "bold " + GROUND, 4),
    ("@42-66", "fg " + MUTED, 5), ("@42-66", "fg " + MUTED, 6), ("@42-66", "fg " + MUTED, 7),
    ("history", "fg " + MUTED, 8), ("_", "chip " + TRON, 8), ("_", "fg " + TRON, 8), ("4 of 212   ⏎ Tab ⎋", "fg " + MUTED, 8)]
PAGE_BAND_HINTS["terminal-history"] = [4, 5, 6, 7, 8]
PAGE_FIELD_HINTS["terminal-history"] = [8]
PAGE_BOX_HINTS["terminal-history"] = [(0, FOCUSED)]
# sizes and combinations
PAGE_HINTS['terminal-xs'] = [
    ('@23-33', "chip " + MODE, 0),
    ('@2-3', "bold " + FOCUSED, 1),
    ('@5-13', "bold " + OK, 2),
    ('@6-13', "bold " + OK, 3),
    ('@32-34', "fg " + OK, 4),
    ('@11-13', "fg " + OK, 6),
    ('@10-12', "fg " + OK, 8),
    ('@15-18', "bold " + OK, 9),
    ('@2-3', "bold " + FOCUSED, 11),
    ('@4-5', "chip " + TRON, 11),
]
PAGE_BOX_HINTS['terminal-xs'] = [(0, FOCUSED)]

PAGE_HINTS['terminal-sm'] = [
    ('@3-6', "bold " + TEXT, 0),
    ('@47-57', "chip " + MODE, 0),
    ('@2-3', "bold " + FOCUSED, 1),
    ('@5-13', "bold " + OK, 2),
    ('@6-13', "bold " + OK, 3),
    ('@32-34', "fg " + OK, 4),
    ('@43-45', "fg " + OK, 5),
    ('@42-44', "fg " + OK, 6),
    ('@15-18', "bold " + OK, 7),
    ('@2-3', "bold " + FOCUSED, 8),
    ('@4-5', "chip " + TRON, 8),
]
PAGE_BOX_HINTS['terminal-sm'] = [(0, FOCUSED)]

PAGE_HINTS['terminal-md'] = [
    ('@3-6', "bold " + TEXT, 0),
    ('@8-24', "fg " + MUTED, 0),
    ('@87-97', "chip " + MODE, 0),
    ('@2-3', "bold " + FOCUSED, 1),
    ('@5-13', "bold " + OK, 2),
    ('@6-13', "bold " + OK, 3),
    ('@32-34', "fg " + OK, 4),
    ('@43-45', "fg " + OK, 5),
    ('@42-44', "fg " + OK, 6),
    ('@15-18', "bold " + OK, 7),
    ('@2-3', "bold " + FOCUSED, 8),
    ('@4-5', "chip " + TRON, 8),
]
PAGE_BOX_HINTS['terminal-md'] = [(0, FOCUSED)]

PAGE_HINTS['terminal-lg'] = [
    ('@3-6', "bold " + TEXT, 0),
    ('@8-24', "fg " + MUTED, 0),
    ('@127-137', "chip " + MODE, 0),
    ('@2-3', "bold " + FOCUSED, 1),
    ('@5-13', "bold " + OK, 2),
    ('@6-13', "bold " + OK, 3),
    ('@32-34', "fg " + OK, 4),
    ('@43-45', "fg " + OK, 5),
    ('@42-44', "fg " + OK, 6),
    ('@15-18', "bold " + OK, 7),
    ('@2-3', "bold " + FOCUSED, 8),
    ('@2-3', "bold " + FOCUSED, 12),
    ('@4-5', "chip " + TRON, 12),
]
PAGE_BOX_HINTS['terminal-lg'] = [(0, FOCUSED)]

PAGE_HINTS['terminal-search-xs'] = [
    ('@24-33', "chip " + MODE, 0),
    ('@2-3', "bold " + FOCUSED, 1),
    ('@5-13', "bold " + OK, 2),
    ('@6-13', "bold " + OK, 3),
    ('@32-34', "bold " + MATCH, 4),
    ('@11-13', "fg " + OK, 6),
    ('@10-12', "fg " + OK, 8),
    ('@15-18', "bold " + OK, 9),
    ('@2-3', "fg " + MUTED, 11),
    ('@6-7', "chip " + TRON, 11),
    ('@28-34', "fg " + MUTED, 11),
]
PAGE_BAND_HINTS['terminal-search-xs'] = [11]
PAGE_FIELD_HINTS['terminal-search-xs'] = [11]
PAGE_BOX_HINTS['terminal-search-xs'] = [(0, FOCUSED)]

PAGE_HINTS['terminal-with-file-browser-lg'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@133-138', "fg " + MUTED, 0),
    ('@43-46', "bold " + TEXT, 1),
    ('@48-64', "fg " + MUTED, 1),
    ('@127-137', "chip " + MODE, 1),
    ('@42-43', "bold " + FOCUSED, 2),
    ('@45-53', "bold " + OK, 3),
    ('@2-9', "chip " + TEXT, 4),
    ('@46-53', "bold " + OK, 4),
    ('@72-74', "fg " + OK, 5),
    ('@83-85', "fg " + OK, 6),
    ('@82-84', "fg " + OK, 7),
    ('@55-58', "bold " + OK, 8),
    ('@42-43', "bold " + FOCUSED, 9),
    ('@44-45', "chip " + TRON, 9),
    ('@2-18', "fg " + MUTED, 13),
    ('@35-38', "fg " + MUTED, 13),
]
PAGE_BAND_HINTS['terminal-with-file-browser-lg'] = [0, 13]
PAGE_BOX_HINTS['terminal-with-file-browser-lg'] = []

PAGE_HINTS['terminal-with-editor-md'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@93-98', "fg " + MUTED, 0),
    ('@3-9', "bold " + TEXT, 1),
    ('@2-5', "fg " + MUTED, 2),
    ('@7-9', "bold " + INFO, 2),
    ('@10-14', "fg " + TEXT, 2),
    ('@14-20', "fg " + TEXT, 2),
    ('@20-26', "fg " + SCOPE, 2),
    ('@26-32', "fg " + TEXT, 2),
    ('@2-5', "fg " + MUTED, 3),
    ('@11-14', "bold " + INFO, 3),
    ('@15-18', "fg " + TEXT, 3),
    ('@18-21', "fg " + TEXT, 3),
    ('@21-24', "fg " + SCOPE, 3),
    ('@24-26', "fg " + TEXT, 3),
    ('@26-29', "fg " + TEXT, 3),
    ('@29-30', "fg " + TEXT, 3),
    ('@30-37', "fg " + OK, 3),
    ('@37-39', "fg " + TEXT, 3),
    ('@2-5', "fg " + MUTED, 4),
    ('@11-14', "fg " + TEXT, 4),
    ('@14-15', "fg " + TEXT, 4),
    ('@15-18', "fg " + TEXT, 4),
    ('@18-20', "fg " + TEXT, 4),
    ('@20-22', "fg " + TEXT, 4),
    ('@22-25', "fg " + TEXT, 4),
    ('@2-5', "fg " + MUTED, 5),
    ('@15-19', "fg " + SCOPE, 5),
    ('@19-21', "fg " + TEXT, 5),
    ('@21-24', "fg " + TEXT, 5),
    ('@24-25', "fg " + TEXT, 5),
    ('@25-39', "fg " + OK, 5),
    ('@39-41', "fg " + TEXT, 5),
    ('@41-45', "fg " + TEXT, 5),
    ('@45-47', "fg " + TEXT, 5),
    ('@1-9', "chip " + MODE, 6),
    ('@10-21', "bold " + TEXT, 6),
    ('@22-23', "bold " + WARNING, 6),
    ('@25-29', "fg " + MUTED, 6),
    ('@88-98', "fg " + MUTED, 6),
    ('@3-6', "bold " + TEXT, 8),
    ('@8-24', "fg " + MUTED, 8),
    ('@87-97', "chip " + MODE, 8),
    ('@2-3', "bold " + FOCUSED, 9),
    ('@5-13', "bold " + OK, 10),
    ('@15-18', "bold " + OK, 11),
    ('@2-3', "bold " + FOCUSED, 12),
    ('@4-5', "chip " + TRON, 12),
]
PAGE_BAND_HINTS['terminal-with-editor-md'] = [0, 6]
PAGE_BOX_HINTS['terminal-with-editor-md'] = []

PAGE_HINTS['terminal-with-toast-sm'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@53-58', "fg " + MUTED, 0),
    ('@3-6', "bold " + TEXT, 1),
    ('@47-57', "chip " + MODE, 1),
    ('@2-3', "bold " + FOCUSED, 2),
    ('@2-3', "bold " + FOCUSED, 6),
    ('@4-5', "chip " + TRON, 6),
]
PAGE_BAND_HINTS['terminal-with-toast-sm'] = [0]
PAGE_BOX_HINTS['terminal-with-toast-sm'] = []

# --- tron panels begin
PAGE_HINTS = globals().get("PAGE_HINTS", {})
PAGE_BAND_HINTS = globals().get("PAGE_BAND_HINTS", {})
PAGE_FIELD_HINTS = globals().get("PAGE_FIELD_HINTS", {})
PAGE_BOX_HINTS = globals().get("PAGE_BOX_HINTS", {})
PAGE_PANEL_HINTS = globals().get("PAGE_PANEL_HINTS", {})
DARK = "#33454d"
SHADE = "#1c2b33"
PAGE_HINTS['terminal-command'] = [
    (" COMMAND ", "chip " + MODE, 0),
    ("zsh", "bold " + TEXT, 0),
    ("~/projects/i3tui", "fg " + MUTED, 0),
    ("@1-71", "fg " + MUTED, 1),
    ("@1-71", "fg " + MUTED, 2),
    ("@1-71", "fg " + MUTED, 3),
    ("@1-71", "fg " + MUTED, 4),
    ("@1-71", "fg " + MUTED, 5),
    ("@14-71", "fg " + MUTED, 6),
    ("@14-71", "fg " + MUTED, 7),
    ("@1-14", "bold " + GLOW, 6),
    ("cl", "bold " + MATCH, 6),
    ("cl", "bold " + MATCH, 7),
    (" : ", "fg " + MUTED, 8),
    ("ear", "fg " + MUTED, 8),
    ("_", "chip " + TRON, 8),
    ("_", "fg " + TRON, 8),
    ("Tab ⏎ Esc", "fg " + MUTED, 8),
]
PAGE_BAND_HINTS['terminal-command'] = [8]
PAGE_FIELD_HINTS['terminal-command'] = [8]
PAGE_BOX_HINTS['terminal-command'] = [(0, FOCUSED)]
PAGE_PANEL_HINTS['terminal-command'] = [{'at': (6, 1, 8, 14), 'selected': [6]}]
