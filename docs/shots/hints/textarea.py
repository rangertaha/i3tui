
# --- generated begin
SHADE = "#1c2b33"
DIM = "#3a4a52"
GEN_HINTS = {
    'textarea-vim': [
        (' NORMAL ', "chip " + MODE, 0),
        ('Message', "fg " + MUTED, 0),
        ('@14-15', "chip " + TRON, 2),
    ],
    'textarea-xs': [
        ('Message', "fg " + MUTED, 0),
    ],
    'textarea-sm': [
        ('Message', "fg " + MUTED, 0),
    ],
    'textarea-md': [
        ('Message', "fg " + MUTED, 0),
    ],
    'textarea-lg': [
        ('Message', "fg " + MUTED, 0),
    ],
    'textarea-with-buttons-sm': [
        (' Cancel ', "chip " + SHADE, 7),
        ('Cancel', "fg " + TEXT, 7),
        (' Send ', "chip " + TRON, 7),
    ],
    'textarea-with-tabs-md': [
        (' Write ', "chip " + FOCUSED, 1),
        ('Preview', "fg " + MUTED, 1),
        ('Markdown works here.', "fg " + MUTED, 9),
        (' Cancel ', "chip " + SHADE, 10),
        ('Cancel', "fg " + TEXT, 10),
        (' Open issue ', "chip " + TRON, 10),
        ('## Steps', "bold " + FOCUSED, 3),
    ],
}
PAGE_HINTS = globals().get("PAGE_HINTS", {})
PAGE_HINTS.update(GEN_HINTS)
PAGE_BOX_HINTS = globals().get("PAGE_BOX_HINTS", {})
PAGE_BOX_HINTS.update({'textarea-vim': [(0, FOCUSED)], 'textarea-with-buttons-sm': [(0, UNFOCUSED)], 'textarea-with-tabs-md': [(0, UNFOCUSED)]})
# --- generated end
