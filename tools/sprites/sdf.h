// A small signed-distance-field renderer for Hellrift's original characters.
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct { float x, y, z; } V;
static inline V v(float x, float y, float z) { V r = {x, y, z}; return r; }
static inline V add(V a, V b) { return v(a.x+b.x, a.y+b.y, a.z+b.z); }
static inline V sub(V a, V b) { return v(a.x-b.x, a.y-b.y, a.z-b.z); }
static inline V mul(V a, float k) { return v(a.x*k, a.y*k, a.z*k); }
static inline V had(V a, V b) { return v(a.x*b.x, a.y*b.y, a.z*b.z); }
static inline float dot(V a, V b) { return a.x*b.x + a.y*b.y + a.z*b.z; }
static inline V cross(V a, V b) { return v(a.y*b.z-a.z*b.y, a.z*b.x-a.x*b.z, a.x*b.y-a.y*b.x); }
static inline float len(V a) { return sqrtf(dot(a, a)); }
static inline V norm(V a) { return mul(a, 1.0f / (len(a) + 1e-9f)); }
static inline V lerp(V a, V b, float t) { return add(a, mul(sub(b, a), t)); }
static inline float mixf(float a, float b, float t) { return a + (b - a) * t; }
static inline float cl(float x, float a, float b) { return x < a ? a : x > b ? b : x; }
static inline float ss(float x) { x = cl(x, 0, 1); return x*x*(3-2*x); }
#define PI 3.14159265f

enum { SKIN, HIDE, CLOTH, LEATHER, STEEL, BONEM, FUR, WOOD, GLOW, STONE };
// `tag` says which part of a hero's look a surface belongs to, for the colour masks.
enum { FIXED, OUTFIT, SKINT, HAIRT, METALT, TRIMT, LININGT, HIDET };
static int mask_pass;
typedef struct { V col; int kind; int tag; } Mat;
enum { CONE, ELL, BOX, CYL, SLAB, SKIRT, BLADE, TORUS };
typedef struct {
    int t; V a, X, Y, Z;      // origin and local axes
    float p[6]; float k;      // shape numbers, blend radius
    Mat m; float br; V bc;    // bounding sphere
} Prim;
static Prim P[256]; static int NP;

static void axes(Prim *q, V y, V hint) {
    q->Y = norm(y); V x = cross(q->Y, hint);
    if (len(x) < 1e-3f) x = cross(q->Y, v(0.3f, 0.1f, 1));
    q->X = norm(x); q->Z = cross(q->X, q->Y);
}
static Prim *newp(int t, V a, Mat m) { Prim *q = &P[NP++]; memset(q, 0, sizeof *q); q->t = t; q->a = a; q->m = m; q->k = 0; return q; }
// Tapered limb from a to b.
static Prim *cone(V a, V b, float r1, float r2, Mat m) {
    Prim *q = newp(CONE, a, m); V d = sub(b, a); axes(q, d, v(0, 0, 1));
    q->p[0] = len(d); q->p[1] = r1; q->p[2] = r2;
    q->bc = lerp(a, b, .5f); q->br = q->p[0]/2 + fmaxf(r1, r2); return q;
}
static Prim *ell(V c, V up, V fwd, float rx, float ry, float rz, Mat m) {
    Prim *q = newp(ELL, c, m); q->Y = norm(up); q->X = norm(cross(q->Y, fwd)); q->Z = cross(q->X, q->Y);
    q->p[0] = rx; q->p[1] = ry; q->p[2] = rz; q->bc = c; q->br = fmaxf(rx, fmaxf(ry, rz)); return q;
}
static Prim *box(V c, V up, V fwd, float hx, float hy, float hz, float r, Mat m) {
    Prim *q = ell(c, up, fwd, hx, hy, hz, m); q->t = BOX; q->p[3] = r; q->br = sqrtf(hx*hx+hy*hy+hz*hz); return q;
}
static Prim *cyl(V c, V axis, float r, float h, float rnd, Mat m) {
    Prim *q = newp(CYL, c, m); axes(q, axis, v(0, 0, 1)); q->p[0] = r; q->p[1] = h; q->p[2] = rnd;
    q->bc = c; q->br = sqrtf(r*r+h*h); return q;
}
static Prim *torus(V c, V axis, float R, float r, Mat m) {
    Prim *q = cyl(c, axis, R, r, 0, m); q->t = TORUS; q->p[1] = r; q->br = R + r; return q;
}
// A hanging sheet of cloth: from the top edge at a, down along d.
static Prim *slab(V a, V d, V fwd, float w1, float w2, float curve, float fold, float phase, Mat m) {
    Prim *q = newp(SLAB, a, m); q->p[0] = len(d); q->Y = norm(d); q->X = norm(cross(fwd, q->Y)); q->Z = cross(q->X, q->Y);
    q->p[1] = w1; q->p[2] = w2; q->p[3] = curve; q->p[4] = fold; q->p[5] = phase;
    q->bc = add(a, mul(d, .5f)); q->br = q->p[0]/2 + fmaxf(w1, w2) + curve + .05f; return q;
}
// Robe or kilt: a folded cone from a (top) to b (bottom).
static Prim *skirt(V a, V b, float r1, float r2, float fold, int n, float flat, float phase, Mat m) {
    Prim *q = newp(SKIRT, a, m); V d = sub(b, a); q->Y = norm(d); q->X = norm(cross(q->Y, v(0, 0, 1))); q->Z = cross(q->X, q->Y);
    q->p[0] = len(d); q->p[1] = r1; q->p[2] = r2; q->p[3] = fold; q->p[4] = n; q->p[5] = phase; q->k = 0;
    q->m = m; q->X = mul(q->X, 1); (void)flat;
    q->bc = lerp(a, b, .5f); q->br = q->p[0]/2 + r2 + fold + .03f; return q;
}
// Axe or cleaver head: a thin crescent. Y = edge direction, X = across the haft, Z = thin.
static Prim *blade(V c, V out, V along, float R, float thick, float bite, Mat m) {
    Prim *q = newp(BLADE, c, m); q->Y = norm(out); q->Z = norm(cross(along, out)); q->X = cross(q->Y, q->Z);
    q->p[0] = R; q->p[1] = thick; q->p[2] = bite; q->bc = c; q->br = R; return q;
}
static inline float prim(const Prim *q, V w, V *lp) {
    V d = sub(w, q->a); V p = v(dot(d, q->X), dot(d, q->Y), dot(d, q->Z)); *lp = p;
    switch (q->t) {
    case CONE: {
        float h = q->p[0], r1 = q->p[1], r2 = q->p[2];
        float t = cl(p.y / (h + 1e-6f), 0, 1);
        return sqrtf(p.x*p.x + p.z*p.z + (p.y - t*h)*(p.y - t*h)) - mixf(r1, r2, t);
    }
    case ELL: {
        V a = v(p.x/q->p[0], p.y/q->p[1], p.z/q->p[2]); float k0 = len(a);
        V b = v(a.x/q->p[0], a.y/q->p[1], a.z/q->p[2]); float k1 = len(b);
        return k0 < 1e-4f ? -fminf(q->p[0], q->p[1]) : k0*(k0 - 1)/k1;
    }
    case BOX: {
        float r = q->p[3]; V a = v(fabsf(p.x)-q->p[0]+r, fabsf(p.y)-q->p[1]+r, fabsf(p.z)-q->p[2]+r);
        V m = v(fmaxf(a.x,0), fmaxf(a.y,0), fmaxf(a.z,0));
        return len(m) + fminf(fmaxf(a.x, fmaxf(a.y, a.z)), 0) - r;
    }
    case CYL: {
        float a = sqrtf(p.x*p.x+p.z*p.z) - q->p[0] + q->p[2], b = fabsf(p.y) - q->p[1] + q->p[2];
        return fminf(fmaxf(a, b), 0) + sqrtf(fmaxf(a,0)*fmaxf(a,0)+fmaxf(b,0)*fmaxf(b,0)) - q->p[2];
    }
    case TORUS: { float a = sqrtf(p.x*p.x+p.z*p.z) - q->p[0]; return sqrtf(a*a+p.y*p.y) - q->p[1]; }
    case SLAB: {
        float t = cl(p.y/q->p[0], 0, 1), hw = mixf(q->p[1], q->p[2], t), u = p.x/hw;
        float w = p.z + q->p[3]*u*u*(1-.35f*t) - q->p[4]*(.3f+t)*sinf(u*7 + q->p[5]);
        float hem = .025f*sinf(u*9+q->p[5]);
        float a = fabsf(p.x)-hw, b = fabsf(p.y-(q->p[0])/2)-(q->p[0])/2+hem, c = fabsf(w)-.006f;
        V m = v(fmaxf(a,0), fmaxf(b,0), fmaxf(c,0));
        return (len(m) + fminf(fmaxf(a, fmaxf(b, c)), 0) - .010f) * .62f;
    }
    case SKIRT: {
        float t = cl(p.y/q->p[0], 0, 1), an = atan2f(p.z, p.x);
        float R = mixf(q->p[1], q->p[2], powf(t, .8f)) + q->p[3]*t*(sinf(an*q->p[4]+q->p[5]) + .4f*sinf(an*(q->p[4]*2-1)+1.3f));
        float a = sqrtf(p.x*p.x+p.z*p.z*1.25f) - R, b = fabsf(p.y-q->p[0]/2) - q->p[0]/2;
        return (fminf(fmaxf(a,b),0) + sqrtf(fmaxf(a,0)*fmaxf(a,0)+fmaxf(b,0)*fmaxf(b,0)) - .008f) * .65f;
    }
    default: { // BLADE
        float R = q->p[0], r = sqrtf(p.x*p.x+p.y*p.y);
        float th = q->p[1]*cl((R-r)/(R*.45f), .08f, 1);
        float d1 = fmaxf(r-R, fabsf(p.z)-th);
        // two bites leave a crescent joined to the haft
        float b1 = q->p[2]*R - sqrtf((fabsf(p.x)-R*.95f)*(fabsf(p.x)-R*.95f) + (p.y+R*.55f)*(p.y+R*.55f));
        return fmaxf(d1, b1)*.8f;
    }}
}
static float hashf(int x, int y, int z) { unsigned h = x*374761393u + y*668265263u + z*2147483647u; h = (h^(h>>13))*1274126177u; return ((h^(h>>16))&0xffff)/65535.f; }
static float noise(V p) {
    int x = floorf(p.x), y = floorf(p.y), z = floorf(p.z); float a = p.x-x, b = p.y-y, c = p.z-z;
    a = a*a*(3-2*a); b = b*b*(3-2*b); c = c*c*(3-2*c);
    #define H(i,j,k) hashf(x+i,y+j,z+k)
    return mixf(mixf(mixf(H(0,0,0),H(1,0,0),a),mixf(H(0,1,0),H(1,1,0),a),b),mixf(mixf(H(0,0,1),H(1,0,1),a),mixf(H(0,1,1),H(1,1,1),a),b),c);
}
static float fbm(V p) { return noise(p)*.55f + noise(mul(p, 2.1f))*.28f + noise(mul(p, 4.3f))*.17f; }

static float scene(V w, int *hit, V *local) {
    float best = 1e9f; int h = -1; V bl = {0};
    for (int i = 0; i < NP; i++) {
        const Prim *q = &P[i];
        float far = len(sub(w, q->bc)) - q->br;
        if (far > best + q->k + .02f) { continue; }
        V l; float d = prim(q, w, &l);
        if (q->k > 0 && best < 1e8f) {
            float g = cl(.5f + .5f*(best-d)/q->k, 0, 1);
            if (d < best) { h = i; bl = l; }
            best = mixf(best, d, g) - q->k*g*(1-g);
        } else if (d < best) { best = d; h = i; bl = l; }
    }
    if (hit) { *hit = h; *local = bl; }
    return best;
}
static float bump(const Mat *m, V l) {
    switch (m->kind) {
    case SKIN: return .0035f*fbm(mul(l, 18));
    case HIDE: return .011f*fbm(mul(l, 16)) + .005f*noise(mul(l, 60));
    case CLOTH: return .005f*fbm(v(l.x*22, l.y*9, l.z*22));
    case LEATHER: return .007f*fbm(mul(l, 26));
    case STEEL: return .0022f*fbm(mul(l, 24));
    case BONEM: return .006f*fbm(v(l.x*28, l.y*12, l.z*28));
    case FUR: return .030f*fbm(v(l.x*46, l.y*9, l.z*46));
    case WOOD: return .006f*fbm(v(l.x*50, l.y*5, l.z*50));
    case STONE: return .012f*fbm(mul(l, 14));
    }
    return 0;
}
// Ground tilt used by the death animation.
static float tilt, sink;
static V untilt(V p) { p.y -= sink; float c = cosf(tilt), s = sinf(tilt); return v(p.x, p.y*c + p.z*s, -p.y*s + p.z*c); }
static V untiltd(V p) { float c = cosf(tilt), s = sinf(tilt); return v(p.x, p.y*c + p.z*s, -p.y*s + p.z*c); }

static V lin(V c) { return v(powf(c.x,2.2f), powf(c.y,2.2f), powf(c.z,2.2f)); }
// Renders the scene. The feet sit at pixel (ax, ay). Output is straight-alpha RGBA.
static void render(unsigned char *out, int W, int H, float ax, float ay, float ppu, float yaw, float elev) {
    float cy = cosf(yaw), sy = sinf(yaw), se = sinf(elev), ce = cosf(elev);
    #define TOM(d) untiltd(v((d).x*cy - (d).z*sy, (d).y, (d).x*sy + (d).z*cy))
    #define TOMP(d) untilt(v((d).x*cy - (d).z*sy, (d).y, (d).x*sy + (d).z*cy))
    V fw = v(0, -se, -ce), rt = v(1, 0, 0), up = v(0, ce, -se);
    V D = TOM(fw), KEY = TOM(norm(v(-.62f, .95f, .55f))), RIM = TOM(norm(v(.75f, .45f, -.75f))), UP = TOM(v(0,1,0)), VW = mul(D, -1);
    V FILL = TOM(norm(v(.6f, .2f, .8f)));
    const int S = 2;
    // Only pixels some part can reach are worth tracing.
    float x0 = 1e9f, x1 = -1e9f, y0 = 1e9f, y1 = -1e9f;
    for (int i = 0; i < NP; i++) {
        V b = P[i].bc; float c = cosf(tilt), sn = sinf(tilt);
        b = v(b.x, b.y*c - b.z*sn + sink, b.y*sn + b.z*c); b = v(b.x*cy + b.z*sy, b.y, -b.x*sy + b.z*cy);
        float r = (P[i].br + .03f)*ppu, sx = ax + dot(b, rt)*ppu, sv = ay - dot(b, up)*ppu;
        x0 = fminf(x0, sx-r); x1 = fmaxf(x1, sx+r); y0 = fminf(y0, sv-r); y1 = fmaxf(y1, sv+r);
    }
    #pragma omp parallel for schedule(dynamic, 4)
    for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
        V acc = {0}; float cov = 0; int votes[8] = {0};
        if (x < x0-1 || x > x1 || y < y0-1 || y > y1) { memset(out + (y*W + x)*4, 0, 4); continue; }
        for (int s = 0; s < S*S; s++) {
            float px = (x + (s%S + .5f)/S - ax)/ppu, py = (ay - y - (s/S + .5f)/S)/ppu;
            V o = add(add(mul(rt, px), mul(up, py)), mul(fw, -4)); V ro = TOMP(o);
            float t = 0, d = 0; int hit = -1; V l; int ok = 0;
            for (int i = 0; i < 90; i++) {
                d = scene(add(ro, mul(D, t)), &hit, &l);
                if (d < .0018f) { ok = 1; break; }
                t += d*.9f; if (t > 8) break;
            }
            if (ok && mask_pass) { votes[P[hit].m.tag]++; cov += 1; continue; }
            if (!ok) { if (s == S*S/2 && cov == 0) { /* likely empty */ } continue; }
            V p = add(ro, mul(D, t)); const Mat *m = &P[hit].m;
            const float e = .004f; V ex = v(e,0,0), ey = v(0,e,0), ez = v(0,0,e);
            V n = norm(v(scene(add(p,ex),0,0)-scene(sub(p,ex),0,0), scene(add(p,ey),0,0)-scene(sub(p,ey),0,0), scene(add(p,ez),0,0)-scene(sub(p,ez),0,0)));
            float b0 = bump(m, l); const float be = .006f; const Prim *q = &P[hit];
            V g = add(add(mul(q->X, bump(m, add(l, v(be,0,0)))-b0), mul(q->Y, bump(m, add(l, v(0,be,0)))-b0)), mul(q->Z, bump(m, add(l, v(0,0,be)))-b0));
            n = norm(sub(n, mul(g, 1/be)));
            float ao = 1; { float sca = 1, oc = 0; for (int i = 1; i <= 4; i++) { float h = .035f*i*i*.6f; oc += (h - scene(add(p, mul(n, h)),0,0))*sca; sca *= .62f; } ao = cl(1 - 2.6f*oc, .12f, 1); }
            float sh = 1; { float tt = .03f; for (int i = 0; i < 22 && tt < 1.6f; i++) { float h = scene(add(p, mul(KEY, tt)),0,0); sh = fminf(sh, 9*h/tt); if (h < .002f) { sh = 0; break; } tt += cl(h, .015f, .15f); } sh = cl(sh, 0, 1); }
            float dif = fmaxf(dot(n, KEY), 0)*sh, sky = .5f+.5f*dot(n, UP), fil = fmaxf(dot(n, FILL), 0), rim = fmaxf(dot(n, RIM), 0);
            float fr = powf(1 - cl(dot(n, VW), 0, 1), 3);
            V alb = lin(m->col); float nz = fbm(mul(l, m->kind == HIDE ? 9 : 13));
            float gloss = 18, spec = .08f, var = .30f;
            switch (m->kind) { case STEEL: gloss = 46; spec = 1.0f; var = .45f; break; case HIDE: gloss = 26; spec = .28f; var = .75f; break;
                case SKIN: gloss = 22; spec = .20f; var = .22f; break; case LEATHER: gloss = 20; spec = .22f; var = .6f; break; case BONEM: gloss = 24; spec = .20f; var = .6f; break;
                case FUR: spec = .03f; var = .8f; break; case WOOD: spec = .07f; var = .7f; break; case STONE: spec = .05f; var = .6f; break; }
            // Worn, dusty surfaces: pull colours toward grey and darken the folds.
            float lum = dot(alb, v(.3f,.6f,.1f)), dust = .24f + .30f*fbm(mul(l, 7));
            if (m->kind != GLOW) { alb = lerp(alb, mul(v(1.05f,.96f,.84f), lum), dust); alb = mul(alb, .70f + .30f*ao); }
            alb = mul(alb, 1 - var*.5f + var*(nz-.12f)*1.1f);
            float hs = fmaxf(dot(n, norm(add(KEY, VW))), 0), rs = fmaxf(dot(n, norm(add(RIM, VW))), 0);
            float sp = spec*(powf(hs, gloss)*sh*1.5f + powf(rs, gloss)*.7f);
            V c;
            if (m->kind == GLOW) { c = mul(lin(m->col), 1.5f + .9f*(1-fr)); }
            else {
                V L = add(add(mul(v(1.0f,.90f,.74f), 2.15f*dif), mul(v(.42f,.50f,.68f), .58f*sky*ao)), add(mul(v(.62f,.46f,.36f), .30f*fil*ao), mul(v(.80f,.86f,1.0f), .55f*rim*ao)));
                c = had(alb, L);
                if (m->kind == STEEL) { V r = sub(mul(n, 2*dot(n, VW)), VW); float env = ss(.5f+.6f*dot(r, UP)) ; c = add(mul(c, .55f), had(alb, mul(v(.75f,.82f,1), .9f*env*ao))); }
                c = add(c, mul(v(1,.93f,.80f), sp));
                c = add(c, mul(had(alb, v(.6f,.7f,1)), fr*.8f*ao));
                c = mul(c, 1 - .30f*powf(fr, .8f)*(m->kind != STEEL)); // darker outline reads on any floor
            }
            c = mul(c, 1.22f);
            c = v(c.x/(1+.28f*c.x), c.y/(1+.28f*c.y), c.z/(1+.28f*c.z));
            acc = add(acc, v(cl(c.x,0,1), cl(c.y,0,1), cl(c.z,0,1))); cov += 1;
        }
        unsigned char *o = out + (y*W + x)*4;
        if (mask_pass) { int best = 0; for (int i = 1; i < 8; i++) if (votes[i] > votes[best]) best = i; o[0] = o[1] = o[2] = best; o[3] = 255*cov/(S*S); }
        else if (cov > 0) { acc = mul(acc, 1/cov); o[0] = 255*powf(acc.x, 1/2.2f); o[1] = 255*powf(acc.y, 1/2.2f); o[2] = 255*powf(acc.z, 1/2.2f); o[3] = 255*cov/(S*S); }
        else memset(o, 0, 4);
    }
}
