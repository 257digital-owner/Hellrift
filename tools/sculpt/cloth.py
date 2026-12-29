"""Cloth seen from behind, which no painting shows: it hangs in folds from the shoulders, deeper and further
apart towards the hem, in the colours of the same cloth where the painting does show it."""
import cv2
import numpy as np

step = lambda e: np.clip(e, 0, 1) ** 2 * (3 - 2 * np.clip(e, 0, 1))


def field(rng, h, w, down, across):
    """Smooth luck, about `down` by `across` swells of it."""
    a = rng.random((max(2, int(down) + 2), max(2, int(across) + 2))).astype(np.float32) * 2 - 1
    return np.clip(cv2.resize(a, (w, h), interpolation=cv2.INTER_CUBIC), -1, 1)


def grain(source, H, W, rng):
    """The weave itself: as coarse and as strong as in the painted cloth, but nowhere the same twice.
    A picture's grain is in how much there is of each wave, not in where the waves lie."""
    a, k, _ = source
    k = cv2.erode(k, np.ones((3, 3), np.uint8)).astype(np.float32)
    a = a.astype(np.float32)
    soft = lambda q, w, r: cv2.GaussianBlur(q * w[..., None], (0, 0), r) / (cv2.GaussianBlur(w, (0, 0), r) + 1e-3)[..., None]
    fine = (soft(a, k, .6) - soft(a, k, 3.2)) * k[..., None]
    h, w = fine.shape[:2]
    H2 = W2 = max(H, h, W, w)
    win = cv2.GaussianBlur(k, (0, 0), 2.)[..., None]
    there = np.zeros((H2, W2, 3), np.float32)
    there[:h, :w] = fine * win
    noise = np.fft.rfft2(rng.standard_normal((H2, W2)))
    f = lambda a: np.fft.rfft2(a, axes=(0, 1)) * (noise / (np.abs(noise) + 1e-9))[..., None]
    # Threads run across as well as down.
    out = np.fft.irfft2(f(there) + 1j * f(there.transpose(1, 0, 2)), s=(H2, W2), axes=(0, 1))[:H, :W]
    want = fine[k > 0].std() if (k > 0).any() else 4.
    return (out / (out.std() + 1e-6) * min(want, 9.) * .85).astype(np.float32)


def tatter(mask, seed, tears=.5, fray=1.):
    """An old hem: the outline wanders, and here and there it is torn upwards."""
    if not mask.any():
        return mask
    rng = np.random.default_rng(seed + 77)
    H, W = mask.shape
    ys, xs = np.where(mask)
    y0, y1, x0, x1 = ys.min(), ys.max(), xs.min(), xs.max()
    h, w = y1 - y0 + 1, x1 - x0 + 1
    Y, X = np.mgrid[:H, :W].astype(np.float32)
    t = np.clip((Y - y0) / h, 0, 1)
    k = fray * (.25 + .75 * step((t - .35) / .5))
    dx = (field(rng, H, W, H / 60, W / 60) * 6 + field(rng, H, W, H / 18, W / 18) * 2.6) * k
    dy = (field(rng, H, W, H / 60, W / 50) * 8 + field(rng, H, W, H / 16, W / 14) * 4.0) * k
    out = cv2.remap(mask.astype(np.float32), (X + dx).astype(np.float32), (Y + dy).astype(np.float32), cv2.INTER_LINEAR)
    low = np.array([np.where(mask[:, x])[0].max() if mask[:, x].any() else -1 for x in range(W)])
    for _ in range(int(round(w / 46. * tears))):
        x = rng.uniform(x0 + .06 * w, x1 - .06 * w)
        if low[int(x)] < y0 + .45 * h:
            continue
        deep, wide, lean = rng.uniform(.07, .26) * h, rng.uniform(3.5, 9.), rng.uniform(-.18, .18)
        f = (Y - (low[int(x)] - deep)) / deep
        at = x + lean * (Y - low[int(x)]) + np.sin(Y / 9. + x) * 1.6
        out[(f > 0) & (np.abs(X - at) < wide * np.clip(f, 0, 1.4))] = 0
    m = (cv2.GaussianBlur(out, (0, 0), .8) > .5).astype(np.uint8)
    n, lb, st, _ = cv2.connectedComponentsWithStats(m)
    return (lb == 1 + int(np.argmax(st[1:, 4]))).astype(np.uint8) if n > 1 else m


def hang(inside, sources, folds=6, seed=3, trim=None, wear=.5, light=1., tint=(1., 1., 1.)):
    """Its paint, and how far each place stands out (-1 to 1). `trim` is (colour, from, to, first row): a band
    that runs along the edge."""
    H, W = inside.shape
    rng = np.random.default_rng(seed)
    rows = np.where(inside.any(1))[0]
    left, right = np.zeros(H, np.float32), np.full(H, W - 1, np.float32)
    for y in rows:
        x = np.where(inside[y])[0]
        left[y], right[y] = x[0], x[-1]
    left[:rows[0]], right[:rows[0]] = left[rows[0]], right[rows[0]]
    left[rows[-1]:], right[rows[-1]:] = left[rows[-1]], right[rows[-1]]
    ease = lambda a: cv2.GaussianBlur(a[:, None], (1, 0) if 0 else (1, 2 * (H // 6) + 1), H / 14., borderType=cv2.BORDER_REPLICATE)
    left, right = ease(left), ease(right)
    X = np.arange(W, dtype=np.float32)[None]
    u = np.clip((X - (left + right) / 2) / np.maximum((right - left) / 2, 8), -1.15, 1.15)
    t = np.clip((np.arange(H, dtype=np.float32)[:, None] - rows[0]) / max(1, rows[-1] - rows[0]), 0, 1) * np.ones((1, W), np.float32)
    # Folds run from the shoulders down, wander a little and part from one another.
    bend = field(rng, H, W, 2, 3) * .55 + field(rng, H, W, 4, 6) * .16
    way = (u * folds * .5 + bend) * (1.12 - .22 * t)
    ridge = lambda p: np.sign(np.sin(np.pi * p)) * np.abs(np.sin(np.pi * p)) ** .75
    fold = ridge(way) * .72 + ridge(way * 1.73 + .6 + bend) * .28 * step((t - .25) / .5)
    deep = .22 + .78 * step(t * 1.25)
    # Beside a ridge it is dark on one flank and light on the other, as if lit from above and one side.
    flank = cv2.GaussianBlur(np.gradient(fold, axis=1) * W / (folds * 6.), (0, 0), 2.)
    value = .50 + (.30 * fold + .17 * np.clip(flank, -1.4, 1.4)) * deep + .13 * field(rng, H, W, 3, 3) + .07 * field(rng, H, W, H / 26, W / 40) + .05 * field(rng, H, W, H / 7, W / 9) + .07 * (1 - 1.6 * t)
    paint = np.concatenate([a[k > 0] for a, k, _ in sources]).astype(np.float32)
    lum = paint.mean(1)
    at = lambda a, b: paint[(lum >= np.percentile(lum, a)) & (lum <= np.percentile(lum, b))].mean(0)
    dark, mid, high = at(3, 22), at(35, 65), at(84, 98)
    dark, high = np.minimum(dark, mid * .34), np.clip(np.maximum(high, mid * 1.5 + 6), 0, 250)
    v = np.clip(value, 0, 1)[..., None]
    c = np.where(v < .5, dark + (mid - dark) * v * 2, mid + (high - mid) * (v - .5) * 2)
    c = c * np.asarray(tint, np.float32) + grain(max(sources, key=lambda s: s[1].sum()), H, W, rng)
    dist = cv2.distanceTransform(np.pad(inside, 1).astype(np.uint8), cv2.DIST_L2, 5)[1:-1, 1:-1]
    if trim is not None:
        colour, a0, a1, first = trim
        band = step((dist - a0) / 2.5) * step((a1 - dist) / 2.5) * step((np.arange(H)[:, None] - first) / 12.)
        worked = .80 + .55 * (v[..., 0] - .5) + .12 * field(rng, H, W, H / 5, W / 5)
        c = c * (1 - band[..., None]) + np.asarray(colour, np.float32) * worked[..., None] * band[..., None]
    # Old and dirty towards the hem.
    dirt = step((t - .62) / .4) * (.55 + .45 * field(rng, H, W, H / 30, W / 24)) * wear
    c = c * (1 - .42 * dirt[..., None]) + np.array([20, 24, 30], np.float32) * .42 * dirt[..., None]
    c *= (.62 + .38 * step(dist / 7.))[..., None] * light
    return np.clip(c, 0, 255).astype(np.float32), (fold * deep).astype(np.float32)
