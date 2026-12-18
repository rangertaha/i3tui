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
    'spinner-variants': [
        ('@0-1', "fg " + TRON, 0),
        ('@0-1', "fg " + MUTED, 1),
        ('@0-1', "fg " + OK, 2),
        ('@0-1', "fg " + DANGER, 3),
        ('@0-1', "fg " + WARNING, 4),
        ('@0-1', "fg " + INFO, 5)],
    'spinner-styles': [
        ('Braille', "fg " + MUTED, 0),
        ('@9-28', "fg " + TRON, 0),
        ('Line', "fg " + MUTED, 1),
        ('@9-16', "fg " + TRON, 1),
        ('Dots', "fg " + MUTED, 2),
        ('@9-24', "fg " + TRON, 2)],
    'spinner-xs': [
        ('@1-35', "fg " + TEXT, 4),
        ('@2-3', "fg " + TRON, 4)],
    'spinner-md': [
        ('@1-99', "fg " + TEXT, 4),
        ('@2-3', "fg " + TRON, 4)],
    'spinner-with-button-xs': [
        (' ⠋ Creating ', "chip " + TRON, 6),
        (' Cancel ', "chip " + SHADE, 6),
        ('Cancel', "fg " + MUTED, 6)],
    'spinner-with-card-md': [
        ('2 ahead', "fg " + MUTED, 2),
        ('1 behind', "fg " + MUTED, 3),
        ('up to date', "fg " + MUTED, 4),
        ('@1-99', "fg " + MUTED, 5),
        ('@2-3', "fg " + TRON, 5),
        ('@4-20', "fg " + TEXT, 5)],
    'spinner-with-modal-lg': [
        ('@0-140', "fg " + DIM, 0),
        ('@0-140', "fg " + DIM, 1),
        ('@0-40', "fg " + DIM, 2),
        ('@100-140', "fg " + DIM, 2),
        ('@0-40', "fg " + DIM, 3),
        ('@100-140', "fg " + DIM, 3),
        ('@0-40', "fg " + DIM, 4),
        ('@100-140', "fg " + DIM, 4),
        ('@0-40', "fg " + DIM, 5),
        ('@100-140', "fg " + DIM, 5),
        ('@0-40', "fg " + DIM, 6),
        ('@100-140', "fg " + DIM, 6),
        ('@0-40', "fg " + DIM, 7),
        ('@100-140', "fg " + DIM, 7),
        ('@0-40', "fg " + DIM, 8),
        ('@100-140', "fg " + DIM, 8),
        ('@0-140', "fg " + DIM, 9),
        ('@0-140', "fg " + DIM, 10),
        ('@42-43', "fg " + TRON, 4),
        ('@41-99', "chip " + SHADE, 5),
        ('@41-99', "fg " + TEXT, 5),
        ('@78-99', "chip " + SHADE, 5),
        ('@78-99', "fg " + TEXT, 5),
        ('@41-78', "chip " + TRON, 5),
        (' Cancel ', "chip " + SHADE, 7),
        ('Cancel', "fg " + TEXT, 7)],
})
PAGE_BAND_HINTS = {
    'spinner-xs': [4],
    'spinner-md': [4],
    'spinner-with-card-md': [5],
}
try:
    PAGE_BOX_HINTS
except NameError:
    PAGE_BOX_HINTS = {}
PAGE_BOX_HINTS.update({
    'spinner-xs': [(0, UNFOCUSED)],
    'spinner-md': [(0, UNFOCUSED)],
    'spinner-with-button-xs': [(0, TRON), (2, UNFOCUSED)],
    'spinner-with-card-md': [(0, TRON)],
    'spinner-with-modal-lg': [(2, TRON)],
})
