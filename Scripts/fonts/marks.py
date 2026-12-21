"""Build the list-marker fonts Hush draws bullets and checkboxes with.

    uv run --with fonttools Scripts/fonts/marks.py

A note keeps its plain `-` and `[x]`. These fonts give those characters another shape.
"""

import math
import pathlib

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

OUT = pathlib.Path(__file__).resolve().parents[2] / "assets/fonts"
K = 0.5523


def ellipse(pen, x, y, r, hole=False):
    n = 24
    step = -1 if hole else 1
    pts = [(x + math.cos(-step * i * 2 * math.pi / n) * r, y + math.sin(-step * i * 2 * math.pi / n) * r) for i in range(n)]
    poly(pen, pts)


def poly(pen, pts):
    pen.moveTo(tuple(map(round, pts[0])))
    for p in pts[1:]:
        pen.lineTo(tuple(map(round, p)))
    pen.closePath()


def box(pen, x0, y0, x1, y1, r, hole=False):
    pts = []
    for cx, cy, a in [(x1 - r, y1 - r, 90), (x1 - r, y0 + r, 0), (x0 + r, y0 + r, -90), (x0 + r, y1 - r, -180)]:
        for i in range(7):
            t = math.radians(a - i * 15)
            pts.append((cx + math.cos(t) * r, cy + math.sin(t) * r))
    poly(pen, pts[::-1] if hole else pts)


def stroke(pen, pts, t, hole=False):
    """A polyline with mitred joins, as one contour."""
    left, right = [], []
    for i, (x, y) in enumerate(pts):
        a = pts[max(i - 1, 0)]
        b = pts[min(i + 1, len(pts) - 1)]
        dirs = []
        for (px, py), (qx, qy) in ((a, (x, y)), ((x, y), b)):
            n = math.hypot(qx - px, qy - py)
            if n:
                dirs.append((-(qy - py) / n, (qx - px) / n))
        nx, ny = sum(d[0] for d in dirs), sum(d[1] for d in dirs)
        n = math.hypot(nx, ny)
        nx, ny = nx / n, ny / n
        m = t / 2 / max(0.4, nx * dirs[0][0] + ny * dirs[0][1])
        left.append((x + nx * m, y + ny * m))
        right.append((x - nx * m, y - ny * m))
    out = left + right[::-1]
    area = sum(p[0] * q[1] - q[0] * p[1] for p, q in zip(out, out[1:] + out[:1]))
    # Filled contours run clockwise, holes the other way.
    if (area > 0) != hole:
        out = out[::-1]
    poly(pen, out)


def build(family, glyphs, width):
    order = [".notdef", "space"] + list(glyphs)
    cmap = {32: "space"}
    shapes = {".notdef": TTGlyphPen(None).glyph(), "space": TTGlyphPen(None).glyph()}
    for name, (chars, draw) in glyphs.items():
        pen = TTGlyphPen(None)
        draw(pen)
        shapes[name] = pen.glyph()
        cmap.update({ord(ch): name for ch in chars})
    fb = FontBuilder(1000, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(shapes)
    fb.setupHorizontalMetrics({g: (606 if g == "space" else width, getattr(shapes[g], "xMin", 0) or 0) for g in order})
    fb.setupHorizontalHeader(ascent=955, descent=-245)
    fb.setupNameTable({"familyName": family, "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=955, sTypoDescender=-245, usWinAscent=955, usWinDescent=245)
    fb.setupPost()
    fb.save(OUT / f"{family.replace(' ', '')}.ttf")


MID = 330
build("Hush Disc", {"m": ("-*+", lambda p: ellipse(p, 303, MID, 150))}, 606)
build("Hush Ring", {"m": ("-*+", lambda p: (ellipse(p, 303, MID, 150), ellipse(p, 303, MID, 88, True)))}, 606)
build("Hush Square", {"m": ("-*+", lambda p: box(p, 178, MID - 125, 428, MID + 125, 24))}, 606)

L, B, SIDE, R, T = 40, -40, 740, 130, 70


def empty(p):
    box(p, L, B, L + SIDE, B + SIDE, R)
    box(p, L + T, B + T, L + SIDE - T, B + SIDE - T, R - T, True)


def done(p):
    box(p, L, B, L + SIDE, B + SIDE, R)
    stroke(p, [(L + 180, B + 370), (L + 320, B + 225), (L + 565, B + 520)], 92, True)


def dropped(p):
    empty(p)
    stroke(p, [(L + 200, B + 370), (L + 540, B + 370)], 88)


def half(p):
    empty(p)
    poly(p, [(L + 150, B + 150), (L + 150, B + 590), (L + 590, B + 150)])


build("Hush Task", {"empty": ("]", empty), "done": ("xX", done), "dropped": ("-", dropped), "half": ("/", half)}, 820)

# A horizontal rule: three dashes become one thin line.
build("Hush Rule", {"m": ("-*_", lambda p: box(p, 0, 296, 7000, 344, 0))}, 7000)
