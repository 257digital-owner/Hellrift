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
from bake import unlit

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


ST, CT = .5646, .8253          # how far the game looks down
TURNS = np.radians([0, 90, 180, -90])
WHENCE = [(-np.sin(a), np.cos(a)) for a in TURNS]      # where the painter stands for each
OVER = np.array([[np.cos(a), 0, np.sin(a)] for a in TURNS])
UNDER = np.array([[-np.sin(a) * ST / CT, -1, np.cos(a) * ST / CT] for a in TURNS])


def sides(V, T):
    """The same, but into the four sides the finished pictures show, seen as the game sees them."""
    n = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]])
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    side = np.stack([n[:, 1] * ST + (n[:, 2] * c + n[:, 0] * s) * CT for s, c in WHENCE], 1)
    e = np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1)
    who = np.tile(np.arange(len(T)), 3)
    key = e[:, 0] * (len(V) + 1) + e[:, 1]
    o = np.argsort(key, kind="stable")
    same = key[o][1:] == key[o][:-1]
    A, B = who[o][:-1][same], who[o][1:][same]
    kind = (side + np.array([.06, 0, .06, 0])).argmax(1)
    for _ in range(40):
        votes = np.zeros_like(side)
        np.add.at(votes, (A, kind[B]), 1)
        np.add.at(votes, (B, kind[A]), 1)
        votes += (np.arange(4) == kind[:, None]) * .8 + side * 1.1
        votes[side < .06] = -1
        votes[np.arange(len(T)), side.argmax(1)] += .01
        kind = votes.argmax(1)
    on = kind[A] == kind[B]
    _, group = connected_components(coo_matrix((np.ones(on.sum()), (A[on], B[on])), shape=(len(T), len(T))), directed=False)
    return kind, group


def rope(rows, across, rng):
    """The paint of one lock of hair: matted, knotted, wound about itself and worn grey at its ridges."""
    v, u = np.mgrid[:rows, :across].astype(np.float32)
    v, u = v / rows, u / across
    round_ = lambda n, m: cv2.resize(np.tile(rng.random((n, m)).astype(np.float32), (1, 3)), (across * 3, rows), interpolation=cv2.INTER_CUBIC)[:, across:across * 2] - .5
    big, mid, fuzz = round_(16, 3), round_(52, 7), round_(rows // 3, across // 3)
    turn = v * 13 + u + big * 1.1 + mid * .35                       # the way it is wound
    coil = np.abs(np.sin(np.pi * turn))
    hair = .5 + .5 * np.sin(2 * np.pi * (u * 11 - v * 34 + big * 3 + mid * 1.6))
    wisp = .5 + .5 * np.sin(2 * np.pi * (u * 17 + v * 60 + mid * 4))
    k = .10 + .34 * coil ** .7 + .16 * hair * coil + .12 * wisp + .40 * mid + .34 * fuzz + .22 * big - .08 * v
    k = np.clip(k * np.clip(coil * 3.2, .25, 1), 0, 1)[..., None]
    return (np.array([5, 6, 7]) * (1 - k) + np.array([52, 66, 80]) * k ** 1.15).astype(np.float32)


def colour(m, P):
    """What each of these places on the figure looks like, in even light."""
    whole = lambda q: m.world(q)[0].min(0)
    P = [a.copy() for a in P]
    within = m.world(P)[1]            # as seen from in front: the floor of a hole is as dark as its walls
    for _ in range(2):
        d, s = whole(P), slope(whole, P)
        P = [P[j] - np.clip(d, -.02, .02) * s[j] for j in range(3)]
    all_, extra = m.world(P)
    extra = extra | within if getattr(extra, 'dtype', None) == bool else extra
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
    c = np.clip((c * (2.51 * c + .03)) / (c * (2.43 * c + .59) + .14), 0, 1) ** (1 / 2.2)
    ramp = getattr(m, "GILT", None)
    if ramp is not None and gild.any():
        # Worked metal: the room it stands in shines back from it, dark where it is hollow, and rubbed along its edges.
        n = [N[i][gild] for i in range(3)]
        up, side, near = n[1], n[0], n[2]
        back = 2 * near * near - 1, 2 * near * up, 2 * near * side           # what lies along the way it shines back to a viewer
        shine = .30 + .34 * np.clip(back[1] * .9 + .25, 0, 1) + .50 * np.clip(.35 * back[0] + .75 * back[1] - .55 * back[2], 0, 1) ** 3 + .16 * np.clip(back[2], 0, 1) ** 2
        fine = noise([P[0][gild] * 1.0, P[1][gild] * .16, P[2][gild] * 1.0], .0045)             # brushed upwards
        shine = shine * (.30 + .70 * occ[gild] ** 1.2) * (1 + .20 * blotch[gild] + .16 * grain[gild] + .16 * fine) - .05
        level = np.clip(shine, 0, 1) * 255
        c[gild] = unlit(np.stack([np.interp(level, ramp[:, 0], ramp[:, i]) for i in (1, 2, 3)], 1) / 255.)
    return c


def pictured(name):
    for f in (name + ("" if os.environ.get("HOODED") == "1" else ".clean"), name):
        f = os.path.join(os.environ.get("TOUCHED", "/home/claude/touchup/in"), f + ".pkl")
        if os.path.exists(f):
            return f
    return None


def build(name, path, coarse, wide):
    m = importlib.import_module(name)
    s = sculpt.Model.__new__(sculpt.Model)
    s.n, s.fx, s.g, s.sx, s.sk, s.sd, s.out, s.charts = name, 0., 0., 0., 1., -1., [], []
    pivots = {j: (x, -y, z) for j, (x, y, z) in m.PIVOTS.items()}
    s.sp = dict(top=-m.TALL, pivots=pivots, gamma=1.0, sat=1.0, wide=wide)
    shown = pictured(name)
    for part, f, lo, hi, h, weigh in m.PARTS:
        four = shown and part in m.PICTURED
        V, T = skin(f, lo, hi, h * min(coarse, getattr(m, "LEAST", {}).get(part, 9.)))
        density = wide * m.DENSITY * getattr(m, 'FINER', {}).get(part, 1.)
        N = slope(f, list(V.T), .006).T
        kind, group = (sides if four else charts)(V, T)
        across, down = (OVER, UNDER) if four else (ACROSS, DOWN)
        for g in np.unique(group):
            t = T[group == g]
            k = kind[group == g][0]
            ids, t = np.unique(t, return_inverse=True)
            t = t.reshape(-1, 3)
            v = V[ids]
            uv = np.c_[v @ across[k], v @ down[k]] * density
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
    if hasattr(m, "strands"):
        rng = np.random.default_rng(3)
        rows, around = (22, 6) if coarse < 1.5 else (10, 4)
        long_, wide_ = (560, 84) if coarse < 1.5 else (300, 48)
        first = len(s.charts)
        for _ in range(4):
            s.charts.append((rope(long_, wide_, rng), np.ones((long_, wide_), np.uint8)))
        for line, thick in m.strands():
            which = first + int(rng.integers(4))
            t = np.linspace(0, 1, rows)
            P = np.stack([np.interp(t, np.linspace(0, 1, len(line)), line[:, i]) for i in range(3)], 1)
            r = np.interp(t, np.linspace(0, 1, len(line)), thick) * (1 + rng.uniform(-.13, .13, rows) * (coarse < 1.5))      # knots
            d = np.gradient(P, axis=0)
            d /= np.linalg.norm(d, axis=1, keepdims=True)
            a = np.cross(d, [0., 0, 1.])
            a /= np.linalg.norm(a, axis=1, keepdims=True)
            b = np.cross(d, a)
            th = np.linspace(0, 2 * np.pi, around + 1)
            ways = a[:, None] * np.cos(th)[None, :, None] + b[:, None] * np.sin(th)[None, :, None]
            v = (P[:, None] + ways * r[:, None, None]).reshape(-1, 3)
            uv = np.c_[np.tile(th / (2 * np.pi) * (wide_ - 3) + 1, rows), np.repeat(t * (long_ - 4) + 1, around + 1)]
            i = np.arange(rows * (around + 1)).reshape(rows, around + 1)
            q = np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4)
            T = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
            n = ways.reshape(-1, 3)
            f = np.cross(v[T[:, 1]] - v[T[:, 0]], v[T[:, 2]] - v[T[:, 0]])
            T = T[:, ::-1] if (f * n[T].mean(1)).sum() < 0 else T
            head = np.clip((v[:, 1] - 1.32) / .24, .15, 1)
            s.out.append(("locks", v, n, uv, which, T, [(np.full(len(v), sculpt.J["head"]), head), (np.full(len(v), sculpt.J["chest"]), 1 - head)], 0))
    print(name, "patches", len(s.charts))
    s.pack(wide)
    if shown:            # finished pictures of him: their paint takes the place of what was worked out here
        import bake
        import pickle
        base = np.cumsum([0] + [len(q[1]) for q in s.mesh])
        P, N, U = (np.concatenate([q[i] for q in s.mesh]) for i in (1, 2, 3))
        T = np.concatenate([q[4] + b for q, b in zip(s.mesh, base)])
        keep = np.concatenate([np.full(len(q[1]), float(q[0] in ("locks", "hands"))) for q in s.mesh])
        if hasattr(m, "kept"):
            keep = np.maximum(keep, np.concatenate([np.asarray(m.kept(list(q[1].T))) * 1. * (q[0] == "cloak") for q in s.mesh]))
        keep = np.maximum(keep, np.concatenate([np.full(len(q[1]), float(q[0] in ("mask", "clasp", "buckle", "coin", "trim") and q[0] not in m.PICTURED)) for q in s.mesh]))
        own = np.concatenate([np.maximum(m.own(list(q[1].T)), q[0] not in m.PICTURED) for q in s.mesh]).astype(np.float32)
        s.tex, seen = bake.paint(P * 1.9 / m.TALL, N, U, T, s.tex, pickle.load(open(shown, "rb")), keep=keep, own=own)
        # Cloth that kept its own weave takes on the colour of the cloth in the pictures.
        side = s.tex.shape[0]
        o, z = sculpt.raster(U * side - .5, np.c_[own, keep, P[:, 1]].astype(np.float32), T, side, side)
        t = s.tex.astype(np.float32)
        green = (t[..., 1] > t[..., 2] * 1.15) & (z > -1e8) & (o[..., 1] < .5)
        mine, theirs = green & (o[..., 0] > .5), green & (o[..., 0] < .5) & (o[..., 2] > .9) & (o[..., 2] < 1.36)
        if mine.sum() > 200 and theirs.sum() > 200:
            t[mine] = np.clip(t[mine] * (np.median(t[theirs], 0) / np.maximum(np.median(t[mine], 0), 1)), 0, 255)
            s.tex = t.astype(np.uint8)
        print(name, "painted anew: %.0f%%" % (seen * 100))
    s.save(path, 1)


if __name__ == "__main__":
    name, root = sys.argv[1:3]
    m = importlib.import_module(name)
    out = getattr(m, "FILE", name)
    only = sys.argv[3] if len(sys.argv) > 3 else "both"
    if only in ("both", "small"):
        build(name, f"{root}/models/painted/{out}.glb", getattr(m, "COARSE", 1.75), 1024)
    if only in ("both", "fine"):
        build(name, f"{root}/proto3d/models/hd/{out}.glb", 1.3, 2048)
