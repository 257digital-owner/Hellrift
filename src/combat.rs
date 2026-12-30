//! Hack and slash: the three-hit combo, what hits and deaths feel like,
//! monsters shoving each other, and smashing props.

use macroquad::prelude::*;

use crate::actors::Foe;
use crate::blows::{combo, Blow};
use crate::enemy::hurt_enemy;
use crate::evolve::Perk;
use crate::fx::{burst, FloatText, Corpse, Decal, Effect, Gib, Shape};
use crate::boons::Blessing;
use crate::enemy::Affix;
use crate::foes::Danger;
use crate::game::{Game, TAU};
use crate::loot::Orb;
use crate::props::PropKind;
use crate::player::{Class, SWING, SWING_HEAVY, class_def};
use crate::skills::Projectile;
use crate::sound::Sfx;
use crate::stones::Stone;

/// How long after a swing the next one still counts as part of the combo.
pub const COMBO_GRACE: f32 = 0.5;

/// How far into its swing a blow lands: when the weapon gets there, not when the button is pressed.
pub const CONTACT: f32 = 0.28;

/// A blow struck but not yet landed.
#[derive(Clone, Copy)]
pub struct Pending {
    wait: f32,
    total: f32,
    aim: Vec2,
    blow: Blow,
    step: u8,
    nearest: Option<f32>,
    dmg: f32,
    crit: f32,
    /// How far the hero still steps in to reach.
    stride: f32,
    /// Where a Fatal Blow comes down.
    fatal: Option<Vec2>,
}

impl Pending {
    pub fn fatal(wait: f32, aim: Vec2, at: Vec2, dmg: f32, stride: f32) -> Self {
        Self { wait, total: wait, aim, blow: Blow::Smash, step: 2, nearest: None, dmg, crit: 1.0, stride, fatal: Some(at) }
    }
}

/// Screen shake, hit-stop and the other things that only affect how it feels.
/// Hit-stop is the one that touches play: it slows the whole game briefly.
#[derive(Default)]
pub struct Feel {
    hitstop: f32,
    hitstop_rest: f32,
    pub shake: f32,
    /// Real seconds, unaffected by hit-stop.
    clock: f32,
    pub hurt: f32,
    pub streak: u32,
    pub streak_left: f32,
    /// Real seconds of slow motion left after a perfect dodge.
    pub crawl: f32,
    /// How hard the phone or the controller is to shake just now, in milliseconds.
    pub felt: u32,
}

impl Feel {
    /// Lets the player feel something in their hands.
    pub fn touch(&mut self, millis: u32) {
        self.felt = self.felt.max(millis);
    }
    /// Advances by a real frame and returns how much game time passes.
    pub fn tick(&mut self, dt: f32) -> f32 {
        self.clock += dt;
        self.hitstop_rest = (self.hitstop_rest - dt).max(0.0);
        self.shake *= (1.0 - dt * 11.0).max(0.0);
        self.hurt = (self.hurt - dt * 2.5).max(0.0);
        self.streak_left = (self.streak_left - dt).max(0.0);
        if self.streak_left == 0.0 {
            self.streak = 0;
        }
        self.crawl = (self.crawl - dt).max(0.0);
        if self.hitstop > 0.0 {
            self.hitstop -= dt;
            dt * 0.12
        } else if self.crawl > 0.0 {
            dt * 0.35
        } else {
            dt
        }
    }
    /// Slow motion for a moment. Rests between uses so it cannot chain forever.
    pub fn stop(&mut self, secs: f32) {
        if self.hitstop_rest <= 0.0 {
            self.hitstop = secs;
            self.hitstop_rest = secs + 0.22;
        }
    }
    pub fn slow(&mut self, secs: f32) {
        self.crawl = self.crawl.max(secs);
    }
    pub fn quake(&mut self, pixels: f32) {
        self.shake = self.shake.max(pixels);
    }
    /// How far the camera is knocked off centre right now.
    pub fn offset(&self) -> Vec2 {
        vec2((self.clock * 83.0).sin(), (self.clock * 101.0).cos()) * self.shake
    }
}

pub fn turned(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

impl Game {
    /// One swing or shot of the combo: two quick ones, then a heavy finisher.
    /// `nearest` is the distance to the closest monster worth stepping towards.
    pub fn primary_attack(&mut self, aim: Vec2, nearest: Option<f32>) {
        let def = class_def(self.player.class);
        let haste = 1.25;
        let rate = def.attacks_per_sec * haste * if self.player.ult_timer > 0.0 { 1.7 } else { 1.0 };
        let step = if self.player.combo_timer > 0.0 { self.player.combo } else { 0 };
        let finisher = step == 2;
        let blow = combo(self.player.class)[step as usize];
        self.player.attack_cd = if finisher { 1.35 } else { 1.0 } / rate;
        self.player.combo = (step + 1) % 3;
        self.player.combo_timer = self.player.attack_cd + COMBO_GRACE;
        self.player.step = step;
        // Never longer than the wait for the next one, so each blow is seen whole.
        self.player.swing_len = if finisher { SWING_HEAVY } else { SWING }.min(self.player.attack_cd * 0.95);
        self.player.swing = self.player.swing_len;
        self.player.blow = blow;
        self.player.charge_ult(3.0);
        let dmg = self.player.damage();
        // The first blow after a perfect dodge always strikes true.
        let crit = if self.player.sure_crit > 0.0 { 1.0 } else { self.player.crit() };
        self.player.sure_crit = 0.0;
        self.sfx.push(match (self.player.class.kin(), finisher) {
            (Class::Wizard, _) => Sfx::Orb,
            (Class::Necromancer, _) => Sfx::Soul,
            (Class::DemonHunter, true) => Sfx::Volley,
            (Class::DemonHunter, false) => Sfx::Arrow,
            (Class::Monk, false) => Sfx::Claw,
            (Class::Crusader, false) => Sfx::Flail,
            (Class::Barbarian, false) => Sfx::Swing,
            (_, true) => Sfx::Heavy,
            (_, false) => Sfx::Swing,
        });

        // Step into the swing to close a gap, unless the player is walking.
        let reach = def.range * if finisher { 1.35 } else { 1.1 };
        let stride = match nearest.filter(|&d| def.melee && !self.player.moving && d > 60.0 && d < reach + 60.0) {
            Some(d) => (d - 60.0).min(if finisher { 36.0 } else { 20.0 }),
            None => 0.0,
        };
        let wait = self.player.swing_len * CONTACT;
        self.pending = Some(Pending { wait, total: wait, aim, blow, step, nearest, dmg, crit, stride, fatal: None });
    }

    /// Carries a blow on to where it lands: the step in first, then the hit.
    pub fn follow_through(&mut self, dt: f32) {
        let Some(mut p) = self.pending else { return };
        let share = dt.min(p.wait) / p.total.max(0.001);
        if p.stride > 0.0 {
            self.player.pos = self.map.trace(self.player.pos, self.player.pos + p.aim * p.stride * share, 18.0);
        }
        p.wait -= dt;
        self.pending = Some(p);
        if p.wait <= 0.0 {
            self.pending = None;
            self.land_blow(p);
        }
    }

    /// The moment the weapon arrives, or the shot leaves.
    pub fn land_blow(&mut self, p: Pending) {
        if let Some(at) = p.fatal {
            return self.land_fatal(at, p.dmg);
        }
        let Pending { aim, blow, step, nearest, dmg, crit, .. } = p;
        let def = class_def(self.player.class);
        let finisher = step == 2;
        self.boon_attack(aim);
        if let (Some(power), true) = (self.player.stone(Stone::Cinderheart), finisher) {
            let far = nearest.unwrap_or(95.0).clamp(60.0, def.range);
            let at = self.map.throw(self.player.pos, self.player.pos + aim * far);
            self.blast(at, 110.0, dmg * power / 100.0, Stone::Cinderheart.color());
        }

        if !def.melee {
            // Two at once hurt as much as one between them, and a little more if both land.
            let (spread, mult, big): (&[f32], f32, f32) = match blow {
                Blow::Twin => (&[-0.055, 0.055], 0.58, 0.85),
                Blow::Fan => (&[-0.17, 0.0, 0.17], 0.9, 1.0),
                Blow::Great => (&[0.0], 1.7, 2.1),
                _ => (&[0.0], 1.0, 1.0),
            };
            for &angle in spread {
                let dir = turned(aim, angle);
                self.projectiles.push(Projectile {
                    pos: self.player.pos + dir * 24.0,
                    vel: dir * if blow == Blow::Great { 600.0 } else { 680.0 },
                    damage: dmg * mult * if crit >= 1.0 { 2.0 } else { 1.0 },
                    life: def.range / 680.0 + 0.15,
                    color: self.player.color(),
                    pierce: false,
                    hit_boss: false,
                    big,
                });
            }
            return;
        }

        let reach = def.range * if finisher { 1.35 } else { 1.1 };
        let ppos = self.player.pos;
        let shape = match blow {
            Blow::Thrust => Shape::Thrust { dir: aim, reach },
            Blow::Smash => Shape::Smash { dir: aim, reach },
            Blow::Spin => Shape::Spin { dir: aim, reach },
            _ => Shape::Swing { dir: aim, reach, step },
        };
        self.effects.push(Effect::new(shape, ppos, self.player.trail_color()));
        match blow {
            Blow::Smash => self.player.leap(self.player.swing_len * 0.55, 14.0),
            Blow::Spin => self.player.leap(self.player.swing_len, 10.0),
            _ => {}
        }
        burst(&mut self.particles, ppos + aim * 55.0, self.player.color(), if finisher { 16 } else { 5 }, 220.0);

        let mut hits = 0;
        for e in self.enemies.iter_mut() {
            if blow.lands(ppos, aim, reach, e.pos, e.radius) {
                let (mult, knock) = match blow {
                    Blow::Smash | Blow::Spin => (1.8, 260.0),
                    Blow::Thrust => (1.05, 300.0),
                    _ => (1.0, 150.0),
                };
                let color = self.player.color();
                hurt_enemy(e, dmg * mult, crit, ppos, knock, &mut self.texts, &mut self.particles);
                if !e.boss && !e.elite {
                    e.stagger = e.stagger.max(if finisher { 0.45 } else { 0.12 });
                }
                if finisher {
                    e.launch(265.0);
                    if e.air > 0.0 {
                        self.effects.push(Effect::new(Shape::Toss, e.pos, color));
                    }
                }
                self.effects.push(Effect::new(Shape::Impact { heavy: finisher }, e.pos, color));
                hits += 1;
            }
        }
        if hits > 0 {
            self.sfx.push(if finisher { Sfx::Crunch } else { Sfx::Hit });
            self.boon_hit(ppos + aim * 40.0);
        }
        self.smash(|at| {
            blow.lands(ppos, aim, reach, at, 18.0)
        });
        if finisher && self.player.has(Perk::Shockwave) {
            for e in self.enemies.iter_mut().filter(|e| e.pos.distance(ppos) < 150.0 + e.radius) {
                hurt_enemy(e, dmg * 0.6, crit, ppos, 120.0, &mut self.texts, &mut self.particles);
            }
            self.effects.push(Effect::new(Shape::Nova { radius: 150.0 }, ppos, self.player.color()));
        }
        if finisher {
            if hits > 0 {
                self.feel.stop(0.07);
                self.feel.quake(8.0);
            }
        } else if hits >= 3 {
            self.feel.quake(3.0);
        }
    }

    /// Removes the dead and pays out XP, loot, orbs and plenty of mess.
    pub fn reap(&mut self) {
        let dead: Vec<crate::enemy::Enemy> = self
            .enemies
            .extract_if(.., |e| e.hp <= 0.0)
            .collect();
        for e in dead {
            self.fatal.landed += u32::from(e.struck.0);
            if e.struck.0 {
                self.feel.touch(if e.boss { 120 } else if e.elite { 55 } else { 30 });
            }
            let (pos, elite, boss, knock, kind, radius) = (e.pos, e.elite, e.boss, e.knockback, e.kind, e.radius);
            self.pay_toll(e.worth(), boss);
            self.tale_kill(&e);
            self.boon_kill(pos);
            if e.thief.is_some() {
                self.spill(pos, 60 + 22 * self.wave, 26);
                self.drop_loot(pos, true, false, e.peril);
                self.banner = "THE THIEF IS CAUGHT!".to_owned();
                self.banner_timer = 2.0;
                self.sfx.push(Sfx::Legendary);
            }
            if e.is(Affix::Molten) {
                let worst = self.player.max_hp * 0.18;
                self.dangers.push(Danger { pos, to: None, radius: 120.0, age: 0.0, delay: 1.0, damage: (e.damage * 1.8).min(worst), bolt: false, tint: None, venom: false });
            }
            if e.is(Affix::Teeming) {
                let from = self.spawn_group(pos, 4, false, crate::enemy::LONE);
                for i in &mut self.enemies[from..] {
                    i.kind = Foe::Imp;
                    i.radius = 16.0;
                    i.hp *= 0.6;
                }
            }
            self.kills += 1;
            self.feel.streak += 1;
            self.feel.streak_left = 2.5;
            self.bleed(pos, knock, kind, radius);
            self.sfx.push(match kind {
                _ if boss => Sfx::Roar,
                Foe::RiftBrute => Sfx::Brute,
                Foe::Guardian | Foe::Hag | Foe::Maw | Foe::Valkyrie | Foe::Vharghul | Foe::Malachor | Foe::Vesskar | Foe::Azhgorath | Foe::Stalker | Foe::Sythra | Foe::Gorath | Foe::NorthOne | Foe::NorthThree | Foe::NorthFour | Foe::NorthFive | Foe::Giant | Foe::Skelezar | Foe::Nathan | Foe::Bloq | Foe::Daom | Foe::Odin => Sfx::Roar,
                Foe::Imp | Foe::Thief => Sfx::Imp,
                Foe::Spider | Foe::Broodmother => Sfx::Bug,
                Foe::Cultist | Foe::Priest | Foe::Acolyte | Foe::Herald | Foe::Toll | Foe::Oracle | Foe::Saint => Sfx::Cultist,
                Foe::Goatman | Foe::Orc => Sfx::Beast,
                Foe::Skeleton | Foe::Revenant | Foe::Widow => Sfx::Bones,
                Foe::Brute | Foe::Troll | Foe::Furnace | Foe::Chained | Foe::Executioner | Foe::Usurper | Foe::Husk | Foe::Jailer => Sfx::Brute,
                Foe::Penitent | Foe::Reflection => Sfx::Bones,
            });
            let soul = if boss { MAGENTA } else { Color::new(1.0, 0.45, 0.25, 1.0) };
            self.effects.push(Effect::new(Shape::Soul, pos, soul));
            // Deeper Rifts teach more.
            let depth = 1.0 + 0.22 * (self.wave as f32 - 1.0);
            let pay = e.peril.pay();
            let xp = pay * depth * self.lesson() * if boss { 170.0 } else if elite { 26.0 } else { 4.5 };
            if boss || elite {
                self.texts.push(FloatText { pos: pos - vec2(0.0, 70.0), text: format!("+{xp:.0} XP"), life: 1.5, color: Color::new(0.80, 0.56, 1.0, 1.0) });
            }
            self.gain_xp(xp);
            if self.player.has(Perk::Bloodthirst) {
                self.player.heal(1.0);
            }
            self.player.charge_ult(if elite || boss { 10.0 } else { 1.0 });
            let luck = if self.player.blessed(Blessing::Fortune) { 0.26 } else { 0.13 };
            if boss || elite || self.rng.chance(luck) {
                self.drop_loot(pos, elite, boss, e.peril);
            }
            if boss || (elite && self.rng.chance(e.peril.gems())) {
                self.drop_stone(pos);
            }
            if boss || elite || self.rng.chance(0.30) {
                let gold = if boss { 90 } else if elite { 18 } else { 2 + self.rng.below(4) as u32 };
                let gold = gold + self.wave * if boss { 30 } else if elite { 5 } else { 1 };
                self.spill(pos, (gold as f32 * pay) as u32, if boss { 30 } else if elite { 9 } else { 2 });
            }
            if self.rng.chance(0.09) {
                self.orbs.push(Orb { pos });
            }
            if boss {
                self.warden_fell(pos);
                self.feel.stop(0.3);
                self.feel.quake(18.0);
                self.effects.push(Effect::new(Shape::Slam { radius: 220.0 }, pos, MAGENTA));
            } else if elite {
                self.feel.stop(0.09);
                self.feel.quake(9.0);
            } else {
                self.feel.quake(2.5);
            }
        }
    }

    /// The corpse, the chunks and the stains. Purely for show.
    fn bleed(&mut self, pos: Vec2, knock: Vec2, kind: Foe, radius: f32) {
        let push = knock.normalize_or_zero();
        let (stain, chunk) = match kind {
            Foe::Imp | Foe::Thief => (Color::new(0.46, 0.01, 0.02, 0.85), Color::new(0.80, 0.10, 0.08, 1.0)),
            Foe::Spider | Foe::Broodmother | Foe::Stalker | Foe::Sythra => (Color::new(0.16, 0.34, 0.02, 0.85), Color::new(0.45, 0.72, 0.18, 1.0)),
            Foe::Cultist | Foe::Orc => (Color::new(0.07, 0.20, 0.07, 0.80), Color::new(0.34, 0.55, 0.20, 1.0)),
            Foe::Goatman => (Color::new(0.34, 0.03, 0.02, 0.88), Color::new(0.55, 0.20, 0.10, 1.0)),
            // Stone and slag: they come apart in sparks.
            Foe::Revenant | Foe::Vesskar | Foe::Acolyte | Foe::Toll | Foe::Reflection | Foe::Odin => (Color::new(0.02, 0.16, 0.20, 0.85), Color::new(0.40, 0.95, 1.0, 1.0)),
            Foe::Vharghul | Foe::Azhgorath | Foe::Herald | Foe::Oracle => (Color::new(0.16, 0.05, 0.30, 0.90), Color::new(0.62, 0.30, 1.0, 1.0)),
            Foe::Giant | Foe::Furnace | Foe::Chained | Foe::Malachor | Foe::Usurper | Foe::Husk | Foe::Gorath | Foe::NorthThree | Foe::NorthFour => (Color::new(0.24, 0.05, 0.01, 0.90), Color::new(1.0, 0.42, 0.10, 1.0)),
            Foe::Skeleton | Foe::Priest | Foe::Widow | Foe::Penitent | Foe::Saint | Foe::NorthOne | Foe::NorthFive | Foe::Skelezar | Foe::Bloq | Foe::Daom => (Color::new(0.30, 0.27, 0.22, 0.55), Color::new(0.93, 0.89, 0.76, 1.0)),
            Foe::Brute | Foe::RiftBrute | Foe::Troll | Foe::Executioner | Foe::Jailer | Foe::Nathan => (Color::new(0.42, 0.02, 0.02, 0.88), Color::new(0.82, 0.22, 0.06, 1.0)),
            Foe::Guardian | Foe::Hag | Foe::Maw | Foe::Valkyrie => (Color::new(0.30, 0.00, 0.26, 0.90), Color::new(0.70, 0.12, 0.62, 1.0)),
        };
        self.add_decal(Decal { pos, size: radius * 0.85, color: stain, age: 0.0 });
        for n in 1..3 {
            let far = push * (radius * 1.5 * n as f32);
            let size = radius * (0.55 - 0.15 * n as f32);
            self.add_decal(Decal { pos: self.map.throw(pos, pos + far), size, color: stain, age: 0.0 });
        }
        let count = if radius > 40.0 { 34 } else if radius > 24.0 { 16 } else { 8 };
        let seed = self.kills.wrapping_mul(2654435761);
        Gib::spray(&mut self.gibs, pos, push, chunk, kind == Foe::Skeleton, count, seed);
        burst(&mut self.particles, pos, chunk, 20, 300.0);
        if self.corpses.len() >= Corpse::MAX {
            self.corpses.remove(0);
        }
        self.corpses.push(Corpse::new(pos, kind, radius, push, seed));
    }

    /// Keeps monsters from standing inside one another.
    pub fn crowd(&mut self) {
        for i in 0..self.enemies.len() {
            let (done, rest) = self.enemies.split_at_mut(i + 1);
            let a = &mut done[i];
            for b in rest {
                let gap = (a.radius + b.radius) * 0.9;
                let between = b.pos - a.pos;
                let d = between.length();
                if d >= gap || (!a.awake && !b.awake) {
                    continue;
                }
                let dir = if d > 0.01 { between / d } else { turned(vec2(1.0, 0.0), i as f32 % TAU) };
                // The bigger one gives way less.
                let (ma, mb) = (a.radius * a.radius, b.radius * b.radius);
                let push = dir * (gap - d) * 0.6;
                a.pos = self.map.slide(a.pos - push * (mb / (ma + mb)), a.radius * 0.7);
                b.pos = self.map.slide(b.pos + push * (ma / (ma + mb)), b.radius * 0.7);
            }
        }
    }

    /// Breaks every intact prop for which `hit` is true and pays out its gold.
    pub fn smash(&mut self, hit: impl Fn(Vec2) -> bool) {
        let mut broken = Vec::new();
        for p in self.props.iter_mut() {
            if !p.broken && hit(p.pos) {
                p.broken = true;
                broken.push((p.pos, p.kind));
            }
        }
        for (pos, kind) in broken {
            let chest = kind == PropKind::Chest;
            let gold = (2 + self.rng.below(6) as u32 + self.wave) * if chest { 5 } else { 1 };
            if chest {
                self.drop_loot(pos, false, false, self.peril);
                self.drop_loot(pos + vec2(34.0, 12.0), false, false, self.peril);
                self.sfx.push(Sfx::Legendary);
            }
            self.spill(pos, gold, if chest { 14 } else { 4 });
            let seed = (pos.x as u32).wrapping_mul(7919) ^ (pos.y as u32);
            Gib::spray(&mut self.gibs, pos, Vec2::ZERO, kind.color(), false, 11, seed);
            burst(&mut self.particles, pos, kind.color(), 10, 190.0);
            self.feel.quake(3.0);
            self.sfx.push(Sfx::Smash);
        }
    }
}

/// How wide the hero is when bodies meet, and how wide one of the townsfolk.
const HERO_BODY: f32 = 16.0;
const FOLK_BODY: f32 = 22.0;

/// The way out from the middle of somebody; to the south from dead centre.
fn apart(off: Vec2) -> Vec2 {
    if off.length_squared() > 1e-6 { off.normalize_or_zero() } else { vec2(0.0, 1.0) }
}

impl Game {
    /// Barrels, crates and the like stop whoever walks into them, hero or monster. A roll goes through them and so does
    /// anything heavy, and one that is pushed against for long enough gives way, so that nobody is ever shut in.
    fn meet_props(&mut self, dt: f32) {
        const GIVES: f32 = 0.45;
        const HEAVY: f32 = 32.0;
        let hero = self.player.pos;
        let near: Vec<(Vec2, f32, bool)> = self.props.iter().filter(|p| !p.broken && p.pos.distance(hero) < 1100.0).map(|p| (p.pos, p.girth(), p.kind == PropKind::Chest)).collect();
        let mut give: Vec<Vec2> = Vec::new();
        let mut at = hero;
        let mut against = None;
        for &(p, r, _) in &near {
            let (off, least) = (at - p, HERO_BODY + r);
            if off.length() >= least {
                continue;
            }
            if self.player.roll > 0.0 {
                give.push(p);
                continue;
            }
            // Only what is being walked at, not what is brushed past.
            if self.player.vel.dot(-off) > self.player.vel.length() * off.length() * 0.6 && self.player.vel.length() > 60.0 {
                against = Some(p);
            }
            at = p + apart(off) * least;
        }
        for fire in self.errand_fires().map(|f| f.1).collect::<Vec<_>>() {
            let (off, least) = (at - fire, HERO_BODY + 26.0);
            if self.player.roll <= 0.0 && off.length() < least {
                at = fire + apart(off) * least;
            }
        }
        self.shoved = if against.is_some() { self.shoved + dt } else { 0.0 };
        if self.shoved > GIVES {
            give.extend(against);
            self.shoved = 0.0;
        }
        if at != hero {
            self.player.pos = self.map.slide(at, 18.0);
        }
        for e in self.enemies.iter_mut().filter(|e| e.awake && e.hp > 0.0 && e.air <= 0.0 && e.thief.is_none()) {
            for &(p, r, chest) in &near {
                let (off, least) = (e.pos - p, e.radius * 0.6 + r);
                if off.length() >= least {
                    continue;
                }
                if e.radius >= HEAVY && !chest {
                    give.push(p);
                } else if !e.boss {
                    e.pos = self.map.slide(p + apart(off) * least, e.radius * 0.7);
                }
            }
        }
        if !give.is_empty() {
            self.smash(|p| give.contains(&p));
        }
    }

    /// Nobody is walked through. Townsfolk stand firm. A monster and the hero shoulder each other
    /// apart, the lighter giving more, so that a pack can be pushed through but not passed through.
    pub fn bump(&mut self, dt: f32) {
        if self.dead {
            return;
        }
        if !self.in_match() {
            self.meet_props(dt);
        }
        // A roll goes past.
        if self.player.roll > 0.0 {
            return;
        }
        let mut at = self.player.pos;
        for &folk in &self.map.folk {
            let (off, least) = (at - folk, HERO_BODY + FOLK_BODY);
            if off.length() < least {
                at = folk + apart(off) * least;
            }
        }
        // Only as fast as a shoulder would go, so that nobody is flung by a crowd.
        let most = 420.0 * dt;
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0.0 && e.air <= 0.0) {
            let (off, least) = (at - e.pos, HERO_BODY + e.radius * 0.8);
            let into = least - off.length();
            if into <= 0.0 {
                continue;
            }
            let way = apart(off);
            let yields = if e.boss { 0.0 } else if e.elite { 0.35 } else { 0.65 };
            at += way * (into * (1.0 - yields)).min(most);
            if yields > 0.0 {
                e.pos = self.map.slide(e.pos - way * (into * yields).min(most), e.radius * 0.7);
            }
        }
        self.player.pos = self.map.slide(at, 18.0);
    }
}


#[cfg(test)]
mod bump_tests {
    use super::*;

    #[test]
    fn nobody_walks_through_the_townsfolk() {
        let mut g = Game::new(Class::Paladin);
        let Some(&folk) = g.map.folk.first() else { return };
        g.player.pos = folk + vec2(4.0, 0.0);
        g.bump(1.0 / 60.0);
        assert!(g.player.pos.distance(folk) >= HERO_BODY + FOLK_BODY - 3.0);
    }

    #[test]
    fn a_barrel_stops_a_hero_until_it_is_rolled_through_or_leant_on() {
        for (roll, breaks) in [(0.0, false), (0.3, true)] {
            let mut g = Game::new(Class::Monk);
            g.enter_rift(crate::story::Door::Map(crate::sites::Site::Coast));
            g.enemies.clear();
            let at = g.player.pos;
            g.props = vec![crate::props::Prop { pos: at + vec2(30.0, 0.0), kind: PropKind::Barrel, broken: false }];
            (g.player.vel, g.player.roll) = (vec2(200.0, 0.0), roll);
            g.bump(1.0 / 60.0);
            assert_eq!(g.props[0].broken, breaks);
            if !breaks {
                assert!(g.player.pos.distance(g.props[0].pos) > 34.0);
                for _ in 0..40 {
                    g.player.pos = at;
                    g.bump(1.0 / 60.0);
                }
                assert!(g.props[0].broken, "nobody is ever shut in by one");
            }
        }
    }
}
