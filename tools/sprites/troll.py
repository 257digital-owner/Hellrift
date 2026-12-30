"""The Algorithm Troll, described as a solid. `figure3d.py` makes him a model.
Usage for a quick look: python3 -I troll.py <picture.png>"""
import os
import sys
import cv2
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from solid import cone, ellipsoid, length, render, smin

SKIN, RAGS, BONE, EYE, DARK, HAIR = range(6)


def union(*d):
    return np.minimum.reduce(d)


def limbs(p):
    """His arms with their hands, his claws, and his legs, both sides at once."""
    x, y, z = p
    m = (np.abs(x), y, z)
    # Arms too long for him, corded, and hands too big for those.
    arm = smin(cone(m, (.31, 1.36, -.02), (.49, 1.02, .00), .118, .078), cone(m, (.49, 1.02, .00), (.565, .66, .09), .086, .060), .03)
    arm = smin(arm, ellipsoid(m, (.355, 1.345, -.02), (.128, .150, .130)), .025)          # the shoulder
    arm = smin(arm, ellipsoid(m, (.425, 1.185, .055), (.066, .125, .066)), .022)          # before the arm
    arm = smin(arm, ellipsoid(m, (.440, 1.170, -.065), (.068, .135, .062)), .022)         # behind it
    arm = smin(arm, ellipsoid(m, (.545, .905, .050), (.072, .125, .062)), .022)
    arm = smin(arm, ellipsoid(m, (.515, .890, -.020), (.060, .135, .060)), .022)
    arm = smin(arm, ellipsoid(m, (.505, 1.020, -.055), (.045, .050, .040)), .02)          # the elbow
    for k in range(3):                                                                    # sinews
        arm = smin(arm, cone(m, (.530 + .018 * k, .80, .070 - .035 * k), (.568 + .006 * k, .62, .130 - .030 * k), .012, .010), .014)
    hand = ellipsoid(m, (.580, .555, .115), (.062, .090, .080))
    nails = np.full(x.shape, 9.)
    for k in range(4):
        zz = .040 + .052 * k
        hand = smin(hand, cone(m, (.580, .60, .07 + .025 * k), (.592, .490, zz + .012), .017, .020), .014)
        hand = smin(hand, cone(m, (.585, .50, zz), (.612, .400, zz + .015), .026, .021), .014)
        hand = smin(hand, ellipsoid(m, (.612, .400, zz + .015), (.027, .027, .027)), .008)      # knuckles
        hand = smin(hand, cone(m, (.612, .400, zz + .015), (.578, .325, zz + .034), .021, .016), .008)
        nails = union(nails, cone(m, (.577, .328, zz + .034), (.545, .235, zz + .062), .017, .002))
    hand = smin(hand, cone(m, (.545, .57, .17), (.500, .47, .222), .028, .020), .016)
    nails = union(nails, cone(m, (.501, .472, .220), (.476, .395, .250), .016, .002))
    arm = smin(arm, hand, .03)
    leg = smin(cone(m, (.155, .70, .02), (.205, .42, .07), .145, .090), cone(m, (.205, .42, .07), (.205, .11, .00), .088, .060), .035)
    leg = smin(leg, ellipsoid(m, (.205, .425, .120), (.062, .062, .050)), .02)            # the knee
    leg = smin(leg, ellipsoid(m, (.215, .290, -.035), (.072, .130, .068)), .03)           # the calf
    leg = smin(leg, cone(m, (.200, .39, .125), (.205, .13, .062), .020, .016), .03)       # the shin
    foot = ellipsoid(m, (.212, .055, .075), (.088, .058, .160))
    for k in range(3):
        a = .150 + .058 * k
        foot = smin(foot, cone(m, (.18 + .03 * k, .09, .10), (a, .045, .225 - .012 * k), .022, .030), .014)
        nails = union(nails, cone(m, (a, .042, .250 - .012 * k), (a, .012, .315 - .012 * k), .018, .003))
    leg = smin(leg, foot, .035)
    return arm, leg, nails


def trunk(p):
    x, y, z = p
    m = (np.abs(x), y, z)
    skin = smin(ellipsoid(p, (0, .925, .075), (.275, .275, .245)), ellipsoid(p, (0, 1.26, -.02), (.300, .235, .215)), .09)
    skin = smin(skin, ellipsoid(p, (0, 1.43, -.135), (.255, .165, .170)), .07)
    skin = smin(skin, ellipsoid(m, (.170, 1.485, -.090), (.135, .072, .100)), .03)        # the neck's root, humped
    # Slabs of chest over ribs that show, over a belly that hangs in folds.
    skin = smin(skin, ellipsoid(m, (.135, 1.250, .150), (.128, .088, .062)), .022)
    skin = smin(skin, ellipsoid(m, (.225, 1.09, -.110), (.085, .190, .110)), .03)         # the back's wings
    for k in range(4):
        a = 1.150 - .058 * k
        skin = smin(skin, cone(m, (.265 - .006 * k, a + .030, .070), (.115 + .022 * k, a - .020, .205 + .010 * k), .017, .013), .016)
    fold = lambda at, bend, wide: np.exp(-((y - at - bend * x * x) / wide) ** 2) * (z > .02) * np.exp(-(x / .24) ** 4)
    skin = skin + .018 * fold(.845, .55, .013) + .014 * fold(.925, .30, .011) + .010 * fold(1.000, .10, .010)
    skin = skin + .016 * np.exp(-(x / .012) ** 2) * (z > .1) * (y > 1.15) * (y < 1.34)
    spine = np.maximum(ellipsoid(p, (0, 1.17, -.225), (.030, .40, .040)), y - 1.56)
    for k in range(7):
        spine = smin(spine, ellipsoid(p, (0, .92 + .092 * k, -.232 - .055 * np.sin(k / 6 * 3.1)), (.026, .030, .038)), .012)
    skin = smin(skin, spine, .03)
    arm, leg, nails = limbs(p)
    skin = smin(smin(skin, arm, .035), leg, .04)
    return skin, nails


def skull(p):
    """His head, his teeth, his eyes, the dark of his mouth and what hair he has."""
    x, y, z = p
    m = (np.abs(x), y, z)
    # The head hangs forward from between his shoulders: a low skull, and more jaw than anything.
    head = smin(ellipsoid(p, (0, 1.605, .130), (.158, .150, .180)), ellipsoid(p, (0, 1.470, .215), (.150, .100, .150)), .05)
    head = smin(head, cone(m, (.135, 1.52, .11), (.088, 1.420, .295), .046, .040), .03)   # the jaw's corner to its point
    head = smin(head, cone(m, (.0, 1.408, .335), (.070, 1.415, .315), .036, .034), .025)  # the chin, thrust out
    head = smin(head, ellipsoid(m, (.112, 1.560, .245), (.046, .036, .052)), .025)        # hard cheeks
    brow = cone(m, (.012, 1.634, .334), (.128, 1.664, .268), .036, .030)
    head = smin(head, brow, .022)
    for k in range(3):                                                                    # a brow in heavy furrows
        head = head + .008 * np.exp(-((y - 1.700 - .022 * k - .5 * x * x) / .006) ** 2) * (z > .16) * (m[0] < .12)
    sock = ellipsoid(m, (.066, 1.606, .338), (.044, .030, .056))
    head = -smin(-head, sock, .014)
    head = smin(head, cone(m, (.028, 1.582, .322), (.104, 1.590, .292), .010, .009), .012)
    head = smin(head, cone(m, (.034, 1.560, .326), (.112, 1.556, .292), .009, .008), .012)
    # A nose broken more than once: flat, wide, a little to one side.
    nose = smin(cone(p, (0, 1.632, .325), (.010, 1.578, .372), .021, .025), ellipsoid(p, (.006, 1.548, .366), (.036, .028, .034)), .014)
    nose = smin(nose, ellipsoid(m, (.036, 1.540, .345), (.026, .021, .030)), .012)
    nose = -smin(-nose, ellipsoid(m, (.021, 1.524, .372), (.012, .013, .022)), .006)
    head = smin(head, nose, .014)
    head = head + .010 * np.exp(-((m[0] - .062 - .55 * (1.545 - y)) / .007) ** 2) * (y < 1.560) * (y > 1.455) * (z > .22)
    c, sn = .90, .435                                                                     # torn ears, laid back
    q = (m[0] * c - m[1] * sn, m[0] * sn + m[1] * c, z + .35 * (m[0] - .16))
    e = (.225 * c - 1.600 * sn, .225 * sn + 1.600 * c, .060)
    ear = -smin(-ellipsoid(q, e, (.108, .042, .024)), ellipsoid(q, (e[0] + .012, e[1], e[2] + .028), (.078, .024, .022)), .010)
    ear = np.maximum(ear, -(length(q[0] - e[0] - .070, q[1] - e[1] + .040) - .024))
    head = smin(head, ear, .02)
    # The lower jaw closes outside the upper; its tusks stand over the lip.
    curve = 1.474 - 1.6 * m[0] ** 2
    lips = np.maximum(np.abs(y - curve) - .026, np.maximum(m[0] - .112, .2 - z))
    head = smin(head, np.maximum(head - .010, lips), .010)
    gape = np.maximum(np.abs(y - curve + .003 * np.sin(x * 90)) - .017 * np.clip(1 - (m[0] / .108) ** 4, 0, 1), np.maximum(m[0] - .106, .25 - z))
    inside = head + .030
    head = np.maximum(head, -gape)
    teeth = np.full(x.shape, 9.)
    front = lambda a: .352 - 3.6 * a * a
    for k, (a, h, r) in enumerate([(-.080, .118, .0215), (-.046, .046, .0145), (-.014, .036, .013), (.018, .048, .014), (.048, .034, .013), (.082, .096, .0215)]):
        b = 1.474 - 1.6 * a * a
        lean = .10 * a
        teeth = union(teeth, cone(p, (a, b - .030, front(a) - .006), (a + lean, b - .024 + h, front(a) + .026), r, .0045))
    for a in (-.068, -.040, -.012, .018, .044, .070):
        b = 1.474 - 1.6 * a * a
        teeth = union(teeth, cone(p, (a, b + .028, front(a) - .020), (a, b - .008, front(a) - .010), .010, .004))
    eye = ellipsoid(m, (.066, 1.602, .286), (.025, .021, .027))
    hair = np.full(x.shape, 9.)
    r = np.random.default_rng(4)
    for k in range(26):                                                                   # wet strings of it, hanging back
        t = r.uniform(-1.25, 1.25)
        at = lambda up, out: np.array([0, 1.605, .130]) + out * np.array([.158 * np.sin(t) * np.cos(up), .150 * np.sin(up), -.180 * np.cos(t) * np.cos(up)])
        u = r.uniform(.45, 1.25)
        a, b, c0 = at(u, .97), at(u - .45, 1.10), at(u - 1.0, 1.16)
        d = c0 + np.array([.10 * c0[0], -r.uniform(.05, .15), -r.uniform(.0, .03)])
        hair = union(hair, union(cone(p, a, b, .011, .011), union(cone(p, b, c0, .011, .009), cone(p, c0, d, .009, .004))))
    return head, teeth, eye, inside, hair


def warts(p, skin):
    x, y, z = p
    for c, r in [((.10, 1.715, .225), .011), ((-.128, 1.500, .245), .012), ((-.21, 1.33, .120), .018), ((-.15, .88, .270), .014), ((-.33, 1.44, .05), .016)]:
        skin = smin(skin, length(x - c[0], y - c[1], z - c[2]) - r, .012)
    return skin


def skirt(p, solid=False):
    x, y, z = p
    th = np.arctan2(x, z)
    hem = .055 * np.sin(th * 5 + 1) + .035 * np.sin(th * 13) + .020 * np.sin(th * 29)
    rags = np.hypot(x, z * 1.05 - .035) - (.300 + .035 * np.clip((.78 - y) / .3, 0, 1) + .012 * np.sin(th * 16 + y * 5))
    rags = rags - .012 if solid else np.abs(rags) - .012
    rags = np.maximum(rags, np.maximum(y - .790 - .02 * np.sin(th * 3), .455 + hem - y)) * .75
    rope = length(np.hypot(x, z * 1.05 - .035) - .315, y - .775 - .02 * np.sin(th * 3)) - .021 - .004 * np.sin(th * 60 + y * 90)
    rags = union(rags, rope)
    return rags


def world(p):
    skin, nails = trunk(p)
    head, teeth, eye, inside, hair = skull(p)
    return np.stack([warts(p, smin(skin, head, .07)), skirt(p), union(teeth, nails), eye, inside, hair]), None


def paint(p, mat, _, grain, blotch):
    x, y, z = p
    m = np.abs(x)
    k = lambda a: np.asarray(a)[..., None]
    # A dead grey-green hide, yellow where it is thin and nearly black in its folds.
    skin = np.array([.062, .066, .046]) * k(1 + .55 * grain + .75 * blotch)
    pale = np.clip(.5 + 2.2 * blotch, 0, 1) * np.exp(-((y - 1.05) / .22) ** 2) * (z > .05)
    skin = skin * (1 - .45 * k(pale)) + np.array([.115, .098, .064]) * .45 * k(pale)
    # Hide cracked like dry mud: fine lines closer together where it bends.
    crack = np.abs(np.sin(x * 47 + 11 * blotch + 5 * np.sin(y * 13)) + np.sin(y * 71 + 13 * grain + 6 * np.sin(x * 11 + z * 9)) + np.sin(z * 53 - 9 * blotch))
    skin = skin * k(1 - .55 * np.exp(-(crack / .16) ** 2)) * k(1 + .30 * np.clip(crack - 1.4, 0, 1))
    sore = np.exp(-(((m - .02) / .05) ** 2 + ((y - 1.545) / .03) ** 2)) * (z > .3) + .8 * np.exp(-((m - .11) / .05) ** 2 - ((y - 1.45) / .04) ** 2) * (z > .2)
    skin = skin * (1 - .5 * k(sore)) + np.array([.095, .030, .020]) * .5 * k(sore)
    under = np.exp(-(((m - .066) / .052) ** 2 + ((y - 1.598) / .036) ** 2)) * (z > .2)
    skin = skin * (1 - .85 * k(under)) + np.array([.014, .009, .009]) * .85 * k(under)
    # Old wounds across chest, shoulder and belly, healed badly.
    for (ax, ay, bx, by, wide) in [(-.22, 1.30, .02, 1.12, .0055), (-.19, 1.24, .05, 1.07, .0045), (.12, .97, .22, .87, .005), (.22, 1.40, .33, 1.28, .005)]:
        t = np.clip(((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2), 0, 1)
        off = np.hypot(x - ax - (bx - ax) * t, y - ay - (by - ay) * t) * (1 + .5 * grain)
        seam = np.exp(-(off / wide / 2.6) ** 2) * (z > 0)
        skin = skin * (1 - .35 * k(seam)) + np.array([.100, .066, .050]) * .35 * k(seam)
        cut = np.exp(-(off / wide) ** 2) * (z > 0)
        skin = skin * (1 - .8 * k(cut)) + np.array([.034, .010, .009]) * .8 * k(cut)
    dirt = np.clip(.22 + 1.05 * blotch + .8 * grain + .65 * np.clip(.62 - y, 0, 1) + .30 * np.exp(-((y - 1.33) / .10) ** 2), 0, .88)
    dirt = np.maximum(dirt, .80 * np.clip((.62 - y) * 5, 0, 1) * (m > .44))
    streak = np.clip(np.sin(x * 61 + 9 * blotch) * np.sin(z * 53 + 7 * blotch) * .5 + .5, 0, 1) ** 3
    dirt = np.clip(dirt + .30 * streak * (y > .8) * (y < 1.45), 0, .92)
    skin = skin * (1 - k(dirt)) + np.array([.020, .015, .010]) * k(dirt)
    drool = np.exp(-((m - .083 - .008 * np.sin(y * 40)) / .008) ** 2) * (y < 1.47) * (y > 1.37) * (z > .2)
    skin = skin * (1 - .6 * k(drool)) + np.array([.085, .075, .050]) * .6 * k(drool)
    skin = skin * .50
    base = skin
    for which, c in [(RAGS, [.026, .020, .015]), (BONE, [.130, .100, .050]), (HAIR, [.012, .010, .008])]:
        base[mat == which] = (np.array(c) * k(1 + .9 * grain + .6 * blotch))[mat == which]
    off = np.hypot(m - .064, y - 1.603)
    eye = np.where(k(np.hypot((m - .064) * 2.6, y - 1.603) < .0105), .002, np.where(k(off < .0165), np.array([.40, .15, .012]), np.array([.10, .055, .035])))
    base[mat == EYE] = eye[mat == EYE]
    base[mat == DARK] = np.array([.010, .003, .003])
    deep = np.select([mat == SKIN, mat == RAGS, mat == EYE], [.75, 1.2, .0], .4)
    wet = np.select([mat == SKIN, mat == EYE], [.9, 9.0], .2)
    return base, deep, (mat == RAGS) * 1., wet, np.zeros(mat.shape, bool)


def ease(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def carried(p):
    """Which joints carry each place on his body, and how much of it."""
    x, y, z = p
    m = (np.abs(x), y, z)
    arm = union(cone(m, (.31, 1.36, -.02), (.49, 1.02, .00), .125, .082), cone(m, (.49, 1.02, .00), (.58, .40, .11), .088, .09))
    a = ease(.5 + (np.maximum(ellipsoid(p, (0, 1.10, 0), (.31, .50, .27)), -.3) - arm) / .16)
    fore = ease((1.10 - y) / .16)
    leg = ease((.76 - y) / .22) * (1 - a)
    shin = ease((.49 - y) / .14)
    left = ease(.5 + x / .10)
    rest = np.clip(1 - a - leg, 0, 1)
    chest = ease((y - .92) / .22)
    w = {"chest": rest * chest, "body": rest * (1 - chest)}
    for s, k in (("l", left), ("r", 1 - left)):
        w["arm_" + s], w["forearm_" + s] = a * (1 - fore) * k, a * fore * k
        w["leg_" + s], w["shin_" + s] = leg * (1 - shin) * k, leg * shin * k
    return w


def draped(p):
    x, y, z = p
    k, left = .55 * ease((.70 - y) / .3), ease(.5 + x / .24)
    return {"body": 1 - k, "leg_l": k * left, "leg_r": k * (1 - left)}


def handed(p):
    left = p[0] > 0
    return {"forearm_l": left * 1., "forearm_r": 1. - left}


def hands(p):
    arm, _, nails = limbs(p)
    return union(np.maximum(arm, p[1] - .66), np.maximum(nails - .004, .2 - p[1]))


def head_whole(p):
    head, teeth, eye, *_ = skull(p)
    return smin(union(warts(p, head), teeth, eye), cone(p, (0, 1.36, .02), (0, 1.50, .10), .13, .12), .05)


# What `figure3d.py` lays a skin on: each part, the space it fills, how fine, and what carries it.
PARTS = [
    ("body", lambda p: np.maximum(warts(p, trunk(p)[0]), .64 - p[1] - 9. * (np.abs(p[0]) < .44)), (-.80, -.03, -.45), (.80, 1.66, .50), .034, carried),
    ("hands", hands, (-.72, .24, -.05), (.72, .70, .30), .0175, handed),
    ("head", head_whole, (-.42, 1.30, -.12), (.42, 1.86, .50), .0165, lambda p: {"head": 1.}),
    ("hair", lambda p: skull(p)[4] - .006, (-.30, 1.38, -.24), (.30, 1.80, .22), .012, lambda p: {"head": 1.}),
    ("rags", lambda p: skirt(p, True), (-.42, .33, -.40), (.42, .84, .44), .029, draped),
]
PIVOTS = {
    "body": (0, .82, 0), "chest": (0, 1.02, 0), "head": (0, 1.42, .06), "arm_l": (.31, 1.36, -.02), "arm_r": (-.31, 1.36, -.02),
    "forearm_l": (.49, 1.02, 0), "forearm_r": (-.49, 1.02, 0), "held_l": (.58, .52, .115), "held_r": (-.58, .52, .115),
    "leg_l": (.155, .70, .02), "leg_r": (-.155, .70, .02), "shin_l": (.205, .42, .07), "shin_r": (-.205, .42, .07), "cape": (0, 1.3, -.2),
}
TALL, DENSITY, FINER = 1.80, .30, {"head": 2.0, "hands": 1.3}


if __name__ == "__main__":
    c, hit = render(world, paint, 700, 980, key=(-.35, .75, .95), rim=.3)
    cv2.imwrite(sys.argv[1], (np.clip(c * hit[..., None], 0, 1)[..., ::-1] * 255).astype(np.uint8))
