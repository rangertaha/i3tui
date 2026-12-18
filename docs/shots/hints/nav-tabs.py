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
    'nav-tabs': [
        ('@1-47', "fg " + MUTED, 1),
        (' Status ', "chip " + TRON, 1),
        ('M ', "fg " + WARNING, 3),
        ('??', "fg " + MUTED, 4)],
    'nav-tabs-styles': [
        ('@1-47', "fg " + MUTED, 1),
        (' Status ', "chip " + TRON, 1),
        (' Status ', "chip " + TRON, 3),
        (' Branches ', "chip " + SHADE, 3),
        ('Branches', "fg " + MUTED, 3),
        (' Log ', "chip " + SHADE, 3),
        ('Log', "fg " + MUTED, 3),
        (' Stash ', "chip " + SHADE, 3),
        ('Stash', "fg " + MUTED, 3),
        ('@1-47', "fg " + MUTED, 5),
        ('Status', "bold " + TRON, 5),
        ('▔▔▔▔▔▔', "fg " + TRON, 6)],
    'nav-tabs-vertical': [
        (' Status    ', "chip " + TRON, 1),
        ('Branches', "fg " + MUTED, 2),
        ('Log', "fg " + MUTED, 3),
        ('Stash', "fg " + MUTED, 4),
        ('M ', "fg " + WARNING, 1),
        ('??', "fg " + MUTED, 2)],
    'nav-tabs-xs': [
        ('@1-35', "fg " + MUTED, 1),
        (' Branches ', "chip " + TRON, 1),
        ('*', "fg " + OK, 3)],
    'nav-tabs-sm': [
        ('@1-59', "fg " + MUTED, 1),
        (' Branches ', "chip " + TRON, 1),
        ('*', "fg " + OK, 3),
        ('origin/main', "fg " + MUTED, 3),
        ('2 ahead', "fg " + MUTED, 4),
        ('1 behind', "fg " + MUTED, 5)],
    'nav-tabs-md': [
        ('@1-99', "fg " + MUTED, 1),
        (' Branches ', "chip " + TRON, 1),
        ('*', "fg " + OK, 3),
        ('origin/main', "fg " + MUTED, 3),
        ('2 ahead', "fg " + MUTED, 4),
        ('1 behind', "fg " + MUTED, 5)],
    'nav-tabs-lg': [
        ('@1-139', "fg " + MUTED, 1),
        (' 2 Branches ', "chip " + TRON, 1),
        ('*', "fg " + OK, 3),
        ('origin/main', "fg " + MUTED, 3),
        ('2 ahead', "fg " + MUTED, 4),
        ('1 behind', "fg " + MUTED, 5)],
    'nav-tabs-with-badge-sm': [
        ('@1-59', "fg " + MUTED, 1),
        (' Inbox ', "chip " + TRON, 1),
        (' I:12 ', "chip " + INFO, 1),
        (' W:2 ', "chip " + WARNING, 1),
        ('08:50', "fg " + MUTED, 4),
        ('Tue', "fg " + MUTED, 5),
        ('Mon', "fg " + MUTED, 6)],
    'nav-tabs-with-card-md': [
        ('@1-99', "fg " + MUTED, 1),
        (' Overview ', "chip " + TRON, 1),
        ('42 %', "bold " + TEXT, 5),
        ('updated 2 s ago', "fg " + MUTED, 6),
        ('@50-94', "chip " + SHADE, 4),
        ('@50-94', "fg " + TEXT, 4),
        ('@70-94', "chip " + SHADE, 4),
        ('@70-94', "fg " + TEXT, 4),
        ('@50-70', "chip " + TRON, 4),
        ('@50-94', "chip " + SHADE, 5),
        ('@50-94', "fg " + TEXT, 5),
        ('@55-94', "chip " + SHADE, 5),
        ('@55-94', "fg " + TEXT, 5),
        ('@50-55', "chip " + INFO, 5)],
    'nav-tabs-with-list-group-tall-xs': [
        ('@1-35', "fg " + MUTED, 1),
        (' Inbox ', "chip " + TRON, 1),
        (' I:12 ', "chip " + INFO, 1),
        ('@2-6', "bold " + TRON, 2),
        ('08:50', "fg " + MUTED, 4),
        ('Tue', "fg " + MUTED, 5),
        ('Mon', "fg " + MUTED, 6),
        ('Mon', "fg " + MUTED, 7),
        ('Sun', "fg " + MUTED, 8),
        ('Sun', "fg " + MUTED, 9),
        ('Sat', "fg " + MUTED, 10),
        ('Fri', "fg " + MUTED, 11),
        ('Thu', "fg " + MUTED, 12),
        ('Thu', "fg " + MUTED, 13),
        ('Wed', "fg " + MUTED, 14),
        ('Wed', "fg " + MUTED, 15),
        ('Tue', "fg " + MUTED, 16),
        ('Tue', "fg " + MUTED, 17),
        ('@1-35', "fg " + MUTED, 18)],
})
PAGE_BAND_HINTS = {
    'nav-tabs': [1],
    'nav-tabs-styles': [1],
    'nav-tabs-vertical': [1, 2, 3, 4],
    'nav-tabs-xs': [1],
    'nav-tabs-sm': [1],
    'nav-tabs-md': [1],
    'nav-tabs-lg': [1],
    'nav-tabs-with-badge-sm': [1],
    'nav-tabs-with-card-md': [1],
    'nav-tabs-with-list-group-tall-xs': [1, 18],
}
try:
    PAGE_BOX_HINTS
except NameError:
    PAGE_BOX_HINTS = {}
PAGE_BOX_HINTS.update({
    'nav-tabs': [(0, UNFOCUSED)],
    'nav-tabs-styles': [(0, UNFOCUSED)],
    'nav-tabs-vertical': [(0, UNFOCUSED)],
    'nav-tabs-xs': [(0, UNFOCUSED)],
    'nav-tabs-sm': [(0, UNFOCUSED)],
    'nav-tabs-md': [(0, UNFOCUSED)],
    'nav-tabs-lg': [(0, UNFOCUSED)],
    'nav-tabs-with-badge-sm': [(0, UNFOCUSED)],
    'nav-tabs-with-card-md': [(0, UNFOCUSED), (3, TRON)],
    'nav-tabs-with-list-group-tall-xs': [(0, UNFOCUSED)],
})
