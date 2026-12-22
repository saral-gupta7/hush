"""More banners of themes that take after stories, painted like those in fiction.py.

    uv run --with numpy --with scipy --with pillow Scripts/art/stories.py [theme ...]

Places, weather and light only: no characters, logos or stills. The left side stays plain, for words.
"""

from fiction import *  # noqa: F403
from fiction import P, main

K = W / H


def polar(x, y, squash=1.0):
    """Distance from a point in widths, and the angle around it."""
    dx, dy = XX / w - x, (YY / h - y) / K / squash
    return np.hypot(dx, dy), np.arctan2(dy, dx)


def band(v, at, wide):
    return np.exp(-(((v - at) / wide) ** 2))


def line(pts, t=1.0):
    return shape(lines=[(pts, t)])


def gargantua(rng):
    """A black hole and the light it bends, over an ocean an inch deep."""
    img = sky((0, "#05060a"), (0.7, "#0b0e16"), (1, "#0d1118"))
    mix(img, "#2c3a58", noise2(rng, 260, 80) ** 3 * 0.7)
    stars(img, rng, 700, "#e9eefc", 1.0)
    x, y, r = 0.74, 0.46, 0.05
    q, a = polar(x, y)
    glow(img, x, y, 330, "#e8944a", 0.34)
    swirl = 0.7 + 0.3 * np.sin(a * 2 + q * 420) * noise2(rng, 60, 6)
    # The far side of the disc, lifted over the top and under the bottom.
    for at, wide, g in [(1.42, 0.2, 0.95), (1.18, 0.05, 1.0), (1.72, 0.22, 0.45)]:
        halo = band(q / r, at, wide) * swirl * (0.62 + 0.38 * np.clip(-np.sin(a), -0.4, 1))
        mix(img, "#ff9b4d", np.clip(halo * g, 0, 1) * 0.9)
        mix(img, "#ffe9c9", np.clip(halo * g - 0.45, 0, 1) * 1.4)
    mix(img, "#020203", np.clip((r * 1.03 - q) * w / 2, 0, 1))
    mix(img, "#fff3dc", band(q / r, 1.05, 0.022) * 0.95)
    # The near side runs straight across, brighter where it comes toward us.
    dx, dy = (XX / w - x) / r, (YY / h - y) / K / r
    tall = 0.05 + 0.05 * np.clip(1 - np.abs(dx) / 4.2, 0, 1)
    disc_ = np.exp(-((dy / tall) ** 2)) * np.clip(1 - np.abs(dx) / 4.4, 0, 1) ** 0.8
    disc_ *= 0.72 + 0.28 * noise2(rng, 120, 2)
    side = np.clip(1 - dx * 0.16, 0.45, 1.3)
    mix(img, "#ff9b4d", np.clip(soft(disc_, 5) * 0.9 * side, 0, 1))
    mix(img, "#fff0d4", np.clip(disc_ * side, 0, 1))
    # Shallow water, and the light lying on it.
    line_ = 0.86
    sea = YY / h > line_
    mix(img, "#0a1018", sea * 0.9)
    lie = np.exp(-(((XX / w - x) / 0.13) ** 2)) * np.clip(noise2(rng, 70, 1.3) - 0.35, 0, 1) * 2.2
    mix(img, "#ffb978", np.clip(lie, 0, 1) * sea * 0.75)
    mix(img, "#7f93b5", np.clip(noise2(rng, 110, 1.2) - 0.62, 0, 1) * 1.6 * sea)
    mix(img, "#8fa3c4", band(YY / h, line_, 0.004) * 0.5)
    return img


def construct(rng):
    """A city written in falling green."""
    img = sky((0, "#030806"), (0.6, "#05120c"), (1, "#07140d"))
    boxes = towers(rng, 1.0, 40, 96, (0.24, 0.74), 0.25, 8, 0.36) + towers(rng, 1.0, 40, 90, (0.08, 0.2), 0, 8, 0, 0.36)
    town = draw_towers(boxes)
    edge = np.clip(soft(town, 0.8) - soft(np.roll(town, 5 * S, 1), 0.8), 0, 1)
    glow(img, 0.72, 0.66, 480, "#1f8a4f", 0.34)
    mix(img, "#04100a", town * 0.65)
    # Marks of five by seven dots, in columns that brighten toward their heads.
    step, tall = 11, 15
    marks = [rng.random((7, 5)) < 0.46 for _ in range(60)]
    field = np.zeros((H, W), np.float32)
    head = np.zeros_like(field)
    lit = np.asarray(Image.fromarray((town * 255).astype(np.uint8)).resize((W, H))) / 255.0
    for cx in range(4, W - 8, step):
        here = cx / W
        for _ in range(rng.integers(1, 3)):
            top = int(rng.uniform(-6, 16))
            n = int(rng.uniform(8, 26))
            for i in range(n):
                y = (top + i) * tall
                if not 0 <= y < H - 8:
                    continue
                m = marks[rng.integers(60)]
                a = ((i + 1) / n) ** 1.8 * (0.16 + 0.6 * np.clip((here - 0.2) * 2, 0, 1))
                a *= 0.5 + 0.9 * lit[min(y + 4, H - 1), cx]
                field[y : y + 7, cx : cx + 5] = np.maximum(field[y : y + 7, cx : cx + 5], m * a)
                if i == n - 1:
                    head[y : y + 7, cx : cx + 5] = np.maximum(head[y : y + 7, cx : cx + 5], m * (0.2 + a))
    up = lambda f: np.asarray(Image.fromarray(np.clip(f * 255, 0, 255).astype(np.uint8)).resize((w, h), Image.LANCZOS)) / 255.0
    f, g = up(field), up(head)
    mix(img, "#2fd673", np.clip(soft(f, 3) * 0.8, 0, 1))
    mix(img, "#46e58a", f * 0.95)
    mix(img, "#d6ffe5", g * 0.95)
    mix(img, "#7dffb4", edge * 0.42)
    return img


def offworld(rng):
    """Two stepped giants in amber smog, and fire from the stacks."""
    img = sky((0, "#1b0f12"), (0.3, "#5a2a1a"), (0.6, "#c8682c"), (0.8, "#e39a4a"), (1, "#1a1112"))
    glow(img, 0.63, 0.66, 520, "#ffcf83", 0.6)
    disc(img, 0.63, 0.6, 46, "#fff0c8", 0.5, 9)
    for y in (0.16, 0.34, 0.5):
        mist(img, rng, y, 0.09, "#3a1c18", 0.5, 420, 16)
    for x, half, top, col in [(0.8, 0.135, 0.18, "#5d2e20"), (0.475, 0.09, 0.43, "#95502b")]:
        steps, n = [], 13
        for i in range(n):
            t = i / n
            wide = half * (0.24 + 0.76 * ((i + 1) / n))
            y = top + (0.86 - top) * t
            steps.append((x - wide, y, x + wide, 0.95))
        m = shape(rects=steps)
        mix(img, col, m)
        shade_ = np.clip((XX / w - x) / half, 0, 1) * m
        mix(img, "#2a1414", shade_ * 0.55)
        # Lit seams along the terraces.
        seams = [([(x - half * (0.24 + 0.76 * ((i + 1) / n)), top + (0.86 - top) * i / n), (x + half * (0.24 + 0.76 * ((i + 1) / n)), top + (0.86 - top) * i / n)], 1.0) for i in range(n)]
        mix(img, "#ffc070", shape(lines=seams) * 0.45)
        spots = [((x + rng.uniform(-1, 1) * half * 0.9) * w, rng.uniform(top + 0.02, 0.86) * h, 0) for _ in range(420)]
        lamps = layer(lambda d: [d.rectangle([a, b, a + 2.2 * S, b + 1.4 * S], fill=int(rng.uniform(90, 255))) for a, b, _ in spots])
        light_up(img, lamps * m, "#ffdf9c", 0.75)
    mist(img, rng, 0.78, 0.1, "#e8a055", 0.75, 500, 14)
    boxes = towers(rng, 1.0, 14, 44, (0.05, 0.17), 0.4, 6)
    mix(img, "#1c1010", draw_towers(boxes))
    light_up(img, windows(rng, boxes, 0.13, 8), "#ffb45c", 0.8)
    for x, y, r in [(0.29, 0.62, 0.5), (0.36, 0.7, 0.36), (0.68, 0.66, 0.42)]:
        mix(img, "#1c1010", shape([(x - 0.004, 1), (x - 0.0022, y), (x + 0.0022, y), (x + 0.004, 1)]))
        t = np.linspace(0, 1, 16)
        up = [(x - 0.007 * r * math.sin(v * math.pi) + 0.012 * r * v * v, y - 0.3 * r * v) for v in t]
        down = [(x + 0.011 * r * math.sin(v * math.pi) + 0.012 * r * v * v, y - 0.3 * r * v) for v in t[::-1]]
        m = shape(up + down)
        glow(img, x, y - 0.1 * r, 90 * r, "#ff8a3a", 0.85)
        mix(img, "#ff9a3c", soft(m, 1.5))
        mix(img, "#fff0b8", soft(m, 2.4) ** 2)
    for x, y in [(0.55, 0.3), (0.585, 0.33), (0.4, 0.24)]:
        glow(img, x, y, 13, "#d9f4ff", 0.95)
        disc(img, x, y, 1.7, "#ffffff")
    return img


def neotokyo(rng):
    """A city rebuilt too fast, and red light left on the road."""
    img = sky((0, "#0b0a14"), (0.4, "#241026"), (0.7, "#6d1a2c"), (0.85, "#b8322f"), (1, "#140a12"))
    glow(img, 0.7, 0.72, 460, "#ff6a48", 0.5)
    stars(img, rng, 120, "#ffd9d0", 0.3)
    # A dome of white light standing over the far streets.
    q, _ = polar(0.735, 0.7)
    dome = np.clip((0.082 - q) * 90, 0, 1) * (YY / h < 0.7)
    mix(img, "#ff9d86", soft(dome, 26) * 0.7)
    mix(img, "#fff1ea", soft(dome, 2) * 0.86)
    for depth, (lo, hi, tall, col, lamp, share) in enumerate([(16, 34, (0.1, 0.36), "#4a1a30", "#ffb09a", 0.16), (24, 54, (0.12, 0.52), "#26122a", "#ffd7a8", 0.2), (36, 80, (0.08, 0.34), "#120b18", "#8fe0ee", 0.13)]):
        boxes = towers(rng, 0.86 + depth * 0.05, lo, hi, tall, 0.35, 9)
        boxes = [q for q in boxes if q[0] > W * 0.4 or q[1] > 0.55 * H]
        mix(img, col, draw_towers(boxes))
        light_up(img, windows(rng, boxes, share, 7 + depth * 2), lamp, 0.8)
        for a, b, c, e in boxes:
            if c - a > 14 and rng.random() < 0.07:
                disc(img, (a + c) / 2 / W, b / H - 0.01, 1.8, "#ff3b3b")
                glow(img, (a + c) / 2 / W, b / H - 0.01, 9, "#ff3b3b", 0.8)
    # The expressway, and the tail lights on it.
    t = np.linspace(0, 1, 60)
    road = [(-0.02 + 1.06 * v, 0.965 - 0.2 * v**1.6 - 0.05 * math.sin(v * 5)) for v in t]
    mix(img, "#0a070e", shape(road + [(1.04, 1.1), (-0.02, 1.1)]))
    for off, col, wide in [(0.012, "#ff2f3a", 2.2), (0.026, "#ff5a4a", 1.6), (0.046, "#ffd9b0", 1.2), (0.058, "#ff2f3a", 1.2)]:
        m = line([(x, y + off * (0.5 + x * 1.1)) for x, y in road], wide)
        mix(img, col, soft(m, 7) * 0.95)
        mix(img, col, m)
        mix(img, "#fff0e6", soft(m, 0.5) * 0.45)
    return img


def comet(rng):
    """Twilight over a crater lake, and a comet coming apart."""
    img = sky((0, "#0c1440"), (0.3, "#2b3f8f"), (0.52, "#9a6fb0"), (0.68, "#f2a08c"), (0.76, "#ffd9a6"), (1, "#141a34"))
    stars(img, rng, 620, "#ffffff", 0.6)
    glow(img, 0.6, 0.74, 420, "#ffe6b8", 0.55)
    t = np.linspace(0, 1, 80)
    head = (0.8, 0.19)
    # Tails of several colours that fan out behind it.
    for i, (bend, col, a, wide) in enumerate([(-0.045, "#6fd6ff", 0.5, 6), (-0.02, "#8fb8ff", 0.65, 8), (0.0, "#ffffff", 0.75, 7), (0.028, "#ff9fd0", 0.5, 8), (0.056, "#ffcf8a", 0.4, 6)]):
        pts = [(head[0] - 0.62 * v, head[1] + 0.05 * v + 0.17 * v * v + bend * 2.6 * v) for v in t]
        poly = [(x, y - 0.03 * v) for (x, y), v in zip(pts, t)] + [(x, y + 0.03 * v) for (x, y), v in list(zip(pts, t))[::-1]]
        m = shape(poly)
        gone = np.clip(1 - (head[0] - XX / w) / 0.62, 0, 1) ** 1.7
        mix(img, col, np.clip(soft(m, wide) * gone * a * 1.5, 0, 0.9))
    for x, y, r in [(head[0], head[1], 5.4), (0.766, 0.27, 2.8), (0.742, 0.23, 2.0), (0.78, 0.33, 1.6)]:
        glow(img, x, y, r * 7, "#d6ecff", 0.75)
        disc(img, x, y, r, "#ffffff")
        m = line([(x, y), (x - 0.1, y + 0.018)], r * 0.7)
        mix(img, "#ffffff", soft(m, 1.6) * np.clip(1 - (x - XX / w) / 0.1, 0, 1) * 0.8)
    for y, a in [(0.6, 0.5), (0.68, 0.6)]:
        mist(img, rng, y, 0.03, "#fff0dc", a, 460, 6)
    ridge = np.interp(X, [0, 0.2, 0.42, 0.55, 0.7, 0.85, 1], [0.7, 0.735, 0.72, 0.755, 0.74, 0.7, 0.67]) * h + noise1(rng, w, 9, 6) * h * 0.05
    fill(img, ridge, "#4a4a86", "#2b2f5e", 0.2)
    # The lake holds the sky.
    q, _ = polar(0.64, 0.875, 0.105)
    lake = np.clip((0.21 - q) * w / 14, 0, 1)
    mix(img, "#e9a7a0", lake * 0.85)
    mix(img, "#6f7fc4", lake * np.clip((YY / h - 0.84) * 8, 0, 1) * 0.8)
    mix(img, "#ffffff", lake * np.exp(-(((XX / w - 0.74) / 0.02) ** 2)) * np.clip(noise2(rng, 40, 1.4) - 0.4, 0, 1) * 1.6)
    shore = np.interp(X, [0, 0.3, 0.45, 0.6, 0.8, 1], [0.82, 0.88, 0.965, 0.985, 0.95, 0.84]) * h + noise1(rng, w, 14, 5) * h * 0.04
    lamps = [(rng.uniform(0.38, 0.93), rng.uniform(0.0, 0.03)) for _ in range(64)]
    fill(img, shore, "#1c2148", "#11152e", 0.2)
    mix(img, "#11152e", pines(rng, shore, 260, 8, 26))
    for x, d in lamps:
        y = shore[int(x * w)] / h + d
        glow(img, x, y, 7, "#ffc978", 0.8)
        disc(img, x, y, 1.0, "#fff2cf")
    return img


def flowers(rng):
    """A field of blue flowers, and what is left of a tower."""
    img = sky((0, "#a9cdea"), (0.45, "#dcebf4"), (0.68, "#fbf4e6"), (1, "#e9f0f4"))
    glow(img, 0.56, 0.5, 420, "#fffbe8", 0.7)
    for x, y, r in [(0.9, 0.34, 0.1), (0.62, 0.22, 0.06), (0.43, 0.42, 0.05)]:
        cloud(img, rng, x, y, r, "#ffffff", "#cbdce9", 22)
    for base, a, b, col in [(0.62, 9, 0.09, "#b7cfdf"), (0.7, 7, 0.08, "#9dbdce")]:
        fill(img, base * h + noise1(rng, w, a, 6) * h * b, col, "#dbe8ee", 0.25)
    mist(img, rng, 0.68, 0.05, "#ffffff", 0.7, 420, 9)
    # The tower: broken crown, one arch the sky shows through.
    x = 0.78
    ruin = shape([(x - 0.03, 0.8), (x - 0.026, 0.31), (x - 0.02, 0.34), (x - 0.016, 0.26), (x - 0.009, 0.3), (x - 0.004, 0.2), (x + 0.004, 0.23), (x + 0.01, 0.33), (x + 0.016, 0.37), (x + 0.022, 0.47), (x + 0.027, 0.8)], [(x + 0.03, 0.8), (x + 0.03, 0.6), (x + 0.05, 0.57), (x + 0.066, 0.64), (x + 0.09, 0.66), (x + 0.094, 0.8)])
    hole = shape(ellipses=[(x - 0.004, 0.47, 0.007, 0.007), (x + 0.062, 0.72, 0.008, 0.008)], rects=[(x - 0.011, 0.47, x + 0.003, 0.56), (x + 0.054, 0.72, x + 0.07, 0.8)])
    ruin = np.clip(ruin - hole, 0, 1)
    mix(img, "#8ea3ae", ruin)
    mix(img, "#d8dcd4", ruin * np.clip((x - 0.004 - XX / w) * 60, 0, 1) * 0.75)
    mix(img, "#5f7885", np.clip(noise2(rng, 8, 5) - 0.55, 0, 1) * 1.8 * ruin)
    vines = [([(x - 0.024 + 0.012 * i + 0.003 * math.sin(v * 9 + i), 0.36 + 0.09 * i + v * 0.42) for v in np.linspace(0, 1, 20)], 2.0) for i in range(4)]
    mix(img, "#5f8f86", shape(lines=vines) * ruin * 0.8)
    # The hill, green under the blue.
    hill = np.interp(X, [0, 0.25, 0.5, 0.75, 1], [0.93, 0.87, 0.8, 0.75, 0.78]) * h
    hill = gaussian_filter1d(hill, 60 * S) + noise1(rng, w, 14, 5) * h * 0.02
    fill(img, hill, "#a8c9b0", "#74a591", 0.4)
    below = np.clip((YY - hill[None]) / (4 * S), 0, 1)
    mix(img, "#6f9fdc", np.clip(noise2(rng, 16, 3) - 0.44, 0, 1) * 2.2 * below * 0.8)
    blooms = []
    for _ in range(2600):
        fx = rng.random()
        near = rng.random() ** 1.5
        base = hill[int(fx * (w - 1))] / h
        fy = base + (1.02 - base) * near
        blooms.append((fx, fy, 0.0008 + 0.0032 * near, rng.integers(3)))
    for k, col in enumerate(["#4f80cf", "#7fa9ea", "#dfe9ff"]):
        petals = [(a + math.cos(t) * r, b + math.sin(t) * r * K * 0.8, r * 0.62, r * 0.5) for a, b, r, c in blooms if c == k for t in np.linspace(0, 5.03, 5)]
        mix(img, col, shape(ellipses=petals) * 0.92)
    mix(img, "#fff2b8", shape(ellipses=[(a, b, r * 0.36, r * 0.32) for a, b, r, _ in blooms if r > 0.0016]))
    loose = [(rng.uniform(0.3, 1), rng.uniform(0.2, 0.72), rng.uniform(0.0012, 0.0026)) for _ in range(38)]
    mix(img, "#6f97de", shape(ellipses=[(a, b, r * 1.4, r * 0.7) for a, b, r in loose]) * 0.85)
    return img


def shadows(rng):
    """A gate open over a sleeping district, and something rising from the ground."""
    img = sky((0, "#07060f"), (0.5, "#15112c"), (0.8, "#2a1f5a"), (1, "#0b0a16"))
    stars(img, rng, 260, "#cfc8ff", 0.5)
    x, y, r = 0.75, 0.42, 0.078
    q, a = polar(x, y, 1.0)
    glow(img, x, y, 420, "#6a4dff", 0.5)
    arms = 0.5 + 0.5 * np.sin(a * 3 + np.log(np.clip(q / r, 0.02, 9)) * 7)
    inside = np.clip((r - q) * w / 5, 0, 1)
    mix(img, "#120c3a", inside)
    mix(img, "#5b46ff", inside * arms * np.clip(q / r, 0.2, 1) * 0.95)
    mix(img, "#58c4ff", inside * arms**3 * np.clip(q / r, 0, 1) ** 2 * 0.95)
    mix(img, "#e6f4ff", inside * np.exp(-((q / r / 0.2) ** 2)) * 0.9)
    rag = 1 + (noise2(rng, 16, 10) - 0.5) * 0.12
    mix(img, "#7a62ff", band(q / r / rag, 1.02, 0.09) * 0.9)
    mix(img, "#dcd6ff", band(q / r / rag, 1.0, 0.025))
    boxes = towers(rng, 0.96, 20, 52, (0.06, 0.26), 0.25, 8)
    mix(img, "#0d0b1c", draw_towers(boxes))
    light_up(img, windows(rng, boxes, 0.06, 8), "#b9a8ff", 0.6)
    # Smoke that stands up off the ground in blades.
    rise = np.zeros((h, w), np.float32)
    for _ in range(80):
        cx, tall, wide = rng.uniform(0.28, 1.0), rng.uniform(0.1, 0.44), rng.uniform(0.003, 0.009)
        lean = rng.uniform(-0.012, 0.012)
        t = np.linspace(0, 1, 14)
        left = [(cx - wide * (1 - v) + lean * v + 0.003 * math.sin(v * 7 + cx * 40), 1.02 - tall * v) for v in t]
        right = [(cx + wide * (1 - v) + lean * v + 0.003 * math.sin(v * 7 + cx * 40), 1.02 - tall * v) for v in t[::-1]]
        rise = np.maximum(rise, shape(left + right) * rng.uniform(0.4, 1))
    mix(img, "#5a43e0", soft(rise, 9) * 0.65)
    mix(img, "#05040c", soft(rise, 1.6) * 0.92)
    mix(img, "#8a78ff", np.clip(soft(rise, 2.4) - soft(rise, 0.8), 0, 1) * 1.3)
    return img


def sevenstars(rng):
    """Mesas under a loud blue sky, and seven gold lights."""
    img = sky((0, "#3f9fe0"), (0.45, "#9fd8f2"), (0.74, "#fdf1cf"), (1, "#f2c987"))
    glow(img, 0.52, 0.66, 380, "#fff8dc", 0.6)
    for x, y, r in [(0.92, 0.3, 0.11), (0.6, 0.2, 0.07), (0.44, 0.46, 0.06), (0.74, 0.5, 0.06)]:
        cloud(img, rng, x, y, r, "#ffffff", "#c3e2f2", 26)

    def mesa(cx, half, top, foot, lit, dark):
        n = 26
        left = [(cx - half * (1 + 0.24 * v**2) + rng.normal(0, 0.0014), top + (foot - top) * v) for v in np.linspace(0, 1, n)]
        right = [(cx + half * (1 + 0.24 * v**2) + rng.normal(0, 0.0014), top + (foot - top) * v) for v in np.linspace(1, 0, n)]
        m = shape(left + right)
        mix(img, lit, m)
        mix(img, dark, m * np.clip((XX / w - cx) / half + 0.1, 0, 1) * 0.8)
        lay = 0.5 + 0.5 * np.sin(YY / h * 95 + noise2(rng, 60, 8) * 5)
        mix(img, dark, m * lay * 0.34)
        mix(img, "#f7dda6", m * np.clip(1 - (YY / h - top) * 26, 0, 1) * 0.9)

    for cx, half, top in [(0.5, 0.022, 0.6), (0.57, 0.014, 0.52), (0.68, 0.03, 0.56), (0.97, 0.034, 0.48)]:
        mesa(cx, half, top, 0.86, "#e8b483", "#c98a66")
    mist(img, rng, 0.8, 0.05, "#fff3d6", 0.7, 420, 8)
    for cx, half, top in [(0.81, 0.045, 0.32), (0.885, 0.02, 0.46), (0.4, 0.03, 0.68)]:
        mesa(cx, half, top, 0.96, "#e39a5c", "#a8593c")
    fill(img, 0.92 * h + noise1(rng, w, 7, 5) * h * 0.05, "#e2a968", "#c98750", 0.3)
    grass = [(rng.random(), rng.uniform(0.93, 1.0), rng.uniform(0.002, 0.005)) for _ in range(120)]
    mix(img, "#6f9a4e", shape(ellipses=[(a, b, r, r * 0.4) for a, b, r in grass]) * 0.8)
    # Seven lights drawn into one another's company, round as fruit.
    for i in range(7):
        t = i / 6
        x, y, r = 0.555 + 0.21 * t, 0.36 - 0.2 * math.sin(t * math.pi * 0.95) + 0.05 * t, 0.0088
        glow(img, x, y, 46, "#ffdf6b", 0.75)
        disc(img, x, y, r * W, "#f5921e")
        disc(img, x - r * 0.18, y - r * 0.2 * K, r * W * 0.72, "#ffc23f", 0.85, 5)
        disc(img, x - r * 0.4, y - r * 0.45 * K, r * W * 0.2, "#fffbe2", 0.95, 2)
    return img


def camphor(rng):
    """The biggest tree in the prefecture, by moonlight, past the rice."""
    img = sky((0, "#0a1b2c"), (0.5, "#15384a"), (0.76, "#3f7468"), (1, "#0c1a18"))
    stars(img, rng, 420, "#eaf6ea", 0.6)
    glow(img, 0.58, 0.28, 260, "#d9efc8", 0.4)
    disc(img, 0.58, 0.28, 25, "#f6f7dc", 0.97, 2)
    mix(img, "#c6d9b0", noise2(rng, 14, 10) * np.clip((25 * S - np.hypot(XX - 0.58 * w, YY - 0.28 * h)) / S, 0, 1) * 0.35)
    for y, a in [(0.42, 0.3), (0.6, 0.45)]:
        mist(img, rng, y, 0.05, "#a9cdb8", a, 420, 9)
    fill(img, 0.74 * h + noise1(rng, w, 6, 6) * h * 0.09, "#1f4d49", "#17393a", 0.3)
    hill = np.interp(X, [0, 0.45, 0.6, 0.78, 0.95, 1], [0.9, 0.88, 0.79, 0.7, 0.8, 0.83]) * h
    hill = gaussian_filter1d(hill, 40 * S)
    # The crown: hundreds of rounds of leaves, lit from the moon's side.
    x, y = 0.785, 0.36
    trunk = shape([(x - 0.03, 0.78), (x - 0.013, 0.6), (x - 0.011, 0.42), (x + 0.011, 0.42), (x + 0.013, 0.6), (x + 0.032, 0.78)], lines=[([(x, 0.58), (x - 0.05, 0.42)], 9), ([(x, 0.55), (x + 0.055, 0.4)], 9)])
    mix(img, "#101f1c", trunk)
    for k, (col, shift, size) in enumerate([("#0f2a26", 0, 1.0), ("#1b4438", -0.004, 0.86), ("#2f6a4c", -0.009, 0.68), ("#4d8a5c", -0.014, 0.4)]):
        puffs = []
        for _ in range([220, 200, 190, 170][k]):
            u, v = rng.uniform(0, 2 * math.pi), rng.random() ** 0.5
            px = x + math.cos(u) * v * 0.118
            py = y + math.sin(u) * v * 0.27 * (0.8 if math.sin(u) > 0 else 1)
            if k > 1 and (px - x) * 4 + (py - y) * 1.6 > 0.12 * (3 - k) + 0.02:
                continue
            puffs.append((px + shift, py + shift * 1.7, size * rng.uniform(0.008, 0.019), size * rng.uniform(0.007, 0.015)))
        m = shape(ellipses=puffs) * (1 if k == 0 else np.clip(noise2(rng, 5, 5) * 1.7, 0, 1))
        mix(img, col, soft(m, 0.6))
    fill(img, hill, "#14332d", "#0f2622", 0.2)
    mix(img, "#0c1f1c", soft(shape(ellipses=[(rng.uniform(0.64, 0.95), 0.79 + rng.normal(0, 0.015), 0.012, 0.01) for _ in range(50)]), 1))
    # Paddies that hold the moon.
    field = np.clip((YY - 0.9 * h) / (3 * S), 0, 1)
    mix(img, "#1c4a4a", field * 0.95)
    mix(img, "#d8ecc8", field * np.exp(-(((XX / w - 0.58) / 0.028) ** 2)) * np.clip(noise2(rng, 40, 1.3) - 0.32, 0, 1) * 1.9)
    rows = [([(-0.02, 0.9 + d), (1.02, 0.905 + d * 1.1)], 2.4) for d in (0.0, 0.035, 0.08)] + [([(0.2 + 0.17 * i, 0.9), (0.02 + 0.27 * i, 1.02)], 2.2) for i in range(6)]
    mix(img, "#0b1b19", shape(lines=rows))
    # One lamp at the stop by the road.
    lx = 0.46
    mix(img, "#081412", shape(lines=[([(lx, 0.94), (lx, 0.68)], 2.2), ([(lx, 0.685), (lx + 0.008, 0.68)], 1.8), ([(lx + 0.02, 0.94), (lx + 0.02, 0.8)], 1.6)], ellipses=[(lx + 0.02, 0.79, 0.0045, 0.0045)]))
    glow(img, lx + 0.008, 0.7, 60, "#ffe6a0", 0.8)
    disc(img, lx + 0.008, 0.695, 2.6, "#fff6d8")
    return img


def baker(rng):
    """Gaslight and fog on a street of brick."""
    img = sky((0, "#17130f"), (0.4, "#3b2f22"), (0.75, "#8a6b3f"), (1, "#1a1511"))
    glow(img, 0.6, 0.62, 520, "#e8bd72", 0.38)
    # A clock over the roofs, far off.
    x = 0.585
    mix(img, "#4a3b28", soft(shape([(x - 0.017, 0.9), (x - 0.017, 0.3), (x - 0.02, 0.29), (x - 0.02, 0.2), (x - 0.013, 0.19), (x, 0.02), (x + 0.013, 0.19), (x + 0.02, 0.2), (x + 0.02, 0.29), (x + 0.017, 0.3), (x + 0.017, 0.9)]), 1.2) * 0.9)
    glow(img, x, 0.245, 40, "#ffe2a0", 0.7)
    disc(img, x, 0.245, 13, "#ffedc2", 0.95)
    mix(img, "#3a2c1a", shape(lines=[([(x, 0.245), (x, 0.222)], 1.4), ([(x, 0.245), (x + 0.0042, 0.255)], 1.4)]))
    for y, a in [(0.3, 0.45), (0.52, 0.6)]:
        mist(img, rng, y, 0.09, "#b08d58", a, 460, 16)

    def terrace(x0, x1, top, base, col, lamp, n, share):
        step = (x1 - x0) / n
        walls, panes, lines = [], [], []
        for i in range(n):
            a = x0 + i * step
            t = top + rng.uniform(-0.012, 0.012)
            walls.append((a, t, a + step, 1.1))
            walls.append((a + step * 0.08, t - 0.075, a + step * 0.3, t))
            for j in range(3):
                walls.append((a + step * (0.1 + 0.07 * j), t - 0.1, a + step * (0.13 + 0.07 * j), t - 0.07))
            lines.append(([(a, t + 0.008), (a + step, t + 0.008)], 2.0))
            for row_ in range(4):
                for c in range(3):
                    wx, wy = a + step * (0.16 + 0.27 * c), t + 0.055 + row_ * (base - t - 0.05) / 4
                    if rng.random() < share:
                        panes.append((wx, wy, wx + step * 0.13, wy + (base - t) * 0.12))
        m = shape(rects=walls)
        mix(img, col, m)
        mix(img, "#000000", shape(lines=lines) * 0.25)
        p_ = shape(rects=panes)
        light_up(img, p_, lamp, 0.85)
        bars = [([(a, (b + d) / 2), (c, (b + d) / 2)], 0.9) for a, b, c, d in panes] + [([((a + c) / 2, b), ((a + c) / 2, d)], 0.9) for a, b, c, d in panes]
        mix(img, col, shape(lines=bars) * 0.8)

    terrace(0.36, 0.72, 0.52, 0.94, "#4b3a26", "#e8b862", 7, 0.24)
    mist(img, rng, 0.74, 0.12, "#a98753", 0.7, 420, 18)
    terrace(0.7, 1.06, 0.24, 0.96, "#211a15", "#ffd080", 4, 0.36)
    mist(img, rng, 0.9, 0.08, "#7d623c", 0.6, 380, 12)
    fill(img, 0.95 * h + np.zeros(w), "#1a1511", "#120f0c", 0.2)
    wet = np.clip(noise2(rng, 26, 1.6) - 0.5, 0, 1) * 2 * (YY > 0.95 * h)
    for lx, top, k in [(0.27, 0.66, 0.6), (0.475, 0.54, 0.85), (0.665, 0.38, 1.2)]:
        mix(img, "#0d0a08", shape(rects=[(lx - 0.0012 * k, top, lx + 0.0012 * k, 0.97), (lx - 0.0036 * k, 0.93, lx + 0.0036 * k, 0.97)], lines=[([(lx - 0.006 * k, top + 0.05), (lx + 0.006 * k, top + 0.05)], 2 * k)]))
        glow(img, lx, top - 0.03 * k, 130 * k, "#ffcf7a", 0.6)
        glow(img, lx, top - 0.03 * k, 40 * k, "#fff0c4", 0.9)
        q = 0.0042 * k
        lamp = [(lx - q * 0.6, top), (lx - q, top - 0.055 * k), (lx + q, top - 0.055 * k), (lx + q * 0.6, top)]
        mix(img, "#fff4d4", shape(lamp))
        mix(img, "#0d0a08", shape([(lx - q * 1.3, top - 0.055 * k), (lx, top - 0.09 * k), (lx + q * 1.3, top - 0.055 * k)], lines=[(lamp + [lamp[0]], 1.2)]))
        mix(img, "#e8b862", wet * np.exp(-(((XX / w - lx) / (0.016 * k)) ** 2)) * 0.8)
    return img


def airtemple(rng):
    """Towers on needles of rock, above the weather."""
    img = sky((0, "#8fc4dc"), (0.45, "#cfe7ea"), (0.72, "#fdf0d8"), (1, "#f4f1e6"))
    glow(img, 0.5, 0.5, 420, "#fffbe6", 0.75)
    for x, y, r in [(0.95, 0.4, 0.09), (0.6, 0.3, 0.05), (0.38, 0.5, 0.05)]:
        cloud(img, rng, x, y, r, "#ffffff", "#c8dee4", 22)

    def peak(cx, half, top, col, dark):
        r = rng.random(5)
        left = [(cx - half * (0.42 + 0.58 * v**1.7) - 0.004 * math.sin(v * 17 + r[0] * 6), top + (1.05 - top) * v) for v in np.linspace(0, 1, 26)]
        right = [(cx + half * (0.42 + 0.58 * v**1.7) + 0.004 * math.sin(v * 15 + r[1] * 6), top + (1.05 - top) * v) for v in np.linspace(1, 0, 26)]
        m = shape(left + right)
        mix(img, col, m)
        mix(img, dark, m * np.clip((XX / w - cx) / half * 1.2 + 0.15, 0, 1) * 0.7)
        mix(img, dark, m * np.clip(noise2(rng, 4, 46) - 0.5, 0, 1) * 1.5)
        mix(img, "#7fae7a", m * np.clip(1 - (YY / h - top) * 13, 0, 1) * 0.85)

    def spire(cx, foot, k, wall="#f1ead9", roof="#2f8f8a", shade_="#b9b7ab"):
        tiers = [(0.017, 0.0, 0.15), (0.0125, 0.15, 0.13), (0.0085, 0.28, 0.11)]
        for half, up, tall in tiers:
            a, b, q = foot - up * k, foot - (up + tall) * k, half * k
            body = shape(rects=[(cx - q * 0.72, b, cx + q * 0.72, a)])
            mix(img, wall, body)
            mix(img, shade_, body * np.clip((XX / w - cx) / q + 0.2, 0, 1) * 0.8)
            arches = [(cx + q * o, b + 0.06 * k, q * 0.13, q * 0.13) for o in (-0.4, 0, 0.4)]
            mix(img, "#6b7f86", shape(ellipses=arches, rects=[(e[0] - e[2], e[1], e[0] + e[2], e[1] + 0.045 * k) for e in arches]) * 0.85)
            cap = shape([(cx - q * 1.25, b + 0.012 * k), (cx - q * 0.6, b - 0.035 * k), (cx + q * 0.6, b - 0.035 * k), (cx + q * 1.25, b + 0.012 * k)])
            mix(img, roof, cap)
            mix(img, "#e9b44c", shape(lines=[([(cx - q * 1.2, b + 0.012 * k), (cx + q * 1.2, b + 0.012 * k)], 1.5)]))
        t = foot - 0.39 * k
        q = 0.0075 * k
        dome = [(cx + math.cos(u) * q * (1 if abs(math.cos(u)) > 0.3 else 0.9), t - abs(math.sin(u)) ** 0.8 * 0.07 * k) for u in np.linspace(math.pi, 0, 20)]
        mix(img, roof, shape(dome, [(cx - q * 0.12, t - 0.06 * k), (cx, t - 0.14 * k), (cx + q * 0.12, t - 0.06 * k)]))

    peak(0.52, 0.035, 0.66, "#b9c9c4", "#93aeb0")
    spire(0.52, 0.665, 0.55, "#e9ebe2", "#7fb8b4")
    peak(0.95, 0.05, 0.58, "#b3c4be", "#8ba8a8")
    spire(0.95, 0.585, 0.7, "#e9ebe2", "#6fafab")
    mist(img, rng, 0.76, 0.07, "#ffffff", 0.85, 420, 10)
    peak(0.685, 0.05, 0.6, "#a8b09a", "#74867f")
    spire(0.685, 0.61, 0.85)
    peak(0.81, 0.085, 0.52, "#a39f86", "#6a7a72")
    for x, k in [(0.772, 0.8), (0.848, 0.9), (0.81, 1.12)]:
        spire(x, 0.535, k)
    # A bridge between two of them.
    t = np.linspace(0, 1, 24)
    mix(img, "#8a8066", shape(lines=[([(0.705 + 0.07 * v, 0.625 - 0.05 * v + 0.03 * math.sin(v * math.pi)) for v in t], 2)]))
    for y, a in [(0.86, 0.85), (0.96, 0.95)]:
        mist(img, rng, y, 0.07, "#ffffff", a, 380, 12)
    for x, y, r in [(0.6, 0.98, 0.08), (0.9, 1.0, 0.1), (0.3, 1.0, 0.08), (0.74, 1.02, 0.07)]:
        cloud(img, rng, x, y, r, "#ffffff", "#dfe9e6", 24)
    curls = []
    for x, y, r in [(0.6, 0.44, 0.02), (0.44, 0.3, 0.026)]:
        th = np.linspace(0.4, 4.6 * math.pi, 120)
        pts = [(x - math.cos(v) * r * v / 14.5, y + math.sin(v) * r * K * v / 14.5) for v in th]
        curls.append((pts + [(pts[-1][0] - 0.16 * v, pts[-1][1] + 0.03 * (1 - math.cos(v * 4))) for v in t], 2.0))
    mix(img, "#ffffff", shape(lines=curls) * 0.85)
    birds(img, [(0.57, 0.2, 7), (0.6, 0.24, 5), (0.63, 0.19, 5)], "#5a7480")
    return img


def exchange(rng):
    """A circle drawn on the floor of a ruined hall, just after it is touched."""
    img = sky((0, "#0f0c10"), (0.55, "#2a1a18"), (0.8, "#54301e"), (1, "#120d0f"))
    x, y = 0.735, 0.83
    glow(img, x, y - 0.1, 520, "#ff9a3d", 0.42)
    # Columns, some whole, some not, in rows toward the light.
    for cx, half, top, col in [(0.36, 0.012, 0.42, "#2a1c1a"), (0.46, 0.015, 0.2, "#2d1e1a"), (0.565, 0.02, -0.05, "#2f1f1a"), (0.9, 0.021, 0.28, "#2f1f1a"), (0.985, 0.03, -0.05, "#1d1416")]:
        jag = [(cx - half, top + 0.03), (cx - half * 0.4, top), (cx + half * 0.1, top + 0.05), (cx + half, top + 0.015)]
        m = shape([(cx - half, 0.72)] + jag + [(cx + half, 0.72)], rects=[(cx - half * 1.35, 0.685, cx + half * 1.35, 0.725)])
        mix(img, col, m)
        toward = np.clip((XX / w - cx) / half * (1 if x > cx else -1), 0, 1)
        mix(img, "#c4713a", m * toward**2 * 0.75)
        mix(img, "#120c0e", m * (0.5 + 0.5 * np.sin((XX / w - cx) / half * 14)) * 0.3)
    fill(img, 0.7 * h + np.zeros(w), "#24181a", "#120d0f", 0.2)
    # The circle lies flat, so everything on it is squeezed.
    flat = 0.27
    at = lambda u, r: (x + math.cos(u) * r, y + math.sin(u) * r * K * flat)
    ring_ = lambda r, t=2.0: ([at(u, r) for u in np.linspace(0, 2 * math.pi, 160)], t)
    R = 0.158
    draw = [ring_(R, 2.6), ring_(R * 0.93, 1.4), ring_(R * 0.52, 1.8), ring_(R * 0.2, 1.6)]
    for off in (math.pi / 2, -math.pi / 2):
        tri = [at(off + i * 2 * math.pi / 3, R * 0.93) for i in range(4)]
        draw.append((tri, 1.8))
    for i in range(6):
        u = math.pi / 6 + i * math.pi / 3
        c_ = at(u, R * 0.71)
        draw.append(([(c_[0] + math.cos(v) * R * 0.09, c_[1] + math.sin(v) * R * 0.09 * K * flat) for v in np.linspace(0, 6.3, 30)], 1.3))
    for i in range(48):
        u = i * 2 * math.pi / 48
        draw.append(([at(u, R * 0.945), at(u, R * (0.985 if i % 4 else 0.965))], 1.1))
    m = shape(lines=draw)
    mix(img, "#ff8a2c", soft(m, 12) * 1.0)
    mix(img, "#ffb347", soft(m, 3) * 0.9)
    mix(img, "#fff2cc", m)
    up = np.exp(-(((XX / w - x) / 0.12) ** 2)) * np.clip((y - YY / h) / 0.8, 0, 1) * np.clip(1 - (y - YY / h) / 0.8, 0, 1) * (YY / h < y)
    mix(img, "#ffb056", up * noise2(rng, 9, 120) * 1.5)
    # Sparks, blue-white, running off the edge.
    for _ in range(13):
        u, r = rng.uniform(0, 2 * math.pi), R * rng.uniform(0.6, 1.05)
        px, py = at(u, r)
        pts = [(px, py)]
        for _ in range(7):
            px += rng.normal(0, 0.007)
            py -= rng.uniform(0.02, 0.062)
            pts.append((px, py))
        m = line(pts, 1.2)
        mix(img, "#6fb6ff", soft(m, 5) * 0.95)
        mix(img, "#f0f8ff", m * 0.95)
    dust = [(rng.uniform(0.5, 1), rng.uniform(0.15, 0.85), rng.uniform(0.0005, 0.0013)) for _ in range(150)]
    mix(img, "#ffc77a", shape(ellipses=[(a, b, r, r) for a, b, r in dust]) * 0.8)
    return img


def undercity(rng):
    """The gold city above, the green one below, and a bridge between."""
    img = sky((0, "#25304f"), (0.3, "#8a6a6e"), (0.5, "#e8b878"), (0.62, "#3a5a5c"), (1, "#07100f"))
    glow(img, 0.7, 0.42, 420, "#ffe2a6", 0.55)
    # Up in the light: tall, ribbed, gilt.
    for cx, half, top in sorted([(0.6, 0.012, 0.24), (0.645, 0.018, 0.13), (0.7, 0.014, 0.2), (0.745, 0.025, 0.05), (0.8, 0.016, 0.18), (0.85, 0.021, 0.12), (0.905, 0.015, 0.24), (0.95, 0.02, 0.16), (0.56, 0.01, 0.34)], key=lambda q: q[2], reverse=True):
        m = shape([(cx - half, 0.6), (cx - half * 0.86, top + 0.1), (cx - half * 0.5, top + 0.05), (cx, top - 0.04), (cx + half * 0.5, top + 0.05), (cx + half * 0.86, top + 0.1), (cx + half, 0.6)])
        mix(img, "#6b5663", m)
        mix(img, "#f3d294", m * np.clip((cx + half * 0.1 - XX / w) / half, 0, 1) * 0.95)
        mix(img, "#fff0c6", shape(lines=[([(cx, top - 0.04), (cx, 0.6)], 1.2), ([(cx - half * 0.86, top + 0.1), (cx + half * 0.86, top + 0.1)], 1.2)]) * 0.7)
        spots = [(rng.uniform(cx - half * 0.7, cx + half * 0.7), rng.uniform(top + 0.12, 0.56)) for _ in range(26)]
        mix(img, "#fff3cf", shape(rects=[(a, b, a + 0.0009, b + 0.008) for a, b in spots]) * 0.9)
    mist(img, rng, 0.55, 0.05, "#f6d6a0", 0.75, 420, 9)
    # The edge of the cliff it stands on, and the drop.
    lip = np.interp(X, [0, 0.4, 0.52, 0.56, 1], [0.74, 0.72, 0.66, 0.6, 0.57]) * h + noise1(rng, w, 20, 5) * h * 0.03
    fill(img, lip, "#2a3436", "#0a1514", 0.3)
    deep = np.clip((YY - lip[None]) / (0.12 * h), 0, 1)
    mix(img, "#0c2a26", deep * 0.8)
    mix(img, "#1f8f74", np.clip(noise2(rng, 200, 26) - 0.4, 0, 1) * deep * 1.0)
    glow(img, 0.72, 0.92, 380, "#2fd6a0", 0.36)
    # Down in the drop: crooked, stacked, lit from inside.
    boxes = []
    for _ in range(95):
        a = rng.uniform(0.16, 1) * W
        y = lip[int(a / W * (w - 1))] / h
        b = rng.uniform(y + 0.1, 0.98) * H
        boxes.append((a, b, a + rng.uniform(14, 44), b + rng.uniform(16, 60)))
    boxes.sort(key=lambda q: q[1])
    for i, bx in enumerate(boxes):
        near = (bx[1] / H - 0.6) / 0.4
        mix(img, ["#143a35", "#0e2a28", "#0a1c1b"][min(2, int(max(near, 0) * 3))], draw_towers([bx]))
    light_up(img, windows(rng, boxes, 0.16, 7, (2.6, 2.8)), "#7dffce", 0.8)
    light_up(img, windows(rng, boxes, 0.06, 9, (3, 4)), "#ff8ad0", 0.85)
    pipes = [([(a, 1.02), (a, b), (a + c, b - 0.03)], 2.4) for a, b, c in zip(rng.uniform(0.3, 1, 14), rng.uniform(0.76, 0.92, 14), rng.uniform(-0.04, 0.04, 14))]
    mix(img, "#061110", shape(lines=pipes))
    # The bridge, with its lamps.
    t = np.linspace(0, 1, 40)
    deck = [(0.27 + 0.33 * v, 0.7 - 0.09 * v) for v in t]
    for cx, top in [(0.355, 0.42), (0.505, 0.34)]:
        foot = 0.7 - 0.09 * (cx - 0.27) / 0.33
        mix(img, "#1a2224", shape([(cx - 0.007, 0.96), (cx - 0.005, top), (cx + 0.005, top), (cx + 0.007, 0.96)]))
        cab = [([(cx, top + 0.01), (cx + d, 0.7 - 0.09 * (cx + d - 0.27) / 0.33)], 1.0) for d in np.linspace(-0.075, 0.075, 13)]
        mix(img, "#1a2224", shape(lines=cab) * 0.8)
        glow(img, cx, top, 16, "#ffd98f", 0.9)
    mix(img, "#1a2224", line(deck, 5))
    for v in np.linspace(0.02, 0.98, 18):
        disc(img, 0.27 + 0.33 * v, 0.692 - 0.09 * v, 1.3, "#ffe7b0")
    mist(img, rng, 0.98, 0.07, "#2f9f84", 0.55, 360, 10)
    return img


def severed(rng):
    """A white corridor, a green floor, and nobody."""
    img = sky((0, "#eef3ee"), (1, "#e2ebe4"))
    vx, vy = 0.7, 0.5
    fx, fy = XX / w - vx, YY / h - vy
    ax, ay = np.abs(fx) * K * 0.62, np.abs(fy)
    end = 0.1
    side = ax > ay * 1.0
    depth = np.maximum(ax, ay)
    near = np.clip((depth - end) / 0.9, 0, 1)
    # Floor, ceiling and walls, each a flat tone that darkens away from the lamps.
    floor = (~side) & (fy > 0)
    roof = (~side) & (fy < 0)
    mix(img, "#7fae92", floor * 1.0)
    mix(img, "#5f9478", floor * (1 - near) * 0.6)
    mix(img, "#fafcf9", roof * 1.0)
    mix(img, "#dde8e0", side * 1.0)
    mix(img, "#f3f7f3", side * near * 0.9)
    # Panels of light overhead, evenly spaced in depth.
    z = 0.1 / np.maximum(depth, 1e-4)
    slot = ((np.log(np.maximum(depth, 0.02)) * -2.6) % 1.0)
    across = np.abs(fx) * K * 0.62 / np.maximum(ay, 1e-4)
    lamp = roof * (across < 0.5) * (slot < 0.6)
    mix(img, "#ffffff", lamp * 1.0)
    mix(img, "#c4d6ca", roof * ((np.abs(slot - 0.6) < 0.018) | (np.abs(across - 0.5) < 0.012)) * 0.9)
    # Doors down both sides.
    up = fy / np.maximum(ax, 1e-4)
    door = side * (slot > 0.28) * (slot < 0.66) * (up > -0.5)
    mix(img, "#b7ccbf", door * 0.95)
    mix(img, "#8fae9c", side * (np.abs(slot - 0.28) < 0.016) * (up > -0.5) * 0.9)
    mix(img, "#8fae9c", side * (np.abs(slot - 0.66) < 0.016) * (up > -0.5) * 0.9)
    mix(img, "#8fae9c", side * (np.abs(up + 0.5) < 0.012) * (slot > 0.28) * (slot < 0.66) * 0.9)
    mix(img, "#5f7f6d", side * (np.abs(slot - 0.6) < 0.012) * (np.abs(up - 0.16) < 0.05) * 1.0)
    # Skirting, and where the planes meet.
    mix(img, "#6f9680", side * (up > 0.93) * 0.8)
    mix(img, "#b9cdc0", (np.abs(ax - ay) < 0.004 + near * 0.006) * (depth > end) * 0.8)
    # The end of it: another corridor, crossing.
    wall = depth < end
    mix(img, "#cfdfd4", wall * 1.0)
    mix(img, "#f6faf6", wall * (np.abs(ax) < end * 0.42) * (fy > -end * 0.55) * 1.0)
    mix(img, "#6a9c80", wall * (fy > end * 0.78) * 1.0)
    mix(img, "#ffffff", np.exp(-((depth / 0.2) ** 2)) * 0.25)
    mix(img, "#ffffff", floor * np.exp(-((across / 0.34) ** 2)) * (slot < 0.6) * 0.28)
    # The left is left alone, for words.
    img2 = sky((0, "#f1f5f1"), (1, "#dfeae2"))
    a = np.clip((0.46 - XX / w) / 0.32, 0, 1)[..., None]
    a = a * a * (3 - 2 * a) * 0.86
    img[:] = img * (1 - a) + img2 * a
    return img


STORIES = dict(gargantua=gargantua, construct=construct, offworld=offworld, neotokyo=neotokyo, comet=comet, flowers=flowers, shadows=shadows, sevenstars=sevenstars, camphor=camphor, baker=baker, airtemple=airtemple, exchange=exchange, undercity=undercity, severed=severed)

if __name__ == "__main__":
    main(STORIES)
