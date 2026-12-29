# The same models for the 3D game, which has a graphics chip to draw them and a camera close enough
# to see: finer meshes, four times the paint, cloth that falls in folds and edges without saw teeth.
# The 2D game keeps its own, smaller ones in models/painted/.
#   PYTHONPATH=. python3 hd.py NAME...   (after build.sh has made help.so)
import sys, numpy as np, cv2
import sculpt, specs

WIDE = 1536          # the painting's side; the 2D game's is 768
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
            R, S = 26, 16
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
            s.out.append((p['name'], V, N, uv, chart, T, w, 0))

    def pack(s, AW=WIDE):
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
                        v[:, 2] += 26.0 * u * u * (.35 + .65 * low) + wave
                        slope += 52.0 * u / half[0] * (.35 + .65 * low)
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
        face = {}
        for i, m in enumerate(s.out):
            if m[0] == s.sp.get('face', ('head', 0))[0]:
                face.setdefault(m[4], []).append(i)
        for chart, ids in face.items():
            c, mask = s.charts[chart]
            big = cv2.resize(c, None, fx=FACE, fy=FACE, interpolation=cv2.INTER_CUBIC)
            s.charts[chart] = (np.clip(big, 0, 255), cv2.resize(mask, (big.shape[1], big.shape[0]), interpolation=cv2.INTER_NEAREST))
            fx, fy = big.shape[1] / c.shape[1], big.shape[0] / c.shape[0]
            for i in ids:
                m = s.out[i]; uv = (m[3] + .5) * [fx, fy] - .5
                s.out[i] = m[:3] + (uv,) + m[4:]
        super().pack(AW)

    def tone(s):
        super().tone()
        # The brushwork a shade crisper.
        soft = cv2.GaussianBlur(s.tex, (0, 0), 1.1)
        s.tex = cv2.addWeighted(s.tex, 1.45, soft, -.45, 0)

if __name__ == '__main__':
    import os
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../proto3d/models/hd')
    os.makedirs(out, exist_ok=True)
    for n in sys.argv[1:]:
        spec = dict(specs.S[n]); spec['dens'] = spec.get('dens', 1.0) * FINE
        m = Fine(n, spec); m.build(); m.save(f'{out}/{n}.glb', 1)
