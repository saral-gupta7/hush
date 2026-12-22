"""Small crops of the paintings, for the theme pickers: the side where the subject is."""
import pathlib
from PIL import Image
art = pathlib.Path(__file__).parents[2] / "assets/art"
(art / "thumbs").mkdir(exist_ok=True)
FOCUS = {"wisteria": .62, "leafy": .7, "castle": .74, "notebook": .76, "arrakis": .66, "domain": .72, "hunter": .74, "walls": .64, "unit": .78, "ring": .8, "offworld": .62, "neotokyo": .68, "comet": .7, "sevenstars": .7, "baker": .64, "undercity": .62, "severed": .7}
for f in sorted(art.glob("*.jpg")):
    im = Image.open(f).convert("RGB")
    w, h = im.size
    wide = int(h * 2.6)
    x = int(min(max(w * FOCUS.get(f.stem, .76) - wide / 2, 0), w - wide))
    im.crop((x, 0, x + wide, h)).resize((260, 100), Image.LANCZOS).save(art / "thumbs" / f.name, quality=82, optimize=True)
