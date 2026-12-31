//! Skills as data: what each class can do, what the kinds of skill mean, and
//! the things they leave behind (minions, traps, storms, beams, shots).

use macroquad::prelude::*;

use crate::blows::Blow;
use crate::actors::{Cast, Foe, Stage};
use crate::art::{alpha, decal, draw_ellipse, draw_line, draw_triangle, glow, hash, mix, patch, ring, scale, stamp, unit, Piece};
use crate::art::{BEAM, CHIP, EMBER, GLOW, RUNE, SHADE, SLASH, SOLID, SPARK, STAR};
use crate::blows::{delay, tone, Strike, RUSH};
use crate::combat::turned;
use crate::dungeon::{Lights, View, SQUASH};
use crate::enemy::hurt_enemy;
use crate::evolve::Perk;
use crate::fx::{burst, streak, Decal, Effect, FloatText, Shape};
use crate::gait::{Gait, Pose};
use crate::game::{Game, TAU};
use crate::player::{Class, SWING};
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
    /// Everything near stands stock still; a Guardian is only slowed.
    Hush { radius: f32, secs: f32 },
    /// A wheel on a spot that drags monsters into its middle.
    Pull { radius: f32, secs: f32 },
    /// Lightning that leaps from one monster to the next, up to `jumps` of them.
    Chain { jumps: usize, reach: f32 },
    /// Blows that come down one after another on whoever is about the spot.
    Rain { count: u32, radius: f32 },
    /// Heals, then halves damage taken.
    Ward { heal: f32, secs: f32 },
}

impl Kind {
    /// Whether it matters where the skill is pointed.
    pub fn aimed(self) -> bool {
        match self {
            Kind::Dash { .. } | Kind::Slam { .. } | Kind::Fan { .. } | Kind::Beam { .. } | Kind::Trap { .. } | Kind::Pull { .. } | Kind::Chain { .. } | Kind::Rain { .. } => true,
            Kind::Storm { heal, .. } => heal == 0.0,
            _ => false,
        }
    }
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
        skill("Iron Gale", 8.0, 0.65, Whirl { radius: 140.0, secs: 2.5 }),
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
        skill("Raise Bones", 12.0, 0.46, Summon { count: 3, secs: 20.0 }),
        skill("Shade Slip", 5.0, 1.4, Dash { reach: 270.0, width: 75.0 }),
        skill("Shard Ring", 8.0, 1.1, Volley { shots: 10 }),
        skill("Rib Cage", 12.0, 0.85, Storm { radius: 150.0, secs: 3.0, heal: 0.0 }),
    ];
    static HUNTER: [SkillDef; 4] = [
        skill("Jaw Traps", 9.0, 1.9, Trap { count: 3, radius: 115.0 }),
        skill("Shadow Hop", 4.5, 1.4, Dash { reach: 300.0, width: 70.0 }),
        skill("Bolt Fan", 7.0, 1.0, Fan { shots: 7, spread: 0.9 }),
        skill("Night Barrage", 12.0, 0.70, Storm { radius: 160.0, secs: 3.0, heal: 0.0 }),
    ];
    static CRUSADER: [SkillDef; 4] = [
        skill("Holy Ground", 10.0, 0.55, Storm { radius: 165.0, secs: 4.0, heal: 1.2 }),
        skill("Lancer Rush", 5.5, 1.8, Dash { reach: 270.0, width: 85.0 }),
        skill("Judging Mauls", 8.0, 1.4, Volley { shots: 7 }),
        skill("Heaven Blade", 12.0, 3.8, Slam { radius: 160.0 }),
    ];
    static DRUID: [SkillDef; 4] = [
        skill("Briar Ring", 6.0, 2.1, Nova { radius: 180.0, slow: 3.0 }),
        skill("Stag Rush", 5.0, 1.8, Dash { reach: 285.0, width: 85.0 }),
        skill("Old Grove", 11.0, 0.55, Storm { radius: 165.0, secs: 4.0, heal: 1.2 }),
        skill("Root Quake", 12.0, 3.8, Slam { radius: 168.0 }),
    ];
    static SORCERESS: [SkillDef; 4] = [
        skill("Cinder Spray", 7.0, 1.0, Fan { shots: 7, spread: 0.9 }),
        skill("Ember Step", 4.5, 1.0, Dash { reach: 315.0, width: 60.0 }),
        skill("Furnace Breath", 9.0, 0.65, Beam { length: 510.0, secs: 2.0 }),
        skill("Falling Sun", 12.0, 4.0, Slam { radius: 165.0 }),
    ];
    static PALADIN: [SkillDef; 4] = [
        skill("Sunlit Aegis", 14.0, 0.0, Ward { heal: 20.0, secs: 4.0 }),
        skill("Dawn Charge", 5.5, 1.8, Dash { reach: 270.0, width: 85.0 }),
        skill("Morning Stars", 8.0, 1.4, Volley { shots: 7 }),
        skill("Zenith Hammer", 12.0, 3.8, Slam { radius: 160.0 }),
    ];
    static HEXER: [SkillDef; 4] = [
        skill("Bog Thralls", 12.0, 0.46, Summon { count: 3, secs: 20.0 }),
        skill("Mire Slip", 5.0, 1.4, Dash { reach: 270.0, width: 75.0 }),
        skill("Hex Burst", 6.5, 2.0, Nova { radius: 185.0, slow: 3.0 }),
        skill("Rot Cloud", 12.0, 0.85, Storm { radius: 155.0, secs: 3.0, heal: 0.0 }),
    ];
    static HUNTRESS: [SkillDef; 4] = [
        skill("Snare Spikes", 9.0, 1.9, Trap { count: 3, radius: 115.0 }),
        skill("Long Stride", 4.5, 1.4, Dash { reach: 300.0, width: 70.0 }),
        skill("Hawk Volley", 7.0, 1.0, Fan { shots: 7, spread: 0.9 }),
        skill("Javelin Rain", 12.0, 0.70, Storm { radius: 160.0, secs: 3.0, heal: 0.0 }),
    ];
    static ASSASSIN: [SkillDef; 4] = [
        skill("Trap Orbs", 9.0, 1.9, Trap { count: 3, radius: 115.0 }),
        skill("Veil Step", 3.8, 1.6, Dash { reach: 290.0, width: 78.0 }),
        skill("Blade Gyre", 8.0, 0.62, Whirl { radius: 135.0, secs: 2.5 }),
        skill("Shadowfall", 11.5, 3.8, Slam { radius: 158.0 }),
    ];
    // The four who are earned are Gods, and each has moves nobody else has.
    static MASK: [SkillDef; 4] = [
        skill("Finger to Lips", 10.0, 2.0, Hush { radius: 230.0, secs: 2.5 }),
        skill("Gilded Passage", 4.0, 1.7, Dash { reach: 310.0, width: 78.0 }),
        skill("Coins of Heaven", 10.0, 1.6, Rain { count: 7, radius: 75.0 }),
        skill("Daybreak Lance", 11.0, 0.75, Beam { length: 560.0, secs: 2.2 }),
    ];
    static DUCE: [SkillDef; 4] = [
        skill("Falling Anvils", 10.0, 2.1, Rain { count: 5, radius: 90.0 }),
        skill("Tongs Rush", 5.0, 1.9, Dash { reach: 280.0, width: 90.0 }),
        skill("Bellows Draw", 10.0, 0.5, Pull { radius: 220.0, secs: 2.0 }),
        skill("Tempered Skin", 13.5, 0.0, Ward { heal: 22.0, secs: 5.0 }),
    ];
    static DEA: [SkillDef; 4] = [
        skill("Forked Oath", 6.0, 2.0, Chain { jumps: 6, reach: 260.0 }),
        skill("Thunder Stride", 4.5, 1.2, Dash { reach: 330.0, width: 70.0 }),
        skill("Eye of the Storm", 11.0, 0.55, Pull { radius: 200.0, secs: 3.0 }),
        skill("Sky Splitter", 12.0, 1.5, Rain { count: 8, radius: 70.0 }),
    ];
    static FIGRE: [SkillDef; 4] = [
        skill("Spear of Nine Suns", 6.0, 1.1, Fan { shots: 9, spread: 1.1 }),
        skill("Wingfall", 5.0, 1.8, Dash { reach: 300.0, width: 90.0 }),
        skill("Mouth of the Rift", 11.0, 0.6, Pull { radius: 240.0, secs: 2.5 }),
        skill("Council of Stars", 12.0, 1.7, Rain { count: 9, radius: 80.0 }),
    ];
    match class {
        Class::Mask => &MASK,
        Class::Duce => &DUCE,
        Class::Druid => &DRUID,
        Class::Sorceress => &SORCERESS,
        Class::Paladin => &PALADIN,
        Class::Hexer => &HEXER,
        Class::Huntress => &HUNTRESS,
        Class::Assassin => &ASSASSIN,
        Class::Barbarian => &BARBARIAN,
        Class::Wizard => &WIZARD,
        Class::Dea => &DEA,
        Class::Monk => &MONK,
        Class::Necromancer => &NECROMANCER,
        Class::DemonHunter => &HUNTER,
        Class::Crusader => &CRUSADER,
        Class::Figre => &FIGRE,
    }
}

/// Seconds between the hits of whirls, storms and beams.
const TICK: f32 = 0.25;
/// Life, in hundredths of all of it, that a whirl drinks each time it cuts somebody. Those who fight in
/// the thick of it all have some way to stay there; for the ones who whirl, this is it.
const DRINK: f32 = 1.2;

pub struct Projectile {
    pub pos: Vec2,
    pub vel: Vec2,
    pub damage: f32,
    pub life: f32,
    pub color: Color,
    pub pierce: bool,
    /// Set once a piercing bolt has struck the boss, so it cannot strike it again.
    pub hit_boss: bool,
    /// How large it is; the great ones burst where they land.
    pub big: f32,
}

/// A raised skeleton.
pub struct Minion {
    pub pos: Vec2,
    gait: Gait,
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
    /// Whether it drags monsters into its middle.
    pull: bool,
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
    /// Heavy blows still on their way down.
    pub strikes: Vec<Strike>,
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
        self.feel.touch(20);
        let area = if self.player.has(Perk::WideReach) { 1.2 } else { 1.0 };
        let hit = self.player.damage() * def.mult;
        let crit = self.player.crit();
        let ppos = self.player.pos;
        let color = self.player.color();
        // Each kind of skill has a movement of its own.
        (self.player.blow, self.player.step) = match def.kind {
            Kind::Nova { .. } | Kind::Summon { .. } | Kind::Storm { .. } | Kind::Ward { .. } | Kind::Hush { .. } | Kind::Pull { .. } | Kind::Rain { .. } => (Blow::Great, 2),
            Kind::Volley { .. } => (Blow::Spin, 2),
            Kind::Fan { .. } => (Blow::Fan, 0),
            Kind::Dash { .. } | Kind::Beam { .. } | Kind::Chain { .. } => (Blow::Thrust, 1),
            Kind::Trap { .. } => (Blow::BackCut, 1),
            Kind::Slam { .. } | Kind::Whirl { .. } => (Blow::Smash, 2),
        };
        let long = if self.player.blow == Blow::Great { crate::player::SWING_HEAVY } else { SWING };
        self.player.swing_len = long;
        self.player.swing = long;
        let ahead = (target - ppos).normalize_or_zero();
        let ahead = if ahead == Vec2::ZERO { self.player.facing } else { ahead };
        // Its name goes to the foot of the screen, clear of the fight.
        self.called = (def.name, 1.1);
        let class = self.player.class;
        let spot = self.map.throw(ppos, ppos + (target - ppos).clamp_length_max(520.0));
        match def.kind {
            Kind::Nova { radius, slow } => {
                let radius = radius * area;
                self.sfx.push(if class == Class::Wizard { Sfx::Frost } else { Sfx::Nova });
                self.effects.push(Effect::new(if class == Class::Wizard { Shape::Frost { radius } } else { Shape::Gale { radius } }, ppos, color));
                burst(&mut self.particles, ppos, color, 36, 340.0);
                for e in self.enemies.iter_mut() {
                    if e.pos.distance(ppos) < radius + e.radius {
                        e.slow = e.slow.max(slow);
                        hurt_enemy(e, hit, crit, ppos, 260.0, &mut self.texts, &mut self.particles);
                        if class == Class::Monk {
                            e.launch(300.0);
                        }
                    }
                }
                self.smash(|at| at.distance(ppos) < radius + 15.0);
                self.feel.quake(6.0);
            }
            Kind::Dash { reach, width } => {
                let width = width * area;
                self.sfx.push(Sfx::Dash);
                let end = self.map.trace(ppos, ppos + ahead * reach, 18.0);
                self.player.pos = end;
                self.player.move_target = None;
                if class.kin() != Class::Wizard {
                    // The eye follows the hero across; only a wizard is simply there.
                    self.player.rush = (ppos, RUSH);
                    self.player.leap(RUSH, if class.kin() == Class::DemonHunter { 58.0 } else { 18.0 });
                }
                burst(&mut self.particles, ppos, color, 22, 200.0);
                self.effects.push(Effect::new(Shape::Rush { to: end, class }, ppos, color));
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
                // Not at once: up it goes, and then it comes down.
                let wait = delay(class);
                self.sfx.push(Sfx::Heavy);
                self.works.strikes.push(Strike { left: wait, spot, radius: radius * area, damage: hit, crit });
                if class.kin() != Class::Wizard {
                    self.player.leap(wait, 76.0);
                }
                self.player.step = 2;
                self.player.blow = Blow::Smash;
                self.player.swing_len = wait + 0.16;
                self.player.swing = wait + 0.16;
            }
            Kind::Whirl { radius, secs } => {
                let radius = radius * area;
                self.sfx.push(Sfx::Heavy);
                self.works.fields.push(Field { pos: ppos, radius, follows: true, pull: false, left: secs, tick: 0.0, heal: DRINK, mult: def.mult });
            }
            Kind::Storm { radius, secs, heal } => {
                let radius = radius * area;
                self.sfx.push(match class.kin() {
                    Class::Crusader => Sfx::Holy,
                    Class::Necromancer => Sfx::Blood,
                    Class::Wizard => Sfx::Frost,
                    _ => Sfx::Nova,
                });
                // Healing ground belongs under the hero, a storm on the monsters.
                let pos = if heal > 0.0 { ppos } else { spot };
                self.works.fields.push(Field { pos, radius, follows: false, pull: false, left: secs, tick: 0.0, heal, mult: def.mult });
            }
            Kind::Summon { count, secs } => {
                self.sfx.push(Sfx::Bones);
                self.sfx.push(Sfx::Soul);
                self.works.minions.clear();
                for i in 0..count {
                    let a = TAU * i as f32 / count as f32 + 0.5;
                    let pos = self.map.trace(ppos, ppos + vec2(a.cos(), a.sin()) * 62.0, 14.0);
                    burst(&mut self.particles, pos, color, 14, 170.0);
                    self.effects.push(Effect::new(Shape::Pillar, pos, color));
                    self.works.minions.push(Minion {
                        pos, gait: Gait::new(ahead, i as f32), attack_cd: 0.4, life: secs, mult: def.mult,
                    });
                }
            }
            Kind::Trap { count, radius } => {
                let radius = radius * area;
                self.sfx.push(Sfx::Equip);
                for i in 0..count {
                    let a = (i as f32 - (count as f32 - 1.0) / 2.0) * 0.8;
                    let pos = self.map.trace(ppos, ppos + turned(ahead, a) * 95.0, 14.0);
                    self.works.traps.push(Trap { pos, radius, arming: 0.35, life: 14.0, mult: def.mult });
                }
            }
            Kind::Beam { length, secs } => {
                self.sfx.push(Sfx::Holy);
                self.works.beam = Some(Beam { dir: ahead, length, left: secs, tick: 0.0, mult: def.mult });
            }
            Kind::Hush { radius, secs } => {
                let radius = radius * area;
                self.sfx.push(Sfx::Frost);
                self.effects.push(Effect::new(Shape::Nova { radius }, ppos, color));
                self.effects.push(Effect::new(Shape::Pillar, ppos, color));
                for e in self.enemies.iter_mut().filter(|e| e.pos.distance(ppos) < radius + e.radius) {
                    hurt_enemy(e, hit, crit, ppos, 20.0, &mut self.texts, &mut self.particles);
                    if e.boss {
                        e.slow = e.slow.max(secs);
                    } else {
                        e.stagger = e.stagger.max(secs);
                    }
                }
                self.smash(|at| at.distance(ppos) < radius);
            }
            Kind::Pull { radius, secs } => {
                self.sfx.push(Sfx::Heavy);
                self.works.fields.push(Field { pos: spot, radius: radius * area, follows: false, pull: true, left: secs, tick: 0.0, heal: 0.0, mult: def.mult });
            }
            Kind::Chain { jumps, reach } => {
                self.sfx.push(Sfx::Bolt);
                let (mut from, mut struck) = (ppos, Vec::new());
                let mut seek = spot;
                for _ in 0..jumps {
                    // The first is the one nearest to where it was pointed, and each after it the nearest to the last.
                    let next = self.enemies.iter().enumerate()
                        .filter(|(i, e)| !struck.contains(i) && e.pos.distance(from) < if struck.is_empty() { 560.0 } else { reach * area } + e.radius)
                        .min_by(|a, b| a.1.pos.distance(seek).total_cmp(&b.1.pos.distance(seek)))
                        .map(|(i, e)| (i, e.pos));
                    let Some((i, at)) = next else { break };
                    self.effects.push(Effect::new(Shape::Bolt { to: at }, from, color));
                    hurt_enemy(&mut self.enemies[i], hit, crit, from, 60.0, &mut self.texts, &mut self.particles);
                    struck.push(i);
                    (from, seek) = (at, at);
                }
                if struck.is_empty() {
                    self.effects.push(Effect::new(Shape::Bolt { to: spot }, ppos, color));
                }
            }
            Kind::Rain { count, radius } => {
                self.sfx.push(Sfx::Heavy);
                // Onto the monsters about the spot, each in turn; with none there, all round it.
                let prey: Vec<Vec2> = self.enemies.iter().map(|e| e.pos).filter(|p| p.distance(spot) < 320.0).collect();
                for i in 0..count {
                    let at = if prey.is_empty() {
                        let a = TAU * i as f32 / count as f32;
                        spot + vec2(a.cos(), a.sin()) * (60.0 + 120.0 * self.rng.range(0.0, 1.0))
                    } else {
                        prey[i as usize % prey.len()] + vec2(self.rng.range(-30.0, 30.0), self.rng.range(-30.0, 30.0))
                    };
                    let wait = delay(class) + i as f32 * 0.11;
                    self.works.strikes.push(Strike { left: wait, spot: at, radius: radius * area, damage: hit, crit });
                }
            }
            Kind::Ward { heal, secs } => {
                self.sfx.push(Sfx::Bless);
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
            big: 1.0,
        });
    }

    /// A heavy blow reaches the floor.
    fn land(&mut self, s: &Strike) {
        let class = self.player.class;
        let c = tone(class, self.player.color());
        self.sfx.push(Sfx::Slam);
        self.effects.push(Effect::new(Shape::Crash { radius: s.radius, class }, s.spot, c));
        self.add_decal(Decal { pos: s.spot, size: 58.0, color: Color::new(0.10, 0.05, 0.03, 0.75), age: 0.0 });
        burst(&mut self.particles, s.spot, c, 44, 380.0);
        for e in self.enemies.iter_mut() {
            if e.pos.distance(s.spot) < s.radius + e.radius {
                hurt_enemy(e, s.damage, s.crit, s.spot, 200.0, &mut self.texts, &mut self.particles);
                e.launch(340.0);
            }
        }
        self.smash(|at| at.distance(s.spot) < s.radius + 15.0);
        self.feel.stop(0.08);
        self.feel.quake(13.0);
    }

    /// Moves and applies everything skills have left in the world.
    pub fn update_works(&mut self, dt: f32) {
        let mut works = std::mem::take(&mut self.works);
        let damage = self.player.damage();
        let crit = self.player.crit();
        let ppos = self.player.pos;
        let color = self.player.color();

        for s in works.strikes.iter_mut() {
            s.left -= dt;
            if s.left <= 0.0 {
                self.land(s);
            }
        }
        works.strikes.retain(|s| s.left > 0.0);

        for f in works.fields.iter_mut() {
            f.left -= dt;
            f.tick -= dt;
            if f.follows {
                f.pos = ppos;
                // The hero keeps chopping, arm after arm, for as long as the spin lasts.
                let beat = f.left.max(0.0) * 2.4;
                self.player.step = (beat as u32 % 3) as u8;
                self.player.blow = Blow::Spin;
                self.player.swing_len = SWING;
                self.player.swing = SWING * (0.84 - 0.60 * beat.fract());
            }
            if f.pull {
                for e in self.enemies.iter_mut().filter(|e| !e.boss && e.pos.distance(f.pos) < f.radius + e.radius) {
                    let to = f.pos - e.pos;
                    let step = (260.0 * dt).min((to.length() - 20.0).max(0.0));
                    e.pos = self.map.slide(e.pos + to.normalize_or_zero() * step, e.radius);
                }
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
                if f.heal > 0.0 && ppos.distance(f.pos) < f.radius && (struck || !f.follows) {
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
            self.player.swing_len = SWING;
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
                self.effects.push(Effect::new(Shape::Blast { radius: t.radius * 0.8 }, t.pos, color));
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
            let moving = to.length() > gap;
            let (from, mut look) = (m.pos, to);
            if moving {
                // Round corners they follow the way to the hero, which leads to the fight as well.
                let step = if self.map.walkable(m.pos, goal, 12.0) { goal } else { self.map.follow(&self.flow, m.pos, 14.0).unwrap_or(goal) };
                let way = (step - m.pos).normalize_or_zero();
                m.pos += (way + crowd * 0.6) * speed * dt;
                look = way;
            }
            m.pos = self.map.slide(m.pos, 14.0);
            m.gait.tick(look, (m.pos - from) / dt.max(0.001), speed, 92.0, false, dt);
            if let (false, true, Some(e)) = (moving, m.attack_cd <= 0.0, prey) {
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
    pub const SIZE: f32 = 23.0;

    pub fn pose(&self, time: f32) -> Pose {
        let since = 0.8 - self.attack_cd;
        Pose { swing: if self.attack_cd > 0.0 && since < 0.35 { (since / 0.35).max(0.01) } else { 0.0 }, ..self.gait.pose(time) }
    }

    pub fn draw(&self, stage: &mut Stage, cast: &Cast, view: &View, lights: &Lights, time: f32) {
        let feet = view.screen(self.pos) + vec2(0.0, 12.0);
        let fade = self.life.min(1.0);
        stage.hand = lights.lit(WHITE, self.pos);
        stage.monster(cast, Foe::Skeleton, feet, Self::SIZE, Color::new(0.42, 1.0, 0.62, fade), 0.0, self.pose(time));
    }

    /// The green fire they stand in, under the figures.
    pub fn draw_floor(&self, view: &View) {
        let feet = view.screen(self.pos) + vec2(0.0, 12.0);
        let fade = self.life.min(1.0);
        stamp(SHADE, feet, vec2(24.0, 11.0), 0.0, Color::new(1.0, 1.0, 1.0, 0.5 * fade), 0.0, 0.0);
        decal(RUNE, feet, vec2(34.0, 34.0), view.time, Color::new(0.25, 1.0, 0.45, 0.6 * fade), 1.0, 0.3);
    }
}

/// A band of light along an ellipse, from angle to angle, brightest at its leading end.
#[allow(clippy::too_many_arguments)]
fn sweep(mid: Vec2, r: Vec2, from: f32, to: f32, inner: f32, c: Color, k: f32) {
    const STEPS: usize = 9;
    let at = |a: f32, k: f32| mid + vec2(a.cos(), a.sin()) * r * k;
    let long = BEAM.2 / STEPS as f32;
    for i in 0..STEPS {
        let f = |n: usize| n as f32 / STEPS as f32;
        let (a0, a1) = (from + (to - from) * f(i), from + (to - from) * f(i + 1));
        let (e0, e1) = (k * f(i), k * f(i + 1));
        patch(Piece(BEAM.0 + i as f32 * long, BEAM.1, long, BEAM.3), [at(a0, 1.08), at(a1, 1.08), at(a1, inner), at(a0, inner)],
            [alpha(c, e0), alpha(c, e1), alpha(c, e1), alpha(c, e0)], 1.0, 1.0);
        patch(SOLID, [at(a0, 0.96), at(a1, 0.96), at(a1, 0.35), at(a0, 0.35)], [alpha(c, e0 * 0.14), alpha(c, e1 * 0.14), alpha(c, 0.0), alpha(c, 0.0)], 1.0, 0.0);
    }
}

impl Works {
    /// Traps and storms, which lie on the floor under the figures.
    pub fn draw_floor(&self, view: &View, color: Color) {
        let t = view.time;
        for m in &self.minions {
            m.draw_floor(view);
        }
        for trap in &self.traps {
            let s = view.screen(trap.pos);
            let set = 1.0 - trap.arming / 0.35;
            let steel = Color::new(0.62, 0.62, 0.70, 1.0);
            stamp(SHADE, s + vec2(0.0, 3.0), vec2(34.0, 22.0), 0.0, alpha(WHITE, 0.7), 0.0, 0.0);
            draw_ellipse(s.x, s.y, 21.0, 14.0, 0.0, scale(steel, 0.5));
            draw_ellipse(s.x, s.y, 16.0, 10.0, 0.0, Color::new(0.08, 0.06, 0.09, 1.0));
            for i in 0..10 {
                let a = i as f32 / 10.0 * TAU;
                let out = s + vec2(a.cos() * 20.0, a.sin() * 13.0);
                let tip = out + vec2(-a.cos() * 7.0, -a.sin() * 4.0 - 9.0 * set);
                draw_triangle(out + vec2(-2.8, 0.0), out + vec2(2.8, 0.0), tip, steel);
            }
            decal(RUNE, s, vec2(1.0, 1.0) * trap.radius * 0.55, t * 0.8, alpha(color, 0.35 * set), 1.0, 0.0);
            glow(s, 22.0, 16.0, alpha(color, set * (0.55 + 0.3 * (t * 6.0).sin())));
        }
        for f in &self.fields {
            let s = view.screen(f.pos);
            let r = vec2(f.radius, f.radius * SQUASH);
            let fade = (f.left * 3.0).min(1.0);
            // A spin that goes round with the hero is kept faint, so that the hero is seen in it.
            let soft = if f.follows { 0.4 } else { 1.0 };
            decal(GLOW, s, vec2(1.0, 1.0) * f.radius * 1.35, 0.0, alpha(color, 0.26 * soft * fade), 1.0, 0.0);
            decal(RUNE, s, vec2(1.0, 1.0) * f.radius, t * 0.7, alpha(color, 0.70 * soft * fade), 1.0, 0.25 * soft);
            ring(s, r * 0.97, r * 1.02, alpha(mix(color, WHITE, 0.5), 0.8 * fade), alpha(color, 0.1 * fade));
        }
    }

    /// Blades, falling shards and the beam, over the figures.
    pub fn draw_air(&self, view: &View, color: Color, hero: Vec2, class: Class) {
        let t = view.time;
        for f in &self.fields {
            let s = view.screen(f.pos);
            let r = vec2(f.radius, f.radius * SQUASH);
            let fade = (f.left * 3.0).min(1.0);
            if f.follows {
                // Three trailing arcs of steel going round.
                for arm in 0..3 {
                    let lead = t * 13.0 + arm as f32 * TAU / 3.0;
                    sweep(s - vec2(0.0, 22.0), r, lead - 1.3, lead, 0.78, color, fade * 0.6);
                }
                continue;
            }
            if f.pull {
                // Three arms wound inward.
                for arm in 0..3 {
                    for k in 0..14 {
                        let near = 1.0 - (k as f32 / 14.0 + t * 0.9).fract();
                        let a = arm as f32 * TAU / 3.0 + near * 4.5 - t * 3.0;
                        let p = s + vec2(a.cos(), a.sin()) * r * near;
                        stamp(EMBER, p, vec2(11.0, 11.0) * (0.4 + near), 0.0, alpha(color, fade), 1.0, 1.0);
                    }
                }
                glow(s, 46.0, 30.0, alpha(color, 0.9 * fade));
                continue;
            }
            if class.kin() == Class::Necromancer {
                crate::blows::ribs(view, f.pos, f.radius, fade * ((3.0 - f.left) * 6.0).clamp(0.05, 1.0), t, color);
                continue;
            }
            // Shards raining down, or motes rising from healing ground.
            for i in 0..18u32 {
                let h = hash(i as i32, f.pos.x as i32);
                let u = |n| unit(h, n);
                let phase = (t * (1.6 + u(1)) + u(2)).fract();
                let a = u(3) * TAU;
                let spot = s + vec2(a.cos(), a.sin()) * r * u(4).sqrt();
                if f.heal > 0.0 {
                    stamp(EMBER, spot - vec2(0.0, phase * 74.0), vec2(9.0, 9.0) * (1.1 - phase), 0.0, alpha(color, (1.0 - phase) * fade), 1.0, 1.0);
                } else {
                    let p = spot + vec2(74.0, -300.0) * (1.0 - phase);
                    streak(p + vec2(20.0, -80.0), p, 9.0, color, 0.9 * fade);
                    stamp(STAR, p, vec2(9.0, 9.0), 0.0, alpha(color, fade), 1.0, 1.0);
                    if phase > 0.88 {
                        glow(spot, 34.0, 22.0, alpha(color, 0.9 * fade));
                    }
                }
            }
        }
        if let Some(b) = &self.beam {
            let from = view.screen(hero) + vec2(0.0, -44.0) + vec2(b.dir.x, b.dir.y * SQUASH) * 34.0;
            let to = view.screen(hero + b.dir * b.length) + vec2(0.0, -26.0);
            let side = (to - from).normalize_or_zero().perp();
            let beat = 1.0 + 0.16 * (t * 40.0).sin();
            for (w, k) in [(64.0, 0.55), (30.0, 1.0)] {
                let (a, z) = (side * w * 0.6 * beat, side * w * beat);
                patch(BEAM, [from + a, to + z, to - z, from - a], [alpha(color, k), alpha(color, k * 0.7), alpha(color, k * 0.7), alpha(color, k)], 1.0, 1.0);
            }
            stamp(STAR, from, vec2(58.0, 58.0) * beat, t * 5.0, alpha(color, 0.9), 1.0, 1.0);
            glow(from, 60.0 * beat, 60.0 * beat, alpha(color, 0.8));
            glow(to, 80.0 * beat, 64.0 * beat, alpha(color, 0.8));
            for i in 0..12 {
                let k = (t * 2.4 + i as f32 / 12.0).fract();
                let p = from.lerp(to, k) + side * (t * 22.0 + i as f32 * 2.1).sin() * 17.0;
                stamp(EMBER, p, vec2(8.0, 8.0), 0.0, alpha(color, 1.0 - k), 1.0, 1.0);
            }
        }
    }

    pub fn lights(&self, lights: &mut Lights, color: Color, hero: Vec2) {
        let bright = |k: f32| Color::new(color.r * k, color.g * k, color.b * k, 1.0);
        for f in &self.fields {
            lights.add(f.pos, bright(if f.follows { 0.35 } else { 0.55 }), f.radius * 1.9);
        }
        if let Some(b) = &self.beam {
            for k in 1..4 {
                lights.add(hero + b.dir * (b.length * k as f32 / 4.0), bright(0.6), 230.0);
            }
        }
    }
}

impl Projectile {
    /// Each hero's shots look like their own weapon or magic.
    pub fn draw(&self, class: Class, view: &View) {
        let ground = view.screen(self.pos);
        let s = ground + vec2(0.0, -28.0);
        if self.big > 1.5 {
            let c = self.color;
            glow(s, 80.0, 80.0, alpha(c, 0.9));
            stamp(RUNE, s, vec2(46.0, 46.0), view.time * 5.0, alpha(c, 0.9), 1.0, 0.8);
            stamp(EMBER, s, vec2(30.0, 30.0), 0.0, alpha(WHITE, 0.9), 1.0, 1.0);
        }
        let d = vec2(self.vel.x, self.vel.y * SQUASH).normalize_or_zero();
        let n = d.perp();
        let c = self.color;
        let t = view.time;
        let spin = t * 17.0;
        let face = d.y.atan2(d.x);
        stamp(SHADE, ground + vec2(0.0, 6.0), vec2(15.0, 7.0), 0.0, alpha(WHITE, 0.45), 0.0, 0.0);
        streak(s - d * 86.0, s, 13.0, c, 0.9);
        match class.kin() {
            Class::Wizard => {
                glow(s, 44.0, 44.0, alpha(c, 0.9));
                stamp(STAR, s, vec2(34.0, 34.0), spin * 0.3, alpha(c, 1.0), 1.0, 1.0);
                for k in 0..3 {
                    let a = spin * 0.6 + k as f32 * TAU / 3.0;
                    stamp(EMBER, s + vec2(a.cos(), a.sin()) * 14.0, vec2(6.0, 6.0), 0.0, alpha(c, 1.0), 1.0, 1.0);
                }
            }
            Class::Necromancer => {
                glow(s, 42.0, 42.0, Color::new(0.25, 1.0, 0.45, 0.75));
                stamp(CHIP, s - d * 16.0, vec2(15.0, 15.0), spin, Color::new(0.90, 0.95, 0.78, 1.0), 0.0, 0.0);
                let bone = Color::new(0.93, 0.92, 0.78, 1.0);
                draw_triangle(s + d * 24.0, s + n * 6.0, s - n * 6.0, bone);
                draw_triangle(s - d * 14.0, s + n * 6.0, s - n * 6.0, scale(bone, 0.72));
                for k in 0..3 {
                    let p = s - d * (k as f32 * 7.0);
                    draw_line(p.x + n.x * 7.0, p.y + n.y * 7.0, p.x - n.x * 7.0, p.y - n.y * 7.0, 1.6, bone);
                }
            }
            Class::DemonHunter => {
                glow(s + d * 14.0, 32.0, 32.0, alpha(c, 0.8));
                stamp(SPARK, s, vec2(46.0, 12.0), face, alpha(c, 1.0), 1.0, 1.0);
                let (a, z) = (s - d * 17.0, s + d * 14.0);
                draw_line(a.x, a.y, z.x, z.y, 3.5, Color::new(0.88, 0.76, 0.96, 1.0));
                draw_triangle(z + d * 11.0, z + n * 6.0, z - n * 6.0, WHITE);
                draw_triangle(a + d * 8.0, a + n * 7.0, a, c);
                draw_triangle(a + d * 8.0, a - n * 7.0, a, c);
            }
            Class::Barbarian | Class::Crusader => {
                glow(s, 40.0, 40.0, alpha(c, 0.7));
                let q = vec2(spin.cos(), spin.sin());
                let m = q.perp();
                let (a, z) = (s - q * 14.0, s + q * 12.0);
                draw_line(a.x, a.y, z.x, z.y, 5.0, Color::new(0.45, 0.27, 0.15, 1.0));
                let steel = Color::new(0.80, 0.84, 0.94, 1.0);
                if class.kin() == Class::Barbarian {
                    draw_triangle(z, z + m * 14.0 + q * 7.0, z + m * 12.0 - q * 9.0, steel);
                    draw_triangle(z, z - m * 6.0 + q * 3.0, z - m * 6.0 - q * 4.0, scale(steel, 0.7));
                } else {
                    let (u, v) = (q * 6.0, m * 12.0);
                    draw_triangle(z - u - v, z + u - v, z + u + v, mix(c, steel, 0.35));
                    draw_triangle(z - u - v, z + u + v, z - u + v, mix(c, steel, 0.35));
                }
            }
            Class::Monk => {
                glow(s, 42.0, 42.0, alpha(c, 0.8));
                stamp(SLASH, s - d * 10.0, vec2(38.0, 26.0), face + std::f32::consts::FRAC_PI_2, alpha(c, 1.0), 1.0, 1.0);
                stamp(SLASH, s - d * 22.0, vec2(30.0, 20.0), face + std::f32::consts::FRAC_PI_2, alpha(c, 0.6), 1.0, 0.6);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much life a hero at half of it has after a whole whirl, with somebody to cut or nobody.
    fn whirled(class: Class, company: bool) -> f32 {
        let mut g = Game::new(class);
        let slot = skills(class).iter().position(|s| matches!(s.kind, Kind::Whirl { .. })).unwrap();
        g.enemies.clear();
        if company {
            let i = g.spawn_at(g.player.pos + vec2(60.0, 0.0), true, false, 0);
            (g.enemies[i].hp, g.enemies[i].max_hp) = (1e9, 1e9);
        }
        g.player.hp = g.player.max_hp * 0.5;
        let at = g.player.pos;
        g.cast_skill(slot, at);
        for _ in 0..200 {
            g.update_works(1.0 / 60.0);
            for e in g.enemies.iter_mut() {
                e.pos = g.player.pos + vec2(60.0, 0.0);
            }
        }
        g.player.hp / g.player.max_hp
    }

    #[test]
    fn a_whirl_gives_back_life_only_while_it_cuts() {
        for class in [Class::Barbarian, Class::Assassin] {
            assert!((whirled(class, false) - 0.5).abs() < 1e-4);
            let after = whirled(class, true);
            assert!((0.60..0.64).contains(&after), "{after}");
        }
    }
}
