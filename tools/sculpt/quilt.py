"""Fills the parts of a figure that its painting does not show with pieces of the parts that it does: the same
cloth, plate or skin, taken from about the same height on the body, and joined so that no seam shows.
Coarse to fine, each hidden place looks for the shown patch that fits its surroundings best."""
import ctypes, os
import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
L = ctypes.CDLL(HERE + '/help.so')
P = lambda a: a.ctypes.data_as(ctypes.c_void_p)
F = ctypes.c_float


def atlas(sources):
    """Pictures side by side, each with its mirror image. A source is (picture, shown, height of each row)."""
    tall = max(a.shape[0] for a, _, _ in sources)
    pics, shown, high = [], [], []
    for im, ok, y in sources:
        pad = tall - im.shape[0]
        for flip in (1, -1):
            pics.append(cv2.copyMakeBorder(im[:, ::flip].astype(np.float32), 0, pad, 0, 4, cv2.BORDER_CONSTANT))
            shown.append(cv2.copyMakeBorder(ok[:, ::flip].astype(np.uint8), 0, pad, 0, 4, cv2.BORDER_CONSTANT))
            y2 = np.repeat(np.asarray(y, np.float32)[:, None], im.shape[1], 1)
            high.append(cv2.copyMakeBorder(y2, 0, pad, 0, 4, cv2.BORDER_CONSTANT))
    return np.hstack(pics), np.hstack(shown), np.hstack(high)


def half(im, ok):
    """Half the size, mixing only what is shown."""
    size = (max(1, im.shape[1] // 2), max(1, im.shape[0] // 2))
    w = cv2.resize(ok.astype(np.float32), size, interpolation=cv2.INTER_AREA)
    c = cv2.resize(im * ok[..., None].astype(np.float32), size, interpolation=cv2.INTER_AREA)
    return c / np.maximum(w, 1e-3)[..., None], (w > .74).astype(np.uint8)


def fill(guess, known, region, sources, rows, near=900., radius=3, seed=7):
    """`guess` with everything in `region` that is not `known` woven from `sources`. `rows` is how high on the
    body each row of the picture is, in the sources' measure; `near` is how strongly pieces keep to their height
    (squared colour steps for a whole body)."""
    region = (region > 0).astype(np.uint8)
    known = ((known > 0) & (region > 0)).astype(np.uint8)
    if not ((region > 0) & (known == 0)).any():
        return guess
    S, ok, sy = atlas(sources)
    if ok.sum() < 260:
        return guess
    T = guess.astype(np.float32).copy()
    ty = np.repeat(np.asarray(rows, np.float32)[:, None], T.shape[1], 1)
    tall = max(float(sy[ok > 0].max() - sy[ok > 0].min()), 1.)
    levels = [(T, known, region, ty, S, ok, sy)]
    while min(levels[-1][0].shape[:2]) > 36 and levels[-1][5].sum() > 1500 and len(levels) < 5:
        T, known, region, ty, S, ok, sy = levels[-1]
        t2, k2 = half(T, region)
        kc, kn = half(T, known)
        t2 = np.where(kn[..., None] > 0, kc, t2)
        size = (t2.shape[1], t2.shape[0])
        r2 = (cv2.resize(region.astype(np.float32), size, interpolation=cv2.INTER_AREA) > .3).astype(np.uint8)
        s2, o2 = half(S, ok)
        levels.append((t2.astype(np.float32), kn & r2, r2, cv2.resize(ty, size, interpolation=cv2.INTER_AREA), s2.astype(np.float32), o2,
                       cv2.resize(sy, (s2.shape[1], s2.shape[0]), interpolation=cv2.INTER_NEAREST)))
    nn = None
    for n, (T, known, region, ty, S, ok, sy) in reversed(list(enumerate(levels))):
        r = radius if n else 2
        H, W = T.shape[:2]
        h, w = S.shape[:2]
        fits = cv2.erode(cv2.copyMakeBorder(ok, 1, 1, 1, 1, cv2.BORDER_CONSTANT), np.ones((2 * r + 1, 2 * r + 1), np.uint8), borderType=cv2.BORDER_CONSTANT, borderValue=0)[1:-1, 1:-1]
        if fits.sum() < 12:
            continue
        hole = ((region > 0) & (known == 0)).astype(np.uint8)
        dom = (cv2.dilate(hole, np.ones((2 * r + 1, 2 * r + 1), np.uint8)) & region).astype(np.uint8)
        T = np.ascontiguousarray(T, np.float32)
        S = np.ascontiguousarray(S, np.float32)
        fits, sy, ty = (np.ascontiguousarray(a) for a in (fits, sy.astype(np.float32), ty.astype(np.float32)))
        places = np.where(fits.ravel() > 0)[0].astype(np.int32)
        fresh = nn is None
        if fresh:
            nn = np.zeros((H, W, 2), np.int32)
        else:
            up = cv2.resize(nn.astype(np.float32), (W, H), interpolation=cv2.INTER_NEAREST) * 2
            Y, X = np.mgrid[:H, :W]
            up[..., 0] += X % 2
            up[..., 1] += Y % 2
            nn = np.ascontiguousarray(up.astype(np.int32))
        cost = np.zeros((H, W), np.float32)
        out = np.zeros_like(T)
        rounds = [6, 5, 4, 3, 3][min(4, len(levels) - 1 - n)] if n else 2
        for k in range(rounds):
            trust = (.35 if k or not fresh else .06) + .5 * k / max(1, rounds - 1)
            wt = np.ascontiguousarray((known * 1.6 + hole * trust).astype(np.float32))
            total = np.ascontiguousarray(np.maximum(cv2.boxFilter(wt, -1, (2 * r + 1, 2 * r + 1), normalize=False, borderType=cv2.BORDER_CONSTANT), 1e-3).astype(np.float32))
            ly = F(near * 16. / tall ** 2)
            L.seek(P(T), P(wt), P(total), P(ty), P(dom), W, H, P(S), P(sy), P(fits), w, h, r, ly, P(nn), P(cost), P(places), len(places), 4 if n else 2, int(fresh and k == 0))
            last = n == 0 and k == rounds - 1
            L.vote(P(T), P(hole), P(dom), W, H, P(S), w, h, P(nn), P(cost), 1 if last else r, F(9. if last else 4.), P(out))
        if n:
            nxt = levels[n - 1]
            up = cv2.resize(T, (nxt[0].shape[1], nxt[0].shape[0]), interpolation=cv2.INTER_LINEAR)
            gap = (nxt[2] > 0) & (nxt[1] == 0)
            nxt[0][gap] = up[gap]
        result = T
    return result
