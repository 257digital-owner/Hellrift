"""Turns a figure described as a solid into a jointed, painted 3D model (GLB) for both games.
Usage: python3 figure3d.py NAME <repo root>     (NAME is troll or golden_mask; tools/sculpt/build.sh first
makes help.so). Nothing is inflated from a drawing: the skin is laid on the solid itself, and every point
of its paint is worked out at its own place on it, all the way round."""
import importlib
import os
import sys
import cv2
import numpy as np
from scipy.ndimage import map_coordinates
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components

here = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [here, os.path.join(here, "../sculpt")]
import sculpt

BOX = np.random.default_rng(11).random((48, 48, 48)).astype(np.float32) - .5


def noise(p, size):
    """Smooth luck through space, coarser and finer together."""
    out = 0
    for o in range(3):
        out = out + map_coordinates(BOX, [a / size * 2 ** o + 7.3 * o for a in p], order=1, mode="grid-wrap") / 2 ** o
    return out / 1.2


def far(f, p, step=400000):
    n = p[0].size
    q = [np.ravel(a) for a in p]
    return np.concatenate([f([a[i:i + step] for a in q]) for i in range(0, n, step)]).reshape(p[0].shape)


def slope(f, p, e=.003):
    n = np.stack([far(f, [p[j] + e * (i == j) for j in range(3)]) - far(f, [p[j] - e * (i == j) for j in range(3)]) for i in range(3)])
    return n / (np.linalg.norm(n, axis=0) + 1e-9)


def skin(f, lo, hi, h):
    """The surface as even four-sided pieces, one corner to each cell it passes through."""
    lo, hi = np.array(lo, float), np.array(hi, float)
    n = np.ceil((hi - lo) / h).astype(int) + 1
    G = np.meshgrid(*[lo[i] + h * np.arange(n[i]) for i in range(3)], indexing="ij")
    D = far(f, G)
    inside = D < 0
    corners = [(a, b, c) for a in (0, 1) for b in (0, 1) for c in (0, 1)]
    cut = lambda A, c: A[c[0]:A.shape[0] - 1 + c[0], c[1]:A.shape[1] - 1 + c[1], c[2]:A.shape[2] - 1 + c[2]]
    count = sum(cut(inside, c).astype(int) for c in corners)
    cells = np.argwhere((count > 0) & (count < 8))
    number = -np.ones(n - 1, int)
    number[tuple(cells.T)] = np.arange(len(cells))
    total, hits = np.zeros((len(cells), 3)), np.zeros(len(cells))
    for a in corners:
        for ax in range(3):
            if a[ax]:
                continue
            b = tuple(a[i] + (i == ax) for i in range(3))
            da, db = D[tuple((cells + a).T)], D[tuple((cells + b).T)]
            on = (da < 0) != (db < 0)
            t = da / np.where(on, da - db, 1)
            total[on] += (np.array(a) + np.eye(3)[ax] * t[:, None])[on]
            hits += on
    V = lo + h * (cells + total / hits[:, None])
    for _ in range(3):                # pulled right onto the solid
        P = list(V.T)
        V = V - np.clip(far(f, P), -h * .4, h * .4)[:, None] * slope(f, P, h * .2).T * .8
    quads = []
    for ax in range(3):
        u, w = [(1, 2), (2, 0), (0, 1)][ax]
        a = inside[tuple(slice(0, -1) if i == ax else slice(None) for i in range(3))]
        b = inside[tuple(slice(1, None) if i == ax else slice(None) for i in range(3))]
        E = np.argwhere(a != b)
        E = E[(E[:, u] > 0) & (E[:, w] > 0) & (E[:, u] < n[u] - 1) & (E[:, w] < n[w] - 1)]
        du, dw = np.eye(3, dtype=int)[u], np.eye(3, dtype=int)[w]
        q = np.stack([number[tuple((E - d).T)] for d in (du + dw, dw, 0 * du, du)], 1)
        out = a[tuple(E.T)]
        quads.append(np.where(out[:, None], q, q[:, ::-1]))
    Q = np.concatenate(quads)
    Q = Q[(Q >= 0).all(1)]
    # Each piece is folded along its shorter way across.
    d1 = np.linalg.norm(V[Q[:, 0]] - V[Q[:, 2]], axis=1) <= np.linalg.norm(V[Q[:, 1]] - V[Q[:, 3]], axis=1)
    T = np.concatenate([np.where(d1[:, None], Q[:, [0, 1, 2]], Q[:, [0, 1, 3]]), np.where(d1[:, None], Q[:, [0, 2, 3]], Q[:, [1, 2, 3]])])
    return V, T


WAYS = np.array([[0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]], float)
ACROSS = np.array([[1, 0, 0], [-1, 0, 0], [0, 0, -1], [0, 0, 1], [1, 0, 0], [1, 0, 0]], float)
DOWN = np.array([[0, -1, 0], [0, -1, 0], [0, -1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], float)


def charts(V, T):
    """Sorts the faces into flat-lying patches that can each be painted from straight on."""
    n = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]])
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    side = n @ WAYS.T
    e = np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1)
    who = np.tile(np.arange(len(T)), 3)
    key = e[:, 0] * (len(V) + 1) + e[:, 1]
    o = np.argsort(key, kind="stable")
    same = key[o][1:] == key[o][:-1]
    A, B = who[o][:-1][same], who[o][1:][same]
    # Two steps from the front rather than one from above: fewer, larger patches.
    kind = (side + np.array([.10, .10, 0, 0, -.12, -.12])).argmax(1)
    for _ in range(12):
        votes = np.zeros_like(side)
        np.add.at(votes, (A, kind[B]), 1)
        np.add.at(votes, (B, kind[A]), 1)
        votes += (np.arange(6) == kind[:, None]) * 1.2
        votes[side < .22] = -1
        votes[np.arange(len(T)), side.argmax(1)] += .01
        kind = votes.argmax(1)
    on = kind[A] == kind[B]
    _, group = connected_components(coo_matrix((np.ones(on.sum()), (A[on], B[on])), shape=(len(T), len(T))), directed=False)
    return kind, group


def colour(m, P):
    """What each of these places on the figure looks like, in even light."""
    whole = lambda q: m.world(q)[0].min(0)
    P = [a.copy() for a in P]
    for _ in range(2):
        d, s = whole(P), slope(whole, P)
        P = [P[j] - np.clip(d, -.02, .02) * s[j] for j in range(3)]
    all_, extra = m.world(P)
    mat = all_.argmin(0)
    grain, blotch = noise(P, .020), noise(P, .16)
    base, deep, folds, wet, gild = m.paint(P, mat, extra, grain, blotch)
    relief = lambda q: noise(q, .014) * .0024 + noise(q, .055) * .010
    cloth = lambda q: noise([q[0] * 2.6, q[1] * .22, q[2] * 2.6], .040) * .011
    N = slope(whole, P)
    e = .003
    for f, k in ((relief, deep), (cloth, folds * 1.)):
        g = np.stack([f([P[j] + e * (i == j) for j in range(3)]) - f([P[j] - e * (i == j) for j in range(3)]) for i in range(3)]) / (2 * e)
        N = N - g * k
    N /= np.linalg.norm(N, axis=0) + 1e-9
    occ = np.ones(mat.shape)
    for s in (.025, .06, .13, .26):
        occ -= .30 * np.clip(s - whole([P[j] + N[j] * s for j in range(3)]), 0, None) / s
    occ = np.clip(occ, .07, 1)
    # The game has lamps of its own; this is only the light that gathers in and leaves hollows dark.
    front = np.clip(N[2] * .8 + N[1] * .6, 0, 1)
    c = base * (occ ** 1.4 * (1.45 + 1.0 * N[1] * .5 + 1.2 * front))[..., None]
    view = np.array([0., .28, .96])
    half = np.array([-.28, .52, .81])
    spec = np.clip(np.tensordot(half, N, 1), 0, 1)
    c += (spec ** 26 * occ * .05 * wet)[..., None]
    R = 2 * np.tensordot(view, N, 1) * N - view[:, None]
    room = .12 + .80 * np.clip(R[1], 0, 1) ** 1.3 + 1.6 * np.clip(-.62 * R[0] + .5 * R[2], 0, 1) ** 5 + .25 * np.clip(R[0], 0, 1) ** 4
    gold = np.array([1., .60, .18]) * (room * (.3 + .7 * occ) + .30 * front)[..., None] * (1 + .5 * grain + .3 * blotch)[..., None] * .62
    c[gild] = gold[gild]
    c = np.clip(c * getattr(m, "BRIGHT", 1.), 0, None)
    return np.clip((c * (2.51 * c + .03)) / (c * (2.43 * c + .59) + .14), 0, 1) ** (1 / 2.2)


def build(name, path, coarse, wide):
    m = importlib.import_module(name)
    s = sculpt.Model.__new__(sculpt.Model)
    s.n, s.fx, s.g, s.sx, s.sk, s.sd, s.out, s.charts = name, 0., 0., 0., 1., -1., [], []
    pivots = {j: (x, -y, z) for j, (x, y, z) in m.PIVOTS.items()}
    s.sp = dict(top=-m.TALL, pivots=pivots, gamma=1.0, sat=1.0, wide=wide)
    for part, f, lo, hi, h, weigh in m.PARTS:
        V, T = skin(f, lo, hi, h * coarse)
        density = wide * m.DENSITY * getattr(m, 'FINER', {}).get(part, 1.)
        N = slope(f, list(V.T), .006).T
        kind, group = charts(V, T)
        for g in np.unique(group):
            t = T[group == g]
            k = kind[group == g][0]
            ids, t = np.unique(t, return_inverse=True)
            t = t.reshape(-1, 3)
            v = V[ids]
            uv = np.c_[v @ ACROSS[k], v @ DOWN[k]] * density
            uv = uv - uv.min(0) + 1.5
            w, high = (int(a) for a in np.ceil(uv.max(0)) + 3)
            at, _ = sculpt.raster(uv, np.c_[v, np.ones(len(v))], t, w, high)
            hit = at[..., 3] > .5
            if not hit.any():
                hit[...] = True
                at[..., :3] = v.mean(0)
            img = np.zeros((high, w, 3), np.float32)
            img[hit] = colour(m, [at[hit][:, i].astype(float) for i in range(3)])[:, ::-1] * 255
            img = sculpt.bleed(img, hit) if not hit.all() else img
            s.charts.append((img, hit.astype(np.uint8)))
            joints = [(np.full(len(v), sculpt.J[j]), np.asarray(b) * np.ones(len(v))) for j, b in weigh(list(v.T)).items()]
            s.out.append((part, v, N[ids], uv, len(s.charts) - 1, t[:, ::m.WIND if hasattr(m, "WIND") else 1], joints, 0))
    print(name, "patches", len(s.charts))
    s.pack(wide)
    s.save(path, 1)


if __name__ == "__main__":
    name, root = sys.argv[1:3]
    m = importlib.import_module(name)
    only = sys.argv[3] if len(sys.argv) > 3 else "both"
    if only in ("both", "small"):
        build(name, f"{root}/models/painted/{name}.glb", getattr(m, "COARSE", 1.75), 768)
    if only in ("both", "fine"):
        build(name, f"{root}/proto3d/models/hd/{name}.glb", 1.3, 1536)
