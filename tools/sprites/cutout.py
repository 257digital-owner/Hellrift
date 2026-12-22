"""Cuts the hand-supplied character paintings out of their backgrounds.
Usage: python3 -I cutout.py <folder of *_sprite.png> <output folder>
Two of the paintings arrived on pink: one with the pink already half see-through, one solid."""
import sys
import cv2
import numpy as np

NAMES = {"barbarian": "barbarian", "necromancer": "necromancer", "skeleton_warrior": "skeleton",
         "fallen_imp": "imp", "zombie_brute": "brute", "treasure_goblin": "thief"}


def spread(colour, known, rounds=(3, 9, 27, 81)):
    """Carries the known colours outward into the rest, nearest scales first."""
    out = np.where(known[..., None], colour, 0).astype(np.float32)
    have = known.copy()
    for k in rounds:
        w = cv2.blur(have.astype(np.float32), (k, k))
        c = cv2.blur(out * have[..., None], (k, k))
        new = ~have & (w > 1e-4)
        out[new] = c[new] / w[new][:, None]
        have |= new
    return out, have


def pinkness(rgb):
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    return np.minimum(r, b) - g


def despill(rgb, slack=4.0):
    over = np.maximum(pinkness(rgb) - slack, 0.0)
    rgb[..., 0] -= over
    rgb[..., 2] -= over
    return rgb


def faded(rgb, alpha):
    """The pink is already mostly see-through; the figure is the solid part."""
    a = np.clip((alpha - 150.0) / 95.0, 0.0, 1.0)
    inside = a > 0.97
    core = cv2.erode(inside.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0
    bled, have = spread(rgb, core)
    edge = (a > 0.0) & ~core
    rgb[edge & have] = bled[edge & have]
    return despill(rgb), a


def keyed(rgb):
    """Solid pink behind, with thin flames in front of it: estimate what each pixel would be
    without the pink, then how much of the pink shows through."""
    edge = np.concatenate([rgb[:8].reshape(-1, 3), rgb[-8:].reshape(-1, 3), rgb[:, :8].reshape(-1, 3)])
    back = np.median(edge, 0)
    strong = max(pinkness(back[None, None])[0, 0], 1.0)
    far = np.linalg.norm(rgb - back, axis=2)
    sure = (pinkness(rgb) < 2.0) & (far > 80.0)
    none = far < 26.0
    front, _ = spread(rgb, sure, (3, 7, 15, 41, 121))
    d = front - back
    a = np.clip(((rgb - back) * d).sum(2) / np.maximum((d * d).sum(2), 1.0), 0.0, 1.0)
    a = np.where(sure, 1.0, np.where(none, 0.0, a))
    # What is not pink at all is never see-through.
    a = np.maximum(a, np.clip(1.0 - pinkness(rgb) / (strong * 0.35), 0.0, 1.0) * (~none))
    pure = (rgb - (1.0 - a[..., None]) * back) / np.maximum(a, 0.08)[..., None]
    mix = np.clip((a - 0.25) / 0.5, 0.0, 1.0)[..., None]
    out = np.where(sure[..., None], rgb, np.clip(pure * mix + front * (1.0 - mix), 0, 255))
    a[a < 0.06] = 0.0
    return despill(out), a


def tidy(a, smallest):
    """Drops crumbs that are not attached to anything."""
    n, labels, stats, _ = cv2.connectedComponentsWithStats((a > 0.2).astype(np.uint8), 8)
    keep = np.zeros(n, bool)
    keep[1:] = stats[1:, cv2.CC_STAT_AREA] >= smallest
    near = cv2.dilate(keep[labels].astype(np.uint8), np.ones((7, 7), np.uint8)) > 0
    return np.where(near, a, 0.0)


def main(src, out):
    for theirs, ours in NAMES.items():
        im = cv2.imread(f"{src}/{theirs}_sprite.png", cv2.IMREAD_UNCHANGED)
        rgb = im[..., 2::-1].astype(np.float32)
        alpha = im[..., 3].astype(np.float32)
        if ours == "barbarian":
            rgb, a = faded(rgb, alpha)
            a = tidy(a, 900)
        elif ours == "necromancer":
            rgb, a = keyed(rgb)
            a = tidy(a, 120)
        else:
            a = np.where(alpha < 10, 0.0, alpha / 255.0)
            a = tidy(a, 200)
        ys, xs = np.nonzero((a > 0.05).any(1))[0], np.nonzero((a > 0.05).any(0))[0]
        box = (slice(ys[0], ys[-1] + 1), slice(xs[0], xs[-1] + 1))
        cut = np.dstack([np.clip(rgb[box], 0, 255), np.clip(a[box], 0, 1) * 255]).astype(np.uint8)
        cv2.imwrite(f"{out}/{ours}.png", cut[..., [2, 1, 0, 3]])
        print(ours, cut.shape[1], "x", cut.shape[0])


if __name__ == "__main__":
    main(*sys.argv[1:3])
