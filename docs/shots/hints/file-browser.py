PAGE_HINTS = {}
PAGE_BAND_HINTS = {}
PAGE_FIELD_HINTS = {}
PAGE_BOX_HINTS = {}
# --- tron panels begin
PAGE_HINTS = globals().get("PAGE_HINTS", {})
PAGE_BAND_HINTS = globals().get("PAGE_BAND_HINTS", {})
PAGE_FIELD_HINTS = globals().get("PAGE_FIELD_HINTS", {})
PAGE_BOX_HINTS = globals().get("PAGE_BOX_HINTS", {})
PAGE_PANEL_HINTS = globals().get("PAGE_PANEL_HINTS", {})
DARK = "#33454d"
SHADE = "#1c2b33"
PAGE_HINTS['file-browser-command'] = [
    ("@1-67", "fg " + MUTED, 1),
    ("@1-67", "fg " + MUTED, 2),
    ("@14-67", "fg " + MUTED, 3),
    ("@14-67", "fg " + MUTED, 4),
    ("@14-67", "fg " + MUTED, 5),
    ("@1-14", "bold " + GLOW, 3),
    ("@2-5", "bold " + MATCH, 3),
    ("@2-5", "bold " + MATCH, 4),
    ("@2-5", "bold " + MATCH, 5),
    (" : ", "fg " + MUTED, 6),
    ("ame", "fg " + MUTED, 6),
    ("▁", "chip " + TRON, 6),
    ("▁", "fg " + TRON, 6),
    ("Tab ⏎ Esc", "fg " + MUTED, 6),
]
PAGE_BAND_HINTS['file-browser-command'] = [6]
PAGE_FIELD_HINTS['file-browser-command'] = [6]
PAGE_BOX_HINTS['file-browser-command'] = [(0, UNFOCUSED)]
PAGE_PANEL_HINTS['file-browser-command'] = [{'at': (3, 1, 6, 14), 'selected': [3]}]
