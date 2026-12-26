"""Build the list-marker fonts Hush draws bullets and checkboxes with.

    uv run --with fonttools Scripts/fonts/marks.py

A note keeps its plain `-` and `[x]`. These fonts give those characters another shape.
"""

import math
import pathlib

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

OUT = pathlib.Path(__file__).resolve().parents[2] / "assets/fonts"
# The space after a mark is drawn with the same font, so what follows it always starts at the same place.
# `editor.rs` counts on these widths.
AIR = 300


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
    fb.setupHorizontalMetrics({g: (AIR if g == "space" else width, getattr(shapes[g], "xMin", 0) or 0) for g in order})
    fb.setupHorizontalHeader(ascent=955, descent=-245)
    fb.setupNameTable({"familyName": family, "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=955, sTypoDescender=-245, usWinAscent=955, usWinDescent=245)
    fb.setupPost()
    fb.save(OUT / f"{family.replace(' ', '')}.ttf")


MID = 340
# One shape for each level, so a glance tells them apart.
build("Hush Disc", {"m": ("-*+", lambda p: ellipse(p, 303, MID, 212))}, 606)
build("Hush Ring", {"m": ("-*+", lambda p: (ellipse(p, 303, MID, 220), ellipse(p, 303, MID, 132, True)))}, 606)
build("Hush Square", {"m": ("-*+", lambda p: box(p, 118, MID - 185, 488, MID + 185, 48))}, 606)
build("Hush Dash", {"m": ("-*+", lambda p: box(p, 88, MID - 56, 518, MID + 56, 56))}, 606)

L, B, SIDE, R, T = 60, -20, 690, 190, 46


def tick(pen, pts, t, hole):
    """A stroke with round caps and joins, as one outline."""
    def side(points):
        out = []
        for i, (x, y) in enumerate(points):
            dirs = [math.atan2(q[1] - p[1], q[0] - p[0]) for p, q in zip(points, points[1:])]
            before, after = dirs[max(i - 1, 0)], dirs[min(i, len(dirs) - 1)]
            turn = (after - before + math.pi) % (2 * math.pi) - math.pi
            # Outside of a bend sweeps round, inside meets at a point.
            if i and i < len(points) - 1 and turn > 0:
                mid = before + turn / 2 + math.pi / 2
                d = t / 2 / math.cos(turn / 2)
                out.append((x + math.cos(mid) * d, y + math.sin(mid) * d))
            else:
                for k in range(7):
                    a = before + turn * k / 6 + math.pi / 2
                    out.append((x + math.cos(a) * t / 2, y + math.sin(a) * t / 2))
        # Cap at the far end.
        end = dirs[-1]
        for k in range(1, 8):
            a = end + math.pi / 2 - math.pi * k / 8
            out.append((points[-1][0] + math.cos(a) * t / 2, points[-1][1] + math.sin(a) * t / 2))
        return out

    out = side(pts) + side(pts[::-1])
    area = sum(p[0] * q[1] - q[0] * p[1] for p, q in zip(out, out[1:] + out[:1]))
    if (area > 0) != hole:
        out = out[::-1]
    poly(pen, out)


def empty(p):
    box(p, L, B, L + SIDE, B + SIDE, R)
    box(p, L + T, B + T, L + SIDE - T, B + SIDE - T, R - T, True)


def done(p):
    box(p, L, B, L + SIDE, B + SIDE, R)
    tick(p, [(L + 192, B + 345), (L + 302, B + 232), (L + 500, B + 462)], 66, True)


def dropped(p):
    empty(p)
    tick(p, [(L + 215, B + 345), (L + 475, B + 345)], 60, False)


def half(p):
    empty(p)
    box(p, L + 135, B + 135, L + SIDE / 2, B + SIDE - 135, 60)


build("Hush Task", {"empty": ("]", empty), "done": ("xX", done), "dropped": ("-", dropped), "half": ("/", half)}, 820)

# A horizontal rule: three dashes become one thin line.
build("Hush Rule", {"m": ("-*_", lambda p: box(p, 0, 296, 7000, 344, 0))}, 7000)
