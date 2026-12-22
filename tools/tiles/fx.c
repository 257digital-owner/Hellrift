// Paints HELLRIFT's effect atlas: explosions and flames from a small fluid simulation, plus
// glows, smoke, lightning, slashes, rune circles, splats and scorch marks.
//   gcc -O3 -march=native -ffast-math -fopenmp fx.c -o fx -lm && ./fx <outdir>
// Writes fx.la (1024x1024, brightness + cover) and noise.rgb (256x256, repeating).
#include "paint.h"

static float L[W * W], A[W * W];
static void put(int x, int y, float l, float a) { if (x < 0 || y < 0 || x >= W || y >= W) return; L[y * W + x] = sat(l); A[y * W + x] = sat(a); }

// --- a 2D fluid: velocity, heat and smoke on an nx by ny grid ---
typedef struct { int nx, ny; float *u, *v, *t, *d, *p, *q, *a, *b, *w; } Fluid;
static Fluid fluid(int nx, int ny) { Fluid f = {nx, ny}; float **k[] = {&f.u, &f.v, &f.t, &f.d, &f.p, &f.q, &f.a, &f.b, &f.w}; for (int i = 0; i < 9; i++) *k[i] = calloc(nx * ny, 4); return f; }
static inline float at(const float *g, int nx, int ny, float x, float y) {
    x = cl(x, 0, nx - 1.001f); y = cl(y, 0, ny - 1.001f); int i = x, j = y; float a = x - i, b = y - j; const float *p = g + j * nx + i;
    return mixf(mixf(p[0], p[1], a), mixf(p[nx], p[nx + 1], a), b);
}
static void advect(Fluid *f, float *g, float *tmp, float dt, float keep) {
    int nx = f->nx, ny = f->ny;
#pragma omp parallel for
    for (int y = 0; y < ny; y++) for (int x = 0; x < nx; x++) { int k = y * nx + x; float mx = x - f->u[k] * dt * 0.5f, my = y - f->v[k] * dt * 0.5f, uu = at(f->u, nx, ny, mx, my), vv = at(f->v, nx, ny, mx, my); tmp[k] = at(g, nx, ny, x - uu * dt, y - vv * dt) * keep; }
    memcpy(g, tmp, 4 * nx * ny);
}
static void step(Fluid *f, float dt, float lift, float swirl, float keep_t, float keep_d, float grow, int walls) {
    int nx = f->nx, ny = f->ny, n = nx * ny;
#pragma omp parallel for
    for (int y = 1; y < ny - 1; y++) for (int x = 1; x < nx - 1; x++) { int k = y * nx + x; f->w[k] = (f->v[k + 1] - f->v[k - 1] - f->u[k + nx] + f->u[k - nx]) * 0.5f; }
#pragma omp parallel for
    for (int y = 2; y < ny - 2; y++) for (int x = 2; x < nx - 2; x++) { int k = y * nx + x; float gx = (fabsf(f->w[k + 1]) - fabsf(f->w[k - 1])) * 0.5f, gy = (fabsf(f->w[k + nx]) - fabsf(f->w[k - nx])) * 0.5f, l = sqrtf(gx * gx + gy * gy) + 1e-4f; f->u[k] += dt * swirl * gy / l * f->w[k]; f->v[k] += dt * (-swirl * gx / l * f->w[k] - lift * f->t[k]); }
#pragma omp parallel for
    for (int y = 1; y < ny - 1; y++) for (int x = 1; x < nx - 1; x++) { int k = y * nx + x; f->q[k] = (f->u[k + 1] - f->u[k - 1] + f->v[k + nx] - f->v[k - nx]) * 0.5f - grow * f->t[k]; }
    for (int i = 0; i < 60; i++) for (int c = 0; c < 2; c++) {
#pragma omp parallel for
        for (int y = 1; y < ny - 1; y++) for (int x = 1 + ((y + c) & 1); x < nx - 1; x += 2) { int k = y * nx + x; f->p[k] = mixf(f->p[k], (f->p[k - 1] + f->p[k + 1] + f->p[k - nx] + f->p[k + nx] - f->q[k]) * 0.25f, 1.6f); }
    }
#pragma omp parallel for
    for (int y = 1; y < ny - 1; y++) for (int x = 1; x < nx - 1; x++) { int k = y * nx + x; f->u[k] -= (f->p[k + 1] - f->p[k - 1]) * 0.5f; f->v[k] -= (f->p[k + nx] - f->p[k - nx]) * 0.5f; }
    if (walls) for (int x = 0; x < nx; x++) f->v[(ny - 1) * nx + x] = f->v[(ny - 2) * nx + x] = 0;
    advect(f, f->t, f->a, dt, keep_t); advect(f, f->d, f->a, dt, keep_d);
    memcpy(f->b, f->u, 4 * n); float *u0 = f->u, *v0 = f->v; float *nu = malloc(4 * n), *nv = malloc(4 * n);
#pragma omp parallel for
    for (int y = 0; y < ny; y++) for (int x = 0; x < nx; x++) { int k = y * nx + x; nu[k] = at(u0, nx, ny, x - u0[k] * dt, y - v0[k] * dt) * 0.998f; nv[k] = at(v0, nx, ny, x - u0[k] * dt, y - v0[k] * dt) * 0.998f; }
    memcpy(u0, nu, 4 * n); memcpy(v0, nv, 4 * n); free(nu); free(nv);
}

static void stir(Fluid *f, float k, float fr, int s) { // pushes the fluid about with swirling noise
    int nx = f->nx, ny = f->ny;
#pragma omp parallel for
    for (int y = 0; y < ny; y++) for (int x = 0; x < nx; x++) { int c = y * nx + x; float h = f->t[c]; if (h < 0.02f) continue; float X = x * fr, Y = y * fr, e = 0.35f, n0 = fb(X, Y, s, 3, 0); f->u[c] += k * h * (fb(X, Y + e, s, 3, 0) - n0) / e; f->v[c] -= k * h * (fb(X + e, Y, s, 3, 0) - n0) / e; }
}
static void explosion(int x0, int y0) {
    int n = 384; Fluid f = fluid(n, n);
    for (int y = 0; y < n; y++) for (int x = 0; x < n; x++) {
        float dx = x - n / 2.f, dy = y - n / 2.f, r = sqrtf(dx * dx + dy * dy) + 1e-3f, a = atan2f(dy, dx), lump = fb(cosf(a) * 3.2f + 5, sinf(a) * 3.2f, 3, 5, 0), rim = 25 + 13 * lump, k = ss(rim + 2, rim - 7, r); int c = y * n + x;
        f.t[c] = k * (0.8f + 0.9f * fb(x * 0.11f, y * 0.11f, 4, 4, 0)); f.d[c] = k; float out = k * (2.2f + 6.5f * powf(sat(0.5f + lump), 2)); f.u[c] = dx / r * out; f.v[c] = dy / r * out; }
    int shot = 0; float when = 0;
    for (int i = 0; shot < 16; i++) {
        float g = i < 9 ? 0.55f * (1 - i / 9.f) : 0; if (i < 26) stir(&f, 0.75f, 0.045f, 300 + i / 3); step(&f, 1.0f, 0.004f, 0.55f, i < 8 ? 0.995f : 0.942f, i < 30 ? 0.992f : 0.955f, g, 0);
        if (i < when) continue; float fade = shot < 10 ? 1 : 1 - (shot - 9) / 7.f;
        for (int y = 0; y < 128; y++) for (int x = 0; x < 128; x++) { float t = 0, d = 0, zoom = 1.62f; for (int q = 0; q < 4; q++) { float X = n / 2.f + (x - 63.75f + 0.5f * (q & 1)) * zoom, Y = n / 2.f + (y - 63.75f + 0.5f * (q >> 1)) * zoom + 4; t += at(f.t, n, n, X, Y); d += at(f.d, n, n, X, Y); } t /= 4; d /= 4; float r = circ(x - 63.5f, y - 63.5f, 63) / 10, e = sat(-r), core = shot < 4 ? 0.9f * expf(-powf((r * 10 + 63) / (20 + shot * 6), 2)) * (1 - shot / 4.f) : 0; put(x0 + shot % 8 * 128 + x, y0 + shot / 8 * 128 + y, (powf(sat(t * 1.35f), 1.15f) * fade + 0.07f * sat(d) * fade + core) * e, (sat(d * 1.35f) * fade + core) * e); }
        shot++; when += shot < 6 ? 1.7f : shot < 11 ? 3 : 5;
    }
}

// A torch flame in 16 frames that loop: noise scrolling up through a teardrop.
static void flames(int x0, int y0) {
#pragma omp parallel for
    for (int i = 0; i < 16; i++) for (int y = 0; y < 128; y++) for (int x = 0; x < 64; x++) {
        float ph = i / 16.f * 3, h = (122.5f - y) / 116, u = (x - 31.5f) / 25, l = 0;
        if (h > 0) {
            float sway = fb(h * 1.5f - ph * 1.f, 0.3f, 401, 2, 3) * 0.32f * h, wx = u + sway + (0.06f + 0.34f * h) * fb(h * 3 - ph, u * 1.3f + 7, 402, 3, 3);
            float wide = 0.98f * powf(sat(h / 0.16f), 0.5f) * powf(sat(1.02f - h), 0.92f) + 0.02f, d = 1 - fabsf(wx) / wide, n = fb(h * 3 - ph, wx * 2.2f + 3, 403, 4, 3);
            float t = d * 0.95f + 0.42f * n - 0.30f * h; l = powf(sat(t * 1.35f), 1.15f) * sat(h * 12) * sat((31.5f - fabsf(x - 31.5f)) / 5) * sat(y / 8.f);
        }
        put(x0 + i * 64 + x, y0 + y, l, sat(l * 2));
    }
}

static float sum_splat(float x, float y, int s) { // blobs around a centre, some flung outwards
    float d = circ(x + 4 * fb(x * 0.08f, y * 0.08f, s, 2, 0), y, 13 + 5 * hsh(s, 0, 1)); for (int i = 0; i < 16; i++) { float a = i * 0.3927f + hsh(s, i, 2), r = 14 + 15 * hsh(s, i, 3), cx = r * cosf(a), cy = r * sinf(a), q = fminf(circ(x - cx, y - cy, 1.2f + 4 * powf(hsh(s, i, 4), 2)), seg(x, y, cx * 0.4f, cy * 0.4f, cx, cy) - 1.6f * hsh(s, i, 5)); d = -logf(expf(-d * 0.5f) + expf(-q * 0.5f)) / 0.5f; } return d;
}
static void bolt(int x0, int y0, int w, int h, int s) { // a jagged arc from edge to edge, with side branches
    float p[65]; p[0] = p[64] = 0; for (int st = 64, k = 0; st > 1; st /= 2, k++) for (int i = st / 2; i < 64; i += st) p[i] = (p[i - st / 2] + p[i + st / 2]) / 2 + (hsh(s, i, 7 + k) - 0.5f) * h * 0.52f * powf(0.56f, k);
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) { float d = 1e9, sx = w / 64.f, cy = y - h / 2.f; for (int i = 0; i < 64; i++) d = fminf(d, seg(x, cy, i * sx, p[i], (i + 1) * sx, p[i + 1])); for (int b = 0; b < 5; b++) { int i = 6 + (int)(hsh(s, b, 20) * 50); float bx = i * sx, by = p[i], a = (hsh(s, b, 21) - 0.5f) * 2.4f; for (int j = 0; j < 5; j++) { float qx = bx + cosf(a) * w * 0.028f, qy = by + sinf(a) * w * 0.028f; d = fminf(d, seg(x, cy, bx, by, qx, qy) + 0.8f + j * 0.35f); bx = qx; by = qy; a += (hsh(s, b * 9 + j, 22) - 0.5f) * 1.7f; } }
        float e = sat((h / 2.f - fabsf(cy)) / 6), v = (ss(2.6f, 0.4f, d) + 0.42f * expf(-d * 0.26f)) * e; put(x0 + x, y0 + y, v, v); }
}

int main(int n, char **v) {
    if (n < 2) return 1;
    explosion(0, 0); flames(0, 256);
    for (int y = 0; y < 128; y++) for (int x = 0; x < 128; x++) {
        float u = x - 63.5f, w = y - 63.5f, r = sqrtf(u * u + w * w) / 63.f, e = sat((1 - r) * 8), a = atan2f(w, u);
        float g = powf(sat(1 - r), 2.2f); put(x, 384 + y, g, g);                                    // soft glow
        float f = powf(sat(1 - r), 3) + 0.9f * expf(-fabsf(w) * 0.55f) * powf(sat(1 - fabsf(u) / 63), 1.6f) + 0.9f * expf(-fabsf(u) * 0.55f) * powf(sat(1 - fabsf(w) / 63), 1.6f); put(128 + x, 384 + y, f * e, f * e); // star
        float q = r < 0.86f ? powf(r / 0.86f, 9) : powf(sat((1 - r) / 0.14f), 1.4f); q *= 0.82f + 0.35f * fb(cosf(a) * 3, sinf(a) * 3 + r * 2, 31, 3, 0); put(256 + x, 384 + y, q, q);  // shock ring
        for (int i = 0; i < 4; i++) { float wx = u + 20 * fb(x * 0.028f + i * 7, y * 0.028f, 40 + i, 4, 0), wy = w + 20 * fb(x * 0.028f, y * 0.028f + i * 7, 50 + i, 4, 0), rr = sqrtf(wx * wx + wy * wy) / 58, d = sat((1 - rr) * 1.5f + 0.35f * fb(x * 0.045f, y * 0.045f, 60 + i, 5, 0)) * e, sh = 0.62f - 0.30f * w / 63 + 0.32f * fb(x * 0.05f + 3, y * 0.05f + i * 5 - 0.12f, 60 + i, 5, 0); put(384 + i * 128 + x, 384 + y, sat(sh) * d, d * 0.9f); } // smoke
        float sc = sat(1.25f - r * 1.5f + 0.7f * fb(x * 0.05f, y * 0.05f, 70, 5, 0)) * e; put(896 + x, 384 + y, 0.06f * sc, sc * 0.92f);                                                     // scorch
        // second small row: cracks, target ring, sun rays, web of light
        float cr = 99; for (int i = 0; i < 9; i++) { float q0 = i * 0.698f + hsh(i, 1, 71) * 0.5f, px = 0, py = 0; for (int j = 0; j < 5; j++) { q0 += (hsh(i, j, 72) - 0.5f) * 0.9f; float l = 13 * (0.7f + 0.5f * hsh(i, j, 73)), qx = px + cosf(q0) * l, qy = py + sinf(q0) * l; cr = fminf(cr, seg(u, w, px, py, qx, qy) + j * 0.42f); px = qx; py = qy; } }
        float cv = ss(2.6f, 0.6f, cr) * e, cg = expf(-cr * 0.3f) * e; put(x, 512 + y, cv + 0.3f * cg, sat(cv + 0.5f * cg));
        float tk = fabsf(fmodf(a + 4 * PI + PI / 4, PI / 2) - PI / 4), tr = ss(2.2f, 0.7f, fabsf(r * 63 - 52)) * (tk > 0.22f) + ss(3.4f, 1.4f, fabsf(r * 63 - 56)) * (tk < 0.16f) + 0.25f * expf(-fabsf(r * 63 - 52) * 0.25f); put(128 + x, 512 + y, tr * e, tr * e);
        float ry = powf(sat(0.55f + 0.75f * fb(cosf(a) * 5, sinf(a) * 5, 74, 3, 0)), 2) * powf(sat(1 - r), 1.3f) * 1.4f; put(256 + x, 512 + y, ry, ry);
        // a crescent slash, two frames wide
        }
    for (int y = 0; y < 128; y++) for (int x = 0; x < 256; x++) {
        float u = x - 128, w = y - 150, r = sqrtf(u * u + w * w), a = atan2f(u, -w), t = (a + 1.05f) / 2.1f, in = 136 - 44 * powf(sinf(sat(t) * PI), 0.8f) * (0.35f + 0.65f * sat(t)), k = t > 0 && t < 1 ? ss(137, 133, r) * ss(in - 3, in + 26, r) : 0, st = 0.55f + 0.7f * vn(r * 0.45f, a * 3, 81, 0); float s = k * powf(sat(t), 0.7f) * ss(1, 0.93f, t) * st; put(384 + x, 512 + y, s * (0.5f + 0.7f * ss(118, 135, r)), s);
        float bx = fabsf(y - 63.5f), b = expf(-bx * bx / 40) + 0.35f * expf(-bx * bx / 500) + 0.45f * expf(-bx * 0.09f) * vn(x * 16 / 256.f, y * 0.12f, 82, 16) * sat((63 - bx) / 20); put(640 + x, 512 + y, b, b);
    }
    for (int i = 0; i < 4; i++) { bolt(0, 640 + i * 64, 512, 64, 90 + i); }
    // a rune circle, 256 px
    for (int y = 0; y < 256; y++) for (int x = 0; x < 256; x++) {
        float u = x - 127.5f, w = y - 127.5f, l = sqrtf(u * u + w * w), d = fminf(fabsf(l - 122) - 1.2f, fminf(fabsf(l - 98) - 0.8f, fabsf(l - 60) - 0.6f)); for (int i = 0; i < 9; i++) { float q = i * 2 * PI / 9, q1 = (i + 4) * 2 * PI / 9; d = fminf(d, seg(u, w, 97 * sinf(q), 97 * cosf(q), 97 * sinf(q1), 97 * cosf(q1)) - 0.5f); } for (int i = 0; i < 18; i++) { float q = i * PI / 9, gx = u * cosf(q) + w * sinf(q), gy = w * cosf(q) - u * sinf(q) + 110; if (fabsf(gx) < 12 && fabsf(gy) < 14) d = fminf(d, glyph(gx, gy, 8, 300 + i) - 0.9f); }
        float g = (ss(1.1f, -0.3f, d) + 0.38f * expf(-fmaxf(d, 0) * 0.22f)) * sat((127 - l) / 5); put(512 + x, 640 + y, g, g);
        // a shaft of light, 128 x 256, and rolling mist, 256 x 128
        if (x < 128) { float t = y / 255.f, half = 20 + 40 * t, c = fabsf(x - 63.5f) / half, st = 0.6f + 0.55f * vn((x - 63.5f) / half * 5 + 9, 1, 83, 0); float s = powf(sat(1 - c), 1.3f) * sat(t * 6) * powf(1 - t, 0.8f) * st; put(768 + x, 640 + y, s, s); }
        if (y < 128) { float m = sat(0.55f + 0.8f * fb(x * 8 / 256.f, y * 0.055f, 84, 5, 8)) * powf(sat(1 - fabsf(y - 63.5f) / 63), 1.5f) * sat((127.5f - fabsf(x - 127.5f)) / 60); put(x, 896 + y, m, m); }
    }
    for (int i = 0; i < 8; i++) for (int y = 0; y < 64; y++) for (int x = 0; x < 64; x++) { float u = x - 31.5f, w = y - 31.5f, d = sum_splat(u, w, 100 + i), e = sat((31 - fmaxf(fabsf(u), fabsf(w))) / 3), a = ss(0.8f, -0.8f, d) * e, up = sqrtf(sat(-d / 7)); put(256 + i * 64 + x, 896 + y, a * (0.42f + 0.34f * up + 0.5f * ss(3.5f, 0.5f, fabsf(circ(u + 5, w + 5, 4) + 2))), a); }
    // small bits, 32 px each: ember, dot, leaf, shard, bubble, spark, bone chip, feather of light
    for (int i = 0; i < 8; i++) for (int y = 0; y < 32; y++) for (int x = 0; x < 32; x++) {
        float u = x - 15.5f, w = y - 15.5f, r = sqrtf(u * u + w * w), l = 0, a = 0;
        if (i == 0) l = a = powf(sat(1 - r / 15), 1.6f) * 1.6f;
        if (i == 1) l = a = ss(8.5f, 6.5f, r);
        if (i == 2) { float d = fmaxf(circ(u, w - 9, 16), circ(u, w + 9, 16)); a = ss(0.8f, -0.8f, d); l = a * (0.62f + (w > 0 ? 0.25f : 0) - 0.4f * (fabsf(w) < 0.9f)); }
        if (i == 3) { float d = fmaxf(fabsf(u) * 0.85f + fabsf(w) * 2.1f - 13, -20); a = ss(0.8f, -0.8f, d); l = a * (w < 0 ? 1 : u < 0 ? 0.7f : 0.45f); }
        if (i == 4) { a = ss(14, 12.5f, r); l = a * (0.12f + 0.75f * powf(r / 13.5f, 5) + ss(3.4f, 1.5f, circ(u + 5, w + 5, 0))); a *= 0.25f + 0.6f * powf(r / 13.5f, 4); }
        if (i == 5) l = a = expf(-w * w * 0.5f) * powf(sat(1 - fabsf(u) / 15), 0.9f) * 1.3f;
        if (i == 6) { float d = fminf(seg(u, w, -8, 3, 8, -3) - 2.4f, fminf(circ(fabsf(u + 0) - 8.6f, w - (u < 0 ? 5 : -1), 2.8f), circ(fabsf(u) - 9.4f, w - (u < 0 ? 0.8f : -5), 2.8f))); a = ss(0.7f, -0.7f, d); l = a * (0.62f + 0.12f * sat(-d) - 0.10f * w / 8); }
        if (i == 7) { float d = fabsf(u) * 0.35f + fabsf(w) * 0.05f; l = a = powf(sat(1 - r / 15), 1) * expf(-d * d * 3) * 1.4f; }
        put(768 + i * 32, 896, 0, 0); put(768 + i * 32 + x, 896 + y, l, a);
    }
    // soft oval shadow, 128 x 64, and a gauge ring segment texture (plain white), 32 px
    for (int y = 0; y < 64; y++) for (int x = 0; x < 128; x++) { float r = sqrtf(powf((x - 63.5f) / 62, 2) + powf((y - 31.5f) / 30, 2)), a = ss(1, 0.25f, r); put(768 + x, 960 + y, 0, a); }
    for (int y = 0; y < 32; y++) for (int x = 0; x < 32; x++) put(896 + x, 960 + y, 1, 1);
    // interface pieces, 128 px each: a filled disc, a round bronze frame, and a soft-edged card corner
    for (int y = 0; y < 128; y++) for (int x = 0; x < 128; x++) {
        float u = x - 63.5f, w = y - 63.5f, r = sqrtf(u * u + w * w), a = atan2f(u, -w); { float k = ss(61, 59.4f, r); put(896 + x, 512 + y, k, k); }
        // The frame: a rounded band lit from the top left, with eight studs and an engraved line.
        float t = (r - 55) / 6.6f, m = (fmodf(a + 8 * PI + PI / 8, PI / 4) - PI / 8) * 55, z = sqrtf(sat(1 - t * t)), ux = u / (r + 0.01f), uy = w / (r + 0.01f);
        float li = 0.20f + 0.78f * fmaxf(0, (-0.45f * ux - 0.68f * uy) * t + 0.58f * z), al = ss(1.08f, 0.94f, fabsf(t)), st = sqrtf((r - 55) * (r - 55) + m * m) / 4.4f;
        if (st < 1.25f) { float sz = sqrtf(sat(1 - st * st)), sx = ((r - 55) * ux - m * uy) / 4.4f, sy = ((r - 55) * uy + m * ux) / 4.4f, k = ss(1.0f, 0.86f, st); li = mixf(li * ss(0.9f, 1.25f, st), 0.42f + 0.72f * fmaxf(0, -0.45f * sx - 0.68f * sy + 0.58f * sz), k); }
        put(896 + x, 640 + y, sat(li), al);
        // A plate for buttons and cards: darker towards the foot, with a bright upper lip.
        float b = rbox(u, w, 61, 61, 12), ba = ss(0.6f, -0.6f, b), lip = ss(-3.4f, -1.6f, b); put(896 + x, 768 + y, sat(0.34f + 0.22f * ss(60, -60, w) + lip * (0.5f - 0.3f * w / 61)), ba);
    }
    char f[512]; snprintf(f, 512, "%s/fx.la", v[1]); FILE *o = fopen(f, "wb"); for (int i = 0; i < W * W; i++) { fputc(L[i] * 255 + 0.5f, o); fputc(A[i] * 255 + 0.5f, o); } fclose(o);
    snprintf(f, 512, "%s/noise.rgb", v[1]); o = fopen(f, "wb");
    for (int y = 0; y < 256; y++) for (int x = 0; x < 256; x++) {
        // layered noise that repeats both ways, and a net of bright cells for light under water
        float s[3] = {0}; for (int c = 0; c < 2; c++) { float am = 0.5f; int k = c ? 16 : 6; for (int i = 0; i < 5; i++, am *= 0.5f, k *= 2) { float X = x * k / 256.f, Y = y * k / 256.f; int ix = X, iy = Y; float fx = X - ix, fy = Y - iy; fx = fx * fx * (3 - 2 * fx); fy = fy * fy * (3 - 2 * fy);
#define HH(a, b) hsh(((a) % k + k) % k, ((b) % k + k) % k, 200 + c * 9 + i)
                s[c] += am * mixf(mixf(HH(ix, iy), HH(ix + 1, iy), fx), mixf(HH(ix, iy + 1), HH(ix + 1, iy + 1), fx), fy); } s[c] /= 0.97f; }
        float best = 9, sec = 9; int k = 7; float X = x * k / 256.f, Y = y * k / 256.f; for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) { int gx = (int)X + i, gy = (int)Y + j, wx = (gx + k) % k, wy = (gy + k) % k; float dx = gx + hsh(wx, wy, 230) - X, dy = gy + hsh(wx, wy, 231) - Y, d = sqrtf(dx * dx + dy * dy); if (d < best) { sec = best; best = d; } else if (d < sec) sec = d; }
        s[2] = powf(sat(1 - (sec - best) * 1.6f), 3);
        for (int c = 0; c < 3; c++) fputc(255 * sat(s[c == 0 ? 0 : c == 1 ? 2 : 1]) + 0.5f, o);
    }
    fclose(o); return 0;
}
