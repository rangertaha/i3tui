
# --- generated begin
SHADE = "#1c2b33"
DIM = "#3a4a52"
GEN_HINTS = {
    'check-states': [
        ('[-]', "fg " + FOCUSED, 2),
    ],
    'check-xs': [
    ],
    'check-sm': [
    ],
    'check-with-card-sm': [
        (' Reset ', "chip " + SHADE, 6),
        ('Reset', "fg " + TEXT, 6),
        (' Save ', "chip " + TRON, 6),
    ],
    'check-with-table-md': [
        ('@3-97', "chip " + BAR, 1),
        ('@3-97', "fg " + MUTED, 1),
        ('2 selected', "fg " + MUTED, 7),
        (' Move ', "chip " + SHADE, 7),
        ('Move', "fg " + TEXT, 7),
        (' Delete ', "chip " + DANGER, 7),
    ],
}
PAGE_HINTS = globals().get("PAGE_HINTS", {})
PAGE_HINTS.update(GEN_HINTS)
PAGE_BOX_HINTS = globals().get("PAGE_BOX_HINTS", {})
PAGE_BOX_HINTS.update({'check-xs': [(0, UNFOCUSED)], 'check-sm': [(0, UNFOCUSED)], 'check-with-card-sm': [(0, UNFOCUSED)], 'check-with-table-md': [(0, UNFOCUSED)]})
# --- generated end
