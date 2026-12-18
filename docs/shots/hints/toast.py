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
    'toast': [
        ('@38-42', "bold " + OK, 1),
        ('@38-45', "bold " + WARNING, 4)],
    'toast-variants': [
        ('@2-6', "bold " + TRON, 1),
        ('@2-6', "bold " + MUTED, 4),
        ('@2-6', "bold " + OK, 7),
        ('@2-7', "bold " + DANGER, 10),
        ('@2-9', "bold " + WARNING, 13),
        ('@2-6', "bold " + INFO, 16)],
    'toast-xs': [
        ('@0-36', "fg " + MUTED, 0),
        ('@0-36', "fg " + MUTED, 1),
        ('@0-36', "fg " + MUTED, 2),
        ('@0-36', "fg " + MUTED, 3),
        ('@0-36', "fg " + MUTED, 4),
        ('@0-36', "fg " + MUTED, 5),
        ('@2-6', "bold " + OK, 7)],
    'toast-sm': [
        ('@0-60', "fg " + MUTED, 0),
        ('@0-60', "fg " + MUTED, 1),
        ('@0-60', "fg " + MUTED, 2),
        ('@0-60', "fg " + MUTED, 3),
        ('@0-60', "fg " + MUTED, 4),
        ('@0-60', "fg " + MUTED, 5),
        ('@22-26', "bold " + OK, 7)],
    'toast-md': [
        ('@0-100', "fg " + MUTED, 0),
        ('@0-100', "fg " + MUTED, 1),
        ('@0-100', "fg " + MUTED, 2),
        ('@0-100', "fg " + MUTED, 3),
        ('@0-100', "fg " + MUTED, 4),
        ('@0-100', "fg " + MUTED, 5),
        ('@62-66', "bold " + OK, 7),
        ('@62-69', "bold " + WARNING, 10)],
    'toast-lg': [
        ('@102-106', "bold " + OK, 1),
        ('@0-140', "fg " + MUTED, 3),
        ('@0-140', "fg " + MUTED, 4),
        ('@0-140', "fg " + MUTED, 5),
        ('@0-140', "fg " + MUTED, 6),
        ('@0-140', "fg " + MUTED, 7),
        ('@0-140', "fg " + MUTED, 8)],
    'toast-tall-xs': [
        ('@0-36', "fg " + MUTED, 0),
        ('@0-36', "fg " + MUTED, 1),
        ('@0-36', "fg " + MUTED, 2),
        ('@0-36', "fg " + MUTED, 3),
        ('@0-36', "fg " + MUTED, 4),
        ('@0-36', "fg " + MUTED, 5),
        ('@0-36', "fg " + MUTED, 6),
        ('@0-36', "fg " + MUTED, 7),
        ('@0-36', "fg " + MUTED, 8),
        ('@0-36', "fg " + MUTED, 9),
        ('@0-36', "fg " + MUTED, 10),
        ('@0-36', "fg " + MUTED, 11),
        ('@0-36', "fg " + MUTED, 12),
        ('@0-36', "fg " + MUTED, 13),
        ('@2-6', "bold " + OK, 15),
        ('@2-9', "bold " + WARNING, 18),
        ('@2-7', "bold " + DANGER, 21)],
    'toast-with-button-md': [
        ('@0-100', "fg " + MUTED, 0),
        ('@0-100', "fg " + MUTED, 1),
        ('@0-100', "fg " + MUTED, 2),
        ('@0-100', "fg " + MUTED, 3),
        ('@0-100', "fg " + MUTED, 4),
        ('@0-100', "fg " + MUTED, 5),
        ('@46-51', "bold " + DANGER, 7),
        (' Retry ', "chip " + DANGER, 7)],
    'toast-with-modal-lg': [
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
        (' Delete ', "chip " + DANGER, 7),
        (' Cancel ', "chip " + SHADE, 7),
        ('Cancel', "fg " + TEXT, 7),
        ('@102-106', "bold " + OK, 11),
        ('@0-100', "fg " + DIM, 10),
        ('@0-100', "fg " + DIM, 11),
        ('@0-100', "fg " + DIM, 12)],
})
PAGE_BAND_HINTS = {
}
try:
    PAGE_BOX_HINTS
except NameError:
    PAGE_BOX_HINTS = {}
PAGE_BOX_HINTS.update({
    'toast': [(0, OK), (3, WARNING)],
    'toast-variants': [(0, TRON), (3, MUTED), (6, OK), (9, DANGER), (12, WARNING), (15, INFO)],
    'toast-xs': [(6, OK)],
    'toast-sm': [(6, OK)],
    'toast-md': [(6, OK), (9, WARNING)],
    'toast-lg': [(0, OK)],
    'toast-tall-xs': [(14, OK), (17, WARNING), (20, DANGER)],
    'toast-with-button-md': [(6, DANGER)],
    'toast-with-modal-lg': [(2, DANGER), (10, OK)],
})
