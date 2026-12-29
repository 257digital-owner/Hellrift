# Builds every model twice, alike but for their fineness: a small one for phones and the browser
# (models/painted) and one with four times the paint for the PC and the 3D game (proto3d/models/hd).
# Cloth falls in folds, legs are whole inside what covers them, and edges have no saw teeth.
#   PYTHONPATH=. python3 hd.py [small|fine] NAME...   (after build.sh has made help.so)
import os, sys, numpy as np, cv2
import sculpt, specs, carve

WIDE = 2048          # the painting's side; the 2D game's is 1024
FINE = .62           # the mesh's spacing beside the 2D game's
ROUND = 1.16         # limbs, head and body are this much deeper front to back
CLOTH = ('cape', 'hair', 'wing')
FACE = 1.7           # the head's paint beside everything else's

def weld(V):
    """Which corners are the same place."""
    _, at = np.unique(np.round(V * 4).astype(np.int64), axis=0, return_inverse=True)
    return at.reshape(-1)

def smooth_part(pieces):
    """Takes the saw teeth out of one part's outline and surface without shrinking it (Taubin)."""
    V = np.concatenate([p[1] for p in pieces]); base = np.cumsum([0] + [len(p[1]) for p in pieces])
    T = np.concatenate([p[5] + b for p, b in zip(pieces, base)])
    at = weld(V); n = at.max() + 1
    P = np.zeros((n, 3)); c = np.zeros(n)
    np.add.at(P, at, V); np.add.at(c, at, 1); P /= c[:, None]
    E = at[np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]])]
    E = E[E[:, 0] != E[:, 1]]; E = np.unique(np.concatenate([E, E[:, ::-1]]), axis=0)
    deg = np.bincount(E[:, 0], minlength=n).astype(float)
    Q = np.zeros((n, 3)); np.add.at(Q, at, np.concatenate([p[2] for p in pieces]))
    Q /= np.linalg.norm(Q, axis=1, keepdims=True) + 1e-9
    for _ in range(4):
        for k in (.55, -.57):
            m = np.zeros((n, 3)); np.add.at(m, E[:, 0], P[E[:, 1]])
            has = deg > 0
            d = k * (m[has] / deg[has, None] - P[has])
            # Only in and out: sliding along the surface would drag the painting with it.
            P[has] += Q[has] * (d * Q[has]).sum(1, keepdims=True)
    return [P[at[a:b]] for a, b in zip(base[:-1], base[1:])]

class Fine(sculpt.Model):
    wide, rings, face = WIDE, (26, 16), FACE
    relief_, least_, most_ = 6.0, 3.2, 1.35

    def face_out(s):
        """Turns every chart the way it is seen and not its mirror image, so that light coming from one
        side finds the same side of every fold in it."""
        by = {}
        for i, m in enumerate(s.out):
            by.setdefault(m[4], []).append(i)
        for o, ids in by.items():
            _, V, N, uv, _, T = s.out[ids[0]][:6]
            n = N[T].mean(1); right = np.c_[n[:, 2], 0 * n[:, 0], -n[:, 0]]
            k = sum(((uv[T[:, b], 0] - uv[T[:, a], 0]) * ((V[T[:, b]] - V[T[:, a]]) * right).sum(1)).sum() for a, b in ((0, 1), (1, 2), (2, 0)))
            if k < 0:
                c, mask = s.charts[o]; s.charts[o] = (c[:, ::-1], mask[:, ::-1])
                for i in ids:
                    m = s.out[i]; s.out[i] = m[:3] + (np.c_[c.shape[1] - 1 - m[3][:, 0], m[3][:, 1]],) + m[4:]

    def polish(s, t, mask, i):
        return carve.crisp(t, mask, s.sp.get('crisp', 1.)) if min(t.shape[:2]) > 12 else t

    def legs(s):
        """A whole, round leg from hip to ankle inside each painted one. The sheets only show what
        the armour and cloth leave uncovered, so without this a leg has gaps, or is not there at all."""
        legs = [p for p in s.sp['parts'] if 'leg' in p and p.get('bones')]
        area = lambda p: max(1, sculpt.caps(s.sh, p['bones'], .8).sum())
        shown = lambda p: p['vis'].sum() / area(p) if 'vis' in p else 0.
        for p in legs:
            src = p if shown(p) >= .35 else max(legs, key=shown)
            c = np.array(p['bones'], float); o = np.array(src['bones'], float)
            def along(chain, t):      # the chain's point and width, t from hip (0) to ankle (1)
                d = np.r_[0, np.cumsum(np.hypot(*np.diff(chain[:, :2], axis=0).T))]
                return [np.interp(t * d[-1], d, chain[:, i]) for i in range(chain.shape[1])], d[-1]
            def across(chain, t):     # sideways in the picture, at right angles to the leg
                a, _ = along(chain, np.clip(t - .04, 0, 1)); b, _ = along(chain, np.clip(t + .04, 0, 1))
                dx, dy = b[0] - a[0], b[1] - a[1]; n = np.hypot(dx, dy) + 1e-9
                return dy / n, -dx / n
            # Its paint: the leg unrolled, with what is covered filled in from what is not.
            wide, tall = max(96, int(o[:, 2].max() * 1.6) + 2), int(along(o, np.array(1.))[1]) + 2
            t, u = np.meshgrid(np.linspace(0, 1, tall), np.linspace(-1, 1, wide), indexing='ij')
            (x, y, r, _), _ = along(o, t); nx, ny = across(o, t)
            xs, ys = (x + nx * u * r * .7).astype(np.float32), (y + ny * u * r * .7).astype(np.float32)
            paint = cv2.remap(s.im.astype(np.float32), xs, ys, cv2.INTER_LINEAR)
            own = (src['vis'] > 0) & (cv2.erode(s.M[0], np.ones((3, 3), np.uint8), iterations=2) > 0)
            ok = cv2.remap(own.astype(np.float32), xs, ys, cv2.INTER_LINEAR) > .9
            if ok.mean() < .03:
                continue
            chart = len(s.charts)
            s.charts.append((sculpt.bleed(paint, ok), np.ones((tall, wide), np.uint8)))
            # Its shape: rings down the chain, closing over at the hip and at the ankle.
            R, S = s.rings
            t = np.linspace(0, 1, R); a = np.linspace(0, 2 * np.pi, S + 1)
            (x, y, r, z), length = along(c, t); nx, ny = across(c, t)
            end = np.minimum(t, 1 - t) * length
            rad = r * .7 * np.clip(.35 + end / (r * .9), 0, 1) * (1 - .14 * t)
            # Where the painted leg shows, stay inside it: centred on it and narrower than it.
            if 'vis' in p and shown(p) >= .1:
                v = np.linspace(-1.3, 1.3, 53)
                xs = (x[:, None] + nx[:, None] * r[:, None] * v).astype(np.float32)
                ys = (y[:, None] + ny[:, None] * r[:, None] * v).astype(np.float32)
                seen = cv2.remap(((p['vis'] > 0) & (s.M[0] > 0)).astype(np.float32), xs, ys, cv2.INTER_LINEAR) > .5
                off = np.zeros(R); half = rad.copy()
                for k in range(R):
                    hit = v[seen[k]]
                    if len(hit) > 8:
                        off[k] = (hit[0] + hit[-1]) / 2 * r[k]
                        half[k] = min(rad[k], (hit[-1] - hit[0]) / 2 * r[k] * .72)
                ease = lambda a: np.convolve(np.pad(a, 2, 'edge'), np.ones(5) / 5, 'valid')
                off, rad = ease(off), ease(half)
                x, y = x + nx * off, y + ny * off
            cos, sin = np.cos(a), np.sin(a)
            X = x[:, None] + nx[:, None] * rad[:, None] * cos
            Y = y[:, None] + ny[:, None] * rad[:, None] * cos
            Z = s.side_of(z)[:, None] + rad[:, None] * sin
            V = np.c_[(X - s.fx).ravel(), (s.g - Y).ravel(), Z.ravel()]
            N = np.c_[(nx[:, None] * cos).ravel(), (-ny[:, None] * cos).ravel(), sin[None].repeat(R, 0).ravel()]
            N /= np.linalg.norm(N, axis=1, keepdims=True) + 1e-9
            uv = np.c_[((cos + 1) / 2 * (wide - 1))[None].repeat(R, 0).ravel(), (t * (tall - 1))[:, None].repeat(S + 1, 1).ravel()]
            i = np.arange(R * (S + 1)).reshape(R, S + 1)
            q = np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4)
            T = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
            face = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]])
            if (face * N[T].mean(1)).sum() < 0:
                T = T[:, ::-1]
            w = s.weights(p, V, V[:, 0] + s.fx, s.g - V[:, 1], p['bones'])
            if 'drop' in p:
                V[:, 1] -= s.fallen(p, s.g - V[:, 1])
            V, N = s.stood(V, N)
            s.out.append((p['name'], V, N, uv, chart, T, w, 0))

    def pack(s, AW=None):
        AW = AW or s.wide
        parts = {}
        for i, m in enumerate(s.out):
            parts.setdefault((m[0], np.sign(m[1][:, 0].mean()) if m[0] not in ('body', 'head', 'cape') else 0), []).append(i)
        for (name, _), ids in parts.items():
            new = smooth_part([s.out[i] for i in ids])
            V = np.concatenate(new)
            lo, hi = V.min(0), V.max(0); mid = (lo + hi) / 2; half = np.maximum((hi - lo) / 2, 1)
            for i, v in zip(ids, new):
                v = v.copy(); N = s.out[i][2].copy()
                if name.startswith(CLOTH):
                    # Falls in folds, and its edges come round towards whoever wears it.
                    u = (v[:, 0] - mid[0]) / half[0]
                    low = np.clip((hi[1] - v[:, 1]) / (2 * half[1]), 0, 1)
                    if name == 'cape':
                        wave = np.sin(u * 5.0) * 2.2 * low ** .8
                        slope = np.cos(u * 5.0) * 5.0 / half[0] * 2.2 * low ** .8
                        # Round the shoulders at the top, open at the hem: never a flat board.
                        round_ = np.maximum(26.0, s.sp.get('cloak', .52) * half[0]) * (.80 + .20 * low)
                        v[:, 2] += round_ * u * u + wave
                        slope += 2 * round_ * u / half[0]
                        side = np.where(N[:, 2] >= 0, 1.0, -1.0)
                        N[:, 0] -= slope * side * np.abs(N[:, 2])
                else:
                    # About the whole part's middle: each piece about its own would pull the
                    # seams between them apart, which showed as scratches across faces.
                    v[:, 2] = mid[2] + (v[:, 2] - mid[2]) * ROUND
                    N[:, 2] /= ROUND
                N /= np.linalg.norm(N, axis=1, keepdims=True) + 1e-9
                m = s.out[i]; s.out[i] = (m[0], v, N) + tuple(m[3:])
        s.legs()
        face, grow = {}, s.sp.get('face', ('head', s.face))[1] if isinstance(s, Small) else s.face
        for i, m in enumerate(s.out):
            if m[0] == s.sp.get('face', ('head', 0))[0]:
                face.setdefault(m[4], []).append(i)
        grown = {chart: (ids, grow) for chart, ids in face.items()}
        for chart, less in s.worth.items():       # what is hardly ever seen takes less of the page
            ids = [i for i, m in enumerate(s.out) if m[4] == chart]
            if ids and chart not in grown:
                grown[chart] = (ids, less)
        for chart, (ids, grow) in grown.items():
            c, mask = s.charts[chart]
            if min(c.shape[:2]) * grow < 4:
                continue
            big = cv2.resize(c, None, fx=grow, fy=grow, interpolation=cv2.INTER_CUBIC if grow > 1 else cv2.INTER_AREA)
            s.charts[chart] = (np.clip(big, 0, 255), cv2.resize(mask, (big.shape[1], big.shape[0]), interpolation=cv2.INTER_NEAREST))
            fx, fy = big.shape[1] / c.shape[1], big.shape[0] / c.shape[0]
            for i in ids:
                m = s.out[i]; uv = (m[3] + .5) * [fx, fy] - .5
                s.out[i] = m[:3] + (uv,) + m[4:]
        s.face_out()
        s.ao = carve.shade(s.out, sculpt.raster)
        super().pack(AW)

    def tone(s):
        """The painting's colours, lifted for a dark dungeon, with shade where the light cannot reach."""
        super().tone()
        side = s.tex.shape[0]; ao = np.zeros((side, side), np.float32); hit = ao.copy()
        for m, a in zip(s.mesh, s.ao):
            if m[6]:
                continue
            o, z = sculpt.raster(m[3] * side - .5, a[:, None], m[4], side, side)
            on = z > -1e8; ao[on] = o[..., 0][on]; hit[on] = 1
        w = cv2.GaussianBlur(hit, (0, 0), 2.5); near = cv2.GaussianBlur(ao * hit, (0, 0), 2.5) / (w + 1e-4)
        ao = np.where(hit > 0, ao, np.where(w > .003, near, 1.))
        s.tex = np.clip(s.tex * np.clip(.36 + .76 * ao, 0, 1.06)[..., None], 0, 255).astype(np.uint8)
        f = touched(s.n)
        if f:                   # finished pictures of it from every side: their paint takes the place of ours
            import pickle, bake
            unit = (s.g - s.sp['top']) / 1.9; base = np.cumsum([0] + [len(m[1]) for m in s.mesh])
            P, N, U = (np.concatenate([m[i] for m in s.mesh]) for i in (1, 2, 3)); T = np.concatenate([m[4] + b for m, b in zip(s.mesh, base)])
            keep = np.concatenate([np.full(len(m[1]), float(m[6] > 0)) for m in s.mesh])
            views = [(p, c) for p, c in pickle.load(open(f, 'rb'))]
            held = np.concatenate([sum(np.where(np.isin(a, [sculpt.J['held_l'], sculpt.J['held_r']]), b, 0.) for a, b in m[5]) * np.ones(len(m[1])) for m in s.mesh])
            s.tex, seen = bake.paint(P / unit, N, U, T, s.tex, views, keep=keep, held=held); print(s.n, 'painted anew: %.0f%%' % (seen * 100))

class Small(Fine):
    rings, face, quality = (12, 9), 1.4, 84
    relief_, least_, most_ = 5.0, 5.5, 1.0

    def __init__(s, n, spec):
        super().__init__(n, spec)
        s.wide = spec.get('wide', 1024)

TOUCHED = os.environ.get('TOUCHED', '/home/claude/touchup/in')

def touched(n):
    f = f'{TOUCHED}/{n}.pkl'
    return f if os.path.exists(f) else None

def make(n, kind, path):
    spec = dict(specs.S[n])
    if kind is Fine:
        spec['dens'] = spec.get('dens', 1.0) * FINE
    m = kind(n, spec)
    if touched(n):          # finished pictures bring their own light and shade: the surface under them stays calm
        m.relief_ *= .3
    m.build(); m.save(path, 1)

if __name__ == '__main__':
    import os
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../..')
    names = sys.argv[1:]; only = names.pop(0) if names[0] in ('small', 'fine') else None
    for n in names:
        if only != 'fine':
            make(n, Small, f'{root}/models/painted/{n}.glb')
        if only != 'small':
            make(n, Fine, f'{root}/proto3d/models/hd/{n}.glb')
