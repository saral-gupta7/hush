"""Lift the land out of the two Fuji illustrations, so the app can paint its own sky behind it.

    uv run --with numpy --with scipy --with pillow Scripts/art/layers.py

Both pictures are the same drawing in different light. Writes assets/art/fuji-land.png:
red is where the land is, green how near it is (far 0, near 255), blue the snow.
"""

import pathlib

import numpy as np
from PIL import Image
from scipy.ndimage import binary_closing, gaussian_filter, label, median_filter

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE.parents[1] / "assets/art/fuji-land.png"


def load(name):
    return np.asarray(Image.open(HERE / name).convert("RGB"), np.float32) / 255


def biggest(mask):
    """The mask without its stray specks."""
    parts, n = label(mask)
    if n == 0:
        return mask
    sizes = np.bincount(parts.ravel())
    sizes[0] = 0
    return sizes[parts] > 400


dawn, dusk = load("fuji-dawn.png"), load("fuji-dusk.png")
h, w, _ = dawn.shape
flat = np.stack([median_filter(dawn[..., i], 3) for i in range(3)], -1)
night = np.stack([median_filter(dusk[..., i], 3) for i in range(3)], -1)
light = flat @ [0.3, 0.59, 0.11]
y, x = np.mgrid[0:h, 0:w] / np.array([h, w]).reshape(2, 1, 1)

# Land is darker than any sky and never warm. The sun is warm, the birds float free of it.
warm = flat[..., 0] - flat[..., 2]
land = (light < 0.72) & (warm < 0.06)
land = biggest(binary_closing(np.pad(land, 4, mode="edge"), iterations=2)[4:-4, 4:-4])
# Everything under the skyline is land, through to the misty bottom.
first = np.where(land.any(0), land.argmax(0), h)
under = np.arange(h)[:, None] >= first[None]
# Snow is the pale cap of the mountain, bounded by its own box.
cap = (x > 0.30) & (x < 0.48) & (y > 0.17) & (y < 0.31)
violet = night[..., 2] * 0.5 + night[..., 0] * 0.5
snow = biggest(cap & (violet > 0.56) & (night[..., 2] > 0.52) & (light < 0.985) & (night[..., 0] - night[..., 2] < 0.35))
land = land | snow
first = np.where(land.any(0), land.argmax(0), h)
land = np.arange(h)[:, None] >= first[None]

# Nearness comes from the dusk picture, where each ridge is darker than the one behind it.
dark = night @ [0.3, 0.59, 0.11]
near = 1 - np.clip((dark - 0.075) / (0.36 - 0.075), 0, 1)
near[snow] = 0.1
near = np.where(land, near, 0)

soft = lambda m: np.clip(gaussian_filter(m.astype(np.float32), 0.6), 0, 1)
out = np.stack([soft(land), gaussian_filter(near, 0.35), soft(snow)], -1)
Image.fromarray((out * 255 + 0.5).astype(np.uint8)).save(OUT, optimize=True)
print(OUT.name, w, h, OUT.stat().st_size // 1024, "KB", "land", round(land.mean(), 3), "snow", int(snow.sum()))
