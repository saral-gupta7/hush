"""Paint the four places on the site: the sea, rain, snow and a field. 2000x1250, open sky for words.

    uv run --with numpy --with scipy --with pillow Scripts/art/places.py [place ...]

Writes web/<place>.webp and a small web/<place>-s.webp for phones.
"""

import math
import pathlib
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, gaussian_filter1d

import paint as P

P.W, P.H, P.S = 2000, 1250, 2
P.w, P.h = P.W * P.S, P.H * P.S
P.YY, P.XX = np.mgrid[0 : P.h, 0 : P.w].astype(np.float32)
from paint import birds, branch, disc, fill, glow, layer, mix, noise1, noise2, pines, sky, stars, twigs

W, H, S, w, h, XX, YY = P.W, P.H, P.S, P.w, P.h, P.XX, P.YY
OUT = pathlib.Path(__file__).resolve().parents[2] / "web"
X = np.arange(w) / w


def shape(*polys, rects=(), lines=(), ellipses=(), blur=0):
    """A mask in picture pixels, measured from the middle of the bottom third."""

    def draw(d):
        for p in polys:
            d.polygon([(x * S, y * S) for x, y in p], fill=255)
        for a, b, c, e in rects:
            d.rectangle([a * S, b * S, c * S, e * S], fill=255)
        for x, y, a, b in ellipses:
            d.ellipse([(x - a) * S, (y - b) * S, (x + a) * S, (y + b) * S], fill=255)
        for pts, t in lines:
            d.line([(x * S, y * S) for x, y in pts], fill=255, width=max(1, int(t * S)), joint="curve")

    return layer(draw, blur)


def mist(img, rng, y, tall, col, a, sx=420, sy=20):
    mix(img, col, noise2(rng, sx, sy) * np.exp(-(((YY / h - y) / tall) ** 2)) * a)


def sea(rng):
    """Last light on still water, one small boat."""
    img = sky((0, "#1b2140"), (0.3, "#3a3a68"), (0.5, "#80608a"), (0.62, "#d68f86"), (0.7, "#f6c493"), (1, "#141a30"))
    stars(img, rng, 90, "#f2eaff", 0.3)
    line = 0.7 * h
    glow(img, 0.5, 0.7, 520, "#ffd9a0", 0.5)
    for y, a, col in [(0.52, 0.5, "#a8718f"), (0.585, 0.6, "#e9a08c"), (0.635, 0.5, "#ffc994")]:
        n = noise2(rng, 520, 7)
        mix(img, col, np.clip(n - 0.52, 0, 1) * 3 * np.exp(-(((YY / h - y) / 0.03) ** 2)) * a)
    disc(img, 0.5, 0.672, 25, "#fff1cf", 0.98, 2)
    for base, amp, col in [(0.69, 0.05, "#a9728a"), (0.698, 0.035, "#6c5078")]:
        side = 0.25 + 0.75 * np.clip(np.abs(X - 0.5) * 3.2 - 0.35, 0, 1)
        ridge = line - (np.abs(noise1(rng, w, 5, 7)) * 1.5 + 0.02) * h * amp * side * (np.abs(X - 0.5) > 0.12)
        mix(img, col, np.clip(YY - ridge[None], 0, 1) * (YY < line))
    t = np.clip((YY - line) / (h - line), 0, 1)
    water = (YY >= line).astype(np.float32)
    col = P.c("#d99a8d") * (1 - np.clip(t * 5, 0, 1))[..., None] + P.c("#5c4f7c") * np.clip(t * 5, 0, 1)[..., None]
    col = col * (1 - np.clip(t * 1.5 - 0.1, 0, 1))[..., None] + P.c("#141a30") * np.clip(t * 1.5 - 0.1, 0, 1)[..., None]
    img += (col - img) * water[..., None]
    for sx, sy, k in [(60, 1.4, 1.0), (150, 3.2, 0.7), (300, 6, 0.5)]:
        rip = noise2(rng, sx, sy)
        mix(img, "#ffd6a6", np.clip(rip - 0.5, 0, 1) * 4.4 * k * np.exp(-(((XX / w - 0.5) / (0.013 + 0.055 * t)) ** 2)) * water * (1 - t * 0.9))
        mix(img, "#e4a79c", np.clip(rip - 0.55, 0, 1) * 1.6 * k * water * np.clip(1 - t * 1.6, 0, 1))
        mix(img, "#0f142a", np.clip(0.42 - rip, 0, 1) * 1.8 * k * water * np.clip(t * 3, 0, 1))
    x, y = 1120, 962
    ref = shape([(x - 50, y + 10), (x + 48, y + 10), (x + 22, y + 118), (x - 14, y + 118)], blur=7)
    mix(img, "#191b38", ref * 0.55 * np.clip(noise2(rng, 90, 2.4) * 1.7 - 0.2, 0, 1))
    mix(img, "#f3e3d2", shape([(x + 3, y - 116), (x + 3, y - 14), (x + 50, y - 16)] ) * 0.92)
    mix(img, "#d8b3ae", shape([(x - 2, y - 104), (x - 2, y - 15), (x - 34, y - 14)]) * 0.92)
    mix(img, "#171a33", shape([(x - 54, y - 8), (x + 58, y - 11), (x + 42, y + 11), (x - 40, y + 11)], lines=[([(x, y - 124), (x, y)], 2.2)]))
    mix(img, "#f0b98f", shape(lines=[([(x - 53, y - 8), (x + 57, y - 11)], 1.6)]) * 0.8)
    glow(img, (x - 40) / W, (y - 22) / H, 30, "#ffc477", 0.75)
    disc(img, (x - 40) / W, (y - 22) / H, 3.6, "#fff0c8")
    birds(img, [(0.41, 0.55, 9), (0.425, 0.535, 7), (0.44, 0.553, 6)], "#33284a", 0.7)
    return img


def cabin(img, x, y, k, wall, roof, lit):
    """A small house with two windows and someone home."""
    p = lambda *v: [(x + a * k, y + b * k) for a, b in v]
    mix(img, wall, shape(p((-40, 0), (-40, -34), (40, -34), (40, 0))))
    mix(img, roof, shape(p((-50, -32), (-28, -66), (30, -66), (50, -32)), rects=[(x + 12 * k, y - 82 * k, x + 21 * k, y - 60 * k)]))
    m = shape(rects=[(x - 26 * k, y - 25 * k, x - 10 * k, y - 11 * k), (x + 10 * k, y - 25 * k, x + 26 * k, y - 11 * k)])
    glow(img, x / W, (y - 17 * k) / H, 84 * k, lit, 0.5)
    mix(img, lit, gaussian_filter(m, 7) * 0.7)
    mix(img, "#ffe3ac", m)
    mix(img, wall, shape(lines=[(p((s, -25), (s, -11)), 1.6 * k) for s in (-18, 18)]))


def rain(rng):
    """A lit house across a lake, in hills going under cloud."""
    img = sky((0, "#141c22"), (0.35, "#26343a"), (0.6, "#5a6d6d"), (0.72, "#55686a"), (1, "#10171b"))
    mix(img, "#0e151a", (1 - noise2(rng, 330, 60)) ** 2 * np.clip(1 - YY / h * 2, 0, 1) * 0.55)
    mix(img, "#6e8080", noise2(rng, 380, 50) ** 2 * np.clip(1 - np.abs(YY / h - 0.42) * 4, 0, 1) * 0.35)
    line = 0.79 * h
    for base, amp, col, fog, n, lo, hi in [
        (0.6, 0.1, "#5f7373", "#6d807f", 0, 0, 0),
        (0.655, 0.08, "#4a5e5f", "#627674", 500, 12, 26),
        (0.71, 0.06, "#33474a", "#506565", 380, 26, 54),
        (0.765, 0.03, "#1f3034", "#33474a", 260, 40, 96),
    ]:
        dip = 1 - 0.55 * np.exp(-(((X - 0.5) / 0.16) ** 2))
        ridge = (base + 0.03 - amp * 0.6 * dip) * h + noise1(rng, w, 5, 7) * h * amp * 0.7
        fill(img, ridge, col, fog, 0.12)
        if n:
            mix(img, col, pines(rng, ridge, n, lo, hi))
        mist(img, rng, base + 0.03, 0.03, "#8a9b98", 0.5)
    bank = line - 10 * S + noise1(rng, w, 7, 5) * 7 * S
    fill(img, bank, "#16242a", "#16242a")
    cabin(img, 1010, 978, 1.0, "#141f24", "#0e171b", "#ffb75e")
    mix(img, "#101b20", pines(rng, bank, 18, 70, 150, 0.40, 0.475))
    mix(img, "#101b20", pines(rng, bank, 26, 60, 165, 0.545, 0.66))
    # The lake holds everything above it, upside down.
    o = int(line)
    q = h - o
    up = img[o - q : o][::-1].copy()
    fade = np.linspace(0, 1, q)[:, None, None] ** 0.7
    up = gaussian_filter(up, (9 * S / 2, 2, 0)) * (0.82 - 0.45 * fade) + P.c("#10171b") * (0.18 + 0.45 * fade)
    img[o:] = up
    rip = noise2(rng, 120, 1.6)[o:]
    mix(img[o:], "#8fa5a4", np.clip(rip - 0.55, 0, 1) * 1.1 * (1 - fade[..., 0]))
    mix(img[o:], "#0c1316", np.clip(0.44 - rip, 0, 1) * 1.2)
    mix(img, "#ffc67a", np.clip(noise2(rng, 26, 1.7) - 0.44, 0, 1) * 3.4 * np.exp(-(((XX / w - 0.505) / 0.013) ** 2)) * (YY > line) * np.exp(-(YY - line) / (h * 0.055)))
    def rings(d):
        for _ in range(130):
            t = rng.uniform(0.04, 1) ** 0.8
            x, y, r = rng.uniform(0, w), line + t * q, (3 + 17 * t) * S * rng.uniform(0.6, 1.2)
            d.ellipse([x - r, y - r * 0.24, x + r, y + r * 0.24], outline=int(70 + 90 * t), width=S)
    mix(img, "#b6c8c6", layer(rings) * 0.42)
    return img


def snow(rng):
    """Snow over soft hills, birches, and one set of tracks."""
    img = sky((0, "#dfe6ed"), (0.4, "#e9edf1"), (0.64, "#f4efec"), (1, "#f3f6f9"))
    glow(img, 0.6, 0.55, 380, "#fff7ec", 0.8)
    disc(img, 0.6, 0.55, 23, "#ffffff", 0.95, 4)
    for base, amp, col, n, lo, hi in [
        (0.63, 0.09, "#d3dde6", 0, 0, 0),
        (0.68, 0.07, "#bccad6", 420, 9, 22),
        (0.735, 0.05, "#93a7b7", 300, 22, 50),
    ]:
        ridge = base * h + noise1(rng, w, 4, 7) * h * amp
        fill(img, ridge, col, "#eaf0f4", 0.09)
        if n:
            t = pines(rng, ridge, n, lo, hi)
            mix(img, col, t)
            mix(img, "#ffffff", np.clip(t - np.roll(t, (4 * S, 3 * S), (0, 1)), 0, 1) * 0.65)
        mist(img, rng, base + 0.04, 0.03, "#f6f9fb", 0.75)
    grounds = []
    for k, (base, amp, ph, top, low) in enumerate([(0.775, 0.022, 0.6, "#f7fafc", "#dde7ef"), (0.85, 0.03, 3.4, "#fbfdfe", "#e2eaf1"), (0.95, 0.03, 5.2, "#ffffff", "#eef3f7")]):
        ridge = (base - amp * np.sin(X * (5.6 - k) + ph)) * h + noise1(rng, w, 5, 4) * h * 0.006
        fill(img, ridge, top, low, 0.09)
        mix(img, "#b9cbd9", np.clip(noise2(rng, 260, 12) - 0.5, 0, 1) * (YY > ridge[None]) * 0.5)
        grounds.append(ridge)
        if k == 0:
            cabin(img, 905, ridge[int(905 * S)] / S + 3, 0.8, "#5b6874", "#fdfefe", "#ffc27c")
            t = pines(rng, ridge, 9, 60, 120, 0.385, 0.43)
            mix(img, "#6d8496", t)
            mix(img, "#ffffff", np.clip(t - np.roll(t, (5 * S, 3 * S), (0, 1)), 0, 1) * 0.8)
    # Smoke, going straight up.
    y0 = grounds[0][int(915 * S)] / S - 62
    for i in range(26):
        t = i / 25
        glow(img, (918 + 20 * math.sin(t * 4) * t) / W, (y0 - 128 * t) / H, 4 + 15 * t, "#ffffff", 0.5 * (1 - t))
    # Birches, near, on both sides.
    for x, tall, t in [(1290, 330, 8), (1338, 270, 6), (1392, 390, 10), (640, 300, 7), (590, 380, 9)]:
        foot = grounds[1][int(x * S)] / S + 8
        seg, tips = [], []
        for f, a, l in [(0.5, -1.0, 0.24), (0.6, -2.2, 0.24), (0.72, -1.05, 0.2), (0.82, -2.0, 0.17), (0.97, -1.5, 0.16)]:
            branch(rng, x * S, (foot - tall * f) * S, a + rng.normal(0, 0.12), l * tall * S, t * 0.34 * S, seg, tips)
        mix(img, "#8b98a4", twigs(seg) * 0.9)
        trunk = shape([(x - t * 0.6, foot), (x - t * 0.3, foot - tall), (x + t * 0.2, foot - tall), (x + t * 0.6, foot)])
        mix(img, "#c5cfd8", trunk)
        mix(img, "#ffffff", trunk * np.clip((x * S - XX) / (t * S) + 0.4, 0, 1))
        marks = [([(x - t * 0.5, foot - tall * f), (x + t * rng.uniform(-0.1, 0.4), foot - tall * f + 1)], 1.6) for f in rng.uniform(0.03, 0.95, 16)]
        mix(img, "#56636f", shape(lines=marks) * trunk * 0.85)
    # Tracks up to the door.
    steps = []
    for i in range(34):
        t = i / 33
        x = 1130 - 215 * t + 70 * math.sin(t * 3.4)
        y = 1235 - 262 * t**0.72
        r = 5.4 * (1 - t) + 1.1
        steps.append((x + (r * 1.6 if i % 2 else -r * 1.6), y, r * 0.8, r * 0.5))
    mix(img, "#a9bfd0", shape(ellipses=steps) * 0.8)
    return img


def field(rng):
    """One old tree in long grass, early."""
    img = sky((0, "#f1e6d0"), (0.35, "#f8ecd2"), (0.62, "#fde3b4"), (0.74, "#f8d596"), (1, "#5a5a2c"))
    glow(img, 0.42, 0.66, 460, "#fffaf0", 0.85)
    disc(img, 0.42, 0.62, 30, "#fffdf4", 0.95, 5)
    for base, amp, col, fog, n, lo, hi in [
        (0.66, 0.06, "#e0cfa6", "#f3dfb0", 0, 0, 0),
        (0.7, 0.05, "#c4bd8d", "#e6d49c", 500, 5, 12),
        (0.745, 0.035, "#a0a36d", "#cdc387", 200, 8, 20),
    ]:
        ridge = base * h + noise1(rng, w, 4, 6) * h * amp
        fill(img, ridge, col, fog, 0.08)
        if n:
            spots = [(x, ridge[int(x * S)] / S - 1, rng.uniform(lo, hi) * 1.3, rng.uniform(lo, hi) * 0.8) for x in rng.uniform(0, W - 1, n)]
            mix(img, col, shape(ellipses=spots))
        mist(img, rng, base + 0.035, 0.025, "#fff1cc", 0.7)
    # The hill, its rows of grass bending one way.
    ridge = (0.835 - 0.055 * np.exp(-(((X - 0.565) / 0.22) ** 2))) * h + noise1(rng, w, 6, 4) * h * 0.005
    fill(img, ridge, "#b0a852", "#62662f", 0.2)
    d = np.clip(YY - ridge[None], 0, None) / h
    tone = noise2(rng, 200, 26)
    mix(img, "#e3cf78", np.clip(tone - 0.45, 0, 1) * 2 * (d > 0) * np.exp(-d * 9))
    mix(img, "#4b5128", np.clip(0.5 - tone, 0, 1) * 1.6 * (d > 0) * np.clip(d * 8, 0, 1))
    tx = 1140
    foot = ridge[tx * S] / S + 5
    mix(img, "#3f4422", shape(ellipses=[(tx + 60, foot + 12, 150, 13)], blur=6) * 0.65)
    mix(img, "#4a3c28", shape([(tx - 17, foot + 5), (tx - 8, foot - 34), (tx - 9, foot - 74), (tx + 9, foot - 74), (tx + 8, foot - 34), (tx + 20, foot + 5)]))
    # The crown is a handful of round boughs, each lit from the upper left.
    boughs = [(-62, -118, 46), (-22, -168, 54), (34, -176, 50), (78, -132, 46), (8, -118, 56), (-92, -92, 30), (104, -98, 32), (52, -92, 40), (-44, -88, 38)]
    def crown(n, r, dx, dy, col, a, small=1.0, cut=9.0):
        spots = []
        for _ in range(n):
            bx, by, br = boughs[rng.integers(0, len(boughs))]
            q, t = br * small * math.sqrt(rng.uniform(0, 1)), rng.uniform(0, 2 * math.pi)
            x, y = math.cos(t) * q, math.sin(t) * q * 0.86
            if (x + y) / br > cut:
                continue
            k = r * rng.uniform(0.5, 1.2)
            spots.append((tx + bx + x + dx, foot + by + y + dy, k, k * rng.uniform(0.6, 0.95)))
        mix(img, col, shape(ellipses=spots) * a)
    crown(2600, 6.5, 2, 3, "#4a5628", 0.97)
    crown(3000, 5, 0, 0, "#626f31", 0.95, 0.97, 0.75)
    crown(3000, 4.2, -2, -3, "#838d3d", 0.92, 0.92, 0.2)
    crown(2200, 3.2, -4, -5, "#b3b252", 0.88, 0.9, -0.25)
    crown(1500, 2.4, -5, -7, "#ddd27a", 0.85, 0.9, -0.7)
    # Grass, taller as it comes near.
    for k, (n, y0, y1, tall, col, a) in enumerate([(2600, 0.82, 0.9, 20, "#8f9145", 0.6), (2600, 0.88, 0.98, 40, "#5f6a30", 0.8), (1900, 0.96, 1.06, 82, "#3c4722", 0.95)]):
        for part, tint in [(0.72, col), (0.28, ["#e7d583", "#c9bb62", "#8d8c42"][k])]:
            blades = []
            for x, y in zip(rng.uniform(-20, W, int(n * part)), rng.uniform(y0, y1, int(n * part))):
                i = int(np.clip(x, 0, W - 1) * S)
                y = max(y * H, ridge[i] / S + 6)
                t, lean = tall * rng.uniform(0.5, 1.2), rng.uniform(0.1, 0.5)
                blades.append(([(x + lean * t * q * q, y - t * q) for q in (0, 0.35, 0.7, 1)], 1.1 + k * 0.4))
            mix(img, tint, shape(lines=blades) * a)
    def flowers(d):
        for _ in range(230):
            y = rng.uniform(0.87, 1)
            x, r = rng.uniform(0, w), (1 + 3.6 * (y - 0.85) / 0.15) * S * rng.uniform(0.6, 1.1)
            d.ellipse([x - r, y * h - r * 0.8, x + r, y * h + r * 0.8], fill=int(rng.uniform(170, 255)))
    mix(img, "#fff6de", layer(flowers) * 0.95)
    birds(img, [(0.33, 0.5, 9), (0.347, 0.487, 7), (0.362, 0.505, 6)], "#8a7850", 0.75)
    return img


PLACES = dict(sea=sea, rain=rain, snow=snow, field=field)


def main():
    for name in sys.argv[1:] or PLACES:
        rng = np.random.default_rng(sum(map(ord, name)))
        img = PLACES[name](rng)
        im = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).resize((W, H), Image.LANCZOS)
        grain = rng.standard_normal((H, W, 1)) * 2.2
        im = Image.fromarray(np.clip(np.asarray(im, np.float32) + grain, 0, 255).astype(np.uint8))
        im.save(OUT / f"{name}.webp", quality=80, method=6)
        im.crop((550, 0, 1450, H)).resize((720, 1000), Image.LANCZOS).save(OUT / f"{name}-s.webp", quality=78, method=6)
        print(name, flush=True)


if __name__ == "__main__":
    main()
