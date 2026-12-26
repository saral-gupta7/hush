"""Everything the site shows: small paintings, and the real app drawn in each of its themes.

    cargo build --features scenes && python Scripts/site.py [theme ...]     (needs Pillow, NumPy and SciPy)
"""
import json, os, pathlib, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parents[1]
WEB = ROOT / "web"
THEMES = ["vague", "wisteria", "gargantua", "comet", "flowers", "railway", "camphor", "airtemple",
          "offworld", "winter", "bebop", "construct"]
# What is photographed. Scripts/clips.py films the rest.
SHOTS = {"home": "shot-home", "page": "shot-page"}


def paint(name):
    """The app's own painting, drawn taller to fill a screen."""
    os.environ["HUSH_ART_HEIGHT"] = "1012"
    sys.path.insert(0, str(ROOT / "Scripts/art"))
    import numpy as np
    from PIL import Image
    import fiction, stories

    if name == "vague":
        im = Image.open(ROOT / "assets/art/day/vague.jpg").crop((228, 0, 975, 420))
        return im.resize((240, 135), Image.LANCZOS).save(WEB / f"art/{name}.webp", quality=80, method=6)
    rng = np.random.default_rng(sum(map(ord, name)))
    img = {**fiction.SCENES, **stories.STORIES}[name](rng)
    im = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8))
    im.resize((240, 135), Image.LANCZOS).save(WEB / f"art/{name}.webp", quality=80, method=6)


def shoot(name):
    from PIL import Image
    from clips import lit

    env = {**os.environ, "HUSH_SCENE_THEME": name}
    with tempfile.TemporaryDirectory() as d:
        for shot, scene in SHOTS.items():
            png = f"{d}/{shot}.png"
            subprocess.run([ROOT / "target/debug/hush", "--scene", scene, "--size", "1440x900", "--scale", "1.25",
                            "--settle", "--snap", png], env=env, check=True, capture_output=True)
            im = Image.open(png)
            (lit(im) if shot == "home" else im.convert("RGB")).save(WEB / f"app/{name}-{shot}.webp", quality=74, method=6)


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
    keep = [{"id": n, "name": known[n]["name"], "light": known[n]["light"], "page": known[n]["colors"][0]} for n in THEMES]
    rows = ",\n".join("  " + json.dumps(t, ensure_ascii=False) for t in keep)
    (WEB / "themes.js").write_text(f"// Written by Scripts/site.py.\nconst THEMES = [\n{rows}\n];\n")
    print(sum(f.stat().st_size for d in ("art", "app") for f in (WEB / d).iterdir()) // 1024, "KB")
