//! Particles, combat text, spell effects, blood, flying chunks and corpses.

use macroquad::prelude::*;

use crate::actors::{vary, Cast, Foe, Sitting, Stage};
use crate::art::{alpha, blast, bolt, decal, glow, hash, mix, patch, rgb, scale, shadow_text, smoke, splat, stamp, unit, Piece};
use crate::art::{BEAM, CHIP, CRACK, EMBER, GLOW, RAYS, RING, SCORCH, SHADE, SHAFT, SHARD, SOLID, SPARK, STAR, WISP};
use crate::blows;
use crate::dungeon::{Lights, View, SQUASH};
use crate::player::Class;
use crate::gait::Pose;
use crate::game::{foe_size, TAU};

pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub color: Color,
    pub size: f32,
}

pub struct FloatText {
    pub pos: Vec2,
    pub text: String,
    pub life: f32,
    pub color: Color,
}

pub fn burst(particles: &mut Vec<Particle>, pos: Vec2, color: Color, n: usize, speed: f32) {
    for _ in 0..n {
        let a = rand::gen_range(0.0, TAU);
        let s = rand::gen_range(speed * 0.3, speed);
        particles.push(Particle {
            pos,
            vel: vec2(a.cos(), a.sin()) * s,
            life: rand::gen_range(0.25, 0.7),
            max_life: 0.7,
            color,
            size: rand::gen_range(2.0, 5.0),
        });
    }
}

impl Particle {
    /// A glowing spark stretched along the way it is flying.
    pub fn draw(&self, view: &View) {
        let s = view.screen(self.pos) - vec2(0.0, 14.0);
        let a = (self.life / self.max_life).clamp(0.0, 1.0);
        let fly = vec2(self.vel.x, self.vel.y * SQUASH);
        let long = self.size * 2.4 + fly.length() * 0.045;
        stamp(SPARK, s, vec2(long, self.size * 2.6), fly.y.atan2(fly.x), alpha(self.color, a), 1.0, 1.0);
        stamp(EMBER, s, vec2(self.size, self.size) * 2.0, 0.0, alpha(self.color, a * 0.55), 1.0, 0.6);
    }
}

impl FloatText {
    /// Adds a number, stepping aside from any that appeared in the same place a moment ago.
    pub fn put(texts: &mut Vec<FloatText>, mut new: FloatText) {
        let fresh = |t: &&FloatText| t.life > new.life - 0.22 && (t.pos.x - new.pos.x).abs() < 40.0 && (t.pos.y - new.pos.y).abs() < 46.0;
        let near = texts.iter().rev().take(24).filter(fresh).count();
        // More than a few in one place become one sum.
        if near >= 2 {
            let same = |t: &&mut FloatText| t.color == new.color && (t.pos - new.pos).length() < 130.0 && t.text.parse::<i32>().is_ok();
            if let (Some(t), Ok(n)) = (texts.iter_mut().rev().take(24).find(same), new.text.parse::<i32>()) {
                t.text = (t.text.parse::<i32>().unwrap_or(0).saturating_add(n)).to_string();
                t.life = new.life;
                return;
            }
        }
        let (x, y) = [(0.0, 0.0), (34.0, -10.0), (-34.0, -10.0), (0.0, -26.0), (40.0, -34.0), (-40.0, -34.0), (0.0, -50.0)][near % 7];
        new.pos += vec2(x, y);
        texts.push(new);
    }

    /// Adds what a pickup was worth to the last such word, so that they never pile up.
    pub fn earn(texts: &mut Vec<FloatText>, pos: Vec2, word: &str, gold: u32, color: Color) {
        let start = format!("{word}+");
        let sum = |t: &FloatText| t.text.strip_prefix(&start)?.strip_suffix(" gold")?.parse::<u32>().ok();
        let last = texts.iter().position(|t| sum(t).is_some());
        let before = last.and_then(|i| sum(&texts.remove(i))).unwrap_or(0);
        texts.push(FloatText { pos, text: format!("{start}{} gold", before + gold), life: 1.2, color });
    }

    pub fn draw(&self, view: &View) {
        let s = view.screen(self.pos);
        // Numbers jump out large and settle. Words keep one modest size.
        let number = self.text.parse::<i32>().is_ok();
        let pop = if number { 1.0 + ((self.life - 0.50) * 5.0).clamp(0.0, 0.45) } else { 1.0 };
        let size = if !number { 19.0 } else if self.color == ORANGE { 27.0 } else { 19.0 } * pop;
        let w = crate::art::text_width(&self.text, size);
        shadow_text(&self.text, s.x - w / 2.0, s.y, size, alpha(self.color, (self.life * 2.5).min(1.0)));
    }
}

#[derive(Clone, Copy)]
pub enum Shape {
    /// A ring racing outwards along the floor.
    Nova { radius: f32 },
    /// A ground impact with cracks and a shockwave.
    Slam { radius: f32 },
    /// The arc of a melee swing; `step` is its place in the combo, 0 to 2.
    Swing { dir: Vec2, reach: f32, step: u8 },
    /// The star where a blow lands.
    Impact { heavy: bool },
    /// A wisp leaving a slain monster.
    Soul,
    /// A column of light around the hero.
    Pillar,
    /// Fire bursting outwards.
    Blast { radius: f32 },
    /// Lightning to another place.
    Bolt { to: Vec2 },
    /// A puff of smoke.
    Smoke { size: f32 },
    /// The blows of the combo that are not sweeps.
    Thrust { dir: Vec2, reach: f32 },
    Smash { dir: Vec2, reach: f32 },
    Spin { dir: Vec2, reach: f32 },
    /// A class's slam, landing.
    Crash { radius: f32, class: Class },
    /// A class's dash, to a place.
    Rush { to: Vec2, class: Class },
    Frost { radius: f32 },
    Gale { radius: f32 },
    /// Something flying off its feet.
    Toss,
    /// A bottle held up by someone so tall, and brought down on a place.
    Bottle { to: Vec2, hand: f32 },
    /// What is left of it: glass, froth and a puddle.
    Suds,
    /// El Figre's star on its way down to where it will burst.
    StarFall,
    /// His Fatal Blow: the star going off.
    StarBomb { radius: f32 },
}

/// A short-lived visual. It has no effect on play.
pub struct Effect {
    pub shape: Shape,
    pub pos: Vec2,
    pub color: Color,
    pub age: f32,
    pub life: f32,
}

impl Effect {
    pub fn new(shape: Shape, pos: Vec2, color: Color) -> Self {
        let life = match shape {
            Shape::Nova { .. } => 0.45,
            Shape::Slam { .. } => 0.65,
            Shape::Swing { step, .. } => if step == 2 { 0.30 } else { 0.20 },
            Shape::Impact { heavy } => if heavy { 0.22 } else { 0.13 },
            Shape::Soul => 0.9,
            Shape::Pillar => 0.8,
            Shape::Blast { .. } => 0.55,
            Shape::Bolt { .. } => 0.22,
            Shape::Smoke { .. } => 0.9,
            Shape::Thrust { .. } => 0.20,
            Shape::Smash { .. } => 0.46,
            Shape::Spin { .. } => 0.38,
            Shape::Crash { .. } => 0.85,
            Shape::Rush { .. } => 0.42,
            Shape::Frost { .. } => 0.75,
            Shape::Gale { .. } => 0.70,
            Shape::Toss => 0.35,
            // Its owner says how long it is held.
            Shape::Bottle { .. } => 0.70,
            Shape::Suds => 1.10,
            // Its owner says how long it takes to come down.
            Shape::StarFall => 0.40,
            Shape::StarBomb { .. } => 1.10,
        };
        Self { shape, pos, color, age: 0.0, life }
    }

    fn t(&self) -> f32 {
        (self.age / self.life).clamp(0.0, 1.0)
    }

    /// The light the effect throws right now, as (colour, radius).
    pub fn light(&self) -> Option<(Color, f32)> {
        let k = 0.95 * (1.0 - self.t());
        let c = Color::new(self.color.r * k, self.color.g * k, self.color.b * k, 1.0);
        match self.shape {
            Shape::Blast { radius } => Some((scale(c, 0.28), radius * 2.0 + 60.0)),
            Shape::Bolt { .. } => Some((c, 220.0)),
            Shape::Impact { heavy: true } => Some((scale(c, 0.25), 130.0)),
            Shape::Nova { radius } => Some((scale(c, 0.22), radius * 1.4)),
            Shape::Slam { radius } => Some((scale(c, 0.35), radius * 1.8)),
            Shape::Pillar => Some((c, 260.0)),
            Shape::StarFall => Some((self.color, 220.0)),
            Shape::StarBomb { radius } => Some((c, radius * 2.6)),
            Shape::Crash { radius, .. } => Some((scale(c, 0.45), radius * 2.0)),
            Shape::Smash { reach, .. } => Some((scale(c, 0.30), reach * 2.0)),
            Shape::Frost { radius } | Shape::Gale { radius } => Some((scale(c, 0.25), radius * 1.5)),
            Shape::Rush { .. } => Some((scale(c, 0.35), 200.0)),
            _ => None,
        }
    }

    /// The parts lying on the floor, under the figures.
    pub fn draw_floor(&self, view: &View) {
        let (t, k) = (self.t(), 1.0 - self.t());
        let s = view.screen(self.pos);
        let out = 1.0 - k * k * k;
        let c = self.color;
        let flat = |r: f32| vec2(r, r);
        match self.shape {
            Shape::Nova { radius } => {
                let r = radius * out;
                decal(GLOW, s, flat(r * 1.15), 0.0, alpha(c, 0.20 * k), 1.0, 0.0);
                decal(RAYS, s, flat(r * 1.25), t * 0.6, alpha(c, 0.28 * k), 1.0, 0.2);
                // The painted ring peaks at 86% of its picture.
                decal(RING, s, flat(r / 0.86), 0.0, alpha(c, 0.7 * k), 1.0, 0.5);
                decal(RING, s, flat(r * 0.72 / 0.86), 1.0, alpha(c, 0.5 * k), 1.0, 0.4);
            }
            Shape::Slam { radius } => {
                let turn = unit(hash(self.pos.x as i32, self.pos.y as i32), 3) * TAU;
                decal(SCORCH, s, flat(radius * 1.05), turn, alpha(WHITE, 0.85 * k.sqrt()), 0.0, 0.0);
                decal(CRACK, s, flat(radius * (0.8 + 0.4 * out)), turn, alpha(mix(c, rgb_fire(), 0.5), k), 1.0, 1.0);
                decal(RING, s, flat(radius * (0.3 + 0.95 * out) / 0.86), 0.0, alpha(c, k), 1.0, 0.8);
            }
            Shape::Blast { radius } => {
                decal(GLOW, s, flat(radius * 1.7), 0.0, alpha(c, 0.7 * k), 1.0, 0.2);
                decal(RING, s, flat(radius * (0.3 + 0.9 * out) / 0.86), 0.0, alpha(c, 0.8 * k), 1.0, 0.6);
            }
            Shape::Pillar => {
                decal(RING, s, flat(34.0 + 66.0 * out), 0.0, alpha(c, k), 1.0, 0.6);
                decal(GLOW, s, flat(90.0), 0.0, alpha(c, 0.7 * k), 1.0, 0.0);
            }
            Shape::Suds => blows::suds_floor(s, t, c),
            // The mark under it closes as it comes.
            Shape::StarFall => decal(RING, s, flat(150.0 - 100.0 * t), t * 2.0, alpha(c, 0.4 + 0.5 * t), 1.0, 0.5),
            Shape::StarBomb { radius } => {
                decal(SCORCH, s, flat(radius), 0.0, alpha(WHITE, 0.8 * k.sqrt()), 0.0, 0.0);
                decal(RAYS, s, flat(radius * (0.6 + 0.8 * out)), t * 1.2, alpha(c, 0.7 * k), 1.0, 0.6);
                decal(RING, s, flat(radius * (0.2 + 1.1 * out) / 0.86), 0.0, alpha(c, k), 1.0, 0.8);
                decal(RING, s, flat(radius * (0.1 + 0.8 * out) / 0.86), 1.0, alpha(WHITE, 0.6 * k), 1.0, 0.6);
            }
            Shape::Smash { dir, reach } => blows::smash_floor(view, self.pos, dir, reach, t, c),
            Shape::Crash { radius, class } => blows::crash_floor(view, self.pos, radius, class, t, c),
            Shape::Frost { radius } | Shape::Gale { radius } => {
                decal(GLOW, s, flat(radius * 1.15), 0.0, alpha(c, 0.35 * k), 1.0, 0.0);
                decal(RING, s, flat(radius * out / 0.86), 0.0, alpha(c, 0.8 * k), 1.0, 0.5);
            }
            Shape::Spin { reach, .. } => decal(RING, s, flat(reach * (0.5 + 0.6 * out) / 0.86), 0.0, alpha(c, 0.6 * k), 1.0, 0.4),
            Shape::Impact { heavy: true } => decal(RING, s, flat(20.0 + 60.0 * out), 0.0, alpha(c, 0.7 * k), 1.0, 0.4),
            _ => {}
        }
    }

    /// The parts in the air, over the figures.
    pub fn draw_air(&self, view: &View) {
        let (t, k) = (self.t(), 1.0 - self.t());
        let s = view.screen(self.pos);
        let c = self.color;
        let seed = hash(self.pos.x as i32, self.pos.y as i32);
        match self.shape {
            Shape::Thrust { dir, reach } => blows::thrust(view, self.pos, dir, reach, t, c),
            Shape::Bottle { to, hand } => blows::bottle(s, view.screen(to), hand, t),
            Shape::Suds => blows::suds(s, t, seed),
            Shape::StarFall => {
                // Faster as it nears the ground, with a tail back to where it came from.
                let high = vec2(190.0, -520.0) * (1.0 - t * t);
                let p = s + high - vec2(0.0, 24.0);
                for i in 1..10 {
                    let q = i as f32 / 10.0;
                    glow(p + vec2(190.0, -520.0) * q * 0.22, 34.0 * (1.0 - q), 34.0 * (1.0 - q), alpha(c, 0.7 * (1.0 - q)));
                }
                glow(p, 62.0, 62.0, alpha(c, 0.85));
                stamp(STAR, p, vec2(58.0, 58.0), t * 9.0, alpha(c, 1.0), 1.0, 1.0);
                stamp(STAR, p, vec2(34.0, 34.0), -t * 7.0, WHITE, 1.0, 1.0);
            }
            Shape::StarBomb { radius } => {
                let out = 1.0 - k * k * k;
                let mid = s - vec2(0.0, 46.0);
                // The flash at its heart.
                let flash = (1.0 - t / 0.35).max(0.0);
                glow(mid, radius * 1.3 * flash + 10.0, radius * flash + 8.0, alpha(WHITE, 0.85 * flash));
                stamp(STAR, mid, vec2(radius, radius) * (0.35 + 0.75 * out), t * 1.5, alpha(c, k), 1.0, 1.0);
                stamp(STAR, mid, vec2(radius, radius) * (0.25 + 0.55 * out), -t * 2.0, alpha(WHITE, k * k), 1.0, 1.0);
                stamp(blast(t), s - vec2(0.0, radius * 0.3), vec2(radius, radius) * 0.85, unit(seed, 2) * TAU, alpha(c, 0.6 * k.sqrt()), 0.6, 0.6);
                // Little stars thrown every way, arcing up and coming down.
                for i in 0..22u32 {
                    let a = unit(seed, 60 + i) * TAU;
                    let far = radius * (0.45 + 0.75 * unit(seed, 90 + i));
                    let lift = (40.0 + 150.0 * unit(seed, 120 + i)) * 4.0 * t * (1.0 - t);
                    let p = s + vec2(a.cos(), a.sin() * SQUASH) * far * out - vec2(0.0, 20.0 + lift);
                    let size = (9.0 + 13.0 * unit(seed, 150 + i)) * k.sqrt();
                    glow(p, size * 1.4, size * 1.4, alpha(c, 0.5 * k));
                    stamp(STAR, p, vec2(size, size), a + t * 8.0, alpha(if i % 3 == 0 { WHITE } else { c }, k), 1.0, 1.0);
                }
            }
            Shape::Smash { dir, reach } => blows::smash(view, self.pos, dir, reach, t, c),
            Shape::Spin { dir, reach } => blows::spin(view, self.pos, dir, reach, t, c),
            Shape::Crash { radius, class } => blows::crash(view, self.pos, radius, class, t, c),
            Shape::Rush { to, class } => blows::rush(view, self.pos, to, class, t, c),
            Shape::Frost { radius } => blows::frost(view, self.pos, radius, t, c),
            Shape::Gale { radius } => blows::gale(view, self.pos, radius, t, c),
            Shape::Toss => blows::toss(view, self.pos, t, c),
            Shape::Swing { dir, reach, step } => {
                let mid = s + vec2(0.0, -22.0);
                let face = (dir.y * SQUASH).atan2(dir.x);
                // Forehand, backhand, then a wide finishing sweep.
                let (half, trail) = if step == 2 { (2.6, 3.6) } else { (1.5, 2.2) };
                let turn = if step == 1 { -1.0 } else { 1.0 };
                let lead = face + turn * (-half + 2.0 * half * t.sqrt());
                const STEPS: usize = 18;
                let at = |a: f32, r: f32| mid + vec2(a.cos(), a.sin() * SQUASH) * r;
                let fade = (k * 1.7).min(1.0);
                let long = BEAM.2 / STEPS as f32;
                for i in 0..STEPS {
                    let f = |n: usize| n as f32 / STEPS as f32;
                    let (a0, a1) = (lead - turn * trail * (1.0 - f(i)), lead - turn * trail * (1.0 - f(i + 1)));
                    let (e0, e1) = (f(i).powf(1.4) * fade, f(i + 1).powf(1.4) * fade);
                    // A broad sheen, then the bright edge itself.
                    patch(SOLID, [at(a0, reach * 0.95), at(a1, reach * 0.95), at(a1, reach * 0.42), at(a0, reach * 0.42)],
                        [alpha(c, e0 * 0.16), alpha(c, e1 * 0.16), alpha(c, 0.0), alpha(c, 0.0)], 1.0, 0.0);
                    let wide = reach * if step == 2 { 0.40 } else { 0.30 };
                    let piece = Piece(BEAM.0 + i as f32 * long, BEAM.1, long, BEAM.3);
                    patch(piece, [at(a0, reach + wide * 0.4), at(a1, reach + wide * 0.4), at(a1, reach - wide), at(a0, reach - wide)],
                        [alpha(c, 0.7 * e0), alpha(c, 0.7 * e1), alpha(c, 0.7 * e1), alpha(c, 0.7 * e0)], 1.0, 0.7);
                }
                let tip = at(lead, reach * 0.92);
                stamp(STAR, tip, vec2(40.0, 40.0) * fade, lead, alpha(c, fade), 1.0, 0.8);
            }
            Shape::Impact { heavy } => {
                let p = s + vec2(0.0, -30.0);
                let size = if heavy { 40.0 } else { 26.0 };
                let spin = unit(seed, 1) * TAU;
                glow(p, size * (0.6 + t), size * (0.6 + t), alpha(c, 0.3 * k));
                stamp(RAYS, p, vec2(size, size) * (0.8 + 0.9 * t), spin, alpha(mix(c, rgb(1.0, 0.85, 0.4), 0.5), 0.55 * k), 1.0, 0.6);
                stamp(STAR, p, vec2(size, size) * (1.1 + 0.5 * t), spin * 0.5, alpha(c, 0.75 * k), 1.0, 0.8);
            }
            Shape::Slam { radius } => {
                if t < 0.5 {
                    let f = 1.0 - t / 0.5;
                    let w = radius * 0.55 * f + 10.0;
                    let top = s + vec2(radius * 0.45, -430.0);
                    let clear = alpha(c, 0.0);
                    patch(SOLID, [top + vec2(-w * 0.2, 0.0), top + vec2(w * 0.2, 0.0), s + vec2(w * 0.6, 0.0), s + vec2(-w * 0.6, 0.0)],
                        [clear, clear, alpha(c, f * 0.45), alpha(c, f * 0.45)], 1.0, 0.0);
                    glow(s, radius * 0.45 * f + 12.0, radius * 0.3 * f + 9.0, alpha(c, 0.28 * f));
                }
                stamp(blast(t), s - vec2(0.0, radius * 0.20), vec2(radius, radius) * 0.75, unit(seed, 2) * TAU, alpha(mix(c, rgb_fire(), 0.35), 0.5 * k.sqrt()), 0.55, 0.5);
                for i in 0..5u32 {
                    let a = unit(seed, 10 + i) * TAU;
                    let p = s + vec2(a.cos(), a.sin() * SQUASH) * radius * (0.45 + 0.6 * t) - vec2(0.0, 30.0 * t);
                    stamp(smoke(i), p, vec2(1.0, 1.0) * radius * (0.32 + 0.35 * t), a, Color::new(0.42, 0.36, 0.36, 0.45 * k), 0.0, 0.0);
                }
            }
            Shape::Blast { radius } => {
                let turn = unit(seed, 2) * TAU;
                stamp(blast(t), s - vec2(0.0, radius * 0.25), vec2(radius, radius) * 0.95, turn, alpha(c, 0.55 * k.sqrt()), 0.6, 0.5);
                glow(s - vec2(0.0, radius * 0.3), radius * 0.8 * k + 8.0, radius * 0.6 * k + 8.0, alpha(c, 0.3 * k));
            }
            Shape::Bolt { to } => {
                let (a, z) = (s - vec2(0.0, 40.0), view.screen(to) - vec2(0.0, 34.0));
                arc_of_lightning(a, z, c, k, seed.wrapping_add((self.age * 30.0) as u32));
            }
            Shape::Smoke { size } => {
                let p = s - vec2(0.0, 16.0 + 40.0 * t);
                stamp(smoke(seed), p, vec2(size, size) * (0.5 + 0.8 * t), t + unit(seed, 1) * TAU, alpha(c, c.a * k), 0.0, 0.0);
            }
            Shape::Soul => {
                let p = s + vec2((t * 9.0).sin() * 9.0, -20.0 - t * 72.0);
                stamp(WISP, p, vec2(22.0, 34.0), (t * 9.0).cos() * 0.3, alpha(c, k), 1.0, 0.8);
                glow(p, 24.0 * k + 6.0, 30.0 * k + 8.0, alpha(c, 0.55 * k));
            }
            Shape::Pillar => {
                let w = 40.0 + 26.0 * k;
                patch(SHAFT, [s + vec2(w, 26.0), s + vec2(-w, 26.0), s + vec2(-w * 1.5, -250.0), s + vec2(w * 1.5, -250.0)], [alpha(c, k); 4], 1.0, 0.6);
                for i in 0..14u32 {
                    let h = hash(i as i32, 5);
                    let y = 16.0 - ((t * (1.0 + unit(h, 1)) + unit(h, 2)).fract()) * 190.0;
                    let x = (unit(h, 3) - 0.5) * w * 1.8;
                    stamp(EMBER, vec2(s.x + x, s.y + y), vec2(6.0, 6.0) * k, 0.0, alpha(c, k), 1.0, 1.0);
                }
            }
            Shape::Nova { radius } => {
                let r = radius * (1.0 - k * k * k);
                for i in 0..16u32 {
                    let a = i as f32 / 16.0 * TAU + unit(seed, i) * 0.3;
                    let p = s + vec2(a.cos(), a.sin() * SQUASH) * r - vec2(0.0, 14.0 + 26.0 * (t * 3.0).sin().max(0.0) * unit(seed, 30 + i));
                    stamp(SPARK, p, vec2(16.0, 7.0), a, alpha(c, k), 1.0, 1.0);
                }
            }
        }
    }
}

/// A bright line with a soft edge that thins out towards where it began.
pub fn streak(from: Vec2, to: Vec2, wide: f32, c: Color, k: f32) {
    let side = (to - from).normalize_or_zero().perp() * wide;
    patch(BEAM, [from + side * 0.2, to + side, to - side, from - side * 0.2], [alpha(c, 0.0), alpha(c, k), alpha(c, k), alpha(c, 0.0)], 1.0, 1.0);
}

/// One jump of lightning; a different `seed` gives a different path.
pub fn arc_of_lightning(a: Vec2, z: Vec2, c: Color, k: f32, seed: u32) {
    let long = a.distance(z);
    if long < 4.0 {
        return;
    }
    let side = (z - a) / long;
    let side = side.perp() * (long * 0.11).clamp(16.0, 44.0);
    let side = if seed.is_multiple_of(2) { side } else { -side };
    patch(bolt(seed / 2), [a - side, z - side, z + side, a + side], [alpha(c, k); 4], 1.0, 1.0);
    glow(z, 44.0 * k + 6.0, 40.0 * k + 6.0, alpha(c, 0.7 * k));
}

fn rgb_fire() -> Color {
    Color::new(1.0, 0.62, 0.10, 1.0)
}

/// A chunk thrown off a kill or a smashed prop. It bounces, then lies there.
pub struct Gib {
    pos: Vec2,
    vel: Vec2,
    height: f32,
    rise: f32,
    size: f32,
    color: Color,
    bone: bool,
    angle: f32,
    age: f32,
}

impl Gib {
    const LIFE: f32 = 6.0;
    const MAX: usize = 170;

    /// Throws `n` chunks from `pos`, mostly the way the blow pushed. The scatter
    /// comes from `seed`, not the game's random numbers.
    pub fn spray(out: &mut Vec<Gib>, pos: Vec2, push: Vec2, color: Color, bone: bool, n: u32, seed: u32) {
        for i in 0..n {
            let h = hash(seed as i32, i as i32);
            let a = unit(h, 1) * TAU;
            let fling = vec2(a.cos(), a.sin()) * (60.0 + unit(h, 2) * 150.0) + push * (90.0 + unit(h, 3) * 190.0);
            out.push(Gib {
                pos,
                vel: fling,
                height: 18.0,
                rise: 130.0 + unit(h, 4) * 260.0,
                size: 2.5 + unit(h, 5) * 4.5,
                color: scale(color, 0.75 + unit(h, 6) * 0.45),
                bone,
                angle: unit(h, 7) * 360.0,
                age: 0.0,
            });
        }
        if out.len() > Self::MAX {
            out.drain(..out.len() - Self::MAX);
        }
    }

    /// Returns false once the chunk should be removed.
    pub fn update(&mut self, dt: f32) -> bool {
        self.age += dt;
        if self.height > 0.0 || self.rise > 0.0 {
            self.pos += self.vel * dt;
            self.rise -= 900.0 * dt;
            self.height += self.rise * dt;
            self.angle += self.vel.x * dt * 3.0;
            if self.height <= 0.0 {
                self.height = 0.0;
                if self.rise < -130.0 {
                    self.rise *= -0.38;
                    self.vel *= 0.55;
                } else {
                    self.rise = 0.0;
                    self.vel = Vec2::ZERO;
                }
            }
        }
        self.age < Self::LIFE
    }

    pub fn draw(&self, view: &View, lights: &Lights) {
        if !view.sees(self.pos, 40.0) {
            return;
        }
        let fade = (Self::LIFE - self.age).clamp(0.0, 1.0);
        let ground = view.screen(self.pos) + vec2(0.0, 10.0);
        stamp(SHADE, ground, vec2(self.size, self.size * 0.5) * 1.7, 0.0, Color::new(1.0, 1.0, 1.0, 0.45 * fade), 0.0, 0.0);
        let at = ground - vec2(0.0, self.height);
        let c = alpha(lights.lit(scale(self.color, if self.bone { 1.1 } else { 0.72 }), self.pos), fade);
        let (piece, half) = if self.bone { (CHIP, 2.5) } else { (SHARD, 1.5) };
        stamp(piece, at, vec2(self.size, self.size) * half, self.angle.to_radians(), c, 0.0, 0.0);
    }
}

/// A slain monster lying where it was thrown.
pub struct Corpse {
    pos: Vec2,
    kind: Foe,
    radius: f32,
    push: Vec2,
    seed: u32,
    age: f32,
}

impl Corpse {
    const LIFE: f32 = 10.0;
    pub const MAX: usize = 36;

    pub fn new(pos: Vec2, kind: Foe, radius: f32, push: Vec2, seed: u32) -> Self {
        Self { pos, kind, radius, push, seed, age: 0.0 }
    }

    /// Falling, or lying there.
    pub fn pose(&self) -> Pose {
        let look = if self.push == Vec2::ZERO {
            let a = unit(self.seed, 1) * TAU;
            vec2(a.cos(), a.sin())
        } else {
            -self.push
        };
        Pose { fallen: (self.age / 0.38).clamp(0.01, 1.0), ..Pose::still(look, 0.0) }
    }

    /// Who this was, for posing them, if they can be seen.
    pub fn sitting(&self, view: &View) -> Option<Sitting> {
        view.sees(self.pos, 220.0).then(|| (self.kind, self.pose(), foe_size(self.radius)))
    }

    /// Returns false once the corpse should be removed.
    pub fn update(&mut self, dt: f32) -> bool {
        self.age += dt;
        self.age < Self::LIFE
    }

    pub fn draw(&self, stage: &mut Stage, cast: &Cast, view: &View, lights: &Lights) {
        if !view.sees(self.pos, 220.0) {
            return;
        }
        // Thrown back while falling.
        let t = (self.age / 0.38).min(1.0);
        let at = self.pos + self.push * (46.0 * (1.0 - (1.0 - t) * (1.0 - t)));
        let hop = if self.push == Vec2::ZERO { 0.0 } else { (t * std::f32::consts::PI).sin() * self.radius * 1.5 };
        let feet = view.screen(at) + vec2(0.0, self.radius * 0.65 - hop);
        let fade = ((Self::LIFE - self.age) / 3.0).clamp(0.0, 1.0);
        let size = foe_size(self.radius);
        // The dead are a little darker than the living.
        let tint = scale(vary(self.seed as f32), 0.72);
        stage.hand = lights.lit(WHITE, at);
        stage.monster(cast, self.kind, feet, size, alpha(tint, fade), 0.0, self.pose());
    }
}

/// A stain left on the floor: blood where a monster fell, or a scorch mark.
pub struct Decal {
    pub pos: Vec2,
    pub size: f32,
    pub color: Color,
    pub age: f32,
}

impl Decal {
    pub const LIFE: f32 = 18.0;
    pub const MAX: usize = 120;

    pub fn draw(&self, view: &View, lights: &Lights) {
        if !view.sees(self.pos, self.size * 2.0) {
            return;
        }
        let fade = ((Self::LIFE - self.age) / 4.0).clamp(0.0, 1.0);
        let s = view.screen(self.pos) + vec2(0.0, 6.0);
        let c = alpha(lights.lit(self.color, self.pos), self.color.a * fade);
        let h = hash(self.pos.x as i32, self.pos.y as i32);
        // It spreads as it lands.
        let grow = 0.55 + 0.45 * (self.age * 7.0).min(1.0);
        let r = self.size * 2.1 * grow;
        decal(splat(h), s, vec2(r, r), unit(h, 1) * TAU, c, 0.0, 0.0);
    }
}
