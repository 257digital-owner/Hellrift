# Paints the ground and the seas of the 3D painted levels: 512 across, and they repeat without a seam.
#   python3 ground.py OUT_FOLDER
import cv2, numpy as np, sys
N = 512
out = sys.argv[1]
Y, X = np.mgrid[:N, :N].astype(np.float32)

def noise(seed, first=4, layers=6, fall=.55):
    """Clouds that repeat."""
    r = np.random.default_rng(seed); a = np.zeros((N, N), np.float32); k = 1.0; t = 0
    for i in range(layers):
        n = first * 2 ** i
        if n > N // 2: break
        g = np.pad(r.random((n, n)).astype(np.float32), 3, mode='wrap')
        big = cv2.remap(g, X * n / N + 3, Y * n / N + 3, cv2.INTER_CUBIC)
        a += big * k; t += k; k *= fall
    a /= t; return np.clip((a - a.min()) / (a.max() - a.min()), 0, 1)

def cells(seed, n, warp=0.0, jitter=.85):
    """Paving: how far each dot is from a joint, and which stone it is on."""
    r = np.random.default_rng(seed); gx, gy = np.meshgrid(np.arange(n), np.arange(n))
    P = np.stack([gx + .5 + (r.random((n, n)) - .5) * jitter, gy + .5 + (r.random((n, n)) - .5) * jitter], -1).reshape(-1, 2) * N / n
    P = np.concatenate([P + [i * N, j * N] for i in (-1, 0, 1) for j in (-1, 0, 1)]); ids = np.tile(np.arange(n * n), 9)
    x, y = X + (noise(seed + 1, 8) - .5) * warp, Y + (noise(seed + 2, 8) - .5) * warp
    a = np.full((N, N), 1e9, np.float32); b = a.copy(); who = np.zeros((N, N), int)
    for (px, py), i in zip(P, ids):
        if not (-90 < px < N + 90 and -90 < py < N + 90): continue
        d = np.hypot(x - px, y - py); near = d < a
        b = np.where(near, a, np.minimum(b, d)); who = np.where(near, i, who); a = np.where(near, d, a)
    return b - a, who

def relief(h, k=2.2):
    gx = np.roll(h, -1, 1) - np.roll(h, 1, 1); gy = np.roll(h, -1, 0) - np.roll(h, 1, 0)
    return np.clip(1 + (gx + gy) * k, .35, 1.8)

def mix(a, b, k): return a + (b - a) * k[..., None]
C = lambda *c: np.array(c, np.float32)
def save(n, im, q=84): cv2.imwrite(f'{out}/{n}.jpg', np.clip(im[..., ::-1] * 255, 0, 255).astype(np.uint8), [1, q])

def paving(seed, n, dark, light, joint, gap=5, warp=26, rough=.5):
    d, who = cells(seed, n, warp); r = np.random.default_rng(seed + 9).random(n * n)
    f, g = noise(seed + 3), noise(seed + 4, 16)
    j = np.clip(d / gap, 0, 1); h = np.minimum(d, 14) / 14 * .5 + f * rough + g * .22
    c = mix(dark, light, np.clip(.25 + .5 * r[who] + .5 * (f - .5) + .35 * (g - .5), 0, 1)) * relief(cv2.GaussianBlur(h, (0, 0), .8), 4.2)[..., None]
    return mix(joint, c, j), d, f, g

# Ice over old stone, with snow lying in the hollows.
c, d, f, g = paving(11, 7, C(.20, .28, .36), C(.44, .55, .64), C(.10, .22, .34))
snow = np.clip((noise(17, 5) - .50) * 5 + (g - .5), 0, 1); save('cathedral', mix(c, C(.80, .90, .98) * (.82 + .25 * g[..., None]), snow * .85))
# Ash and iron with fire in the joints.
c, d, f, g = paving(21, 6, C(.13, .10, .09), C(.30, .23, .20), C(.05, .03, .03), 6)
hot = np.clip(1 - d / 3.2, 0, 1) * np.clip((noise(27, 4) - .48) * 6, 0, 1); save('forge', c + hot[..., None] * C(1.0, .36, .05))
# Drowned flagstones, green at the edges.
c, d, f, g = paving(31, 6, C(.22, .25, .23), C(.46, .47, .40), C(.05, .12, .12))
moss = np.clip((noise(37, 5) - .52) * 5, 0, 1) * np.clip(1.4 - d / 22, 0, 1); save('temple', mix(c, C(.20, .34, .15) * (.6 + .8 * g[..., None]), moss * .8))
# Old paving under red leaves and roots.
c, d, f, g = paving(41, 8, C(.19, .15, .14), C(.38, .32, .29), C(.08, .03, .03))
leaf, who = cells(45, 34, 6); r = np.random.default_rng(46).random(34 * 34)[who]
lie = (r > .52) & (noise(47, 5) > .50) & (leaf > 1.2); save('ruins', np.where(lie[..., None], C(.52, .07, .06) * (.45 + 1.0 * r[..., None]) * (.7 + .6 * g[..., None]), c))
# Burnt crater floor, split by the rift.
c, d, f, g = paving(51, 6, C(.20, .16, .16), C(.42, .34, .30), C(.06, .04, .06), 7)
rift = np.clip(1 - d / 3.0, 0, 1) * np.clip((noise(57, 3) - .55) * 7, 0, 1); save('crater', c + rift[..., None] * C(.62, .20, 1.0))
# Black marble with gold in the seams.
c, d, f, g = paving(61, 4, C(.10, .08, .09), C(.21, .17, .18), C(.04, .02, .02), 5, 0, .3)
vein = np.clip(1 - np.abs(noise(63, 3) - .5) * 60, 0, 1); gold = np.clip(1 - np.abs(d - 9) / 1.6, 0, 1)
save('throne', c + vein[..., None] * C(.30, .05, .03) + gold[..., None] * C(.50, .32, .10))

def web(seed, n, thin): d, _ = cells(seed, n, 46); return np.exp(-d / thin)
# Seas. Lava: a dark crust on something very bright.
k = np.clip(web(71, 7, 7) + .55 * web(73, 15, 4) * noise(74, 4), 0, 1); f = noise(75, 6)
save('lava', mix(mix(C(.10, .03, .02), C(.34, .07, .02), f), C(1.0, .42, .06), np.clip(k * 1.25, 0, 1)) + np.clip(k - .72, 0, 1)[..., None] * C(1., 2.0, 1.2))
# Water with light playing in it.
k = np.clip(web(81, 9, 4) * .8 + web(83, 17, 2.6) * .4, 0, 1); f = noise(85, 4)
save('water', mix(mix(C(.01, .10, .13), C(.03, .26, .28), f), C(.35, .95, .90), k * .62))
# A frozen river, lit from below.
k = web(91, 6, 3.0) + .4 * web(93, 13, 1.8); f = noise(95, 4)
save('ice', mix(mix(C(.05, .20, .36), C(.20, .50, .72), f), C(.85, .97, 1.0), np.clip(k, 0, 1) * .8))
# Thicket: leaves over leaves, seen from above.
im = np.zeros((N, N, 3), np.float32) + C(.05, .01, .015)
for i, n in enumerate((14, 22, 30)):
    d, who = cells(101 + i, n, 14); r = np.random.default_rng(105 + i).random(n * n)[who]; on = np.clip(d / 4, 0, 1) * (r > .35)
    im = mix(im, C(.62, .05, .06) * (.22 + .85 * r[..., None]) * (.4 + .3 * i), on)
save('thicket', im * relief(im[..., 0], 2.0)[..., None])
# The dark under everything, with the rift crawling in it.
f, g = noise(111, 3), noise(113, 4); k = np.clip(1 - np.abs(noise(115, 3, 7, .6) - .5) * 26, 0, 1) * np.clip((g - .35) * 2, 0, 1)
save('void', mix(C(.02, .01, .04), C(.13, .06, .22), f) + k[..., None] * C(.52, .18, .95))
# Bark and rock for whatever stands about.
f = noise(121, 4); g = noise(122, 16); ridge = 1 - np.abs(noise(123, 6, 6, .6) - .5) * 2
save('rock', (C(.62, .60, .60) * (.42 + .75 * f[..., None])) * relief(ridge * .8 + g * .25, 4.5)[..., None])
