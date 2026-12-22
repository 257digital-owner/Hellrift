//! Enemies: stats, spawning and taking damage.

use macroquad::prelude::*;

use crate::foes::Mood;
use crate::fx::{burst, FloatText, Particle};
use crate::game::{clamp_world, Game, TAU};

pub struct Enemy {
    pub pos: Vec2,
    pub hp: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub radius: f32,
    pub elite: bool,
    pub boss: bool,
    pub attack_cd: f32,
    pub knockback: Vec2,
    pub slow: f32,
    /// Seconds left of the white flash shown after a hit.
    pub flash: f32,
    /// Seconds left reeling from a blow: no walking or attacking.
    pub stagger: f32,
    pub vel: Vec2,
    pub mood: Mood,
    /// Seconds until the next special attack.
    pub special_cd: f32,
    /// Counts special attacks, so a boss takes its patterns in turn.
    pub pattern: u32,
    /// The way a charge is aimed.
    pub aim: Vec2,
}

impl Game {
    /// One monster somewhere off screen. Bosses arrive this way.
    pub fn spawn_enemy(&mut self, boss: bool, elite: bool) {
        let pos = self.spawn_point();
        self.spawn_at(pos, boss, elite);
    }

    /// `n` monsters arriving together.
    pub fn spawn_pack(&mut self, n: u32) {
        let centre = self.spawn_point();
        for _ in 0..n {
            let jitter = vec2(self.rng.range(-70.0, 70.0), self.rng.range(-70.0, 70.0));
            let elite = self.rng.chance(0.05);
            self.spawn_at(clamp_world(centre + jitter), false, elite);
        }
    }

    fn spawn_point(&mut self) -> Vec2 {
        let a = self.rng.range(0.0, TAU);
        let dist = self.rng.range(650.0, 900.0);
        clamp_world(self.player.pos + vec2(a.cos(), a.sin()) * dist)
    }

    fn spawn_at(&mut self, pos: Vec2, boss: bool, elite: bool) {
        let scale = 1.0 + (self.wave as f32 - 1.0) * 0.28
            + (self.player.level as f32 - 1.0) * 0.10;
        // Heroes gear up faster than the waves grow, so each later boss gets 58% more.
        let rank = (self.wave / 5).saturating_sub(1) as f32;
        let (hp, dmg, speed, radius) = if boss {
            (12500.0 * scale * (1.0 + 0.58 * rank), 5.8 * scale.sqrt(), 95.0, 46.0)
        } else if elite {
            (4200.0 * scale, 4.8 * scale.sqrt(), 125.0, 28.0)
        } else {
            (55.0 * scale, 2.7 * scale.sqrt(), self.rng.range(105.0, 155.0), 20.0)
        };
        self.enemies.push(Enemy {
            pos, hp, max_hp: hp, speed, damage: dmg, radius,
            elite, boss, attack_cd: 0.0, knockback: Vec2::ZERO, slow: 0.0, flash: 0.0, stagger: 0.0,
            vel: Vec2::ZERO, mood: Mood::Chase, special_cd: if boss { 2.0 } else { 1.0 }, pattern: 0, aim: Vec2::ZERO,
        });
    }
}

fn roll_damage(base: f32, chance: f32) -> (f32, bool) {
    let crit = rand::gen_range(0.0, 1.0) < chance;
    let variance = rand::gen_range(0.85, 1.15);
    (base * variance * if crit { 2.0 } else { 1.0 }, crit)
}

pub fn hurt_enemy(
    e: &mut Enemy, base: f32, crit: f32, from: Vec2, knock: f32,
    texts: &mut Vec<FloatText>, particles: &mut Vec<Particle>,
) {
    let (dmg, crit) = roll_damage(base, crit);
    e.hp -= dmg;
    e.flash = 0.11;
    let dir = (e.pos - from).normalize_or_zero();
    e.knockback += dir * knock;
    texts.push(FloatText {
        pos: e.pos + vec2(rand::gen_range(-12.0, 12.0), -e.radius - 6.0),
        text: format!("{}", dmg as i32),
        life: 0.8,
        color: if crit { ORANGE } else { WHITE },
    });
    burst(particles, e.pos, Color::new(0.8, 0.15, 0.15, 1.0), if crit { 10 } else { 4 }, 160.0);
}
