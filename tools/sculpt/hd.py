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
                    z0 = (v[:, 2].min() + v[:, 2].max()) / 2
                    v[:, 2] = z0 + (v[:, 2] - z0) * ROUND
                    N[:, 2] /= ROUND
                N /= np.linalg.norm(N, axis=1, keepdims=True) + 1e-9
                m = s.out[i]; s.out[i] = (m[0], v, N) + tuple(m[3:])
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
