"""Everything the site shows: large paintings, and the real app drawn in each of its themes.

    cargo build && python Scripts/site.py [theme ...]     (needs Pillow, NumPy and SciPy)
"""
import json, os, pathlib, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parents[1]
WEB = ROOT / "web"
THEMES = ["comet", "flowers", "gargantua", "railway", "camphor", "airtemple",
          "undercity", "wisteria", "offworld", "winter", "bebop", "construct"]
# What is photographed: the scene, the window's size and its scale.
SHOTS = {
    "home": ("library", "1180x720", 1.75),
    "note": ("editor", "1180x720", 1.75),
    "page": ("alone", "1180x720", 1.75),
    "split": ("choosing", "880x600", 1.6),
    "find": ("inside", "880x600", 1.6),
}


def paint(name):
    """The app's own painting, kept at the size it is painted at."""
    sys.path.insert(0, str(ROOT / "Scripts/art"))
    import numpy as np
    from PIL import Image
    import fiction, stories

    rng = np.random.default_rng(sum(map(ord, name)))
    img = {**fiction.SCENES, **stories.STORIES}[name](rng)
    im = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8))
    size = (2880, round(2880 * im.height / im.width))
    im = np.asarray(im.resize(size, Image.LANCZOS), np.float32)
    im = im + rng.standard_normal((size[1], size[0], 1)) * 2.0
    im = Image.fromarray(np.clip(im, 0, 255).astype(np.uint8))
    im.save(WEB / f"art/{name}.webp", quality=74, method=6)


def sky(name):
    """The colour along the top of a painting, which the page carries on upwards."""
    import numpy as np
    from PIL import Image

    top = np.asarray(Image.open(WEB / f"art/{name}.webp").convert("RGB"))[:60, :900].reshape(-1, 3)
    return "#%02x%02x%02x" % tuple(int(v) for v in np.median(top, 0))


def shoot(name):
    from PIL import Image

    env = {**os.environ, "HUSH_SCENE_THEME": name}
    with tempfile.TemporaryDirectory() as d:
        for shot, (scene, size, scale) in SHOTS.items():
            png = f"{d}/{shot}.png"
            subprocess.run([ROOT / "target/debug/hush", "--scene", scene, "--size", size, "--scale", str(scale),
                            "--settle", "--snap", png], env=env, check=True, capture_output=True)
            Image.open(png).convert("RGB").save(WEB / f"app/{name}-{shot}.webp", quality=80, method=6)
    thumb = Image.open(ROOT / f"assets/art/thumbs/{name}.jpg")
    thumb.save(WEB / f"art/{name}-s.webp", quality=80, method=6)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--paint"]:
        paint(sys.argv[2])
        sys.exit()
    names = sys.argv[1:] or THEMES
    for folder in ("art", "app"):
        (WEB / folder).mkdir(exist_ok=True)
    with ThreadPoolExecutor(4) as pool:
        jobs = [pool.submit(subprocess.run, [sys.executable, __file__, "--paint", n], check=True) for n in names]
        jobs += [pool.submit(shoot, n) for n in names]
        for j in jobs:
            j.result()
    known = {t["id"]: t for t in json.loads((ROOT / "assets/themes.json").read_text())}
    keep = [{k: known[n][k] for k in ("id", "name", "light", "weather", "colors")} | {"sky": sky(n)} for n in THEMES]
    rows = ",\n".join("  " + json.dumps(t, ensure_ascii=False) for t in keep)
    (WEB / "themes.js").write_text(f"// Written by Scripts/site.py.\nconst THEMES = [\n{rows}\n];\n")
    print(sum(f.stat().st_size for d in ("art", "app") for f in (WEB / d).iterdir()) // 1024, "KB")
