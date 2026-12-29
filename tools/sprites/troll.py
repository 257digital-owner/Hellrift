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
    # Arms too long for him, and hands too big for those.
    arm = smin(cone(m, (.31, 1.36, -.02), (.49, 1.02, .00), .125, .082), cone(m, (.49, 1.02, .00), (.565, .66, .09), .088, .066), .05)
    arm = smin(arm, ellipsoid(m, (.535, .87, .03), (.085, .13, .085)), .05)
    hand = ellipsoid(m, (.580, .555, .115), (.070, .095, .078))
    nails = np.full(x.shape, 9.)
    for k in range(4):
        zz = .045 + .050 * k
        hand = smin(hand, cone(m, (.585, .50, zz), (.600, .405, zz + .015), .028, .023), .02)
        hand = smin(hand, cone(m, (.600, .405, zz + .015), (.578, .335, zz + .030), .025, .018), .012)
        nails = union(nails, cone(m, (.576, .335, zz + .032), (.558, .270, zz + .048), .016, .002))
    hand = smin(hand, cone(m, (.545, .57, .17), (.505, .47, .215), .028, .020), .02)
    nails = union(nails, cone(m, (.505, .47, .215), (.488, .415, .235), .015, .002))
    arm = smin(arm, hand, .04)
    leg = smin(cone(m, (.155, .70, .02), (.205, .42, .07), .150, .098), cone(m, (.205, .42, .07), (.205, .11, .00), .100, .070), .05)
    foot = ellipsoid(m, (.212, .055, .075), (.092, .062, .165))
    for k in range(3):
        a = .150 + .058 * k
        foot = smin(foot, ellipsoid(m, (a, .038, .225 - .012 * k), (.030, .034, .048)), .02)
        nails = union(nails, cone(m, (a, .040, .262 - .012 * k), (a, .022, .300 - .012 * k), .015, .003))
    leg = smin(leg, foot, .05)
    return arm, leg, nails

def trunk(p):
    x, y, z = p
    m = (np.abs(x), y, z)
    skin = smin(ellipsoid(p, (0, .93, .07), (.300, .315, .275)), ellipsoid(p, (0, 1.26, -.02), (.315, .235, .225)), .12)
    skin = smin(skin, ellipsoid(p, (0, 1.42, -.13), (.250, .185, .185)), .10)
    skin = skin + .012 * np.exp(-((y - .80 - .5 * x * x) / .016) ** 2) * (z > 0) + .010 * np.exp(-((y - 1.13 - .9 * x * x) / .018) ** 2) * (z > 0)
    skin = smin(skin, ellipsoid(m, (.135, 1.205, .165), (.115, .085, .075)), .05)
    spine = np.maximum(ellipsoid(p, (0, 1.17, -.235), (.035, .36, .045)), y - 1.5)
    skin = smin(skin, spine + .010 * np.cos(y * 57), .04)
    arm, leg, nails = limbs(p)
    skin = smin(smin(skin, arm, .07), leg, .06)
    return skin, nails


def skull(p):
    """His head, his teeth, his eyes, the dark of his mouth and what hair he has."""
    x, y, z = p
    m = (np.abs(x), y, z)
    # The head hangs forward from between his shoulders.
    head = smin(ellipsoid(p, (0, 1.595, .150), (.172, .195, .185)), ellipsoid(p, (0, 1.455, .215), (.160, .105, .135)), .07)
    head = smin(head, ellipsoid(m, (.105, 1.505, .265), (.062, .062, .055)), .05)
    brow = cone(m, (.022, 1.690, .325), (.145, 1.615, .255), .026, .024)
    head = smin(head, brow, .035)
    sock = ellipsoid(m, (.074, 1.612, .345), (.054, .046, .060))
    head = -smin(-head, sock, .025)
    lid = cone(m, (.030, 1.652, .322), (.122, 1.600, .285), .015, .014)
    bags = union(cone(m, (.034, 1.567, .333), (.108, 1.556, .302), .013, .012), cone(m, (.040, 1.540, .333), (.110, 1.526, .302), .010, .010))
    head = smin(smin(head, lid, .014), bags, .016)
    nose = smin(cone(p, (0, 1.640, .325), (0, 1.545, .390), .026, .040), ellipsoid(p, (.004, 1.520, .398), (.052, .046, .046)), .03)
    nose = smin(nose, ellipsoid(m, (.040, 1.518, .372), (.028, .024, .030)), .02)
    nose = -smin(-nose, ellipsoid(m, (.020, 1.483, .400), (.012, .016, .020)), .008)
    head = smin(head, nose, .022)
    ear = ellipsoid((m[0] * .82 - m[1] * .57, m[0] * .57 + m[1] * .82, z), (.245 * .82 - 1.565 * .57, .245 * .57 + 1.565 * .82, .090), (.135, .052, .030))
    ear = -smin(-ear, ellipsoid((m[0] * .82 - m[1] * .57, m[0] * .57 + m[1] * .82, z), (.255 * .82 - 1.560 * .57, .255 * .57 + 1.560 * .82, .122), (.095, .030, .022)), .012)
    head = smin(head, ear, .03)
    # A mouth that turns down at both ends, open a little on bad teeth.
    curve = 1.446 - 5.2 * m[0] ** 2
    lips = np.maximum(np.abs(y - curve) - .034, np.maximum(m[0] - .125, .2 - z))
    head = smin(head, np.maximum(head - .012, lips), .012)
    gape = np.maximum(np.abs(y - curve + .002 * np.sin(x * 90)) - .019 * np.clip(1 - (m[0] / .118) ** 4, 0, 1), np.maximum(m[0] - .116, .25 - z))
    inside = head + .030
    head = np.maximum(head, -gape)
    teeth = np.full(x.shape, 9.)
    for k, (a, h) in enumerate([(-.082, .030), (-.050, .022), (-.012, .034), (.030, .018), (.066, .036)]):
        b = 1.446 - 5.2 * a * a
        teeth = union(teeth, cone(p, (a, b - .026, .318 - 3.0 * a * a), (a + .004 * (-1) ** k, b - .026 + h, .326 - 3.0 * a * a), .010, .004))
    eye = ellipsoid(m, (.074, 1.606, .296), (.036, .036, .036))
    hair = np.full(x.shape, 9.)
    for a, b in [((-.05, 1.77, .10), (-.13, 1.84, .02)), ((.02, 1.785, .09), (.05, 1.89, .03)), ((.07, 1.765, .08), (.16, 1.80, -.02)), ((-.10, 1.74, .06), (-.20, 1.74, -.03)), ((.0, 1.77, .02), (-.03, 1.83, -.09))]:
        hair = union(hair, cone(p, a, b, .010, .002))
    return head, teeth, eye, inside, hair


def warts(p, skin):
    x, y, z = p
    for c, r in [((.10, 1.735, .215), .016), ((-.135, 1.48, .27), .017), ((.018, 1.545, .432), .012), ((-.21, 1.33, .14), .022), ((.12, .98, .315), .020), ((.24, 1.05, .22), .015), ((-.17, .86, .29), .017)]:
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
    skin = np.array([.150, .150, .128]) * k(1 + .45 * grain + .35 * blotch)
    # Sore where he is thin-skinned, bruised under the eyes, and filthy nearly everywhere.
    sore = np.exp(-(((m - .02) / .06) ** 2 + ((y - 1.52) / .04) ** 2)) * (z > .3) + .7 * np.exp(-((m - .11) / .06) ** 2 - ((y - 1.40) / .05) ** 2) * (z > .2)
    skin = skin * (1 - .5 * k(sore)) + np.array([.150, .060, .045]) * .5 * k(sore)
    under = np.exp(-(((m - .075) / .062) ** 2 + ((y - 1.585) / .058) ** 2)) * (z > .2)
    skin = skin * (1 - .80 * k(under)) + np.array([.030, .018, .026]) * .80 * k(under)
    dirt = np.clip(.40 + 1.15 * blotch + 1.0 * grain + .55 * np.clip(.75 - y, 0, 1) + .35 * np.exp(-((y - 1.33) / .10) ** 2) - .22 * np.exp(-((y - 1.62) / .12) ** 2), 0, .92)
    dirt = np.maximum(dirt, .75 * np.clip((.62 - y) * 5, 0, 1) * (m > .44))
    streak = np.clip(np.sin(x * 61 + 9 * blotch) * np.sin(z * 53 + 7 * blotch) * .5 + .5, 0, 1) ** 3
    dirt = np.clip(dirt + .35 * streak * (y > .8) * (y < 1.45), 0, .94)
    tear = np.exp(-((m - .080 - .012 * np.sin(y * 40)) / .010) ** 2) * (y < 1.565) * (y > 1.38) * (z > .2)
    skin = skin * (1 - k(dirt)) + np.array([.024, .017, .011]) * k(dirt)
    skin = skin * (1 - .75 * k(tear)) + np.array([.24, .23, .20]) * .75 * k(tear)
    base = skin
    for which, c in [(RAGS, [.026, .020, .015]), (BONE, [.150, .120, .062]), (HAIR, [.012, .010, .008])]:
        base[mat == which] = (np.array(c) * k(1 + .9 * grain + .6 * blotch))[mat == which]
    off = np.hypot(m - .070, y - 1.600)
    eye = np.where(k(off < .0085), .002, np.where(k(off < .0185), np.array([.20, .19, .055]), np.array([.40, .34, .26])))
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
    ("hair", lambda p: skull(p)[4] - .006, (-.24, 1.70, -.12), (.20, 1.92, .14), .011, lambda p: {"head": 1.}),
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
