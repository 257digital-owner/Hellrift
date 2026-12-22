#!/usr/bin/env python3
"""Packs every one-frame prop into a single sheet.

    python3 props.py <raw dir> <assets/sprites>

Writes props.jpg (colour), props.a.png (cover) and props.idx: for each prop, in the order of
NAMES, x, y, w, h as u16 and the offset of its top-left corner from its foot as i16.
"""
import os, struct, sys
import numpy as np
from PIL import Image

NAMES = ("column statue tomb bones rack brazier barrel crate urn chest gate shrine archway pillar candelabra bookshelf skullpile "
         "sarcophagus obelisk anvil crucible boiler mushrooms stalagmite crystals fern bloodfont candles lamp").split()
raw, out = sys.argv[1:3]
SIZE, PAD = 1024, 3
items = []
for n in NAMES:
    d = open(f"{raw}/{n}.raw", "rb").read()
    W, H, ax, ay = struct.unpack("<4i", d[:16])
    im = np.frombuffer(d[32:], np.uint8).reshape(H, W, 4)
    a = im[..., 3] > 8
    ys, xs = np.nonzero(a.any(1))[0], np.nonzero(a.any(0))[0]
    assert xs[0] > 0 and ys[0] > 0 and xs[-1] < W - 1 and ys[-1] < H - 1, f"{n} is cut off by its frame"
    l, t, r, b = xs[0], ys[0], xs[-1] + 1, ys[-1] + 1
    items.append((n, im[t:b, l:r], l - ax, t - ay))
sheet = np.zeros((SIZE, SIZE, 4), np.uint8)  # trimmed to what is used below
place, x, y, row = {}, PAD, PAD, 0
for n, im, *_ in sorted(items, key=lambda i: -i[1].shape[0]):
    h, w = im.shape[:2]
    if x + w + PAD > SIZE:
        x, y, row = PAD, y + row + PAD, 0
    assert y + h + PAD <= SIZE, "the props do not fit"
    sheet[y:y + h, x:x + w] = im
    place[n] = (x, y, w, h)
    x, row = x + w + PAD, max(row, h)
sheet = sheet[:y + row + PAD]
# Spread colour outwards under the see-through part, so JPEG leaves no dark fringe.
rgb, a = sheet[..., :3].astype(np.float32), (sheet[..., 3] > 0).astype(np.float32)[..., None]
col, wgt = rgb * a, a.copy()
for _ in range(12):
    c = sum(np.roll(col, s, ax) for s in (1, -1) for ax in (0, 1)); w = sum(np.roll(wgt, s, ax) for s in (1, -1) for ax in (0, 1))
    new = (wgt == 0) & (w > 0)
    col, wgt = np.where(new, c / np.maximum(w, 1), col), np.where(new, 1, wgt)
Image.fromarray(np.clip(col, 0, 255).astype(np.uint8)).save(f"{out}/props.jpg", quality=90, subsampling=0, optimize=True)
Image.fromarray(sheet[..., 3]).save(f"{out}/props.a.png", optimize=True)
with open(f"{out}/props.idx", "wb") as f:
    for n, im, ox, oy in items:
        f.write(struct.pack("<4H2h", *place[n], ox, oy))
print("props", y + row, [os.path.getsize(f"{out}/props{e}") for e in (".jpg", ".a.png", ".idx")])
