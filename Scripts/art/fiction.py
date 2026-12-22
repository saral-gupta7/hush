"""Paint the banners of the themes that take after stories. 1800x420, all drawn from scratch.

    uv run --with numpy --with scipy --with pillow Scripts/art/fiction.py [theme ...]

Places, weather and light only: no characters, logos or stills.
"""

import math
import os
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter, gaussian_filter1d

import paint as P

P.H = int(os.environ.get("HUSH_ART_HEIGHT", 420))  # 1012 fills a 16:9 screen
P.h = P.H * P.S
P.YY, P.XX = np.mgrid[0 : P.h, 0 : P.w].astype(np.float32)
from paint import birds, disc, fill, glow, layer, mix, noise1, noise2, pines, sky, stars, twigs, branch

W, H, S, w, h, XX, YY = P.W, P.H, P.S, P.w, P.h, P.XX, P.YY
OUT = pathlib.Path(__file__).resolve().parents[2] / "assets/art"
X = np.arange(w) / w


def soft(m, r):
    return gaussian_filter(m, r * S)


def shape(*polys, ellipses=(), rects=(), lines=()):
    """A mask from polygons and friends, in picture fractions (x of width, y of height)."""

    def draw(d):
        for p in polys:
            d.polygon([(x * w, y * h) for x, y in p], fill=255)
        for x, y, a, b in ellipses:
            d.ellipse([(x - a) * w, y * h - b * w, (x + a) * w, y * h + b * w], fill=255)
        for a, b, c, e in rects:
            d.rectangle([a * w, b * h, c * w, e * h], fill=255)
        for pts, t in lines:
            d.line([(x * w, y * h) for x, y in pts], fill=255, width=max(1, int(t * S)), joint="curve")

    return layer(draw)


def mist(img, rng, y, tall, col, a, sx=360, sy=14):
    mix(img, col, noise2(rng, sx, sy) * np.exp(-(((YY / h - y) / tall) ** 2)) * a)


def bat(x, y, r, tilt=0.0):
    """A flying bat, as points in picture fractions. r is half its span over the width."""
    half = [(0, -0.10), (0.05, -0.2), (0.09, -0.08), (0.2, -0.2), (0.42, -0.42), (0.62, -0.34), (1, -0.02), (0.78, -0.04), (0.66, 0.16), (0.48, 0.05), (0.34, 0.24), (0.18, 0.12), (0, 0.42)]
    pts = half + [(-a, b) for a, b in half[-2:0:-1]]
    c, s = math.cos(tilt), math.sin(tilt)
    return [(x + (a * c - b * s) * r, y + (a * s + b * c) * r * W / H) for a, b in pts]


def crow(x, y, r, lift=0.5):
    """A bird of prey or crow seen from the side, wings up."""
    pts = [(-1, 0.02), (-0.5, -0.08), (-0.18, -0.1), (-0.05, -0.75 * lift - 0.1), (0.3, -1.1 * lift - 0.1), (0.24, -0.6 * lift), (0.34, -0.12), (0.62, -0.16), (0.72, -0.06), (0.9, -0.02), (0.68, 0.04), (0.4, 0.1), (-0.1, 0.12), (-0.5, 0.08)]
    return [(x + a * r, y + b * r * W / H) for a, b in pts]


def towers(rng, base, lo, hi, tall, deco=0.3, gap=5, x0=0.0, x1=1.0):
    """A row of buildings: rectangles, some stepped and spired."""
    out, x = [], x0 * W - 10
    while x < x1 * W:
        bw, t = rng.uniform(lo, hi), rng.uniform(*tall) * H
        y = base * H - t
        out.append((x, y, x + bw, H))
        if rng.random() < deco:
            for k in (0.72, 0.46, 0.2):
                y2 = y - t * 0.14
                out.append((x + bw * (1 - k) / 2, y2, x + bw * (1 + k) / 2, y))
                y = y2
            out.append((x + bw * 0.485, y - t * 0.28, x + bw * 0.515, y))
        x += bw + rng.uniform(0, gap)
    return out


def draw_towers(boxes):
    return layer(lambda d: [d.rectangle([v * S for v in b], fill=255) for b in boxes])


def windows(rng, boxes, share, step=7.0, size=(2.4, 3.2), bottom=1.0):
    spots = []
    for a, b, c, e in boxes:
        for gy in np.arange(b + 6, bottom * H, step * 1.25):
            for gx in np.arange(a + 4, c - 5, step):
                if rng.random() < share:
                    spots.append((gx * S, gy * S, (gx + size[0]) * S, (gy + size[1]) * S, int(rng.uniform(80, 255))))
    return layer(lambda d: [d.rectangle(s[:4], fill=s[4]) for s in spots])


def light_up(img, m, col, a=0.85):
    mix(img, col, soft(m, 4) * 0.55)
    mix(img, col, m * a)


def web(cx, cy, r, a0, a1, spokes, rings, sag=0.1):
    """A spider's web between two angles, from a corner or as a whole."""
    k = W / H
    ang = np.linspace(a0, a1, spokes)
    lines = [([(cx, cy), (cx + math.cos(a) * r, cy + math.sin(a) * r * k)], 1.1) for a in ang]
    for i in range(1, rings + 1):
        q = r * (i / rings) ** 1.25 * 0.94
        pts = []
        for a, b in zip(ang[:-1], ang[1:]):
            for t in np.linspace(0, 1, 9):
                g = a + (b - a) * t
                rr = q * (1 - sag * math.sin(math.pi * t))
                pts.append((cx + math.cos(g) * rr, cy + math.sin(g) * rr * k))
        lines.append((pts, 0.9))
    return shape(lines=lines)


def cloud(img, rng, x, y, r, col, shade, n=16, flat=True):
    """A heaped cloud with a lit top."""
    k = W / H
    puffs = [(x + rng.normal(0, 0.42) * r, y - abs(rng.normal(0, 0.16)) * r * k, r * rng.uniform(0.16, 0.36)) for _ in range(n)]
    m = shape(ellipses=[(a, b, c, c) for a, b, c in puffs])
    if flat:
        m = m * np.clip((y + 0.02 - YY / h) * 30, 0, 1)
    top = shape(ellipses=[(a - c * 0.12, b - c * 0.16 * k, c * 0.86, c * 0.86) for a, b, c in puffs]) * m
    mix(img, shade, soft(m, 1.2) * 0.95)
    mix(img, col, soft(top, 3) * soft(m, 1.2) * np.clip((y - YY / h) * 6 / (r * k) + 0.25, 0, 1))


# Scenes. The left side stays plain, for words.


def spider(rng):
    """New York at dusk from a rooftop, a web across the corner."""
    img = sky((0, "#0d1030"), (0.34, "#2b2560"), (0.56, "#a0325a"), (0.74, "#e8583f"), (1, "#12131f"))
    glow(img, 0.7, 0.72, 420, "#ff9a5c", 0.55)
    disc(img, 0.7, 0.5, 62, "#ffd9a8", 0.95)
    # Print dots, thicker toward the glow, like cheap ink.
    g = 9 * S
    gx, gy = (XX + YY) % g - g / 2, (XX - YY) % g - g / 2
    amt = np.clip(1.2 - np.hypot((XX / w - 0.7) * 2.3, YY / h - 0.62) * 1.25, 0, 1)
    mix(img, "#ff4d4d", np.clip(amt * 3.6 * S - np.hypot(gx, gy), 0, 1) * 0.42 * (YY < 0.8 * h))
    for base, col, lo, hi, tall, lit, share in [
        (0.8, "#5a2a63", 24, 54, (0.08, 0.3), "#ffb27a", 0.1),
        (0.88, "#2f1f4d", 32, 74, (0.12, 0.44), "#ffc98a", 0.13),
        (1.02, "#14142a", 48, 104, (0.14, 0.46), "#ffd9a0", 0.12),
    ]:
        b = towers(rng, base, lo, hi, tall, 0.22)
        mix(img, col, draw_towers(b))
        light_up(img, windows(rng, b, share), lit, 0.75)
    # The rooftop water tank everyone knows, near.
    mix(img, "#0b0c18", shape([(0.878, 0.42), (0.9, 0.3), (0.922, 0.42)], rects=[(0.88, 0.42, 0.92, 0.66), (0.883, 0.66, 0.886, 0.9), (0.914, 0.66, 0.917, 0.9), (0.898, 0.66, 0.901, 0.9), (0.855, 0.84, 1, 1)]))
    m = web(1.0, 0.0, 0.2, math.pi * 0.5, math.pi, 9, 9)
    mix(img, "#ffffff", soft(m, 3) * 0.35)
    mix(img, "#f4ecff", m * 0.85)
    # One long line swung across the avenue.
    t = np.linspace(0, 1, 40)
    mix(img, "#ffffff", shape(lines=[([(0.9 - 0.5 * a, 0.3 + 1.1 * a * (1 - a) - 0.28 * a) for a in t], 1.3)]) * 0.7)
    return img


def nevermore(rng):
    """A gothic school on its hill under a cold moon."""
    img = sky((0, "#0d0c13"), (0.4, "#262433"), (0.7, "#565265"), (1, "#131218"))
    stars(img, rng, 40, "#e6e3f0", 0.4)
    glow(img, 0.73, 0.36, 300, "#cfcae0", 0.4)
    disc(img, 0.73, 0.36, 88, "#e9e6ee")
    mix(img, "#b9b4c6", np.clip(noise2(rng, 26, 22) - 0.5, 0, 1) * 2 * (np.hypot(XX - 0.73 * w, YY - 0.36 * h) < 87 * S) * 0.6)
    for y, a in [(0.3, 0.55), (0.46, 0.5)]:
        mist(img, rng, y, 0.05, "#1a1824", a, 300, 7)
    ridge = (0.8 - 0.13 * np.exp(-(((X - 0.76) / 0.16) ** 2))) * h + noise1(rng, w, 9, 6) * h * 0.02
    fill(img, 0.74 * h + noise1(rng, w, 6, 6) * h * 0.05, "#37343f", "#4a4655", 0.2)

    def spire(x, wide, top, roof, base=0.8):
        k = wide / 2
        return [[(x - k, base), (x - k, top + roof), (x - k * 1.25, top + roof), (x, top), (x + k * 1.25, top + roof), (x + k, top + roof), (x + k, base)]]

    parts = []
    for x, wide, top, roof in [(0.655, 0.013, 0.44, 0.16), (0.69, 0.02, 0.3, 0.2), (0.735, 0.03, 0.4, 0.13), (0.775, 0.026, 0.12, 0.26), (0.81, 0.014, 0.34, 0.17), (0.845, 0.022, 0.42, 0.14), (0.872, 0.011, 0.5, 0.14)]:
        parts += spire(x, wide, top, roof)
    body = shape(*parts, rects=[(0.65, 0.6, 0.875, 0.82), (0.7, 0.54, 0.84, 0.8)])
    mix(img, "#0c0b11", body)
    lit = shape(rects=[(x, y, x + 0.003, y + 0.045) for x, y in [(0.688, 0.55), (0.7, 0.64), (0.72, 0.64), (0.74, 0.64), (0.76, 0.64), (0.785, 0.64), (0.805, 0.64), (0.83, 0.64), (0.843, 0.6)]])
    light_up(img, lit, "#d9c9ff", 0.9)
    # The round window, webbed.
    glow(img, 0.775, 0.5, 30, "#c9b6ff", 0.8)
    disc(img, 0.775, 0.5, 13, "#efe8ff")
    mix(img, "#16141f", web(0.775, 0.5, 0.0078, 0, 2 * math.pi, 9, 4) * 0.95)
    fill(img, ridge, "#111016", "#131218", 0.3)
    mix(img, "#111016", pines(rng, ridge, 90, 12, 34))
    # Bare trees, near.
    seg, tips = [], []
    for x, a, l in [(0.955, -1.75, 0.2), (0.99, -2.1, 0.16), (0.58, -1.4, 0.09)]:
        branch(rng, x * w, 0.95 * h, a, l * w * 0.8, 9 * S, seg, tips)
    mix(img, "#08070c", twigs(seg))
    mix(img, "#08070c", shape(*[crow(x, y, r, l) for x, y, r, l in [(0.6, 0.27, 0.013, 0.6), (0.567, 0.37, 0.009, 0.3), (0.635, 0.17, 0.008, 0.8), (0.53, 0.22, 0.007, 0.5)]]))
    return img


def knight(rng):
    """A drowned art deco city with a light on its clouds."""
    img = sky((0, "#0a0b0f"), (0.45, "#1f232b"), (0.75, "#3b3d3f"), (1, "#0e0f12"))
    mix(img, "#4a4e55", noise2(rng, 190, 36) ** 1.6 * np.clip(1 - YY / h * 1.3, 0, 1) * 0.75)
    mix(img, "#07080a", (1 - noise2(rng, 150, 30)) ** 2 * np.clip(1 - YY / h * 1.5, 0, 1) * 0.5)
    glow(img, 0.7, 0.95, 520, "#c78b34", 0.32)
    def light():
        # The beam, and where it lands.
        lx, ly = 0.63, 0.27
        beam = shape([(0.815, 0.8), (lx - 0.046, ly + 0.03), (lx + 0.046, ly - 0.03), (0.82, 0.8)])
        mix(img, "#ffe9a8", soft(beam, 5) * (0.1 + 0.32 * YY / h))
        spot = np.clip((1 - np.hypot((XX / w - lx) / 0.056, (YY / h - ly) / 0.155)) * 9, 0, 1)
        glow(img, lx, ly, 160, "#ffe08a", 0.35)
        mix(img, "#ffe9ae", spot * (0.72 + 0.28 * noise2(rng, 60, 20)))
        # Something crosses the light: a colony, not a badge.
        flock = [bat(lx + a, ly + b, r, t) for a, b, r, t in [(-0.004, 0.01, 0.02, -0.12), (0.027, -0.06, 0.009, 0.3), (-0.031, -0.045, 0.008, -0.35), (0.024, 0.07, 0.0085, 0.15), (-0.06, -0.1, 0.009, -0.2), (0.072, -0.02, 0.01, 0.25), (0.105, 0.07, 0.007, 0.3), (-0.092, 0.03, 0.0075, -0.3), (0.05, 0.17, 0.0065, 0.1)]]
        mix(img, "#0a0a0c", shape(*flock) * 0.97)

    for base, col, lo, hi, tall, lit, share in [
        (0.86, "#2c2d30", 26, 58, (0.1, 0.32), "#e8b65a", 0.05),
        (0.95, "#191a1e", 36, 78, (0.1, 0.36), "#f2c230", 0.06),
        (1.08, "#0c0d10", 56, 120, (0.12, 0.36), "#f2c230", 0.045),
    ]:
        if base == 0.95:
            light()
        b = towers(rng, base, lo, hi, tall, 0.55)
        mix(img, col, draw_towers(b))
        light_up(img, windows(rng, b, share, 8), lit, 0.75)
        mist(img, rng, base - 0.06, 0.06, "#5b564c", 0.3)
    # A stone watcher on a ledge.
    g = [(0.915, 1), (0.915, 0.62), (0.94, 0.6), (0.945, 0.5), (0.957, 0.42), (0.953, 0.37), (0.958, 0.3), (0.963, 0.355), (0.972, 0.35), (0.978, 0.29), (0.981, 0.37), (0.978, 0.44), (0.99, 0.5), (1.0, 0.44), (1.0, 1)]
    mix(img, "#050507", shape(g))
    rain = [(rng.uniform(0, 1.05), rng.uniform(-0.05, 1), rng.uniform(0.03, 0.09)) for _ in range(420)]
    mix(img, "#aab4c4", shape(lines=[([(x, y), (x - l * 0.06, y + l)], 0.7) for x, y, l in rain]) * 0.16)
    return img


def sail(x0, x1, y0, y1, belly):
    """A square sail filled with wind."""
    left = [(x0 - belly * math.sin(math.pi * t), y0 + (y1 - y0) * t) for t in np.linspace(0, 1, 12)]
    right = [(x1 + belly * 1.4 * math.sin(math.pi * t), y0 + (y1 - y0) * t) for t in np.linspace(1, 0, 12)]
    return left + right


def grand(rng):
    """Blue water, heaped clouds and a ship under full sail."""
    img = sky((0, "#12508f"), (0.35, "#3f93c9"), (0.6, "#ffd68c"), (0.66, "#ffb45e"), (0.661, "#1f6f9c"), (1, "#0d1b2a"))
    glow(img, 0.52, 0.62, 330, "#fff0b8", 0.7)
    disc(img, 0.52, 0.55, 46, "#fff6d2")
    for x, y, r in [(0.12, 0.62, 0.12), (0.3, 0.64, 0.08), (0.9, 0.6, 0.17), (0.66, 0.65, 0.08)]:
        cloud(img, rng, x, y, r, "#fff4dc", "#d8a98f", 20)
    line = 0.66 * h
    sea = np.clip((YY - line) / 2, 0, 1)
    deep = np.clip((YY / h - 0.66) / 0.34, 0, 1)
    mix(img, "#1d6f9e", sea * 0.9)
    mix(img, "#0d1b2a", sea * deep**0.8)
    t = np.clip((YY - line) / (h * 0.3), 0, 1)
    rip = noise2(rng, 60, 1.5)
    mix(img, "#ffe6a6", np.clip(rip - 0.5, 0, 1) * 4 * np.exp(-(((XX / w - 0.52) / (0.03 + 0.1 * t)) ** 2)) * sea * (1 - t * 0.6))
    # A tall island far off, a thread of red wall behind it.
    mix(img, "#c4675a", shape(rects=[(0, 0.645, 1, 0.662)]) * 0.35)
    isle = shape([(0.2, 0.665), (0.212, 0.6), (0.222, 0.56), (0.228, 0.42), (0.236, 0.38), (0.243, 0.44), (0.25, 0.55), (0.262, 0.58), (0.275, 0.665)])
    mix(img, "#3f6f8c", isle * 0.9)
    # The ship: three masts, round-bellied, a yellow figurehead sun.
    x, y = 0.75, 0.72
    hull = [(x - 0.066, y - 0.09), (x - 0.05, y - 0.055), (x + 0.045, y - 0.055), (x + 0.062, y - 0.13), (x + 0.074, y - 0.13), (x + 0.058, y + 0.05), (x + 0.03, y + 0.075), (x - 0.035, y + 0.075), (x - 0.055, y + 0.02)]
    masts = [([(x + a, y - 0.05), (x + a, y - t)], 2.2) for a, t in [(-0.034, 0.46), (0.004, 0.6), (0.04, 0.42)]]
    mix(img, "#3a2317", shape(hull, lines=masts + [([(x - 0.06, y - 0.08), (x - 0.098, y - 0.17)], 2)]))
    mix(img, "#8a5230", shape([(x - 0.05, y - 0.05), (x + 0.058, y - 0.05), (x + 0.056, y - 0.02), (x - 0.052, y - 0.02)]))
    cream = []
    for a, top, low, half in [(-0.034, 0.43, 0.19, 0.0105), (0.004, 0.41, 0.15, 0.0145), (0.004, 0.565, 0.435, 0.0095), (0.04, 0.39, 0.19, 0.0095)]:
        cream.append(sail(x + a - half, x + a + half, y - top, y - low, 0.004))
    mix(img, "#f7ead0", shape(*cream))
    mix(img, "#d9b58c", shape(*[[(q[0], q[1]) for q in c[6:18]] for c in cream]) * 0.45)
    # Its flag is a straw hat's band: yellow over red.
    mix(img, "#d8412f", shape([(x + 0.004, y - 0.66), (x + 0.03, y - 0.64), (x + 0.004, y - 0.61)]))
    mix(img, "#f6c64a", shape(ellipses=[(x - 0.098, y - 0.18, 0.0062, 0.0062)]))
    mix(img, "#3a2317", shape(lines=[([(x + 0.004, y - 0.6), (x + 0.004, y - 0.67)], 1.6), ([(x - 0.096, y - 0.17), (x - 0.034, y - 0.46)], 0.8), ([(x + 0.004, y - 0.6), (x + 0.07, y - 0.13)], 0.8)]) * 0.8)
    for k in range(4):
        yy = 0.77 + k * 0.07
        crest = (yy + 0.014 * np.sin(X * (52 - k * 9) + k * 2) + 0.008 * np.sin(X * (23 - k * 3) + k)) * h
        d = YY - crest[None]
        mix(img, ["#2a7ea9", "#1f5f86", "#17435f", "#102c40"][k], np.clip(d, 0, 1) * 0.85)
        mix(img, "#eaf6f4", np.exp(-((d / (1.2 * S)) ** 2)) * np.clip(np.sin(X * (52 - k * 9) + k * 2 - 0.6), 0, 1)[None] * 0.8)
    birds(img, [(0.62, 0.24, 8), (0.64, 0.29, 6), (0.6, 0.32, 5), (0.86, 0.2, 7)], "#ffffff", 0.9)
    return img


def soul(rng):
    """White towers, a huge moon and one cut across the sky."""
    img = sky((0, "#09090b"), (0.5, "#1c1d22"), (0.8, "#34363d"), (1, "#101012"))
    glow(img, 0.72, 0.42, 380, "#ffffff", 0.16)
    disc(img, 0.72, 0.42, 128, "#eceef0")
    mix(img, "#c4c8ce", np.clip(noise2(rng, 34, 30) - 0.5, 0, 1) * 2.2 * (np.hypot(XX - 0.72 * w, YY - 0.42 * h) < 127 * S) * 0.55)
    # The blow: a crescent of brush, orange at its edge.
    a = np.linspace(-1.05, 0.95, 90)
    k = W / H
    u = np.linspace(0, 1, 90)
    thick = 0.03 * np.sin(math.pi * u**0.8) ** 1.3
    arc = lambda q: [(0.44 + math.cos(t) * (0.24 + b), 0.5 + math.sin(t) * (0.24 + b) * k * 0.5) for t, b in zip(a, q)]
    m = shape(arc(thick * 0.5) + arc(-thick * 0.9)[::-1])
    rim = shape(arc(thick * 0.75) + arc(-thick * 0.55)[::-1])
    mix(img, "#ff7a1a", soft(rim, 18) * 0.8)
    mix(img, "#ff8a2a", rim)
    mix(img, "#ffe0b8", np.clip(rim - np.roll(rim, -int(2.5 * S), 1), 0, 1) * 0.9)
    mix(img, "#0a0a0c", m)
    # The white city, stacked up its hill.
    for base, col, lo, hi, tall, spread in [(0.86, "#8a8d95", 22, 60, 0.3, 0.17), (0.95, "#5b5e66", 30, 80, 0.26, 0.24), (1.04, "#2b2d32", 40, 110, 0.2, 0.4)]:
        boxes, roofs, x = [], [], 0.0
        while x < W:
            bw = rng.uniform(lo, hi)
            t = H * (0.05 + tall * np.exp(-(((x / W - 0.8) / spread) ** 2)) * rng.uniform(0.5, 1.1))
            y = base * H - t
            boxes.append((x, y, x + bw, H))
            roofs.append([((x - 5) / W, y / H), ((x + bw * 0.12) / W, (y - 7) / H), ((x + bw * 0.88) / W, (y - 7) / H), ((x + bw + 5) / W, y / H)])
            x += bw + rng.uniform(1, 9)
        mix(img, col, draw_towers(boxes))
        mix(img, "#17181b", shape(*roofs))
        light_up(img, windows(rng, boxes, 0.045, 9), "#ffb27a", 0.6)
        mist(img, rng, base - 0.04, 0.05, "#7b7f88", 0.25)
    # Black butterflies.
    wings = []
    for x, y, r in [(0.5, 0.3, 0.008), (0.455, 0.44, 0.0055), (0.9, 0.2, 0.007)]:
        for s in (-1, 1):
            wings += [[(x, y), (x + s * r * 0.7, y - r * 2.6), (x + s * r * 1.3, y - r * 1.6), (x + s * r * 0.9, y)], [(x, y), (x + s * r * 0.9, y + r * 0.6), (x + s * r * 0.5, y + r * 2.6)]]
    mix(img, "#050506", shape(*wings))
    return img


def hunter(rng):
    """One tree too big for the world, and an aura rising off the woods."""
    img = sky((0, "#0b2c33"), (0.4, "#1f6a5c"), (0.68, "#b9d98a"), (0.8, "#4a8a5c"), (1, "#0f1a16"))
    glow(img, 0.7, 0.62, 420, "#f2f7b0", 0.55)
    for base, amp, col in [(0.66, 0.1, "#7fb283"), (0.73, 0.08, "#549070")]:
        fill(img, base * h + noise1(rng, w, 5, 6) * h * amp, col, "#a5cf8f", 0.18)
    # The trunk goes up out of the picture.
    x = 0.74
    yy = np.linspace(-0.05, 0.86, 30)
    half = 0.02 + 0.05 * np.clip(yy - 0.2, 0, 1) ** 2.6 * 3
    trunk = [(x - a - 0.004 * math.sin(b * 9), b) for a, b in zip(half, yy)] + [(x + a, b) for a, b in zip(half[::-1], yy[::-1])]
    m = shape(trunk)
    mix(img, "#2f5a4c", m * 0.96)
    bark = np.clip(noise2(rng, 3, 90) - 0.5, 0, 1) * 2
    mix(img, "#8fc27f", bark * m * np.clip((x - 0.005 - XX / w) * 60, 0, 1) * 0.6)
    mix(img, "#173a33", bark * m * np.clip((XX / w - x) * 60, 0, 1) * 0.7)
    seg, tips = [], []
    for y, a, l, t in [(0.2, 3.4, 0.17, 15), (0.1, -0.35, 0.2, 16), (0.33, -0.2, 0.12, 9), (0.02, 3.0, 0.2, 14)]:
        branch(rng, x * w, y * h, a, l * w, t * S, seg, tips)
    mix(img, "#2f5a4c", twigs(seg))
    for col, share, r in [("#1f5a43", 0.5, 24), ("#3b8a58", 0.32, 19), ("#7cc06c", 0.13, 13)]:
        spots = [t for t in tips if rng.random() < share]

        def paint(d):
            for a, b in spots:
                a, b, q = a + rng.normal(0, 18 * S), b + rng.normal(0, 10 * S), r * S * rng.uniform(0.6, 1.2)
                d.ellipse([a - q, b - q * 0.55, a + q, b + q * 0.55], fill=255)

        mix(img, col, layer(paint) * 0.92)
    for base, col, lo, hi in [(0.8, "#2c6650", 12, 26), (0.88, "#1b4537", 20, 46), (0.98, "#10281f", 34, 74)]:
        ridge = base * h + noise1(rng, w, 7, 6) * h * 0.05
        fill(img, ridge, col, "#0f1a16", 0.3)
        mix(img, col, pines(rng, ridge, 190, lo, hi))
        mist(img, rng, base - 0.02, 0.04, "#bfe39a", 0.22)
    # An airship, round and slow.
    mix(img, "#e9c65a", shape(ellipses=[(0.5, 0.3, 0.024, 0.0105)]))
    mix(img, "#a4552f", shape([(0.488, 0.36), (0.511, 0.36), (0.507, 0.395), (0.492, 0.395)], [(0.474, 0.3), (0.466, 0.25), (0.48, 0.28)], [(0.474, 0.3), (0.466, 0.35), (0.48, 0.32)]))
    return img


def leafy(rng):
    """A village under a cliff, and wind that turns in on itself."""
    img = sky((0, "#26508c"), (0.35, "#7fb3d5"), (0.62, "#ffd9a0"), (0.78, "#e79a52"), (1, "#1a1512"))
    glow(img, 0.42, 0.6, 330, "#fff1cc", 0.6)
    # Wind, drawn as spirals.
    k = W / H
    curls = []
    for x, y, r, turn in [(0.52, 0.28, 0.042, -1), (0.36, 0.44, 0.024, -1), (0.6, 0.5, 0.017, -1)]:
        th = np.linspace(0.4, 5.5 * math.pi, 160)
        pts = [(x + turn * math.cos(t) * r * t / 17.3, y + math.sin(t) * r * k * t / 17.3) for t in th]
        end = pts[-1]
        tail = [(end[0] + turn * 0.19 * t, end[1] + 0.035 * (1 - math.cos(t * 4.4))) for t in np.linspace(0, 1, 30)]
        curls.append((pts + tail, 2.4))
    mix(img, "#ffffff", shape(lines=curls) * 0.75)
    # The cliff, split into broad worn faces with no one on them.
    ridge = np.interp(X, [0, 0.56, 0.6, 0.625, 0.7, 0.76, 0.83, 0.9, 1], [0.95, 0.92, 0.6, 0.3, 0.24, 0.27, 0.22, 0.26, 0.2]) * h
    ridge = gaussian_filter1d(ridge, 8 * S) + gaussian_filter1d(rng.standard_normal(w), 4) * 6
    fill(img, ridge, "#c98d5c", "#8d5636", 0.7)
    m = np.clip(YY - ridge[None], 0, 1)
    mix(img, "#6b3d28", np.clip(noise2(rng, 5, 70) - 0.52, 0, 1) * 3 * m * 0.6)
    mix(img, "#f0c08a", np.exp(-np.clip(YY - ridge[None], 0, None) / (12 * S)) * m * 0.5)
    for a in (0.685, 0.765, 0.845, 0.925):
        mix(img, "#5a3222", soft(shape(lines=[([(a, 0.24), (a - 0.006, 0.5), (a + 0.004, 0.75)], 3)]), 1.6) * 0.6)
    fill(img, 0.72 * h + noise1(rng, w, 7, 6) * h * 0.05, "#5d7d45", "#3f5a35", 0.2)
    # Round roofs, water tanks, the big red hall.
    for base, n, size, walls, tops in [(0.84, 34, 0.013, "#d9b48a", ["#c25b36", "#4e8a72", "#d99a3c"]), (0.94, 24, 0.019, "#a87a58", ["#8f3f28", "#35604f", "#a56e2c"])]:
        for x in np.sort(rng.uniform(0, 1, n)):
            r = size * rng.uniform(0.7, 1.25)
            y = base - rng.uniform(0, 0.05)
            mix(img, walls, shape(rects=[(x - r * 0.85, y - r * 1.5, x + r * 0.85, 1)]))
            mix(img, tops[rng.integers(3)], shape([(x - r * 1.15, y - r * 1.5), (x - r * 0.6, y - r * 3.6), (x + r * 0.6, y - r * 3.6), (x + r * 1.15, y - r * 1.5)]))
    x = 0.74
    mix(img, "#b03a2a", shape(rects=[(x - 0.04, 0.6, x + 0.04, 0.86)], ellipses=[(x, 0.6, 0.04, 0.02)]))
    mix(img, "#e9c48c", shape(rects=[(x - 0.04, 0.64, x + 0.04, 0.665), (x - 0.04, 0.73, x + 0.04, 0.745)]))
    mix(img, "#6e2219", shape([(x - 0.05, 0.6), (x, 0.52), (x + 0.05, 0.6)]))
    fill(img, 0.99 * h + noise1(rng, w, 9, 6) * h * 0.05, "#2b3a22", "#1a1512", 0.2)
    leaves = [(rng.uniform(0.2, 0.7), rng.uniform(0.12, 0.7), rng.uniform(0, 6.3), rng.uniform(0.004, 0.007)) for _ in range(20)]
    mix(img, "#4f8a3a", shape(*[[(x + math.cos(a) * r, y + math.sin(a) * r * k), (x + math.cos(a + 1.7) * r * 0.42, y + math.sin(a + 1.7) * r * 0.42 * k), (x - math.cos(a) * r, y - math.sin(a) * r * k), (x + math.cos(a - 1.7) * r * 0.42, y + math.sin(a - 1.7) * r * 0.42 * k)] for x, y, a, r in leaves]))
    return img


def wisteria(rng):
    """Wisteria over a night mountain, with a wave running through it."""
    img = sky((0, "#120f22"), (0.45, "#2c2350"), (0.75, "#4b3a78"), (1, "#14111d"))
    stars(img, rng, 90, "#efe6ff", 0.5)
    glow(img, 0.5, 0.32, 200, "#cdb9ff", 0.4)
    disc(img, 0.5, 0.32, 36, "#f4eeff")
    for base, amp, col in [(0.66, 0.14, "#3a2f66"), (0.76, 0.1, "#2a2249")]:
        ridge = base * h + noise1(rng, w, 5, 7) * h * amp
        fill(img, ridge, col, "#54428a", 0.22)
        mix(img, col, pines(rng, ridge, 160, 10, 26))
    # A river taken up into the air: ribbons that follow one line, thinning at both ends.
    u = np.linspace(0, 1, 160)
    mid = 0.8 + 0.12 * np.sin(u * 7.6 + 0.6) - 0.2 * u**2
    wide = 0.075 * np.sin(math.pi * u) ** 0.8
    run = lambda lo, hi: [(0.04 + 0.66 * a, b + c * lo) for a, b, c in zip(u, mid, wide)] + [(0.04 + 0.66 * a, b + c * hi) for a, b, c in zip(u[::-1], mid[::-1], wide[::-1])]
    for lo, hi, col in [(-1, 1, "#17375e"), (-0.8, 0.45, "#1f6488"), (-0.7, -0.05, "#3aa3b8"), (0.5, 0.62, "#8fdbe2")]:
        mix(img, col, shape(run(lo, hi)) * 0.94)
    mix(img, "#eafcff", shape(run(-1.12, -0.86)))
    foam = [(0.04 + 0.66 * u[i] + rng.normal(0, 0.003), mid[i] - wide[i] * rng.uniform(1.0, 1.5), q, q) for i in rng.integers(20, 145, 90) for q in [rng.uniform(0.0005, 0.0017)]]
    mix(img, "#eafcff", shape(ellipses=foam) * 0.9)
    seg, tips = [], []
    for x, y, a, l in [(1.02, 0.02, 3.05, 0.42), (1.02, 0.12, 3.3, 0.24)]:
        branch(rng, x * w, y * h, a, l * w, 8 * S, seg, tips)
    mix(img, "#0d0a16", twigs(seg))
    hang = [(x / w, y / h, rng.uniform(0.16, 0.5)) for x, y in tips if rng.random() < 0.085]
    for col, r0, share in [("#4f3a96", 0.0040, 1), ("#8a68d8", 0.0034, 0.9), ("#c2a4f5", 0.0026, 0.4), ("#f0e4ff", 0.0018, 0.13)]:
        dots = []
        for x, y, l in hang:
            for t in np.arange(0, 1, 0.045):
                if rng.random() < share:
                    s = (1 - t) ** 0.7
                    dots.append((x + rng.normal(0, 0.0036) * s, y + t * l + rng.normal(0, 0.008), r0 * (0.35 + s * 0.75), r0 * (0.35 + s * 0.75)))
        mix(img, col, shape(ellipses=dots) * 0.92)
    return img


def walls(rng):
    """The wall, the town at its foot, and steam where something stands behind it."""
    img = sky((0, "#3b4a4f"), (0.35, "#8d9a86"), (0.62, "#ecc98a"), (0.8, "#b98a55"), (1, "#17150f"))
    glow(img, 0.34, 0.56, 330, "#fff0c4", 0.65)
    disc(img, 0.34, 0.52, 34, "#fff6dc")
    mix(img, "#f3ddb0", noise2(rng, 260, 18) ** 2 * np.clip(0.7 - YY / h, 0, 1) * 1.1)
    # Steam over the edge.
    st = noise2(rng, 34, 42) * np.exp(-(((XX / w - 0.78) / 0.09) ** 2)) * np.clip(1.15 - YY / h * 2.2, 0, 1)
    mix(img, "#fbe9d2", np.clip(st * 1.9 - 0.25, 0, 0.92))
    mix(img, "#c8543a", np.clip(st * 1.5 - 0.7, 0, 1) * 0.6)
    top = 0.36
    edge = np.interp(X, [0, 0.46, 1], [0.62, 0.52, top - 0.06])
    m = np.clip((YY / h - edge[None]) * h, 0, 1)
    face = np.array([176, 152, 112], np.float32)[None, None] * (1 - 0.42 * np.clip((YY / h - edge[None]) / 0.5, 0, 1))[..., None]
    img += (face - img) * m[..., None]
    # Courses of stone that follow the wall away.
    v = (YY / h - edge[None]) / (1.05 - edge[None])
    rows = np.abs((v * 17) % 1 - 0.5) * 2
    mix(img, "#5d4c33", np.clip((rows - 0.93) * 12, 0, 1) * m * 0.35)
    u = np.log1p(np.clip(1.25 - XX / w, 0.01, 2)) * 60 + np.floor(v * 17) % 2 * 0.5
    mix(img, "#5d4c33", np.clip((np.abs(u % 1 - 0.5) * 2 - 0.93) * 10, 0, 1) * m * 0.22)
    mix(img, "#e9d3a2", np.exp(-np.clip(YY / h - edge[None], 0, None) * 42) * m * 0.7)
    mix(img, "#6a5234", np.clip(noise2(rng, 8, 90) - 0.55, 0, 1) * 2.4 * m * 0.5)
    # The bulging gatehouse.
    gate = shape([(0.6, 1), (0.6, 0.45), (0.612, 0.41), (0.668, 0.39), (0.682, 0.43), (0.682, 1)])
    mix(img, "#8f7850", gate * 0.92)
    mix(img, "#e3cb98", shape([(0.6, 0.45), (0.612, 0.41), (0.668, 0.39), (0.682, 0.43), (0.668, 0.42), (0.614, 0.44)]) * 0.8)
    mix(img, "#3a2d1c", shape(rects=[(0.627, 0.74, 0.657, 1)], ellipses=[(0.642, 0.74, 0.015, 0.02)]))
    for base, n, r0, wall, roof in [(0.88, 60, 0.012, "#caa77a", "#8a4a31"), (0.97, 40, 0.018, "#8f7452", "#5e3325")]:
        houses, roofs = [], []
        for x in rng.uniform(0, 1, n):
            r, y = r0 * rng.uniform(0.7, 1.2), base - rng.uniform(0, 0.03)
            houses.append((x - r * 0.8, y - r * 2, x + r * 0.8, 1))
            roofs.append([(x - r, y - r * 2), (x, y - r * 4.6), (x + r, y - r * 2)])
        mix(img, wall, shape(rects=houses))
        mix(img, roof, shape(*roofs))
        mist(img, rng, base - 0.05, 0.05, "#f0d8a6", 0.3)
    fill(img, 1.0 * h + noise1(rng, w, 8, 5) * h * 0.04, "#241d12", "#17150f", 0.1)
    birds(img, [(0.42, 0.24, 11), (0.45, 0.2, 8), (0.475, 0.26, 7), (0.5, 0.17, 6), (0.53, 0.23, 5)], "#fffdf4", 0.95)
    return img


def notebook(rng):
    """Black paper, ruled, and an apple."""
    img = sky((0, "#0b0b0d"), (0.6, "#17171b"), (1, "#0f0f11"))
    glow(img, 0.74, 0.45, 420, "#5d5a60", 0.35)
    # A page seen from low down: rules running to the edge.
    v = np.clip((YY / h - 0.52) / 0.48, 0, 1)
    page = np.clip((YY / h - 0.52) * 90, 0, 1)
    mix(img, "#d9d5cb", page * (0.9 - 0.72 * v**0.7) * np.clip(1.35 - np.hypot((XX / w - 0.74) * 1.7, 0), 0.03, 1))
    rule = np.abs((np.sqrt(v) * 11) % 1 - 0.5) * 2
    mix(img, "#4a4650", np.clip((rule - 0.93) * 14, 0, 1) * page * 0.7)
    mix(img, "#c0342c", np.exp(-(((XX / w - 0.56 + 0.09 * v) / 0.0012) ** 2)) * page * 0.6)
    # Illegible lines of script, ending where the ink ran.
    script = []
    for r, (x0, x1) in enumerate([(0.585, 0.65), (0.58, 0.67), (0.57, 0.63)]):
        y = 0.52 + 0.48 * ((r + 2.36) / 11) ** 2 * 3.0
        x = x0
        while x < x1:
            l = rng.uniform(0.005, 0.014)
            script.append(([(x + l * t, y + rng.normal(0, 0.008)) for t in np.linspace(0, 1, 7)], 1.2))
            x += l + 0.004
    mix(img, "#141318", shape(lines=script) * 0.85)
    # The apple, lit from the left.
    ax, ay, r = 0.76, 0.5, 0.052
    k = W / H
    dx, dy = (XX / w - ax) / r, (YY / h - ay) / (r * k)
    ang = np.arctan2(dy, dx)
    body = 1 - 0.13 * np.exp(-(((ang + math.pi / 2) / 0.42) ** 2)) - 0.05 * np.exp(-(((ang - math.pi / 2) / 0.3) ** 2)) + 0.04 * np.cos(2 * ang)
    q = np.hypot(dx, dy) / body
    mix(img, "#000000", np.exp(-(((dx - 0.1) / 1.15) ** 2) - (((YY / h - (ay + r * k * 0.98)) / 0.035) ** 2)) * 0.75)
    lum = np.clip(0.62 - dx * 0.42 - dy * 0.42, 0, 1)[..., None]
    red = P.c("#2a0507") * (1 - lum) + P.c("#e23a34") * lum
    streak = noise2(rng, 4, 26)[..., None]
    red = red * (0.86 + 0.24 * streak)
    img += (red - img) * np.clip((1 - q) * r * w / 1.6, 0, 1)[..., None]
    mix(img, "#ffd9d0", np.exp(-(((dx + 0.42) / 0.16) ** 2) - ((dy + 0.42) / 0.26) ** 2) * 0.75)
    mix(img, "#120203", np.exp(-((dx / 0.3) ** 2) - ((dy + 0.84) / 0.1) ** 2) * 0.8)
    mix(img, "#3a2a1c", shape(lines=[([(ax, ay - r * k * 0.8), (ax + 0.003, ay - r * k * 1.04), (ax + 0.011, ay - r * k * 1.22)], 4)]))
    # Chains, hanging.
    links = []
    for cx, n, top in [(0.93, 7, -0.04), (0.965, 5, -0.04), (0.55, 4, -0.04)]:
        for i in range(n):
            y = top + i * 0.066
            links.append((cx, y, i % 2))

    def paint(d):
        for cx, y, side in links:
            a, b = (0.0016 if side else 0.0046) * w, 0.042 * h
            d.ellipse([cx * w - a, y * h - b, cx * w + a, y * h + b], outline=255, width=int(2.4 * S))

    mix(img, "#6e6c74", layer(paint) * 0.8)
    return img


def domain(rng):
    """A shrine at the centre of nowhere, space folding in around it."""
    img = sky((0, "#08091a"), (0.5, "#1a1a4a"), (1, "#0e0f1c"))
    cx, cy = 0.72, 0.42
    k = W / H
    dx, dy = XX / w - cx, (YY / h - cy) / k
    r, a = np.hypot(dx, dy), np.arctan2(dy, dx)
    swirl = 0.5 + 0.5 * np.sin(a * 3 + np.log(r + 0.004) * 9 + noise2(rng, 70, 60) * 5)
    fall = np.exp(-((r / 0.24) ** 2))
    mix(img, "#4a5cff", swirl**2 * fall * 0.75)
    mix(img, "#d23c78", (1 - swirl) ** 3 * np.exp(-((r / 0.3) ** 2)) * 0.6)
    mix(img, "#eaf0ff", np.exp(-(((r - 0.085) / 0.0045) ** 2)) * 0.9)
    mix(img, "#9fb2ff", np.exp(-(((r - 0.085) / 0.02) ** 2)) * 0.5)
    mix(img, "#04040c", np.clip((0.081 - r) * 600, 0, 1))
    stars(img, rng, 240, "#e6eaff", 0.95)
    # A flat dark water, ringed.
    sea = np.clip((YY / h - 0.8) * 60, 0, 1)
    mix(img, "#0c0d1c", sea * 0.95)
    rr = np.hypot(dx, (YY / h - 0.86) * 0.9)
    mix(img, "#7f8cff", np.clip(np.sin(rr * 420) - 0.86, 0, 1) * 6 * sea * np.exp(-((dx / 0.2) ** 2)) * 0.7)
    # The shrine: heavy roof, ribs underneath.
    x, y = cx, 0.82
    roof = [(x - 0.075, y - 0.2), (x - 0.05, y - 0.215), (x - 0.026, y - 0.32), (x - 0.034, y - 0.35), (x, y - 0.335), (x + 0.034, y - 0.35), (x + 0.026, y - 0.32), (x + 0.05, y - 0.215), (x + 0.075, y - 0.2), (x + 0.066, y - 0.175), (x - 0.066, y - 0.175)]
    pillars = [(x + s, y - 0.18, x + s + 0.0045, y) for s in (-0.05, -0.03, 0.0255, 0.0455)]
    mix(img, "#090813", shape(roof, rects=pillars + [(x - 0.062, y - 0.03, x + 0.062, y)]))
    mix(img, "#c23a5e", shape(rects=[(x - 0.02, y - 0.15, x + 0.02, y - 0.03)]) * 0.75)
    mix(img, "#ff6c8c", soft(shape(rects=[(x - 0.014, y - 0.13, x + 0.014, y - 0.03)]), 6) * 0.6)
    heap = [(x + rng.normal(0, 0.055), y + 0.012 + rng.uniform(-0.012, 0.03), q, q * 0.9) for q in rng.uniform(0.003, 0.0068, 90)]
    mix(img, "#13121f", shape(ellipses=heap))
    mix(img, "#4a4668", shape(ellipses=[(a - 0.0008, b - 0.006, c * 0.55, d * 0.4) for a, b, c, d in heap]) * 0.6)
    return img


def unit(rng):
    """A red sea, black pylons, and light standing up in crosses."""
    img = sky((0, "#170f26"), (0.4, "#4a2a6b"), (0.62, "#c9502f"), (0.7, "#ffb35a"), (0.701, "#7c1f22"), (1, "#1a1325"))
    glow(img, 0.72, 0.68, 420, "#ffd27a", 0.45)
    for y, a in [(0.16, 0.5), (0.34, 0.4), (0.5, 0.35)]:
        mist(img, rng, y, 0.05, "#b1486b", a, 420, 7)
    line = 0.7 * h
    # Crosses of light, far off.
    for x, t, g in [(0.77, 0.62, 1.0), (0.615, 0.36, 0.55), (0.9, 0.3, 0.45)]:
        top, bar, wide = 0.7 - t, 0.7 - t * 0.72, 0.0042 * g + 0.001
        m = shape(rects=[(x - wide, top, x + wide, 0.7), (x - wide * 6.5, bar - wide * 4, x + wide * 6.5, bar + wide * 4)])
        mix(img, "#ff9a5a", soft(m, 14 * g + 3) * 0.9)
        mix(img, "#fff3d6", soft(m, 1.2))
        ref = np.zeros_like(m)
        o = int(line)
        n = min(h - o, o)
        ref[o : o + n] = m[o - n : o][::-1]
        mix(img, "#ffb27a", soft(ref, 3) * noise2(rng, 26, 1.4) * 0.8)
    sea = YY > line
    mix(img, "#ff9a6a", np.clip(noise2(rng, 90, 1.5) - 0.55, 0, 1) * 2.6 * sea * np.clip(1 - (YY - line) / (h * 0.28), 0, 1))
    # Giants of armour laid out as hills: horned, angular.
    mix(img, "#2a1840", shape([(0, 0.72), (0, 0.5), (0.05, 0.46), (0.1, 0.53), (0.16, 0.5), (0.22, 0.6), (0.3, 0.63), (0.36, 0.7), (0.36, 0.72)]))
    # Pylons and wires, near.
    pyl, wires = [], []
    xs = [0.04, 0.27, 0.53, 0.84, 1.04]
    tops = [0.32, 0.38, 0.3, 0.2, 0.12]
    for x, t in zip(xs, tops):
        q = (1 - t) * 0.022
        for f in (0.0, 0.16, 0.32):
            y = t + f * (1 - t)
            pyl.append(([(x - q * (1.5 + f), y + 0.02), (x + q * (1.5 + f), y + 0.02)], 2.6))
        pyl += [([(x - q, 1), (x - q * 0.24, t)], 2.4), ([(x + q, 1), (x + q * 0.24, t)], 2.4)]
        for j in range(8):
            y0, y1 = t + (1 - t) * j / 8, t + (1 - t) * (j + 1) / 8
            q0, q1 = q * (0.24 + 0.76 * j / 8), q * (0.24 + 0.76 * (j + 1) / 8)
            pyl += [([(x - q0, y0), (x + q1, y1)], 1.2), ([(x + q0, y0), (x - q1, y1)], 1.2)]
    for (xa, ta), (xb, tb) in zip(zip(xs, tops), zip(xs[1:], tops[1:])):
        for f in (0.02, 0.17, 0.32):
            ya, yb = ta + f * (1 - ta) + 0.02, tb + f * (1 - tb) + 0.02
            for s in (-1, 1):
                wires.append(([(xa + (xb - xa) * t + s * 0.02, ya + (yb - ya) * t + 0.16 * t * (1 - t)) for t in np.linspace(0, 1, 24)], 1.0))
    mix(img, "#0d0815", shape(lines=pyl))
    mix(img, "#0d0815", shape(lines=wires) * 0.85)
    ridge = 0.93 * h + noise1(rng, w, 8, 5) * h * 0.05
    fill(img, ridge, "#120b1e", "#1a1325", 0.1)
    # Three green lamps on the nearest one.
    for y in (0.2, 0.33, 0.45):
        glow(img, 0.84, y + 0.02, 15, "#9be33b", 0.95)
    return img


def upside(rng):
    """The other side: a red storm over a small town."""
    img = sky((0, "#12060c"), (0.42, "#5b1220"), (0.68, "#c4312c"), (0.82, "#4b1420"), (1, "#120d12"))
    c1 = noise2(rng, 120, 40)
    mix(img, "#14060d", np.clip(c1 * 1.5 - 0.4, 0, 1) * np.clip(1.1 - YY / h * 1.3, 0, 1) * 0.9)
    mix(img, "#ff5a3c", np.clip(noise2(rng, 90, 26) - 0.55, 0, 1) * 2.2 * np.clip(0.8 - YY / h, 0, 1) * 0.8)
    glow(img, 0.72, 0.5, 260, "#ff6a48", 0.45)
    # Something with too many legs, standing in the weather.
    legs = []
    for s, q in [(-1, 0.05), (-1, 0.095), (-1, 0.135), (1, 0.05), (1, 0.1), (1, 0.145)]:
        knee = (0.72 + s * q * 0.62, 0.36 + q * 0.4)
        legs.append(([(0.72 + s * 0.012, 0.36), knee, (0.72 + s * q, 0.95)], 5 - q * 14))
    body = shape(ellipses=[(0.72, 0.36, 0.02, 0.0075), (0.722, 0.3, 0.008, 0.008)], lines=legs)
    mix(img, "#1a070e", soft(body, 3.5) * 0.8)
    bolt = []
    for x, y in [(0.55, 0.05), (0.87, 0.02), (0.62, 0.0)]:
        pts = [(x, y)]
        while pts[-1][1] < 0.66:
            pts.append((pts[-1][0] + rng.normal(0, 0.011), pts[-1][1] + rng.uniform(0.04, 0.09)))
        bolt.append((pts, 1.6))
    m = shape(lines=bolt)
    mix(img, "#ff7a5a", soft(m, 8) * 0.8)
    mix(img, "#ffe3d2", m * 0.9)
    ridge = 0.8 * h + noise1(rng, w, 6, 6) * h * 0.05
    fill(img, ridge, "#3a1019", "#5a1a22", 0.12)
    mix(img, "#2a0b13", pines(rng, ridge, 150, 16, 44))
    # Houses, one with coloured bulbs strung along it.
    houses, roofs = [], []
    for x, r in [(0.1, 0.03), (0.2, 0.024), (0.31, 0.032), (0.45, 0.026), (0.57, 0.034), (0.7, 0.026), (0.82, 0.04), (0.95, 0.03)]:
        houses.append((x - r, 0.98 - r * 2.7, x + r, 1))
        roofs.append([(x - r * 1.2, 0.985 - r * 2.7), (x - r * 0.1, 0.985 - r * 5.2), (x + r * 1.2, 0.985 - r * 2.7)])
    mix(img, "#12070b", shape(*roofs, rects=houses))
    light_up(img, shape(rects=[(0.805, 0.915, 0.813, 0.95), (0.835, 0.915, 0.843, 0.95)]), "#ffca7a")
    x = np.linspace(0.772, 0.868, 15)
    y = 0.885 + 0.012 * np.abs(np.sin(np.linspace(0, 3 * math.pi, 15)))
    for i, (a, b) in enumerate(zip(x, y)):
        col = ["#ff4b4b", "#ffd24b", "#5bd6ff", "#74e36a"][i % 4]
        glow(img, a, b, 7, col, 0.95)
    # Vines reaching in from the side.
    seg, tips = [], []
    for x0, y0, a, l in [(1.02, 0.3, 2.7, 0.2), (1.02, 0.75, 3.4, 0.16), (-0.02, 0.86, -0.25, 0.18)]:
        branch(rng, x0 * w, y0 * h, a, l * w, 13 * S, seg, tips)
    mix(img, "#0e0509", twigs(seg))
    ash = [(rng.uniform(0, 1), rng.uniform(0, 0.95), q, q) for q in rng.uniform(0.0004, 0.0013, 210)]
    mix(img, "#ffd9cf", soft(shape(ellipses=ash), 0.4) * 0.65)
    return img


def desert(rng):
    """New Mexico: a motorhome a long way from the road."""
    img = sky((0, "#2f5a4a"), (0.35, "#9dbb55"), (0.6, "#f2dc7a"), (0.7, "#e6a24a"), (1, "#16170f"))
    glow(img, 0.45, 0.6, 330, "#fff6b8", 0.6)
    disc(img, 0.45, 0.5, 40, "#fffbd8")
    for x, y, r in [(0.16, 0.34, 0.07), (0.62, 0.24, 0.08), (0.9, 0.36, 0.1)]:
        cloud(img, rng, x, y, r, "#fbf3c2", "#c9b765", 14)

    def mesa(spans, col, lit, y1):
        for a, b, t in spans:
            pts = [(a - 0.03, y1), (a, t + 0.06), (a + 0.005, t), (b - 0.006, t + 0.006), (b, t + 0.07), (b + 0.035, y1)]
            m = shape(pts)
            mix(img, col, m)
            lay = np.sin(YY / h * 150 + 2 * noise2(rng, 60, 8))
            mix(img, lit, np.clip(lay, 0, 1) * m * 0.3)

    mesa([(0.52, 0.6, 0.52), (0.78, 0.95, 0.44)], "#b9743f", "#e8ae62", 0.74)
    mesa([(0.62, 0.72, 0.5), (0.02, 0.13, 0.54)], "#8f4f2c", "#cf8446", 0.78)
    fill(img, 0.72 * h + noise1(rng, w, 4, 5) * h * 0.03, "#d09a4c", "#a56a34", 0.2)
    fill(img, 0.84 * h + noise1(rng, w, 6, 5) * h * 0.04, "#8a5a2c", "#16170f", 0.3)
    # The motorhome, cream with a stripe, its door open.
    x, y = 0.73, 0.83
    body = [(x - 0.052, y), (x - 0.052, y - 0.17), (x - 0.046, y - 0.19), (x + 0.04, y - 0.19), (x + 0.046, y - 0.165), (x + 0.048, y - 0.1), (x + 0.062, y - 0.085), (x + 0.064, y)]
    mix(img, "#4a2f18", soft(shape(ellipses=[(x + 0.004, y + 0.035, 0.066, 0.006)]), 4) * 0.8)
    mix(img, "#efe6c8", shape(body))
    mix(img, "#b98a4a", shape(rects=[(x - 0.052, y - 0.085, x + 0.05, y - 0.062)]))
    mix(img, "#8c4a2a", shape(rects=[(x - 0.052, y - 0.058, x + 0.063, y - 0.05)]))
    mix(img, "#33413a", shape([(x + 0.03, y - 0.165), (x + 0.044, y - 0.165), (x + 0.0465, y - 0.105), (x + 0.03, y - 0.105)], rects=[(x - 0.045, y - 0.16, x - 0.026, y - 0.11), (x - 0.02, y - 0.16, x - 0.004, y - 0.11)]))
    mix(img, "#231a10", shape(rects=[(x + 0.006, y - 0.165, x + 0.02, y - 0.01)]))
    mix(img, "#1a1510", shape(ellipses=[(x - 0.032, y + 0.005, 0.0085, 0.0085), (x + 0.045, y + 0.005, 0.0085, 0.0085)]))
    mix(img, "#a7a38c", shape(ellipses=[(x - 0.032, y + 0.005, 0.0038, 0.0038), (x + 0.045, y + 0.005, 0.0038, 0.0038)]))
    # A thin tint of smoke from the roof vent.
    sm = [(x - 0.03 - t * 0.08 + 0.006 * math.sin(t * 14), y - 0.2 - t * 0.42, 0.003 + t * 0.014, 0.003 + t * 0.012) for t in np.linspace(0, 1, 40)]
    mix(img, "#c9e86a", soft(shape(ellipses=sm), 7) * 0.5)
    for cx, cy, t in [(0.9, 0.95, 0.42), (0.6, 0.88, 0.2), (0.25, 0.9, 0.26), (0.955, 0.93, 0.24)]:
        q = t * 0.018
        arm = [([(cx, cy), (cx, cy - t)], t * 24), ([(cx, cy - t * 0.4), (cx - q * 2.1, cy - t * 0.42), (cx - q * 2.2, cy - t * 0.72)], t * 15), ([(cx, cy - t * 0.3), (cx + q * 2, cy - t * 0.32), (cx + q * 2.1, cy - t * 0.58)], t * 15)]
        mix(img, "#2b3a20", shape(lines=arm))
    return img


def arrakis(rng):
    """Dunes under two moons, and a ridge that moves."""
    img = sky((0, "#e9c59a"), (0.4, "#f6dcb4"), (0.65, "#fbead0"), (1, "#faf0e0"))
    glow(img, 0.36, 0.4, 360, "#fffaf0", 0.8)
    disc(img, 0.74, 0.26, 52, "#fbf2e2", 0.95, 2)
    disc(img, 0.83, 0.17, 20, "#f3dcbc", 0.95, 2)
    mix(img, "#e2b98c", np.clip(noise2(rng, 24, 22) - 0.5, 0, 1) * (np.hypot(XX - 0.74 * w, YY - 0.26 * h) < 51 * S) * 0.8)
    for k, (base, amp, col, lit, f) in enumerate([(0.56, 0.07, "#dfa873", "#f3cf9f", 7), (0.66, 0.09, "#cd8a55", "#efbd84", 5.2), (0.78, 0.1, "#b86f41", "#e6a368", 4), (0.92, 0.08, "#e0b283", "#f6dcb8", 3)]):
        ph = [0.3, 2.2, 4.4, 1.1][k]
        s = np.sin(X * f * 2 + ph)
        ridge = (base - amp * (1 - np.abs(s) ** 0.75) - 0.02 * np.sin(X * 13 + k)) * h
        fill(img, ridge, col, "#faf0e0" if k == 3 else lit, 0.34)
        d = (YY - ridge[None]) / S
        # Each dune has a lit side and a side in shadow, meeting along its crest.
        side = np.clip(np.cos(X * f * 2 + ph) * np.sign(s) * 4, 0, 1)[None]
        mix(img, lit, side * np.exp(-np.clip(d, 0, None) / 60) * (d > 0) * 0.5)
        rip = np.sin(d * 0.55 + 6 * np.sin(XX / w * 14 + k) + XX / S * 0.02)
        mix(img, "#8f5230", np.clip(rip, 0, 1) * (d > 3) * np.exp(-np.clip(d, 0, None) / 90) * 0.13)
        mist(img, rng, base + 0.02, 0.04, "#fff3dd", 0.35)
        if k == 1:
            # The arch of its back, ringed, and the dust it throws up.
            t = np.linspace(math.pi, 2 * math.pi, 50)
            for r, c2 in [(0.0, "#6e4128"), (0.0045, "#9a6340")]:
                mix(img, c2, shape(lines=[([(0.655 + math.cos(a) * 0.1, 0.71 + math.sin(a) * 0.24 - r * 3) for a in t], 44 - r * 4200)]))
            rings = [([(0.655 + math.cos(a) * (0.1 + q), 0.71 + math.sin(a) * (0.24 + q * 4.4)) for q in (-0.0115, 0.0115)], 1.5) for a in np.linspace(math.pi * 1.02, math.pi * 1.98, 40)]
            mix(img, "#4a2a18", shape(lines=rings) * 0.7)
            for x in (0.553, 0.757):
                glow(img, x, 0.7, 74, "#f3d3a4", 0.9)
    # A string of walkers, stepping without rhythm.
    ppl = []
    for x, y in [(0.445, 0.745), (0.458, 0.748), (0.477, 0.75), (0.486, 0.751)]:
        ppl.append([(x - 0.0022, y), (x - 0.0016, y - 0.034), (x, y - 0.045), (x + 0.0016, y - 0.034), (x + 0.003, y)])
    mix(img, "#4a2a18", shape(*ppl))
    return img


def ring(rng):
    """Green hills, a round door, and a red mountain a long walk away."""
    img = sky((0, "#1c2b3c"), (0.4, "#6d7f6a"), (0.62, "#f0c777"), (0.75, "#9a8a4e"), (1, "#14170f"))
    glow(img, 0.36, 0.6, 360, "#ffeeb4", 0.6)
    # The mountain keeps its own weather.
    glow(img, 0.83, 0.34, 220, "#b5371e", 0.75)
    mix(img, "#1b1210", noise2(rng, 80, 26) * np.exp(-(((XX / w - 0.83) / 0.14) ** 2) - ((YY / h - 0.14) / 0.16) ** 2) * 1.1)
    mt = np.interp(X, [0.66, 0.74, 0.795, 0.815, 0.845, 0.865, 0.93, 1], [0.76, 0.6, 0.34, 0.27, 0.28, 0.36, 0.6, 0.7]) * h
    mt = gaussian_filter1d(mt, 3) + gaussian_filter1d(rng.standard_normal(w), 4) * 9
    mt[X < 0.66] = h
    fill(img, mt, "#33221f", "#6b4a3c", 0.5)
    lava = [([(0.83, 0.285), (0.826, 0.36), (0.834, 0.43), (0.822, 0.52)], 3), ([(0.834, 0.43), (0.846, 0.5)], 2)]
    mix(img, "#ff7a2a", soft(shape(lines=lava), 5) * 0.9)
    mix(img, "#ffd27a", shape(lines=lava) * 0.9)
    glow(img, 0.83, 0.26, 40, "#ffb14a", 0.95)
    # A thin dark tower beside it.
    mix(img, "#1a1315", shape([(0.722, 0.66), (0.727, 0.34), (0.724, 0.27), (0.729, 0.31), (0.7315, 0.31), (0.7365, 0.27), (0.7335, 0.34), (0.739, 0.66)]))
    glow(img, 0.7303, 0.285, 9, "#ff8a2a", 1)
    ridge = 0.62 * h + noise1(rng, w, 9, 7) * h * 0.13
    fill(img, ridge, "#6f7a72", "#c9b77c", 0.16)
    mix(img, "#eef0e6", np.clip(noise2(rng, 5, 12) - 0.35, 0, 1) * np.exp(-np.clip(YY - ridge[None], 0, None) / (9 * S)) * (YY > ridge[None]) * (ridge[None] < 0.6 * h) * 1.2)
    for base, amp, col, low in [(0.74, 0.07, "#6f8a45", "#94a25a"), (0.83, 0.08, "#4d6e36", "#6b8644")]:
        fill(img, (base - amp * np.sin(X * 9 + base * 40)) * h, col, low, 0.18)
    # The hill with the door in it.
    hill = (1.02 - 0.27 * np.exp(-(((X - 0.52) / 0.085) ** 2)) - 0.12 * np.exp(-(((X - 0.16) / 0.12) ** 2))) * h
    fill(img, hill, "#3c5a2b", "#14170f", 0.4)
    mix(img, "#a8c060", np.exp(-np.clip(YY - hill[None], 0, None) / (5 * S)) * (YY > hill[None]) * 0.55)
    dx, dy = 0.52, 0.875
    disc(img, dx, dy, 27, "#5d4326")
    disc(img, dx, dy, 22, "#2f7a4a")
    mix(img, "#1f5a36", shape(lines=[([(dx + o, dy - 0.045), (dx + o, dy + 0.045)], 1) for o in (-0.006, 0, 0.006)]) * 0.8)
    disc(img, dx, dy, 2.6, "#ffd86a")
    for ox in (-0.034, 0.034):
        glow(img, dx + ox, dy, 24, "#ffc45a", 0.7)
        disc(img, dx + ox, dy, 9, "#ffe39a")
        mix(img, "#5d4326", shape(lines=[([(dx + ox - 0.005, dy), (dx + ox + 0.005, dy)], 1.3), ([(dx + ox, dy - 0.021), (dx + ox, dy + 0.021)], 1.3)]))
    mix(img, "#8a7348", shape([(dx - 0.004, dy + 0.06), (dx + 0.004, dy + 0.06), (dx + 0.03, 1), (dx - 0.005, 1)]) * 0.8)
    # A party of nine, small on the skyline.
    folk = []
    for i in range(9):
        x = 0.245 + i * 0.0085 + rng.normal(0, 0.001)
        y = (0.83 - 0.08 * math.sin(x * 9 + 0.83 * 40)) + 0.004
        t = rng.uniform(0.03, 0.05)
        folk.append([(x - 0.0018, y), (x - 0.001, y - t), (x + 0.001, y - t), (x + 0.0018, y)])
    mix(img, "#1a2212", shape(*folk))
    return img


def castle(rng):
    """A castle over a black lake, every window lit."""
    img = sky((0, "#0b1020"), (0.45, "#1c2a4a"), (0.68, "#4a5a7c"), (0.72, "#22304f"), (1, "#11131c"))
    stars(img, rng, 240, "#fff3d6", 0.6)
    glow(img, 0.4, 0.26, 190, "#d9e0f7", 0.4)
    disc(img, 0.4, 0.26, 34, "#f7f1dc")
    fill(img, 0.6 * h + noise1(rng, w, 6, 7) * h * 0.16, "#2a3858", "#50618a", 0.2)
    line = 0.8 * h
    land = np.zeros((h, w), np.float32)
    rock = np.interp(X, [0, 0.55, 0.6, 0.64, 0.9, 0.95, 1], [1, 1, 0.76, 0.64, 0.62, 0.76, 0.79]) * h + gaussian_filter1d(rng.standard_normal(w), 4) * 9
    land = np.maximum(land, np.clip(YY - rock[None], 0, 1) * (YY < line))
    parts, rects = [], [(0.66, 0.46, 0.89, 0.68), (0.7, 0.4, 0.8, 0.6)]
    for x, wide, top, roof in [(0.645, 0.013, 0.46, 0.13), (0.672, 0.02, 0.34, 0.15), (0.706, 0.012, 0.26, 0.15), (0.735, 0.026, 0.14, 0.17), (0.768, 0.012, 0.24, 0.14), (0.8, 0.02, 0.3, 0.14), (0.828, 0.014, 0.18, 0.18), (0.858, 0.022, 0.36, 0.13), (0.888, 0.012, 0.44, 0.13)]:
        k = wide / 2
        parts.append([(x - k * 1.3, top + roof), (x, top), (x + k * 1.3, top + roof)])
        rects.append((x - k, top + roof, x + k, 0.68))
    # Buttresses of the long hall.
    for i in range(7):
        x = 0.705 + i * 0.0145
        parts.append([(x - 0.002, 0.4), (x, 0.355), (x + 0.002, 0.4)])
    land = np.maximum(land, shape(*parts, rects=rects))
    mix(img, "#0b0f1b", land)
    lit = shape(rects=[(0.707 + i * 0.0145, 0.47, 0.7125 + i * 0.0145, 0.56) for i in range(6)] + [(x, y, x + 0.0022, y + 0.026) for x, y in [(0.643, 0.63), (0.668, 0.53), (0.675, 0.58), (0.705, 0.44), (0.732, 0.35), (0.738, 0.35), (0.766, 0.43), (0.797, 0.48), (0.804, 0.53), (0.827, 0.4), (0.827, 0.47), (0.853, 0.54), (0.862, 0.54), (0.887, 0.61), (0.82, 0.6), (0.84, 0.62), (0.69, 0.62), (0.875, 0.64)]])
    light_up(img, lit, "#ffca62", 0.95)
    # Everything again, in the lake.
    o = int(line)
    n = min(h - o, o)
    for m, col, a in [(land, "#0a0d17", 0.75), (lit, "#ffca62", 0.8)]:
        ref = np.zeros_like(m)
        ref[o : o + n] = m[o - n : o][::-1]
        mix(img, col, gaussian_filter(ref, (7 * S, 1)) * a * (1.6 if a == 0.8 else 1) * (0.55 + 0.45 * noise2(rng, 40, 1.4)))
    mix(img, "#8fa2cc", np.clip(noise2(rng, 100, 1.5) - 0.58, 0, 1) * 1.6 * (YY > line) * 0.7)
    # Boats crossing, a lantern each.
    for x, y in [(0.3, 0.86), (0.36, 0.84), (0.43, 0.875), (0.5, 0.85), (0.555, 0.88)]:
        mix(img, "#070a12", shape([(x - 0.011, y), (x + 0.011, y), (x + 0.007, y + 0.022), (x - 0.007, y + 0.022)]))
        glow(img, x + 0.008, y - 0.022, 17, "#ffc45a", 0.85)
        disc(img, x + 0.008, y - 0.022, 2, "#fff0c0")
    # Letters on the wing.
    mix(img, "#0a0d17", shape(*[crow(x, y, r, l) for x, y, r, l in [(0.42, 0.24, 0.008, 0.6), (0.52, 0.36, 0.01, 0.4), (0.57, 0.2, 0.007, 0.8)]]))
    mix(img, "#f4ead0", shape(rects=[(0.519, 0.385, 0.525, 0.405), (0.418, 0.265, 0.423, 0.28)]))
    return img


def twin(rng):
    """Two suns going down behind a small white house."""
    img = sky((0, "#1c2348"), (0.34, "#7a4f7c"), (0.58, "#f08a5a"), (0.72, "#ffd38c"), (0.8, "#b5714a"), (1, "#14121a"))
    stars(img, rng, 70, "#ffffff", 0.24)
    glow(img, 0.7, 0.58, 420, "#ffdca0", 0.55)
    disc(img, 0.665, 0.54, 44, "#fff3cf")
    disc(img, 0.735, 0.68, 31, "#ff9a5a")
    for y, a in [(0.4, 0.4), (0.5, 0.35)]:
        mist(img, rng, y, 0.03, "#ffb98a", a, 420, 5)
    # A wedge of something enormous, very high up.
    mix(img, "#8f86ad", shape([(0.3, 0.17), (0.475, 0.225), (0.33, 0.232)]) * 0.75)
    mix(img, "#c5b9d0", shape([(0.3, 0.17), (0.475, 0.225), (0.326, 0.205)]) * 0.75)
    mix(img, "#8f86ad", shape(rects=[(0.332, 0.13, 0.348, 0.155), (0.338, 0.15, 0.342, 0.19)]) * 0.8)
    fill(img, (0.76 - 0.02 * np.sin(X * 11)) * h + noise1(rng, w, 7, 5) * h * 0.02, "#a4623f", "#c98a58", 0.12)
    fill(img, (0.84 - 0.035 * np.sin(X * 5 + 1)) * h, "#5f3a34", "#3a2830", 0.2)
    # Domes, vanes and the pit.
    dome = lambda x, y, r: [(x + math.cos(t) * r, y + math.sin(t) * r * W / H * 0.82) for t in np.linspace(math.pi, 2 * math.pi, 30)]
    mix(img, "#e8c9a2", shape(dome(0.82, 0.86, 0.026), rects=[(0.838, 0.8, 0.853, 0.86)]))
    mix(img, "#4a2f34", shape([(0.822, 0.86), (0.822, 0.765), (0.834, 0.79), (0.846, 0.86)]) * 0.5)
    mix(img, "#2a1c22", shape([(0.804, 0.86), (0.804, 0.82), (0.811, 0.805), (0.818, 0.82), (0.818, 0.86)]))
    mix(img, "#c49a78", shape(dome(0.93, 0.875, 0.016)))
    for x, y, t in [(0.88, 0.88, 0.3), (0.6, 0.86, 0.2), (0.97, 0.9, 0.36), (0.56, 0.84, 0.13)]:
        mix(img, "#1d141a", shape(lines=[([(x, y), (x, y - t)], 3.4), ([(x - 0.006, y - t * 0.7), (x + 0.006, y - t * 0.7)], 2.4), ([(x - 0.004, y - t * 0.82), (x + 0.004, y - t * 0.82)], 2)], ellipses=[(x, y - t, 0.0016, 0.0016)]))
    fill(img, (0.94 - 0.03 * np.sin(X * 4 + 2.6)) * h, "#241920", "#14121a", 0.15)
    return img


def railway(rng):
    """A train that runs through shallow water."""
    img = sky((0, "#8fbfe0"), (0.35, "#cfe4ec"), (0.58, "#fde9dc"), (0.6, "#bcd8e4"), (1, "#f3f7f8"))
    glow(img, 0.36, 0.5, 340, "#fff6ec", 0.8)
    for x, y, r, n in [(0.86, 0.56, 0.2, 34), (0.6, 0.57, 0.1, 18), (0.14, 0.56, 0.11, 18), (0.34, 0.58, 0.06, 10)]:
        cloud(img, rng, x, y, r, "#ffffff", "#e6c9d0", n)
    line = int(0.6 * h)
    top = img[:line].copy()
    n = min(h - line, line)
    d = np.linspace(0, 1, n)[:, None, None]
    img[line : line + n] = img[line : line + n] * (0.25 + 0.75 * d) + gaussian_filter(top[line - n :][::-1], (5, 2, 0)) * (0.75 - 0.75 * d)
    mix(img, "#ffffff", np.exp(-(((YY - line) / (3 * S)) ** 2)) * 0.6)
    mix(img, "#6fa6c4", np.clip(noise2(rng, 130, 1.6) - 0.56, 0, 1) * 1.8 * (YY > line) * 0.7)
    # Islands with a house and a tree.
    for x, r in [(0.47, 0.03), (0.955, 0.04)]:
        mix(img, "#5f8a6a", shape([(x + math.cos(t) * r, 0.61 - math.sin(t) * r * 0.9) for t in np.linspace(0, math.pi, 20)]))
        mix(img, "#8a5b4a", shape([(x - r * 0.34, 0.575), (x - r * 0.12, 0.535), (x + r * 0.1, 0.575)], rects=[(x - r * 0.26, 0.572, x + r * 0.03, 0.6)]))
        mix(img, "#3f6d56", shape(ellipses=[(x + r * 0.45, 0.545, r * 0.24, r * 0.24)]))
    # Rails just under the surface, poles beside them.
    ry = 0.785
    mix(img, "#7f97a6", shape(rects=[(0, ry + 0.012, 1, ry + 0.017)]) * 0.55)
    poles, wires = [], []
    xs = np.arange(0.03, 1.1, 0.135)
    for x in xs:
        poles += [([(x, ry + 0.02), (x, 0.4)], 2.4), ([(x - 0.007, 0.43), (x + 0.007, 0.43)], 2)]
    for a, b in zip(xs[:-1], xs[1:]):
        for s in (-0.006, 0.006):
            wires.append(([(a + s + (b - a) * t, 0.43 + 0.13 * t * (1 - t)) for t in np.linspace(0, 1, 18)], 0.9))
    mix(img, "#4d6474", shape(lines=poles) * 0.9)
    mix(img, "#4d6474", shape(lines=wires) * 0.65)
    # Two cars, red over cream, lamps on.
    x0, x1 = 0.665, 0.83
    for a, b in [(x0, 0.7455), (0.7485, x1)]:
        mix(img, "#b5463f", shape([(a, ry), (a, 0.665), (a + 0.004, 0.645), (b - 0.004, 0.645), (b, 0.665), (b, ry)]))
        mix(img, "#f4e6cc", shape(rects=[(a, 0.68, b, 0.735)]))
        mix(img, "#5b3a3a", shape(rects=[(a - 0.001, 0.638, b + 0.001, 0.65)]))
        wn = np.arange(a + 0.006, b - 0.008, 0.0108)
        lit = shape(rects=[(v, 0.687, v + 0.0074, 0.728) for v in wn])
        mix(img, "#3d5668", lit)
        mix(img, "#ffd98a", lit * 0.8)
    m = shape([(x0, ry), (x0, 0.645), (x1, 0.645), (x1, ry)])
    ref = np.zeros_like(m)
    o = int((ry + 0.006) * h)
    ref[o : min(h, 2 * o)] = m[: min(h, 2 * o) - o][::-1][:0] if False else 0
    q = min(h - o, o)
    ref[o : o + q] = m[o - q : o][::-1]
    mix(img, "#b5463f", gaussian_filter(ref, (5 * S, 2)) * 0.5 * np.clip(noise2(rng, 60, 1.4) * 1.5, 0, 1))
    mix(img, "#ffffff", shape(rects=[(x0 - 0.02, ry + 0.004, x1 + 0.012, ry + 0.009)]) * 0.8)
    birds(img, [(0.55, 0.22, 8), (0.57, 0.26, 6), (0.53, 0.3, 5)], "#6f8a9a", 0.8)
    return img


def winter(rng):
    """A wall of ice at the end of the world, a wood before it."""
    img = sky((0, "#a9c0d2"), (0.45, "#dbe6ee"), (1, "#f4f7fa"))
    glow(img, 0.42, 0.34, 300, "#ffffff", 0.7)
    disc(img, 0.42, 0.33, 26, "#ffffff", 0.95, 3)
    fill(img, 0.52 * h + noise1(rng, w, 6, 7) * h * 0.2, "#c3d3df", "#e3ecf2", 0.3)
    edge = np.interp(X, [0, 0.5, 1], [0.62, 0.44, 0.2]) + gaussian_filter1d(rng.standard_normal(w), 14) * 0.03
    m = np.clip((YY / h - edge[None]) * h / 2, 0, 1)
    deep = np.clip((YY / h - edge[None]) / 0.6, 0, 1)
    ice = noise2(rng, 6, 80)
    col = P.c("#e9f5fb") * (1 - deep[..., None]) + P.c("#8fb6cd") * deep[..., None]
    img += (col - img) * m[..., None]
    mix(img, "#5f93b2", np.clip(ice - 0.48, 0, 1) * 2.6 * m * 0.55)
    mix(img, "#ffffff", np.clip(0.44 - ice, 0, 1) * 3 * m * 0.8)
    mix(img, "#ffffff", np.exp(-np.clip(YY / h - edge[None], 0, None) * 60) * m * 0.9)
    # Stairs and a cage up the face, a fire at the top.
    zig = [(0.775 + (0.012 if i % 2 else -0.012), 0.86 - i * 0.052) for i in range(11)]
    mix(img, "#3f5566", shape(lines=[(zig, 1.6)], rects=[(0.8, 0.34, 0.8014, 0.86), (0.797, 0.5, 0.8044, 0.545), (0.755, 0.285, 0.813, 0.325)]) * 0.85)
    glow(img, 0.79, 0.27, 22, "#ff9a4a", 0.95)
    disc(img, 0.79, 0.275, 2.6, "#fff0c8")
    mist(img, rng, 0.78, 0.07, "#ffffff", 0.8)
    for base, col, lo, hi, n in [(0.86, "#9db3c2", 14, 34, 260), (0.92, "#617c8f", 24, 60, 190), (1.02, "#34495a", 46, 104, 90)]:
        ridge = base * h + noise1(rng, w, 7, 5) * h * 0.04
        t = pines(rng, ridge, n, lo, hi)
        mix(img, col, t)
        # Snow lies on the side of each tree away from the wind.
        mix(img, "#ffffff", np.clip(t - np.roll(t, (5 * S, 3 * S), (0, 1)), 0, 1) * 0.7)
        fill(img, ridge, "#eef4f8", "#f4f7fa", 0.1)
        mist(img, rng, base - 0.03, 0.05, "#f4f8fb", 0.5)
    # A tree with red leaves and white bark.
    seg, tips = [], []
    for a, l in [(-1.5, 0.05), (-2.2, 0.04), (-0.9, 0.04)]:
        branch(rng, 0.585 * w, 0.8 * h, a, l * w, 6 * S, seg, tips)
    mix(img, "#fbfaf6", twigs(seg + [(0.585 * w, 0.95 * h, 0.585 * w, 0.8 * h, 9 * S)]))
    red = [(x / w + rng.normal(0, 0.003), y / h + rng.normal(0, 0.012), 0.0022, 0.0018) for x, y in tips for _ in range(5)]
    mix(img, "#b5302c", shape(ellipses=red) * 0.95)
    mix(img, "#2c3d4a", shape(*[crow(x, y, r, l) for x, y, r, l in [(0.6, 0.24, 0.01, 0.6), (0.63, 0.33, 0.007, 0.3), (0.55, 0.3, 0.006, 0.8)]]) * 0.9)
    return img


def bebop(rng):
    """A gate in orbit, a red planet and somewhere to be."""
    img = sky((0, "#0a0d1c"), (0.6, "#16203a"), (1, "#101420"))
    mix(img, "#2f4a7a", noise2(rng, 200, 90) ** 2 * 0.6)
    mix(img, "#8a3a4a", noise2(rng, 170, 70) ** 3 * 0.7)
    stars(img, rng, 520, "#fff4e0", 1.0)
    # The planet, large, in half shadow, with its rings.
    px, py, r = 0.8, 0.62, 0.105
    k = W / H
    dx, dy = (XX / w - px) / r, (YY / h - py) / (r * k)
    q = np.hypot(dx, dy)
    band = np.sin(dy * 15 + noise2(rng, 90, 12) * 5) * 0.5 + 0.5
    lum = np.clip(0.85 - (dx * 0.75 + dy * 0.55), 0, 1)[..., None]
    col = (P.c("#c2502f") * (1 - band[..., None]) + P.c("#f0b06a") * band[..., None]) * (0.12 + 0.95 * lum)
    ringm = lambda rr: np.exp(-(((np.hypot(dx * 0.98 + dy * 0.16, (dy - dx * 0.16) * 4.6) - rr) / 0.045) ** 2))
    back = (dy - dx * 0.16) < 0
    for rr, a in [(1.42, 0.8), (1.6, 0.55), (1.78, 0.35)]:
        mix(img, "#f3d3a4", ringm(rr) * a * back)
    img += (col - img) * np.clip((1 - q) * r * w / 1.6, 0, 1)[..., None]
    for rr, a in [(1.42, 0.85), (1.6, 0.6), (1.78, 0.4)]:
        mix(img, "#f3d3a4", ringm(rr) * a * ~back)
    # The gate: a broken ring of girders, lights around it, a trail through.
    gx, gy, gr = 0.53, 0.36, 0.04
    e = np.hypot((XX / w - gx) / 0.62, (YY / h - gy) / k)
    ang = np.arctan2((YY / h - gy) / k, (XX / w - gx) / 0.62)
    seg = np.clip(np.cos(ang * 12) * 6 + 3, 0, 1)
    glow(img, gx, gy, 70, "#6fd0e6", 0.5)
    mix(img, "#c4d3dc", np.clip((0.0042 - np.abs(e - gr)) * 1400, 0, 1) * (0.35 + 0.65 * seg))
    mix(img, "#8fe6f5", np.exp(-(((e - gr * 0.72) / 0.0035) ** 2)) * 0.55)
    t = np.linspace(0, 1, 40)
    trail = [(0.02 + (gx - 0.02) * a, 0.86 - 0.5 * a - 0.12 * math.sin(a * math.pi)) for a in t]
    m = shape(lines=[(trail, 1.6)])
    mix(img, "#ffd27a", soft(m, 5) * 0.7 * np.clip(XX / w * 2, 0, 1))
    mix(img, "#fff3d2", m * np.clip(XX / w * 2, 0, 1))
    mix(img, "#e8544a", shape([(gx - 0.008, gy + 0.035), (gx + 0.008, gy - 0.004), (gx - 0.001, gy - 0.004), (gx - 0.005, gy - 0.02), (gx - 0.0075, gy + 0.012)]))
    return img


SCENES = dict(spider=spider, nevermore=nevermore, knight=knight, grand=grand, soul=soul, hunter=hunter, leafy=leafy, wisteria=wisteria, walls=walls, notebook=notebook, domain=domain, unit=unit, upside=upside, desert=desert, arrakis=arrakis, ring=ring, castle=castle, twin=twin, railway=railway, winter=winter, bebop=bebop)


def main(SCENES=SCENES):
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[1:] or SCENES:
        rng = np.random.default_rng(sum(map(ord, name)))
        img = SCENES[name](rng)
        im = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).resize((W, H), Image.LANCZOS)
        grain = rng.standard_normal((H, W, 1)) * 3.0
        im = Image.fromarray(np.clip(np.asarray(im, np.float32) + grain, 0, 255).astype(np.uint8))
        im.save(OUT / f"{name}.jpg", quality=84, optimize=True)
        print(name, flush=True)


if __name__ == "__main__":
    main()
