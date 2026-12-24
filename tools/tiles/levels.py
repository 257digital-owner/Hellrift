#!/usr/bin/env python3
"""The surfaces, floor circles, statues and hazards of the painted levels after the first four.

    python3 levels.py <folder with the level paintings> <assets> <crater|anchors>

`crater` makes the Crater and the Throne from crater.png and throne.png; `anchors` makes the
Catacombs, the Coast, the Glasswaste and the Sky Bridges from the paintings named below.

The surfaces are the crypt's and the shrine's, recoloured to the paintings, with the forge's cracks
burning through the floor. The rest is taken from the paintings themselves.
"""
import sys
import cv2
import numpy as np

src, assets, which = sys.argv[1:4]
load = lambda n, k=1: cv2.imread(f"{assets}/tiles/{n}.jpg", k)


def surface(name, base, stone, crack, keep):
    col, glow = load(base).astype(np.float32) / 255, load(base + ".glow", 0).astype(np.float32) / 255
    cracks = load("forge.glow", 0).astype(np.float32) / 255
    # Only what burns in the forge's floor: not its pipes, its mesh or its great wheel.
    cracks[:190] = 0
    cracks[320:, :190] = 0
    cracks[380:440, 380:] = 0
    hsv = cv2.cvtColor((col * 255).astype(np.uint8), cv2.COLOR_BGR2HSV)
    light = col.max(2) * 0.55 + col.mean(2) * 0.45
    grey = np.clip(light * 0.92, 0, 1)[..., None] * np.array(stone, np.float32)
    k = keep(hsv.astype(int))[..., None].astype(np.float32)
    k = cv2.GaussianBlur(k, (0, 0), 1.0).reshape(k.shape)
    out = grey * (1 - k) + col * k
    big = cv2.resize(cracks, (1024, 1024), interpolation=cv2.INTER_CUBIC).clip(0, 1)
    wide = cv2.GaussianBlur(big, (0, 0), 9)
    hot = np.array(crack, np.float32)
    out = out * (1 - 0.6 * big[..., None]) + hot * (big[..., None] * 1.15 + wide[..., None] * 0.7)
    out += (big[..., None] ** 3) * 0.55
    # What shone in the wall before shines in the new colour.
    shine = cv2.resize(glow, (1024, 1024))[..., None]
    out = out * (1 - shine) + (hot * 0.9 + 0.25) * out.max(2, keepdims=True) * shine * 1.25
    cv2.imwrite(f"{assets}/tiles/{name}.jpg", (out.clip(0, 1) * 255).astype(np.uint8), [1, 87])
    cv2.imwrite(f"{assets}/tiles/{name}.glow.jpg", (np.maximum(glow, cracks) * 255).astype(np.uint8), [1, 88])
    cv2.imwrite(f"{assets}/tiles/{name}.map.jpg", load(base + ".map"), [1, 90])


def floor(name, painting, mid, half, mirror=False):
    """The circle as seen from straight above."""
    im = cv2.imread(f"{src}/{painting}.png")
    a = np.array([[mid[0] - half[0], mid[1]], [mid[0], mid[1] - half[1]], [mid[0] + half[0], mid[1]]], np.float32)
    b = np.array([[0, 256], [256, 0], [512, 256]], np.float32)
    out = cv2.warpAffine(im, cv2.getAffineTransform(a, b), (512, 512), flags=cv2.INTER_AREA, borderMode=cv2.BORDER_REPLICATE)
    if mirror:
        # A pillar stands on the right half of it.
        out[:, 256:] = out[:, 255::-1]
    cv2.imwrite(f"{assets}/maps/{name}_floor.jpg", np.clip(out * 1.25 + 6, 0, 255).astype(np.uint8), [1, 90])


def whole(name, painting, top=None):
    """The painting itself, or the part of it from `top` down that is as wide as a screen."""
    im = cv2.imread(f"{src}/{painting}.png")
    if top is not None:
        im = im[top:top + im.shape[1] * 9 // 16]
    cv2.imwrite(f"{assets}/maps/{name}.jpg", cv2.resize(im, (960, 540), interpolation=cv2.INTER_AREA), [1, 86])


def statue(name, painting, box, sure, never, size):
    """Cuts a landmark out of the painting."""
    im = cv2.imread(f"{src}/{painting}.png")
    x0, y0, x1, y1 = box
    c = im[y0:y1, x0:x1]
    m = np.full(c.shape[:2], cv2.GC_PR_BGD, np.uint8)
    lit = cv2.cvtColor(np.clip(255 * (c / 255.0) ** 0.5, 0, 255).astype(np.uint8), cv2.COLOR_BGR2BGRA)[..., :3]
    m[c.max(2) > 40] = cv2.GC_PR_FGD
    at = lambda ps: [np.array([(x - x0, y - y0) for x, y in ps])]
    cv2.fillPoly(m, at(sure), cv2.GC_FGD)
    for p in never:
        cv2.fillPoly(m, at(p), cv2.GC_BGD)
    cv2.grabCut(lit.copy(), m, None, np.zeros((1, 65)), np.zeros((1, 65)), 5, cv2.GC_INIT_WITH_MASK)
    a = ((m == 1) | (m == 3)).astype(np.uint8)
    n, lab, st, _ = cv2.connectedComponentsWithStats(a)
    a = (lab == 1 + st[1:, 4].argmax()).astype(np.uint8)
    a = cv2.morphologyEx(a, cv2.MORPH_CLOSE, np.ones((7, 7)))
    k = size / c.shape[1]
    dim = (size, int(c.shape[0] * k))
    soft = cv2.resize(cv2.GaussianBlur(cv2.erode(a, np.ones((3, 3))) * 255.0, (0, 0), 1.0), dim, interpolation=cv2.INTER_AREA)
    # Nor does it end in a straight line where the painting was cut.
    y, x = np.mgrid[:dim[1], :dim[0]]
    edge = np.minimum(np.minimum(x, dim[0] - 1 - x) / (dim[0] * 0.10), y / (dim[1] * 0.10) + 0.05)
    soft *= np.clip(edge, 0, 1)
    # Fades into the floor at its foot.
    soft *= np.clip((dim[1] - np.arange(dim[1])) / 26.0, 0, 1)[:, None]
    colour = cv2.resize(np.clip(255 * (c / 255.0) ** 0.80, 0, 255), dim, interpolation=cv2.INTER_AREA)
    cv2.imwrite(f"{assets}/maps/{name}.png", np.dstack([colour, soft]).clip(0, 255).astype(np.uint8), [16, 9])


def fissure(name, colour, seed):
    """A patch of split floor with light in the cracks."""
    rng = np.random.default_rng(seed)
    w, h = 480, 300
    line = np.zeros((h * 2, w * 2), np.float32)

    def grow(p, a, n, thick):
        for i in range(n):
            q = p + np.array([np.cos(a), np.sin(a) * 0.7]) * rng.uniform(14, 30)
            cv2.line(line, tuple(int(v) for v in p), tuple(int(v) for v in q), 1.0, max(1, int(thick * (1 - i / n) + 0.5)), cv2.LINE_AA)
            if thick > 2 and rng.random() < 0.42:
                grow(q, a + rng.choice([-1, 1]) * rng.uniform(0.6, 1.2), int(n * 0.55), thick * 0.55)
            p, a = q, a + rng.uniform(-0.45, 0.45)

    for i in range(6):
        grow(np.array([w + rng.uniform(-50, 50), h + rng.uniform(-30, 30)]), i * np.pi / 3 + rng.uniform(-0.3, 0.3), 15, 9)
    line = cv2.resize(line, (w, h), interpolation=cv2.INTER_AREA)
    y, x = np.mgrid[:h, :w]
    noise = cv2.resize(rng.random((9, 14)).astype(np.float32), (w, h), interpolation=cv2.INTER_CUBIC)
    r = np.hypot((x - w / 2) / (w / 2), (y - h / 2) / (h / 2)) + (noise - 0.5) * 0.35
    cover = np.clip((0.97 - r) / 0.10, 0, 1)
    near, far = cv2.GaussianBlur(line, (0, 0), 3), cv2.GaussianBlur(line, (0, 0), 14)
    c = np.array(colour, np.float32)
    grain = cv2.GaussianBlur(rng.random((h, w)).astype(np.float32), (0, 0), 1.2)
    out = (0.05 + 0.07 * grain)[..., None] + c * (near * 1.5 + far * 1.4)[..., None] + (line ** 2)[..., None] * 0.75
    a = cover * np.clip(0.62 + near * 2 + far, 0, 1)
    cv2.imwrite(f"{assets}/maps/{name}.png", (np.dstack([out, a]).clip(0, 1) * 255).astype(np.uint8), [16, 9])


def crater():
    # Gold stays gold and the banners stay red in the throne room; the crater has neither.
    gold = lambda h: (h[..., 0] > 10) & (h[..., 0] < 36) & (h[..., 1] > 90) & (h[..., 2] > 90)
    wall = np.arange(1024)[:, None] < 378
    bone = lambda h: (h[..., 0] > 8) & (h[..., 0] < 36) & (h[..., 1] > 25) & (h[..., 2] > 150)
    surface("crater", "crypt", (0.60, 0.70, 0.86), (1.0, 0.22, 0.58), lambda h: bone(h) * 0.7)
    surface("throne", "shrine", (0.62, 0.58, 0.62), (0.05, 0.26, 1.0), lambda h: gold(h) | (wall & (h[..., 1] > 60)))
    whole("crater", "crater")
    whole("throne", "throne")
    floor("crater", "crater", (1238, 336), (165, 82))
    floor("throne", "throne", (1010, 486), (186, 78), True)
    statue("crater_statue", "crater", (1690, 100, 1990, 520), [(1820, 170), (1930, 160), (1925, 260), (1880, 300), (1800, 420), (1830, 440), (1900, 300), (1810, 230)], [[(1690, 100), (1790, 100), (1770, 330), (1690, 400)], [(1960, 100), (1990, 100), (1990, 380), (1955, 300)]], 330)
    statue("throne_statue", "throne", (975, 0, 1235, 262), [(1070, 60), (1160, 60), (1180, 200), (1130, 225), (1090, 225), (1050, 200)], [[(975, 215), (1035, 230), (1035, 262), (975, 262)], [(1190, 215), (1235, 205), (1235, 262), (1190, 262)]], 400)
    fissure("ground_rift", (1.0, 0.25, 0.62), 5)
    fissure("ground_embers", (0.06, 0.30, 1.0), 9)
    # Crystals along the crater's walls, and the throne room's portals.
    statue("crater_crystal", "crater", (1500, 100, 1680, 285), [(1550, 180), (1600, 150), (1620, 200), (1590, 240), (1555, 235)], [[(1500, 100), (1560, 100), (1530, 170), (1500, 190)], [(1660, 100), (1680, 100), (1680, 190), (1662, 180)]], 220)
    statue("throne_portal", "throne", (1435, 170, 1575, 400), [(1475, 250), (1505, 215), (1535, 250), (1530, 350), (1490, 370), (1470, 320)], [[(1435, 170), (1470, 170), (1450, 215), (1435, 230)], [(1545, 170), (1575, 170), (1575, 240), (1555, 215)]], 200)


def dull(name, painting, box, turn, tint):
    """A floor cut square from a painting, its colours turned towards `tint` (blue, green, red)."""
    im = cv2.imread(f"{src}/{painting}.png")
    x0, y0, x1, y1 = box
    c = cv2.resize(im[y0:y1, x0:x1], (512, 512), interpolation=cv2.INTER_LANCZOS4).astype(np.float32) / 255
    c = cv2.addWeighted(c, 1.7, cv2.GaussianBlur(c, (0, 0), 2.2), -0.7, 0).clip(0, 1)
    light = c.max(2, keepdims=True)
    c = c * (1 - turn) + light * np.array(tint, np.float32) * turn
    cv2.imwrite(f"{assets}/maps/{name}_floor.jpg", (c * 1.2 * 255 + 5).clip(0, 255).astype(np.uint8), [1, 88])


def anchors():
    bone = lambda h: (h[..., 0] > 8) & (h[..., 0] < 36) & (h[..., 1] > 25) & (h[..., 2] > 130)
    gold = lambda h: (h[..., 0] > 10) & (h[..., 0] < 36) & (h[..., 1] > 90) & (h[..., 2] > 90)
    surface("bone", "crypt", (0.62, 0.68, 0.78), (0.10, 0.07, 0.92), bone)
    surface("coast", "frost", (0.66, 0.60, 0.50), (0.86, 0.80, 0.10), lambda h: h[..., 0] < 0)
    surface("glass", "hall", (0.62, 0.56, 0.56), (0.06, 0.52, 1.0), lambda h: gold(h) * 0.6)
    surface("sky", "shrine", (0.86, 0.72, 0.74), (1.0, 0.30, 0.62), gold)
    cata, coast, glass, sky = "bloodroot_catacombs_map", "obsidian_coast_map", "glasswaste_expanse_map", "shattered_sky_bridges_map"
    whole("catacombs", cata, 160)
    whole("coast", coast, 0)
    whole("glass", glass, 0)
    whole("sky", sky, 0)
    floor("catacombs", cata, (896, 660), (140, 108))
    floor("sky", sky, (777, 745), (186, 112))
    dull("coast", sky, (812, 1290, 985, 1388), 0.80, (0.62, 0.60, 0.40))
    dull("glass", glass, (885, 485, 1065, 585), 0.0, (1, 1, 1))
    statue("catacombs_statue", cata, (355, 262, 590, 425), [(430, 330), (510, 320), (520, 360), (470, 380), (425, 365)], [[(355, 262), (400, 262), (365, 330)]], 400)
    statue("coast_statue", coast, (92, 35, 345, 330), [(165, 60), (195, 60), (230, 130), (240, 270), (185, 280), (165, 130)], [[(92, 35), (145, 35), (145, 190), (92, 190)], [(260, 35), (345, 35), (345, 150), (270, 150)]], 380)
    statue("glass_statue", glass, (660, 0, 1140, 400), [(880, 60), (925, 60), (930, 200), (1000, 300), (880, 320), (740, 280), (715, 160)], [[(660, 0), (800, 0), (780, 90), (660, 110)], [(960, 0), (1140, 0), (1140, 190), (1010, 160)]], 460)
    statue("sky_statue", sky, (805, 0, 1115, 245), [(850, 130), (930, 60), (1040, 70), (1070, 160), (980, 205), (860, 190)], [[(805, 0), (880, 0), (840, 70), (805, 80)], [(1090, 0), (1115, 0), (1115, 90)]], 420)
    statue("glass_mark", glass, (62, 340, 262, 590), [(95, 380), (150, 460), (200, 470), (190, 560), (120, 560)], [[(120, 340), (262, 340), (262, 400), (170, 390)]], 210)
    statue("sky_mark", sky, (1175, 868, 1392, 1050), [(1230, 960), (1300, 905), (1350, 960), (1330, 1010), (1270, 1010)], [[(1175, 868), (1275, 868), (1215, 915), (1175, 930)], [(1325, 868), (1392, 868), (1392, 945), (1362, 915), (1335, 905)]], 220)
    statue("coast_mark", coast, (1255, 1020, 1395, 1215), [(1320, 1040), (1345, 1060), (1360, 1150), (1300, 1190), (1290, 1110)], [[(1255, 1020), (1290, 1020), (1270, 1060)]], 200)
    fissure("ground_glass", (0.06, 0.52, 1.0), 21)


if __name__ == "__main__":
    {"crater": crater, "anchors": anchors}[which]()
