"""Draws solids given as distances: a figure is a function from places to how far each of its materials is."""
import cv2
import numpy as np


def smin(a, b, k):
    h = np.clip(.5 + .5 * (b - a) / k, 0, 1)
    return b + (a - b) * h - k * h * (1 - h)


def length(*v):
    return np.sqrt(sum(a * a for a in v))


def ellipsoid(p, c, r):
    q = [(p[i] - c[i]) / r[i] for i in range(3)]
    k = length(*q)
    return k * (k - 1) / np.maximum(length(*[q[i] / r[i] for i in range(3)]), 1e-6)


def cone(p, a, b, ra, rb):
    a, b = np.array(a, float), np.array(b, float)
    d = b - a
    t = np.clip(sum((p[i] - a[i]) * d[i] for i in range(3)) / (d @ d), 0, 1)
    return length(*[p[i] - a[i] - d[i] * t for i in range(3)]) - (ra + (rb - ra) * t)


def noise(shape, scale, seed):
    r = np.random.default_rng(seed)
    out = np.zeros(shape, np.float32)
    for o in range(4):
        s = max(2, int(scale / 2 ** o))
        small = r.random((shape[0] // s + 2, shape[1] // s + 2)).astype(np.float32)
        out += cv2.resize(small, (shape[1], shape[0]), interpolation=cv2.INTER_CUBIC) / 2 ** o
    return out / 1.875 - .5


def render(world, paint, w, h, turn=-.20, mid=1.03, tall=2.24, lift=.10, key=(-.62, .75, .85), glare=1.0, rim=1.0, follow=False):
    """The picture and what is covered. `paint` gives each place its colour, how deep its dents are, how it
    shines, and what of it is gold."""
    X, Y = np.meshgrid((np.arange(w) + .5 - w / 2) * tall / h, mid - (np.arange(h) + .5 - h / 2) * tall / h)
    cy, sy, cp, sp = np.cos(turn), np.sin(turn), np.cos(lift), np.sin(lift)

    def place(a, b, c):               # from the picture to the figure
        b, c = b - mid, c
        y, z = b * cp + c * sp + mid, -b * sp + c * cp
        return a * cy + z * sy, y, -a * sy + z * cy

    depth = np.full(X.shape, 1.2)
    live = np.ones(X.shape, bool)
    for _ in range(150):
        i = np.nonzero(live)
        if not len(i[0]):
            break
        d = world(place(X[i], Y[i], depth[i]))[0].min(0)
        depth[i] -= np.clip(d * .62, .0004, .2)
        live[i] = (d > .0009) & (depth[i] > -1.0)
    hit = depth > -.95
    P = place(X, Y, depth)
    all_, extra = world(P)
    mat = all_.argmin(0)
    e = .0035
    f = lambda q: world(q)[0].min(0)
    N = np.stack([f([P[j] + e * (i == j) for j in range(3)]) - f([P[j] - e * (i == j) for j in range(3)]) for i in range(3)])
    N /= np.linalg.norm(N, axis=0) + 1e-9
    # Creases, weave and dents too fine to model, as slopes on the surface.
    fine = cv2.GaussianBlur(noise(X.shape, w / 28, 5), (0, 0), 1.2) + .9 * noise(X.shape, w / 9, 6)
    crease = cv2.GaussianBlur(np.random.default_rng(4).random((h, w)).astype(np.float32), (0, 0), sigmaX=w / 210, sigmaY=w / 26)
    crease = (crease - crease.mean()) / crease.std()
    grain, blotch = noise(X.shape, w / 40, 1), noise(X.shape, w / 6, 2)
    base, deep, folds, wet, gild = paint(P, mat, extra, grain, blotch)
    bump = (fine * w * .016 + crease * w * .0021 * folds) * deep
    gy, gx = np.gradient(cv2.GaussianBlur(bump.astype(np.float32), (0, 0), .8))
    N[0] -= gx * cy; N[2] += gx * sy; N[1] += gy
    N /= np.linalg.norm(N, axis=0) + 1e-9
    occ = np.ones(X.shape)
    for s in (.03, .07, .15, .28):
        occ -= .42 * np.clip(s - f([P[j] + N[j] * s for j in range(3)]), 0, None) / s * .55
    occ = np.clip(occ, .10, 1)

    def shade(way, soft=9):
        way = np.array(way, float)
        if follow:                    # the lamps stand by the painter, not by the figure
            way = np.array([way[0] * cy + way[2] * sy, way[1], -way[0] * sy + way[2] * cy])
        way /= np.linalg.norm(way)
        s, t = np.ones(X.shape), .03
        for _ in range(16):
            d = f([P[j] + N[j] * .008 + way[j] * t for j in range(3)])
            s = np.minimum(s, soft * d / t)
            t += .055
        return way, np.clip(s, 0, 1)

    key, sk = shade(key)
    back, sr = shade((.85, .45, -.55))
    view = np.array(place(0., mid, 1.)) - np.array(place(0., mid, 0.))
    dot = lambda a: np.tensordot(a, N, 1)
    kd, rd = np.clip(dot(key), 0, 1) * sk, rim * np.clip(dot(back), 0, 1) * (.35 + .65 * sr)
    sky = .5 + .5 * N[1]
    half = (key + view) / np.linalg.norm(key + view)
    spec = np.clip(dot(half), 0, 1)
    edge = (1 - np.clip(dot(view), 0, 1)) ** 3
    c = base * (kd[..., None] * np.array([3.3, 2.7, 2.0]) + (sky * occ ** 1.5)[..., None] * np.array([.30, .36, .50]) + rd[..., None] * np.array([1.6, 1.3, 2.6]))
    c += (edge * occ * .05 * folds)[..., None] * np.array([.5, .8, .6]) + ((spec ** 24) * sk * .10 * wet)[..., None]
    # Gold gives back what is round it: a warm lamp, a dark ground and a violet sky.
    R = 2 * dot(view) * N - view[:, None, None]
    up, side = R[1], -.62 * R[0] + .5 * R[2]
    room = .10 + .95 * np.clip(up, 0, 1) ** 1.3 + 2.3 * np.clip(side, 0, 1) ** 5 * (.3 + .7 * sk) + .35 * np.clip(R[0], 0, 1) ** 4
    gold = np.array([1.0, .62, .20]) * (room * (.35 + .65 * occ) + .55 * kd)[..., None] * (1 + .35 * grain + .22 * blotch)[..., None] * .50
    gold += (spec ** 60 * sk * 1.6)[..., None] * np.array([1., .88, .6])
    c[gild] = gold[gild]
    c = c * 1.05 * glare
    c = np.clip((c * (2.51 * c + .03)) / (c * (2.43 * c + .59) + .14), 0, 1) ** (1 / 2.2)
    return c, hit


