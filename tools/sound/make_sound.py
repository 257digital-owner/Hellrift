"""Synthesises every sound and piece of music in Hellrift. All original: no samples.
Usage: python3 make_sound.py ../../assets/sound"""
import sys, wave
import numpy as np

SR = 22050
rng = np.random.default_rng(7)
T = lambda s: np.arange(int(s * SR)) / SR


def lp(x, fc):  # one-pole low-pass applied twice, in the frequency domain
    f = np.fft.rfftfreq(len(x), 1 / SR)
    return np.fft.irfft(np.fft.rfft(x) / (1 + (f / fc) ** 2) ** 1.0, len(x))


def band(x, lo, hi):
    f = np.fft.rfftfreq(len(x), 1 / SR)
    return np.fft.irfft(np.fft.rfft(x) / (1 + (f / hi) ** 4) / (1 + (lo / (f + 1)) ** 4), len(x))


def noise(s): return rng.standard_normal(int(s * SR))
def decay(t, k): return np.exp(-t * k)
def sweep(t, a, b, k): return np.sin(2 * np.pi * np.cumsum(b + (a - b) * np.exp(-t * k)) / SR)


def room(x, secs=0.5, mix=0.25, dark=2600):
    ir = lp(noise(secs) * decay(T(secs), 7 / secs), dark)
    ir /= np.sqrt((ir ** 2).sum())
    n = len(x) + len(ir)
    wet = np.fft.irfft(np.fft.rfft(x, n) * np.fft.rfft(ir, n), n)
    return np.pad(x, (0, len(ir))) + wet * mix


def save(name, x, peak, fade=True):
    x = np.tanh(x / np.abs(x).max() * 1.15) / np.tanh(1.15) * peak
    if fade:
        end = np.nonzero(np.abs(x) > 0.004)[0][-1] + 1
        x = x[:end]
        n = min(300, len(x) // 4)
        x[-n:] *= np.linspace(1, 0, n)
        x[:20] *= np.linspace(0, 1, 20)
    with wave.open(f"{out}/{name}.wav", "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes((x * 32767).astype("<i2").tobytes())


# ------------------------------------------------------------- effects
def effects():
    t = T(.28); env = np.sin(np.pi * np.clip(t / .2, 0, 1)) ** 2
    save("swing", band(noise(.28), 500, 2600) * env, .42)
    t = T(.36); env = np.sin(np.pi * np.clip(t / .3, 0, 1)) ** 2
    save("heavy", band(noise(.36), 180, 1500) * env + .4 * sweep(t, 180, 70, 8) * env, .55)
    t = T(.22)
    save("hit", band(noise(.22), 200, 1900) * decay(t, 38) + 1.6 * sweep(t, 210, 60, 30) * decay(t, 22), .55)
    t = T(.5); ring = sum(np.sin(2 * np.pi * f * t) * decay(t, k) for f, k in [(1710, 16), (2580, 20), (3890, 26)])
    save("crunch", room(band(noise(.5), 120, 2600) * decay(t, 20) + 2 * sweep(t, 160, 38, 18) * decay(t, 11) + .22 * ring, .35, .2), .8)
    t = T(.3)
    save("bolt", (sweep(t, 1500, 420, 16) + .5 * sweep(t, 2260, 640, 16)) * decay(t, 15) * .6 + band(noise(.3), 1500, 6000) * decay(t, 24) * .5, .30)
    t = T(.9)
    save("nova", room(band(noise(.9), 90, 1800) * decay(t, 5) + 1.4 * sweep(t, 120, 36, 7) * decay(t, 5) + .5 * sweep(t, 300, 1500, 3) * decay(t, 6), .6, .3), .75)
    t = T(.42); env = np.sin(np.pi * np.clip(t / .38, 0, 1))
    save("dash", band(noise(.42), 300, 3600) * env * np.linspace(.3, 1, len(t)), .55)
    t = T(.8); x = np.zeros(len(t))
    for k in range(6):
        i = int(k * .035 * SR); tt = t[:len(t) - i]; x[i:] += sweep(tt, 1300 + k * 160, 380 + k * 40, 13) * decay(tt, 13)
    save("volley", room(x + .25 * band(noise(.8), 1200, 5000) * decay(t, 11), .4, .25), .5)
    t = T(1.5)
    save("slam", room(lp(noise(1.5), 900) * decay(t, 5) * 1.6 + 2.4 * sweep(t, 110, 27, 9) * decay(t, 3.6) + band(noise(1.5), 800, 3000) * decay(t, 14), .9, .35), .95)
    t = T(2.2); ch = sum(np.sin(2 * np.pi * f * t * (1 + .002 * np.sin(31 * t))) * a for f, a in [(146.8, 1), (220, .8), (293.7, .9), (440, .6), (587.3, .4), (880, .2)])
    save("ultimate", room(ch * np.clip(t / .12, 0, 1) * decay(t, 1.6) + 2 * sweep(t, 90, 30, 6) * decay(t, 2.5) + .6 * band(noise(2.2), 300, 5000) * np.clip(t / .25, 0, 1) * decay(t, 3.5), 1.0, .5), .9)
    t = T(.75); x = np.zeros(len(t))
    for k in range(5):
        i = int(k * .10 * SR); tt = t[:len(t) - i]; x[i:] += sweep(tt, 260 + 45 * k, 620 + 60 * k, 26) * decay(tt, 20)
    save("potion", room(x, .3, .2), .5)
    t = T(.45); save("gold", sum(np.sin(2 * np.pi * f * t) * decay(t, k) for f, k in [(2093, 12), (3136, 15), (4720, 22)]) + np.roll(np.sin(2 * np.pi * 2637 * t) * decay(t, 13), int(.06 * SR)) * (t > .06), .28)
    x = np.zeros(int(2.4 * SR))
    for k, f in enumerate([293.7, 440, 587.3, 698.5, 880]):
        i = int(k * .09 * SR); tt = T(2.4)[:len(x) - i]; x[i:] += sum(np.sin(2 * np.pi * f * m * tt) * decay(tt, 2 + 2 * m) / m for m in (1, 2.01, 3.02))
    save("legendary", room(x, 1.2, .5), .7)
    x = np.zeros(int(1.8 * SR))
    for k, f in enumerate([293.7, 349.2, 440, 587.3]):
        i = int(k * .12 * SR); tt = T(1.8)[:len(x) - i]; x[i:] += sum(np.sin(2 * np.pi * f * m * tt) / m ** 1.4 for m in range(1, 7)) * np.clip(tt / .02, 0, 1) * decay(tt, 2.6)
    save("level", room(lp(x, 3200), .9, .4), .6)
    t = T(.3); save("hurt", lp(noise(.3), 700) * decay(t, 20) * 2 + 1.5 * sweep(t, 150, 55, 20) * decay(t, 14), .62)

    def voice(s, f0, f1, k, formants, rough):
        t = T(s); f = f1 + (f0 - f1) * np.exp(-t * k); ph = 2 * np.pi * np.cumsum(f * (1 + rough * lp(noise(s), 40) * 6)) / SR
        saw = sum(np.sin(m * ph) / m for m in range(1, 26)); src = saw + .5 * noise(s)
        return sum(band(src, c * .8, c * 1.25) * g for c, g in formants)
    for n, (a, b) in enumerate([(210, 80), (150, 58), (290, 110)]):
        t = T(.55); save(f"death{n + 1}", room(voice(.55, a, b, 5, [(520, 1), (1150, .7), (2300, .3)], .05) * np.clip(t / .015, 0, 1) * decay(t, 6), .4, .25), .5)
    t = T(2.4); env = np.clip(t / .18, 0, 1) * np.clip((2.4 - t) / 1.5, 0, 1)
    save("roar", room((voice(2.4, 95, 46, 1.5, [(330, 1), (700, .9), (1500, .5)], .09) + .6 * sweep(t, 70, 34, 2)) * env, 1.4, .5, 1800), 1.0)
    t = T(.5); x = band(noise(.5), 400, 3200) * decay(t, 16)
    for _ in range(9):
        i = int(rng.uniform(.01, .26) * SR); tt = t[:len(t) - i]; x[i:] += np.sin(2 * np.pi * rng.uniform(300, 1300) * tt) * decay(tt, 45) * rng.uniform(.6, 1.6)
    save("smash", x, .55)
    t = T(3.0); x = sum(np.sin(2 * np.pi * f * t) * a for f, a in [(73.4, 1), (77.8, .7), (110, .6), (146.8, .4)]) * decay(t, 1.3)
    save("fallen", room(x + 2 * sweep(t, 90, 26, 4) * decay(t, 2), 1.4, .6), .85)
    t = T(.09); save("click", np.sin(2 * np.pi * 620 * t) * decay(t, 60) + .5 * band(noise(.09), 1000, 4000) * decay(t, 90), .35)


# ------------------------------------------------------------- music
class Track:
    """A loop: everything that rings past the end wraps round to the start."""
    def __init__(self, bpm, bars):
        self.beat = 60 / bpm; self.n = int(bars * 4 * self.beat * SR); self.x = np.zeros(self.n); self.send = np.zeros(self.n)

    def put(self, beat, y, gain, wet=.3):
        i = np.arange(len(y)) + int(beat * self.beat * SR)
        np.add.at(self.x, i % self.n, y * gain); np.add.at(self.send, i % self.n, y * gain * wet)

    def done(self, name, peak, secs=2.2, dark=2400):
        ir = lp(noise(secs) * decay(T(secs), 6.5 / secs), dark); ir /= np.sqrt((ir ** 2).sum())
        ir = np.bincount(np.arange(len(ir)) % self.n, ir, self.n)
        wet = np.fft.irfft(np.fft.rfft(self.send) * np.fft.rfft(ir), self.n)
        save(name, self.x + wet * .9, peak, fade=False)


def hz(n): return 440 * 2 ** ((n - 69) / 12)


def strings(n, s, bright=1500, attack=.25, release=.5):
    t = T(s + release); x = np.zeros(len(t))
    for d in (-.06, -.02, .03, .07):
        ph = 2 * np.pi * hz(n + d) * t + rng.uniform(0, 6) + .12 * np.sin(2 * np.pi * 5.1 * t + d * 40)
        x += sum(np.sin(m * ph) / m for m in range(1, 16) if hz(n) * m < 9000)
    return lp(x, bright) * np.clip(t / attack, 0, 1) * np.clip((s + release - t) / release, 0, 1) * .25


def choir(n, s):
    t = T(s + .9); x = np.zeros(len(t))
    for d in (-.09, 0, .08):
        ph = 2 * np.pi * hz(n + d) * t + rng.uniform(0, 6) + .22 * np.sin(2 * np.pi * 4.6 * t + d * 30)
        x += sum(np.sin(m * ph) / m ** .8 for m in range(1, 22) if hz(n) * m < 9000)
    y = band(x, 430, 760) + .6 * band(x, 900, 1250) + .12 * band(x, 2300, 3000)
    return y * np.clip(t / .6, 0, 1) * np.clip((s + .9 - t) / .9, 0, 1) * .5


def harp(n, s=1.6):
    t = T(s); f = hz(n); return sum(np.sin(2 * np.pi * f * m * t) * decay(t, 2.2 + 1.5 * m) / m ** 1.2 for m in range(1, 9))


def bell(n, s=3.2):
    t = T(s); f = hz(n); return sum(np.sin(2 * np.pi * f * m * t) * decay(t, k) * a for m, k, a in [(1, 1.3, 1), (2.0, 2, .5), (2.76, 3, .35), (5.4, 6, .15)])


def drum(f=62, s=1.1, k=4.5): t = T(s); return sweep(t, f * 2.2, f, 24) * decay(t, k) * 1.4 + lp(noise(s), 500) * decay(t, 16) * 1.1
def tick(s=.12): return band(noise(s), 2500, 8000) * decay(T(s), 45)
def snare(s=.35): return band(noise(s), 300, 3800) * decay(T(s), 14) + .6 * sweep(T(s), 260, 150, 30) * decay(T(s), 18)


def horn(n, s):
    t = T(s + .3); f = hz(n); ph = 2 * np.pi * f * t + .1 * np.sin(2 * np.pi * 4.8 * t)
    return lp(sum(np.sin(m * ph) / m ** .9 for m in range(1, 12)), 1100) * np.clip(t / .09, 0, 1) * np.clip((s + .3 - t) / .3, 0, 1) * .6


CH = {"Dm": (38, 62, 65, 69), "Bb": (34, 58, 62, 65), "Gm": (31, 58, 62, 67), "A": (33, 57, 61, 64), "F": (29, 60, 65, 69), "Eb": (27, 58, 63, 67), "C": (36, 60, 64, 67)}


def theme():  # class select: slow, solemn
    k = Track(76, 12)
    for b, c in enumerate("Dm Bb Gm A Dm F Eb A Bb C Dm A".split()):
        root, *tri = CH[c]
        k.put(b * 4, strings(root, 4 * k.beat, 700, .5), .55); k.put(b * 4, strings(root + 12, 4 * k.beat, 900, .5), .28)
        for n in tri: k.put(b * 4, choir(n, 4 * k.beat), .30, .6); k.put(b * 4, strings(n, 4 * k.beat, 1100, .7), .10)
        arp = [root + 12, tri[0], tri[1], tri[2], tri[0] + 12, tri[2], tri[1], tri[0]]
        for i, n in enumerate(arp): k.put(b * 4 + i * .5, harp(n), .13, .5)
        k.put(b * 4, drum(48, 1.8, 2.6), .50, .5)
        if b % 4 == 3: [k.put(b * 4 + 2 + i * .5, drum(52, 1.2, 4), .22 + .08 * i, .5) for i in range(4)]
    tune = [(0, 74, 3), (3, 76, 1), (4, 77, 2), (6, 74, 2), (8, 70, 2), (10, 72, 1), (11, 74, 1), (12, 73, 4),
            (16, 69, 1.5), (17.5, 74, .5), (18, 77, 2), (20, 81, 3), (23, 79, 1), (24, 79, 2), (26, 75, 2), (28, 76, 2), (30, 73, 2),
            (32, 74, 2), (34, 77, 2), (36, 79, 1.5), (37.5, 77, .5), (38, 76, 2), (40, 74, 4), (44, 73, 2), (46, 69, 2)]
    for b, n, d in tune: k.put(b, bell(n), .15, .7); k.put(b, strings(n - 12, d * k.beat * .95, 1500, .12, .35), .40, .5)
    k.done("theme", .62)


def dungeon():  # exploring and fighting: a low, driving pulse
    k = Track(104, 12)
    for b, c in enumerate("Dm Dm Bb A Dm Dm Eb A Gm Gm Eb A".split()):
        root, *tri = CH[c]; r = root if root >= 33 else root + 12
        for i in range(8): k.put(b * 4 + i * .5, strings(r + (12 if i in (3, 6) else 0), .16, 1300, .012, .10), .85 if i % 4 == 0 else .58, .15)
        k.put(b * 4, strings(r - 12, 4 * k.beat, 420, .3), .35)
        if b % 4 > 1:
            for n in tri: k.put(b * 4, choir(n, 4 * k.beat), .20, .7)
        for at, g in [(0, .75), (1.5, .4), (2, .55), (3.5, .38)]: k.put(b * 4 + at, drum(56, 1.0, 5), g, .3)
        for i in range(8): k.put(b * 4 + i * .5 + .25, tick(), .05 + .03 * (i % 2), .3)
        if b % 4 == 3: [k.put(b * 4 + 3 + i * .25, drum(74, .7, 8), .28 + .07 * i, .4) for i in range(4)]
    for b, n, d in [(4, 62, 3), (7, 61, 1), (8, 58, 4), (20, 65, 3), (23, 64, 1), (24, 63, 4), (32, 62, 2), (34, 67, 2), (36, 70, 3), (39, 69, 1), (40, 67, 3), (44, 64, 4)]:
        k.put(b, horn(n, d * k.beat * .95), .30, .6)
    k.done("dungeon", .55, 1.8)


def boss():  # the Rift Guardian: fast, with choir stabs
    k = Track(138, 16)
    for b, c in enumerate("Dm Dm Eb Eb Dm Dm Bb A Gm Gm Eb Eb Dm Eb Bb A".split()):
        root, *tri = CH[c]; r = root if root >= 33 else root + 12
        pat = [0, 0, 12, 0, 1, 0, 12, 7] if c == "Dm" else [0, 0, 12, 0, 7, 0, 12, 7]
        for i, p in enumerate(pat): k.put(b * 4 + i * .5, strings(r + p, .13, 1700, .008, .08), .8 if i % 2 == 0 else .6, .12)
        for at in (0, 1.5, 3): [k.put(b * 4 + at, choir(n, .30), .34, .7) for n in tri] if b % 2 == 0 else None
        if b % 2: [k.put(b * 4, choir(n, 3.5 * k.beat), .24, .7) for n in tri]
        for at, g in [(0, .8), (.75, .45), (1.5, .6), (2.5, .6), (3.25, .45)]: k.put(b * 4 + at, drum(52, .8, 6), g, .25)
        for at in (1, 3): k.put(b * 4 + at, snare(), .28, .35)
        for i in range(16): k.put(b * 4 + i * .25, tick(.07), .05 + .04 * (i % 4 == 0), .1)
    for b, n, d in [(0, 62, 1.5), (1.5, 65, 1.5), (3, 69, 5), (8, 70, 1.5), (9.5, 67, 1.5), (11, 63, 5), (16, 74, 3), (19, 72, 1), (20, 69, 4), (24, 70, 4), (28, 69, 2), (30, 73, 2),
                    (32, 74, 3), (35, 70, 1), (36, 67, 4), (40, 75, 3), (43, 72, 1), (44, 67, 4), (48, 74, 4), (52, 75, 4), (56, 77, 4), (60, 76, 2), (62, 73, 2)]:
        k.put(b, horn(n - 12, d * k.beat * .9), .42, .5); k.put(b, strings(n, d * k.beat * .9, 1900, .05, .2), .25, .5)
    k.done("boss", .60, 1.4)


if __name__ == "__main__":
    out = sys.argv[1]
    import os; os.makedirs(out, exist_ok=True)
    effects(); theme(); dungeon(); boss()
