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
# --- tron panels begin
PAGE_HINTS = globals().get("PAGE_HINTS", {})
PAGE_BAND_HINTS = globals().get("PAGE_BAND_HINTS", {})
PAGE_FIELD_HINTS = globals().get("PAGE_FIELD_HINTS", {})
PAGE_BOX_HINTS = globals().get("PAGE_BOX_HINTS", {})
PAGE_PANEL_HINTS = globals().get("PAGE_PANEL_HINTS", {})
DARK = "#33454d"
SHADE = "#1c2b33"
PAGE_HINTS['select-open'] = [
    ("Theme", "fg " + MUTED, 0),
    ("_", "chip " + TRON, 2),
    ("_", "fg " + TRON, 2),
    ("5 / 5", "fg " + MUTED, 2),
    ("@0-32", "bold " + GLOW, 4),
]
PAGE_BAND_HINTS['select-open'] = [2]
PAGE_FIELD_HINTS['select-open'] = [2]
PAGE_BOX_HINTS['select-open'] = [(1, FOCUSED)]
PAGE_PANEL_HINTS['select-open'] = [{'at': (4, 0, 9, 32), 'selected': [4]}]
PAGE_HINTS['select-multi'] = [
    ("Regions", "fg " + MUTED, 0),
    ("_", "chip " + TRON, 2),
    ("_", "fg " + TRON, 2),
    ("3 chosen", "fg " + MUTED, 2),
    ("@6-32", "bold " + GLOW, 5),
]
PAGE_BAND_HINTS['select-multi'] = [2]
PAGE_FIELD_HINTS['select-multi'] = [2]
PAGE_BOX_HINTS['select-multi'] = [(1, FOCUSED)]
PAGE_PANEL_HINTS['select-multi'] = [{'at': (4, 0, 8, 32), 'selected': [5]}]
PAGE_HINTS['select-empty'] = [
    ("Theme", "fg " + MUTED, 0),
    ("_", "chip " + TRON, 2),
    ("_", "fg " + TRON, 2),
    ("0 / 5", "fg " + MUTED, 2),
    ("@0-32", "fg " + MUTED, 4),
]
PAGE_BAND_HINTS['select-empty'] = [2]
PAGE_FIELD_HINTS['select-empty'] = [2]
PAGE_BOX_HINTS['select-empty'] = [(1, FOCUSED)]
PAGE_PANEL_HINTS['select-empty'] = [{'at': (4, 0, 5, 32), 'selected': []}]
PAGE_HINTS['select-above'] = [
    ("@0-32", "bold " + GLOW, 1),
    ("bo", "bold " + MATCH, 0),
    ("bo", "bold " + MATCH, 1),
    ("bo", "bold " + MATCH, 3),
    ("_", "chip " + TRON, 3),
    ("_", "fg " + TRON, 3),
    ("2 / 5", "fg " + MUTED, 3),
]
PAGE_BAND_HINTS['select-above'] = [3]
PAGE_FIELD_HINTS['select-above'] = [3]
PAGE_BOX_HINTS['select-above'] = [(2, FOCUSED)]
PAGE_PANEL_HINTS['select-above'] = [{'at': (0, 0, 2, 32), 'selected': [1]}]
PAGE_HINTS['select-xs'] = [
    ("Theme", "bold " + GLOW, 0),
    ("@1-35", "chip " + FIELD, 1),
    ("@1-35", "fg " + TEXT, 1),
    ("_", "chip " + TRON, 1),
    ("_", "fg " + TRON, 1),
    ("5 / 5", "fg " + MUTED, 1),
    ("@0-36", "bold " + GLOW, 2),
]
PAGE_BAND_HINTS['select-xs'] = []
PAGE_FIELD_HINTS['select-xs'] = []
PAGE_BOX_HINTS['select-xs'] = []
PAGE_PANEL_HINTS['select-xs'] = [{'at': (0, 0, 7, 36), 'selected': [2]}]
PAGE_HINTS['select-sm'] = [
    ("Theme", "fg " + MUTED, 0),
    ("bo", "bold " + MATCH, 2),
    ("_", "chip " + TRON, 2),
    ("_", "fg " + TRON, 2),
    ("2 / 5", "fg " + MUTED, 2),
    ("@0-60", "bold " + GLOW, 4),
    ("bo", "bold " + MATCH, 4),
    ("bo", "bold " + MATCH, 5),
]
PAGE_BAND_HINTS['select-sm'] = [2]
PAGE_FIELD_HINTS['select-sm'] = [2]
PAGE_BOX_HINTS['select-sm'] = [(1, FOCUSED)]
PAGE_PANEL_HINTS['select-sm'] = [{'at': (4, 0, 6, 60), 'selected': [4]}]
PAGE_HINTS['select-md'] = [
    ("Theme", "fg " + MUTED, 0),
    ("Changes apply as you move.", "fg " + MUTED, 0),
    ("bo", "bold " + MATCH, 2),
    ("_", "chip " + TRON, 2),
    ("_", "fg " + TRON, 2),
    ("2 / 5", "fg " + MUTED, 2),
    ("@0-40", "bold " + GLOW, 4),
    ("bo", "bold " + MATCH, 4),
    ("bo", "bold " + MATCH, 5),
]
PAGE_BAND_HINTS['select-md'] = [2]
PAGE_FIELD_HINTS['select-md'] = [2]
PAGE_BOX_HINTS['select-md'] = [(1, FOCUSED)]
PAGE_PANEL_HINTS['select-md'] = [{'at': (4, 0, 6, 40), 'selected': [4]}]
PAGE_HINTS['select-lg'] = [
    ("Theme", "fg " + MUTED, 0),
    ("Changes apply as you move.", "fg " + MUTED, 0),
    ("_", "chip " + TRON, 2),
    ("_", "fg " + TRON, 2),
    ("5 / 5", "fg " + MUTED, 2),
    ("@0-40", "bold " + GLOW, 4),
]
PAGE_BAND_HINTS['select-lg'] = [2]
PAGE_FIELD_HINTS['select-lg'] = [2]
PAGE_BOX_HINTS['select-lg'] = [(1, FOCUSED)]
PAGE_PANEL_HINTS['select-lg'] = [{'at': (4, 0, 9, 40), 'selected': [4]}]
PAGE_HINTS['select-with-modal-md'] = [
    ("@0-100", "fg " + DARK, 0),
    ("@0-20", "fg " + DARK, 1),
    ("@80-100", "fg " + DARK, 1),
    ("@0-20", "fg " + DARK, 2),
    ("@80-100", "fg " + DARK, 2),
    ("@0-20", "fg " + DARK, 3),
    ("@80-100", "fg " + DARK, 3),
    ("@0-20", "fg " + DARK, 4),
    ("@80-100", "fg " + DARK, 4),
    ("@0-20", "fg " + DARK, 5),
    ("@80-100", "fg " + DARK, 5),
    ("@0-20", "fg " + DARK, 6),
    ("@80-100", "fg " + DARK, 6),
    ("@0-20", "fg " + DARK, 7),
    ("@80-100", "fg " + DARK, 7),
    ("@0-20", "fg " + DARK, 8),
    ("@80-100", "fg " + DARK, 8),
    ("@0-20", "fg " + DARK, 9),
    ("@80-100", "fg " + DARK, 9),
    ("@0-20", "fg " + DARK, 10),
    ("@80-100", "fg " + DARK, 10),
    ("@0-20", "fg " + DARK, 11),
    ("@80-100", "fg " + DARK, 11),
    ("@0-20", "fg " + DARK, 12),
    ("@80-100", "fg " + DARK, 12),
    ("@0-20", "fg " + DARK, 13),
    ("@80-100", "fg " + DARK, 13),
    ("@0-20", "fg " + DARK, 14),
    ("@80-100", "fg " + DARK, 14),
    ("Move server", "bold " + GLOW, 1),
    ("Name", "fg " + MUTED, 2),
    ("Region", "fg " + MUTED, 6),
    ("@23-77", "chip " + FIELD, 8),
    ("@23-77", "fg " + TEXT, 8),
    ("eu", "bold " + MATCH, 8),
    ("_", "chip " + TRON, 8),
    ("_", "fg " + TRON, 8),
    ("2 / 5", "fg " + MUTED, 8),
    ("@22-78", "bold " + GLOW, 10),
    ("eu", "bold " + MATCH, 10),
    ("eu", "bold " + MATCH, 11),
    (" Cancel ", "chip " + SHADE, 13),
    ("Cancel", "fg " + TEXT, 13),
    (" Move ", "chip " + TRON, 13),
]
PAGE_BAND_HINTS['select-with-modal-md'] = []
PAGE_FIELD_HINTS['select-with-modal-md'] = []
PAGE_BOX_HINTS['select-with-modal-md'] = [(3, UNFOCUSED), (7, FOCUSED)]
PAGE_PANEL_HINTS['select-with-modal-md'] = [{'at': (1, 20, 15, 80), 'selected': []}, {'at': (10, 22, 12, 78), 'selected': [10], 'fill': '#0a1f27'}]
