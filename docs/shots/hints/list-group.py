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
    'list-group': [
        ('@24-30', "chip " + TRON, 1), ('@24-29', "chip " + TRON, 3)],
    'list-group-variants': [
        ('@38-42', "chip " + TRON, 1),
        ('general', "fg " + TRON, 1),
        ('@39-42', "chip " + SHADE, 2),
        ('@39-42', "fg " + TEXT, 2),
        ('@37-42', "chip " + OK, 3),
        ('deploy passed', "fg " + OK, 3),
        ('@37-42', "chip " + DANGER, 4),
        ('build failed', "fg " + DANGER, 4),
        ('@37-42', "chip " + WARNING, 5),
        ('disk nearly full', "fg " + WARNING, 5),
        ('@37-42', "chip " + INFO, 6),
        ('new release', "fg " + INFO, 6)],
    'list-group-multi': [
        ('@1-35', "fg " + MUTED, 5)],
    'list-group-xs': [
        ('@2-7', "chip " + TRON, 3),
        ('@2-7', "chip " + DANGER, 6)],
    'list-group-sm': [
        ('@51-56', "chip " + TRON, 3),
        ('@51-56', "chip " + DANGER, 6)],
    'list-group-md': [
        ('@91-96', "chip " + TRON, 3),
        ('@91-96', "chip " + DANGER, 6)],
    'list-group-lg': [
        ('@131-136', "chip " + TRON, 3),
        ('@131-136', "chip " + DANGER, 6)],
    'list-group-tall-xs': [
        ('@2-8', "chip " + TRON, 1),
        ('@2-7', "chip " + TRON, 3),
        ('@2-7', "chip " + DANGER, 6)],
    'list-group-with-card-xs': [
        (' U:1 ', "chip " + TRON, 3),
        (' E:3 ', "chip " + DANGER, 5),
        ('@1-35', "fg " + MUTED, 6)],
    'list-group-with-tabs-md': [
        ('@1-99', "fg " + MUTED, 1),
        (' Channels ', "chip " + TRON, 1),
        ('general', "bold " + MUTED, 2),
        ('ada', "fg " + INFO, 3),
        (' U:1 ', "chip " + TRON, 4),
        ('grace', "fg " + INFO, 4),
        ('alan', "fg " + INFO, 5),
        (' E:3 ', "chip " + DANGER, 6)],
    'list-group-with-toast-tall-xs': [
        (' U:12 ', "chip " + TRON, 1),
        (' U:1 ', "chip " + TRON, 3),
        ('@5-9', "bold " + OK, 20)],
})
PAGE_BAND_HINTS = {
    'list-group-multi': [5],
    'list-group-with-card-xs': [6],
    'list-group-with-tabs-md': [1],
}
try:
    PAGE_BOX_HINTS
except NameError:
    PAGE_BOX_HINTS = {}
PAGE_BOX_HINTS.update({
    'list-group': [(0, FOCUSED)],
    'list-group-variants': [(0, UNFOCUSED)],
    'list-group-multi': [(0, FOCUSED)],
    'list-group-xs': [(0, UNFOCUSED)],
    'list-group-sm': [(0, UNFOCUSED)],
    'list-group-md': [(0, UNFOCUSED)],
    'list-group-lg': [(0, UNFOCUSED)],
    'list-group-tall-xs': [(0, UNFOCUSED)],
    'list-group-with-card-xs': [(0, TRON)],
    'list-group-with-tabs-md': [(0, UNFOCUSED)],
    'list-group-with-toast-tall-xs': [(0, UNFOCUSED), (19, OK)],
})
