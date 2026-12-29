"""The Golden Mask: a hooded figure in a green cloak behind a gold mask of comedy and tragedy, described as
a solid. `figure3d.py` makes him a model. For his picture: python3 -I golden_mask.py <repo root>"""
import os
import struct
import sys
import cv2
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from solid import cone, ellipsoid, length, render, smin

CLOTH, LEATHER, GOLD, DARK, GLOVE = range(5)


def face(p):
    """The mask, and how far each point is inside its eyes and its mouth."""
    x, y, z = p
    u, v = x / .150, (y - 1.735) / .205
    side = np.tanh(u * 9)             # left of the page laughs, right of it weeps
    d = ellipsoid(p, (0, 1.735, .150), (.150, .205, .130))
    brow = np.exp(-((v - .46 - side * .16 * (np.abs(u) - .45)) / .07) ** 2) * np.exp(-((np.abs(u) - .42) / .30) ** 2)
    nose = np.exp(-(u / .13) ** 2) * np.clip((.42 - v) / .5, 0, 1) * (v > -.22)
    cheek = np.exp(-(((np.abs(u) - .52) / .26) ** 2 + ((v + .12) / .2) ** 2)) * (u < 0)
    lip = -.47 + np.where(u < 0, .95, -.62) * np.abs(u) ** 1.8
    wide = np.clip(1 - (np.abs(u) / .56) ** 4, 0, 1)
    mouth = np.abs(v - lip) - .078 * wide + .03 * (wide <= 0)
    eye_y = .18 + np.where(u < 0, -.55, .0) * (np.abs(u) - .42) ** 2 * -1.6 + np.where(u > 0, -.34 * (np.abs(u) - .42), 0)
    eyes = np.hypot((np.abs(u) - .42) / .22, (v - eye_y) / .085) - 1
    seam = np.exp(-(u / .018) ** 2) * (v > .5)
    rim = np.exp(-((np.hypot(u, v) - .90) / .05) ** 2)
    d = d - .016 * brow - .034 * nose - .014 * cheek - .010 * rim + .006 * seam
    d = d - .012 * np.exp(-((mouth - .035) / .035) ** 2) * (np.abs(u) < .68)
    hole = np.maximum(-np.minimum(eyes * .085, mouth), 0) * (z > .15)
    tear = np.exp(-(((u - .43) / .045) ** 2)) * (v < .06) * (v > -.42) * (u > 0)
    return d + np.minimum(hole * 1.6, .05) - .012 * tear, (np.minimum(eyes * .085, mouth) < .014) & (z > .15)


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
    hood = ellipsoid(p, (0, 1.765, -.015), (.235, .290, .245))
    hood = smin(hood, ellipsoid(p, (0, 1.99, -.10), (.075, .13, .17)), .13)
    hood = hood - .0035 * np.sin(np.arctan2(x, y - 1.7) * 7 + z * 22)
    lip = ellipsoid(p, (0, 1.725, .20), (.178, .245, .24))
    hood = np.maximum(hood, -lip)
    cloak = smin(cloak, hood, .035)
    # His right arm lies under the cloak; the left comes out, palm up.
    wr = .0045 * np.sin((y * 2 + x * 3) * 22 + z * 9)
    armL = smin(cone(p, (.26, 1.32, .02), (.40, 1.05, .10), .105, .100), cone(p, (.40, 1.05, .10), (.47, 1.10, .36), .100, .125), .05) - wr
    armL = np.maximum(armL, -cone(p, (.455, 1.10, .31), (.50, 1.115, .46), .085, .125))
    armR = smin(cone(p, (-.26, 1.32, .02), (-.39, 1.00, .06), .105, .100), cone(p, (-.39, 1.00, .06), (-.25, .92, .33), .100, .118), .05) - wr
    armR = np.maximum(armR, -cone(p, (-.27, .925, .30), (-.18, .905, .44), .08, .115))
    cloak = smin(cloak, np.minimum(armL, armR), .03)
    coat = (np.hypot(x, z * 1.15) - (.185 + .125 * np.clip((1.3 - y) / 1.2, 0, 1)) - .010 * np.sin(th * 13)) * .8
    coat = np.maximum(coat, np.maximum(.20 - y, y - 1.40))
    legs = np.minimum(cone(p, (-.12, .55, .05), (-.13, .12, .07), .09, .075), cone(p, (.12, .55, .05), (.13, .12, .07), .09, .075))
    boots = np.minimum(ellipsoid(p, (-.12, .045, .19), (.062, .055, .16)), ellipsoid(p, (.12, .045, .19), (.062, .055, .16)))
    coat = np.minimum(coat, smin(legs, boots, .04))
    glove = np.minimum(cone(p, (.46, 1.105, .32), (.485, 1.125, .45), .045, .050), cone(p, (-.27, .925, .30), (-.20, .915, .43), .045, .052))
    for k in range(4):
        a = -.055 + .036 * k
        glove = smin(glove, cone(p, (.485 + a, 1.13, .45), (.49 + a * 1.35, 1.165 + .012 * (k % 2), .545), .019, .013), .012)
        glove = smin(glove, cone(p, (-.20 + a * .7, .925 - k * .012, .44), (-.13 + a * .5, .915 - k * .018, .485), .020, .015), .012)
    glove = smin(glove, cone(p, (.425, 1.12, .42), (.40, 1.175, .485), .019, .014), .012)
    # Gold: the mask, a clasp, a belt buckle, the cloak's trimmed edge and a coin above his palm.
    mask, holes = face(p)
    clasp = np.minimum(ellipsoid(p, (0, 1.275, .245), (.052, .052, .030)), np.abs(length(x, y - 1.275, z - .245) - .062) - .008 + np.abs(z - .25) * .7)
    belt = np.maximum(np.abs(y - .97) - .034, np.hypot(x, z * 1.15) - (.238 + .008 * np.sin(th * 13)))
    buckle = np.maximum(np.maximum(np.hypot(x, y - .97) - .046, .026 - np.hypot(x, y - .97)), np.abs(z - .215) - .020)
    trim = np.maximum(np.abs(np.abs(x + .012 * np.sin(y * 9)) - part - .010) - .013, np.maximum(np.maximum(r - girth - folds - .012, girth + folds - .075 - r), np.maximum(.06 + hem * .6 - y, np.maximum(y - 1.22, -z)))) * .72
    coin = np.maximum(length(x - .487, (y - 1.275)) - .052, np.abs(z - .50) - .009)
    gold = np.minimum.reduce([mask, clasp, buckle, trim, coin])
    inside = ellipsoid(p, (0, 1.75, .0), (.19, .24, .17))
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
    base[mat == GLOVE] = (np.array([.028, .018, .013]) * (1 + .8 * grain)[..., None])[mat == GLOVE]
    deep = np.select([mat == CLOTH, mat == GOLD], [1.0, .22], .7)
    return base, deep, mat == CLOTH, (mat == LEATHER) | (mat == GLOVE), (mat == GOLD) & ~holes


def ease(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def carried(p):
    x, y, z = p
    left, chest = ease(.5 + x / .14), ease((y - .95) / .22)
    m = (np.abs(x), y, z)
    reach = np.where(x > 0, smin(cone(p, (.26, 1.32, .02), (.40, 1.05, .10), .105, .10), cone(p, (.40, 1.05, .10), (.50, 1.12, .50), .10, .13), .05),
                     smin(cone(p, (-.26, 1.32, .02), (-.39, 1.0, .06), .105, .10), cone(p, (-.39, 1.0, .06), (-.18, .91, .46), .10, .12), .05))
    a = ease(.55 - reach / .10) * (1 - ease((y - 1.36) / .1))
    fore = ease((np.where(x > 0, 1.17, 1.12) - y + .5 * np.clip(z - .08, 0, 1)) / .16)
    head = ease((y - 1.46) / .12)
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


def hands(p):
    left = p[0] > 0
    return {"forearm_l": left * 1., "forearm_r": 1. - left}


PARTS = [
    ("cloak", cloaked, (-.62, -.03, -.55), (.68, 2.16, .62), .031, carried),
    ("hands", lambda p: np.maximum(world(p)[0][GLOVE], .84 - p[1]), (-.36, .80, .25), (.62, 1.24, .62), .0145, hands),
    ("mask", lambda p: np.maximum(world(p)[0][GOLD], 1.49 - p[1]), (-.20, 1.47, .09), (.20, 1.97, .34), .0078, lambda p: {"head": 1.}),
    ("trim", lambda p: np.maximum(np.maximum(world(p)[0][GOLD] - .003, p[1] - 1.40), p[0] - .36), (-.26, .03, .10), (.26, 1.42, .50), .0175, carried),
    ("coin", lambda p: np.maximum(world(p)[0][GOLD], .40 - p[0]), (.38, 1.20, .46), (.58, 1.36, .54), .010, hands),
]
PIVOTS = {
    "body": (0, .90, 0), "chest": (0, 1.05, 0), "head": (0, 1.50, .02), "arm_l": (.24, 1.34, .02), "arm_r": (-.24, 1.34, .02),
    "forearm_l": (.40, 1.05, .10), "forearm_r": (-.39, 1.0, .06), "held_l": (.485, 1.13, .47), "held_r": (-.20, .915, .43),
    "leg_l": (.12, .80, .03), "leg_r": (-.12, .80, .03), "shin_l": (.125, .42, .06), "shin_r": (-.125, .42, .06), "cape": (0, 1.3, -.2),
}
TALL, DENSITY, FINER, COARSE = 2.10, .26, {"mask": 3.2, "hands": 1.3, "coin": 1.5}, 1.9


def picture(root):
    """His picture for the talk box, and for screens that cannot draw solids."""
    c, hit = render(world, paint, 600, 860)
    w, h = 300, 430
    a = cv2.resize(hit.astype(np.float32), (w, h), interpolation=cv2.INTER_AREA)
    c = cv2.resize((c * hit[..., None]).astype(np.float32), (w, h), interpolation=cv2.INTER_AREA) / np.maximum(a, 1e-3)[..., None]
    ys, xs = np.nonzero(a > .1)
    box = slice(ys.min(), ys.max() + 1), slice(xs.min(), xs.max() + 1)
    a, c = np.pad(a[box], 3), np.pad((np.clip(c[box], 0, 1) * 255).astype(np.uint8), ((3, 3), (3, 3), (0, 0)))
    c = cv2.inpaint(c, (a < .16).astype(np.uint8), 3, cv2.INPAINT_TELEA)
    out = f"{root}/assets/sprites/golden_mask"
    cv2.imwrite(out + ".jpg", c[..., ::-1], [cv2.IMWRITE_JPEG_QUALITY, 90])
    cv2.imwrite(out + ".a.png", (a * 255).astype(np.uint8))
    with open(out + ".idx", "wb") as f:
        f.write(struct.pack("<4H", 3, 3, a.shape[1] - 6, a.shape[0] - 6))


if __name__ == "__main__":
    picture(sys.argv[1])
