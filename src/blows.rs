//! What sets one attack apart from another: the three blows of each hero's combo, the shapes
//! their skills cut through the air, and the leaps and falls that go with them.

use macroquad::prelude::*;

use crate::art::{alpha, decal, depth, glow, hash, mix, patch, smoke, stamp, unit, Piece};
use crate::art::{BEAM, BUBBLE, CHIP, CRACK, EMBER, GLOW, LEAF, MIST, RAYS, RING, RUNE, SCORCH, SHAFT, SHARD, SLASH, SOLID, SPARK, STAR, WISP};
use crate::dungeon::{View, SQUASH};
use crate::enemy::Enemy;
use crate::fx::{arc_of_lightning, streak};
use crate::game::{Game, TAU};
use crate::player::{Class, Player};

/// One blow of a combo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blow {
    /// A sweep one way, then the other.
    Cut,
    BackCut,
    /// Straight ahead: narrow, long and hard to stay standing against.
    Thrust,
    /// Brought down from overhead onto a spot.
    Smash,
    /// All the way round.
    Spin,
    /// Shots: one, two side by side, a fan of three, or a single great one that goes through.
    Shot,
    Twin,
    Fan,
    Great,
}

/// The three blows of a class's combo.
pub fn combo(class: Class) -> [Blow; 3] {
    match class {
        Class::Barbarian => [Blow::Cut, Blow::BackCut, Blow::Smash],
        Class::Monk => [Blow::Thrust, Blow::BackCut, Blow::Spin],
        Class::Crusader => [Blow::Cut, Blow::Thrust, Blow::Smash],
        Class::Wizard => [Blow::Shot, Blow::Twin, Blow::Great],
        Class::Necromancer => [Blow::Shot, Blow::Twin, Blow::Fan],
        Class::DemonHunter => [Blow::Shot, Blow::Twin, Blow::Fan],
        Class::Druid => [Blow::Cut, Blow::BackCut, Blow::Smash],
        Class::Sorceress => [Blow::Shot, Blow::Twin, Blow::Great],
        Class::Paladin => [Blow::Cut, Blow::Thrust, Blow::Smash],
        Class::Hexer => [Blow::Shot, Blow::Twin, Blow::Great],
        Class::Huntress => [Blow::Shot, Blow::Twin, Blow::Fan],
        Class::Assassin => [Blow::Cut, Blow::BackCut, Blow::Spin],
        Class::Mask => [Blow::Shot, Blow::Twin, Blow::Great],
        Class::Duce => [Blow::Cut, Blow::BackCut, Blow::Smash],
        Class::Dea => [Blow::Shot, Blow::Twin, Blow::Great],
        Class::Figre => [Blow::Cut, Blow::Thrust, Blow::Smash],
    }
}

impl Blow {
    /// Whether a blow from `from`, aimed along `aim`, reaches something `r` across at `at`.
    pub fn lands(self, from: Vec2, aim: Vec2, reach: f32, at: Vec2, r: f32) -> bool {
        let to = at - from;
        let (d, ahead) = (to.length(), to.normalize_or_zero().dot(aim));
        let near = d < r + 14.0;
        match self {
            Blow::Smash => near || at.distance(from + aim * reach * 0.62) < reach * 0.78 + r,
            Blow::Spin => d < reach + r,
            Blow::Thrust => near || (d < reach * 1.25 + r && ahead > 0.55),
            _ => near || (d < reach + r && ahead > 0.15),
        }
    }
}

const GRAVITY: f32 = 900.0;

impl Enemy {
    /// Knocks a lesser monster off its feet and into the air. It can do nothing until it lands.
    pub fn launch(&mut self, speed: f32) {
        if !self.boss && !self.elite && self.shield.0 <= 0.0 && self.thief.is_none() {
            self.rise = speed;
            self.air = self.air.max(0.5);
            self.stagger = self.stagger.max(2.0 * speed / GRAVITY + 0.1);
        }
    }
    /// Falls. Returns true at the moment it hits the floor.
    pub fn fall(&mut self, dt: f32) -> bool {
        if self.air <= 0.0 {
            return false;
        }
        self.rise -= GRAVITY * dt;
        self.air += self.rise * dt;
        if self.air <= 0.0 {
            self.air = 0.0;
            self.rise = 0.0;
            return true;
        }
        false
    }
}

/// How long the hero takes to cross a dash, as seen.
pub const RUSH: f32 = 0.13;

impl Player {
    /// Jumps `high`, landing after `secs`. Only for show: the hero can be hit as before.
    pub fn leap(&mut self, secs: f32, high: f32) {
        self.leap = (secs, secs, high);
    }
    /// How far off the floor the hero is drawn.
    pub fn lift(&self) -> f32 {
        let (left, all, high) = self.leap;
        if left <= 0.0 {
            return 0.0;
        }
        let q = 1.0 - left / all;
        4.0 * high * q * (1.0 - q)
    }
    /// Where the hero is seen: during a dash, still on the way.
    pub fn seen_at(&self) -> Vec2 {
        let q = (self.rush.1 / RUSH).clamp(0.0, 1.0);
        self.pos.lerp(self.rush.0, q * q)
    }
}

/// A heavy blow on its way down.
pub struct Strike {
    pub left: f32,
    pub spot: Vec2,
    pub radius: f32,
    pub damage: f32,
    pub crit: f32,
}

/// Seconds from casting a class's slam to its landing.
pub fn delay(class: Class) -> f32 {
    match class.kin() {
        Class::Wizard => 0.42,
        Class::Crusader => 0.34,
        _ => 0.30,
    }
}

impl Game {
    /// Marks where strikes are about to land, and draws what is falling.
    pub fn draw_strikes(&self, view: &View, floor: bool) {
        let class = self.player.class;
        let c = tone(class, self.player.color());
        for s in &self.works.strikes {
            let q = 1.0 - (s.left / delay(class)).clamp(0.0, 1.0);
            let at = view.screen(s.spot);
            if floor {
                decal(GLOW, at, vec2(s.radius, s.radius) * 1.1, 0.0, alpha(c, 0.35 * q), 1.0, 0.0);
                decal(RUNE, at, vec2(s.radius, s.radius) * (1.35 - 0.35 * q), self.time * 1.5, alpha(c, 0.25 + 0.6 * q), 1.0, 0.4);
                continue;
            }
            match class.kin() {
                Class::Wizard => meteor(at, q, c, self.time),
                Class::Crusader => blade(at, 460.0 * (1.0 - q * q), 1.0, c),
                _ => {}
            }
        }
    }
}

/// The colour of a class's heavy blow.
pub fn tone(class: Class, own: Color) -> Color {
    if class.champion() {
        return own;
    }
    match class.kin() {
        Class::Barbarian => Color::new(1.0, 0.50, 0.12, 1.0),
        Class::Wizard => Color::new(1.0, 0.46, 0.14, 1.0),
        Class::Monk => Color::new(1.0, 0.62, 0.78, 1.0),
        Class::Crusader => Color::new(1.0, 0.86, 0.42, 1.0),
        _ => own,
    }
}

fn meteor(at: Vec2, q: f32, c: Color, time: f32) {
    let p = at + vec2(300.0, -520.0) * (1.0 - q * q);
    let back = vec2(300.0, -520.0).normalize();
    streak(p + back * 260.0, p, 46.0, c, 0.9);
    streak(p + back * 150.0, p, 26.0, Color::new(1.0, 0.9, 0.5, 1.0), 0.9);
    glow(p, 90.0, 90.0, alpha(c, 0.8));
    stamp(CHIP, p, vec2(34.0, 34.0), time * 9.0, Color::new(0.42, 0.26, 0.22, 1.0), 0.0, 0.0);
    stamp(EMBER, p, vec2(26.0, 26.0), 0.0, alpha(c, 0.7), 1.0, 1.0);
}

/// A great sword of light, point down, `up` pixels above the floor.
fn blade(at: Vec2, up: f32, k: f32, c: Color) {
    let tip = at - vec2(0.0, up);
    let white = mix(c, WHITE, 0.6);
    let steel = mix(c, Color::new(0.94, 0.96, 1.0, 1.0), 0.65);
    // Two sides of a ridge, one in the light and one not.
    let half = |a: Vec2, b: Vec2, wa: f32, wb: f32, light: Color, dark: Color| {
        for (side, c) in [(-1.0, light), (1.0, dark)] {
            let c = alpha(c, k);
            patch(SOLID, [a + vec2(side * wa, 0.0), a, b, b + vec2(side * wb, 0.0)], [c; 4], 0.0, 0.0);
        }
    };
    let (shade, gold, deep) = (mix(steel, BLACK, 0.42), mix(c, WHITE, 0.15), mix(c, BLACK, 0.45));
    glow(tip - vec2(0.0, 90.0), 60.0, 140.0, alpha(c, 0.45 * k));
    half(tip - vec2(0.0, 34.0), tip, 14.0, 0.5, steel, shade);
    half(tip - vec2(0.0, 168.0), tip - vec2(0.0, 34.0), 17.0, 14.0, steel, shade);
    half(tip - vec2(0.0, 184.0), tip - vec2(0.0, 168.0), 52.0, 46.0, gold, deep);
    half(tip - vec2(0.0, 226.0), tip - vec2(0.0, 184.0), 6.0, 7.0, deep, mix(deep, BLACK, 0.4));
    stamp(STAR, tip - vec2(0.0, 232.0), vec2(24.0, 24.0) * k, 0.0, alpha(white, k), 1.0, 1.0);
}

/// A band of light along a path: `edge` gives its two sides for 0 to 1, and it brightens from
/// where it began to `lead`.
fn ribbon(edge: impl Fn(f32) -> (Vec2, Vec2), from: f32, lead: f32, c: Color, k: f32) {
    const STEPS: usize = 16;
    let long = BEAM.2 / STEPS as f32;
    for i in 0..STEPS {
        let f = |n: usize| n as f32 / STEPS as f32;
        let ((a0, b0), (a1, b1)) = (edge(from + (lead - from) * f(i)), edge(from + (lead - from) * f(i + 1)));
        let (e0, e1) = (f(i).powf(1.3) * k, f(i + 1).powf(1.3) * k);
        patch(SOLID, [a0, a1, b1, b0], [alpha(c, e0 * 0.55), alpha(c, e1 * 0.55), alpha(c, 0.0), alpha(c, 0.0)], 1.0, 0.3);
        let piece = Piece(BEAM.0 + i as f32 * long, BEAM.1, long, BEAM.3);
        let (m0, m1) = (a0.lerp(b0, 0.36), a1.lerp(b1, 0.36));
        let (o0, o1) = (a0 + (a0 - m0) * 0.5, a1 + (a1 - m1) * 0.5);
        patch(piece, [o0, o1, m1, m0], [alpha(c, e0), alpha(c, e1), alpha(c, e1), alpha(c, e0)], 1.0, 0.8);
    }
}

fn round(a: f32) -> Vec2 {
    vec2(a.cos(), a.sin() * SQUASH)
}

/// Straight ahead: a lance of light and the rings it bursts through.
pub fn thrust(view: &View, pos: Vec2, dir: Vec2, reach: f32, t: f32, c: Color) {
    let (k, out) = (1.0 - t, 1.0 - (1.0 - t).powi(3));
    let up = vec2(0.0, -34.0);
    let (a, z) = (view.screen(pos + dir * 18.0) + up, view.screen(pos + dir * reach * (0.55 + 0.75 * out)) + up);
    streak(a, z, 34.0 * k + 5.0, c, k);
    streak(a, z, 11.0 * k + 2.0, WHITE, k);
    let way = (z - a).normalize_or_zero();
    for (at, r) in [(0.55, 34.0), (0.85, 24.0)] {
        // A ring seen from the side.
        let p = a.lerp(z, at);
        let (u, v) = (way * r * 0.34 * (0.5 + t), way.perp() * r * (0.6 + 0.9 * t));
        patch(RING, [p - u - v, p + u - v, p + u + v, p - u + v], [alpha(c, 0.9 * k); 4], 1.0, 0.7);
    }
    stamp(STAR, z, vec2(46.0, 46.0) * k, t * 2.0, alpha(c, k), 1.0, 1.0);
}

/// When, of its showing, an overhead blow meets the floor.
const LANDS: f32 = 0.30;

pub fn smash_floor(view: &View, pos: Vec2, dir: Vec2, reach: f32, t: f32, c: Color) {
    if t < LANDS {
        return;
    }
    let q = (t - LANDS) / (1.0 - LANDS);
    let (k, out) = (1.0 - q, 1.0 - (1.0 - q).powi(3));
    let at = view.screen(pos + dir * reach * 0.68);
    let turn = unit(hash(pos.x as i32, pos.y as i32), 3) * TAU;
    let r = reach * 0.80;
    decal(SCORCH, at, vec2(r, r) * 0.8, turn, alpha(WHITE, 0.55 * k), 0.0, 0.0);
    decal(CRACK, at, vec2(r, r) * (0.75 + 0.25 * out), turn, alpha(c, k), 1.0, 0.9);
    decal(RING, at, vec2(r, r) * (0.25 + 0.9 * out) / 0.86, 0.0, alpha(c, 0.9 * k), 1.0, 0.7);
}

/// Up over the shoulder and down.
pub fn smash(view: &View, pos: Vec2, dir: Vec2, reach: f32, t: f32, c: Color) {
    let lead = (t / LANDS).min(1.0);
    let fade = ((0.75 - t) * 3.2).clamp(0.0, 1.0);
    let path = |q: f32| {
        // Round a point at the shoulder, from behind the hero to the floor in front.
        let a = (-0.35 + q * 1.12) * std::f32::consts::PI;
        let point = |r: f32| view.screen(pos + dir * (reach * 0.10 - a.cos() * r * 0.72)) - vec2(0.0, 46.0 + a.sin() * r * 0.95);
        (point(reach * 1.05), point(reach * 0.50))
    };
    if fade > 0.0 {
        ribbon(path, (lead - 0.75).max(0.0), lead, c, fade);
        let tip = path(lead).0;
        stamp(STAR, tip, vec2(44.0, 44.0) * fade, t * 4.0, alpha(c, fade), 1.0, 1.0);
    }
    if t >= LANDS {
        let q = (t - LANDS) / (1.0 - LANDS);
        rubble(view.screen(pos + dir * reach * 0.68), reach * 0.55, q, 7);
    }
}

/// Stones thrown up by a heavy landing.
fn rubble(at: Vec2, wide: f32, q: f32, n: u32) {
    let seed = hash(at.x as i32 / 40, at.y as i32 / 40);
    for i in 0..n {
        let h = hash(seed as i32, i as i32);
        let a = unit(h, 1) * TAU;
        let p = at + round(a) * wide * (0.25 + 0.9 * q) * (0.5 + 0.5 * unit(h, 2)) - vec2(0.0, 4.0 * q * (1.0 - q) * (50.0 + 80.0 * unit(h, 3)));
        let s = 5.0 + 8.0 * unit(h, 4);
        stamp(CHIP, p, vec2(s, s) * (1.0 - q * 0.4), a + q * 9.0, Color::new(0.55, 0.47, 0.43, 1.0 - q * q), 0.0, 0.0);
    }
    for i in 0..4u32 {
        let a = unit(hash(seed as i32, 40 + i as i32), 1) * TAU;
        let p = at + round(a) * wide * (0.4 + 0.7 * q) - vec2(0.0, 18.0 * q);
        stamp(smoke(i), p, vec2(1.0, 1.0) * wide * (0.34 + 0.4 * q), a, Color::new(0.46, 0.40, 0.38, 0.42 * (1.0 - q)), 0.0, 0.0);
    }
}

/// Rising rings of blows, all the way round.
pub fn spin(view: &View, pos: Vec2, dir: Vec2, reach: f32, t: f32, c: Color) {
    let s = view.screen(pos);
    let face = (dir.y * SQUASH).atan2(dir.x);
    let fade = ((1.0 - t) * 1.8).min(1.0);
    for n in 0..3 {
        let start = face + n as f32 * TAU / 3.0;
        let r = reach * (1.0 - 0.16 * n as f32);
        let path = |q: f32| {
            let a = start + q * TAU * 1.15;
            let up = vec2(0.0, -8.0 - 74.0 * q);
            (s + up + round(a) * r, s + up + round(a) * r * 0.70)
        };
        ribbon(path, (t - 0.42).max(0.0), t, c, fade * (1.0 - 0.2 * n as f32));
    }
}

/// The mark each class's heavy blow leaves.
pub fn crash_floor(view: &View, pos: Vec2, radius: f32, class: Class, t: f32, c: Color) {
    let (k, out) = (1.0 - t, 1.0 - (1.0 - t).powi(3));
    let s = view.screen(pos);
    let turn = unit(hash(pos.x as i32, pos.y as i32), 3) * TAU;
    let flat = |r: f32| vec2(r, r);
    if class.kin() != Class::Monk {
        decal(SCORCH, s, flat(radius * 1.05), turn, alpha(WHITE, 0.85 * k.sqrt()), 0.0, 0.0);
        decal(CRACK, s, flat(radius * (0.8 + 0.4 * out)), turn, alpha(c, k), 1.0, 1.0);
    }
    decal(RING, s, flat(radius * (0.3 + 0.95 * out) / 0.86), 0.0, alpha(c, k), 1.0, 0.8);
    match class.kin() {
        Class::Monk => {
            // Two rounds of petals opening along the floor.
            for (n, r, spin) in [(8, 1.0, 0.0), (8, 0.62, 0.39)] {
                for i in 0..n {
                    let a = TAU * i as f32 / n as f32 + spin + t * 0.4;
                    let (long, wide) = (radius * r * (0.35 + 0.65 * out), radius * r * 0.24);
                    let d = vec2(a.cos(), a.sin());
                    let at = |x: f32, y: f32| view.screen(pos + d * x + d.perp() * y);
                    patch(SLASH, [at(long * 0.55, -wide * 1.6), at(long * 1.05, -wide * 0.2), at(long * 1.05, wide * 0.2), at(long * 0.55, wide * 1.6)], [alpha(c, k); 4], 1.0, 0.5);
                    patch(SOLID, [at(radius * 0.06, 0.0), at(long * 0.55, -wide), at(long, 0.0), at(long * 0.55, wide)],
                        [alpha(WHITE, 0.2 * k), alpha(c, 0.42 * k), alpha(c, 0.75 * k), alpha(c, 0.42 * k)], 0.8, 0.3);
                }
            }
        }
        Class::Crusader => {
            for i in 0..2 {
                // A cross of light.
                let d = if i == 0 { vec2(0.0, 1.0) } else { vec2(1.0, 0.0) };
                let long = radius * 1.05 * out;
                let at = |x: f32, y: f32| view.screen(pos + d * x + d.perp() * y);
                patch(SOLID, [at(-long, -12.0), at(long, -12.0), at(long, 12.0), at(-long, 12.0)], [alpha(c, 0.8 * k); 4], 1.0, 0.8);
            }
            decal(RUNE, s, flat(radius), t, alpha(c, 0.8 * k), 1.0, 0.5);
        }
        _ => decal(GLOW, s, flat(radius * 1.2), 0.0, alpha(c, 0.5 * k), 1.0, 0.0),
    }
}

pub fn crash(view: &View, pos: Vec2, radius: f32, class: Class, t: f32, c: Color) {
    let k = 1.0 - t;
    let s = view.screen(pos);
    let seed = hash(pos.x as i32, pos.y as i32);
    match class.kin() {
        Class::Monk => {
            for i in 0..22u32 {
                let h = hash(seed as i32, i as i32);
                let a = unit(h, 1) * TAU + t * 1.6;
                let p = s + round(a) * radius * (0.2 + 0.8 * unit(h, 2)) * (0.4 + 0.6 * t) - vec2(0.0, (30.0 + 150.0 * unit(h, 3)) * t);
                stamp(LEAF, p, vec2(9.0, 9.0) * (0.6 + unit(h, 4)), a * 2.0, alpha(mix(c, WHITE, 0.3 * unit(h, 5)), k), 0.35, 0.2);
            }
            patch(SHAFT, [s + vec2(60.0, 20.0), s + vec2(-60.0, 20.0), s + vec2(-90.0, -240.0), s + vec2(90.0, -240.0)], [alpha(c, 0.8 * k); 4], 1.0, 0.4);
        }
        Class::Crusader => {
            blade(s, 0.0, ((0.8 - t) * 2.6).clamp(0.0, 1.0), c);
            rubble(s, radius * 0.6, t, 6);
        }
        Class::Wizard => {
            stamp(crate::art::blast(t), s - vec2(0.0, radius * 0.35), vec2(radius, radius) * 1.0, unit(seed, 2) * TAU, alpha(c, 0.75 * k.sqrt()), 0.6, 0.6);
            rubble(s, radius * 0.75, t, 10);
            for i in 0..14u32 {
                let h = hash(seed as i32, 60 + i as i32);
                let a = unit(h, 1) * TAU;
                let p = s + round(a) * radius * 1.2 * t * (0.4 + 0.6 * unit(h, 2)) - vec2(0.0, 4.0 * t * k * (70.0 + 130.0 * unit(h, 3)));
                stamp(EMBER, p, vec2(9.0, 9.0) * k, 0.0, alpha(c, k), 1.0, 1.0);
            }
        }
        _ => {
            rubble(s, radius * 0.8, t, 16);
            // Slabs of the floor heave up round the rim.
            for i in 0..9 {
                let a = TAU * i as f32 / 9.0 + unit(seed, i) * 0.4;
                let up = (t * 5.0).min(1.0) * k * (46.0 + 40.0 * unit(seed, 20 + i));
                let p = view.screen(pos + vec2(a.cos(), a.sin()) * radius * 0.78);
                let w = 17.0 + 12.0 * unit(seed, 40 + i);
                // A tilted slab with one side in the light.
                let away = a.cos() * 13.0;
                let (l, m, r) = (p + vec2(-w, 4.0), p + vec2(w * 0.25, 7.0), p + vec2(w, 2.0));
                let (tl, tr) = (p + vec2(-w * 0.55 + away, -up), p + vec2(w * 0.55 + away, -up * 0.74));
                let (lit, dark) = (Color::new(0.36, 0.30, 0.29, 1.0), Color::new(0.13, 0.10, 0.11, 1.0));
                let hot = mix(dark, c, 0.45 * k);
                patch(SOLID, [tl, tl.lerp(tr, 0.6), m, l], [lit, lit, hot, hot], 0.0, 0.0);
                patch(SOLID, [tl.lerp(tr, 0.6), tr, r, m], [dark, dark, hot, hot], 0.0, 0.0);
            }
        }
    }
}

/// A dash, in each hero's own manner.
pub fn rush(view: &View, from: Vec2, to: Vec2, class: Class, t: f32, c: Color) {
    let k = 1.0 - t;
    let lift = vec2(0.0, -34.0);
    let (a, z) = (view.screen(from) + lift, view.screen(to) + lift);
    let way = (z - a).normalize_or_zero();
    let side = way.perp();
    let seed = hash(from.x as i32, from.y as i32);
    match class.kin() {
        Class::Wizard => {
            // Gone from one place, there in another.
            for (p, r) in [(a, 1.0 + t), (z, 1.5 - 0.5 * t)] {
                stamp(RUNE, p, vec2(38.0, 62.0) * r, 0.0, alpha(c, k), 1.0, 0.6);
                glow(p, 50.0 * k + 10.0, 80.0 * k + 10.0, alpha(c, 0.7 * k));
            }
            arc_of_lightning(a, z, c, k * k, seed.wrapping_add((t * 9.0) as u32));
        }
        Class::Necromancer => {
            for i in 0..9u32 {
                let q = i as f32 / 8.0;
                let p = a.lerp(z, q) + side * (unit(seed, i) - 0.5) * 34.0 - vec2(0.0, 26.0 * t);
                stamp(smoke(i), p, vec2(42.0, 42.0) * (0.6 + 0.8 * t), t * 2.0 + i as f32, Color::new(0.10, 0.30, 0.18, 0.70 * k), 0.15, 0.0);
                stamp(WISP, p, vec2(14.0, 26.0) * k, unit(seed, 30 + i) - 0.5, alpha(c, 0.8 * k), 1.0, 0.6);
            }
        }
        Class::DemonHunter => {
            // Three crescents one after another, dark at the heart.
            streak(a, z, 22.0 * k + 3.0, c, 0.8 * k);
            for i in 0..3 {
                let p = a.lerp(z, 0.3 + 0.35 * i as f32);
                stamp(SLASH, p, vec2(56.0, 38.0) * (0.7 + 0.5 * t), way.y.atan2(way.x) + std::f32::consts::FRAC_PI_2, alpha(c, k), 1.0, 0.6);
            }
            for i in 0..7u32 {
                let p = a.lerp(z, unit(seed, i)) + side * (unit(seed, 9 + i) - 0.5) * 60.0 + vec2(0.0, 40.0 * t);
                stamp(LEAF, p, vec2(8.0, 8.0), t * 5.0 + i as f32, Color::new(0.24, 0.12, 0.34, k), 0.0, 0.0);
            }
        }
        Class::Monk => {
            for i in -1..=1 {
                let off = side * 22.0 * i as f32;
                streak(a + off, z + off * 0.3, if i == 0 { 26.0 } else { 12.0 } * k + 3.0, if i == 0 { c } else { WHITE }, 0.9 * k);
            }
            for i in 0..2 {
                // Wings spread at the end of the flight.
                let s = if i == 0 { 1.0 } else { -1.0 };
                let tip = z - way * 60.0 + side * s * (60.0 + 40.0 * t) - vec2(0.0, 20.0);
                patch(SLASH, [z + way * 10.0, z - way * 30.0 + side * s * 20.0, tip, z + side * s * 50.0], [alpha(mix(c, WHITE, 0.6), k); 4], 1.0, 0.6);
            }
        }
        Class::Crusader => {
            let tip = z + way * (60.0 + 40.0 * t);
            patch(SOLID, [a + side * 6.0, z + side * 26.0 * k, z - side * 26.0 * k, a - side * 6.0], [alpha(c, 0.0), alpha(c, 0.55 * k), alpha(c, 0.55 * k), alpha(c, 0.0)], 1.0, 0.3);
            patch(SOLID, [z + side * 30.0 * k, tip, tip, z - side * 30.0 * k], [alpha(c, 0.9 * k), alpha(WHITE, k), alpha(WHITE, k), alpha(c, 0.9 * k)], 1.0, 0.8);
            streak(a, tip, 9.0, WHITE, k);
        }
        Class::Barbarian => {
            streak(a, z, 40.0 * k + 6.0, c, 0.75 * k);
            // Two horns of force at the front, and the dust of the run.
            for s in [-1.0, 1.0] {
                let root = z + side * s * 16.0;
                let bend = z + way * 30.0 + side * s * 46.0;
                let tip = z + way * 78.0 + side * s * 26.0;
                patch(SOLID, [root - way * 6.0, bend - way * 8.0, tip, root + way * 14.0], [alpha(c, 0.2 * k), alpha(c, 0.9 * k), alpha(WHITE, k), alpha(c, 0.7 * k)], 1.0, 0.7);
            }
            for i in 0..8u32 {
                let p = a.lerp(z, i as f32 / 7.0) + vec2((unit(seed, i) - 0.5) * 30.0, 38.0 - 22.0 * t);
                stamp(smoke(i), p, vec2(34.0, 26.0) * (0.6 + 0.9 * t), i as f32, Color::new(0.56, 0.47, 0.40, 0.55 * k), 0.0, 0.0);
            }
        }
        // `kin` gives only the six above.
        _ => {}
    }
}

/// Spikes of ice bursting out of the floor in a ring.
pub fn frost(view: &View, pos: Vec2, radius: f32, t: f32, c: Color) {
    let k = ((1.0 - t) * 2.2).min(1.0);
    let ice = mix(c, WHITE, 0.55);
    let mut spikes: Vec<(f32, f32, u32)> = Vec::with_capacity(34);
    for (ring, n) in [(0.52, 12u32), (0.94, 20)] {
        for i in 0..n {
            spikes.push((TAU * (i as f32 + unit(n, i) * 0.6) / n as f32, ring, n * 40 + i));
        }
    }
    // Those further away first.
    spikes.sort_by(|a, b| (a.0.sin() * a.1).total_cmp(&(b.0.sin() * b.1)));
    for (a, ring, id) in spikes {
        let since = ((t - ring * 0.16) * 9.0).clamp(0.0, 1.0);
        if since <= 0.0 {
            continue;
        }
        let p = view.screen(pos + vec2(a.cos(), a.sin()) * radius * ring);
        let up = (46.0 + 40.0 * unit(id, 2)) * since;
        let lean = a.cos() * 20.0 * since;
        let w = 8.0 + 6.0 * unit(id, 3);
        let tip = p + vec2(lean, -up);
        patch(SOLID, [p + vec2(-w, 2.0), tip, tip, p + vec2(0.0, 5.0)], [alpha(c, 0.75 * k), alpha(WHITE, k), alpha(WHITE, k), alpha(ice, 0.9 * k)], 0.0, 0.0);
        patch(SOLID, [p + vec2(0.0, 5.0), tip, tip, p + vec2(w, 2.0)], [alpha(mix(c, BLACK, 0.25), 0.9 * k), alpha(ice, k), alpha(ice, k), alpha(mix(c, BLACK, 0.5), 0.85 * k)], 0.0, 0.0);
    }
    stamp(MIST, view.screen(pos), vec2(radius, radius * 0.55), 0.0, alpha(ice, 0.35 * (1.0 - t)), 0.7, 0.0);
}

/// A whirlwind round the hero.
pub fn gale(view: &View, pos: Vec2, radius: f32, t: f32, c: Color) {
    let s = view.screen(pos);
    let fade = ((1.0 - t) * 2.0).min(1.0);
    let out = 1.0 - (1.0 - t).powi(3);
    for n in 0..5 {
        let up = 14.0 + 34.0 * n as f32;
        let r = radius * (0.45 + 0.14 * n as f32) * (0.4 + 0.6 * out);
        let start = n as f32 * 1.7 + t * 9.0;
        let path = |q: f32| {
            let a = start + q * 3.9;
            let p = s - vec2(0.0, up + 16.0 * q);
            (p + round(a) * r, p + round(a) * r * 0.80 + vec2(0.0, 9.0))
        };
        ribbon(path, 0.0, 1.0, mix(c, WHITE, 0.35), fade * (0.85 - 0.1 * n as f32));
    }
    for i in 0..12u32 {
        let a = unit(i, 7) * TAU + t * 11.0;
        let p = s + round(a) * radius * (0.3 + 0.7 * unit(i, 8)) - vec2(0.0, 150.0 * t * unit(i, 9));
        stamp(SPARK, p, vec2(17.0, 5.0), a + 1.57, alpha(c, fade), 1.0, 0.7);
    }
}

/// Great ribs closing over a circle of the floor. `k` is how far they have grown.
pub fn ribs(view: &View, pos: Vec2, radius: f32, k: f32, time: f32, c: Color) {
    let s = view.screen(pos);
    const N: usize = 12;
    let mut order: Vec<f32> = (0..N).map(|i| TAU * (i as f32 + 0.5) / N as f32).collect();
    order.sort_by(|a, b| a.sin().total_cmp(&b.sin()));
    // They clench as they bite.
    let bite = 0.16 * (time * 25.0).sin().max(0.0);
    for a in order {
        let foot = view.screen(pos + vec2(a.cos(), a.sin()) * radius * 0.96);
        let point = |q: f32| {
            let lean = (q * 1.35).sin().powi(2) * (0.62 + bite);
            foot.lerp(s, lean) - vec2(0.0, 104.0 * k * (q * 1.75).sin())
        };
        const STEPS: usize = 7;
        for i in 0..STEPS {
            let (q0, q1) = (i as f32 / STEPS as f32, (i + 1) as f32 / STEPS as f32);
            let (p0, p1) = (point(q0), point(q1));
            let side = (p1 - p0).normalize_or_zero().perp();
            let (w0, w1) = (7.5 * (1.0 - q0 * 0.9), 7.5 * (1.0 - q1 * 0.9));
            let light = Color::new(0.90, 0.90, 0.76, 1.0);
            let dark = mix(Color::new(0.30, 0.34, 0.26, 1.0), c, 0.25);
            let (l, d) = if side.x < 0.0 { (light, dark) } else { (dark, light) };
            patch(SOLID, [p0 + side * w0, p1 + side * w1, p1 - side * w1, p0 - side * w0], [l, l, d, d], 0.0, 0.0);
        }
        glow(foot, 26.0, 14.0, alpha(c, 0.5 * k));
    }
    for i in 0..10u32 {
        let q = (time * 0.9 + unit(i, 3)).fract();
        let a = unit(i, 4) * TAU;
        stamp(WISP, s + round(a) * radius * 0.7 * unit(i, 5) - vec2(0.0, 90.0 * q), vec2(9.0, 18.0) * (1.0 - q), 0.0, alpha(c, 0.7 * k * (1.0 - q)), 1.0, 0.4);
    }
}

/// Bits of a wreath of light round a blow that throws monsters into the air.
pub fn toss(view: &View, pos: Vec2, t: f32, c: Color) {
    let k = 1.0 - t;
    let s = view.screen(pos);
    stamp(RAYS, s - vec2(0.0, 20.0 + 60.0 * t), vec2(30.0, 60.0) * (0.5 + t), 0.0, alpha(c, 0.5 * k), 1.0, 0.4);
    for i in 0..5u32 {
        let x = (i as f32 - 2.0) * 11.0;
        streak(s + vec2(x, 6.0), s + vec2(x * 1.2, -40.0 - 70.0 * t - 14.0 * unit(i, 3)), 4.0 * k + 1.0, c, k);
    }
    stamp(SHARD, s - vec2(0.0, 90.0 * t), vec2(8.0, 8.0) * k, t * 8.0, alpha(WHITE, k), 0.6, 0.3);
}

/// So far above someone's feet: figures stand straight up, and do not lean as walls do.
fn above(foot: Vec2, h: f32) -> Vec2 {
    foot - vec2(0.0, h * depth().size(foot.y))
}

/// A brown glass bottle, held by the neck like a club: lifted from the hip, shown to whoever it
/// is meant for, and brought down. `t` runs from the reach for it to the blow.
pub fn bottle(from: Vec2, to: Vec2, hand: f32, t: f32) {
    let side = if to.x < from.x { -1.0 } else { 1.0 };
    let rise = crate::rig::ease((t / 0.30).min(1.0));
    let fall = ((t - 0.68) / 0.32).clamp(0.0, 1.0).powf(1.7);
    let held = above(from + vec2(side * 20.0, 0.0), hand * (0.42 + 0.33 * rise));
    let struck = above(to + vec2(-side * 30.0, 0.0), 92.0);
    let grip = held.lerp(struck, fall) - vec2(0.0, 34.0 * (fall * std::f32::consts::PI).sin());
    let turn = side * (-0.42 * rise + (t * 26.0).sin() * 0.05 * (1.0 - fall) + 2.15 * fall);
    let size = 0.80 * depth().size(from.y).max(0.85);
    let (sin, cos) = turn.sin_cos();
    let at = |x: f32, y: f32| grip + vec2(x * cos - y * sin, x * sin + y * cos) * size;
    let shape = |low: f32, high: f32, a: f32, z: f32, left: Color, right: Color| {
        patch(SOLID, [at(-z, -high), at(z, -high), at(a, -low), at(-a, -low)], [left, right, right, left], 0.0, 0.0);
    };
    let (lit, dark) = (Color::new(0.62, 0.33, 0.09, 1.0), Color::new(0.23, 0.09, 0.02, 1.0));
    // A dark edge first, so that it reads on any floor.
    let ink = Color::new(0.05, 0.02, 0.01, 0.9);
    shape(-7.0, 17.0, 5.4, 5.4, ink, ink);
    shape(17.0, 27.0, 5.4, 11.2, ink, ink);
    shape(27.0, 60.0, 11.2, 11.2, ink, ink);
    shape(-5.5, -1.0, 4.4, 4.4, Color::new(0.95, 0.80, 0.34, 1.0), Color::new(0.62, 0.42, 0.10, 1.0));
    shape(-1.0, 17.0, 3.8, 3.8, lit, dark);
    shape(17.0, 27.0, 3.8, 9.6, lit, dark);
    shape(27.0, 58.5, 9.6, 9.6, lit, dark);
    // A plain paper label, and the light down one side of the glass.
    shape(33.0, 50.0, 9.6, 9.6, Color::new(0.93, 0.87, 0.70, 1.0), Color::new(0.62, 0.52, 0.34, 1.0));
    shape(38.0, 45.0, 6.0, 6.0, Color::new(0.80, 0.42, 0.08, 1.0), Color::new(0.52, 0.24, 0.05, 1.0));
    patch(SOLID, [at(-6.6, -57.0), at(-4.4, -57.0), at(-4.4, -28.0), at(-6.6, -28.0)], [Color::new(1.0, 0.92, 0.70, 0.55); 4], 0.4, 0.0);
    if fall > 0.0 {
        let tip = at(0.0, -52.0);
        streak(tip - vec2(side * 70.0, 56.0) * fall, tip, 10.0, Color::new(1.0, 0.72, 0.30, 1.0), 0.45 * fall);
    }
}

/// The puddle a broken bottle leaves, for as long as it takes to sink into the floor.
pub fn suds_floor(s: Vec2, t: f32, c: Color) {
    let k = (1.0 - t).sqrt();
    let wide = 30.0 + 34.0 * (t * 5.0).min(1.0);
    decal(crate::art::splat(3), s, vec2(wide, wide), 0.7, alpha(mix(c, Color::new(0.40, 0.20, 0.03, 1.0), 0.45), 0.75 * k), 0.0, 0.0);
    decal(RING, s, vec2(1.0, 1.0) * (20.0 + 50.0 * (t * 3.0).min(1.0)), 0.0, alpha(c, 0.7 * (1.0 - t * 3.0).max(0.0)), 1.0, 0.3);
}

/// Glass flying and froth running, from the height of a head.
pub fn suds(s: Vec2, t: f32, seed: u32) {
    let head = above(s, 84.0);
    let age = t * 1.1;
    let k = 1.0 - t;
    if t < 0.16 {
        let f = 1.0 - t / 0.16;
        stamp(STAR, head, vec2(58.0, 58.0) * (0.6 + 0.6 * (1.0 - f)), 0.4, Color::new(1.0, 0.86, 0.52, f), 1.0, 0.8);
        glow(head, 60.0, 52.0, Color::new(1.0, 0.66, 0.20, 0.5 * f));
    }
    for i in 0..22u32 {
        let (a, fast) = (unit(seed, i) * TAU, 90.0 + 190.0 * unit(seed, 40 + i));
        // Thrown out and up, then pulled down until it lies on the floor.
        let floor = 84.0 + 26.0 * (unit(seed, 80 + i) - 0.5);
        let drop = (420.0 * age * age - (60.0 + 130.0 * unit(seed, 60 + i)) * age).min(floor);
        let out = fast * age.min(0.55);
        let p = head + vec2(a.cos() * out, a.sin() * out * 0.45 + drop);
        if i % 3 == 0 {
            // Beer in drops.
            stamp(BUBBLE, p, vec2(6.0, 7.5) * (0.6 + 0.6 * unit(seed, 90 + i)), 0.0, Color::new(1.0, 0.78, 0.30, 0.9 * k), 0.15, 0.2);
        } else {
            let spin = a + age * 11.0 * if drop < floor { 1.0 } else { 0.0 };
            let half = vec2(5.0, 9.5) * (0.6 + 0.8 * unit(seed, 90 + i));
            stamp(SHARD, p, half * 1.2, spin, Color::new(0.10, 0.04, 0.01, 0.8 * k.sqrt()), 0.0, 0.0);
            stamp(SHARD, p, half, spin, Color::new(0.60, 0.31, 0.09, k.sqrt()), 0.10, 0.35);
        }
    }
    // White froth over the crown, running down the shoulders.
    for i in 0..14u32 {
        let x = (unit(seed, 120 + i) - 0.5) * 40.0;
        let p = head + vec2(x * (1.0 + 0.3 * t), x.abs() * 0.35 - 6.0 + 66.0 * t * t.sqrt() * (0.4 + unit(seed, 160 + i)));
        let r = (9.0 + 8.0 * unit(seed, 180 + i)) * (0.55 + 0.6 * (t * 8.0).min(1.0)) * (0.6 + 0.4 * k);
        stamp(smoke(i), p, vec2(r, r), unit(seed, 200 + i) * TAU, Color::new(1.0, 0.96, 0.86, 0.95 * k), 0.0, 0.0);
        if i % 3 == 0 {
            stamp(BUBBLE, p, vec2(r, r) * 0.45, 0.0, Color::new(1.0, 0.98, 0.90, 0.8 * k), 0.1, 0.3);
        }
    }
}

/// Stars going round over the head of someone who has been hit with a bottle.
pub fn stars(feet: Vec2, time: f32, k: f32) {
    let head = above(feet, 98.0);
    for i in 0..4 {
        let a = time * 5.2 + i as f32 / 4.0 * TAU;
        let near = 0.75 + 0.25 * a.sin();
        stamp(STAR, head + vec2(a.cos() * 27.0, a.sin() * 9.0), vec2(24.0, 24.0) * near, a * 0.3, Color::new(1.0, 0.84, 0.36, k * near), 1.0, 0.7);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_combo_has_three_different_blows() {
        for class in Class::ALL {
            let [a, b, c] = combo(class);
            assert!(a != b && b != c && a != c, "{class:?}");
        }
    }

    #[test]
    fn whatever_stands_in_front_is_hit_by_every_melee_blow() {
        let aim = vec2(1.0, 0.0);
        for b in [Blow::Cut, Blow::BackCut, Blow::Thrust, Blow::Smash, Blow::Spin] {
            assert!(b.lands(Vec2::ZERO, aim, 100.0, vec2(80.0, 10.0), 16.0), "{b:?} misses");
            assert!(!b.lands(Vec2::ZERO, aim, 100.0, vec2(320.0, 0.0), 16.0), "{b:?} reaches too far");
        }
        assert!(Blow::Spin.lands(Vec2::ZERO, aim, 100.0, vec2(-80.0, 0.0), 16.0));
        assert!(!Blow::Thrust.lands(Vec2::ZERO, aim, 100.0, vec2(-80.0, 0.0), 16.0));
    }
}
