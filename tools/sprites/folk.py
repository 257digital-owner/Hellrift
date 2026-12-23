"""Packs the townsfolk paintings into one picture, and readies the loading screen.
Usage: python3 -I folk.py <folder of cut-outs> <loading painting> <repo root>
The cut-outs are maren, tovin, ysolde, bram, fizz, silas, corwin and mort, each a PNG with cover."""
import struct
import sys
import cv2
import numpy as np

# In the order of `Who::FOLK` in src/story.rs, with each figure's height against a hero's.
FOLK = [("maren", 1.08), ("tovin", 1.02), ("ysolde", 1.04), ("bram", 0.99), ("fizz", 1.00), ("silas", 1.00), ("corwin", 1.00), ("mort", 0.97)]
HIGH, WIDE, PAD = 400, 1024, 3


def despill(im):
    """Takes out the magenta left from the backdrop the figures were cut from."""
    b, g, r = (im[..., i].astype(np.int16) for i in range(3))
    over = np.clip(np.minimum(r, b) - g - 12, 0, 255)
    pink = (over > 0) & (b * 10 > r * 6) & (r * 10 > b * 6)
    for i, c in ((0, b), (2, r)):
        im[..., i] = np.where(pink, np.clip(c - over, 0, 255), c).astype(np.uint8)


def main():
    folder, loading, root = sys.argv[1:4]
    figures = []
    for name, tall in FOLK:
        im = cv2.imread(f"{folder}/{name}.png", cv2.IMREAD_UNCHANGED)
        despill(im)
        ys, xs = np.nonzero(im[..., 3] > 24)
        im = im[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
        high = int(HIGH * tall)
        wide = round(im.shape[1] * high / im.shape[0])
        pm = im.astype(np.float32) / 255.0
        pm[..., :3] *= pm[..., 3:]
        pm = cv2.resize(pm, (wide, high), interpolation=cv2.INTER_AREA)
        a = np.clip(pm[..., 3], 0, 1)
        rgb = np.clip(pm[..., :3] / np.maximum(a, 1e-3)[..., None], 0, 1) ** 0.90
        figures.append(((rgb * 255 + 0.5).astype(np.uint8), (a * 255 + 0.5).astype(np.uint8)))
    x, y, row, place = PAD, PAD, 0, []
    for rgb, a in figures:
        h, w = a.shape
        if x + w + PAD > WIDE:
            x, y, row = PAD, y + row + PAD, 0
        place.append((x, y, w, h))
        x, row = x + w + PAD, max(row, h)
    sheet_h = y + row + PAD
    colour, cover = np.zeros((sheet_h, WIDE, 3), np.uint8), np.zeros((sheet_h, WIDE), np.uint8)
    for (rgb, a), (x, y, w, h) in zip(figures, place):
        # Colour carried out past the outline, so JPEG leaves no dark fringe.
        solid = (a > 40).astype(np.uint8)
        flat = cv2.inpaint(rgb, 1 - solid, 3, cv2.INPAINT_TELEA)
        colour[y:y + h, x:x + w], cover[y:y + h, x:x + w] = flat, a
    out = f"{root}/assets/sprites"
    cv2.imwrite(f"{out}/folk.jpg", colour, [cv2.IMWRITE_JPEG_QUALITY, 88])
    cv2.imwrite(f"{out}/folk.a.png", ((cover.astype(np.uint16) + 4) * 31 // 255 * 255 // 31).astype(np.uint8), [cv2.IMWRITE_PNG_COMPRESSION, 9])
    with open(f"{out}/folk.idx", "wb") as f:
        for box in place:
            f.write(struct.pack("<4H", *box))
    print("folk", WIDE, sheet_h, place)

    # The loading screen: the painted bar is emptied and the words above it taken out.
    im = cv2.imread(loading)
    words = im[1006:1056, 850:1200]
    bright = cv2.dilate((cv2.cvtColor(words, cv2.COLOR_BGR2GRAY) > 120).astype(np.uint8), np.ones((5, 5), np.uint8))
    im[1006:1056, 850:1200] = cv2.inpaint(words, bright, 6, cv2.INPAINT_TELEA)
    cv2.fillPoly(im, [np.array([(664, 1077), (676, 1068), (1388, 1068), (1400, 1077), (1388, 1087), (676, 1087)])], (8, 10, 14))
    cv2.imwrite(f"{root}/web/loading.jpg", cv2.resize(im, (1600, 900), interpolation=cv2.INTER_AREA), [cv2.IMWRITE_JPEG_QUALITY, 84])


main()
