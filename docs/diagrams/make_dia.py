"""Writes docs/diagrams/i3tui.dia: the kernel, its modules, the frame flow,
the tiling system and the component catalog."""
import sys
from xml.sax.saxutils import escape

OUT = sys.argv[1]
objs = []
nid = [0]
FONT_H = 0.6
CHAR_W = 0.34


def new_id():
    nid[0] += 1
    return f"O{nid[0]}"


def color(c):
    return f'<dia:color val="{c}"/>'


def text_comp(s, x, y, h=FONT_H, align=1, bold=False, col="#000000"):
    style = 80 if bold else 0
    return (
        '<dia:composite type="text">'
        f'<dia:attribute name="string"><dia:string>#{escape(s)}#</dia:string></dia:attribute>'
        f'<dia:attribute name="font"><dia:font family="sans" style="{style}" name="Helvetica"/></dia:attribute>'
        f'<dia:attribute name="height"><dia:real val="{h}"/></dia:attribute>'
        f'<dia:attribute name="pos"><dia:point val="{x},{y}"/></dia:attribute>'
        f'<dia:attribute name="color">{color(col)}</dia:attribute>'
        f'<dia:attribute name="alignment"><dia:enum val="{align}"/></dia:attribute>'
        "</dia:composite>"
    )


class Box:
    def __init__(self, x, y, w, h):
        self.x, self.y, self.w, self.h = x, y, w, h
        self.id = None

    def n(self):
        return (self.x + self.w / 2, self.y, 2)

    def s(self):
        return (self.x + self.w / 2, self.y + self.h, 13)

    def wst(self):
        return (self.x, self.y + self.h / 2, 7)

    def e(self):
        return (self.x + self.w, self.y + self.h / 2, 8)


def width_for(label):
    return max(len(line) for line in label.split("\n")) * CHAR_W + 1.0


def node(x, y, label, w=None, fill="#ffffff", border="#333333", h=None, bold=False):
    """A flowchart box with centred text; returns its Box with id."""
    lines = label.split("\n")
    w = w or width_for(label)
    h = h or len(lines) * FONT_H * 1.25 + 0.6
    oid = new_id()
    ty = y + h / 2 - (len(lines) - 1) * FONT_H * 0.6 + FONT_H * 0.3
    objs.append(
        f'<dia:object type="Flowchart - Box" version="0" id="{oid}">'
        f'<dia:attribute name="elem_corner"><dia:point val="{x},{y}"/></dia:attribute>'
        f'<dia:attribute name="elem_width"><dia:real val="{w}"/></dia:attribute>'
        f'<dia:attribute name="elem_height"><dia:real val="{h}"/></dia:attribute>'
        f'<dia:attribute name="border_width"><dia:real val="0.06"/></dia:attribute>'
        f'<dia:attribute name="border_color">{color(border)}</dia:attribute>'
        f'<dia:attribute name="inner_color">{color(fill)}</dia:attribute>'
        '<dia:attribute name="show_background"><dia:boolean val="true"/></dia:attribute>'
        '<dia:attribute name="corner_radius"><dia:real val="0.3"/></dia:attribute>'
        '<dia:attribute name="padding"><dia:real val="0.2"/></dia:attribute>'
        '<dia:attribute name="text_fitting"><dia:enum val="0"/></dia:attribute>'
        f'<dia:attribute name="text">{text_comp(label, x + w / 2, ty, bold=bold)}</dia:attribute>'
        "</dia:object>"
    )
    b = Box(x, y, w, h)
    b.id = oid
    return b


def area(x, y, w, h, title, fill, border="#888888"):
    """A section background with a title at its top left."""
    oid = new_id()
    objs.append(
        f'<dia:object type="Standard - Box" version="0" id="{oid}">'
        f'<dia:attribute name="elem_corner"><dia:point val="{x},{y}"/></dia:attribute>'
        f'<dia:attribute name="elem_width"><dia:real val="{w}"/></dia:attribute>'
        f'<dia:attribute name="elem_height"><dia:real val="{h}"/></dia:attribute>'
        f'<dia:attribute name="border_width"><dia:real val="0.05"/></dia:attribute>'
        f'<dia:attribute name="border_color">{color(border)}</dia:attribute>'
        f'<dia:attribute name="inner_color">{color(fill)}</dia:attribute>'
        '<dia:attribute name="show_background"><dia:boolean val="true"/></dia:attribute>'
        '<dia:attribute name="line_style"><dia:enum val="0"/></dia:attribute>'
        '<dia:attribute name="corner_radius"><dia:real val="0.4"/></dia:attribute>'
        "</dia:object>"
    )
    label(x + 0.5, y + 1.0, title, h=0.8, bold=True, align=0)
    b = Box(x, y, w, h)
    b.id = None
    return b


def label(x, y, s, h=FONT_H, bold=False, align=0, col="#000000"):
    oid = new_id()
    objs.append(
        f'<dia:object type="Standard - Text" version="1" id="{oid}">'
        f'<dia:attribute name="obj_pos"><dia:point val="{x},{y}"/></dia:attribute>'
        f'<dia:attribute name="text">{text_comp(s, x, y, h=h, align=align, bold=bold, col=col)}</dia:attribute>'
        '<dia:attribute name="valign"><dia:enum val="3"/></dia:attribute>'
        "</dia:object>"
    )


def arrow(a, b, text=None, dashed=False, col="#333333"):
    """A line from point a to point b; each is (x, y, conn) from a Box
    side, connected when its box has an id."""
    (ax, ay, ac), abox = a
    (bx, by, bc), bbox = b
    oid = new_id()
    conns = ""
    if abox.id or bbox.id:
        conns = "<dia:connections>"
        if abox.id:
            conns += f'<dia:connection handle="0" to="{abox.id}" connection="{ac}"/>'
        if bbox.id:
            conns += f'<dia:connection handle="1" to="{bbox.id}" connection="{bc}"/>'
        conns += "</dia:connections>"
    objs.append(
        f'<dia:object type="Standard - Line" version="0" id="{oid}">'
        f'<dia:attribute name="conn_endpoints"><dia:point val="{ax},{ay}"/><dia:point val="{bx},{by}"/></dia:attribute>'
        f'<dia:attribute name="line_color">{color(col)}</dia:attribute>'
        f'<dia:attribute name="line_width"><dia:real val="0.05"/></dia:attribute>'
        f'<dia:attribute name="line_style"><dia:enum val="{4 if dashed else 0}"/></dia:attribute>'
        '<dia:attribute name="end_arrow"><dia:enum val="22"/></dia:attribute>'
        '<dia:attribute name="end_arrow_length"><dia:real val="0.4"/></dia:attribute>'
        '<dia:attribute name="end_arrow_width"><dia:real val="0.4"/></dia:attribute>'
        f"{conns}</dia:object>"
    )
    if text:
        label((ax + bx) / 2 + 0.2, (ay + by) / 2 - 0.1, text, h=0.5, col="#555555")


def at(box, side):
    return (getattr(box, side)(), box)


KERNEL = "#dbe9f6"
MOD = "#e6f4ea"
APP = "#fdf2d0"
TILE = "#f3e5f5"
COMP = "#fff7e6"
FLOW = "#eef1f5"

label(1, 1.5, "i3tui: a microkernel for terminal UIs. Everything is a container.", h=1.2, bold=True)
label(1, 2.7, "Diagram source: docs/diagrams/i3tui.dia", h=0.55, col="#666666")

# ---------- 1. Crates and modules ----------
area(1, 4, 98, 30, "1. Crates and modules (arrows: depends on)", "#fafafa")
facade = node(38, 6, "i3tui\nre-exports, Bootstrap components, App::builder()", w=24, fill=APP, bold=True)
app = node(40, 10.5, "i3tui-app\nterminal runner: set up / restore, loop, signals, clipboard", w=20, fill=APP)
arrow(at(facade, "s"), at(app, "n"))

mods = [
    ("i3tui-layout\nsplit, tabbed, stacked,\ncarousel, floating,\ngrid / Row / Col, breakpoints", MOD),
    ("i3tui-theme\nroles, Palette, Variant,\nbootstrap-dark/light,\nTOML themes", MOD),
    ("i3tui-widgets\nwidgets as containers\n(from ctm-widgets)", MOD),
    ("i3tui-tiles\ni3 tiling as containers,\nchrome: bar, command line,\nmenus, picker, help", TILE),
    ("i3tui-data\nlive feeds as hooks,\non tokio", MOD),
    ("your module\nsame Module API\nas the built-in ones", "#ffffff"),
]
mx = 3
mod_boxes = []
for text, fill in mods:
    b = node(mx, 15.5, text, w=14.5, h=4.0, fill=fill)
    mod_boxes.append(b)
    mx += 16
core = node(mod_boxes[3].x, 21, "i3tui-core\npure i3 model: tree, commands,\nkeys, keymaps, config grammar", w=14.5, h=3.2, fill=TILE)
arrow(at(mod_boxes[3], "s"), at(core, "n"))
arrow(at(mod_boxes[2], "e"), at(mod_boxes[3], "wst"), text="")
arrow(at(app, "s"), ((app.x + app.w / 2, 15.3, 0), Box(0, 0, 0, 0)), text="loads modules")

# kernel area
kx, ky, kw, kh = 3, 25.5, 94, 7.5
karea = area(kx, ky, kw, kh, "i3tui-kernel (depends on ratatui-core only, no terminal I/O)", KERNEL, border="#4a78a8")
parts = [
    "container tree\n(generational arena)",
    "components, props,\nhooks, context",
    "reconciler\n(keys, dirty subtrees)",
    "layout protocol\nmeasure / arrange + cache",
    "events, focus,\nTab order, bubbling",
    "scheduler\n(input first, frame pacing)",
    "module registry\n+ message bus",
    "instrumentation\nspans + metrics per container",
]
px = kx + 0.6
for p in parts:
    node(px, ky + 1.8, p, w=11.0, h=2.4, fill="#ffffff", border="#4a78a8")
    px += 11.6
label(kx + 0.6, ky + 5.6, "Headless: mount, send events, draw into a Buffer, assert. Time is passed in, never read.", h=0.55, col="#333333")
for b in mod_boxes:
    if b is mod_boxes[3]:
        continue
    arrow(at(b, "s"), ((b.x + b.w / 2, ky, 0), karea))
arrow(at(core, "s"), ((core.x + core.w / 2, ky, 0), karea))

# ---------- 2. Frame flow ----------
fy = 36
area(1, fy, 98, 13, "2. A key press to a frame on screen (target: p99 under 4 ms)", FLOW)
steps = [
    "terminal\ninput",
    "i3tui-app\nreads all\npending input",
    "kernel routes:\nfocused container,\nthen bubbles up",
    "callback or\nkeymap updates\nstate (hook)",
    "container\nmarked dirty",
    "scheduler\ncoalesces,\none frame",
    "render dirty\nsubtrees only",
    "layout\n(cached by area,\nprops, children)",
    "draw changed\nrects into\nBuffer",
    "ratatui diff,\nsynchronized\noutput",
]
sx = 2.2
prev = None
for s in steps:
    b = node(sx, fy + 2.2, s, w=8.2, h=3.6, fill="#ffffff")
    if prev:
        arrow(at(prev, "e"), at(b, "wst"))
    prev = b
    sx += 9.6
inst = node(30, fy + 8, "instrumentation (when on): a span per step per container,\nnamed by tree path, e.g. root/main/Card#stats/Table", w=38, h=2.4, fill="#ffffff", border="#4a78a8")
label(2.2, fy + 12.2, "Slow work (data, files) runs on tokio and comes back as an event, so nothing here waits on it.", h=0.55)

# ---------- 3. Tiling system ----------
ty0 = 51
area(1, ty0, 98, 30, "3. The tiling system: tiling is a container whose state is the i3 tree", "#fbf7fc", border="#9c6fae")
keys = node(3, ty0 + 3, "keymaps, leader key,\nmouse", w=11, h=2.6, fill=TILE)
cmd = node(17, ty0 + 3, "chrome: command line,\nmenu (i3 commands)", w=12, h=2.6, fill=TILE)
bus = node(32, ty0 + 3, "message bus\n'tiling command'", w=10, h=2.6, fill=KERNEL, border="#4a78a8")
tiling = node(45, ty0 + 2.6, "Tiling container\nstate: i3 tree (i3tui-core)\nfocus, marks, scratchpad", w=17, h=3.4, fill=TILE, bold=True)
arrow(at(keys, "e"), at(cmd, "wst"))
arrow(at(cmd, "e"), at(bus, "wst"))
arrow(at(bus, "e"), at(tiling, "wst"))
label(43, ty0 + 2.2, "update state", h=0.5, col="#555555")

ws1 = node(34, ty0 + 8.5, "Workspace 1", w=10, fill="#ffffff")
ws2 = node(55, ty0 + 8.5, "Workspace 2", w=10, fill="#ffffff")
arrow(at(tiling, "s"), at(ws1, "n"))
arrow(at(tiling, "s"), at(ws2, "n"))
split = node(29.5, ty0 + 12.5, "container\nlayout: split h at lg and up,\ntabbed below lg", w=19, fill="#ffffff")
arrow(at(ws1, "s"), at(split, "n"))
pane_a = node(25, ty0 + 17.5, "pane: files\nTree widget", w=9, fill=COMP)
stack = node(38, ty0 + 17.5, "container\nlayout: stacked\nhidden below sm", w=11, fill="#ffffff")
arrow(at(split, "s"), at(pane_a, "n"))
arrow(at(split, "s"), at(stack, "n"))
pane_b = node(33, ty0 + 23, "pane: logs\nLogView", w=9, fill=COMP)
pane_c = node(44, ty0 + 23, "pane: stats\nCard > Chart", w=9, fill=COMP)
arrow(at(stack, "s"), at(pane_b, "n"))
arrow(at(stack, "s"), at(pane_c, "n"))
flo = node(54, ty0 + 12.5, "floating container\n(Offcanvas, Modal,\nscratchpad)", w=12, fill="#ffffff")
arrow(at(ws2, "s"), at(flo, "n"))
bp = node(3, ty0 + 12.5, "breakpoints\n(context from root:\nterminal width)", w=12, fill=MOD)
arrow(at(bp, "e"), at(split, "wst"), dashed=True)
label(16, ty0 + 13.6, "read by layouts", h=0.5, col="#555555")

# right side: what changes at breakpoints
label(68, ty0 + 4, "Same tree at three widths", h=0.7, bold=True)
wide = node(68, ty0 + 5.5, "lg, 160 cols:  [ files | logs / stats (stacked) ]", w=29, fill="#ffffff")
mid = node(68, ty0 + 9, "md, 110 cols:  tabs [ files ][ logs / stats ]", w=29, fill="#ffffff")
narrow = node(68, ty0 + 12.5, "xs, 50 cols:  tabs [ files ]  (stack hidden below sm)", w=29, fill="#ffffff")
label(68, ty0 + 17, "Rules", h=0.7, bold=True)
rules = [
    "A pane is a container like any other: a Card can hold a tiling",
    "container, and a pane can hold a Card.",
    "i3 commands (focus, move, split, layout) are state updates sent",
    "on the bus, so undo, saving and instrumentation see them all.",
    "Crossing a breakpoint keeps state, scroll and focus; a hidden",
    "focused pane hands focus to its nearest visible sibling and",
    "gets it back when it shows again.",
]
for i, r in enumerate(rules):
    label(68, ty0 + 18.3 + i * 0.85, r, h=0.55)

# ---------- 4. Components ----------
cy = 83
area(1, cy, 98, 27, "4. Components (every one is a container; arrows not drawn)", "#fffcf5", border="#c9a227")
groups = [
    ("Layout (i3tui-layout)", MOD, ["Container", "Row", "Col", "Split", "Tabbed", "Stacked", "Carousel", "Floating", "Stack (kernel)"]),
    ("Bootstrap components", COMP, ["Alert", "Badge", "Card", "Breadcrumb", "Pagination", "Accordion", "Navbar", "Nav / Tabs", "ListGroup", "Placeholder", "Offcanvas", "Modal", "Toast", "Progress", "Spinner", "Button", "ButtonGroup", "Table"]),
    ("Forms", COMP, ["Form", "Input", "Textarea", "Select", "Check", "Range", "DatePicker"]),
    ("Extras", COMP, ["Chart", "Candles", "Sparks", "Gauge", "Timeline", "Tree", "File browser", "Log view", "Inspector", "Image", "Markdown reader", "Login"]),
    ("Chrome (i3tui-tiles)", TILE, ["Status bar", "Command line", "Menu", "Picker", "Help (?)", "Leader / which-key", "Settings", "Map", "Inspector (devtools)"]),
]
gx = 2.5
col_w = [12, 26, 11, 22, 13]
for (title, fill, items), gw in zip(groups, col_w):
    label(gx, cy + 2.6, title, h=0.65, bold=True)
    per_col = 9
    iw = min(12, gw) if gw < 20 else (gw - 1.5) / 2
    for i, it in enumerate(items):
        c, r = divmod(i, per_col)
        node(gx + c * (iw + 0.6), cy + 3.4 + r * 2.5, it, w=iw, h=1.9, fill=fill)
    gx += gw + 2.6

body = "".join(objs)
doc = (
    '<?xml version="1.0" encoding="UTF-8"?>\n'
    '<dia:diagram xmlns:dia="http://www.lysator.liu.se/~alla/dia/">'
    "<dia:diagramdata>"
    '<dia:attribute name="background"><dia:color val="#ffffff"/></dia:attribute>'
    "</dia:diagramdata>"
    '<dia:layer name="Background" visible="true" active="true">'
    f"{body}</dia:layer></dia:diagram>\n"
)
open(OUT, "w").write(doc)
print(OUT, len(objs), "objects")
