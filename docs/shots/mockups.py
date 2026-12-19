#!/usr/bin/env python3
"""Draw each component and form page's text mockup as an SVG.

Reads the first ```text block under "## Example" of every page in
docs/components and docs/forms, writes docs/img/components/NAME.svg and
puts an image line under the heading. Run it again and nothing changes.

The pictures copy the engine's own pane shots in docs/img/shots: a 72
column pane, the mockup at its top left and the status line on its last
row. Colours come from the roles in docs/customize/look.md.
"""
import html
import json
import re
from pathlib import Path

DOCS = Path(__file__).resolve().parent.parent
OUT = DOCS / "img" / "components"
DIRS = ["components", "forms", "layout", "customize"]

# Roles, from docs/customize/look.md.
GROUND, TEXT, MUTED = "#05070a", "#d8f6ff", "#7a9aa8"
FOCUSED, UNFOCUSED, MODE = "#39ff14", "#2f8a99", "#ff9a1f"
SCOPE = "#7df9ff"
# The view chip in the file browser's status bar: Tron Legacy's ice cyan.
TRON = "#40b0bd"
# Letters a search matched: bold orange, so they stand out of blue folder names.
MATCH = "#ff9a1f"
# How a file's kind shows before its name: "shapes" (■ folders, ● files), "bar",
# "dot", "square", or "" for a coloured cell.
SWATCH = __import__("os").environ.get("I3TUI_SWATCH", "shapes")
OK, DANGER, WARNING, INFO = "#3dff9a", "#ff4d5e", "#ff9a1f", "#4d9dff"
SPARK = "#00e5ff"
# The frame around the pane and the dark text on chips, as the shots use them.
FRAME, CHIP_TEXT, MODE_TEXT = "#0b0f14", "#0b0f14", "#11161c"
FONT = "'JetBrains Mono','SF Mono',ui-monospace,Menlo,Consolas,monospace"
COLS, CW, CH, PAD = 72, 8.6, 18, 10
MIN_ROWS = 10

LINE_CHARS = set("─│┌┐└┘├┤┬┴┼━┃┏┓┗┛┣┫┳┻╋╴╶╵╷╸╺╹╻═║╔╗╚╝╠╣╦╩╬╭╮╰╯")
TOP_LEFT, TOP_RIGHT = set("┌╭╔┏"), set("┐╮╗┓")
BOT_LEFT, BOT_RIGHT = set("└╰╚┗"), set("┘╯╝┛")
VERT, LEFT_TEE = set("│║┃├╟┠╞┣"), set("├╟┠╞┣")
SPARKS = set("▁▂▃▄▅▆▇")

DANGER_WORDS = ("delete", "error", "can't", "failed", "refused", "doesn't", "locked")
OK_WORDS = ("saved", "done", "passed", "passing", "pushed")
WARNING_WORDS = ("slow", "warning", "conflict", "conflicts")
KINDS = {"rs": WARNING, "md": "#7df9ff", "toml": OK, "lock": OK, "py": "#b48cff", "sh": OK}
PERMS = {"d": INFO, "l": "#7df9ff", "r": "#ffd23f", "w": DANGER, "x": OK, "-": MUTED}
EXECUTABLE = ("sh",)
LEVELS = {"INFO": INFO, "WARN": WARNING, "ERROR": DANGER, "DEBUG": MUTED}

# What the text can't say on its own: (text to find, style, row or None).
# A style is "fg COLOUR", "bold COLOUR" or "chip COLOUR".
HINTS = {
    "file-browser-tall-folder-xs": [],
    "file-browser-tall-folder-xs": [],
    "file-browser-folder-long": [("virtual_list_height_index.rs", "bold " + TEXT, 15)],
    "file-browser-tall-folder-xs": [],
    "file-browser-tall-folder-xs": [],
    "file-browser-tall-folder-xs": [],
    "file-browser-tall-folder-xs": [],
    "file-browser-tall-navigator-xs": [(' docs/  4 folders, 3 files', 'fg ' + MUTED, 12), ('3/10', 'fg ' + MUTED, 27)],
    "file-browser-tall-columns-xs": [('persist.rs', 'chip ' + TEXT, 17), ('17/25', 'fg ' + MUTED, 27)],
    "file-browser-tall-list-xs": [('NAME ▾             PERMS', 'bold ' + MUTED, 1), ('3/10', 'fg ' + MUTED, 27)],
    "file-browser-tall-tree-xs": [('15/23', 'fg ' + MUTED, 27)],
    "file-browser-tall-folder-xs": [],
    "file-browser-denied": [("NAME ▾            SIZE   MODIFIED          PERMS", "bold " + MUTED, 1), ("DENIED", "bold " + DANGER, 8)],
    "file-browser-columns-xs": [('hjkl', 'fg ' + MUTED, 7), ('1/25', 'fg ' + MUTED, 7)],
    "file-browser-columns-sm": [('persist.rs', 'chip ' + TEXT, 5), ('hjkl', 'fg ' + MUTED, 7), ('1/25', 'fg ' + MUTED, 7)],
    "file-browser-columns-md": [('persist.rs', 'chip ' + TEXT, 2), ('hjkl', 'fg ' + MUTED, 7)],
    "file-browser-columns-lg": [('persist.rs', 'chip ' + TEXT, 1), ('hjkl', 'fg ' + MUTED, 7)],
    "file-browser-list-xs": [('NAME ▾                   SIZE', 'bold ' + MUTED, 1), ('hjkl', 'fg ' + MUTED, 7), ('3/10', 'fg ' + MUTED, 7)],
    "file-browser-list-sm": [('NAME ▾                       SIZE  PERMS', 'bold ' + MUTED, 1), ('hjkl', 'fg ' + MUTED, 7), ('3/10', 'fg ' + MUTED, 7)],
    "file-browser-list-md": [('NAME ▾                       SIZE  MODIFIED            PERMS', 'bold ' + MUTED, 1), ('hjkl', 'fg ' + MUTED, 7), ('3/10', 'fg ' + MUTED, 7)],
    "file-browser-list-lg": [('NAME ▾                   KIND          SIZE  MODIFIED            PERMS', 'bold ' + MUTED, 1), ('hjkl', 'fg ' + MUTED, 7), ('3/10', 'fg ' + MUTED, 7)],
    "file-browser-tree-xs": [(' T ', 'chip ' + TRON, 7), ('hjkl', 'fg ' + MUTED, 7)],
    "file-browser-tree-sm": [(' T ', 'chip ' + TRON, 7), ('hjkl', 'fg ' + MUTED, 7)],
    "file-browser-tree-md": [(' TREE ', 'chip ' + TRON, 7), ('hjkl', 'fg ' + MUTED, 7)],
    "file-browser-tree-lg": [(' TREE ', 'chip ' + TRON, 7), ('hjkl', 'fg ' + MUTED, 7)],
    "file-browser-folder-xs": [("2/9", "fg " + MUTED, 7)],
    "file-browser-folder-sm": [("2/9", "fg " + MUTED, 7)],
    "file-browser-folder-md": [("hjkl ⏎ / v", "fg " + MUTED, 7), ("2/9", "fg " + MUTED, 7)],
    "file-browser-folder-lg": [("hjkl ⏎ / v", "fg " + MUTED, 7), ("2/9", "fg " + MUTED, 7)],
    "file-viewer": [(" MARKDOWN ", "chip " + TRON, 8), ("jk g G ⎋", "fg " + MUTED, 8), ("# i3tui", "bold " + FOCUSED, 1)],
    "file-browser-command": [(" rename      ", "chip " + TEXT, 3), ("rename-all", "bold " + TEXT, 4), ("render-docs", "bold " + TEXT, 5), ("ren", "bold " + MATCH, 4), ("ren", "bold " + MATCH, 5), (" : ", "fg " + MUTED, 6), ("ame", "fg " + MUTED, 6), ("▁", "chip " + TRON, 6), ("▁", "fg " + TRON, 6), ("Tab ⏎ Esc", "fg " + MUTED, 6)],
    "file-browser-find": [("SCORE  NAME                                      PERMS", "bold " + MUTED, 1), ("i3", "bold " + MATCH, 1), ("wid", "bold " + MATCH, 1), ("i3", "bold " + MATCH, 2), ("wid", "bold " + MATCH, 2), ("i3", "bold " + MATCH, 3), ("wid", "bold " + MATCH, 3), ("i3", "bold " + MATCH, 4), ("wid", "bold " + MATCH, 4), ("i3", "bold " + MATCH, 5), ("wid", "bold " + MATCH, 5), ("i3", "bold " + MATCH, 6), ("wid", "bold " + MATCH, 6), ("i3", "bold " + MATCH, 7), ("wid", "bold " + MATCH, 7), ("92.0", "fg " + MUTED, 2), ("31.5", "fg " + MUTED, 3), ("8.0", "fg " + MUTED, 4), ("0.5", "fg " + MUTED, 5), ("here", "fg " + MUTED, 6), ("here", "fg " + MUTED, 7), (" / ", "fg " + MUTED, 8), ("4 + 2", "fg " + MUTED, 8), ("_", "chip " + TRON, 8), ("_", "fg " + TRON, 8)],
    "file-browser-find-tree": [("i3", "bold " + MATCH, 1), ("wid", "bold " + MATCH, 1), ("i3", "bold " + MATCH, 2), ("wid", "bold " + MATCH, 2), ("i3", "bold " + MATCH, 3), ("wid", "bold " + MATCH, 3), ("i3", "bold " + MATCH, 4), ("wid", "bold " + MATCH, 4), ("i3", "bold " + MATCH, 5), ("wid", "bold " + MATCH, 5), ("i3", "bold " + MATCH, 6), ("wid", "bold " + MATCH, 6), ("i3", "bold " + MATCH, 7), ("wid", "bold " + MATCH, 7), ("i3", "bold " + MATCH, 8), ("wid", "bold " + MATCH, 8), ("i3", "bold " + MATCH, 9), ("wid", "bold " + MATCH, 9), ("i3", "bold " + MATCH, 10), ("wid", "bold " + MATCH, 10), ("92.0", "fg " + MUTED, 4), ("31.5", "fg " + MUTED, 6), ("8.0", "fg " + MUTED, 7), ("here", "fg " + MUTED, 8), ("0.5", "fg " + MUTED, 10), (" / ", "fg " + MUTED, 11), ("4 + 2", "fg " + MUTED, 11), ("_", "chip " + TRON, 11), ("_", "fg " + TRON, 11)],
    "file-browser-input": [(" / ", "fg " + MUTED, 6), ("_", "chip " + TRON, 6), ("_", "fg " + TRON, 6)],
    "file-browser-xs": [("1/24", "fg " + MUTED, 5)],
    "file-browser-sm": [("hjkl ⏎ / v", "fg " + MUTED, 6)],
    "file-browser-md": [("hjkl ⏎ / v", "fg " + MUTED, 6)],
    "file-browser-lg": [("hjkl ⏎ / v", "fg " + MUTED, 7)],
    "file-browser": [("hjkl ⏎ / v", "fg " + MUTED, 6)],
    "file-browser-columns": [('hjkl ⏎ / v', 'fg ' + MUTED, 7), ('persist.rs', 'chip ' + TEXT, 5), ('1/25', 'fg ' + MUTED, 7)],
    "file-browser-list": [("NAME ▾            SIZE   MODIFIED          PERMS", "bold " + MUTED, 1), ("hjkl ⏎ / v s", "fg " + MUTED, 8)],
    "file-browser-tree": [("hjkl ⏎ / v", "fg " + MUTED, 8)],
    "file-browser-folder": [("hjkl ⏎ / v", "fg " + MUTED, 6), ("2/9", "fg " + MUTED, 6)],
    "file-browser-narrow": [(" / ", "fg " + MUTED, 5), ("_", "chip " + TRON, 5), ("_", "fg " + TRON, 5), ("hjkl ⏎ / v", "fg " + MUTED, 5)],
    "alert": [("┃ SAVED", "bold " + OK, 0), ("┃ ERROR", "bold " + DANGER, 1),
              ("[ Retry ]", "chip " + DANGER, 1), ("✕", "fg " + MUTED, 0), ("✕", "fg " + MUTED, 1)],
    "badge": [(" 3 ", "chip " + DANGER, None), ("passing", "fg " + OK, None),
              ("v0.1.0", "fg " + MUTED, None)],
    "breadcrumb": [("~", "fg " + MUTED, None), ("components", "bold " + TEXT, None)],
    "buttons": [("‹ Delete ›", "fg " + DANGER, None)],
    "chart": [("╭─╮", "fg " + FOCUSED, 1), ("╭────╮  ╭╯ ╰╮      ╭──", "fg " + FOCUSED, 2),
              ("╭──╮ ╭─────╯    ╰──╯   ╰──────╯", "fg " + FOCUSED, 3),
              ("───╯  ╰─╯", "fg " + FOCUSED, 4), ("● api", "fg " + FOCUSED, None),
              ("○ web", "fg " + MUTED, None)],
    "chrome": [("MENU", "fg " + MUTED, 0), (" COMMAND", "chip " + MODE, 0)],
    "markdown": [("# Install", "bold " + FOCUSED, None), ("cargo add i3tui", "fg " + WARNING, None),
                 ("•", "fg " + MUTED, 6), ("•", "fg " + MUTED, 7)],
    "inspector": [("200", "fg " + INFO, None), ("41", "fg " + INFO, None)],
    "navbar": [("sysmon", "bold " + TEXT, None), (" Overview ", "chip " + FOCUSED, None),
               ("Processes  Disks  Network", "fg " + MUTED, None), ("? help", "fg " + MUTED, None)],
    "nav-tabs": [(" Status ", "chip " + FOCUSED, 0), ("Branches │ Log │ Stash", "fg " + MUTED, 0),
                 ("M ", "fg " + WARNING, 2), ("??", "fg " + MUTED, 3)],
    "range": [("├─────────●", "fg " + FOCUSED, None), ("2.0 s", "fg " + MUTED, None)],
    "timeline": [("├────────────┤ passed", "fg " + OK, None), ("├──────────────┤ failed", "fg " + DANGER, None),
                 ("│ skipped", "fg " + MUTED, None), ("12:00        12:05        12:10        12:15", "fg " + MUTED, 0)],
    "validation": [("That doesn't look like an email address.", "fg " + DANGER, None)],
}
# Boxes the words don't name: (row of the box's top line, colour).
# Rows shaded as bars: a band of a lighter ground across the box, in
# place of a rule line (look.md: bars are shades, not lines).
BAR = "#101c24"
# Folder view tiles: dark fills under a thin glowing edge.
FOLDER_FILL, SHEET_FILL, FILE_FILL = "#08161d", "#060f15", "#0a1117"
FILE_EDGE, GLOW = "#1f5560", "#7df9ff"
# A selected row: a dark cyan ground under a glowing edge.
SELECT = "#0f3b47"
# Rows that are an input field while you type: the field ground, darker than a bar.
FIELD = "#0b2a33"
PANEL_HINTS = {}
# Pictures whose [n] is plain text, like an array's count, not a filled badge.
PLAIN_COUNTS = {}
FIELD_HINTS = {"file-browser-command": [6], "file-browser-find": [8], "file-browser-find-tree": [11], "file-browser-input": [6], "file-browser-narrow": [5]}
TILE_HINTS = {
    "file-browser-folder-long": [(1, 2, 5, 16, False, 2, INFO, 4, True), (1, 18, 5, 32, False, 2, INFO, 4, True), (1, 34, 5, 48, False, 2, INFO, 4, True), (1, 50, 5, 64, False, 2, TEXT, 4, False), (6, 2, 10, 16, True, 7, TEXT, 9, False), (6, 18, 10, 32, False, 7, TEXT, 9, False), (6, 34, 10, 48, False, 7, TEXT, 9, False), (6, 50, 10, 64, False, 7, OK, 9, False), (11, 2, 15, 16, False, 12, TEXT, 14, False)],
    "file-browser-folder": [(1, 2, 5, 16, False, 2, INFO, 4, True), (1, 18, 5, 32, True, 2, INFO, 4, True), (1, 34, 5, 48, False, 2, INFO, 4, True), (1, 50, 5, 64, False, 2, OK, 4, False)],
    "file-browser-folder-xs": [(1, 2, 5, 16, False, 2, INFO, 4, True), (1, 18, 5, 32, True, 2, INFO, 4, True)],
    "file-browser-folder-sm": [(1, 2, 5, 16, False, 2, INFO, 4, True), (1, 18, 5, 32, True, 2, INFO, 4, True), (1, 34, 5, 48, False, 2, INFO, 4, True)],
    "file-browser-folder-md": [(1, 2, 5, 16, False, 2, INFO, 4, True), (1, 18, 5, 32, True, 2, INFO, 4, True), (1, 34, 5, 48, False, 2, INFO, 4, True), (1, 50, 5, 64, False, 2, OK, 4, False), (1, 66, 5, 80, False, 2, TEXT, 4, False), (1, 82, 5, 96, False, 2, TEXT, 4, False)],
    "file-browser-folder-lg": [(1, 2, 5, 16, False, 2, INFO, 4, True), (1, 18, 5, 32, True, 2, INFO, 4, True), (1, 34, 5, 48, False, 2, INFO, 4, True), (1, 50, 5, 64, False, 2, OK, 4, False), (1, 66, 5, 80, False, 2, TEXT, 4, False), (1, 82, 5, 96, False, 2, TEXT, 4, False), (1, 98, 5, 112, False, 2, TEXT, 4, False), (1, 114, 5, 128, False, 2, TEXT, 4, False)],
    "file-browser-tall-folder-xs": [(1, 2, 5, 16, False, 2, INFO, 4, True), (1, 18, 5, 32, True, 2, INFO, 4, True), (6, 2, 10, 16, False, 7, INFO, 9, True), (6, 18, 10, 32, False, 7, OK, 9, False), (11, 2, 15, 16, False, 12, TEXT, 14, False), (11, 18, 15, 32, False, 12, TEXT, 14, False), (16, 2, 20, 16, False, 17, TEXT, 19, False), (16, 18, 20, 32, False, 17, TEXT, 19, False), (21, 2, 25, 16, False, 22, TEXT, 24, False)],
}
BAND_HINTS = {
    "file-browser-folder-long": [15],
    "file-browser-tall-navigator-xs": [27, 12],
    "file-browser-tall-columns-xs": [27],
    "file-browser-tall-list-xs": [27, 1],
    "file-browser-tall-tree-xs": [27],
    "file-browser-tall-folder-xs": [27],
    "file-browser-denied": [1, 8],
    "file-browser-columns-xs": [7],
    "file-browser-columns-sm": [7],
    "file-browser-columns-md": [7],
    "file-browser-columns-lg": [7],
    "file-browser-list-xs": [7, 1],
    "file-browser-list-sm": [7, 1],
    "file-browser-list-md": [7, 1],
    "file-browser-list-lg": [7, 1],
    "file-browser-tree-xs": [7],
    "file-browser-tree-sm": [7],
    "file-browser-tree-md": [7],
    "file-browser-tree-lg": [7],
    "file-browser-folder-xs": [7],
    "file-browser-folder-sm": [7],
    "file-browser-folder-md": [7],
    "file-browser-folder-lg": [7],
    "file-viewer": [8],
    "file-browser-command": [(3, 14), (4, 14), (5, 14), 6],
    "file-browser-find": [8],
    "file-browser-find-tree": [11],
    "file-browser-input": [6],
    "file-browser-lg": [7],
    "file-browser-md": [6],
    "file-browser-sm": [6],
    "file-browser-xs": [5],
    "file-browser": [6],
    "file-browser-narrow": [5],
    "file-browser-columns": [7],
    "file-browser-list": [1, 8],
    "table": [0, 5],
    "file-browser-tree": [8],
    "file-browser-folder": [6],
}
BOX_HINTS = {"file-browser-command": [(0, UNFOCUSED)], "file-browser-find": [(0, UNFOCUSED)], "file-browser-find-tree": [(0, UNFOCUSED)], "file-browser-input": [(0, UNFOCUSED)], "file-browser-lg": [(0, UNFOCUSED)], "file-browser-md": [(0, UNFOCUSED)], "file-browser-sm": [(0, UNFOCUSED)], "file-browser-xs": [(0, UNFOCUSED)], "validation": [(1, DANGER), (7, OK)],
             "file-browser": [(0, UNFOCUSED)],
             "file-browser-narrow": [(0, UNFOCUSED)],
             "file-browser-columns": [(0, UNFOCUSED)],
             "file-browser-list": [(0, UNFOCUSED)],
             "file-browser-tree": [(0, UNFOCUSED)],
             "file-browser-folder": [(0, UNFOCUSED)],
             "file-browser-folder-long": [(0, UNFOCUSED)],
             "file-browser-tall-navigator-xs": [(0, UNFOCUSED)],
             "file-browser-tall-columns-xs": [(0, UNFOCUSED)],
             "file-browser-tall-list-xs": [(0, UNFOCUSED)],
             "file-browser-tall-tree-xs": [(0, UNFOCUSED)],
             "file-browser-tall-folder-xs": [],
             "file-browser-denied": [(0, UNFOCUSED)],
             "file-browser-columns-xs": [(0, UNFOCUSED)],
             "file-browser-columns-sm": [(0, UNFOCUSED)],
             "file-browser-columns-md": [(0, UNFOCUSED)],
             "file-browser-columns-lg": [(0, UNFOCUSED)],
             "file-browser-list-xs": [(0, UNFOCUSED)],
             "file-browser-list-sm": [(0, UNFOCUSED)],
             "file-browser-list-md": [(0, UNFOCUSED)],
             "file-browser-list-lg": [(0, UNFOCUSED)],
             "file-browser-tree-xs": [(0, UNFOCUSED)],
             "file-browser-tree-sm": [(0, UNFOCUSED)],
             "file-browser-tree-md": [(0, UNFOCUSED)],
             "file-browser-tree-lg": [(0, UNFOCUSED)],
             "file-browser-folder-xs": [(0, UNFOCUSED)],
             "file-browser-folder-sm": [(0, UNFOCUSED)],
             "file-browser-folder-md": [(0, UNFOCUSED)],
             "file-browser-folder-lg": [(0, UNFOCUSED)],
             }


def fmt(v):
    return "%.1f" % v


class Cell:
    __slots__ = ("ch", "fg", "bg", "bold", "under")

    def __init__(self, ch):
        self.ch, self.fg, self.bg, self.bold, self.under = ch, TEXT, GROUND, False, False


def find_boxes(lines):
    """Boxes as (top, left, bottom, right), outer ones first."""
    boxes = []

    def at(r, c):
        return lines[r][c] if r < len(lines) and c < len(lines[r]) else " "

    for r, line in enumerate(lines):
        for c, ch in enumerate(line):
            if ch not in TOP_LEFT:
                continue
            right = next((k for k in range(c + 1, len(line)) if line[k] in TOP_RIGHT), None)
            if right is None:
                continue
            b = r + 1
            while b < len(lines) and at(b, c) in VERT:
                b += 1
            if b > r + 1 and at(b, c) in BOT_LEFT and at(b, right) in BOT_RIGHT:
                boxes.append((r, c, b, right))
    boxes.sort(key=lambda x: (x[2] - x[0]) * (x[3] - x[1]), reverse=True)
    return boxes


def variant(words, fallback):
    low = words.lower()
    for group, col in ((DANGER_WORDS, DANGER), (OK_WORDS, OK), (WARNING_WORDS, WARNING)):
        if any(re.search(r"(^|\W)" + re.escape(w) + r"($|\W)", low) for w in group):
            return col
    return fallback


def style_box(grid, lines, box, col):
    top, left, bot, right = box
    for r in range(top, bot + 1):
        edge = r in (top, bot) or lines[r][left] in LEFT_TEE
        for c in range(left, right + 1):
            cell = grid[r][c]
            if c in (left, right) or (edge and cell.ch in LINE_CHARS):
                cell.fg = line_colour(col)
            elif r == top and cell.ch != " ":
                # The title is bold in the box's colour, a plain box's name muted.
                if cell.ch == "✕":
                    cell.fg, cell.bold = MUTED, False
                else:
                    cell.fg, cell.bold = (MUTED if col == UNFOCUSED else col), True
    # Corners are brighter than the straight lines, the corner character
    # alone, so a box reads as its four corners first.
    tick = corner_colour(col)
    for r, c in ((top, left), (top, right), (bot, left), (bot, right)):
        if grid[r][c].ch in LINE_CHARS:
            grid[r][c].fg = tick


def line_colour(col):
    """A box's straight lines: its colour blended most of the way into the
    ground, so they sit back and the brighter corners stand out."""
    r, g, b = (int(col[i:i + 2], 16) for i in (1, 3, 5))
    ground = tuple(int(GROUND[i:i + 2], 16) for i in (1, 3, 5))
    return "#%02x%02x%02x" % tuple((v * 9 + w * 11) // 20 for v, w in zip((r, g, b), ground))


def corner_colour(col):
    """A line colour made brighter, halfway to white, for a box's corners."""
    if col == UNFOCUSED:
        return SCOPE
    r, g, b = (int(col[i:i + 2], 16) for i in (1, 3, 5))
    return "#%02x%02x%02x" % ((r + 255) // 2, (g + 255) // 2, (b + 255) // 2)


def chip(grid, r, c0, c1, col, text=GROUND, bold=True):
    for c in range(c0, c1):
        grid[r][c].bg, grid[r][c].fg, grid[r][c].bold = col, text, bold


def paint(grid, r, c0, c1, col, bold=None):
    for c in range(c0, c1):
        grid[r][c].fg = col
        if bold is not None:
            grid[r][c].bold = bold


def render(name, title, text):
    global COLS
    raw = text.rstrip("\n").split("\n")
    lines = [ln.rstrip() for ln in raw]
    sized = bool(re.search(r"-(xs|sm|md|lg|xl)$", name))
    # A pane is 72 columns, wider when a picture is drawn at a wider breakpoint.
    # A picture of one breakpoint is measured with its trailing blanks, so a
    # panel's blank right edge doesn't make it narrower than its width.
    widest = max((len(ln) for ln in (raw if sized else lines)), default=0) + 2
    # A picture of one breakpoint is exactly as wide as the component.
    COLS = widest if sized else max(72, widest)
    lines = [ln.ljust(COLS)[:COLS] for ln in lines]
    n = len(lines)
    grid = [[Cell(ch) for ch in ln] for ln in lines]
    boxes = find_boxes(lines)

    def inner_box(r, c):
        best = None
        for bx in boxes:
            if bx[0] < r < bx[2] and bx[1] < c < bx[3]:
                best = bx
        return best

    # Stray lines are unfocused, like every other line in look.md.
    for row in grid:
        for cell in row:
            if cell.ch in LINE_CHARS:
                cell.fg = line_colour(UNFOCUSED)

    # Half blocks with ▀ draw a picture, not a sparkline.
    halves = any("▀" in ln for ln in lines)
    for r, line in enumerate(lines):
        row = grid[r]
        if " · " in line:
            paint(grid, r, 0, COLS, MUTED)
        depth = 0
        for c, ch in enumerate(line):
            depth += ch == "("
            if depth and line[c - 1:c + 2] not in ("( )", "(•)") and line[c:c + 3] not in ("( )", "(•)"):
                row[c].fg = MUTED
            depth = max(0, depth - (ch == ")"))
        for m in re.finditer(r"\b(INFO|WARN|ERROR|DEBUG)\b", line):
            paint(grid, r, m.start(), m.end(), LEVELS[m.group(1)], True)
        for m in re.finditer(r"\b\d\d:\d\d:\d\d\b", line):
            paint(grid, r, m.start(), m.end(), MUTED)
        for m in re.finditer(r"\[x\]|\(•\)", line):
            paint(grid, r, m.start(), m.end(), FOCUSED)
        for m in re.finditer(r"\[ \]|\( \)|━+○\s+off", line):
            paint(grid, r, m.start(), m.end(), MUTED)
        for c, ch in enumerate(line):
            if ch in "›‹…":
                row[c].fg = MUTED
            elif ch in "⠋⟳":
                row[c].fg = FOCUSED
            elif ch == "●" and r > 0:
                row[c].fg = OK
            elif ch == "○":
                row[c].fg = MUTED
        # A heading: two or more capitalised words on the first line.
        if r == 0 and len(re.findall(r"\b[A-Z][A-Z%]+\b", line)) >= 2:
            for cell in row:
                if cell.ch not in LINE_CHARS:
                    cell.fg, cell.bold = MUTED, True
        # A calendar's day names, and the weekend under Sa and Su.
        k = line.find("Mo Tu We Th Fr Sa Su")
        if k >= 0:
            paint(grid, r, k, k + 20, MUTED)
            for rr in range(r + 1, n):
                for c in range(k + 14, k + 20):
                    if lines[rr][c].isdigit():
                        grid[rr][c].fg = MUTED
        # Bars: filled cells, the shaded rest and the counts after it, as the shots draw them.
        bar = re.search(r"[█▉▊▋▌▍▎▏▓]+░+[▓░]*", line)
        if bar:
            for c in range(bar.start(), bar.end()):
                row[c].fg = MUTED if line[c] == "░" else FOCUSED
            paint(grid, r, bar.end(), COLS, MUTED)
        for c, ch in enumerate(line):
            if ch == "░" and not bar:
                row[c].fg = MUTED
            elif ch in SPARKS and not (ch == "▄" and halves):
                row[c].fg = SPARK
            elif ch in "█▀▄" and not bar:
                near = line[max(0, c - 1):c + 2]
                row[c].fg = SPARK if not halves and any(s in SPARKS for s in near) else FOCUSED

    # Boxes take a colour from their words or their role.
    # A box hint is (top row, colour), or (top row, left column, colour) for
    # boxes side by side on the same row.
    hinted = {h[0]: h[-1] for h in BOX_HINTS.get(name, []) if len(h) == 2}
    hinted_at = {(h[0], h[1]): h[2] for h in BOX_HINTS.get(name, []) if len(h) == 3}
    for bx in boxes:
        top, left, bot, right = bx
        title = "".join(ch for ch in lines[top][left:right + 1] if ch not in LINE_CHARS)
        first = next((lines[r][left + 1:right] for r in range(top + 1, bot)
                      if lines[r][left + 1:right].strip()), "")
        body = "".join(lines[r][left + 1:right] for r in range(top + 1, bot))
        active = bool(re.search(r"\[ [^\]]+ \]|▏|▌", body))
        col = hinted_at.get((top, left)) or hinted.get(top) or variant(title + " " + first, FOCUSED if active else UNFOCUSED)
        style_box(grid, lines, bx, col)
        # Buttons stay plain, the last one in the box a chip in its colour.
        buttons = [(r, m.start(), m.end()) for r in range(top + 1, bot)
                   for m in re.finditer(r"\[ [^\]▌]+ \]", lines[r][:right])
                   if m.start() > left and inner_box(r, m.start()) == bx]
        if buttons:
            r, c0, c1 = buttons[-1]
            chip(grid, r, c0, c1, col, CHIP_TEXT)

    for r, line in enumerate(lines):
        # A button group's active part, marked ▌ inside [ ... ].
        for m in re.finditer(r"\[[^\[\]]*▌[^\[\]]*\]", line):
            k = line.index("▌", m.start())
            end = k + 1
            while end < m.end() - 1 and line[end] != "│":
                end += 1
            grid[r][k].ch = " "
            chip(grid, r, k, end, FOCUSED, CHIP_TEXT)
        # Counts, the current page and the picked day are filled badges,
        # unless the picture says its [n] is plain text, an array's count.
        for m in re.finditer(r"\[(\d+)\]", line if name not in PLAIN_COUNTS else ""):
            grid[r][m.start()].ch = grid[r][m.end() - 1].ch = " "
            chip(grid, r, m.start(), m.end(), FOCUSED, GROUND)
        # The text cursor is a focused block.
        for c, ch in enumerate(line):
            if ch == "▏":
                grid[r][c].ch, grid[r][c].bg = " ", FOCUSED

    for text_, style, only in HINTS.get(name, []):
        kind, col = style.split()
        # "@3-40" picks columns 3 to 39 instead of finding text.
        span = re.fullmatch(r"@(\d+)-(\d+)", text_)
        for r, line in enumerate(lines):
            if span:
                k = int(span.group(1))
                text_ = " " * max(0, min(int(span.group(2)), COLS) - k)
            else:
                k = line.find(text_)
            if k < 0 or (only is not None and r != only):
                continue
            if kind == "under":
                # "under COLOUR": the key letter of a menu item, underlined in that colour.
                for c in range(k, min(k + len(text_), COLS)):
                    grid[r][c].under, grid[r][c].fg = True, col
            elif kind == "chip":
                chip(grid, r, k, k + len(text_), col, CHIP_TEXT if col != MODE else MODE_TEXT)
            else:
                paint(grid, r, k, k + len(text_), col, kind == "bold")
            break

    # Selection: a row with a ▌ outside a button is a glowing row across
    # its list, the box or column it sits in, or the whole pane: a dark cyan
    # ground, a thin glowing edge and bright text, the Tron look.
    # A column divider runs down every row that has dividers at all, so a
    # header or hint line above or below the columns doesn't hide it.
    glow_rows = []
    ruled = [ln for ln in lines if ln.count("│") + ln.count("┃") > 2]
    dividers = [c for c in range(COLS) if all(ln[c] in "│┃" for ln in ruled)] if len(ruled) > 1 else []
    for r, line in enumerate(lines):
        for c, ch in enumerate(line):
            if ch != "▌" or grid[r][c].ch != "▌":
                continue
            bx = inner_box(r, c)
            lo, hi = (bx[1] + 1, bx[3]) if bx else (0, COLS)
            lo = max([lo] + [d + 1 for d in dividers if d < c])
            hi = min([hi] + [d for d in dividers if d > c])
            grid[r][c].ch = " "
            for k in range(lo, hi):
                cell = grid[r][k]
                # Plain text turns bright; coloured text and blocks on the row stay.
                if cell.bg == GROUND:
                    cell.bg = SELECT
                if cell.fg in (TEXT, MUTED):
                    cell.fg = GLOW
                cell.bold = True
            glow_rows.append((r, lo, hi))

    # A scrollbar: a heavy ┃ just inside a box's right border is the thumb,
    # in the view chip's cyan; the light │ above and below it is the track.
    for r, line in enumerate(lines):
        for c in range(1, COLS - 1):
            if line[c] == "┃" and line[c + 1] == "│":
                grid[r][c].fg = TRON  # scrollbar thumb

    # Bars: a shaded band inside the box, never a line.
    for row_i in BAND_HINTS.get(name, []):
        # A band is a row, or (row, last column) for a panel only as wide as it needs.
        row_i, stop = row_i if isinstance(row_i, tuple) else (row_i, None)
        boxed = lines[row_i][:1] in ("│", "┃")
        end = max((len(ln) for ln in lines), default=COLS) if not boxed else COLS
        for k in range(1 if boxed else 0, min(end, COLS, stop or COLS)):
            if boxed and k > 1 and lines[row_i][k:k + 1] in ("│", "┃", ""):
                break
            if grid[row_i][k].bg == GROUND:
                grid[row_i][k].bg = FIELD if row_i in FIELD_HINTS.get(name, []) else BAR

    # Tiles, Tron style: a dark tile with a thin glowing edge, its name on
    # one or two rows and its size, its top right corner cut at 45 degrees, two cells across and a row
    # down. A folder has a second layer, a back sheet half a row up and one
    # column right, cut the same way. The selected tile glows brighter.
    shapes = []
    on_top = []  # cell grounds inside a panel, drawn over it
    for r, lo, hi in glow_rows:
        on_top.extend((r, k, grid[r][k].bg) for k in range(lo, hi) if grid[r][k].bg not in (SELECT, GROUND))
        y0, y1 = PAD + r * CH + 1, PAD + (r + 1) * CH - 1
        x0, x1 = PAD + lo * CW + 1, PAD + hi * CW - 1
        shapes.append(([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], SELECT, GLOW, 0.9, True))
    for t in TILE_HINTS.get(name, []):
        r0, c0, r1, c1, sel, tag_row, tag_colour, size_row, folder = t
        for r in range(r0 + 1, r1):
            for k in range(c0, c1 - 1):
                cell = grid[r][k]
                cell.bg = GROUND
                cell.fg = MUTED if r == size_row else TEXT
                # The name takes one or two rows above the size.
                name_row = tag_row <= r < size_row
                cell.bold = name_row and (tag_colour != TEXT or sel)
                if name_row:
                    cell.fg = GLOW if sel else (TRON if folder else tag_colour)
        xl, xr = PAD + c0 * CW, PAD + (c1 - 1) * CW
        yt, yb = PAD + (r0 + 1) * CH, PAD + r1 * CH
        edge = GLOW if sel else (TRON if folder else FILE_EDGE)
        fill = FIELD if sel else (FOLDER_FILL if folder else FILE_FILL)
        cut = lambda x0, x1, y0, y1: [(x0, y0), (x1 - 2 * CW, y0), (x1, y0 + CH), (x1, y1), (x0, y1)]
        if folder:
            shapes.append((cut(xl + CW, xr + CW, yt - CH / 2, yb - CH), SHEET_FILL, edge, 0.45, sel))
        shapes.append((cut(xl, xr, yt, yb), fill, edge, 1, sel))

    # Panels, Tron style: a dark panel with a thin glowing edge, like a menu's
    # drop-down. A selected row inside glows.
    for pn in PANEL_HINTS.get(name, []):
        r0, c0, r1, c1 = pn["at"]
        r1, c1 = min(r1, len(grid)), min(c1, COLS)
        for r in range(r0, r1):
            for k in range(c0, c1):
                if grid[r][k].bg != GROUND:
                    on_top.append((r, k, grid[r][k].bg))
                grid[r][k].bg = GROUND
        xl, xr = PAD + c0 * CW, PAD + c1 * CW
        yt, yb = PAD + r0 * CH, PAD + r1 * CH
        # Square corners unless the panel asks for a cut one, like a folder tile.
        cut = CW * 2 if pn.get("cut") else 0
        edge = pn.get("edge", TRON)
        shapes.append(([(xl, yt), (xr - cut, yt), (xr, yt + cut), (xr, yb), (xl, yb)], pn.get("fill", "#07141a"), edge, 1, False))
        # A lit row: a toggle's whole row in its state's colour.
        for lr, fill, lit_edge, strength in pn.get("lit", []):
            y0, y1 = PAD + lr * CH + 1, PAD + (lr + 1) * CH - 1
            shapes.append(([(xl + 2, y0), (xr - 2, y0), (xr - 2, y1), (xl + 2, y1)], fill, lit_edge, strength, False))
        for sr in pn.get("selected", []):
            y0, y1 = PAD + sr * CH + 1, PAD + (sr + 1) * CH - 1
            shapes.append(([(xl + 2, y0), (xr - 2, y0), (xr - 2, y1), (xl + 2, y1)], pn.get("sel_fill", "#0f3b47"), GLOW, 0.9, True))

    # A file's kind swatch: ▮ before a name is a blank cell coloured by
    # what the name is, drawn last so a selection band keeps it.
    for r, line in enumerate(lines):
        for m in re.finditer("▮ ?([^ │┃]+)", line):
            word = m.group(1)
            ext = word.rsplit(".", 1)[-1].rstrip("…") if "." in word else ""
            colour = (INFO if word.endswith("/") or word.endswith("…") and "." not in word
                      else KINDS.get(ext, MUTED))
            cell = grid[r][m.start()]
            # A kind mark a terminal can draw: a thin bar, a dot or a small square.
            mark = {"bar": "▎", "dot": "●", "square": "■",
                    "shapes": "■" if word.endswith("/") else "●"}.get(SWATCH)
            if mark:
                cell.ch, cell.fg = mark, colour
            else:
                cell.ch, cell.bg = " ", colour
            # The name itself: folders and programs in their colour, the rest plain.
            if word.endswith("/") or ext in EXECUTABLE:
                for k in range(m.start(1), m.end(1)):
                    if grid[r][k].fg == MATCH:
                        continue  # a matched letter keeps its highlight
                    grid[r][k].fg = INFO if word.endswith("/") else OK
                    grid[r][k].bold = word.endswith("/")
        # Permissions: each letter in its own colour, as ls tools draw them.
        for m in re.finditer(r"(?<![\w-])[dl-][rwx-]{9}(?![\w-])", line):
            for k, ch in enumerate(m.group(0)):
                grid[r][m.start() + k].fg = PERMS[ch]

    rows = max(n + 2, MIN_ROWS)
    width, height = round(COLS * CW + 2 * PAD), rows * CH + 2 * PAD
    t = html.escape(title, quote=True)
    out = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" width="%d" height="%d" role="img" aria-label="%s">'
           % (width, height, width, height, t),
           '<rect width="%d" height="%d" rx="8" fill="%s"/>' % (width, height, FRAME),
           '<g font-family="%s" font-size="14.2" xml:space="preserve">' % FONT]
    blank = [[Cell(" ") for _ in range(COLS)] for _ in range(rows - 1 - n)]
    for r, row in enumerate(grid + blank):
        y = PAD + r * CH
        c = 0
        while c < COLS:
            k = c
            while k < COLS and row[k].bg == row[c].bg:
                k += 1
            out.append(rect(c, y, k - c, row[c].bg))
            c = k
    for points, fill, edge, strength, sel in shapes:
        pts = " ".join("%s,%s" % (fmt(x), fmt(y)) for x, y in points)
        # The glow: a wide faint stroke under the thin one.
        out.append('<polygon points="%s" fill="none" stroke="%s" stroke-width="%s" stroke-opacity="%s" stroke-linejoin="round"/>'
                   % (pts, edge, 6 if sel else 4, fmt((0.35 if sel else 0.16) * strength)))
        out.append('<polygon points="%s" fill="%s" stroke="%s" stroke-width="1.2" stroke-opacity="%s"/>'
                   % (pts, fill, edge, fmt(strength)))
    # One shape per run of same-coloured cells, so a block has no seams.
    on_top.sort()
    i = 0
    while i < len(on_top):
        r, k, bg = on_top[i]
        j = i + 1
        while j < len(on_top) and on_top[j] == (r, on_top[j - 1][1] + 1, bg):
            j += 1
        out.append(rect(k, PAD + r * CH, j - i, bg))
        i = j
    out.extend(geometry(grid + blank))
    for r, row in enumerate(grid + blank):
        out.extend(runs(row, PAD + r * CH))
    # The status line: the mode chip, the pane's name, and its place at the right.
    y = PAD + (rows - 1) * CH
    name = name if len(name) <= COLS - 10 else name[:COLS - 11] + "…"
    status = [Cell(ch) for ch in ((" I  " + name).ljust(COLS - 4) + "1>1 ")]
    status[1].fg, status[1].bold = MODE_TEXT, True
    paint([status], 0, 4, 4 + len(name), MUTED)
    out.append(rect(0, y, 3, MODE))
    out.extend(runs(status, y))
    return "".join(out) + "</g></svg>\n"


def rect(c, y, w, fill):
    return '<rect x="%s" y="%s" width="%s" height="%d" fill="%s"/>' % (
        fmt(PAD + c * CW), fmt(y), fmt(w * CW), CH, fill)


# Box drawing and block characters are drawn as lines and rects, not
# glyphs, so neighbours join whatever font the viewer has. The table is
# shared with crates/i3tui-app/examples/docshots.rs.
CELLS = json.loads((Path(__file__).resolve().parent / "cells.json").read_text())["cells"]
# Stroke widths, and how far each line of a double one sits off the centre.
WIDTH = {"l": 1.2, "h": 2.2, "d": 1.0}
GAP = 1.5
OPPOSITE = {"u": "d", "d": "u", "l": "r", "r": "l"}
SIDES = {"u": "lr", "d": "lr", "l": "ud", "r": "ud"}


def num(v):
    return ("%.2f" % v).rstrip("0").rstrip(".")


def cell_shapes(spec, x0, y0):
    """One cell's lines, curves and rects, from its entry in cells.json.

    Lines are (x0, y0, x1, y1, weight) and run along an axis. A curve is
    (path data, weight). A rect is (x, y, width, height, opacity).
    """
    cx, cy = x0 + CW / 2, y0 + CH / 2
    lines, curves, rects = [], [], []
    for fx, fy, fw, fh in spec.get("rects", []):
        rects.append((x0 + fx * CW, y0 + fy * CH, fw * CW, fh * CH, spec.get("opacity", 1)))
    diag = spec.get("diag")
    if diag:
        if diag in "/x":
            curves.append(("M%s %sL%s %s" % (num(x0), num(y0 + CH), num(x0 + CW), num(y0)), "l"))
        if diag in "\\x":
            curves.append(("M%s %sL%s %s" % (num(x0), num(y0), num(x0 + CW), num(y0 + CH)), "l"))
    arms = {d: w for d, w in zip("urdl", spec.get("arms", "....")) if w != "."}
    if spec.get("round"):
        # A rounded corner: one curve from one arm's end to the other's.
        ends = {"u": (cx, y0), "d": (cx, y0 + CH), "l": (x0, cy), "r": (x0 + CW, cy)}
        (hx, hy), (vx, vy) = ends["l" if "l" in arms else "r"], ends["u" if "u" in arms else "d"]
        curves.append(("M%s %sQ%s %s %s %s" % tuple(map(num, (hx, hy, cx, cy, vx, vy))), arms["u" if "u" in arms else "d"]))
        return lines, curves, rects

    def arm_line(a, short, offset, weight):
        # From the centre to the edge, `offset` across the arm. It starts
        # `short` before the centre (past it when negative), and half its
        # width further in so corners have no notch.
        w = WIDTH[weight] / 2
        if a in "lr":
            sign = 1 if a == "r" else -1
            edge = x0 + CW if a == "r" else x0
            return (cx + sign * (short - w), cy + offset, edge, cy + offset, weight)
        sign = 1 if a == "d" else -1
        edge = y0 + CH if a == "d" else y0
        return (cx + offset, cy + sign * (short - w), cx + offset, edge, weight)

    for a, weight in arms.items():
        opp, sides = OPPOSITE[a], SIDES[a]
        cross = [arms.get(s) for s in sides]
        if weight != "d":
            # A single line meeting a double one stops at its near line
            # when that runs through, and reaches its far line at a corner.
            start = 0
            if "d" in cross and opp not in arms:
                start = GAP if all(cross) else -GAP
            lines.append(arm_line(a, start, 0, weight))
            continue
        for side in sides:
            other = sides.replace(side, "")
            offset = -GAP if side in "ul" else GAP
            if side in arms:
                start = GAP if arms[side] == "d" else 0
            elif opp in arms:
                start = 0
            elif arms.get(other) == "d":
                start = -GAP
            else:
                start = 0
            lines.append(arm_line(a, start, offset, weight))
    dash = spec.get("dash")
    if dash:
        lines = [piece for line in lines for piece in dashed(line, dash, x0, y0)]
    return lines, curves, rects


def dashed(line, n, x0, y0):
    """A dashed cell's line cut into n dashes with gaps between them."""
    lx0, ly0, lx1, ly1, weight = line
    horizontal = ly0 == ly1
    base, size = (x0, CW) if horizontal else (y0, CH)
    lo, hi = sorted((lx0, lx1) if horizontal else (ly0, ly1))
    step = size / n
    out = []
    for i in range(n):
        a, b = max(lo, base + i * step + step * 0.2), min(hi, base + (i + 1) * step - step * 0.2)
        if b > a:
            out.append((a, ly0, b, ly1, weight) if horizontal else (lx0, a, lx1, b, weight))
    return out


def merge_lines(lines):
    """Touching lines on one axis joined into one, so a long rule is one stroke."""
    out = []
    for horizontal in (True, False):
        group = {}
        for x0, y0, x1, y1, w, fg in lines:
            if (y0 == y1) != horizontal:
                continue
            if horizontal:
                group.setdefault((fg, w, round(y0, 2)), []).append((min(x0, x1), max(x0, x1)))
            else:
                group.setdefault((fg, w, round(x0, 2)), []).append((min(y0, y1), max(y0, y1)))
        for (fg, w, at), spans in group.items():
            spans.sort()
            lo, hi = spans[0]
            for a, b in spans[1:] + [(None, None)]:
                if a is not None and a <= hi + 0.01:
                    hi = max(hi, b)
                    continue
                out.append((fg, w, (lo, at, hi, at) if horizontal else (at, lo, at, hi)))
                lo, hi = a, b
    return out


def geometry(rows):
    """Every line and block character in `rows` as SVG paths, one per colour and weight."""
    lines, curves, rects = [], {}, []
    for r, row in enumerate(rows):
        y = PAD + r * CH
        for c, cell in enumerate(row):
            spec = CELLS.get(cell.ch)
            if spec is None:
                continue
            ls, cs, rs = cell_shapes(spec, PAD + c * CW, y)
            lines.extend(line + (cell.fg,) for line in ls)
            for d, w in cs:
                curves.setdefault((cell.fg, w), []).append(d)
            rects.extend((rx, ry, rw, rh, op, cell.fg) for rx, ry, rw, rh, op in rs)
    out = []
    # Rects of one colour side by side become one.
    rects.sort(key=lambda t: (t[5], t[4], round(t[1], 2), round(t[3], 2), t[0]))
    fills = {}
    i = 0
    while i < len(rects):
        x, y, w, h, op, fg = rects[i]
        j = i + 1
        while (j < len(rects) and rects[j][1:2] + rects[j][3:] == (y, h, op, fg)
               and abs(rects[j][0] - (x + w)) < 0.01):
            w = rects[j][0] + rects[j][2] - x
            j += 1
        fills.setdefault((fg, op), []).append("M%sh%sv%sh-%sz" % (" ".join((num(x), num(y))), num(w), num(h), num(w)))
        i = j
    for (fg, op), d in fills.items():
        extra = ' fill-opacity="%s"' % num(op) if op != 1 else ""
        out.append('<path d="%s" fill="%s"%s/>' % ("".join(d), fg, extra))
    strokes = {}
    for fg, w, (x0, y0, x1, y1) in merge_lines(lines):
        strokes.setdefault((fg, w), []).append(
            "M%s %sH%s" % (num(x0), num(y0), num(x1)) if y0 == y1 else "M%s %sV%s" % (num(x0), num(y0), num(y1)))
    for (fg, w), d in curves.items():
        strokes.setdefault((fg, w), []).extend(d)
    for (fg, w), d in strokes.items():
        out.append('<path d="%s" fill="none" stroke="%s" stroke-width="%s"/>' % ("".join(d), fg, num(WIDTH[w])))
    return out


def runs(row, y):
    """One <text> per word of one style, split as the shots split them."""
    res, c = [], 0
    while c < COLS:
        if row[c].ch == " " or row[c].ch in CELLS:
            c += 1
            continue
        key = (row[c].fg, row[c].bold, row[c].under)
        k = c + 1
        while (k < COLS and row[k].ch != " " and row[k].ch not in CELLS
               and (row[k].fg, row[k].bold, row[k].under) == key):
            k += 1
        s = "".join(cell.ch for cell in row[c:k])
        extra = (' font-weight="bold"' if key[1] else "") + (' text-decoration="underline"' if key[2] else "")
        res.append('<text x="%s" y="%s" fill="%s" textLength="%s" lengthAdjust="spacing"%s>%s</text>' % (
            fmt(PAD + c * CW), fmt(y + 13), key[0], fmt((k - c) * CW), extra, html.escape(s, quote=False)))
        c = k
    return res


def example_block(md):
    m = re.search(r"^## Example\s*\n(.*?)(?=^## |\Z)", md, re.S | re.M)
    for body in (m.group(1) if m else "", md):
        b = re.search(r"```text\n(.*?)```", body, re.S)
        if b:
            return b.group(1)
    return None


# Each page can keep its pictures' hints in shots/hints/PAGE.py, using the
# colour names above. Its tables are merged into the ones here.
def load_hints():
    for f in sorted((Path(__file__).resolve().parent / "hints").glob("*.py")):
        ns = dict(globals())
        exec(compile(f.read_text(), str(f), "exec"), ns)
        for table in ("HINTS", "BAND_HINTS", "FIELD_HINTS", "BOX_HINTS", "TILE_HINTS", "PANEL_HINTS", "PLAIN_COUNTS"):
            globals()[table].update(ns.get("PAGE_" + table, {}))


def main():
    load_hints()
    OUT.mkdir(parents=True, exist_ok=True)
    count = 0
    for d in DIRS:
        for page in sorted((DOCS / d).glob("*.md")):
            if page.name == "index.md":
                continue
            md = page.read_text()
            h1 = re.search(r"^# (.+)$", md, re.M)
            title = "%s drawn in the i3tui theme" % (h1.group(1).strip() if h1 else page.stem)
            # Layout pages have no main picture, only the marked ones below.
            block = example_block(md) if d not in ("layout", "customize") else None
            if block is None:
                if d not in ("layout", "customize"):
                    print("no mockup in", page)
                    continue
            else:
                count += draw_main(page, md, title, block)
                md = page.read_text()
            count += draw_marked(page, md)
    print("drew %d pictures" % count)


def draw_main(page, md, title, block):
    svg = render(page.stem, title, block)
    target = OUT / (page.stem + ".svg")
    if not target.exists() or target.read_text() != svg:
        target.write_text(svg)
    line = "![%s](../img/components/%s.svg)" % (title, page.stem)
    if "../img/components/%s.svg" % page.stem not in md:
        md = re.sub(r"^(## Example[ \t]*\n)", lambda m: m.group(1) + "\n" + line + "\n", md, count=1, flags=re.M)
        page.write_text(md)
    return 1


def draw_marked(page, md):
    """A text block right after a <!-- svg: NAME --> marker is drawn to NAME.svg."""
    count = 0
    for extra in re.finditer(r"<!-- svg: ([a-z0-9-]+) -->\n```text\n(.*?)```", md, re.S):
        name, body = extra.group(1), extra.group(2)
        svg = render(name, "%s drawn in the i3tui theme" % name, body)
        target = OUT / (name + ".svg")
        if not target.exists() or target.read_text() != svg:
            target.write_text(svg)
        ref = "../img/components/%s.svg" % name
        if ref not in md:
            md = md.replace("<!-- svg: %s -->" % name, "![%s](%s)\n\n<!-- svg: %s -->" % (name.replace("-", " "), ref, name), 1)
            page.write_text(md)
        count += 1
    return count


if __name__ == "__main__":
    main()
