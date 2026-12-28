//! What the heroes can do besides the three blows of their combo: the skills of all twelve, the
//! Ultimate, the Fatal Blow and the block, with the 2D game's numbers (`src/skills.rs`, `fatal.rs`,
//! `guard.rs`). Lengths are the 2D game's divided by its 54 steps to the metre.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{BODY_WIDE, Battle, Cue, Foe, Kind, LANDS, Mood, Orders, way, yaw_to};
use crate::ground::Ground;
use crate::hero::Player;
use crate::heroes::{Kind as Does, STEPS, Skill};
use crate::moves::Blow;

/// How long a dash takes to cross its ground.
const RUSH: f32 = 0.18;
/// Shots in a ring, and in a fan: how fast, and for how long.
const RING: (f32, f32) = (10.4, 0.9);
const FAN: (f32, f32) = (13.0, 0.75);
/// The heavy blow from above: how far off it finds its mark, and how long it takes.
const SLAM: (f32, f32) = (9.6, 0.75);
/// Seconds between the hits of whirls, storms and rays.
const TICK: f32 = 0.25;
/// Life, in hundredths, that a whirl drinks each time it cuts somebody.
const DRINK: f32 = 1.2;
/// What is raised: how fast it walks, how far it looks for prey, and how often it strikes.
const THRALL: (f32, f32, f32) = (4.6, 8.9, 0.8);
/// The Ultimate: how long, how often it pulses, how far, and how fast the meter can fill.
const ULT_SECS: f32 = 6.0;
const ULT_PULSE: (f32, f32, f32) = (1.0 / 3.0, 2.8, 0.7);
const ULT_PER_SEC: f32 = 2.2;
const ULT_BANK: f32 = 8.0;
/// The combo's chain and the charge it fills.
pub const LAPSE: f32 = 3.0;
const PER_SEC: f32 = 4.5;
const BANK: f32 = 9.0;
/// The Fatal Blow: how far it looks, how far round it reaches, how long it takes, and what share of
/// full life it takes from a brute and from the Guardian.
const SEEK: f32 = 6.7;
const REACH: f32 = 3.15;
const FATAL_SECS: f32 = 0.8;
const BRUTE: f32 = 0.40;
const GUARDIAN: f32 = 0.07;
/// The block.
pub const STRENGTH: f32 = 2.0;
const PARRY: f32 = 0.22;
/// What each blow taken on the guard costs of its strength, in seconds of holding.
const TOLL: f32 = 0.25;
const COUNTER: (f32, f32) = (3.1, 2.5);
/// Seconds between potions.
pub const POTION: f32 = 8.0;

/// A shot on its way out from the hero.
pub struct Bolt {
    pub at: Vec2,
    pub going: Vec2,
    left: f32,
    harm: f32,
    pub big: f32,
    /// Whom it has gone through already, if it is the kind that goes through.
    through: Option<Vec<u32>>,
}

/// A circle of lasting harm: a whirl if it goes with the hero, a storm if not.
pub struct Field {
    pub at: Vec2,
    pub radius: f32,
    pub follows: bool,
    pub left: f32,
    tick: f32,
    heal: f32,
    mult: f32,
}

/// Lies in wait.
pub struct Snare {
    pub at: Vec2,
    pub radius: f32,
    /// Counts down before it can go off.
    pub arming: f32,
    left: f32,
    mult: f32,
}

/// Raised to fight for the hero for a while.
pub struct Thrall {
    pub id: u32,
    pub at: Vec2,
    pub yaw: f32,
    /// How far through a blow, 0 for none.
    pub swing: f32,
    rest: f32,
    pub left: f32,
    mult: f32,
}

/// A ray from the hero's hands.
pub struct Ray {
    pub yaw: f32,
    pub long: f32,
    pub left: f32,
    tick: f32,
    mult: f32,
}

#[derive(Default)]
pub struct Arts {
    /// Seconds until each skill, and the potion, can be used again.
    pub cools: [f32; 4],
    pub potion: f32,
    /// The Ultimate's meter, 0 to 100, and how long it has left to run.
    pub ult: f32,
    room: f32,
    pub ult_left: f32,
    pulse: f32,
    /// Blows landed without a pause, the seconds left to land the next, and the Fatal Blow's charge.
    pub chain: u32,
    pub chain_left: f32,
    pub charge: f32,
    charge_room: f32,
    pub landed: u32,
    /// How many skills have been cast, for the test to see.
    pub used: u32,
    /// Seconds of Aegis left.
    pub ward: f32,
    pub guard: bool,
    guard_age: f32,
    guard_left: f32,
    guard_lock: f32,
    /// A blow was turned back this moment, and is still to be paid out.
    pub countered: bool,
    /// A blow was stopped this moment, or broke the guard, and is still to be shown.
    pub stopped: Option<bool>,
    pub bolts: Vec<Bolt>,
    pub fields: Vec<Field>,
    pub snares: Vec<Snare>,
    pub thralls: Vec<Thrall>,
    pub ray: Option<Ray>,
    /// The heavy blow on its way down: seconds, where, how far round, and how hard.
    hammer: Option<(f32, Vec2, f32, f32)>,
    fatal: Option<(f32, Vec2)>,
    /// A rush over the ground: which way, how far is left, how fast, how wide and how hard, and who it
    /// has already struck.
    pub rush: Option<(Vec2, f32, f32, (f32, f32), Vec<u32>)>,
}

impl Arts {
    /// Ready for a new fight. The Ultimate's meter is kept.
    pub fn fresh(ult: f32) -> Self {
        Self { ult, guard_left: STRENGTH, ..Self::default() }
    }

    /// How much of the block's strength is left, 0 to 1.
    pub fn guard_share(&self) -> f32 {
        self.guard_left / STRENGTH
    }

    /// Fills the Ultimate's meter, no faster than it is allowed to fill, and not while it runs.
    pub fn gain(&mut self, amount: f32) {
        if self.ult_left > 0.0 {
            return;
        }
        let amount = amount.min(self.room);
        self.room -= amount;
        self.ult = (self.ult + amount).min(100.0);
    }

    /// A block caught a blow: true if in time to turn it back.
    pub fn parry(&mut self) -> bool {
        if self.guard_age > PARRY {
            return false;
        }
        // Once for each time the block goes up.
        (self.guard_age, self.guard_left, self.countered) = (PARRY + 0.01, STRENGTH, true);
        true
    }

    /// Takes a blow on the held guard. False if that breaks it: then the blow lands whole.
    pub fn stop(&mut self) -> bool {
        let holds = self.guard_left > TOLL;
        if holds {
            self.guard_left -= TOLL;
        } else {
            (self.guard, self.guard_left, self.guard_lock) = (false, 0.0, 1.5);
        }
        self.stopped = Some(holds);
        holds
    }

    fn hold(&mut self, want: bool, free: bool, dt: f32) {
        self.guard_lock = (self.guard_lock - dt).max(0.0);
        if self.guard {
            self.guard_age += dt;
            self.guard_left -= dt;
            if self.guard_left <= 0.0 {
                (self.guard, self.guard_left, self.guard_lock) = (false, 0.0, 1.5);
            } else if !want || !free {
                (self.guard, self.guard_lock) = (false, 0.8);
            }
        } else {
            self.guard_left = (self.guard_left + dt * 1.2).min(STRENGTH);
            if want && free && self.guard_lock <= 0.0 && self.guard_left > 0.3 {
                (self.guard, self.guard_age) = (true, 0.0);
            }
        }
    }

    fn count(&mut self, dt: f32) {
        self.charge_room = (self.charge_room + PER_SEC * dt).min(BANK);
        let landed = std::mem::take(&mut self.landed);
        if landed > 0 {
            self.chain += landed;
            self.chain_left = LAPSE;
            // From 1.5 a blow at the start of a chain to 4 when it is 40 long.
            let each = 1.5 + 2.5 * (self.chain as f32 / 40.0).min(1.0);
            let gain = (each * landed.min(3) as f32).min(self.charge_room);
            self.charge_room -= gain;
            self.charge = (self.charge + gain).min(100.0);
        } else {
            self.chain_left = (self.chain_left - dt).max(0.0);
            if self.chain_left == 0.0 {
                self.chain = 0;
                // What is not full ebbs away between fights; a full charge is kept.
                if self.charge < 100.0 {
                    self.charge = (self.charge - dt * 2.0).max(0.0);
                }
            }
        }
    }
}

impl Battle {
    /// Whoever can be struck.
    fn open_to(f: &Foe) -> bool {
        f.up() && !matches!(f.mood, Mood::Rising(t) if t < 0.4)
    }

    /// Strikes everyone within so far of a place.
    fn burst(&mut self, at: Vec2, radius: f32, amount: f32, shove: f32) {
        for i in 0..self.foes.len() {
            let f = &self.foes[i];
            if Self::open_to(f) && f.at.distance(at) < radius + f.body() {
                self.strike(i, amount, at, shove);
                if shove >= 4.0 {
                    self.toss(i, 4.0);
                }
            }
        }
    }

    /// Starts the hero on a movement that does its harm by other means than the combo.
    fn gesture(&mut self, blow: Blow, secs: f32) {
        (self.form, self.form_secs, self.swing, self.landed, self.combo) = (blow, secs, 0.001, true, false);
    }

    /// Turns the hero towards whoever is nearest, or the way they are going.
    fn face(&self, p: &mut Player, way_wanted: Vec2, within: f32) -> Option<Vec2> {
        let here = vec2(p.at.x, p.at.z);
        let mark = self.nearest(here, within).map(|i| self.foes[i].at);
        if let Some(at) = mark {
            p.yaw = yaw_to(at - here);
        } else if way_wanted != Vec2::ZERO {
            p.yaw = yaw_to(way_wanted);
        }
        mark
    }

    /// Everything but the walking, the combo, the roll and the potion. Called from `act`.
    pub(super) fn arts_act(&mut self, orders: &Orders, p: &mut Player, dt: f32) {
        let here = vec2(p.at.x, p.at.z);
        let a = &mut self.arts;
        let quick = if self.blessed[super::Boon::Gales as usize] > 0.0 { 1.35 } else { 1.0 };
        a.cools = a.cools.map(|c| (c - dt * quick).max(0.0));
        a.potion = (a.potion - dt).max(0.0);
        a.ward = (a.ward - dt).max(0.0);
        a.room = (a.room + ULT_PER_SEC * dt).min(ULT_BANK);
        a.count(dt);
        a.hold(orders.block, self.roll <= 0.0 && (self.swing <= 0.0 || self.combo), dt);
        if a.guard {
            // Up goes the shield, and the blow is let be.
            (self.swing, a.rush, a.ray) = (0.0, None, None);
            a.fields.retain(|f| !f.follows);
        }
        if a.ult_left > 0.0 {
            a.ult_left = (a.ult_left - dt).max(0.0);
            a.pulse -= dt;
            if a.pulse <= 0.0 {
                a.pulse += ULT_PULSE.0;
                self.cues.push(Cue::Pulse { at: here });
                let harm = self.who.power() * ULT_PULSE.2;
                self.burst(here, ULT_PULSE.1, harm, 1.5);
            }
        }
        if let Some((left, at, radius, harm)) = self.arts.hammer {
            self.arts.hammer = (left > dt).then_some((left - dt, at, radius, harm));
            if left <= dt {
                self.cues.push(Cue::Slam { at, radius: radius * 0.8 });
                self.sound("slam1", 0.8);
                self.quake = self.quake.max(0.7);
                self.burst(at, radius, harm, 5.0);
            }
        }
        if let Some((left, at)) = self.arts.fatal {
            self.arts.fatal = (left > dt).then_some((left - dt, at));
            if left <= dt {
                self.land_fatal(at);
            }
        }
        self.fly(dt);
        self.linger(p, dt);

        if self.roll > 0.0 {
            self.arts.rush = None;
            return;
        }
        if orders.ult && self.arts.ult >= 100.0 {
            (self.arts.ult, self.arts.ult_left, self.arts.pulse) = (0.0, ULT_SECS, 0.0);
            self.quake = 1.0;
            self.cues.push(Cue::Dawn { at: here });
            self.say("ULTIMATE!", 1.5);
            self.sound("ultimate", 0.8);
        }
        if let Some(i) = orders.skill.filter(|&i| i < 4 && self.arts.cools[i] <= 0.0) {
            self.cast(i, orders.way, p);
        }
        if orders.fatal && self.arts.charge >= 100.0 && !self.arts.guard {
            self.fatal_blow(p);
        }
    }

    /// Moves the shots, and strikes whoever they reach.
    fn fly(&mut self, dt: f32) {
        let mut bolts = std::mem::take(&mut self.arts.bolts);
        bolts.retain_mut(|b| {
            b.at += b.going * dt;
            b.left -= dt;
            let wide = 0.25 * b.big.max(1.0);
            let hit = (0..self.foes.len()).find(|&i| {
                let f = &self.foes[i];
                Self::open_to(f) && f.at.distance(b.at) < f.body() + wide && b.through.as_ref().is_none_or(|t| !t.contains(&f.id))
            });
            let Some(i) = hit else { return b.left > 0.0 };
            let from = b.at - b.going.normalize_or_zero();
            let id = self.foes[i].id;
            self.strike(i, b.harm, from, 2.0 * b.big);
            self.sound("hit2", 0.5);
            if b.big > 1.5 {
                // A great one bursts where it lands.
                self.cues.push(Cue::Burst { at: b.at, radius: 1.2 });
            }
            match &mut b.through {
                Some(t) => {
                    t.push(id);
                    b.left > 0.0
                }
                None => false,
            }
        });
        // Whatever was let fly by the striking itself goes on as well.
        bolts.append(&mut self.arts.bolts);
        self.arts.bolts = bolts;
    }

    /// Lets one fly from the hero's hands.
    pub(super) fn shoot(&mut self, from: Vec2, going: Vec2, left: f32, harm: f32, big: f32, through: bool) {
        self.arts.bolts.push(Bolt { at: from + going.normalize_or_zero() * 0.5, going, left, harm, big, through: through.then(Vec::new) });
    }

    /// Whatever skills have left in the world: whirls and storms, rays and snares.
    fn linger(&mut self, p: &Player, dt: f32) {
        let (here, power) = (vec2(p.at.x, p.at.z), self.who.power());
        let mut fields = std::mem::take(&mut self.arts.fields);
        for f in &mut fields {
            f.left -= dt;
            f.tick -= dt;
            if f.follows {
                f.at = here;
                // Round and round for as long as it lasts.
                (self.form, self.form_secs, self.combo, self.landed) = (Blow::Spin, 0.42, false, true);
                self.swing = (0.12 + ((f.left * 2.4).fract() - 1.0).abs() * 0.68).clamp(0.12, 0.8);
            }
            if f.tick <= 0.0 {
                f.tick += TICK;
                let mut struck = false;
                for i in 0..self.foes.len() {
                    if Self::open_to(&self.foes[i]) && self.foes[i].at.distance(f.at) < f.radius + self.foes[i].body() {
                        struck = true;
                        self.foes[i].slow = self.foes[i].slow.max(0.4);
                        self.strike(i, power * f.mult, f.at, 0.4);
                    }
                }
                if struck {
                    self.sound("hit1", 0.35);
                }
                if f.follows {
                    self.sound("swing3", 0.4);
                }
                if f.heal > 0.0 && here.distance(f.at) < f.radius && (struck || !f.follows) {
                    self.life = (self.life + self.most * f.heal / 100.0).min(self.most);
                }
            }
        }
        fields.retain(|f| f.left > 0.0);
        self.arts.fields = fields;

        if let Some(mut r) = self.arts.ray.take() {
            r.left -= dt;
            r.tick -= dt;
            r.yaw = p.yaw;
            (self.form, self.form_secs, self.combo, self.landed, self.swing) = (Blow::Cast, 0.5, false, true, 0.45);
            if r.tick <= 0.0 {
                r.tick += TICK;
                let d = way(r.yaw);
                for i in 0..self.foes.len() {
                    let on = (self.foes[i].at - here).dot(d).clamp(0.0, r.long);
                    if Self::open_to(&self.foes[i]) && self.foes[i].at.distance(here + d * on) < self.foes[i].body() + 0.4 {
                        self.strike(i, power * r.mult, here, 0.6);
                    }
                }
                self.sound("bolt1", 0.4);
            }
            if r.left > 0.0 {
                self.arts.ray = Some(r);
            }
        }

        let mut snares = std::mem::take(&mut self.arts.snares);
        snares.retain_mut(|t| {
            t.arming = (t.arming - dt).max(0.0);
            t.left -= dt;
            if t.arming > 0.0 || !self.foes.iter().any(|f| Self::open_to(f) && f.at.distance(t.at) < f.body() + 0.48) {
                return t.left > 0.0;
            }
            self.cues.push(Cue::Burst { at: t.at, radius: t.radius });
            self.sound("crunch1", 0.7);
            for f in self.foes.iter_mut().filter(|f| f.at.distance(t.at) < t.radius + f.body()) {
                f.slow = f.slow.max(2.0);
            }
            self.burst(t.at, t.radius, power * t.mult, 4.0);
            false
        });
        self.arts.snares = snares;
    }

    /// Those raised by the hero go for whoever is nearest. Called from `run`.
    pub(super) fn thralls(&mut self, hero: Vec2, town: &crate::town::Town, dt: f32) {
        let ground = &town.ground;
        let power = self.who.power();
        let mut all = std::mem::take(&mut self.arts.thralls);
        for i in 0..all.len() {
            let crowd = all.iter().enumerate().filter(|(j, t)| *j != i && t.at.distance(all[i].at) < 0.8).map(|(_, t)| (all[i].at - t.at).normalize_or(vec2(0.6, 0.8))).fold(Vec2::ZERO, |a, b| a + b);
            let t = &mut all[i];
            t.left -= dt;
            t.rest = (t.rest - dt).max(0.0);
            t.swing = if t.swing > 0.0 && t.swing < 1.0 { t.swing + dt / 0.5 } else { 0.0 };
            let prey = (0..self.foes.len())
                .filter(|&i| Self::open_to(&self.foes[i]) && self.foes[i].at.distance(hero) < THRALL.1)
                .min_by(|&a, &b| self.foes[a].at.distance(t.at).total_cmp(&self.foes[b].at.distance(t.at)));
            // With nothing to fight they keep near the hero.
            let (goal, gap) = prey.map_or((hero, 1.6), |i| (self.foes[i].at, self.foes[i].body() + 1.0));
            let to = goal - t.at;
            if to.length() > gap && t.swing <= 0.0 {
                let go = (town.paths.next(ground, t.at, goal, BODY_WIDE) - t.at).normalize_or_zero();
                t.at = ground.slide(t.at, t.at + (go + crowd * 0.6) * THRALL.0 * dt, BODY_WIDE);
                t.yaw = yaw_to(go);
            } else if let (Some(i), true) = (prey, t.rest <= 0.0 && to.length() <= gap + 0.1) {
                (t.rest, t.swing, t.yaw) = (THRALL.2, 0.001, yaw_to(to));
                let from = t.at;
                self.strike(i, power * t.mult, from, 0.8);
                self.sound("hit3", 0.4);
            }
        }
        for t in all.iter().filter(|t| t.left <= 0.0) {
            self.cues.push(Cue::Burst { at: t.at, radius: 0.7 });
        }
        all.retain(|t| t.left > 0.0);
        self.arts.thralls = all;
    }

    fn cast(&mut self, i: usize, wanted: Vec2, p: &mut Player) {
        let here = vec2(p.at.x, p.at.z);
        let Skill(name, cooldown, mult, does) = &self.who.skills[i];
        let (mult, does) = (*mult, *does);
        let harm = self.who.power() * mult;
        self.arts.cools[i] = *cooldown;
        self.arts.used += 1;
        self.arts.guard = false;
        self.cues.push(Cue::Named(name));
        match does {
            Does::Ward { heal, secs } => {
                let amount = (self.most - self.life).min(self.most * heal / 100.0);
                self.life += amount;
                if amount > 0.0 {
                    self.cues.push(Cue::Healed { amount });
                }
                self.arts.ward = secs;
                self.gesture(Blow::Cast, 0.6);
                self.cues.push(Cue::Ward { at: here });
                self.sound("bless", 0.8);
            }
            Does::Dash { reach, width } => {
                // Where the thumb points, which may be away from everybody; otherwise at the nearest.
                if wanted == Vec2::ZERO {
                    self.face(p, wanted, 7.0);
                } else {
                    p.yaw = yaw_to(wanted);
                }
                let reach = reach / STEPS;
                self.arts.rush = Some((way(p.yaw), reach, reach / RUSH, (width / STEPS * 0.6, harm), Vec::new()));
                self.gesture(Blow::Thrust, 0.45);
                self.cues.push(Cue::Roll { at: here });
                self.sound("dash1", 0.8);
            }
            Does::Volley { shots } => {
                self.face(p, wanted, 7.0);
                for k in 0..shots {
                    let d = Vec2::from_angle(TAU * k as f32 / shots as f32).rotate(way(p.yaw));
                    self.shoot(here, d * RING.0, RING.1, harm, 1.0, true);
                }
                self.gesture(Blow::Spin, 0.6);
                self.cues.push(Cue::Stars { at: here });
                self.sound("volley1", 0.8);
            }
            Does::Fan { shots, spread } => {
                self.face(p, wanted, 10.0);
                for k in 0..shots {
                    let a = (k as f32 / (shots - 1).max(1) as f32 - 0.5) * spread;
                    self.shoot(here, Vec2::from_angle(a).rotate(way(p.yaw)) * FAN.0, FAN.1, harm, 1.0, true);
                }
                self.gesture(Blow::Cast, 0.5);
                self.sound("volley1", 0.8);
            }
            Does::Slam { radius } => {
                let at = self.face(p, wanted, SLAM.0).unwrap_or(here + way(p.yaw) * 2.5);
                self.arts.hammer = Some((SLAM.1 * LANDS, at, radius / STEPS, harm));
                self.gesture(Blow::Smash, SLAM.1);
                self.cues.push(Cue::Falling { at });
                self.sound("heavy1", 0.8);
            }
            Does::Nova { radius, slow } => {
                let radius = radius / STEPS;
                for f in self.foes.iter_mut().filter(|f| f.at.distance(here) < radius + f.body()) {
                    f.slow = f.slow.max(slow);
                }
                self.gesture(Blow::Cast, 0.6);
                self.burst(here, radius, harm, 5.0);
                self.cues.push(Cue::Burst { at: here, radius });
                self.quake = self.quake.max(0.5);
                self.sound("nova1", 0.8);
            }
            Does::Whirl { radius, secs } => {
                self.arts.fields.push(Field { at: here, radius: radius / STEPS, follows: true, left: secs, tick: 0.0, heal: DRINK, mult });
                self.sound("heavy1", 0.8);
            }
            Does::Storm { radius, secs, heal } => {
                let mark = self.face(p, wanted, SLAM.0).unwrap_or(here + way(p.yaw) * 3.5);
                // Healing ground belongs under the hero, a storm on the creatures.
                let at = if heal > 0.0 { here } else { mark };
                self.arts.fields.push(Field { at, radius: radius / STEPS, follows: false, left: secs, tick: 0.0, heal, mult });
                self.gesture(Blow::Cast, 0.6);
                self.sound(if heal > 0.0 { "holy1" } else { "nova1" }, 0.8);
            }
            Does::Summon { count, secs } => {
                self.arts.thralls.clear();
                for k in 0..count {
                    self.ids += 1;
                    let at = here + Vec2::from_angle(TAU * k as f32 / count as f32 + 0.5) * 1.15;
                    self.arts.thralls.push(Thrall { id: self.ids, at, yaw: p.yaw, swing: 0.0, rest: 0.4 + 0.1 * k as f32, left: secs, mult });
                    self.cues.push(Cue::Burst { at, radius: 0.7 });
                }
                self.gesture(Blow::Cast, 0.6);
                self.sound("soul1", 0.8);
            }
            Does::Trap { count, radius } => {
                self.face(p, wanted, 7.0);
                for k in 0..count {
                    let a = (k as f32 - (count as f32 - 1.0) / 2.0) * 0.8;
                    let at = here + Vec2::from_angle(a).rotate(way(p.yaw)) * 1.76;
                    self.arts.snares.push(Snare { at, radius: radius / STEPS, arming: 0.35, left: 14.0, mult });
                }
                self.gesture(Blow::BackCut, 0.5);
                self.sound("dash2", 0.5);
            }
            Does::Beam { length, secs } => {
                self.face(p, wanted, length / STEPS);
                self.arts.ray = Some(Ray { yaw: p.yaw, long: length / STEPS, left: secs, tick: 0.0, mult });
                self.sound("holy1", 0.8);
            }
        }
        self.arts.gain(6.0);
    }

    fn fatal_blow(&mut self, p: &mut Player) {
        let here = vec2(p.at.x, p.at.z);
        // The greatest threat in reach first, then the nearest.
        let worth = |f: &Foe| f.at.distance(here) - match f.kind {
            Kind::Warden => 17.0,
            Kind::Brute => 5.5,
            _ => 0.0,
        };
        let mark = self.foes.iter()
            .filter(|f| Self::open_to(f) && f.at.distance(here) < SEEK + f.body())
            .min_by(|a, b| worth(a).total_cmp(&worth(b)))
            .map(|f| (f.at, f.body()));
        let Some((at, wide)) = mark else {
            // It is kept, but say why nothing happens.
            self.cues.push(Cue::Named("No foe in reach for the Fatal Blow"));
            return;
        };
        self.arts.charge = 0.0;
        p.yaw = yaw_to(at - here);
        self.gesture(Blow::Smash, FATAL_SECS);
        (self.arts.ray, self.arts.fields) = (None, Vec::new());
        // Nothing breaks the strike off half way.
        self.arts.ward = self.arts.ward.max(FATAL_SECS);
        self.arts.fatal = Some((FATAL_SECS * LANDS, at));
        // Up to arm's length of it, however large it is.
        let stride = if self.who.melee { (at.distance(here) - wide - 0.85).max(0.0) } else { 0.0 };
        if stride > 0.0 {
            // Those already struck by a rush are nobody: this one only carries the hero there.
            let all = self.foes.iter().map(|f| f.id).collect();
            self.arts.rush = Some((way(p.yaw), stride, stride / (FATAL_SECS * LANDS), (0.0, 0.0), all));
        }
        self.stop(0.05);
        self.sound("ultimate", 0.6);
    }

    fn land_fatal(&mut self, at: Vec2) {
        let blow = self.who.power() * self.might * if self.arts.ult_left > 0.0 { 2.0 } else { 1.0 };
        let (mut felled, before) = (0, self.arts.landed);
        for i in 0..self.foes.len() {
            let f = &self.foes[i];
            if !Self::open_to(f) || f.at.distance(at) > REACH + f.body() {
                continue;
            }
            let share = match f.kind {
                Kind::Warden => GUARDIAN,
                Kind::Brute => BRUTE,
                _ => 1.3,
            };
            // It always strikes true, which doubles it.
            let amount = (f.most * share * 0.5).max(blow * 3.0) * 2.0;
            self.hurt(i, amount, at, 7.0, true);
            self.toss(i, 5.2);
            felled += u32::from(!self.foes[i].up());
        }
        // It spends the charge, and does not fill it again.
        self.arts.landed = before;
        self.arts.gain(5.0);
        self.quake = 1.3;
        self.punch = 1.0;
        self.stop(0.16);
        self.cues.push(Cue::Slam { at, radius: REACH * 0.8 });
        self.sound("slam1", 0.9);
        self.sound("crunch1", 0.9);
        let word = if felled > 1 { format!("FATAL BLOW  x{felled}") } else { "FATAL BLOW".to_owned() };
        self.say(word, 1.3);
    }

    /// Turns a parried blow back on everything close by. Called once everybody has had their turn.
    pub(super) fn counter(&mut self, hero: Vec2) {
        self.arts.gain(10.0);
        for f in self.foes.iter_mut().filter(|f| f.up() && f.at.distance(hero) < COUNTER.0 + f.body()) {
            if f.kind != Kind::Warden && matches!(f.mood, Mood::Striking(..)) {
                f.mood = Mood::Hunting;
            }
            f.rest = f.rest.max(if f.kind == Kind::Warden { 0.35 } else { 0.9 });
            f.stagger = f.stagger.max(if f.kind == Kind::Warden { 0.34 } else { 0.9 });
        }
        let harm = self.who.power() * COUNTER.1;
        self.burst(hero, COUNTER.0, harm, 6.0);
        self.gesture(Blow::Smash, 0.6);
        self.cues.push(Cue::Counter { at: hero });
        self.say("COUNTER!", 1.1);
        self.sound("bless", 0.8);
    }

    /// Carries the hero along a rush, striking whoever is passed. Called from `walk`.
    pub(super) fn rush(&mut self, p: &mut Player, ground: &Ground, wide: f32, dt: f32) {
        let Some((dir, mut left, speed, (broad, harm), mut struck)) = self.arts.rush.take() else { return };
        let mut travel = (speed * dt).min(left);
        left -= travel;
        while travel > 0.0 {
            let step = travel.min(0.2);
            travel -= step;
            let was = vec2(p.at.x, p.at.z);
            let at = ground.slide(was, was + dir * step, wide);
            p.at = vec3(at.x, 0.0, at.y);
            for i in 0..self.foes.len() {
                let f = &self.foes[i];
                if Self::open_to(f) && !struck.contains(&f.id) && f.at.distance(at) < broad + f.body() {
                    struck.push(f.id);
                    self.strike(i, harm, at, 4.0);
                    self.sound("hit3", 0.6);
                }
            }
        }
        if left > 0.001 {
            self.arts.rush = Some((dir, left, speed, (broad, harm), struck));
        }
    }
}
