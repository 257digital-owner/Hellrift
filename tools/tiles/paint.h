// Shared brushes for the tile painter: noise, 2D shapes and the per-pixel surface record.
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define W 1024          // atlas size in pixels
#define SS 2            // painted at twice the size, then averaged down
#define N (W * SS)
#define PI 3.14159265f

typedef struct { float r, g, b; } C;
// One painted point: height (px), colour, shine 0..1, glow 0..1.
typedef struct { float h; C c; float gl, e; } Px;

static inline float cl(float x, float a, float b) { return x < a ? a : x > b ? b : x; }
static inline float sat(float x) { return cl(x, 0, 1); }
static inline float ss(float a, float b, float x) { float t = sat((x - a) / (b - a)); return t * t * (3 - 2 * t); }
static inline float mixf(float a, float b, float t) { return a + (b - a) * t; }
static inline C hex(unsigned v) { return (C){(v >> 16 & 255) / 255.f, (v >> 8 & 255) / 255.f, (v & 255) / 255.f}; }
static inline C mixc(C a, C b, float t) { return (C){mixf(a.r, b.r, t), mixf(a.g, b.g, t), mixf(a.b, b.b, t)}; }
static inline C mulc(C a, float k) { return (C){a.r * k, a.g * k, a.b * k}; }
static inline C addc(C a, C b, float k) { return (C){a.r + b.r * k, a.g + b.g * k, a.b + b.b * k}; }

static inline float hsh(int x, int y, int s) {
    unsigned n = (unsigned)x * 374761393u + (unsigned)y * 668265263u + (unsigned)s * 2147483647u * 3u + (unsigned)s * 974634777u;
    n = (n ^ (n >> 13)) * 1274126177u; n ^= n >> 16; n *= 2246822519u; n ^= n >> 13;
    return (n & 0xffffff) / 16777216.f;
}
// Smooth noise in 0..1. `px` is the repeat length in lattice cells along x (0 = never repeats).
static float vn(float x, float y, int s, int px) {
    int ix = (int)floorf(x), iy = (int)floorf(y); float fx = x - ix, fy = y - iy;
    fx = fx * fx * fx * (fx * (fx * 6 - 15) + 10); fy = fy * fy * fy * (fy * (fy * 6 - 15) + 10);
    int x0 = ix, x1 = ix + 1; if (px) { x0 = ((x0 % px) + px) % px; x1 = ((x1 % px) + px) % px; }
    float a = hsh(x0, iy, s), b = hsh(x1, iy, s), c = hsh(x0, iy + 1, s), d = hsh(x1, iy + 1, s);
    return mixf(mixf(a, b, fx), mixf(c, d, fx), fy);
}
// Layered noise in about -1..1.
static float fb(float x, float y, int s, int oct, int px) {
    float a = 0.5f, t = 0, w = 0;
    for (int i = 0; i < oct; i++) { t += a * (vn(x, y, s + i * 17, px) * 2 - 1); w += a; a *= 0.5f; x *= 2; y *= 2; px *= 2; }
    return t / w * 1.6f;
}
static float ridge(float x, float y, int s, int oct, int px) {
    float a = 0.5f, t = 0, w = 0;
    for (int i = 0; i < oct; i++) { float n = 1 - fabsf(vn(x, y, s + i * 31, px) * 2 - 1); t += a * n * n; w += a; a *= 0.5f; x *= 2; y *= 2; px *= 2; }
    return t / w;
}
// Cells: distance to the nearest point and to the nearest cell wall, plus the cell's own random number.
typedef struct { float d, edge, id; float cx, cy; } Cell;
static Cell cells(float x, float y, int s, int px, float jit) {
    int ix = (int)floorf(x), iy = (int)floorf(y); float best = 1e9; Cell o = {0}; int bx = 0, by = 0; float rx = 0, ry = 0;
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        int gx = ix + i, gy = iy + j, wx = px ? ((gx % px) + px) % px : gx;
        float qx = gx + 0.5f + (hsh(wx, gy, s) - 0.5f) * jit - x, qy = gy + 0.5f + (hsh(wx, gy, s + 7) - 0.5f) * jit - y, d = qx * qx + qy * qy;
        if (d < best) { best = d; bx = gx; by = gy; rx = qx; ry = qy; o.id = hsh(wx, gy, s + 13); }
    }
    o.d = sqrtf(best); o.edge = 1e9; o.cx = x + rx; o.cy = y + ry;
    for (int j = -2; j <= 2; j++) for (int i = -2; i <= 2; i++) {
        int gx = bx + i, gy = by + j, wx = px ? ((gx % px) + px) % px : gx; if (!i && !j) continue;
        float qx = gx + 0.5f + (hsh(wx, gy, s) - 0.5f) * jit - x, qy = gy + 0.5f + (hsh(wx, gy, s + 7) - 0.5f) * jit - y;
        float dx = qx - rx, dy = qy - ry, l = sqrtf(dx * dx + dy * dy); if (l < 1e-4) continue;
        float e = ((rx + qx) * 0.5f * dx + (ry + qy) * 0.5f * dy) / l; if (e < o.edge) o.edge = e;
    }
    return o;
}

// Nearest-point distance only, for pits, leaves and specks. `id` is that point's random number.
static float dots(float x, float y, int s, int px, float *id) {
    int ix = (int)floorf(x), iy = (int)floorf(y); float best = 1e9;
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        int gx = ix + i, gy = iy + j, wx = px ? ((gx % px) + px) % px : gx; float a = hsh(wx, gy, s), b = hsh(wx, gy, s + 7), dx = gx + a - x, dy = gy + b - y, d = dx * dx + dy * dy;
        if (d < best) { best = d; *id = hsh(wx, gy, s + 13); }
    }
    return sqrtf(best);
}
// A bed of small overlapping leaves: 0 in the gaps, 1 on top of a leaf.
static float leaf(float x, float y, int s, int px, float *id) { float d = dots(x, y, s, px, id), e, d2 = dots(x * 2 + 5, y * 2, s + 3, px * 2, &e); return sat(1.05f - d * 1.35f) * 0.75f + 0.25f * sat(1.05f - d2 * 1.3f); }

// --- 2D shapes: negative inside ---
static inline float box(float x, float y, float w, float h) { float dx = fabsf(x) - w, dy = fabsf(y) - h; return sqrtf(fmaxf(dx, 0) * fmaxf(dx, 0) + fmaxf(dy, 0) * fmaxf(dy, 0)) + fminf(fmaxf(dx, dy), 0); }
static inline float rbox(float x, float y, float w, float h, float r) { return box(x, y, w - r, h - r) - r; }
static inline float circ(float x, float y, float r) { return sqrtf(x * x + y * y) - r; }
static inline float seg(float x, float y, float ax, float ay, float bx, float by) {
    float px = x - ax, py = y - ay, dx = bx - ax, dy = by - ay, t = sat((px * dx + py * dy) / (dx * dx + dy * dy + 1e-9f));
    return sqrtf((px - dx * t) * (px - dx * t) + (py - dy * t) * (py - dy * t));
}
static inline float elli(float x, float y, float a, float b) { float k = sqrtf(x * x / (a * a) + y * y / (b * b)); return (k - 1) * fminf(a, b); }
// Pointed arch standing on y = base, half-width w, springing at y = spring (y grows downwards).
static inline float arch(float x, float y, float w, float spring, float base) {
    float r = w * 1.7f, cx = r - w, up = sqrtf((fabsf(x) + cx) * (fabsf(x) + cx) + (y - spring) * (y - spring)) - r;
    float d = y < spring ? up : fabsf(x) - w; return fmaxf(d, y - base);
}
static inline float star(float x, float y, float r, int n, float in) {
    float a = atan2f(x, -y), k = PI / n, m = fmodf(a + 20 * PI, 2 * k) - k, l = sqrtf(x * x + y * y), px = l * cosf(m), py = l * fabsf(sinf(m));
    float ax = r * cosf(k), ay = r * sinf(k), bx = r * in, by = 0, dx = ax - bx, dy = ay - by, t = sat(((px - bx) * dx + (py - by) * dy) / (dx * dx + dy * dy));
    float qx = px - bx - dx * t, qy = py - by - dy * t, s = (px - bx) * dy - (py - by) * dx; return sqrtf(qx * qx + qy * qy) * (s > 0 ? 1 : -1);
}
// A skull seen from the front, about 1 unit wide at r = 1.
static float skull(float x, float y, float r, float *eye) {
    x /= r; y /= r; float d = elli(x, y + 0.12f, 0.62f, 0.66f), j = rbox(x, y - 0.55f, 0.34f, 0.26f, 0.12f), ck = elli(x, y - 0.22f, 0.52f, 0.34f);
    d = fminf(d, fminf(j, ck));
    float e = fminf(elli(fabsf(x) - 0.26f, y - 0.06f, 0.19f, 0.2f), elli(x, y - 0.38f, 0.075f, 0.12f));
    float teeth = y > 0.56f && y < 0.84f ? fabsf(fmodf(fabsf(x) + 0.055f, 0.11f) - 0.055f) - 0.012f : 1; *eye = fminf(e, teeth) * r; return d * r;
}
// An invented letter: a few strokes between six points, picked by `s`.
static float glyph(float x, float y, float r, int s) {
    static const float P[6][2] = {{-.45f, -.8f}, {.45f, -.8f}, {-.45f, 0}, {.45f, 0}, {-.45f, .8f}, {.45f, .8f}};
    x /= r; y /= r; float d = 9; int k = (int)(hsh(s, 3, 91) * 6), n = 3 + (int)(hsh(s, 5, 92) * 2.2f);
    for (int i = 0; i < n; i++) { int m = (k + 1 + (int)(hsh(s, i, 93) * 5)) % 6; d = fminf(d, seg(x, y, P[k][0], P[k][1], P[m][0], P[m][1])); k = m; }
    if (hsh(s, 9, 94) > 0.5f) d = fminf(d, fabsf(circ(x, y, 0.3f)));
    return d * r;
}
// A wandering crack through (0..w, 0..h): distance to it, thinner towards its end.
static float crack(float x, float y, float w, float h, int s) {
    float a = hsh(s, 1, 41) * 2 * PI, px = w * (0.5f + 0.52f * cosf(a)), py = h * (0.5f + 0.52f * sinf(a)), dir = a + PI + (hsh(s, 2, 41) - 0.5f) * 0.9f, d = 1e9, len = w * 0.16f;
    for (int i = 0; i < 8; i++) {
        dir += (hsh(s, i, 42) - 0.5f) * 1.5f; float qx = px + cosf(dir) * len, qy = py + sinf(dir) * len, k = seg(x, y, px, py, qx, qy) + i * 0.16f; d = fminf(d, k);
        if (hsh(s, i, 43) > 0.55f) { float b = dir + (hsh(s, i, 44) > 0.5f ? 0.9f : -0.9f), rx = qx, ry = qy; for (int j = 0; j < 2; j++) { b += (hsh(s, i * 3 + j, 45) - 0.5f) * 1.2f; float tx = rx + cosf(b) * len * 0.7f, ty = ry + sinf(b) * len * 0.7f; d = fminf(d, seg(x, y, rx, ry, tx, ty) + 0.6f + i * 0.16f + j * 0.3f); rx = tx; ry = ty; } }
        px = qx; py = qy;
    }
    return d;
}
