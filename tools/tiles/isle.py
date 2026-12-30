#!/usr/bin/env python3
"""The stone of the Isle Of Ruins, from that of the burning rock: cold slate where that is red, the same lava in its cracks, and
windows that stand open to the dark instead of to fire. Run after `wild.py`."""
import cv2, numpy as np, os
T = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../assets/tiles')
a = cv2.imread(f'{T}/cinder.jpg').astype(np.float32); g = cv2.imread(f'{T}/cinder.glow.jpg').astype(np.float32)
H, W = a.shape[:2]; big = cv2.resize(g, (W, H), interpolation=cv2.INTER_CUBIC)
hot = np.clip((a[..., 2] - a[..., 0] - 52) / 50, 0, 1); hot = cv2.GaussianBlur(hot, (0, 0), 1.0)[..., None]
grey = a.mean(-1, keepdims=True); slate = grey * np.array([1.04, .98, .80]) * .92
out = slate * (1 - hot) + a * hot
# Four windows: a hazy night beyond their bars, paler towards the foot, and no light from them.
rng = np.random.RandomState(16); mist = cv2.GaussianBlur(rng.randn(H, W).astype(np.float32), (0, 0), 14); mist /= mist.std()
Y = np.mgrid[:H, :W][0]; night = np.clip(26 + 34 * (Y / 205.) ** 1.6 + 7 * mist, 8, 90)[..., None] * np.array([1.12, 1.02, .78])
for x0, x1 in ((18, 118), (268, 372), (398, 500), (782, 884)):
    m = np.zeros((H, W), np.float32); m[18:210, x0:x1] = 1; m = cv2.GaussianBlur(m, (0, 0), 2)[..., None]
    fire = np.clip((a[..., 2:3] - 62) / 60, 0, 1) * np.clip((a[..., 2:3] - a[..., :1] - 25) / 30, 0, 1)
    out = out * (1 - m * fire) + night * m * fire
    big *= 1 - m
cv2.imwrite(f'{T}/isle.jpg', np.clip(out, 0, 255).astype(np.uint8), [1, 88])
cv2.imwrite(f'{T}/isle.glow.jpg', cv2.resize(np.clip(big, 0, 255), (g.shape[1], g.shape[0]), interpolation=cv2.INTER_AREA).astype(np.uint8), [1, 85])
open(f'{T}/isle.map.jpg', 'wb').write(open(f'{T}/cinder.map.jpg', 'rb').read())
