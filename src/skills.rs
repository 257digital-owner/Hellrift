//! Skills as data: what each class can do, what the kinds of skill mean, and
//! the things they leave behind (minions, traps, storms, beams, shots).

use macroquad::prelude::*;

use crate::actors::{shadow, Cast, Foe, Pose};
use crate::art::{alpha, glow, mix, ring, scale, Batch};
use crate::combat::turned;
use crate::dungeon::{Lights, View};
use crate::enemy::hurt_enemy;
use crate::evolve::Perk;
use crate::fx::{burst, Decal, Effect, FloatText, Shape};
use crate::game::{clamp_world, Game, TAU};
use crate::player::{Class, SWING};
use crate::scenery::keep_out;
use crate::sound::Sfx;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// A burst around the hero that slows for `slow` seconds.
    Nova { radius: f32, slow: f32 },
    /// A rush that hits whatever it passes.
    Dash { reach: f32, width: f32 },
    /// Piercing shots in every direction.
    Volley { shots: u32 },
    /// Piercing shots in a cone ahead.
    Fan { shots: u32, spread: f32 },
    /// One heavy blow on a spot.
    Slam { radius: f32 },
    /// Damage every quarter second in a circle that follows the hero.
    Whirl { radius: f32, secs: f32 },
    /// The same, fixed to a spot. `heal` is percent of life per tick for a hero standing in it.
    Storm { radius: f32, secs: f32, heal: f32 },
    /// Skeletons that fight for a while. `count` is also the most you can have.
    Summon { count: usize, secs: f32 },
    /// Hidden charges that go off when a monster steps close.
    Trap { count: u32, radius: f32 },
    /// A ray from the hero towards the nearest monster.
    Beam { length: f32, secs: f32 },
    /// Heals, then halves damage taken.
    Ward { heal: f32, secs: f32 },
}

pub struct SkillDef {
    pub name: &'static str,
    pub cooldown: f32,
    /// Times the hero's damage, per hit.
    pub mult: f32,
    pub kind: Kind,
}

const fn skill(name: &'static str, cooldown: f32, mult: f32, kind: Kind) -> SkillDef {
    SkillDef { name, cooldown, mult, kind }
}

/// The Q, E, R and F skills of a class.
pub fn skills(class: Class) -> &'static [SkillDef; 4] {
    use Kind::*;
    static BARBARIAN: [SkillDef; 4] = [
        skill("Iron Gale", 8.0, 0.75, Whirl { radius: 140.0, secs: 2.5 }),
        skill("Boar Charge", 5.0, 1.8, Dash { reach: 290.0, width: 85.0 }),
        skill("Axe Wheel", 8.0, 1.2, Volley { shots: 8 }),
        skill("Quake Blow", 12.0, 3.8, Slam { radius: 170.0 }),
    ];
    static WIZARD: [SkillDef; 4] = [
        skill("Rime Ring", 6.0, 2.0, Nova { radius: 190.0, slow: 3.0 }),
        skill("Blink Step", 4.5, 1.0, Dash { reach: 320.0, width: 60.0 }),
        skill("Prism Ray", 9.0, 0.65, Beam { length: 520.0, secs: 2.0 }),
        skill("Sky Ember", 12.0, 4.0, Slam { radius: 165.0 }),
    ];
    static MONK: [SkillDef; 4] = [
        skill("Gale Circle", 5.5, 2.2, Nova { radius: 175.0, slow: 1.5 }),
        skill("Heron Rush", 3.5, 1.7, Dash { reach: 270.0, width: 80.0 }),
        skill("Dawn Ward", 14.0, 0.0, Ward { heal: 20.0, secs: 4.0 }),
        skill("Lotus Crash", 11.0, 3.8, Slam { radius: 160.0 }),
    ];
    static NECROMANCER: [SkillDef; 4] = [
        skill("Raise Bones", 12.0, 0.60, Summon { count: 3, secs: 20.0 }),
        skill("Shade Slip", 5.0, 1.4, Dash { reach: 270.0, width: 75.0 }),
        skill("Shard Ring", 8.0, 1.1, Volley { shots: 10 }),
        skill("Rib Cage", 12.0, 0.85, Storm { radius: 150.0, secs: 3.0, heal: 0.0 }),
    ];
    static HUNTER: [SkillDef; 4] = [
        skill("Jaw Traps", 9.0, 2.6, Trap { count: 3, radius: 115.0 }),
        skill("Shadow Hop", 4.5, 1.4, Dash { reach: 300.0, width: 70.0 }),
        skill("Bolt Fan", 7.0, 1.3, Fan { shots: 7, spread: 0.9 }),
        skill("Night Barrage", 12.0, 0.85, Storm { radius: 160.0, secs: 3.0, heal: 0.0 }),
    ];
    static CRUSADER: [SkillDef; 4] = [
        skill("Holy Ground", 10.0, 0.55, Storm { radius: 165.0, secs: 4.0, heal: 1.2 }),
        skill("Lancer Rush", 5.5, 1.8, Dash { reach: 270.0, width: 85.0 }),
        skill("Judging Mauls", 8.0, 1.4, Volley { shots: 7 }),
        skill("Heaven Blade", 12.0, 3.8, Slam { radius: 160.0 }),
    ];
    match class {
        Class::Barbarian => &BARBARIAN,
        Class::Wizard => &WIZARD,
        Class::Monk => &MONK,
        Class::Necromancer => &NECROMANCER,
        Class::DemonHunter => &HUNTER,
        Class::Crusader => &CRUSADER,
    }
}

/// Seconds between the hits of whirls, storms and beams.
const TICK: f32 = 0.25;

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

/// A raised skeleton.
pub struct Minion {
    pub pos: Vec2,
    look: Vec2,
    walk: f32,
    moving: bool,
    attack_cd: f32,
    life: f32,
    mult: f32,
}

pub struct Trap {
    pos: Vec2,
    radius: f32,
    /// Counts down before the trap can go off.
    arming: f32,
    life: f32,
    mult: f32,
}

/// A circle of lasting damage: a whirl if it follows the hero, a storm if not.
pub struct Field {
    pub pos: Vec2,
    pub radius: f32,
    follows: bool,
    left: f32,
    tick: f32,
    heal: f32,
    mult: f32,
}

pub struct Beam {
    dir: Vec2,
    length: f32,
    left: f32,
    tick: f32,
    mult: f32,
}

/// Everything skills have put into the world.
#[derive(Default)]
pub struct Works {
    pub minions: Vec<Minion>,
    pub traps: Vec<Trap>,
    pub fields: Vec<Field>,
    pub beam: Option<Beam>,
}

impl Game {
    /// Casts skill `idx` at `target`, if it is ready.
    pub fn cast_skill(&mut self, idx: usize, target: Vec2) {
        if self.player.skill_cds[idx] > 0.0 || self.dead {
            return;
        }
        let def = &skills(self.player.class)[idx];
        self.player.skill_cds[idx] = self.player.cooldown(def.cooldown);
        if self.player.has(Perk::Echo) && self.rng.chance(0.25) {
            self.player.skill_cds[idx] = 0.4;
            self.texts.push(FloatText { pos: self.player.pos + vec2(0.0, -76.0), text: "ECHO".to_owned(), life: 0.8, color: self.player.color() });
        }
        let area = if self.player.has(Perk::WideReach) { 1.2 } else { 1.0 };
        let hit = self.player.damage() * def.mult;
        let crit = self.player.crit();
        let ppos = self.player.pos;
        let color = self.player.color();
        self.player.swing = SWING;
        let ahead = (target - ppos).normalize_or_zero();
        let ahead = if ahead == Vec2::ZERO { self.player.facing } else { ahead };
        let spot = clamp_world(ppos + (target - ppos).clamp_length_max(520.0));
        match def.kind {
            Kind::Nova { radius, slow } => {
                let radius = radius * area;
                self.sfx.push(Sfx::Nova);
                self.effects.push(Effect::new(Shape::Nova { radius }, ppos, color));
                burst(&mut self.particles, ppos, color, 36, 340.0);
                for e in self.enemies.iter_mut() {
                    if e.pos.distance(ppos) < radius + e.radius {
                        e.slow = e.slow.max(slow);
                        hurt_enemy(e, hit, crit, ppos, 260.0, &mut self.texts, &mut self.particles);
                    }
                }
                self.smash(|at| at.distance(ppos) < radius + 15.0);
                self.feel.quake(6.0);
            }
            Kind::Dash { reach, width } => {
                let width = width * area;
                self.sfx.push(Sfx::Dash);
                let end = keep_out(&self.monuments, clamp_world(ppos + ahead * reach), 18.0);
                self.player.pos = end;
                self.player.move_target = None;
                burst(&mut self.particles, ppos, color, 22, 200.0);
                self.effects.push(Effect::new(Shape::Dash { to: end }, ppos, color));
                let off = |at: Vec2| {
                    let on = (at - ppos).dot(ahead).clamp(0.0, ppos.distance(end));
                    at.distance(ppos + ahead * on)
                };
                for e in self.enemies.iter_mut() {
                    if off(e.pos) < width + e.radius {
                        hurt_enemy(e, hit, crit, ppos, 180.0, &mut self.texts, &mut self.particles);
                    }
                }
                self.smash(|at| off(at) < 60.0);
            }
            Kind::Volley { shots } => {
                self.sfx.push(Sfx::Volley);
                self.effects.push(Effect::new(Shape::Nova { radius: 70.0 }, ppos, color));
                for i in 0..shots {
                    let a = TAU * i as f32 / shots as f32;
                    self.shoot(vec2(a.cos(), a.sin()) * 560.0, hit, 0.9);
                }
            }
            Kind::Fan { shots, spread } => {
                self.sfx.push(Sfx::Volley);
                for i in 0..shots {
                    let a = (i as f32 / (shots - 1).max(1) as f32 - 0.5) * spread;
                    self.shoot(turned(ahead, a) * 700.0, hit, 0.75);
                }
            }
            Kind::Slam { radius } => {
                let radius = radius * area;
                self.sfx.push(Sfx::Slam);
                self.effects.push(Effect::new(Shape::Slam { radius }, spot, ORANGE));
                self.add_decal(Decal { pos: spot, size: 58.0, color: Color::new(0.10, 0.05, 0.03, 0.75), age: 0.0 });
                burst(&mut self.particles, spot, ORANGE, 50, 380.0);
                for e in self.enemies.iter_mut() {
                    if e.pos.distance(spot) < radius + e.radius {
                        hurt_enemy(e, hit, crit, spot, 340.0, &mut self.texts, &mut self.particles);
                    }
                }
                self.smash(|at| at.distance(spot) < radius + 15.0);
                self.feel.stop(0.08);
                self.feel.quake(13.0);
            }
            Kind::Whirl { radius, secs } => {
                let radius = radius * area;
                self.sfx.push(Sfx::Heavy);
                self.works.fields.push(Field { pos: ppos, radius, follows: true, left: secs, tick: 0.0, heal: 0.0, mult: def.mult });
            }
            Kind::Storm { radius, secs, heal } => {
                let radius = radius * area;
                self.sfx.push(Sfx::Nova);
                // Healing ground belongs under the hero, a storm on the monsters.
                let pos = if heal > 0.0 { ppos } else { spot };
                self.works.fields.push(Field { pos, radius, follows: false, left: secs, tick: 0.0, heal, mult: def.mult });
            }
            Kind::Summon { count, secs } => {
                self.sfx.push(Sfx::Nova);
                self.works.minions.clear();
                for i in 0..count {
                    let a = TAU * i as f32 / count as f32 + 0.5;
                    let pos = clamp_world(ppos + vec2(a.cos(), a.sin()) * 62.0);
                    burst(&mut self.particles, pos, color, 14, 170.0);
                    self.effects.push(Effect::new(Shape::Pillar, pos, color));
                    self.works.minions.push(Minion {
                        pos, look: ahead, walk: i as f32, moving: false, attack_cd: 0.4, life: secs, mult: def.mult,
                    });
                }
            }
            Kind::Trap { count, radius } => {
                let radius = radius * area;
                self.sfx.push(Sfx::Click);
                for i in 0..count {
                    let a = (i as f32 - (count as f32 - 1.0) / 2.0) * 0.8;
                    let pos = clamp_world(ppos + turned(ahead, a) * 95.0);
                    self.works.traps.push(Trap { pos, radius, arming: 0.35, life: 14.0, mult: def.mult });
                }
            }
            Kind::Beam { length, secs } => {
                self.sfx.push(Sfx::Ultimate);
                self.works.beam = Some(Beam { dir: ahead, length, left: secs, tick: 0.0, mult: def.mult });
            }
            Kind::Ward { heal, secs } => {
                self.sfx.push(Sfx::Potion);
                self.player.heal(heal);
                self.player.ward = secs;
                self.effects.push(Effect::new(Shape::Pillar, ppos, color));
                burst(&mut self.particles, ppos, color, 24, 170.0);
            }
        }
        self.player.charge_ult(6.0);
    }

    fn shoot(&mut self, vel: Vec2, damage: f32, life: f32) {
        self.projectiles.push(Projectile {
            pos: self.player.pos,
            vel,
            damage,
            life,
            color: self.player.color(),
            pierce: true,
            hit_boss: false,
        });
    }

    /// Moves and applies everything skills have left in the world.
    pub fn update_works(&mut self, dt: f32) {
        let mut works = std::mem::take(&mut self.works);
        let damage = self.player.damage();
        let crit = self.player.crit();
        let ppos = self.player.pos;
        let color = self.player.color();

        for f in works.fields.iter_mut() {
            f.left -= dt;
            f.tick -= dt;
            if f.follows {
                f.pos = ppos;
            }
            if f.tick <= 0.0 {
                f.tick += TICK;
                let mut struck = false;
                for e in self.enemies.iter_mut() {
                    if e.pos.distance(f.pos) < f.radius + e.radius {
                        struck = true;
                        e.slow = e.slow.max(0.4);
                        hurt_enemy(e, damage * f.mult, crit, f.pos, 24.0, &mut self.texts, &mut self.particles);
                    }
                }
                if struck {
                    self.sfx.push(Sfx::Hit);
                }
                if f.follows {
                    self.sfx.push(Sfx::Swing);
                }
                if f.heal > 0.0 && ppos.distance(f.pos) < f.radius {
                    self.player.heal(f.heal);
                }
                let (at, r) = (f.pos, f.radius);
                self.smash(|p| p.distance(at) < r);
            }
        }
        works.fields.retain(|f| f.left > 0.0);

        if let Some(b) = &mut works.beam {
            b.left -= dt;
            b.tick -= dt;
            // The ray swings round to follow the hero's aim.
            b.dir = (b.dir + self.player.facing * dt * 9.0).normalize_or_zero();
            self.player.swing = SWING * 0.45;
            if b.tick <= 0.0 {
                b.tick += TICK;
                for e in self.enemies.iter_mut() {
                    let on = (e.pos - ppos).dot(b.dir).clamp(0.0, b.length);
                    if e.pos.distance(ppos + b.dir * on) < e.radius + 16.0 {
                        hurt_enemy(e, damage * b.mult, crit, ppos, 30.0, &mut self.texts, &mut self.particles);
                    }
                }
                self.sfx.push(Sfx::Bolt);
            }
            if b.left <= 0.0 {
                works.beam = None;
            }
        }

        for t in works.traps.iter_mut() {
            t.arming = (t.arming - dt).max(0.0);
            t.life -= dt;
            let near = |e: &crate::enemy::Enemy| e.pos.distance(t.pos) < e.radius + 26.0;
            if t.arming == 0.0 && self.enemies.iter().any(near) {
                t.life = 0.0;
                self.sfx.push(Sfx::Crunch);
                self.effects.push(Effect::new(Shape::Slam { radius: t.radius }, t.pos, color));
                self.feel.quake(5.0);
                for e in self.enemies.iter_mut() {
                    if e.pos.distance(t.pos) < t.radius + e.radius {
                        e.slow = e.slow.max(2.0);
                        hurt_enemy(e, damage * t.mult, crit, t.pos, 200.0, &mut self.texts, &mut self.particles);
                    }
                }
            }
        }
        works.traps.retain(|t| t.life > 0.0);

        let speed = 250.0;
        for i in 0..works.minions.len() {
            let crowd: Vec2 = works
                .minions
                .iter()
                .enumerate()
                .filter(|&(j, m)| j != i && m.pos.distance(works.minions[i].pos) < 44.0)
                .map(|(_, m)| (works.minions[i].pos - m.pos).normalize_or_zero())
                .fold(Vec2::ZERO, |a, b| a + b);
            let m = &mut works.minions[i];
            m.life -= dt;
            m.attack_cd = (m.attack_cd - dt).max(0.0);
            let prey = self
                .enemies
                .iter_mut()
                .filter(|e| e.pos.distance(ppos) < 480.0)
                .min_by(|a, b| a.pos.distance(m.pos).total_cmp(&b.pos.distance(m.pos)));
            // With nothing to fight they keep near the hero.
            let (goal, gap) = prey.as_ref().map_or((ppos, 85.0), |e| (e.pos, e.radius + 26.0));
            let to = goal - m.pos;
            m.moving = to.length() > gap;
            if m.moving {
                m.pos = clamp_world(m.pos + (to.normalize_or_zero() + crowd * 0.6) * speed * dt);
                m.walk += dt * speed / 17.0;
            }
            m.pos = keep_out(&self.monuments, m.pos, 14.0);
            if to != Vec2::ZERO {
                m.look = to.normalize_or_zero();
            }
            if let (false, true, Some(e)) = (m.moving, m.attack_cd <= 0.0, prey) {
                m.attack_cd = 0.8;
                hurt_enemy(e, damage * m.mult, crit, m.pos, 60.0, &mut self.texts, &mut self.particles);
                self.sfx.push(Sfx::Hit);
            }
        }
        let fell: Vec<Vec2> = works.minions.iter().filter(|m| m.life <= 0.0).map(|m| m.pos).collect();
        for pos in fell {
            burst(&mut self.particles, pos, color, 12, 150.0);
        }
        works.minions.retain(|m| m.life > 0.0);
        self.works = works;
    }
}

impl Minion {
    pub fn draw(&self, cast: &Cast, view: &View, lights: &Lights, time: f32) {
        let feet = view.screen(self.pos) + vec2(0.0, 12.0);
        let since = 0.8 - self.attack_cd;
        let pose = Pose {
            look: self.look,
            walk: self.walk,
            moving: self.moving,
            swing: if self.attack_cd > 0.0 && since < 0.35 { (since / 0.35).max(0.01) } else { 0.0 },
            step: 0,
            time,
            fallen: 0.0,
        };
        let fade = self.life.min(1.0);
        shadow(feet, 17.0, 7.0);
        glow(feet, 40.0, 24.0, Color::new(0.25, 1.0, 0.45, 0.35 * fade));
        cast.monster_shadow(Foe::Skeleton, feet, 23.0, pose, fade);
        let l = lights.at(self.pos);
        cast.monster(Foe::Skeleton, feet, 23.0, [l[0] * 0.35, l[1] + 0.5, l[2] * 0.6], 0.0, pose, fade);
    }
}

impl Works {
    /// Traps and storms, which lie on the floor under the figures.
    pub fn draw_floor(&self, view: &View, color: Color) {
        let t = view.time;
        for trap in &self.traps {
            let s = view.screen(trap.pos);
            let set = 1.0 - trap.arming / 0.35;
            let steel = Color::new(0.50, 0.50, 0.56, 1.0);
            draw_ellipse(s.x, s.y + 2.0, 24.0, 16.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.5));
            draw_ellipse(s.x, s.y, 21.0, 14.0, 0.0, scale(steel, 0.5));
            draw_ellipse(s.x, s.y, 16.0, 10.0, 0.0, Color::new(0.08, 0.06, 0.09, 1.0));
            for i in 0..10 {
                let a = i as f32 / 10.0 * TAU;
                let out = s + vec2(a.cos() * 20.0, a.sin() * 13.0);
                let tip = out + vec2(-a.cos() * 7.0, -a.sin() * 4.0 - 9.0 * set);
                draw_triangle(out + vec2(-2.8, 0.0), out + vec2(2.8, 0.0), tip, steel);
            }
            glow(s, 14.0, 10.0, alpha(color, set * (0.55 + 0.3 * (t * 6.0).sin())));
        }
        for f in &self.fields {
            let s = view.screen(f.pos);
            let r = vec2(f.radius, f.radius * 0.82);
            let fade = (f.left * 3.0).min(1.0);
            let mut b = Batch::new(None);
            ring(&mut b, s, r * 0.15, r, alpha(color, 0.05 * fade), alpha(color, 0.30 * fade));
            ring(&mut b, s, r * 0.97, r * 1.02, alpha(mix(color, WHITE, 0.5), 0.8 * fade), alpha(color, 0.1 * fade));
            b.flush();
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU + t * 0.7;
                let (p, q) = (vec2(a.cos(), a.sin()), vec2((a + 0.75).cos(), (a + 0.75).sin()));
                let (p, q) = (s + p * r * 0.88, s + q * r * 0.88);
                draw_line(p.x, p.y, q.x, q.y, 2.0, alpha(color, 0.5 * fade));
            }
        }
    }

    /// Blades, falling shards and the beam, over the figures.
    pub fn draw_air(&self, view: &View, color: Color, hero: Vec2) {
        let t = view.time;
        let white = mix(color, WHITE, 0.6);
        for f in &self.fields {
            let s = view.screen(f.pos);
            let r = vec2(f.radius, f.radius * 0.82);
            let fade = (f.left * 3.0).min(1.0);
            if f.follows {
                // Three trailing arcs of steel going round.
                let mut b = Batch::new(None);
                for arm in 0..3 {
                    for i in 0..9 {
                        let at = |i: i32, k: f32| {
                            let a = t * 13.0 + arm as f32 * TAU / 3.0 - i as f32 * 0.13;
                            s + vec2(a.cos(), a.sin()) * r * k + vec2(0.0, -20.0)
                        };
                        let (c0, c1) = ((1.0 - i as f32 / 9.0) * 0.75 * fade, (1.0 - (i + 1) as f32 / 9.0) * 0.75 * fade);
                        b.quad(
                            [at(i, 0.55), at(i + 1, 0.55), at(i + 1, 1.0), at(i, 1.0)],
                            [alpha(color, 0.0), alpha(color, 0.0), alpha(white, c1), alpha(white, c0)],
                            (0.0, 0.0, 0.1, 0.1),
                        );
                    }
                }
                b.flush();
            } else {
                // Shards raining down, or motes rising from healing ground.
                for i in 0..16u32 {
                    let h = crate::art::hash(i as i32, f.pos.x as i32);
                    let u = |n| crate::art::unit(h, n);
                    let phase = (t * (1.6 + u(1)) + u(2)).fract();
                    let a = u(3) * TAU;
                    let spot = s + vec2(a.cos(), a.sin()) * r * u(4).sqrt();
                    if f.heal > 0.0 {
                        draw_circle(spot.x, spot.y - phase * 60.0, 2.8 * (1.0 - phase) + 0.6, alpha(white, (1.0 - phase) * fade));
                    } else {
                        let p = spot + vec2(60.0, -260.0) * (1.0 - phase);
                        draw_triangle(p + vec2(-3.5, -20.0), p + vec2(6.5, -22.0), p, alpha(white, 0.9 * fade));
                        if phase > 0.9 {
                            glow(spot, 20.0, 13.0, alpha(color, 0.7 * fade));
                        }
                    }
                }
            }
        }
        if let Some(b) = &self.beam {
            let from = view.screen(hero) + vec2(0.0, -42.0) + vec2(b.dir.x, b.dir.y * 0.82) * 34.0;
            let to = view.screen(hero + b.dir * b.length) + vec2(0.0, -24.0);
            let side = (to - from).normalize_or_zero().perp();
            let beat = 1.0 + 0.18 * (t * 40.0).sin();
            let mut m = Batch::new(None);
            for (w, c0, c1) in [(24.0, color, color), (10.0, white, color), (4.0, WHITE, white)] {
                let (a, z) = (side * w * 0.5 * beat, side * w * beat);
                let (c0, c1) = (alpha(c0, 0.65), alpha(c1, 0.30));
                m.quad([from + a, to + z, to - z, from - a], [c0, c1, c1, c0], (0.0, 0.0, 0.1, 0.1));
            }
            m.flush();
            glow(from, 34.0 * beat, 34.0 * beat, alpha(white, 0.8));
            for i in 0..10 {
                let k = (t * 2.4 + i as f32 / 10.0).fract();
                let p = from.lerp(to, k) + side * (t * 22.0 + i as f32 * 2.1).sin() * 13.0;
                draw_circle(p.x, p.y, 2.6, alpha(WHITE, 1.0 - k));
            }
        }
    }

    pub fn lights(&self, lights: &mut Lights, color: Color, hero: Vec2) {
        for f in &self.fields {
            lights.add(f.pos, scale(color, 0.55), f.radius * 1.7);
        }
        if let Some(b) = &self.beam {
            for k in 1..4 {
                lights.add(hero + b.dir * (b.length * k as f32 / 4.0), scale(color, 0.6), 190.0);
            }
        }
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
