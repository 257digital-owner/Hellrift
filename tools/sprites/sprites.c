// Hellrift's cast, modelled from primitives. Every design is original.
// Build and run through make.sh; output goes to ../../assets.
#include "sdf.h"

#define M(r,g,b,k) ((Mat){{r,g,b},k})
static const V UPV = {0,1,0}, FWD = {0,0,1};

typedef struct { int anim; float t; int step; } Pose; // anim 0 idle, 1 walk, 2 attack, 3 death
enum { IDLE, WALK, ATTACK, DEATH };
static V hipc; static float twist, pitch, roll_; // upper-body transform
static V rot(V p) {
    float c = cosf(roll_), s = sinf(roll_); p = v(p.x*c - p.y*s, p.x*s + p.y*c, p.z);
    c = cosf(pitch), s = sinf(pitch); p = v(p.x, p.y*c - p.z*s, p.y*s + p.z*c);
    c = cosf(twist), s = sinf(twist); return v(p.x*c + p.z*s, p.y, -p.x*s + p.z*c);
}
static V U(float x, float y, float z) { return add(hipc, rot(v(x, y, z))); }   // upper-body point, relative to the hips
static V Ud(float x, float y, float z) { return rot(v(x, y, z)); }
static V ik(V a, V b, float l1, float l2, V bend) {
    V d = sub(b, a); float L = cl(len(d), .02f, (l1+l2)*.999f); V n = norm(d);
    float x = (l1*l1 - l2*l2 + L*L)/(2*L), h = sqrtf(fmaxf(l1*l1 - x*x, 0));
    V u = norm(sub(bend, mul(n, dot(bend, n)))); return add(add(a, mul(n, x)), mul(u, h));
}
static V reach(V a, V b, float l) { V d = sub(b, a); float L = len(d); return L > l ? add(a, mul(d, l/L)) : b; }
static Prim *sm(Prim *q, float k) { q->k = k; return q; }
static V aim3(float yaw, float pit) { return v(-sinf(yaw)*cosf(pit), sinf(pit), cosf(yaw)*cosf(pit)); }
static float wave(float t, float ph) { return sinf(t*2*PI + ph); }

typedef struct { V hand[2], elbow[2], foot[2], knee[2], sh[2], hip[2]; V wd; float bob, sway, blow; } Rig; // 0 = right (x<0), 1 = left
static float ease(float t) { return t < .28f ? -.18f*ss(t/.28f) : -.18f + 1.18f*ss((t-.28f)/.42f); }

// Common two-legged rig. kind: 0 swings a weapon, 1 thrusts a staff, 2 fists, 3 crossbow
static Rig rig(Pose q, int kind, float hipy, float hipw, float shy, float shw, float al, float ll, float stride, float lean) {
    Rig r; memset(&r, 0, sizeof r); twist = pitch = roll_ = 0; tilt = sink = 0;
    float w = q.anim == WALK ? q.t*2*PI : 0; float amp = q.anim == WALK;
    float bob = q.anim == WALK ? .035f*fabsf(cosf(w)) - .02f : q.anim == IDLE ? .008f*wave(q.t, 0) : 0;
    float e = q.anim == ATTACK ? ease(q.t) : 0, hitp = q.anim == ATTACK ? sinf(cl(q.t,0,1)*PI) : 0;
    r.blow = hitp; r.bob = bob; r.sway = q.anim == WALK ? 1 : 0;
    hipc = v(0, hipy + bob - .06f*hitp, .05f*hitp); pitch = lean + .10f*amp; twist = amp*.20f*sinf(w); roll_ = amp*.03f*cosf(w);
    for (int i = 0; i < 2; i++) {
        float s = i ? 1 : -1, ph = w + (i ? PI : 0);
        r.hip[i] = add(hipc, v(s*hipw, 0, 0));
        float z = amp*stride*sinf(ph), y = amp*.17f*fmaxf(cosf(ph), 0)*ll*2;
        r.foot[i] = v(s*(hipw+.035f+.05f*!amp), .055f + y, z);
        if (!amp) r.foot[i].z = i ? .10f + .16f*hitp : -.09f - .06f*hitp;
    }
    float yaw = .5f, pit = 1.05f;
    if (kind == 0) {
        if (q.anim == ATTACK) {
            if (q.step == 0) { yaw = mixf(1.7f, -1.25f, e); pit = mixf(.55f, -.25f, e); }
            else if (q.step == 1) { yaw = mixf(-1.35f, 1.55f, e); pit = mixf(-.05f, .30f, e); }
            else { yaw = .12f; pit = mixf(2.5f, -.55f, e); }
            twist = (q.step == 2 ? 0 : -yaw*.42f); pitch = lean + (q.step == 2 ? mixf(-.22f, .42f, e) : .16f*hitp);
            float sweep = .62f; V sh = U(-shw*.75f, shy-hipy-.02f, .06f);
            r.hand[0] = add(sh, mul(aim3(yaw*sweep, cl(pit, -1.0f, 2.2f)*.62f), al*1.75f)); r.wd = aim3(yaw, pit);
        } else { r.hand[0] = U(-shw-.13f, shy-hipy-.42f + .02f*wave(q.t,1), .22f - .06f*amp*sinf(w)); r.wd = norm(add(Ud(-.22f, .80f, .48f), v(0,0,0))); }
        r.hand[1] = q.anim == ATTACK ? U(shw+.12f, shy-hipy-.38f, .16f-.1f*hitp) : U(shw+.13f, shy-hipy-.50f, .10f + .16f*amp*sinf(w));
    } else if (kind == 1) {
        float th = fmaxf(e, 0); twist += -.45f*th; pitch += .14f*th;
        r.hand[0] = U(-shw-.10f+.16f*th, shy-hipy-.34f+.14f*th, .26f+.34f*th); r.wd = norm(lerp(v(-.06f,1,.06f), v(.02f,.72f,.75f), th*.8f));
        r.hand[1] = U(shw+.10f, shy-hipy-.44f+.30f*th, .16f+.20f*th+.12f*amp*sinf(w));
    } else if (kind == 2) {
        float th = fmaxf(e, 0); int s = q.step == 1; float o = q.step == 2 ? 1 : 0;
        twist += (q.step == 2 ? 0 : s ? .75f : -.75f)*(q.anim == ATTACK)*e; pitch += .12f*th;
        for (int i = 0; i < 2; i++) { float sg = i ? 1 : -1; int lead = (i == s) || o; float k = lead ? th : 0;
            r.hand[i] = U(sg*(shw+.02f)*(1-.6f*k), shy-hipy-.27f+.20f*k, .30f+(lead ? .42f*k : -.12f*th)+.07f*amp*sg*sinf(w)); }
        r.wd = Ud(0,0,1);
    } else {
        float kick = hitp*(q.t < .4f); twist += .30f; 
        r.hand[0] = U(-shw*.35f, shy-hipy-.20f+.03f*kick, .34f-.09f*kick); r.hand[1] = U(shw*.30f, shy-hipy-.17f+.03f*kick, .56f-.09f*kick);
        r.wd = v(0, .03f+.12f*kick, 1);
    }
    if (q.anim == DEATH) {
        float t = ss(q.t); tilt = -1.50f*t; sink = .13f*t; pitch = .25f*sinf(t*PI) - .10f*t; twist = .35f*t;
        r.hand[0] = lerp(r.hand[0], U(-shw-.42f, shy-hipy+.05f, .04f), t); r.hand[1] = lerp(r.hand[1], U(shw+.38f, shy-hipy-.28f, .02f), t);
        r.wd = norm(lerp(r.wd, v(-.8f, .55f, -.05f), t)); r.foot[0] = lerp(r.foot[0], v(-hipw-.20f, .10f, .02f), t); r.foot[1] = lerp(r.foot[1], v(hipw+.12f, .16f, .16f), t);
    }
    for (int i = 0; i < 2; i++) {
        float s = i ? 1 : -1; r.sh[i] = U(s*shw, shy-hipy, 0);
        r.hand[i] = reach(r.sh[i], r.hand[i], al*1.96f); r.elbow[i] = ik(r.sh[i], r.hand[i], al, al, norm(add(Ud(s*.75f, -.55f, -.65f), v(0,0,0))));
        r.foot[i] = reach(r.hip[i], r.foot[i], ll*1.98f); r.knee[i] = ik(r.hip[i], r.foot[i], ll, ll, v(s*.18f, 0, 1));
    }
    return r;
}
static void legs(Rig *r, float r1, float r2, float r3, Mat thigh, Mat shin, Mat boot) {
    for (int i = 0; i < 2; i++) {
        cone(r->hip[i], r->knee[i], r1, r2, thigh); sm(cone(r->knee[i], r->foot[i], r2*1.02f, r3, shin), .03f);
        V f = r->foot[i]; sm(cone(add(f, v(0,-.008f,-.03f)), add(f, v((i?1:-1)*.02f, -.018f, .13f)), .050f, .040f, boot), .015f);
        cone(lerp(r->knee[i], f, .35f), f, r2*.98f, r3*1.18f, boot);
    }
}
static void arm(Rig *r, int i, float r1, float r2, float r3, Mat up, Mat low, Mat hand) {
    cone(r->sh[i], r->elbow[i], r1, r2, up); sm(ell(lerp(r->sh[i], r->elbow[i], .45f), sub(r->elbow[i], r->sh[i]), FWD, r1*1.10f, r1*1.7f, r1*1.10f, up), .03f);
    sm(cone(r->elbow[i], r->hand[i], r2*1.10f, r3, low), .025f); sm(ell(r->hand[i], sub(r->hand[i], r->elbow[i]), FWD, r3*1.25f, r3*1.45f, r3*1.25f, hand), .01f);
}
static void bracer(Rig *r, int i, float rad, Mat m, Mat trim) {
    V a = lerp(r->elbow[i], r->hand[i], .32f), b = lerp(r->elbow[i], r->hand[i], .86f); cone(a, b, rad*1.12f, rad*.95f, m);
    V d = sub(b, a); torus(a, d, rad*1.08f, .011f, trim); torus(b, d, rad*.93f, .010f, trim);
}
static V headc, hup, hf; static float hy_, hr_;
#define HP(x,yy,z) U((x)*hr_, hy_+(yy)*hr_, .035f+(z)*hr_)  // a point on the head, in head radii
static void face(float y, float r, Mat skin, Mat eye) {
    hy_ = y; hr_ = r; headc = U(0, y, .035f); hup = Ud(0,1,.05f); hf = Ud(0,0,1);
    cone(U(0, y-.24f, 0), headc, .062f, .058f, skin);
    sm(ell(headc, hup, hf, r*.86f, r*1.08f, r, skin), .03f);
    sm(cone(HP(0,-.55f,.45f), HP(0,-.75f,.52f), r*.42f, r*.34f, skin), .04f);           // jaw
    sm(cone(HP(0,.16f,.95f), HP(0,-.16f,1.12f), r*.10f, r*.15f, skin), .02f);           // nose
    sm(cone(HP(-.42f,.30f,.80f), HP(.42f,.30f,.80f), r*.15f, r*.15f, skin), .02f);      // brow
    for (int s = -1; s <= 1; s += 2) ell(HP(s*.34f,.08f,.86f), hup, hf, r*.13f, r*.09f, r*.10f, eye);
}
static void cape(Rig *r, Pose q, float top, float w1, float w2, float L, Mat m) {
    float fly = q.anim == WALK ? .42f + .08f*wave(q.t*2,0) : q.anim == ATTACK ? .16f + .30f*r->blow : .10f + .02f*wave(q.t,0);
    if (q.anim == DEATH) fly = .05f;
    V a = U(0, top, -.115f); V d = v(sinf(twist)*-.10f, -L*cosf(fly), -L*sinf(fly));
    slab(a, d, FWD, w1, w2, .10f, .022f, q.t*2*PI*(q.anim != ATTACK), m);
    cone(U(-w1*.95f, top+.015f, -.06f), U(w1*.95f, top+.015f, -.06f), .042f, .042f, m);
}
static void belt(float y, float rx, Mat m, Mat buckle) { V c = U(0,y,0); cyl(c, Ud(0,1,0), rx, .036f, .012f, m); box(U(0,y,rx*.98f), Ud(0,1,0), Ud(0,0,1), .038f, .034f, .016f, .008f, buckle); }
static void strap(float x1, float y1, float x2, float y2, float z, float rad, Mat m) { for (int s = -1; s <= 1; s += 2) cone(U(x1,y1,z*s*.8f), U(x2,y2,z*s), rad, rad, m); }

static const Mat SK = {{.80f,.56f,.42f},SKIN}, IRON = {{.50f,.51f,.55f},STEEL}, BRIGHT = {{.74f,.77f,.83f},STEEL}, GOLDM = {{.88f,.62f,.24f},STEEL},
    LEA = {{.36f,.22f,.13f},LEATHER}, DLEA = {{.20f,.13f,.10f},LEATHER}, BON = {{.80f,.74f,.60f},BONEM}, OAK = {{.42f,.27f,.15f},WOOD}, EYE = {{.05f,.03f,.03f},SKIN};

static void chest_(float shw, float y, float d, Mat m, float muscle) { // y = shoulder height above the hips
    ell(U(0, .05f, 0), Ud(0,1,0), Ud(0,0,1), shw*.70f, .17f, d*.95f, m);
    sm(ell(U(0, y*.40f, .005f), Ud(0,1,0), Ud(0,0,1), shw*.70f, .20f, d*.95f, m), .06f);
    sm(ell(U(0, y*.74f, .0f), Ud(0,1,0), Ud(0,0,1), shw*1.02f, .185f, d*1.18f, m), .07f);
    sm(cone(U(-shw*.9f, y, -.01f), U(shw*.9f, y, -.01f), .075f, .075f, m), .06f);
    if (muscle > 0) for (int s = -1; s <= 1; s += 2) {
        sm(ell(U(s*shw*.44f, y*.76f, d*.86f), Ud(0,1,0), Ud(s*.25f,.1f,1), .105f*muscle, .085f*muscle, .055f*muscle, m), .022f);
        for (int k = 0; k < 3; k++) sm(ell(U(s*.042f, y*.50f - k*.075f, d*.92f), Ud(0,1,0), Ud(0,0,1), .038f, .034f, .030f, m), .012f);
        sm(ell(U(s*shw*.55f, y*.68f, -d*.8f), Ud(0,1,0), Ud(0,0,1), .10f, .14f, .06f, m), .04f);
    }
}

static void barbarian(Pose q) {
    Mat fur = M(.40f,.27f,.17f,FUR), hair = M(.52f,.20f,.08f,FUR), red = M(.55f,.13f,.09f,CLOTH), skin = M(.76f,.50f,.36f,SKIN);
    Rig r = rig(q, 0, .93f, .115f, 1.47f, .265f, .30f, .465f, .34f, .06f);
    legs(&r, .108f, .078f, .054f, skin, fur, DLEA);
    chest_(.265f, .54f, .150f, skin, 1.15f);
    skirt(U(0,.05f,0), U(0,-.36f,.02f), .175f, .25f, .020f, 7, 1, q.t*6, fur); skirt(U(0,.05f,0), U(0,-.22f,.02f), .185f, .235f, .014f, 9, 1, 2, red);
    slab(U(0,.02f,.185f), add(Ud(0,-.42f,0), v(0,0,.03f)), FWD, .085f, .07f, .02f, .012f, 1, red);
    belt(.055f, .192f, LEA, GOLDM); strap(-.22f,.50f,.18f,.08f,.165f,.026f,LEA);
    // war paint
    for (int k = 0; k < 2; k++) sm(cone(U(.06f+.05f*k,.47f,.205f), U(.15f+.04f*k,.33f,.185f), .014f, .010f, red), .006f);
    face(.735f, .125f, skin, EYE);
    sm(ell(HP(0,.45f,-.18f), hup, hf, .122f, .105f, .130f, hair), .01f);
    cone(HP(0,.1f,-.95f), U(.02f,.36f,-.21f - .04f*r.sway), .070f, .030f, hair); // long hair
    for (int s = -1; s <= 1; s += 2) cone(HP(s*.80f,.25f,.15f), U(s*.13f,.50f,.08f), .036f, .014f, hair);
    cone(HP(0,-.75f,.60f), U(0,.50f,.21f), .072f, .022f, hair); cone(HP(-.35f,-.42f,.95f), HP(.35f,-.42f,.95f), .026f, .026f, hair); // beard
    ell(U(-.27f,.565f,-.01f), Ud(-.4f,1,0), FWD, .135f, .085f, .135f, fur); ell(U(.27f,.565f,-.01f), Ud(.4f,1,0), FWD, .135f, .085f, .135f, fur); cone(U(-.2f,.57f,-.09f), U(.2f,.57f,-.09f), .085f,.085f, fur);
    ell(U(.30f,.575f,.02f), Ud(.6f,1,0), FWD, .115f, .065f, .115f, IRON); for (int k = 0; k < 3; k++) cone(U(.27f+.05f*k,.62f-.02f*k,.02f), U(.31f+.07f*k,.74f-.04f*k,.02f), .020f, .003f, BRIGHT);
    arm(&r, 0, .088f, .064f, .052f, skin, skin, LEA); arm(&r, 1, .088f, .064f, .052f, skin, skin, LEA); bracer(&r, 0, .070f, LEA, IRON); bracer(&r, 1, .070f, LEA, IRON);
    // double-bladed axe
    V h = r.hand[0], w = r.wd, side = norm(cross(w, q.anim == ATTACK && q.step < 2 ? UPV : v(1,0,0))); if (q.anim != ATTACK) side = norm(cross(w, v(.4f,0,1)));
    side = norm(cross(side, w)); V tip = add(h, mul(w, .62f)); cone(sub(h, mul(w, .26f)), add(tip, mul(w,.10f)), .022f, .022f, OAK); cone(sub(h, mul(w,.29f)), sub(h, mul(w,.24f)), .034f,.026f, IRON);
    cone(add(tip, mul(w,-.10f)), add(tip, mul(w,.12f)), .036f, .030f, IRON); cone(add(tip, mul(w,.12f)), add(tip, mul(w,.24f)), .026f, .003f, BRIGHT);
    blade(add(tip, mul(side,.105f)), side, w, .205f, .024f, .62f, BRIGHT); blade(sub(tip, mul(side,.105f)), mul(side,-1), w, .205f, .024f, .62f, BRIGHT);
}
static void wizard(Pose q) {
    Mat robe = M(.13f,.24f,.60f,CLOTH), in = M(.36f,.14f,.44f,CLOTH), beard = M(.86f,.86f,.88f,FUR), ice = M(.45f,.85f,1.0f,GLOW);
    Rig r = rig(q, 1, .92f, .085f, 1.40f, .20f, .29f, .455f, .22f, .06f);
    legs(&r, .08f, .06f, .05f, in, in, DLEA); chest_(.205f, .48f, .125f, robe, 0);
    skirt(U(0,.16f,0), v(0, .07f, -.05f*r.sway), .165f, .335f, .022f, 8, 1, q.t*2*PI, robe);
    slab(U(0,.42f,.160f), v(0,-1.16f,.175f), FWD, .055f, .085f, .015f, .010f, q.t*6, in);
    for (int s = -1; s <= 1; s += 2) cone(U(s*.062f,.42f,.165f), v(s*.095f, .13f, .325f), .012f, .012f, GOLDM);
    belt(.10f, .182f, M(.46f,.18f,.55f,LEATHER), GOLDM); torus(v(0,.10f,-.05f*r.sway), UPV, .315f, .015f, GOLDM);
    box(U(.17f,.02f,.10f), Ud(.1f,1,0), Ud(.6f,0,1), .05f, .065f, .03f, .012f, LEA);  // spell book
    face(.665f, .115f, SK, M(.2f,.7f,1,GLOW));
    cone(HP(0,-.6f,.75f), U(0,.28f,.23f), .078f, .020f, beard); sm(cone(HP(-.5f,-.38f,.80f), HP(.5f,-.38f,.80f), .030f, .030f, beard), .02f); ell(HP(0,0,-.5f), hup, hf, .11f, .13f, .08f, beard);
    slab(U(0,.55f,-.02f), Ud(0,-.16f,-.03f), Ud(0,0,-1), .27f, .30f, .07f, .01f, 0, in); cone(U(-.17f,.50f,0), U(.17f,.50f,0), .098f, .098f, in);
    V hb = HP(0,.62f,-.05f); cyl(hb, Ud(.05f,1,.16f), .27f, .012f, .010f, robe); torus(hb, Ud(.05f,1,.16f), .268f, .012f, GOLDM);
    V m1 = add(hb, Ud(0,.20f,-.04f)), m2 = add(hb, Ud(.05f,.37f,-.14f)), m3 = add(hb, Ud(.10f,.43f,-.27f)); cone(hb, m1, .128f, .082f, robe); sm(cone(m1, m2, .082f, .042f, robe), .02f); sm(cone(m2, m3, .042f, .010f, robe), .02f); cyl(add(hb, Ud(0,.035f,0)), Ud(0,1,-.1f), .130f, .022f, .01f, GOLDM);
    for (int i = 0; i < 2; i++) { cone(r.sh[i], r.elbow[i], .078f, .068f, robe); V d = sub(r.hand[i], r.elbow[i]); cone(r.elbow[i], add(r.elbow[i], mul(d,.80f)), .066f, .098f, robe); torus(add(r.elbow[i], mul(d,.82f)), d, .092f, .012f, GOLDM); ell(r.hand[i], d, FWD, .045f, .055f, .045f, SK); }
    V h = r.hand[0], w = r.wd, top = add(h, mul(w, .72f)); V bot = sub(h, mul(w, fminf(.92f, h.y/fmaxf(w.y,.2f) - .03f))); cone(bot, top, .020f, .026f, OAK);
    for (int k = 0; k < 4; k++) { float a = k*PI/2 + .4f; V o = v(cosf(a),0,sinf(a)); cone(top, add(add(top, mul(o,.085f)), mul(w,.09f)), .020f, .015f, OAK); cone(add(add(top, mul(o,.085f)), mul(w,.09f)), add(add(top, mul(o,.045f)), mul(w,.21f)), .015f, .006f, OAK); }
    ell(add(top, mul(w,.115f)), UPV, FWD, .062f, .070f, .062f, ice); if (r.blow > .3f) ell(r.hand[1], UPV, FWD, .06f, .06f, .06f, ice);
}
static void monk(Pose q) {
    Mat saf = M(.82f,.45f,.10f,CLOTH), red = M(.50f,.09f,.07f,CLOTH), skin = M(.68f,.45f,.31f,SKIN), chi = M(1.0f,.80f,.32f,GLOW), wrap = M(.80f,.72f,.58f,CLOTH);
    Rig r = rig(q, 2, .92f, .105f, 1.42f, .225f, .285f, .46f, .36f, .10f);
    legs(&r, .098f, .072f, .052f, red, wrap, DLEA); chest_(.225f, .50f, .130f, skin, 1);
    strap(.20f,.53f,-.15f,.10f,.150f,.058f,saf); strap(.12f,.55f,-.17f,.20f,.155f,.045f,saf); cone(U(.18f,.555f,-.10f), U(.20f,.555f,.12f), .062f,.062f, saf);
    skirt(U(0,.10f,0), U(0,-.34f,.02f), .165f, .245f, .022f, 6, 1, q.t*2*PI, saf); belt(.08f, .182f, red, GOLDM);
    slab(U(.05f,.05f,.18f), add(Ud(.02f,-.46f,0), v(0,0,.02f+.10f*r.sway)), FWD, .045f, .055f, .01f, .012f, q.t*6, red);
    for (int k = 0; k < 14; k++) { float a = k*2*PI/14; ell(U(.15f*sinf(a), .47f-.085f*(1+cosf(a))*(cosf(a)>0)-.0f + .05f*(1-cosf(a)), .155f*cosf(a)*1.05f+.02f), UPV, FWD, .024f,.024f,.024f, OAK); } // prayer beads
    face(.695f, .122f, skin, EYE); sm(ell(HP(0,.35f,-.2f), hup, hf, .112f, .105f, .122f, M(.50f,.33f,.24f,SKIN)), .02f); ell(HP(0,.62f,.86f), hup, hf, .016f,.016f,.012f, M(.7f,.1f,.08f,SKIN));
    for (int s = -1; s <= 1; s += 2) sm(ell(HP(s*.88f,-.02f,.05f), hup, hf, .018f,.034f,.024f, skin), .01f);
    for (int i = 0; i < 2; i++) { arm(&r, i, .078f, .060f, .050f, skin, wrap, wrap); ell(r.hand[i], UPV, FWD, .060f, .060f, .060f, chi); torus(r.hand[i], sub(r.hand[i], r.elbow[i]), .078f, .009f, GOLDM); }
}
static void necromancer(Pose q) {
    Mat robe = M(.13f,.23f,.20f,CLOTH), rag = M(.16f,.27f,.22f,CLOTH), gh = M(.35f,1.0f,.50f,GLOW), pale = M(.60f,.62f,.55f,SKIN);
    Rig r = rig(q, 1, .92f, .085f, 1.42f, .205f, .29f, .455f, .22f, .13f);
    legs(&r, .08f, .06f, .05f, robe, robe, DLEA); chest_(.205f, .50f, .122f, robe, 0);
    skirt(U(0,.16f,0), v(0,.05f,-.06f*r.sway), .160f, .350f, .040f, 7, 1, q.t*2*PI, robe); skirt(U(0,.14f,0), v(0,.42f,-.03f*r.sway), .175f, .275f, .034f, 5, 1, 1-q.t*2*PI, rag);
    for (int s = -1; s <= 1; s += 2) for (int k = 0; k < 4; k++) { V a = U(s*.02f,.40f-.062f*k,.158f), b = U(s*(.115f-.010f*k),.425f-.062f*k,.125f), c = U(s*(.155f-.012f*k),.40f-.062f*k,.045f); cone(a,b,.013f,.012f,BON); cone(b,c,.012f,.007f,BON); }
    cone(U(0,.43f,.165f), U(0,.16f,.160f), .016f, .012f, BON);
    belt(.09f, .180f, DLEA, BON); ell(U(0,.085f,.20f), Ud(0,1,0), Ud(0,0,1), .046f,.052f,.040f, BON); for (int s=-1;s<=1;s+=2) ell(U(s*.018f,.09f,.236f), UPV, FWD, .011f,.013f,.010f, EYE);
    face(.680f, .112f, pale, gh);
    sm(ell(HP(0,.18f,-.32f), hup, hf, .148f, .172f, .150f, robe), 0); cone(HP(0,1.05f,-.2f), HP(0,1.0f,-1.5f), .070f, .018f, robe); torus(HP(0,.02f,.42f), Ud(0,.25f,1), .122f, .030f, rag); cone(U(-.15f,.52f,0), U(.15f,.52f,0), .090f,.090f, rag);
    for (int s = -1; s <= 1; s += 2) { ell(U(s*.235f,.535f,0), Ud(s*.5f,1,0), FWD, .100f,.062f,.100f, BON); for (int k = 0; k < 3; k++) { V a = U(s*(.20f+.045f*k),.575f-.02f*k,-.02f); cone(a, add(a, Ud(s*(.02f+.05f*k),.17f-.03f*k,-.03f)), .022f, .003f, BON); } }
    for (int i = 0; i < 2; i++) { cone(r.sh[i], r.elbow[i], .072f, .062f, robe); V d = sub(r.hand[i], r.elbow[i]); cone(r.elbow[i], add(r.elbow[i], mul(d,.80f)), .060f, .100f, robe); cone(add(r.elbow[i], mul(d,.6f)), r.hand[i], .034f, .028f, pale); ell(r.hand[i], d, FWD, .036f,.052f,.036f, pale); }
    V h = r.hand[0], w = r.wd, top = add(h, mul(w,.66f)); V bot = sub(h, mul(w, fminf(.92f, h.y/fmaxf(w.y,.2f) - .03f))); cone(bot, top, .018f, .024f, BON); for (int k = 0; k < 5; k++) ell(lerp(bot, top, .15f+.17f*k), w, FWD, .031f,.022f,.031f, BON);
    V sk = add(top, mul(w,.09f)); ell(sk, UPV, FWD, .070f,.078f,.082f, BON); box(add(sk, v(0,-.070f,.030f)), UPV, FWD, .040f,.026f,.036f,.012f, BON);
    for (int s = -1; s <= 1; s += 2) { ell(add(sk, v(s*.027f,.004f,.070f)), UPV, FWD, .018f,.021f,.018f, gh); V a = add(sk, v(s*.05f,.04f,-.01f)), b = add(sk, v(s*.16f,.11f,-.02f)); cone(a,b,.026f,.016f,BON); cone(b, add(sk, v(s*.13f,.25f,0)), .016f,.003f,BON); }
    if (r.blow > .3f) ell(r.hand[1], UPV, FWD, .055f,.055f,.055f, gh);
}
static void hunter(Pose q) {
    Mat cl_ = M(.27f,.10f,.34f,CLOTH), dark = M(.17f,.13f,.20f,LEATHER), mask = M(.13f,.07f,.16f,CLOTH), vio = M(.85f,.40f,1.0f,GLOW), skin = M(.72f,.52f,.42f,SKIN);
    Rig r = rig(q, 3, .95f, .095f, 1.42f, .20f, .285f, .475f, .36f, .08f);
    legs(&r, .086f, .062f, .048f, dark, dark, DLEA); chest_(.20f, .48f, .118f, dark, .85f);
    for (int k = 0; k < 4; k++) torus(U(0,.12f+.07f*k,.0f), Ud(0,1,0), .145f+.012f*k, .012f, LEA);
    strap(-.17f,.46f,.15f,.10f,.150f,.022f,LEA); strap(.17f,.46f,-.15f,.10f,.150f,.022f,LEA); belt(.06f,.165f,LEA,IRON);
    skirt(U(0,.07f,0), U(0,-.24f,0), .160f, .220f, .022f, 5, 1, 0, dark);
    for (int s = -1; s <= 1; s += 2) { V a = U(s*.175f,-.02f,.02f); cone(a, add(a, v(s*.03f,-.22f,0)), .036f,.028f, LEA); cone(add(a,v(0,.05f,0)), add(a, v(s*.03f,-.10f,0)), .014f,.018f, IRON); }
    cape(&r, q, .50f, .21f, .33f, 1.02f, cl_);
    face(.670f, .112f, skin, vio); sm(cone(HP(-.35f,-.40f,.72f), HP(.35f,-.40f,.72f), .046f,.046f, mask), .02f); sm(cone(HP(0,-.5f,.75f), HP(0,-.8f,.5f), .05f,.05f, mask), .02f);
    ell(HP(0,.20f,-.30f), hup, hf, .142f,.165f,.146f, cl_); cone(HP(0,1.0f,.1f), HP(0,.9f,-1.4f), .066f,.018f, cl_); torus(HP(0,.05f,.46f), Ud(0,.2f,1), .116f,.026f, cl_); cone(U(-.15f,.505f,0), U(.15f,.505f,0), .085f,.085f, cl_);
    for (int i = 0; i < 2; i++) { arm(&r, i, .064f,.052f,.042f, dark, dark, DLEA); bracer(&r, i, .056f, LEA, IRON); ell(U((i?1:-1)*.225f,.50f,0), Ud((i?1:-1)*.6f,1,0), FWD, .082f,.055f,.085f, LEA); }
    V g = r.hand[0], f = norm(r.wd), s_ = norm(cross(UPV, f)), u = cross(f, s_); cone(sub(g, mul(f,.16f)), add(g, mul(f,.44f)), .030f,.024f, OAK); cone(sub(g,mul(f,.16f)), add(sub(g,mul(f,.22f)), mul(u,-.06f)), .034f,.030f,OAK);
    V n = add(g, mul(f,.40f)); for (int s = -1; s <= 1; s += 2) { V m = add(add(n, mul(s_, s*.17f)), mul(f,-.02f)), e = add(add(n, mul(s_, s*.31f)), mul(f,-.13f)); cone(n, m, .022f,.017f, BRIGHT); cone(m, e, .017f,.009f, BRIGHT); cone(e, add(g, mul(f, r.blow > .5f ? .22f : .04f)), .0055f,.0055f, BON); }
    cone(add(g, add(mul(f,.05f), mul(u,.035f))), add(g, add(mul(f,.50f), mul(u,.035f))), .009f,.009f, vio); cone(add(g, add(mul(f,.50f), mul(u,.035f))), add(g, add(mul(f,.58f), mul(u,.035f))), .022f,.002f, vio);
}
static void crusader(Pose q) {
    Mat red = M(.55f,.07f,.07f,CLOTH), tab = M(.78f,.68f,.46f,CLOTH), dk = M(.32f,.33f,.38f,STEEL), pl = M(.62f,.65f,.72f,STEEL), slit = M(1.0f,.72f,.25f,GLOW);
    Rig r = rig(q, 0, .93f, .115f, 1.45f, .255f, .295f, .465f, .30f, .05f);
    legs(&r, .102f,.080f,.062f, dk, pl, pl); for (int i = 0; i < 2; i++) { ell(add(r.knee[i], v(0,0,.03f)), UPV, FWD, .078f,.085f,.070f, pl); cone(r.hip[i], lerp(r.hip[i], r.knee[i], .75f), .118f,.094f, pl); torus(lerp(r.knee[i], r.foot[i], .25f), sub(r.foot[i], r.knee[i]), .083f,.012f, GOLDM); }
    chest_(.255f, .52f, .155f, pl, 0); sm(ell(U(0,.36f,.05f), Ud(0,1,0), Ud(0,.1f,1), .215f,.190f,.150f, pl), .03f);
    slab(U(0,.40f,.205f), add(Ud(0,-.88f,0), v(0,0,.03f+.10f*r.sway)), FWD, .115f,.135f,.03f,.012f, q.t*6, tab); slab(U(0,.05f,-.17f), v(0,-.55f,-.06f), FWD, .12f,.14f,.02f,.012f,0,tab);
    cone(U(0,.36f,.222f), U(0,.14f,.222f), .020f,.020f, red); cone(U(-.070f,.29f,.222f), U(.070f,.29f,.222f), .020f,.020f, red);
    for (int s = -1; s <= 1; s += 2) box(U(s*.15f,-.08f,.10f), Ud(s*.12f,1,0), Ud(s*.5f,0,1), .085f,.10f,.022f,.014f, pl);
    belt(.06f,.205f, LEA, GOLDM); cape(&r, q, .52f, .25f, .36f, 1.08f, red);
    headc = U(0,.715f,.03f); hup = Ud(0,1,.04f); hf = Ud(0,0,1); cone(U(0,.52f,0), headc, .090f,.080f, dk); cyl(U(0,.545f,.01f), Ud(0,1,0), .115f,.040f,.02f, pl);
    float y = .715f, rr = .125f; (void)y; (void)rr; cyl(U(0,.690f,.03f), hup, .128f,.105f,.030f, pl); sm(ell(U(0,.780f,.03f), hup, hf, .128f,.090f,.130f, pl), .02f); 
    box(U(0,.722f,.146f), hup, hf, .088f,.0125f,.020f,.005f, EYE); for (int s=-1;s<=1;s+=2) ell(U(s*.040f,.722f,.160f), hup, hf, .020f,.009f,.012f, slit); cone(U(0,.80f,.155f), U(0,.60f,.165f), .013f,.013f, GOLDM); torus(U(0,.752f,.03f), hup, .126f,.012f, GOLDM);
    for (int k = 0; k < 6; k++) { float a = k/5.f; ell(U(0,.885f-.10f*a*a,.10f-.27f*a), Ud(0,1,-a), FWD, .026f,.060f,.048f, M(.60f,.08f,.08f,FUR)); }
    for (int i = 0; i < 2; i++) { int s = i ? 1 : -1; arm(&r, i, .076f,.062f,.056f, dk, dk, pl); bracer(&r, i, .070f, pl, GOLDM); ell(r.elbow[i], UPV, FWD, .070f,.070f,.070f, pl);
        for (int k = 0; k < 3; k++) ell(U(s*(.275f+.030f*k),.555f-.055f*k,0), Ud(s*(.5f+.2f*k),1,0), FWD, .118f-.010f*k,.062f,.125f-.010f*k, pl); torus(U(s*.27f,.555f,0), Ud(s*.5f,1,0), .112f,.012f, GOLDM); }
    // flail
    V h = r.hand[0], w = r.wd; V tip = add(h, mul(w,.36f)); cone(sub(h, mul(w,.13f)), tip, .022f,.024f, LEA); cone(tip, add(tip, mul(w,.03f)), .034f,.030f, IRON);
    V dr = q.anim == ATTACK ? norm(add(w, mul(cross(w, UPV), q.step == 1 ? -.5f : q.step == 0 ? .5f : 0))) : norm(v(-.25f,-1,.1f)); V ball = add(tip, mul(dr,.30f)); for (int k = 0; k < 5; k++) torus(lerp(tip, ball, .12f+.17f*k), k%2 ? v(0,0,1) : v(1,.2f,0), .021f,.008f, BRIGHT);
    ell(ball, UPV, FWD, .085f,.085f,.085f, dk); for (int k = 0; k < 14; k++) { float z = 1 - 2*(k+.5f)/14, a = k*2.4f, rr2 = sqrtf(1-z*z); V d = v(rr2*cosf(a), z, rr2*sinf(a)); cone(add(ball, mul(d,.07f)), add(ball, mul(d,.145f)), .024f,.003f, BRIGHT); }
    // shield on the left arm
    V sc = add(r.hand[1], add(Ud(.045f,.03f,.05f), v(0,0,0))), sf = norm(Ud(.75f,.06f,.70f)), su = Ud(0,1,0); box(sc, su, sf, .185f,.215f,.024f,.022f, GOLDM); sm(ell(add(sc, mul(su,-.17f)), su, sf, .165f,.25f,.022f, GOLDM), .03f);
    V so = add(sc, mul(sf,.016f)); box(so, su, sf, .155f,.185f,.024f,.02f, red); sm(ell(add(so, mul(su,-.16f)), su, sf, .135f,.215f,.022f, red), .03f); V s2 = add(so, mul(sf,.024f)), sx = norm(cross(su, sf));
    cone(add(s2, mul(su,.14f)), add(s2, mul(su,-.28f)), .017f,.014f, GOLDM); cone(add(s2, mul(sx,.12f)), add(s2, mul(sx,-.12f)), .017f,.017f, GOLDM); ell(s2, su, sf, .050f,.050f,.035f, GOLDM);
}

// ---- monsters
static void claws(V h, V d, float L, float rad, Mat m) { V s = norm(cross(d, UPV)); for (int k = -1; k <= 1; k++) { V a = add(h, mul(s, k*rad*1.6f)), b = add(a, add(mul(d, L*.6f), mul(s, k*L*.12f))); cone(a, b, rad, rad*.75f, m); cone(b, add(b, add(mul(d, L*.4f), v(0,-L*.32f,0))), rad*.75f, .002f, m); } }
static void imp(Pose q) {
    Mat hide = M(.62f,.13f,.09f,HIDE), belly = M(.78f,.36f,.20f,HIDE), dk = M(.30f,.07f,.07f,HIDE), ey = M(1.0f,.85f,.15f,GLOW), horn = M(.25f,.19f,.16f,BONEM);
    Rig r = rig(q, 2, .56f, .12f, .92f, .20f, .25f, .29f, .24f, .34f);
    legs(&r, .098f,.060f,.040f, hide, dk, dk); for (int i = 0; i < 2; i++) claws(add(r.foot[i], v(0,-.02f,.08f)), FWD, .10f,.018f, horn);
    ell(U(0,.10f,.0f), Ud(0,1,0), Ud(0,0,1), .165f,.20f,.150f, hide); sm(ell(U(0,.28f,0), Ud(0,1,0), Ud(0,0,1), .215f,.17f,.155f, hide), .06f); sm(ell(U(0,.12f,.085f), Ud(0,1,0), Ud(0,0,1), .115f,.17f,.085f, belly), .03f);
    for (int k = 0; k < 6; k++) cone(U(0,.42f-.085f*k,-.13f), U(0,.49f-.085f*k,-.25f+.01f*k), .030f,.003f, horn);
    V a = U(0,.0f,-.13f), b = add(a, v(.10f*wave(q.t,0),-.16f,-.25f)), c = add(b, v(.14f*wave(q.t,1),.10f,-.22f)), d = add(c, v(0,.18f,-.08f)); cone(a,b,.050f,.034f,hide); sm(cone(b,c,.034f,.024f,hide),.02f); sm(cone(c,d,.024f,.016f,hide),.02f); cone(d, add(d, v(0,.11f,0)), .045f,.003f, dk);
    float y = .52f, rr = .165f; headc = U(0,y,.10f); hup = Ud(0,1,.1f); hf = Ud(0,-.1f,1);
    #define IP(x,yy,z) U((x)*rr, y+(yy)*rr, .10f+(z)*rr)
    ell(headc, hup, hf, .155f,.150f,.165f, hide); sm(cone(IP(0,-.30f,.6f), IP(0,-.42f,1.15f), .100f,.070f, hide), .04f); sm(cone(IP(-.6f,.42f,.72f), IP(.6f,.42f,.72f), .040f,.040f, hide), .03f);
    cone(IP(-.35f,-.62f,1.12f), IP(.35f,-.62f,1.12f), .030f,.030f, EYE); for (int k = -2; k <= 2; k++) { V t = IP(k*.20f,-.48f,1.40f-.06f*k*k); cone(t, add(t, v(0,-.055f,.0f)), .013f,.002f, BON); }
    for (int s = -1; s <= 1; s += 2) { ell(IP(s*.44f,.14f,.86f), hup, hf, .040f,.028f,.03f, ey); V e = IP(s*.88f,.15f,0); cone(e, add(e, Ud(s*.24f,.13f,-.10f)), .062f,.006f, hide); V h1 = IP(s*.45f,.75f,.15f), h2 = add(h1, Ud(s*.09f,.13f,-.04f)), h3 = add(h2, Ud(-s*.01f,.14f,.08f)); cone(h1,h2,.044f,.032f,horn); cone(h2,h3,.032f,.003f,horn); }
    for (int i = 0; i < 2; i++) { arm(&r, i, .066f,.048f,.040f, hide, hide, dk); claws(r.hand[i], norm(add(Ud(0,-.2f,1), v(0,0,0))), .17f,.018f, horn); }
}
static void ghoul(Pose q) {
    Mat hide = M(.40f,.47f,.30f,HIDE), dk = M(.24f,.29f,.19f,HIDE), rag = M(.27f,.19f,.20f,CLOTH), ey = M(1.0f,.50f,.10f,GLOW), sore = M(.42f,.14f,.13f,HIDE), hair = M(.13f,.12f,.10f,FUR);
    Rig r = rig(q, 2, .70f, .10f, 1.18f, .20f, .36f, .36f, .28f, .52f);
    for (int i = 0; i < 2 && q.anim != ATTACK && q.anim != DEATH; i++) { r.hand[i] = U((i?1:-1)*.27f, -.10f, .34f); r.elbow[i] = ik(r.sh[i], r.hand[i], .36f,.36f, Ud(i?1:-1,.2f,-.6f)); }
    legs(&r, .076f,.050f,.036f, hide, hide, dk); for (int i = 0; i < 2; i++) claws(add(r.foot[i], v(0,-.02f,.08f)), FWD, .09f,.015f, BON);
    ell(U(0,.05f,0), Ud(0,1,0), Ud(0,0,1), .125f,.15f,.10f, hide); sm(ell(U(0,.24f,0), Ud(0,1,0), Ud(0,0,1), .115f,.18f,.095f, hide), .05f); sm(ell(U(0,.40f,-.01f), Ud(0,1,0), Ud(0,0,1), .195f,.15f,.130f, hide), .06f); sm(ell(U(0,.52f,-.10f), Ud(0,1,0), Ud(0,0,1), .15f,.10f,.10f, hide), .06f);
    for (int s = -1; s <= 1; s += 2) for (int k = 0; k < 4; k++) sm(cone(U(s*.02f,.42f-.055f*k,.128f-.01f*k), U(s*.145f,.40f-.055f*k,.05f), .013f,.013f, hide), .008f);
    for (int k = 0; k < 6; k++) cone(U(0,.55f-.085f*k,-.155f+.012f*k), U(0,.585f-.085f*k,-.235f+.02f*k), .024f,.006f, BON);
    ell(U(.10f,.30f,.09f), UPV, FWD, .04f,.055f,.03f, sore); ell(U(-.14f,.46f,.06f), UPV, FWD, .05f,.04f,.05f, sore);
    skirt(U(0,.05f,0), U(0,-.28f,.02f), .125f,.185f,.045f, 5, 1, q.t*6, rag);
    float y = .60f, rr = .13f; headc = U(0,y,.16f); hup = Ud(0,1,-.2f); hf = Ud(0,-.35f,1); cone(U(0,.48f,-.02f), headc, .060f,.055f, hide);
    #define GP(x,yy,z) U((x)*rr, y+(yy)*rr, .16f+(z)*rr)
    sm(ell(headc, hup, hf, .108f,.135f,.132f, hide), .02f); sm(cone(GP(0,-.7f,.55f), GP(0,-.95f-.35f*r.blow,.75f), .062f,.050f, hide), .03f); ell(GP(0,-.62f,.92f), hup, hf, .050f,.034f+.03f*r.blow,.035f, EYE); for (int k = -2; k <= 2; k++) cone(GP(k*.17f,-.42f,1.10f-.04f*k*k), GP(k*.17f,-.72f,1.14f-.04f*k*k), .009f,.002f, BON);
    for (int s = -1; s <= 1; s += 2) { ell(GP(s*.38f,.0f,.82f), hup, hf, .036f,.032f,.03f, EYE); ell(GP(s*.38f,.0f,1.0f), hup, hf, .017f,.017f,.017f, ey); cone(GP(s*.75f,.1f,-.1f), GP(s*1.35f,.35f,-.5f), .035f,.004f, hide); cone(GP(s*.3f,.8f,-.3f), U(s*.10f,.42f,-.15f), .030f,.008f, hair); }
    for (int i = 0; i < 2; i++) { arm(&r, i, .054f,.042f,.034f, hide, hide, dk); claws(r.hand[i], norm(add(Ud(0,-.6f,.8f), v(0,0,0))), .20f,.015f, BON); }
}
static void skeleton(Pose q) {
    Mat b = M(.76f,.69f,.54f,BONEM), rust = M(.46f,.36f,.31f,STEEL), ey = M(1.0f,.22f,.12f,GLOW), rag = M(.30f,.13f,.12f,CLOTH);
    Rig r = rig(q, 0, .90f, .085f, 1.38f, .20f, .29f, .45f, .34f, .10f);
    for (int i = 0; i < 2; i++) { cone(r.hip[i], r.knee[i], .030f,.024f, b); ell(r.hip[i], UPV, FWD, .042f,.042f,.042f, b); ell(r.knee[i], UPV, FWD, .040f,.040f,.044f, b); cone(r.knee[i], r.foot[i], .026f,.020f, b); V f = r.foot[i]; for (int k = -1; k <= 1; k++) cone(add(f, v(k*.012f,-.02f,-.02f)), add(f, v(k*.035f,-.035f,.12f)), .016f,.011f, b);
        cone(r.sh[i], r.elbow[i], .025f,.020f, b); ell(r.sh[i], UPV, FWD, .042f,.042f,.042f, b); ell(r.elbow[i], UPV, FWD, .031f,.031f,.031f, b); V d = sub(r.hand[i], r.elbow[i]), o = mul(norm(cross(d, UPV)), .014f); cone(add(r.elbow[i], o), add(r.hand[i], o), .013f,.012f, b); cone(sub(r.elbow[i], o), sub(r.hand[i], o), .013f,.012f, b); ell(r.hand[i], d, FWD, .030f,.040f,.030f, b); }
    for (int k = 0; k < 9; k++) ell(U(0,.0f+.055f*k,-.045f+.02f*sinf(k*.5f)), Ud(0,1,0), FWD, .030f,.022f,.032f, b);
    ell(U(0,.0f,0), Ud(0,1,0), Ud(0,0,1), .115f,.062f,.070f, b); ell(U(0,-.055f,.0f), UPV, FWD, .05f,.04f,.05f, b);
    for (int s = -1; s <= 1; s += 2) { cone(U(0,.49f,.075f), U(s*.19f,.49f,0), .015f,.018f, b); cone(U(s*.05f,.45f,-.09f), U(s*.13f,.33f,-.08f), .03f,.016f, b);
        for (int k = 0; k < 6; k++) { float y = .435f-.052f*k, w = .140f+.012f*sinf(k*.7f)-.010f*(k>3)*(k-3); V p0 = U(0,y+.02f,-.05f), p1 = U(s*w,y,-.035f), p2 = U(s*w*.98f,y-.02f,.055f), p3 = U(s*.018f,y-.012f,.105f); cone(p0,p1,.012f,.012f,b); cone(p1,p2,.012f,.012f,b); cone(p2,p3,.012f,.010f,b); } }
    cone(U(0,.45f,.108f), U(0,.18f,.105f), .018f,.012f, b);
    skirt(U(0,.03f,0), U(0,-.26f,.02f), .115f,.165f,.05f, 5, 1, q.t*6, rag); torus(U(0,.03f,0), Ud(0,1,0), .115f,.018f, LEA);
    float y = .665f, rr = .125f; headc = U(0,y,.03f); hup = Ud(0,1,0); hf = Ud(0,0,1); cone(U(0,.48f,-.03f), headc, .026f,.026f, b);
    #define SP(x,yy,z) U((x)*rr, y+(yy)*rr, .03f+(z)*rr)
    ell(SP(0,.15f,-.05f), hup, hf, .112f,.118f,.128f, b); sm(box(SP(0,-.50f,.45f), hup, hf, .062f,.050f,.060f,.02f, b), .03f); box(SP(0,-1.02f-.25f*r.blow,.42f), hup, hf, .058f,.022f,.060f,.012f, b);
    for (int k = -2; k <= 2; k++) box(SP(k*.17f,-.80f,.92f-.03f*k*k), hup, hf, .008f,.016f,.007f,.003f, BON); ell(SP(0,-.28f,1.0f), hup, hf, .014f,.022f,.02f, EYE);
    for (int s = -1; s <= 1; s += 2) { ell(SP(s*.37f,.04f,.86f), hup, hf, .036f,.036f,.034f, EYE); ell(SP(s*.37f,.02f,1.08f), hup, hf, .014f,.014f,.014f, ey); }
    ell(U(.22f,.52f,0), Ud(.5f,1,0), FWD, .092f,.055f,.095f, rust); cone(SP(-.95f,.55f,0), SP(.95f,.55f,0), .02f,.02f, rust); ell(SP(0,.55f,-.08f), hup, hf, .121f,.080f,.136f, rust); cone(SP(0,1.1f,0), SP(0,1.7f,0), .022f,.003f, rust);
    V h = r.hand[0], w = r.wd, sd = norm(cross(w, v(.3f,.2f,1))); cone(sub(h, mul(w,.09f)), add(h, mul(w,.07f)), .017f,.017f, LEA); ell(sub(h,mul(w,.11f)), UPV, FWD, .026f,.026f,.026f, rust); cone(add(add(h,mul(w,.08f)), mul(sd,.09f)), sub(add(h,mul(w,.08f)), mul(sd,.09f)), .017f,.017f, rust);
    V up = w; box(add(h, mul(w,.39f)), up, norm(cross(sd, w)), .034f,.30f,.010f,.006f, M(.60f,.55f,.52f,STEEL)); cone(add(h, mul(w,.67f)), add(h, mul(w,.78f)), .028f,.003f, M(.60f,.55f,.52f,STEEL));
}
static void brute(Pose q) {
    Mat hide = M(.58f,.28f,.11f,HIDE), belly = M(.72f,.44f,.24f,HIDE), dk = M(.34f,.17f,.09f,HIDE), ir = M(.34f,.33f,.38f,STEEL), ey = M(1.0f,.85f,.20f,GLOW), horn = M(.70f,.62f,.48f,BONEM);
    Rig r = rig(q, 0, .74f, .19f, 1.36f, .38f, .33f, .38f, .26f, .18f);
    legs(&r, .165f,.120f,.090f, hide, dk, ir); for (int i = 0; i < 2; i++) { ell(add(r.knee[i], v(0,0,.05f)), UPV, FWD, .11f,.12f,.08f, ir); cone(add(r.foot[i], v(0,.0f,-.03f)), add(r.foot[i], v(0,-.01f,.17f)), .078f,.062f, ir); }
    ell(U(0,.10f,.03f), Ud(0,1,0), Ud(0,0,1), .30f,.27f,.27f, hide); sm(ell(U(0,.14f,.13f), Ud(0,1,0), Ud(0,0,1), .235f,.23f,.21f, belly), .05f); sm(ell(U(0,.45f,0), Ud(0,1,0), Ud(0,0,1), .385f,.25f,.25f, hide), .09f); sm(ell(U(0,.62f,-.10f), Ud(0,1,0), Ud(0,0,1), .25f,.15f,.18f, hide), .08f);
    for (int s = -1; s <= 1; s += 2) sm(ell(U(s*.16f,.44f,.20f), Ud(0,1,0), Ud(s*.2f,.1f,1), .15f,.11f,.08f, hide), .03f);
    strap(-.32f,.62f,.26f,.05f,.28f,.036f,LEA); belt(-.02f,.315f, LEA, BON); ell(U(0,-.02f,.34f), Ud(0,1,0), Ud(0,0,1), .075f,.085f,.055f, BON); for (int s=-1;s<=1;s+=2) ell(U(s*.028f,-.01f,.388f), UPV, FWD, .018f,.021f,.014f, EYE); skirt(U(0,.0f,0), U(0,-.36f,.03f), .29f,.35f,.035f, 7, 1, q.t*6, M(.28f,.17f,.12f,FUR));
    float y = .70f, rr = .19f; headc = U(0,y,.19f); hup = Ud(0,1,0); hf = Ud(0,-.15f,1);
    #define BP(x,yy,z) U((x)*rr, y+(yy)*rr, .19f+(z)*rr)
    sm(ell(headc, hup, hf, .165f,.165f,.170f, hide), .04f); sm(ell(BP(0,-.55f,.50f), hup, hf, .135f,.095f,.115f, hide), .03f); sm(cone(BP(-.5f,.30f,.75f), BP(.5f,.30f,.75f), .048f,.048f, dk), .02f); sm(ell(BP(0,-.12f,.98f), hup, hf, .050f,.038f,.045f, hide), .02f); cone(BP(-.42f,-.62f,.98f), BP(.42f,-.62f,.98f), .022f,.022f, EYE);
    for (int s = -1; s <= 1; s += 2) { ell(BP(s*.38f,.08f,.90f), hup, hf, .032f,.024f,.03f, ey); cone(BP(s*.42f,-.68f,.95f), BP(s*.52f,-.05f,1.15f), .034f,.004f, horn); V a = BP(s*.70f,.55f,0), b = add(a, Ud(s*.20f,.05f,0)), c = add(b, Ud(s*.10f,.20f,.10f)); cone(a,b,.070f,.052f,horn); sm(cone(b,c,.052f,.005f,horn),.01f);
        for (int k = 0; k < 2; k++) ell(U(s*(.42f+.05f*k),.64f-.09f*k,0), Ud(s*(.6f+.2f*k),1,0), FWD, .205f-.02f*k,.105f,.205f-.02f*k, ir); for (int k = 0; k < 3; k++) { V p = U(s*(.36f+.09f*k),.73f-.035f*k,.0f); cone(p, add(p, Ud(s*(.04f+.06f*k),.19f-.03f*k,0)), .036f,.003f, BRIGHT); } }
    for (int i = 0; i < 2; i++) { arm(&r, i, .135f,.105f,.090f, hide, hide, dk); bracer(&r, i, .110f, ir, IRON); }
    V h = r.hand[0], w = r.wd; V sd = norm(cross(cross(w, q.anim == ATTACK && q.step < 2 ? UPV : v(1,0,.2f)), w)); cone(sub(h, mul(w,.22f)), add(h, mul(w,.55f)), .034f,.036f, OAK); V hd = add(h, mul(w,.52f)); box(hd, w, sd, .055f,.10f,.10f,.02f, ir); blade(add(hd, mul(sd,.20f)), sd, w, .30f,.036f,.62f, BRIGHT); cone(sub(hd, mul(sd,.08f)), sub(hd, mul(sd,.26f)), .05f,.004f, BRIGHT);
}
static void guardian(Pose q) {
    Mat hide = M(.30f,.09f,.26f,HIDE), lite = M(.46f,.17f,.36f,HIDE), dk = M(.15f,.06f,.14f,HIDE), wing = M(.30f,.05f,.13f,HIDE), mg = M(1.0f,.48f,.08f,GLOW), horn = M(.20f,.16f,.16f,BONEM), ey = M(1.0f,.75f,.20f,GLOW);
    Rig r = rig(q, 0, 1.05f, .20f, 1.78f, .42f, .40f, .53f, .30f, .20f);
    legs(&r, .185f,.120f,.075f, hide, dk, dk); for (int i = 0; i < 2; i++) { claws(add(r.foot[i], v(0,.0f,.10f)), FWD, .17f,.040f, horn); cone(r.knee[i], add(r.knee[i], v(0,.10f,.14f)), .05f,.003f, horn); }
    ell(U(0,.08f,0), Ud(0,1,0), Ud(0,0,1), .25f,.24f,.20f, hide); sm(ell(U(0,.32f,0), Ud(0,1,0), Ud(0,0,1), .27f,.22f,.20f, hide), .08f); sm(ell(U(0,.58f,0), Ud(0,1,0), Ud(0,0,1), .42f,.25f,.26f, hide), .09f);
    for (int s = -1; s <= 1; s += 2) { sm(ell(U(s*.17f,.58f,.21f), Ud(0,1,0), Ud(s*.2f,.1f,1), .165f,.125f,.08f, lite), .025f); for (int k = 0; k < 3; k++) sm(ell(U(s*.075f,.36f-.115f*k,.19f), UPV, FWD, .068f,.055f,.045f, lite), .015f); }
    ell(U(0,.52f,.265f), Ud(0,1,0), Ud(0,0,1), .055f,.080f,.040f, mg); for (int k = 0; k < 7; k++) { float a = k*.9f+.3f; V p0 = U(.07f*cosf(a),.52f+.09f*sinf(a),.27f), p1 = U(.17f*cosf(a+.25f),.52f+.18f*sinf(a+.25f),.255f-.02f); cone(p0,p1,.013f,.006f,mg); }
    for (int k = 0; k < 7; k++) cone(U(0,.78f-.12f*k,-.22f+.01f*k), U(0,.87f-.12f*k,-.38f+.02f*k), .045f,.004f, horn);
    { V a = U(0,.0f,-.17f), b = add(a, v(.12f*wave(q.t,0),-.35f,-.35f)), c = add(b, v(.22f*wave(q.t,1),-.18f,-.36f)), d = add(c, v(.12f*wave(q.t,2),.16f,-.26f)); cone(a,b,.12f,.08f,hide); sm(cone(b,c,.08f,.05f,hide),.03f); sm(cone(c,d,.05f,.028f,hide),.02f); cone(d, add(d, v(0,.20f,-.06f)), .065f,.004f, horn); }
    skirt(U(0,.05f,0), U(0,-.45f,.03f), .24f,.32f,.05f, 6, 1, q.t*6, M(.20f,.07f,.10f,CLOTH)); belt(.03f,.265f, DLEA, GOLDM);
    float fl = q.anim == DEATH ? -.35f*q.t : .10f*wave(q.t,0) + .25f*r.blow;
    for (int s = -1; s <= 1; s += 2) { V a = U(s*.20f,.72f,-.20f), b = U(s*.78f,1.18f+fl,-.44f), c[4] = { U(s*1.50f,.78f+fl*1.6f,-.52f), U(s*1.24f,.20f+fl,-.50f), U(s*.86f,-.06f+fl*.5f,-.44f), U(s*.46f,.02f,-.34f) };
        cone(a,b,.062f,.044f,dk); cone(b, add(b, Ud(0,.20f,.02f)), .034f,.003f, horn); for (int k = 0; k < 4; k++) cone(b, c[k], .034f,.010f, dk);
        V prev = b; (void)prev; for (int k = -1; k < 4; k++) { V e0 = k < 0 ? c[0] : c[k], e1 = k < 0 ? c[0] : k == 3 ? a : c[k+1]; if (k < 0) continue; for (int j = 0; j < 9; j++) { float f = (j+.5f)/9; V m = lerp(e0, e1, f); m = lerp(m, b, .16f*sinf(f*PI)); V top = lerp(b, k == 3 ? lerp(a,b,.0f+1-f) : b, 1); float wd = len(sub(e1,e0))/9*.62f; Prim *w = cone(top, m, .012f, .012f, wing); (void)wd; w->t = SLAB; V d = sub(m, top); w->p[0] = len(d); w->Y = norm(d); V nn = norm(cross(sub(e0,b), sub(e1,b))); w->X = norm(cross(nn, w->Y)); w->Z = cross(w->X, w->Y); w->p[1] = .02f + (k==3 ? wd : 0); w->p[2] = wd*1.15f; w->p[3] = 0; w->p[4] = 0; w->br += wd; } } }
    float y = .92f, rr = .20f; headc = U(0,y,.20f); hup = Ud(0,1,0); hf = Ud(0,-.12f,1); cone(U(0,.70f,.0f), headc, .15f,.12f, hide);
    #define DP(x,yy,z) U((x)*rr, y+(yy)*rr, .20f+(z)*rr)
    sm(ell(headc, hup, hf, .155f,.170f,.175f, hide), .03f); sm(cone(DP(0,-.35f,.6f), DP(0,-.50f,1.25f), .110f,.075f, hide), .04f); sm(cone(DP(-.5f,.38f,.72f), DP(.5f,.38f,.72f), .042f,.042f, dk), .02f); box(DP(0,-.85f-.2f*r.blow,.95f), hup, hf, .075f,.024f,.105f,.018f, hide); ell(DP(0,-.68f,1.1f), hup, hf, .072f,.026f+.02f*r.blow,.10f, mg);
    for (int k = -2; k <= 2; k++) { V t = DP(k*.17f,-.62f,1.50f-.06f*k*k); cone(t, add(t, v(0,-.06f,0)), .013f,.002f, BON); }
    for (int s = -1; s <= 1; s += 2) { ell(DP(s*.40f,.16f,.86f), hup, hf, .034f,.024f,.03f, ey); V a = DP(s*.55f,.65f,.1f), b = add(a, Ud(s*.22f,.10f,-.08f)), c = add(b, Ud(s*.12f,.24f,.02f)), d = add(c, Ud(-s*.10f,.22f,.10f)); cone(a,b,.080f,.066f,horn); sm(cone(b,c,.066f,.044f,horn),.01f); sm(cone(c,d,.044f,.004f,horn),.01f); cone(DP(s*.75f,.0f,.1f), DP(s*1.5f,.35f,-.4f), .045f,.004f, hide);
        for (int k = 0; k < 3; k++) { V p = U(s*(.36f+.08f*k),.80f-.05f*k,-.02f); cone(p, add(p, Ud(s*(.08f+.06f*k),.22f-.04f*k,-.05f)), .050f,.004f, horn); } }
    for (int i = 0; i < 2; i++) { arm(&r, i, .140f,.098f,.080f, hide, hide, dk); bracer(&r, i, .100f, M(.24f,.20f,.24f,STEEL), GOLDM); V d = norm(sub(r.hand[i], r.elbow[i])); claws(r.hand[i], norm(add(d, Ud(0,0,.4f))), .26f,.032f, horn); ell(r.hand[i], UPV, FWD, .05f,.05f,.05f, dk); }
}
// ---- props, one frame each
static void barrel(Pose q) { (void)q; tilt = sink = 0; Mat w = M(.42f,.26f,.14f,WOOD); for (int k = 0; k < 14; k++) { float a = k*2*PI/14, c = cosf(a), s = sinf(a); V p0 = v(c*.225f,.04f,s*.225f), p1 = v(c*.275f,.33f,s*.275f), p2 = v(c*.225f,.64f,s*.225f); float t = .85f + .3f*hashf(k,3,1); Mat m = M(.42f*t,.26f*t,.14f*t,WOOD); cone(p0,p1,.058f,.062f,m); cone(p1,p2,.062f,.058f,m); }
    cyl(v(0,.62f,0), UPV, .235f,.02f,.005f, w); for (int k = -2; k <= 2; k++) box(v(k*.09f,.642f,0), UPV, FWD, .042f,.008f,sqrtf(.055f-k*k*.0081f),.004f, M(.50f,.33f,.18f,WOOD)); torus(v(0,.12f,0), UPV, .292f,.024f, IRON); torus(v(0,.55f,0), UPV, .292f,.024f, IRON); torus(v(0,.66f,0), UPV, .268f,.018f, IRON); }
static void crate(Pose q) { (void)q; tilt = sink = 0; Mat w = M(.50f,.35f,.19f,WOOD), d = M(.34f,.22f,.12f,WOOD); box(v(0,.29f,0), UPV, FWD, .27f,.27f,.27f,.01f, d); for (int k = -2; k <= 2; k++) { box(v(k*.108f,.29f,.275f), UPV, FWD, .049f,.27f,.012f,.006f, w); box(v(.275f,.29f,k*.108f), UPV, FWD, .012f,.27f,.049f,.006f, w); box(v(-.275f,.29f,k*.108f), UPV, FWD, .012f,.27f,.049f,.006f, w); box(v(k*.108f,.565f,0), UPV, FWD, .049f,.012f,.27f,.006f, w); }
    for (int s = -1; s <= 1; s += 2) for (int t = -1; t <= 1; t += 2) { box(v(s*.262f,.29f,t*.262f), UPV, FWD, .040f,.29f,.040f,.008f, d); box(v(0,.29f+s*.255f,t*.285f), UPV, FWD, .27f,.036f,.018f,.008f, d); box(v(t*.285f,.29f+s*.255f,0), UPV, FWD, .018f,.036f,.27f,.008f, d); ell(v(s*.262f,.50f,t*.306f), UPV, FWD, .015f,.015f,.012f, IRON); ell(v(s*.262f,.08f,t*.306f), UPV, FWD, .015f,.015f,.012f, IRON); }
    cone(v(-.20f,.09f,.300f), v(.20f,.49f,.300f), .030f,.030f, d); }
static void urn(Pose q) { (void)q; tilt = sink = 0; Mat c = M(.58f,.30f,.18f,STONE), b = M(.30f,.16f,.12f,STONE), g = M(.80f,.60f,.30f,STONE); cyl(v(0,.03f,0), UPV, .13f,.03f,.012f, b); ell(v(0,.27f,0), UPV, FWD, .235f,.235f,.235f, c); sm(cone(v(0,.44f,0), v(0,.55f,0), .11f,.10f, c), .04f); torus(v(0,.58f,0), UPV, .115f,.030f, c); cyl(v(0,.592f,0), UPV, .095f,.012f,.004f, EYE); torus(v(0,.32f,0), UPV, .228f,.016f, g); torus(v(0,.22f,0), UPV, .226f,.012f, b);
    for (int k = 0; k < 12; k++) { float a = k*PI/6; ell(v(.236f*cosf(a),.27f,.236f*sinf(a)), UPV, FWD, .022f,.026f,.022f, g); } for (int s = -1; s <= 1; s += 2) torus(v(s*.165f,.47f,0), FWD, .070f,.020f, c); }
static void brazier(Pose q) { (void)q; tilt = sink = 0; Mat st = M(.40f,.38f,.40f,STONE), ir = M(.30f,.28f,.30f,STEEL), co = M(1.0f,.42f,.08f,GLOW); cyl(v(0,.05f,0), UPV, .22f,.05f,.02f, st); cyl(v(0,.12f,0), UPV, .16f,.03f,.01f, st); cone(v(0,.12f,0), v(0,.50f,0), .085f,.060f, st); torus(v(0,.32f,0), UPV, .075f,.022f, ir); cone(v(0,.52f,0), v(0,.70f,0), .10f,.235f, ir); cyl(v(0,.80f,0), UPV, .262f,.10f,.01f, ir); torus(v(0,.90f,0), UPV, .262f,.030f, ir); cyl(v(0,.905f,0), UPV, .235f,.012f,.004f, co); for (int k = 0; k < 9; k++) { float a = k*2.4f, r = .05f+.018f*k; ell(v(r*cosf(a),.925f,r*sinf(a)), v(.3f,1,.2f), FWD, .055f,.040f,.050f, k%3 ? M(.16f,.10f,.09f,STONE) : co); } for (int k = 0; k < 6; k++) { float a = k*PI/3; V o = v(cosf(a),0,sinf(a)); cone(add(mul(o,.275f), v(0,.88f,0)), add(mul(o,.33f), v(0,1.03f,0)), .024f,.004f, ir); } }

typedef struct { const char *name; void (*f)(Pose); float ppu; int W, H; float ax, ay; int dirs, idle, walk, atk, steps, death; float elev; } Def;
int main(int argc, char **argv) {
    // ppu: pixels per unit; frames: idle, walk, attack x steps, death
    Def defs[] = {
        {"barbarian", barbarian, 92, 520, 440, 260, 300, 5, 4, 8, 5, 3, 4, .66f}, {"wizard", wizard, 92, 520, 440, 260, 300, 5, 4, 8, 5, 1, 4, .66f}, {"monk", monk, 92, 520, 440, 260, 300, 5, 4, 8, 5, 3, 4, .66f},
        {"necromancer", necromancer, 92, 520, 440, 260, 300, 5, 4, 8, 5, 1, 4, .66f}, {"hunter", hunter, 92, 520, 440, 260, 300, 5, 4, 8, 5, 1, 4, .66f}, {"crusader", crusader, 92, 520, 440, 260, 300, 5, 4, 8, 5, 3, 4, .66f},
        {"imp", imp, 78, 340, 300, 170, 200, 5, 1, 8, 5, 1, 5, .66f}, {"ghoul", ghoul, 78, 340, 300, 170, 200, 5, 1, 8, 5, 1, 5, .66f}, {"skeleton", skeleton, 78, 460, 380, 230, 250, 5, 1, 8, 5, 1, 5, .66f},
        {"brute", brute, 100, 600, 480, 300, 310, 5, 1, 8, 5, 1, 5, .66f}, {"guardian", guardian, 92, 620, 560, 310, 370, 5, 1, 6, 5, 1, 5, .66f},
        {"barrel", barrel, 92, 120, 120, 60, 80, 1, 1, 0, 0, 0, 0, .75f}, {"crate", crate, 92, 120, 120, 60, 80, 1, 1, 0, 0, 0, 0, .75f}, {"urn", urn, 92, 120, 120, 60, 80, 1, 1, 0, 0, 0, 0, .75f}, {"brazier", brazier, 92, 160, 180, 80, 130, 1, 1, 0, 0, 0, 0, .75f} };
    const char *out = argv[1], *only = argc > 2 ? argv[2] : ""; int test = argc > 3; // test: a few frames only
    for (unsigned i = 0; i < sizeof defs/sizeof *defs; i++) {
        Def *d = &defs[i]; if (*only && !strstr(only, d->name)) continue;
        char path[512]; snprintf(path, sizeof path, "%s/%s.raw", out, d->name); FILE *f = fopen(path, "wb"); int nf = d->idle + d->walk + d->atk*d->steps + d->death;
        unsigned char *px = malloc(d->W*d->H*4); int hd[8] = { d->W, d->H, (int)d->ax, (int)d->ay, d->dirs, nf, (int)d->ppu, 0 }; fwrite(hd, 4, 8, f);
        for (int dir = 0; dir < d->dirs; dir++) for (int k = 0; k < nf; k++) {
            Pose q = {0}; int n = k;
            if (n < d->idle) { q.anim = IDLE; q.t = (float)n/d->idle; } else if ((n -= d->idle) < d->walk) { q.anim = WALK; q.t = (float)n/d->walk; }
            else if ((n -= d->walk) < d->atk*d->steps) { q.anim = ATTACK; q.step = n/d->atk; q.t = (n%d->atk + .5f)/d->atk; if (d->steps == 1) q.step = i == 9 ? 2 : 0; } else { n -= d->atk*d->steps; q.anim = DEATH; q.t = (n+1.f)/d->death; }
            if (test && !((dir == 0 && k == 0) || (dir == 1 && (k == 0 || k == d->idle+1 || k == d->idle+d->walk || k == d->idle+d->walk+2 || k == nf-1)) || (dir == 2 && k == d->idle+3) || (dir == 4 && k == 0))) { memset(px, 0, d->W*d->H*4); fwrite(px, 1, d->W*d->H*4, f); continue; }
            NP = 0; d->f(q); if (NP > 250) { fprintf(stderr, "too many primitives in %s\n", d->name); return 1; }
            render(px, d->W, d->H, d->ax, d->ay, d->ppu, d->dirs == 1 ? .5f : dir*PI/4, d->elev); fwrite(px, 1, d->W*d->H*4, f);
        }
        fclose(f); free(px); fprintf(stderr, "%s: %d parts, %d frames\n", d->name, NP, nf*d->dirs);
    }
    return 0;
}
