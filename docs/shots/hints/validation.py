
# --- generated begin
SHADE = "#1c2b33"
DIM = "#3a4a52"
GEN_HINTS = {
    'validation-states': [
        ('Name', "fg " + MUTED, 0),
        ('OK', "bold " + OK, 0),
        ('Email', "fg " + MUTED, 4),
        ("That doesn't look like an email address.", "fg " + DANGER, 8),
        ('Username', "fg " + MUTED, 9),
        ("Checking that it's free…", "fg " + MUTED, 13),
    ],
    'validation-xs': [
        ("That doesn't look like an email", "fg " + DANGER, 4),
        ('address.', "fg " + DANGER, 5),
        ('OK', "bold " + OK, 6),
        ('Email', "fg " + MUTED, 1),
        ('Port', "fg " + MUTED, 6),
    ],
    'validation-sm': [
        ('Email', "fg " + MUTED, 1),
        ("That doesn't look like an email address.", "fg " + DANGER, 5),
        ('Port', "fg " + MUTED, 6),
        ('OK', "bold " + OK, 6),
    ],
    'validation-md': [
        ('Email', "fg " + MUTED, 2),
        ("That doesn't look like an email address.", "fg " + DANGER, 4),
        ('Port', "fg " + MUTED, 6),
        ('OK', "bold " + OK, 6),
    ],
    'validation-lg': [
        ('Email', "fg " + MUTED, 2),
        ("That doesn't look like an email address.", "fg " + DANGER, 4),
        ('Port', "fg " + MUTED, 6),
        ('OK', "bold " + OK, 6),
    ],
    'validation-with-alert-sm': [
        ('ERROR', "bold " + DANGER, 1),
        ('Name', "fg " + MUTED, 3),
        ('This is needed.', "fg " + DANGER, 7),
        ('Port', "fg " + MUTED, 8),
        ('Use a number from 1 to 65535.', "fg " + DANGER, 12),
        (' Cancel ', "chip " + SHADE, 14),
        ('Cancel', "fg " + TEXT, 14),
        (' Save ', "chip " + TRON, 14),
    ],
    'validation-with-toast-md': [
        ('Name', "fg " + MUTED, 1),
        ('This is needed.', "fg " + DANGER, 5),
        ('Port', "fg " + MUTED, 6),
        ('Use a number from 1 to 65535.', "fg " + DANGER, 10),
        (' Cancel ', "chip " + SHADE, 12),
        ('Cancel', "fg " + TEXT, 12),
        (' Save ', "chip " + TRON, 12),
        ('2 fields', "bold " + DANGER, 2),
    ],
}
PAGE_HINTS = globals().get("PAGE_HINTS", {})
PAGE_HINTS.update(GEN_HINTS)
PAGE_BOX_HINTS = globals().get("PAGE_BOX_HINTS", {})
PAGE_BOX_HINTS.update({'validation-states': [(1, OK), (5, DANGER), (9, UNFOCUSED)], 'validation-xs': [(0, UNFOCUSED), (1, DANGER), (6, OK)], 'validation-sm': [(0, UNFOCUSED), (2, DANGER), (7, OK)], 'validation-md': [(0, UNFOCUSED), (1, DANGER), (5, OK)], 'validation-lg': [(0, UNFOCUSED), (1, DANGER), (5, OK)], 'validation-with-alert-sm': [(0, UNFOCUSED), (4, DANGER), (9, DANGER)], 'validation-with-toast-md': [(0, UNFOCUSED), (2, DANGER), (7, DANGER), (1, DANGER)]})
# --- generated end
