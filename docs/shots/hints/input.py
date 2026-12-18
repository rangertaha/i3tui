
# --- generated begin
SHADE = "#1c2b33"
DIM = "#3a4a52"
GEN_HINTS = {
    'input-kinds': [
        ('Text, empty', "fg " + MUTED, 0),
        ('Number', "fg " + MUTED, 0),
        ('you@example.com', "fg " + MUTED, 2),
        ('Password', "fg " + MUTED, 4),
        ('Search', "fg " + MUTED, 4),
        ('/', "fg " + MUTED, 6),
    ],
    'input-xs': [
        ('Email', "fg " + MUTED, 0),
        ("We'll never show it to anyone.", "fg " + MUTED, 3),
    ],
    'input-sm': [
        ('Email', "fg " + MUTED, 0),
        ("We'll never show it to anyone.", "fg " + MUTED, 4),
    ],
    'input-md': [
        ('Email', "fg " + MUTED, 0),
        ("We'll never show it to anyone.", "fg " + MUTED, 4),
    ],
    'input-lg': [
        ('Email', "fg " + MUTED, 0),
        ("We'll never show it to anyone.", "fg " + MUTED, 4),
    ],
    'input-with-table-sm': [
        ('/', "fg " + MUTED, 2),
        ('@3-57', "chip " + BAR, 4),
        ('@3-57', "fg " + MUTED, 4),
        ('fi', "bold " + MATCH, 5),
        ('fi', "bold " + MATCH, 6),
        ('fi', "bold " + MATCH, 7),
        ('2 of 312', "fg " + MUTED, 8),
    ],
    'input-with-list-md': [
        (' Add ', "chip " + TRON, 2),
        ('2 of 4 done', "fg " + MUTED, 8),
    ],
}
PAGE_HINTS = globals().get("PAGE_HINTS", {})
PAGE_HINTS.update(GEN_HINTS)
PAGE_BOX_HINTS = globals().get("PAGE_BOX_HINTS", {})
PAGE_BOX_HINTS.update({'input-with-table-sm': [(0, UNFOCUSED)], 'input-with-list-md': [(0, UNFOCUSED)]})
# --- generated end
