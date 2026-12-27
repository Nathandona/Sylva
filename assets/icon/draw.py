"""Draws the icon of the game: the hero's hat, its sapling and a gourd light, in voxels.
Run: python3 assets/icon/draw.py (needs Pillow). Colours are those of old_forest.ron."""
from pathlib import Path
from PIL import Image, ImageDraw
import random, re

HERE = Path(__file__).parent
PALETTE = dict(re.findall(r'(\w+): "(#\w{6})"', (HERE / "../biomes/old_forest.ron").read_text().split("palette")[1]))
SIDE, UNIT = 2048, 62  # Drawn large, then made smaller. UNIT is half the width of a voxel.
random.seed(5)

def rgb(name): return tuple(int(PALETTE[name][i:i + 2], 16) for i in (1, 3, 5))
def mix(a, b, t): return tuple(round(x + (y - x) * t) for x, y in zip(a, b))

voxels = {}
def disc(cx, cy, z, r, name, hollow=-1.0):
    for x in range(-14, 15):
        for y in range(-14, 15):
            d = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5
            if hollow <= d <= r: voxels[x, y, z] = name
def cloud(cx, cy, z, sizes):
    for i, r in enumerate(sizes):
        disc(cx, cy, z + i, r, "leaf_dark" if i == 0 else "leaf_light" if i == len(sizes) - 1 else "leaf_mid")

# The hat: steep steps of straw, over a fringe of leaves of uneven length.
for x in range(-9, 10):
    for y in range(-9, 10):
        d = (x * x + y * y) ** 0.5
        if 6.4 <= d <= 7.7:
            for z in range(-random.choice((0, 0, 1)), 1): voxels[x, y, z] = random.choice(("leaf_mid", "leaf_mid", "leaf_dark"))
for z, r in enumerate((6.6, 5.7, 4.5, 3.3, 2.2)):
    disc(0, 0, z + 1, r, "ochre")
disc(0, 0, 4, 3.3, "cinnabar", 2.2)
# The sapling: a trunk that leans one way, then the other, and three clouds of needles.
for v in [(0, 0, 6), (0, 0, 7), (0, 1, 8), (0, 1, 9), (0, 1, 10), (-1, 1, 11), (-1, 1, 12), (1, 0, 9), (2, -1, 9), (3, -2, 10)]: voxels[v] = "bark_dark"
cloud(-1, 1, 12, (3.7, 4.3, 3.2, 1.5))
cloud(4, -3, 10, (2.3, 1.5))
# The light that hangs from its branch.
gourd = [(5, -3, 9, "bark_dark")] + [(5 + i, -3 + j, 7 - k, "cinnabar") for i in (0, 1) for j in (0, 1) for k in (0, 1)] + [(5, -3, 8, "glow")]
for x, y, z, name in gourd: voxels[x, y, z] = name

def screen(x, y, z):
    return SIDE * 0.5 + (x - y) * UNIT, SIDE * 0.735 + (x + y) * UNIT * 0.5 - z * UNIT * 1.08

image = Image.new("RGBA", (SIDE, SIDE))
draw = ImageDraw.Draw(image)
light, ink = (255, 246, 214), rgb("ink")
for x, y, z in sorted(voxels, key=lambda v: (v[0] + v[1] + v[2], v[2])):
    name = voxels[x, y, z]
    colour = mix(rgb(name), light if random.random() > 0.5 else ink, random.random() * 0.07)
    p = lambda i, j, k: screen(x + i, y + j, z + k)
    solid = lambda i, j, k: (x + i, y + j, z + k) in voxels
    lit = name == "glow"
    def face(corners, tint, much):
        draw.polygon([p(*c) for c in corners], fill=colour if lit else mix(colour, tint, much))
    if not solid(0, 0, 1):
        # In the shade of the tree, or beside a higher step.
        shade = 0.30 if any(solid(0, 0, k) for k in range(2, 9)) else 0.13 if solid(-1, 0, 1) or solid(0, -1, 1) else 0
        face([(0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)], ink if shade else light, shade * 0.7 or 0.32)
    if not solid(0, 1, 0): face([(0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)], ink, 0.10 + 0.10 * solid(0, 1, -1))
    if not solid(1, 0, 0): face([(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)], ink, 0.34 + 0.10 * solid(1, 0, -1))

# As large as it can be, in the middle.
image = image.crop(image.getbbox())
side = int(max(image.size) * 1.04)
icon = Image.new("RGBA", (side, side))
icon.paste(image, ((side - image.width) // 2, (side - image.height) // 2))
for size in (512, 256, 128, 64, 48, 32, 16):
    icon.resize((size, size), Image.LANCZOS).save(HERE / f"sylva-{size}.png")
icon.resize((256, 256), Image.LANCZOS).save(HERE / "sylva.ico", sizes=[(s, s) for s in (256, 128, 64, 48, 32, 16)])
