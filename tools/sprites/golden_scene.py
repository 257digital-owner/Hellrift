"""Paints the two pictures of the Golden Mask's scene as drawn animation: flat tones, ink lines, a painted sky.
Usage: python3 -I golden_scene.py <repo root>"""
import os
import sys
import cv2
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import golden_mask as G
from solid import noise

W, H = 1600, 900
rgb = lambda s: np.array([int(s[i:i + 2], 16) for i in (0, 2, 4)]) / 255.
soft = lambda a, s: cv2.GaussianBlur(a.astype(np.float32), (0, 0), s)
Y, X = np.mgrid[:H, :W].astype(np.float32)


def mix(a, b, k):
    return a + (b - a) * np.asarray(k)[..., None]


def step(a, at, wide=.02):
    return np.clip((a - at) / wide + .5, 0, 1)


def figure(mid, tall, turn, lift, w, h, key):
    """The figure in three flat tones to each material, with ink where it folds or ends."""
    xs, ys = np.meshgrid((np.arange(w) + .5 - w / 2) * tall / h, mid - (np.arange(h) + .5 - h / 2) * tall / h)
    cy, sy, cp, sp = np.cos(turn), np.sin(turn), np.cos(lift), np.sin(lift)

    def place(a, b, c):
        b = b - mid
        y, z = b * cp + c * sp + mid, -b * sp + c * cp
        return a * cy + z * sy, y, -a * sy + z * cy

    depth, live = np.full(xs.shape, 1.2), np.ones(xs.shape, bool)
    for _ in range(140):
        i = np.nonzero(live)
        if not len(i[0]):
            break
        d = G.world(place(xs[i], ys[i], depth[i]))[0].min(0)
        depth[i] -= np.clip(d * .62, .0005, .2)
        live[i] = (d > .0010) & (depth[i] > -1.0)
    hit = depth > -.95
    P = place(xs, ys, depth)
    all_, holes = G.world(P)
    mat = all_.argmin(0)
    f = lambda q: G.world(q)[0].min(0)
    e = .004
    N = np.stack([f([P[j] + e * (i == j) for j in range(3)]) - f([P[j] - e * (i == j) for j in range(3)]) for i in range(3)])
    N /= np.linalg.norm(N, axis=0) + 1e-9
    occ = np.ones(xs.shape)
    for s in (.05, .12, .24):
        occ -= .32 * np.clip(s - f([P[j] + N[j] * s for j in range(3)]), 0, None) / s
    k = np.array(key, float)
    k = k / np.linalg.norm(k)
    k = np.array([k[0] * cy + k[2] * sy, k[1], -k[0] * sy + k[2] * cy])
    lit = np.tensordot(k, N, 1)
    s, t = np.ones(xs.shape), .04
    for _ in range(12):
        s = np.minimum(s, 10 * f([P[j] + N[j] * .01 + k[j] * t for j in range(3)]) / t)
        t += .07
    lit = soft(np.minimum(lit, np.clip(s, 0, 1) * 1.2 - .1), w / 700)
    tones = {G.CLOTH: ("0c2a24", "17573a", "2f9156"), G.LEATHER: ("1d1218", "3d2523", "6b4030"), G.GOLD: ("7a3d14", "e09a22", "ffe07a"),
             G.DARK: ("0a0812", "0a0812", "0a0812"), G.GLOVE: ("150e14", "33201f", "5b3a2e")}
    out = np.zeros(xs.shape + (3,))
    for m, (a, b, c) in tones.items():
        cuts = (.02, .50) if m == G.GOLD else (.08, .72)
        col = mix(mix(rgb(a) * np.ones(out.shape), rgb(b), step(lit, cuts[0], .035)), rgb(c), step(lit, cuts[1], .035))
        on = mat == m
        out[on] = col[on]
    out *= (.62 + .38 * step(occ, .45, .25))[..., None]
    view = np.array([0 * cy + cp * sy, sp, cp * cy])
    face = np.clip(np.tensordot(view, N, 1), 0, 1)
    # Light from the gate behind catches his edge.
    out = mix(out, rgb("ffd98a"), step(1 - face, .74, .06) * (N[1] > -.2) * (mat != G.DARK) * .85)
    gleam = step(np.tensordot(np.array([-.35, .50, .79]), N, 1), .985, .008) * (mat == G.GOLD)
    out = mix(out, rgb("fffbe6"), gleam)
    # The mouth is open on a dark red, or it would look like hair on his lip.
    mouth = holes & (P[1] < 1.72)
    out[holes] = rgb("120a14")
    out[mouth] = rgb("6e1a22")
    # Ink: where the depth jumps, the surface turns sharply or one thing meets another.
    dz = np.where(hit, depth, -1.5).astype(np.float32)
    jump = np.abs(cv2.Laplacian(dz, cv2.CV_32F, ksize=3)) > tall * .011
    turned = sum(np.abs(cv2.Laplacian(N[i].astype(np.float32), cv2.CV_32F, ksize=3)) for i in range(3)) > 1.7
    seams = cv2.morphologyEx((np.where(holes, 10, mat) + 30 * ~hit).astype(np.uint8), cv2.MORPH_GRADIENT, np.ones((3, 3))) > 0
    within = cv2.erode(holes.astype(np.uint8), np.ones((3, 3))) > 0
    ink = soft(cv2.dilate(((jump | seams | turned & (mat == G.GOLD)) & ~within).astype(np.float32), cv2.getStructuringElement(2, (3, 3))), .8)
    out = mix(out, rgb("0b0714"), np.clip(ink * 1.15, 0, 1))
    a = np.clip(soft(cv2.dilate(hit.astype(np.float32), np.ones((3, 3))), .7), 0, 1)
    return out, a


def clouds(seed, high, wide):
    r = np.random.default_rng(seed)
    out = np.zeros((H, W), np.float32)
    for _ in range(46):
        x, y, a = r.uniform(-100, W + 100), high + r.normal() * wide, r.uniform(40, 190)
        for _ in range(7):
            cv2.ellipse(out, (int(x + r.normal() * a), int(y + r.normal() * a * .10)), (int(a * r.uniform(.4, .9)), int(a * r.uniform(.08, .20))), 0, 0, 360, 1., -1)
    return soft(out, 1.6)


def sky(low, mid, high):
    t = Y / H
    base = mix(mix(rgb(high) * np.ones((H, W, 3)), rgb(mid), np.clip(t / .42, 0, 1)), rgb(low), np.clip((t - .30) / .38, 0, 1))
    base = mix(base, rgb("6f3f78"), clouds(3, 190, 60) * .55)
    base = mix(base, rgb("f0915a"), clouds(8, 360, 46) * .50)
    r = np.random.default_rng(2)
    for _ in range(150):
        x, y = int(r.uniform(0, W)), int(r.uniform(0, 260))
        cv2.circle(base, (x, y), 1, tuple(rgb("fff2d8") * r.uniform(.5, 1)), -1, cv2.LINE_AA)
    return base


def lay(out, col, mask):
    return mix(out, col if isinstance(col, np.ndarray) and col.ndim == 3 else rgb(col), np.clip(mask, 0, 1))


def dust(out, n, seed, box):
    r = np.random.default_rng(seed)
    m = np.zeros((H, W), np.float32)
    for _ in range(n):
        x, y, s = r.uniform(box[0], box[1]), r.uniform(box[2], box[3]), r.choice([1, 2, 2, 3, 4])
        a = r.uniform(-.5, .1)
        cv2.line(m, (int(x), int(y)), (int(x + s * 5 * np.cos(a)), int(y + s * 5 * np.sin(a))), 1., int(s), cv2.LINE_AA)
    return np.clip(lay(out, "ffe28c", m) + soft(m, 9)[..., None] * rgb("ffb63a") * .9, 0, 1)


def gate(out, cx, foot, r, glow=("fff3c0", "ffc648", "c9741c"), metal=("5a2a12", "c98420", "ffdf7c")):
    """A great round-headed gate of metal with light standing in it."""
    top = foot - r * 1.55
    d = np.where(Y < top, np.hypot(X - cx, Y - top), np.maximum(np.abs(X - cx), 0))
    inside = (d < r * .74) & (Y < foot)
    rays = .5 + .5 * np.sin(np.arctan2(Y - (top + r * .5), X - cx) * 22)
    q = np.hypot((X - cx) / r, (Y - (top + r * .55)) / (r * 1.5))
    light = mix(mix(rgb(glow[0]) * np.ones((H, W, 3)), rgb(glow[1]), step(q + .05 * rays, .42, .10)), rgb(glow[2]), step(q + .08 * rays, .78, .10))
    halo = np.exp(-np.hypot((X - cx) / (r * 1.7), (Y - top - r * .5) / (r * 1.9)) ** 2 * 1.2)
    out = np.clip(out + (halo * .75)[..., None] * rgb(glow[1]), 0, 1)
    out = lay(out, light, soft(inside, .8))
    frame = (d >= r * .74) & (d < r) & (Y < foot)
    band = (d - r * .74) / (r * .26)
    side = np.where(Y < top, (cx - X) / r * .5 + (top - Y) / r * .5, (cx - X) / r)
    col = mix(mix(rgb(metal[0]) * np.ones((H, W, 3)), rgb(metal[1]), step(side + .55 * np.sin(band * np.pi), .30, .05)), rgb(metal[2]), step(np.sin(band * np.pi) + .25 * side, .97, .04))
    along = np.where(Y < top, np.arctan2(X - cx, top - Y) * r, np.sign(X - cx) * (r * np.pi / 2 + (Y - top)))
    stud = np.hypot((along + r * .11) % (r * .22) - r * .11, (band - .5) * r * .26) < r * .040
    col = mix(col, rgb(metal[2]), soft(stud, .8))
    out = lay(out, col, soft(frame, .8))
    ink = (np.abs(d - r) < r * .008 + 1.2) | (np.abs(d - r * .74) < r * .008 + 1.2) | (np.abs(np.hypot((along + r * .11) % (r * .22) - r * .11, (band - .5) * r * .26) - r * .040) < 1.3) & frame
    return lay(out, "160a12", soft(ink & (Y < foot), .7))


def ground(out, at, near, far, seed, light=None):
    r = np.random.default_rng(seed)
    edge = at + 6 * np.sin(X / 90) + 3 * np.sin(X / 23)
    m = Y > edge
    t = np.clip((Y - at) / (H - at), 0, 1)
    col = mix(rgb(far) * np.ones((H, W, 3)), rgb(near), t ** .7)
    if light is not None:
        beam = np.exp(-((X - light) / (90 + 520 * t)) ** 2) * (1 - t * .75)
        col = mix(col, rgb("f3a83c"), beam * .75)
    out = lay(out, col, soft(m, .8))
    lines = np.zeros((H, W), np.float32)
    for _ in range(170):
        y = at + (H - at) * r.uniform(.02, 1) ** 1.5
        k = (y - at) / (H - at)
        x, long = r.uniform(0, W), 14 + 150 * k * r.uniform(.4, 1)
        cv2.line(lines, (int(x), int(y)), (int(x + long), int(y + r.normal() * 3 * k)), 1., 1 + int(2 * k), cv2.LINE_AA)
    return lay(out, "0e0816", lines * m * .55)


def put(out, fig, x, y):
    c, a = fig
    h, w = a.shape
    x0, y0, x1, y1 = max(x, 0), max(y, 0), min(x + w, W), min(y + h, H)
    s = (slice(y0 - y, y1 - y), slice(x0 - x, x1 - x))
    out = out.copy()
    out[y0:y1, x0:x1] = mix(out[y0:y1, x0:x1], c[s], a[s])
    return out


def town(out, at):
    """Lastlight on its rise, with lamps in the windows and its new gate alight."""
    r = np.random.default_rng(9)
    for row, (tone, base) in enumerate([("3b2550", at - 26), ("251638", at)]):
        for x in np.arange(850 - 20 * row, 1640, 52):
            x = x + r.uniform(-14, 14)
            if row and abs(x - 1230) < 105:
                continue
            w, h, peak = r.uniform(26, 44), r.uniform(50, 125) * (1.15 - .25 * row), r.uniform(26, 62)
            p = np.array([(x - w, base + 40), (x - w, base - h), (x, base - h - peak), (x + w, base - h), (x + w, base + 40)], np.int32)
            m = np.zeros((H, W), np.float32)
            cv2.fillPoly(m, [p], 1., cv2.LINE_AA)
            out = lay(out, tone, m)
            for _ in range(3):
                a, b = int(x + r.uniform(-w * .6, w * .6)), int(base - r.uniform(12, h * .9))
                m = np.zeros((H, W), np.float32)
                cv2.rectangle(m, (a - 3, b - 5), (a + 3, b + 5), 1., -1)
                out = np.clip(lay(out, "ffd27a", m) + soft(m, 9)[..., None] * rgb("ff9a3c") * 1.3, 0, 1)
    return gate(out, 1230, at + 8, 66, ("f2ffe0", "8cf07a", "2c9a52"), ("3a1c14", "b27a24", "ffdf7c"))


def finish(out, name, root):
    v = 1 - .45 * np.clip(np.hypot((X - W / 2) / (W * .62), (Y - H / 2) / (H * .72)) - .55, 0, 1)
    out = np.clip(out * v[..., None], 0, 1)
    cv2.imwrite(f"{root}/assets/scenes/{name}.jpg", (cv2.resize(out.astype(np.float32), (1280, 720), interpolation=cv2.INTER_AREA)[..., ::-1] * 255).astype(np.uint8), [cv2.IMWRITE_JPEG_QUALITY, 88])


def main():
    root = sys.argv[1]
    out = sky("ffb867", "8d4a7d", "241643")
    out = ground(gate(out, 1010, 655, 250), 640, "150c22", "53304a", 4, 1010)
    out = put(out, figure(1.05, 2.30, .42, .06, 620, 800, (.75, .55, .55)), 230, 62)
    finish(dust(out, 120, 5, (300, 1500, 60, 780)), "golden_gate", root)

    out = ground(town(sky("f7a765", "7a3f7c", "1d1440"), 560), 575, "130b20", "40264a", 7)
    out = put(out, figure(1.58, 1.28, .26, .02, 900, 900, (.55, .60, .75)), -60, 0)
    finish(dust(out, 90, 6, (500, 1590, 80, 820)), "golden_mask", root)


if __name__ == "__main__":
    main()
