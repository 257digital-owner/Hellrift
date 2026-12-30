"""The great solid things that stand in the lobby and the ten maps, after those in their paintings: the fountain of the
plaza, the ribs of something huge, the mound of skulls, black spires, a dead tree and the giant crystals.
Usage: python3 landmarks.py <repo root> [NAME...]"""
import sys
import types
import numpy as np
import figure3d
from solid import cone, ellipsoid, length, smin

union = lambda *a: np.minimum.reduce(a)
K = lambda a: np.asarray(a)[..., None]
luck = lambda seed: np.random.default_rng(seed)
STONE, BONE, GLOW, IRON, DARK = range(5)
NONE = lambda p: np.full(np.shape(p[0]), 9.)


def rock(p, d, size=.16, much=.03):
    """A surface knocked about."""
    return d + figure3d.noise(p, size) * much + figure3d.noise(p, size * .3) * much * .35


def prism(p, a, b, r, sides=6, turn=0., point=.28):
    """A crystal from `a` to its tip at `b`."""
    a, b = np.array(a, float), np.array(b, float)
    long = np.linalg.norm(b - a)
    w = (b - a) / long
    u = np.cross(w, [0, 0, 1.]) + 1e-6
    u /= np.linalg.norm(u)
    v = np.cross(w, u)
    q = [p[i] - a[i] for i in range(3)]
    s, t, h = (sum(q[i] * k[i] for i in range(3)) for k in (u, v, w))
    d = np.full(np.shape(h), -9.)
    for k in range(sides):
        g = turn + k * 2 * np.pi / sides
        side = s * np.cos(g) + t * np.sin(g)
        slope_ = r / (long * point)
        d = np.maximum(d, np.maximum(side - r * (1 - .12 * h / long), (side - (long - h) * slope_) / np.sqrt(1 + slope_ ** 2)))
    return np.maximum(d, -h)


def bent(p, pts, radii, k=.01):
    out = None
    for a, b, ra, rb in zip(pts, pts[1:], radii, radii[1:]):
        c = cone(p, a, b, ra, rb)
        out = c if out is None else smin(out, c, k)
    return out


def skull(p, at, r, yaw=0.):
    """Its bone, and its hollows. Worked out only near it."""
    q = np.broadcast_arrays(*p)
    far = np.sqrt(sum((q[i] - at[i]) ** 2 for i in range(3)))
    near = far < 1.35 * r
    d, e = far - r * 1.05, far - r * 1.05
    if near.any():
        d[near], e[near] = face([v[near] for v in q], at, r, yaw)
    return d, e


def face(p, at, r, yaw):
    c, s = np.cos(yaw), np.sin(yaw)
    x, y, z = p[0] - at[0], p[1] - at[1], p[2] - at[2]
    x, z = (x * c - z * s) / r, (x * s + z * c) / r
    y = y / r
    m = (np.abs(x), y, z)
    d = smin(ellipsoid((x, y, z), (0, .18, -.10), (.62, .62, .74)), ellipsoid((x, y, z), (0, -.38, .22), (.36, .36, .42)), .16)
    d = smin(d, ellipsoid(m, (.38, -.05, .32), (.20, .15, .24)), .08)
    d = smin(d, cone(m, (.06, .24, .54), (.40, .22, .44), .09, .07), .06)
    holes = union(ellipsoid(m, (.24, .04, .58), (.17, .16, .24)), ellipsoid(m, (.05, -.22, .64), (.07, .12, .16)))
    teeth = np.maximum(np.abs(((x * 9) % 1) - .5) * .11 - .012, np.maximum(np.abs(y + .56) - .13, .42 - z))
    return -smin(-smin(d, d + .5, .01), union(holes, teeth), .03) * r, holes * r


# ------------------------------------------------------------------ the fountain of the plaza
def fountain(p):
    x, y, z = p
    r, a = length(x, z), np.arctan2(x, z)
    disc = lambda y0, y1, rr, e=.012: length(np.maximum(r - rr + e, 0), np.maximum(np.abs(y - (y0 + y1) / 2) - (y1 - y0) / 2 + e, 0)) - e + np.minimum(np.maximum(r - rr + e, np.abs(y - (y0 + y1) / 2) - (y1 - y0) / 2 + e), 0)
    stone = union(disc(-.02, .055, .80), disc(.0, .115, .64))
    rim = np.maximum(disc(.0, .185, .66), .575 - r)
    stone = union(stone, rim)
    k = (a + np.pi) / (2 * np.pi) * 8
    b = ((k % 1) - .5) * 2 * np.pi / 8                       # eight posts round the basin
    q = (r * np.sin(b), y, r * np.cos(b))
    post = union(cone(q, (0, .0, .625), (0, .26, .625), .062, .050), np.maximum(ellipsoid(q, (0, .30, .625), (.066, .060, .066)), -9), cone(q, (0, .30, .625), (0, .40, .625), .030, .006))
    stone = smin(stone, post, .014)
    drum = np.maximum(r - (.265 - .05 * np.clip((y - .1) / .4, 0, 1)) + .020 * np.abs(np.cos(a * 4)) ** 8, np.maximum(y - .54, -y))
    stone = smin(stone, drum, .02)
    stone = smin(stone, disc(.50, .575, .30), .02)
    niche = np.maximum(length(np.maximum(np.abs(q[0]) - .012, 0), np.maximum(np.abs(y - .31) - .09, 0)) - .038, .16 - r)
    stone = np.maximum(stone, -np.maximum(niche, r - .5))
    spire = np.maximum((r * (1 + .10 * np.cos(a * 6)) - (.150 * np.clip((1.80 - y) / 1.25, 0, 1) ** .9 + .004)) * .8, .50 - y)
    slit = np.maximum(np.abs(((a + np.pi) / (2 * np.pi) * 6 + .5) % 1 - .5) * r * 1.05 - .017, np.maximum(np.abs(y - 1.02) - .40, .02 - r))
    shell = np.maximum(spire, -slit)
    core = np.maximum(spire + .016, y - 1.62)
    # Two crescents clasp it, horns upward.
    horn = NONE(p)
    for y0, R, t in ((.72, .36, .036), (1.13, .27, .030)):
        for turn in (0., np.pi / 2):
            u, w = x * np.cos(turn) + z * np.sin(turn), -x * np.sin(turn) + z * np.cos(turn)
            g = np.arctan2(u, -(y - y0 - R * .55))
            thick = t * np.clip(1.15 - (np.abs(g) / 1.95) ** 3, .06, 1.2)
            horn = union(horn, np.where(np.abs(g) < 2.0, length(length(u, y - y0 - R * .55) - R, w * 1.2) - thick, .2))
    water = np.maximum(r - .58, np.abs(y - .13) - .034 - .004 * np.sin(r * 34 + a * 3))
    stone = union(rock(p, stone, .10, .010), shell)
    return np.stack([stone, NONE(p), union(core, water, np.maximum(niche + .004, r - .2)), horn, NONE(p)]), None


# ------------------------------------------------------------------ the ribs of something huge
def ribs(p):
    x, y, z = p
    out = NONE(p)
    for i in range(6):
        cx = -1.02 + .40 * i
        big = [.62, .84, 1.0, 1.0, .86, .60][i]
        for s in (-1, 1):
            lean = .16 * (i - 2.5) / 2.5 + .03 * s
            cut = [1., 1., .52, 1., .74, 1.][i] if s > 0 else [1., .60, 1., 1., 1., .8][i]
            t = np.linspace(0, cut, 9)
            pts = [(cx + lean * k + .05 * np.sin(k * 3 + i), 1.62 * big * np.sin(min(k * 1.72, 1.72)) - .06, s * (.70 * big * np.cos(k * 1.62 - .12) + .02)) for k in t]
            out = union(out, bent(p, pts, [(.078 - .042 * k) * (.7 + .4 * big) for k in t], .03))
    spine = NONE(p)
    for i in range(9):
        at = -1.16 + .28 * i
        spine = smin(spine, ellipsoid(p, (at, .06, 0), (.13, .085, .10)), .05)
        spine = smin(spine, cone(p, (at, .08, 0), (at + .07, .24, 0), .046, .026), .03)
        for s in (-1, 1):
            spine = smin(spine, cone(p, (at, .07, 0), (at + .03, .10, .19 * s), .042, .026), .03)
    head, holes = skull(p, (-1.50, .33, .30), .46, -.35)
    ground = np.maximum(rock(p, ellipsoid(p, (-.1, -.06, .05), (1.75, .13, .92)), .2, .05), -y - .02)
    return np.stack([ground, rock(p, union(out, spine, head), .07, .007), NONE(p), NONE(p), holes]), None


# ------------------------------------------------------------------ the mound of skulls
def mound(p):
    x, y, z = p
    out, holes = NONE(p), NONE(p)
    r = luck(5)
    for ring, (h, R, n, s) in enumerate([(.14, .62, 13, .155), (.36, .50, 11, .15), (.57, .39, 9, .145), (.77, .29, 7, .14), (.96, .185, 5, .135)]):
        for k in range(n):
            g = (k + .5 * (ring % 2)) * 2 * np.pi / n + r.uniform(-.08, .08)
            d, e = skull(p, (R * np.sin(g), h + r.uniform(-.02, .02), R * np.cos(g)), s * r.uniform(.93, 1.08), -g + r.uniform(-.25, .25))
            out, holes = union(out, d), union(holes, e)
    d, e = skull(p, (0, 1.26, .02), .30)
    out, holes = union(out, d), union(holes, e)
    fill = np.maximum(length(x, z) - .56 * np.clip(1.12 - y, 0, 1.1) ** .8, np.maximum(y - 1.06, -y))
    for k in range(11):
        g = k * 2 * np.pi / 11 + .2
        way = np.array([np.sin(g), 0, np.cos(g)])
        pts = [way * R + np.array([0, h, 0]) for R, h in ((.60, .02), (.86, .16), (1.0, .36), (1.02, .56 + .18 * (k % 3)))]
        out = union(out, bent(p, pts, [.042, .036, .026, .008], .01))
    ground = np.maximum(rock(p, ellipsoid(p, (0, -.05, 0), (1.10, .13, 1.05)), .2, .05), -y - .02)
    return np.stack([union(ground, fill), rock(p, out, .05, .005), NONE(p), NONE(p), holes]), None


# ------------------------------------------------------------------ black spires
def spires(p):
    x, y, z = p
    r = luck(9)
    out = rock(p, ellipsoid(p, (0, .02, 0), (.66, .22, .50)), .14, .08)
    for k in range(24):
        g, R = r.uniform(0, 2 * np.pi), .58 * np.sqrt(r.uniform(0, 1))
        a = np.array([R * np.sin(g), 0, .72 * R * np.cos(g)])
        high = (1.85 - 1.75 * R) * r.uniform(.72, 1.0) + (.0 if k else .15)
        tip = a * 1.30 + [r.uniform(-.09, .09), high, r.uniform(-.06, .06)]
        mid = a * 1.0 + [r.uniform(-.03, .03), high * .5, 0]
        t = .125 * r.uniform(.7, 1.15)
        c = bent(p, [a, mid, tip], [t, t * .62, .020], .01)
        out = smin(out, c, .03)
    grain = np.abs(np.sin(np.arctan2(x, z) * 23 + figure3d.noise(p, .2) * 9)) * .012
    d = rock(p, out, .07, .035) + grain * (y > .08)
    # Light deep down between them.
    ember = np.maximum(ellipsoid(p, (0, .17, .0), (.52, .15, .40)), -9)
    return np.stack([d, NONE(p), np.maximum(ember, d - .06) + .0, NONE(p), NONE(p)]), None


# ------------------------------------------------------------------ a dead tree
def tree(p):
    r = luck(21)
    limbs = []

    def grow(a, way, long, t, depth):
        pts, rad = [a], [t]
        for k in range(4):
            way = way + r.normal(0, .16, 3) + np.array([0, .05, 0])
            way = way / np.linalg.norm(way)
            a = a + way * long / 4
            t *= .84
            pts.append(a)
            rad.append(t)
            if depth and (k > 0 or depth < 2):
                side = way + r.normal(0, .75, 3) * [1, .45, .8]
                side /= np.linalg.norm(side)
                grow(a, side, long * r.uniform(.62, .84), t * .66, depth - 1)
        rad = [max(v, .026) for v in rad]
        rad[-1] = .021
        limbs.append((pts, rad))
    grow(np.array([0, 0, 0.]), np.array([.12, 1, 0]), 1.0, .15, 2)
    out = NONE(p)
    for pts, rad in limbs:
        out = smin(out, bent(p, pts, rad, .02), .018)
    for k in range(7):
        g = k * 2 * np.pi / 7 + .3
        way = np.array([np.sin(g), 0, np.cos(g)])
        out = smin(out, bent(p, [np.array([0, .24, 0]), way * .15 + [0, .10, 0], way * .30 + [0, .035, 0], way * (.42 + .1 * (k % 3)) + [0, -.02, 0]], [.075, .062, .042, .012], .02), .04)
    x, y, z = p
    bark = np.abs(np.sin(np.arctan2(x - .06 * y, z) * 9 + y * 7 + figure3d.noise(p, .16) * 7)) * .010 * (y < 1.1)
    return np.stack([NONE(p), rock(p, out, .06, .014) + bark, NONE(p), NONE(p), NONE(p)]), None


# ------------------------------------------------------------------ the giant crystals
def shards(p):
    r = luck(33)
    pale, deep = NONE(p), NONE(p)
    for k in range(17):
        g, R = r.uniform(0, 2 * np.pi), .46 * np.sqrt(r.uniform(0, 1))
        a = np.array([R * np.sin(g), -.02, .7 * R * np.cos(g)])
        high = (1.62 - 1.9 * R) * r.uniform(.55, 1.05) if k else 1.72
        tip = a * (1.9 + .5 * r.uniform()) + [r.uniform(-.10, .10), high, r.uniform(-.05, .08)]
        c = prism(p, a, tip, (.075 + .085 * high / 1.7) * r.uniform(.7, 1.1), 6, r.uniform(0, 1), .24)
        if k % 5 in (1, 3):
            deep = union(deep, c)
        else:
            pale = union(pale, c)
    ground = rock(p, ellipsoid(p, (0, -.03, 0), (.72, .17, .55)), .13, .07)
    return np.stack([ground, NONE(p), pale, deep, NONE(p)]), None


# ------------------------------------------------------------------ the arch of an ordinary gate
def portal(p):
    x, y, z = p
    m = (np.abs(x), y, z)
    box = lambda q, c, h, e=.012: length(length(np.maximum(np.abs(q[0] - c[0]) - h[0] + e, 0), np.maximum(np.abs(q[1] - c[1]) - h[1] + e, 0)), np.maximum(np.abs(q[2] - c[2]) - h[2] + e, 0)) - e + np.minimum(np.maximum.reduce([np.abs(q[i] - c[i]) - h[i] + e for i in range(3)]), 0)
    out = union(box(m, (.60, .06, 0), (.21, .08, .20)), box(m, (.60, .18, 0), (.17, .06, .165)))
    post = box(m, (.60, .62, 0), (.115, .46, .115))
    seams = np.minimum.reduce([np.abs(y - k) for k in (.34, .50, .66, .82, .98)])
    post = np.maximum(post, .012 - seams + np.maximum(.105 - np.maximum(np.abs(m[0] - .60), np.abs(z)), 0))
    out = union(out, post, box(m, (.60, 1.10, 0), (.165, .055, .165)))
    # A pointed arch of single stones.
    a = length(m[0] + .26, y - 1.10)
    g = np.arctan2(y - 1.10, m[0] + .26)
    ring = np.maximum(np.maximum(np.abs(a - .86) - .105, np.abs(z) - .125), 1.12 - y)
    ring = np.maximum(ring, .014 - np.abs(((g / .17) % 1) - .5) * .17 * a + np.maximum(.115 - np.maximum(np.abs(a - .86) + .02, np.abs(z)), 0))
    out = union(out, ring, box((x, y, z), (0, 1.94, 0), (.10, .15, .15)))
    spike = union(cone(m, (.60, 1.14, 0), (.62, 1.62, 0), .085, .012), cone(p, (0, 2.06, 0), (0, 2.34, 0), .075, .010), cone(m, (.60, .30, .10), (.60, .30, .20), .05, .03))
    vein = np.maximum(np.maximum(np.abs(m[0] - .60) - .020 - .012 * np.sin(y * 21), np.abs(y - .64) - .30), np.abs(z) - .122)
    return np.stack([rock(p, out, .09, .010), NONE(p), vein, spike, NONE(p)]), None


def painter(tones):
    """Colours for stone, bone or bark, what glows, iron or the second crystal, and hollows."""
    def paint(p, mat, _, grain, blotch):
        x, y, z = p
        crack = np.abs(np.sin(x * 23 + 9 * blotch + 4 * np.sin(y * 11)) + np.sin(y * 31 + 11 * grain + 5 * np.sin(z * 13)) + np.sin(z * 27 - 8 * blotch))
        base = np.zeros(np.shape(x) + (3,))
        for k, tone in enumerate(tones):
            c = np.array(tone) * K(1 + .5 * grain + .55 * blotch)
            if k in (STONE, BONE):
                c = c * K(1 - .5 * np.exp(-(crack / .13) ** 2)) * K(.62 + .38 * np.clip(y / .5, 0, 1))
                moss = np.clip(blotch * 1.6 + .10 - y * .25, 0, 1) * .55
                c = c * (1 - K(moss)) + np.array([.030, .036, .016]) * K(moss)
            base[mat == k] = c[mat == k]
        deep = np.where(mat == GLOW, .15, 1.0)
        return base, deep, np.zeros(np.shape(x)), np.where(mat == GLOW, 2., .5), np.zeros(np.shape(x), bool)
    return paint


ROCKY, PALE = (.085, .080, .072), (.30, .26, .18)
ALL = {
    #            the solid, colours, its room, how fine, height, detail
    "fountain": (fountain, [(.090, .088, .080), PALE, (.10, .95, .80), (.034, .027, .022), (.01, .01, .01)], ((-.84, -.03, -.84), (.84, 1.84, .84)), .031, 1.80, .34),
    "ribs": (ribs, [(.045, .042, .030), (.24, .205, .14), (1, 1, 1), PALE, (.012, .010, .008)], ((-2.0, -.03, -1.05), (1.75, 1.72, 1.05)), .040, 1.66, .20),
    "mound": (mound, [(.050, .044, .034), (.24, .205, .14), (1, 1, 1), PALE, (.012, .010, .008)], ((-1.16, -.03, -1.12), (1.16, 1.58, 1.12)), .036, 1.55, .26),
    "spires": (spires, [(.036, .032, .038), PALE, (.42, .12, .95), PALE, (.01, .01, .01)], ((-.86, -.03, -.68), (.86, 2.0, .68)), .034, 1.95, .30),
    "deadtree": (tree, [ROCKY, (.105, .092, .074), (1, 1, 1), PALE, (.01, .01, .01)], ((-1.3, -.03, -1.1), (1.3, 2.0, 1.1)), .026, 1.80, .24),
    "portal": (portal, [(.105, .100, .094), PALE, (.55, .60, .66), (.050, .046, .044), (.01, .01, .01)], ((-.86, -.03, -.26), (.86, 2.40, .26)), .022, 2.34, .32),
    "shards": (shards, [ROCKY, PALE, (.13, .36, .32), (.13, .06, .32), (.01, .01, .01)], ((-1.1, -.03, -.9), (1.1, 1.8, .9)), .032, 1.75, .30),
}


def module(name):
    f, tones, (lo, hi), h, tall, density = ALL[name]
    m = types.ModuleType(name)
    m.world, m.paint = f, painter(tones)
    m.PARTS = [("body", lambda p: np.maximum(f(p)[0].min(0), -p[1] - .02), lo, hi, h, lambda p: {"body": np.ones(np.shape(p[0]))})]
    # One joint alone: the game takes that for stone, which neither breathes nor sways.
    m.PIVOTS = {"body": (0, .5, 0)}
    m.TALL, m.DENSITY, m.COARSE = tall, density, 1.0
    return m


if __name__ == "__main__":
    root, names = sys.argv[1], sys.argv[2:] or list(ALL)
    for n in names:
        sys.modules[n] = module(n)
        figure3d.build(n, f"{root}/models/painted/{n}.glb", 1.0, 1024)
