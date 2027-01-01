"""Short silent films of the real app, one for each thing the site describes.

    cargo build --features scenes && python Scripts/clips.py [--strip] [clip ...]     (needs Pillow, NumPy, SciPy and ffmpeg)

The app draws every frame from a list of key presses and drags. Only the pointer and the window's three
buttons are added here, since a window drawn off screen has neither. The keys go to web/clips.js, to be shown under the film.
"""
import json, math, os, pathlib, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parents[1]
WORK = ROOT / ".build/site"
OUT = ROOT / "web/clips"
APP = ROOT / "target/debug/hush"
W, H, FPS, SCALE = 1440, 900, 60, 1.25
THEME = "vague"
SIGNS = {"cmd": "⌘", "shift": "⇧", "Escape": "esc", "Enter": "↵", "Tab": "tab", "ArrowRight": "→", "ArrowLeft": "←", "ArrowDown": "↓", "ArrowUp": "↑"}
PICTURES = {"river": ("railway", 0.5), "field": ("camphor", 1), "coast": ("flowers", 1)}


def pictures():
    """The app's own paintings at full size, to stand in for photos."""
    folder = WORK / "pics"
    folder.mkdir(parents=True, exist_ok=True)
    code = ("import os,sys;os.environ['HUSH_ART_HEIGHT']='1012';sys.path.insert(0,'Scripts/art');"
            "import numpy as np;from PIL import Image;import fiction,stories;n,a,x,out=sys.argv[1:];"
            "im=Image.fromarray(np.clip({**fiction.SCENES,**stories.STORIES}[a](np.random.default_rng(sum(map(ord,a)))),0,255).astype(np.uint8));"
            "im=im.resize((1800,1012),Image.LANCZOS);x=int(282*float(x));im.crop((x,0,x+1518,1012)).save(out,quality=93)")
    runs = [subprocess.Popen([sys.executable, "-c", code, n, a, str(x), str(folder / f"{n}.jpg")], cwd=ROOT)
            for n, (a, x) in PICTURES.items() if not (folder / f"{n}.jpg").exists()]
    assert all(r.wait() == 0 for r in runs)


class Clip:
    def __init__(self, name, scene, start=(900, 760), wide=W):
        # A narrower window is filmed closer, for small type.
        self.size, self.scale = (wide, wide * H // W), SCALE * W / wide
        start = tuple(v * wide / W for v in start)
        self.name, self.scene = name, scene
        self.events, self.keys, self.t = [], [], 0.0
        self.path = [(0.0, start)]  # where the pointer is, eased between
        self.shown = []  # when it can be seen

    def run(self, *args):
        with tempfile.NamedTemporaryFile("w", suffix=".json") as f:
            json.dump(sorted(self.events, key=lambda e: e["t"]), f)
            f.flush()
            env = {**os.environ, "HUSH_SCENE_THEME": THEME, "HUSH_SCENE_PICTURES": str(WORK / "pics")}
            r = subprocess.run([str(a) for a in (APP, "--scene", self.scene[1:] if self.scene[0] == "=" else f"shot-{self.scene}", "--size", "{}x{}".format(*self.size), "--script", f.name, *args)],
                               env=env, capture_output=True, text=True)
            assert r.returncode == 0, (self.name, r.stderr[-600:])

    def where(self, key):
        """The middle of an element right now, by its key or the start of it."""
        with tempfile.TemporaryDirectory() as d:
            self.run("--frames", max(1, round(self.t * FPS)), "--fps", FPS, "--every", 100000, "--scale", 0.25,
                     "--strip", f"{d}/s.png", "--tree", f"{d}/t.json", "--tree-at", self.t)
            found = []
            for e in json.load(open(f"{d}/t.0.json"))["elements"]:
                k = e["path"].split("/")[-1]
                if k == key or key.endswith("*") and k.startswith(key[:-1]):
                    found.append(e["rect"])
        assert found, (self.name, key, "isn't there")
        x, y, w, h = found[0]
        return x + w / 2, y + h / 2

    def wait(self, s):
        self.t += s
        return self

    def key(self, name, *mods, show=None, after=0.45):
        e = {"t": round(self.t, 4), "type": "key", "name": name, "mods": list(mods)}
        if name == "space":
            e = {"t": e["t"], "type": "type", "text": " "}
        self.events.append({**e, **{m: True for m in mods}})
        sign = "".join(SIGNS[m] + " " for m in ("shift", "cmd") if m in mods) + SIGNS.get(name, name.upper() if mods else name)
        self.keys.append([round(self.t, 2), show or sign])
        return self.wait(after)

    def press(self, letters, after=0.45):
        for c in letters:
            self.key("space" if c == " " else c.lower() if c.isalpha() else c, *(["shift"] if c.isupper() or c in "<>" else []), show="space" if c == " " else c, after=after)
        return self

    def type(self, text, every=0.055):
        for i, c in enumerate(text):
            # A hand is never quite even.
            gap = every * (0.8 + (i * 7 % 5) * 0.1) + (0.12 if c in ".,\n" else 0)
            if c == "\n":
                self.events.append({"t": round(self.t, 4), "type": "key", "name": "Enter"})
            else:
                self.events.append({"t": round(self.t, 4), "type": "type", "text": c})
            self.t += gap
        return self

    def move(self, to, dur=0.6):
        """Bring the pointer to an element or a point."""
        to = self.where(to) if isinstance(to, str) else to
        x, y = self.path[-1][1]
        if not self.shown or self.shown[-1][1] is not None:
            self.shown.append([self.t, None])
        self.path.append((self.t, (x, y)))
        n = max(2, round(dur * 30))
        for i in range(1, n + 1):
            f = i / n
            f = f * f * (3 - 2 * f)
            self.events.append({"t": round(self.t + dur * i / n, 4), "type": "move", "x": x + (to[0] - x) * f, "y": y + (to[1] - y) * f})
        self.t += dur
        self.path.append((self.t, to))
        return self.wait(0.12)

    def click(self, after=0.5):
        x, y = self.path[-1][1]
        self.events.append({"t": round(self.t, 4), "type": "tap", "x": x, "y": y})
        return self.wait(after)

    def drag(self, dx, dy, dur=1.0, after=0.5):
        x, y = self.path[-1][1]
        self.events.append({"t": round(self.t, 4), "type": "drag", "x": x, "y": y, "dx": dx, "dy": dy, "dur": dur})
        self.path.append((self.t, (x, y)))
        self.t += dur
        self.path.append((self.t, (x + dx, y + dy)))
        return self.wait(after)

    def draw(self, points, dur=1.2, after=0.5):
        """Hold the button down and go through some points, as a hand with a pen does."""
        self.move(points[0], 0.5)
        x, y = points[0]
        self.events.append({"t": round(self.t, 4), "type": "down", "x": x, "y": y})
        for i, (x, y) in enumerate(points[1:], 1):
            t = self.t + dur * i / (len(points) - 1)
            self.events.append({"t": round(t, 4), "type": "move", "x": x, "y": y})
            self.path.append((t, (x, y)))
        self.t += dur
        self.events.append({"t": round(self.t + 0.03, 4), "type": "up", "x": x, "y": y})
        return self.wait(after)

    def away(self):
        self.shown[-1][1] = self.t
        return self

    def at(self, t):
        for (a, p), (b, q) in zip(self.path, self.path[1:]):
            if a <= t <= b and b > a:
                f = (t - a) / (b - a)
                f = f * f * (3 - 2 * f)
                return p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f
        return next((p for a, p in reversed(self.path) if a <= t), self.path[0][1])

    def film(self, strip):
        frames = round(self.t * FPS)
        if strip:
            return self.run("--frames", frames, "--fps", FPS, "--scale", 0.5, "--every", max(1, frames // 11), "--cols", 4, "--strip", WORK / f"{self.name}.png")
        with tempfile.TemporaryDirectory() as d:
            raw = f"{d}/raw.mp4"
            self.run("--frames", frames, "--fps", FPS, "--scale", self.scale, "--crf", 8, "--video", raw)
            lines = []
            for i in range(frames):
                t = i / FPS
                seen = any(a <= t and (b is None or t < b) for a, b in self.shown)
                x, y = self.at(t) if seen else (-99, -99)
                lines.append(f"{max(0, t - 0.004):.4f} overlay@hand x {x * self.scale:.1f}, overlay@hand y {y * self.scale:.1f};")
            pathlib.Path(f"{d}/p.txt").write_text("\n".join(lines))
            lights(self.scale).save(f"{d}/lights.png")
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", raw, "-i", WORK / "pointer.png", "-i", f"{d}/lights.png", "-filter_complex",
                            f"[0][2]overlay=0:0[w];[w]sendcmd=f={d}/p.txt[v];[v][1]overlay@hand=x=-99:y=-99,format=yuv420p,"
                            # The recording comes out a step dark. On the site the page has the window's own colour, so it would show.
                            "lutyuv=y=val+1", "-r", "60", "-an", "-c:v", "libx264",
                            "-preset", "slow", "-crf", "25", "-movflags", "+faststart", OUT / f"{self.name}.mp4"], check=True)
            from PIL import Image
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", OUT / f"{self.name}.mp4", "-frames:v", "1", f"{d}/f.png"], check=True)
            Image.open(f"{d}/f.png").convert("RGB").save(OUT / f"{self.name}.webp", quality=76, method=6)


def pointer():
    from PIL import Image, ImageDraw
    k = 8
    im = Image.new("RGBA", (22 * k, 32 * k))
    d = ImageDraw.Draw(im)
    shape = [(1.5, 1.5), (1.5, 23), (6.6, 18.4), (10, 26.6), (13.6, 25.1), (10.2, 17.1), (17.2, 16.8)]
    shape = [(x * k, y * k) for x, y in shape]
    d.polygon(shape, fill=(12, 12, 14, 255))
    d.line(shape + shape[:2], fill=(255, 255, 255, 255), width=int(1.9 * k), joint="curve")
    im.resize((22, 32), Image.LANCZOS).save(WORK / "pointer.png")


def lights(scale=SCALE):
    """The window's buttons, where src/main.rs puts them."""
    from PIL import Image, ImageDraw
    k = 8
    im = Image.new("RGBA", (round(90 * scale) * k, round(44 * scale) * k))
    d = ImageDraw.Draw(im)
    for i, tone in enumerate(("#ff5f57", "#febc2e", "#28c840")):
        x, y, r = (18 + 7 + 23 * i) * scale * k, 22 * scale * k, 7 * scale * k
        d.ellipse((x - r, y - r, x + r, y + r), fill=tone)
    return im.resize((im.width // k, im.height // k), Image.LANCZOS)


def lit(im):
    im = im.convert("RGB")
    im.paste(lights(), (0, 0), lights())
    return im


def home(c):
    c.wait(1.6).press("jjjj", 0.7).wait(0.5).press("kkkk", 0.35).wait(1.2)


def write(c):
    c.wait(0.5).type("# A day by the sea\n\n").type("The **first ferry** is at six.\n\n").type("- [ ] Pack the camera\nBuy two peaches\nForget the time").wait(0.4)
    c.key("Enter", "cmd").wait(1.8)


def code(c):
    c.wait(0.6).move("code-*", 0.8).wait(0.3).click().wait(1.9)


def edges(c, at):
    """The four sides of a picture that is on the page now."""
    x, y = c.where(f"corner-{at}-0")
    r, b = c.where(f"corner-{at}-3")
    return x, y, r, b


RIVER = len("# Three days away\n\nThe line runs along the water.\n\n")


def size(c):
    c.wait(0.6)
    x, y, r, b = edges(c, RIVER)
    c.move((r, b), 0.8).drag(210, 140, 1.2, 0.4).drag(-90, -60, 0.9, 0.5)
    x, y, r, b = edges(c, RIVER)
    c.move(((x + r) / 2, (y + b) / 2), 0.5).drag(110, 4, 1.0, 1.0).away()
    c.press(">", 0.7).press("<<", 0.7).wait(0.8)


def crop(c):
    c.wait(0.6).press("c", 0.8)
    c.move("crop-at-1-1", 0.7).drag(-170, -90, 1.1, 0.4).move("crop-frame", 0.5).drag(70, 50, 0.9, 0.5).away()
    c.key("Enter", after=1.8)


def beside(c):
    c.wait(0.6)
    first = edges(c, RIVER)
    field = RIVER + len("![The river|320](river.jpg)\n\n")
    x, y, r, b = edges(c, field)
    from_ = ((x + r) / 2, (y + b) / 2)
    c.move(from_, 0.8)
    c.drag(first[2] - 60 - from_[0], (first[1] + first[3]) / 2 - from_[1], 1.4, 0.8)
    c.move("gap-*", 0.6).drag(90, 0, 0.9, 0.3).drag(-150, 0, 1.0, 1.4)


def turn(c):
    c.wait(0.7).press("rr", 0.8).press("rr", 0.6).press("f", 0.9).press("f", 1.2)


K = (H - 116) / 564  # how large a picture stands when it is marked up


def mark(c):
    c.wait(0.6).press("m", 0.9)
    x, y = c.where("mark-sheet")
    c.move((x + 124 * K, y - 78 * K), 0.7).drag(-106 * K, 97 * K, 1.0, 0.4)
    c.press("2", 0.4).move((x + 157 * K, y + 71 * K), 0.6).drag(186 * K, 106 * K, 0.9, 0.4)
    c.press("4", 0.4).move((x - 208 * K, y - 18 * K), 0.7).drag(122 * K, 76 * K, 0.9, 0.6).away()
    c.key("Enter", after=2.0)


def words(c):
    c.wait(0.6).press("m", 0.9)
    x, y = c.where("mark-sheet")
    c.press("t", 0.5).type("our stop", 0.11).wait(0.4).key("Enter", after=0.5).press("p", 0.5)
    # Once around the island and a little more.
    turns = (0.4 + i * 0.13 for i in range(54))
    ring = [(x + K * (65 * math.cos(a) * (1 + a / 90) - 26), y + K * (38 * math.sin(a) * (1 + a / 70) + 36)) for a in turns]
    c.draw(ring, 1.7, 0.5).away().wait(0.3)
    c.key("Enter", after=2.0)


def hush(c):
    c.wait(1.3).key(".", "cmd", after=1.7)
    for _ in range(3):
        c.press("jj", 0.16).wait(1.1)
    c.press("kk", 0.16).wait(1.0).key(".", "cmd", after=1.4)


def table(c):
    c.wait(1.1).press("jjj", 0.4).wait(0.3).press("jj", 0.4).wait(1.6).press("kk", 0.45).press("jj", 0.45).wait(1.4)


def tidy(c):
    c.wait(1.6).key("i", "shift", "cmd", after=1.8).press("j", 0.3).press("j", 2.0)


def launch(c):
    c.wait(0.8).key("0", "cmd", after=0.9)
    c.key("ArrowDown", after=0.35).key("ArrowDown", after=0.35).key("ArrowDown", after=0.6)
    c.type("ferry", 0.15).wait(0.6).key("Enter", after=1.7)


def large(c):
    c.wait(0.7).press(" ", 1.2).key("ArrowRight", after=1.2).key("ArrowRight", after=1.2).key("Escape", after=1.3)


def compact(c):
    c.wait(1.0).press("c", 1.3).press("jjj", 0.35).wait(0.5).press("c", 1.4)


def pick(c):
    c.wait(0.7).press("v", 0.7).press("   ", 0.45).wait(0.3).press("d", 1.6).key("Escape", after=0.7).key("Escape", after=0.9)


def find(c):
    c.wait(0.8).key("k", "cmd", after=0.6).type("ferry", 0.17).wait(0.8).key("Enter", after=1.9)


def here(c):
    c.wait(0.8).key("o", "cmd", after=0.8).type("tok", 0.18).wait(0.6).key("Enter", after=1.4).key("o", "cmd", after=0.7).key("Enter", after=1.6)


def folders(c):
    c.wait(0.8).press("f", 0.9).type("tra", 0.16).wait(0.5).key("Enter", after=1.1).key("Escape", after=0.8)
    c.move("path-here", 0.7).click(0.8).move("trash-Reading", 0.8).wait(1.3).away().key("Escape", after=0.9)


def split(c):
    c.wait(0.7).key("d", "cmd", after=0.6).type("ferry", 0.12).wait(0.3).key("Enter", after=1.2)
    c.key("d", "shift", "cmd", after=0.6).type("tok", 0.14).wait(0.3).key("Enter", after=1.8)


def vim(c):
    c.wait(0.6).press("jj", 0.3).press("www", 0.28).press("ciw", 0.22).type("water", 0.09).wait(0.3).key("Escape", after=0.5)
    c.press("jj", 0.3).press("dd", 0.24).wait(0.6).press("u", 0.8).press("gg", 0.2).wait(1.0)


def place(c):
    c.wait(0.8).key("n", "cmd", after=0.9).type("tr", 0.2).wait(0.5).key("Tab", show="tab", after=0.7)
    c.type("Things to pack", 0.07).wait(0.4).key("Enter", after=0.9).type("The small camera, ", 0.07).type("and nothing else.", 0.07).wait(1.6)


def numbers(c):
    c.wait(0.7).press(":", 0.25).type("set nu", 0.12).wait(0.5).key("Enter", after=1.0).press("jjj", 0.4).press("kk", 0.4).wait(0.5)
    c.press(":", 0.25).type("set nonu", 0.1).wait(0.3).key("Enter", after=1.4)


def edge(c):
    c.wait(0.8).key("b", "shift", "cmd", after=1.1).press("eeeee", 0.95).key("Escape", after=1.4)


def keymap(c):
    c.wait(0.8).key(",", "cmd", after=0.8).move("section-5", 0.7).click(0.6).move("keymap-new", 0.6).click(0.7).away()
    c.key("j", "shift", "cmd", after=1.1).type("ferry", 0.15).wait(0.8).key("Enter", after=2.0)
    c.key("j", "shift", "cmd", after=2.0)


CLIPS = {"keymap": (keymap, "vim", 960), "place": (place, "home"), "numbers": (numbers, "vim"), "edge": (edge, "=edge-fade"), "home": (home, "home"), "write": (write, "write"), "code": (code, "code"),
         "size": (size, "size"), "crop": (crop, "note"), "beside": (beside, "row"),
         "turn": (turn, "size"), "mark": (mark, "note"), "words": (words, "note"), "large": (large, "all"),
         "compact": (compact, "home"), "pick": (pick, "home"),
         "find": (find, "home"), "here": (here, "note"),
         "folders": (folders, "home"),
         "split": (split, "vim"), "vim": (vim, "vim"),
         "table": (table, "table"), "tidy": (tidy, "messy"), "launch": (launch, "vim"), "hush": (hush, "hush")}


def make(name):
    script, scene, *wide = CLIPS[name]
    c = Clip(name, scene, wide=wide[0] if wide else W)
    script(c)
    c.film("--strip" in sys.argv)
    return name, {"long": round(c.t, 2), "keys": c.keys}


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    pictures()
    pointer()
    names = [a for a in sys.argv[1:] if a[0] != "-"] or list(CLIPS)
    with ThreadPoolExecutor(3) as pool:
        done = dict(pool.map(make, names))
    kept = WORK / "clips.json"
    known = json.loads(kept.read_text()) if kept.exists() else {}
    known = {n: {**known, **done}[n] for n in CLIPS if n in {**known, **done}}
    kept.write_text(json.dumps(known))
    if "--strip" not in sys.argv:
        rows = ",\n".join(f"  {n}: {json.dumps(v, ensure_ascii=False)}" for n, v in known.items())
        (ROOT / "web/clips.js").write_text(f"// Written by Scripts/clips.py: how long each film is, and the keys pressed in it.\nconst CLIPS = {{\n{rows}\n}};\n")
        print(sum(f.stat().st_size for f in OUT.iterdir()) // 1024, "KB")
