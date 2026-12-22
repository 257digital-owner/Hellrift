"""Packs the renderer's raw frames into one trimmed PNG sheet and a small index per character.
Usage: python3 pack.py <raw folder> <assets folder> [masks]
With "masks", the raw frames say which part of the hero each pixel belongs to, and
are laid out like the sheet that is already there."""
import glob, os, struct, sys
import numpy as np
from PIL import Image

src, out = sys.argv[1:3]
masks = len(sys.argv) > 3
os.makedirs(out, exist_ok=True)
SHAPE = {"imp": (1, 8, 5, 1, 5), "ghoul": (1, 8, 5, 1, 5), "skeleton": (1, 8, 5, 1, 5), "brute": (1, 8, 5, 1, 5), "guardian": (1, 6, 5, 1, 5)}
for n, steps in dict(barbarian=3, wizard=1, monk=3, necromancer=1, hunter=1, crusader=3).items():
    SHAPE[n] = SHAPE[n + "2"] = (4, 8, 5, steps, 4)
PAD = 2


def quantise(rgba):
    """At most 256 colours with alpha: clusters found on a sample, then dithered lightly."""
    px = rgba.reshape(-1, 4).astype(np.float32)
    solid = px[:, 3] > 0
    data = px[solid].copy()
    data[:, 3] *= 0.8
    rng = np.random.default_rng(1)
    sample = data[rng.choice(len(data), min(40000, len(data)), replace=False)]
    cent = sample[rng.choice(len(sample), 255, replace=False)]
    near = lambda d, c: np.concatenate([((x[:, None] - c[None]) ** 2).sum(2).argmin(1) for x in np.array_split(d, len(d) // 8000 + 1)])
    for _ in range(14):
        k = near(sample, cent)
        for i in range(255):
            m = sample[k == i]
            cent[i] = m.mean(0) if len(m) else sample[rng.integers(len(sample))]
    idx = np.full(len(px), 255, np.uint8)
    idx[solid] = near(data + rng.uniform(-3, 3, data.shape).astype(np.float32), cent)
    pal = np.zeros((256, 4), np.uint8)
    pal[:255] = np.clip(cent / [1, 1, 1, 0.8], 0, 255)
    return idx.reshape(rgba.shape[:2]), pal


for path in sorted(glob.glob(f"{src}/*.raw")):
    name = os.path.basename(path)[:-4]
    with open(path, "rb") as f:
        W, H, ax, ay, dirs, nf, ppu, _ = struct.unpack("<8i", f.read(32))
        frames = np.frombuffer(f.read(), np.uint8).reshape(dirs * nf, H, W, 4)
    if masks:
        index = open(f"{out}/{name}.idx", "rb").read()
        sheet = np.zeros(Image.open(f"{out}/{name}.png").size[::-1], np.uint8)
        for i, fr in enumerate(frames):
            x, y, w, h, left, top = struct.unpack_from("<4H2h", index, 16 + 12 * i)
            sheet[y:y + h, x:x + w] = fr[ay + top:ay + top + h, ax + left:ax + left + w, 0]
        Image.fromarray(sheet).save(f"{out}/{name}.mask.png")
        print(name, "mask", os.path.getsize(f"{out}/{name}.mask.png") // 1024, "KB")
        continue
    boxes = []
    for fr in frames:
        a = fr[..., 3] > 8
        ys, xs = np.nonzero(a.any(1))[0], np.nonzero(a.any(0))[0]
        boxes.append((xs[0], ys[0], xs[-1] + 1, ys[-1] + 1))
        assert xs[0] > 0 and ys[0] > 0 and xs[-1] < W - 1 and ys[-1] < H - 1, f"{name} is cut off by its frame"
    width = 2048 if len(frames) > 1 else 256
    order = sorted(range(len(frames)), key=lambda i: boxes[i][1] - boxes[i][3])
    x = y = PAD; row = 0; place = {}
    for i in order:
        w, h = boxes[i][2] - boxes[i][0], boxes[i][3] - boxes[i][1]
        if x + w + PAD > width:
            x, y, row = PAD, y + row + PAD, 0
        place[i] = (x, y); x += w + PAD; row = max(row, h)
    sheet = np.zeros((y + row + PAD, width, 4), np.uint8)
    idle, walk, atk, steps, death = SHAPE.get(name, (1, 0, 0, 0, 0))
    assert idle + walk + atk * steps + death == nf
    index = struct.pack("<8H", dirs, idle, walk, atk, steps, death, ppu, len(frames))
    for i, (l, t, r, b) in enumerate(boxes):
        px, py = place[i]
        sheet[py:py + b - t, px:px + r - l] = frames[i][t:b, l:r]
        index += struct.pack("<4H2h", px, py, r - l, b - t, l - ax, t - ay)
    idx, pal = quantise(sheet)
    im = Image.fromarray(idx, "P"); im.putpalette(pal[:, :3].tobytes())
    im.save(f"{out}/{name}.png", transparency=pal[:, 3].tobytes())
    open(f"{out}/{name}.idx", "wb").write(index)
    print(name, sheet.shape[1::-1], os.path.getsize(f"{out}/{name}.png") // 1024, "KB")
