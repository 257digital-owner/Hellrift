//! The dungeon: flagstones, water, walls, torches, floor props and lighting.
//!
//! Purely visual. Nothing here blocks movement or touches gameplay state.

use macroquad::prelude::*;

use crate::actors::{Cast, Scenery};
use crate::art::{alpha, glow, hash, mix, rgb, ring, scale, unit, Art, Batch};
use crate::game::{to_screen, WORLD};
use crate::zones::{self, theme, Zone};

const TILE: f32 = 96.0;
const BRAZIER_SIZE: f32 = 0.86;
/// Height of the coals above the brazier's place on the floor.
const BRAZIER_TOP: f32 = 54.0;
const NO_UV: (f32, f32, f32, f32) = (0.0, 0.0, 0.1, 0.1);

/// Still water as (centre x, centre y, radius x, radius y) in world units.
pub const POOLS: [(f32, f32, f32, f32); 10] = [
    (810.0, 1160.0, 180.0, 122.0),
    (1875.0, 1500.0, 215.0, 138.0),
    (650.0, 600.0, 250.0, 165.0),
    (1930.0, 640.0, 210.0, 150.0),
    (620.0, 1920.0, 265.0, 175.0),
    (1990.0, 2030.0, 250.0, 170.0),
    (1370.0, 770.0, 215.0, 105.0),
    (330.0, 1330.0, 130.0, 200.0),
    (2280.0, 1060.0, 140.0, 205.0),
    (1270.0, 1900.0, 250.0, 120.0),
];

/// Irregular shoreline: radius multiplier at angle `a` for pool `i`.
fn shore(i: usize, a: f32) -> f32 {
    1.0 + 0.11 * (3.0 * a + i as f32 * 1.7).sin() + 0.06 * (5.0 * a + i as f32 * 2.9).sin()
}

pub fn in_water(p: Vec2) -> bool {
    POOLS.iter().enumerate().any(|(i, &(x, y, rx, ry))| {
        let d = vec2((p.x - x) / rx, (p.y - y) / ry);
        d.length() < shore(i, d.y.atan2(d.x))
    })
}

#[derive(Clone, Copy)]
struct Light {
    pos: Vec2,
    color: Color,
    radius: f32,
}

/// Every light in view this frame. Surfaces are shaded per vertex on the CPU.
#[derive(Default)]
pub struct Lights(Vec<Light>);

impl Lights {
    pub fn add(&mut self, pos: Vec2, color: Color, radius: f32) {
        self.0.push(Light { pos, color, radius });
    }

    pub fn at(&self, p: Vec2) -> [f32; 3] {
        let mut sum = zones::ambient(p);
        for l in &self.0 {
            let d = p - l.pos;
            let d2 = d.x * d.x + d.y * d.y;
            let r2 = l.radius * l.radius;
            if d2 < r2 {
                let f = (1.0 - d2 / r2) * (1.0 - d2 / r2);
                sum[0] += l.color.r * f;
                sum[1] += l.color.g * f;
                sum[2] += l.color.b * f;
            }
        }
        sum
    }

    /// The colour a surface of colour `c` shows at world point `p`: muted, like
    /// real stone, and never fully blown out.
    pub fn lit(&self, c: Color, p: Vec2) -> Color {
        let l = self.at(p);
        let v = [c.r * l[0], c.g * l[1], c.b * l[2]];
        let grey = v[0] * 0.32 + v[1] * 0.52 + v[2] * 0.16;
        let v = v.map(|x| {
            let x = (x + (grey - x) * 0.50) * 0.94;
            x / (1.0 + x * 0.22)
        });
        Color::new(v[0].min(1.0), v[1].min(1.0), v[2].min(1.0), c.a)
    }
}

/// The part of the world the camera can see.
pub struct View {
    pub cam: Vec2,
    pub min: Vec2,
    pub max: Vec2,
    pub time: f32,
}

impl View {
    pub fn new(cam: Vec2, time: f32) -> Self {
        let half = vec2(screen_width() / 2.0, screen_height() / 2.0 / 0.82);
        Self { cam, min: cam - half, max: cam + half, time }
    }
    pub fn sees(&self, p: Vec2, pad: f32) -> bool {
        p.x > self.min.x - pad
            && p.x < self.max.x + pad
            && p.y > self.min.y - pad
            && p.y < self.max.y + pad
    }
    pub fn screen(&self, p: Vec2) -> Vec2 {
        to_screen(p, self.cam)
    }
}

#[derive(Clone, Copy)]
enum Fixture {
    Grate,
    Candles,
    Crystal(Color),
}

/// Light-giving floor fixtures: four around the start, the rest on a loose grid.
fn fixtures() -> Vec<(Vec2, Fixture, u32)> {
    let mid = vec2(WORLD / 2.0, WORLD / 2.0);
    let mut out: Vec<(Vec2, Fixture, u32)> = [(-265.0, -205.0), (265.0, -205.0), (-265.0, 205.0), (265.0, 205.0)]
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| (mid + vec2(x, y), Fixture::Grate, i as u32 * 97))
        .collect();
    for iy in 0..7 {
        for ix in 0..7 {
            let h = hash(ix * 31 + 5, iy * 17 + 3);
            let p = vec2(
                ix as f32 * 390.0 + 90.0 + unit(h, 1) * 210.0,
                iy as f32 * 390.0 + 90.0 + unit(h, 2) * 210.0,
            );
            let wet = [vec2(0.0, 0.0), vec2(50.0, 0.0), vec2(-50.0, 0.0), vec2(0.0, 45.0), vec2(0.0, -45.0)]
                .iter()
                .any(|&o| in_water(p + o));
            if wet || p.distance(mid) < 420.0 || p.x > WORLD - 60.0 || p.y > WORLD - 60.0 {
                continue;
            }
            let kind = match h % 6 {
                0 | 1 => Fixture::Grate,
                2 | 3 => Fixture::Candles,
                4 => Fixture::Crystal(match zones::at(p) {
                    Zone::Hall => rgb(0.80, 0.35, 1.00),
                    z => theme(z).mote,
                }),
                _ => continue,
            };
            out.push((p, kind, h));
        }
    }
    out
}

/// Whether something placed at `p` would sit on top of a light fixture.
pub fn near_fixture(p: Vec2) -> bool {
    fixtures().iter().any(|&(at, _, _)| at.distance(p) < 75.0)
}

fn flicker(time: f32, seed: u32) -> f32 {
    let s = (seed % 628) as f32 / 100.0;
    0.90 + 0.07 * (time * 11.0 + s).sin() + 0.05 * (time * 23.0 + s * 1.7).sin()
}

/// Torch positions along the four walls, with the wall each one is on.
fn torches() -> impl Iterator<Item = (Vec2, u32)> {
    (0..7).flat_map(|k| {
        let a = 180.0 + 360.0 * k as f32;
        [
            (vec2(a, 0.0), 0),
            (vec2(a, WORLD), 1),
            (vec2(0.0, a), 2),
            (vec2(WORLD, a), 3),
        ]
    })
}

/// Adds the dungeon's own lights to `lights`.
pub fn light_scene(view: &View, lights: &mut Lights) {
    for (p, kind, h) in fixtures() {
        if !view.sees(p, 360.0) {
            continue;
        }
        let k = flicker(view.time, h);
        let fire = theme(zones::at(p)).light;
        match kind {
            Fixture::Grate => lights.add(p, scale(fire, 1.15 * k), 340.0),
            Fixture::Candles => lights.add(p, scale(fire, 0.85 * k), 230.0),
            Fixture::Crystal(c) => {
                let pulse = 0.75 + 0.15 * (view.time * 1.8 + h as f32 % 6.0).sin();
                lights.add(p, scale(c, pulse), 260.0);
            }
        }
    }
    for (i, (p, _)) in torches().enumerate() {
        if view.sees(p, 360.0) {
            let fire = theme(zones::at(p)).light;
            lights.add(p, scale(fire, 1.1 * flicker(view.time, i as u32 * 41)), 350.0);
        }
    }
    // Pools glow; lava glows hardest.
    for (i, &(x, y, rx, ry)) in POOLS.iter().enumerate() {
        let c = vec2(x, y);
        if !view.sees(c, rx.max(ry) * 1.8) {
            continue;
        }
        let zone = zones::at(c);
        let k = match zone {
            Zone::Forge => 0.85 + 0.12 * (view.time * 2.3 + i as f32).sin(),
            _ => 0.30,
        };
        lights.add(c, scale(theme(zone).shallow, k), rx.max(ry) * 1.7);
    }
    let mid = vec2(WORLD / 2.0, WORLD / 2.0);
    if view.sees(mid, 260.0) {
        lights.add(mid, rgb(0.34, 0.14, 0.50), 250.0);
    }
}

/// One chiselled flagstone covering the world rectangle from `a` to `b`.
fn stone(batch: &mut Batch, view: &View, lights: &Lights, a: Vec2, b: Vec2, h: u32) {
    let jit = |n: u32| (unit(h, n) - 0.5) * 6.0;
    let outer = [
        vec2(a.x + 2.0 + jit(10), a.y + 2.0 + jit(11)),
        vec2(b.x - 2.0 + jit(12), a.y + 2.0 + jit(13)),
        vec2(b.x - 2.0 + jit(14), b.y - 2.0 + jit(15)),
        vec2(a.x + 2.0 + jit(16), b.y - 2.0 + jit(17)),
    ];
    let inset = [vec2(6.0, 6.0), vec2(-6.0, 6.0), vec2(-6.0, -6.0), vec2(6.0, -6.0)];
    let inner = [
        outer[0] + inset[0],
        outer[1] + inset[1],
        outer[2] + inset[2],
        outer[3] + inset[3],
    ];
    let mid = (a + b) * 0.5;
    let base = if (h >> 4) % 16 < 11 {
        zones::blend(mid, |t| t.stone)
    } else {
        zones::blend(mid, |t| t.stone_alt)
    };
    let base = scale(base, 0.90 + unit(h, 2) * 0.28);
    let shade = |k: f32, p: Vec2| lights.lit(scale(base, k), p);
    // Where light wells up between the stones, it catches their edges too.
    let seam = zones::blend(mid, |t| t.seam);
    let pulse = 0.65 + 0.35 * (view.time * 1.7 + mid.x * 0.013 + mid.y * 0.019).sin();
    let rim = (seam.a - 0.4).max(0.0) * pulse;
    let edge = |k: f32, p: Vec2| mix(shade(k, p), alpha(seam, 1.0), rim);
    let o = outer.map(|p| view.screen(p));
    let n = inner.map(|p| view.screen(p));
    let (u, v) = (unit(h, 3) * 0.55, unit(h, 4) * 0.55);
    let uv = (u, v, (b.x - a.x) / 256.0, (b.y - a.y) / 256.0);
    batch.quad(
        n,
        // Worn unevenly, so no slab is perfectly flat.
        [0, 1, 2, 3].map(|i| shade(0.84 + 0.30 * unit(h, 40 + i as u32), inner[i])),
        uv,
    );
    // Bevel: lit from the top left, shadowed bottom right.
    for (i, k) in [1.45, 0.66, 0.52, 1.15].into_iter().enumerate() {
        let j = (i + 1) % 4;
        batch.quad(
            [o[i], o[j], n[j], n[i]],
            [edge(k, outer[i]), edge(k, outer[j]), shade(k, inner[j]), shade(k, inner[i])],
            (u, v, 0.2, 0.05),
        );
    }
}

fn tiles(view: &View) -> impl Iterator<Item = (i32, i32)> {
    let last = (WORLD / TILE).ceil() as i32;
    let x0 = ((view.min.x / TILE).floor() as i32).max(0);
    let x1 = ((view.max.x / TILE).floor() as i32 + 1).min(last);
    let y0 = ((view.min.y / TILE).floor() as i32).max(0);
    let y1 = ((view.max.y / TILE).floor() as i32 + 1).min(last);
    (y0..y1).flat_map(move |y| (x0..x1).map(move |x| (x, y)))
}

pub fn floor(art: &Art, view: &View, lights: &Lights) {
    let edge = vec2(WORLD, WORLD);
    let mut mortar = Batch::new(None);
    for (tx, ty) in tiles(view) {
        let a = vec2(tx as f32, ty as f32) * TILE;
        let b = (a + vec2(TILE, TILE)).min(edge);
        let c = [a, vec2(b.x, a.y), b, vec2(a.x, b.y)];
        let seams = c.map(|p| {
            let rest = lights.lit(zones::blend(p, |t| t.mortar), p);
            let seam = zones::blend(p, |t| t.seam);
            let pulse = 0.65 + 0.35 * (view.time * 1.7 + p.x * 0.013 + p.y * 0.019).sin();
            mix(rest, alpha(seam, 1.0), seam.a * pulse)
        });
        mortar.quad(c.map(|p| view.screen(p)), seams, NO_UV);
    }
    mortar.flush();

    let mut stones = Batch::new(Some(art.grain.clone()));
    for (tx, ty) in tiles(view) {
        let a = vec2(tx as f32, ty as f32) * TILE;
        let b = (a + vec2(TILE, TILE)).min(edge);
        if b.x - a.x < 40.0 || b.y - a.y < 40.0 {
            continue;
        }
        let m = (a + b) * 0.5;
        let h = hash(tx, ty);
        let parts: &[(Vec2, Vec2)] = &match h % 6 {
            0..=2 => vec![(a, b)],
            3 => vec![(a, vec2(b.x, m.y)), (vec2(a.x, m.y), b)],
            4 => vec![(a, vec2(m.x, b.y)), (vec2(m.x, a.y), b)],
            _ => vec![
                (a, m),
                (vec2(m.x, a.y), vec2(b.x, m.y)),
                (vec2(a.x, m.y), vec2(m.x, b.y)),
                (m, b),
            ],
        };
        for (i, &(p, q)) in parts.iter().enumerate() {
            stone(&mut stones, view, lights, p, q, hash(h as i32, i as i32));
        }
    }
    stones.flush();

    // Cracks, and whatever grows or pools on the stone here.
    for (tx, ty) in tiles(view) {
        let h = hash(tx * 7 + 1, ty * 13 + 9);
        let a = vec2(tx as f32, ty as f32) * TILE;
        if a.x + TILE >= WORLD || a.y + TILE >= WORLD {
            continue;
        }
        let zone = zones::at(a + vec2(TILE, TILE) * 0.5);
        let molten = zone == Zone::Forge;
        if h % (if molten { 3 } else { 7 }) == 0 {
            let mut p = a + vec2(20.0 + unit(h, 1) * 50.0, 16.0 + unit(h, 2) * 30.0);
            for n in 0..4 {
                let q = p + vec2((unit(h, 3 + n) - 0.4) * 30.0, unit(h, 9 + n) * 16.0);
                let (s, e) = (view.screen(p), view.screen(q));
                let w = 2.2 - n as f32 * 0.4;
                if molten {
                    let beat = 0.7 + 0.3 * (view.time * 2.0 + (h % 60) as f32).sin();
                    draw_line(s.x, s.y, e.x, e.y, w * 4.5, Color::new(1.0, 0.35, 0.0, 0.35 * beat));
                    draw_line(s.x, s.y, e.x, e.y, w * 1.6, Color::new(1.0, 0.80, 0.20, beat));
                } else {
                    draw_line(s.x, s.y, e.x, e.y, w, Color::new(0.05, 0.02, 0.07, 0.75));
                }
                p = q;
            }
        }
        let (every, growth) = match zone {
            Zone::Grotto => (5, Color::new(0.45, 0.95, 0.10, 0.55)),
            Zone::Crypt => (9, Color::new(0.05, 0.75, 0.60, 0.45)),
            Zone::Shrine => (7, Color::new(0.55, 0.00, 0.04, 0.70)),
            Zone::Hall => (23, Color::new(0.90, 0.70, 0.20, 0.45)),
            Zone::Forge => (0, WHITE),
        };
        if every > 0 && h % every == 3 {
            for n in 0..14 {
                let p = a + vec2(unit(h, 20 + n) * TILE, unit(h, 40 + n) * TILE * 0.5);
                let s = view.screen(p);
                let c = lights.lit(growth, p);
                draw_ellipse(s.x, s.y, 3.0 + unit(h, 60 + n) * 6.0, 2.0 + unit(h, 80 + n) * 3.0, 0.0, c);
            }
        }
    }
}

/// The summoning circle where every run starts, and a smaller seal in the
/// far corner of each other area.
pub fn rune_circles(view: &View) {
    let mid = vec2(WORLD / 2.0, WORLD / 2.0);
    let seals = [
        (mid, 1.0, rgb(0.72, 0.42, 1.00)),
        (vec2(330.0, 300.0), 0.75, CRYPT_SEAL),
        (vec2(2270.0, 330.0), 0.75, FORGE_SEAL),
        (vec2(260.0, 2330.0), 0.75, GROTTO_SEAL),
        (vec2(2340.0, 2340.0), 0.75, SHRINE_SEAL),
    ];
    for (at, size, hue) in seals {
        if view.sees(at, 240.0 * size) {
            rune_circle(view, at, size, hue);
        }
    }
}

const CRYPT_SEAL: Color = Color::new(0.20, 0.95, 1.00, 1.0);
const FORGE_SEAL: Color = Color::new(1.00, 0.55, 0.05, 1.0);
const GROTTO_SEAL: Color = Color::new(0.55, 1.00, 0.15, 1.0);
const SHRINE_SEAL: Color = Color::new(1.00, 0.12, 0.28, 1.0);

fn rune_circle(view: &View, at_world: Vec2, size: f32, hue: Color) {
    let s = view.screen(at_world);
    let pulse = 0.5 + 0.5 * (view.time * 1.6).sin();
    let c = alpha(hue, 0.42 + 0.28 * pulse);
    glow(s, 240.0 * size, 240.0 * size * 0.82, alpha(hue, 0.13 + 0.07 * pulse));
    let squash = vec2(size, 0.82 * size);
    let mut b = Batch::new(None);
    for (r, w) in [(188.0, 4.0), (156.0, 2.0), (62.0, 2.0)] {
        ring(&mut b, s, squash * r, squash * (r + w), c, c);
    }
    b.flush();
    let at = |a: f32, r: f32| s + vec2(a.cos(), a.sin() * 0.82) * (r * size);
    for i in 0..16u32 {
        let a = i as f32 / 16.0 * std::f32::consts::TAU + view.time * 0.05;
        let h = hash(i as i32, 77);
        let (p, q) = (at(a, 164.0), at(a + (unit(h, 1) - 0.5) * 0.14, 182.0));
        draw_line(p.x, p.y, q.x, q.y, 2.0, c);
        let (p, q) = (at(a - 0.05, 170.0 + unit(h, 2) * 8.0), at(a + 0.05, 170.0 + unit(h, 3) * 8.0));
        draw_line(p.x, p.y, q.x, q.y, 2.0, c);
    }
    for i in 0..8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU;
        let (p, q) = (at(a, 62.0), at(a + std::f32::consts::TAU * 3.0 / 8.0, 62.0));
        draw_line(p.x, p.y, q.x, q.y, 1.5, alpha(c, c.a * 0.7));
    }
}

/// Bones, skulls, rubble and broken pots.
pub fn debris(view: &View, lights: &Lights) {
    const CELL: f32 = 170.0;
    let x0 = (view.min.x / CELL).floor() as i32;
    let x1 = (view.max.x / CELL).floor() as i32;
    let y0 = (view.min.y / CELL).floor() as i32;
    let y1 = (view.max.y / CELL).floor() as i32;
    for cy in y0..=y1 {
        for cx in x0..=x1 {
            let h = hash(cx * 3 + 11, cy * 5 + 2);
            let p = vec2(cx as f32 + unit(h, 1), cy as f32 + unit(h, 2)) * CELL;
            if p.x < 40.0 || p.y < 40.0 || p.x > WORLD - 40.0 || p.y > WORLD - 40.0 || in_water(p) {
                continue;
            }
            let s = view.screen(p);
            let dark = Color::new(0.0, 0.0, 0.0, 0.35);
            match h % 9 {
                0 => {
                    let bone = lights.lit(rgb(0.86, 0.80, 0.66), p);
                    for n in 0..3 {
                        let a = unit(h, 5 + n) * 6.3;
                        let o = s + vec2((unit(h, 8 + n) - 0.5) * 26.0, (unit(h, 11 + n) - 0.5) * 14.0);
                        let d = vec2(a.cos(), a.sin() * 0.6) * 10.0;
                        draw_line(o.x - d.x, o.y - d.y + 2.0, o.x + d.x, o.y + d.y + 2.0, 4.0, dark);
                        draw_line(o.x - d.x, o.y - d.y, o.x + d.x, o.y + d.y, 3.0, bone);
                        draw_circle(o.x - d.x, o.y - d.y, 2.6, bone);
                        draw_circle(o.x + d.x, o.y + d.y, 2.6, bone);
                    }
                }
                1 => {
                    let bone = lights.lit(rgb(0.90, 0.84, 0.70), p);
                    draw_ellipse(s.x, s.y + 5.0, 10.0, 4.0, 0.0, dark);
                    draw_circle(s.x, s.y - 2.0, 7.0, bone);
                    draw_rectangle(s.x - 4.0, s.y + 2.0, 8.0, 5.0, bone);
                    draw_circle(s.x - 2.8, s.y - 2.0, 2.0, BLACK);
                    draw_circle(s.x + 2.8, s.y - 2.0, 2.0, BLACK);
                }
                2 | 3 => {
                    for n in 0..6 {
                        let o = s + vec2((unit(h, 5 + n) - 0.5) * 34.0, (unit(h, 15 + n) - 0.5) * 18.0);
                        let r = 3.0 + unit(h, 25 + n) * 6.0;
                        let c = lights.lit(rgb(0.50, 0.44, 0.50), p);
                        draw_ellipse(o.x, o.y + r * 0.5, r * 1.1, r * 0.5, 0.0, dark);
                        draw_poly(o.x, o.y, 5, r, unit(h, 35 + n) * 72.0, c);
                        draw_poly(o.x - r * 0.2, o.y - r * 0.25, 5, r * 0.5, unit(h, 35 + n) * 72.0, scale(c, 1.35));
                    }
                }
                4 => {
                    let clay = lights.lit(rgb(0.72, 0.38, 0.22), p);
                    draw_ellipse(s.x, s.y + 4.0, 16.0, 6.0, 0.0, dark);
                    for n in 0..5 {
                        let o = s + vec2((unit(h, 5 + n) - 0.5) * 30.0, (unit(h, 15 + n) - 0.5) * 14.0);
                        draw_triangle(o + vec2(-6.0, 2.0), o + vec2(5.0, 3.0), o + vec2(unit(h, 25 + n) * 6.0 - 3.0, -6.0), clay);
                    }
                }
                5 | 6 => local_prop(view, lights, p, s, h),
                _ => {}
            }
        }
    }
}

/// Dressing that only one area has.
fn local_prop(view: &View, lights: &Lights, p: Vec2, s: Vec2, h: u32) {
    let dark = Color::new(0.0, 0.0, 0.0, 0.40);
    let beat = 0.75 + 0.25 * (view.time * 2.2 + (h % 63) as f32 * 0.1).sin();
    match zones::at(p) {
        Zone::Grotto => {
            glow(s + vec2(0.0, -8.0), 48.0, 34.0, Color::new(0.45, 1.0, 0.15, 0.30 * beat));
            for n in 0..4u32 {
                let o = s + vec2((unit(h, 5 + n) - 0.5) * 36.0, (unit(h, 15 + n) - 0.5) * 16.0);
                let tall = 6.0 + unit(h, 25 + n) * 11.0;
                let cap = if n % 2 == 0 { rgb(0.75, 1.0, 0.15) } else { rgb(0.95, 0.35, 0.90) };
                draw_ellipse(o.x, o.y + 1.0, 6.0, 2.5, 0.0, dark);
                draw_line(o.x, o.y, o.x, o.y - tall, 3.0, rgb(0.85, 0.90, 0.70));
                draw_ellipse(o.x, o.y - tall, 8.0, 5.0, 0.0, scale(cap, 0.7));
                draw_ellipse(o.x - 1.5, o.y - tall - 1.5, 5.0, 3.0, 0.0, cap);
                draw_circle(o.x - 2.0, o.y - tall - 2.0, 1.2, WHITE);
            }
        }
        Zone::Crypt => {
            glow(s, 44.0, 30.0, Color::new(0.10, 0.90, 1.0, 0.28 * beat));
            for n in 0..4u32 {
                let x = s.x + (n as f32 - 1.5) * 9.0;
                let tall = 8.0 + unit(h, 25 + n) * 16.0;
                let tip = vec2(x + (n as f32 - 1.5) * 3.0, s.y - tall);
                draw_triangle(vec2(x - 4.0, s.y), vec2(x, s.y + 2.0), tip, rgb(0.70, 1.0, 1.0));
                draw_triangle(vec2(x, s.y + 2.0), vec2(x + 4.0, s.y), tip, rgb(0.05, 0.55, 0.75));
            }
        }
        Zone::Forge => {
            glow(s, 40.0, 28.0, Color::new(1.0, 0.40, 0.0, 0.40 * beat));
            for n in 0..4u32 {
                let o = s + vec2((unit(h, 5 + n) - 0.5) * 34.0, (unit(h, 15 + n) - 0.5) * 16.0);
                let r = 4.0 + unit(h, 25 + n) * 7.0;
                draw_poly(o.x, o.y, 6, r + 1.5, unit(h, 35 + n) * 60.0, rgb(1.0, 0.55, 0.05));
                draw_poly(o.x, o.y - 1.5, 6, r, unit(h, 35 + n) * 60.0, lights.lit(rgb(0.26, 0.16, 0.16), p));
            }
        }
        Zone::Shrine => {
            draw_ellipse(s.x, s.y + 4.0, 30.0, 16.0, 0.0, Color::new(0.45, 0.0, 0.03, 0.75));
            let bone = lights.lit(rgb(0.92, 0.84, 0.72), p);
            for (x, y) in [(-9.0, 1.0), (9.0, 2.0), (0.0, -7.0)] {
                let o = s + vec2(x, y);
                draw_circle(o.x, o.y, 6.5, bone);
                draw_rectangle(o.x - 3.5, o.y + 3.0, 7.0, 4.5, bone);
                draw_circle(o.x - 2.4, o.y, 1.8, rgb(1.0, 0.10, 0.20));
                draw_circle(o.x + 2.4, o.y, 1.8, rgb(1.0, 0.10, 0.20));
            }
        }
        Zone::Hall => {
            for n in 0..7u32 {
                let o = s + vec2((unit(h, 5 + n) - 0.5) * 32.0, (unit(h, 15 + n) - 0.5) * 16.0);
                draw_ellipse(o.x, o.y + 1.5, 4.5, 3.0, 0.0, dark);
                draw_ellipse(o.x, o.y, 4.0, 2.8, 0.0, lights.lit(rgb(1.0, 0.80, 0.25), p));
            }
            let glint = (view.time * 3.0 + (h % 40) as f32).sin().max(0.0).powi(6);
            draw_line(s.x - 7.0 * glint, s.y - 2.0, s.x + 7.0 * glint, s.y - 2.0, 1.5, alpha(WHITE, glint));
            draw_line(s.x, s.y - 2.0 - 7.0 * glint, s.x, s.y - 2.0 + 7.0 * glint, 1.5, alpha(WHITE, glint));
        }
    }
}

/// A flickering flame whose base is at `at`.
pub fn flame(at: Vec2, size: f32, time: f32, seed: u32, outer: Color, inner: Color) {
    let s = (seed % 100) as f32;
    for (k, c) in [(1.0, alpha(outer, 0.85)), (0.66, mix(outer, inner, 0.5)), (0.36, inner)] {
        let sway = (time * 9.0 + s).sin() * size * 0.25 * k;
        let tall = size * k * (2.0 + 0.45 * (time * 14.0 + s * 2.0).sin());
        let w = size * k * 0.72;
        draw_ellipse(at.x, at.y - size * k * 0.45, w, size * k * 0.6, 0.0, c);
        draw_triangle(
            vec2(at.x - w * 0.96, at.y - size * k * 0.55),
            vec2(at.x + w * 0.96, at.y - size * k * 0.55),
            vec2(at.x + sway, at.y - tall),
            c,
        );
    }
}

/// Where the braziers in view stand.
pub fn braziers(view: &View) -> Vec<(Vec2, u32)> {
    fixtures()
        .into_iter()
        .filter(|&(p, kind, _)| matches!(kind, Fixture::Grate) && view.sees(p, 120.0))
        .map(|(p, _, h)| (p, h))
        .collect()
}

/// A tall iron fire bowl on a stone foot.
pub fn brazier(cast: &Cast, view: &View, lights: &Lights, p: Vec2, h: u32) {
    let s = view.screen(p);
    let look = theme(zones::at(p));
    cast.prop(Scenery::Brazier, s + vec2(0.0, 10.0), BRAZIER_SIZE, lights.at(p), 1.0);
    let bowl = s + vec2(0.0, -BRAZIER_TOP);
    glow(bowl, 24.0, 15.0, alpha(look.flame, 0.80));
    for n in 0..4 {
        let off = vec2((n as f32 - 1.5) * 8.5, 5.0 - (n % 2) as f32 * 6.0);
        flame(bowl + off, 8.0 + (n % 2) as f32 * 3.5, view.time, h.wrapping_add(n * 37), look.flame, look.core);
    }
    glow(bowl + vec2(0.0, -14.0), 95.0, 85.0, alpha(look.light, 0.26));
}

/// Candles, crystals and the stone rounds that braziers stand on.
pub fn floor_fixtures(view: &View, lights: &Lights) {
    for (p, kind, h) in fixtures() {
        if !view.sees(p, 90.0) {
            continue;
        }
        let s = view.screen(p);
        let t = view.time;
        let look = theme(zones::at(p));
        match kind {
            Fixture::Grate => {
                // The brazier itself is drawn with the figures, so they can pass behind it.
                draw_ellipse(s.x, s.y, 46.0, 34.0, 0.0, lights.lit(rgb(0.30, 0.26, 0.27), p));
                draw_ellipse(s.x, s.y - 1.5, 41.0, 30.0, 0.0, lights.lit(rgb(0.42, 0.37, 0.38), p));
                glow(s, 90.0, 62.0, alpha(look.light, 0.22));
            }
            Fixture::Candles => {
                draw_ellipse(s.x, s.y + 3.0, 22.0, 12.0, 0.0, lights.lit(rgb(0.80, 0.72, 0.55), p));
                for n in 0..5u32 {
                    let o = s + vec2((unit(h, 30 + n) - 0.5) * 34.0, (unit(h, 50 + n) - 0.5) * 14.0 + 3.0);
                    let tall = 8.0 + unit(h, 70 + n) * 14.0;
                    draw_rectangle(o.x - 3.0, o.y - tall, 6.0, tall, rgb(0.93, 0.86, 0.68));
                    draw_rectangle(o.x + 1.0, o.y - tall, 2.0, tall, rgb(0.66, 0.56, 0.42));
                    flame(o + vec2(0.0, -tall), 4.6, t, h.wrapping_add(n * 53), look.flame, look.core);
                }
                glow(s + vec2(0.0, -14.0), 58.0, 48.0, alpha(look.light, 0.26));
            }
            Fixture::Crystal(c) => {
                draw_ellipse(s.x, s.y + 6.0, 24.0, 10.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.45));
                for n in 0..5u32 {
                    let x = s.x + (n as f32 - 2.0) * 8.0 + (unit(h, 30 + n) - 0.5) * 5.0;
                    let lean = (n as f32 - 2.0) * 5.0;
                    let tall = 16.0 + unit(h, 50 + n) * 24.0 - (n as f32 - 2.0).abs() * 4.0;
                    let y = s.y + 6.0 - (n % 2) as f32 * 5.0;
                    let tip = vec2(x + lean, y - tall);
                    draw_triangle(vec2(x - 6.0, y), vec2(x, y + 3.0), tip, mix(c, WHITE, 0.45));
                    draw_triangle(vec2(x, y + 3.0), vec2(x + 6.0, y), tip, scale(c, 0.55));
                }
                glow(s + vec2(0.0, -12.0), 70.0, 58.0, alpha(c, 0.30));
            }
        }
    }
}

/// Water pools with shoreline, moving highlights, ripples and wakes.
pub fn water(view: &View, lights: &Lights, wakes: &[(Vec2, f32)]) {
    const SIDES: usize = 36;
    let t = view.time;
    for (i, &(x, y, rx, ry)) in POOLS.iter().enumerate() {
        let c = vec2(x, y);
        if !view.sees(c, rx.max(ry) * 1.4) {
            continue;
        }
        let point = |n: usize, f: f32| {
            let a = (n % SIDES) as f32 / SIDES as f32 * std::f32::consts::TAU;
            let k = shore(i, a) * f;
            c + vec2(a.cos() * rx * k, a.sin() * ry * k)
        };
        let zone = zones::at(c);
        let look = theme(zone);
        let molten = zone == Zone::Forge;
        let bright = mix(look.shallow, WHITE, 0.55);
        let colour = |p: Vec2, f: f32| {
            let base = mix(look.deep, look.shallow, f * f * f);
            let wave = (p.x * 0.047 + t * 2.1 + (p.y * 0.031).sin() * 2.0).sin()
                * (p.y * 0.063 - t * 1.6 + (p.x * 0.022).sin()).sin();
            let shine = wave.max(0.0) * wave.max(0.0);
            // Lava shines by itself; other liquids pick up nearby light.
            let (mut r, mut g, mut b) = (base.r, base.g, base.b);
            if molten {
                g += shine * 0.30;
            } else {
                let (l, dim) = (lights.at(p), zones::ambient(p));
                r += (l[0] - dim[0]).max(0.0) * 0.20 + shine * bright.r * 0.28;
                g += (l[1] - dim[1]).max(0.0) * 0.16 + shine * bright.g * 0.28;
                b += (l[2] - dim[2]).max(0.0) * 0.12 + shine * bright.b * 0.28;
            }
            // Murky liquid; only lava keeps its full colour.
            let grey = if molten { 0.0 } else { 0.34 };
            let mean = r * 0.32 + g * 0.52 + b * 0.16;
            let [r, g, b] = [r, g, b].map(|x| (x + (mean - x) * grey) * (1.0 - grey * 0.55));
            Color::new(r.min(1.0), g.min(1.0), b.min(1.0), 0.96)
        };
        let mut b = Batch::new(None);
        // Raised stone lip around the edge.
        for n in 0..SIDES {
            let shade = if hash(n as i32, i as i32) % 2 == 0 { 1.0 } else { 0.82 };
            let lip = scale(rgb(0.66, 0.58, 0.60), shade);
            let q = [point(n, 1.15), point(n + 1, 1.15), point(n + 1, 0.99), point(n, 0.99)];
            let cols = [
                lights.lit(lip, q[0]),
                lights.lit(lip, q[1]),
                lights.lit(scale(lip, 0.35), q[2]),
                lights.lit(scale(lip, 0.35), q[3]),
            ];
            b.quad(q.map(|p| view.screen(p)), cols, NO_UV);
            let (s, e) = (view.screen(q[0]), view.screen(q[3]));
            let joint = Color::new(0.05, 0.02, 0.07, 0.7);
            b.quad([s, s + vec2(2.5, 0.0), e + vec2(2.5, 0.0), e], [joint; 4], NO_UV);
        }
        for (f0, f1) in [(0.0, 0.3), (0.3, 0.55), (0.55, 0.75), (0.75, 0.9), (0.9, 1.0)] {
            for n in 0..SIDES {
                let q = [point(n, f0), point(n + 1, f0), point(n + 1, f1), point(n, f1)];
                let cols = [colour(q[0], f0), colour(q[1], f0), colour(q[2], f1), colour(q[3], f1)];
                b.quad(q.map(|p| view.screen(p)), cols, NO_UV);
            }
        }
        // Foam where the water meets the stone.
        for n in 0..SIDES {
            let a = 0.28 + 0.18 * (t * 2.0 + n as f32 * 0.9).sin();
            let q = [point(n, 0.945), point(n + 1, 0.945), point(n + 1, 0.99), point(n, 0.99)];
            let edge = alpha(bright, if molten { a + 0.35 } else { a });
            b.quad(q.map(|p| view.screen(p)), [alpha(edge, 0.0), alpha(edge, 0.0), edge, edge], NO_UV);
        }
        // Drips making rings.
        for k in 0..4 {
            let h = hash(i as i32 * 9, k);
            let phase = (t * 0.38 + unit(h, 1)).fract();
            let a = unit(h, 2) * 6.3;
            let p = c + vec2(a.cos() * rx, a.sin() * ry) * (unit(h, 3) * 0.55);
            let r = vec2(1.0, 0.72) * (5.0 + phase * 34.0);
            let col = alpha(bright, (1.0 - phase) * 0.45);
            ring(&mut b, view.screen(p), r, r + vec2(2.0, 1.6), col, col);
        }
        b.flush();
        if molten {
            // Plates of cooling crust adrift on the lava.
            for k in 0..20 {
                let h = hash(i as i32 * 31 + 5, k);
                let a = unit(h, 1) * 6.3;
                let drift = vec2((t * 0.5 + unit(h, 3) * 6.3).sin() * 7.0, (t * 0.37 + unit(h, 4) * 6.3).sin() * 4.0);
                let p = c + vec2(a.cos() * rx, a.sin() * ry) * (unit(h, 2).sqrt() * 0.78) + drift;
                let q = view.screen(p);
                let (size, turn) = (9.0 + unit(h, 5) * 17.0, unit(h, 6) * 72.0);
                draw_poly(q.x, q.y, 5, size + 3.0, turn, Color::new(1.0, 0.55, 0.02, 0.85));
                draw_poly(q.x, q.y, 5, size, turn, rgb(0.20, 0.06, 0.05));
                draw_poly(q.x - size * 0.14, q.y - size * 0.16, 5, size * 0.55, turn, rgb(0.34, 0.11, 0.08));
            }
        }
        for k in 0..14 {
            let h = hash(i as i32 * 23, k);
            let blink = (t * 2.2 + unit(h, 1) * 6.3).sin().max(0.0);
            let a = unit(h, 2) * 6.3;
            let p = view.screen(c + vec2(a.cos() * rx, a.sin() * ry) * (unit(h, 3).sqrt() * 0.82));
            draw_line(p.x - 7.0 * blink, p.y, p.x + 7.0 * blink, p.y, 1.6, alpha(bright, 0.70 * blink));
        }
    }
    let mut b = Batch::new(None);
    for &(p, age) in wakes {
        if !view.sees(p, 90.0) {
            continue;
        }
        let r = vec2(1.0, 0.72) * (10.0 + age * 52.0);
        let col = Color::new(0.80, 0.96, 1.0, (1.0 - age / 1.1).max(0.0) * 0.65);
        ring(&mut b, view.screen(p) + vec2(0.0, 12.0), r, r + vec2(3.0, 2.4), col, col);
    }
    b.flush();
}

/// A block of wall seen from the front or from above.
fn block(b: &mut Batch, x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color, seed: u32) {
    let p = [vec2(x, y), vec2(x + w, y), vec2(x + w, y + h), vec2(x, y + h)];
    let uv = (unit(seed, 1) * 0.6, unit(seed, 2) * 0.6, w / 256.0, h / 256.0);
    b.quad(p, [top, top, bottom, bottom], uv);
    b.quad(
        [p[0], p[1], p[1] + vec2(0.0, 3.0), p[0] + vec2(0.0, 3.0)],
        [scale(top, 1.5); 4],
        uv,
    );
}

/// The walls around the edge of the world, outside the playable area.
pub fn walls(art: &Art, view: &View, lights: &Lights) {
    const FACE: f32 = 225.0;
    // Walls take on the colour of the area they border.
    let stone = |p: Vec2| mix(rgb(0.56, 0.44, 0.47), zones::blend(p, |t| t.stone), 0.70);
    let cap = |p: Vec2| mix(rgb(0.62, 0.56, 0.68), zones::blend(p, |t| t.stone), 0.45);
    let mut b = Batch::new(Some(art.grain.clone()));

    // North wall, facing the camera.
    if view.min.y < 40.0 {
        let base = view.screen(vec2(0.0, 0.0)).y;
        for row in 0..9 {
            let mut x = -96.0 - (row % 2) as f32 * 32.0;
            while x < WORLD + 96.0 {
                if x + 64.0 > view.min.x && x < view.max.x {
                    let p = vec2(x + 32.0, 12.0);
                    let h = hash(x as i32, row);
                    let k = 1.10 - row as f32 * 0.085;
                    let c = scale(lights.lit(scale(stone(p), 0.82 + unit(h, 3) * 0.36), p), k);
                    let sx = view.screen(vec2(x, 0.0)).x;
                    block(&mut b, sx + 1.0, base - (row + 1) as f32 * 25.0 + 1.0, 62.0, 23.0, c, scale(c, 0.72), h);
                }
                x += 64.0;
            }
        }
        let mut x = -96.0;
        while x < WORLD + 96.0 {
            if x + 96.0 > view.min.x && x < view.max.x {
                let p = vec2(x + 48.0, 0.0);
                let c = lights.lit(cap(p), p);
                let sx = view.screen(vec2(x, 0.0)).x;
                block(&mut b, sx + 1.0, base - FACE - 34.0, 94.0, 34.0, c, scale(c, 0.6), hash(x as i32, 99));
            }
            x += 96.0;
        }
        for k in 0..8 {
            let x = 360.0 * k as f32;
            if x + 40.0 > view.min.x && x - 40.0 < view.max.x {
                let p = vec2(x, 20.0);
                let c = lights.lit(cap(p), p);
                let sx = view.screen(vec2(x, 0.0)).x;
                block(&mut b, sx - 22.0, base - FACE - 40.0, 44.0, FACE + 40.0, c, scale(c, 0.55), k);
                block(&mut b, sx - 28.0, base - 16.0, 56.0, 20.0, c, scale(c, 0.5), k + 50);
            }
        }
    }

    // West, east and south walls, seen from above.
    let side = |b: &mut Batch, x: f32, w: f32| {
        let mut y = -96.0;
        while y < WORLD {
            if y + 64.0 > view.min.y && y < view.max.y {
                let p = vec2(x + w / 2.0, y + 32.0);
                let h = hash(x as i32, y as i32);
                let c = lights.lit(scale(cap(p), 0.75 + unit(h, 3) * 0.3), p);
                let s = view.screen(vec2(x, y));
                block(b, s.x + 1.0, s.y + 1.0, w - 2.0, 64.0 * 0.82 - 2.0, c, scale(c, 0.75), h);
            }
            y += 64.0;
        }
    };
    if view.min.x < 0.0 {
        side(&mut b, -88.0, 88.0);
    }
    if view.max.x > WORLD {
        side(&mut b, WORLD, 88.0);
    }
    if view.max.y > WORLD {
        let y = view.screen(vec2(0.0, WORLD)).y;
        let mut x = -88.0;
        while x < WORLD + 88.0 {
            if x + 96.0 > view.min.x && x < view.max.x {
                let h = hash(x as i32, 7);
                let p = vec2(x + 48.0, WORLD);
                let c = lights.lit(scale(cap(p), 0.75 + unit(h, 3) * 0.3), p);
                let sx = view.screen(vec2(x, 0.0)).x;
                block(&mut b, sx + 1.0, y + 1.0, 94.0, 56.0, c, scale(c, 0.6), h);
                block(&mut b, sx + 1.0, y + 58.0, 94.0, 40.0, scale(c, 0.4), scale(c, 0.15), h);
            }
            x += 96.0;
        }
    }
    b.flush();

    if view.min.y < 40.0 {
        banners(view, lights);
    }

    // Contact shadows where floor meets wall.
    let mut s = Batch::new(None);
    let dark = Color::new(0.0, 0.0, 0.0, 0.6);
    let none = Color::new(0.0, 0.0, 0.0, 0.0);
    for (a, c, inward) in [
        (vec2(0.0, 0.0), vec2(WORLD, 0.0), vec2(0.0, 46.0)),
        (vec2(0.0, 0.0), vec2(0.0, WORLD), vec2(36.0, 0.0)),
        (vec2(WORLD, 0.0), vec2(WORLD, WORLD), vec2(-36.0, 0.0)),
    ] {
        let q = [a, c, c + inward, a + inward];
        s.quad(q.map(|p| view.screen(p)), [dark, dark, none, none], NO_UV);
    }
    s.flush();

    // Torches.
    for (i, (p, wall)) in torches().enumerate() {
        if !view.sees(p, 200.0) {
            continue;
        }
        let foot = view.screen(p);
        let at = match wall {
            0 => foot + vec2(0.0, -86.0),
            1 => foot + vec2(0.0, 24.0),
            2 => foot + vec2(-40.0, -8.0),
            _ => foot + vec2(40.0, -8.0),
        };
        draw_line(at.x, at.y + 22.0, at.x, at.y, 7.0, rgb(0.30, 0.18, 0.10));
        draw_triangle(at + vec2(-13.0, -4.0), at + vec2(13.0, -4.0), at + vec2(0.0, 12.0), rgb(0.42, 0.34, 0.26));
        draw_line(at.x - 14.0, at.y - 4.0, at.x + 14.0, at.y - 4.0, 4.0, rgb(0.72, 0.56, 0.30));
        let look = theme(zones::at(p));
        flame(at + vec2(0.0, -4.0), 12.0, view.time, i as u32 * 71, look.flame, look.core);
        glow(at + vec2(0.0, -16.0), 100.0, 100.0, alpha(look.light, 0.34));
    }
}

/// Cloth banners on the north wall, in the colour of the area below them.
fn banners(view: &View, lights: &Lights) {
    let base = view.screen(vec2(0.0, 0.0)).y;
    for k in 0..15 {
        let x = 90.0 + 180.0 * k as f32 + if k % 2 == 0 { 0.0 } else { -18.0 };
        if x + 40.0 < view.min.x || x - 40.0 > view.max.x || k % 2 != 0 {
            continue;
        }
        let p = vec2(x, 10.0);
        let zone = zones::at(p);
        let cloth = lights.lit(scale(theme(zone).mote, 0.62), p);
        let sway = (view.time * 1.4 + x * 0.02).sin() * 3.0;
        let sx = view.screen(vec2(x, 0.0)).x;
        let (top, bottom) = (base - 142.0, base - 46.0);
        draw_triangle(vec2(sx - 22.0, top), vec2(sx + 22.0, top), vec2(sx + 22.0 + sway, bottom), cloth);
        draw_triangle(vec2(sx - 22.0, top), vec2(sx + 22.0 + sway, bottom), vec2(sx - 22.0 + sway, bottom), cloth);
        draw_triangle(vec2(sx - 22.0 + sway, bottom), vec2(sx + sway, bottom), vec2(sx - 22.0 + sway, bottom + 20.0), cloth);
        draw_triangle(vec2(sx + sway, bottom), vec2(sx + 22.0 + sway, bottom), vec2(sx + 22.0 + sway, bottom + 20.0), cloth);
        draw_line(sx - 27.0, top, sx + 27.0, top, 6.0, rgb(0.80, 0.62, 0.28));
        draw_line(sx - 15.0, top + 6.0, sx - 15.0 + sway, bottom - 2.0, 3.0, rgb(0.90, 0.72, 0.30));
        draw_line(sx + 15.0, top + 6.0, sx + 15.0 + sway, bottom - 2.0, 3.0, rgb(0.90, 0.72, 0.30));
        let mid = vec2(sx + sway * 0.5, top + 44.0);
        draw_poly(mid.x, mid.y, 4, 13.0, 0.0, rgb(0.95, 0.80, 0.35));
        draw_poly(mid.x, mid.y, 4, 7.0, 0.0, cloth);
    }
}

/// Rising embers, drifting dust and darkened screen edges.
pub fn atmosphere(view: &View) {
    let t = view.time;
    for (p, kind, h) in fixtures() {
        if !matches!(kind, Fixture::Grate) || !view.sees(p, 120.0) {
            continue;
        }
        let s = view.screen(p);
        let spark = theme(zones::at(p)).mote;
        for n in 0..9u32 {
            let phase = (t * (0.35 + unit(h, n) * 0.35) + unit(h, 100 + n)).fract();
            let x = s.x + (unit(h, 200 + n) - 0.5) * 46.0 + (t * 2.0 + n as f32).sin() * 9.0 * phase;
            let y = s.y - BRAZIER_TOP - phase * 110.0;
            draw_circle(x, y, 2.4 * (1.0 - phase) + 0.6, alpha(spark, (1.0 - phase) * 0.95));
        }
    }
    // Low banks of mist sliding over the floor, thicker where it is damp.
    let here = zones::at(view.cam);
    let thick = match here {
        Zone::Crypt | Zone::Grotto => 0.15,
        Zone::Forge => 0.07,
        _ => 0.10,
    };
    let tone = mix(theme(here).mote, WHITE, 0.45);
    for n in 0..9 {
        let h = hash(n, 909);
        let span = vec2(screen_width() + 700.0, screen_height() + 420.0);
        let drift = vec2(t * (9.0 + unit(h, 1) * 12.0), (t * 0.11 + unit(h, 2) * 6.0).sin() * 26.0);
        let at = vec2(unit(h, 3) * span.x - view.cam.x, unit(h, 4) * span.y - view.cam.y * 0.82) + drift;
        let p = vec2(at.x.rem_euclid(span.x) - 350.0, at.y.rem_euclid(span.y) - 210.0);
        glow(p, 300.0 + unit(h, 5) * 170.0, 100.0 + unit(h, 6) * 60.0, alpha(tone, thick));
    }
    // Pale shafts of light falling from cracks in the vault.
    let mut shafts = Batch::new(None);
    for n in 0..14 {
        let h = hash(n, 5150);
        let foot = vec2(unit(h, 1), unit(h, 2)) * WORLD;
        if !view.sees(foot, 420.0) {
            continue;
        }
        let s = view.screen(foot);
        let k = (0.13 + 0.03 * (t * 0.6 + n as f32).sin()) * (0.7 + unit(h, 3) * 0.6);
        let w = 34.0 + unit(h, 4) * 34.0;
        let top = s + vec2(-190.0, -520.0);
        let c = mix(theme(zones::at(foot)).light, rgb(0.95, 0.92, 0.85), 0.6);
        let (faint, none) = (alpha(c, k), alpha(c, 0.0));
        shafts.quad([top, top + vec2(w * 0.5, 0.0), s + vec2(w * 0.2, 0.0), s + vec2(-w, 0.0)], [none, faint, faint, none], NO_UV);
        shafts.quad([top + vec2(w * 0.5, 0.0), top + vec2(w, 0.0), s + vec2(w * 1.4, 0.0), s + vec2(w * 0.2, 0.0)], [faint, none, none, faint], NO_UV);
        ring(&mut shafts, s, Vec2::ZERO, vec2(w * 1.5, w * 0.7), alpha(c, k * 1.3), none);
    }
    shafts.flush();
    // Embers, spores or mist drifting through whichever area this is.
    let here = theme(zones::at(view.cam));
    let (sw, sh) = (screen_width(), screen_height());
    for n in 0..70 {
        let h = hash(n, 4242);
        let x = (unit(h, 1) * sw - view.cam.x * 0.9 + t * (4.0 + unit(h, 2) * 9.0)).rem_euclid(sw);
        let y = (unit(h, 3) * sh - view.cam.y * 0.74 - t * (2.0 + unit(h, 4) * 7.0)).rem_euclid(sh);
        let a = 0.10 + 0.14 * (t * 1.3 + n as f32).sin().abs();
        draw_circle(x, y, 1.0 + unit(h, 5) * 1.8, alpha(here.mote, a * 1.8));
    }
    let (ix, iy) = (sw * 0.24, sh * 0.27);
    let o = [vec2(0.0, 0.0), vec2(sw, 0.0), vec2(sw, sh), vec2(0.0, sh)];
    let i = [vec2(ix, iy), vec2(sw - ix, iy), vec2(sw - ix, sh - iy), vec2(ix, sh - iy)];
    let tint = scale(here.mortar, 0.35);
    let dark = alpha(tint, 0.72);
    let none = alpha(tint, 0.0);
    let mut b = Batch::new(None);
    for n in 0..4 {
        let m = (n + 1) % 4;
        b.quad([o[n], o[m], i[m], i[n]], [dark, dark, none, none], NO_UV);
    }
    b.flush();
}
