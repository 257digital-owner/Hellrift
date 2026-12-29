"""The Golden Mask: a hooded figure in a green cloak behind a gold mask of tragedy, described as
a solid. `figure3d.py` makes him a model. For his picture: python3 -I golden_mask.py <repo root>"""
import os
import struct
import sys
import cv2
import numpy as np
from scipy.interpolate import PchipInterpolator

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from solid import cone, ellipsoid, length, smin

CLOTH, LEATHER, GOLD, DARK, GLOVE = range(5)
unit = lambda v: np.array(v, float) / np.linalg.norm(v)

# Where each sleeve ends, which way it points there, and how each hand lies: along the fingers, out of
# its back, and towards its thumb.
ELBOW = {"l": np.array([.40, 1.05, .10]), "r": np.array([-.39, 1.00, .06])}
CUFF = {"l": np.array([.476, 1.105, .385]), "r": np.array([-.272, .930, .318])}
REST = {}
for k_, along_, back_ in (("l", (.06, .20, 1.), (0, -1., .20)), ("r", (.50, -.62, .58), (-.25, .62, .72))):
    a_ = unit(along_)
    b_ = unit(np.array(back_) - a_ * (a_ @ np.array(back_)))
    REST[k_] = (a_, b_, np.cross(a_, b_) if k_ == "l" else np.cross(b_, a_))
BIG = 1.14
# Whether he has his hood up. Down, it lies in folds behind his neck and his hair falls free.
HOODED = os.environ.get("HOODED") == "1"
HEAD, SKULL = (0, 1.765, -.010), (.150, .196, .172)
# Across, how far along, the lengths of its three bones, how thick, how far it bends at each joint and how it spreads.
FINGERS = [
    (.033, .097, (.040, .025, .019), 1.00, (6, 24, 40), 8), (.011, .101, (.045, .029, .020), 1.03, (10, 32, 50), 1),
    (-.011, .097, (.041, .027, .019), .98, (16, 42, 62), -6), (-.031, .088, (.031, .020, .017), .86, (22, 50, 74), -14),
]


def ease(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def laid(p, k):
    """These places as the hand sees them: towards the thumb, out of its back, along it."""
    a, b, s = REST[k]
    w = CUFF[k] + unit(CUFF[k] - ELBOW[k]) * .004
    q = [p[i] - w[i] for i in range(3)]
    return [sum(q[i] * v[i] for i in range(3)) / BIG for v in (s, b, a)]


def bones(k):
    """Every joint of the four fingers, in the hand's own terms."""
    more = 1. if k == "l" else 1.25
    for s, a, long_, thick, bends, spread in FINGERS:
        at, chain = np.array([s, 0., a]), []
        for n, (d, c) in enumerate(zip(long_, bends)):
            c, g = np.radians(c * more), np.radians(spread)
            to = at + d * np.array([np.sin(g) * np.cos(c), -np.sin(c), np.cos(g) * np.cos(c)])
            chain.append((at, to, np.array([.0128, .0120, .0110, .0090][n]) * thick, np.array([.0120, .0110, .0090][n]) * thick))
            at = to
        yield chain


def hand(p, k):
    """Palm, four jointed fingers, a thumb and the wrist they grow from."""
    q = laid(p, k)
    d = ellipsoid(q, (0, -.003, .052), (.041, .0155, .056))
    for s, a, *_ in FINGERS:
        d = smin(d, cone(q, (s * .60, .001, .002), (s, .001, a), .0160, .0142), .010)
        d = smin(d, ellipsoid(q, (s, .0075, a - .002), (.0105, .0085, .0115)), .006)       # knuckles
    d = smin(d, ellipsoid(q, (.026, -.010, .036), (.0175, .0150, .031)), .010)               # the ball of the thumb
    d = smin(d, ellipsoid(q, (-.027, -.008, .038), (.0140, .0130, .034)), .010)
    d = np.maximum(d, -ellipsoid(q, (-.002, -.026, .058), (.022, .013, .028)) - .002)         # the hollow of the palm
    wrist = [q[0], q[1] * 1.28, q[2]]
    d = smin(d, cone(wrist, (0, 0, -.11), (0, 0, .012), .0290, .0275), .016)
    for a, b, ra, rb in ((( .022, -.006, .018), (.053, -.016, .052), .0170, .0146), ((.053, -.016, .052), (.066, -.025, .083), .0138, .0122), ((.066, -.025, .083), (.069, -.033, .108), .0122, .0088)):
        d = smin(d, cone(q, a, b, ra, rb), .007)
    for chain in bones(k):
        one = np.minimum.reduce([cone(q, *c) for c in chain])
        d = smin(d, one, .0045)
    return np.maximum(d, -(q[2] + .075)) * BIG


def sleeve(p, k, wr):
    """From the shoulder over the elbow to a cuff, closed and dark at its end."""
    side = 1 if k == "l" else -1
    e, c = ELBOW[k], CUFF[k]
    d = smin(cone(p, (.26 * side, 1.32, .02), e, .105, .100), cone(p, e, c, .100, .108), .05) - wr
    ax = unit(c - e)
    return np.maximum(d, sum((p[i] - c[i]) * ax[i] for i in range(3)) + .012)


def cuffs(p):
    """The rolled edge of each sleeve."""
    out = []
    for k in "lr":
        ax, c = unit(CUFF[k] - ELBOW[k]), CUFF[k]
        q = [p[i] - c[i] for i in range(3)]
        h = sum(q[i] * ax[i] for i in range(3))
        r = np.sqrt(np.maximum(sum(q[i] ** 2 for i in range(3)) - h * h, 0))
        turn = np.arctan2(q[0], q[1])
        out.append(length((r - .099 - .004 * np.sin(turn * 5 + 1.)) * .92, h * .62) - .0205 - .002 * np.sin(turn * 9))
    return np.minimum(*out)


# His picture's gold, from its darkest to its brightest: how bright, and the red, green and blue of it.
GILT = np.array([[0, 6, 3, 1], [20, 32, 19, 5], [40, 60, 38, 10], [60, 84, 57, 19], [80, 106, 74, 29], [100, 131, 97, 42], [120, 151, 117, 57],
                 [140, 171, 137, 73], [160, 191, 158, 91], [180, 208, 179, 110], [200, 226, 199, 134], [220, 241, 221, 168], [240, 250, 236, 195], [255, 255, 246, 220]], float)


# The mask, measured from his picture: across as a share of its half width, up as a share of its half height.
UPPER = PchipInterpolator([0, .04, .10, .17, .25, .35, .42, .47, .50], [-.312, -.306, -.286, -.272, -.300, -.385, -.490, -.600, -.648])
LOWER = PchipInterpolator([0, .20, .35, .45, .50, .62, .80], [-.508, -.528, -.575, -.622, -.650, -.715, -.80])


def bulge(t):
    """A rounded edge: nothing at 0, full height at 1."""
    return np.sqrt(np.maximum(1 - (1 - np.clip(t, 0, 1)) ** 2, 0))


def face(p):
    """The mask, and how far each point is inside its eyes and its mouth."""
    x, y, z = p
    u, v = x / .150, (y - 1.735) / .205
    a = np.abs(u)                     # the same grief on both sides
    d = ellipsoid(p, (0, 1.735, .150), (.150, .205, .130))
    reach = np.minimum(a, .8)
    # Two raised leaves on the brow under a high arch, parted by a seam.
    brow = .20 + .40 * np.clip(1 - a / .86, 0, 1) ** 1.35
    arch = np.hypot(u / .86, (v - .12) / .73)
    edge = np.minimum((v - brow) * .205, a * .150 + .0010 + np.clip(.60 - v, 0, 1))
    leaf = bulge(edge / .017) * (v > brow) * (1 - ease((arch - .96) / .05))
    under = np.exp(-np.clip(brow - v, 0, None) / .17)
    out = ease((arch - .97) / .06) * ease((v - .12) / .55)          # the top of the head, which runs out at the temples
    lift = np.maximum(.0125 * leaf * ease((v - .10) / .14), .0125 * out) + .0030 * (1 - under) * (v < brow)
    groove = np.exp(-((arch - .965) / .020) ** 2) * ease((v - .16) / .12)
    line = np.exp(-((arch - 1.012) / .020) ** 2) * ease((v - .16) / .16)
    seam = np.exp(-(u / .020) ** 2) * ease((v - .585) / .03)
    # A long straight nose with a keen ridge, cut off where the mouth begins.
    long_ = np.clip((.46 - v) / .76, 0, 1)
    wide = .115 + .055 * long_
    nose = long_ ** 1.15 * (.0250 * np.exp(-(a / wide) ** 2) + .0085 * np.exp(-(a / .030) ** 2)) + .0045 * np.exp(-(a / .034) ** 2) * ease((.44 - v) / .05) * (v > -.4)
    nose = nose * (1 - ease((-.300 - v) / .022))
    cheek = .0085 * np.exp(-(((a - .60) / .20) ** 2 + ((v + .16) / .20) ** 2)) - .0040 * np.exp(-(((a - .34) / .10) ** 2 + ((v + .10) / .20) ** 2))
    # Slanting eyes with a thin raised edge.
    ex, ey = (a - .445) * .391, (v - .170) * .450
    along, over = ex * .866 - ey * .5, ex * .5 + ey * .866
    eyes = (np.hypot(along / .119, over / .0415) - 1) * .0415 * .42
    lid = np.exp(-((eyes - .0042) / .0034) ** 2)
    # The mouth: drawn down at its corners, with a rolled lip beneath that runs on to the jaw.
    top, low = UPPER(np.minimum(reach, .5)), LOWER(reach)
    mouth = np.where(a < .5, np.maximum(v - top, low - v), np.hypot((a - .5) * .73, v + .648)) * .205
    lip = np.exp(-((v - low + .034) / .021) ** 2) * (1 - ease((a - .47) / .17))
    upper = np.exp(-(np.clip((v - top) - .012, 0, None) / .040) ** 2) * (v > top) * ease((a - .02) / .08) * (1 - ease((a - .44) / .08))
    chin = .0075 * np.exp(-((a / .40) ** 2 + ((v + .78) / .13) ** 2))
    rim = np.exp(-((np.hypot(u, v) - .945) / .028) ** 2)
    d = d - lift + .0035 * groove - .0032 * line + .0050 * seam - nose - cheek - .0032 * lid - .0075 * lip - .0042 * upper - chin - .0032 * rim
    into = np.minimum(eyes, mouth)
    hole = np.maximum(-into, 0) * (z > .15)
    return d + np.minimum(hole * 5.0, .055), (into < .0012) & (z > .15)


# What rubbing has left of the relief on his coin.
DENTS = [(.030 * np.sqrt(a_) * np.cos(b_ * 6.283), .030 * np.sqrt(a_) * np.sin(b_ * 6.283), k_, np.cos(c_ * 3.14), np.sin(c_ * 3.14), w_, w_ * h_)
         for a_, b_, c_, k_, w_, h_ in zip(*(np.random.default_rng(21).random((6, 26)) * np.array([[1], [1], [1], [.0036], [.00005], [5.]]) + np.array([[0], [0], [0], [-.0012], [.00002], [1.]])))]


def jewel(p, at, r, thick, beads):
    """A ring of beads, facing forwards."""
    x, y, z = (p[i] - at[i] for i in range(3))
    turn = np.arctan2(y, x)
    return length(np.hypot(x, y) - r, z) - thick * (.80 + .20 * np.abs(np.cos(turn * beads / 2)))


def world(p):
    x, y, z = p
    th = np.arctan2(x, z)
    r = np.hypot(x, z * 1.18)
    low = np.clip((1.45 - y) / 1.4, 0, 1)
    folds = (.030 * np.sin(th * 9 + np.sin(y * 3.1) * .9) + .016 * np.sin(th * 17 + y * 4.0 + 1.3) + .008 * np.sin(th * 31 - y * 7)) * low ** .7
    hem = .030 * np.sin(th * 7 + .7) + .018 * np.sin(th * 16)
    girth = .215 + .20 * low ** 1.15 + .05 * np.exp(-((y - 1.30) / .16) ** 2)
    cloak = np.maximum((r - girth - folds) * .72, np.maximum(.045 + hem * .6 - y, y - 1.50))
    mantle = ellipsoid(p, (0, 1.36, -.01), (.335, .20, .225)) - .010 * np.sin(th * 11 + y * 8) * np.clip((1.45 - y) * 4, 0, 1)
    collar = np.abs(ellipsoid(p, (0, 1.40, .01), (.275, .125, .205))) - .022
    cloak = smin(cloak, mantle, .07)
    cloak = smin(cloak, collar, .035)
    # Open down the front, so the coat beneath shows between its edges.
    part = .045 + .115 * np.clip((1.22 - y) / 1.1, 0, 1)
    slit = np.maximum(np.abs(x + .012 * np.sin(y * 9)) - part, np.maximum(-z, y - 1.24))
    cloak = np.maximum(cloak, -slit)
    if HOODED:
        hood = ellipsoid(p, (0, 1.765, -.015), (.235, .290, .245))
        hood = smin(hood, ellipsoid(p, (0, 1.99, -.10), (.075, .13, .17)), .13)
        hood = hood - .0035 * np.sin(np.arctan2(x, y - 1.7) * 7 + z * 22)
        lip = ellipsoid(p, (0, 1.725, .20), (.178, .245, .24))
        hood = np.maximum(hood, -lip)
        cloak = smin(cloak, hood, .035)
    else:
        # Round the neck and down between the shoulders, soft and heavy.
        tilt = z + .055 + .34 * (y - 1.47)
        round_ = np.hypot(x / 1.10, tilt * .98)
        roll = length((round_ - .182) * .95, (y - 1.468 + .30 * np.minimum(z + .05, .16)) * 1.0) - (.050 + .020 * np.clip(-z / .2, 0, 1))
        roll = roll - .010 * np.sin(np.arctan2(x, z) * 5 + 1.1) - .006 * np.sin(np.arctan2(x, z) * 11 + y * 20)
        sack = ellipsoid(p, (0, 1.375, -.235), (.190, .165, .088)) - .012 * np.sin(x * 26 + np.sin(y * 9)) * np.clip((1.52 - y) * 5, 0, 1)
        cloak = smin(cloak, smin(roll, sack, .05), .030)
    # His right arm lies under the cloak; the left comes out, palm up.
    wr = .0045 * np.sin((y * 2 + x * 3) * 22 + z * 9)
    cloak = smin(cloak, np.minimum(sleeve(p, 'l', wr), sleeve(p, 'r', wr)), .03)
    coat = (np.hypot(x, z * 1.15) - (.185 + .125 * np.clip((1.3 - y) / 1.2, 0, 1)) - .010 * np.sin(th * 13)) * .8
    coat = np.maximum(coat, np.maximum(.20 - y, y - 1.40))
    legs = np.minimum(cone(p, (-.12, .55, .05), (-.13, .12, .07), .09, .075), cone(p, (.12, .55, .05), (.13, .12, .07), .09, .075))
    boots = np.minimum(ellipsoid(p, (-.12, .045, .19), (.062, .055, .16)), ellipsoid(p, (.12, .045, .19), (.062, .055, .16)))
    coat = np.minimum(coat, smin(legs, boots, .04))
    glove = np.minimum(hand(p, 'l'), hand(p, 'r'))
    # Gold: the mask, a clasp, a belt buckle, the cloak's trimmed edge and a coin above his palm.
    mask, holes = face(p)
    clasp = jewel(p, (0, 1.275, .2475), .056, .0088, 30)
    clasp = np.minimum(clasp, ellipsoid(p, (0, 1.275, .2460), (.0475, .0475, .0275)))
    belt = np.maximum(np.abs(y - .97) - .034, np.hypot(x, z * 1.15) - (.238 + .008 * np.sin(th * 13)))
    buckle = np.minimum(length(np.hypot(x, y - .97) - .0415, z - .2160) - .0082, length(np.hypot(x, y - .97) - .0285, z - .2150) - .0068)
    over = np.abs(x + .012 * np.sin(y * 9)) - part - .010
    braid = .0032 * np.cos(over * 2 * np.pi / .0098) + .0010 * np.sin(y * 520 + over * 260)
    trim = np.maximum(np.abs(over) - .0145, np.maximum(np.maximum(r - girth - folds - .0130 - braid, girth + folds - .075 - r), np.maximum(.06 + hem * .6 - y, np.maximum(y - 1.235, -z)))) * .72
    q = np.hypot(x - .487, y - 1.275)
    worn = sum(k * np.exp(-(((x - .487 - i) * c + (y - 1.275 - j) * t) ** 2 / w + ((y - 1.275 - j) * c - (x - .487 - i) * t) ** 2 / h)) for i, j, k, c, t, w, h in DENTS)
    coin = np.maximum(q - .0520, np.abs(z - .50) - (.0068 + .0034 * ease((q - .0400) / .0035) + worn * (q < .040)))
    coin = np.minimum(coin, length(q - .0485, np.abs(z - .50) - .0088) - .0030)
    gold = np.minimum.reduce([mask, clasp, buckle, trim, coin])
    inside = ellipsoid(p, (0, 1.75, .0), (.19, .24, .17)) if HOODED else np.maximum(ellipsoid(p, HEAD, SKULL), z - .165)
    cloak = np.minimum(cloak, cuffs(p))
    if not HOODED:
        glove = np.minimum(glove, cone(p, (0, 1.38, -.015), (0, 1.66, .005), .092, .080))
    leather = np.minimum(coat, belt)
    all_ = np.stack([cloak, leather, gold, inside, glove])
    return all_, holes


def paint(p, mat, holes, grain, blotch):
    worn = np.clip(1.15 - p[1] * .9, 0, 1)[..., None] ** 3
    weave = np.sin(p[0] * 900) * np.sin(p[1] * 900)
    base = np.full(mat.shape + (3,), .003)
    green = np.array([.008, .036, .017]) * (1 + .55 * grain + .55 * blotch + .06 * weave)[..., None]
    base[mat == CLOTH] = (green * (1 - .55 * worn) + np.array([.030, .024, .016]) * .55 * worn)[mat == CLOTH]
    base[mat == LEATHER] = (np.array([.034, .020, .013]) * (1 + .9 * grain + .4 * blotch)[..., None])[mat == LEATHER]
    skin, sleeve_in = np.array([.034, .0175, .0120]) * (1 + .5 * grain + .25 * blotch)[..., None], np.zeros(mat.shape, bool)
    for k in "lr":
        q = laid(p, k)
        pale = np.clip(-q[1] / .010, 0, 1) * np.clip((q[2] + .01) / .03, 0, 1)
        skin = skin * (1 + pale[..., None] * np.array([.62, .78, .92]))
        for chain in bones(k):
            a, b, _, r = chain[-1]
            d = (b - a) / np.linalg.norm(b - a)
            t = sum((q[i] - a[i]) * d[i] for i in range(3)) / np.linalg.norm(b - a)
            up = np.array([0, 1., 0]) - d * d[1]
            up /= np.linalg.norm(up)
            h = sum((q[i] - a[i] - d[i] * t * np.linalg.norm(b - a)) * up[i] for i in range(3))
            nail = (t > .66) & (t < 1.26) & (h > r * .60) & (np.abs(q[0] - a[0] - d[0] * t * np.linalg.norm(b - a)) < r * .62)
            skin = np.where(nail[..., None], np.array([.082, .052, .040]), skin)
        ax, c = unit(CUFF[k] - ELBOW[k]), CUFF[k]
        h = sum((p[i] - c[i]) * ax[i] for i in range(3))
        r = np.sqrt(np.maximum(sum((p[i] - c[i]) ** 2 for i in range(3)) - h * h, 0))
        sleeve_in |= (r < .088) & (np.abs(h + .012) < .012)
    base[mat == GLOVE] = skin[mat == GLOVE]
    base[(mat == CLOTH) & sleeve_in] *= .12
    if not HOODED:          # hair, close to the skull
        base[mat == DARK] = (np.array([.0060, .0046, .0038]) * (1 + .8 * grain)[..., None])[mat == DARK]
    deep = np.select([mat == CLOTH, mat == GOLD], [1.0, .22], .7)
    return base, deep, mat == CLOTH, (mat == LEATHER) | (mat == GLOVE), (mat == GOLD) & ~holes


def carried(p):
    x, y, z = p
    left, chest = ease(.5 + x / .14), ease((y - .95) / .22)
    m = (np.abs(x), y, z)
    reach = np.where(x > 0, smin(cone(p, (.26, 1.32, .02), (.40, 1.05, .10), .105, .10), cone(p, (.40, 1.05, .10), (.50, 1.12, .50), .10, .13), .05),
                     smin(cone(p, (-.26, 1.32, .02), (-.39, 1.0, .06), .105, .10), cone(p, (-.39, 1.0, .06), (-.18, .91, .46), .10, .12), .05))
    a = ease(.55 - reach / .10) * (1 - ease((y - 1.36) / .1))
    fore = ease((np.where(x > 0, 1.17, 1.12) - y + .5 * np.clip(z - .08, 0, 1)) / .16)
    head = ease((y - 1.46) / .12)
    if not HOODED:          # the hood that lies on his shoulders stays there when he turns his head
        head = ease((y - 1.50) / .09) * ease(1 - np.minimum(ellipsoid(p, HEAD, SKULL), ellipsoid(p, (0, 1.60, .0), (.085, .16, .085))) / .045)
    leg = .45 * ease((.75 - y) / .6)
    rest = 1 - a
    w = {"head": rest * head, "chest": rest * (1 - head) * chest, "body": rest * (1 - head) * (1 - chest) * (1 - leg)}
    for s, k in (("l", left), ("r", 1 - left)):
        w["arm_" + s], w["forearm_" + s] = a * (1 - fore) * k, a * fore * k
        w["leg_" + s] = rest * (1 - head) * (1 - chest) * leg * k
    return w


def cloaked(p):
    d = world(p)[0]
    return np.minimum.reduce([d[CLOTH], d[LEATHER], d[DARK]])


def mane():
    """His hair with the hood down: ropes from all over his head, lying over one another, down past the mask, over
    his shoulders and down his back."""
    rng = np.random.default_rng(12)
    c, k = np.array(HEAD), np.array(SKULL)
    out = []
    rows = [(87, 9, 0), (74, 12, 0), (58, 16, 1), (40, 18, 2), (22, 20, 3), (4, 22, 4)]           # how high on the head, how many, which layer
    for high, many, layer in rows:
        for i in range(many):
            a = np.radians((i + .5 * (layer % 2) + .25) / many * 360 + rng.uniform(-6, 6))
            a = (a + np.pi) % (2 * np.pi) - np.pi
            e = np.radians(high + rng.uniform(-5, 5))
            bare = np.radians(np.interp(high, [0, 25, 45, 60, 72], [62, 58, 46, 22, 0]))      # where the mask is
            if abs(a) < bare:
                a = np.sign(a or 1) * (bare + abs(a) / max(bare, .01) * .22)
            lift = .010 + .0125 * (4 - layer) + rng.uniform(0, .006)                    # what grows higher lies outermost
            path, turn = [], a
            # Along the skull to its widest, parting to either side of the mask as it comes down.
            for q in np.linspace(e, np.radians(-14), 7):
                part = np.radians(np.interp(np.degrees(q), [-14, 20, 45, 64, 80], [60, 56, 42, 12, 0]))
                turn = np.sign(turn or 1) * max(abs(turn), part)
                way = np.array([np.sin(turn) * np.cos(q), np.sin(q), np.cos(turn) * np.cos(q)])
                path.append(c + way * (k + lift))
            end = rng.uniform(1.235, 1.40) - .03 * np.cos(turn)
            last = path[-1]
            r0 = np.hypot(last[0], last[2])
            turn = np.arctan2(last[0], last[2])
            drift = rng.uniform(-.10, .10)
            for n, y in enumerate(np.linspace(last[1] - .035, end, 9)):
                b = turn + drift * (n + 1) / 9
                r = np.linspace(.62, .02, 151)
                d = cloaked((r * np.sin(b), np.full(len(r), y), r * np.cos(b)))
                on = np.nonzero(d < 0)[0]
                rest = (r[on[0]] if len(on) else .1) + .008 + .010 * (4 - layer) * .55
                rest = min(rest, np.hypot(path[-1][0], path[-1][2]) + .030)
                free = r0 + .004 * (n + 1)
                path.append(np.array([np.sin(b), 0, np.cos(b)]) * max(free if y > 1.50 else min(free, rest + .03), rest if y < 1.56 else 0) + np.array([0, y, 0]))
            path = np.array(path)
            for _ in range(2):
                path[1:-1] = (path[:-2] + 2 * path[1:-1] + path[2:]) / 4
            fat = np.interp(np.linspace(0, 1, len(path)), [0, .1, .75, .95, 1], [.0140, .0190, .0172, .0125, .0050]) * rng.uniform(.85, 1.2)
            out.append((path, fat))
    # From the parting itself, over the top of his head to either side.
    for side in (1, -1):
        for i, high in enumerate([47, 53, 59, 65, 71, 77, 84]):
            high, lift = high + rng.uniform(-1.5, 1.5), .030 + .004 * (i % 3)
            path = []
            for t in np.linspace(0, 1, 9):
                q = np.radians(high + (-14 - high) * t ** 1.15)
                turn = side * np.radians(np.interp(t, [0, .12, .35, .65, 1], [3, 20 + 2 * i, 44 + 3 * i, 57 + 4 * i, 62 + 5 * i]))
                way = np.array([np.sin(turn) * np.cos(q), np.sin(q), np.cos(turn) * np.cos(q)])
                path.append(c + way * (k + lift * np.interp(t, [0, .15, 1], [.45, 1., .9])))
            last = path[-1]
            b0, end = np.arctan2(last[0], last[2]), rng.uniform(1.23, 1.36)
            for n, y in enumerate(np.linspace(last[1] - .035, end, 9)):
                b = b0 + rng.uniform(-.05, .05) * (n + 1) / 9
                r = np.linspace(.62, .02, 151)
                d = cloaked((r * np.sin(b), np.full(len(r), y), r * np.cos(b)))
                on = np.nonzero(d < 0)[0]
                rest = min((r[on[0]] if len(on) else .1) + .024 + .003 * (i % 3), np.hypot(path[-1][0], path[-1][2]) + .028)
                free = np.hypot(last[0], last[2]) + .004 * (n + 1)
                path.append(np.array([np.sin(b), 0, np.cos(b)]) * max(free if y > 1.50 else min(free, rest + .03), rest if y < 1.56 else 0) + np.array([0, y, 0]))
            path = np.array(path)
            for _ in range(2):
                path[1:-1] = (path[:-2] + 2 * path[1:-1] + path[2:]) / 4
            out.append((path, np.interp(np.linspace(0, 1, len(path)), [0, .06, .75, .95, 1], [.0110, .0180, .0170, .0125, .0050]) * rng.uniform(.92, 1.15)))
    # From the parting at the top of the mask, close about its edge and down before his shoulders.
    for side in (1, -1):
        for layer, (grow, deep, first, last_) in enumerate([(1.055, .158, 3, 82), (1.115, .140, 1, 88), (1.175, .118, 2, 92), (1.235, .092, 4, 96), (1.285, .062, 6, 99)]):
            path = []
            for t in np.linspace(0, 1, 8):
                th = np.radians(first + (last_ - first) * t)
                g = grow + .035 * t + rng.uniform(-.006, .006)
                path.append(np.array([side * .150 * np.sin(th) * g, 1.735 + .205 * np.cos(th) * (1.045 + .022 * layer) - .004 * layer, deep - .045 * t + .012 * np.sin(np.pi * t)]))
            last = path[-1]
            end, b0 = rng.uniform(1.20, 1.31) + .012 * layer, np.arctan2(last[0], last[2])
            for n, y in enumerate(np.linspace(last[1] - .045, end, 9)):
                b = b0 + side * rng.uniform(-.004, .010) * (n + 1) - side * .010 * n
                r = np.linspace(.62, .02, 151)
                d = cloaked((r * np.sin(b), np.full(len(r), y), r * np.cos(b)))
                on = np.nonzero(d < 0)[0]
                rest = min((r[on[0]] if len(on) else .1) + .010 + .0055 * layer, np.hypot(path[-1][0], path[-1][2]) + .026)
                free = np.hypot(last[0], last[2]) + .003 * (n + 1)
                path.append(np.array([np.sin(b), 0, np.cos(b)]) * max(free if y > 1.50 else min(free, rest + .03), rest if y < 1.56 else 0) + np.array([0, y, 0]))
            path = np.array(path)
            for _ in range(2):
                path[1:-1] = (path[:-2] + 2 * path[1:-1] + path[2:]) / 4
            out.append((path, np.interp(np.linspace(0, 1, len(path)), [0, .1, .75, .95, 1], [.0130, .0180, .0170, .0125, .0050]) * rng.uniform(.92, 1.15)))
    return out


def strands():
    if not HOODED:
        return mane()
    return under_hood()


def under_hood():
    """His hair: ropes of it that hang out of the hood, down both sides of the mask and all round from under
    its edge, over the collar. Each is a path and how thick the hair is along it."""
    rng = np.random.default_rng(5)
    out = []
    before = [34, 38, 42.5, 46, 50, 54, 58.5, 63]
    behind = [71, 81, 90, 98, 108, 116, 126, 135, 143, 153, 162, 169, 177]
    for side in (1, -1):
        for i, a in enumerate(np.radians(before + behind)):
            a = (a + rng.uniform(-.02, .02) * (1 if i < 8 else 2)) * side
            front = i < 8
            top, end = (1.665 - .014 * i, 1.285 + .012 * i) if front else (1.545, 1.345 + .030 * np.cos(i * 2.4))
            ys = np.linspace(top, end + rng.uniform(-.065, .055), 9)
            path = []
            for n, y in enumerate(ys):
                b = a * (1 + .035 * n / 8) + rng.uniform(-.022, .022) * n / 5
                r = np.linspace(.60, .02, 146)
                d = cloaked((r * np.sin(b), np.full(len(r), y), r * np.cos(b)))
                on = np.nonzero(d < 0)[0]
                skin_ = r[on[0]] if len(on) else .16
                least = .207 + .002 * i if front else .205
                path.append([b, y, least if y > (1.52 if front else 1.505) else max(skin_ + .010, least)])
            path = np.array(path)
            r = np.maximum.accumulate(path[:, 2]) + (.008 if i % 2 else 0)
            r[1:-1] = (r[:-2] + 2 * r[1:-1] + r[2:]) / 4
            out.append((np.c_[r * np.sin(path[:, 0]), path[:, 1], r * np.cos(path[:, 0])],
                        np.interp(np.linspace(0, 1, 9), [0, .15, .8, 1], [.0135, .0175, .0150, .0050]) * rng.uniform(.80, 1.18)))
    return out


def hands(p):
    left = p[0] > 0
    return {"forearm_l": left * 1., "forearm_r": 1. - left}


PARTS = [
    ("cloak", cloaked, (-.62, -.03, -.55), (.68, 2.16, .62), .031, carried),
    ("hands", lambda p: np.minimum(hand(p, "l"), hand(p, "r")), (-.36, .70, .24), (.64, 1.36, .72), .0050, hands),
    ("cuffs", cuffs, (-.44, .78, .20), (.62, 1.26, .46), .0135, hands),
    ("mask", lambda p: np.maximum(world(p)[0][GOLD], 1.49 - p[1]), (-.20, 1.47, .09), (.20, 1.97, .34), .0056, lambda p: {"head": 1.}),
    ("trim", lambda p: np.maximum(np.maximum(world(p)[0][GOLD] - .001, p[1] - 1.212), np.maximum(p[0] - .36, .056 - np.hypot(p[0], p[1] - .97))), (-.26, .03, .10), (.26, 1.24, .50), .0125, carried),
    ("clasp", lambda p: np.maximum(world(p)[0][GOLD], np.maximum(np.hypot(p[0], p[1] - 1.275) - .075, .232 - p[2])), (-.08, 1.20, .225), (.08, 1.36, .30), .0062, carried),
    ("buckle", lambda p: np.maximum(world(p)[0][GOLD], np.hypot(p[0], p[1] - .97) - .056), (-.07, .905, .19), (.07, 1.04, .24), .0066, carried),
    ("coin", lambda p: np.maximum(world(p)[0][GOLD], .40 - p[0]), (.42, 1.21, .475), (.555, 1.34, .525), .0058, hands),
]
PIVOTS = {
    "body": (0, .90, 0), "chest": (0, 1.05, 0), "head": (0, 1.50, .02), "arm_l": (.24, 1.34, .02), "arm_r": (-.24, 1.34, .02),
    "forearm_l": (.40, 1.05, .10), "forearm_r": (-.39, 1.0, .06), "held_l": (.485, 1.13, .47), "held_r": (-.20, .915, .43),
    "leg_l": (.12, .80, .03), "leg_r": (-.12, .80, .03), "shin_l": (.125, .42, .06), "shin_r": (-.125, .42, .06), "cape": (0, 1.3, -.2),
}
TALL, DENSITY, FINER, COARSE = 2.10, .42, {"mask": 2.6, "hands": 2.2, "cuffs": 1.1, "coin": 2.4, "clasp": 2.2, "buckle": 2.0, "trim": 1.3}, 1.9
# How coarse each piece may get for phones.
LEAST = {"hands": 1.9, "mask": 2.1, "trim": 1.7, "clasp": 1.7, "buckle": 1.8, "coin": 1.6}
# These are painted from finished pictures of him, seen from four sides; the rest keeps the paint described here.
FILE = "golden_mask_hooded" if HOODED else "golden_mask"
PICTURED = ("cloak",)


def own(p):
    """Where the pictures show something that is no longer so: the old torn sleeves about his hands."""
    gap = lambda k: length(*[p[i] - CUFF[k][i] for i in range(3)])
    near = np.maximum((1 - ease((gap("l") - .30) / .08)) * ease((p[0] - .20) / .08), 1 - ease((gap("r") - .24) / .08))
    # Close about the clasp and the braid the pictures' own gold would show beside them.
    near = np.maximum(near, 1 - ease((world(p)[0][GOLD] - .010) / .012))
    if HOODED:
        return near
    # The pictures show his hood up and his hair before his shoulders: nothing above the chest is as they have it.
    return np.maximum(near, np.maximum(ease((p[1] - 1.30) / .08), ease((-.10 - p[2]) / .06) * ease((p[1] - 1.12) / .08)))


def kept(p):
    """What keeps the colour it is given here: his head and neck under the hair."""
    d = world(p)[0]
    return np.minimum(d[DARK], d[GLOVE]) < np.minimum(d[CLOTH], d[LEATHER]) - .004


def picture(root):
    """His picture for screens that cannot draw solids: the finished model from in front, in the game's light."""
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../sculpt"))
    import look
    w, h = 300, 430
    m = look.load(f"{root}/proto3d/models/hd/golden_mask.glb")
    high = m[0][:, 1].max()
    c, hit = look.game(m, np.radians(-12.), W=w * 4, H=h * 4, k=350 * 4 / high, low=250, L=(.92, .86, .74), D=(-.35, .55, .75), page=(0, 0, 0), cover=True)
    a = cv2.resize(hit.astype(np.float32), (w, h), interpolation=cv2.INTER_AREA)
    c = cv2.resize(c.astype(np.float32) * hit[..., None], (w, h), interpolation=cv2.INTER_AREA) / np.maximum(a, 1e-3)[..., None]
    ys, xs = np.nonzero(a > .1)
    box = slice(ys.min(), ys.max() + 1), slice(xs.min(), xs.max() + 1)
    a, c = np.pad(a[box], 3), np.pad(np.clip(c[box], 0, 255).astype(np.uint8), ((3, 3), (3, 3), (0, 0)))
    c = cv2.inpaint(c, (a < .16).astype(np.uint8), 3, cv2.INPAINT_TELEA)
    out = f"{root}/assets/sprites/golden_mask"
    cv2.imwrite(out + ".jpg", c, [cv2.IMWRITE_JPEG_QUALITY, 90])
    cv2.imwrite(out + ".a.png", (a * 255).astype(np.uint8))
    with open(out + ".idx", "wb") as f:
        f.write(struct.pack("<4H", 3, 3, a.shape[1] - 6, a.shape[0] - 6))


if __name__ == "__main__":
    picture(sys.argv[1])
