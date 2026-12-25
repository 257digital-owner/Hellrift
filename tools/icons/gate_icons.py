"""Paints the pictures on the round buttons of the 3D game with the same brush as `make_icons.py`:
the blow, the roll, the ultimate, the potion, the block, a picture for each kind of skill, the Fatal
Blow, and the five blessings. Writes proto3d/art/icons.jpg.

Run from the project's folder: python3 tools/icons/gate_icons.py
"""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import make_icons as brush
from make_icons import BIG, BONE, STEEL, WOOD, Icon, move
from PIL import Image
import numpy as np

SIZE = 160
GOLD, FIRE, BLUE, GREEN, RED, VIOLET, TEAL = (255, 214, 120), (255, 122, 58), (92, 170, 255), (92, 240, 130), (255, 70, 60), (196, 112, 255), (110, 255, 220)


def blow(i):
    i.sweep(-140, 50, 43, 14)
    i.line([(-26, 34), (-4, -2)], 6, WOOD)
    i.line([(-4, -2), (4, -14), (14, -16)], 3.2, (170, 176, 194))
    i.star(22, -14, 23, 9, 0.62, 10, STEEL)
    i.disc(22, -14, 13, STEEL)


def roll(i):
    # Somebody curled up, and the way they go.
    i.sweep(150, 400, 42, 12)
    i.poly(move([(0, -13), (17, 4), (-14, 9)], 38, 1.0, (31, 22)), i.hue, glow=1.0)
    skin = (236, 190, 148)
    i.disc(-2, 3, 17, (110, 96, 128))
    i.disc(9, -10, 9, skin)
    i.line([(-12, 10), (4, 16), (14, 6)], 8, (150, 132, 168))
    i.line([(-8, -4), (6, 4), (14, 0)], 6, skin)


def ultimate(i):
    i.star(0, 0, 49, 12, 0.60)
    i.star(0, 0, 34, 8, 0.45, 22, (255, 246, 214))
    i.disc(0, 0, 12, (255, 255, 255), glow=1.4)


def potion(i):
    i.poly([(-8, -34), (8, -34), (8, -12), (-8, -12)], (206, 220, 240))
    i.disc(0, 14, 28, (206, 220, 240))
    i.disc(0, 16, 22, (206, 30, 40))
    i.disc(0, 5, 18, (255, 88, 84), ry=5, flat=True)
    for x, y, r in ((-8, 20, 3.4), (6, 14, 2.4), (3, 26, 2.8)):
        i.disc(x, y, r, (255, 170, 160), flat=True)
    i.line([(-17, 6), (-19, 18)], 3.4, (255, 255, 255), flat=True)
    i.poly([(-9, -46), (9, -46), (8, -32), (-8, -32)], WOOD)


def block(i):
    i.poly([(-30, -36), (0, -44), (30, -36), (29, 4), (0, 42), (-29, 4)], (226, 196, 116))
    i.poly([(-22, -29), (0, -35), (22, -29), (21, 2), (0, 32), (-21, 2)], (120, 148, 206))
    i.star(0, -4, 17, 4, 0.30, 0, (255, 240, 200))


def ward(i):
    i.star(0, 0, 48, 12, 0.66)
    i.poly([(-23, -24), (0, -31), (23, -24), (21, 8), (0, 30), (-21, 8)], (246, 240, 226))
    i.line([(0, -16), (0, 14)], 8, i.hue, glow=0.6)
    i.line([(-13, -4), (13, -4)], 8, i.hue, glow=0.6)


def dash(i):
    i.wind((-50, 2, -22), (-50, -8, 0), (-50, 2, 22))
    for x, c in ((-16, FIRE), (4, (255, 180, 96)), (24, (255, 244, 226))):
        i.poly([(x - 10, -27), (x + 4, -27), (x + 22, 0), (x + 4, 27), (x - 10, 27), (x + 6, 0)], c, glow=0.5)


def volley(i):
    for k in range(7):
        a = 2 * math.pi * k / 7 - math.pi / 2
        i.star(math.cos(a) * 34, math.sin(a) * 34, 13, 5, 0.42, -90)
    i.star(0, 0, 16, 8, 0.45, 0, (255, 255, 255))


def slam(i):
    i.poly([(-18, -50), (18, -50), (28, 24), (-28, 24)], i.hue, glow=0.8)
    i.cracks(0, 27, 5)
    i.hammer(180, 0.90, (0, -9))


def fatal(i):
    i.star(0, 2, 49, 9, 0.42, 14)
    i.sword(180, 1.05, (0, -2))


def nova(i):
    i.ring(0, 0, 44, 5, i.hue, glow=1.2)
    i.star(0, 0, 40, 8, 0.34, 22)
    i.orb(0, 0, 14)


def fan(i):
    for k in (-2, 2, -1, 1, 0):
        i.arrow(-90 + k * 25, 0.72, (math.sin(math.radians(k * 25)) * 24, -math.cos(math.radians(k * 25)) * 24 + 16))


def whirl(i):
    for a in (20, 140, 260):
        i.sweep(a, a + 116, 45, 15)
    for a in (0, 120, 240):
        i.sweep(a, a + 100, 25, 9, colour=(255, 244, 214))


def storm(i):
    i.disc(0, 34, 40, i.hue, ry=10, glow=1.0)
    for x, y, s in ((-27, -10, 0.52), (0, 2, 0.62), (27, -8, 0.52), (-13, -26, 0.44), (14, -28, 0.44)):
        i.poly(move([(-8, -34), (8, -34), (0, 40)], 0, s, (x, y)), (226, 232, 255), glow=0.5)


def summon(i):
    i.star(0, 0, 47, 6, 0.55, 30)
    i.skull(0, 0, 1.08)


def trap(i):
    i.ring(0, 0, 40, 11, (150, 158, 178))
    for k in range(10):
        a = 36 * k
        i.poly(move([(-7, -32), (7, -32), (0, -13)], a), STEEL)
    i.disc(0, 0, 10, i.hue, glow=1.4)


def beam(i):
    i.line([(-30, 32), (36, -36)], 17, i.hue, glow=1.3)
    i.line([(-28, 30), (34, -34)], 7, (255, 255, 255), flat=True)
    i.star(-30, 32, 19, 8, 0.40, 0, (255, 255, 255))


def swords(i):
    i.sweep(-150, -30, 45, 10)
    i.sword(42, 0.95, (0, 0))
    i.sword(-42, 0.95, (0, 0))


def shot(i):
    i.star(8, -8, 36, 8, 0.50, 10)
    i.orb(8, -8, 21, 140)


def wrath(i):
    # Five tongues of fire, the tallest behind.
    tongue = [(0, 38), (-15, 22), (-14, 4), (-3, -12), (3, -46), (13, -18), (16, 6), (13, 26)]
    for turn, size, at, flip in ((-2, 1.02, (2, 0), False), (-22, 0.80, (-16, 7), False), (24, 0.80, (18, 7), True), (-40, 0.55, (-26, 18), True), (40, 0.55, (27, 18), False)):
        i.poly(move(tongue, turn, size, at, flip), i.hue, glow=1.0)
    i.poly(move(tongue, 0, 0.62, (0, 12)), (255, 176, 70), glow=0.6)
    i.sword(0, 0.86, (0, 4))


def gales(i):
    for y, x1, r, up in ((-20, 14, 13, 1), (2, 26, 14, 1), (22, 6, 11, -1)):
        pts = [(-44, y), (x1, y)]
        for k in range(12):
            a = math.pi / 2 - up * k * 0.36 if up > 0 else -math.pi / 2 + k * 0.36
            pts.append((x1 + math.cos(a) * r, y - up * r + math.sin(a) * r))
        i.line(pts, 7, (226, 255, 246), glow=1.0)


def stone(i):
    i.poly([(-34, 30), (-38, -4), (-20, -34), (8, -42), (32, -24), (40, 8), (26, 34)], (156, 134, 116))
    i.poly([(-20, -34), (8, -42), (4, -14), (-16, -8)], (206, 184, 158))
    i.poly([(4, -14), (8, -42), (32, -24), (22, -4)], (182, 158, 134))
    i.poly([(-38, -4), (-20, -34), (-16, -8), (-22, 14)], (136, 116, 104))
    i.star(2, 10, 19, 4, 0.34)


def fortune(i):
    for x, y in ((-20, 26), (20, 26), (0, 32)):
        i.disc(x, y, 19, (214, 158, 58), ry=9)
        i.disc(x, y - 4, 19, (255, 214, 104), ry=9)
    i.star(0, -16, 33, 5, 0.46, -90)
    i.star(0, -16, 15, 5, 0.46, -90, (255, 255, 235))


def storms(i):
    i.disc(-16, -22, 17, (120, 132, 170)); i.disc(16, -24, 19, (136, 148, 186)); i.disc(0, -28, 21, (156, 168, 206)); i.disc(0, -16, 36, (120, 132, 172), ry=12)
    i.poly([(8, -14), (-18, 18), (-2, 18), (-12, 48), (22, 8), (6, 8), (18, -14)], i.hue, glow=1.4)
    i.poly([(6, -8), (-8, 13), (4, 13), (-3, 32), (13, 12), (1, 12), (11, -8)], (255, 255, 255), flat=True)


PICTURES = [
    (blow, GOLD), (roll, TEAL), (ultimate, GOLD), (potion, RED), (block, BLUE), (ward, GOLD), (dash, FIRE), (volley, GOLD), (slam, GOLD), (fatal, RED),
    (nova, BLUE), (fan, VIOLET), (whirl, FIRE), (storm, VIOLET), (summon, GREEN), (trap, GOLD), (beam, BLUE), (swords, GOLD), (shot, BLUE),
    (wrath, RED), (gales, TEAL), (stone, GOLD), (fortune, GOLD), (storms, BLUE),
]


def ground(hue):
    """What the picture stands on: dark, lit from behind in its own colour, darker towards the edge."""
    y, x = np.mgrid[0:BIG, 0:BIG] / BIG - 0.5
    d = np.hypot(x, y + 0.04)
    light = np.clip(1 - d / 0.62, 0, 1)[..., None] ** 1.6
    grain = np.random.default_rng(7).normal(0, 2.2, (BIG, BIG, 1))
    rgb = np.array([9, 6, 17]) + np.array(hue) * 0.34 * light + grain * (0.4 + light)
    return Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8)).convert("RGBA")


if __name__ == "__main__":
    random.seed(4)
    sheet = Image.new("RGB", (SIZE * len(PICTURES), SIZE))
    for n, (paint, hue) in enumerate(PICTURES):
        icon = Icon(hue)
        paint(icon)
        # A little smaller than the whole field, as the button is round.
        art = icon.out.resize((int(BIG * 0.84),) * 2, Image.LANCZOS)
        whole = ground(hue)
        off = (BIG - art.width) // 2
        whole.alpha_composite(art, (off, off))
        sheet.paste(whole.convert("RGB").resize((SIZE, SIZE), Image.LANCZOS), (SIZE * n, 0))
    sheet.save("proto3d/art/icons.jpg", quality=90, subsampling=0)
