// Paints HELLRIFT's dungeon surfaces: floor slabs, walls, trims and medallions for the five
// regions. Everything is computed from noise and simple shapes; no outside artwork is used.
//   gcc -O3 -march=native -ffast-math -fopenmp tiles.c -o tiles -lm && ./tiles <outdir> [region]
// Writes, per region, raw 1024x1024 images: colour (RGB), relief (x, y, shine) and glow (grey).
#include "paint.h"

// The last four are the lands behind the two great gates.
enum { HALL, CRYPT, FORGE, GROTTO, SHRINE, HEATH, MIRE, CHALK, CINDER, REGIONS };
static const char *NAME[REGIONS] = {"hall", "crypt", "forge", "grotto", "shrine", "heath", "mire", "chalk", "cinder"};

typedef struct {
    C a, b, vein, joint;              // two slab tones, vein colour, mortar
    float gloss, rough, wob, jw, bev, round, tilt;
    C grow; float grown;              // what creeps out of the joints
    C hot; float lava;                // what glows inside cracks
} Stone;

static Stone STONES[REGIONS];

static void setup(void) {
    STONES[HALL] = (Stone){hex(0x5b3f8f), hex(0x3f3474), hex(0xc9a6e8), hex(0x1b1230), 0.86f, 0.35f, 0.5f, 1.3f, 3.0f, 2.f, 0.9f, hex(0x2a1c48), 0, hex(0xd878ff), 0};
    STONES[CRYPT] = (Stone){hex(0x4a7f8c), hex(0x355f78), hex(0x8fd0cc), hex(0x0c2229), 0.66f, 1.0f, 2.2f, 2.4f, 6.0f, 9.f, 1.6f, hex(0x3fa07a), 0.52f, hex(0x4dffe0), 0};
    STONES[FORGE] = (Stone){hex(0x5a4348), hex(0x3c3038), hex(0x7a5648), hex(0x160a08), 0.5f, 1.2f, 1.8f, 2.4f, 5.0f, 5.f, 1.7f, hex(0x120a0a), 0.2f, hex(0xff8a1e), 0.8f};
    STONES[GROTTO] = (Stone){hex(0x7f9470), hex(0x587a6a), hex(0xb4c890), hex(0x16301f), 0.36f, 1.2f, 4.0f, 3.4f, 10.f, 22.f, 1.8f, hex(0x4c9238), 0.92f, hex(0x7dffb0), 0};
    STONES[HEATH] = (Stone){hex(0x6f675a), hex(0x4f4a44), hex(0xa8997c), hex(0x15110c), 0.42f, 1.3f, 3.0f, 2.6f, 7.0f, 10.f, 1.9f, hex(0x6a5a24), 0.50f, hex(0xffa040), 0};
    STONES[MIRE] = (Stone){hex(0x4c5f60), hex(0x34474c), hex(0x86a39c), hex(0x071315), 0.74f, 1.1f, 2.6f, 2.6f, 7.0f, 10.f, 1.7f, hex(0x3b5c3c), 0.60f, hex(0x4dffe0), 0};
    STONES[CHALK] = (Stone){hex(0x938b7c), hex(0x6f6a62), hex(0xc4b9a2), hex(0x171412), 0.40f, 1.3f, 2.8f, 2.4f, 7.0f, 8.f, 1.9f, hex(0x5a5640), 0.22f, hex(0xff5a30), 0};
    STONES[CINDER] = (Stone){hex(0x4a4046), hex(0x2e282e), hex(0x7c5a58), hex(0x0c0606), 0.62f, 1.4f, 3.0f, 2.6f, 6.0f, 5.f, 2.1f, hex(0x100808), 0.10f, hex(0xff5a1e), 0.8f};
    STONES[SHRINE] = (Stone){hex(0x7d1f30), hex(0x4c1626), hex(0xe0a08c), hex(0x1a0509), 0.84f, 0.35f, 0.6f, 1.4f, 3.0f, 2.f, 0.9f, hex(0x2a060c), 0.1f, hex(0xff2a3c), 0};
}
static const C GOLD = {0.93f, 0.68f, 0.26f}, IRON = {0.42f, 0.40f, 0.44f}, BONE = {0.87f, 0.80f, 0.64f};

// Which slab of a 128 px tile holds this point, and that slab's rectangle.
static int cut(int kind, float x, float y, float *r) {
    float X = 64, Y = 64; r[0] = r[1] = 0; r[2] = r[3] = 128;
    switch (kind) {
    case 0: return 0;
    case 1: if (x < X) { r[2] = X; return 0; } r[0] = X; return 1;
    case 2: if (y < Y) { r[3] = Y; return 0; } r[1] = Y; return 1;
    case 3: r[x < X ? 2 : 0] = X; r[y < Y ? 3 : 1] = Y; return (x >= X) + 2 * (y >= Y);
    case 4: if (x < 76) { r[2] = 76; return 0; } r[0] = 76; r[y < Y ? 3 : 1] = Y; return 1 + (y >= Y);
    case 5: if (y < 76) { r[3] = 76; return 0; } r[1] = 76; r[x < 58 ? 2 : 0] = 58; return 1 + (x >= 58);
    default: r[x < 84 ? 2 : 0] = 84; r[y < 84 ? 3 : 1] = 84; return (x >= 84) + 2 * (y >= 84);
    }
}

// The skin of a stone: stains, veins, pits and grain laid over a base colour.
static void skin(Px *p, float x, float y, int sd, const Stone *s, float k) {
    float n1 = fb(x * 0.016f + sd % 91, y * 0.016f, sd, 4, 0), n2 = fb(x * 0.11f, y * 0.11f, sd + 1, 4, 0), n3 = vn(x * 0.9f, y * 0.9f, sd + 2, 0) - 0.5f;
    float wx = x + 14 * fb(x * 0.022f, y * 0.022f, sd + 3, 3, 0), wy = y + 14 * fb(x * 0.022f + 9, y * 0.022f, sd + 4, 3, 0);
    float id, pd = dots(x * 0.10f, y * 0.10f, sd + 6, 0, &id), v = ss(0.90f, 0.985f, ridge(wx * 0.017f, wy * 0.017f, sd + 5, 2, 0)), pit = id > 0.45f ? ss(0.10f + 0.22f * (id - 0.45f), 0.03f, pd) * s->rough : 0;
    p->c = mulc(p->c, 1 + (0.24f * n1 + 0.15f * n2 + 0.10f * n3) * k);
    p->c = mixc(p->c, s->vein, v * 0.42f * k);
    p->c = mulc(p->c, 1 - 0.30f * pit);
    p->h += s->rough * (1.5f * n1 + 1.1f * n2 + 0.5f * n3 - 2.0f * pit);
    p->gl = sat(p->gl * (1 - 0.35f * pit) + 0.14f * n1 - 0.10f * fabsf(n2));
}

static Px slab(float x, float y, int seed, int kind, const Stone *s, C ca, C cb, float cracked) {
    float r[4]; int id = cut(kind, x, y, r), sd = seed * 97 + id * 13 + 5;
    float hw = (r[2] - r[0]) / 2, hh = (r[3] - r[1]) / 2, lx = x - (r[0] + r[2]) / 2, ly = y - (r[1] + r[3]) / 2;
    float d = -rbox(lx, ly, hw - s->jw, hh - s->jw, s->round) + s->wob * (fb(x * 0.05f, y * 0.05f, sd, 3, 0) - 0.25f);
    d -= s->wob * 2.2f * ss(0.66f, 0.8f, vn(x * 0.075f, y * 0.075f, sd + 9, 0));
    float bev = ss(0, s->bev, d), t = hsh(sd, 1, 1);
    Px p = {0, mixc(ca, cb, t), s->gloss, 0};
    p.c = mulc(p.c, 0.88f + 0.26f * hsh(sd, 2, 1));
    skin(&p, x, y, sd, s, 1);
    p.h += s->tilt * ((hsh(sd, 3, 1) - 0.5f) * lx / hw + (hsh(sd, 4, 1) - 0.5f) * ly / hh) * 1.6f + (hsh(sd, 5, 1) - 0.5f) * s->rough;
    if (cracked > 0) {
        float k = crack(x, y, 128, 128, seed * 7 + 3) + 1.2f * fb(x * 0.12f, y * 0.12f, sd + 11, 2, 0), w = 1.1f + 1.7f * cracked, g = 1 - ss(w * 0.3f, w, k);
        p.h -= 5 * g; p.c = mulc(p.c, 1 - 0.75f * g); p.gl *= 1 - g;
        if (s->lava > 0) {
            float hot = 1 - ss(0, w * 1.15f, k), rim = 1 - ss(w, w * 6.5f, k);
            p.c = mixc(p.c, mixc(hex(0xc22a06), hex(0xffd23a), hot * hot), ss(0.04f, 0.55f, hot)); p.c = mixc(p.c, hex(0x8a2408), rim * 0.38f * (1 - hot));
            p.e = sat(hot * 1.15f + 0.16f * rim * rim);
        }
    }
    // the joint
    C j = s->joint; float jh = -6 + 1.2f * fb(x * 0.2f, y * 0.2f, seed + 31, 2, 0);
    Px q = {jh, mulc(j, 0.8f + 0.6f * vn(x * 0.35f, y * 0.35f, seed + 32, 0)), 0.1f, 0};
    float g = s->grown * (0.62f + 1.1f * fb(x * 0.035f + seed * 3, y * 0.035f, 77, 3, 0));
    float over = ss(0.0f, 1.0f, g * 1.25f - ss(-2, 15, d) * 1.15f + 0.42f * fb(x * 0.17f, y * 0.17f, 78, 3, 0));
    p.h = mixf(q.h, p.h, bev); p.c = mixc(q.c, p.c, bev); p.gl = mixf(q.gl, p.gl, bev); p.e *= bev;
    if (s->grown > 0 && over > 0.01f) {
        float id, lf = leaf(x * 0.27f, y * 0.27f, 79, 0, &id), tuft = fb(x * 0.05f, y * 0.05f, 80, 3, 0);
        C m = mulc(mixc(mulc(s->grow, 0.38f), s->grow, lf), 0.88f + 0.40f * tuft + 0.22f * (id - 0.5f));
        m = mixc(m, hex(0xb9e05a), 0.30f * ss(0.75f, 1.f, id) * lf * sat(s->grown));
        p.c = mixc(p.c, m, over * sat(s->grown * 1.4f)); p.h += over * (2.4f + 3.4f * lf + 1.5f * tuft) * sat(s->grown); p.gl *= 1 - 0.8f * over;
    }
    return p;
}

// Lays a metal or stone line of half-width `w` along distance `d`.
static void inlay(Px *p, float d, float w, C c, float up, float gl, float e) {
    float k = 1 - ss(w - 0.7f, w + 0.5f, fabsf(d)); if (k <= 0) return;
    float round = sqrtf(sat(1 - (d / w) * (d / w)));
    p->c = mixc(p->c, mulc(c, 0.86f + 0.2f * round), k); p->h = mixf(p->h, p->h * 0.25f + up * round, k); p->gl = mixf(p->gl, gl, k); p->e = fmaxf(p->e, e * k);
}
static C glowc(int b) { return b == HALL ? hex(0xc66bff) : b == CRYPT ? hex(0x3dffe2) : b == FORGE ? hex(0xffa02a) : b == GROTTO ? hex(0x86ff7a) : b == HEATH ? hex(0xffa03a) : b == MIRE ? hex(0x3df0dc) : b == CHALK ? hex(0xff6a3a) : b == CINDER ? hex(0xff4420) : hex(0xff2f48); }
static C metal(int b, float x, float y) {
    float t = vn(x * 0.06f, y * 0.06f, 301, 0), u = vn(x * 0.5f, y * 0.5f, 302, 0); C m = b == FORGE ? hex(0x9a7a5a) : b == CRYPT ? hex(0x6f9a86) : b == GROTTO ? hex(0x9ab06a) : b == HEATH ? hex(0x8a7450) : b == MIRE ? hex(0x5f8078) : b == CHALK ? hex(0xc4b088) : b == CINDER ? hex(0x7a4a40) : GOLD;
    return mulc(m, 0.78f + 0.3f * t + 0.12f * u);
}

static Px floor_tile(int b, int slot, float x, float y) {
    const Stone *s = &STONES[b]; int seed = b * 100 + slot; C a = s->a, c = s->b;
    static const int CUT[31] = {0, 3, 4, 5, 0, 6, 1, 2, 3, 6, 4, 0, 0, 3, 5, 6, 0, 0, 1, 0, 0, 0, 3, 3, 0, 0, 0, 0, 0, 3, 0};
    float u = x - 64, v = y - 64; Stone t = *s;
    if (slot >= 12 && slot < 16) { t.grown = s->grown * 1.7f + 0.12f; t.wob = s->wob * 1.6f + 0.8f; t.rough = s->rough * 1.3f; }
    if (slot == 16 || slot == 17 || slot == 18) { a = c = mixc(s->b, s->joint, 0.32f); }
    if (slot == 20 || slot == 22) { a = mixc(s->a, s->vein, 0.42f); c = mixc(s->a, s->vein, 0.30f); }
    if (slot == 21 || slot == 23) { a = mixc(s->b, s->joint, 0.48f); c = mixc(s->b, s->joint, 0.36f); }
    if (slot == 27) { t.lava = 1; t.hot = glowc(b); }
    Px p = slab(x, y, seed, CUT[slot], &t, a, c, slot >= 12 && slot < 16 ? 0.7f : slot == 27 ? 1.6f : ((b == FORGE || b == CINDER) && slot < 12 && slot % 3 == 1) ? 0.55f : 0);
    if (slot == 27 && b != FORGE && b != CINDER && p.e > 0) { float k = sat(p.e); p.c = mixc(p.c, mixc(glowc(b), hex(0xffffff), 0.35f * k * k), sat(k * 1.6f)); }
    C m = metal(b, x, y);
    if (slot == 16 || slot == 18) { inlay(&p, v + 30, 3.2f, m, 1.6f, 0.95f, 0); inlay(&p, v - 34, 2.2f, m, 1.2f, 0.95f, 0); if (slot == 18) { float d = fabsf(fabsf(u) + fabsf(v - 2)) - 17; inlay(&p, d, 2, m, 1.2f, 0.95f, 0); } }
    if (slot == 17) { float d1 = -box(u - 60, v - 60, 90, 90), d2 = -box(u - 60, v - 60, 26, 26); inlay(&p, d1, 3.2f, m, 1.6f, 0.95f, 0); inlay(&p, d2, 2.2f, m, 1.2f, 0.95f, 0); inlay(&p, circ(u + 6, v + 6, 13), 2, m, 1.2f, 0.95f, 0); }
    if (slot == 19 || slot == 30) { float d = fabsf(u) + fabsf(v) - 46; if (d < 0) { Px q = slab(x, y, seed + 40, 0, s, mixc(s->a, s->vein, 0.35f), mixc(s->a, s->vein, 0.35f), 0); p = q; } inlay(&p, d * 0.707f, 2.4f, m, 1.3f, 0.95f, 0); }
    if (slot == 24) { // a floor grate with light under it
        float d = box(u, v, 44, 44), bar = fminf(fabsf(fmodf(u + 440, 16) - 8), 9), cross = fabsf(fmodf(v + 440, 44) - 22);
        if (d < 5) { float in = ss(1, -1, d); Px q = {-14, mulc(mixc(glowc(b), hex(0xfff0b0), b == FORGE ? 0.35f * vn(x * .05f, y * .05f, 5, 0) : 0), 0.55f + 0.5f * vn(x * 0.04f, y * 0.04f, 7, 0)), 0.2f, 0.75f};
            float rod = fminf(bar - 2.9f, cross - 3.4f); if (rod < 0) { q = (Px){2.5f * sqrtf(sat(-rod / 3)), mulc(IRON, 0.62f + 0.3f * vn(x * .3f, y * .3f, 9, 0)), 0.65f, 0}; }
            if (in > 0) p = q; inlay(&p, d - 2.5f, 3.4f, mulc(IRON, 0.8f), 3, 0.7f, 0); }
        for (int i = 0; i < 4; i++) { float bx = u - (i & 1 ? 46.5f : -46.5f), by = v - (i & 2 ? 46.5f : -46.5f), k = circ(bx, by, 3.4f); if (k < 0) { p.h = 5 + sqrtf(-k) * 1.5f; p.c = mulc(IRON, 1.1f); p.gl = 0.8f; p.e = 0; } }
    }
    if (slot == 25 && b >= HEATH) inlay(&p, circ(u, v, 45), 2.2f, m, 1.6f, 0.8f, 0);
    if (slot == 25 && b < HEATH) { // carved letters that glow
        float d = circ(u, v, 45); inlay(&p, d, 2.2f, glowc(b), -2, 0.3f, 0.85f); inlay(&p, d + 7, 1.2f, m, 1, 0.9f, 0);
        float g = 99; for (int i = 0; i < 3; i++) g = fminf(g, glyph(u - 24 * (i - 1), v, 15, b * 9 + i)); inlay(&p, g, 2.3f, mixc(glowc(b), hex(0xffffff), 0.25f), -2, 0.3f, 1);
    }
    if (slot == 26 && (b < HEATH || b == CHALK)) { // a skull set into the floor
        float e, k = skull(u, v + 4, 38, &e), ring = circ(u, v, 50); inlay(&p, ring, 3, m, 1.5f, 0.9f, 0);
        if (k < 0) { float up = sqrtf(sat(-k / 16)); p.h = 9 * up; p.c = mulc(mixc(BONE, s->a, 0.25f), 0.72f + 0.32f * up + 0.1f * fb(x * .1f, y * .1f, 3, 3, 0)); p.gl = 0.4f; p.e = 0; if (e < 0) { p.h -= 7 * ss(0, -3, e); p.c = mulc(p.c, 0.25f); if (e < -2.5f && v + 4 < 16) { p.c = glowc(b); p.e = 0.85f; } } }
    }
    if (slot == 28 || slot == 29) { float d = slot == 28 ? fabsf(fabsf(u) - fabsf(v)) * 0.707f : fminf(fabsf(circ(u, v, 40)), fabsf(circ(u, v, 22))); inlay(&p, d, 2, m, 1.2f, 0.95f, 0); if (slot == 28) inlay(&p, circ(u, v, 20), 2.4f, m, 1.4f, 0.95f, 0); }
    if (b == GROTTO) { // specks of light and little mushrooms in the moss
        float id, kd = dots(x * 0.07f, y * 0.07f, seed + 60, 0, &id), r = 0.06f + 0.10f * (id - 0.7f), bed = ss(0.1f, 0.5f, fb(x * 0.018f + seed, y * 0.018f, 62, 2, 0)); if (id > 0.7f && kd < r * 1.6f) { float q = (1 - ss(r * 0.6f, r * 1.6f, kd)) * bed; p.c = mixc(p.c, mixc(hex(0x35ffd0), hex(0xc8ff5a), id * 3.3f - 2.3f), q); p.e = fmaxf(p.e, q * 0.9f); p.h += 4 * q; }
    }
    if (b == CRYPT || b == MIRE) { float w = ss(0.12f, 0.42f, fb(x * 0.013f + slot * 5, y * 0.013f, 401, 3, 0)); p.gl = mixf(p.gl, 1, w * 0.85f); p.c = mulc(p.c, 1 - 0.26f * w); p.h *= 1 - 0.6f * w; }
    return p;
}

// --- walls: 1024 px long, repeating, eight bays of 128 px ---
static Px blocks(float x, float y, int seed, const Stone *s, C a, C b, float ch, float bw, float depth) {
    int row = (int)floorf(y / ch), n = (int)(1024 / bw); float off = (row & 1) ? bw * 0.5f : 0, fx = x + off; int col = ((int)floorf(fx / bw) % n + n) % n, sd = seed + row * 53 + col * 7;
    float lx = fx - floorf(fx / bw) * bw - bw / 2, ly = y - row * ch - ch / 2, k = 1024;
    float d = -rbox(lx, ly, bw / 2 - s->jw, ch / 2 - s->jw, s->round * 0.6f) + s->wob * 0.8f * (fb(x * 48 / k, y * 48 / k, seed + 1, 3, 48) - 0.2f);
    Px p = {0, mulc(mixc(a, b, hsh(sd, 1, 2)), 0.82f + 0.34f * hsh(sd, 2, 2)), s->gloss * 0.6f, 0}; skin(&p, x, y, sd, s, 1);
    p.h += depth + s->tilt * ((hsh(sd, 3, 2) - 0.5f) * lx / bw * 4 + (hsh(sd, 4, 2) - 0.5f) * ly / ch * 4) + 2 * s->rough * (hsh(sd, 5, 2) - 0.5f);
    float bev = ss(0, s->bev, d); p.h *= bev; p.c = mixc(mulc(s->joint, 0.9f), p.c, bev); p.gl *= bev; return p;
}
static void over(Px *p, float d, Px q, float soft) { float k = ss(soft, -soft, d); if (k <= 0) return; p->h = mixf(p->h, q.h, k); p->c = mixc(p->c, q.c, k); p->gl = mixf(p->gl, q.gl, k); p->e = mixf(p->e, q.e, k); }
static void hole(Px *p, float d, float depth, C dark) { float k = ss(1, -5, d); p->h -= depth * k; p->c = mixc(p->c, mulc(dark, 0.7f), 0.85f * k); p->gl *= 1 - k; p->e *= 1 - k; }
static Px mould(C c, float h, float gl, float x, float y, int s) { return (Px){h, mulc(c, 0.88f + 0.22f * fb(x * 0.0625f, y * 0.0625f, s, 3, 64)), gl, 0}; }

static void crystal(Px *p, float x, float y, float cx, float by, float r, C c, int s) {
    for (int i = 0; i < 5; i++) {
        float a = (i - 2) * 0.36f + (hsh(s, i, 1) - 0.5f) * 0.2f, l = r * (1 - 0.16f * abs(i - 2)) * (0.8f + 0.4f * hsh(s, i, 2)), w = r * 0.17f, ca = cosf(a), sa = sinf(a);
        float dx = x - cx - (i - 2) * r * 0.12f, dy = by - y, along = dx * sa + dy * ca, side = dx * ca - dy * sa, ww = along > l * 0.72f ? w * (l - along) / (l * 0.28f) : w;
        float d = fmaxf(fmaxf(fabsf(side) - ww, -along), along - l); if (d < 0) { float f = side > 0 ? 0.62f : side > -ww * 0.45f ? 1.0f : 0.8f; Px q = {10 + 4 * (1 - fabsf(side) / (ww + 0.1f)), mulc(mixc(c, hex(0xffffff), 0.35f * along / l + (f == 1 ? 0.15f : 0)), 0.55f + 0.5f * f), 0.95f, 0.45f + 0.4f * f}; over(p, d, q, 0.8f); }
    }
}
static void candle(Px *p, float x, float y, float cx, float by, float h, C flame) {
    float w = rbox(x - cx, y - by + h / 2, 3.2f, h / 2, 1.5f), f = elli(x - cx, y - by + h + 6, 2.8f, 6.5f);
    if (w < 1) over(p, w, (Px){8, mulc(hex(0xe8dcb8), 0.75f + 0.25f * (x - cx < 0)), 0.4f, 0.12f}, 0.7f);
    if (f < 0) { p->c = mixc(flame, hex(0xffffff), sat(-f / 3)); p->e = 1; p->h = 8; }
}

static Px wall_hall(float x, float y) {
    const Stone *s = &STONES[HALL]; Px p = blocks(x, y, 11, s, hex(0x7a62a8), hex(0x5a4a8c), 32, 64, 3); int bay = (int)(x / 128) & 7; float u = x - bay * 128 - 64, lead;
    float ar = arch(u, y, 47, 98, 230), kind = "wbwpwbwa"[bay]; C gold = metal(HALL, x, y);
    if (ar < 0) { p.h -= 9 * ss(0, -4, ar); p.c = mulc(p.c, 0.78f); }
    if (kind == 'w') { // stained glass
        float g = arch(u, y, 33, 104, 196);
        if (g < 0) {
            Cell c = cells(fabsf(u) * 0.085f + bay * 9, y * 0.075f, 5 + bay, 0, 0.8f); static const unsigned G[8] = {0xe0309a, 0x7a3cf0, 0x5a2ad8, 0x2f8cff, 0xc22ad0, 0x7a3cf0, 0xff4a5a, 0xffb52e}; int gi = (int)(c.id * 7.99f);
            float ring = circ(u, y - 92, 17); if (ring < 0) gi = fmodf((atan2f(u, y - 92) + PI) / PI * 4, 1) > 0.5f ? 7 : 0;
            lead = fminf(fminf(c.edge * 12, fabsf(ring)), fminf(fabsf(u), fabsf(g + 1.5f))); if (ring < 0) lead = fminf(lead + 0, fminf(fabsf(circ(u, y - 92, 7)), 9));
            C col = mulc(hex(G[gi]), 0.72f + 0.45f * vn(x * 0.12f, y * 0.12f, 8, 0) + 0.18f * ss(180, 90, y)); float k = ss(1.0f, 2.2f, lead);
            p = (Px){-10, mixc(hex(0x120a18), col, k), 0.9f, 0.92f * k};
        }
        over(&p, fabsf(g - 3) - 3.2f, mould(gold, 5 + 2 * sqrtf(sat(1 - fabsf(g - 3) / 3.2f)), 0.92f, x, y, 21), 0.7f);
        over(&p, rbox(u, y - 201, 40, 4.5f, 2), mould(hex(0x9a86c4), 9, 0.6f, x, y, 22), 0.8f);
    } else if (kind == 'b') { // a hanging banner with an eye inside a flame
        float w = 27 + 1.2f * sinf(y * 0.07f + bay), tail = 196 - 13 * (1 - fabsf(u) / w), d = fmaxf(fabsf(u) - w, fmaxf(62 - y, y - tail)), fold = sinf(u * 0.23f + sinf(y * 0.03f + bay)) * 2.2f;
        C cloth = mulc(hex(0xb01e4c), 0.82f + 0.12f * fold + 0.08f * fb(x * 0.25f, y * 0.25f, 23, 2, 0)); Px q = {4 + fold, cloth, 0.2f, 0}; float in = fabsf(d + 5) - 1.6f; if (in < 0) { q.c = gold; q.gl = 0.9f; q.h += 1; }
        float ey = y - 128, eye = fmaxf(circ(u, ey - 13, 22), circ(u, ey + 13, 22)), fl = fminf(elli(u, ey + 14 + 0.04f * u * u, 14 - 0.25f * fmaxf(0, -ey), 34), 99);
        if (fabsf(fl) < 1.7f || (eye < 0 && eye > -2.6f) || circ(u, ey, 5) < 0) { q.c = gold; q.gl = 0.9f; q.h += 1.2f; } if (circ(u, ey, 2.4f) < 0) { q.c = glowc(HALL); q.e = 1; }
        over(&p, d, q, 0.8f); over(&p, rbox(u, y - 60, 33, 2.8f, 2.6f), mould(gold, 11, 0.95f, x, y, 24), 0.7f);
    } else if (kind == 'a') { // a hooded statue in a niche
        float n = arch(u, y, 34, 104, 206); hole(&p, n, 16, hex(0x1c1236)); float sh = elli(u, y - 141, 21, 13), robe = fmaxf(fabsf(u) - (13 + 5 * ss(150, 206, y)), fmaxf(140 - y, y - 206)), hood = fmaxf(elli(u, y - 118, 10.5f, 16), -(y - 100)), body = fminf(sh, robe);
        if (body < 0) { float up = sqrtf(sat(-body / 15)); Px q = {-7 + 11 * up + 1.5f * sinf(u * 0.8f + sinf(y * 0.05f)) * ss(140, 165, y), mulc(hex(0x8f80b8), 0.42f + 0.5f * up), 0.55f, 0}; over(&p, body, q, 0.8f); }
        if (hood < 0) { float up = sqrtf(sat(-hood / 10)); Px q = {1 + 9 * up, mulc(hex(0x9a8bc4), 0.45f + 0.5f * up), 0.55f, 0}; if (elli(u, y - 122, 6, 9) < 0) { q.c = hex(0x0a0614); q.h -= 9; } if (elli(fabsf(u) - 2.7f, y - 120, 1.5f, 0.9f) < 0) { q.c = glowc(HALL); q.e = 1; } over(&p, hood, q, 0.8f); }
        { float bl = fmaxf(fabsf(u) - 2.4f, fmaxf(158 - y, y - 205)), gu = rbox(u, y - 157, 10, 1.8f, 1.5f), hi = rbox(u, y - 149, 1.8f, 8, 1.5f), hands = elli(u, y - 151, 6.5f, 4); over(&p, bl, (Px){9 - fabsf(u), mulc(hex(0xc8c4dc), u < 0 ? 1.05f : 0.72f), 0.95f, 0}, 0.6f); over(&p, hands, (Px){9, hex(0x8375aa), 0.5f, 0}, 0.7f); over(&p, fminf(gu, hi), (Px){12, gold, 0.95f, 0}, 0.6f); }
        candle(&p, x, y, x - u - 24, 206, 12, hex(0xffb840)); candle(&p, x, y, x - u + 25, 206, 17, hex(0xffb840));
    } else { // a carved, glowing ring of letters
        inlay(&p, circ(u, y - 132, 32), 2.6f, gold, 3, 0.95f, 0); inlay(&p, circ(u, y - 132, 20), 1.6f, gold, 2, 0.95f, 0);
        for (int i = 0; i < 8; i++) { float a = i * PI / 4, gx = u - 26 * sinf(a), gy = y - 132 + 26 * cosf(a); inlay(&p, glyph(gx, gy, 5, 40 + i), 1.0f, glowc(HALL), -1, 0.3f, 1); } inlay(&p, star(u, y - 132, 16, 7, 0.45f), 1.6f, glowc(HALL), -1, 0.3f, 1);
    }
    over(&p, fabsf(ar - 4.5f) - 4.5f, mould(hex(0x9684c2), 6 + 4 * sqrtf(sat(1 - fabsf(ar - 4.5f) / 4.5f)), 0.6f, x, y, 25), 0.8f); inlay(&p, ar - 9.5f, 1.3f, gold, 9, 0.95f, 0);
    float q = 64 - fabsf(u); // piers with gilded capitals
    if (y > 90) { float w = 14, wide = y < 112 ? 14 + (112 - y) * 0.34f : y > 214 ? 14 + (y - 214) * 0.3f : w; if (q < wide) { float up = sqrtf(sat(1 - (q / wide) * (q / wide))); int cap = (y > 92 && y < 111) || (y > 216 && y < 224); Px k = mould(cap ? gold : hex(0x8a78b8), 9 + 9 * up + (cap ? 1.5f * sinf(y * 1.05f) : 1.1f * cosf(q * 1.25f)), cap ? 0.95f : 0.62f, x, y, 26); over(&p, q - wide, k, 0.8f); } }
    if (y < 17) { float t = y < 6 ? 14 : 11 - (y - 6) * 0.4f; Px k = mould(y > 12 ? gold : hex(0x8a78b8), t + (y >= 6 && y <= 12 && fmodf(x, 16) < 9 ? 5 : 0), y > 12 ? 0.95f : 0.6f, x, y, 27); p = k; }
    if (y > 224) { p = mould(hex(0x6a5898), 15 + (y > 232 ? 4 : 0) - fabsf(y - 228) * 0.1f, 0.65f, x, y, 28); float j = fabsf(fmodf(x + 32, 64) - 32); if (j < 1) { p.h -= 4; p.c = mulc(p.c, 0.5f); } inlay(&p, y - 236, 1.6f, gold, 14, 0.95f, 0); }
    return p;
}

static Px wall_crypt(float x, float y) {
    const Stone *s = &STONES[CRYPT]; Px p = blocks(x, y, 211, s, hex(0x5f8f86), hex(0x44706e), 42.7f, 85.3333f, 4); int bay = (int)(x / 128) & 7; float u = x - bay * 128 - 64; char kind = "ndnpnknp"[bay];
    if (kind == 'n') for (int i = 0; i < 2; i++) { // burial shelves
        float cy = 98 + i * 74, d = rbox(u, y - cy, 43, 25, 11) + 1.6f * fb(x * 0.0625f, y * 0.0625f, 31, 2, 64); hole(&p, d, 20, hex(0x0b2426)); over(&p, fabsf(d - 4) - 3.4f, mould(hex(0x6fa398), 7, 0.5f, x, y, 32), 0.9f);
        if (d < 0) {
            for (int k = 0; k < 3; k++) { float bx = seg(u, y, -36 + k * 14, cy + 19 - k * 3, 6 + k * 15, cy + 14 + k * 3) - 2.4f; if (bx < 0) over(&p, bx, (Px){-8 + 3 * sqrtf(-bx), mulc(BONE, 0.82f), 0.35f, 0}, 0.7f); }
            for (int k = 0; k < 2; k++) { float e, sx = k ? 24 : -20, r = k ? 12 : 13.5f, sk = skull(u - sx, y - cy - 7, r, &e); if (sk < 0) { float up = sqrtf(sat(-sk / 6)); Px q = {-6 + 7 * up, mulc(BONE, 0.62f + 0.42f * up), 0.4f, 0}; if (e < 0) { q.c = hex(0x0a1818); q.h -= 5; if ((bay + i + k) % 3 == 0 && e < -1) { q.c = glowc(CRYPT); q.e = 1; } } over(&p, sk, q, 0.7f); } }
            candle(&p, x, y, x - u + 3, cy + 22, 13 + 4 * i, hex(0x5dfff0));
        }
    } else if (kind == 'd') { // a barred culvert with lit water behind
        float d = arch(u, y, 38, 122, 226); if (d < 0) { float w = vn(x * 0.08f, y * 0.5f, 35, 0); p = (Px){-18, mulc(mixc(hex(0x04343a), hex(0x36f0d8), ss(130, 226, y) * (0.55f + 0.45f * w)), 1), 0.7f, 0.75f * ss(120, 220, y)}; float bar = fminf(fabsf(fmodf(u + 390, 13) - 6.5f) - 2.1f, fabsf(y - 160) - 2.6f); if (bar < 0) p = (Px){-2 + 2 * sqrtf(-bar), mulc(hex(0x5b6a5e), 0.7f + 0.4f * vn(x * .2f, y * .2f, 36, 0)), 0.5f, 0}; }
        over(&p, fabsf(d - 6) - 6, mould(hex(0x7db0a2), 9 + 3 * sqrtf(sat(1 - fabsf(d - 6) / 6)) - (fmodf(atan2f(u, 122 - y) * 5 + 40, 1.0f) < 0.12f && y < 122 ? 4 : 0), 0.5f, x, y, 33), 0.9f);
    } else if (kind == 'k') { // a great carved skull
        float e, sk = skull(u, y - 132, 58, &e); if (sk < 0) { float up = sqrtf(sat(-sk / 26)); Px q = {4 + 18 * up, mulc(hex(0x9cc9b6), 0.62f + 0.36f * up + 0.1f * fb(x * .1f, y * .1f, 37, 3, 0)), 0.5f, 0}; if (e < 0) { float k = ss(0, -6, e); q.h -= 22 * k; q.c = mulc(q.c, 1 - 0.85f * k); if (e < -5 && y < 150) { q.c = glowc(CRYPT); q.e = 0.9f; } } over(&p, sk, q, 1); }
    } else { float k = crack(u + 64, y - 40, 128, 170, bay * 5 + 2); float g = 1 - ss(0.8f, 3.4f, k); p.h -= 8 * g; p.c = mulc(p.c, 1 - 0.7f * g); }
    float q = 64 - fabsf(u), w = 15 + (y > 206 ? (y - 206) * 0.22f : 0) + (y < 54 ? (54 - y) * 0.2f : 0); w += 1.4f * fb(x * 0.0625f, y * 0.0625f, 38, 2, 64);
    if (q < w) { Px k = blocks(x + 64, y, 251, s, hex(0x79aa9c), hex(0x558279), 32, 64, 9); k.h += 8; float ed = ss(w, w - 5, q); k.h = mixf(p.h, k.h, ed); over(&p, q - w, k, 0.8f); }
    if (y < 20) { Px k = mould(hex(0x5f8f82), 15 - fabsf(y - 9) * 0.25f, 0.45f, x, y, 39); float j = fabsf(fmodf(x + 20, 51.2f) - 25.6f); if (j < 1.4f) { k.h -= 5; k.c = mulc(k.c, 0.4f); } p = k; }
    if (y > 228) { Px k = mould(hex(0x517d74), 17, 0.6f, x, y, 40); float j = fabsf(fmodf(x, 85.3333f) - 42.6f); if (j < 1.4f) { k.h -= 5; k.c = mulc(k.c, 0.4f); } p = k; }
    // moss from the top, damp and algae from below
    float id, n = fb(x * 0.03125f, y * 0.02f, 41, 4, 32), f = leaf(x * 0.28125f, y * 0.28f, 42, 288, &id), top = ss(0.05f, 0.5f, n * 0.9f + 0.75f - y / 90.f + 0.25f * f), drip = ss(0.35f, 0.75f, fb(x * 0.0625f, y * 0.006f, 43, 3, 64)) * ss(210, 30, y);
    if (p.e < 0.3f) { p.c = mixc(p.c, mulc(hex(0x3f9c74), 0.42f + 0.75f * f + 0.15f * id), top * 0.92f); p.h += 4 * top * f; p.gl = mixf(p.gl, 0.1f, top); p.c = mulc(p.c, 1 - 0.34f * drip); p.gl = mixf(p.gl, 0.95f, drip * 0.8f);
        float al = ss(0.42f, 0.7f, fb(x * 0.03125f, y * 0.03125f, 44, 3, 32)) * ss(120, 235, y) * ss(0.5f, 0.75f, f); p.c = mixc(p.c, hex(0x38f0d0), al * 0.8f); p.e = fmaxf(p.e, al * 0.7f); }
    return p;
}

static Px wall_forge(float x, float y) {
    const Stone *s = &STONES[FORGE]; Px p = blocks(x, y, 311, s, hex(0x6d4038), hex(0x46303a), 21.333f, 42.6667f, 3); int bay = (int)(x / 128) & 7; float u = x - bay * 128 - 64; char kind = "fglpfplg"[bay];
    float heat = 0;
    if (kind == 'f') { // furnace mouth
        float d = arch(u, y, 36, 132, 214); if (d < 0) { float fl = fb(x * 0.05f, y * 0.03f, 51, 4, 0), t = sat((y - 80) / 130 + 0.35f * fl); p = (Px){-16, mixc(mixc(hex(0x7a1404), hex(0xff6a10), t), hex(0xffe070), ss(0.6f, 1.05f, t)), 0, 0.55f + 0.45f * t}; float bar = fminf(fabsf(fmodf(u + 360, 18) - 9) - 2.6f, fabsf(y - 168) - 3); if (bar < 0) p = (Px){-3 + 2 * sqrtf(-bar), mixc(hex(0x2a1a18), hex(0xc03a10), ss(150, 214, y) * 0.55f), 0.4f, 0.16f * ss(150, 214, y)}; }
        over(&p, fabsf(d - 6) - 6, mould(hex(0x8a7a78), 10 + 3 * sqrtf(sat(1 - fabsf(d - 6) / 6)), 0.7f, x, y, 52), 0.8f);
        for (int i = 0; i < 9; i++) { float a = (i - 4) * 0.36f, rx = 42 * sinf(a), ry = 132 - 46 * cosf(a) * 1.02f; float k = circ(u - rx, y - ry - fabsf(rx) * 0.1f, 2.6f); if (k < 0) { p.h = 16; p.c = hex(0xb5a08a); p.gl = 0.85f; p.e = 0; } } heat = 1 - ss(0, 60, d);
    } else if (kind == 'l') { // a lava fall in a stone channel
        float w = 17 + 2.5f * fb(0.3f, y * 0.03f, 53, 2, 0), d = fabsf(u) - w; if (d < 0) { float fl = fb(u * 0.09f, y * 0.018f, 54, 4, 0), t = sat(0.62f + 0.55f * fl - 0.5f * ss(-6, 0, d)); p = (Px){-9 + 4 * fl, mixc(mixc(hex(0x8c1604), hex(0xff6410), ss(0.1f, 0.55f, t)), hex(0xffe26a), ss(0.62f, 0.95f, t)), 0.3f, 0.45f + 0.55f * t}; }
        over(&p, fabsf(d - 5) - 5, mould(hex(0x54424a), 10, 0.4f, x, y, 55), 0.9f); heat = 1 - ss(0, 44, d); float sp = rbox(u, y - 40, 30, 13, 5); over(&p, sp, mould(hex(0x7d6c70), 17, 0.6f, x, y, 56), 0.8f); if (elli(u, y - 46, 18, 6) < 0) { p.c = hex(0xffd050); p.e = 1; p.h = 4; }
    } else if (kind == 'g') { // gear wheels
        static const float Gx[3] = {-16, 26, 20}, Gy[3] = {128, 92, 172}, Gr[3] = {34, 20, 24}; for (int i = 0; i < 3; i++) { float gx = u - Gx[i], gy = y - Gy[i], r = Gr[i], a = atan2f(gy, gx), l = sqrtf(gx * gx + gy * gy); int n = (int)(r * 0.42f); float tooth = r + 3.4f * cl(cosf(a * n + i) * 3, -1, 1), d = l - tooth; if (d < 1) { C m = i == 1 ? hex(0xc08a48) : hex(0x8a7a74); float h = 8 + i * 2.5f + (l > r * 0.72f ? 3 : 0) + (l < r * 0.28f ? 5 : 0); Px q = mould(m, h, 0.8f, x, y, 57 + i); if (l < r * 0.72f && l > r * 0.28f && cosf(a * 5) > 0.25f) { q.h -= 11; q.c = mulc(q.c, 0.22f); } if (l < 3.4f) { q.c = hex(0x2a2020); q.h -= 6; } over(&p, d, q, 0.8f); } }
    } else { // pipes
        static const float Py[3] = {78, 150, 176}; for (int i = 0; i < 3; i++) { float r = i == 1 ? 11 : 7, d = fabsf(y - Py[i]) - r, fl = fabsf(fabsf(u) - 30) - 4.5f; if (fl < 0) d -= 3.5f; if (d < 0) { float up = sqrtf(sat(1 - powf((y - Py[i]) / (r + (fl < 0 ? 3.5f : 0)), 2))); Px q = mould(i == 1 ? hex(0xb0703a) : hex(0x7d7478), 6 + r * up, 0.82f, x, y, 61 + i); over(&p, d, q, 0.8f); } }
        float vd = fabsf(u - 6) - 8; if (vd < 0 && y > 20 && y < 150) over(&p, vd, mould(hex(0x93603a), 16 + 8 * sqrtf(sat(1 - (u - 6) * (u - 6) / 64)), 0.82f, x, y, 65), 0.8f); float gd = circ(u - 6, y - 118, 13); if (gd < 0) { Px q = {28, mixc(hex(0xffb24a), hex(0x3a2010), ss(-3, -1, gd)), 0.9f, gd < -3 ? 0.8f : 0}; if (seg(u - 6, y - 118, 0, 0, 6, -6) < 1) q = (Px){29, hex(0x301008), 0.2f, 0}; over(&p, gd, q, 0.7f); }
    }
    if (kind != 'f' && kind != 'l') { float k = crack(u + 64, y - 30, 128, 190, bay * 3 + 5) + 1.3f * fb(x * .1f, y * .1f, 66, 2, 0), hot = 1 - ss(0.2f, 3.2f, k); if (p.h < 6) { p.c = mixc(p.c, mixc(hex(0xc22a06), hex(0xffc83a), hot * hot), ss(0.05f, 0.6f, hot)); p.e = fmaxf(p.e, hot); p.h -= 5 * hot; heat = fmaxf(heat, 0.7f * (1 - ss(0, 16, k))); } }
    if (p.e < 0.2f) p.c = addc(p.c, hex(0xd84008), 0.20f * heat * heat);
    float q = 64 - fabsf(u); if (q < 17) { float web = q < 11 ? 0 : 1; Px k = mould(hex(0x6e6468), web ? 19 : 12, 0.66f, x, y, 67); if (web || 1) { float ry = fmodf(y + 6, 26) - 13, rv = circ(q - 14, ry, 2.3f); if (rv < 0) { k.h += 3 * sqrtf(-rv); k.c = hex(0xa89a98); k.gl = 0.9f; } } if (fabsf(fmodf(y, 104) - 52) < 5) { k.h += 4; k.c = mulc(hex(0xb08050), 0.9f); } k.c = mixc(k.c, hex(0x8a4420), 0.35f * ss(0.5f, 0.8f, vn(x * 0.0625f, y * 0.0625f, 68, 64))); over(&p, q - 17, k, 0.7f); }
    if (y < 18 || y > 226) { int b = y > 226; Px k = mould(hex(0x7a6c70), b ? 21 : 18, 0.68f, x, y, 69); float rx = fmodf(x, 21.3333f) - 10.67f, rv = circ(rx, b ? y - 240 : y - 9, 2.6f); if (rv < 0) { k.h += 3 * sqrtf(-rv); k.c = hex(0xb0a29c); k.gl = 0.9f; } if (b && fabsf(y - 229) < 1.3f) k.h -= 4; p = k; }
    return p;
}

static Px wall_grotto(float x, float y) {
    float k = 1024, wx = x + 18 * fb(x * 16 / k, y * 16 / k, 71, 3, 16), wy = y + 12 * fb(x * 16 / k + 5, y * 16 / k, 72, 3, 16);
    Cell c = cells(wx * 18 / k, wy * 26 / k, 73, 18, 0.9f); Cell c2 = cells(wx * 44 / k, wy * 60 / k, 74, 44, 0.9f); float n = fb(x * 24 / k, y * 40 / k, 75, 5, 24), st = fb(x * 6 / k, wy * 60 / k, 76, 3, 6);
    float e1 = ss(0, 0.16f, c.edge), e2 = ss(0, 0.14f, c2.edge), ledge = sinf(wy * 0.075f + c.id * 5);
    Px p = {10 * (c.id - 0.2f) * e1 + 4 * c2.id * e2 + 6 * n + 3 * ledge, mixc(hex(0x70805e), hex(0x465e56), sat(c.id * 0.8f + 0.3f * st)), 0.3f, 0};
    p.c = mulc(p.c, (0.42f + 0.58f * e1) * (0.72f + 0.28f * e2) * (1 + 0.32f * n)); p.c = mixc(p.c, hex(0x9a8a5a), 0.28f * ss(0.2f, 0.7f, st));
    float id, f = leaf(x * 0.28125f, y * 0.28f, 77, 288, &id), m = fb(x * 20 / k, y * 14 / k, 78, 4, 20), g = ss(0.0f, 0.5f, m * 0.8f + 0.30f * ledge + 0.72f - y / 105.f) + ss(0.0f, 0.5f, m * 0.8f + (y - 226) / 26.f); g = sat(g);
    p.c = mixc(p.c, mixc(mulc(hex(0x4f9a35), 0.36f + 0.8f * f + 0.12f * id), hex(0xb6e552), 0.25f * f * ss(0.75f, 1.f, id)), g * 0.94f); p.h += g * (4 + 4 * f); p.gl *= 1 - g;
    static const float X[4] = {150, 400, 662, 905}, R[4] = {54, 38, 60, 42}; for (int i = 0; i < 4; i++) crystal(&p, x, y, X[i], 214 - 20 * (i & 1), R[i], i & 1 ? hex(0x5cffb0) : hex(0x38d8ff), 80 + i);
    // vines hanging from the top
    for (int i = 0; i < 26; i++) { float vx = (i + 0.2f + 0.6f * hsh(i, 1, 81)) * 1024 / 26, len = 60 + 130 * hsh(i, 2, 81), dx = x - vx - 7 * sinf(y * 0.035f + i) - 2 * sinf(y * 0.12f + i * 2); if (dx > 512) dx -= 1024; if (dx < -512) dx += 1024;
        if (y < len && fabsf(dx) < 12) { float t = y / len, d = fabsf(dx) - 1.5f; over(&p, d, (Px){16, mulc(hex(0x4a7a2a), 0.9f), 0.3f, 0}, 0.8f); float ly = fmodf(y + i * 3, 11) - 5.5f; int side = ((int)((y + i * 3) / 11)) & 1 ? 1 : -1; float a = 0.6f, qx = (dx * side - 5.5f), qy = ly - 1, rx = qx * cosf(a) - qy * sinf(a), ry = qx * sinf(a) + qy * cosf(a), lf = elli(rx, ry, 5.6f * (1.1f - 0.5f * t), 2.7f); if (lf < 0) over(&p, lf, (Px){18 + 2 * sqrtf(-lf), mulc(mixc(hex(0x5fae2f), hex(0x9fe04a), hsh(i, (int)(y / 11), 82)), 0.75f + 0.12f * -lf), 0.45f, 0}, 0.7f);
            if (y > len - 9 && hsh(i, 3, 81) > 0.45f) { float b = elli(dx, y - len + 5, 3.4f, 4.6f); if (b < 0) { p.c = mixc(hex(0x9cff6a), hex(0xffffff), 0.4f * sat(-b / 3)); p.e = 1; p.h = 20; } } } }
    // shelf mushrooms
    for (int i = 0; i < 12; i++) { float mx = (i + 0.5f * hsh(i, 1, 83)) * 1024 / 12 + 30, my = 120 + 90 * hsh(i, 2, 83), r = 8 + 9 * hsh(i, 3, 83), u = x - mx, v = y - my; float cap = v < 0 ? elli(u, v, r, r * 0.62f) : elli(u, v, r, r * 0.2f); if (cap < 0) { float up = sqrtf(sat(-cap / r)); int rim = v > -r * 0.1f; C a = i % 3 == 0 ? hex(0x40e8ff) : i % 3 == 1 ? hex(0x9dff58) : hex(0xffa24a); Px q = {16 + r * 0.5f * up, rim ? mixc(a, hex(0xffffff), 0.3f) : mulc(a, 0.55f + 0.35f * up), 0.5f, rim ? 0.95f : 0.42f}; if (!rim && circ(u + r * 0.35f, v + r * 0.28f, r * 0.13f) < 0) q.c = hex(0xf2ffe0); over(&p, cap, q, 0.7f); } }
    return p;
}

static float q_(float y) { float t = fmodf(y, 25.6f) / 25.6f; return ss(0.25f, 0.45f, t) * ss(0.75f, 0.55f, t); }
static Px wall_shrine(float x, float y) {
    const Stone *s = &STONES[SHRINE]; int bay = (int)(x / 128) & 7; float u = x - bay * 128 - 64; C gold = metal(SHRINE, x, y); char kind = "skwkskbk"[bay];
    Px p = {0, hex(0x4a1828), 0.85f, 0}; skin(&p, x, y, 511 + bay, s, 1); p.h = p.h * 0.5f + 3;
    float fr = rbox(u, y - 122, 45, 92, 4); if (fr < 0) { p.h -= 6; p.c = mulc(p.c, 0.8f); } inlay(&p, fr, 2.4f, gold, 5, 0.95f, 0); inlay(&p, fr + 7, 1.1f, gold, 1, 0.95f, 0);
    if (kind == 's') { // a horned skull with burning eyes
        float hx = fabsf(u), hr = fabsf(sqrtf((hx - 14) * (hx - 14) + (y - 84) * (y - 84)) - 25) - (6.5f - 0.10f * fmaxf(0, 100 - y)); if (hx > 14 && y < 104 && y > 52 && hr < 0) over(&p, hr, (Px){12 + 5 * sqrtf(sat(-hr / 5)) + 1.2f * sinf(y * 0.9f), mulc(hex(0x8f7a5c), 0.6f + 0.1f * -hr), 0.55f, 0}, 0.8f);
        float e, sk = skull(u, y - 126, 46, &e); if (sk < 0) { float up = sqrtf(sat(-sk / 20)); Px q = {6 + 18 * up, mulc(BONE, 0.6f + 0.42f * up + 0.1f * fb(x * .1f, y * .1f, 91, 3, 0)), 0.45f, 0}; if (e < 0) { float k = ss(0, -5, e); q.h -= 20 * k; q.c = mulc(q.c, 1 - 0.88f * k); if (e < -3.6f && y < 140) { q.c = mixc(glowc(SHRINE), hex(0xffd0a0), 0.45f * ss(-4, -8, e)); q.e = 1; } } over(&p, sk, q, 1); }
        for (int i = 0; i < 3; i++) candle(&p, x, y, x - u + (i - 1) * 26, 212, 12 + 7 * (i == 1), hex(0xffb050));
    } else if (kind == 'w') { // blood-red windows
        float g = arch(u, y, 25, 96, 200); if (g < 0) { float a = fminf(fabsf(u), fabsf(fmodf(y + fabsf(u) * 0.8f, 26) - 13)); float k = ss(0.9f, 2.2f, a) * ss(0, -2.5f, g); p = (Px){-10, mixc(hex(0x140206), mulc(mixc(hex(0xff2038), hex(0xff8a4a), vn(x * .05f, y * .05f, 92, 0)), 0.8f + 0.3f * vn(x * .15f, y * .15f, 93, 0)), k), 0.9f, 0.95f * k}; } over(&p, fabsf(g - 3) - 3.2f, mould(gold, 8, 0.95f, x, y, 94), 0.7f);
    } else if (kind == 'b') { // blood pouring from a stone mouth
        float d = fabsf(u) - 12 - 2 * fb(0.2f, y * 0.04f, 95, 2, 0); if (d < 0 && y > 74) { float fl = fb(u * 0.16f, y * 0.02f, 96, 3, 0); p = (Px){2 + 5 * sqrtf(sat(-d / 12)) + fl, mixc(hex(0x8c0416), hex(0xff3048), sat(0.4f + 0.7f * fl)), 1, 0.42f + 0.3f * fl}; } float e, sk = skull(u, y - 66, 26, &e); if (sk < 0) { float up = sqrtf(sat(-sk / 12)); Px q = {12 + 12 * up, mulc(hex(0xa88a72), 0.55f + 0.45f * up), 0.5f, 0}; if (e < 0) { q.h -= 12; q.c = hex(0x200408); } over(&p, sk, q, 0.9f); }
    } else { // velvet curtains
        float open = 10 + 30 * powf(sat((y - 60) / 150.f), 1.6f), hx = fabsf(u), d = fmaxf(hx - 44, fmaxf(open - hx - 8, fmaxf(38 - y, y - 208))); if (d < 0) { float t = (hx - open) / (46 - open + 0.1f), fo = sinf(t * 17 + y * 0.012f); Px q = {5 + 4 * fo, mulc(hex(0xc01830), 0.62f + 0.34f * fo + 0.06f * vn(x * .5f, y * .5f, 97, 0)), 0.25f, 0}; if (y > 199 || fabsf(d + 2) < 1.4f) { q.c = gold; q.gl = 0.8f; q.h += 1.5f; } over(&p, d, q, 0.8f); } float rod = fabsf(y - 38) - 3; if (hx < 48) over(&p, rod, mould(gold, 14, 0.95f, x, y, 98), 0.7f);
    }
    float vt = fabsf(sinf(y * PI / 25.6f)), ring = powf(vt, 0.45f), wing = q_(y), q = 64 - fabsf(u), w = 9 + 5.5f * ring + 2.5f * wing + (y > 208 ? (y - 208) * 0.25f : 0); if (q < w) { float up = sqrtf(sat(1 - (q / w) * (q / w))); Px k = {4 + 13 * up * ring + 3 * wing, mulc(BONE, 0.10f + 0.32f * up + 0.52f * ring + 0.08f * fb(x * 0.125f, y * 0.125f, 99, 3, 128)), 0.42f, 0}; over(&p, q - w, k, 0.8f); }
    if (y < 18) { p = mould(y > 12 ? gold : hex(0x6a2034), 17 + (y < 11 && fmodf(x, 32) < 20 ? 3 : 0), y > 12 ? 0.95f : 0.8f, x, y, 100); }
    if (y > 224) { p = mould(hex(0x54182a), 19, 0.85f, x, y, 101); inlay(&p, y - 229, 1.8f, gold, 21, 0.95f, 0); float gx = fmodf(x, 32) - 16; inlay(&p, glyph(gx, y - 243, 8, 60 + ((int)(x / 32) & 31)), 1.1f, glowc(SHRINE), 17, 0.4f, 0.9f); }
    return p;
}

// The ruins of the open lands. One builder, four hands: leaning masonry between buttresses, and in every bay something else.
static void rib(Px *p, float u, float y, float side, float lean, float s0) {
    // A great rib bone, bent up along the wall.
    float t = sat((236 - y) / 214), cx = side * (34 * sinf(t * 2.3f) + lean * t), w = 6.2f - 4.0f * t + 1.0f * sinf(y * 0.05f + s0), d = fabsf(u - cx) - w; if (y < 24) return;
    if (d < 1) { float up = sqrtf(sat(1 - (u - cx) * (u - cx) / (w * w))); over(p, d, (Px){14 + 9 * up, mulc(BONE, 0.42f + 0.56f * up + 0.08f * fb(u * 0.2f, y * 0.12f, 612, 3, 0)), 0.42f, 0}, 0.8f); }
}
static Px wall_ruin(int b, float x, float y) {
    static const char *BAYS[4] = {"arlwavlc", "cratcvar", "brnbksbn", "gkagvkgh"};
    static const unsigned TA[4] = {0x7a7060, 0x51686a, 0x968e7e, 0x4e444a}, TB[4] = {0x544d44, 0x3a4e54, 0x6c665c, 0x2f282e}, MOULD[4] = {0x8a7f6c, 0x688482, 0xa99f8a, 0x62545a};
    const Stone *s = &STONES[b]; int i = b - HEATH, bay = (int)(x / 128) & 7; float u = x - bay * 128 - 64; char kind = BAYS[i][bay]; C gc = glowc(b), trim = hex(MOULD[i]);
    Px p = blocks(x, y, 600 + b * 11, s, hex(TA[i]), hex(TB[i]), b == CINDER ? 51.2f : 32, b == CINDER ? 85.3333f : 64, 4);
    // Whole courses have slipped or fallen out.
    { int row = (int)(y / 32), col = (int)(x / 64); float k = hsh(row * 31 + col, b, 601); if (b != CINDER && k > 0.86f) { p.h -= 7; p.c = mulc(p.c, 0.62f); } }
    float heat = 0;
    if (kind == 'a' || kind == 'g') { // a tall window with fire somewhere behind it
        float d = arch(u, y, 34, 100, 206); if (d < 0) {
            float fl = fb(x * 0.045f, y * 0.03f, 602 + b, 4, 0), t = sat((y - 40) / 190 + 0.40f * fl), mull = fminf(fminf(fabsf(u) - 2.6f, fabsf(y - 128) - 2.2f), fabsf(circ(u, y - 78, 15)) - 2.2f);
            C deep = b == MIRE ? hex(0x032a30) : b == CINDER ? hex(0x4a0602) : hex(0x2a0c02);
            p = (Px){-18, mixc(deep, mixc(gc, hex(0xfff0c0), ss(0.72f, 1.1f, t) * 0.7f), ss(0.12f, 0.9f, t)), 0.2f, 0.18f + 0.72f * t};
            // Half of the tracery is broken away.
            float lost = fb(x * 0.03f, y * 0.03f, 603 + bay, 2, 0); if (mull < 0 && lost < 0.16f) p = (Px){-2 + 2 * sqrtf(-mull), mulc(trim, 0.55f), 0.4f, 0};
        }
        over(&p, fabsf(d - 5.5f) - 5.5f, mould(trim, 11 + 4 * sqrtf(sat(1 - fabsf(d - 5.5f) / 5.5f)), 0.5f, x, y, 604), 0.9f); inlay(&p, d - 13, 1.6f, mulc(trim, 0.8f), 9, 0.4f, 0);
        over(&p, rbox(u, y - 211, 45, 5, 2), mould(trim, 15, 0.5f, x, y, 605), 0.8f); heat = 1 - ss(0, 52, d);
    } else if (kind == 'l' || kind == 'n') { // a niche: lamps in the village, skulls in the white rock
        for (int k = 0; k < (kind == 'l' ? 1 : 2); k++) {
            float cy = kind == 'l' ? 142 : 100 + k * 76, w = 38, hh = kind == 'l' ? 46 : 26, d = kind == 'l' ? arch(u, y, 34, 110, 190) : rbox(u, y - cy, w, hh, 10) + 1.4f * fb(x * 0.0625f, y * 0.0625f, 606, 2, 64);
            hole(&p, d, 18, hex(0x140d08)); over(&p, fabsf(d - 4) - 4, mould(trim, 10, 0.5f, x, y, 607), 0.9f);
            if (d < 0 && kind == 'n') for (int q = 0; q < 3; q++) { float e, sx = -24 + q * 24, rr = 12.5f + 1.5f * hsh(q, k, 608), sk = skull(u - sx, y - cy - 8 + 2 * hsh(q, k, 609), rr, &e); if (sk < 0) { float up = sqrtf(sat(-sk / 6)); Px z = {-4 + 9 * up, mulc(BONE, 0.58f + 0.44f * up), 0.4f, 0}; if (e < 0) { z.h -= 6; z.c = hex(0x120a06); } over(&p, sk, z, 0.7f); } }
            if (d < 0 && kind == 'l') { // an iron lantern on a chain
                float ch = fabsf(u) - 1.3f, body = rbox(u, y - 146, 14, 19, 4), roof = fmaxf(fabsf(u) - (y - 112) * 1.3f, fmaxf(112 - y, y - 127)); if (y > 78 && y < 114) over(&p, ch, (Px){0, hex(0x2c241e), 0.6f, 0}, 0.6f);
                if (body < 0) { float bar = fminf(fabsf(fabsf(u) - 7) - 1.2f, fabsf(y - 146) - 1.2f), g = ss(26, 2, circ(u, y - 150, 0)); Px z = {2, mixc(gc, hex(0xfff2c4), g), 0.4f, 0.55f + 0.45f * g}; if (bar < 0 || body > -2.6f) z = (Px){8, hex(0x3a2e26), 0.7f, 0}; over(&p, body, z, 0.6f); } over(&p, roof, (Px){9, hex(0x3a2e26), 0.7f, 0}, 0.6f); heat = 1 - ss(4, 60, circ(u, y - 146, 14)); }
        }
    } else if (kind == 'c') { // a barred drain
        float d = arch(u, y, 40, 126, 226); if (d < 0) { float w = vn(x * 0.08f, y * 0.5f, 610, 0); p = (Px){-18, mulc(mixc(hex(0x03181a), gc, ss(120, 226, y) * (0.42f + 0.45f * w)), b == MIRE ? 1 : 0.6f), 0.7f, (b == MIRE ? 0.8f : 0.5f) * ss(116, 220, y)}; float bar = fminf(fabsf(fmodf(u + 390, 13) - 6.5f) - 2.2f, fabsf(y - 162) - 2.8f); if (bar < 0 && hsh((int)((u + 390) / 13), bay, 611) > 0.18f) p = (Px){-2 + 2 * sqrtf(-bar), mulc(hex(0x4c4c44), 0.7f + 0.4f * vn(x * .2f, y * .2f, 36, 0)), 0.5f, 0}; }
        over(&p, fabsf(d - 6) - 6, mould(trim, 11 + 3 * sqrtf(sat(1 - fabsf(d - 6) / 6)) - (fmodf(atan2f(u, 126 - y) * 5 + 40, 1.0f) < 0.12f && y < 126 ? 5 : 0), 0.5f, x, y, 613), 0.9f); if (b == MIRE) heat = 0.7f * (1 - ss(0, 40, d));
    } else if (kind == 'r' && b == CHALK) { for (int k = 0; k < 2; k++) rib(&p, u, y, k ? 1 : -1, 12, bay); rib(&p, u - 4, y, -0.35f, 4, bay + 3);
    } else if (kind == 'b') { hole(&p, elli(u, y - 150, 44, 74) + 5 * fb(x * 0.0625f, y * 0.05f, 614, 3, 64), 14, hex(0x241d18)); for (int k = 0; k < 2; k++) rib(&p, u, y, k ? 1 : -1, 6, bay); float e, sk = skull(u, y - 176, 27, &e); if (sk < 0) { float up = sqrtf(sat(-sk / 12)); Px q = {6 + 15 * up, mulc(BONE, 0.5f + 0.5f * up), 0.4f, 0}; if (e < 0) { q.h -= 14; q.c = hex(0x1a0f0a); } over(&p, sk, q, 0.9f); }
    } else if (kind == 's') { // a skull taller than a man, half sunk in the wall
        float e, sk = skull(u, y - 128, 62, &e); if (sk < 0) { float up = sqrtf(sat(-sk / 28)); Px q = {4 + 20 * up, mulc(b == CHALK ? BONE : trim, 0.52f + 0.42f * up + 0.12f * fb(x * .08f, y * .08f, 615, 4, 0)), 0.42f, 0}; if (e < 0) { float k = ss(0, -6, e); q.h -= 24 * k; q.c = mulc(q.c, 1 - 0.88f * k); if (e < -5 && y < 146) { q.c = gc; q.e = 0.85f; } } float ck = crack(u + 64, y - 60, 128, 120, 9); q.c = mulc(q.c, 1 - 0.6f * (1 - ss(0.6f, 2.4f, ck))); over(&p, sk, q, 1); }
    } else if (kind == 'k') { // spikes of rock grown through the masonry
        for (int k = 0; k < 7; k++) { float bx = -48 + k * 16 + 7 * (hsh(k, bay, 616) - 0.5f), top = 40 + 100 * hsh(k, bay, 617), le = 14 * (hsh(k, bay, 618) - 0.5f), t = (236 - y) / (236 - top), w = 11 * (1 - t), dx = u - bx - le * t, d = fmaxf(fabsf(dx) - w, top - y); if (d < 0 && t < 1) { float f = dx > w * 0.1f ? 0.55f : 1.0f; Px q = {12 + 9 * (1 - fabsf(dx) / (w + 0.1f)) + k % 3 * 2, mulc(mixc(hex(0x3c343c), hex(0x74626a), hsh(k, bay, 619)), f * (0.75f + 0.35f * t) * (0.9f + 0.4f * fb(x * .1f, y * .06f, 620, 3, 0))), 0.6f, 0}; over(&p, d, q, 0.9f); } } heat = 0.5f * ss(150, 236, y);
    } else if (kind == 'v') { // a wall split from top to bottom
        float mid = 9 * fb(3.1f, y * 0.03f, 621 + bay, 3, 0) * 2, w = 5 + 8 * fabsf(fb(7.7f, y * 0.02f, 622 + bay, 3, 0)) + 9 * ss(90, 230, y), d = fabsf(u - mid) - w; if (d < 0) { float g = ss(0, -9, d); p = (Px){-16 * g, mixc(hex(0x0a0606), gc, g * ss(20, 200, y) * (b == HEATH ? 0.35f : 0.9f)), 0.2f, g * ss(20, 200, y) * (b == HEATH ? 0.3f : 0.9f)}; } else { p.h += 4 * ss(12, 0, d); } heat = 0.7f * (1 - ss(0, 46, d));
    } else if (kind == 'h') { // fire running down out of the rock
        float w = 15 + 3 * fb(0.3f, y * 0.03f, 623, 2, 0), d = fabsf(u) - w; if (d < 0) { float fl = fb(u * 0.09f, y * 0.018f, 624, 4, 0), t = sat(0.62f + 0.55f * fl - 0.5f * ss(-6, 0, d)); p = (Px){-9 + 4 * fl, mixc(mixc(hex(0x6c0e02), hex(0xff5210), ss(0.1f, 0.55f, t)), hex(0xffd85a), ss(0.62f, 0.95f, t)), 0.3f, 0.4f + 0.6f * t}; } over(&p, fabsf(d - 6) - 6, mould(hex(0x40363c), 12, 0.4f, x, y, 625), 1); heat = 1 - ss(0, 50, d);
    } else if (kind == 'w') { // boards nailed over a doorway
        float d = arch(u, y, 38, 104, 226); hole(&p, d, 16, hex(0x100b08)); over(&p, fabsf(d - 5) - 5, mould(trim, 11, 0.5f, x, y, 626), 0.9f); if (d < -1) for (int k = 0; k < 5; k++) { float yy = y - 92 - k * 28 - u * (hsh(k, 2, 627) - 0.5f) * 0.28f, bd = fabsf(yy) - 9.5f; if (bd < 0) { float gr = fb(x * 0.03f, yy * 0.5f + k * 9, 628, 4, 0); Px q = {2 + 1.5f * gr, mulc(mixc(hex(0x6a4e34), hex(0x48341f), hsh(k, 3, 627)), 0.8f + 0.5f * gr), 0.25f, 0}; if (circ(fabsf(u) - 27, yy, 1.8f) < 0) { q.c = hex(0x221a16); q.gl = 0.8f; } over(&p, bd, q, 0.7f); } }
    } else { float k = crack(u + 64, y - 34, 128, 180, bay * 7 + b * 3), g = 1 - ss(0.8f, 3.8f, k); p.h -= 9 * g; p.c = mulc(p.c, 1 - 0.75f * g); }
    // Buttresses, stepped, narrower towards the top, with a cap stone; bones stand in for them in the white rock now and then.
    float q = 64 - fabsf(u), w = 13 + (y > 96 ? 3.5f : 0) + (y > 186 ? 4.5f : 0) + 1.2f * fb(x * 0.0625f, y * 0.0625f, 629, 2, 64); if (b == CINDER) w += 3 * fabsf(fb(x * 0.0625f, y * 0.04f, 630, 3, 64));
    if (q < w) { Px k = blocks(x + 64, y, 640 + b, s, mixc(hex(TA[i]), trim, 0.6f), hex(TA[i]), 32, 64, 12); k.h += 9 + (y > 96 ? 2 : 0) + (y > 186 ? 2.5f : 0); float ed = ss(w, w - 5, q); k.h = mixf(p.h, k.h, ed); over(&p, q - w, k, 0.8f); }
    for (int k = 0; k < 2; k++) { float yy = y - (k ? 186 : 96), ww = w + 4; if (q < ww && fabsf(yy) < 5) { Px z = mould(trim, 26 + 3 * k - fabsf(yy) * 0.4f, 0.5f, x, y, 631); over(&p, fmaxf(q - ww, fabsf(yy) - 5), z, 0.8f); } }
    if (y < 20) { Px k = mould(trim, 17 - fabsf(y - 9) * 0.3f, 0.45f, x, y, 632); float j = fabsf(fmodf(x + 20, 51.2f) - 25.6f); if (j < 1.4f) { k.h -= 5; k.c = mulc(k.c, 0.4f); } if (hsh((int)((x + 20) / 51.2f) % 20, b, 633) > 0.74f) { k.h -= 9; k.c = mulc(k.c, 0.5f); } p = k; }
    if (y > 228) { Px k = mould(mulc(trim, 0.82f), 18, 0.5f, x, y, 634); float j = fabsf(fmodf(x, 64) - 32); if (j < 1.4f) { k.h -= 5; k.c = mulc(k.c, 0.4f); } p = k; }
    // Fire in the cracks of the burning rock.
    if (b == CINDER && kind != 'h' && kind != 'g') { float k = crack(u + 64, y - 30, 128, 190, bay * 3 + 71) + 1.3f * fb(x * .1f, y * .1f, 635, 2, 0), hot = 1 - ss(0.2f, 3.0f, k); if (p.h < 14) { p.c = mixc(p.c, mixc(hex(0xa81a04), hex(0xffa83a), hot * hot), ss(0.05f, 0.6f, hot)); p.e = fmaxf(p.e, hot); p.h -= 5 * hot; heat = fmaxf(heat, 0.6f * (1 - ss(0, 16, k))); } }
    if (p.e < 0.25f) p.c = addc(p.c, gc, 0.20f * heat * heat);
    // What grows on it: withered ivy on the heath, weed and slime in the marsh, a little lichen on the chalk, soot on the rest.
    float id, n = fb(x * 0.03125f, y * 0.02f, 636 + b, 4, 32), f = leaf(x * 0.28125f, y * 0.28f, 637, 288, &id), drip = ss(0.35f, 0.75f, fb(x * 0.0625f, y * 0.006f, 638, 3, 64)) * ss(220, 30, y), damp = ss(150, 236, y);
    if (p.e < 0.3f) {
        float reach = b == HEATH ? 0.52f : b == MIRE ? 0.72f : 0.10f, top = ss(0.05f, 0.5f, n * 1.1f + reach - y / 110.f + 0.25f * f); C lf = b == HEATH ? mixc(hex(0x6e5a22), hex(0x8a4420), id) : b == MIRE ? mixc(hex(0x2f5a44), hex(0x4a6a34), id) : hex(0x6a6a48);
        if (b != CINDER) { p.c = mixc(p.c, mulc(lf, 0.40f + 0.85f * f), top * 0.92f); p.h += 5 * top * f; p.gl = mixf(p.gl, 0.1f, top); }
        p.c = mulc(p.c, 1 - 0.40f * drip); p.gl = mixf(p.gl, 0.9f, drip * (b == MIRE ? 0.8f : 0.3f)); p.c = mixc(p.c, mulc(b == MIRE ? hex(0x16302a) : hex(0x16120e), 1), 0.45f * damp * sat(0.6f + n));
        if (b == MIRE) { float al = ss(0.45f, 0.7f, fb(x * 0.03125f, y * 0.03125f, 639, 3, 32)) * ss(130, 235, y) * ss(0.5f, 0.75f, f); p.c = mixc(p.c, hex(0x38f0d0), al * 0.7f); p.e = fmaxf(p.e, al * 0.6f); }
    }
    // Roots hanging from the top.
    if (b == HEATH || b == MIRE) for (int k = 0; k < 18; k++) { float vx = (k + 0.2f + 0.6f * hsh(k, b, 641)) * 1024 / 18, len = 50 + 150 * hsh(k, b, 642) * hsh(k, b, 643), dx = x - vx - 9 * sinf(y * 0.04f + k) - 3 * sinf(y * 0.11f + k * 2), t = y / len; if (dx > 512) dx -= 1024; if (dx < -512) dx += 1024; float rw = 3.2f * (1 - t); if (t < 1 && fabsf(dx) < rw + 1) over(&p, fabsf(dx) - rw, (Px){22, mulc(b == HEATH ? hex(0x5a4630) : hex(0x46513c), 0.6f + 0.5f * (dx < 0)), 0.25f, 0}, 0.8f); }
    return p;
}
static Px wall(int b, float x, float y) { if (b >= HEATH) return wall_ruin(b, x, y); switch (b) { case HALL: return wall_hall(x, y); case CRYPT: return wall_crypt(x, y); case FORGE: return wall_forge(x, y); case GROTTO: return wall_grotto(x, y); default: return wall_shrine(x, y); } }

// The coping along the top of every wall, 32 px deep.
static Px cap(int b, float x, float y) {
    static const unsigned A[REGIONS] = {0x9a86c8, 0x7fb0a0, 0x857478, 0x7f945f, 0x8a3044, 0x8a7f6c, 0x6a8684, 0xa39a86, 0x5c5056}; const Stone *s = &STONES[b]; C a = hex(A[b]);
    if (b == GROTTO) { float id, n = fb(x / 64, y / 32, 121, 4, 16), f = leaf(x * 0.28125f, y * 0.28f, 122, 288, &id), g = ss(-0.1f, 0.45f, fb(x / 32, y / 32, 123, 3, 32) + 0.2f); Px p = {8 + 7 * n - fabsf(y - 15) * 0.4f, mulc(a, 0.8f + 0.4f * n), 0.3f, 0}; p.c = mixc(p.c, mulc(hex(0x4f9a35), 0.36f + 0.85f * f), g); p.h += 5 * g * f; return p; }
    float bw = b == FORGE ? 128 : 64, lx = fmodf(x, bw) - bw / 2, d = -rbox(lx, y - 16, bw / 2 - 1.2f, 15, 3) + s->wob * 0.5f * fb(x / 16, y / 16, 124, 2, 64); int sd = (int)(x / bw) * 7 + b;
    Px p = {9, mulc(a, 0.85f + 0.3f * hsh(sd, 1, 3)), s->gloss, 0}; skin(&p, x, y, sd + 900, s, 0.8f); float bev = ss(0, 5, d); p.h *= bev; p.c = mixc(s->joint, p.c, bev);
    if (b == HALL || b == SHRINE) inlay(&p, y - 24, 1.8f, metal(b, x, y), 11, 0.95f, 0); if (b == FORGE) { float rv = circ(fabsf(lx) - 52, y - 16, 3); if (rv < 0) { p.h += 3; p.c = hex(0xb0a29c); p.gl = 0.9f; } }
    if (b == HEATH || b == MIRE) { float id, f = leaf(x * 0.28125f, y * 0.28f, 127, 288, &id), g = ss(0.05f, 0.5f, fb(x / 32, y / 32, 128, 3, 32) + 0.1f); p.c = mixc(p.c, mulc(b == HEATH ? mixc(hex(0x6e5a22), hex(0x5a6428), id) : hex(0x3a6248), 0.42f + 0.8f * f), g); p.h += 4 * g * f; p.gl *= 1 - g; }
    if (b == CRYPT) { float id, f = leaf(x * 0.28125f, y * 0.28f, 125, 288, &id), g = ss(0.1f, 0.6f, fb(x / 32, y / 32, 126, 3, 32) + 0.1f); p.c = mixc(p.c, mulc(hex(0x3f9c74), 0.42f + 0.75f * f), g); p.h += 3 * g; p.gl *= 1 - g; }
    return p;
}

// A runner for corridors and halls, 96 px deep, repeating along x.
static Px runner(int b, float x, float y) {
    float v = y - 48, k = fabsf(v); C gold = metal(b, x, y);
    if (b == HALL || b == SHRINE) {
        C c = b == HALL ? hex(0x7a1f8a) : hex(0xa8142a), dk = mulc(c, 0.5f); float we = vn(x * 0.9f, y * 0.25f, 131, 0) * 0.5f + vn(x * 0.25f, y * 0.9f, 132, 0) * 0.5f, u = fmodf(x, 64) - 32;
        Px p = {5 + we * 1.2f, mulc(k > 34 ? dk : c, 0.78f + 0.4f * we), 0.12f, 0}; float dia = fabsf(u) * 0.8f + fabsf(v) - 20; if (fabsf(k - 36) < 1.8f || fabsf(k - 44) < 1.3f || fabsf(dia) < 1.6f) { p.c = mulc(gold, 0.8f + 0.3f * we); p.gl = 0.55f; p.h += 0.8f; } if (dia < -8) p.c = mulc(b == HALL ? hex(0xe8b84a) : hex(0xffd9a0), 0.6f + 0.3f * we); if (k > 46.5f) { p.h = 1; p.c = mulc(p.c, 0.4f); } float wear = ss(0.35f, 0.8f, fb(x / 64, y / 64, 133, 3, 16)); p.c = mixc(p.c, mulc(p.c, 0.62f), wear); return p;
    }
    if (b == FORGE) { float a = fmodf(x + y, 16) - 8, c = fmodf(x - y + 1024, 16) - 8, rod = fminf(fabsf(a), fabsf(c)) - 2.2f; Px p = {-10, mulc(mixc(hex(0xb82a06), hex(0xffa030), vn(x * 0.03125f, y * 0.05f, 134, 32)), 0.9f), 0.1f, 0.6f}; if (rod < 0) p = (Px){2 + 1.5f * sqrtf(-rod), mulc(hex(0x7c7074), 0.8f + 0.3f * vn(x * .25f, y * .25f, 135, 0)), 0.7f, 0}; if (k > 38) { p = mould(hex(0x83767a), 5, 0.7f, x, y, 136); float rv = circ(fmodf(x, 32) - 16, k - 43, 2.6f); if (rv < 0) { p.h += 3; p.c = hex(0xb9aaa4); } } return p; }
    if (b == GROTTO) { float px = fmodf(x, 42.6667f) - 21.3f; int i = (int)(x / 42.6667f); float d = -rbox(px, v, 18.5f, 42 - 5 * hsh(i, 1, 137), 4) + 1.5f * fb(x / 32, y / 32, 138, 2, 32), gr = fb(x / 8 + i * 9, y / 64, 139, 4, 0); Px p = {4, mulc(mixc(hex(0x8a6238), hex(0x6a4a30), hsh(i, 2, 137)), 0.9f + 0.3f * gr), 0.3f, 0}; p.h += 1.2f * gr; float id, lf = leaf(x * 0.28125f, y * 0.28f, 140, 288, &id); Px q = {-5 + 4 * lf, mulc(hex(0x4c9238), 0.34f + 0.75f * lf), 0.05f, 0}; float t = ss(0, 4, d); p.h = mixf(q.h, p.h, t); p.c = mixc(q.c, p.c, t); if (k > 24 && k < 30 && circ(fabsf(px) - 10, k - 27, 2) < 0) { p.c = hex(0x3a3030); p.gl = 0.8f; p.h += 1; } return p; }
    if (b >= HEATH) { // a road of worn stones, its edges lost in the ground
        Stone s = STONES[b]; s.grown *= 1.2f; int i = (int)(x / 128); Px p = slab(fmodf(x, 128), y + 16, 1700 + b * 20 + i, (i * 3 + 3) % 7, &s, mixc(s.a, s.vein, 0.40f), mixc(s.a, s.vein, 0.16f), i % 3 == 1 ? 0.6f : 0); p.e = b == CINDER ? p.e : 0; return p;
    }
    Stone s = STONES[CRYPT]; s.grown = 0.3f; Px p = slab(fmodf(x, 128), y + 16, 1500 + (int)(x / 128), (int)(x / 128) & 1 ? 0 : 1, &s, hex(0x86bcc0), hex(0x6a9cab), 0); inlay(&p, k - 40, 2.4f, gold, 2, 0.8f, 0); return p;
}

// The great circle at the heart of a room, 384 px across, on the same slabs as the floor around it.
static Px medal(int b, float x, float y) {
    int cx = (int)(x / 128), cy = (int)(y / 128); Px p = floor_tile(b, (cx * 5 + cy * 3) % 12, fmodf(x, 128), fmodf(y, 128)); const Stone *s = &STONES[b]; float u = x - 192, v = y - 192, l = sqrtf(u * u + v * v), a = atan2f(u, -v); C gold = metal(b, x, y), gc = glowc(b);
    if (l < 184) {
        Stone t = *s; t.grown *= 0.35f; int ring = l < 62 ? 0 : l < 118 ? 1 : 2; float n = ring == 0 ? 1 : ring == 1 ? 14 : 24, sec = fmodf((a + PI) / (2 * PI) * n, 1), dj = ring ? fminf(sec, 1 - sec) * 2 * PI * l / n : 99; int id = ring * 40 + (int)((a + PI) / (2 * PI) * n);
        C ca = ring == 1 ? mixc(s->a, s->vein, 0.34f) : ring == 0 ? mixc(s->b, s->joint, 0.4f) : mixc(s->b, s->joint, 0.22f); p = (Px){3, mulc(ca, 0.86f + 0.3f * hsh(id, b, 5)), s->gloss, 0}; skin(&p, x, y, 700 + id + b * 50, &t, 1); float bv = ss(0.4f, 3.4f, dj); p.h *= bv; p.c = mixc(s->joint, p.c, bv);
        inlay(&p, l - 180, 4, gold, 3.4f, 0.95f, 0); inlay(&p, l - 118, 3.2f, gold, 3, 0.95f, 0); inlay(&p, l - 62, 3.2f, gold, 3, 0.95f, 0); inlay(&p, l - 172, 1.2f, gold, 2, 0.95f, 0); inlay(&p, l - 126, 1.2f, gold, 2, 0.95f, 0);
        if (b >= HEATH) { inlay(&p, l - 149, 2.2f, gc, -2, 0.3f, 0.9f); inlay(&p, l - 90, 2.0f, gold, 2, 0.8f, 0); inlay(&p, l - 34, 2.6f, gc, -2, 0.3f, 1); }
        else for (int i = 0; i < 24; i++) { float q = (i + 0.5f) * 2 * PI / 24 - PI, gx = u * cosf(q) + v * sinf(q), gy = v * cosf(q) - u * sinf(q) + 149; if (fabsf(gx) < 16 && fabsf(gy) < 20) inlay(&p, glyph(gx, gy, 13, b * 31 + i), 1.9f, mixc(gc, hex(0xffffff), 0.2f), -2, 0.3f, 1); }
        if (b == HALL || b == SHRINE) { int m = b == HALL ? 8 : 7, st = 3; float d = 99; for (int i = 0; i < m; i++) { float q0 = i * 2 * PI / m, q1 = (i + st) * 2 * PI / m; d = fminf(d, seg(u, v, 114 * sinf(q0), -114 * cosf(q0), 114 * sinf(q1), -114 * cosf(q1))); } inlay(&p, d, 2.4f, gold, 2.6f, 0.95f, 0); inlay(&p, d, 0.9f, gc, 1, 0.4f, 0.9f); }
        if (b == FORGE) { float d = fabsf(star(u, v, 112, 12, 0.70f)); inlay(&p, d, 3.2f, mixc(hex(0xff6a10), hex(0xffd860), 1 - ss(0, 2.4f, d)), -4, 0.1f, 1); }
        if (b == CRYPT) for (int i = 0; i < 7; i++) { float q = i * 2 * PI / 7, gx = u * cosf(q) + v * sinf(q), gy = v * cosf(q) - u * sinf(q) + 90, e, sk = skull(gx, gy, 19, &e); if (sk < 0) { float up = sqrtf(sat(-sk / 8)); p.h = 3 + 7 * up; p.c = mulc(BONE, 0.6f + 0.4f * up); p.gl = 0.4f; if (e < 0) { p.h -= 5; p.c = e < -1.2f ? gc : hex(0x0c2020); p.e = e < -1.2f ? 1 : 0; } } }
        if (b == GROTTO) { float sp = fabsf(fmodf(a / (2 * PI) * 5 + l * 0.022f + 10, 1) - 0.5f) * 2 * PI * l / 5; if (l > 64 && l < 116) inlay(&p, sp, 3.2f, mixc(hex(0x4dffc0), hex(0xd8ff7a), l / 116), -1, 0.3f, 0.95f); }
        // the centre: an eye, a skull, a gear, a leaf ring or a drop
        if (l < 60) {
            if (b == HALL) { float e = fmaxf(circ(u, v - 26, 50), circ(u, v + 26, 50)); inlay(&p, e, 2.6f, gold, 3, 0.95f, 0); if (e < 0) { inlay(&p, l - 15, 3, gc, 1, 0.4f, 1); if (l < 9) { p.c = mixc(gc, hex(0xffffff), 0.6f); p.e = 1; } } for (int i = 0; i < 12; i++) { float q = i * PI / 6 + 0.26f; if (fabsf(cosf(q)) > 0.3f) inlay(&p, seg(u, v, 34 * sinf(q), -34 * cosf(q), 50 * sinf(q), -50 * cosf(q)), 1.6f, gold, 2, 0.95f, 0); } }
            if (b == CRYPT) { float e, sk = skull(u, v + 3, 46, &e); if (sk < 0) { float up = sqrtf(sat(-sk / 18)); p.h = 4 + 12 * up; p.c = mulc(BONE, 0.62f + 0.38f * up); p.gl = 0.45f; if (e < 0) { p.h -= 10; p.c = e < -3 && v < 18 ? gc : hex(0x0c2020); p.e = e < -3 && v < 18 ? 1 : 0; } } }
            if (b == FORGE) { float t = 40 + 6 * cl(cosf(a * 12) * 3, -1, 1), d = l - t; if (d < 0) { p = mould(hex(0xa8743c), 9 + (l > 28 ? 3 : 0), 0.85f, x, y, 160); if (l < 20) { p.c = mixc(hex(0xff5a08), hex(0xffe88a), 1 - l / 20); p.e = 1; p.h = -2; } } }
            if (b == GROTTO) for (int i = 0; i < 9; i++) { float q = i * 2 * PI / 9, gx = u * cosf(q) + v * sinf(q), gy = v * cosf(q) - u * sinf(q) + 32, d = elli(gx, gy, 9, 21); if (d < 0) { p.h = 3 + 4 * sqrtf(sat(-d / 9)); p.c = mulc(mixc(hex(0x4fb84a), hex(0xc4f06a), -gy / 60 + 0.3f), fabsf(gx) < 1.2f ? 0.6f : 1); p.gl = 0.6f; p.e = fabsf(gx) < 1.2f ? 0.7f : 0.05f; } }
            if (b == GROTTO && l < 12) { p.c = mixc(hex(0x6affc8), hex(0xffffff), 1 - l / 12); p.e = 1; }
            if (b == SHRINE) { float d = v < 6 ? fmaxf(circ(u - 32, v - 8, 52), circ(u + 32, v - 8, 52)) : circ(u, v - 8, 20); d = v < 8 ? fmaxf(fabsf(u) - 20 * powf(sat((v + 46) / 54.f), 0.8f), -v - 46) : circ(u, v - 8, 20); inlay(&p, d, 2.6f, gold, 3, 0.95f, 0); if (d < -4) { p.c = mixc(hex(0xc00820), hex(0xff7a6a), 0.7f * sat(1 - circ(u + 6, v, 8) / 18 - 0.4f)); p.e = 0.75f; p.gl = 1; p.h = 5 + 4 * sqrtf(sat(-d / 16)); } }
        }
        float ed = ss(184, 181, l); p.h *= ed;
    }
    return p;
}

// --- putting an atlas together ---
typedef Px (*Paint)(int b, int slot, float x, float y);
static Px pw(int b, int s, float x, float y) { (void)s; return wall(b, x, y); }
static Px pc(int b, int s, float x, float y) { (void)s; return cap(b, x, y); }
static Px pr(int b, int s, float x, float y) { (void)s; return runner(b, x, y); }
static Px pm(int b, int s, float x, float y) { (void)s; return medal(b, x, y); }

static unsigned char RGB[W * W * 3], NRM[W * W * 3], GLO[W * W];

static void blur(const float *in, float *out, float *tmp, int w, int h, int r, int wrap) {
#pragma omp parallel for
    for (int y = 0; y < h; y++) { float t = 0; const float *p = in + y * w; for (int i = -r; i <= r; i++) t += p[wrap ? (i + w) % w : i < 0 ? 0 : i]; for (int x = 0; x < w; x++) { tmp[y * w + x] = t / (2 * r + 1); int a = x + r + 1, b = x - r; t += p[a >= w ? (wrap ? a - w : w - 1) : a] - p[b < 0 ? (wrap ? b + w : 0) : b]; } }
#pragma omp parallel for
    for (int x = 0; x < w; x++) { float t = 0; for (int i = -r; i <= r; i++) t += tmp[(i < 0 ? 0 : i >= h ? h - 1 : i) * w + x]; for (int y = 0; y < h; y++) { out[y * w + x] = t / (2 * r + 1); int a = y + r + 1, b = y - r; t += tmp[(a >= h ? h - 1 : a) * w + x] - tmp[(b < 0 ? 0 : b) * w + x]; } }
}

static void region(Paint f, int b, int slot, int x0, int y0, int w0, int h0, int wrap, float relief) {
    int w = w0 * SS, h = h0 * SS; Px *p = malloc(sizeof(Px) * w * h); float *H = malloc(4 * w * h), *B[3], *T = malloc(4 * w * h);
#pragma omp parallel for schedule(dynamic, 8)
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) p[y * w + x] = f(b, slot, (x + 0.5f) / SS, (y + 0.5f) / SS);
    for (int i = 0; i < w * h; i++) H[i] = p[i].h;
    static const int R[3] = {2, 7, 22}; for (int i = 0; i < 3; i++) { B[i] = malloc(4 * w * h); blur(H, B[i], T, w, h, R[i], wrap); memcpy(T, B[i], 4 * w * h); float *t2 = malloc(4 * w * h); blur(T, B[i], t2, w, h, R[i], wrap); free(t2); }
#pragma omp parallel for
    for (int y = 0; y < h0; y++) for (int x = 0; x < w0; x++) {
        float r = 0, g = 0, bl = 0, nx = 0, ny = 0, gl = 0, e = 0;
        for (int j = 0; j < SS; j++) for (int i = 0; i < SS; i++) {
            int X = x * SS + i, Y = y * SS + j, k = Y * w + X; Px q = p[k];
            int xa = X ? X - 1 : wrap ? w - 1 : 0, xb = X < w - 1 ? X + 1 : wrap ? 0 : w - 1, ya = Y ? Y - 1 : 0, yb = Y < h - 1 ? Y + 1 : h - 1;
            float dx = (H[Y * w + xb] - H[Y * w + xa]) * 0.5f * SS * relief, dy = (H[yb * w + X] - H[ya * w + X]) * 0.5f * SS * relief, il = 1 / sqrtf(dx * dx + dy * dy + 1);
            nx += -dx * il; ny += -dy * il;
            float oc = 0.055f * fmaxf(B[0][k] - H[k], 0) + 0.055f * fmaxf(B[1][k] - H[k], 0) + 0.040f * fmaxf(B[2][k] - H[k], 0), edge = sat((H[k] - B[0][k]) * 0.16f) * 0.55f + sat((H[k] - B[1][k]) * 0.05f) * 0.35f;
            float ao = 1 / (1 + 2.6f * oc); ao = mixf(ao, 1, sat(q.e * 1.4f)); float up = 1 + edge * (1 - sat(q.e * 2));
            r += q.c.r * ao * up; g += q.c.g * ao * up; bl += q.c.b * ao * up; gl += q.gl * mixf(1, ao, 0.6f); e += q.e;
        }
        float n = SS * SS; int o = (y0 + y) * W + x0 + x; unsigned char *c = RGB + o * 3, *m = NRM + o * 3;
        c[0] = 255 * sat(r / n) + 0.5f; c[1] = 255 * sat(g / n) + 0.5f; c[2] = 255 * sat(bl / n) + 0.5f; m[0] = 127.5f + 127.5f * cl(nx / n, -1, 1); m[1] = 127.5f + 127.5f * cl(ny / n, -1, 1); m[2] = 255 * sat(gl / n); GLO[o] = 255 * sat(e / n);
    }
    free(p); free(H); free(T); for (int i = 0; i < 3; i++) free(B[i]);
}

int main(int n, char **v) {
    setup(); char f[512];
    for (int b = 0; b < REGIONS; b++) {
        if (n > 2 && strcmp(v[2], NAME[b])) continue;
        region(pw, b, 0, 0, 0, 1024, 256, 1, 0.42f); region(pc, b, 0, 0, 256, 1024, 32, 1, 0.4f); region(pr, b, 0, 0, 288, 1024, 96, 1, 0.45f);
        for (int i = 0; i < 16; i++) region(floor_tile, b, i, i % 8 * 128, 384 + i / 8 * 128, 128, 128, 0, 0.5f);
        region(pm, b, 0, 0, 640, 384, 384, 0, 0.5f); for (int i = 0; i < 15; i++) region(floor_tile, b, 16 + i, 384 + i % 5 * 128, 640 + i / 5 * 128, 128, 128, 0, 0.5f);
        snprintf(f, 512, "%s/%s.rgb", v[1], NAME[b]); FILE *o = fopen(f, "wb"); fwrite(RGB, 1, sizeof RGB, o); fclose(o);
        snprintf(f, 512, "%s/%s.nrm", v[1], NAME[b]); o = fopen(f, "wb"); fwrite(NRM, 1, sizeof NRM, o); fclose(o);
        snprintf(f, 512, "%s/%s.glo", v[1], NAME[b]); o = fopen(f, "wb"); fwrite(GLO, 1, sizeof GLO, o); fclose(o); printf("%s\n", NAME[b]);
    }
}
