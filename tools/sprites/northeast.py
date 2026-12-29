"""Bobby Joe's northeast portal, its five maps and its five bosses, made ready for the game.
Usage: python3 northeast.py PORTAL MAP1..MAP5 SHEET_OF_THREE SHEET_OF_TWO   (run in the repo)
The magenta behind the portal and the bosses becomes clear, edges and gaps included; nothing is cropped."""
import os
import sys
import cv2
import numpy as np

portal, *rest = [cv2.imread(p) for p in sys.argv[1:9]]
maps, sheets = rest[:5], rest[5:]
A = 'assets/'
for d in ('gates', 'maps', 'bosses'):
    os.makedirs(A + d, exist_ok=True)
best = [cv2.IMWRITE_PNG_COMPRESSION, 9]


def clear(im):
    """Colours and cover of a picture painted on magenta: what is magenta by a pixel is taken out of it."""
    f = im.astype(np.float32)
    b, g, r = f[..., 0], f[..., 1], f[..., 2]
    edge = np.concatenate([f[:8].reshape(-1, 3), f[-8:].reshape(-1, 3)])
    key = np.median(edge, 0)
    # How much of the pixel is backdrop: magenta has red and blue together and far above its green.
    spill = np.minimum(r / key[2], b / key[0]) - g / 255
    back = np.clip((spill - .10) / .72, 0, 1)
    a = 1 - back
    own = (f - key * back[..., None]) / np.maximum(a, .06)[..., None]
    # Whatever is left of the glare on an edge: blue never stands above what green and red allow it.
    near = cv2.dilate((back > .04).astype(np.uint8), np.ones((7, 7), np.uint8)) > 0
    lid = np.maximum(own[..., 1], own[..., 2] * .55) * 1.08 + 4
    own[..., 0] = np.where(near, np.minimum(own[..., 0], lid), own[..., 0])
    tint = np.minimum(own[..., 2], own[..., 0]) - own[..., 1]
    own[..., 2] = np.where(near & (tint > 0), own[..., 2] - tint * .8, own[..., 2])
    a = np.where(a < .05, 0, np.where(a > .93, 1, a))
    own = np.clip(own, 0, 255)
    own[a == 0] = 0
    return np.dstack([own, a * 255]).astype(np.uint8)


def whole(im, pad=12):
    y, x = np.where(im[..., 3] > 8)
    y0, y1, x0, x1 = y.min(), y.max() + 1, x.min(), x.max() + 1
    out = np.zeros((y1 - y0 + pad * 2, x1 - x0 + pad * 2, 4), np.uint8)
    out[pad:-pad, pad:-pad] = im[y0:y1, x0:x1]
    return out


def apart(im, n):
    """The figures of a sheet, left to right, each with everything that hangs on it: loose bits go to
    whichever figure they are nearest."""
    count, lab, stat, mid = cv2.connectedComponentsWithStats((im[..., 3] > 40).astype(np.uint8), connectivity=8)
    big = sorted(sorted(range(1, count), key=lambda i: -stat[i, 4])[:n], key=lambda i: mid[i][0])
    far = np.stack([cv2.distanceTransform((lab != i).astype(np.uint8), cv2.DIST_L2, 5) for i in big])
    owner = np.argmin(far, 0)
    # A piece belongs to one figure whole.
    for i in range(1, count):
        if i not in big:
            y, x = np.where(lab == i)
            owner[y, x] = np.bincount(owner[y, x], minlength=n).argmax()
    out = []
    for k in range(n):
        q = im.copy()
        q[owner != k] = 0
        out.append(whole(q))
    return out


gate = whole(clear(portal))
cv2.imwrite(A + 'gates/northeast_portal_cutout.png', gate, best)
k = 460 / gate.shape[1]
cv2.imwrite(A + 'gates/northeast_portal_small.png', cv2.resize(gate, None, fx=k, fy=k, interpolation=cv2.INTER_AREA), best)
bosses = apart(clear(sheets[0]), 3) + apart(clear(sheets[1]), 2)
for i, q in enumerate(bosses):
    cv2.imwrite(f'{A}bosses/northeast_boss_{i + 1:02}_cutout.png', q, best)
    print('boss', i + 1, q.shape)
for i, m in enumerate(maps):
    cv2.imwrite(f'{A}maps/northeast_world_map_{i + 1:02}.png', m, best)
    cv2.imwrite(f'{A}maps/northeast_world_map_{i + 1:02}.jpg', cv2.resize(m, (1600, 900), interpolation=cv2.INTER_AREA), [1, 84])


def circle(im, mid, half, sector=None):
    """What is painted in an oval, seen from straight above. Where pillars stand in the way, a clear
    sector (degrees, clockwise from the right) is folded round the whole."""
    y, x = np.mgrid[0:640, 0:640].astype(np.float32) / 320 - 1
    if sector:
        a, b = np.radians(sector)
        r, t = np.hypot(x, y), np.arctan2(y, x) % (2 * np.pi)
        n = round(np.pi / (b - a))
        w = np.pi / n
        t = a + (b - a) * np.abs((t / w + 1) % 2 - 1)
        x, y = (r * np.cos(t)).astype(np.float32), (r * np.sin(t)).astype(np.float32)
    return cv2.remap(im, x * half[0] + mid[0], y * half[1] + mid[1], cv2.INTER_CUBIC)


floors = [circle(maps[0], (607, 158), (150, 68), (-45, 45)), circle(maps[1], (395, 222), (140, 62), (180, 270)), circle(maps[2], (1372, 180), (190, 78), (180, 225)),
          circle(maps[3], (1378, 103), (170, 60))]
g = cv2.cvtColor(floors[3], cv2.COLOR_BGR2GRAY).astype(np.float32)[..., None]
red = np.clip(floors[3][..., 2:3].astype(np.float32) - floors[3][..., 1:2], 0, 255)
floors.append(np.clip(g * (1.05, 1.0, .92) + red * (1.0, .95, -.2), 0, 255))
for i, f in enumerate(floors):
    cv2.imwrite(f'{A}maps/northeast_world_map_{i + 1:02}_floor.jpg', f.astype(np.uint8), [1, 82])
