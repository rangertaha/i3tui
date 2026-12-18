PAGE_HINTS = {
    "select": [("bo", "bold " + MATCH, 3), ("bo", "bold " + MATCH, 4), ("_", "chip " + TRON, 2), ("_", "fg " + TRON, 2),
               ("2 / 5", "fg " + MUTED, 2), ("Theme", "fg " + MUTED, 0)],
    "select-open": [("_", "chip " + TRON, 2), ("_", "fg " + TRON, 2), ("5 / 5", "fg " + MUTED, 2), ("Theme", "fg " + MUTED, 0)],
    "select-closed": [("▾", "fg " + MUTED, 2), ("Theme", "fg " + MUTED, 0)],
}
PAGE_BAND_HINTS = {"select": [2], "select-open": [2]}
PAGE_FIELD_HINTS = {"select": [2], "select-open": [2]}
# --- generated begin
SHADE = "#1c2b33"
DIM = "#3a4a52"
GEN_HINTS = {
    'select-xs': [
        ('_', "chip " + TRON, 1),
        ('_', "fg " + TRON, 1),
        ('5 / 5', "fg " + MUTED, 1),
        ('Theme', "fg " + MUTED, 1),
    ],
    'select-sm': [
        ('Theme', "fg " + MUTED, 0),
        ('bo', "bold " + MATCH, 2),
        ('_', "chip " + TRON, 2),
        ('_', "fg " + TRON, 2),
        ('2 / 5', "fg " + MUTED, 2),
        ('bo', "bold " + MATCH, 3),
        ('bo', "bold " + MATCH, 4),
    ],
    'select-md': [
        ('Theme', "fg " + MUTED, 0),
        ('Changes apply as you move.', "fg " + MUTED, 0),
        ('bo', "bold " + MATCH, 2),
        ('_', "chip " + TRON, 2),
        ('_', "fg " + TRON, 2),
        ('2 / 5', "fg " + MUTED, 2),
        ('bo', "bold " + MATCH, 3),
        ('bo', "bold " + MATCH, 4),
    ],
    'select-lg': [
        ('Theme', "fg " + MUTED, 0),
        ('Changes apply as you move.', "fg " + MUTED, 0),
        ('_', "chip " + TRON, 2),
        ('_', "fg " + TRON, 2),
        ('5 / 5', "fg " + MUTED, 2),
    ],
    'select-multi': [
        ('Regions', "fg " + MUTED, 0),
        ('_', "chip " + TRON, 2),
        ('_', "fg " + TRON, 2),
        ('3 chosen', "fg " + MUTED, 2),
    ],
    'select-above': [
        ('Theme', "fg " + MUTED, 0),
        ('bo', "bold " + MATCH, 2),
        ('bo', "bold " + MATCH, 3),
        ('bo', "bold " + MATCH, 4),
        ('_', "chip " + TRON, 4),
        ('_', "fg " + TRON, 4),
        ('2 / 5', "fg " + MUTED, 4),
    ],
    'select-empty': [
        ('Theme', "fg " + MUTED, 0),
        ('_', "chip " + TRON, 2),
        ('_', "fg " + TRON, 2),
        ('0 / 5', "fg " + MUTED, 2),
        ('No option matches.', "fg " + MUTED, 3),
    ],
    'select-with-modal-md': [
        ('@0-100', "fg " + DIM, 0),
        ('@0-20', "fg " + DIM, 1),
        ('@80-100', "fg " + DIM, 1),
        ('@0-20', "fg " + DIM, 2),
        ('@80-100', "fg " + DIM, 2),
        ('@0-20', "fg " + DIM, 3),
        ('@80-100', "fg " + DIM, 3),
        ('@0-20', "fg " + DIM, 4),
        ('@80-100', "fg " + DIM, 4),
        ('@0-20', "fg " + DIM, 5),
        ('@80-100', "fg " + DIM, 5),
        ('@0-20', "fg " + DIM, 6),
        ('@80-100', "fg " + DIM, 6),
        ('@0-20', "fg " + DIM, 7),
        ('@80-100', "fg " + DIM, 7),
        ('@0-20', "fg " + DIM, 8),
        ('@80-100', "fg " + DIM, 8),
        ('@0-20', "fg " + DIM, 9),
        ('@80-100', "fg " + DIM, 9),
        ('@0-20', "fg " + DIM, 10),
        ('@80-100', "fg " + DIM, 10),
        ('@0-20', "fg " + DIM, 11),
        ('@80-100', "fg " + DIM, 11),
        ('@0-20', "fg " + DIM, 12),
        ('@80-100', "fg " + DIM, 12),
        ('@0-20', "fg " + DIM, 13),
        ('@80-100', "fg " + DIM, 13),
        ('@0-20', "fg " + DIM, 14),
        ('@80-100', "fg " + DIM, 14),
        ('Name', "fg " + MUTED, 2),
        ('Region', "fg " + MUTED, 6),
        (' Cancel ', "chip " + SHADE, 13),
        ('Cancel', "fg " + TEXT, 13),
        (' Move ', "chip " + TRON, 13),
        ('@24-78', "chip " + FIELD, 8),
        ('eu', "bold " + MATCH, 8),
        ('_', "chip " + TRON, 8),
        ('_', "fg " + TRON, 8),
        ('2 / 5', "fg " + MUTED, 8),
        ('eu', "bold " + MATCH, 9),
        ('eu', "bold " + MATCH, 10),
    ],
    'select-with-pagination-sm': [
        ('@3-57', "chip " + BAR, 1),
        ('@3-57', "fg " + MUTED, 1),
        ('rows per page', "fg " + MUTED, 7),
    ],
}
PAGE_HINTS = globals().get("PAGE_HINTS", {})
PAGE_HINTS.update(GEN_HINTS)
PAGE_BAND_HINTS = globals().get("PAGE_BAND_HINTS", {})
PAGE_BAND_HINTS.update({'select-xs': [1], 'select-sm': [2], 'select-md': [2], 'select-lg': [2], 'select-multi': [2], 'select-above': [4], 'select-empty': [2]})
PAGE_BOX_HINTS = globals().get("PAGE_BOX_HINTS", {})
PAGE_BOX_HINTS.update({'select-xs': [(0, FOCUSED)], 'select-sm': [(1, FOCUSED)], 'select-md': [(1, FOCUSED)], 'select-lg': [(1, FOCUSED)], 'select-multi': [(1, FOCUSED)], 'select-above': [(1, FOCUSED)], 'select-empty': [(1, FOCUSED)], 'select-with-modal-md': [(1, FOCUSED)], 'select-with-pagination-sm': [(0, UNFOCUSED)]})
PAGE_FIELD_HINTS = globals().get("PAGE_FIELD_HINTS", {})
PAGE_FIELD_HINTS.update({'select-xs': [1], 'select-sm': [2], 'select-md': [2], 'select-lg': [2], 'select-multi': [2], 'select-above': [4], 'select-empty': [2]})
# --- generated end
