"""Open ground for the maps behind the Companion's Gate and the Oblivion Gate, woven from Bobby Joe's own
paintings: heath, mire, bone-white chalk and burning rock, each with its cliffs and its road.
Usage: python3 wild.py   (in the repo; the paintings are the PNGs in assets/maps)

A sheet is laid out as the others are: cliff face 0-255, its foot to 290, the road to 384. Below that is
one seamless piece of ground, 1024 by 640, that repeats every eight slabs across and five down."""
import cv2
import numpy as np

rng = np.random.default_rng(5)
ZOOM = 3
paint = {}


def take(name, box, calm=False):
    if name not in paint:
        paint[name] = cv2.imread(f'assets/maps/{name}.png')
    a, b, c, d = box
    piece = paint[name][b:d, a:c]
    if calm:
        # No lantern belongs in a stretch of plain ground.
        f = piece.astype(int)
        fire = ((f[..., 2] > f[..., 0] * 1.55) & (f[..., 2] > 85)).astype(np.uint8)
        piece = cv2.inpaint(piece, cv2.dilate(fire, np.ones((7, 7), np.uint8)), 5, cv2.INPAINT_TELEA)
    q = cv2.resize(piece, None, fx=ZOOM, fy=ZOOM, interpolation=cv2.INTER_LANCZOS4).astype(np.float32)
    soft = cv2.GaussianBlur(q, (0, 0), 2.2)
    return np.clip(q + (q - soft) * 1.1, 0, 255)


def even(srcs, keep=.35):
    """Brings samples to one light, so that no piece stands out when they repeat."""
    mean = np.mean([s.reshape(-1, 3).mean(0) for s in srcs], 0)
    out = []
    for s in srcs:
        low = cv2.GaussianBlur(s, (0, 0), 46)
        out.append(np.clip(s - low * (1 - keep) + mean * (1 - keep), 0, 255))
    return out


def seam(err):
    """The cheapest way down a strip."""
    c = err.copy()
    for i in range(1, len(c)):
        l = np.r_[np.inf, c[i - 1, :-1]]
        r = np.r_[c[i - 1, 1:], np.inf]
        c[i] += np.minimum(np.minimum(l, c[i - 1]), r)
    at = [int(c[-1].argmin())]
    for i in range(len(c) - 2, -1, -1):
        j = at[-1]
        a, b = max(0, j - 1), min(c.shape[1], j + 2)
        at.append(a + int(c[i, a:b].argmin()))
    return at[::-1]


def weave(srcs, w, h, size, lap, tries=420, wrap_y=True):
    """Image quilting that meets itself again at its edges."""
    out = np.zeros((h, w, 3), np.float32)
    done = np.zeros((h, w), bool)
    step = size - lap
    used = []
    nx, ny = int(np.ceil(w / step)), int(np.ceil(h / step))
    for gy in range(ny):
        for gx in range(nx):
            x0, y0 = round(gx * w / nx), round(gy * h / ny)
            ys, xs = np.arange(y0, y0 + size), np.arange(x0, x0 + size) % w
            if wrap_y:
                ys = ys % h
            else:
                ys = ys[ys < h]
            here, have = out[np.ix_(ys, xs)], done[np.ix_(ys, xs)]
            tried = []
            for _ in range(tries):
                n = rng.integers(len(srcs))
                s = srcs[n]
                if s.shape[0] < len(ys) or s.shape[1] < size:
                    continue
                i, j = rng.integers(s.shape[0] - len(ys) + 1), rng.integers(s.shape[1] - size + 1)
                q = s[i:i + len(ys), j:j + size]
                e = ((q - here) ** 2).sum(2)
                cost = e[have].mean() if have.any() else 1.0
                # What was laid lately is not laid again near by.
                near = sum(max(0, 1 - np.hypot(i - a, j - b) / size) for m, a, b in used[-14:] if m == n)
                tried.append((cost * (1 + 2.5 * near), len(tried), q, e, (n, i, j)))
            tried.sort(key=lambda t: t[:2])
            _, _, q, e, spot = tried[rng.integers(max(1, len(tried) // 24))]
            used.append(spot)
            use = np.ones(have.shape, np.float32)
            if have.any():
                L = lap
                for side in range(4):
                    ee = np.rot90(e, side)
                    hh = np.rot90(have, side)
                    if hh[:, :L].mean() > .5:
                        u = np.rot90(use, side)
                        for r, k in enumerate(seam(ee[:, :L])):
                            u[r, :k] = 0
            use = np.where(have, cv2.GaussianBlur(use, (0, 0), 3.0), 1)[..., None]
            out[np.ix_(ys, xs)] = here * (1 - use) + q * use
            done[np.ix_(ys, xs)] = True
    return out


def grain(w, h, a):
    n = rng.standard_normal((h, w)).astype(np.float32)
    n = cv2.GaussianBlur(np.tile(n, (3, 3)), (0, 0), 1.0)[h:2 * h, w:2 * w]
    return (n / n.std() * a)[..., None]


def sheet(name, ground, cliff, road, gain, glow, wet=.30):
    s = np.zeros((1024, 1024, 3), np.float32)
    g = weave(even(ground), 1024, 640, 150, 56)
    s[384:] = g + grain(1024, 640, 2.5) * (.5 + g.mean(2, keepdims=True) / 160)
    c = weave(even(cliff, .5), 1024, 290, 170, 66, wrap_y=False)
    lift = np.linspace(1.30, .62, 290)[:, None, None]
    s[:290] = c * lift + grain(1024, 290, 2)
    # Its lip catches the light, and ground gathers at its foot.
    k = np.clip(1 - np.abs(np.arange(290) - 8) / 16, 0, 1)[:, None, None] * .55
    s[:290] = s[:290] * (1 - k) + g[:290] * 1.15 * k
    k = (np.clip((np.arange(290) - 222) / 50, 0, 1) ** 1.5)[:, None, None] * .8
    s[:290] = s[:290] * (1 - k) + g[-290:] * .8 * k
    r = weave(even(road), 1024, 100, 100, 44, wrap_y=False)
    # The road's edges break up into the ground beside it.
    y = np.abs(np.linspace(-1, 1, 100))[:, None]
    edge = cv2.GaussianBlur(np.tile(rng.random((100, 1024)).astype(np.float32), (1, 3)), (0, 0), 7)[:, 1024:2048]
    edge = (edge - edge.mean()) / edge.std() * .10
    k = np.clip((.80 + edge - y) / .10, 0, 1)[..., None]
    s[288:388] = r * k + g[100:200] * (1 - k)
    s = np.clip(s * gain, 0, 255)
    cv2.imwrite(f'assets/tiles/{name}.jpg', s.astype(np.uint8), [1, 88])
    # Relief from what the painter lit: slopes, and how wet or dull each part is.
    l = cv2.cvtColor(s.astype(np.uint8), cv2.COLOR_BGR2GRAY).astype(np.float32)
    l = cv2.GaussianBlur(l, (0, 0), 1.6) / max(l.mean(), 1)
    dx, dy = cv2.Sobel(l, cv2.CV_32F, 1, 0, ksize=3), cv2.Sobel(l, cv2.CV_32F, 0, 1, ksize=3)
    m = np.dstack([np.clip(wet + (1 - l) * .22, .08, .8), np.clip(.5 - dy * .30, 0, 1), np.clip(.5 - dx * .30, 0, 1)]) * 255
    cv2.imwrite(f'assets/tiles/{name}.map.jpg', cv2.resize(m, (512, 512), interpolation=cv2.INTER_AREA).astype(np.uint8), [1, 90])
    hot = np.zeros((1024, 1024), np.float32)
    if glow:
        hot = np.clip((s[..., 2] - s[..., 0] * 1.2 - s[..., 1] * .55 - 34) / 90, 0, 1)
    cv2.imwrite(f'assets/tiles/{name}.glow.jpg', (cv2.resize(hot, (512, 512), interpolation=cv2.INTER_AREA) * 255).astype(np.uint8), [1, 88])


C1, C2, C3, C4, C5, LB = 'companions_world_map_01', 'companions_world_map_02', 'companions_world_map_03', 'companions_world_map_04', 'companions_world_map_05', 'companions_lobby'
N1, N2, N4, N5 = 'northeast_world_map_01', 'northeast_world_map_02', 'northeast_world_map_04', 'northeast_world_map_05'
cobbles = [take(C1, (1118, 1040, 1184, 1152)), take(N4, (385, 795, 455, 865)), take(LB, (1240, 565, 1310, 615)), take(LB, (1310, 40, 1385, 100)), take(N4, (1030, 795, 1130, 850))]
sheet('heath', [take(C1, b) for b in ((1500, 800, 1580, 860), (1290, 740, 1345, 792), (1240, 735, 1400, 790), (1430, 740, 1600, 800), (1250, 880, 1340, 940))]
      + [take(C2, (735, 130, 802, 190)), take(C2, (590, 235, 650, 290)), take(LB, (820, 640, 940, 690))],
      [take(C1, (570, 80, 720, 180)), take(C3, (430, 150, 600, 330)), take(C3, (560, 170, 680, 280))], cobbles, 1.45, False)
sheet('mire', [take(N1, b) for b in ((1240, 352, 1340, 402), (1480, 345, 1600, 400))]
      + [take(N2, b) for b in ((610, 745, 760, 830), (700, 800, 800, 880), (820, 330, 980, 390))],
      [take(C3, (430, 150, 600, 330)), take(N4, (110, 440, 230, 540)), take(N4, (20, 500, 200, 600))], cobbles, 1.75, False, .42)
sheet('chalk', [take(C3, b, True) for b in ((1560, 278, 1628, 328), (1690, 318, 1780, 375), (1790, 385, 1900, 440), (1385, 655, 1450, 706), (1690, 620, 1780, 670))],
      [take(C3, (430, 150, 600, 330)), take(C3, (560, 170, 680, 280))], [take(N4, (385, 795, 455, 865)), take(N4, (560, 700, 700, 745)), take(N4, (1030, 795, 1130, 850)), take(C3, (540, 1000, 610, 1050))], 1.12, False, .22)
sheet('cinder', [take(C1, b) for b in ((70, 245, 270, 330), (120, 190, 280, 270), (180, 300, 300, 370))]
      + [take(C4, b) for b in ((1680, 590, 1800, 690), (1720, 640, 1850, 720))] + [take(C5, (590, 640, 700, 700))],
      [take(C5, (1270, 365, 1470, 470)), take(C5, (1400, 380, 1520, 480)), take(C3, (430, 150, 600, 330))], cobbles, 1.65, True)
