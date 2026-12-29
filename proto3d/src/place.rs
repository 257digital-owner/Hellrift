//! The six painted levels as places of their own: what can be walked on, what stands about, and what
//! lies underneath, after the paintings of them in `assets/maps`. Every one is an island. Only shapes
//! and numbers are made here, so a test can walk all six; `town.rs` puts them in the game.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::ground::{Ground, Solid};
use crate::shape::Shape;

/// A way out over the drop: which way (degrees from the north, clockwise), half its width, its length,
/// and how large the platform at its end is, if it has one.
#[derive(Clone, Copy)]
struct Road(f32, f32, f32, f32);

/// What a shape is painted with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paint {
    /// The level's own paving.
    Ground,
    Rock,
    /// The great painting in the middle of the floor.
    Circle,
    /// What lies below, and whatever of it runs down.
    Sea,
    Leaves,
    /// The town's wall with its windows, and its circle as a rose window.
    Window,
    Rose,
    Carpet,
    /// One of the solid things made from the paintings, by its place in `RELIEFS`.
    Relief(usize),
    /// No picture: iron, crystal and light.
    Plain,
}

pub struct Plan {
    pub ground: Ground,
    pub fires: [Vec2; 5],
    /// Where the Rift lets its creatures in.
    pub doors: [Vec2; 6],
    /// How large the painting in the middle is, and how much of the picture shows.
    pub circle: (f32, f32),
    /// Light without a flame: place, colour, strength and reach.
    pub glows: [(Vec3, Color, f32, f32); 4],
    pub sky: Color,
    /// What everything fades into far off.
    pub haze: Vec3,
    /// What the night above is dyed.
    pub night: Vec3,
    /// How far down the sea is, how brightly it shines, and how fast it moves.
    pub sea: (f32, f32, f32),
}

pub const LEVELS: usize = 6;

/// How much wider and deeper the levels are laid than they were first drawn.
pub const GROW: f32 = 1.22;

/// The way so many degrees round from the north, clockwise as seen from above.
fn way(degrees: f32) -> Vec2 {
    let (s, c) = degrees.to_radians().sin_cos();
    vec2(s, -c)
}

/// Luck that is the same every time.
fn dice(seed: u32) -> impl FnMut() -> f32 {
    let mut s = seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s >> 8) as f32 / (1u32 << 24) as f32
    }
}

fn up(p: Vec2, high: f32) -> Vec3 {
    vec3(p.x, high, p.y)
}

/// How far the edge of the middle is in each direction.
fn reach(level: usize, degrees: f32) -> f32 {
    let a = degrees.to_radians();
    match level {
        0 => 8.2 + 0.25 * (a * 4.0).cos(),
        1 => 8.6,
        2 => 8.0 + 0.30 * (a * 6.0).cos(),
        3 => 8.7 + 0.9 * (a * 3.0 + 1.0).sin() + 0.5 * (a * 5.0).sin(),
        4 => 10.4 + 0.35 * (a * 7.0).sin(),
        _ => 9.4,
    }
}

fn roads(level: usize) -> &'static [Road] {
    match level {
        0 => &[Road(0.0, 3.2, 5.5, 0.0), Road(112.0, 1.9, 4.0, 3.4), Road(180.0, 2.3, 6.0, 0.0), Road(248.0, 1.9, 4.0, 3.4)],
        1 => &[Road(62.0, 2.1, 4.4, 3.6), Road(180.0, 2.5, 6.0, 0.0), Road(298.0, 2.1, 4.4, 3.6)],
        2 => &[Road(30.0, 1.7, 5.0, 0.0), Road(90.0, 1.8, 3.6, 3.2), Road(150.0, 1.7, 5.0, 0.0), Road(210.0, 1.7, 5.0, 0.0), Road(270.0, 1.8, 3.6, 3.2), Road(330.0, 1.7, 5.0, 0.0)],
        3 => &[Road(72.0, 2.0, 3.2, 3.6), Road(180.0, 2.2, 5.5, 0.0), Road(285.0, 2.0, 3.0, 3.3)],
        4 => &[Road(135.0, 1.9, 3.2, 3.2), Road(205.0, 2.4, 6.0, 0.0)],
        _ => &[Road(0.0, 3.4, 3.8, 0.0), Road(180.0, 2.5, 6.5, 0.0)],
    }
}

/// Where a road leaves the middle, and the middle of the platform at its end.
fn ends(level: usize, r: Road) -> (f32, Vec2) {
    let from = (reach(level, r.0).powi(2) - r.1 * r.1).sqrt();
    let room = (r.3 * r.3 - r.1 * r.1).max(0.0).sqrt();
    (from, way(r.0) * (from + r.2 + room))
}

/// The edge all the way round, clockwise as seen from above.
fn edge(level: usize) -> Vec<Vec2> {
    let roads = roads(level);
    let half = |r: &Road| (r.1 / reach(level, r.0)).asin().to_degrees();
    let mut ring = Vec::new();
    for (i, r) in roads.iter().enumerate() {
        let next = &roads[(i + 1) % roads.len()];
        let (d, s) = (way(r.0), way(r.0 + 90.0));
        let (from, room) = ends(level, *r);
        ring.push(d * from - s * r.1);
        ring.push(d * (from + r.2) - s * r.1);
        if r.3 > 0.0 {
            let first = (r.1 / r.3).asin();
            for k in 1..14 {
                let a = first + (TAU - 2.0 * first) * k as f32 / 14.0;
                ring.push(room - d * a.cos() * r.3 - s * a.sin() * r.3);
            }
        }
        ring.push(d * (from + r.2) + s * r.1);
        ring.push(d * from + s * r.1);
        // Round the middle to the next one.
        let (a, b) = (r.0 + half(r), next.0 - half(next) + if i + 1 == roads.len() { 360.0 } else { 0.0 });
        let n = ((b - a) / 8.0).ceil().max(1.0) as usize;
        ring.extend((1..n).map(|k| a + (b - a) * k as f32 / n as f32).map(|a| way(a) * reach(level, a)));
    }
    ring
}

/// The same edge moved outwards.
fn wider(ring: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let out = |p: Vec2, q: Vec2| {
                let w = (q - p).normalize_or_zero();
                vec2(w.y, -w.x)
            };
            let (x, y) = (out(a, b), out(b, c));
            let m = (x + y).normalize_or(x);
            b + m * by / m.dot(x).max(0.6)
        })
        .collect()
}

/// Pillars that stand on the floor itself: where, how thick and how high.
fn pillars(level: usize) -> Vec<(Vec2, f32, f32)> {
    match level {
        0 => [48.0, 312.0].map(|a| (way(a) * 7.0, 0.42, 4.6)).to_vec(),
        2 => [0.0, 60.0, 120.0, 180.0, 240.0, 300.0].map(|a| (way(a) * 7.3, 0.40, if a == 60.0 || a == 240.0 { 1.7 } else if a == 180.0 { 0.9 } else { 4.2 })).to_vec(),
        4 => [(25.0, 7.0, 3.4), (88.0, 7.6, 1.5), (160.0, 7.4, 2.3), (250.0, 7.2, 3.0), (318.0, 7.5, 1.3)].map(|(a, r, h)| (way(a) * r, 0.58, h)).to_vec(),
        5 => [62.0, 118.0, 242.0, 298.0].map(|a| (way(a) * 8.3, 0.36, 3.6)).to_vec(),
        _ => Vec::new(),
    }
}

pub fn plan(level: usize) -> Plan {
    let mut p = drawn(level);
    for q in p.ground.ring.iter_mut().chain(&mut p.fires).chain(&mut p.doors) {
        *q *= GROW;
    }
    for solid in &mut p.ground.solids {
        match solid {
            Solid::Round { at, radius, .. } => (*at, *radius) = (*at * GROW, *radius * GROW),
            Solid::Block { at, half, .. } => (*at, *half) = (*at * GROW, *half * GROW),
        }
    }
    for glow in &mut p.glows {
        (glow.0.x, glow.0.z, glow.3) = (glow.0.x * GROW, glow.0.z * GROW, glow.3 * GROW);
    }
    p.circle.0 *= GROW;
    p
}

/// A level as it was first drawn, before it was grown.
fn drawn(level: usize) -> Plan {
    let fires = match level {
        0 => [way(28.0) * 7.6, way(332.0) * 7.6, way(150.0) * 7.6, way(210.0) * 7.6, ends(0, roads(0)[3]).1],
        1 => [way(28.0) * 8.0, way(332.0) * 8.0, way(145.0) * 8.0, way(215.0) * 8.0, ends(1, roads(1)[0]).1],
        2 => [way(15.0) * 7.5, way(345.0) * 7.5, way(105.0) * 7.4, way(255.0) * 7.4, way(195.0) * 7.5],
        3 => [way(20.0) * 8.6, way(345.0) * 8.0, way(130.0) * 8.0, way(225.0) * 8.2, ends(3, roads(3)[2]).1],
        4 => [way(0.0) * 9.6, way(60.0) * 9.6, way(180.0) * 9.6, way(232.0) * 9.6, way(290.0) * 9.6],
        _ => [way(32.0) * 8.7, way(328.0) * 8.7, way(148.0) * 8.7, way(212.0) * 8.7, way(270.0) * 8.9],
    };
    let mut solids: Vec<Solid> = Vec::from(fires.map(|at| Solid::Round { at, radius: 0.30, high: 1.3 }));
    solids.extend(pillars(level).into_iter().map(|(at, r, high)| Solid::Round { at, radius: r + 0.12, high }));
    let far = reach(level, 0.0) * 0.66;
    let c = Color::srgb;
    let (glows, sky, haze, night) = match level {
        0 => ([(vec3(0.0, 6.5, -16.5), c(0.45, 0.75, 1.0), 900_000.0, 22.0), (vec3(-10.0, 1.6, -7.0), c(0.35, 0.75, 1.0), 260_000.0, 11.0), (vec3(10.0, 1.6, -7.0), c(0.35, 0.75, 1.0), 260_000.0, 11.0), (vec3(0.0, 6.0, 9.0), c(0.60, 0.75, 1.0), 420_000.0, 18.0)],
            c(0.54, 0.72, 0.96), vec3(0.010, 0.026, 0.050), vec3(0.45, 0.95, 1.5)),
        1 => ([(vec3(0.0, 4.5, -11.5), c(1.0, 0.40, 0.12), 2_600_000.0, 26.0), (vec3(-12.0, 1.2, 4.0), c(1.0, 0.42, 0.10), 420_000.0, 13.0), (vec3(12.0, 1.2, 4.0), c(1.0, 0.42, 0.10), 420_000.0, 13.0), (vec3(0.0, 6.0, 8.0), c(1.0, 0.66, 0.44), 1_100_000.0, 22.0)],
            c(1.0, 0.80, 0.70), vec3(0.052, 0.013, 0.005), vec3(1.9, 0.62, 0.40)),
        2 => ([(vec3(-3.0, 5.0, -13.0), c(0.30, 1.0, 0.90), 900_000.0, 21.0), (vec3(-11.0, 1.0, 5.0), c(0.20, 0.95, 0.85), 300_000.0, 12.0), (vec3(11.0, 1.0, -5.0), c(0.20, 0.95, 0.85), 300_000.0, 12.0), (vec3(0.0, 6.0, 8.0), c(0.76, 0.95, 0.85), 800_000.0, 21.0)],
            c(0.68, 0.90, 0.84), vec3(0.005, 0.030, 0.030), vec3(0.40, 1.15, 0.95)),
        3 => ([(vec3(2.0, 3.0, -12.5), c(1.0, 0.12, 0.10), 1_000_000.0, 20.0), (vec3(-11.0, 1.5, -3.0), c(1.0, 0.16, 0.12), 300_000.0, 12.0), (vec3(12.0, 1.5, 1.0), c(1.0, 0.16, 0.12), 300_000.0, 12.0), (vec3(0.0, 6.0, 8.0), c(1.0, 0.76, 0.70), 900_000.0, 21.0)],
            c(0.92, 0.72, 0.72), vec3(0.034, 0.006, 0.010), vec3(1.25, 0.42, 0.55)),
        4 => ([(vec3(3.0, 3.0, -13.0), c(0.70, 0.34, 1.0), 2_200_000.0, 25.0), (vec3(-13.0, 1.6, 2.0), c(0.62, 0.26, 1.0), 380_000.0, 13.0), (vec3(13.0, 1.6, -2.0), c(0.62, 0.26, 1.0), 380_000.0, 13.0), (vec3(0.0, 6.0, 9.0), c(0.95, 0.80, 0.90), 1_100_000.0, 23.0)],
            c(1.0, 0.88, 1.0), vec3(0.020, 0.009, 0.036), vec3(1.0, 0.75, 1.3)),
        _ => ([(vec3(0.0, 4.5, -14.0), c(1.0, 0.22, 0.10), 2_400_000.0, 25.0), (vec3(-10.5, 2.2, -5.0), c(1.0, 0.30, 0.10), 420_000.0, 12.0), (vec3(10.5, 2.2, -5.0), c(1.0, 0.30, 0.10), 420_000.0, 12.0), (vec3(0.0, 6.0, 9.0), c(1.0, 0.72, 0.58), 1_300_000.0, 22.0)],
            c(1.0, 0.82, 0.82), vec3(0.046, 0.009, 0.006), vec3(1.6, 0.42, 0.34)),
    };
    Plan {
        ground: Ground { ring: edge(level), solids, veils: Vec::new(), open: true },
        fires,
        doors: [300.0, 52.0, 6.0, 266.0, 110.0, 176.0].map(|a| way(a) * far),
        circle: match level {
            0 => (7.0, 0.90),
            1 => (6.8, 0.96),
            2 => (6.5, 0.86),
            3 => (6.8, 0.92),
            4 => (8.6, 0.94),
            _ => (7.7, 0.94),
        },
        glows,
        sky,
        haze,
        night,
        sea: match level {
            0 => (-1.5, 1.1, 0.12),
            1 => (-2.2, 2.6, 0.35),
            2 => (-0.7, 1.0, 0.5),
            3 => (-1.7, 0.25, 0.04),
            4 => (-5.0, 1.6, 0.10),
            _ => (-3.4, 2.0, 0.22),
        },
    }
}

macro_rules! relief {
    ($n:literal, $glow:literal) => {
        (include_bytes!(concat!("../art/maps/", $n, ".rel")), include_bytes!(concat!("../art/maps/", $n, ".jpg")), $glow)
    };
}

/// The solid things: their shape, their picture, and how much of it shines by itself.
pub const RELIEFS: [(&[u8], &[u8], f32); 7] = [
    relief!("cathedral_statue", 0.18),
    relief!("forge_statue", 0.30),
    relief!("temple_statue", 0.18),
    relief!("ruins_statue", 0.18),
    relief!("crater_statue", 0.18),
    relief!("throne_statue", 0.45),
    relief!("throne_portal", 1.2),
];

/// Everything that is being put together for a level.
struct Scene {
    ground: Shape,
    circle: Shape,
    rock: Shape,
    plain: Shape,
    sea: Shape,
    leaves: Shape,
    window: Shape,
    rose: Shape,
    carpet: Shape,
    reliefs: Vec<(usize, Vec<Transform>)>,
    /// What the stones here are dyed.
    stone: Color,
}

impl Scene {
    /// A crystal: a tapering column with a point, each side as bright as it likes.
    fn crystal(&mut self, foot: Vec3, r: f32, tall: f32, lean: Vec2, light: Vec3) {
        let mut luck = dice((foot.x * 71.0 + foot.z * 137.0 + tall * 911.0) as i32 as u32);
        let sides = 5 + (luck() * 2.0) as usize;
        let turn = luck() * TAU;
        let neck = foot + up(lean * 0.72, tall * 0.72);
        let tip = foot + up(lean, tall);
        // Ice and gemstone: every side takes the lamps and the grain of the stone, deeper at the foot
        // and clearer towards the point, and one side in three carries a light of its own.
        let full = light / light.max_element().max(1.0);
        for (band, (low, top)) in [((foot, r * 0.8), (neck, r)), ((neck, r), (tip, r * 0.03))].into_iter().enumerate() {
            let on = |q: usize, (mid, wide): (Vec3, f32)| {
                let a = turn - q as f32 * TAU / sides as f32;
                mid + vec3(a.sin(), 0.0, a.cos()) * wide
            };
            let (from, to) = (band as f32, band as f32 + 1.0);
            for q in 0..sides {
                let mut s = Shape::default();
                let (u, v) = (q as f32 * 0.45, (q + 1) as f32 * 0.45);
                s.quad([on(q + 1, low), on(q, low), on(q, top), on(q + 1, top)], [vec2(v, -from), vec2(u, -from), vec2(u, -to), vec2(v, -to)]);
                let k = 0.55 + 0.75 * luck();
                let shines = q % 3 == 1;
                let at = |height: f32| if shines { light * (0.10 + 0.22 * height) } else { full * k * (0.45 + 0.60 * height) };
                s.dyes.push((2, at(from / 2.0), shines));
                s.dyes.push((4, at(to / 2.0), shines));
                if shines {
                    self.plain.add(s);
                } else {
                    self.rock.add(s);
                }
            }
        }
    }

    /// A handful of them growing out of one place.
    fn crystals(&mut self, at: Vec3, size: f32, light: Vec3, seed: u32) {
        let mut luck = dice(seed);
        for k in 0..6 {
            let d = Vec2::from_angle(k as f32 * 1.05 + luck()) * if k == 0 { 0.0 } else { 1.0 };
            let tall = size * if k == 0 { 1.0 } else { 0.35 + 0.40 * luck() };
            self.crystal(at + up(d * size * 0.17, -0.25), size * 0.10 * (0.8 + 0.5 * luck()), tall, d * tall * (0.22 + 0.25 * luck()), light);
        }
        self.boulder(at - Vec3::Y * 0.2, size * 0.26, seed + 1);
    }

    /// A rock, rough and no two alike.
    fn boulder(&mut self, mid: Vec3, r: f32, seed: u32) {
        let dye = self.stone;
        let s = lump(mid, vec3(r, r * 0.8, r), seed, 0.34);
        self.rock.add(s);
        self.rock.dye(dye);
    }

    /// A needle of rock, in three pieces that lean a little further each time.
    fn needle(&mut self, foot: Vec3, r: f32, tall: f32, lean: Vec2, seed: u32) {
        let mut luck = dice(seed);
        let turn = luck() * TAU;
        let mut low = (foot, r);
        for (h, w) in [(0.38, 0.74), (0.72, 0.42), (1.0, 0.03)] {
            let top = (foot + up(lean * h * h, tall * h) + vec3(luck() - 0.5, 0.0, luck() - 0.5) * r * 0.5 * (1.0 - h), r * w);
            self.rock.drum(6, 2.4, low, top, turn);
            low = top;
        }
        self.rock.dye(self.stone);
    }

    /// Something round that winds from place to place: a root, a chain of rock, an arch.
    fn root(&mut self, points: &[Vec3], thick: (f32, f32), dye: Color) {
        let n = points.len() - 1;
        let sides = 6;
        let along = |i: usize| (points[(i + 1).min(n)] - points[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let on = |i: usize, k: usize| {
            let (d, r) = (along(i), thick.0 + (thick.1 - thick.0) * i as f32 / n as f32);
            let x = d.cross(if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize_or(Vec3::X);
            let y = d.cross(x);
            let a = k as f32 * TAU / sides as f32;
            points[i] + (x * a.cos() + y * a.sin()) * r
        };
        for i in 0..n {
            for k in 0..sides {
                let (u, v, t) = (k as f32 * 0.17, (k + 1) as f32 * 0.17, i as f32 * 0.4);
                self.rock.quad([on(i, k), on(i, k + 1), on(i + 1, k + 1), on(i + 1, k)], [vec2(u, t), vec2(v, t), vec2(v, t + 0.4), vec2(u, t + 0.4)]);
            }
        }
        self.rock.dye(dye);
    }

    /// A pillar on its foot. A short one is broken off.
    fn pillar(&mut self, at: Vec2, r: f32, tall: f32, whole: bool) {
        let p = up(at, 0.0);
        self.rock.block(p + Vec3::Y * 0.14, vec3(r * 1.35, 0.14, r * 1.35), 2.2);
        self.rock.drum(10, 2.2, (p + Vec3::Y * 0.28, r * 1.12), (p + Vec3::Y * 0.46, r * 0.95), 0.0);
        self.rock.drum(10, 2.2, (p + Vec3::Y * 0.46, r * 0.95), (p + Vec3::Y * tall, r * 0.84), 0.0);
        if whole {
            self.rock.drum(10, 2.2, (p + Vec3::Y * tall, r * 0.84), (p + Vec3::Y * (tall + 0.3), r * 1.25), 0.0);
            self.rock.block(p + Vec3::Y * (tall + 0.42), vec3(r * 1.35, 0.12, r * 1.35), 2.2);
        } else {
            let slant = Vec2::from_angle(at.x * 3.0) * r * 0.5;
            self.rock.drum(10, 2.2, (p + Vec3::Y * tall, r * 0.84), (p + Vec3::Y * (tall + 0.28) + up(slant, 0.0), r * 0.10), 0.0);
        }
        self.rock.dye(self.stone);
    }

    fn relief(&mut self, which: usize, foot: Vec3, tall: f32, yaw: f32, tip: f32) {
        let place = Transform::from_translation(foot).with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(tip)).with_scale(Vec3::splat(tall));
        match self.reliefs.iter_mut().find(|r| r.0 == which) {
            Some(r) => r.1.push(place),
            None => self.reliefs.push((which, vec![place])),
        }
    }

    /// What lies below, running down over an edge: from the left of it to the right, as seen from in front.
    fn fall(&mut self, left: Vec3, right: Vec3, drop: f32) {
        let wide = left.distance(right);
        let mut last = (left, right);
        let out = (right - left).cross(Vec3::Y).normalize_or(Vec3::Z);
        for k in 1..=6 {
            let t = k as f32 / 6.0;
            // Over the lip, and then straight down.
            let to = |p: Vec3| p - Vec3::Y * drop * t * t.sqrt() + out * 0.9 * (t * 2.2).min(1.0);
            let next = (to(left), to(right));
            let v = |k: f32| k * drop / 5.0;
            self.sea.quad([next.0, next.1, last.1, last.0], [vec2(0.0, -v(t)), vec2(wide / 3.0, -v(t)), vec2(wide / 3.0, -v(t - 1.0 / 6.0)), vec2(0.0, -v(t - 1.0 / 6.0))]);
            last = next;
        }
        self.sea.dye(Color::WHITE);
    }
}

/// A rough ball.
fn lump(mid: Vec3, half: Vec3, seed: u32, rough: f32) -> Shape {
    const AROUND: usize = 9;
    const UP: usize = 6;
    let mut luck = dice(seed);
    let far: Vec<f32> = (0..AROUND * (UP + 1)).map(|_| 1.0 - rough * luck()).collect();
    let on = |i: usize, j: usize| {
        let (a, b) = (i as f32 * TAU / AROUND as f32, j as f32 * PI / UP as f32);
        let r = if j == 0 || j == UP { 0.9 } else { far[j * AROUND + i % AROUND] };
        mid + vec3(a.sin() * b.sin(), b.cos(), a.cos() * b.sin()) * half * r
    };
    let mut s = Shape::default();
    let size = half.max_element() * 1.6;
    for j in 0..UP {
        for i in 0..AROUND {
            let uv = |i: usize, j: usize| vec2(i as f32 * TAU / AROUND as f32, j as f32 * PI / UP as f32) * size * 0.35;
            s.quad([on(i, j + 1), on(i + 1, j + 1), on(i + 1, j), on(i, j)], [uv(i, j + 1), uv(i + 1, j + 1), uv(i + 1, j), uv(i, j)]);
        }
    }
    s
}

/// Everything there is to see in a level, one shape to each kind of paint.
pub fn scenery(level: usize) -> Vec<(Paint, Shape, Vec<Transform>)> {
    // Laid out as first drawn, and grown all together at the end, so that nothing comes apart.
    let plan = &drawn(level);
    let c = Color::srgb;
    let stone = [c(0.62, 0.72, 0.84), c(0.58, 0.44, 0.38), c(0.62, 0.66, 0.56), c(0.52, 0.42, 0.40), c(0.66, 0.54, 0.52), c(0.48, 0.38, 0.40)][level.min(5)];
    let mut s = Scene {
        ground: Shape::default(), circle: Shape::default(), rock: Shape::default(), plain: Shape::default(), sea: Shape::default(), leaves: Shape::default(),
        window: Shape::default(), rose: Shape::default(), carpet: Shape::default(), reliefs: Vec::new(), stone,
    };
    base(&mut s, level, plan);
    for (at, r, tall) in pillars(level) {
        s.pillar(at, r, tall, tall > 3.5);
    }
    match level {
        0 => cathedral(&mut s),
        1 => forge(&mut s),
        2 => temple(&mut s),
        3 => ruins(&mut s),
        4 => crater(&mut s),
        _ => throne(&mut s),
    }
    let mut all: Vec<_> = [
        (Paint::Ground, s.ground), (Paint::Circle, s.circle), (Paint::Rock, s.rock), (Paint::Plain, s.plain), (Paint::Sea, s.sea), (Paint::Leaves, s.leaves),
        (Paint::Window, s.window), (Paint::Rose, s.rose), (Paint::Carpet, s.carpet),
    ]
    .into_iter()
    .filter(|p| !p.1.at.is_empty())
    .map(|(p, s)| (p, s, vec![Transform::IDENTITY]))
    .collect();
    all.extend(s.reliefs.into_iter().map(|(which, places)| (Paint::Relief(which), Shape::default(), places)));
    for (_, shape, places) in &mut all {
        for p in &mut shape.at {
            (p.x, p.z) = (p.x * GROW, p.z * GROW);
        }
        for place in places.iter_mut() {
            (place.translation.x, place.translation.z) = (place.translation.x * GROW, place.translation.z * GROW);
        }
    }
    all
}

/// What all six have: the floor and its painting, the edge with its stones, the cliff and the sea.
fn base(s: &mut Scene, level: usize, plan: &Plan) {
    const LIP: f32 = 0.6;
    let size = 4.2;
    let mut floor = Shape::default();
    // The middle, in rings so that light falls on it evenly.
    for k in 0..60 {
        let (a, b) = (way(k as f32 * 6.0), way(k as f32 * 6.0 + 6.0));
        let (ra, rb) = (reach(level, k as f32 * 6.0) + LIP, reach(level, k as f32 * 6.0 + 6.0) + LIP);
        for i in 0..8 {
            let (n, f) = (i as f32 / 8.0, (i + 1) as f32 / 8.0);
            floor.top([a * ra * n, b * rb * n, b * rb * f, a * ra * f], 0.0, size);
        }
    }
    for r in roads(level) {
        let (d, x) = (way(r.0), way(r.0 + 90.0) * (r.1 + LIP));
        let (from, room) = ends(level, *r);
        let steps = 10;
        let (a, b) = (from - 1.0, from + r.2 + if r.3 > 0.0 { 0.8 } else { LIP });
        for i in 0..steps {
            let (n, f) = (a + (b - a) * i as f32 / steps as f32, a + (b - a) * (i + 1) as f32 / steps as f32);
            for (l, m) in [(-1.0, -0.33), (-0.33, 0.33), (0.33, 1.0)] {
                floor.top([d * n + x * l, d * n + x * m, d * f + x * m, d * f + x * l], -0.006, size);
            }
        }
        if r.3 > 0.0 {
            for k in 0..30 {
                let (a, b) = (way(k as f32 * 12.0) * (r.3 + LIP), way(k as f32 * 12.0 + 12.0) * (r.3 + LIP));
                for i in 0..4 {
                    let (n, f) = (i as f32 / 4.0, (i + 1) as f32 / 4.0);
                    floor.top([room + a * n, room + b * n, room + b * f, room + a * f], -0.012, size);
                }
            }
        }
    }
    floor.dye(Color::WHITE);
    s.ground = floor;
    // The painting, fading into the paving at its edge only by where it ends.
    let (r, shown) = plan.circle;
    for k in 0..48 {
        let (a, b) = (way(k as f32 * 7.5), way(k as f32 * 7.5 + 7.5));
        for i in 0..8 {
            let (n, f) = (i as f32 / 8.0, (i + 1) as f32 / 8.0);
            let c = [a * n, b * n, b * f, a * f];
            s.circle.quad(c.map(|p| up(p * r, 0.012)), c.map(|p| (p * shown + Vec2::ONE) / 2.0));
        }
    }
    s.circle.dye(if level == 4 { Color::srgb(0.80, 0.76, 0.80) } else { Color::WHITE });
    // A band of stones round it hides where it ends.
    let mut luck = dice(level as u32 + 40);
    for k in 0..72 {
        let a = k as f32 * 5.0;
        let turn = Quat::from_rotation_y(-a.to_radians());
        s.rock.turned(up(way(a) * (r + 0.05), 0.0), vec3(r * 0.043, 0.035 + 0.02 * luck(), 0.15), 1.6, turn);
    }
    s.rock.dye(s.stone);

    // The cliff all round, rough, and leaning in as it goes down.
    let deep = plan.sea.0 - 0.6;
    let (lip, mid, foot) = (wider(&plan.ground.ring, LIP), wider(&plan.ground.ring, LIP + 0.35), wider(&plan.ground.ring, LIP - 0.5));
    let n = lip.len();
    let rough: Vec<(f32, f32, f32)> = (0..n).map(|_| (luck() - 0.5, luck() - 0.5, luck())).collect();
    let rows = |i: usize| {
        let (a, b, _) = rough[i];
        let out = (mid[i] - lip[i]).normalize_or_zero();
        [up(lip[i], 0.0), up(mid[i] + out * a * 0.5, -0.35 + b * 0.2), up(mid[i] + out * b * 0.6, deep * 0.5 + a * 0.4), up(foot[i] + out * a * 0.8, deep)]
    };
    let mut gone = 0.0;
    for i in 0..n {
        let (a, b) = (rows(i), rows((i + 1) % n));
        let to = gone + lip[i].distance(lip[(i + 1) % n]) / 3.0;
        for k in 0..3 {
            let (v, w) = (-a[k].y / 3.0, -a[k + 1].y / 3.0);
            s.rock.quad([b[k + 1], a[k + 1], a[k], b[k]], [vec2(to, w), vec2(gone, w), vec2(gone, v), vec2(to, v)]);
        }
        gone = to;
    }
    s.rock.dye(s.stone);
    // Stones along the edge, some of them gone.
    let curb = wider(&plan.ground.ring, 0.26);
    for i in 0..n {
        let (a, b) = (curb[i], curb[(i + 1) % n]);
        let (long, d) = (a.distance(b), (b - a).normalize_or_zero());
        let count = (long / 0.95).round().max(1.0) as usize;
        for k in 0..count {
            let (x, h, t) = (luck(), luck(), luck());
            if x < 0.16 {
                continue;
            }
            let p = a + d * (k as f32 + 0.5) * long / count as f32;
            let half = vec3(long / count as f32 * 0.46, 0.13 + 0.15 * h, 0.17 + 0.06 * t);
            s.rock.turned(up(p, half.y * 0.8), half, 1.8, Quat::from_rotation_y((-d.y).atan2(d.x) + (t - 0.5) * 0.25) * Quat::from_rotation_z((x - 0.6) * 0.16));
        }
    }
    s.rock.dye(s.stone);
    // The sea, finer near by than far away.
    let scale = [7.0, 6.5, 6.0, 5.0, 16.0, 8.0][level.min(5)];
    let far = [0.0, 6.0, 12.0, 18.0, 24.0, 32.0, 44.0, 64.0];
    for w in far.windows(2) {
        for k in 0..24 {
            let (a, b) = (way(k as f32 * 15.0), way(k as f32 * 15.0 + 15.0));
            s.sea.top([a * w[0], b * w[0], b * w[1], a * w[1]], plan.sea.0, scale);
        }
    }
    s.sea.dye(Color::WHITE);
    // Rocks out in it, higher to the north, where they are not in the way of the camera.
    for k in 0..46 {
        let a = k as f32 * 7.83 + luck() * 5.0;
        let (d, far) = (way(a), 15.0 + 17.0 * luck());
        let p = d * far;
        if plan.ground.clear(p, 0.3) > -2.4 {
            continue;
        }
        let north = (0.5 - d.y * 0.5).powi(2);
        let tall = (1.2 + 6.5 * north) * (0.5 + 0.9 * luck());
        s.needle(up(p, plan.sea.0 - 0.3), 0.7 + 1.2 * luck(), tall - plan.sea.0 * 0.6, vec2(luck() - 0.5, luck() - 0.5) * tall * 0.25, k + 70);
    }
}

/// Frozen Helheim Cathedral: a front of dark stone with a rose window, a saint at either hand, and ice.
fn cathedral(s: &mut Scene) {
    let z = -16.6;
    let blue = vec3(0.22, 1.05, 2.5);
    let dark = Color::srgb(0.40, 0.48, 0.60);
    // The front: windows below, the rose above them, and a gable.
    for (x, w, h) in [(0.0, 3.6, 7.4), (-6.6, 1.9, 5.2), (6.6, 1.9, 5.2)] {
        let u = (x / 14.2f32).abs() + 0.02;
        s.window.quad([vec3(x - w, 0.0, z), vec3(x + w, 0.0, z), vec3(x + w, h, z), vec3(x - w, h, z)], [vec2(u, 0.99), vec2(u + 0.25 * (w / 1.8).round(), 0.99), vec2(u + 0.25 * (w / 1.8).round(), 0.01), vec2(u, 0.01)]);
        s.window.dye(Color::srgb(0.70, 0.86, 1.0));
        s.rock.quad([vec3(x - w - 0.2, h, z + 0.05), vec3(x + w + 0.2, h, z + 0.05), vec3(x, h + w * 1.25, z + 0.05), vec3(x, h + w * 1.25, z + 0.05)], [Vec2::Y * 2.0, vec2(2.0, 2.0), vec2(1.0, 0.0), vec2(1.0, 0.0)]);
        s.rock.dye(dark);
    }
    let rose = vec3(0.0, 8.7, z + 0.16);
    for k in 0..24 {
        let on = |k: f32| Vec2::from_angle(k * TAU / 24.0);
        let (a, b) = (on(k as f32), on(k as f32 + 1.0));
        s.rose.quad([rose, rose + a.extend(0.0) * 1.7, rose + b.extend(0.0) * 1.7, rose], [Vec2::splat(0.5), (a * vec2(0.95, -0.95) + Vec2::ONE) / 2.0, (b * vec2(0.95, -0.95) + Vec2::ONE) / 2.0, Vec2::splat(0.5)]);
    }
    s.rose.dye(Color::srgb(0.55, 0.85, 1.0));
    // Towers with spires, and thin ones between.
    for (x, w, h) in [(-4.3f32, 0.75, 11.0f32), (4.3, 0.75, 11.0), (-9.3, 0.95, 8.5), (9.3, 0.95, 8.5), (-3.3, 0.3, 8.6), (3.3, 0.3, 8.6)] {
        let p = vec3(x, 0.0, z + 0.25);
        s.rock.block(p + Vec3::Y * h / 2.0, vec3(w, h / 2.0, w), 3.0);
        for k in 1..4 {
            s.rock.block(p + Vec3::Y * h * k as f32 / 4.0, vec3(w * 1.14, 0.09, w * 1.14), 3.0);
        }
        s.rock.drum(4, 3.0, (p + Vec3::Y * h, w * 1.5), (p + Vec3::Y * (h + w * 5.0), 0.02), PI / 4.0);
    }
    s.rock.dye(dark);
    for x in [-1.0, 1.0] {
        s.relief(0, vec3(x * 5.0, 0.0, -13.9), 5.6, x * -0.30, 0.0);
        s.relief(0, vec3(x * 13.6, -1.6, -8.6), 7.2, x * -0.75, 0.0);
    }
    // Ice, growing where nobody walks.
    for (a, r, size) in [(28.0, 11.2, 3.0f32), (332.0, 11.2, 3.4), (62.0, 10.8, 4.2), (298.0, 10.8, 4.0), (85.0, 11.6, 2.6), (275.0, 11.4, 2.6), (140.0, 10.6, 1.5), (218.0, 10.8, 1.5), (50.0, 15.5, 6.0), (310.0, 15.5, 6.4)] {
        s.crystals(up(way(a) * r, -1.5), size + 1.5, blue, (a * 3.0) as u32);
    }
    // Snow heaped along the foot of the front.
    let old = std::mem::replace(&mut s.stone, Color::srgb(1.0, 1.0, 1.0));
    for k in 0..12 {
        s.boulder(vec3(k as f32 * 1.7 - 9.4, -0.05, z + 0.7), 0.75, k + 300);
    }
    s.stone = old;
}

/// Ashen Muspelheim Forge: the chained giant over the fire, and lava coming down on both sides of him.
fn forge(s: &mut Scene) {
    s.relief(1, vec3(0.0, -1.4, -13.2), 12.5, 0.0, 0.06);
    let iron = Color::srgb(0.24, 0.17, 0.16);
    for x in [-1.0f32, 1.0] {
        // The rock he sits between, and what runs over it.
        for (k, (off, r, h)) in [(8.4, 2.4, 9.5), (11.8, 2.2, 7.0), (6.6, 1.3, 11.5), (14.6, 1.9, 5.2)].into_iter().enumerate() {
            s.needle(vec3(x * off, -2.8, -14.5 - k as f32 * 0.4), r, h + 2.8, vec2(x * 0.6, -0.4), k as u32 * 7 + if x > 0.0 { 500 } else { 520 });
        }
        s.fall(vec3(x * 10.0 - 1.3, 4.6, -14.6), vec3(x * 10.0 + 1.3, 4.6, -14.6), 7.2);
        s.fall(vec3(x * 16.8 - 1.0, 2.8, -12.0), vec3(x * 16.8 + 1.0, 2.8, -12.0), 5.4);
        // Chains from his wrists to the pillars beside the floor.
        let (a, b) = (vec3(x * 2.8, 4.2, -11.0), vec3(x * 7.6, 3.4, -7.4));
        for k in 0..13 {
            let t = k as f32 / 12.0;
            let p = a.lerp(b, t) - Vec3::Y * 1.5 * (t * PI).sin();
            s.rock.turned(p, vec3(0.24, 0.085, 0.13), 1.0, Quat::from_rotation_y((a.z - b.z).atan2(b.x - a.x)) * Quat::from_rotation_x(if k % 2 == 0 { 0.0 } else { PI / 2.0 }));
        }
        s.rock.dye(iron);
        let p = vec3(x * 7.7, 0.0, -7.9);
        s.rock.drum(6, 2.0, (p - Vec3::Y, 0.62), (p + Vec3::Y * 3.5, 0.42), 0.3);
        s.rock.drum(6, 2.0, (p + Vec3::Y * 3.5, 0.62), (p + Vec3::Y * 3.8, 0.55), 0.3);
        s.rock.dye(s.stone);
        for q in 0..3 {
            s.rock.drum(4, 1.0, (p + Vec3::Y * 3.7 + Vec3::X * (q as f32 - 1.0) * 0.36, 0.16), (p + vec3((q as f32 - 1.0) * 0.55, 4.7 + 0.3 * (q % 2) as f32, 0.0), 0.01), 0.0);
        }
        s.rock.dye(iron);
        // An anvil on each platform.
        let room = ends(1, roads(1)[if x > 0.0 { 0 } else { 2 }]).1 + vec2(x * 1.7, -1.7);
        s.rock.block(up(room, 0.25), vec3(0.32, 0.25, 0.26), 1.0);
        s.rock.block(up(room, 0.62), vec3(0.62, 0.14, 0.24), 1.0);
        s.rock.drum(4, 1.0, (up(room, 0.64) + Vec3::X * 0.6, 0.18), (up(room, 0.70) + Vec3::X * 1.1, 0.02), PI / 4.0);
        s.rock.dye(iron);
        for k in 0..5 {
            let a = 80.0 + k as f32 * 16.0;
            s.needle(up(way(x * a) * 12.4, -2.6), 0.6, 3.4 - k as f32 * 0.25, way(x * a) * 0.9, k + 540);
        }
    }
}

/// Sunken Temple of the Drowned Gods: the fallen head, broken columns in the water, and falls.
fn temple(s: &mut Scene) {
    s.relief(2, vec3(-1.0, -1.1, -14.2), 8.6, 0.10, 0.0);
    for (x, h, w) in [(8.6f32, 6.8, 1.5), (13.4, 5.4, 1.3), (-12.8, 6.2, 1.5), (-16.8, 4.6, 1.2)] {
        s.needle(vec3(x - w * 1.5, -1.2, -16.4), 1.8, h + 2.6, vec2(-0.4, -0.6), (x * 9.0) as i32 as u32);
        s.needle(vec3(x + w * 1.5, -1.2, -16.4), 1.8, h + 2.0, vec2(0.4, -0.6), (x * 13.0) as i32 as u32);
        s.rock.block(vec3(x, h / 2.0 - 0.8, -17.4), vec3(w + 0.6, h / 2.0 + 0.8, 0.8), 3.0);
        s.rock.dye(s.stone);
        s.fall(vec3(x - w, h, -16.6), vec3(x + w, h, -16.6), h + 0.7);
    }
    // Columns standing in the water, and some that lie in it.
    for (k, a) in [14.0, 48.0, 62.0, 74.0, 108.0, 122.0, 238.0, 252.0, 288.0, 300.0, 312.0, 346.0].into_iter().enumerate() {
        let r = 11.4 + (k % 3) as f32 * 1.7;
        let p = way(a) * r;
        let tall = if p.y > 3.0 { 0.9 } else { [3.6, 1.8, 4.6, 2.6][k % 4] };
        let foot = up(p, -1.1);
        s.rock.drum(10, 2.2, (foot, 0.52), (foot + Vec3::Y * (tall + 1.1), 0.44), 0.0);
        s.rock.drum(10, 2.2, (foot + Vec3::Y * (tall + 1.1), 0.44), (foot + vec3(0.12, tall + 1.35, 0.1), 0.06), 0.0);
        s.rock.dye(s.stone);
        if k % 3 == 0 {
            let d = way(a + 60.0);
            let (a, b) = (up(p + d * 1.4, -0.55), up(p + d * 4.2, -0.35));
            s.root(&[a, a.lerp(b, 0.5), b], (0.42, 0.40), s.stone);
        }
    }
    // An arch over each platform, green with age.
    let moss = Color::srgb(0.40, 0.52, 0.30);
    for i in [1, 4] {
        let r = roads(2)[i];
        let (d, x) = (way(r.0), way(r.0 + 90.0));
        let mid = ends(2, r).1 + d * 2.9;
        let arch: Vec<Vec3> = (0..=10).map(|k| k as f32 / 10.0 * PI).map(|a| up(mid + x * a.cos() * 2.2, 1.2 + a.sin() * 2.6)).collect();
        s.root(&arch, (0.30, 0.30), moss);
        for side in [-1.0, 1.0] {
            let p = up(mid + x * side * 2.2, 0.0);
            s.rock.drum(8, 2.0, (p, 0.42), (p + Vec3::Y * 1.3, 0.34), 0.0);
        }
        s.rock.dye(s.stone);
    }
    for a in [35.0, 95.0, 155.0, 205.0, 265.0, 325.0] {
        s.crystals(up(way(a + 12.0) * 10.6, -1.0), 1.2, vec3(0.2, 1.9, 1.7), a as u32 + 90);
    }
}

/// Bloodroot Alfheim Ruins: a wood with red leaves, a fallen saint, and roots over everything.
fn ruins(s: &mut Scene) {
    let bark = Color::srgb(0.34, 0.22, 0.20);
    let red = vec3(2.4, 0.16, 0.14);
    s.relief(3, vec3(9.6, -0.9, -11.4), 8.0, -0.42, 0.0);
    s.crystals(vec3(-1.5, -1.0, -12.6), 6.4, red, 611);
    s.crystals(vec3(1.9, -1.0, -11.8), 3.6, red, 613);
    for (a, r, z) in [(88.0, 13.6, 2.4), (255.0, 11.8, 2.2), (150.0, 11.6, 1.3), (212.0, 12.0, 1.4)] {
        s.crystals(up(way(a) * r, -1.2), z, red, a as u32 + 620);
    }
    // The arch of roots at the head of the floor.
    for (k, (w, h, out)) in [(3.4, 5.0, 0.0), (3.9, 5.9, -0.5), (3.0, 4.3, 0.5)].into_iter().enumerate() {
        let arch: Vec<Vec3> = (0..=14)
            .map(|i| i as f32 / 14.0 * PI)
            .map(|a| vec3(-a.cos() * w - 1.0, a.sin() * h - 0.3, -9.7 + out + 0.35 * (a * 5.0 + k as f32 * 2.0).sin()))
            .collect();
        s.root(&arch, (0.34, 0.24), bark);
    }
    // Trees out in the thicket: high to the north, low to the south.
    let mut luck = dice(77);
    for k in 0..34 {
        let a = k as f32 * 10.6 + luck() * 6.0;
        let d = way(a);
        let p = d * (13.6 + 9.0 * luck());
        // Clear of the platforms, and of the way in.
        if (p - vec2(9.6, -11.4)).length() < 4.5 || roads(3).iter().any(|r| ends(3, *r).1.distance(p) < r.3 + 2.6) || (d.y > 0.75 && p.x.abs() < 4.5) {
            continue;
        }
        let tall = (if d.y > 0.2 { 2.0 } else { 4.4 }) * (0.75 + 0.6 * luck());
        let lean = vec2(luck() - 0.5, luck() - 0.5) * 1.6;
        let foot = up(p, -1.9);
        let trunk = [foot, foot + up(lean * 0.2, tall * 0.4 + 0.6), foot + up(lean * 0.7, tall * 0.8 + 1.2), foot + up(lean, tall + 1.9)];
        s.root(&trunk, (0.30, 0.10), bark);
        for q in 0..4 {
            let off = Vec2::from_angle(q as f32 * 1.9 + a) * if q == 0 { 0.0 } else { 0.95 };
            let r = 1.0 + 0.7 * luck();
            let crown = lump(trunk[3] + up(off, 0.25 - 0.35 * (q % 2) as f32), vec3(r, r * 0.72, r), k * 5 + q, 0.45);
            s.leaves.add(crown);
            let g = 0.55 + 0.45 * luck();
            s.leaves.dye(Color::srgb(g, g * 0.86, g * 0.86));
        }
    }
    // Roots that come up over the edge on to the floor.
    for (k, a) in [38.0, 112.0, 140.0, 232.0, 262.0, 318.0].into_iter().enumerate() {
        let r = reach(3, a);
        let bend = |t: f32| 9.0 * (t * 4.0 + k as f32).sin();
        let root: Vec<Vec3> = [(3.2, -1.8), (1.9, 0.1), (0.8, 0.62), (0.0, 0.30), (-0.9, 0.12), (-1.8, 0.02)].iter().map(|&(o, h)| up(way(a + bend(o) * 0.35) * (r + o), h)).collect();
        s.root(&root, (0.34, 0.07), bark);
    }
    // What is left of the elves' walls.
    for (x, z, h) in [(-7.4, -10.6, 3.4), (-5.6, -11.2, 2.2), (5.2, -10.4, 2.6)] {
        s.pillar(vec2(x, z), 0.36, h, false);
        s.boulder(vec3(x + 0.9, 0.0, z + 0.5), 0.45, (h * 50.0) as u32);
    }
}

/// Cinderlands Crater: a ring of broken rock torn open by the rift, and two fists reaching out of it.
fn crater(s: &mut Scene) {
    let violet = vec3(1.15, 0.28, 2.6);
    s.relief(4, vec3(-14.4, -2.2, -10.4), 9.6, 0.62, 0.0);
    s.relief(4, vec3(14.8, -2.2, -9.8), 10.4, -0.62, 0.0);
    let mut luck = dice(91);
    // The rim: high behind, only rubble in front.
    for k in 0..40 {
        let a = k as f32 * 9.0;
        let d = way(a);
        if roads(4).iter().any(|r| (a - r.0).abs() < 26.0) {
            continue;
        }
        let north = 0.5 - d.y * 0.5;
        let r = 13.0 + 1.6 * luck();
        if d.y < 0.35 {
            s.needle(up(d * r, -3.0), 1.3 + 0.8 * luck(), 3.6 + 5.5 * north * (0.5 + 0.7 * luck()), d * 1.2, k + 700);
        } else {
            s.boulder(up(d * (12.0 + luck()), -0.5), 0.8 + 0.5 * luck(), k + 740);
        }
    }
    for (a, r, z) in [(20.0, 12.4, 4.4f32), (342.0, 12.6, 3.4), (55.0, 12.4, 2.8), (285.0, 12.6, 3.8), (95.0, 12.4, 2.2), (250.0, 12.4, 1.8), (170.0, 11.9, 1.4)] {
        s.crystals(up(way(a) * r, -0.9), z, violet, a as u32 + 760);
    }
    // Stones the rift holds in the air.
    for k in 0..16 {
        let a = k as f32 * 22.5 + luck() * 12.0;
        let d = way(a);
        let high = if d.y > 0.3 { -1.5 } else { 3.0 + 5.0 * luck() };
        s.boulder(up(d * (17.0 + 6.0 * luck()), high), 0.5 + 0.9 * luck(), k + 780);
    }
    // Drums of the columns that fell.
    for (a, r) in [(40.0, 8.6), (140.0, 8.9), (268.0, 8.9)] {
        let (p, d) = (up(way(a) * r, 0.42), up(way(a + 70.0), 0.0));
        s.root(&[p - d * 0.7, p, p + d * 0.7], (0.44, 0.44), s.stone);
    }
}

/// Rift Throne Arena: the throne up its steps, spikes behind it, and four gates standing open.
fn throne(s: &mut Scene) {
    let red = vec3(2.6, 0.20, 0.10);
    let black = Color::srgb(0.24, 0.18, 0.21);
    for k in 0..5 {
        let (h, w) = (0.24 * (k + 1) as f32, 4.6 - 0.35 * k as f32);
        s.rock.block(vec3(0.0, h / 2.0, -15.4 - 0.45 * k as f32), vec3(w, h / 2.0, 1.9), 2.4);
    }
    s.rock.dye(black);
    s.relief(5, vec3(0.0, 1.1, -16.9), 6.4, 0.0, 0.0);
    // Red cloth from the throne to the way in, over the steps and across the floor on both sides.
    let cloth = |s: &mut Scene, a: Vec3, b: Vec3, n: usize| {
        let w = Vec3::X * 1.05;
        for k in 0..n {
            let (p, q) = (a.lerp(b, k as f32 / n as f32), a.lerp(b, (k + 1) as f32 / n as f32));
            let (u, v) = (p.distance(a) / 5.4, q.distance(a) / 5.4);
            s.carpet.quad([p - w, q - w, q + w, p + w], [vec2(u, 0.0), vec2(v, 0.0), vec2(v, 1.0), vec2(u, 1.0)]);
        }
        s.carpet.dye(Color::srgb(1.0, 0.55, 0.50));
    };
    cloth(s, vec3(0.0, 0.03, -13.4), vec3(0.0, 0.03, -7.9), 8);
    cloth(s, vec3(0.0, 0.03, 7.9), vec3(0.0, 0.03, 15.6), 10);
    for k in 0..5 {
        let (h, z) = (0.24 * (k + 1) as f32, -13.5 - 0.45 * k as f32);
        cloth(s, vec3(0.0, h + 0.015, z - 0.45), vec3(0.0, h + 0.015, z + 0.015), 1);
        cloth(s, vec3(0.0, h + 0.015, z + 0.015), vec3(0.0, h - 0.225, z + 0.016), 1);
    }
    // Spikes behind, leaning in over it like a crown.
    let old = std::mem::replace(&mut s.stone, black);
    for k in 0..15 {
        let x = (k as f32 - 7.0) * 1.55;
        let tall = 12.5 - x.abs() * 0.75;
        s.needle(vec3(x, -3.0, -19.4 + x.abs() * 0.22), 1.05, tall + 2.5, vec2(-x * 0.16, 1.0), k + 800);
    }
    for (k, a) in [38.0, 80.0, 95.0, 128.0, 232.0, 265.0, 280.0, 322.0].into_iter().enumerate() {
        let tall = if way(a).y > 0.2 { 2.2 } else { 5.0 };
        s.needle(up(way(a) * 11.6, -2.6), 0.75, tall + 2.0, way(a) * -0.8, k as u32 + 830);
    }
    s.stone = old;
    // The gates, each facing the middle, on a ledge of its own.
    for a in [50.0f32, 103.0, 257.0, 310.0] {
        let p = way(a) * 11.0;
        s.rock.drum(8, 2.4, (up(p, -3.6), 1.1), (up(p, 0.05), 1.7), 0.2);
        s.rock.dye(s.stone);
        s.relief(6, up(p, -0.1), 4.4, (-p.x).atan2(-p.y), 0.0);
    }
    for (a, r, z) in [(20.0, 11.0, 2.6), (340.0, 11.0, 2.6), (72.0, 11.2, 1.7), (288.0, 11.2, 1.7), (140.0, 11.0, 1.3), (220.0, 11.0, 1.3)] {
        s.crystals(up(way(a) * r, -0.7), z, red, a as u32 + 860);
    }
    // Banners on the tall pillars.
    for (at, _, tall) in pillars(5) {
        let ahead = -at.normalize() * 0.42;
        let (side, top) = (vec2(-ahead.y, ahead.x).normalize() * 0.30, tall - 0.25);
        let p = at + ahead;
        s.carpet.quad([up(p - side, top - 1.9), up(p + side, top - 1.9), up(p + side, top), up(p - side, top)], [vec2(0.35, 0.0), vec2(0.35, 1.0), vec2(0.0, 1.0), vec2(0.0, 0.0)]);
        s.carpet.dye(Color::srgb(1.0, 0.5, 0.45));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::Paths;
    use crate::hero::BODY_WIDE;

    #[test]
    fn every_level_can_be_walked_and_nobody_falls_off_it() {
        for level in 0..LEVELS {
            let plan = plan(level);
            let g = &plan.ground;
            assert!(g.clear(vec2(0.0, 3.4), 0.3) > 1.0);
            for d in plan.doors {
                assert!(g.clear(d, 0.3) > 0.8, "level {level}: a creature would rise in something at {d}");
            }
            let mut furthest = 0.0f32;
            for i in 0..240 {
                let mut at = vec2(0.0, 1.0);
                for _ in 0..500 {
                    at = g.slide(at, at + Vec2::from_angle(i as f32 * 0.0262) * 0.066, BODY_WIDE);
                    assert!(g.clear(at, 0.3) > BODY_WIDE - 0.03, "level {level}: {at}");
                }
                furthest = furthest.max(at.length());
            }
            assert!(furthest > reach(level, 180.0) + 3.0, "level {level}: {furthest}");
            // From every platform to the middle, for the widest creature there is.
            let paths = Paths::new(g);
            for r in roads(level) {
                let (mut at, mut n) = (ends(level, *r).1, 0);
                while at.length() > 3.0 {
                    let to = paths.next(g, at, Vec2::ZERO, 0.70);
                    at = g.slide(at, at + (to - at).clamp_length_max(0.08), 0.70);
                    n += 1;
                    assert!(n < 900, "level {level}: stuck at {at} on the way from {}", r.0);
                }
            }
        }
    }

    #[test]
    fn everything_in_a_level_is_whole() {
        for level in 0..LEVELS {
            let all = scenery(level);
            assert!(all.len() >= 5);
            let mut faces = 0;
            for (paint, s, places) in &all {
                assert!(s.at.iter().all(|p| p.is_finite()), "level {level}: {paint:?}");
                assert!(s.out.iter().all(|p| (p.length() - 1.0).abs() < 0.01), "level {level}: {paint:?}");
                assert_eq!(s.at.len(), s.uv.len());
                assert!(!places.is_empty() && s.dyes.last().is_none_or(|d| d.0 == s.at.len()), "level {level}: {paint:?} has something without a dye");
                faces += s.faces.len() / 3;
            }
            println!("level {level}: {faces} faces");
            assert!(faces < 60_000);
        }
    }
}
