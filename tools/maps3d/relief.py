# Makes a solid thing out of a cut-out painting: as thick as it is wide, the paint on both sides.
#   python3 relief.py OUT_FOLDER        (reads assets/maps, writes NAME.jpg and NAME.rel)
# A .rel is: corners and triangles as u32, then x y z, normal and place on the picture for each corner
# as f32, then three u16 to a triangle. It stands on y = 0, one high.
import cv2, numpy as np, sys, os
from scipy.spatial import Delaunay
src = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../assets/maps/')
out = sys.argv[1]
THRONE = [(95,345),(105,300),(125,265),(145,225),(150,170),(135,145),(113,110),(125,45),(130,92),(145,112),(168,108),(175,98),(160,72),(158,48),(176,72),(188,15),(193,75),(205,88),(217,60),(222,10),(229,70),(240,88),(250,80),(262,75),(263,20),(276,70),(288,48),(286,92),(280,105),(300,112),(313,105),(321,60),(334,100),(330,130),(315,152),(302,165),(302,220),(322,270),(332,310),(300,345)]
# name, what to keep of it, how thick it may get (of its height), and where it is cut off below
for name, keep, fat, foot in (('cathedral_statue', None, .16, .97), ('forge_statue', None, .22, .95), ('temple_statue', None, .26, .97), ('ruins_statue', None, .16, 1), ('crater_statue', None, .22, 1), ('throne_statue', THRONE, .13, 1), ('throne_portal', None, .10, .97)):
    im = cv2.imread(src + name + '.png', -1); H, W = im.shape[:2]
    m = (im[..., 3] > 150).astype(np.uint8)
    if keep: k = np.zeros_like(m); cv2.fillPoly(k, [np.array(keep)], 1); m &= k
    m[int(H * foot):] = 0
    n, lb, st, _ = cv2.connectedComponentsWithStats(m); m = (lb == 1 + st[1:, 4].argmax()).astype(np.uint8)
    n, lb, st, _ = cv2.connectedComponentsWithStats(1 - m)
    for i in range(1, n):
        if st[i, 4] < 400: m[lb == i] = 1
    x0, y0, w, h = cv2.boundingRect(m); m = cv2.copyMakeBorder(m[y0:y0+h, x0:x0+w], 3, 3, 3, 3, cv2.BORDER_CONSTANT)
    c = cv2.copyMakeBorder(im[y0:y0+h, x0:x0+w, :3], 3, 3, 3, 3, cv2.BORDER_REPLICATE).astype(np.float32); h, w = m.shape
    m = (cv2.GaussianBlur(m.astype(np.float32), (0, 0), 1.2) > .5).astype(np.uint8)
    # Paint carried out past the edge, so that no page shows.
    e = cv2.erode(m, np.ones((3, 3)), iterations=2); col = c * e[..., None]; have = e.astype(np.float32)
    for s in (2, 5, 12, 30, 80):
        g = cv2.GaussianBlur(c * e[..., None], (0, 0), s); q = cv2.GaussianBlur(e.astype(np.float32), (0, 0), s); fill = (have == 0) & (q > .004)
        col[fill] = g[fill] / q[fill][:, None]; have[fill] = 1
    dt = cv2.distanceTransform(m, cv2.DIST_L2, 5); cap = fat * h; k = np.clip(dt / cap, 0, 1)
    L = cv2.GaussianBlur(cv2.cvtColor(np.clip(col, 0, 255).astype(np.uint8), cv2.COLOR_BGR2GRAY).astype(np.float32), (0, 0), 3)
    detail = np.clip((L - cv2.GaussianBlur(L, (0, 0), 22)) / 60, -1, 1) * h * .035 * np.clip(dt / 12, 0, 1)
    D = cv2.GaussianBlur((cap * np.sqrt(1 - (1 - k) ** 2) + detail).astype(np.float32), (0, 0), 2.0) * np.clip(dt / 3, 0, 1)
    pts = []; cs, _ = cv2.findContours(m, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_NONE)
    for q in cs:
        if len(q) < 16: continue
        a = cv2.approxPolyDP(q, 1.1, True)[:, 0].astype(float)
        for i in range(len(a)):
            d = a[(i + 1) % len(a)] - a[i]; r = max(1, int(np.hypot(*d) // 9)); pts += [a[i] + d * t / r for t in range(r)]
    rim = len(pts); step = 7
    pts += [(x + (step / 2 if (y // step) % 2 else 0), y) for y in range(0, h, step) for x in range(0, w - step, step) if dt[y, min(w - 1, int(x + (step / 2 if (y // step) % 2 else 0)))] > 4]
    P = np.array(pts, float); T = Delaunay(P).simplices; mid = P[T].mean(1); T = T[m[mid[:, 1].astype(int), mid[:, 0].astype(int)] > 0]
    s = lambda a, p: cv2.remap(a, p[:, 0].astype(np.float32)[None], p[:, 1].astype(np.float32)[None], cv2.INTER_LINEAR)[0]
    z = s(D, P); z[:rim] = 0; gx = s(cv2.Sobel(D, cv2.CV_32F, 1, 0, scale=.125), P); gy = s(cv2.Sobel(D, cv2.CV_32F, 0, 1, scale=.125), P)
    a = P[T]; e1, e2 = a[:, 1] - a[:, 0], a[:, 2] - a[:, 0]; flip = e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0] > 0; T[flip] = T[flip][:, ::-1]
    n = len(P); V = np.c_[(P[:, 0] - w / 2) / h, (h - 4 - P[:, 1]) / h, z / h]; N = np.c_[-gx, gy, np.ones(n)]; N[:rim, 2] *= .4
    N /= np.linalg.norm(N, axis=1, keepdims=True); U = np.c_[(P[:, 0] + .5) / w, (P[:, 1] + .5) / h]
    V = np.concatenate([V, V * [1, 1, -.8]]); N = np.concatenate([N, N * [1, 1, -1]]); U = np.concatenate([U, U]); T = np.concatenate([T, T[:, ::-1] + n]); assert len(V) < 65536
    f = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]]); print(name, 'corners', len(V), 'triangles', len(T), 'facing right', round(float(((f * N[T].mean(1)).sum(1) > 0).mean()), 3))
    with open(f'{out}/{name}.rel', 'wb') as o:
        o.write(np.array([len(V), len(T)], '<u4').tobytes()); o.write(np.c_[V, N, U].astype('<f4').tobytes()); o.write(T.astype('<u2').tobytes())
    lift = np.clip(col / 255, 0, 1) ** .82 * 255
    cv2.imwrite(f'{out}/{name}.jpg', lift.astype(np.uint8), [1, 86])
