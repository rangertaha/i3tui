PAGE_HINTS = {}
PAGE_BAND_HINTS = {}
PAGE_FIELD_HINTS = {}
PAGE_BOX_HINTS = {}
# sizes and combinations
PAGE_HINTS['file-viewer-xs'] = [
    ('@2-17', "bold " + FOCUSED, 1),
    ('@2-3', "fg " + MUTED, 6),
    ('@2-3', "fg " + MUTED, 8),
    ('@2-3', "fg " + MUTED, 10),
    ('@1-4', "chip " + TRON, 11),
]
PAGE_BAND_HINTS['file-viewer-xs'] = [11]
PAGE_BOX_HINTS['file-viewer-xs'] = [(0, UNFOCUSED)]

PAGE_HINTS['file-viewer-sm'] = [
    ('@2-28', "bold " + FOCUSED, 1),
    ('@2-3', "fg " + MUTED, 5),
    ('@2-3', "fg " + MUTED, 6),
    ('@2-3', "fg " + MUTED, 7),
    ('@2-10', "bold " + FOCUSED, 9),
    ('@2-3', "fg " + MUTED, 10),
    ('@1-11', "chip " + TRON, 11),
]
PAGE_BAND_HINTS['file-viewer-sm'] = [11]
PAGE_BOX_HINTS['file-viewer-sm'] = [(0, UNFOCUSED)]

PAGE_HINTS['file-viewer-md'] = [
    ('@2-28', "bold " + FOCUSED, 1),
    ('@2-3', "fg " + MUTED, 5),
    ('@2-3', "fg " + MUTED, 6),
    ('@2-3', "fg " + MUTED, 7),
    ('@2-10', "bold " + FOCUSED, 9),
    ('@2-3', "fg " + MUTED, 10),
    ('@1-11', "chip " + TRON, 11),
    ('@13-19', "fg " + MUTED, 11),
    ('@88-98', "fg " + MUTED, 11),
]
PAGE_BAND_HINTS['file-viewer-md'] = [11]
PAGE_BOX_HINTS['file-viewer-md'] = [(0, UNFOCUSED)]

PAGE_HINTS['file-viewer-lg'] = [
    ('@2-28', "bold " + FOCUSED, 1),
    ('@2-3', "fg " + MUTED, 5),
    ('@2-3', "fg " + MUTED, 6),
    ('@2-3', "fg " + MUTED, 7),
    ('@2-10', "bold " + FOCUSED, 9),
    ('@2-3', "fg " + MUTED, 10),
    ('@2-17', "bold " + FOCUSED, 12),
    ('@2-3', "fg " + MUTED, 13),
    ('@1-11', "chip " + TRON, 14),
    ('@13-19', "fg " + MUTED, 14),
    ('@128-138', "fg " + MUTED, 14),
]
PAGE_BAND_HINTS['file-viewer-lg'] = [14]
PAGE_BOX_HINTS['file-viewer-lg'] = [(0, UNFOCUSED)]

PAGE_HINTS['file-viewer-text'] = [
    ('@2-5', "fg " + MUTED, 1),
    ('@7-10', "bold " + INFO, 1),
    ('@11-16', "fg " + TEXT, 1),
    ('@16-18', "fg " + TEXT, 1),
    ('@18-25', "fg " + TEXT, 1),
    ('@25-29', "fg " + TEXT, 1),
    ('@2-5', "fg " + MUTED, 2),
    ('@2-5', "fg " + MUTED, 3),
    ('@7-9', "bold " + INFO, 3),
    ('@10-14', "fg " + TEXT, 3),
    ('@14-20', "fg " + TEXT, 3),
    ('@20-26', "fg " + SCOPE, 3),
    ('@26-32', "fg " + TEXT, 3),
    ('@2-5', "fg " + MUTED, 4),
    ('@11-14', "bold " + INFO, 4),
    ('@15-18', "fg " + TEXT, 4),
    ('@18-21', "fg " + TEXT, 4),
    ('@21-24', "fg " + SCOPE, 4),
    ('@24-26', "fg " + TEXT, 4),
    ('@26-29', "fg " + TEXT, 4),
    ('@29-30', "fg " + TEXT, 4),
    ('@30-37', "fg " + OK, 4),
    ('@37-39', "fg " + TEXT, 4),
    ('@2-5', "fg " + MUTED, 5),
    ('@11-14', "fg " + TEXT, 5),
    ('@14-15', "fg " + TEXT, 5),
    ('@15-18', "fg " + TEXT, 5),
    ('@18-20', "fg " + TEXT, 5),
    ('@20-22', "fg " + TEXT, 5),
    ('@22-25', "fg " + TEXT, 5),
    ('@2-5', "fg " + MUTED, 6),
    ('@15-19', "fg " + SCOPE, 6),
    ('@19-21', "fg " + TEXT, 6),
    ('@21-24', "fg " + TEXT, 6),
    ('@24-25', "fg " + TEXT, 6),
    ('@25-39', "fg " + OK, 6),
    ('@39-41', "fg " + TEXT, 6),
    ('@41-45', "fg " + TEXT, 6),
    ('@45-47', "fg " + TEXT, 6),
    ('@2-5', "fg " + MUTED, 7),
    ('@7-13', "fg " + TEXT, 7),
    ('@2-5', "fg " + MUTED, 8),
    ('@7-8', "fg " + TEXT, 8),
    ('@1-7', "chip " + TRON, 9),
    ('@9-15', "fg " + MUTED, 9),
    ('@60-70', "fg " + MUTED, 9),
]
PAGE_BAND_HINTS['file-viewer-text'] = [9]
PAGE_BOX_HINTS['file-viewer-text'] = [(0, UNFOCUSED)]

PAGE_HINTS['file-viewer-csv'] = [
    ('@2-43', "bold " + MUTED, 1),
    ('@1-6', "chip " + TRON, 9),
    ('@8-13', "fg " + MUTED, 9),
    ('@62-70', "fg " + MUTED, 9),
]
PAGE_BAND_HINTS['file-viewer-csv'] = [(1, 34), 9]
PAGE_BOX_HINTS['file-viewer-csv'] = [(0, UNFOCUSED)]

PAGE_HINTS['file-viewer-json'] = [
    ('@2-6', "fg " + MUTED, 1),
    ('@13-14', "fg " + INFO, 2),
    ('@4-8', "fg " + MUTED, 3),
    ('@6-10', "fg " + MUTED, 4),
    ('@16-26', "fg " + OK, 5),
    ('@16-20', "fg " + INFO, 6),
    ('@6-10', "fg " + MUTED, 7),
    ('@6-10', "fg " + MUTED, 8),
    ('@1-7', "chip " + TRON, 9),
    ('@9-14', "fg " + MUTED, 9),
    ('@62-70', "fg " + MUTED, 9),
]
PAGE_BAND_HINTS['file-viewer-json'] = [9]
PAGE_BOX_HINTS['file-viewer-json'] = [(0, UNFOCUSED)]

PAGE_HINTS['file-viewer-log'] = [
    ('@1-6', "chip " + TRON, 9),
    ('@8-14', "fg " + MUTED, 9),
    ('@60-70', "fg " + MUTED, 9),
]
PAGE_BAND_HINTS['file-viewer-log'] = [9]
PAGE_BOX_HINTS['file-viewer-log'] = [(0, UNFOCUSED)]

PAGE_HINTS['file-viewer-binary'] = [
    ('@2-10', "fg " + MUTED, 1),
    ('@37-47', "fg " + MUTED, 1),
    ('@2-10', "fg " + MUTED, 2),
    ('@37-47', "fg " + MUTED, 2),
    ('@2-10', "fg " + MUTED, 3),
    ('@37-47', "fg " + MUTED, 3),
    ('@2-10', "fg " + MUTED, 4),
    ('@37-47', "fg " + MUTED, 4),
    ('@2-10', "fg " + MUTED, 5),
    ('@37-47', "fg " + MUTED, 5),
    ('@1-9', "chip " + TRON, 9),
    ('@11-30', "fg " + MUTED, 9),
    ('@62-70', "fg " + MUTED, 9),
]
PAGE_BAND_HINTS['file-viewer-binary'] = [9]
PAGE_BOX_HINTS['file-viewer-binary'] = [(0, UNFOCUSED)]

PAGE_HINTS['file-viewer-error'] = [
    ('@2-14', "fg " + MUTED, 5),
    ('@1-7', "chip " + TRON, 9),
    ('@69-70', "fg " + MUTED, 9),
]
PAGE_BAND_HINTS['file-viewer-error'] = [9]
PAGE_BOX_HINTS['file-viewer-error'] = [(0, DANGER)]

PAGE_HINTS['file-viewer-with-file-browser-lg'] = [
    ('@45-139', "chip " + BAR, 12),
    ('@46-72', "bold " + FOCUSED, 1),
    ('@46-47', "fg " + MUTED, 5),
    ('@46-47', "fg " + MUTED, 6),
    ('@46-47', "fg " + MUTED, 7),
    ('@46-54', "bold " + FOCUSED, 9),
    ('@46-47', "fg " + MUTED, 10),
    ('@2-18', "fg " + MUTED, 12),
    ('@39-42', "fg " + MUTED, 12),
    ('@45-55', "chip " + TRON, 12),
    ('@57-63', "fg " + MUTED, 12),
    ('@128-138', "fg " + MUTED, 12),
]
PAGE_BAND_HINTS['file-viewer-with-file-browser-lg'] = [12]
PAGE_BOX_HINTS['file-viewer-with-file-browser-lg'] = []

PAGE_HINTS['file-viewer-with-breadcrumb-md'] = [
    ('@1-30', "fg " + MUTED, 0),
    ('@31-70', "bold " + TEXT, 0),
    ('@2-28', "bold " + FOCUSED, 2),
    ('@2-3', "fg " + MUTED, 6),
    ('@2-3', "fg " + MUTED, 7),
    ('@2-3', "fg " + MUTED, 8),
    ('@2-10', "bold " + FOCUSED, 10),
    ('@2-3', "fg " + MUTED, 11),
    ('@1-11', "chip " + TRON, 12),
    ('@13-19', "fg " + MUTED, 12),
    ('@88-98', "fg " + MUTED, 12),
]
PAGE_BAND_HINTS['file-viewer-with-breadcrumb-md'] = [12]
PAGE_BOX_HINTS['file-viewer-with-breadcrumb-md'] = [(1, UNFOCUSED)]

