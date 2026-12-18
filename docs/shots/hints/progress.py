SHADE = "#1c2b33"
W = 64
def fill(row, frac, colour, start=0):
    """The done part in the colour with dark text, the rest the shade with light text."""
    k = start + round(W * frac)
    return [("@%d-%d" % (start, k), "chip " + colour, row)] if frac else []
def rest(row, k):
    return [("@%d-%d" % (k, W), "chip " + SHADE, row), ("@%d-%d" % (k, W), "fg " + TEXT, row)]
def stripes(row, colour):
    out = rest(row, 0)
    # Dim stripes, so the text over them stays light all the way along.
    for k in range(0, W, 12):
        out.append(("@%d-%d" % (k, min(k + 6, W)), "chip " + colour, row))
    return out + [("@0-%d" % W, "fg " + TEXT, row)]
PAGE_HINTS = {
    "progress": rest(0, 41) + fill(0, .64, TRON) + stripes(2, "#1f5560"),
    "progress-variants": rest(0, 41) + fill(0, .64, TRON) + rest(2, 64) + fill(2, 1, OK)
        + rest(4, 54) + fill(4, .85, WARNING) + rest(6, 19) + fill(6, .30, DANGER)
        + rest(8, 32) + fill(8, .5, INFO)
        + rest(10, 38) + fill(10, .42, TRON) + [("@27-38", "chip " + INFO, 10)],
}
# --- pictures (generated) ---
SHADE = "#1c2b33"
DIM = "#3a4a52"
STRIPE = "#1f5560"
PAGE_HINTS.update({
    'progress-xs': [
        ('@1-35', "chip " + SHADE, 1),
        ('@1-35', "fg " + TEXT, 1),
        ('@23-35', "chip " + SHADE, 1),
        ('@23-35', "fg " + TEXT, 1),
        ('@1-23', "chip " + TRON, 1),
        ('@1-35', "chip " + SHADE, 3),
        ('@1-35', "fg " + TEXT, 3),
        ('@1-7', "chip " + STRIPE, 3),
        ('@13-19', "chip " + STRIPE, 3),
        ('@25-31', "chip " + STRIPE, 3),
        ('@1-35', "fg " + TEXT, 3)],
    'progress-sm': [
        ('@1-59', "chip " + SHADE, 1),
        ('@1-59', "fg " + TEXT, 1),
        ('@38-59', "chip " + SHADE, 1),
        ('@38-59', "fg " + TEXT, 1),
        ('@1-38', "chip " + TRON, 1),
        ('@1-59', "chip " + SHADE, 3),
        ('@1-59', "fg " + TEXT, 3),
        ('@1-7', "chip " + STRIPE, 3),
        ('@13-19', "chip " + STRIPE, 3),
        ('@25-31', "chip " + STRIPE, 3),
        ('@37-43', "chip " + STRIPE, 3),
        ('@49-55', "chip " + STRIPE, 3),
        ('@1-59', "fg " + TEXT, 3)],
    'progress-md': [
        ('@1-99', "chip " + SHADE, 1),
        ('@1-99', "fg " + TEXT, 1),
        ('@64-99', "chip " + SHADE, 1),
        ('@64-99', "fg " + TEXT, 1),
        ('@1-64', "chip " + TRON, 1),
        ('@1-99', "chip " + SHADE, 3),
        ('@1-99', "fg " + TEXT, 3),
        ('@1-7', "chip " + STRIPE, 3),
        ('@13-19', "chip " + STRIPE, 3),
        ('@25-31', "chip " + STRIPE, 3),
        ('@37-43', "chip " + STRIPE, 3),
        ('@49-55', "chip " + STRIPE, 3),
        ('@61-67', "chip " + STRIPE, 3),
        ('@73-79', "chip " + STRIPE, 3),
        ('@85-91', "chip " + STRIPE, 3),
        ('@97-99', "chip " + STRIPE, 3),
        ('@1-99', "fg " + TEXT, 3),
        ('@1-99', "chip " + SHADE, 5),
        ('@1-99', "fg " + TEXT, 5),
        ('@1-42', "chip " + TRON, 5),
        ('@42-60', "chip " + INFO, 5)],
    'progress-lg': [
        ('@1-139', "chip " + SHADE, 1),
        ('@1-139', "fg " + TEXT, 1),
        ('@89-139', "chip " + SHADE, 1),
        ('@89-139', "fg " + TEXT, 1),
        ('@1-89', "chip " + TRON, 1),
        ('@1-139', "chip " + SHADE, 3),
        ('@1-139', "fg " + TEXT, 3),
        ('@1-7', "chip " + STRIPE, 3),
        ('@13-19', "chip " + STRIPE, 3),
        ('@25-31', "chip " + STRIPE, 3),
        ('@37-43', "chip " + STRIPE, 3),
        ('@49-55', "chip " + STRIPE, 3),
        ('@61-67', "chip " + STRIPE, 3),
        ('@73-79', "chip " + STRIPE, 3),
        ('@85-91', "chip " + STRIPE, 3),
        ('@97-103', "chip " + STRIPE, 3),
        ('@109-115', "chip " + STRIPE, 3),
        ('@121-127', "chip " + STRIPE, 3),
        ('@133-139', "chip " + STRIPE, 3),
        ('@1-139', "fg " + TEXT, 3),
        ('@1-139', "chip " + SHADE, 5),
        ('@1-139', "fg " + TEXT, 5),
        ('@1-59', "chip " + TRON, 5),
        ('@59-84', "chip " + INFO, 5)],
    'progress-with-toast-sm': [
        ('@0-60', "fg " + MUTED, 0),
        ('@0-60', "fg " + MUTED, 1),
        ('@0-60', "fg " + MUTED, 2),
        ('@0-60', "fg " + MUTED, 3),
        ('@0-60', "fg " + MUTED, 4),
        ('@0-60', "fg " + MUTED, 5),
        ('@22-26', "bold " + TRON, 7),
        ('@21-59', "chip " + SHADE, 8),
        ('@21-59', "fg " + TEXT, 8),
        ('@45-59', "chip " + SHADE, 8),
        ('@45-59', "fg " + TEXT, 8),
        ('@21-45', "chip " + TRON, 8)],
    'progress-with-card-md': [
        ('@1-99', "chip " + SHADE, 1),
        ('@1-99', "fg " + TEXT, 1),
        ('@99-99', "chip " + SHADE, 1),
        ('@99-99', "fg " + TEXT, 1),
        ('@1-99', "chip " + OK, 1),
        ('@1-99', "chip " + SHADE, 3),
        ('@1-99', "fg " + TEXT, 3),
        ('@64-99', "chip " + SHADE, 3),
        ('@64-99', "fg " + TEXT, 3),
        ('@1-64', "chip " + TRON, 3),
        ('@1-99', "chip " + SHADE, 5),
        ('@1-99', "fg " + TEXT, 5),
        ('@31-99', "chip " + SHADE, 5),
        ('@31-99', "fg " + TEXT, 5),
        ('@1-31', "chip " + DANGER, 5),
        (' Pause ', "chip " + SHADE, 7),
        ('Pause', "fg " + TEXT, 7),
        (' Cancel all ', "chip " + DANGER, 7)],
    'progress-with-card-tall-xs': [
        ('@1-35', "chip " + SHADE, 1),
        ('@1-35', "fg " + TEXT, 1),
        ('@35-35', "chip " + SHADE, 1),
        ('@35-35', "fg " + TEXT, 1),
        ('@1-35', "chip " + OK, 1),
        ('@1-35', "chip " + SHADE, 3),
        ('@1-35', "fg " + TEXT, 3),
        ('@23-35', "chip " + SHADE, 3),
        ('@23-35', "fg " + TEXT, 3),
        ('@1-23', "chip " + TRON, 3),
        ('@1-35', "chip " + SHADE, 5),
        ('@1-35', "fg " + TEXT, 5),
        ('@12-35', "chip " + SHADE, 5),
        ('@12-35', "fg " + TEXT, 5),
        ('@1-12', "chip " + DANGER, 5),
        ('@1-35', "chip " + SHADE, 7),
        ('@1-35', "fg " + TEXT, 7),
        ('@30-35', "chip " + SHADE, 7),
        ('@30-35', "fg " + TEXT, 7),
        ('@1-30', "chip " + WARNING, 7),
        ('@1-35', "chip " + SHADE, 9),
        ('@1-35', "fg " + TEXT, 9),
        ('@18-35', "chip " + SHADE, 9),
        ('@18-35', "fg " + TEXT, 9),
        ('@1-18', "chip " + INFO, 9),
        ('@1-35', "chip " + SHADE, 11),
        ('@1-35', "fg " + TEXT, 11),
        ('@1-7', "chip " + STRIPE, 11),
        ('@13-19', "chip " + STRIPE, 11),
        ('@25-31', "chip " + STRIPE, 11),
        ('@1-35', "fg " + TEXT, 11)],
})
PAGE_BAND_HINTS = {
    'progress-with-card-md': [7],
}
try:
    PAGE_BOX_HINTS
except NameError:
    PAGE_BOX_HINTS = {}
PAGE_BOX_HINTS.update({
    'progress-xs': [(0, UNFOCUSED)],
    'progress-sm': [(0, UNFOCUSED)],
    'progress-md': [(0, UNFOCUSED)],
    'progress-lg': [(0, UNFOCUSED)],
    'progress-with-toast-sm': [(6, TRON)],
    'progress-with-card-md': [(0, TRON)],
    'progress-with-card-tall-xs': [(0, TRON)],
})
