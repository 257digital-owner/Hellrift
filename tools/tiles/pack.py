#!/usr/bin/env python3
"""Turns the painter's raw images into the files the game loads.

    python3 pack.py <raw dir> <assets>

Per region: NAME.jpg (colour), NAME.map.jpg (relief x, relief y, shine; half size) and
NAME.glow.jpg (what shines by itself). The effect atlas becomes fx.png (brightness and
cover) and noise.jpg.
"""
import os, sys
import numpy as np
from PIL import Image

raw, assets = sys.argv[1:3]
out = f"{assets}/tiles"
for d in (out, f"{assets}/fx"):
    os.makedirs(d, exist_ok=True)
total = 0
for n in ("hall", "crypt", "forge", "grotto", "shrine", "heath", "mire", "chalk", "cinder"):
    if not os.path.exists(f"{raw}/{n}.rgb"):
        continue
    col = np.fromfile(f"{raw}/{n}.rgb", np.uint8).reshape(1024, 1024, 3)
    nrm = np.fromfile(f"{raw}/{n}.nrm", np.uint8).reshape(1024, 1024, 3)
    glo = np.fromfile(f"{raw}/{n}.glo", np.uint8).reshape(1024, 1024)
    Image.fromarray(col).save(f"{out}/{n}.jpg", quality=87, subsampling=1, optimize=True)
    Image.fromarray(nrm).resize((512, 512), Image.BOX).save(f"{out}/{n}.map.jpg", quality=90, subsampling=0, optimize=True)
    Image.fromarray(glo).resize((512, 512), Image.BOX).save(f"{out}/{n}.glow.jpg", quality=88, optimize=True)
    size = [os.path.getsize(f"{out}/{n}{e}.jpg") for e in ("", ".map", ".glow")]
    total += sum(size)
    print(n, size)
print("total", total)
if not os.path.exists(f"{raw}/fx.la"):
    sys.exit()
la = np.fromfile(f"{raw}/fx.la", np.uint8).reshape(1024, 1024, 2)
Image.fromarray(la, "LA").save(f"{assets}/fx/fx.png", optimize=True)
noise = np.fromfile(f"{raw}/noise.rgb", np.uint8).reshape(256, 256, 3)
Image.fromarray(noise).save(f"{assets}/fx/noise.jpg", quality=94, subsampling=0)
