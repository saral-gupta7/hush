"""Paint the theme banners. One scene per theme, 1800x600.

    uv run --with numpy --with scipy --with pillow Scripts/art/paint.py [theme ...]

Writes assets/art/<theme>.jpg. The two Fuji banners are illustrations kept in web/.
"""

import math
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy.ndimage import gaussian_filter, gaussian_filter1d

W, H, S = 1800, 600, 2
w, h = W * S, H * S
OUT = pathlib.Path(__file__).resolve().parents[2] / "assets/art"
YY, XX = np.mgrid[0:h, 0:w].astype(np.float32)


def c(v):
    v = v.lstrip("#")
    return np.array([int(v[i : i + 2], 16) for i in (0, 2, 4)], np.float32)


def sky(*stops):
    """Vertical gradient from (position, colour) stops."""
    y = np.linspace(0, 1, h)
    at = [s[0] for s in stops]
    cols = np.stack([c(s[1]) for s in stops])
    line = np.stack([np.interp(y, at, cols[:, i]) for i in range(3)], 1)
    return np.repeat(line[:, None], w, 1).astype(np.float32)


def mix(img, col, a):
    col = c(col) if isinstance(col, str) else col
    a = np.asarray(a, np.float32)
    if a.ndim == 2:
        a = a[..., None]
    img += (col - img) * a


def noise1(rng, n, base, octaves=6, fall=0.5):
    out = np.zeros(n)
    x = np.linspace(0, 1, n)
    amp = 1.0
    for o in range(octaves):
        k = int(base * 2**o) + 2
        pts = rng.uniform(-1, 1, k + 1)
        t = x * k
        i = np.minimum(t.astype(int), k - 1)
        f = t - i
        f = f * f * (3 - 2 * f)
        out += amp * (pts[i] * (1 - f) + pts[i + 1] * f)
        amp *= fall
    return out / 1.6


def noise2(rng, sx, sy):
    n = gaussian_filter(rng.standard_normal((h // 4, w // 4)), (sy / 4, sx / 4))
    n = (n - n.min()) / (n.max() - n.min())
    im = Image.fromarray((n * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC)
    return np.asarray(im, np.float32) / 255


def fill(img, ridge, top, bottom, depth=0.4):
    """Paint below a ridge line, fading from `top` into `bottom` (mist)."""
    d = YY - ridge[None, :]
    mask = np.clip(d / 2 + 0.5, 0, 1)
    t = np.clip(d / (h * depth), 0, 1)[..., None]
    col = c(top) * (1 - t) + c(bottom) * t
    img += (col - img) * mask[..., None]


def disc(img, x, y, r, col, a=1.0, soft=1.5):
    d = np.hypot(XX - x * w, YY - y * h) - r * S
    mix(img, col, np.clip(0.5 - d / (soft * S), 0, 1) * a)


def glow(img, x, y, r, col, a):
    d = np.hypot(XX - x * w, (YY - y * h)) / (r * S)
    mix(img, col, np.exp(-(d**2)) * a)


def stars(img, rng, n, col, below=0.55):
    for _ in range(n):
        x, y = rng.uniform(0, w), rng.uniform(0, h * below)
        r = rng.choice([0.7, 0.9, 1.4], p=[0.6, 0.3, 0.1]) * S
        a = rng.uniform(0.25, 0.9)
        x0, x1, y0, y1 = [int(v) for v in (x - 6, x + 7, y - 6, y + 7)]
        if x0 < 0 or y0 < 0 or x1 > w or y1 > h:
            continue
        d = np.hypot(XX[y0:y1, x0:x1] - x, YY[y0:y1, x0:x1] - y)
        img[y0:y1, x0:x1] += (c(col) - img[y0:y1, x0:x1]) * (
            np.clip(r - d + 0.5, 0, 1) * a
        )[..., None]


def layer(draw_fn, blur=0):
    m = Image.new("L", (w, h), 0)
    draw_fn(ImageDraw.Draw(m))
    if blur:
        m = m.filter(ImageFilter.GaussianBlur(blur * S))
    return np.asarray(m, np.float32) / 255


def pines(rng, ridge, n, lo, hi, x0=0.0, x1=1.0):
    """Mask of conifers standing along a ridge."""

    def paint(d):
        for x in np.sort(rng.uniform(x0 * w, x1 * w, n)):
            i = int(np.clip(x, 0, w - 1))
            tall = rng.uniform(lo, hi) * S
            y = ridge[i] + 6 * S
            wide = tall * rng.uniform(0.15, 0.21)
            d.line([(x, y), (x, y - tall)], fill=255, width=S)
            tiers = max(6, int(tall / (6 * S)))
            for k in range(tiers):
                t = k / tiers
                yy = y - tall * (1 - t) + 1
                half = wide * (0.08 + t) * rng.uniform(0.75, 1.1)
                drop = tall / tiers * 1.7
                d.polygon([(x, yy - drop * 0.4), (x - half, yy + drop), (x + half, yy + drop)], fill=255)

    return layer(paint)


def birds(img, spots, col, a=0.8):
    def paint(d):
        for x, y, r in spots:
            x, y, r = x * w, y * h, r * S
            for side in (-1, 1):
                pts = [(x + side * r * t, y - math.sin(t * math.pi * 0.8) * r * 0.42) for t in np.linspace(0, 1, 9)]
                d.line(pts, fill=255, width=int(1.4 * S))

    mix(img, col, layer(paint) * a)


def branch(rng, x, y, ang, length, width, out, tips, depth=0):
    """Grow a crooked branch, collecting segments and twig tips."""
    steps = max(4, int(length / (11 * S)))
    for i in range(steps):
        ang += rng.normal(0, 0.13)
        nx, ny = x + math.cos(ang) * length / steps, y + math.sin(ang) * length / steps
        out.append((x, y, nx, ny, max(1, width * (1 - 0.72 * i / steps))))
        x, y = nx, ny
        if depth < 3 and i > 0 and rng.random() < 0.34:
            side = rng.choice([-1, 1])
            branch(rng, x, y, ang + side * rng.uniform(0.45, 0.95), length * rng.uniform(0.28, 0.5), width * 0.5, out, tips, depth + 1)
        if depth > 0 or i > steps * 0.5:
            tips.append((x, y))


def twigs(segments):
    def paint(d):
        for x, y, nx, ny, t in segments:
            d.line([(x, y), (nx, ny)], fill=255, width=int(max(1, t)))
            d.ellipse([nx - t / 2, ny - t / 2, nx + t / 2, ny + t / 2], fill=255)

    return layer(paint)


# Scenes


def sumi(rng):
    """Ink-wash peaks rising out of mist, one vermilion sun."""
    img = sky((0, "#201f1d"), (0.45, "#383530"), (0.8, "#24221f"), (1, "#141414"))
    disc(img, 0.755, 0.27, 40, "#b5533c", 0.92)
    for k, (base, amp, col, n) in enumerate(
        [(0.52, 0.10, "#4a4640", 5), (0.60, 0.20, "#3a3732", 7), (0.70, 0.24, "#292724", 6), (0.86, 0.2, "#1a1918", 7)]
    ):
        ridge = np.full(w, base * h) + noise1(rng, w, 6, 7) * h * 0.03
        for _ in range(n):
            x, wide, tall = rng.uniform(0, w), rng.uniform(60, 150) * S, rng.uniform(0.35, 1) * amp * h * 1.5
            ridge -= tall * np.exp(-(np.abs((np.arange(w) - x) / wide) ** 2.6))
        ridge += gaussian_filter1d(rng.standard_normal(w), 5) * 7
        fill(img, ridge, col, "#46423c" if k < 3 else "#141414", 0.26)
        # Dry-brush streaks down the rock.
        streak = np.clip(noise2(rng, 5, 70) - 0.5, 0, 1) * 2
        near = np.exp(-np.clip(YY - ridge[None], 0, None) / (h * 0.08)) * (YY > ridge[None])
        mix(img, "#0f0f0f", streak * near * 0.4)
        mix(img, "#59544c", noise2(rng, 260, 26) * np.exp(-(((YY / h - base - 0.1) / 0.07) ** 2)) * 0.5)
    birds(img, [(0.6, 0.2, 9), (0.622, 0.17, 7), (0.64, 0.215, 6)], "#d8d0c2", 0.6)
    return img


def yoru(rng):
    """A crescent over still water."""
    img = sky((0, "#0d1020"), (0.4, "#232b4e"), (0.56, "#4a5688"), (0.561, "#2c3560"), (1, "#0f1220"))
    stars(img, rng, 260, "#dfe4ff", 0.46)
    glow(img, 0.7, 0.24, 210, "#8f9fdd", 0.35)
    moon = np.clip(0.5 - (np.hypot(XX - 0.7 * w, YY - 0.24 * h) - 44 * S) / 3, 0, 1)
    cut = np.clip(0.5 - (np.hypot(XX - 0.688 * w, YY - 0.215 * h) - 41 * S) / 3, 0, 1)
    mix(img, "#f3ead2", moon * (1 - cut))
    for base, amp, col in [(0.52, 0.09, "#3a4473"), (0.55, 0.05, "#262e55")]:
        ridge = base * h + noise1(rng, w, 5, 7) * h * amp
        m = np.clip(YY - ridge[None], 0, 1) * (YY < 0.561 * h)
        mix(img, col, m)
        ry = 2 * 0.561 * h - YY
        mix(img, col, np.clip(ry - ridge[None], 0, 1) * (YY >= 0.561 * h) * 0.45)
    ripple = noise2(rng, 90, 1.6)
    t = np.clip((YY / h - 0.561) / 0.44, 0, 1)
    path = np.exp(-(((XX / w - 0.7) / (0.015 + 0.09 * t)) ** 2)) * (YY > 0.561 * h)
    mix(img, "#f0dfb8", np.clip(ripple - 0.5, 0, 1) * 4.2 * path * (1 - t * 0.7))
    mix(img, "#7d8cc9", np.clip(ripple - 0.56, 0, 1) * 1.2 * (YY > 0.561 * h) * (1 - t))
    # A small boat with its lantern.
    x, y = 0.45 * w, 0.655 * h
    boat = layer(lambda d: (d.chord([x - 38 * S, y - 13 * S, x + 38 * S, y + 11 * S], 8, 172, fill=255), d.line([(x + 6 * S, y + 2 * S), (x + 6 * S, y - 24 * S)], fill=255, width=S)))
    mix(img, "#0a0d18", boat)
    glow(img, 0.4534, 0.612, 26, "#ffbf70", 0.6)
    disc(img, 0.4534, 0.612, 3.4, "#ffdca3")
    return img


def aizome(rng):
    """Indigo swells drawn in resist-dyed lines."""
    img = sky((0, "#122431"), (0.4, "#28526e"), (1, "#0e161d"))
    disc(img, 0.72, 0.27, 50, "#e6d5b4", 0.92)
    x = np.arange(w) / w
    cols = ["#386b8b", "#2b5a7b", "#1f4865", "#173950", "#11293a", "#0f1f2c"]
    for k, col in enumerate(cols):
        base = 0.36 + k * 0.1
        f = 3.2 - k * 0.22
        ph = rng.uniform(0, 6.3)
        wave = np.sin(x * f * 2 * math.pi + ph + 0.55 * np.sin(x * f * 2 * math.pi + ph))
        ridge = (base - 0.055 * wave - 0.02 * np.sin(x * 9 + k)) * h
        fill(img, ridge, col, cols[min(k + 1, 5)], 0.3)
        d = (YY - ridge[None]) / S
        gap = 7 + k * 0.8
        n = np.floor(d / gap)
        line = np.exp(-(((d - n * gap) - 1.2) ** 2) / 0.9) * (d > -1) * (n < 9)
        mix(img, "#cfe3ec", line * np.clip(1 - n / 9, 0, 1) * 0.62)
    return img


def matcha(rng):
    """Tea terraces following the hillsides."""
    img = sky((0, "#2c3a2b"), (0.35, "#7f9670"), (0.6, "#4c6044"), (1, "#141814"))
    glow(img, 0.68, 0.28, 260, "#e9e7bd", 0.55)
    disc(img, 0.68, 0.28, 36, "#f4efcf", 0.9)
    for base, amp, col in [(0.4, 0.09, "#6d8563"), (0.47, 0.08, "#546c4c")]:
        fill(img, base * h + noise1(rng, w, 4, 6) * h * amp, col, "#7c946e", 0.2)
    x = np.arange(w) / w
    for k, (base, amp, top, dark) in enumerate(
        [(0.55, 0.12, "#5f7f47", "#36502f"), (0.68, 0.14, "#4b6c3a", "#28402a"), (0.86, 0.13, "#2f4a2b", "#18241a")]
    ):
        ph = [0.4, 3.0, 5.4][k]
        ridge = (base - amp * np.sin(x * (5.2 - k * 0.9) + ph)) * h
        fill(img, ridge, top, dark, 0.32)
        d = (YY - ridge[None]) / S
        # Rows widen toward the viewer and bend with the slope.
        v = np.sqrt(np.clip(d, 0, None)) * (2.1 - k * 0.3) + 0.6 * np.sin(XX / w * 11 + k)
        row = 0.5 + 0.5 * np.sin(v * 3.1)
        bush = noise2(rng, 7, 4)
        mix(img, dark, np.clip(1 - row * 2.6, 0, 1) * (d > 4) * 0.85)
        mix(img, "#b7cf82", np.clip(row - 0.62, 0, 1) * 1.7 * (d > 3) * (0.35 + bush * 0.6) * np.exp(-d / 130))
    mix(img, "#d6dfbd", noise2(rng, 380, 24) * np.exp(-(((YY / h - 0.5) / 0.06) ** 2)) * 0.5)
    return img


def leaf(d, x, y, r, a, val=255):
    """A five-lobed maple leaf."""
    pts = []
    for k, reach in zip(range(-2, 3), [0.62, 0.9, 1.0, 0.9, 0.62]):
        t = a + k * 0.72
        pts += [(x + math.cos(t - 0.36) * r * 0.36, y + math.sin(t - 0.36) * r * 0.36), (x + math.cos(t) * r * reach, y + math.sin(t) * r * reach)]
    t = a + 2 * 0.72 + 0.36
    pts += [(x + math.cos(t) * r * 0.36, y + math.sin(t) * r * 0.36), (x - math.cos(a) * r * 0.2, y - math.sin(a) * r * 0.2)]
    d.polygon(pts, fill=val)


def momiji(rng):
    """Maple boughs over an autumn valley."""
    img = sky((0, "#4a2620"), (0.32, "#b4634a"), (0.55, "#e0a06a"), (0.75, "#5c3329"), (1, "#181312"))
    glow(img, 0.42, 0.45, 260, "#ffd9a0", 0.6)
    for k, (base, amp, col, mist) in enumerate(
        [(0.5, 0.09, "#a85f49", "#d99a6c"), (0.58, 0.09, "#7d4336", "#b06c4f"), (0.69, 0.09, "#4d2a24", "#7a4336"), (0.83, 0.08, "#281a17", "#181312")]
    ):
        ridge = base * h + noise1(rng, w, 4 + k, 7) * h * amp
        fill(img, ridge, col, mist, 0.2)
        if k > 1:
            mix(img, col, pines(rng, ridge, 150, 16 + k * 6, 34 + k * 12))
    seg, tips = [], []
    for x, y, a, l in [(1.02, 0.02, 2.95, 0.36), (1.02, 0.34, 3.25, 0.22)]:
        branch(rng, x * w, y * h, a, l * w, 9 * S, seg, tips)
    mix(img, "#1f1210", twigs(seg))
    for col, share, size in [("#8d2f22", 0.26, 14), ("#c94a2b", 0.24, 13), ("#e9763a", 0.13, 12), ("#f6ab54", 0.04, 11)]:
        spots = [t for t in tips if rng.random() < share]

        def paint(d):
            for x, y in spots:
                leaf(d, x + rng.normal(0, 11 * S), y + rng.normal(0, 9 * S), size * S * rng.uniform(0.7, 1.15), rng.uniform(0.6, 2.6))

        mix(img, col, layer(paint) * 0.95)
    drift = [(rng.uniform(0.25, 0.8), rng.uniform(0.15, 0.7)) for _ in range(13)]
    mix(img, "#e2683a", layer(lambda d: [leaf(d, x * w, y * h, rng.uniform(5, 9) * S, rng.uniform(0, 6)) for x, y in drift]) * 0.9)
    return img


def yozakura(rng):
    """Night cherry blossom across a full moon."""
    img = sky((0, "#1a1426"), (0.45, "#43305a"), (0.75, "#2b2038"), (1, "#161319"))
    stars(img, rng, 90, "#f3dff0", 0.5)
    glow(img, 0.72, 0.36, 270, "#d9a7cf", 0.45)
    disc(img, 0.72, 0.36, 98, "#f6e6e4")
    mix(img, "#dcbccb", np.clip(noise2(rng, 34, 28) - 0.48, 0, 1) * 2 * (np.hypot(XX - 0.72 * w, YY - 0.36 * h) < 97 * S) * 0.5)
    for base, amp, col in [(0.68, 0.07, "#352844"), (0.8, 0.06, "#231a2d")]:
        fill(img, base * h + noise1(rng, w, 5, 6) * h * amp, col, "#1a1520", 0.25)
    seg, tips = [], []
    for x, y, a, l, t in [(1.02, 0.58, 3.45, 0.42, 14), (1.02, 0.16, 2.95, 0.28, 10)]:
        branch(rng, x * w, y * h, a, l * w, t * S, seg, tips)
    mix(img, "#150f1a", twigs(seg))
    for col, share, spread, size in [("#8c5479", 0.13, 14, 8.5), ("#cd86ac", 0.13, 13, 7.5), ("#f0b7cf", 0.1, 12, 6.5), ("#ffe6ee", 0.05, 11, 5)]:
        spots = [t for t in tips for _ in range(4) if rng.random() < share]

        def paint(d):
            for x, y in spots:
                x, y = x + rng.normal(0, spread * S), y + rng.normal(0, spread * 0.75 * S)
                r, a = size * S * rng.uniform(0.6, 1.1), rng.uniform(0, 6.3)
                for k in range(5):
                    px, py = x + math.cos(a + k * 1.257) * r * 0.5, y + math.sin(a + k * 1.257) * r * 0.5
                    d.ellipse([px - r * 0.42, py - r * 0.42, px + r * 0.42, py + r * 0.42], fill=255)

        mix(img, col, layer(paint) * 0.9)

    def petals(d):
        for _ in range(70):
            x, y, r = rng.uniform(0.1, 1) * w, rng.uniform(0.1, 0.95) * h, rng.uniform(1.6, 3.6) * S
            d.ellipse([x - r, y - r * 0.55, x + r, y + r * 0.55], fill=int(rng.uniform(90, 230)))

    mix(img, "#f3bfd4", layer(petals))
    return img


def kintsugi(rng):
    """Glazed black ceramic, mended with gold."""
    img = sky((0, "#2a2c32"), (0.5, "#1e1f24"), (1, "#121315"))
    mix(img, "#454a53", noise2(rng, 210, 120) ** 2 * 0.6)
    # Shards spread out from one point of impact.
    pts = []
    for r, n in [(0.05, 4), (0.15, 7), (0.33, 9), (0.62, 11), (1.0, 12)]:
        for a in np.linspace(0, 2 * math.pi, n + 1)[:-1] + rng.uniform(0, 6):
            a += rng.normal(0, 0.22)
            q = r * rng.uniform(0.8, 1.2) * h * 1.35
            pts.append((0.7 * w + math.cos(a) * q * 1.25, 0.36 * h + math.sin(a) * q))
    wx = XX + (noise2(rng, 60, 60) - 0.5) * 210 + (noise2(rng, 9, 9) - 0.5) * 26
    wy = YY + (noise2(rng, 60, 60) - 0.5) * 210 + (noise2(rng, 9, 9) - 0.5) * 26
    d1 = np.full((h, w), 1e12, np.float32)
    d2 = d1.copy()
    who = np.zeros((h, w), np.int32)
    for k, (x, y) in enumerate(pts):
        d = np.hypot(wx - x, wy - y)
        first = d < d1
        d2 = np.where(first, d1, np.minimum(d2, d))
        d1 = np.where(first, d, d1)
        who = np.where(first, k, who)
    edge = (d2 - d1) / S
    # Each shard sits at a slightly different angle to the light.
    tone = rng.uniform(-1, 1, len(pts))[who]
    mix(img, "#6b717c", gaussian_filter(np.clip(tone, 0, 1), 2) * 0.16)
    mix(img, "#000000", gaussian_filter(np.clip(-tone, 0, 1), 2) * 0.3)
    fade = np.clip(1.25 - np.hypot((XX - 0.7 * w) / (0.62 * w), (YY - 0.36 * h) / (1.1 * h)), 0.12, 1)
    thick = (1.6 + 4.2 * noise2(rng, 50, 50)) * fade
    vein = np.clip(thick - edge + 0.5, 0, 1)
    mix(img, "#000000", np.clip(thick + 5 - edge, 0, 5) / 5 * 0.4)
    mix(img, "#d8a748", gaussian_filter(vein, 26) * 0.4 * fade)
    mix(img, "#b58431", vein * np.clip(fade * 1.5, 0, 1))
    mix(img, "#f7df9c", np.clip(vein - np.roll(vein, (3, 3), (0, 1)) * 0.75, 0, 1) * vein * (0.2 + 0.8 * noise2(rng, 45, 45)) * fade)
    return img


def tokyo(rng):
    """The city from a high window."""
    img = sky((0, "#16172a"), (0.38, "#39376b"), (0.58, "#8a5a9b"), (0.7, "#4b3a70"), (1, "#1a1b26"))
    stars(img, rng, 60, "#dce4ff", 0.3)
    glow(img, 0.66, 0.6, 420, "#f08bb0", 0.35)
    ridge = 0.55 * h + noise1(rng, w, 4, 6) * h * 0.05
    fill(img, ridge, "#5b4685", "#6d5191", 0.2)
    for k, (base, col, lo, hi, lit, amt) in enumerate(
        [(0.66, "#3f3767", 22, 60, "#c7a3e8", 0.16), (0.76, "#292a4c", 28, 74, "#ffcf8f", 0.2), (0.9, "#181a2d", 40, 96, "#ffd79a", 0.2)]
    ):
        boxes, wins = [], []
        x = -20 * S
        while x < w:
            bw = rng.uniform(lo, hi) * S
            tall = rng.uniform(0.02, 0.2 if k else 0.14) * h * (1.5 if rng.random() < 0.13 else 1)
            y = base * h - tall
            boxes.append((x, y, x + bw, h))
            if rng.random() < 0.25:
                boxes.append((x + bw * 0.46, y - 13 * S, x + bw * 0.52, y))
            step = (5.2 + k * 1.3) * S
            for gy in np.arange(y + 6 * S, base * h + 40 * S, step * 1.15):
                for gx in np.arange(x + 5 * S, x + bw - 6 * S, step):
                    if rng.random() < amt:
                        wins.append((gx, gy, gx + step * 0.46, gy + step * 0.52, int(rng.uniform(90, 255))))
            x += bw + rng.uniform(0, 5) * S
        if k == 1:
            # The tower stands behind the middle rows.
            tx, foot, top = 0.7 * w, 0.78 * h, 0.13 * h

            def tower(d):
                n = 26
                prof = [((foot - top) * i / n, 50 * S * (i / n) ** 2.1 + 1.6 * S) for i in range(n + 1)]
                for i in range(n):
                    (y0, a0), (y1, a1) = prof[i], prof[i + 1]
                    for s in (-1, 1):
                        d.line([(tx + s * a0, top + y0), (tx + s * a1, top + y1)], fill=255, width=int(2.4 * S))
                        d.line([(tx - s * a0, top + y0), (tx + s * a1, top + y1)], fill=190, width=S)
                    d.line([(tx - a1, top + y1), (tx + a1, top + y1)], fill=200, width=S)
                d.line([(tx, top - 34 * S), (tx, top)], fill=255, width=2 * S)
                for t, r in [(0.34, 13), (0.62, 25)]:
                    y = top + (foot - top) * t
                    d.rectangle([tx - r * S, y - 5 * S, tx + r * S, y + 5 * S], fill=255)

            m = layer(tower)
            mix(img, "#ff8f6b", gaussian_filter(m, 22) * 0.75)
            mix(img, "#ffb48a", m)
        mix(img, col, layer(lambda d: [d.rectangle(b, fill=255) for b in boxes]))
        m = layer(lambda d: [d.rectangle(b[:4], fill=b[4]) for b in wins])
        mix(img, lit, gaussian_filter(m, 7) * 0.4)
        mix(img, lit, m * 0.85)
        mix(img, "#8d65a8", np.exp(-(((YY / h - base - 0.04) / 0.05) ** 2)) * (0.3 if k < 2 else 0.0))
    return img


def vague(rng):
    """Fog over dunes, almost nothing."""
    img = sky((0, "#26272b"), (0.42, "#5a5c66"), (0.7, "#37383d"), (1, "#141415"))
    glow(img, 0.7, 0.32, 300, "#c9b3a4", 0.4)
    disc(img, 0.7, 0.32, 46, "#e6d3c4", 0.75, 9)
    x = np.arange(w) / w
    for k, (base, col, mist) in enumerate([(0.5, "#62646d", "#6d6f78"), (0.58, "#4d4f57", "#5d5f68"), (0.68, "#393a40", "#46474e"), (0.8, "#232427", "#1b1b1d")]):
        ph = [1.0, 3.7, 0.2, 4.4][k]
        ridge = (base - 0.05 * np.sin(x * (6.4 - k) + ph) - 0.025 * np.sin(x * (13 - 2 * k) + ph * 2)) * h
        fill(img, ridge, col, mist, 0.16)
        d = (YY - ridge[None]) / S
        mix(img, "#e8b589", np.exp(-np.clip(d, 0, None) / 5) * (d > 0) * 0.22 * np.exp(-(((XX / w - 0.7) / 0.28) ** 2)))
        rip = np.sin(d * 0.9 + 5 * np.sin(XX / w * 9 + k))
        mix(img, "#000000", np.clip(rip, 0, 1) * (d > 5) * np.exp(-np.clip(d, 0, None) / 60) * 0.1)
    mix(img, "#8b8d96", noise2(rng, 420, 34) * np.exp(-(((YY / h - 0.55) / 0.1) ** 2)) * 0.42)
    return img


def rose_pine(rng):
    """Pine woods under a rose dusk."""
    img = sky((0, "#26213c"), (0.3, "#6b4c74"), (0.5, "#d99a9e"), (0.64, "#8a617b"), (1, "#191724"))
    stars(img, rng, 50, "#f2f0ff", 0.2)
    glow(img, 0.3, 0.5, 330, "#ffd2bd", 0.5)
    for k, (base, amp, col, mist, n, lo, hi) in enumerate(
        [
            (0.47, 0.1, "#a9758b", "#cf979d", 0, 0, 0),
            (0.55, 0.07, "#77577a", "#a27489", 330, 12, 26),
            (0.64, 0.06, "#4a3c5c", "#7a5a78", 260, 26, 58),
            (0.77, 0.05, "#2a2540", "#3f3453", 170, 52, 116),
            (0.96, 0.05, "#1a1828", "#191724", 80, 100, 215),
        ]
    ):
        ridge = base * h + noise1(rng, w, 4 + k, 6) * h * amp
        fill(img, ridge, col, mist, 0.14)
        if n:
            mix(img, col, pines(rng, ridge, n, lo, hi))
        mix(img, mist, noise2(rng, 300, 14) * np.exp(-(((YY / h - base - 0.09) / 0.04) ** 2)) * 0.45)
    return img


def gruvbox(rng):
    """A low sun cut into bands, warm hills."""
    img = sky((0, "#3a2a24"), (0.35, "#8f4022"), (0.58, "#e08a2c"), (0.8, "#5a2c1d"), (1, "#282828"))
    glow(img, 0.7, 0.42, 380, "#fabd2f", 0.4)
    r = 128 * S
    d = np.hypot(XX - 0.7 * w, YY - 0.42 * h) - r
    v = (YY - (0.42 * h - r)) / (2 * r)
    band = np.where(v > 0.36, ((v * 12) % 1) > (v - 0.36) * 1.1, True)
    col = c("#fbe08a") * (1 - np.clip(v, 0, 1)[..., None]) + c("#f2642c") * np.clip(v, 0, 1)[..., None]
    img += (col - img) * (np.clip(0.5 - d / 3, 0, 1) * band)[..., None]
    for k, (base, amp, col) in enumerate([(0.56, 0.08, "#a34a24"), (0.65, 0.08, "#74331f"), (0.75, 0.07, "#4d291f"), (0.87, 0.06, "#302624")]):
        ridge = base * h + noise1(rng, w, 3 + k, 3, 0.4) * h * amp
        fill(img, ridge, col, col, 0.3)
        mix(img, "#fe8019", np.exp(-np.abs(YY - ridge[None]) / (1.3 * S)) * (0.5 - k * 0.1))
    birds(img, [(0.5, 0.25, 9), (0.518, 0.22, 7), (0.54, 0.26, 6)], "#2b1c18", 0.8)
    return img


def washi(rng):
    """Torn paper hills and a stamped sun."""
    img = sky((0, "#e9dfcb"), (0.6, "#f3ebdc"), (1, "#f3eee4"))
    disc(img, 0.715, 0.32, 70, "#bb4a35", 0.94)
    for k, (base, amp, col) in enumerate([(0.46, 0.13, "#b9c3c3"), (0.56, 0.12, "#8ea3ab"), (0.67, 0.11, "#5f7f93"), (0.79, 0.09, "#d9cbb1"), (0.9, 0.06, "#f3eee4")]):
        ridge = base * h + noise1(rng, w, 3 + k, 4, 0.42) * h * amp
        tear = gaussian_filter1d(rng.standard_normal(w), 3) * 5 + gaussian_filter1d(rng.standard_normal(w), 18) * 22
        d = YY - ridge[None]
        mix(img, "#4a3c2c", np.clip(1 - np.abs(d + 5 * S) / (11 * S), 0, 1) * 0.24)
        fill(img, ridge, "#fbf7ee", "#fbf7ee")
        fill(img, ridge + 5 * S + tear, col, col)
    fibre = layer(
        lambda d: [
            d.arc([x, y, x + r * 2, y + r], a, a + rng.uniform(20, 90), fill=int(rng.uniform(40, 150)), width=S // 2 + 1)
            for x, y, r, a in zip(rng.uniform(0, w, 620), rng.uniform(0, h, 620), rng.uniform(20, 150, 620), rng.uniform(0, 360, 620))
        ]
    )
    mix(img, "#ffffff", fibre * 0.45)
    mix(img, "#7b6a51", np.roll(fibre, 900, 1) * 0.16)
    return img


def rose_dawn(rng):
    """Pine islands on a pale lake at first light."""
    img = sky((0, "#d9b6bb"), (0.32, "#f3cdbd"), (0.56, "#fde8d4"), (0.561, "#f2d3c5"), (1, "#faf4ed"))
    glow(img, 0.66, 0.44, 280, "#fff6df", 0.75)
    disc(img, 0.66, 0.4, 42, "#e58f7e", 0.9)
    line = 0.561 * h
    for base, amp, col, n, lo, hi, span in [
        (0.5, 0.08, "#dcb3b6", 0, 0, 0, None),
        (0.55, 0.05, "#b98f9f", 220, 10, 26, None),
        (0.566, 0, "#5c5878", 46, 34, 92, (0.76, 0.97)),
        (0.566, 0, "#6f6787", 16, 26, 60, (0.4, 0.47)),
        (0.566, 0, "#6f6787", 30, 24, 66, (0.03, 0.17)),
    ]:
        x = np.arange(w) / w
        if span:
            a, b = span
            t = np.clip((x - a) / (b - a), 0, 1)
            ridge = line - np.sin(t * math.pi) ** 0.7 * 15 * S + 2
        else:
            ridge = base * h + noise1(rng, w, 5, 6) * h * amp
        m = np.clip(YY - ridge[None], 0, 1)
        if n:
            m = np.maximum(m, pines(rng, ridge, n, lo, hi, *(span or (0, 1))))
        m = m * (YY < line)
        mix(img, col, m)
        # Mirror it in the water, broken by ripples.
        off = int(line)
        ref = np.zeros_like(m)
        k = min(h - off, off)
        ref[off : off + k] = m[off - k : off][::-1]
        mix(img, col, gaussian_filter(ref, (5, 1)) * np.clip(1 - (YY - line) / (h * 0.22), 0, 1) * 0.42)
    mix(img, "#fffaf3", np.clip(noise2(rng, 170, 1.8) - 0.52, 0, 1) * 3 * (YY > line) * 0.8)
    mix(img, "#fff3e6", np.exp(-((YY - line) / (7 * S)) ** 2) * 0.55)
    return img


def garden(rng):
    """Raked sand around three stones."""
    img = np.zeros((h, w, 3), np.float32) + c("#efe0ae")
    stones = [(0.69, 0.34, 78, 50), (0.755, 0.45, 40, 27), (0.36, 0.2, 46, 30)]
    field = YY / S + 9 * np.sin(XX / w * 7)
    near = np.full((h, w), 1e9, np.float32)
    for x, y, a, b in stones:
        d = (np.hypot((XX - x * w) / (a * S), (YY - y * h) / (b * S)) - 1) * (a + b) / 2
        near = np.minimum(near, d)
    ring = np.clip((74 - near) / 7, 0, 1)
    line = lambda v: 0.5 + 0.5 * np.sin(v / 9 * 2 * math.pi)
    rake = line(field) * (1 - ring) + line(near) * ring
    mix(img, "#c79f55", np.clip(0.55 - rake, 0, 1) * 1.05)
    mix(img, "#fff8dc", np.clip(rake - 0.62, 0, 1) * 1.6)
    for x, y, a, b in stones:
        q = np.hypot((XX - x * w - 16 * S) / (a * S * 1.1), (YY - y * h - 14 * S) / (b * S * 1.1))
        mix(img, "#6d5130", np.clip(1.25 - q, 0, 1) * 1.4 * (q > 0) * 0.6)
    for x, y, a, b in stones:
        ang = np.arctan2(YY - y * h, XX - x * w)
        q = np.hypot((XX - x * w) / (a * S), (YY - y * h) / (b * S)) + 0.035 * np.sin(ang * 3 + x * 9) + 0.02 * np.sin(ang * 7)
        lightness = np.clip(0.55 - ((XX - x * w) / (a * S) + (YY - y * h) / (b * S) * 1.2) * 0.38, 0, 1)
        lightness = np.clip(lightness + (noise2(rng, 7, 6) - 0.5) * 0.4, 0, 1)[..., None]
        col = c("#40372f") * (1 - lightness) + c("#a59b84") * lightness
        img += (col - img) * np.clip((1 - q) * b * 0.9, 0, 1)[..., None]
        mix(img, "#8b9440", np.clip(noise2(rng, 16, 12) - 0.56, 0, 1) * 4 * (q < 0.96) * 0.75)
    mix(img, "#e8a94a", np.exp(-(((XX / w - 1) / 0.5) ** 2)) * 0.2)
    return img


SCENES = {
    "sumi": sumi,
    "yoru": yoru,
    "aizome": aizome,
    "matcha": matcha,
    "momiji": momiji,
    "yozakura": yozakura,
    "kintsugi": kintsugi,
    "tokyo-night": tokyo,
    "vague": vague,
    "rose-pine": rose_pine,
    "gruvbox-dark": gruvbox,
    "washi": washi,
    "rose-pine-dawn": rose_dawn,
    "gruvbox-light": garden,
}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[1:] or SCENES:
        rng = np.random.default_rng(sum(map(ord, name)))
        img = SCENES[name](rng)
        im = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).resize((W, H), Image.LANCZOS)
        # Fine print grain, matching the Fuji illustrations.
        grain = rng.standard_normal((H, W, 1)) * 3.2
        im = Image.fromarray(np.clip(np.asarray(im, np.float32) + grain, 0, 255).astype(np.uint8))
        im.save(OUT / f"{name}.jpg", quality=88, subsampling=0, optimize=True)
        print(name)


if __name__ == "__main__":
    main()
