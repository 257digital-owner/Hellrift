//! What makes a blow feel like one, as in the 2D game (`src/combat.rs`, `src/blows.rs` and
//! `src/blessings.rs` there): time that catches, the lesser thrown into the air, footing that is lost,
//! a dodge at the last moment, and the blessings a hero brings along.

use bevy::prelude::*;

use super::{Battle, Cue, Foe, Kind, Orders};
use crate::hero::Player;

/// How fast time goes in the instant after a heavy blow, and after a perfect dodge.
const STILL: f32 = 0.10;
const CRAWL: f32 = 0.35;
/// How fast whoever is thrown comes down again.
const FALLS: f32 = 13.0;
/// How long a foe that has lost its footing needs to find it, and what share of its life costs it that.
const DAZE: f32 = 1.3;
const FOOTING: (f32, f32) = (0.40, 0.17);
/// How many blessings a hero carries, how long one lasts, and how far its light throws the foes.
pub const CARRY: usize = 3;
const KEPT: f32 = 45.0;
const LIGHT: f32 = 3.9;
/// How often lightning falls while Storms lasts, how far it looks, and how hard it strikes.
const SPARK: (f32, f32, f32) = (0.5, 6.0, 0.55);

/// The five blessings, in the 2D game's order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Boon {
    Wrath,
    Gales,
    Stone,
    Fortune,
    Storms,
}

impl Boon {
    pub const ALL: [Boon; 5] = [Boon::Wrath, Boon::Gales, Boon::Stone, Boon::Fortune, Boon::Storms];
    pub fn title(self) -> &'static str {
        ["BLESSING OF WRATH", "BLESSING OF GALES", "BLESSING OF STONE", "BLESSING OF FORTUNE", "BLESSING OF STORMS"][self as usize]
    }
    pub fn hue(self) -> crate::heroes::Hue {
        use crate::heroes::Hue;
        [Hue::Red, Hue::Teal, Hue::Gold, Hue::White, Hue::Blue][self as usize]
    }
}

/// A little life, left behind by somebody who has none.
pub struct Orb {
    pub at: Vec2,
    pub age: f32,
}

/// What a Guardian does next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Plan {
    /// With whatever it holds.
    Near,
    /// Across the floor, if there is floor between.
    Rush,
    Fan,
    Sky,
    Ring,
    Line,
    Leap,
}

/// Every Guardian has its own order of things, so that each has to be learned.
pub(super) fn manner(level: Option<usize>, turn: usize) -> Plan {
    use Plan::*;
    const MANNERS: [[Plan; 6]; 7] = [
        // The Warden of the square: spear, stars, charge and sky.
        [Near, Fan, Near, Rush, Sky, Near],
        // The Valkyrie of the cathedral, never long on the ground.
        [Near, Rush, Fan, Near, Leap, Sky],
        // The giant of the forge breaks the floor.
        [Near, Line, Near, Ring, Rush, Line],
        // The choir keeps off and sings.
        [Fan, Near, Ring, Fan, Sky, Near],
        // Roots come up from below.
        [Line, Near, Fan, Line, Near, Ring],
        // The Worldbreaker comes down on whoever runs.
        [Near, Leap, Line, Near, Leap, Sky],
        // The Prince has learned from all of them.
        [Near, Line, Leap, Fan, Ring, Rush],
    ];
    MANNERS[level.map_or(0, |n| n + 1).min(MANNERS.len() - 1)][turn % 6]
}

impl Foe {
    /// One of those that can be thrown about.
    pub(super) fn lesser(&self) -> bool {
        matches!(self.kind, Kind::Hag | Kind::Hexer)
    }

    /// Falls. True at the moment it meets the floor.
    pub(super) fn fall(&mut self, dt: f32) -> bool {
        if matches!(self.mood, super::Mood::Leaping(..)) || self.high <= 0.0 && self.rise <= 0.0 {
            return false;
        }
        self.rise -= FALLS * dt;
        self.high += self.rise * dt;
        if self.high > 0.0 {
            return false;
        }
        (self.high, self.rise, self.juggled) = (0.0, 0.0, 0);
        self.stagger = self.stagger.max(0.25);
        true
    }
}

impl Battle {
    pub fn has(&self, b: Boon) -> bool {
        self.blessed[b as usize] > 0.0
    }

    /// Lets time go on by a real frame, and gives how much of it passes in the fight.
    pub(super) fn tick(&mut self, dt: f32) -> f32 {
        self.quake = (self.quake - dt * (1.2 + self.quake * 3.0)).max(0.0);
        self.punch = (self.punch - dt * (1.0 + self.punch * 5.0)).max(0.0);
        self.hold_rest = (self.hold_rest - dt).max(0.0);
        self.pace = if self.hold > 0.0 { STILL } else if self.crawl > 0.0 { CRAWL } else { 1.0 };
        if self.hold > 0.0 {
            self.hold -= dt;
        } else {
            self.crawl = (self.crawl - dt).max(0.0);
        }
        dt * self.pace
    }

    /// Everything stands still for a moment, unless it did just now.
    pub(super) fn stop(&mut self, secs: f32) {
        if self.hold_rest <= 0.0 || secs > 0.11 {
            (self.hold, self.hold_rest) = (self.hold.max(secs), secs + 0.16);
        }
    }

    /// What was asked for a moment too soon is done as soon as it can be.
    pub(super) fn patience(&mut self, orders: &Orders, dt: f32) -> Orders {
        let mut o = *orders;
        self.eager = if o.struck_now { 0.35 } else { (self.eager - dt).max(0.0) };
        self.sure = (self.sure - dt).max(0.0);
        if let Some(i) = o.skill {
            self.wish = Some((i, 0.4));
        }
        o.skill = None;
        if let Some((i, left)) = self.wish {
            self.wish = (left > dt).then_some((i, left - dt));
            if i < 4 && self.roll <= 0.0 && self.arts.cools[i] <= 0.0 {
                (self.wish, o.skill) = (None, Some(i));
            }
        }
        o
    }

    /// Throws one of the lesser into the air. It can do nothing until it is down again.
    pub(super) fn toss(&mut self, i: usize, speed: f32) {
        let f = &mut self.foes[i];
        if f.up() && f.lesser() {
            f.rise = f.rise.max(speed);
            f.high = f.high.max(0.02);
            f.stagger = f.stagger.max(0.45);
        } else if f.up() && f.kind == Kind::Maw {
            f.stagger = f.stagger.max(0.45);
        }
    }

    /// Counts a blow against the footing of the great. True if that was what it took.
    pub(super) fn unbalance(&mut self, i: usize, amount: f32) -> bool {
        let f = &mut self.foes[i];
        let most = match f.kind {
            Kind::Brute => FOOTING.0,
            Kind::Warden => FOOTING.1,
            _ => return false,
        };
        // Not in the air, and not again while it is still reeling.
        if f.stagger > 0.0 || f.high > 0.0 {
            return false;
        }
        f.poise += amount;
        if f.poise < most * f.most {
            return false;
        }
        (f.poise, f.stagger) = (0.0, DAZE);
        true
    }

    /// What is left where somebody fell.
    pub(super) fn leave(&mut self, at: Vec2, size: f32) {
        if self.stains.len() >= 14 {
            self.stains.remove(0);
        }
        let k = self.luck();
        self.stains.push((at, size * (0.9 + 0.5 * k), 0.0));
        if self.luck() < 0.20 && self.orbs.len() < 4 {
            self.orbs.push(Orb { at, age: 0.0 });
        }
    }

    /// Slipping a blow at the last moment slows the world, and the next blow is sure to strike true.
    pub(super) fn perfect(&mut self, hero: Vec2) {
        self.graceful = true;
        (self.sure, self.crawl) = (1.8, self.crawl.max(0.55));
        self.arts.gain(12.0);
        self.cues.push(Cue::Word { at: hero, high: 2.2, words: "PERFECT!" });
        self.cues.push(Cue::Burst { at: hero, radius: 1.7 });
        self.sound("bless", 0.7);
    }

    /// Calls down the blessing that was kept first.
    pub(super) fn call_blessing(&mut self, here: Vec2) {
        if !self.fighting() {
            return;
        }
        if self.held.is_empty() {
            self.cues.push(Cue::Named("No blessings. Sister Ysolde sells them in Lastlight"));
            return;
        }
        let b = self.held.remove(0);
        let left = &mut self.blessed[b as usize];
        *left = (*left + KEPT).min(2.0 * KEPT);
        crate::web::spent(b as u32);
        self.arts.ward = self.arts.ward.max(0.6);
        self.crawl = self.crawl.max(0.30);
        self.quake = self.quake.max(0.7);
        for f in self.foes.iter_mut().filter(|f| f.kind != Kind::Warden && f.at.distance(here) < LIGHT + f.body()) {
            f.push += (f.at - here).normalize_or_zero() * 4.5;
            f.stagger = f.stagger.max(0.45);
        }
        self.cues.push(Cue::Bless { at: here, boon: b });
        self.say(b.title(), 1.8);
        self.sound("bless", 0.9);
        self.sound("nova1", 0.7);
    }

    /// Whatever goes on by itself: blessings, the life left lying about, and stains that fade.
    pub(super) fn tend(&mut self, hero: Vec2, dt: f32) {
        for left in &mut self.blessed {
            *left = (*left - dt).max(0.0);
        }
        if self.has(Boon::Storms) && self.fighting() {
            self.spark -= dt;
            if self.spark <= 0.0 {
                self.spark = SPARK.0;
                if let Some(i) = self.nearest(hero, SPARK.1) {
                    let at = self.foes[i].at;
                    let harm = self.who.power() * SPARK.2;
                    self.cues.push(Cue::Bolt { at });
                    self.strike(i, harm, at, 0.0);
                }
            }
        }
        for s in &mut self.stains {
            s.2 += dt;
        }
        self.stains.retain(|s| s.2 < 14.0);
        let mut drunk = 0;
        self.orbs.retain_mut(|o| {
            o.age += dt;
            let to = hero - o.at;
            if o.age > 0.5 && to.length() < 2.6 {
                o.at += to.normalize_or_zero() * (dt * 7.5).min(to.length());
            }
            let taken = o.age > 0.5 && to.length() < 0.6;
            drunk += u32::from(taken);
            !taken && o.age < 12.0
        });
        if drunk > 0 && self.life > 0.0 {
            let amount = (self.most - self.life).min(self.most * 0.08 * drunk as f32);
            self.life += amount;
            if amount > 0.5 {
                self.cues.push(Cue::Healed { amount });
            }
            self.sound("potion", 0.35);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Mood;
    use super::*;
    use crate::town::Town;

    fn facing(kind: Kind, at: Vec2) -> (Battle, Player, Town) {
        let mut b = Battle::default();
        b.begin(1);
        b.to_come.clear();
        b.call(kind, at);
        b.foes[0].mood = Mood::Hunting;
        (b, Player { at: Vec3::ZERO, yaw: 0.0, going: Vec3::ZERO }, Town::default())
    }

    fn step(b: &mut Battle, p: &mut Player, town: &Town, o: Orders) {
        b.act(&o, p, 1.0 / 60.0);
        b.run(vec2(p.at.x, p.at.z), town, 1.0 / 60.0);
        b.walk(p, o.way, &town.ground, 1.0 / 60.0);
    }

    #[test]
    fn the_third_blow_throws_the_lesser_and_not_the_great() {
        for (kind, flies) in [(Kind::Hag, true), (Kind::Brute, false)] {
            let (mut b, mut p, town) = facing(kind, vec2(0.0, 1.6));
            (b.foes[0].life, b.foes[0].most) = (9000.0, 9000.0);
            let mut top = 0.0f32;
            for _ in 0..150 {
                step(&mut b, &mut p, &town, Orders { strike: true, ..default() });
                top = top.max(b.foes[0].high);
                b.life = b.most;
            }
            assert_eq!(top > 0.35, flies, "{kind:?} rose {top}");
        }
    }

    #[test]
    fn whoever_is_in_the_air_strikes_nobody_and_comes_down() {
        let (mut b, mut p, town) = facing(Kind::Hag, vec2(0.0, 1.4));
        b.toss(0, 5.0);
        for _ in 0..30 {
            step(&mut b, &mut p, &town, Orders::default());
            assert!(!matches!(b.foes[0].mood, Mood::Striking(..)));
        }
        for _ in 0..60 {
            step(&mut b, &mut p, &town, Orders::default());
        }
        assert_eq!(b.foes[0].high, 0.0);
    }

    #[test]
    fn a_dodge_at_the_last_moment_slows_the_world_and_only_once_a_roll() {
        let (mut b, mut p, town) = facing(Kind::Hag, vec2(0.0, 6.0));
        step(&mut b, &mut p, &town, Orders { roll: true, ..default() });
        b.wound(10.0);
        step(&mut b, &mut p, &town, Orders::default());
        assert!(b.crawl > 0.4 && b.sure > 1.5 && b.life == b.most);
        b.crawl = 0.0;
        b.wound(10.0);
        step(&mut b, &mut p, &town, Orders::default());
        assert_eq!(b.crawl, 0.0);
        // Late in a roll it is only a dodge.
        let (mut b, mut p, town) = facing(Kind::Hag, vec2(0.0, 6.0));
        step(&mut b, &mut p, &town, Orders { roll: true, ..default() });
        for _ in 0..15 {
            step(&mut b, &mut p, &town, Orders::default());
        }
        b.wound(10.0);
        step(&mut b, &mut p, &town, Orders::default());
        assert!(b.crawl == 0.0 && b.life == b.most);
    }

    #[test]
    fn a_blessing_is_spent_and_does_what_it_says() {
        let (mut b, mut p, town) = facing(Kind::Hag, vec2(0.0, 2.0));
        b.held = vec![Boon::Stone, Boon::Storms];
        step(&mut b, &mut p, &town, Orders { bless: true, ..default() });
        assert!(b.held == [Boon::Storms] && b.has(Boon::Stone) && !b.has(Boon::Storms));
        for _ in 0..60 {
            step(&mut b, &mut p, &town, Orders::default());
        }
        let before = b.life;
        b.arts.ward = 0.0;
        b.wound(10.0);
        assert!((before - b.life - 5.0).abs() < 0.01, "{}", before - b.life);
        let full = b.foes[0].life;
        step(&mut b, &mut p, &town, Orders { bless: true, ..default() });
        for _ in 0..80 {
            step(&mut b, &mut p, &town, Orders::default());
        }
        assert!(b.held.is_empty() && b.foes.first().is_none_or(|f| f.life < full), "no lightning fell");
        // With none left nothing happens but a word.
        let was = b.blessed;
        b.call_blessing(Vec2::ZERO);
        assert_eq!(b.blessed, was);
    }

    #[test]
    fn a_blow_asked_for_too_soon_comes_all_the_same() {
        let (mut b, mut p, town) = facing(Kind::Brute, vec2(0.0, 1.9));
        step(&mut b, &mut p, &town, Orders { struck_now: true, ..default() });
        let mut longest = 0;
        for n in 0..70 {
            // One tap in the middle of the first blow, and no more.
            step(&mut b, &mut p, &town, Orders { struck_now: n == 24, ..default() });
            longest = longest.max(b.step);
        }
        assert_eq!(longest, 1);
    }

    #[test]
    fn every_guardian_has_all_its_ways_and_its_own_order() {
        let all: Vec<Vec<Plan>> = std::iter::once(None).chain((0..6).map(Some)).map(|l| (0..6).map(|t| manner(l, t)).collect()).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all.iter().skip(i + 1).all(|b| a != b), "two alike");
            assert!(a.contains(&Plan::Near) && a.windows(2).all(|w| w[0] != w[1]));
        }
    }
}
