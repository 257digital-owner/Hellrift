//! Particles, combat text, spell effects, blood, flying chunks and corpses.

use macroquad::prelude::*;

use crate::actors::Foe;
use crate::art::{alpha, glow, hash, mix, rgb, ring, scale, shadow_text, unit, Batch};
use crate::dungeon::{Lights, View};
use crate::game::TAU;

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
        let s = view.screen(self.pos);
        let a = (self.life / self.max_life).clamp(0.0, 1.0);
        let tail = vec2(self.vel.x, self.vel.y * 0.82) * 0.035;
        draw_circle(s.x, s.y, self.size * 2.1, alpha(self.color, a * 0.22));
        draw_line(s.x - tail.x, s.y - tail.y, s.x, s.y, self.size * 1.1, alpha(self.color, a * 0.75));
        draw_circle(s.x, s.y, self.size * 0.75, alpha(mix(self.color, WHITE, 0.45), a));
    }
}

impl FloatText {
    pub fn draw(&self, view: &View) {
        let s = view.screen(self.pos);
        let size = if self.color == ORANGE { 30.0 } else { 21.0 };
        shadow_text(&self.text, s.x, s.y, size, alpha(self.color, (self.life * 2.5).min(1.0)));
    }
}

#[derive(Clone, Copy)]
pub enum Shape {
    /// A ring racing outwards along the floor.
    Nova { radius: f32 },
    /// A streak from the effect's position to `to`.
    Dash { to: Vec2 },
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
            Shape::Dash { .. } => 0.35,
            Shape::Slam { .. } => 0.65,
            Shape::Swing { step, .. } => if step == 2 { 0.30 } else { 0.20 },
            Shape::Impact { heavy } => if heavy { 0.22 } else { 0.13 },
            Shape::Soul => 0.9,
            Shape::Pillar => 0.8,
        };
        Self { shape, pos, color, age: 0.0, life }
    }

    fn t(&self) -> f32 {
        (self.age / self.life).clamp(0.0, 1.0)
    }

    /// The light the effect throws right now, as (colour, radius).
    pub fn light(&self) -> Option<(Color, f32)> {
        let k = 1.0 - self.t();
        let c = Color::new(self.color.r * k, self.color.g * k, self.color.b * k, 1.0);
        match self.shape {
            Shape::Nova { radius } => Some((c, radius * 1.6)),
            Shape::Slam { radius } => Some((c, radius * 2.0)),
            Shape::Pillar => Some((c, 260.0)),
            _ => None,
        }
    }

    /// The parts lying on the floor, under the figures.
    pub fn draw_floor(&self, view: &View) {
        let (t, k) = (self.t(), 1.0 - self.t());
        let s = view.screen(self.pos);
        let squash = vec2(1.0, 0.82);
        let out = 1.0 - k * k * k;
        let c = self.color;
        match self.shape {
            Shape::Nova { radius } => {
                let r = radius * out;
                let mut b = Batch::new(None);
                ring(&mut b, s, squash * (r * 0.45), squash * r, alpha(c, 0.0), alpha(c, 0.50 * k));
                ring(&mut b, s, squash * r, squash * (r + 7.0), alpha(mix(c, WHITE, 0.6), k), alpha(c, 0.0));
                b.flush();
                for i in 0..18 {
                    let a = i as f32 / 18.0 * TAU + t;
                    let d = vec2(a.cos(), a.sin() * 0.82);
                    let (p, q) = (s + d * (r * 0.72), s + d * (r * 1.04));
                    draw_line(p.x, p.y, q.x, q.y, 2.5, alpha(mix(c, WHITE, 0.5), 0.8 * k));
                }
            }
            Shape::Slam { radius } => {
                draw_ellipse(s.x, s.y, radius * 0.7, radius * 0.7 * 0.82, 0.0, Color::new(0.05, 0.02, 0.02, 0.50 * k));
                let hot = mix(rgb_fire(), WHITE, k * 0.6);
                for i in 0..9 {
                    let h = hash(i, self.pos.x as i32);
                    let mut a = i as f32 / 9.0 * TAU + unit(h, 1) * 0.5;
                    let mut p = s;
                    for n in 0..4 {
                        a += (unit(h, 2 + n) - 0.5) * 0.9;
                        let q = p + vec2(a.cos(), a.sin() * 0.82) * (radius * (0.20 + unit(h, 8 + n) * 0.12));
                        draw_line(p.x, p.y, q.x, q.y, 7.0 - n as f32 * 1.5, alpha(c, 0.45 * k));
                        draw_line(p.x, p.y, q.x, q.y, 3.0 - n as f32 * 0.6, alpha(hot, k));
                        p = q;
                    }
                }
                let r = radius * (0.3 + 0.9 * out);
                let mut b = Batch::new(None);
                ring(&mut b, s, squash * (r - 24.0), squash * r, alpha(c, 0.0), alpha(mix(c, WHITE, 0.4), k));
                ring(&mut b, s, squash * r, squash * (r + 8.0), alpha(mix(c, WHITE, 0.4), k), alpha(c, 0.0));
                b.flush();
            }
            _ => {}
        }
    }

    /// The parts in the air, over the figures.
    pub fn draw_air(&self, view: &View) {
        let (t, k) = (self.t(), 1.0 - self.t());
        let s = view.screen(self.pos);
        let c = self.color;
        let white = mix(c, WHITE, 0.65);
        match self.shape {
            Shape::Dash { to } => {
                let lift = vec2(0.0, -18.0);
                let (a, z) = (s + lift, view.screen(to) + lift);
                let side = (z - a).normalize_or_zero().perp();
                let mut b = Batch::new(None);
                for (w, col) in [(30.0, alpha(c, 0.55 * k)), (9.0, alpha(white, 0.9 * k))] {
                    b.quad(
                        [a, z + side * w * k, z - side * w * k, a],
                        [alpha(col, 0.0), col, col, alpha(col, 0.0)],
                        (0.0, 0.0, 0.1, 0.1),
                    );
                }
                b.flush();
                glow(z, 54.0 * k + 8.0, 54.0 * k + 8.0, alpha(c, 0.7 * k));
            }
            Shape::Swing { dir, reach, step } => {
                let mid = s + vec2(0.0, -16.0);
                let face = (dir.y * 0.82).atan2(dir.x);
                // Forehand, backhand, then a wide finishing sweep.
                let (half, trail) = match step {
                    2 => (2.6, 3.8),
                    _ => (1.5, 2.2),
                };
                let turn = if step == 1 { -1.0 } else { 1.0 };
                let lead = face + turn * (-half + 2.0 * half * t.sqrt());
                let mut b = Batch::new(None);
                const STEPS: usize = 18;
                let at = |a: f32, r: f32| mid + vec2(a.cos(), a.sin() * 0.82) * r;
                let fade = (k * 1.6).min(1.0);
                for i in 0..STEPS {
                    let f = |n: usize| n as f32 / STEPS as f32;
                    let (a0, a1) = (lead - turn * trail * (1.0 - f(i)), lead - turn * trail * (1.0 - f(i + 1)));
                    let (e0, e1) = (f(i) * fade, f(i + 1) * fade);
                    let (inner, body) = (reach * 0.40, reach * 0.84);
                    b.quad(
                        [at(a0, inner), at(a1, inner), at(a1, body), at(a0, body)],
                        [alpha(c, 0.0), alpha(c, 0.0), alpha(white, e1), alpha(white, e0)],
                        (0.0, 0.0, 0.1, 0.1),
                    );
                    b.quad(
                        [at(a0, body), at(a1, body), at(a1, reach), at(a0, reach)],
                        [alpha(white, e0), alpha(white, e1), alpha(WHITE, e1), alpha(WHITE, e0)],
                        (0.0, 0.0, 0.1, 0.1),
                    );
                }
                b.flush();
                // The bright cutting edge.
                let thick = if step == 2 { 9.0 } else { 6.0 };
                for i in 0..STEPS {
                    let f = |n: usize| n as f32 / STEPS as f32;
                    let (a0, a1) = (lead - turn * trail * (1.0 - f(i)), lead - turn * trail * (1.0 - f(i + 1)));
                    let (p, q) = (at(a0, reach), at(a1, reach));
                    draw_line(p.x, p.y, q.x, q.y, thick * f(i + 1) * fade + 1.0, alpha(WHITE, f(i + 1) * fade));
                }
                let tip = at(lead, reach);
                glow(tip, 26.0 * fade + 6.0, 26.0 * fade + 6.0, alpha(white, 0.8 * fade));
            }
            Shape::Impact { heavy } => {
                let p = s + vec2(0.0, -26.0);
                let size = if heavy { 46.0 } else { 27.0 };
                let spin = unit(hash(self.pos.x as i32, self.pos.y as i32), 1) * TAU;
                glow(p, size * (0.5 + t), size * (0.5 + t), alpha(white, 0.75 * k));
                for i in 0..6 {
                    let a = spin + i as f32 / 6.0 * TAU;
                    let d = vec2(a.cos(), a.sin());
                    let long = size * if i % 2 == 0 { 1.25 } else { 0.7 } * (0.5 + t);
                    let w = d.perp() * (size * 0.13 * k);
                    let base = p + d * (size * 0.25 * t);
                    draw_triangle(base + w, base - w, p + d * long, alpha(mix(WHITE, rgb(1.0, 0.85, 0.3), t), k));
                }
                draw_circle(p.x, p.y, size * 0.22 * k, alpha(WHITE, k));
            }
            Shape::Slam { radius } => {
                if t < 0.45 {
                    let f = 1.0 - t / 0.45;
                    let mut b = Batch::new(None);
                    let w = radius * 0.34 * f + 6.0;
                    let top = s + vec2(radius * 0.5, -430.0);
                    let clear = alpha(c, 0.0);
                    b.quad(
                        [top + vec2(-w * 0.3, 0.0), top + vec2(w * 0.3, 0.0), s + vec2(w, 0.0), s + vec2(-w, 0.0)],
                        [clear, clear, alpha(white, f), alpha(white, f)],
                        (0.0, 0.0, 0.1, 0.1),
                    );
                    b.flush();
                    glow(s, radius * f + 20.0, radius * 0.7 * f + 16.0, alpha(white, 0.85 * f));
                }
            }
            Shape::Soul => {
                let p = s + vec2((t * 9.0).sin() * 9.0, -20.0 - t * 62.0);
                glow(p, 20.0 * k + 5.0, 26.0 * k + 6.0, alpha(c, 0.65 * k));
                draw_circle(p.x, p.y, 4.0 * k + 1.0, alpha(white, k));
            }
            Shape::Pillar => {
                let mut b = Batch::new(None);
                let w = 30.0 + 14.0 * k;
                let clear = alpha(c, 0.0);
                b.quad(
                    [s + vec2(-w * 0.6, -210.0), s + vec2(w * 0.6, -210.0), s + vec2(w, 18.0), s + vec2(-w, 18.0)],
                    [clear, clear, alpha(white, 0.55 * k), alpha(white, 0.55 * k)],
                    (0.0, 0.0, 0.1, 0.1),
                );
                b.flush();
                for i in 0..14u32 {
                    let h = hash(i as i32, 5);
                    let y = 16.0 - ((t * (1.0 + unit(h, 1)) + unit(h, 2)).fract()) * 170.0;
                    let x = (unit(h, 3) - 0.5) * w * 2.0;
                    draw_circle(s.x + x, s.y + y, 2.6 * k + 0.5, alpha(white, k));
                }
            }
            Shape::Nova { .. } => {}
        }
    }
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
        draw_ellipse(ground.x, ground.y, self.size, self.size * 0.45, 0.0, Color::new(0.0, 0.0, 0.0, 0.35 * fade));
        let at = ground - vec2(0.0, self.height);
        let c = alpha(lights.lit(scale(self.color, 1.15), self.pos), fade);
        if self.bone {
            let a = self.angle.to_radians();
            let d = vec2(a.cos(), a.sin()) * (self.size * 1.5);
            draw_line(at.x - d.x, at.y - d.y, at.x + d.x, at.y + d.y, self.size * 0.7, c);
            draw_circle(at.x - d.x, at.y - d.y, self.size * 0.45, c);
            draw_circle(at.x + d.x, at.y + d.y, self.size * 0.45, c);
        } else {
            draw_poly(at.x, at.y, 5, self.size + 1.2, self.angle, Color::new(0.08, 0.02, 0.04, fade));
            draw_poly(at.x, at.y, 5, self.size, self.angle, c);
            draw_poly(at.x - 1.0, at.y - 1.2, 5, self.size * 0.45, self.angle, scale(c, 1.45));
        }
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

    /// Returns false once the corpse should be removed.
    pub fn update(&mut self, dt: f32) -> bool {
        self.age += dt;
        self.age < Self::LIFE
    }

    pub fn draw(&self, view: &View, lights: &Lights) {
        if !view.sees(self.pos, 120.0) {
            return;
        }
        // Thrown back over the first quarter second.
        let t = (self.age / 0.25).min(1.0);
        let at = self.pos + self.push * (38.0 * (1.0 - (1.0 - t) * (1.0 - t)));
        let s = view.screen(at) + vec2(0.0, self.radius * 0.5);
        let fade = ((Self::LIFE - self.age) / 3.0).clamp(0.0, 1.0);
        let k = self.radius / 20.0;
        let h = hash(self.seed as i32, 11);
        let a = if self.push == Vec2::ZERO { unit(h, 1) * TAU } else { self.push.y.atan2(self.push.x) };
        let along = vec2(a.cos(), a.sin() * 0.62);
        let side = vec2(-a.sin(), a.cos() * 0.62);
        let p = |u: f32, v: f32| s + (along * u + side * v) * k;
        let body = match self.kind {
            Foe::Imp => rgb(0.62, 0.11, 0.09),
            Foe::Ghoul => rgb(0.34, 0.50, 0.21),
            Foe::Skeleton => rgb(0.80, 0.76, 0.62),
            Foe::Brute => rgb(0.68, 0.31, 0.08),
            Foe::Guardian => rgb(0.36, 0.05, 0.32),
        };
        let c = alpha(lights.lit(scale(body, 1.1), at), fade);
        let ink = Color::new(0.07, 0.02, 0.07, 0.9 * fade);
        let limb = |from: Vec2, to: Vec2, w: f32| {
            draw_line(from.x, from.y, to.x, to.y, (w + 3.0) * k, ink);
            draw_line(from.x, from.y, to.x, to.y, w * k, c);
            draw_circle(to.x, to.y, w * 0.55 * k, c);
        };
        if self.kind == Foe::Skeleton {
            for n in 0..7u32 {
                let from = p((unit(h, 10 + n) - 0.5) * 40.0, (unit(h, 20 + n) - 0.5) * 30.0);
                let b = unit(h, 30 + n) * TAU;
                limb(from, from + vec2(b.cos(), b.sin() * 0.6) * (11.0 * k), 2.6);
            }
            let skull = p(20.0, (unit(h, 2) - 0.5) * 16.0);
            draw_circle(skull.x, skull.y - 3.0 * k, 8.5 * k, ink);
            draw_circle(skull.x, skull.y - 3.0 * k, 7.0 * k, c);
            draw_circle(skull.x - 2.6 * k, skull.y - 3.0 * k, 2.0 * k, ink);
            draw_circle(skull.x + 2.6 * k, skull.y - 3.0 * k, 2.0 * k, ink);
            return;
        }
        for (u, v, reach) in [(-8.0, -7.0, -24.0), (-8.0, 7.0, -24.0), (6.0, -10.0, 8.0), (6.0, 10.0, -2.0)] {
            let spread = v * 2.3 + (unit(h, (u + v + 40.0) as u32) - 0.5) * 10.0;
            limb(p(u, v), p(u + reach * 0.7, spread), 6.0);
        }
        for (u, rx) in [(-7.0, 11.0), (3.0, 13.0)] {
            let q = p(u, 0.0);
            draw_ellipse(q.x, q.y, (rx + 1.6) * k, (rx + 1.6) * 0.66 * k, 0.0, ink);
            draw_ellipse(q.x, q.y, rx * k, rx * 0.66 * k, 0.0, c);
        }
        let wound = p(1.0, 1.0);
        draw_ellipse(wound.x, wound.y, 6.0 * k, 3.5 * k, 0.0, Color::new(0.30, 0.0, 0.03, fade));
        let head = p(21.0, (unit(h, 3) - 0.5) * 12.0);
        draw_circle(head.x, head.y, 9.5 * k, ink);
        draw_circle(head.x, head.y, 8.0 * k, c);
        if matches!(self.kind, Foe::Imp | Foe::Brute | Foe::Guardian) {
            for v in [-1.0f32, 1.0] {
                let from = head + side * (v * 5.0 * k);
                let tip = head + (along * 11.0 + side * v * 11.0) * k;
                draw_line(from.x, from.y, tip.x, tip.y, 3.2 * k, alpha(rgb(0.92, 0.88, 0.74), fade));
            }
        }
        for v in [-3.0f32, 3.0] {
            let eye = head + side * (v * k) + along * (3.0 * k);
            draw_line(eye.x - 2.0 * k, eye.y - 2.0 * k, eye.x + 2.0 * k, eye.y + 2.0 * k, 1.6, ink);
            draw_line(eye.x - 2.0 * k, eye.y + 2.0 * k, eye.x + 2.0 * k, eye.y - 2.0 * k, 1.6, ink);
        }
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
        let s = view.screen(self.pos);
        let c = alpha(lights.lit(self.color, self.pos), self.color.a * fade);
        let h = hash(self.pos.x as i32, self.pos.y as i32);
        draw_ellipse(s.x, s.y + 8.0, self.size, self.size * 0.6, 0.0, c);
        for n in 0..9 {
            let a = unit(h, n) * TAU;
            let d = self.size * (0.6 + unit(h, 20 + n) * 0.9);
            let r = self.size * (0.08 + unit(h, 40 + n) * 0.28);
            draw_ellipse(s.x + a.cos() * d, s.y + 8.0 + a.sin() * d * 0.6, r, r * 0.62, 0.0, c);
        }
    }
}
