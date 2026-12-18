SHADE = "#1c2b33"
DIM = "#3a4a52"
STRIPE = "#1f5560"
STRIPE = "#1f5560"
PAGE_HINTS = {}
# --- pictures (generated) ---
SHADE = "#1c2b33"
DIM = "#3a4a52"
STRIPE = "#1f5560"
PAGE_HINTS.update({
    'placeholder': [],
    'placeholder-xs': [],
    'placeholder-sm': [],
    'placeholder-md': [],
    'placeholder-lg': [],
    'placeholder-with-card-sm': [
        ('@1-59', "fg " + MUTED, 5),
        ('@2-3', "fg " + TRON, 5)],
    'placeholder-with-tabs-md': [
        ('@1-99', "fg " + MUTED, 1),
        (' Processes ', "chip " + TRON, 1)],
    'placeholder-with-list-group-tall-xs': [
        ('@1-35', "fg " + MUTED, 9),
        ('@2-3', "fg " + TRON, 9)],
})
PAGE_BAND_HINTS = {
    'placeholder-with-card-sm': [5],
    'placeholder-with-tabs-md': [1],
    'placeholder-with-list-group-tall-xs': [9],
}
try:
    PAGE_BOX_HINTS
except NameError:
    PAGE_BOX_HINTS = {}
PAGE_BOX_HINTS.update({
    'placeholder': [(0, UNFOCUSED)],
    'placeholder-xs': [(0, UNFOCUSED)],
    'placeholder-sm': [(0, UNFOCUSED)],
    'placeholder-md': [(0, UNFOCUSED)],
    'placeholder-lg': [(0, UNFOCUSED)],
    'placeholder-with-card-sm': [(0, TRON)],
    'placeholder-with-tabs-md': [(0, UNFOCUSED)],
    'placeholder-with-list-group-tall-xs': [(0, TRON)],
})
