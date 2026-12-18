PAGE_HINTS = {}
PAGE_BAND_HINTS = {}
PAGE_FIELD_HINTS = {}
PAGE_BOX_HINTS = {}
# sizes and combinations
PAGE_HINTS['chrome-xs'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@7-12', "chip " + FOCUSED, 0),
    ('@27-36', "chip " + MODE, 0),
    ('@0-1', "fg " + MUTED, 7),
    ('@14-15', "chip " + TRON, 7),
]
PAGE_BAND_HINTS['chrome-xs'] = [0]
PAGE_BOX_HINTS['chrome-xs'] = [(1, 0, FOCUSED)]

PAGE_HINTS['chrome-sm'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@44-49', "fg " + MUTED, 0),
    ('@51-60', "chip " + MODE, 0),
    ('@2-3', "fg " + MUTED, 2),
    ('@0-1', "fg " + MUTED, 7),
    ('@14-15', "chip " + TRON, 7),
]
PAGE_BAND_HINTS['chrome-sm'] = [0]
PAGE_BOX_HINTS['chrome-sm'] = [(1, 0, FOCUSED), (1, 20, UNFOCUSED)]

PAGE_HINTS['chrome-md'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@84-89', "fg " + MUTED, 0),
    ('@91-100', "chip " + MODE, 0),
    ('@2-3', "fg " + MUTED, 2),
    ('@0-1', "fg " + MUTED, 7),
    ('@14-15', "chip " + TRON, 7),
]
PAGE_BAND_HINTS['chrome-md'] = [0]
PAGE_BOX_HINTS['chrome-md'] = [(1, 0, FOCUSED), (1, 30, UNFOCUSED)]

PAGE_HINTS['chrome-lg'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@124-129', "fg " + MUTED, 0),
    ('@131-140', "chip " + MODE, 0),
    ('@2-3', "fg " + MUTED, 2),
    ('@0-1', "fg " + MUTED, 7),
    ('@14-15', "chip " + TRON, 7),
]
PAGE_BAND_HINTS['chrome-lg'] = [0]
PAGE_BOX_HINTS['chrome-lg'] = [(1, 0, FOCUSED), (1, 30, UNFOCUSED), (1, 100, UNFOCUSED)]

PAGE_HINTS['chrome-leader-xs'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@7-12', "chip " + FOCUSED, 0),
    ('@27-36', "chip " + MODE, 0),
    ('@2-3', "bold " + TEXT, 4),
    ('@4-11', "fg " + INFO, 4),
    ('@2-3', "bold " + TEXT, 5),
    ('@4-11', "fg " + INFO, 5),
    ('@2-3', "bold " + TEXT, 6),
    ('@4-8', "fg " + INFO, 6),
    ('@2-3', "bold " + TEXT, 7),
    ('@2-3', "bold " + TEXT, 8),
    ('@4-13', "fg " + INFO, 8),
    ('@2-3', "bold " + TEXT, 9),
    ('@2-3', "bold " + TEXT, 10),
]
PAGE_BAND_HINTS['chrome-leader-xs'] = [0]
PAGE_BOX_HINTS['chrome-leader-xs'] = []

PAGE_HINTS['chrome-leader-sm'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@44-49', "fg " + MUTED, 0),
    ('@51-60', "chip " + MODE, 0),
    ('@2-3', "bold " + TEXT, 4),
    ('@4-11', "fg " + INFO, 4),
    ('@31-32', "bold " + TEXT, 4),
    ('@33-42', "fg " + INFO, 4),
    ('@2-3', "bold " + TEXT, 5),
    ('@4-11', "fg " + INFO, 5),
    ('@31-32', "bold " + TEXT, 5),
    ('@2-3', "bold " + TEXT, 6),
    ('@4-8', "fg " + INFO, 6),
    ('@31-32', "bold " + TEXT, 6),
    ('@2-3', "bold " + TEXT, 7),
]
PAGE_BAND_HINTS['chrome-leader-sm'] = [0]
PAGE_BOX_HINTS['chrome-leader-sm'] = []

PAGE_HINTS['chrome-leader-md'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@84-89', "fg " + MUTED, 0),
    ('@91-100', "chip " + MODE, 0),
    ('@16-17', "bold " + TEXT, 4),
    ('@18-25', "fg " + INFO, 4),
    ('@39-40', "bold " + TEXT, 4),
    ('@62-63', "bold " + TEXT, 4),
    ('@16-17', "bold " + TEXT, 5),
    ('@18-25', "fg " + INFO, 5),
    ('@39-40', "bold " + TEXT, 5),
    ('@41-50', "fg " + INFO, 5),
    ('@16-17', "bold " + TEXT, 6),
    ('@18-22', "fg " + INFO, 6),
    ('@39-40', "bold " + TEXT, 6),
    ('@16-41', "fg " + MUTED, 7),
]
PAGE_BAND_HINTS['chrome-leader-md'] = [0]
PAGE_BOX_HINTS['chrome-leader-md'] = []

PAGE_HINTS['chrome-leader-lg'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@124-129', "fg " + MUTED, 0),
    ('@131-140', "chip " + MODE, 0),
    ('@22-23', "bold " + TEXT, 4),
    ('@24-31', "fg " + INFO, 4),
    ('@46-47', "bold " + TEXT, 4),
    ('@48-52', "fg " + INFO, 4),
    ('@70-71', "bold " + TEXT, 4),
    ('@72-81', "fg " + INFO, 4),
    ('@94-95', "bold " + TEXT, 4),
    ('@22-23', "bold " + TEXT, 5),
    ('@24-31', "fg " + INFO, 5),
    ('@46-47', "bold " + TEXT, 5),
    ('@70-71', "bold " + TEXT, 5),
    ('@22-47', "fg " + MUTED, 6),
]
PAGE_BAND_HINTS['chrome-leader-lg'] = [0]
PAGE_BOX_HINTS['chrome-leader-lg'] = []

PAGE_HINTS['chrome-picker-xs'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@7-12', "chip " + FOCUSED, 0),
    ('@27-36', "chip " + MODE, 0),
    ('@2-7', "chip " + FOCUSED, 3),
    ('@9-28', "fg " + MUTED, 3),
    ('@2-3', "fg " + MUTED, 4),
    ('@7-8', "chip " + TRON, 4),
    ('@2-5', "bold " + MATCH, 5),
    ('@27-34', "fg " + MUTED, 5),
    ('@2-5', "bold " + MATCH, 6),
    ('@27-34', "fg " + MUTED, 6),
    ('@15-18', "bold " + MATCH, 7),
    ('@30-34', "fg " + MUTED, 7),
    ('@16-19', "bold " + MATCH, 8),
    ('@30-34', "fg " + MUTED, 8),
    ('@2-5', "bold " + MATCH, 9),
    ('@29-34', "fg " + MUTED, 9),
]
PAGE_BAND_HINTS['chrome-picker-xs'] = [0, 3]
PAGE_FIELD_HINTS['chrome-picker-xs'] = [3]
PAGE_BOX_HINTS['chrome-picker-xs'] = []

PAGE_HINTS['chrome-picker-md'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@84-89', "fg " + MUTED, 0),
    ('@91-100', "chip " + MODE, 0),
    ('@16-21', "chip " + FOCUSED, 3),
    ('@23-58', "fg " + MUTED, 3),
    ('@16-17', "fg " + MUTED, 4),
    ('@21-22', "chip " + TRON, 4),
    ('@16-19', "bold " + MATCH, 5),
    ('@77-84', "fg " + MUTED, 5),
    ('@16-19', "bold " + MATCH, 6),
    ('@77-84', "fg " + MUTED, 6),
    ('@29-32', "bold " + MATCH, 7),
    ('@80-84', "fg " + MUTED, 7),
    ('@30-33', "bold " + MATCH, 8),
    ('@80-84', "fg " + MUTED, 8),
    ('@16-19', "bold " + MATCH, 9),
    ('@79-84', "fg " + MUTED, 9),
    ('@53-84', "fg " + MUTED, 10),
]
PAGE_BAND_HINTS['chrome-picker-md'] = [0, 3]
PAGE_FIELD_HINTS['chrome-picker-md'] = [3]
PAGE_BOX_HINTS['chrome-picker-md'] = []

PAGE_HINTS['chrome-menu'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@56-61', "fg " + MUTED, 0),
    ('@63-72', "chip " + MODE, 0),
    ('@25-26', "fg " + MUTED, 2),
    ('@49-58', "fg " + MUTED, 2),
    ('@25-26', "fg " + MUTED, 3),
    ('@49-58', "fg " + MUTED, 3),
    ('@25-26', "fg " + MUTED, 4),
    ('@49-58', "fg " + MUTED, 4),
    ('@25-26', "fg " + MUTED, 5),
    ('@49-58', "fg " + MUTED, 5),
    ('@25-26', "fg " + MUTED, 6),
    ('@49-58', "fg " + MUTED, 6),
    ('@2-10', "fg " + MUTED, 8),
]
PAGE_BAND_HINTS['chrome-menu'] = [0]
PAGE_BOX_HINTS['chrome-menu'] = []

PAGE_HINTS['chrome-help'] = [
    ('@2-3', "fg " + MUTED, 1),
    ('@7-8', "chip " + TRON, 1),
    ('@62-70', "fg " + MUTED, 1),
    ('@2-15', "bold " + TEXT, 3),
    ('@15-18', "bold " + MATCH, 3),
    ('@64-70', "fg " + MUTED, 3),
    ('@2-15', "bold " + TEXT, 4),
    ('@15-18', "bold " + MATCH, 4),
    ('@64-70', "fg " + MUTED, 4),
    ('@2-15', "bold " + TEXT, 5),
    ('@64-70', "fg " + MUTED, 5),
    ('@2-15', "bold " + TEXT, 6),
    ('@64-70', "fg " + MUTED, 6),
    ('@2-15', "bold " + TEXT, 7),
    ('@64-70', "fg " + MUTED, 7),
    ('@2-15', "bold " + TEXT, 8),
    ('@62-70', "fg " + MUTED, 8),
]
PAGE_BAND_HINTS['chrome-help'] = [1]
PAGE_FIELD_HINTS['chrome-help'] = [1]
PAGE_BOX_HINTS['chrome-help'] = [(0, FOCUSED)]

PAGE_HINTS['chrome-settings'] = [
    ('@2-17', "bold " + MUTED, 1),
    ('@2-14', "bold " + MUTED, 6),
    ('@16-23', "fg " + TEXT, 7),
    ('@16-23', "fg " + MUTED, 8),
    ('@16-23', "bold " + FOCUSED, 9),
    ('@16-23', "fg " + TRON, 10),
]
PAGE_BOX_HINTS['chrome-settings'] = [(0, FOCUSED)]

PAGE_HINTS['chrome-map'] = [
    ('@2-3', "fg " + MUTED, 1),
    ('@36-42', "bold " + TEXT, 1),
    ('@44-55', "fg " + MUTED, 1),
    ('@4-5', "fg " + MUTED, 2),
    ('@2-3', "fg " + MUTED, 5),
    ('@4-5', "fg " + MUTED, 6),
]
PAGE_BOX_HINTS['chrome-map'] = []

PAGE_HINTS['chrome-with-editor-and-terminal-lg'] = [
    ('@41-139', "chip " + BAR, 6),
    ('@1-5', "fg " + MUTED, 0),
    ('@124-129', "fg " + MUTED, 0),
    ('@131-140', "chip " + MODE, 0),
    ('@42-45', "fg " + MUTED, 2),
    ('@47-49', "bold " + INFO, 2),
    ('@50-54', "fg " + TEXT, 2),
    ('@54-60', "fg " + TEXT, 2),
    ('@60-66', "fg " + SCOPE, 2),
    ('@66-72', "fg " + TEXT, 2),
    ('@42-45', "fg " + MUTED, 3),
    ('@51-54', "bold " + INFO, 3),
    ('@55-58', "fg " + TEXT, 3),
    ('@58-61', "fg " + TEXT, 3),
    ('@61-64', "fg " + SCOPE, 3),
    ('@64-66', "fg " + TEXT, 3),
    ('@66-69', "fg " + TEXT, 3),
    ('@69-70', "fg " + TEXT, 3),
    ('@70-77', "fg " + OK, 3),
    ('@77-79', "fg " + TEXT, 3),
    ('@2-9', "chip " + TEXT, 4),
    ('@42-45', "fg " + MUTED, 4),
    ('@51-54', "fg " + TEXT, 4),
    ('@54-55', "fg " + TEXT, 4),
    ('@55-58', "fg " + TEXT, 4),
    ('@58-60', "fg " + TEXT, 4),
    ('@60-62', "fg " + TEXT, 4),
    ('@62-65', "fg " + TEXT, 4),
    ('@42-45', "fg " + MUTED, 5),
    ('@55-59', "fg " + SCOPE, 5),
    ('@59-61', "fg " + TEXT, 5),
    ('@61-64', "fg " + TEXT, 5),
    ('@64-65', "fg " + TEXT, 5),
    ('@65-79', "fg " + OK, 5),
    ('@79-81', "fg " + TEXT, 5),
    ('@81-85', "fg " + TEXT, 5),
    ('@85-87', "fg " + TEXT, 5),
    ('@41-49', "chip " + MODE, 6),
    ('@50-61', "bold " + TEXT, 6),
    ('@62-63', "bold " + WARNING, 6),
    ('@65-69', "fg " + MUTED, 6),
    ('@128-138', "fg " + MUTED, 6),
    ('@43-46', "bold " + TEXT, 8),
    ('@48-64', "fg " + MUTED, 8),
    ('@127-137', "chip " + MODE, 8),
    ('@42-43', "bold " + FOCUSED, 9),
    ('@45-53', "bold " + OK, 10),
    ('@55-58', "bold " + OK, 11),
    ('@2-18', "fg " + MUTED, 12),
    ('@35-38', "fg " + MUTED, 12),
    ('@42-43', "bold " + FOCUSED, 12),
    ('@44-45', "chip " + TRON, 12),
    ('@1-2', "fg " + MUTED, 14),
    ('@2-3', "chip " + TRON, 14),
]
PAGE_BAND_HINTS['chrome-with-editor-and-terminal-lg'] = [0, 12]
PAGE_BOX_HINTS['chrome-with-editor-and-terminal-lg'] = []

PAGE_HINTS['chrome-with-table-sm'] = [
    ('@1-5', "fg " + MUTED, 0),
    ('@44-49', "fg " + MUTED, 0),
    ('@51-60', "chip " + MODE, 0),
    ('@2-37', "bold " + MUTED, 2),
    ('@2-3', "bold " + TEXT, 9),
    ('@4-11', "fg " + INFO, 9),
    ('@31-32', "bold " + TEXT, 9),
    ('@33-42', "fg " + INFO, 9),
    ('@2-3', "bold " + TEXT, 10),
    ('@4-11', "fg " + INFO, 10),
    ('@31-32', "bold " + TEXT, 10),
    ('@2-3', "bold " + TEXT, 11),
    ('@4-8', "fg " + INFO, 11),
    ('@31-32', "bold " + TEXT, 11),
    ('@2-3', "bold " + TEXT, 12),
]
PAGE_BAND_HINTS['chrome-with-table-sm'] = [0]
PAGE_BOX_HINTS['chrome-with-table-sm'] = []

