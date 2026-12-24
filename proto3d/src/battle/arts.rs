//! What the hero can do besides the three-blow combo: the Dawnsworn's four skills, the Ultimate, the
//! Fatal Blow and the block, with the 2D game's numbers (`src/skills.rs`, `fatal.rs`, `guard.rs`).
//! Lengths are the 2D game's divided by 54 steps to the metre.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{Battle, Cue, Foe, Kind, LANDS, Mood, Orders, way, yaw_to};
use crate::hero::Player;
use crate::moves::Blow;

/// The skills in the order of their buttons: name, seconds between uses, and share of a blow.
pub const SKILLS: [(&str, f32, f32); 4] = [("Sunlit Aegis", 14.0, 0.0), ("Dawn Charge", 5.5, 1.8), ("Morning Stars", 8.0, 1.4), ("Zenith Hammer", 12.0, 3.8)];
/// What the first blow of the combo does, which the rest are measured by.
const BLOW: f32 = 26.0;
const AEGIS: (f32, f32) = (20.0, 4.0);
const CHARGE: (f32, f32, f32) = (5.0, 1.57, 0.18);
const STARS: (usize, f32, f32) = (7, 10.4, 0.9);
const HAMMER: (f32, f32, f32) = (3.0, 9.6, 0.75);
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
pub const THROUGH: f32 = 0.35;
const COUNTER: (f32, f32) = (3.1, 2.5);
/// Seconds between potions.
pub const POTION: f32 = 8.0;

/// A star on its way out from the hero.
pub struct Bolt {
    pub at: Vec2,
    pub going: Vec2,
    left: f32,
    harm: f32,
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
    pub bolts: Vec<Bolt>,
    /// The hammer on its way down: seconds, and where.
    hammer: Option<(f32, Vec2)>,
    fatal: Option<(f32, Vec2)>,
    /// A rush over the ground: which way, how far is left, how fast, and who it has already struck.
    pub rush: Option<(Vec2, f32, f32, Vec<u32>)>,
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
        a.cools = a.cools.map(|c| (c - dt).max(0.0));
        a.potion = (a.potion - dt).max(0.0);
        a.ward = (a.ward - dt).max(0.0);
        a.room = (a.room + ULT_PER_SEC * dt).min(ULT_BANK);
        a.count(dt);
        a.hold(orders.block, self.roll <= 0.0 && (self.swing <= 0.0 || self.combo), dt);
        if a.guard {
            // Up goes the shield, and the blow is let be.
            (self.swing, a.rush) = (0.0, None);
        }
        if a.ult_left > 0.0 {
            a.ult_left = (a.ult_left - dt).max(0.0);
            a.pulse -= dt;
            if a.pulse <= 0.0 {
                a.pulse += ULT_PULSE.0;
                self.cues.push(Cue::Pulse { at: here });
                self.burst(here, ULT_PULSE.1, BLOW * ULT_PULSE.2, 1.5);
            }
        }
        if let Some((left, at)) = self.arts.hammer {
            self.arts.hammer = (left > dt).then_some((left - dt, at));
            if left <= dt {
                self.cues.push(Cue::Slam { at, radius: HAMMER.0 * 0.8 });
                self.sound("slam1", 0.8);
                self.quake = self.quake.max(0.7);
                self.burst(at, HAMMER.0, BLOW * SKILLS[3].2, 5.0);
            }
        }
        if let Some((left, at)) = self.arts.fatal {
            self.arts.fatal = (left > dt).then_some((left - dt, at));
            if left <= dt {
                self.land_fatal(at);
            }
        }
        let mut bolts = std::mem::take(&mut self.arts.bolts);
        bolts.retain_mut(|b| {
            b.at += b.going * dt;
            b.left -= dt;
            let hit = (0..self.foes.len()).find(|&i| Self::open_to(&self.foes[i]) && self.foes[i].at.distance(b.at) < self.foes[i].body() + 0.25);
            if let Some(i) = hit {
                self.strike(i, b.harm, b.at - b.going.normalize_or_zero(), 2.0);
                self.sound("hit2", 0.5);
            }
            hit.is_none() && b.left > 0.0
        });
        self.arts.bolts = bolts;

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
        if let Some(i) = orders.skill.filter(|&i| i < SKILLS.len() && self.arts.cools[i] <= 0.0) {
            self.cast(i, orders.way, p);
        }
        if orders.fatal && self.arts.charge >= 100.0 && !self.arts.guard {
            self.fatal_blow(p);
        }
    }

    fn cast(&mut self, i: usize, wanted: Vec2, p: &mut Player) {
        let here = vec2(p.at.x, p.at.z);
        let (name, cooldown, mult) = SKILLS[i];
        self.arts.cools[i] = cooldown;
        self.arts.used += 1;
        self.arts.guard = false;
        self.cues.push(Cue::Named(name));
        match i {
            0 => {
                let amount = (super::LIFE - self.life).min(AEGIS.0);
                self.life += amount;
                if amount > 0.0 {
                    self.cues.push(Cue::Healed { amount });
                }
                self.arts.ward = AEGIS.1;
                self.gesture(Blow::Cast, 0.6);
                self.cues.push(Cue::Ward { at: here });
                self.sound("bless", 0.8);
            }
            1 => {
                self.face(p, wanted, 7.0);
                self.arts.rush = Some((way(p.yaw), CHARGE.0, CHARGE.0 / CHARGE.2, Vec::new()));
                self.gesture(Blow::Thrust, 0.45);
                self.cues.push(Cue::Roll { at: here });
                self.sound("dash1", 0.8);
            }
            2 => {
                self.face(p, wanted, 7.0);
                for k in 0..STARS.0 {
                    let d = Vec2::from_angle(TAU * k as f32 / STARS.0 as f32).rotate(way(p.yaw));
                    self.arts.bolts.push(Bolt { at: here + d * 0.5, going: d * STARS.1, left: STARS.2, harm: BLOW * mult });
                }
                self.gesture(Blow::Spin, 0.6);
                self.cues.push(Cue::Stars { at: here });
                self.sound("volley1", 0.8);
            }
            _ => {
                let at = self.face(p, wanted, HAMMER.1).unwrap_or(here + way(p.yaw) * 2.5);
                self.arts.hammer = Some((HAMMER.2 * LANDS, at));
                self.gesture(Blow::Smash, HAMMER.2);
                self.sound("heavy1", 0.8);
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
        // Nothing breaks the strike off half way.
        self.arts.ward = self.arts.ward.max(FATAL_SECS);
        self.arts.fatal = Some((FATAL_SECS * LANDS, at));
        // Up to arm's length of it, however large it is.
        let stride = (at.distance(here) - wide - 0.85).max(0.0);
        if stride > 0.0 {
            // Those already struck by a rush are nobody: this one only carries the hero there.
            let all = self.foes.iter().map(|f| f.id).collect();
            self.arts.rush = Some((way(p.yaw), stride, stride / (FATAL_SECS * LANDS), all));
        }
        self.hold = self.hold.max(0.05);
        self.sound("ultimate", 0.6);
    }

    fn land_fatal(&mut self, at: Vec2) {
        let boost = if self.arts.ult_left > 0.0 { 2.0 } else { 1.0 };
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
            let amount = (f.most * share * 0.5).max(BLOW * boost * 3.0) * 2.0;
            self.hurt(i, amount, at, 7.0, true);
            felled += u32::from(!self.foes[i].up());
        }
        // It spends the charge, and does not fill it again.
        self.arts.landed = before;
        self.arts.gain(5.0);
        self.quake = 1.3;
        self.hold = self.hold.max(0.16);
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
        }
        self.burst(hero, COUNTER.0, BLOW * COUNTER.1, 6.0);
        self.gesture(Blow::Smash, 0.6);
        self.cues.push(Cue::Counter { at: hero });
        self.say("COUNTER!", 1.1);
        self.sound("bless", 0.8);
    }

    /// Carries the hero along a rush, striking whoever is passed. Called from `walk`.
    pub(super) fn rush(&mut self, p: &mut Player, ground: &crate::ground::Ground, wide: f32, dt: f32) {
        let Some((dir, mut left, speed, mut struck)) = self.arts.rush.take() else { return };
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
                if Self::open_to(f) && !struck.contains(&f.id) && f.at.distance(at) < CHARGE.1 * 0.6 + f.body() {
                    struck.push(f.id);
                    self.strike(i, BLOW * SKILLS[1].2, at, 4.0);
                    self.sound("hit3", 0.6);
                }
            }
        }
        if left > 0.001 {
            self.arts.rush = Some((dir, left, speed, struck));
        }
    }
}
