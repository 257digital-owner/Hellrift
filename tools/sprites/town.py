"""Builds the tavern and its furnishings as solids, lights them, and pictures them from the game's
eye: above and to the south. Usage: python3 -I town.py <assets/sprites>"""
import struct
import sys
import cv2
import numpy as np

FINE, SUPER = 1.5, 2                       # stored pixels per world unit, and supersampling
LIFT = np.radians(38.0)
RAY = np.array([0.0, -np.cos(LIFT), -np.sin(LIFT)])
SUN = np.array([-0.45, 0.60, 0.66])
SUN /= np.linalg.norm(SUN)
rng = np.random.default_rng(7)
TILE = rng.random((256, 256)).astype(np.float32)


def noise(u, v):
    u, v = u % 256.0, v % 256.0
    i, j = u.astype(int), v.astype(int)
    fu, fv = (u - i)[..., None], (v - j)[..., None]
    fu, fv = fu[..., 0], fv[..., 0]
    a, b = TILE[j % 256, i % 256], TILE[j % 256, (i + 1) % 256]
    c, d = TILE[(j + 1) % 256, i % 256], TILE[(j + 1) % 256, (i + 1) % 256]
    return (a + (b - a) * fu) * (1 - fv) + (c + (d - c) * fu) * fv


def col(*c):
    return np.array(c, np.float32) / 255.0


def wood(base, plank=13.0, along=2):
    """Planks running along the axis `along`."""
    def paint(p, n):
        side = p[:, 0] if along == 2 else p[:, 2]
        if abs(n[0]) > 0.7:
            side = p[:, 1] if along == 2 else p[:, 2]
        run = p[:, along]
        k = np.floor(side / plank)
        grain = noise(side * 0.9 + k * 37.0, run * 0.05 + k * 11.0)
        tone = 0.78 + 0.34 * grain + 0.16 * (noise(k * 9.1, k * 3.7) - 0.5)
        gap = np.where((side / plank - k) < 0.09, 0.45, 1.0)
        return base * (tone * gap)[:, None]
    return paint


def stone(base, high=16.0, wide=30.0):
    def paint(p, n):
        u = p[:, 1] if abs(n[0]) > 0.7 else p[:, 0]
        row = np.floor(p[:, 2] / high)
        u = u + (row % 2) * wide * 0.5
        k = np.floor(u / wide)
        tone = 0.72 + 0.45 * noise(k * 5.3 + row * 17.0, row * 3.1) + 0.22 * (noise(u * 0.22, p[:, 2] * 0.22) - 0.5)
        joint = ((p[:, 2] / high - row) < 0.12) | ((u / wide - k) < 0.07)
        return base * np.where(joint, 0.42, tone)[:, None]
    return paint


def plaster(base):
    def paint(p, n):
        u = p[:, 0] + p[:, 1]
        tone = 0.86 + 0.20 * noise(u * 0.06, p[:, 2] * 0.06) + 0.10 * (noise(u * 0.5, p[:, 2] * 0.5) - 0.5)
        return base * tone[:, None]
    return paint


def shingles(base):
    def paint(p, n):
        row = np.floor((p[:, 2] + 0.0) / 9.0)
        u = p[:, 0] + (row % 2) * 8.0
        k = np.floor(u / 16.0)
        frac = p[:, 2] / 9.0 - row
        tone = 0.62 + 0.55 * noise(k * 7.7 + row * 13.0, row) + 0.30 * frac
        gap = np.where((u / 16.0 - k) < 0.10, 0.55, 1.0)
        return base * (tone * gap)[:, None]
    return paint


def flat(c, speckle=0.12):
    def paint(p, n):
        return c * (1.0 + speckle * (noise(p[:, 0] * 0.7 + p[:, 1], p[:, 2] * 0.7) - 0.5) * 2)[:, None]
    return paint


class Solid:
    """A convex body: the points p with n.p <= d for every face."""

    def __init__(self, faces, paint, glow=0.0, shade=True):
        self.n = np.array([f[0] for f in faces], np.float64)
        self.n /= np.linalg.norm(self.n, axis=1)[:, None]
        self.d = np.array([np.dot(f[1], n) for f, n in zip(faces, self.n)])
        self.paint, self.glow, self.shade = paint, glow, shade

    def hit(self, o, way):
        near, far = np.full(len(o), -1e9), np.full(len(o), 1e9)
        face = np.zeros(len(o), int)
        miss = np.zeros(len(o), bool)
        for i, (n, d) in enumerate(zip(self.n, self.d)):
            along = float(n @ way)
            gap = d - o @ n
            if abs(along) < 1e-9:
                miss |= gap < 0
                continue
            t = gap / along
            if along < 0:
                face = np.where(t > near, i, face)
                near = np.maximum(near, t)
            else:
                far = np.minimum(far, t)
        ok = ~miss & (near <= far) & (far > 0.01)
        return np.where(ok, near, 1e9), face


def box(x0, x1, y0, y1, z0, z1, paint, **k):
    return Solid([((-1, 0, 0), (x0, 0, 0)), ((1, 0, 0), (x1, 0, 0)), ((0, -1, 0), (0, y0, 0)), ((0, 1, 0), (0, y1, 0)),
                  ((0, 0, -1), (0, 0, z0)), ((0, 0, 1), (0, 0, z1))], paint, **k)


def drum(x, y, r, z0, z1, paint, sides=16, swell=0.0, **k):
    faces = [((0, 0, -1), (x, y, z0)), ((0, 0, 1), (x, y, z1))]
    for i in range(sides):
        a = 2 * np.pi * i / sides
        n = (np.cos(a), np.sin(a), 0.0)
        faces.append((n, (x + r * n[0], y + r * n[1], (z0 + z1) / 2)))
    return Solid(faces, paint, **k)


def beam(a, b, thick, y0, y1, paint):
    """A timber on a south wall, from a to b given as (x, z)."""
    a, b = np.array(a, float), np.array(b, float)
    u = (b - a) / np.linalg.norm(b - a)
    w = np.array([-u[1], u[0]])
    three = lambda v: (v[0], 0.0, v[1])
    return Solid([(three(-u), (a[0], 0, a[1])), (three(u), (b[0], 0, b[1])),
                  (three(w), three(a + w * thick / 2)), (three(-w), three(a - w * thick / 2)),
                  ((0, -1, 0), (0, y0, 0)), ((0, 1, 0), (0, y1, 0))], paint)


def picture(solids, lamps=()):
    corners = []
    for s in solids:
        # Every vertex of the body: where three faces meet and no face is crossed.
        m = len(s.d)
        for i in range(m):
            for j in range(i + 1, m):
                for k in range(j + 1, m):
                    a = s.n[[i, j, k]]
                    if abs(np.linalg.det(a)) < 1e-6:
                        continue
                    p = np.linalg.solve(a, s.d[[i, j, k]])
                    if (s.n @ p <= s.d + 1e-4).all():
                        corners.append(p)
    c = np.array(corners)
    up = np.array([0.0, np.sin(LIFT), -np.cos(LIFT)])   # down the picture
    u, v = c[:, 0], c @ up
    u0, u1, v0, v1 = u.min() - 2, u.max() + 2, v.min() - 2, v.max() + 2
    k = FINE * SUPER
    w, h = int((u1 - u0) * k) // SUPER * SUPER, int((v1 - v0) * k) // SUPER * SUPER
    gu, gv = np.meshgrid(u0 + (np.arange(w) + 0.5) / k, v0 + (np.arange(h) + 0.5) / k)
    o = gu.reshape(-1, 1) * np.array([1.0, 0, 0]) + gv.reshape(-1, 1) * up - RAY * 2000.0
    best, who, face = np.full(len(o), 1e9), np.full(len(o), -1), np.zeros(len(o), int)
    for i, s in enumerate(solids):
        t, f = s.hit(o, RAY)
        nearer = t < best
        best, who, face = np.where(nearer, t, best), np.where(nearer, i, who), np.where(nearer, f, face)
    rgb = np.zeros((len(o), 3), np.float32)
    for i, s in enumerate(solids):
        for f in range(len(s.d)):
            px = np.flatnonzero((who == i) & (face == f))
            if not len(px):
                continue
            p = o[px] + RAY * best[px, None]
            n = s.n[f]
            c_ = s.paint(p, n).astype(np.float32)
            if s.glow:
                rgb[px] = c_ * s.glow
                continue
            lit = np.full(len(px), max(float(n @ SUN), 0.0))
            if s.shade and lit[0] > 0:
                start = p + n * 0.3
                for j, other in enumerate(solids):
                    if other.glow == 0:
                        t, _ = other.hit(start, SUN)
                        lit = np.where(t < 1e8, 0.0, lit) if j != i else lit
            low = 0.62 + 0.38 * np.clip(p[:, 2] / 40.0, 0, 1)
            light = (np.array([0.34, 0.31, 0.42]) + np.array([0.90, 0.76, 0.56]) * lit[:, None]) * low[:, None]
            for at, colour, reach in lamps:
                d = np.array(at, float) - p
                far = np.linalg.norm(d, axis=1)
                face_on = np.clip((d / far[:, None]) @ n, 0, 1) * 0.7 + 0.3
                light += np.array(colour) * (np.clip(1 - far / reach, 0, 1) ** 2 * face_on)[:, None]
            rgb[px] = c_ * light
    rgb = np.clip(rgb, 0, 1).reshape(h, w, 3)
    a = (who >= 0).astype(np.float32).reshape(h, w)
    pm = cv2.resize(rgb * a[..., None], (w // SUPER, h // SUPER), interpolation=cv2.INTER_AREA)
    a = cv2.resize(a, (w // SUPER, h // SUPER), interpolation=cv2.INTER_AREA)
    out = pm / np.maximum(a, 1e-3)[..., None]
    # Where the middle of the foot of the thing lies in the picture, from the left and the top.
    foot = np.array([0.0, c[:, 1].max(), 0.0])
    ax, ay = (0.0 - u0) * FINE, (foot @ up - v0) * FINE
    return (out[..., ::-1] * 255).astype(np.uint8), (a * 255 + 0.5).astype(np.uint8), (ax, ay)


def house():
    s = []
    W, D, H = 112.0, 80.0, 148.0
    timber = wood(col(84, 52, 32), 9.0)
    dark = wood(col(70, 40, 24), 11.0)
    s.append(box(-W, W, -D, D, 0, 34, stone(col(118, 104, 100))))
    s.append(box(-W + 5, W - 5, -D + 5, D - 5, 34, H, plaster(col(196, 164, 118))))
    y = D - 5
    for x in (-W + 8, -40, 40, W - 8):
        s.append(beam((x, 34), (x, H), 11, y - 2, y + 4, timber))
    for z in (38, H - 5):
        s.append(beam((-W + 4, z), (W - 4, z), 11, y - 2, y + 4.5, timber))
    for a, b in (((-108, 40), (-44, 122)), ((108, 40), (44, 122))):
        s.append(beam(a, b, 8, y - 2, y + 3, timber))
    # The door, its frame and step.
    s.append(box(-31, 31, y, y + 7, 0, 86, timber))
    s.append(box(-24, 24, y + 4, y + 9, 0, 78, dark))
    for z in (20, 58):
        s.append(box(-24, 22, y + 8, y + 10, z, z + 4, flat(col(40, 36, 40))))
    s.append(drum(14, y + 10, 3.2, 38, 44, flat(col(230, 180, 80))))
    s.append(box(-38, 38, y + 2, D + 14, 0, 8, stone(col(130, 118, 110), 8, 26)))
    # Lit windows.
    for x in (-74, 74):
        s.append(box(x - 23, x + 23, y - 1, y + 5, 54, 102, timber))
        s.append(box(x - 18, x + 18, y + 3, y + 6, 58, 98, flat(col(255, 186, 84), 0.35), glow=1.0))
        s.append(box(x - 2, x + 2, y + 5, y + 7, 58, 98, timber))
        s.append(box(x - 18, x + 18, y + 5, y + 7, 76, 80, timber))
        s.append(box(x - 27, x + 27, y, y + 11, 48, 55, dark))
    # The roof: two slopes and a gable end at each side.
    top, eave, over = H + 66.0, H + 2.0, D + 11.0
    for side in (1, -1):
        n = np.array([0.0, side * (top - eave), over])
        n /= np.linalg.norm(n)
        ridge = (0, 0, top)
        s.append(Solid([(tuple(n), ridge), (tuple(-n), tuple(np.array(ridge) - n * 9)), ((-1, 0, 0), (-W - 12, 0, 0)),
                        ((1, 0, 0), (W + 12, 0, 0)), ((0, -side, 0), (0, 0, 0)), ((0, side, 0), (0, side * over, 0))], shingles(col(150, 62, 44))))
        s.append(Solid([((side, 0, 0), (side * (W - 5), 0, 0)), ((-side, 0, 0), (side * (W - 13), 0, 0)), ((0, 0, -1), (0, 0, H)),
                        ((0, top - eave, over), (0, 0, top - 10)), ((0, -(top - eave), over), (0, 0, top - 10))], plaster(col(170, 138, 100))))
    s.append(box(-W - 14, W + 14, -5, 5, top - 6, top + 3, dark))
    # Chimney.
    s.append(box(54, 84, -52, -24, H, H + 118, stone(col(112, 92, 88), 11, 18)))
    s.append(box(50, 88, -56, -20, H + 118, H + 127, stone(col(96, 82, 80), 9, 20)))
    # A sign with a tankard, hung out from the wall.
    s.append(box(38, 44, y, y + 34, 116, 122, flat(col(46, 40, 42))))
    s.append(box(24, 58, y + 26, y + 31, 80, 112, dark))
    s.append(box(33, 46, y + 31, y + 33, 85, 101, flat(col(226, 176, 76))))
    s.append(box(46, 51, y + 31, y + 33, 88, 98, flat(col(226, 176, 76))))
    s.append(box(32, 47, y + 31, y + 33.5, 101, 106, flat(col(246, 236, 214), 0.3)))
    # A lantern by the door and barrels by the wall.
    s.append(box(-48, -40, y + 4, y + 12, 66, 80, flat(col(255, 200, 100)), glow=1.0))
    s.append(box(-49, -39, y, y + 13, 80, 84, flat(col(40, 36, 40))))
    for x, dy, r in ((-100, 18, 17), (-70, 22, 14), (100, 16, 17)):
        s.append(drum(x, D + dy - 8, r, 0, r * 2.1, wood(col(140, 90, 50), 7.0)))
        for z in (6, r * 2.1 - 9):
            s.append(drum(x, D + dy - 8, r + 1.2, z, z + 3.5, flat(col(60, 56, 60))))
    lamps = [((-44, y + 30, 74), (0.9, 0.55, 0.2), 150), ((-74, y + 26, 76), (0.55, 0.32, 0.10), 90), ((74, y + 26, 76), (0.55, 0.32, 0.10), 90)]
    # Turned a little, so that one side of the house is seen as well as its front.
    turn = turned(s, np.radians(-17.0))
    return picture(s, [(tuple(turn @ np.array(at, float)), c, r) for at, c, r in lamps])


def turned(solids, angle):
    """Turns bodies about the upright axis, taking their painting round with them."""
    c, s = np.cos(angle), np.sin(angle)
    turn = np.array([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]])
    for body in solids:
        body.n = body.n @ turn.T
        body.paint = lambda p, n, paint=body.paint: paint(p @ turn, n @ turn)
    return turn


def mug(s, x, y, z):
    s.append(drum(x, y, 6.5, z, z + 14, wood(col(150, 100, 56), 4.0), 10))
    s.append(drum(x, y, 7.0, z + 3, z + 5.5, flat(col(90, 86, 92)), 10))
    s.append(drum(x, y, 6.0, z + 14, z + 17.5, flat(col(244, 230, 204), 0.3), 10))


def table():
    s = [drum(0, 0, 9, 0, 34, wood(col(90, 56, 34))), drum(0, 0, 40, 34, 41, wood(col(150, 98, 56), 12.0, 1), 24)]
    for x, y in ((-55, -6), (55, 4), (4, 46), (-6, -46)):
        s.append(drum(x, y, 4.5, 0, 20, wood(col(80, 50, 30))))
        s.append(drum(x, y, 15, 20, 25, wood(col(128, 82, 48)), 14))
    mug(s, -16, 6, 41)
    mug(s, 18, -10, 41)
    s.append(drum(2, 14, 13, 41, 43, flat(col(190, 180, 168)), 14))
    s.append(box(-5, 9, 9, 18, 43, 49, flat(col(196, 138, 66), 0.4)))
    s.append(drum(4, -18, 2.5, 41, 55, flat(col(232, 220, 190))))
    s.append(box(2.5, 5.5, -19.5, -16.5, 55, 62, flat(col(255, 200, 90)), glow=1.0))
    return picture(s, [((4, -18, 68), (0.9, 0.55, 0.22), 110)])


def counter():
    s = [box(-150, 150, -20, 20, 0, 50, wood(col(116, 72, 42), 17.0)), box(-156, 156, -24, 25, 50, 58, wood(col(160, 104, 58), 11.0, 0))]
    for x in (-146, -74, 0, 74, 146):
        s.append(box(x - 6, x + 6, 18, 24, 0, 50, wood(col(78, 48, 30))))
    s.append(box(-150, 150, 18, 23, 6, 11, flat(col(190, 144, 68))))
    # Shelves of bottles and kegs behind.
    s.append(box(-150, 150, -74, -66, 0, 142, wood(col(72, 44, 28), 14.0)))
    bottles = [col(70, 130, 80), col(150, 60, 50), col(90, 100, 150), col(180, 140, 70)]
    for z in (78, 110):
        s.append(box(-146, 146, -68, -52, z, z + 5, wood(col(120, 78, 46), 9.0, 0)))
        for i, x in enumerate(range(-132, 140, 19)):
            if (i + z // 32) % 7 == 3:
                continue
            c = bottles[(i * 3 + z) % 4]
            tall = 17 + (i * 5 + z) % 9
            s.append(drum(x, -60, 5.0, z + 5, z + 5 + tall, flat(c, 0.25), 8))
            s.append(drum(x, -60, 2.0, z + 5 + tall, z + 11 + tall, flat(c * 0.8), 6))
    for x in (-112, -60, 98):
        s.append(drum(x, -44, 20, 0, 50, wood(col(138, 88, 48), 7.0)))
        for z in (8, 38):
            s.append(drum(x, -44, 21.5, z, z + 4, flat(col(62, 58, 62))))
    for x, y in ((-86, 4), (-64, 10), (52, 2), (108, 8)):
        mug(s, x, y, 58)
    return picture(s, [((-60, 30, 100), (0.6, 0.36, 0.14), 170), ((90, 30, 100), (0.6, 0.36, 0.14), 170)])


def hearth():
    rock = stone(col(126, 108, 102), 14, 26)
    s = [box(-78, -42, -30, 14, 0, 84, rock), box(42, 78, -30, 14, 0, 84, rock), box(-84, 84, -30, 20, 84, 102, rock),
         box(-48, 48, -30, -18, 0, 84, flat(col(30, 20, 20))), box(-56, 56, -30, 4, 102, 196, stone(col(112, 96, 94), 13, 22)),
         box(-90, 90, -26, 26, 102, 109, wood(col(112, 70, 40), 9.0, 0)), box(-78, 78, -30, 34, 0, 7, stone(col(98, 86, 84), 7, 24))]
    for x, a in ((-18, 14), (14, 12), (0, 10)):
        s.append(box(x - a, x + a, -14, -2, 7, 17, wood(col(70, 42, 28), 6.0, 0)))
    flame = lambda x, y, r, z, h, c: Solid([((0, 0, -1), (x, y, z))] + [((np.cos(i * np.pi / 3) * h, np.sin(i * np.pi / 3) * h, r),
                                                                         (x, y, z + h)) for i in range(6)], flat(c, 0.2), glow=1.0)
    for x, h, r in ((-16, 34, 11), (2, 52, 15), (18, 30, 10)):
        s.append(flame(x, -8, r, 16, h, col(255, 122, 30)))
        s.append(flame(x, -2, r * 0.55, 16, h * 0.62, col(255, 224, 110)))
    mug(s, -62, 6, 109)
    mug(s, 58, 2, 109)
    return picture(s, [((0, 20, 34), (1.5, 0.72, 0.22), 160)])


def main():
    out = sys.argv[1]
    # In the order of `Furnish` in src/tavern.rs.
    things = [house(), counter(), table(), hearth()]
    WIDE, PAD = 1024, 4
    x, y, row, place = PAD, PAD, 0, []
    for rgb, a, foot in things:
        h, w = a.shape
        if x + w + PAD > WIDE:
            x, y, row = PAD, y + row + PAD, 0
        place.append((x, y, w, h))
        x, row = x + w + PAD, max(row, h)
    colour, cover = np.zeros((y + row + PAD, WIDE, 3), np.uint8), np.zeros((y + row + PAD, WIDE), np.uint8)
    for (rgb, a, _), (x, y, w, h) in zip(things, place):
        solid = (a > 40).astype(np.uint8)
        colour[y:y + h, x:x + w], cover[y:y + h, x:x + w] = cv2.inpaint(rgb, 1 - solid, 3, cv2.INPAINT_TELEA), a
    cv2.imwrite(f"{out}/town.jpg", colour, [cv2.IMWRITE_JPEG_QUALITY, 90])
    cv2.imwrite(f"{out}/town.a.png", cover, [cv2.IMWRITE_PNG_COMPRESSION, 9])
    with open(f"{out}/town.idx", "wb") as f:
        for (x, y, w, h), (_, _, (ax, ay)) in zip(place, things):
            f.write(struct.pack("<4H2h", x, y, w, h, round(ax), round(ay)))
            print((w, h), (round(ax), round(ay)))


main()
