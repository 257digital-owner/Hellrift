"""Packs the renderer's raw frames into one trimmed sheet per character.
Usage: python3 pack.py <raw folder> <assets folder>
The raw folder holds color/, mask/ and joints/. Each character becomes three files:
NAME.jpg    the colours, carried on past every outline so that JPEG leaves no fringe
NAME.a.png  one byte a pixel: cover (0 to 4 quarters) in the low three bits, part of the look above
NAME.idx    a header, where each frame lies, and for heroes the joints of each frame
A hero without headgear (NAME_b) is only stored where it differs from the hero with it: NAME_b.idx
then says for each frame where the patch lies and where on the frame it belongs."""
import glob, io, os, struct, sys
import numpy as np
from PIL import Image
from scipy import ndimage

src, out = sys.argv[1:3]
os.makedirs(out, exist_ok=True)
SHAPE = {"imp": (1, 8, 5, 1, 5), "ghoul": (1, 8, 5, 1, 5), "skeleton": (1, 8, 5, 1, 5), "brute": (1, 8, 5, 1, 5), "guardian": (1, 6, 5, 1, 5), "headgear": (32, 0, 0, 0, 0), "companions": (20, 0, 0, 0, 0)}
for n, steps in dict(barbarian=3, wizard=1, monk=3, necromancer=1, hunter=1, crusader=3).items():
    for form in ("", "2", "_b", "2_b"):
        SHAPE[n + form] = (4, 8, 5, steps, 4)
PAD = 2
SMALL = ("headgear", "companions")


def load(path):
    with open(path, "rb") as f:
        head = struct.unpack("<8i", f.read(32))
        W, H, dirs, nf = head[0], head[1], head[4], head[5]
        return head, np.frombuffer(f.read(), np.uint8).reshape(dirs * nf, H, W, 4)


def box(there):
    ys, xs = np.nonzero(there.any(1))[0], np.nonzero(there.any(0))[0]
    return (int(xs[0]), int(ys[0]), int(xs[-1]) + 1, int(ys[-1]) + 1) if len(xs) else (0, 0, 1, 1)


def shelves(boxes, width):
    """Places boxes in rows, tallest first. Returns each one's corner and the height used."""
    x = y = PAD; row = 0; place = {}
    for i in sorted(range(len(boxes)), key=lambda i: boxes[i][1] - boxes[i][3]):
        w, h = boxes[i][2] - boxes[i][0], boxes[i][3] - boxes[i][1]
        if x + w + PAD > width:
            x, y, row = PAD, y + row + PAD, 0
        place[i] = (x, y); x += w + PAD; row = max(row, h)
    return place, y + row + PAD


def write(name, frames, parts, boxes, width, index, tail=b""):
    """Lays the boxes out, writes the two pictures, and the index with one record per frame."""
    place, height = shelves(boxes, width)
    size = (height, width)
    rgb, cover, marks = np.zeros(size + (3,), np.uint8), np.zeros(size, np.uint8), np.zeros(size, np.uint8)
    for i, (l, t, r, b) in enumerate(boxes):
        px, py = place[i]
        at = (slice(py, py + b - t), slice(px, px + r - l))
        rgb[at], cover[at], marks[at] = frames[i][t:b, l:r, :3], (frames[i][t:b, l:r, 3].astype(int) * 4 + 127) // 255, parts[i][t:b, l:r]
    head = index(place)
    fine = name in SMALL
    Image.fromarray(bleed(rgb, cover)).save(f"{out}/{name}.jpg", quality=88 if fine else 77, subsampling=0 if fine else 2, optimize=True)
    Image.fromarray(np.where(cover > 0, marks * 8 + cover, 0).astype(np.uint8)).save(f"{out}/{name}.a.png", optimize=True)
    open(f"{out}/{name}.idx", "wb").write(head + tail)
    a, b = (os.path.getsize(f"{out}/{name}{e}") // 1024 for e in (".jpg", ".a.png"))
    print(name, size[::-1], a, "+", b, "KB", "parts", {int(k): int(v) for k, v in zip(*np.unique(marks[cover > 0], return_counts=True)) if v > 400}, flush=True)
    return a + b


def bleed(rgb, cover):
    """Carries colour from the figure out into the empty parts, ever smoother."""
    solid = cover > 0
    near = ndimage.distance_transform_edt(~solid, return_distances=False, return_indices=True)
    full = rgb[near[0], near[1]]
    soft = np.stack([ndimage.uniform_filter(full[..., c].astype(np.float32), 9) for c in range(3)], -1)
    return np.where(solid[..., None], rgb, soft.astype(np.uint8))


only = sys.argv[3].split() if len(sys.argv) > 3 else None
total = 0
for path in sorted(glob.glob(f"{src}/color/*.raw")):
    name = os.path.basename(path)[:-4]
    if name.endswith("_b") or only and name not in only:
        continue
    (W, H, ax, ay, dirs, nf, ppu, _), frames = load(path)
    marks = lambda n: load(f"{src}/mask/{n}.raw")[1][..., 0] if os.path.exists(f"{src}/mask/{n}.raw") else np.zeros(frames.shape[:3], np.uint8)
    boxes = [box(fr[..., 3] > 8) for fr in frames]
    for l, t, r, b in boxes:
        assert l > 0 and t > 0 and r < W and b < H, f"{name} is cut off by its frame"
    bare = f"{src}/color/{name}_b.raw"
    if os.path.exists(bare):
        # Frames are cut large enough for both, so the patches always fit.
        other = load(bare)[1]
        for i, fr in enumerate(other):
            l, t, r, b = box(fr[..., 3] > 8)
            p, q, u, v = boxes[i]
            boxes[i] = (min(l, p), min(t, q), max(r, u), max(b, v))
        patches = [box((np.abs(a.astype(int) - b.astype(int)) > 10).any(2)) for a, b in zip(frames, other)]
        where = lambda place: b"".join(struct.pack("<6H", *place[i], r - l, b - t, l - boxes[i][0], t - boxes[i][1]) for i, (l, t, r, b) in enumerate(patches))
        total += write(name + "_b", other, marks(name + "_b"), patches, 1024, where)
    idle, walk, atk, steps, death = SHAPE[name]
    assert idle + walk + atk * steps + death == nf
    head = struct.pack("<8H", dirs, idle, walk, atk, steps, death, ppu, len(frames))
    where = lambda place: head + b"".join(struct.pack("<4H2h", *place[i], r - l, b - t, l - ax, t - ay) for i, (l, t, r, b) in enumerate(boxes))
    joints = f"{src}/joints/{name}.joints"
    total += write(name, frames, marks(name), boxes, 1024 if name in SMALL else 2048, where, open(joints, "rb").read() if os.path.exists(joints) else b"")
print("total", total, "KB")
