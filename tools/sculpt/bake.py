# Paints a figure from finished pictures of itself. Each picture shows it from a known side, so every
# place on its surface can be found in the pictures that see it, and takes its paint from the one that
# sees it most squarely.
import numpy as np, cv2
from sculpt import raster, sample

ST, CT = .5646, .8253          # how far the game looks down
PAGE = np.array([26, 23, 25], np.float32)

def seen(P, N, cam):
    """Where places and the ways they face are on a camera's picture: across, down, near, and how squarely seen."""
    c, s = np.cos(np.radians(cam['yaw'])), np.sin(np.radians(cam['yaw'])); k = cam['k']
    x, y, z = P[..., 0] * c + P[..., 2] * s, P[..., 1], -P[..., 0] * s + P[..., 2] * c
    nz = -N[..., 0] * s + N[..., 2] * c
    return cam['ox'] + x * k, cam['oy'] - (y - z * ST / CT) * k, y * ST / CT + z, N[..., 1] * ST + nz * CT

def page_of(i):
    """The plain colour behind the figure."""
    return np.median(np.concatenate([i[:10].reshape(-1, 3), i[-5:].reshape(-1, 3), i[:, :5].reshape(-1, 3), i[:, -5:].reshape(-1, 3)]).astype(np.float32), 0)

def behind(i):
    """The page behind a figure, which may be lighter in one place than in another."""
    h, w = i.shape[:2]; k = 8; q = cv2.resize(i, (w // k, h // k), interpolation=cv2.INTER_AREA).astype(np.float32); hh, ww = q.shape[:2]
    Y, X = np.mgrid[:hh, :ww].astype(np.float32); X, Y = X / ww * 2 - 1, Y / hh * 2 - 1; A = np.stack([np.ones_like(X), X, Y, X * X, Y * Y, X * Y, X * X * Y, Y * Y * X, X ** 4, Y ** 4], -1).reshape(-1, 10); v = q.reshape(-1, 3)
    edge = (np.abs(X) > .86) | (np.abs(Y) > .93); on = edge.ravel(); on &= np.abs(v - np.median(v[on], 0)).max(1) < 30
    for near in (14., 9., 7.):
        c, *_ = np.linalg.lstsq(A[on], v[on], rcond=None); d = np.abs(A @ c - v).max(1); new = d < near
        if new.sum() < 60: break
        on = new
    return cv2.resize((A @ c).reshape(hh, ww, 3).astype(np.float32), (w, h), interpolation=cv2.INTER_CUBIC)

def there(i, whole=False, page=None):
    """What of a picture is figure and not page. `whole`: with whatever dark places it has inside its outline."""
    page = behind(i) if page is None else page
    m = (np.abs(cv2.GaussianBlur(i, (0, 0), 1.).astype(np.float32) - page).max(2) > 14).astype(np.uint8)
    m = cv2.morphologyEx(m, cv2.MORPH_OPEN, np.ones((3, 3), np.uint8)); m = cv2.morphologyEx(m, cv2.MORPH_CLOSE, np.ones((5, 5), np.uint8)); n, lb, st, _ = cv2.connectedComponentsWithStats(m)
    big = max([st[j, 4] for j in range(1, n)] + [1]); m = np.isin(lb, [j for j in range(1, n) if st[j, 4] > max(90, big * .004) and st[j, 1] > 30 * i.shape[0] / 1250.]).astype(np.uint8)       # not the words over it
    if whole:
        cs, _ = cv2.findContours(m, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE); m = np.zeros_like(m); cv2.drawContours(m, [c for c in cs if len(c) > 30], -1, 1, -1)
    return m

def align(mine, his, bend=True):
    """Lays the finished picture over the one it was made from: first as a whole, then, gently, place by place. The
    second is how much of the two outlines is the same."""
    h, w = mine.shape[:2]; his = cv2.resize(his, (w, h), interpolation=cv2.INTER_CUBIC if his.shape[0] < h else cv2.INTER_AREA); ma, mb = there(mine, True), there(his, True)
    Y, X = np.mgrid[:h, :w].astype(np.float32); page = tuple(float(q) for q in page_of(his))
    def laid(M, q): return cv2.remap(q, M[0, 0] * X + M[0, 1] * Y + M[0, 2], M[1, 0] * X + M[1, 1] * Y + M[1, 2], cv2.INTER_LINEAR, borderValue=0)
    def same(M): q = laid(M, mb.astype(np.float32)) > .5; return float((q & (ma > 0)).sum() / max(1, (q | (ma > 0)).sum()))
    # As it lies, or moved and stretched so that the outlines meet: whichever covers more.
    I = np.eye(2, 3, dtype=np.float32); best, M = same(I), I
    f = lambda m: cv2.GaussianBlur(m.astype(np.float32), (0, 0), 7)
    for kind in (cv2.MOTION_TRANSLATION, cv2.MOTION_AFFINE):
        try: _, q = cv2.findTransformECC(f(ma), f(mb), M.copy(), kind, (3, 200, 1e-6), None, 5)
        except cv2.error: continue
        k = same(q)
        if k > best + .004 and abs(np.linalg.det(q[:, :2]) - 1) < .22: best, M = k, q
    out = cv2.remap(his, M[0, 0] * X + M[0, 1] * Y + M[0, 2], M[1, 0] * X + M[1, 1] * Y + M[1, 2], cv2.INTER_CUBIC, borderValue=page)
    if bend:
        # Outlines and inner edges, each brought to where the model has them.
        g = lambda i, m: np.clip(cv2.GaussianBlur(cv2.cvtColor(i, cv2.COLOR_BGR2GRAY), (0, 0), 1.6).astype(np.float32) * .7 * (m > 0) + 110 * cv2.GaussianBlur(m.astype(np.float32), (0, 0), 2), 0, 255).astype(np.uint8)
        d = cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM); d.setFinestScale(1); d.setVariationalRefinementAlpha(30.); q = d.calc(g(mine, ma), g(out, there(out, True)), None)
        q = cv2.GaussianBlur(q, (0, 0), 14); q = np.clip(q, -34, 34); new = cv2.remap(out, X + q[..., 0], Y + q[..., 1], cv2.INTER_CUBIC, borderValue=page); mc = there(new, True); k = float(((mc > 0) & (ma > 0)).sum() / max(1, ((mc > 0) | (ma > 0)).sum()))
        if k > best - .01: out, best = new, k
    return out, best

# What paint shows as a given colour once the game has lit and toned it (the shader's own sums, in even light).
def _shown(c):
    a = np.minimum(c * 1.22, 1) ** 1.76 * 1.06; return np.sqrt(np.clip((a / (1 + .35 * a) * .3 + (1 - np.exp(-1.15 * a)) / 1. * .7) * 1.06, 0, 1))
_x = np.linspace(0, 1, 1024); _y = np.maximum.accumulate(_shown(_x)); unlit = lambda i: np.interp(i, _y, _x).astype(np.float32)

def broadly(P, N, T, reach=.045):
    """Which way the figure faces about each corner, in broad terms: not the side of a nose, but the front of a head."""
    _, at = np.unique(np.round(P * 5000).astype(np.int64), axis=0, return_inverse=True); at = at.reshape(-1); n = at.max() + 1
    e = at[np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]])]; e = np.concatenate([e, e[:, ::-1]]); Q = np.zeros((n, 3)); np.add.at(Q, at, N); c = np.zeros((n, 3)); c[at] = P
    long_ = np.median(np.linalg.norm(c[e[:, 0]] - c[e[:, 1]], axis=1)) + 1e-6; Q /= np.linalg.norm(Q, axis=1, keepdims=True) + 1e-9; deg = np.bincount(e[:, 0], minlength=n)[:, None] + 1e-6
    for _ in range(int(np.clip((reach / long_) ** 2 * 1.2, 3, 60))):
        m = np.zeros((n, 3)); np.add.at(m, e[:, 0], Q[e[:, 1]]); Q = .35 * Q + .65 * m / deg
    return Q[at] / (np.linalg.norm(Q[at], axis=1, keepdims=True) + 1e-9)

def woven(tex, seen_, hit, want, size=44, seed=5):
    """Detail for the places no picture shows, in pieces cut from places like them that one does: how far each
    texel stands out from what is around it."""
    H, W = hit.shape; size = int(size * W / 1024) // 2 * 2; half = size // 2; rng = np.random.default_rng(seed)
    even = lambda q, r: cv2.GaussianBlur(q, (0, 0), r) / (cv2.GaussianBlur(hit.astype(np.float32), (0, 0), r) + 1e-3)[..., None]
    low = even(tex * hit[..., None], size / 5.); fine = (tex - low) * hit[..., None]
    share = cv2.boxFilter((seen_ & hit).astype(np.float32), -1, (size, size)); ys, xs = np.where(share[half:H - half, half:W - half] > .97)
    if len(ys) < 40: return np.zeros_like(tex)
    q = rng.integers(0, len(ys), 900); ys, xs = ys[q] + half, xs[q] + half; mean = low[ys, xs]
    rough = np.sqrt(np.maximum(cv2.boxFilter((fine ** 2).mean(-1), -1, (size, size)), 0))[ys, xs]; w = np.hanning(size + 1)[:size].astype(np.float32) + 1e-3; w = np.outer(w, w)[..., None]
    out = np.zeros((H + 2 * size, W + 2 * size, 3), np.float32); total = np.full((H + 2 * size, W + 2 * size, 1), 1e-3, np.float32); need = cv2.boxFilter((hit & ~seen_).astype(np.float32), -1, (size, size)); goal = even(want * hit[..., None], size / 5.)
    for y in range(0, H, half):
        for x in range(0, W, half):
            if need[y, x] < .01: continue
            d = np.abs(mean - goal[y, x]).sum(1) - rough * .6; i = np.argsort(d)[:10][int(rng.integers(0, 10))]
            a = fine[ys[i] - half:ys[i] + half, xs[i] - half:xs[i] + half]; a = a[:, ::-1] if rng.random() < .5 else a
            r = slice(y - half + size, y + half + size), slice(x - half + size, x + half + size); out[r] += a * w; total[r] += w * w / w.max()
    return (out / np.maximum(total, .35))[size:-size, size:-size]

def paint(P, N, U, T, tex, views, keep=None, own=None, strength=1., held=None):
    """`views`: (picture, camera) pairs. Returns the texture painted anew where a picture sees it, the rest brought
    to the same colours. `keep` marks corners that stay as they are (things that give light), `own` those whose own
    paint is right but not their colours. `held` marks weapons, which may reach further in a picture than here: their
    colours are kept off whatever is behind them."""
    H, W = tex.shape[:2]; keep = np.zeros(len(P)) if keep is None else keep; own = np.zeros(len(P)) if own is None else own; held = np.zeros(len(P)) if held is None else held; at = np.c_[P, broadly(P, N, T), keep, own, held]
    o, zb = raster(U * [W, H] - .5, at, T, W, H); hit = zb > -1e8; p, n = o[..., :3], o[..., 3:6]; n = n / (np.linalg.norm(n, axis=-1, keepdims=True) + 1e-9)
    old = tex.astype(np.float32); ks, cs = [], []; broad = n
    for pic, cam in views:
        pic = pic.astype(np.float32); pic = np.clip(pic + .55 * (pic - cv2.GaussianBlur(pic, (0, 0), 1.1)), 0, 255)      # what the laying over and over softened
        h, w = pic.shape[:2]; x, y, d, face = seen(P, N, cam); a = np.c_[x, y]; t = a[T]; e = (t[:, 1, 0] - t[:, 0, 0]) * (t[:, 2, 1] - t[:, 0, 1]) - (t[:, 1, 1] - t[:, 0, 1]) * (t[:, 2, 0] - t[:, 0, 0])
        _, z = raster(a, d[:, None].astype(np.float32), T[e < 0], w, h, 0); near = cv2.dilate(z, np.ones((3, 3))); wide = max(3, int(h / 1250. * 19)) | 1; over = cv2.dilate(z, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (wide, wide)))      # what stands before something may be a little wider in the picture
        u, v, dd, f = seen(p, broad, cam); u, v = u.astype(np.float32), v.astype(np.float32); m = cam['mask'] if 'mask' in cam else there(pic.astype(np.uint8), True); m = cv2.GaussianBlur(cv2.erode(m, np.ones((3, 3), np.uint8)).astype(np.float32), (0, 0), 1.2)
        zz = cv2.remap(near, u, v, cv2.INTER_NEAREST, borderValue=-1e9); ok = hit & (u > 1) & (v > 1) & (u < w - 2) & (v < h - 2) & (dd > zz - .030) & (dd > cv2.remap(over, u, v, cv2.INTER_NEAREST, borderValue=-1e9) - .115)
        k = np.where(ok, np.clip((f - .10) / .75, 0, 1), 0) * cv2.remap(m, u, v, cv2.INTER_LINEAR) * cam.get('sway', 1.); k = cv2.erode(np.where(hit, k, 9.).astype(np.float32), np.ones((3, 3))) * hit
        arms = T[(held[T] > .5).all(1) & (e < 0)]
        if len(arms):
            _, hz = raster(a, d[:, None].astype(np.float32), arms, w, h, 0); hm = ((hz > -1e8) & (hz > z - .02)).astype(np.uint8); core = cv2.erode(hm, np.ones((5, 5), np.uint8)) > 0
            if core.sum() > 60:
                tint = lambda q: q / (q.sum(-1, keepdims=True) + 24.); pal = tint(cv2.kmeans(pic[core].astype(np.float32), 3, None, (3, 20, 1.), 2, cv2.KMEANS_PP_CENTERS)[2]); r_ = int(h / 1250. * 95) | 1; zone = cv2.remap(cv2.dilate(hm, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (r_, r_))), u, v, cv2.INTER_NEAREST) > 0
                new_ = tint(cv2.remap(cv2.GaussianBlur(pic, (0, 0), 1.2), u, v, cv2.INTER_LINEAR)); was = tint(cv2.GaussianBlur(old, (0, 0), 6.)); far_ = lambda q: np.abs(q[..., None, :] - pal).sum(-1).min(-1)
                bad = (zone & hit & (o[..., 8] < .5) & (far_(new_) < .6 * np.abs(new_ - was).sum(-1)) & (far_(was) > .10)).astype(np.uint8); bad = cv2.dilate(cv2.morphologyEx(bad, cv2.MORPH_OPEN, np.ones((3, 3), np.uint8)), np.ones((7, 7), np.uint8)); k = np.where(bad > 0, 0, k).astype(np.float32)
        ks.append(k); cs.append(unlit(np.clip(cv2.remap(pic, u, v, cv2.INTER_CUBIC), 0, 255) / 255.) * 255)
    # Mostly one picture; where two see a place as well as each other, one passes gently into the other.
    ks = np.stack(ks); best = ks.max(0); win = [(ks[i] / np.maximum(best, 1e-4)) ** 9 * (ks[i] > 0) for i in range(len(ks))]
    total = np.maximum(sum(win), 1e-6); new = sum(c * (k / total)[..., None] for c, k in zip(cs, win)); on = hit.astype(np.float32); even = lambda q, r: cv2.GaussianBlur(q * on, (0, 0), r) / (cv2.GaussianBlur(on, (0, 0), r) + 1e-5) * on
    mine = np.clip(o[..., 7], 0, 1) * on; sure = even(np.clip(best / .10, 0, 1).astype(np.float32), 1.) * (o[..., 6] < .5) * (1 - mine)
    both = sure > .6
    if both.sum() > 500:         # the rest takes on the same cast and contrast
        a, b = old[both], new[both]; q = (b.std(0) / (a.std(0) + 1e-3)).clip(.6, 1.7); rest = np.clip((old - a.mean(0)) * q + b.mean(0), 0, 255)
        lum = old.mean(2, keepdims=True); rest = old + (rest - old) * .8
    else: rest = old
    plain = rest; known = (sure > .5).astype(np.float32); reach = 26. * W / 1024; w_ = cv2.GaussianBlur(known, (0, 0), reach); by = cv2.GaussianBlur(new * known[..., None], (0, 0), reach) / (w_ + 1e-4)[..., None]
    fine = old - cv2.GaussianBlur(old * hit[..., None], (0, 0), 5.) / (cv2.GaussianBlur(hit.astype(np.float32), (0, 0), 5.) + 1e-4)[..., None]; q = np.clip(w_ / .22, 0, 1)[..., None] * .85
    rest = np.clip(rest * (1 - q) + (by + fine * .8) * q, 0, 255)
    if known.sum() > 9000 * (W / 1024.) ** 2:        # what no picture shows gets the grain of what they do
        smooth = cv2.GaussianBlur(rest * on[..., None], (0, 0), 2.2) / (cv2.GaussianBlur(on, (0, 0), 2.2) + 1e-4)[..., None]
        rest = np.clip(rest * .45 + smooth * .55 + woven(new, known > .5, hit, rest) * .95, 0, 255)
    rest = np.where(o[..., 6:7] > .5, old, rest * (1 - mine[..., None]) + plain * mine[..., None])
    s = even(sure.astype(np.float32), 1.2)[..., None] * strength; out = rest * (1 - s) + new * s; out[~hit] = 0
    # Paint runs a little past every edge, so that no seam shows the page.
    w_ = hit.astype(np.float32); g = cv2.GaussianBlur(out * w_[..., None], (0, 0), 2.) / (cv2.GaussianBlur(w_, (0, 0), 2.) + 1e-5)[..., None]; g[cv2.GaussianBlur(w_, (0, 0), 2.) < .004] = 0
    return np.clip(np.where(hit[..., None], out, g), 0, 255).astype(np.uint8), float((sure > .5).sum() / max(1, hit.sum()))
