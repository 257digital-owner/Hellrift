# The great floor paintings, larger and with the grain of the stone in them for a camera at eye height.
#   python3 circles.py OUT_FOLDER       (after ground.py)
import cv2, numpy as np, sys, os
here = os.path.dirname(os.path.abspath(__file__)); out = sys.argv[1]; N = 1024
for n, wide in (('cathedral', 14.0), ('forge', 13.6), ('temple', 13.0), ('ruins', 13.6), ('crater', 17.2), ('throne', 15.4)):
    im = cv2.imread(f'{here}/../../assets/maps/{n}_floor.jpg').astype(np.float32)
    a = cv2.resize(im, (N, N), interpolation=cv2.INTER_CUBIC)
    for s, k in ((6, .5), (2.5, .4)): a += (a - cv2.GaussianBlur(a, (0, 0), s)) * k
    g = cv2.cvtColor(cv2.imread(f'{out}/{n}.jpg'), cv2.COLOR_BGR2GRAY).astype(np.float32)
    t = int(4.2 / wide * N); g = np.tile(cv2.resize(g, (t, t), interpolation=cv2.INTER_AREA), (N // t + 1, N // t + 1))[:N, :N]
    grain = np.clip(g / (cv2.GaussianBlur(g, (0, 0), 16) + 6), .45, 1.45) ** .6
    r = np.random.default_rng(5).random((N, N)).astype(np.float32); r = cv2.GaussianBlur(r, (0, 0), .9); r = (r - r.mean()) / r.std()
    a = np.clip(a, 0, 255) * grain[..., None] * (1 + .07 * r[..., None])
    cv2.imwrite(f'{out}/{n}_circle.jpg', np.clip(a, 0, 255).astype(np.uint8), [1, 80])
