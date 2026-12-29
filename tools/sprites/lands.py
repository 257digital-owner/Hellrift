"""Bobby Joe's gate, lobby and five maps of the Companion's Gate, made ready for the game.
Usage: python3 lands.py GATE LOBBY MAP1 MAP2 MAP3 MAP4 MAP5   (the pictures as he sent them, run in the repo)
The PNGs are his pictures whole, under the names he gave them. The game carries the smaller JPGs and
the pieces cut from them, for a phone could not wait for the PNGs."""
import sys
import cv2
import numpy as np

gate, lobby, *maps = [cv2.imread(p) for p in sys.argv[1:8]]
A = 'assets/'
import os
os.makedirs(A + 'gates', exist_ok=True)
best = [cv2.IMWRITE_PNG_COMPRESSION, 9]
cv2.imwrite(A + 'gates/companions_gate.png', gate, best)
for name, im in [('companions_lobby', lobby)] + [(f'companions_world_map_{i + 1:02}', m) for i, m in enumerate(maps)]:
    cv2.imwrite(f'{A}maps/{name}.png', im, best)
    cv2.imwrite(f'{A}maps/{name}.jpg', cv2.resize(im, (1600, 900), interpolation=cv2.INTER_AREA), [1, 84])


def cut(im, shape, soft, wide, out):
    """A piece of a picture inside an outline, with soft edges."""
    m = np.zeros(im.shape[:2], np.uint8)
    cv2.fillPoly(m, [np.array(shape)], 255)
    a = cv2.GaussianBlur(cv2.erode(m, np.ones((soft, soft), np.uint8)), (0, 0), soft / 2.2)
    x0, y0 = np.min(shape, 0)
    x1, y1 = np.max(shape, 0)
    k = wide / (x1 - x0)
    q = np.dstack([im, a])[y0:y1, x0:x1]
    cv2.imwrite(out, cv2.resize(q, None, fx=k, fy=k, interpolation=cv2.INTER_AREA if k < 1 else cv2.INTER_CUBIC), best)


cut(gate, [(380, 0), (1390, 0), (1400, 330), (1310, 430), (1330, 700), (1310, 1000), (1270, 1200), (1130, 1300), (640, 1300), (430, 1220), (330, 1000),
           (300, 640), (325, 420), (318, 180)], 27, 460, A + 'gates/companions_gate_cut.png')
cut(lobby, [(1000, 268), (1012, 300), (1022, 335), (1030, 368), (1050, 380), (1048, 418), (1066, 436), (1068, 466), (1042, 486), (1006, 492), (970, 486),
            (944, 466), (940, 438), (960, 418), (958, 380), (975, 368), (978, 335), (990, 300)], 3, 340, A + 'maps/companions_lobby_statue.png')


def disc(im, mid, half, side=640):
    """What lies on the ground inside an oval, seen from straight above."""
    y, x = np.mgrid[0:side, 0:side].astype(np.float32) / side * 2 - 1
    return cv2.remap(im, x * half[0] + mid[0], y * half[1] + mid[1], cv2.INTER_CUBIC)


# The plaza without its fountain: its clear near quarter, four times.
q = disc(lobby, (1003, 467), (236, 138))
n = q.shape[0] // 2
q = q[n:, :n]
low = np.hstack([q, q[:, ::-1]])
cv2.imwrite(A + 'maps/companions_lobby_floor.jpg', np.vstack([low[::-1], low]), [1, 82])
stone, altar = disc(maps[1], (1390, 703), (122, 78)), disc(maps[4], (1048, 498), (138, 60))
grey = cv2.cvtColor(stone, cv2.COLOR_BGR2GRAY).astype(np.float32)
for i, tone in enumerate([(.62, .95, .92), None, (.98, 1.12, 1.18), (.98, 1.0, .72), None]):
    im = [stone, stone, stone, stone, altar][i] if tone is None else np.clip(grey[..., None] * tone * 1.15, 0, 255)
    cv2.imwrite(f'{A}maps/companions_world_map_{i + 1:02}_floor.jpg', im, [1, 82])
