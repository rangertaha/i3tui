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
