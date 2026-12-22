//! The four cooldown skills, plus the projectiles that skills and ranged attacks fire.

use macroquad::prelude::*;

use crate::sound::Sfx;
use crate::art::{alpha, glow, mix, scale};
use crate::dungeon::View;
use crate::enemy::hurt_enemy;
use crate::fx::{burst, Decal, Effect, Shape};
use crate::game::{clamp_world, Game, TAU};
use crate::player::{class_def, Class};

pub struct Projectile {
    pub pos: Vec2,
    pub vel: Vec2,
    pub damage: f32,
    pub life: f32,
    pub color: Color,
    pub pierce: bool,
    /// Set once a piercing bolt has struck the boss, so it cannot strike it again.
    pub hit_boss: bool,
}

impl Game {
    pub fn cast_skill(&mut self, idx: usize, mouse_world: Vec2) {
        const CDS: [f32; 4] = [6.0, 5.0, 8.0, 12.0];
        if self.player.skill_cds[idx] > 0.0 || self.dead {
            return;
        }
        self.player.skill_cds[idx] = CDS[idx];
        self.sfx.push([Sfx::Nova, Sfx::Dash, Sfx::Volley, Sfx::Slam][idx]);
        let dmg = self.player.damage();
        let ppos = self.player.pos;
        let color = class_def(self.player.class).color;
        self.player.swing = crate::player::SWING;
        match idx {
            // Q: nova around player
            0 => {
                self.effects.push(Effect::new(Shape::Nova { radius: 175.0 }, ppos, color));
                burst(&mut self.particles, ppos, color, 36, 340.0);
                for e in self.enemies.iter_mut() {
                    if e.pos.distance(ppos) < 175.0 + e.radius {
                        e.slow = 1.5;
                        hurt_enemy(e, dmg * 2.2, ppos, 260.0, &mut self.texts, &mut self.particles);
                    }
                }
                self.smash(|at| at.distance(ppos) < 190.0);
                self.feel.quake(6.0);
            }
            // E: dash toward mouse, damaging what you pass
            1 => {
                let dir = (mouse_world - ppos).normalize_or_zero();
                let dir = if dir == Vec2::ZERO { self.player.facing } else { dir };
                let start = ppos;
                self.player.pos = clamp_world(ppos + dir * 260.0);
                self.player.move_target = None;
                burst(&mut self.particles, start, color, 22, 200.0);
                let end = self.player.pos;
                self.effects.push(Effect::new(Shape::Dash { to: end }, start, color));
                for e in self.enemies.iter_mut() {
                    // distance from enemy to dash segment (approx: to midpoint/end/start)
                    let d = e.pos.distance(start).min(e.pos.distance(end))
                        .min(e.pos.distance((start + end) / 2.0));
                    if d < 80.0 + e.radius {
                        hurt_enemy(e, dmg * 1.6, start, 180.0, &mut self.texts, &mut self.particles);
                    }
                }
                self.smash(|at| {
                    let along = (end - start).normalize_or_zero();
                    let on = (at - start).dot(along).clamp(0.0, start.distance(end));
                    at.distance(start + along * on) < 60.0
                });
            }
            // R: radial volley
            2 => {
                self.effects.push(Effect::new(Shape::Nova { radius: 70.0 }, ppos, color));
                for i in 0..10 {
                    let a = TAU * i as f32 / 10.0;
                    self.projectiles.push(Projectile {
                        pos: ppos,
                        vel: vec2(a.cos(), a.sin()) * 560.0,
                        damage: dmg * 1.1,
                        life: 0.9,
                        color,
                        pierce: true,
                        hit_boss: false,
                    });
                }
            }
            // F: big slam at mouse
            _ => {
                let target = if mouse_world.distance(ppos) > 520.0 {
                    ppos + (mouse_world - ppos).normalize_or_zero() * 520.0
                } else {
                    mouse_world
                };
                self.effects.push(Effect::new(Shape::Slam { radius: 155.0 }, target, ORANGE));
                self.add_decal(Decal { pos: target, size: 58.0, color: Color::new(0.10, 0.05, 0.03, 0.75), age: 0.0 });
                burst(&mut self.particles, target, ORANGE, 50, 380.0);
                for e in self.enemies.iter_mut() {
                    if e.pos.distance(target) < 155.0 + e.radius {
                        hurt_enemy(e, dmg * 3.6, target, 340.0, &mut self.texts, &mut self.particles);
                    }
                }
                self.smash(|at| at.distance(target) < 170.0);
                self.feel.stop(0.08);
                self.feel.quake(13.0);
            }
        }
        self.player.charge_ult(6.0);
    }
}

impl Projectile {
    /// Each hero's shots look like their own weapon or magic.
    pub fn draw(&self, class: Class, view: &View) {
        let ground = view.screen(self.pos);
        let s = ground + vec2(0.0, -24.0);
        let d = vec2(self.vel.x, self.vel.y * 0.82).normalize_or_zero();
        let n = d.perp();
        let c = self.color;
        let t = view.time;
        let spin = t * 17.0;
        draw_ellipse(ground.x, ground.y + 6.0, 9.0, 4.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.35));
        draw_triangle(s + n * 7.0, s - n * 7.0, s - d * 46.0, alpha(c, 0.45));
        draw_triangle(s + n * 3.0, s - n * 3.0, s - d * 30.0, alpha(mix(c, WHITE, 0.6), 0.75));
        match class {
            Class::Wizard => {
                glow(s, 30.0, 30.0, alpha(c, 0.85));
                draw_circle(s.x, s.y, 7.5, mix(c, WHITE, 0.35));
                draw_circle(s.x, s.y, 4.0, WHITE);
                for k in 0..3 {
                    let a = spin * 0.6 + k as f32 * TAU / 3.0;
                    draw_circle(s.x + a.cos() * 12.0, s.y + a.sin() * 12.0, 2.2, mix(c, WHITE, 0.7));
                }
            }
            Class::Necromancer => {
                glow(s, 28.0, 28.0, Color::new(0.25, 1.0, 0.45, 0.65));
                let bone = Color::new(0.93, 0.92, 0.78, 1.0);
                draw_triangle(s + d * 24.0, s + n * 6.0, s - n * 6.0, bone);
                draw_triangle(s - d * 14.0, s + n * 6.0, s - n * 6.0, scale(bone, 0.72));
                for k in 0..3 {
                    let p = s - d * (k as f32 * 7.0);
                    draw_line(p.x + n.x * 7.0, p.y + n.y * 7.0, p.x - n.x * 7.0, p.y - n.y * 7.0, 1.6, bone);
                }
            }
            Class::DemonHunter => {
                glow(s + d * 14.0, 20.0, 20.0, alpha(c, 0.75));
                let (a, z) = (s - d * 17.0, s + d * 14.0);
                draw_line(a.x, a.y, z.x, z.y, 3.5, Color::new(0.88, 0.76, 0.96, 1.0));
                draw_triangle(z + d * 11.0, z + n * 6.0, z - n * 6.0, WHITE);
                draw_triangle(a + d * 8.0, a + n * 7.0, a, c);
                draw_triangle(a + d * 8.0, a - n * 7.0, a, c);
            }
            Class::Barbarian | Class::Crusader => {
                glow(s, 24.0, 24.0, alpha(c, 0.55));
                let q = vec2(spin.cos(), spin.sin());
                let m = q.perp();
                let (a, z) = (s - q * 14.0, s + q * 12.0);
                draw_line(a.x, a.y, z.x, z.y, 5.0, Color::new(0.45, 0.27, 0.15, 1.0));
                let steel = Color::new(0.80, 0.84, 0.94, 1.0);
                if class == Class::Barbarian {
                    draw_triangle(z, z + m * 14.0 + q * 7.0, z + m * 12.0 - q * 9.0, steel);
                    draw_triangle(z, z - m * 6.0 + q * 3.0, z - m * 6.0 - q * 4.0, scale(steel, 0.7));
                } else {
                    let (u, v) = (q * 6.0, m * 12.0);
                    draw_triangle(z - u - v, z + u - v, z + u + v, mix(c, steel, 0.35));
                    draw_triangle(z - u - v, z + u + v, z - u + v, mix(c, steel, 0.35));
                }
            }
            Class::Monk => {
                glow(s, 30.0, 30.0, alpha(c, 0.75));
                let face = d.y.atan2(d.x);
                for k in 0..10 {
                    let a0 = face - 1.3 + k as f32 * 0.26;
                    let a1 = a0 + 0.26;
                    let w = 7.0 * (1.0 - ((k as f32 - 4.5) / 5.0).powi(2));
                    let p = s - d * 8.0;
                    let (u, v) = (vec2(a0.cos(), a0.sin()), vec2(a1.cos(), a1.sin()));
                    draw_triangle(p + u * (17.0 - w), p + u * 17.0, p + v * 17.0, mix(c, WHITE, 0.55));
                    draw_triangle(p + u * (17.0 - w), p + v * 17.0, p + v * (17.0 - w), mix(c, WHITE, 0.25));
                }
            }
        }
    }
}
