"""The instruments, rooms and mixing desk behind `make_sound.py`. Everything is computed; there
are no samples."""
import os
import subprocess
import wave
import numpy as np
from scipy import signal

SR = 44100
TAU = 2 * np.pi
rng = np.random.default_rng(11)


def T(s): return np.arange(int(s * SR)) / SR
def hz(n): return 440.0 * 2 ** ((n - 69) / 12)
def noise(s): return rng.standard_normal(int(s * SR))
def decay(t, k): return np.exp(-t * k)
def pick(a, b): return float(rng.uniform(a, b))


# ------------------------------------------------------------- filters and shapes
def low(x, fc, order=2): return signal.sosfilt(signal.butter(order, min(fc, SR * .45), "low", fs=SR, output="sos"), x)
def high(x, fc, order=2): return signal.sosfilt(signal.butter(order, fc, "high", fs=SR, output="sos"), x)
def band(x, lo, hi, order=2): return signal.sosfilt(signal.butter(order, [lo, min(hi, SR * .45)], "band", fs=SR, output="sos"), x)


def ring(x, f, q):
    """A resonance at f."""
    b, a = signal.iirpeak(min(f, SR * .45), q, fs=SR)
    return signal.lfilter(b, a, x)


def moving(x, track, q=1.2, kind="band"):
    """A filter whose frequency follows `track` (one value a sample): a state-variable filter run
    in short blocks."""
    out, n = np.zeros_like(x), 64
    lo = ba = 0.0
    f = 2 * np.sin(np.pi * np.clip(track, 20, SR / 6.5) / SR)
    d = 1.0 / q
    xs, fs = x.tolist(), f[::n].repeat(n)[:len(x)].tolist()
    res = [0.0] * len(x)
    for i, (v, k) in enumerate(zip(xs, fs)):
        lo += k * ba
        hi = v - lo - d * ba
        ba += k * hi
        res[i] = ba if kind == "band" else lo if kind == "low" else hi
    out[:] = res
    return out


def env(t, attack, hold, release):
    """Up, along, and down again, with rounded corners."""
    a = np.clip(t / max(attack, 1e-4), 0, 1)
    r = np.clip((attack + hold + release - t) / max(release, 1e-4), 0, 1)
    return np.sin(a * np.pi / 2) ** 2 * np.sin(r * np.pi / 2) ** 2


def slide(t, a, b, k):
    """A tone gliding from a to b."""
    return np.sin(TAU * np.cumsum(b + (a - b) * np.exp(-t * k)) / SR)


def warm(x, drive=1.5): return np.tanh(x * drive) / np.tanh(drive)
def fit(x, n): return np.pad(x, (0, max(0, n - len(x))))[:n]


def mix(*parts):
    n = max(len(p) for p in parts)
    return sum(fit(p, n) for p in parts)


def later(x, s): return np.pad(x, (int(s * SR), 0))


# ------------------------------------------------------------- rooms
def hall(secs, dark, early=6, seed=3, width=1.0):
    """The answer of a room to a click, one for each ear: a few separate echoes, then a tail that
    loses its brightness as it dies."""
    r = np.random.default_rng(seed)
    n = int(secs * SR)
    t = np.arange(n) / SR
    sides = []
    common = r.standard_normal(n)
    for _ in range(2):
        x = r.standard_normal(n) * width + common * (1 - width)
        tail = np.zeros(n)
        for fc, k in ((dark * .35, 5.0), (dark, 7.5), (dark * 2.6, 13.0)):
            tail += low(x, fc) * np.exp(-t * k / secs)
        tail *= np.clip(t / .012, 0, 1)
        for _ in range(early):
            i = int(r.uniform(.006, .055) * SR)
            tail[i] += r.choice([-1, 1]) * r.uniform(2, 5)
        sides.append(tail / np.sqrt((tail ** 2).sum()))
    return sides


SMALL, STONE, VAST = hall(.45, 3200, seed=5), hall(1.3, 2600, seed=6), hall(3.2, 2300, seed=7)


def room(x, space=SMALL, wet=.25):
    """One ear's worth of a room, for effects."""
    return mix(x, signal.fftconvolve(x, space[0]) * wet)


# ------------------------------------------------------------- voices
def throat(s, f0, f1, k, formants, rough=.05, breath=.12, wobble=0.0):
    """A creature's voice: pulses of a throat, rough and breathy, through the shape of a mouth."""
    t = T(s)
    drift = low(noise(s), 30) * rough * 9
    f = (f1 + (f0 - f1) * np.exp(-t * k)) * (1 + drift + wobble * np.sin(TAU * 11 * t))
    phase = np.cumsum(f) / SR
    pulse = 2 * (phase % 1) - 1
    # A slower pulse underneath makes it growl.
    x = pulse * (1 + .6 * np.sign(np.sin(np.pi * phase))) * .6 + noise(s) * breath
    y = sum(band(x, max(40, c * .82), c * 1.2, 1) * g for c, g in formants)
    return y / np.abs(y).max()


# ------------------------------------------------------------- instruments (all return one note, dry)
def saw(f, t, top=6000):
    """A saw without the harshness of partials too high to hold."""
    x = np.zeros(len(t))
    n = max(1, int(min(top, SR * .42) / np.max(f)))
    phase = TAU * (np.cumsum(f) / SR if np.ndim(f) else f * t)
    for k in range(1, min(n, 40) + 1):
        x += np.sin(phase * k + k * k * .7) / k
    return x


def bowed(n, s, bright=2400, attack=.35, release=.6, players=5, vib=.0045):
    """A section of strings."""
    t = T(s + release)
    out = np.zeros(len(t))
    for i in range(players):
        rate, late = pick(4.6, 5.8), pick(0, .03)
        f = hz(n) * 2 ** (pick(-7, 7) / 1200) * (1 + vib * np.clip(t / .6, 0, 1) * np.sin(TAU * rate * t + pick(0, 6)))
        out += np.roll(saw(f, t, bright * 2.2), int(late * SR))
    body = low(out, bright) + .35 * ring(out, 290, 1.6) + .25 * ring(out, 480, 1.8) + .12 * high(noise(s + release), 2500) * .3
    return body * env(t, attack, s - attack, release) / players


def spiccato(n, s=.22, bright=2600):
    """Short, bouncing strokes of low strings."""
    t = T(s + .12)
    x = sum(saw(hz(n) * 2 ** (pick(-8, 8) / 1200), t, bright * 2) for _ in range(4)) / 4
    x = low(x, bright) + .4 * ring(x, 240, 1.4) + high(noise(s + .12), 1800) * decay(t, 60) * .25
    return x * np.clip(t / .006, 0, 1) * decay(t, 13)


def choir(n, s, vowel="ah", attack=.5, release=.9, voices=7):
    t = T(s + release)
    shape = dict(ah=((650, 90, 1.0), (1080, 110, .55), (2500, 160, .22), (3400, 200, .10)),
                 oh=((420, 80, 1.0), (820, 90, .42), (2400, 160, .10), (3300, 200, .05)),
                 oo=((320, 70, 1.0), (700, 80, .22), (2300, 160, .04), (3200, 200, .02)))[vowel]
    out = np.zeros(len(t))
    for _ in range(voices):
        f = hz(n) * 2 ** (pick(-11, 11) / 1200)
        phase = TAU * np.cumsum(f * (1 + .006 * np.sin(TAU * pick(4.6, 6.0) * t + pick(0, 6)) + .003 * fit(low(rng.standard_normal(len(t)), 6) * 12, len(t)))) / SR
        for k in range(1, 26):
            h = f * k
            if h > 5200:
                break
            gain = sum(a / (1 + ((h - c) / (w * 1.6)) ** 2) for c, w, a in shape) + .02
            out += np.sin(phase * k + pick(0, 6)) * gain / k ** .35
    breath = band(rng.standard_normal(len(t)), 1800, 5200) * .05
    return (out / voices + breath) * env(t, attack, s - attack, release)


def horn(n, s, power=1.0, attack=.07, release=.25):
    """Low brass: the louder, the brighter."""
    t = T(s + release)
    e = env(t, attack, s - attack, release)
    out = np.zeros(len(t))
    for _ in range(3):
        f = hz(n) * 2 ** (pick(-6, 6) / 1200)
        phase = TAU * f * t + .02 * np.sin(TAU * 5.1 * t)
        for k in range(1, 22):
            if f * k > 7000:
                break
            out += np.sin(phase * k) * e ** (1 + k * .16 / power) / k ** .75 * np.exp(-((f * k - 520) / 1900) ** 2 * .6)
    return warm(out / 3 * .8, 1.3)


def plucked(n, s=2.2, bright=.5, body=True):
    """A lute or harp string: every partial dies at its own pace."""
    t = T(s)
    f, out = hz(n), np.zeros(len(t))
    where = pick(.13, .2)
    for k in range(1, 30):
        fk = f * k * np.sqrt(1 + .00012 * k * k)
        if fk > 9000:
            break
        out += np.sin(TAU * fk * t + pick(0, .4)) * np.sin(np.pi * k * where) / k ** (1.7 - bright) * np.exp(-t * (1.3 + .16 * k ** 1.5 + f / 420))
    x = out * np.clip(t / .0015, 0, 1) + band(noise(s), 900, 4200) * decay(t, 190) * .12
    return x + (.35 * ring(x, 118, 3) + .28 * ring(x, 226, 4) if body else 0)


def flute(n, s, attack=.09, release=.18):
    t = T(s + release)
    f = hz(n) * (1 + .007 * np.clip((t - .25) / .4, 0, 1) * np.sin(TAU * 5.2 * t))
    phase = TAU * np.cumsum(f) / SR
    x = np.sin(phase) + .28 * np.sin(2 * phase + .4) + .10 * np.sin(3 * phase) + .03 * np.sin(4 * phase)
    air = band(rng.standard_normal(len(t)), hz(n) * .9, hz(n) * 3.2) * (.05 + .28 * decay(t, 16))
    return (x + air) * env(t, attack, s - attack, release)


def bell(n, s=4.5, dark=1.0):
    """Cast metal: partials that do not agree."""
    t = T(s)
    parts = ((.5, .9, .5), (1, 1.0, .8), (1.19, .7, 1.2), (1.5, .45, 1.5), (2.0, .6, 1.8), (2.51, .32, 2.6), (3.01, .22, 3.4), (4.17, .13, 5), (5.43, .07, 7))
    x = sum(a * np.sin(TAU * hz(n) * r * t + pick(0, 6)) * decay(t, k * dark) for r, a, k in parts)
    return x * np.clip(t / .002, 0, 1)


def skin(f=60, s=1.4, slap=.5, k=4.2):
    """A big drum."""
    t = T(s)
    x = slide(t, f * 2.4, f, 26) * decay(t, k) * 1.3 + .4 * slide(t, f * 3.4, f * 1.59, 30) * decay(t, k * 2.2)
    return warm(x + low(noise(s), 420) * decay(t, 15) * 1.6 + band(noise(s), 1200, 4200) * decay(t, 85) * slap, 1.4)


def frame(s=.35, f=190):
    """A small hand drum."""
    t = T(s)
    return slide(t, f * 1.5, f, 50) * decay(t, 16) + band(noise(s), 700, 3200) * decay(t, 42) * .5


def shake(s=.13): return high(noise(s), 5200) * env(T(s), .02, 0, s - .02) * .4


def metal(s, partials, k, bright=1.0):
    """A struck blade or plate."""
    t = T(s)
    return sum(np.sin(TAU * f * pick(.985, 1.015) * t + pick(0, 6)) * decay(t, k * (.6 + i * .28)) * bright ** i / (1 + i * .35) for i, f in enumerate(partials))


# ------------------------------------------------------------- the desk
class Score:
    """A loop in stereo. Whatever rings on past the end comes round again at the beginning, so
    that it can go on for ever without a seam."""

    def __init__(self, bpm, beats):
        self.beat = 60.0 / bpm
        self.n = int(round(beats * self.beat * SR))
        self.dry, self.near, self.far = (np.zeros((2, self.n)) for _ in range(3))

    def put(self, at, x, gain=1.0, pan=0.0, near=.15, far=.25):
        """`at` in beats; `pan` from -1, left, to 1, right."""
        i = (int(at * self.beat * SR) + np.arange(len(x))) % self.n
        a = (pan + 1) * np.pi / 4
        for ear, g in enumerate((np.cos(a), np.sin(a))):
            y = x * gain * g * 1.414
            np.add.at(self.dry[ear], i, y)
            np.add.at(self.near[ear], i, y * near)
            np.add.at(self.far[ear], i, y * far)

    def done(self, space=VAST):
        out = self.dry.copy()
        for send, answer in ((self.near, STONE), (self.far, space)):
            for ear in range(2):
                ir = np.zeros(self.n)
                np.add.at(ir, np.arange(len(answer[ear])) % self.n, answer[ear])
                out[ear] += np.fft.irfft(np.fft.rfft(send[ear]) * np.fft.rfft(ir), self.n) * 1.6
        return out


def circular(x, f):
    """Runs a filter over a loop so that its end meets its beginning."""
    n = x.shape[-1]
    return f(np.concatenate([x[..., -n // 2:], x], -1))[..., -n:]


def level(x, loud):
    """Sets how loud something sounds (its middling level, in dB below full), and holds peaks."""
    x = np.asarray(x, float)
    weighed = high(low(x, 9000), 90) if x.ndim == 1 else np.stack([high(low(c, 9000), 90) for c in x])
    power = np.sqrt((weighed ** 2).mean(0) if x.ndim == 2 else weighed ** 2)
    block = np.sqrt(np.convolve(power ** 2, np.ones(4410) / 4410, "same"))
    x = x * 10 ** (loud / 20) / max(np.percentile(block, 90), 1e-6)
    over = np.abs(x)
    return np.where(over > .7, np.sign(x) * (.7 + .28 * np.tanh((over - .7) / .28)), x)


def write(folder, name, x, quality):
    x = np.atleast_2d(x)
    raw = f"{folder}/{name}.wav"
    with wave.open(raw, "wb") as w:
        w.setnchannels(x.shape[0])
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes((np.clip(x.T, -1, 1) * 32767).astype("<i2").tobytes())
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", raw, "-c:a", "libvorbis", "-q:a", str(quality), "-map_metadata", "-1",
                    "-fflags", "+bitexact", "-flags:a", "+bitexact", f"{folder}/{name}.ogg"], check=True)
    os.remove(raw)


def effect(folder, name, x, loud, quality=3):
    """A short sound: trimmed, with soft ends."""
    x = high(x, 28)
    x = level(x, loud)
    # Nothing jumps out much louder than the sound as a whole.
    most = 5.0 * 10 ** (loud / 20)
    over = np.abs(x) > most * .6
    x = np.where(over, np.sign(x) * most * (.6 + .4 * np.tanh((np.abs(x) / most - .6) / .4)), x)
    end = np.flatnonzero(np.abs(x) > .0025)[-1] + 1
    x = x[:end].copy()
    n = min(int(.02 * SR), len(x) // 3)
    x[-n:] *= np.linspace(1, 0, n) ** 2
    x[:16] *= np.linspace(0, 1, 16)
    write(folder, name, x, quality)
