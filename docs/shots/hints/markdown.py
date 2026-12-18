PAGE_HINTS = {}
PAGE_BAND_HINTS = {}
PAGE_FIELD_HINTS = {}
PAGE_BOX_HINTS = {}
# sizes and combinations
PAGE_HINTS['markdown-xs'] = [
    ('@2-11', "bold " + FOCUSED, 1),
    ('@4-19', "fg " + WARNING, 5),
    ('@2-3', "fg " + MUTED, 7),
    ('@2-3', "fg " + MUTED, 8),
    ('@2-8', "bold " + FOCUSED, 10),
    ('@2-13', "fg " + INFO, 14),
]
PAGE_BOX_HINTS['markdown-xs'] = [(0, UNFOCUSED)]

PAGE_HINTS['markdown-sm'] = [
    ('@2-11', "bold " + FOCUSED, 1),
    ('@4-19', "fg " + WARNING, 5),
    ('@2-3', "fg " + MUTED, 7),
    ('@2-3', "fg " + MUTED, 8),
    ('@2-8', "bold " + FOCUSED, 10),
    ('@2-13', "fg " + INFO, 13),
]
PAGE_BOX_HINTS['markdown-sm'] = [(0, UNFOCUSED)]

PAGE_HINTS['markdown-md'] = [
    ('@2-11', "bold " + FOCUSED, 1),
    ('@4-19', "fg " + WARNING, 5),
    ('@2-3', "fg " + MUTED, 7),
    ('@2-3', "fg " + MUTED, 8),
    ('@2-8', "bold " + FOCUSED, 10),
    ('@55-66', "fg " + INFO, 12),
    ('@2-10', "bold " + FOCUSED, 15),
    ('@2-43', "bold " + MUTED, 17),
]
PAGE_BAND_HINTS['markdown-md'] = [(17, 36)]
PAGE_BOX_HINTS['markdown-md'] = [(0, UNFOCUSED)]

PAGE_HINTS['markdown-lg'] = [
    ('@2-11', "bold " + FOCUSED, 1),
    ('@111-118', "bold " + MUTED, 1),
    ('@111-118', "bold " + FOCUSED, 3),
    ('@4-19', "fg " + WARNING, 5),
    ('@2-3', "fg " + MUTED, 7),
    ('@2-3', "fg " + MUTED, 8),
    ('@2-8', "bold " + FOCUSED, 10),
    ('@55-66', "fg " + INFO, 12),
    ('@2-10', "bold " + FOCUSED, 15),
    ('@2-43', "bold " + MUTED, 17),
]
PAGE_BAND_HINTS['markdown-lg'] = [(17, 36)]
PAGE_BOX_HINTS['markdown-lg'] = [(0, UNFOCUSED)]

PAGE_HINTS['markdown-table'] = [
    ('@2-10', "bold " + FOCUSED, 1),
    ('@2-68', "bold " + MUTED, 3),
    ('@68-69', "fg " + MUTED, 3),
    ('@68-69', "fg " + MUTED, 4),
    ('@68-69', "fg " + MUTED, 5),
    ('@68-69', "fg " + MUTED, 6),
    ('@68-69', "fg " + MUTED, 7),
    ('@2-35', "fg " + TRON, 9),
    ('@35-70', "fg " + MUTED, 9),
]
PAGE_BAND_HINTS['markdown-table'] = [(4, 68)]
PAGE_BOX_HINTS['markdown-table'] = [(0, UNFOCUSED)]

PAGE_HINTS['markdown-search'] = [
    ('@2-11', "bold " + FOCUSED, 1),
    ('@4-9', "bold " + MATCH, 5),
    ('@9-19', "fg " + WARNING, 5),
    ('@2-3', "fg " + MUTED, 7),
    ('@2-3', "fg " + MUTED, 8),
    ('@2-8', "bold " + FOCUSED, 10),
    ('@44-49', "bold " + MATCH, 12),
    ('@27-32', "bold " + MATCH, 13),
    ('@2-3', "fg " + MUTED, 14),
    ('@9-10', "chip " + TRON, 14),
    ('@55-68', "fg " + MUTED, 14),
]
PAGE_BAND_HINTS['markdown-search'] = [14]
PAGE_FIELD_HINTS['markdown-search'] = [14]
PAGE_BOX_HINTS['markdown-search'] = [(0, FOCUSED)]

PAGE_HINTS['markdown-with-file-browser-md'] = [
    ('@38-45', "bold " + FOCUSED, 1),
    ('@38-48', "bold " + FOCUSED, 7),
    ('@40-55', "fg " + WARNING, 9),
    ('@38-39', "fg " + MUTED, 11),
    ('@2-18', "fg " + MUTED, 12),
    ('@31-34', "fg " + MUTED, 12),
]
PAGE_BAND_HINTS['markdown-with-file-browser-md'] = [12]
PAGE_BOX_HINTS['markdown-with-file-browser-md'] = []

PAGE_HINTS['markdown-with-breadcrumb-sm'] = [
    ('@1-30', "fg " + MUTED, 0),
    ('@31-40', "bold " + TEXT, 0),
    ('@2-9', "bold " + FOCUSED, 2),
    ('@2-12', "bold " + FOCUSED, 8),
    ('@4-19', "fg " + WARNING, 10),
]
PAGE_BOX_HINTS['markdown-with-breadcrumb-sm'] = [(1, UNFOCUSED)]

