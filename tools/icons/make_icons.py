"""Paints the pictures on the fighting buttons: for each class the three blows of its combo and
its four skills. Every shape is drawn here by code. Writes assets/ui/icons.png.

Run from the project's folder: python3 tools/icons/make_icons.py
"""
import math
import random
from PIL import Image, ImageChops, ImageDraw, ImageFilter
import numpy as np

CELL, BIG = 112, 448          # finished size, and the size it is painted at
K = BIG / 100.0               # shapes are given on a 100 by 100 field, middle at (0, 0)

STEEL, WOOD, BONE = (214, 222, 238), (150, 98, 58), (238, 230, 200)
HUE = {
    "barbarian": (255, 122, 58), "wizard": (92, 170, 255), "monk": (255, 208, 92),
    "necromancer": (92, 240, 130), "hunter": (196, 112, 255), "crusader": (255, 224, 140),
}


def move(pts, turn=0.0, size=1.0, at=(0, 0), flip=False):
    s, c = math.sin(math.radians(turn)), math.cos(math.radians(turn))
    out = []
    for x, y in pts:
        x = -x if flip else x
        x, y = x * size, y * size
        out.append((x * c - y * s + at[0], x * s + y * c + at[1]))
    return out


class Icon:
    def __init__(self, hue):
        self.hue = hue
        self.out = Image.new("RGBA", (BIG, BIG))

    def px(self, pts):
        return [((x + 50) * K, (y + 50) * K) for x, y in pts]

    def lay(self, mask, colour, glow=0.0, flat=False):
        """Gives a flat shape rounded edges lit from the upper left, a dark rim, and puts it down."""
        a = np.asarray(mask, dtype=np.float32) / 255
        rgb = np.empty((BIG, BIG, 3), np.float32)
        rgb[:] = colour
        if not flat:
            height = np.asarray(mask.filter(ImageFilter.GaussianBlur(BIG * 0.014)), dtype=np.float32) / 255
            gy, gx = np.gradient(height)
            light = np.clip(-(gx * 0.62 + gy * 0.78) * BIG * 0.075, -0.62, 0.9)
            fall = np.linspace(1.10, 0.80, BIG, dtype=np.float32)[:, None]
            rgb = rgb * (fall * (1 + np.minimum(light, 0)))[..., None]
            rgb += (255 - rgb) * np.maximum(light, 0)[..., None]
        rim = mask.filter(ImageFilter.MaxFilter(9)).filter(ImageFilter.GaussianBlur(3))
        if glow:
            halo = mask.filter(ImageFilter.GaussianBlur(BIG * 0.035)).point(lambda v: min(255, int(v * glow)))
            self.out = Image.alpha_composite(self.out, Image.merge("RGBA", [Image.new("L", mask.size, v) for v in self.hue] + [halo]))
        elif not flat:
            self.out = Image.alpha_composite(self.out, Image.merge("RGBA", [Image.new("L", mask.size, v) for v in (14, 8, 18)] + [rim.point(lambda v: int(v * 0.85))]))
        top = np.dstack([np.clip(rgb, 0, 255), a * 255]).astype(np.uint8)
        self.out = Image.alpha_composite(self.out, Image.fromarray(top, "RGBA"))

    def mask(self, paint):
        m = Image.new("L", (BIG, BIG))
        paint(ImageDraw.Draw(m))
        return m.filter(ImageFilter.GaussianBlur(1.1))

    def poly(self, pts, colour, **k):
        self.lay(self.mask(lambda d: d.polygon(self.px(pts), fill=255)), colour, **k)

    def line(self, pts, wide, colour, **k):
        def paint(d):
            p = self.px(pts)
            d.line(p, fill=255, width=int(wide * K), joint="curve")
            for x, y in p:
                r = wide * K / 2
                d.ellipse([x - r, y - r, x + r, y + r], fill=255)
        self.lay(self.mask(paint), colour, **k)

    def disc(self, x, y, r, colour, ry=None, **k):
        ry = ry or r
        self.lay(self.mask(lambda d: d.ellipse([*self.px([(x - r, y - ry)])[0], *self.px([(x + r, y + ry)])[0]], fill=255)), colour, **k)

    def ring(self, x, y, r, wide, colour, ry=None, **k):
        ry = ry or r
        def paint(d):
            d.ellipse([*self.px([(x - r, y - ry)])[0], *self.px([(x + r, y + ry)])[0]], fill=255)
            q = 1 - wide / r
            d.ellipse([*self.px([(x - r * q, y - ry * q)])[0], *self.px([(x + r * q, y + ry * q)])[0]], fill=0)
        self.lay(self.mask(paint), colour, **k)

    def sweep(self, start, end, r=40, wide=13, at=(0, 0), colour=None):
        """The path of a blow: a crescent, thin where it began."""
        n, outer, inner = 40, [], []
        for i in range(n + 1):
            t = i / n
            a = math.radians(start + (end - start) * t)
            w = wide * math.sin(math.pi * min(1, t * 0.62 + 0.02)) ** 1.3 if t < 0.97 else wide * 0.6
            outer.append((at[0] + math.cos(a) * r, at[1] + math.sin(a) * r))
            inner.append((at[0] + math.cos(a) * (r - w), at[1] + math.sin(a) * (r - w)))
        self.poly(outer + inner[::-1], colour or self.hue, glow=1.3)

    # ---- things

    def axe(self, turn=0, size=1.0, at=(0, 0), flip=False):
        m = lambda p: move(p, turn, size, at, flip)
        self.line(m([(0, 38), (0, -34)]), 5.5 * size, WOOD)
        self.poly(m([(2, -32), (12, -36), (24, -40), (30, -26), (30, -12), (22, 2), (12, -8), (2, -12)]), STEEL)
        self.poly(m([(-2, -29), (-14, -32), (-17, -22), (-13, -14), (-2, -15)]), (150, 158, 178))

    def hammer(self, turn=0, size=1.0, at=(0, 0)):
        m = lambda p: move(p, turn, size, at)
        self.line(m([(0, 38), (0, -20)]), 6 * size, WOOD)
        self.poly(m([(-22, -38), (22, -38), (25, -34), (25, -16), (22, -12), (-22, -12), (-25, -16), (-25, -34)]), STEEL)
        self.poly(m([(-6, -38), (6, -38), (6, -12), (-6, -12)]), (232, 190, 90))

    def sword(self, turn=0, size=1.0, at=(0, 0)):
        m = lambda p: move(p, turn, size, at)
        self.poly(m([(-6, 12), (-6, -36), (0, -46), (6, -36), (6, 12)]), STEEL)
        self.line(m([(0, 8), (0, -34)]), 1.8 * size, (150, 160, 190), flat=True)
        self.line(m([(-17, 14), (17, 14)]), 6 * size, (232, 190, 90))
        self.line(m([(0, 18), (0, 34)]), 5.5 * size, WOOD)
        self.disc(*m([(0, 38)])[0], 5 * size, (232, 190, 90))

    def arrow(self, turn=0, size=1.0, at=(0, 0)):
        m = lambda p: move(p, turn, size, at)
        self.line(m([(-34, 0), (26, 0)]), 3.6 * size, (226, 206, 240))
        self.poly(m([(42, 0), (22, -10), (27, 0), (22, 10)]), STEEL)
        for y in (-1, 1):
            self.poly(m([(-26, 0), (-36, y * 10), (-46, y * 10), (-37, 0)]), self.hue)

    def shard(self, turn=0, size=1.0, at=(0, 0)):
        m = lambda p: move(p, turn, size, at)
        self.poly(m([(42, 0), (10, -8), (-28, -7), (-22, 0), (-28, 7), (10, 8)]), BONE)
        for y in (-7, 7):
            self.disc(*m([(-30, y)])[0], 7.5 * size, BONE)

    def orb(self, x, y, r, tail=None):
        if tail:
            a = math.radians(tail)
            far = (x + math.cos(a) * r * 3.4, y + math.sin(a) * r * 3.4)
            side = (-math.sin(a) * r * 0.85, math.cos(a) * r * 0.85)
            self.poly([(x + side[0], y + side[1]), far, (x - side[0], y - side[1])], self.hue, glow=0.9)
        self.disc(x, y, r, self.hue, glow=1.3)
        self.disc(x - r * 0.2, y - r * 0.22, r * 0.52, (255, 255, 255), flat=True)

    def skull(self, x, y, s):
        self.disc(x, y - 5 * s, 24 * s, BONE, ry=22 * s)
        self.poly(move([(-14, 10), (14, 10), (12, 30), (-12, 30)], 0, s, (x, y)), BONE)
        for e in (-9.5, 9.5):
            self.disc(x + e * s, y - 2 * s, 7 * s, (18, 12, 24), flat=True)
            self.disc(x + e * s, y - 2 * s, 3 * s, self.hue, flat=True)
        self.poly(move([(0, 6), (-4, 13), (4, 13)], 0, s, (x, y)), (18, 12, 24), flat=True)
        for t in (-6, 0, 6):
            self.line(move([(t, 20), (t, 29)], 0, s, (x, y)), 1.8 * s, (40, 30, 40), flat=True)

    def star(self, x, y, r, points=8, thin=0.35, turn=0, colour=None):
        pts = []
        for i in range(points * 2):
            a = math.radians(turn + 180 * i / points)
            q = r if i % 2 == 0 else r * thin
            pts.append((x + math.cos(a) * q, y + math.sin(a) * q))
        self.poly(pts, colour or self.hue, glow=1.0)

    def cracks(self, x, y, seed, spread=42):
        rnd = random.Random(seed)
        for a in (195, 160, 125, 90, 55, 20, -15):
            p, q = [(x, y)], math.radians(a)
            long = spread * (0.65 + 0.35 * rnd.random())
            for i in range(1, 4):
                bend = q + rnd.uniform(-0.45, 0.45)
                p.append((x + math.cos(bend) * long * i / 3, y + math.sin(bend) * long * i / 3 * 0.55))
            self.line(p, 3.4, self.hue, glow=0.8)

    def wind(self, *rows):
        for x0, x1, y in rows:
            self.poly([(x0, y), (x1, y - 2.4), (x1, y + 2.4)], self.hue, glow=0.6)

    def done(self):
        small = self.out.resize((CELL, CELL), Image.LANCZOS)
        return small


def barbarian(n, i):
    if n == 0:
        i.sweep(-150, 40, 43, 16); i.axe(48, 0.92, (-3, 4))
    elif n == 1:
        i.sweep(-30, -220, 43, 16); i.axe(-48, 0.92, (3, 4), True)
    elif n == 2:
        i.cracks(6, 27, 3); i.sweep(-170, -12, 40, 15, (0, 2)); i.axe(118, 0.95, (-5, -4))
    elif n == 3:
        i.sweep(-80, 95, 45, 13); i.sweep(100, 275, 45, 13); i.axe(35, 0.62, (12, -9)); i.axe(215, 0.62, (-12, 9))
    elif n == 4:
        # A charging boar, head on.
        i.star(0, 4, 48, 11, 0.62, 90)
        for f in (False, True):
            i.poly(move([(-14, -20), (-34, -36), (-32, -12), (-20, -6)], flip=f), (128, 72, 50))
        i.poly([(-24, -18), (-10, -28), (10, -28), (24, -18), (27, 4), (15, 26), (-15, 26), (-27, 4)], (168, 98, 66))
        i.poly([(-5, -28), (5, -28), (4, -4), (-4, -4)], (104, 58, 42))
        i.disc(0, 17, 15, (226, 154, 128), ry=11)
        for x in (-5.5, 5.5):
            i.disc(x, 17, 3, (70, 34, 34), ry=4.5, flat=True)
        for f in (False, True):
            i.poly(move([(12, 22), (26, 14), (33, -8), (22, 4), (12, 10)], flip=f), BONE)
            i.poly(move([(7, -11), (20, -6), (18, 0), (9, -3)], flip=f), (255, 220, 90), glow=0.6)
    elif n == 5:
        for k in range(4):
            a = 45 + 90 * k
            i.axe(a, 0.58, (math.sin(math.radians(a)) * 22, -math.cos(math.radians(a)) * 22))
        i.disc(0, 0, 7, i.hue, glow=1.4)
    else:
        i.cracks(0, 14, 8, 48)
        for x, y, r in ((-24, -8, 9), (22, -12, 10), (-6, -28, 7), (34, 2, 6), (-36, 2, 6)):
            i.poly(move([(-1, -1), (0.4, -1.1), (1.1, 0), (0.5, 1), (-0.9, 0.8)], x * 3, r, (x, y)), (150, 126, 118))
        i.poly([(-13, -44), (13, -44), (8, -2), (0, 16), (-8, -2)], i.hue, glow=1.2)


def wizard(n, i):
    if n == 0:
        i.orb(14, -12, 19, 140)
    elif n == 1:
        i.orb(20, -20, 14, 140); i.orb(-2, 18, 14, 140)
    elif n == 2:
        i.star(0, 0, 47, 8, 0.42, 22); i.orb(0, 0, 21)
    elif n == 3:
        for k in range(6):
            a = 60 * k
            i.line(move([(0, 0), (0, -43)], a), 5, (206, 236, 255), glow=0.5)
            for y in (-20, -32):
                i.line(move([(-10, y - 9), (0, y), (10, y - 9)], a), 3.6, (206, 236, 255))
    elif n == 4:
        i.ring(-24, 4, 20, 5, i.hue, ry=34, glow=1.0); i.ring(24, -4, 20, 5, i.hue, ry=34, glow=1.0)
        i.poly([(-28, -5), (6, -5), (6, -15), (30, 0), (6, 15), (6, 5), (-28, 5)], (236, 246, 255))
    elif n == 5:
        i.line([(-48, 18), (-6, 4)], 5, (255, 255, 255), glow=1.4)
        for y, c in ((-22, (255, 104, 104)), (-10, (255, 224, 104)), (2, (120, 255, 150)), (14, (120, 180, 255)), (26, (216, 130, 255))):
            i.poly([(8, 2), (48, y - 5), (48, y + 5)], c)
        i.poly([(0, -34), (26, 20), (-26, 20)], (196, 226, 255))
        i.poly([(0, -18), (13, 12), (-13, 12)], (104, 150, 220), flat=True)
    else:
        fire = Icon((255, 140, 50)); fire.out = i.out
        fire.poly([(-24, -2), (46, -48), (22, -8), (44, -14), (14, 20), (-4, 30)], (255, 120, 40), glow=1.2)
        fire.poly([(-14, 2), (30, -30), (12, 0), (24, -4), (4, 22)], (255, 220, 120), flat=True)
        fire.disc(-14, 16, 20, (120, 78, 70)); fire.disc(-20, 10, 5, (86, 54, 52), flat=True); fire.disc(-8, 22, 6, (86, 54, 52), flat=True)
        i.out = fire.out


def fist(i, at, s, flip=False):
    skin = (236, 186, 142)
    m = lambda p: move(p, 0, s, at, flip)
    i.poly(m([(-40, -11), (-14, -14), (-14, 16), (-40, 13)]), i.hue)
    i.poly(m([(-16, -18), (14, -20), (22, -14), (22, 18), (14, 22), (-16, 20)]), skin)
    for y in (-14, -3, 8, 18):
        i.line(m([(10, y), (21, y)]), 9.5 * s, skin)
    i.line(m([(-6, -8), (9, -3)]), 9 * s, (222, 166, 122))


def monk(n, i):
    if n == 0:
        i.wind((-50, 2, -26), (-50, 2, 28)); i.star(33, 0, 17, 7, 0.4); fist(i, (6, 0), 0.95)
    elif n == 1:
        i.sweep(150, -40, 42, 15)
        i.poly([(-40, 18), (-34, 2), (4, -2), (20, -20), (34, -14), (28, 6), (10, 18), (-18, 24)], (236, 186, 142))
        i.poly([(-46, 22), (-42, -2), (-20, 0), (-16, 26)], i.hue)
    elif n == 2:
        for a in (0, 120, 240):
            i.sweep(a, a + 112, 44, 15)
        fist(i, (2, 0), 0.52)
    elif n == 3:
        for y, w in ((-32, 40), (-16, 32), (0, 24), (15, 16), (29, 9)):
            i.ring(math.sin(y * 0.12) * 5, y, w, 6, (224, 250, 240), ry=w * 0.30, glow=0.45)
    elif n == 4:
        i.wind((-50, -14, 14), (-46, -10, 26))
        i.poly([(-30, 16), (-6, 2), (-22, -40), (8, -14), (26, -44), (22, -6), (30, 2), (47, 4), (30, 10), (10, 20), (-14, 24)], (250, 246, 236))
        i.poly([(32, 2), (49, 5), (32, 9)], (255, 160, 60)); i.disc(26, 3, 2, (20, 14, 24), flat=True)
    elif n == 5:
        i.star(0, 0, 48, 12, 0.66)
        i.poly([(-23, -24), (0, -31), (23, -24), (21, 8), (0, 30), (-21, 8)], (246, 240, 226))
        i.disc(0, -3, 10, i.hue, glow=0.8)
    else:
        for a in (-76, 76, -46, 46, -20, 20, 0):
            pet = [(0, 26), (-12, 2), (-8, -22), (0, -40), (8, -22), (12, 2)]
            i.poly(move(pet, a, 0.98, (0, 8)), (255, 176, 206) if a else (255, 214, 228))
        i.disc(0, 28, 9, i.hue, glow=1.2)


def necromancer(n, i):
    if n == 0:
        i.wind((-50, -12, 26)); i.shard(-38, 0.98)
    elif n == 1:
        i.shard(-38, 0.76, (-10, -10)); i.shard(-38, 0.76, (12, 14))
    elif n == 2:
        for a in (-140, -90, -40):
            i.shard(a, 0.62, (math.cos(math.radians(a)) * 24, math.sin(math.radians(a)) * 24 + 4))
        i.skull(0, 16, 0.78)
    elif n == 3:
        i.star(0, 0, 47, 6, 0.55, 30); i.skull(0, 0, 1.08)
    elif n == 4:
        i.poly([(-26, 40), (-28, -8), (-20, -32), (0, -42), (20, -32), (28, -8), (26, 40), (15, 28), (6, 42), (-4, 28), (-14, 42)], (150, 226, 176), glow=1.0)
        for x in (-10, 10):
            i.disc(x, -12, 6, (14, 26, 20), ry=9, flat=True)
        i.disc(0, 8, 5, (14, 26, 20), ry=8, flat=True)
    elif n == 5:
        for k in range(6):
            a = 60 * k + 30
            i.shard(a, 0.50, (math.cos(math.radians(a)) * 28, math.sin(math.radians(a)) * 28))
        i.disc(0, 0, 8, i.hue, glow=1.4)
    else:
        i.disc(0, 6, 22, (30, 96, 56), glow=1.2)
        for y, w in ((-26, 24), (-10, 34), (7, 36), (23, 27)):
            for s in (-1, 1):
                i.line([(0, y), (s * w * 0.72, y - 5), (s * w, y + 9), (s * w * 0.62, y + 17)], 5.6, BONE)
        i.line([(0, -40), (0, 38)], 7.5, BONE)


def hunter(n, i):
    if n == 0:
        i.arrow(-40, 1.0)
    elif n == 1:
        i.arrow(-40, 0.84, (-8, -10)); i.arrow(-40, 0.84, (9, 12))
    elif n == 2:
        for a in (-72, -8, -40):
            i.arrow(a, 0.82, (math.cos(math.radians(a)) * 8 - 8, math.sin(math.radians(a)) * 8 + 8))
    elif n == 3:
        i.disc(0, 26, 38, (110, 78, 130), ry=11); i.disc(0, 24, 15, i.hue, ry=5, glow=1.0)
        for x, h in ((-36, 26), (-20, 40), (0, 30), (20, 40), (36, 26)):
            i.poly([(x - 7, 22), (x + 7, 22), (x * 0.55, 22 - h)], STEEL)
    elif n == 4:
        i.ring(0, 30, 24, 3.5, i.hue, ry=7, glow=0.8)
        i.poly([(-34, 24), (-26, -12), (-4, -36), (18, -38), (30, -22), (14, -26), (10, -8), (20, 14), (2, 4), (-6, 26), (-16, 8)], (120, 82, 156))
        i.disc(19, -28, 8, (54, 32, 72)); i.disc(22, -28, 2.2, (255, 230, 255), flat=True)
    elif n == 5:
        for k in range(-2, 3):
            i.arrow(-90 + k * 27, 0.66, (math.sin(math.radians(k * 27)) * 24, -math.cos(math.radians(k * 27)) * 24 + 14))
    else:
        i.disc(0, 34, 38, i.hue, ry=9, glow=1.0)
        for x, y in ((-26, -14), (0, 0), (26, -10), (-12, -24), (13, -28)):
            i.arrow(90, 0.52, (x, y))


def crusader(n, i):
    if n == 0:
        i.sweep(-140, 50, 43, 14)
        i.line([(-26, 34), (-4, -2)], 6, WOOD)
        i.line([(-4, -2), (4, -14), (14, -16)], 3.2, (170, 176, 194))
        i.star(22, -14, 23, 9, 0.62, 10, STEEL); i.disc(22, -14, 13, STEEL)
    elif n == 1:
        i.wind((-50, -6, -28), (-50, -6, 28)); i.star(26, 0, 22, 8, 0.45)
        i.poly([(-24, -36), (2, -42), (28, -36), (27, 4), (2, 40), (-23, 4)], (226, 196, 116))
        i.poly([(-17, -29), (2, -34), (21, -29), (20, 2), (2, 30), (-16, 2)], (238, 238, 246))
        i.line([(2, -26), (2, 20)], 6.5, (206, 60, 52)); i.line([(-11, -10), (15, -10)], 6.5, (206, 60, 52))
    elif n == 2:
        i.poly([(-10, -50), (22, -50), (34, 24), (-22, 24)], i.hue, glow=1.0); i.cracks(6, 26, 5); i.hammer(150, 0.92, (4, -6))
    elif n == 3:
        i.ring(0, 26, 44, 5, i.hue, ry=15, glow=1.2)
        i.line([(0, -40), (0, 24)], 11, (255, 246, 214), glow=1.0); i.line([(-20, -20), (20, -20)], 11, (255, 246, 214))
    elif n == 4:
        i.wind((-50, 0, -18), (-50, -4, 24), (-44, 4, 36)); i.line([(-38, 30), (22, -18)], 6, WOOD)
        i.poly([(48, -40), (30, -6), (22, -14), (12, -24)], STEEL)
        i.poly([(2, -12), (-28, -30), (-20, -4), (-34, -2), (-10, 10)], (206, 60, 52))
    elif n == 5:
        for k in range(4):
            a = 45 + 90 * k
            i.hammer(a, 0.52, (math.sin(math.radians(a)) * 24, -math.cos(math.radians(a)) * 24))
        i.disc(0, 0, 7, i.hue, glow=1.4)
    else:
        i.poly([(-24, -50), (24, -50), (38, 32), (-38, 32)], i.hue, glow=0.9)
        i.ring(0, 32, 40, 4, i.hue, ry=11, glow=1.0); i.sword(180, 0.98, (0, -6))


ROWS = [("barbarian", barbarian), ("wizard", wizard), ("monk", monk), ("necromancer", necromancer), ("hunter", hunter), ("crusader", crusader)]
if __name__ == "__main__":
    sheet = Image.new("RGBA", (CELL * 7, CELL * 6))
    for y, (name, paint) in enumerate(ROWS):
        for x in range(7):
            icon = Icon(HUE[name])
            paint(x, icon)
            sheet.paste(icon.done(), (x * CELL, y * CELL))
    sheet.quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).save("assets/ui/icons.png")
