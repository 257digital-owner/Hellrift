"""The tavern's plank floor: colour, relief (normal x, y, gloss) and no glow, tiling at 1024 px."""
import pathlib
import numpy as np
from PIL import Image

N, WIDE = 1024, 64          # sheet size, width of a plank (two to a slab of 128 px)
out = pathlib.Path(__file__).resolve().parents[2] / "assets" / "tiles"
rng = np.random.default_rng(11)


def noise(sx, sy):
    """Tiling value noise with sx by sy cells."""
    g = rng.random((sy, sx))
    y, x = np.arange(N) * sy / N, np.arange(N) * sx / N
    iy, ix = y.astype(int), x.astype(int)
    fy, fx = (y - iy)[:, None], (x - ix)[None, :]
    a, b = g[np.ix_(iy, ix)], g[np.ix_(iy, (ix + 1) % sx)]
    c, d = g[np.ix_((iy + 1) % sy, ix)], g[np.ix_((iy + 1) % sy, (ix + 1) % sx)]
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy


col = np.zeros((N, N, 3))
relief = np.zeros((N, N, 3))
relief[...] = (0.5, 0.5, 0.30)
grain = noise(16, 256) * 0.6 + noise(48, 512) * 0.4
swirl = noise(24, 48)
tones = np.array([(150, 98, 56), (132, 84, 46), (162, 110, 64), (118, 74, 42)], float)
x = np.arange(N)
for row in range(N // WIDE):
    top = row * WIDE
    cuts = [int(rng.integers(0, N))]
    while True:
        nxt = cuts[-1] + int(rng.integers(260, 520))
        if nxt > cuts[0] + N - 200:
            break
        cuts.append(nxt)
    for i, a in enumerate(cuts):
        b = cuts[i + 1] if i + 1 < len(cuts) else cuts[0] + N
        xs = np.arange(a, b) % N
        tone = tones[rng.integers(len(tones))] * (0.9 + rng.random() * 0.2)
        ys = slice(top, top + WIDE)
        rings = np.sin((grain[ys][:, xs] * 26 + swirl[ys][:, xs] * 9)) * 0.5 + 0.5
        shade = 0.80 + 0.22 * rings + 0.16 * (grain[ys][:, xs] - 0.5)
        col[np.ix_(np.arange(top, top + WIDE), xs)] = tone[None, None, :] * shade[..., None]
        # Rounded ends with a nail either side.
        for end, side in ((a, 1), (b - 1, -1)):
            col[ys, end % N] *= 0.35
            relief[ys, (end + side) % N, 0] = 0.5 - side * 0.22
            relief[ys, (end + side * 2) % N, 0] = 0.5 - side * 0.12
            for ny in (top + 14, top + WIDE - 15):
                yy, xx = np.mgrid[-4:5, -4:5]
                disc = yy * yy + xx * xx <= 14
                col[ny + yy[disc], (end + side * 12 + xx[disc]) % N] = (46, 36, 32)
                relief[ny + yy[disc], (end + side * 12 + xx[disc]) % N] = np.stack(
                    [0.5 + xx[disc] * 0.07, 0.5 + yy[disc] * 0.07, np.full(disc.sum(), 0.6)], 1)
    col[top:top + 2] *= 0.30
    col[top + 2] *= 0.70
    relief[top + 1:top + 4, :, 1] = 0.30
    relief[top + WIDE - 3:top + WIDE, :, 1] = 0.70

stain = noise(6, 6)
col *= (0.82 + 0.30 * stain)[..., None]
Image.fromarray(np.clip(col, 0, 255).astype(np.uint8)).save(out / "boards.jpg", quality=88)
Image.fromarray((np.clip(relief, 0, 1) * 255).astype(np.uint8)).resize((512, 512), Image.BOX).save(out / "boards.map.jpg", quality=90)
