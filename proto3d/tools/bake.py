"""Lays the game's own painted surfaces out as tiling pictures for the 3D prototype.

Run from the repository root:  python3 -I proto3d/tools/bake.py
"""
import cv2
import numpy as np

TILES, OUT = "assets/tiles/", "proto3d/art/"
rng = np.random.default_rng(257)
color = cv2.imread(TILES + "hall.jpg")
relief = cv2.imread(TILES + "hall.map.jpg")
glow = cv2.imread(TILES + "hall.glow.jpg", 0)


def bigger(im, k, sharp=0.6):
    """Enlarged, with the edges tightened and a fine grain, since a 3D camera comes much closer."""
    im = cv2.resize(im, None, fx=k, fy=k, interpolation=cv2.INTER_CUBIC)
    im = cv2.addWeighted(im, 1 + sharp, cv2.GaussianBlur(im, (0, 0), 2.0 * k / 2), -sharp, 0)
    grain = cv2.GaussianBlur(rng.normal(0, 1, im.shape[:2]).astype(np.float32), (0, 0), 0.8) * 9
    return np.clip(im.astype(np.float32) * (1 + grain[..., None] / 128), 0, 255).astype(np.uint8)


def sign(axis):
    """Which way the relief's red (axis 1) and green (axis 0) channels point: a surface that rises
    along the axis leans against it."""
    g = cv2.GaussianBlur(cv2.cvtColor(color, cv2.COLOR_BGR2GRAY), (0, 0), 2)
    g = cv2.resize(g, (512, 512), interpolation=cv2.INTER_AREA).astype(np.float32)
    rise = np.gradient(g, axis=axis)[200:320]
    lean = relief[200:320, :, 2 if axis == 1 else 1].astype(np.float32) - 128
    return -1.0 if (rise * lean).mean() > 0 else 1.0


SX, SY = sign(1), sign(0)
print("relief signs", SX, SY)


def normals(rg):
    """x to the right and y down the picture, as a normal map with green up."""
    x, y = rg[..., 0], rg[..., 1]
    z = np.sqrt(np.clip(1 - x * x - y * y, 0.05, 1))
    n = np.dstack([x, -y, z])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    return np.clip(n[..., ::-1] * 127.5 + 128, 0, 255).astype(np.uint8)


vec = np.dstack([SX * (relief[..., 2].astype(np.float32) - 128) / 127, SY * (relief[..., 1].astype(np.float32) - 128) / 127])

# The floor: eight slabs by eight, picked and turned as the game does it.
N, S = 8, 128
floor = np.zeros((N * S, N * S, 3), np.uint8)
bump = np.zeros((N * S // 2, N * S // 2, 2), np.float32)
for y in range(N):
    for x in range(N):
        k = rng.integers(0, 10) if rng.random() < 0.82 else rng.integers(10, 16)
        u, v, t = int(k % 8) * S, 384 + int(k // 8) * S, int(rng.integers(0, 4))
        floor[y * S:(y + 1) * S, x * S:(x + 1) * S] = np.rot90(color[v:v + S, u:u + S], t)
        h = S // 2
        q = vec[v // 2:v // 2 + h, u // 2:u // 2 + h]
        q = np.rot90(q, t).copy()
        for _ in range(t):
            q = np.dstack([q[..., 1], -q[..., 0]])
        bump[y * h:(y + 1) * h, x * h:(x + 1) * h] = q
cv2.imwrite(OUT + "floor.jpg", bigger(floor, 2), [1, 84])
cv2.imwrite(OUT + "floor_normal.jpg", normals(cv2.resize(bump, None, fx=2, fy=2, interpolation=cv2.INTER_CUBIC)), [1, 88])

# One stretch of wall, its relief, and the light of its windows.
wall = color[0:256]
cv2.imwrite(OUT + "wall.jpg", bigger(wall, 2), [1, 86])
cv2.imwrite(OUT + "wall_normal.jpg", normals(cv2.resize(vec[0:128], None, fx=2, fy=2, interpolation=cv2.INTER_CUBIC)), [1, 88])
m = cv2.resize(glow[0:128], (1024, 256), interpolation=cv2.INTER_CUBIC).astype(np.float32)[..., None] / 255
cv2.imwrite(OUT + "wall_glow.jpg", (wall * m).astype(np.uint8), [1, 88])

# The great circle, its light, and the carpet.
circle = color[640:1024, 0:384]
cv2.imwrite(OUT + "circle.jpg", bigger(circle, 2), [1, 88])
m = cv2.resize(glow[320:512, 0:192], (384, 384), interpolation=cv2.INTER_CUBIC).astype(np.float32)[..., None] / 255
cv2.imwrite(OUT + "circle_glow.jpg", (circle * m).astype(np.uint8), [1, 88])
cv2.imwrite(OUT + "carpet.jpg", bigger(color[290:380], 2)[:, :1024], [1, 86])
cv2.imwrite(OUT + "planks.jpg", cv2.imread(TILES + "boards.jpg"), [1, 82])

# A night sky all the way round, with far spires along the horizon.
W, H = 2048, 1024
sky = np.zeros((H, W, 3), np.float32)
up = np.clip(1 - np.arange(H) / (H / 2), 0, 1)[:, None]
for c, (low, high) in enumerate([(96, 34), (26, 9), (74, 18)]):
    sky[..., c] = low * (1 - up) ** 2.2 + high * (1 - (1 - up) ** 2.2)


def cloud(scale):
    n = cv2.resize(rng.random((max(2, int(H / scale)), int(W / scale))).astype(np.float32), (W, H), interpolation=cv2.INTER_CUBIC)
    ramp = np.linspace(0, 1, 256)[None, :]
    n[:, -256:] = n[:, -256:] * (1 - ramp) + n[:, :256][:, ::-1] * ramp
    return n


mist = np.clip(cloud(300) * 0.5 + cloud(130) * 0.3 + cloud(60) * 0.2 - 0.42, 0, 1) * 3
sky += mist[..., None] * np.array([62, 16, 52], np.float32) * (0.35 + 0.65 * (1 - up))[..., None]
for _ in range(900):
    x, y, b = rng.integers(2, W - 2), int(rng.random() ** 0.8 * H * 0.46), 60 + 195 * rng.random() ** 3
    cv2.circle(sky, (int(x), y), 1 if b > 190 else 0, (b, b * 0.88, b * 0.92), -1, cv2.LINE_AA)
far = np.zeros((H, W), np.float32)
for depth, tone in [(0, 0.55), (1, 1.0)]:
    x = 0
    while x < W:
        w, h = int(rng.integers(14, 60)), int(rng.integers(8, 34) if rng.random() < 0.7 else rng.integers(40, 105))
        base = H // 2 + 12
        points = [(x, base), (x, base - h), (x + w // 2, base - h - (w if h > 40 else 6)), (x + w, base - h), (x + w, base)]
        cv2.fillPoly(far, [np.array(points, np.int32)], tone, cv2.LINE_AA)
        x += w - 4
far[H // 2 + 10:] = 1
sky = sky * (1 - far[..., None]) + np.array([30, 10, 22], np.float32) * far[..., None]
cv2.imwrite(OUT + "sky.jpg", np.clip(sky, 0, 255).astype(np.uint8), [1, 85])
