"""Paint the skies over Fuji once, so the app never has to: a whole day for every classic theme, and
each hour on a dark page and a pale one. Needs Pillow. Run from the top of the repository."""
import io, json, subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from PIL import Image

ART = Path("assets/art")
land = Image.open(ART / "fuji-land.png").convert("RGBA")
land.thumbnail((1800, 600), Image.LANCZOS)
W, H = land.size
subprocess.run(["cargo", "build", "-q", "--release", "-p", "sky", "--example", "bake"], check=True)


def bake(job):
    path, quality, size, *args = job
    out = subprocess.run(["target/release/examples/bake", str(W), str(H), *args],
                         input=land.tobytes(), capture_output=True, check=True).stdout
    path.parent.mkdir(exist_ok=True)
    Image.frombytes("RGBA", size, out).convert("RGB").save(
        path, quality=quality, subsampling=0, optimize=True)


jobs = []
for t in json.load(open("assets/themes.json")):
    if not t.get("of"):
        c = t["colors"][0].lstrip("#")
        pale = sum(int(c[i:i + 2], 16) for i in (0, 2, 4)) > 384
        jobs.append((ART / "day" / f"{t['id']}.jpg", 90, (W, H), "day", str(int(pale)), c))
for pale, name in enumerate(["dark", "pale"]):
    for h in range(24):
        jobs.append((ART / "hour" / f"{name}-{h}.jpg", 84, (W // 2, H // 2), "hour", str(pale), str(h)))
with ThreadPoolExecutor(6) as pool:
    list(pool.map(bake, jobs))
