// Draws a painting through a bent triangle mesh. Used by painted.py.
// Colours are premultiplied. Triangles of a higher level (arms, then heads) lie over lower ones.
#include <math.h>
#include <stdlib.h>
#include <string.h>

static void take(const float *src, int sw, int sh, float x, float y, float *out) {
    if (x < -1.f || y < -1.f || x > sw || y > sh) { memset(out, 0, 16); return; }
    int x0 = (int)floorf(x), y0 = (int)floorf(y);
    float fx = x - x0, fy = y - y0;
    for (int c = 0; c < 4; c++) out[c] = 0.f;
    for (int k = 0; k < 4; k++) {
        int i = x0 + (k & 1), j = y0 + (k >> 1);
        if (i < 0 || j < 0 || i >= sw || j >= sh) continue;
        float w = ((k & 1) ? fx : 1.f - fx) * ((k >> 1) ? fy : 1.f - fy);
        const float *p = src + 4 * (j * sw + i);
        for (int c = 0; c < 4; c++) out[c] += w * p[c];
    }
}

// verts holds, for each corner, where it goes (x, y) and where it came from (u, v).
void raster(const float *src, int sw, int sh, const float *verts, const int *tris, const unsigned char *level, int nt, float *dst, int W, int H) {
    unsigned char *top = calloc((size_t)W * H, 1);
    memset(dst, 0, (size_t)W * H * 16);
    for (int pass = 0; pass < 3; pass++) for (int t = 0; t < nt; t++) {
        if (level[t] != pass) continue;
        const float *a = verts + 4 * tris[3 * t], *b = verts + 4 * tris[3 * t + 1], *c = verts + 4 * tris[3 * t + 2];
        float area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if (fabsf(area) < 1e-6f) continue;
        int x0 = (int)floorf(fminf(a[0], fminf(b[0], c[0]))), x1 = (int)ceilf(fmaxf(a[0], fmaxf(b[0], c[0])));
        int y0 = (int)floorf(fminf(a[1], fminf(b[1], c[1]))), y1 = (int)ceilf(fmaxf(a[1], fmaxf(b[1], c[1])));
        if (x0 < 0) x0 = 0; if (y0 < 0) y0 = 0; if (x1 > W - 1) x1 = W - 1; if (y1 > H - 1) y1 = H - 1;
        for (int y = y0; y <= y1; y++) for (int x = x0; x <= x1; x++) {
            float px = x + .5f, py = y + .5f;
            float u = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
            float v = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
            float w = 1.f - u - v;
            if (u < -1e-4f || v < -1e-4f || w < -1e-4f) continue;
            float s[4];
            take(src, sw, sh, u * a[2] + v * b[2] + w * c[2] - .5f, u * a[3] + v * b[3] + w * c[3] - .5f, s);
            float *d = dst + 4 * (y * W + x);
            unsigned char *k = top + y * W + x;
            if (pass > *k) {
                for (int ch = 0; ch < 4; ch++) d[ch] = s[ch] + d[ch] * (1.f - s[3]);
                if (s[3] > .02f) *k = pass;
            } else if (s[3] >= d[3]) {
                memcpy(d, s, 16);
            }
        }
    }
    free(top);
}
