# What makes a figure read as solid and sharp: relief carved from the brushwork, shade where light
# cannot reach, crisp paint, and a tight page to keep it all on.
import numpy as np, cv2

LUM = np.array([.15, .50, .35], np.float32)      # blue, green, red

def inside(a, m, sigma):
    """A blur that knows nothing of what lies outside the mask."""
    w = cv2.GaussianBlur(m, (0, 0), sigma) + 1e-4
    a = cv2.GaussianBlur(a * (m if a.ndim == 2 else m[..., None]), (0, 0), sigma)
    return a / (w if a.ndim == 2 else w[..., None])

def relief(c, mask, R, amp, least):
    """How far each place stands out of the surface, in the painting's own pixels. Painters light
    what stands proud and darken what lies deep, so the paint itself says it. `least` is the finest
    thing worth carving, which depends on how close the mesh's corners lie."""
    m = (mask > 0).astype(np.float32)
    l = np.sqrt(np.maximum(c.astype(np.float32) @ LUM, 0) / 255.)
    a, b, d = inside(l, m, least), inside(l, m, least * 3.2), inside(l, m, least * 8)
    r = (a - b) + (b - d) * .6
    s = np.sqrt((r[m > 0] ** 2).mean()) + .02 if (m > 0).any() else 1.
    r = np.tanh(r / (1.4 * s)) * np.minimum(amp, R * .17)
    return cv2.GaussianBlur((r * m).astype(np.float32), (0, 0), least * .6)

def shade(meshes, raster, dirs=84, res=300):
    """How much of the sky every corner sees, past everything else the figure is made of."""
    V = np.concatenate([m[1] for m in meshes]); N = np.concatenate([m[2] for m in meshes])
    base = np.cumsum([0] + [len(m[1]) for m in meshes]); T = np.concatenate([m[5] + b for m, b in zip(meshes, base)])
    lit = np.zeros(len(V)); all_ = np.zeros(len(V)) + 1e-3; tall = np.ptp(V[:, 1]); off = tall * .010
    for i in range(dirs):
        y = 1 - 2 * (i + .5) / dirs; r = np.sqrt(1 - y * y); a = i * 2.399963
        if y < -.65:
            continue
        d = np.array([r * np.cos(a), y, r * np.sin(a)]); u = np.cross([0, 1, 0], d); u /= np.linalg.norm(u) + 1e-9; v = np.cross(d, u)
        P = np.c_[V @ u, V @ v]; lo = P.min(0); k = (res - 4) / np.ptp(P, axis=0).max(); Q = V + N * off
        _, z = raster(((P - lo) * k + 2), (V @ d)[:, None], T, res, res, 0)
        q = np.clip(np.round((np.c_[Q @ u, Q @ v] - lo) * k + 2).astype(int), 0, res - 1)
        seen = np.clip((Q @ d - z[q[:, 1], q[:, 0]]) / off + 1.0, 0, 1)
        w = (.35 + .65 * max(y, 0)) * np.clip(N @ d, 0, 1); lit += w * seen; all_ += w
    ao = lit / all_; out = []
    for m, a in zip(meshes, base):       # corners side by side do not differ sharply
        o = ao[a:a + len(m[1])]; e = np.concatenate([m[5][:, [0, 1]], m[5][:, [1, 2]], m[5][:, [2, 0]]]); s, n = o.copy(), np.ones(len(o))
        np.add.at(s, e[:, 0], o[e[:, 1]]); np.add.at(n, e[:, 0], 1); np.add.at(s, e[:, 1], o[e[:, 0]]); np.add.at(n, e[:, 1], 1); out.append(s / n)
    return out

def crisp(t, m, k=1.):
    """Brushwork that keeps its edge at the size it is seen: fine lines sharper, folds and plates
    deeper, and the hollows a little darker than the ridges are brighter."""
    m = (m > 0).astype(np.float32); l = np.sqrt(np.maximum(t @ LUM, 0) / 255.)
    a, b, d = inside(l, m, .8), inside(l, m, 3.0), inside(l, m, 11.)
    fine = l - a; fine = np.sign(fine) * np.maximum(np.abs(fine) - .007, 0)      # not the grain of the picture itself
    x = k * (.95 * np.clip(fine, -.10, .10) + .60 * np.clip(a - b, -.16, .16) + .30 * np.clip(b - d, -.2, .2))
    x = np.where(x < 0, x * 1.15, x * .85); q = (np.clip(l + x, .02, 1.05) / np.maximum(l, .02)) ** 2
    return np.clip(t * np.minimum(q, 2.6)[..., None], 0, 255)

class Page:
    """Places rectangles on a square page, each where it leaves the least scrap (free rectangles)."""
    def __init__(s, w): s.w = w; s.free = [(0, 0, w, w)]
    def put(s, w, h):
        best = None
        for x, y, W, H in s.free:
            if w <= W and h <= H:
                k = (min(W - w, H - h), max(W - w, H - h))
                if best is None or k < best[0]: best = (k, x, y)
        if best is None: return None
        _, x, y = best; new = []
        for a, b, W, H in s.free:
            if x >= a + W or x + w <= a or y >= b + H or y + h <= b: new.append((a, b, W, H)); continue
            if x > a: new.append((a, b, x - a, H))
            if x + w < a + W: new.append((x + w, b, a + W - x - w, H))
            if y > b: new.append((a, b, W, y - b))
            if y + h < b + H: new.append((a, y + h, W, b + H - y - h))
        new.sort(key=lambda r: -r[2] * r[3]); s.free = []
        for r in new:
            if not any(r[0] >= q[0] and r[1] >= q[1] and r[0] + r[2] <= q[0] + q[2] and r[1] + r[3] <= q[1] + q[3] for q in s.free): s.free.append(r)
        return x, y

def lay(sizes, side):
    """Where each goes on a page of that side, or nothing if they do not all fit."""
    p = Page(side); at = {}
    for i in sorted(range(len(sizes)), key=lambda i: -max(sizes[i]) * 4 - min(sizes[i])):
        q = p.put(*sizes[i])
        if q is None: return None
        at[i] = q
    return at

def features(X, Y, f):
    """A face's own shape on top of the head's: the bridge and tip of the nose, sockets and eyes, brow,
    cheeks, lips and chin, all measured by how far apart the eyes are painted. `lumps` are round things
    that stand out, like the glasses of goggles: (x, y, across, how far). Returns the height and the
    places the surface has to follow."""
    z = np.zeros(X.shape, np.float32); at = []
    g = lambda x, y, a, b: np.exp(-((X - x) / a) ** 2 - ((Y - y) / b) ** 2)
    if 'nose' in f:
        e = np.array(f['eyes'], float); d = f.get('d', np.hypot(*(e[1] - e[0])) if len(e) > 1 else 36.); h = f.get('h', .36 * d)
        root = np.array(f.get('root', e.mean(0)), float); tip = np.array(f['nose'], float); a = tip - root; n = np.hypot(*a) + 1e-6
        t = ((X - root[0]) * a[0] + (Y - root[1]) * a[1]) / n ** 2; q = ((X - root[0]) * a[1] - (Y - root[1]) * a[0]) / n
        c = np.clip(t, 0, 1); up = np.where(t < 0, .30 * np.clip(1 + t / .45, 0, 1) ** 2, np.where(t <= 1, .30 + .70 * c ** 1.3, np.exp(-((t - 1) * n / (.13 * d)) ** 2)))
        z += h * up * np.exp(-(q / ((.11 + .10 * c) * d)) ** 2)
        for x, y in e:
            z += h * (-.34 * g(x, y, .30 * d, .20 * d) + .20 * g(x, y, .17 * d, .11 * d) + .20 * g(x, y - .30 * d, .34 * d, .13 * d))
            z += h * .16 * g(x + .10 * d * np.sign(x - root[0]), y + .52 * d, .28 * d, .24 * d)
        if 'mouth' in f: x, y = f['mouth']; z += h * (.26 * g(x, y, .24 * d, .11 * d) - .10 * g(x, y + .2 * d, .22 * d, .07 * d))
        if 'chin' in f: x, y = f['chin']; z += h * .32 * g(x, y - .08 * d, .24 * d, .18 * d)
        s = max(4.5, .145 * d); lo = np.r_[e, [tip]].min(0) - [.45 * d, .55 * d]; hi = np.r_[e, [f.get('chin', tip)]].max(0) + [.45 * d, .15 * d]
        at += [(x + (s / 2 if i % 2 else 0), y) for i, y in enumerate(np.arange(lo[1], hi[1], s * .87)) for x in np.arange(lo[0], hi[0], s)]
    for x, y, w, h in f.get('lumps', []):
        r = np.hypot(X - x, Y - y) / (w / 2.); z = np.maximum(z, h * np.sqrt(np.clip(1 - r ** 4, 0, 1))); at += [(x, y)] + [(x + np.cos(i) * w / 2 * k, y + np.sin(i) * w / 2 * k) for k in (.55, .9, 1.08) for i in np.linspace(0, 2 * np.pi, 9)[:-1]]
    for poly, deep in f.get('pits', []):         # the dark inside of a hood, further back than its rim
        q = np.array(poly, np.int32); x0, y0 = int(X[0, 0]), int(Y[0, 0]); m = np.zeros((X.shape[0] + 2, X.shape[1] + 2), np.uint8); cv2.fillPoly(m, [q - [x0 - 1, y0 - 1]], 1)
        k = np.clip(cv2.distanceTransform(m, cv2.DIST_L2, 5)[1:-1, 1:-1] / (deep * .55), 0, 1); z -= (deep * k * k * (3 - 2 * k)).astype(np.float32)
        c = q.mean(0)
        for k in (1.05, .93, .74, .45):
            for i in range(len(q)):
                a, b = q[i], q[(i + 1) % len(q)]; n = max(1, int(np.hypot(*(b - a)) * k / 11)); at += [tuple(c + (a + (b - a) * j / n - c) * k) for j in range(n)]
    return z.astype(np.float32), np.array(at, float)
