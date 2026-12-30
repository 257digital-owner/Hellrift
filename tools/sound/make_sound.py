"""Makes every sound and piece of music in Hellrift. All original, all computed: no samples.
Usage: python3 make_sound.py ../../assets/sound [effects] [music] [places]"""
import sys
from synth import *


# ------------------------------------------------------------- effects
def whoosh(s, lo, hi, peak, sharp=1.6):
    """Air parting: a band of noise that rises to a pitch and falls away."""
    t = T(s)
    shape = np.exp(-((t / s - peak) / .17) ** 2)
    track = lo + (hi - lo) * np.exp(-((t / s - peak) / .22) ** 2)
    return moving(noise(s), track, sharp) * shape


def thud(f=70, s=.3, k=16): return slide(T(s), f * 2.6, f, 38) * decay(T(s), k) * np.clip(T(s) / .0015, 0, 1)
def snap(s=.05, lo=1500, hi=8000, k=120): return band(noise(s), lo, hi) * decay(T(s), k)


def wet(s=.12):
    """Something soft giving way."""
    t = T(s)
    return moving(noise(s), 380 + 1500 * decay(t, 30), 2.2) * decay(t, 26)


def crackle(s, rate, lo=900, hi=6500):
    x = np.zeros(int(s * SR))
    for _ in range(int(s * rate)):
        c = snap(pick(.004, .02), lo, hi, pick(180, 500)) * pick(.2, 1) ** 2
        i = int(pick(0, max(0.001, s - .03)) * SR)
        x[i:i + len(c)] += c[:len(x) - i]
    return x


def chirp(a, b, s, k=9): return slide(T(s), a, b, k) * env(T(s), .004, 0, s - .004)


def chime(notes, gap, s=1.6, dark=1.2): return mix(*(later(bell(n, s, dark) * .8 ** (i * .3), i * gap) for i, n in enumerate(notes)))


def effects():
    def many(name, count, make, loud, quality=3):
        for i in range(count):
            effect(out, f"{name}{i + 1}", make(i), loud, quality)

    # Weapons cutting the air: each class sounds like what it holds.
    many("swing", 3, lambda i: low(room(mix(whoosh(.26 + .03 * i, 420, 2300 + 260 * i, .42), .25 * whoosh(.26, 1800, 5200, .46, 1)), wet=.12), 4200, 1), -19)
    many("heavy", 3, lambda i: room(mix(whoosh(.40 + .03 * i, 150, 1050 + 130 * i, .45) * 1.3, .4 * whoosh(.40, 900, 3000, .5, 1), later(thud(48, .3, 12) * .4, .12)), wet=.15), -16)
    many("claw", 3, lambda i: low(room(mix(whoosh(.15, 900, 3600, .4), later(whoosh(.15, 1100, 4300 + 300 * i, .4), .045), later(whoosh(.13, 1300, 5000, .4) * .8, .085)), wet=.1), 4800, 1), -20)
    many("flail", 3, lambda i: room(mix(whoosh(.38, 170, 1200, .5) * 1.2, *(later(metal(.09, (pick(2100, 3600), pick(4200, 5600)), 60) * .16, pick(0, .22)) for _ in range(7))), wet=.14), -17)

    # Shots.
    many("arrow", 3, lambda i: low(room(mix(thud(120 + 14 * i, .12, 40) * .8, ring(snap(.16, 300, 3000, 34), 410 + 45 * i, 7) * .9, snap(.03, 2000, 9000, 220) * .8, later(whoosh(.24, 1100, 3800, .25, 1.2) * .45, .02)), wet=.12), 5200, 1), -18)
    many("orb", 3, lambda i: room(mix(chirp(1500 + 140 * i, 460, .34, 13) * .5, chirp(2260 + 210 * i, 690, .30, 13) * .28, whoosh(.32, 900, 5200, .2) * .9, thud(90, .2, 22) * .5), wet=.25), -19)
    many("soul", 3, lambda i: room(mix(throat(.42, 330 + 40 * i, 190, 6, ((520, 1), (1250, .7), (2600, .4)), .02, .9) * env(T(.42), .03, .05, .34) * .8, whoosh(.40, 500, 2600, .3) * .8, thud(66, .25, 18) * .5), STONE, .3), -19)
    many("bolt", 3, lambda i: room(mix(chirp(900 - 70 * i, 240, .3, 15) * .5, crackle(.28, 90) * .8, whoosh(.3, 600, 3000, .2) * .8), wet=.2), -20)

    # Blows landing.
    many("hit", 5, lambda i: room(mix(thud(86 + 9 * (i % 3), .2, 26) * 1.1, wet(.11) * .9, snap(.03, 900, 5200, 160) * .9, metal(.12, (pick(1500, 2100), pick(2900, 3900)), 55) * (.10 if i % 2 else .03)), wet=.10), -17)
    many("crunch", 4, lambda i: room(mix(thud(52 + 5 * i, .5, 10) * 1.5, wet(.18) * 1.2, snap(.05, 600, 6000, 85) * 1.4, crackle(.12, 190, 500, 3000) * 1.1, metal(.6, (820 + 60 * i, 1710, 2580, 3890), 13) * .13), wet=.22), -13)
    many("smash", 3, lambda i: room(mix(snap(.06, 500, 4500, 70) * 1.2, *(later(ring(snap(.09, 250, 3500, 55), pick(380, 1150), 9) * pick(.5, 1.2), pick(0, .20) ** 1.2) for _ in range(12)), thud(95, .15, 30) * .6), wet=.16), -17)
    many("bones", 3, lambda i: room(mix(*(later(ring(snap(.06, 700, 6000, 90), pick(900, 2700), 14) * pick(.5, 1.3), pick(0, .34) ** 1.1) for _ in range(16)), thud(100, .14, 34) * .4), wet=.22), -18)
    many("hurt", 3, lambda i: mix(thud(64, .28, 15) * 1.2, wet(.12) * .7, throat(.26, 165 + 14 * i, 112, 9, ((620, 1), (1150, .6), (2500, .25)), .05, .25) * env(T(.26), .008, .05, .2) * .8), -17)

    # Magic, by what it is made of.
    t = T(1.1)
    many("nova", 2, lambda i: room(mix(band(noise(1.1), 90, 1500) * decay(t, 5) * 1.2, thud(40 + 5 * i, 1.0, 4.5) * 1.5, moving(noise(1.1), 260 + 3200 * (1 - decay(t, 5)), 1.6) * decay(t, 5) * .9, chirp(240, 1300, .5, 5) * .16), STONE, .4), -13)
    many("frost", 2, lambda i: room(mix(crackle(.7, 130, 2500, 9500) * decay(T(.7), 3) * 1.3, whoosh(.6, 1300, 5600, .25) * .7, chime([91 + 2 * i, 98, 103], .035, .8, 3) * .22, thud(70, .3, 14) * .8), STONE, .35), -17)
    many("holy", 2, lambda i: room(mix(choir(62 + 5 * i, .5, "ah", .04, .8, 5) * .8, choir(69 + 5 * i, .5, "ah", .04, .8, 5) * .6, bell(74 + 5 * i, 1.6, 1.4) * .5, thud(52, .5, 9) * 1.3, snap(.05, 1200, 7000, 80) * .7), STONE, .45), -14)
    many("blood", 2, lambda i: room(mix(wet(.3) * 1.2, whoosh(.5, 250, 1500, .35) * 1.1, thud(48, .5, 8) * 1.3, throat(.5, 120, 60, 5, ((300, 1), (800, .5)), .08, .3) * env(T(.5), .02, .1, .38) * .5), STONE, .3), -15)
    many("dash", 3, lambda i: room(mix(whoosh(.34, 260, 2600 + 250 * i, .28) * 1.1, whoosh(.24, 1600, 6000, .3, 1) * .3, thud(70, .12, 34) * .35), wet=.08), -19)
    many("volley", 2, lambda i: room(mix(*(later(whoosh(.2, 1200, 4600 + 300 * k, .3, 1.3) * .8, .042 * k) for k in range(5)), *(later(ring(snap(.1, 300, 2800, 45), 430 + 22 * k, 7) * .6, .042 * k) for k in range(5))), wet=.2), -17)
    ts = T(1.8)
    many("slam", 3, lambda i: room(mix(thud(33 + 3 * i, 1.6, 3.4) * 2.0, low(noise(1.8), 700) * decay(ts, 6) * 1.6, snap(.08, 400, 5200, 55) * 1.6, *(later(ring(snap(.08, 200, 2200, 60), pick(180, 620), 6) * pick(.2, .6), pick(.08, .7)) for _ in range(12))), STONE, .35), -11)
    t = T(2.6)
    effect(out, "ultimate", room(mix(*(choir(n, 1.3, "ah", .10, 1.1, 6) * g for n, g in ((50, .9), (57, .8), (62, .8), (65, .7), (69, .6))), thud(30, 2.2, 2.4) * 2.2, whoosh(1.0, 200, 4200, .5) * 1.2,
                                     *(later(bell(n, 1.8, 1.5) * .35, .12 + .07 * i) for i, n in enumerate((74, 77, 81, 86)))), VAST, .5), -11, 4)
    many("roar", 2, lambda i: room(mix(throat(2.3, 104 - 14 * i, 47, 1.5, ((290, 1), (620, .95), (1400, .55), (2600, .3)), .11, .5, .05) * env(T(2.3), .16, .7, 1.4) * 1.3, slide(T(2.3), 74, 35, 2) * env(T(2.3), .16, .5, 1.6) * .7), VAST, .4), -11, 4)

    # The dying, each in its own voice.
    many("imp", 3, lambda i: room(throat(.42, 760 + 110 * i, 330, 6, ((900, 1), (1900, .9), (3300, .5)), .06, .25, .05) * env(T(.42), .01, .08, .32), STONE, .22), -20)
    many("bug", 2, lambda i: room(mix(band(noise(.5), 2600, 8500) * env(T(.5), .01, .08, .4) * (1 + .7 * np.sign(np.sin(TAU * (34 + 9 * i) * T(.5)))) * .5, later(wet(.2) * 1.3, .05), throat(.4, 420, 180, 8, ((1300, 1), (2700, .8)), .1, .6) * env(T(.4), .01, .05, .33) * .5), wet=.2), -20)
    many("beast", 3, lambda i: room(throat(.75, 235 - 25 * i, 128, 3.5, ((480, 1), (1020, .8), (2300, .35)), .07, .25, .075) * env(T(.75), .02, .2, .5), STONE, .25), -18)
    many("brute", 3, lambda i: room(mix(throat(1.0, 112 - 10 * i, 52, 3, ((270, 1), (560, .9), (1300, .35)), .09, .4) * env(T(1.0), .04, .25, .7) * 1.1, later(thud(44, .4, 9) * .8, .3)), STONE, .28), -15)
    many("cult", 3, lambda i: room(throat(.6, 210 - 22 * i, 105, 5, ((700, 1), (1150, .8), (2500, .35)), .035, .6) * env(T(.6), .012, .1, .48), STONE, .35), -19)

    # Fortune.
    many("gold", 4, lambda i: room(mix(*(later(metal(.4, (pick(2050, 2500), pick(3600, 4300), pick(5600, 6600)), 15) * pick(.5, 1), k * pick(.028, .06)) for k in range(4))), wet=.12), -23)
    effect(out, "rare", room(chime([69, 76, 81], .07, 1.4, 1.5) * .8, STONE, .35), -20)
    effect(out, "legendary", room(mix(chime([62, 69, 74, 77, 81, 86], .085, 2.6, .8), later(choir(62, 1.0, "ah", .25, 1.4, 6) * .7, .2), later(choir(69, 1.0, "ah", .25, 1.4, 6) * .6, .2), thud(44, .8, 5) * .9), VAST, .45), -14, 4)
    effect(out, "level", room(mix(*(later(horn(n, .28 if i < 3 else 1.1, 1.3, .02, .3) * .7, i * .13) for i, n in enumerate((57, 62, 66, 69))), later(horn(62, 1.1, 1.2, .03, .5) * .5, .39), later(chime([81, 86, 90], .05, 1.6, 1) * .35, .42), later(skin(55, 1.2) * .7, .39)), STONE, .4), -14, 4)
    effect(out, "quest", room(mix(*(later(plucked(n, 1.8) * .9, i * .11) for i, n in enumerate((62, 69, 74, 77)))), STONE, .4), -18)
    effect(out, "gem", room(mix(chime([86, 93, 98], .045, 1.4, 1.3) * .7, metal(.25, (3100, 4700, 6900), 20) * .25, snap(.03, 1500, 7000, 150) * .8, thud(150, .1, 40) * .5), STONE, .3), -18)
    many("equip", 2, lambda i: room(mix(ring(snap(.09, 200, 2600, 50), 320 + 60 * i, 4) * 1.1, later(metal(.35, (1900 + 160 * i, 3150, 4800), 16) * .22, .05), later(snap(.05, 500, 3000, 70) * .7, .07)), wet=.12), -19)
    effect(out, "potion", room(mix(*(later(chirp(pick(240, 330) * (1 + .13 * i), pick(520, 760) * (1 + .1 * i), .085, 20) * .8, .075 * i) for i in range(5)), later(chime([79, 83, 88], .06, 1.0, 2) * .28, .3), snap(.02, 1200, 5000, 200) * .5), wet=.2), -19)
    effect(out, "bless", room(mix(choir(69, .9, "oo", .2, 1.0, 5), choir(76, .9, "oo", .25, 1.0, 5) * .8, chime([81, 88, 93], .12, 1.8, 1) * .4), VAST, .4), -17)
    effect(out, "gate", room(mix(slide(T(1.7), 48, 130, 1.1) * env(T(1.7), .3, .4, 1.0) * 1.1, moving(noise(1.7), 180 + 1800 * np.sin(np.pi * T(1.7) / 1.7) ** 2, 2.5) * env(T(1.7), .4, .3, 1.0), choir(57, .9, "oh", .3, .7, 5) * .5, choir(64, .9, "oh", .3, .7, 5) * .4), VAST, .45), -15, 4)
    effect(out, "fallen", room(mix(bell(38, 4.0, .7) * .9, skin(42, 2.0, .3, 2.2) * 1.3, *(choir(n, 1.6, "oh", .3, 1.8, 5) * .6 for n in (45, 50, 53))), VAST, .55), -14, 4)
    # The menus: a small soft wooden tap with a note in it, rounded at the front so nothing snaps.
    def tap(i):
        t = T(.16)
        swell = np.sin(np.clip(t / .007, 0, 1) * np.pi / 2) ** 2
        note = hz(74 + 2 * i)
        tone = np.sin(TAU * note * t) * decay(t, 38) + .28 * np.sin(TAU * note * 1.5 * t) * decay(t, 55)
        body = np.sin(TAU * 190 * t) * decay(t, 60) * .45
        return low(room((tone + body) * swell, wet=.16), 2600, 2)

    many("click", 2, tap, -27)

    # Feet, by what is under them. They repeat all the time, so each is a dull, soft thump with
    # nothing sharp or ringing in it, which on a small speaker sounds like treading on glass.
    def tread(f, lo, hi, dur, k, grain=.8):
        body = band(noise(dur), lo, hi) * decay(T(dur), k) * np.clip(T(dur) / .007, 0, 1)
        return mix(thud(f, .09, 50) * np.clip(T(.09) / .006, 0, 1), body * grain)

    def feet(name, count, make, loud):
        many(name, count, lambda i: low(room(make(i), wet=.05), 800, 4), loud)

    feet("stone", 5, lambda i: tread(92 + 7 * i, 160, 750, .09, 48), -31)
    feet("wet", 4, lambda i: mix(tread(88, 180, 900, .14, 30), later(tread(70 + 6 * i, 220, 650, .08, 45) * .5, .035)), -31)
    feet("iron", 4, lambda i: mix(tread(110 + 6 * i, 200, 850, .09, 45), ring(tread(100, 150, 600, .08, 60), 380 + 25 * i, 3) * .35), -31)
    feet("soft", 4, lambda i: tread(78 + 4 * i, 120, 520, .12, 36, 1.0), -31)


# ------------------------------------------------------------- music
MINOR, MAJOR = (0, 3, 7), (0, 4, 7)
D, Eb, F, G, A, Bb, C = 50, 51, 53, 55, 57, 58, 48


def loop(name, score, loud, quality=3):
    x = circular(score.done(), lambda v: high(v, 32))
    write(out, name, level(x, loud), quality)


def theme():
    """Choosing a hero: slow and solemn. A lone cello, answered by horns and a choir."""
    s = Score(66, 48)
    chords = [(D, MINOR), (Bb - 12, MAJOR), (G - 12, MINOR), (A - 12, MAJOR), (D, MINOR), (F, MAJOR), (C, MAJOR), (G - 12, MINOR),
              (Bb - 12, MAJOR), (C, MAJOR), (D, MINOR), (A - 12, MAJOR)]
    bar = 4 * s.beat
    for i, (root, kind) in enumerate(chords):
        at, late = i * 4, i >= 4
        s.put(at, bowed(root - 12, bar, 900, .5, .9, 4), .50, .25, .05, .2)
        for k, step in enumerate(kind):
            s.put(at, bowed(root + step, bar, 1500 + 500 * late, .7, 1.0, 5), .22, (-.5, .1, .5)[k], .05, .35)
            if late:
                s.put(at, choir(root + 12 + step, bar, "oh" if i < 8 else "ah", .8, 1.2, 6), .17, (.5, -.4, 0)[k], .0, .6)
        harp = [root, root + 7, root + 12, root + 12 + kind[1], root + 19, root + 12 + kind[1], root + 12, root + 7]
        for k, n in enumerate(harp):
            s.put(at + k * .5, plucked(n + 12, 2.4, .35), .15 + .05 * (k == 0), -.35 + .1 * k, .1, .35)
        if i % 4 == 0:
            s.put(at, bell(root + 12, 5), .10, .4, 0, .8)
        if late:
            for b, g in ((0, .55), (2.5, .25), (3, .4)):
                s.put(at + b, skin(52, 1.6, .3), g, -.1, .1, .35)
    tune = [(0, 2, 62), (2, 1, 65), (3, 1, 64), (4, 3, 62), (7, 1, 65), (8, 2, 67), (10, 1, 70), (11, 1, 69), (12, 3, 69), (15, 1, 73),
            (16, 2, 74), (18, 1, 72), (19, 1, 69), (20, 3, 72), (23, 1, 69), (24, 2, 67), (26, 2, 64), (28, 2, 70), (30, 2, 67),
            (32, 2, 65), (34, 1, 67), (35, 1, 69), (36, 3, 67), (39, 1, 72), (40, 3, 69), (43, 1, 65), (44, 2, 64), (46, 2, 61)]
    for at, long, n in tune:
        if at < 16:
            s.put(at, bowed(n, long * s.beat, 2600, .16, .35, 2, .008), .46, -.12, .15, .4)
        else:
            s.put(at, horn(n - 12, long * s.beat * .96, 1.0, .09, .3), .30, .2, .1, .5)
            s.put(at, bowed(n, long * s.beat, 3000, .14, .35, 5, .006), .26, -.25, .1, .45)
    loop("theme", s, -17)


def town():
    """Lastlight: a lute, a flute, and somebody still awake."""
    s = Score(92, 48)
    Dm, Cj, Am, Fj, Gj, Bj = (D, MINOR), (C, MAJOR), (A - 12, MINOR), (F, MAJOR), (G - 12, MAJOR), (Bb - 12, MAJOR)
    chords = [Dm, Cj, Dm, Am, Fj, Gj, Dm, Cj, Bj, Fj, Cj, Dm, Bj, Cj, Dm, Am]
    for i, (root, kind) in enumerate(chords):
        at = i * 3
        up = [root, root + 7, root + 12, root + 12 + kind[1], root + 12, root + 7]
        for k, n in enumerate(up):
            s.put(at + k * .5 + pick(0, .02), plucked(n, 2.2, .45), (.44 if k == 0 else .26) * pick(.88, 1.08), -.3, .25, .12)
        if i % 2 == 1:
            s.put(at + 2, plucked(root + 12 + kind[2], 1.8, .4), .18, .35, .2, .2)
        for k, step in enumerate(kind):
            s.put(at, bowed(root + 12 + step, 3 * s.beat, 1100, .7, 1.0, 4), .085, (-.4, .4, .1)[k], .05, .35)
        s.put(at, frame(.35, 150), .13, .2, .3, .1)
        s.put(at + 2, frame(.2, 230), .06, .25, .3, .1)
    tune = [(12, 2, 69), (14, 1, 72), (15, 2, 71), (17, 1, 67), (18, 1.5, 69), (19.5, .5, 67), (20, 1, 65), (21, 3, 64), (24, 2, 62), (26, 1, 65),
            (27, 2, 69), (29, 1, 67), (30, 1.5, 67), (31.5, .5, 69), (32, 1, 64), (33, 3, 62), (36, 1, 65), (37, 1, 67), (38, 1, 69), (39, 2, 72),
            (41, 1, 67), (42, 3, 69)]
    for at, long, n in tune:
        s.put(at, flute(n, long * s.beat * .94), .24, .3, .25, .4)
    loop("town", s, -21)


WILD = [(D, MINOR), (D, MINOR), (Eb, MAJOR), (D, MINOR), (Bb - 12, MAJOR), (C, MINOR), (Eb, MAJOR), (A - 12, MAJOR)]


def wilds():
    """Out in the dark: long low notes, far bells, a few plucked strings. `battle` fits on top."""
    s = Score(96, 64)
    bar = 8 * s.beat
    for i, (root, kind) in enumerate(WILD):
        at = i * 8
        s.put(at, bowed(root - 12, bar, 620, 1.4, 1.8, 4), .55, 0, .05, .25)
        s.put(at, bowed(D - 12, bar, 420, 1.4, 1.8, 3), .30, -.3, 0, .2)
        for k, step in enumerate(kind):
            s.put(at, choir(root + step + (12 if k < 2 else 0), bar, "oo", 1.8, 2.2, 6), .15, (-.6, .6, 0)[k], 0, .7)
            s.put(at + 4, bowed(root + 12 + step, bar * .5, 1300, 1.2, 1.4, 4), .10, (.5, -.5, .1)[k], 0, .5)
        for b, n, g in ((0, root + 12, .28), (1.5, root + 19, .17), (3, root + 12 + kind[1], .22), (5.5, root + 24, .12), (6, root + (22 if i % 2 else 21 if kind == MAJOR else 20), .13)):
            s.put(at + b, plucked(n, 3.0, .3), g, pick(-.6, .6), .1, .55)
        s.put(at, skin(44, 2.2, .1, 2.4), .34, 0, .1, .5)
        s.put(at + 5, skin(50, 1.6, .1, 3.2), .15, .3, .1, .5)
        if i % 2 == 0:
            s.put(at + 2, bell(root + 24, 5, .8), .045, pick(-.8, .8), 0, 1.0)
    s.put(31, horn(D, 3.2, .6, 1.2, 1.4), .15, .5, 0, .9)
    s.put(62, horn(A - 12, 3.0, .6, 1.2, 1.4), .15, -.5, 0, .9)
    loop("wilds", s, -21)


def battle():
    """The same bars with drums and bows: it rises under `wilds` when there is fighting."""
    s = Score(96, 64)
    for i, (root, kind) in enumerate(WILD):
        at = i * 8
        run = [0, 0, 12, 0, kind[1], 0, 12, 7]
        for k in range(32):
            n, on = root - 12 + run[k % 8], k % 8 == 0
            s.put(at + k * .25, spiccato(n + 12, .13, 2500 + 700 * on), (.44 if on else .25 if k % 2 == 0 else .17), -.35, .12, .08)
            if k % 2 == 0:
                s.put(at + k * .25, spiccato(n, .2, 1500), .30, .35, .1, .08)
        for b, g in ((0, .95), (1.5, .5), (2, .7), (3.25, .4), (3.5, .5), (4, .95), (5.5, .6), (6, .75), (7, .55), (7.5, .6), (7.75, .45)):
            s.put(at + b, skin(56 if b in (0, 4) else 76, 1.0, .8, 6), g * .62, .12 if b % 1 else -.12, .16, .12)
        for k in range(16):
            s.put(at + k * .5, shake(), .10 if k % 2 else .05, .5, .1, .05)
        for b in (2, 6):
            s.put(at + b, band(noise(.3), 350, 4200) * decay(T(.3), 17), .26, .05, .25, .2)
        for k, step in enumerate((0, kind[2], 12)):
            s.put(at, horn(root - 12 + step, .9 * s.beat, 1.4, .03, .3), .22, (-.3, .3, 0)[k], .1, .3)
            s.put(at + 1.5, horn(root - 12 + step, .35 * s.beat, 1.3, .02, .2), .15, (-.3, .3, 0)[k], .1, .3)
    loop("battle", s, -19)


def boss():
    """Something very large: a gallop of drums, brass and a choir that wants you dead."""
    s = Score(140, 64)
    Dm, Bj, Cj, Ej, Aj, Gm = (D, MINOR), (Bb - 12, MAJOR), (C, MAJOR), (Eb, MAJOR), (A - 12, MAJOR), (G - 12, MINOR)
    chords = [Dm, Dm, Bj, Cj, Dm, Dm, Ej, Aj, Gm, Bj, Dm, Aj, Bj, Cj, Ej, Aj]
    bar = 4 * s.beat
    for i, (root, kind) in enumerate(chords):
        at = i * 4
        for k in range(8):
            up = (0, 12, 0, 12 + kind[1], 0, 12, 7, 12)[k]
            s.put(at + k * .5, spiccato(root + up, .13, 3200), .42 if k % 4 == 0 else .27, -.35, .1, .08)
            s.put(at + k * .5, spiccato(root - 12, .16, 1700), .34, .3, .1, .06)
        for b, g in ((0, 1), (.75, .45), (1, .7), (1.75, .45), (2, .95), (2.5, .5), (3, .8), (3.5, .6), (3.75, .5)):
            s.put(at + b, skin(52 if b in (0, 2) else 78, .9, .9, 6.5), g * .64, .14 if b % 1 else -.1, .15, .12)
        for b in (1, 3):
            s.put(at + b, band(noise(.34), 300, 5200) * decay(T(.34), 15), .33, .05, .25, .22)
        if i % 4 == 0:
            s.put(at, metal(1.6, (410, 1020, 1730, 2810, 4100), 3), .10, .4, .1, .5)
        s.put(at, bowed(root - 12, bar, 1000, .1, .3, 4), .34, 0, .05, .15)
        for k, step in enumerate(kind):
            s.put(at, choir(root + 12 + step, bar * .9, "ah", .10, .5, 7), .20, (-.5, .5, 0)[k], .1, .45)
        for b, long in ((0, 1.4), (2, .45), (2.75, .45)):
            for k, step in enumerate((0, kind[2], 12)):
                s.put(at + b, horn(root - 12 + step, long * s.beat, 1.7, .02, .2), .17, (-.4, .4, 0)[k], .1, .25)
    tune = [(16, 3, 69), (19, 1, 70), (20, 2, 69), (22, 2, 65), (24, 3, 67), (27, 1, 70), (28, 4, 73), (32, 3, 70), (35, 1, 69), (36, 2, 70), (38, 2, 74),
            (40, 3, 77), (43, 1, 74), (44, 4, 73), (48, 2, 74), (50, 2, 70), (52, 2, 72), (54, 2, 76), (56, 3, 75), (59, 1, 79), (60, 4, 73)]
    for at, long, n in tune:
        s.put(at, horn(n - 12, long * s.beat * .95, 1.8, .03, .25), .34, .15, .12, .3)
        s.put(at, bowed(n, long * s.beat, 3600, .06, .25, 6), .26, -.2, .1, .3)
    loop("boss", s, -15)


def companions():
    """A new road taken together: lute and hand drum, then horns, bows and voices joining one by one."""
    s = Score(100, 96)
    Dm, Bj, Fj, Cj, Gm, Aj = (D, MINOR), (Bb - 12, MAJOR), (F, MAJOR), (C, MAJOR), (G - 12, MINOR), (A - 12, MAJOR)
    chords = [Dm, Bj, Fj, Cj, Dm, Bj, Gm, Aj] + [Dm, Fj, Cj, Gm, Bj, Fj, Gm, Aj] + [Bj, Cj, Dm, Dm, Bj, Cj, Aj, Aj]
    bar = 4 * s.beat
    for i, (root, kind) in enumerate(chords):
        at, part = i * 4, i // 8
        up = [root, root + 7, root + 12, root + 12 + kind[1], root + 19, root + 12 + kind[1], root + 12, root + 7]
        for k, n in enumerate(up):
            s.put(at + k * .5 + pick(0, .015), plucked(n, 2.0, .45), (.34 if k == 0 else .19) * pick(.9, 1.08), -.35, .22, .14)
        s.put(at, bowed(root - 12, bar, 800, .3, .8, 4), .34 + .05 * part, .05, .05, .2)
        for k, step in enumerate(kind):
            s.put(at, bowed(root + 12 + step, bar, 1300, .6, 1.0, 4), .07 + .02 * part, (-.45, .45, .1)[k], .05, .35)
        for b, g in ((0, .5), (2.5, .24), (3, .34)):
            s.put(at + b, skin(52 if b == 0 else 74, 1.1, .5, 5), g * (.55 + .28 * part), .1, .15, .2)
        for b in (1, 1.5, 3.5):
            s.put(at + b, frame(.3, 180), .11 if b == 1 else .07, .3, .2, .1)
        if part >= 1:
            for k in range(8):
                s.put(at + k * .5, spiccato(root + (12 if k % 4 == 2 else 0), .15, 2200), .20 if k % 4 == 0 else .12, -.2, .1, .1)
        if part == 2:
            for k, step in enumerate(kind):
                s.put(at, choir(root + 12 + step, bar * .9, "ah", .4, .9, 6), .14, (-.55, .55, 0)[k], .05, .6)
        if i % 8 == 0:
            s.put(at, bell(root + 24, 5, .8), .05, .5, 0, .9)
    call = [(0, 1.5, 62), (1.5, .5, 65), (2, 2, 69), (4, 1.5, 70), (5.5, .5, 69), (6, 2, 65), (8, 1, 69), (9, 1, 72), (10, 2, 69), (12, 3, 67),
            (16, 1.5, 62), (17.5, .5, 65), (18, 2, 69), (20, 1.5, 74), (21.5, .5, 72), (22, 2, 70), (24, 1.5, 70), (25.5, .5, 69), (26, 2, 67), (28, 3.5, 69)]
    for at, long, n in call:
        s.put(at, flute(n, long * s.beat * .94), .22, .3, .25, .4)
        s.put(at + 32, horn(n - 12, long * s.beat * .95, 1.3, .06, .3), .30, .15, .12, .35)
    answer = [(0, 3, 74), (3, 1, 72), (4, 3, 76), (7, 1, 72), (8, 2, 77), (10, 2, 76), (12, 4, 74), (16, 3, 74), (19, 1, 77), (20, 3, 79),
              (23, 1, 76), (24, 4, 76), (28, 3.5, 73)]
    for at, long, n in answer:
        s.put(at + 64, horn(n - 12, long * s.beat * .95, 1.6, .04, .3), .30, .12, .12, .35)
        s.put(at + 64, bowed(n, long * s.beat, 3200, .1, .3, 6), .22, -.2, .1, .35)
    loop("companions", s, -18)


# ------------------------------------------------------------- places
def air(n, lo, hi):
    """Wind that meets itself again after n samples."""
    f = np.fft.rfftfreq(n, 1 / SR)
    spectrum = rng.standard_normal(len(f)) + 1j * rng.standard_normal(len(f))
    spectrum *= 1 / (1 + (lo / (f + 1)) ** 4) / (1 + (f / hi) ** 4)
    x = np.fft.irfft(spectrum, n)
    return x / x.std()


def gusts(n, times, depth=.6):
    t = np.arange(n) / n
    return 1 - depth + depth * sum(np.sin(TAU * k * t + pick(0, 6)) ** 2 for k in times) / len(times)


def drip(): return chirp(pick(700, 1100), pick(1500, 2300), pick(.03, .06), 40) * .8 + 0


def places():
    def place(name, loud, make, secs=13):
        s = Score(60, secs)
        make(s)
        x = s.done()
        write(out, name, level(circular(x.mean(0), lambda v: high(v, 40)), loud), 2)

    def scatter(s, count, make, gain, far=.6, near=.2):
        for _ in range(count):
            s.put(pick(0, s.n / SR), make(), gain * pick(.35, 1), pick(-.8, .8), near, far)

    def base(s, *layers):
        for lo, hi, gain, times in layers:
            s.dry += air(s.n, lo, hi) * gusts(s.n, times) * gain

    def hall_(s):
        base(s, (140, 420, .05, (1, 2, 3)), (420, 900, .012, (2, 5)))
        scatter(s, 5, lambda: metal(.5, (pick(900, 1300), pick(2100, 2900), 4100), 9), .03, 1.0)
        scatter(s, 1, lambda: bell(50, 5, .8), .05, 1.2)

    def crypt(s):
        base(s, (90, 260, .05, (1, 3)), (1500, 5200, .008, (2, 3)))
        scatter(s, 22, drip, .16, .9)
        scatter(s, 4, lambda: wet(.25), .05, .9)

    def forge(s):
        base(s, (30, 95, .12, (1, 2)), (200, 620, .02, (3, 4)))
        for _ in range(26):
            s.put(pick(0, 13), crackle(.4, 60, 700, 5200), .12 * pick(.3, 1), pick(-.7, .7), .1, .1)
        scatter(s, 4, lambda: metal(1.0, (610, 1480, 2410, 3900), 5), .035, 1.1)
        scatter(s, 9, lambda: chirp(pick(70, 110), pick(150, 230), .18, 12), .14, .2)

    def grotto(s):
        base(s, (80, 240, .05, (1, 2)))
        t = np.arange(s.n) / SR
        for f, r, g in ((4250, 17, .0045), (5130, 23, .0035), (3610, 13, .004)):
            s.dry += np.sin(TAU * round(f * 13) / 13 * t) * np.clip(np.sin(TAU * r * t), 0, 1) ** 2 * gusts(s.n, (3, 5, 7), 1.0) ** 2 * g
        scatter(s, 26, lambda: chirp(pick(150, 330), pick(420, 900), pick(.05, .12), 18), .13, .35)
        scatter(s, 8, drip, .08, .9)

    def shrine(s):
        base(s, (45, 120, .07, (1, 2)))
        for _ in range(12):
            long = pick(.7, 1.5)
            t = T(long)
            words = np.clip(np.sin(TAU * pick(3, 5) * t + pick(0, 6)) + .3, 0, 1)
            s.put(pick(0, 13), band(noise(long), pick(900, 1500), pick(2600, 5200)) * words * env(t, .15, long - .45, .3), .05, pick(-.9, .9), .1, .9)
        for n in (38, 45, 51):
            s.put(pick(0, 13), choir(n, 4.0, "oo", 1.5, 2.0, 5), .09, pick(-.5, .5), 0, 1.0)
        for b in range(0, 13):
            s.put(b, skin(40, .5, .02, 9), .10, 0, 0, .1)
            s.put(b + .28, skin(38, .4, .02, 11), .06, 0, 0, .1)

    def lastlight(s):
        base(s, (110, 330, .035, (1, 2, 3)))
        for _ in range(38):
            s.put(pick(0, 13), crackle(.35, 45, 900, 6000), .10 * pick(.2, 1), .3, .15, .05)
        base(s, (200, 520, .012, (4, 5)))

    for name, loud, make in (("in_hall", -34, hall_), ("in_crypt", -32, crypt), ("in_forge", -31, forge), ("in_grotto", -33, grotto), ("in_shrine", -32, shrine), ("in_town", -34, lastlight)):
        place(name, loud, make)


def glass():
    """A bottle broken over a head: the knock, the burst, the pieces on the floor and the froth."""
    for i in range(3):
        bits = [later(metal(pick(.10, .34), (pick(2600, 4200), pick(4700, 6600), pick(7000, 9200)), pick(16, 34)) * pick(.10, .34), .012 + pick(0, .62) ** 1.5) for _ in range(26)]
        effect(out, f"bottle{i + 1}", room(mix(thud(150 + 16 * i, .14, 30) * 1.3, ring(snap(.07, 500, 4200, 60), 760 + 70 * i, 6) * .9, snap(.10, 2600, 11000, 42) * 1.5, *bits,
                                               later(high(noise(.55), 3400) * env(T(.55), .05, .08, .40) * .10, .05)), wet=.14), -15)


if __name__ == "__main__":
    out = sys.argv[1]
    want = sys.argv[2:] or ["effects", "music", "places"]
    if "effects" in want:
        effects()
    if "music" in want:
        for tune in (theme, town, wilds, battle, boss, companions):
            tune()
    if "glass" in want:
        glass()
    if "places" in want:
        places()
