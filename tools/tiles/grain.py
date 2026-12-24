#!/usr/bin/env python3
"""Rock seen close up, for the shader to lay over every floor and wall: assets/fx/grain.jpg.

    python3 grain.py <assets>

It repeats without a seam. Red and green are which way the surface leans, blue how light it is, with
the pits and cracks dark. Everything is computed; no photographs are used.
"""
import sys
import cv2
import numpy as np

N = 1024
rng = np.random.default_rng(257)
fy, fx = np.meshgrid(np.fft.fftfreq(N) * N, np.fft.rfftfreq(N) * N, indexing="ij")
f = np.hypot(fx, fy)
f[0, 0] = 1


def noise(slope, low=0.0, high=1e9):
    """Noise without a seam, whose roughness falls with this slope between two sizes."""
    s = np.fft.rfft2(rng.standard_normal((N, N))) * f ** -slope
    s[(f < low) | (f > high)] = 0
    a = np.fft.irfft2(s, s=(N, N))
    return (a - a.mean()) / a.std()


def bend(a, dx, dy):
    y, x = np.mgrid[:N, :N].astype(np.float32)
    big = np.pad(a, 64, mode="wrap").astype(np.float32)
    return cv2.remap(big, x + 64 + np.clip(dx, -60, 60).astype(np.float32), y + 64 + np.clip(dy, -60, 60).astype(np.float32), cv2.INTER_CUBIC)


def cells(n):
    """How far to the nearest and the next of n scattered points, on a sheet that repeats."""
    p = rng.random((n, 2)) * N
    q = np.concatenate([p + [a, b] for a in (-N, 0, N) for b in (-N, 0, N)])
    q = q[((q > -160) & (q < N + 160)).all(1)]
    from scipy.spatial import cKDTree
    y, x = np.mgrid[:N, :N]
    d, _ = cKDTree(q).query(np.c_[y.ravel(), x.ravel()], k=2, workers=-1)
    return d[:, 0].reshape(N, N), d[:, 1].reshape(N, N)


wx, wy = noise(1.7, 2, 60) * 9, noise(1.7, 2, 60) * 9
body = bend(noise(1.55, 3), wx, wy)
# The faces rock breaks along: ridges where two slopes meet.
ridge = 1 - np.abs(bend(noise(1.75, 3, 180), wy, wx))
fine = noise(0.55, 90)
# Pits, a few large and many small, each with a soft lip.
near, _ = cells(420)
size = bend(noise(1.2, 2, 14), wx, wy) * 1.7 + 4.2
pit = np.clip(1 - near / np.clip(size, 0.6, 12), 0, 1) ** 0.7
near2, _ = cells(5200)
pit2 = np.clip(1 - near2 / 2.4, 0, 1)
# Hairline cracks along the borders of large broken pieces, here and there.
a, b = cells(46)
crack = bend(np.exp(-((b - a) / 1.5) ** 2), wx * 1.6, wy * 1.6) * np.clip(bend(noise(1.3, 1, 9), wx, wy) * 0.9 + 0.25, 0, 1)
high = body * 1.55 + ridge * 0.75 + fine * 0.26 - pit * 3.4 - pit2 * 0.85 - crack * 3.6

gx = (np.roll(high, -1, 1) - np.roll(high, 1, 1)) / 2
gy = (np.roll(high, -1, 0) - np.roll(high, 1, 0)) / 2
k = 1.15
length = np.sqrt((gx * k) ** 2 + (gy * k) ** 2 + 1)
stain = bend(noise(1.9, 1, 22), wx, wy)
# Hollows hold the dark: what lies below its surroundings.
wide = np.fft.irfft2(np.fft.rfft2(high) * np.exp(-(f / 42.0) ** 2), s=(N, N))
hollow = np.clip((wide - high) / 4.2, -0.6, 1.0)
light = 0.55 + 0.055 * body + 0.070 * stain + 0.050 * fine - 0.26 * hollow - 0.17 * pit - 0.24 * crack
out = np.dstack([light, 0.5 - 0.5 * gy * k / length, 0.5 - 0.5 * gx * k / length])
out = (np.clip(out, 0, 1) * 255).round().astype(np.uint8)
cv2.imwrite(f"{sys.argv[1]}/fx/grain.jpg", out, [cv2.IMWRITE_JPEG_QUALITY, 86, cv2.IMWRITE_JPEG_SAMPLING_FACTOR, cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444])
print("mean", out.reshape(-1, 3).mean(0), "spread", out.reshape(-1, 3).std(0))
