//! Glowing extras a hero can wear: wings, an aura, an enchanted weapon, footprints and a small
//! companion. None of them affects play.

use macroquad::prelude::*;

use crate::actors::{Cast, Marks, Stage};
use crate::art::{alpha, bolt, decal, fire, glow, hash, mix, patch, scale, smoke, stamp, unit, Art};
use crate::art::{draw_line, draw_triangle};
use crate::art::{BEAM, BUBBLE, DOT, EMBER, GLOW, LEAF, MIST, RAYS, RING, RUNE, SHADE, SOLID, SPARK, STAR, WISP};
use crate::dungeon::{Lights, View, SQUASH};
use crate::fx::streak;
use crate::game::{Game, TAU};
use crate::look::Part;

const FLAME: Color = Color::new(1.0, 0.46, 0.10, 1.0);
const ICE: Color = Color::new(0.55, 0.86, 1.0, 1.0);
const STORM: Color = Color::new(0.62, 0.70, 1.0, 1.0);
const GLOOM: Color = Color::new(0.58, 0.20, 0.90, 1.0);
const PETAL: Color = Color::new(1.0, 0.52, 0.72, 1.0);
const SUNNY: Color = Color::new(1.0, 0.82, 0.38, 1.0);

const GILT: Color = Color::new(1.0, 0.74, 0.26, 1.0);

/// One length of a ribbon of light, `a` wide at its start and `b` at its end.
fn ribbon(from: Vec2, to: Vec2, a: f32, b: f32, c: Color, k: (f32, f32)) {
    let side = (to - from).normalize_or_zero().perp();
    patch(BEAM, [from - side * a, to - side * b, to + side * b, from + side * a], [alpha(c, k.0), alpha(c, k.1), alpha(c, k.1), alpha(c, k.0)], 1.0, 0.5);
}

/// Three lights that circle The Golden Mask at heights of their own, each drawing a ribbon after it. `front`
/// draws what is on the near side of him, and otherwise what is behind.
fn circling(feet: Vec2, high: f32, t: f32, front: bool, flare: f32) {
    const LONG: usize = 22;
    let k = high / 120.0;
    for i in 0..3u32 {
        let n = i as f32;
        let way = if i == 1 { -1.0 } else { 1.0 };
        let head = way * t * (1.55 + 0.30 * n) + n * TAU / 3.0;
        let up = high * (0.24 + 0.27 * n + 0.09 * (t * 0.8 + n * 2.1).sin());
        let at = |a: f32| {
            let (s, c) = a.sin_cos();
            let r = (57.0 - 7.0 * n + 5.0 * (a * 2.0 + t).sin()) * k;
            // Seen from above, and each tipped its own way.
            (feet + vec2(c * r, s * r * 0.46 - up + c * r * (0.24 - 0.24 * n)), s)
        };
        for j in 0..LONG {
            let (a, b) = (head - way * j as f32 * 0.105, head - way * (j + 1) as f32 * 0.105);
            let ((p, near), (q, _)) = (at(a), at(b));
            if (near >= 0.0) == front {
                let left = |j: usize| (1.0 - j as f32 / LONG as f32).powf(1.5) * flare;
                ribbon(p, q, 13.0 * k * (0.35 + 0.65 * left(j)), 13.0 * k * (0.35 + 0.65 * left(j + 1)), GILT, (0.85 * left(j), 0.85 * left(j + 1)));
            }
        }
        let (p, near) = at(head);
        if (near >= 0.0) == front {
            glow(p, 21.0 * k, 21.0 * k, alpha(GILT, 0.85 * flare));
            stamp(STAR, p, vec2(17.0, 17.0) * k, t * 2.6 + n, alpha(GILT, flare), 1.0, 1.0);
        }
    }
}

/// The golden light about The Golden Mask, `high` pixels tall: rays that turn and a halo behind him with rings
/// of light at his feet, lights that circle him, and sparks that rise before him. He stands at `feet`; `flare`
/// is 1, and more while he gives.
pub fn gilded(feet: Vec2, high: f32, t: f32, front: bool, flare: f32) {
    let k = high / 120.0;
    let beat = 0.5 + 0.5 * (t * 1.7).sin();
    let mid = feet - vec2(0.0, high * 0.56);
    if front {
        circling(feet, high, t, true, flare);
        for i in 0..26u32 {
            let (a, b, c) = (unit(i, 11), unit(i, 12), unit(i, 13));
            let age = (t * (0.18 + 0.14 * b) + a).fract();
            let round = c * TAU + t * (0.7 + 0.5 * a);
            let r = (30.0 + 26.0 * b) * (1.0 - 0.35 * age) * k;
            let at = feet + vec2(round.cos() * r, round.sin() * r * SQUASH * 0.7 - age * high * 1.18);
            let shine = (age * 7.0).min(1.0) * (1.0 - age).powf(0.7) * (0.75 + 0.25 * (t * 9.0 + a * 40.0).sin());
            let size = (2.4 + 3.4 * c) * k;
            stamp(SPARK, at, vec2(size, size), 0.0, alpha(GILT, shine), 1.0, 1.0);
            if i % 4 == 0 {
                stamp(STAR, at, vec2(size, size) * 2.6, t + a * TAU, alpha(GILT, shine * 0.8), 1.0, 1.0);
            }
        }
        return;
    }
    decal(GLOW, feet, vec2(118.0, 118.0) * k, 0.0, alpha(GILT, (0.50 + 0.14 * beat) * flare), 1.0, 0.0);
    decal(RING, feet, vec2(66.0, 66.0) * k, t * 0.55, alpha(GILT, 0.95), 1.0, 0.5);
    decal(RING, feet, vec2(51.0, 51.0) * k, -t * 0.85, alpha(GILT, 0.55), 1.0, 0.3);
    // A ring that keeps running out from him over the ground.
    let out = (t * 0.42).fract();
    decal(RING, feet, vec2(66.0, 66.0) * k * (1.0 + 0.75 * out), 0.0, alpha(GILT, 0.60 * (1.0 - out) * flare), 1.0, 0.0);
    stamp(RAYS, mid, vec2(152.0, 152.0) * k * (0.95 + 0.07 * beat), t * 0.20, alpha(GILT, (0.46 + 0.12 * beat) * flare), 1.0, 0.0);
    stamp(RAYS, mid, vec2(116.0, 116.0) * k * (1.02 - 0.05 * beat), -t * 0.31 + 0.4, alpha(GILT, 0.40 * flare), 1.0, 0.0);
    glow(mid, 62.0 * k, 92.0 * k, alpha(GILT, (0.66 + 0.14 * beat) * flare));
    glow(feet - vec2(0.0, high * 0.86), 40.0 * k, 40.0 * k, alpha(GILT, (0.42 + 0.16 * beat) * flare));
    circling(feet, high, t, false, flare);
}

/// What a hero stands on: a shadow close under them, a pool of their own colour and a ring in four
/// parts, all flat on the floor. `air` is how far off the ground they are, from 0 to 1.
pub fn footing(feet: Vec2, hue: Color, t: f32, air: f32) {
    let down = 1.0 - 0.6 * air;
    decal(SHADE, feet, vec2(30.0, 30.0) * (1.0 + 0.5 * air), 0.0, alpha(WHITE, 0.75 * down), 0.0, 0.0);
    decal(GLOW, feet, vec2(78.0, 78.0), 0.0, alpha(hue, 0.20 * down), 1.0, 0.0);
    let spin = t * 0.5;
    for part in 0..4 {
        for i in 0..5 {
            let a = spin + part as f32 * 1.5708 + i as f32 * 0.21;
            let at = |a: f32, r: f32| feet + floor_way(vec2(a.cos(), a.sin()) * r, feet);
            patch(SOLID, [at(a, 52.0), at(a + 0.21, 52.0), at(a + 0.21, 46.0), at(a, 46.0)], [alpha(hue, 0.85 * down); 4], 1.0, 0.3);
        }
    }
}

/// A step along the floor as it shows on the screen: foreshortened like every ring and rune.
fn floor_way(v: Vec2, at: Vec2) -> Vec2 {
    let depth = crate::art::depth();
    vec2(v.x, v.y * SQUASH) * depth.size(at.y)
}

/// The blue circle a played Duce always stands in, flat on the ground.
pub fn circle(feet: Vec2, t: f32) {
    let c = Color::new(0.45, 0.72, 1.0, 1.0);
    decal(GLOW, feet, vec2(96.0, 96.0), 0.0, alpha(c, 0.22), 1.0, 0.0);
    decal(RUNE, feet, vec2(64.0, 64.0), t * 0.35, alpha(c, 0.75), 1.0, 0.3);
    decal(RING, feet, vec2(76.0, 76.0), 0.0, alpha(c, 0.95), 1.0, 0.4);
}

const JADE: Color = Color::new(0.16, 0.95, 0.34, 1.0);
const PITCH: Color = Color::new(0.004, 0.010, 0.006, 1.0);

/// The aura of Duce The Maker, `high` pixels tall: black smoke and black flames that rise about him, edged in green, with
/// gold sparks blown up through them. `front` draws what is before him, and otherwise what is behind.
pub fn forged(feet: Vec2, high: f32, t: f32, front: bool, much: f32) {
    if much <= 0.0 {
        return;
    }
    let alpha = |c: Color, a: f32| alpha(c, a * much);
    let k = high / 120.0;
    let beat = 0.5 + 0.5 * (t * 1.5).sin();
    let mid = feet - vec2(0.0, high * 0.52);
    if !front {
        decal(GLOW, feet, vec2(98.0, 98.0) * k, 0.0, alpha(JADE, 0.46 + 0.10 * beat), 1.0, 0.0);
        decal(SHADE, feet, vec2(62.0, 62.0) * k, 0.0, alpha(WHITE, 0.85), 0.0, 0.0);
        decal(RING, feet, vec2(64.0, 64.0) * k, t * 0.45, alpha(GILT, 0.90), 1.0, 0.4);
        decal(RING, feet, vec2(52.0, 52.0) * k, -t * 0.70, alpha(JADE, 0.80), 1.0, 0.3);
        // Green light first and the dark over it, so that the black has an edge to be seen by.
        glow(mid, 60.0 * k, 88.0 * k, alpha(JADE, 0.50 + 0.10 * beat));
        stamp(RAYS, mid, vec2(112.0, 112.0) * k * (0.96 + 0.06 * beat), t * 0.16, alpha(GILT, 0.40), 1.0, 0.0);
    }
    // Tongues of black all round him, each with a green one a little larger behind it.
    let many = if front { 6 } else { 13 };
    for i in 0..many {
        let n = i + if front { 40 } else { 0 };
        let a = if front { 0.35 + (TAU / 2.0 - 0.7) * (i as f32 + 0.5) / many as f32 } else { -0.35 - (TAU / 2.0 - 0.7) * (i as f32 + 0.5) / many as f32 };
        let sway = (t * (1.3 + unit(n, 3)) + unit(n, 4) * TAU).sin();
        let foot = feet + vec2(a.cos() * 41.0, a.sin() * 41.0 * SQUASH) * k;
        let tall = if front { 15.0 + 8.0 * unit(n, 5) } else { 38.0 + 22.0 * unit(n, 5) } * (0.88 + 0.12 * sway) * k;
        let wide = if front { 11.0 } else { 17.0 } * k;
        let at = foot + vec2(sway * 3.0 * k, -tall * 0.72);
        stamp(fire(t * 0.8, n * 3), at, vec2(wide * 1.35, tall * 1.14), 0.0, alpha(if n.is_multiple_of(3) { GILT } else { JADE }, 0.80), 1.0, 0.2);
        stamp(fire(t * 0.8, n * 3), at + vec2(0.0, tall * 0.08), vec2(wide, tall), 0.0, alpha(PITCH, 0.95), 0.0, 0.0);
    }
    // Smoke that climbs past his shoulders and thins out.
    for i in 0..if front { 3 } else { 9u32 } {
        let n = i + if front { 60 } else { 20 };
        let age = (t * (0.20 + 0.10 * unit(n, 1)) + unit(n, 2)).fract();
        let x = ((unit(n, 3) - 0.5) * 78.0 + 7.0 * (t * 0.9 + unit(n, 4) * TAU).sin()) * k;
        let at = feet + vec2(x, -age * high * if front { 0.45 } else { 1.12 });
        let r = (13.0 + 17.0 * age) * k;
        stamp(smoke(n), at, vec2(r, r), t * 0.4 + n as f32, alpha(PITCH, if front { 0.34 } else { 0.62 } * (1.0 - age) * (age * 6.0).min(1.0)), 0.0, 0.0);
    }
    // Sparks off the anvil: gold and green by turns.
    for i in 0..if front { 12 } else { 14u32 } {
        let n = i + if front { 80 } else { 100 };
        let age = (t * (0.32 + 0.26 * unit(n, 1)) + unit(n, 2)).fract();
        let a = unit(n, 3) * TAU / 2.0 * if front { 1.0 } else { -1.0 } + 0.5 * (t * 0.6).sin();
        let r = (30.0 + 22.0 * unit(n, 4)) * (1.0 - 0.3 * age) * k;
        let at = feet + vec2(a.cos() * r + 5.0 * k * (t * 3.0 + n as f32).sin(), a.sin() * r * SQUASH * 0.7 - age * high * (0.7 + 0.5 * unit(n, 5)));
        let size = (2.0 + 2.4 * unit(n, 6)) * k;
        stamp(SPARK, at, vec2(size, size), 0.0, alpha(if i.is_multiple_of(3) { JADE } else { GILT }, (age * 8.0).min(1.0) * (1.0 - age)), 1.0, 1.0);
    }
}

/// What lies at his feet once he has said his piece, and goes with the light about his shape: a gold ring round a green one.
pub fn settled(feet: Vec2, high: f32, t: f32, much: f32) {
    if much <= 0.0 {
        return;
    }
    let k = high / 120.0;
    let beat = 0.5 + 0.5 * (t * 1.6).sin();
    let at = feet - vec2(0.0, 1.0 * k);
    for (r, c, a) in [(50.0, GILT, 0.95), (48.0, SUNNY, 0.60), (42.0, JADE, 0.95), (40.0, JADE, 0.55)] {
        stamp(RING, at, vec2(1.0, 0.40) * r * k, 0.0, alpha(c, a * much * (0.85 + 0.15 * beat)), 1.0, 0.2);
    }
    glow(at, 52.0 * k, 21.0 * k, alpha(JADE, 0.26 * much));
}

/// The light of his aura flowing into the golden arrow: out of `from` and over the ground to `to`. `far` is how
/// much of the way it has come, from 0 to 1, and `k` how bright it is.
pub fn gift(from: Vec2, to: Vec2, far: f32, k: f32, t: f32) {
    const PARTS: usize = 28;
    let gap = to - from;
    let long = gap.length().max(1.0);
    let side = gap.perp() / long;
    let bend = from.lerp(to, 0.45) - vec2(0.0, 22.0 + long * 0.17);
    let at = |u: f32| from * ((1.0 - u) * (1.0 - u)) + bend * (2.0 * u * (1.0 - u)) + to * (u * u);
    let belly = |u: f32| (u * std::f32::consts::PI).sin();
    // One broad soft beam, and two bright cords wound about each other inside it.
    for (wide, shine, wind) in [(34.0, 0.42, 0.0), (9.5, 0.95, 1.0), (9.5, 0.95, -1.0)] {
        let p = |u: f32| at(u) + side * (wind * (u * 13.0 - t * 6.5).sin() * 9.0 * belly(u));
        for j in 0..PARTS {
            let (u, v) = (j as f32 / PARTS as f32, ((j + 1) as f32 / PARTS as f32).min(far));
            if u >= far {
                break;
            }
            // Brighter waves run along it, always towards the arrow.
            let wave = |u: f32| shine * k * (0.72 + 0.28 * (u * 16.0 - t * 9.0).sin());
            ribbon(p(u), p(v), wide * (0.45 + 0.55 * u), wide * (0.45 + 0.55 * v), GILT, (wave(u), wave(v)));
        }
    }
    for i in 0..16u32 {
        let u = (t * 0.85 + i as f32 / 16.0).fract();
        if u < far {
            let p = at(u) + side * ((unit(i, 31) - 0.5) * 30.0 * belly(u)) + vec2(0.0, (t * 5.0 + i as f32).sin() * 3.0);
            let size = 5.0 + 4.0 * unit(i, 32);
            stamp(SPARK, p, vec2(size, size), 0.0, alpha(GILT, k), 1.0, 1.0);
            if i % 3 == 0 {
                stamp(STAR, p, vec2(size, size) * 2.4, t * 3.0 + i as f32, alpha(GILT, k), 1.0, 1.0);
            }
        }
    }
    // Its foremost light, until it comes to the arrow; there it spreads and shines all round it.
    let end = at(far);
    if far < 1.0 {
        glow(end, 34.0, 34.0, alpha(GILT, k));
        stamp(STAR, end, vec2(40.0, 40.0) * (0.85 + 0.15 * (t * 11.0).sin()), t * 1.8, alpha(GILT, k), 1.0, 1.0);
    } else {
        glow(to, 58.0, 44.0, alpha(GILT, 0.55 * k));
        let out = (t * 0.9).fract();
        stamp(RAYS, to, vec2(74.0, 74.0), t * 0.7, alpha(GILT, 0.55 * k), 1.0, 0.0);
        decal(RING, to, vec2(26.0, 26.0) * (1.0 + 1.6 * out), 0.0, alpha(GILT, 0.8 * k * (1.0 - out)), 1.0, 0.3);
    }
}

/// One footprint: place, direction and age.
#[derive(Clone, Copy)]
pub struct Print {
    pub pos: Vec2,
    pub way: Vec2,
    pub age: f32,
}

/// What trails after the hero.
#[derive(Default)]
pub struct Trail {
    pub prints: Vec<Print>,
    wait: f32,
    left: bool,
    /// Where the companion hovers and how fast it is going.
    pub friend: Vec2,
    pub drift: Vec2,
}

impl Print {
    const LIFE: f32 = 1.6;
}

impl Game {
    /// Leaves footprints and keeps the companion close.
    pub fn update_adorn(&mut self, dt: f32) {
        let mirror = self.mirror_open();
        let p = &self.player;
        let (walking, way) = if mirror { (self.mirror.walking(), self.mirror.way()) } else { (p.moving && p.roll <= 0.0, p.facing.normalize_or_zero()) };
        let t = &mut self.wake;
        if mirror {
            // In front of the mirror the hero walks on the spot, so the floor moves instead.
            for q in &mut t.prints {
                q.pos -= if walking { way * 150.0 * dt } else { Vec2::ZERO };
            }
        }
        t.wait -= dt;
        if walking && t.wait <= 0.0 && p.look.get(Part::Steps) > 0 {
            t.wait = 0.17;
            t.left = !t.left;
            let side = way.perp() * if t.left { 9.0 } else { -9.0 };
            t.prints.push(Print { pos: p.pos + side + vec2(0.0, 17.0), way, age: 0.0 });
        }
        t.prints.retain_mut(|q| {
            q.age += dt;
            q.age < Print::LIFE
        });
        // The companion circles behind the hero's shoulder and swings after them.
        let a = self.time * 0.9;
        let goal = p.pos - way * 34.0 + way.perp() * 40.0 + vec2(a.cos() * 14.0, a.sin() * 10.0);
        if t.friend.distance(goal) > 700.0 || t.friend == Vec2::ZERO {
            t.friend = goal;
        }
        t.drift += ((goal - t.friend) * 26.0 - t.drift * 7.0) * dt;
        t.friend += t.drift * dt;
    }

    /// Footprints and the aura, under the figures.
    pub fn draw_adorn_floor(&self, view: &View, feet: Vec2) {
        let look = &self.player.look;
        let c = self.player.color();
        let kind = look.get(Part::Steps);
        for q in &self.wake.prints {
            if view.sees(q.pos, 60.0) {
                print(kind, view.screen(q.pos), q, 1.0, c, view.time);
            }
        }
        if !self.dead {
            aura(look.get(Part::Aura), feet, 1.0, c, view.time, false);
        }
        if look.get(Part::Friend) > 0 && !self.dead {
            stamp(SHADE, view.screen(self.wake.friend) + vec2(0.0, 12.0), vec2(15.0, 7.0), 0.0, alpha(WHITE, 0.45), 0.0, 0.0);
        }
    }

    pub fn draw_friend(&self, art: &Art, view: &View, lights: &Lights) {
        let kind = self.player.look.get(Part::Friend);
        if kind == 0 || self.dead {
            return;
        }
        let bob = (view.time * 2.3).sin() * 5.0;
        let mut at = view.screen(self.wake.friend) - vec2(0.0, 66.0 + bob);
        // Beside the hero, never across them.
        let hero = view.screen(self.player.seen_at());
        let off = at.x - hero.x;
        if (hero.y - 150.0..hero.y + 30.0).contains(&at.y) && off.abs() < 74.0 {
            at.x = hero.x + if off < 0.0 { -74.0 } else { 74.0 };
        }
        // Seen close up it hovers at the shoulder, small enough to stay in the glass.
        let close = self.mirror.near;
        if close > 0.0 {
            at.x = at.x.clamp(hero.x - 74.0 + 4.0 * close, hero.x + 74.0 - 4.0 * close);
        }
        let mut stage = Stage::new(&art.gpu);
        stage.hand = lights.lit(WHITE, self.wake.friend);
        friend(&mut stage, &art.cast, kind, at, 1.0 - 0.32 * close, self.player.color(), view.time, vec2(self.wake.drift.x, self.wake.drift.y * SQUASH) / 220.0);
    }

    /// The light the companion and the weapon give off.
    pub fn adorn_lights(&self, lights: &mut Lights) {
        let look = &self.player.look;
        let own = self.player.color();
        let bright = |c: Color, k: f32| Color::new(c.r * k, c.g * k, c.b * k, 1.0);
        let c = match look.get(Part::Friend) {
            1 | 5 | 6 => bright(own, 0.40),
            3 => Color::new(0.20, 0.62, 0.30, 1.0),
            4 => Color::new(0.80, 0.52, 0.22, 1.0),
            7 => bright(own, 0.35),
            _ => return,
        };
        lights.add(self.wake.friend, c, 170.0);
    }
}

/// A crackle of lightning between two points, `wide` pixels to each side.
fn crackle(a: Vec2, z: Vec2, wide: f32, c: Color, seed: u32) {
    let side = (z - a).normalize_or_zero().perp() * if seed.is_multiple_of(2) { wide } else { -wide };
    patch(bolt(seed / 2), [a - side, z - side, z + side, a + side], [c; 4], 1.0, 1.0);
}

/// A feather of light: a long kite, brightest at its tip, with a quill down the middle.
fn feather(root: Vec2, tip: Vec2, wide: f32, c: Color, k: f32, add: f32) {
    let side = (tip - root).normalize_or_zero().perp() * wide;
    let mid = root.lerp(tip, 0.66);
    patch(SOLID, [root, mid + side, tip, mid - side], [alpha(c, 0.06 * k), alpha(c, 0.42 * k), alpha(mix(c, WHITE, 0.5), 0.80 * k), alpha(c, 0.30 * k)], add, 0.0);
    streak(root, tip, wide * 0.42, c, 0.40 * k);
}

/// One footprint. `k` is its size.
pub fn print(kind: usize, at: Vec2, q: &Print, k: f32, own: Color, t: f32) {
    let fade = (1.0 - q.age / Print::LIFE).clamp(0.0, 1.0);
    let turn = q.way.y.atan2(q.way.x);
    let h = hash(q.pos.x as i32 / 3, q.pos.y as i32 / 3);
    let u = |n: u32| unit(h, n);
    let sole = |c: Color, add: f32| {
        // Ball and heel.
        let f = vec2(q.way.x, q.way.y * SQUASH) * k;
        decal(DOT, at + f * 4.0, vec2(12.0, 8.0) * k, turn, alpha(c, 0.9 * fade), add, 0.2);
        decal(DOT, at - f * 5.0, vec2(8.0, 6.5) * k, turn, alpha(c, 0.8 * fade), add, 0.2);
    };
    let rise = |n: u32, high: f32| at + vec2((u(n) - 0.5) * 20.0, -(q.age * (0.5 + u(n + 1)) * high)) * k;
    match kind {
        1 => {
            sole(own, 1.0);
            decal(GLOW, at, vec2(20.0, 20.0) * k, 0.0, alpha(own, 0.5 * fade), 1.0, 0.0);
        }
        2 => {
            sole(FLAME, 1.0);
            for n in 0..3 {
                stamp(EMBER, rise(n * 2, 30.0), vec2(5.0, 5.0) * k * (0.4 + fade), 0.0, alpha(FLAME, fade), 1.0, 1.0);
            }
        }
        3 => {
            decal(STAR, at, vec2(20.0, 20.0) * k * (0.6 + 0.4 * fade), u(1) * TAU, alpha(ICE, fade), 1.0, 0.6);
            decal(GLOW, at, vec2(24.0, 24.0) * k, 0.0, alpha(ICE, 0.45 * fade), 1.0, 0.0);
        }
        4 => {
            for n in 0..2 {
                let p = at + vec2((u(n) - 0.5) * 26.0, (u(n + 5) - 0.5) * 14.0) * k;
                decal(LEAF, p, vec2(7.0, 7.0) * k, u(n + 9) * TAU + q.age, alpha(mix(PETAL, WHITE, u(n + 3) * 0.4), fade), 0.0, 0.0);
            }
        }
        5 => {
            let a = u((t * 14.0) as u32) * TAU;
            let d = vec2(a.cos(), a.sin() * SQUASH) * 15.0 * k;
            crackle(at - d, at + d, 9.0 * k, alpha(STORM, fade), h.wrapping_add((t * 18.0) as u32));
            decal(GLOW, at, vec2(20.0, 20.0) * k, 0.0, alpha(STORM, 0.5 * fade), 1.0, 0.0);
        }
        6 => stamp(smoke(h), at - vec2(0.0, 6.0 + q.age * 12.0) * k, vec2(15.0, 11.0) * k * (0.7 + q.age * 0.5), u(2) * TAU, Color::new(0.16, 0.07, 0.24, 0.70 * fade), 0.0, 0.0),
        7 => {
            for n in 0..4 {
                let twinkle = (0.5 + 0.5 * (t * 9.0 + n as f32 * 2.0 + u(1) * 6.0).sin()) * fade;
                stamp(STAR, rise(n * 2, 12.0), vec2(9.0, 9.0) * k * twinkle, 0.0, alpha(mix(own, WHITE, 0.4), fade), 1.0, 1.0);
            }
        }
        _ => {}
    }
}

/// The circle a hero stands in. The nearer half is drawn after the hero, with `front` set.
pub fn aura(kind: usize, feet: Vec2, k: f32, own: Color, t: f32, front: bool) {
    // Points around the hero, on the half being drawn.
    let round = |n: u32, spin: f32, r: f32| {
        (0..n).map(move |i| (i, i as f32 / n as f32 * TAU + spin)).filter(move |(_, a)| (a.sin() > 0.0) == front)
            .map(move |(i, a)| (i, feet + vec2(a.cos(), a.sin() * SQUASH) * r * k))
    };
    match kind {
        1 if !front => {
            decal(RUNE, feet, vec2(64.0, 64.0) * k, t * 0.5, alpha(own, 0.85), 1.0, 0.3);
            decal(GLOW, feet, vec2(80.0, 80.0) * k, 0.0, alpha(own, 0.35), 1.0, 0.0);
        }
        2 => {
            if !front {
                decal(GLOW, feet, vec2(84.0, 84.0) * k, 0.0, alpha(FLAME, 0.45), 1.0, 0.0);
            }
            for (i, p) in round(15, t * 0.25, 48.0) {
                let half = vec2(12.0, 25.0) * k * (0.75 + 0.35 * unit(i, 4));
                stamp(fire(t, i * 3), p - vec2(0.0, half.y * 0.8), half, 0.0, FLAME, 1.0, 1.0);
            }
        }
        3 => {
            if !front {
                decal(GLOW, feet, vec2(86.0, 86.0) * k, 0.0, alpha(ICE, 0.40), 1.0, 0.0);
            }
            for (i, p) in round(7, t * 0.4, 44.0) {
                stamp(MIST, p - vec2(0.0, 5.0 * k), vec2(44.0, 17.0) * k, 0.0, alpha(ICE, 0.42), 0.8, 0.0);
                let up = (t * 0.6 + unit(i, 2)).fract();
                stamp(STAR, p - vec2(0.0, up * 42.0 * k), vec2(9.0, 9.0) * k * (1.0 - up), 0.0, alpha(ICE, 1.0 - up), 1.0, 1.0);
            }
        }
        4 => {
            if !front {
                decal(GLOW, feet, vec2(76.0, 76.0) * k, 0.0, alpha(STORM, 0.40 + 0.15 * (t * 23.0).sin()), 1.0, 0.0);
            }
            let beat = (t * 15.0) as u32;
            let all: Vec<(u32, Vec2)> = round(10, 0.0, 46.0).collect();
            for w in all.windows(2) {
                if unit(w[0].0 + beat * 13, 5) > 0.45 {
                    crackle(w[0].1 - vec2(0.0, 8.0 * k * unit(beat, w[0].0)), w[1].1, 13.0 * k, mix(STORM, WHITE, 0.2), beat + w[0].0);
                }
            }
        }
        5 => {
            if !front {
                decal(GLOW, feet, vec2(80.0, 80.0) * k, 0.0, alpha(GLOOM, 0.45), 1.0, 0.0);
            }
            for (i, p) in round(9, t * 0.5, 38.0) {
                let up = (t * 0.45 + unit(i, 7)).fract();
                let c = Color::new(0.13, 0.05, 0.20, 0.72 * (1.0 - up));
                stamp(smoke(i), p - vec2(0.0, up * 46.0 * k), vec2(20.0, 17.0) * k * (0.6 + 0.7 * up), t + i as f32, c, 0.0, 0.0);
            }
        }
        6 => {
            for (i, p) in round(14, t * 0.7, 50.0) {
                let high = 14.0 + 40.0 * (0.5 + 0.5 * (t * 0.9 + i as f32 * 1.7).sin());
                let c = mix(PETAL, WHITE, unit(i, 3) * 0.45);
                stamp(LEAF, p - vec2(0.0, high * k), vec2(7.0, 7.0) * k, t * (1.0 + unit(i, 6)) + i as f32, c, 0.0, 0.0);
            }
        }
        7 if !front => {
            decal(RAYS, feet, vec2(104.0, 104.0) * k, t * 0.3, alpha(SUNNY, 0.80), 1.0, 0.5);
            decal(RAYS, feet, vec2(78.0, 78.0) * k, -t * 0.4, alpha(SUNNY, 0.60), 1.0, 0.5);
            decal(GLOW, feet, vec2(74.0, 74.0) * k, 0.0, alpha(SUNNY, 0.40), 1.0, 0.2);
        }
        _ => {}
    }
}

/// Wings on the hero's back. Called once for the wing behind the body and once for the one in
/// front; which is which depends on the way the hero faces.
pub fn wings(kind: usize, m: &Marks, own: Color, tint: Color, t: f32, front: bool) {
    if kind == 0 {
        return;
    }
    let (sin, cos) = m.turn.sin_cos();
    let u = m.unit;
    // The hero's left, their back, and up, as the camera sees them.
    let (left, behind, up) = (vec2(cos, -sin * 0.61), vec2(-sin, -cos * 0.61), vec2(0.0, -0.79));
    if kind == 5 {
        // One disc, standing upright behind the shoulders.
        if (cos < 0.0) == front {
            // Seen from behind it hangs lower and lets the hero show through it.
            let (rise, k) = if front { (-0.06, 0.34) } else { (0.22, 1.0) };
            let mid = m.back + (behind * 0.12 + up * rise) * u;
            for (r, spin) in [(0.62, 0.5), (0.40, -0.9)] {
                let at = |x: f32, y: f32| {
                    let (s, c) = (t * spin).sin_cos();
                    mid + (left * (x * c - y * s) + up * (x * s + y * c) * 1.1) * r * u
                };
                patch(RUNE, [at(-1.0, 1.0), at(1.0, 1.0), at(1.0, -1.0), at(-1.0, -1.0)], [alpha(own, 0.95 * k); 4], 1.0, 0.5 * k);
            }
            stamp(GLOW, mid, vec2(left.x.abs() * 0.8 + 0.12, 0.72) * u, 0.0, alpha(own, 0.40 * k * k), 1.0, 0.0);
        }
        return;
    }
    let beat = (t * 2.2).sin();
    for side in [-1.0f32, 1.0] {
        let near = -side * sin * 0.5 - cos * 0.2 > 0.0;
        if near != front {
            continue;
        }
        // A point on the wing: how far out, how high and how far back, in units.
        let at = |a: f32, b: f32, d: f32| m.back + (left * (a * side) + up * b + behind * (d + a * 0.62)) * u;
        let root = at(0.07, 0.06, 0.0);
        // The arm of the wing rises and falls.
        let fan = |i: usize, n: usize, long: f32, from: f32, to: f32| {
            let f = i as f32 / (n - 1) as f32;
            let a = from + (to - from) * f + beat * 0.10 * (1.0 - f);
            let long = long * (1.0 - 0.45 * f);
            at(0.10 + a.cos() * long, 0.08 + a.sin() * long, 0.04)
        };
        match kind {
            1 => {
                let c = mix(own, WHITE, 0.18);
                for i in 0..8 {
                    feather(root, fan(i, 8, 1.08, 1.15, -0.62), 0.082 * u, c, 0.85, 1.0);
                }
                // A second, shorter row over the first.
                for i in 0..6 {
                    feather(root, fan(i, 6, 0.62, 1.05, -0.55), 0.075 * u, mix(own, WHITE, 0.4), 0.70, 1.0);
                }
                glow(root, 0.24 * u, 0.24 * u, alpha(own, 0.30));
            }
            2 => {
                for i in 0..8 {
                    let flick = 0.92 + 0.10 * (t * 9.0 + i as f32 * 2.1).sin();
                    let tip = root + (fan(i, 8, 0.98, 1.05, -0.55) - root) * flick;
                    let c = mix(Color::new(1.0, 0.24, 0.03, 1.0), SUNNY, 0.35 * unit(i as u32, 2));
                    feather(root, tip, 0.085 * u, c, 1.4, 0.25);
                    if i % 2 == 0 {
                        let half = vec2(0.11, 0.24) * u;
                        stamp(fire(t, i as u32 * 3), root.lerp(tip, 0.72) - vec2(0.0, half.y * 0.6), half, 0.0, alpha(FLAME, 0.75), 1.0, 0.7);
                    }
                    let q = (t * 0.9 + unit(i as u32, 5)).fract();
                    stamp(EMBER, tip - vec2(0.0, q * 0.35 * u), vec2(0.05, 0.05) * u * (1.0 - q), 0.0, alpha(FLAME, 1.0 - q), 1.0, 1.0);
                }
                glow(root, 0.26 * u, 0.26 * u, alpha(FLAME, 0.35));
            }
            3 => {
                // Bat wings: thin skin between long fingers, nearly black at the arm, with the hero's own
                // light coming through where it is thinnest.
                let lit = |c: Color| Color::new(c.r * tint.r, c.g * tint.g, c.b * tint.b, 1.0);
                let dark = lit(Color::new(0.075, 0.045, 0.095, 1.0));
                let thin = lit(mix(Color::new(0.20, 0.10, 0.22, 1.0), own, 0.30));
                let bone = lit(mix(Color::new(0.36, 0.29, 0.38, 1.0), own, 0.14));
                let wrist = at(0.44, 0.44 + 0.05 * beat, 0.10);
                let tips: Vec<Vec2> = [(1.10, 0.66), (1.12, 0.26), (0.98, -0.10), (0.68, -0.36), (0.32, -0.48)].iter()
                    .map(|&(a, b)| at(a, b + 0.10 * beat * a, 0.16)).collect();
                let mut hem = vec![tips[0]];
                for w in tips.windows(2) {
                    // The skin sags between two fingers.
                    hem.push((w[0] + w[1]) * 0.5 + (wrist - (w[0] + w[1]) * 0.5) * 0.24);
                    hem.push(w[1]);
                }
                let foot = at(0.10, -0.24, 0.02);
                hem.push(foot);
                patch(SOLID, [root, wrist, tips[4], foot], [dark, dark, thin, dark], 0.0, 0.0);
                for (i, w) in hem.windows(2).take(8).enumerate() {
                    let shade = if i % 2 == 0 { 1.0 } else { 0.72 };
                    patch(SOLID, [wrist, w[0], w[1], w[1]], [dark, scale(thin, shade), scale(thin, shade), scale(thin, shade)], 0.0, 0.0);
                    // Light along the torn hem, and a vein to the middle of it.
                    draw_line(w[0].x, w[0].y, w[1].x, w[1].y, 0.012 * u, alpha(mix(thin, own, 0.55), 0.85));
                    let vein = wrist.lerp((w[0] + w[1]) * 0.5, 0.86);
                    draw_line(wrist.x, wrist.y, vein.x, vein.y, 0.008 * u, alpha(scale(dark, 0.5), 0.55));
                }
                // Fingers, thick at the wrist and sharp at the end, lit from above.
                let finger = |from: Vec2, to: Vec2, wide: f32| {
                    let w = (to - from).normalize_or_zero().perp() * wide * u;
                    draw_triangle(from + w, to, from - w, scale(bone, 0.55));
                    draw_triangle(from + w * 0.2, to, from - w * 0.8, bone);
                };
                for p in &tips {
                    finger(wrist, *p, 0.017);
                }
                finger(wrist, root, 0.030);
                finger(root, wrist, 0.034);
                finger(wrist - up * 0.02 * u, wrist + (up * 0.17 + left * side * 0.05) * u, 0.022);
                glow(root, 0.30 * u, 0.30 * u, alpha(mix(GLOOM, own, 0.5), 0.30));
            }
            4 => {
                for i in 0..4 {
                    let f = i as f32;
                    let float = (t * 1.6 + f * 1.3).sin() * 0.035;
                    let mid = at(0.34 + 0.17 * f, 0.44 - 0.21 * f + float, 0.06);
                    let way = (up * (1.0 - 0.32 * f) + left * side * (0.35 + 0.22 * f)).normalize_or_zero();
                    let (long, wide) = (way * (0.30 - 0.03 * f) * u, way.perp() * 0.055 * u);
                    let lit = mix(ICE, WHITE, 0.35);
                    draw_triangle(mid + long, mid + wide, mid - long * 0.7, alpha(lit, 0.92));
                    draw_triangle(mid + long, mid - wide, mid - long * 0.7, alpha(scale(ICE, 0.62), 0.92));
                    stamp(GLOW, mid, vec2(0.24, 0.30) * u, 0.0, alpha(ICE, 0.45), 1.0, 0.2);
                }
            }
            6 => {
                for i in 0..3 {
                    let f = i as f32;
                    let float = (t * 1.4 + f * 1.1).sin() * 0.03;
                    let hilt = at(0.24 + 0.09 * f, 0.20 - 0.17 * f + float, 0.05);
                    let tip = at(0.72 + 0.20 * f, 0.92 - 0.50 * f + float, 0.10);
                    let way = (tip - hilt).normalize_or_zero();
                    let w = way.perp() * 0.036 * u;
                    let c = mix(own, WHITE, 0.55);
                    draw_triangle(hilt + w, tip, hilt - w, alpha(c, 0.95));
                    let g = hilt + way * 0.02 * u;
                    draw_line(g.x - w.x * 2.6, g.y - w.y * 2.6, g.x + w.x * 2.6, g.y + w.y * 2.6, 0.035 * u, own);
                    draw_line(g.x, g.y, g.x - way.x * 0.12 * u, g.y - way.y * 0.12 * u, 0.028 * u, scale(own, 0.7));
                    streak(hilt, tip, 0.10 * u, own, 0.55);
                }
            }
            _ => {
                // Boughs in leaf, each twig a little out of step in the wind.
                let lit = |c: Color| Color::new(c.r * tint.r, c.g * tint.g, c.b * tint.b, 1.0);
                let bark = lit(Color::new(0.25, 0.17, 0.11, 1.0));
                for b in 0..5 {
                    let tip = fan(b, 5, 1.0, 1.10, -0.50);
                    let along = (tip - root).normalize_or_zero();
                    let w = along.perp() * 0.022 * u;
                    draw_triangle(root + w, tip, root - w, bark);
                    // The leaves behind first, dark, then those in the light.
                    for i in 0..18 {
                        let id = (b * 31 + i) as u32;
                        let front = i >= 8;
                        let f = 0.16 + 0.88 * unit(id, 1);
                        let hang = if i % 2 == 0 { 1.0 } else { -1.0 };
                        let sway = (t * 1.6 + f * 3.0 + b as f32).sin() * 0.16;
                        let p = root.lerp(tip, f) + along.perp() * hang * (0.03 + 0.06 * unit(id, 2)) * u;
                        let (deep, fresh) = (Color::new(0.06, 0.17, 0.07, 1.0), Color::new(0.34, 0.50, 0.16, 1.0));
                        let g = if front { mix(mix(deep, fresh, 0.35 + 0.65 * unit(id, 3)), own, 0.14) } else { deep };
                        let turn = along.y.atan2(along.x) + hang * (0.7 + 0.5 * unit(id, 4)) + sway;
                        stamp(LEAF, p, vec2(1.0, 1.0) * (0.045 + 0.030 * unit(id, 5)) * u, turn, lit(g), 0.0, 0.0);
                    }
                    stamp(EMBER, tip, vec2(0.04, 0.04) * u, 0.0, alpha(own, 0.45 + 0.25 * (t * 2.0 + b as f32).sin()), 1.0, 0.8);
                }
            }
        }
    }
}

/// The enchantment on a weapon, or on both fists.
pub fn weapon(kind: usize, m: &Marks, fists: bool, own: Color, t: f32) {
    let Some(c) = (match kind {
        1 => Some(FLAME),
        2 => Some(ICE),
        3 => Some(STORM),
        4 => Some(Color::new(0.45, 1.0, 0.22, 1.0)),
        5 => Some(GLOOM),
        6 => Some(SUNNY),
        7 => Some(own),
        _ => None,
    }) else {
        return;
    };
    let u = m.unit;
    let (a, b) = m.weapon;
    let beat = 0.85 + 0.15 * (t * 6.0).sin();
    let points: Vec<Vec2> = if fists { vec![a, b] } else { [0.05, 0.35, 0.65, 0.95].map(|k| a.lerp(b, k)).to_vec() };
    if !fists {
        let side = (b - a).normalize_or_zero().perp() * 0.17 * u;
        patch(SOLID, [a - side * 0.4, b - side * 0.4, b + side * 0.4, a + side * 0.4], [alpha(c, 0.10), alpha(c, 0.24), alpha(c, 0.24), alpha(c, 0.10)], 1.0, 0.0);
    }
    for (i, &p) in points.iter().enumerate() {
        let id = i as u32;
        let phase = |speed: f32, n: u32| (t * speed + unit(id, n)).fract();
        stamp(GLOW, p, vec2(0.20, 0.20) * u * beat, 0.0, alpha(c, if fists { 0.60 } else { 0.30 }), 1.0, 0.0);
        match kind {
            1 => {
                let half = vec2(0.13, 0.27) * u * (0.8 + 0.4 * unit(id, 1));
                stamp(fire(t, id * 5), p - vec2(0.0, half.y * 0.72), half, 0.0, FLAME, 1.0, 1.0);
            }
            2 => {
                let k = phase(0.8, 2);
                stamp(STAR, p + vec2((unit(id, 3) - 0.5) * 0.2 * u, k * 0.30 * u), vec2(0.11, 0.11) * u * (1.0 - k), k * 2.0, alpha(mix(ICE, WHITE, 0.4), 1.0 - k), 1.0, 1.0);
            }
            3 => {
                let n = (t * 16.0) as u32 + id * 7;
                let d = vec2(unit(n, 1) - 0.5, unit(n, 2) - 0.5) * 0.42 * u;
                stamp(SPARK, p + d * 0.5, vec2(d.length() * 0.8 + 1.0, 0.05 * u), d.y.atan2(d.x), mix(STORM, WHITE, 0.4), 1.0, 1.0);
            }
            4 => {
                let k = phase(0.9, 4);
                stamp(BUBBLE, p + vec2(0.0, k * k * 0.55 * u), vec2(0.045, 0.06) * u * (1.0 - 0.5 * k), 0.0, alpha(c, 1.0 - k), 0.3, 0.6);
            }
            5 => {
                let k = phase(0.7, 5);
                stamp(smoke(id), p - vec2(0.0, k * 0.35 * u), vec2(0.17, 0.17) * u * (0.6 + 0.6 * k), t * 2.0 + i as f32, Color::new(0.14, 0.05, 0.22, 0.75 * (1.0 - k)), 0.0, 0.0);
            }
            _ => {
                let k = phase(0.8, 6);
                stamp(EMBER, p + vec2((unit(id, 7) - 0.5) * 0.24 * u, -k * 0.34 * u), vec2(0.045, 0.045) * u * (1.0 - k), 0.0, alpha(c, 1.0 - k), 1.0, 1.0);
            }
        }
    }
    if !fists {
        if kind == 3 && unit((t * 11.0) as u32, 8) > 0.35 {
            let side = (b - a).normalize_or_zero().perp() * 0.16 * u;
            patch(bolt((t * 15.0) as u32), [a - side, b - side, b + side, a + side], [alpha(mix(STORM, WHITE, 0.3), 0.95); 4], 1.0, 1.0);
        }
        if kind >= 6 {
            stamp(STAR, b, vec2(0.26, 0.26) * u * beat, t * 0.7, alpha(c, 0.85), 1.0, 0.8);
        }
    }
}

/// The hero's companion. `lean` is how fast it is going.
#[allow(clippy::too_many_arguments)]
pub fn friend(stage: &mut Stage, cast: &Cast, kind: usize, at: Vec2, k: f32, own: Color, t: f32, lean: Vec2) {
    let p = |x: f32, y: f32| at + vec2(x, y) * k;
    let ghost = Color::new(0.35, 1.0, 0.50, 1.0);
    let warm = Color::new(1.0, 0.70, 0.28, 1.0);
    // Behind it: the light it gives off.
    match kind {
        3 => {
            stamp(fire(t, 3), p(0.0, -14.0), vec2(15.0, 29.0) * k, 0.0, alpha(ghost, 0.95), 1.0, 0.5);
            glow(at, 27.0 * k, 27.0 * k, alpha(ghost, 0.45));
        }
        4 => glow(at, 40.0 * k, 40.0 * k, alpha(warm, 0.60)),
        5 => glow(at, 26.0 * k, 24.0 * k, alpha(own, 0.55)),
        7 => {
            glow(at, 26.0 * k, 26.0 * k, alpha(own, 0.50));
            stamp(RUNE, p(0.0, 2.0), vec2(25.0, 10.0) * k, 0.0, alpha(own, 0.90), 1.0, 0.4);
        }
        _ => {}
    }
    // The figure itself: which one, its colour, how fast it moves and its size.
    let figure = match kind {
        2 => Some((0, WHITE, 2.6, 0.80)),
        3 => Some((1, WHITE, 0.6, 0.90)),
        4 => Some((2, WHITE, 0.4, 0.90)),
        5 => Some((3, mix(own, WHITE, 0.35), 3.0, 1.35)),
        7 => Some((4, mix(own, WHITE, 0.65), 0.45, 1.10)),
        _ => None,
    };
    if let Some((which, tint, pace, size)) = figure {
        // A little of the side always shows, even when it hangs still.
        let look = vec2(lean.x, lean.y / SQUASH) + vec2(0.10, 0.10);
        crate::art::flush();
        stage.pet(cast, which, at, look, size * k, tint, t * pace);
        stage.flush();
    }
    match kind {
        1 => {
            glow(at, 28.0 * k, 28.0 * k, alpha(own, 0.70));
            stamp(STAR, at, vec2(20.0, 20.0) * k * (0.9 + 0.1 * (t * 5.0).sin()), t, own, 1.0, 1.0);
            for i in 0..3 {
                let a = t * 2.6 + i as f32 * TAU / 3.0;
                stamp(EMBER, p(a.cos() * 15.0, a.sin() * 7.0), vec2(4.5, 4.5) * k, 0.0, own, 1.0, 1.0);
            }
            stamp(WISP, at - lean * 14.0 * k + vec2(0.0, -6.0 * k), vec2(8.0, 15.0) * k, -lean.x * 0.8, alpha(own, 0.8), 1.0, 0.6);
        }
        4 => stamp(EMBER, p(0.0, 2.0), vec2(9.0, 11.0) * k * (0.92 + 0.08 * (t * 11.0).sin()), 0.0, warm, 1.0, 0.8),
        5 => {
            // Dust off its wings.
            for i in 0..5u32 {
                let q = (t * 0.6 + unit(i, 3)).fract();
                stamp(EMBER, p((unit(i, 5) - 0.5) * 26.0 - lean.x * 30.0 * q, 4.0 + 30.0 * q), vec2(2.6, 2.6) * k * (1.0 - q), 0.0, alpha(own, 1.0 - q), 1.0, 1.0);
            }
        }
        6 => {
            let way = if lean.length() > 0.12 { lean.normalize() } else { vec2((t * 0.9).cos(), 0.3).normalize() };
            streak(at - way * 44.0 * k, at, 11.0 * k, own, 0.95);
            streak(at - way * 26.0 * k + way.perp() * 6.0 * k, at, 6.0 * k, mix(own, WHITE, 0.4), 0.7);
            glow(at, 24.0 * k, 24.0 * k, alpha(own, 0.7));
            stamp(STAR, at, vec2(24.0, 24.0) * k, t * 2.0, own, 1.0, 1.0);
        }
        _ => {}
    }
}
