//! The fight for the square: five waves out of the Rift, the last with its Warden. Nothing here knows
//! about pictures or sounds: it says what happened as a list of cues, and `show.rs` shows them. So the
//! whole fight can be played through by a test in a moment.

use bevy::prelude::*;

mod arts;
mod feel;
pub use arts::{Arts, LAPSE};
pub use feel::{Boon, Orb, CARRY};

use crate::camera::{heading, short};
use crate::ground::Ground;
use crate::town::Town;
use crate::hero::{BODY_WIDE, Player, SPEED};
use crate::heroes::{Hero, HEROES, Kind as Does};
use crate::moves::Blow;

pub const LIFE: f32 = 100.0;
/// No single blow takes more than this share of the hero's life.
pub const WORST: f32 = 0.18;
/// How far through its showing a blow lands.
pub const LANDS: f32 = 0.31;
/// How long a roll lasts, how fast it goes, and how long until the next.
pub const ROLL: f32 = 0.44;
const ROLL_SPEED: f32 = 8.2;
const ROLL_REST: f32 = 0.75;
/// How long the fallen lie there before the Rift has them back.
pub const LIE: f32 = 2.6;
pub const WAVES: usize = 5;
/// How early into a roll a blow has to be slipped for it to count as a perfect dodge.
const PERFECT: f32 = 0.17;
/// How long a Guardian is in the air, and how high over a foe's feet a word stands.
const LEAP: f32 = 0.95;
const TALL_WORD: f32 = 2.05;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Hag,
    Hexer,
    Brute,
    Maw,
    Warden,
}

pub struct Nature {
    pub model: &'static str,
    /// How large it stands beside the hero.
    pub size: f32,
    life: f32,
    speed: f32,
    body: f32,
    reach: f32,
    harm: f32,
    /// Seconds a blow takes, all of it, and the rest after one.
    blow: f32,
    rest: f32,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Hag, Kind::Hexer, Kind::Brute, Kind::Maw, Kind::Warden];

    pub fn nature(self) -> Nature {
        let n = |model, size, life, speed, body, reach, harm, blow, rest| Nature { model, size, life, speed, body, reach, harm, blow, rest };
        match self {
            Kind::Hag => n("hag", 0.98, 95.0, 3.3, 0.40, 1.55, 11.0, 1.45, 1.1),
            Kind::Hexer => n("hexer", 1.0, 75.0, 2.5, 0.40, 8.5, 12.0, 1.5, 1.9),
            Kind::Brute => n("riftbrute", 1.32, 460.0, 2.2, 0.62, 2.4, 18.0, 3.0, 1.5),
            Kind::Maw => n("maw", 0.95, 240.0, 3.0, 0.60, 1.9, 15.0, 2.0, 1.3),
            Kind::Warden => n("valkyrie", 1.5, 8000.0, 3.0, 0.70, 2.7, 15.0, 2.2, 1.0),
        }
    }
}

/// What is learned as each wave is held off.
const TOLD: [&str; 4] = [
    "The hags wear Lastlight's own shawls.",
    "The hexers are calling a name through the gate.",
    "It is the Warden's name. He held this door twenty years.",
    "Stand fast. Something answers to his name now.",
];

/// Who comes in each wave, and how many stand at once.
fn wave(n: usize) -> (&'static [Kind], usize) {
    use Kind::*;
    match n {
        1 => (&[Hag, Hag, Hexer, Hag, Hag], 4),
        2 => (&[Hag, Hag, Hexer, Hag, Hexer, Hag, Hag], 5),
        3 => (&[Brute, Hag, Hexer, Hag, Hag, Hexer], 5),
        4 => (&[Maw, Hexer, Hag, Maw, Hag, Hag, Brute], 5),
        _ => (&[Warden], 1),
    }
}

/// Where the Rift lets them through: before both gates, and at the mouth of each road.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    /// Coming up out of the floor.
    Rising(f32),
    Hunting,
    /// In the middle of a blow, and whether it has landed.
    Striking(f32, bool),
    /// Rushing along a line, for so long.
    Charging(f32, bool),
    /// In the air on its way from one place to another: how far through it.
    Leaping(f32, Vec2, Vec2),
    Fallen(f32),
}

pub struct Foe {
    pub id: u32,
    pub kind: Kind,
    pub at: Vec2,
    pub yaw: f32,
    pub life: f32,
    pub most: f32,
    pub mood: Mood,
    pub blow: Blow,
    /// 1 when just struck, falling to 0.
    pub reel: f32,
    harm: f32,
    push: Vec2,
    rest: f32,
    turn: usize,
    called: bool,
    /// Seconds for which it goes slowly.
    pub slow: f32,
    /// Seconds for which it can do nothing, how far it is off the floor, and how fast it rises.
    pub stagger: f32,
    pub high: f32,
    rise: f32,
    /// How often it has been struck on its way down, and whether this shove has met a wall already.
    juggled: u32,
    slammed: bool,
    /// What it has taken since it last lost its footing.
    poise: f32,
    /// Where it is going, and how long before it thinks again.
    step: Vec2,
    think: f32,
}

impl Foe {
    pub fn up(&self) -> bool {
        !matches!(self.mood, Mood::Fallen(_))
    }
    pub fn body(&self) -> f32 {
        self.kind.nature().body
    }
    /// Reeling so badly that anybody can see it.
    pub fn dazed(&self) -> bool {
        self.stagger > 0.35 && self.high <= 0.0 && self.up()
    }
}

/// Fire on its way through the air.
pub struct Shot {
    pub at: Vec2,
    pub going: Vec2,
    pub left: f32,
    harm: f32,
}

/// A stretch of floor about to be struck.
pub struct Mark {
    pub at: Vec2,
    pub radius: f32,
    pub age: f32,
    pub delay: f32,
    harm: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// Nothing has begun: the town is quiet.
    Calm,
    Fight,
    /// Between two waves.
    Rest(f32),
    Won,
    Lost,
}

/// Something that happened, for the eye and the ear.
pub enum Cue {
    Swing { at: Vec2, yaw: f32, blow: Blow },
    /// A shot leaves the hero's hands.
    Muzzle { at: Vec2 },
    /// `from` is where the blow came from, and a heavy one is one that throws.
    Hit { at: Vec2, from: Vec2, high: f32, amount: f32, great: bool, heavy: bool },
    /// A word over somebody's head.
    Word { at: Vec2, high: f32, words: &'static str },
    /// The gleam before a blow, red if it is a heavy one.
    Glint { at: Vec2, high: f32, heavy: bool },
    /// Lightning out of the sky.
    Bolt { at: Vec2 },
    /// A blessing comes down on the hero.
    Bless { at: Vec2, boon: Boon },
    /// Somebody comes down hard, or is driven into a wall.
    Thud { at: Vec2 },
    Hurt { amount: f32 },
    Healed { amount: f32 },
    Slam { at: Vec2, radius: f32 },
    Dawn { at: Vec2 },
    Cast { at: Vec2 },
    Rise { at: Vec2, great: bool },
    Fall { at: Vec2, kind: Kind },
    Roll { at: Vec2 },
    Ward { at: Vec2 },
    Stars { at: Vec2 },
    /// A ring of the hero's own light, this far across.
    Burst { at: Vec2, radius: f32 },
    /// Something great is on its way down.
    Falling { at: Vec2 },
    /// One beat of the Ultimate.
    Pulse { at: Vec2 },
    Counter { at: Vec2 },
    /// The name of what the hero has just done, in small words.
    Named(&'static str),
    Say(String, f32),
    Sound(&'static str, f32),
}

/// What the player wants done.
#[derive(Clone, Copy, Default)]
pub struct Orders {
    pub way: Vec2,
    pub strike: bool,
    pub struck_now: bool,
    pub roll: bool,
    pub ult: bool,
    /// Which of the four skills.
    pub skill: Option<usize>,
    pub fatal: bool,
    /// Held for as long as the block is wanted.
    pub block: bool,
    pub drink: bool,
    /// The blessing that was kept.
    pub bless: bool,
}

#[derive(Resource)]
pub struct Battle {
    pub phase: Phase,
    pub wave: usize,
    /// Times the Warden has fallen: each makes the next fight harder.
    pub depth: u32,
    pub foes: Vec<Foe>,
    pub shots: Vec<Shot>,
    pub marks: Vec<Mark>,
    pub cues: Vec<Cue>,
    /// Who is fighting, how much their gear adds, and how much life they have at most.
    pub who: &'static Hero,
    pub might: f32,
    pub most: f32,
    pub life: f32,
    pub drinks: u32,
    pub arts: Arts,
    /// The movement the hero is making, how long it takes, and whether it is one of the combo.
    form: Blow,
    form_secs: f32,
    combo: bool,
    /// How far through a blow the hero is, and which of the three it is.
    pub swing: f32,
    pub step: usize,
    landed: bool,
    since: f32,
    pub roll: f32,
    pub roll_rest: f32,
    roll_way: Vec2,
    pub reel: f32,
    /// Seconds since the fight was won or lost.
    pub ended: f32,
    /// How hard the picture shakes.
    pub quake: f32,
    /// How far the camera has jumped at what was struck, 1 falling to 0.
    pub punch: f32,
    /// For a moment after a heavy blow everything stands still, and then not again at once.
    hold: f32,
    hold_rest: f32,
    /// Seconds of slow motion, and how fast time goes this frame.
    pub crawl: f32,
    pace: f32,
    /// Seconds in which the next blow is sure to strike true, after a perfect dodge.
    pub sure: f32,
    /// This roll has been a perfect one already; something went by the hero in it.
    graceful: bool,
    near_miss: bool,
    /// A blow, and a skill, asked for a moment too soon.
    eager: f32,
    wish: Option<(usize, f32)>,
    /// The blessings carried, and how long each kind has left to run.
    pub held: Vec<Boon>,
    pub blessed: [f32; 5],
    spark: f32,
    /// Life left behind by the fallen, and the stains they leave: where, how large, how old.
    pub orbs: Vec<Orb>,
    pub stains: Vec<(Vec2, f32, f32)>,
    /// How many of the fallen are to be paid for: those felled in Fortune's light count twice.
    pub paid: u32,
    pub clock: f32,
    pub kills: u32,
    to_come: Vec<Kind>,
    /// Where the Rift lets them in.
    doors: [Vec2; 6],
    next: f32,
    ids: u32,
    seed: u64,
}

impl Default for Battle {
    fn default() -> Self {
        Self::of(crate::heroes::chosen())
    }
}

/// How many painted levels lie behind the one being fought.
fn further() -> f32 {
    crate::gate::level().unwrap_or(0) as f32
}

impl Battle {
    pub fn of(c: crate::heroes::Chosen) -> Self {
        let who = &HEROES[c.who];
        // Each painted level further on, the hero has grown: more than the Rift's own creatures have.
        let grown = further();
        let most = LIFE * who.vigour() * c.vigour * (1.0 + 0.10 * grown);
        Self {
            who, might: c.might * (1.0 + 0.12 * grown), most, phase: Phase::Calm, wave: 0, depth: 0, foes: Vec::new(), shots: Vec::new(), marks: Vec::new(), cues: Vec::new(),
            life: most, drinks: 3, arts: Arts::fresh(0.0), form: Blow::Cut, form_secs: 0.5, combo: true, swing: 0.0, step: 0, landed: false, since: 9.0, roll: 0.0, roll_rest: 0.0,
            roll_way: Vec2::Y, reel: 0.0, ended: 0.0, quake: 0.0, punch: 0.0, hold: 0.0, hold_rest: 0.0, crawl: 0.0, pace: 1.0,
            sure: 0.0, graceful: false, near_miss: false, eager: 0.0, wish: None, held: c.held(), blessed: [0.0; 5], spark: 0.0, orbs: Vec::new(), stains: Vec::new(), paid: 0,
            clock: 0.0, kills: 0, to_come: Vec::new(), doors: crate::town::DOORS, next: 0.0, ids: 0,
            seed: 0x5EED_1234_ABCD_0001,
        }
    }
}

fn way(yaw: f32) -> Vec2 {
    let h = heading(yaw);
    vec2(h.x, h.z)
}

fn at_now(p: &Player) -> Vec2 {
    vec2(p.at.x, p.at.z)
}

fn ease_in_out(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn yaw_to(v: Vec2) -> f32 {
    v.x.atan2(v.y)
}

impl Battle {
    /// The same fight with other luck.
    #[cfg(test)]
    fn seeded(seed: u64) -> Self {
        Self { seed: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, ..default() }
    }

    fn luck(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn fighting(&self) -> bool {
        matches!(self.phase, Phase::Fight | Phase::Rest(_))
    }

    /// The blow the hero is in the middle of.
    pub fn blow(&self) -> Blow {
        self.form
    }

    pub fn warden(&self) -> Option<&Foe> {
        self.foes.iter().find(|f| f.kind == Kind::Warden && f.up())
    }

    fn say(&mut self, words: impl Into<String>, secs: f32) {
        self.cues.push(Cue::Say(words.into(), secs));
    }
    fn sound(&mut self, name: &'static str, loud: f32) {
        self.cues.push(Cue::Sound(name, loud));
    }

    /// Opens the Rift, or takes the fight up again where it was lost.
    pub fn begin(&mut self, from: usize) {
        self.foes.clear();
        self.shots.clear();
        self.marks.clear();
        self.orbs.clear();
        self.stains.clear();
        (self.life, self.drinks, self.ended) = (self.most, 3, 0.0);
        (self.hold, self.crawl, self.sure, self.eager, self.wish) = (0.0, 0.0, 0.0, 0.0, None);
        self.arts = Arts::fresh(self.arts.ult.max(30.0));
        (self.swing, self.roll, self.reel) = (0.0, 0.0, 0.0);
        if from <= 1 {
            (self.clock, self.kills, self.paid) = (0.0, 0, 0);
        }
        self.open(from.max(1));
    }

    fn open(&mut self, n: usize) {
        self.wave = n;
        self.phase = Phase::Fight;
        self.to_come = wave(n).0.iter().rev().copied().collect();
        self.next = 0.8;
        if n == WAVES {
            self.say(format!("{} COMES", crate::gate::current().map_or("THE RIFT WARDEN", |g| g.guardian)), 3.0);
            self.sound("roar1", 0.9);
        } else {
            self.say(format!("WAVE {n} OF {WAVES}"), 2.2);
            self.sound("gate", 0.8);
        }
    }

    pub fn call(&mut self, kind: Kind, at: Vec2) {
        let n = kind.nature();
        // Each painted level is a little harder than the last.
        let level = crate::gate::level().unwrap_or(0) as f32;
        let k = 1.0 + 0.40 * self.depth as f32 + 0.04 * level;
        self.ids += 1;
        let great = kind == Kind::Warden;
        self.foes.push(Foe {
            id: self.ids, kind, at, yaw: yaw_to(-at), life: n.life * k * (1.0 + 0.07 * further()), most: n.life * k * (1.0 + 0.07 * further()), mood: Mood::Rising(0.0), blow: Blow::Cut, reel: 0.0,
            harm: (n.harm * (1.0 + 0.15 * self.depth as f32) * (1.0 + 0.07 * further())).min(LIFE * WORST), push: Vec2::ZERO, rest: 0.4, turn: 0, called: false, slow: 0.0, stagger: 0.0, high: 0.0, rise: 0.0, juggled: 0, slammed: false, poise: 0.0, step: at, think: 0.0,
        });
        self.cues.push(Cue::Rise { at, great });
        self.sound(if great { "roar2" } else { "soul1" }, 0.7);
    }

    /// Lets in whoever is still to come, and sees whether the wave is over.
    fn herald(&mut self, dt: f32, hero: Vec2) {
        match self.phase {
            Phase::Rest(left) => {
                self.life = (self.life + 0.05 * self.most * dt).min(self.most);
                self.phase = Phase::Rest(left - dt);
                if left <= dt {
                    self.open(self.wave + 1);
                }
            }
            Phase::Fight => {
                self.next -= dt;
                let up = self.foes.iter().filter(|f| f.up()).count();
                if self.next <= 0.0 && up < wave(self.wave).1 && !self.to_come.is_empty() {
                    let kind = self.to_come.pop().unwrap_or(Kind::Hag);
                    // Not on top of the hero, nor all through one door.
                    let k = (self.luck() * self.doors.len() as f32) as usize;
                    let free = |b: &Self, d: Vec2| d.distance(hero) > 4.5 && b.foes.iter().all(|f| f.at.distance(d) > 1.5);
                    let door = (0..self.doors.len()).map(|i| self.doors[(k + i) % self.doors.len()]).find(|d| free(self, *d)).unwrap_or(self.doors[k % self.doors.len()]);
                    let door = if kind == Kind::Warden { self.doors[if hero.x < 0.0 { 1 } else { 0 }] } else { door };
                    self.call(kind, door);
                    self.next = 1.3;
                } else if up == 0 && self.to_come.is_empty() {
                    self.shots.clear();
                    self.marks.clear();
                    if self.wave >= WAVES {
                        self.phase = Phase::Won;
                        let secs = self.clock as u32;
                        let done = crate::gate::current().map_or_else(|| "LASTLIGHT STANDS".to_owned(), |g| format!("{} FALLS", g.guardian));
                        self.say(format!("{done}    {}:{:02}", secs / 60, secs % 60), 9.0);
                        self.sound("bless", 0.9);
                    } else {
                        self.phase = Phase::Rest(3.5);
                        self.drinks = (self.drinks + 1).min(5);
                        let told = if crate::gate::current().is_some() { "THE RIFT DRAWS BREATH" } else { TOLD[(self.wave - 1).min(TOLD.len() - 1)] };
                        self.say(told, 3.4);
                        self.sound("level", 0.7);
                    }
                }
            }
            _ => {}
        }
    }

    /// Hurts the hero, unless mid-roll.
    fn wound(&mut self, amount: f32) {
        if self.roll > 0.0 {
            self.near_miss = true;
            return;
        }
        if !self.fighting() || self.life <= 0.0 {
            return;
        }
        let mut amount = amount.min(self.most * WORST);
        if self.arts.guard {
            if self.arts.parry() {
                return;
            }
            // Nothing at all gets through a guard that holds.
            let holds = self.arts.stop();
            self.quake = self.quake.max(0.2);
            self.sound(if holds { "slam1" } else { "crunch1" }, 0.6);
            if holds {
                return;
            }
        }
        if self.arts.ward > 0.0 || self.has(Boon::Stone) {
            amount *= 0.5;
        }
        self.life -= amount;
        self.reel = 1.0;
        self.quake = self.quake.max(0.6);
        self.cues.push(Cue::Hurt { amount });
        self.sound("hurt1", 0.7);
        if self.life <= 0.0 {
            self.life = 0.0;
            self.phase = Phase::Lost;
            self.swing = 0.0;
            self.say("YOU HAVE FALLEN", 9.0);
            self.sound("fallen", 0.9);
        }
    }

    fn strike(&mut self, i: usize, amount: f32, from: Vec2, shove: f32) {
        let great = self.luck() < 0.18 || self.sure > 0.0;
        let boost = if self.arts.ult_left > 0.0 { 2.0 } else { 1.0 } * if self.has(Boon::Wrath) { 1.35 } else { 1.0 };
        let amount = amount * self.might * boost * if great { 1.8 } else { 1.0 } * (0.92 + 0.16 * self.luck());
        self.hurt(i, amount, from, shove, great);
    }

    fn hurt(&mut self, i: usize, amount: f32, from: Vec2, shove: f32, great: bool) {
        let f = &mut self.foes[i];
        let n = f.kind.nature();
        let heavy = matches!(f.kind, Kind::Brute | Kind::Warden);
        f.life -= amount;
        f.reel = 1.0;
        let away = (f.at - from).normalize_or_zero();
        f.push += away * shove / if heavy { 7.0 } else { 1.0 };
        if shove > 3.0 {
            f.slammed = false;
        }
        // A hard blow breaks off what a lesser one was about to do.
        if f.lesser() {
            f.stagger = f.stagger.max(0.16);
            if f.high > 0.0 && f.juggled < 5 {
                // Struck in the air, it is held there a little longer.
                f.juggled += 1;
                f.rise = f.rise.max(2.3);
            }
        }
        let (at, kind, dead) = (f.at, f.kind, f.life <= 0.0);
        if dead {
            f.mood = Mood::Fallen(0.0);
            if !heavy {
                // Off its feet, and away from whoever did it.
                f.push += away * 2.4;
                f.rise = f.rise.max(if shove > 3.0 { 3.6 } else { 1.8 });
            }
        }
        let broken = !dead && self.unbalance(i, amount);
        self.cues.push(Cue::Hit { at, from, high: 1.25 * n.size + self.foes[i].high, amount, great, heavy: shove > 3.0 });
        if broken {
            self.cues.push(Cue::Word { at, high: TALL_WORD * n.size, words: if kind == Kind::Warden { "DAZED!" } else { "BROKEN!" } });
            self.sound("crunch1", 0.9);
        }
        self.arts.landed += 1;
        self.quake = self.quake.max(if great { 0.40 } else { 0.18 });
        self.punch = self.punch.max(if shove > 3.0 { 0.75 } else if great { 0.55 } else { 0.22 });
        self.stop(if broken { 0.12 } else if dead || shove > 3.0 { 0.075 } else if great { 0.06 } else { 0.034 });
        if dead {
            self.kills += 1;
            self.paid += if self.has(Boon::Fortune) { 2 } else { 1 };
            self.leave(at, n.size);
            self.arts.gain(if heavy { 10.0 } else { 1.0 });
            self.cues.push(Cue::Fall { at, kind });
            self.sound(match kind { Kind::Hag => "cult2", Kind::Hexer => "cult1", Kind::Maw => "bug1", Kind::Brute => "brute1", Kind::Warden => "roar1" }, 0.8);
            if kind == Kind::Warden {
                self.quake = 1.6;
                self.punch = 1.0;
                (self.hold, self.crawl) = (0.22, 1.3);
                // Whoever it called goes with it.
                for f in self.foes.iter_mut().filter(|f| f.up()) {
                    f.life = 0.0;
                    f.mood = Mood::Fallen(0.0);
                }
            } else if self.to_come.is_empty() && !self.foes.iter().any(Foe::up) {
                // The last of a wave is worth watching.
                self.crawl = self.crawl.max(0.55);
                self.punch = 1.0;
            }
        }
    }

    /// Everything the hero does besides walking. Call it before `walk`.
    pub fn act(&mut self, orders: &Orders, p: &mut Player, dt: f32) {
        let dt = self.tick(dt);
        let orders = &self.patience(orders, dt);
        self.since += dt;
        self.roll_rest = (self.roll_rest - dt).max(0.0);
        self.reel = (self.reel - dt * 3.5).max(0.0);
        // A painted level that has been held leads on to the next map by itself.
        if self.phase == Phase::Won && self.ended > 7.0 && crate::gate::level().is_some() {
            self.ended = f32::MIN;
            crate::web::next();
        }
        if orders.struck_now {
            match self.phase {
                Phase::Calm => self.begin(self.wave.max(1)),
                // In a painted level the way on is the next level, and the page knows the way.
                Phase::Won if self.ended > 1.6 && crate::gate::level().is_some() => crate::web::next(),
                Phase::Won if self.ended > 1.6 => {
                    self.depth += 1;
                    self.begin(1);
                }
                Phase::Lost if self.ended > 1.6 => self.begin(self.wave),
                _ => {}
            }
        }
        if matches!(self.phase, Phase::Won | Phase::Lost) {
            self.ended += dt;
        }
        if self.phase == Phase::Lost {
            return;
        }
        let here = vec2(p.at.x, p.at.z);
        if orders.roll && self.roll <= 0.0 && self.roll_rest <= 0.0 {
            (self.roll, self.roll_rest, self.graceful) = (ROLL, ROLL + ROLL_REST * if self.has(Boon::Gales) { 0.6 } else { 1.0 }, false);
            self.roll_way = if orders.way == Vec2::ZERO { way(p.yaw) } else { orders.way.normalize() };
            p.yaw = yaw_to(self.roll_way);
            self.swing = 0.0;
            self.cues.push(Cue::Roll { at: here });
            self.sound("dash1", 0.6);
        }
        self.roll = (self.roll - dt).max(0.0);
        if orders.drink && self.drinks > 0 && self.life < self.most && self.arts.potion <= 0.0 {
            self.drinks -= 1;
            self.arts.potion = arts::POTION;
            let amount = (self.most - self.life).min(self.most * 0.45);
            self.life += amount;
            self.cues.push(Cue::Healed { amount });
            self.sound("potion", 0.8);
        }
        self.arts_act(orders, p, dt);
        if orders.bless {
            self.call_blessing(here);
        }
        // The next blow begins as the last one ends, if it is still being asked for.
        if (orders.strike || self.eager > 0.0) && self.swing <= 0.0 && self.roll <= 0.0 && !self.arts.guard {
            self.step = if self.since < 0.55 { (self.step + 1) % 3 } else { 0 };
            self.swing = 0.001;
            (self.landed, self.eager) = (false, 0.0);
            let now = self.who.swing(self.step);
            // In the Ultimate the blows come faster.
            (self.form, self.form_secs, self.combo) = (now.pose, now.secs / if self.arts.ult_left > 0.0 { 1.4 } else { 1.0 }, true);
            self.arts.gain(3.0);
            // Towards whoever is nearest, if anyone is near enough to be meant.
            let far = if self.who.melee { 4.2 } else { self.who.range() };
            if let Some(f) = self.nearest(here, far) {
                p.yaw = yaw_to(self.foes[f].at - here);
            } else if orders.way != Vec2::ZERO {
                p.yaw = yaw_to(orders.way);
            }
            if self.who.melee {
                self.cues.push(Cue::Swing { at: here, yaw: p.yaw, blow: self.form });
                self.sound(["swing1", "swing2", "heavy1"][self.step], 0.6);
            }
        }
        if self.swing > 0.0 {
            self.swing += dt / self.form_secs;
            if self.swing >= LANDS && !self.landed {
                self.landed = true;
                let ahead = way(p.yaw);
                let crate::heroes::Swing { pose: blow, harm, reach, narrow, shots, big, .. } = self.who.swing(self.step);
                for &a in shots {
                    self.shoot(here, Vec2::from_angle(a).rotate(ahead) * if big > 1.5 { 11.0 } else { 12.6 }, self.who.range() / 12.6 + 0.15, harm, big, false);
                }
                if !shots.is_empty() {
                    self.cues.push(Cue::Muzzle { at: here + ahead * 0.6 });
                    self.sound(if self.step == 2 { "orb2" } else { "orb1" }, 0.5);
                }
                let hit: Vec<usize> = (0..self.foes.len())
                    .filter(|&i| {
                        let f = &self.foes[i];
                        let to = f.at - here;
                        shots.is_empty() && f.up() && !matches!(f.mood, Mood::Rising(t) if t < 0.4)
                            && (to.length() < f.body() + 0.7 || to.length() < reach + f.body() && to.normalize_or_zero().dot(ahead) > narrow)
                    })
                    .collect();
                let heavy = self.step == 2;
                for &i in &hit {
                    self.strike(i, harm, here, if heavy { 5.0 } else { 2.2 });
                    if heavy {
                        self.toss(i, 4.4);
                    }
                }
                if !hit.is_empty() || !shots.is_empty() {
                    self.sure = 0.0;
                }
                if !hit.is_empty() {
                    self.sound(if blow == Blow::Smash { "crunch1" } else { "hit1" }, 0.75);
                }
                if blow == Blow::Smash && shots.is_empty() {
                    let at = here + ahead * 1.6;
                    self.cues.push(Cue::Slam { at, radius: 1.3 });
                    self.sound("slam1", 0.55);
                }
            }
            if self.swing >= 1.0 {
                (self.swing, self.since) = (0.0, 0.0);
            }
        }
    }

    /// Moves the hero over the ground, however they are getting along.
    pub fn walk(&mut self, p: &mut Player, want: Vec2, ground: &Ground, dt: f32) {
        let dt = dt * self.pace;
        let mut want = want * SPEED * self.who.pace() * if self.has(Boon::Gales) { 1.25 } else { 1.0 };
        if self.phase == Phase::Lost {
            want = Vec2::ZERO;
        } else if self.arts.guard {
            want *= 0.45;
        } else if self.arts.fields.iter().any(|f| f.follows) {
            // The whirl goes where the hero goes.
            want *= 0.85;
        } else if self.arts.ray.is_some() {
            want *= 0.35;
        } else if self.swing > 0.0 {
            want *= if self.swing < 0.55 { 0.22 } else { 0.55 };
        }
        // Quick to start, quicker to stop.
        let grip = if want == Vec2::ZERO { 18.0 } else { 13.0 };
        p.going += (vec3(want.x, 0.0, want.y) - p.going) * (dt * grip).min(1.0);
        if self.roll > 0.0 {
            let k = 0.55 + 0.75 * self.roll / ROLL;
            p.going = vec3(self.roll_way.x, 0.0, self.roll_way.y) * ROLL_SPEED * k;
        }
        let was = vec2(p.at.x, p.at.z);
        let mut to = was + vec2(p.going.x, p.going.z) * dt;
        if self.who.melee && self.combo && self.swing > 0.05 && self.swing < 0.34 {
            // The step into a blow, which stops short of whoever it is meant for.
            let far = self.nearest(was, 4.2).map_or(0.0, |f| self.foes[f].at.distance(was) - self.foes[f].body() - 1.1);
            to += way(p.yaw) * far.clamp(0.0, 1.0) * dt * 5.0;
        }
        // Nobody walks through anybody, but a roll goes past.
        if self.roll <= 0.0 {
            for f in self.foes.iter().filter(|f| f.up() && f.high < 0.3 && !matches!(f.mood, Mood::Rising(_))) {
                let (off, least) = (to - f.at, f.body() + BODY_WIDE + 0.1);
                if off.length() < least {
                    to = f.at + off.normalize_or(Vec2::Y) * least;
                }
            }
        }
        if self.arts.rush.is_some() {
            // The rush is all the moving there is.
            self.rush(p, ground, BODY_WIDE, dt);
        } else {
            let at = ground.slide(was, to, BODY_WIDE);
            p.at = vec3(at.x, 0.0, at.y);
        }
        if self.arts.ray.is_some() && let Some(f) = self.nearest(at_now(p), 10.0) {
            // The ray swings round after whoever is nearest.
            let off = short(yaw_to(self.foes[f].at - at_now(p)) - p.yaw);
            p.yaw = short(p.yaw + off * (1.0 - (-dt * 7.0).exp()));
        } else if want != Vec2::ZERO && self.swing <= 0.0 && self.roll <= 0.0 {
            let off = short(yaw_to(want) - p.yaw);
            p.yaw = short(p.yaw + off * (1.0 - (-dt * 12.0).exp()));
        }
    }

    pub fn nearest(&self, at: Vec2, within: f32) -> Option<usize> {
        (0..self.foes.len())
            .filter(|&i| self.foes[i].up() && self.foes[i].at.distance(at) - self.foes[i].body() < within)
            .min_by(|&a, &b| self.foes[a].at.distance(at).total_cmp(&self.foes[b].at.distance(at)))
    }

    /// Everybody else, and everything in the air.
    pub fn run(&mut self, hero: Vec2, town: &Town, dt: f32) {
        let ground = &town.ground;
        self.doors = town.doors;
        let dt = dt * self.pace;
        if self.fighting() {
            self.clock += dt;
        }
        self.herald(dt, hero);
        let alive = self.life > 0.0;
        self.tend(hero, dt);
        let mut foes = std::mem::take(&mut self.foes);
        // No more than so many of the lesser come at the hero at once; the rest circle.
        let mut busy = foes.iter().filter(|f| f.lesser() && f.kind != Kind::Hexer && matches!(f.mood, Mood::Striking(..))).count();
        let turns = 2 + crate::gate::level().unwrap_or(0) / 3;
        let mut driven = Vec::new();
        for i in 0..foes.len() {
            // Room for one another.
            let mut apart = Vec2::ZERO;
            for (j, o) in foes.iter().enumerate() {
                let off = foes[i].at - o.at;
                let least = foes[i].body() + o.body() + 0.15;
                if i != j && o.up() && off.length() < least {
                    apart += off.normalize_or(vec2(0.6, 0.8)) * (least - off.length());
                }
            }
            let f = &mut foes[i];
            let n = f.kind.nature();
            f.reel = (f.reel - dt * 4.0).max(0.0);
            f.rest = (f.rest - dt).max(0.0);
            f.slow = (f.slow - dt).max(0.0);
            let was = f.at;
            f.at = ground.slide(was, was + f.push * dt, f.body());
            let hard = f.push.length();
            if hard > 3.0 && !f.slammed && f.kind != Kind::Warden && (f.at - was).dot(f.push) < 0.35 * hard * hard * dt && dt > 0.0 {
                // Driven into a wall.
                (f.slammed, f.push) = (true, f.push * -0.25);
                f.stagger = f.stagger.max(0.8);
                driven.push(f.id);
            }
            f.push *= (1.0 - dt * 7.0).max(0.0);
            if f.fall(dt) {
                self.cues.push(Cue::Thud { at: f.at });
            }
            let to = hero - f.at;
            let (far, dir) = (to.length(), to.normalize_or_zero());
            let face = |f: &mut Foe, quick: f32| {
                let off = short(yaw_to(dir) - f.yaw);
                f.yaw = short(f.yaw + off * (1.0 - (-dt * quick).exp()));
            };
            if f.stagger > 0.0 || f.high > 0.0 {
                f.stagger = (f.stagger - dt).max(0.0);
                if matches!(f.mood, Mood::Hunting | Mood::Striking(..) | Mood::Charging(..)) {
                    f.mood = Mood::Hunting;
                    f.rest = f.rest.max(0.3);
                    f.at = ground.slide(f.at, f.at + apart * 3.0 * dt, f.body());
                    continue;
                }
            }
            match f.mood {
                Mood::Rising(t) => {
                    face(f, 6.0);
                    let slow = if f.kind == Kind::Warden { 1.8 } else { 0.9 };
                    f.mood = if t >= 1.0 { Mood::Hunting } else { Mood::Rising(t + dt / slow) };
                }
                Mood::Fallen(t) => f.mood = Mood::Fallen(t + dt),
                Mood::Hunting => {
                    face(f, 7.0);
                    let reach = n.reach + BODY_WIDE;
                    // A hexer keeps its distance; the rest come on.
                    let go = if !alive {
                        Vec2::ZERO
                    } else if f.kind == Kind::Hexer && far < 4.0 {
                        -dir
                    } else if far > if f.kind == Kind::Hexer { 7.0 } else { reach * 0.8 } {
                        // Round the house rather than into it, thought over a few times a second.
                        f.think -= dt;
                        if f.think <= 0.0 || f.step.distance(f.at) < 0.2 {
                            f.think = 0.25;
                            f.step = town.paths.next(ground, f.at, hero, f.body());
                        }
                        if f.step.distance(hero) < 0.6 { dir } else { (f.step - f.at).normalize_or_zero() }
                    } else if f.kind == Kind::Hexer || f.lesser() && busy >= turns {
                        dir.perp() * if f.id.is_multiple_of(2) { 0.45 } else { -0.45 }
                    } else {
                        Vec2::ZERO
                    };
                    let step = go * n.speed * (1.0 - 0.7 * f.reel) * if f.slow > 0.0 { 0.5 } else { 1.0 } + apart * 5.0;
                    f.at = ground.slide(f.at, f.at + step * dt, f.body());
                    // Nor do they walk into the hero.
                    let (off, least) = (f.at - hero, f.body() + BODY_WIDE + 0.1);
                    if alive && self.roll <= 0.0 && off.length() < least {
                        f.at = ground.slide(f.at, hero + off.normalize_or(Vec2::Y) * least, f.body());
                    }
                    let great = f.kind == Kind::Warden;
                    let waits = f.lesser() && f.kind != Kind::Hexer && busy >= turns;
                    if alive && f.rest <= 0.0 && !waits && far < if great { 9.0 } else { reach } {
                        busy += usize::from(f.lesser() && f.kind != Kind::Hexer);
                        self.wind_up(f, hero, far, reach);
                    }
                }
                Mood::Striking(t, landed) => {
                    if t < LANDS * 0.7 {
                        face(f, 5.0);
                    }
                    let quick = if f.kind == Kind::Warden && f.life < f.most * 0.5 { 1.25 } else { 1.0 };
                    let t2 = t + dt / n.blow * quick;
                    let now = t2 >= LANDS && !landed;
                    if now {
                        self.land(f, hero, far);
                    }
                    f.mood = if t2 >= 1.0 { Mood::Hunting } else { Mood::Striking(t2, landed || now) };
                    if t2 >= 1.0 {
                        f.rest = n.rest * if quick > 1.0 { 0.7 } else { 1.0 };
                    }
                }
                Mood::Leaping(t, from, to) => {
                    let t2 = t + dt / LEAP;
                    f.at = ground.slide(f.at, from.lerp(to, ease_in_out(t2.min(1.0))), f.body());
                    f.high = if t2 >= 1.0 { 0.0 } else { 2.3 * (t2 * std::f32::consts::PI).sin() };
                    // The weapon comes down with it, and has to be got up again.
                    f.mood = if t2 >= 1.0 { Mood::Striking(LANDS, true) } else { Mood::Leaping(t2, from, to) };
                    f.rest = n.rest + 0.2;
                }
                Mood::Charging(left, hit) => {
                    let (ahead, was) = (way(f.yaw), f.at);
                    f.at = ground.slide(f.at, f.at + ahead * 11.0 * dt, f.body());
                    let crash = dt > 0.0 && f.at.distance(was) < 4.0 * dt;
                    let hits = !hit && far < 1.5;
                    if hits {
                        self.wound(f.harm);
                    }
                    f.mood = if left <= dt || crash { Mood::Hunting } else { Mood::Charging(left - dt, hit || hits) };
                    f.rest = n.rest + 0.5;
                    if crash {
                        // Straight into a wall: a moment for whoever led it there.
                        f.stagger = 1.6;
                        self.cues.push(Cue::Slam { at: f.at + ahead * 0.6, radius: 1.6 });
                        self.cues.push(Cue::Word { at: f.at, high: TALL_WORD * n.size, words: "DAZED!" });
                        self.sound("slam1", 0.8);
                        self.quake = self.quake.max(0.9);
                    }
                }
            }
            if f.kind == Kind::Warden && f.life < f.most * 0.5 && !f.called && f.up() {
                f.called = true;
                self.say("THE WARDEN CALLS FOR AID", 2.2);
                self.sound("roar1", 0.8);
                self.to_come = vec![Kind::Hag, Kind::Hag];
            }
        }
        foes.retain(|f| !matches!(f.mood, Mood::Fallen(t) if t > LIE));
        // Those called while the others moved.
        foes.append(&mut self.foes);
        self.foes = foes;
        for id in driven {
            if let Some(i) = self.foes.iter().position(|f| f.id == id && f.up()) {
                let at = self.foes[i].at;
                self.cues.push(Cue::Thud { at });
                self.cues.push(Cue::Word { at, high: TALL_WORD * self.foes[i].kind.nature().size, words: "CRUSHED!" });
                self.sound("slam1", 0.6);
                let harm = self.who.power() * 0.8;
                self.strike(i, harm, at, 0.0);
            }
        }
        if self.wave == WAVES && self.phase == Phase::Fight && self.next <= 0.0 && self.warden().is_some()
            && let Some(kind) = self.to_come.pop()
        {
            self.call(kind, self.doors[if self.to_come.is_empty() { 3 } else { 4 }]);
        }

        self.thralls(hero, town, dt);

        let mut hurt = 0.0f32;
        self.shots.retain_mut(|s| {
            s.at += s.going * dt;
            s.left -= dt;
            let hit = s.at.distance(hero) < 0.55;
            if hit {
                hurt = hurt.max(s.harm);
            }
            // A roll goes through the fire.
            s.left > 0.0 && !hit && ground.clear(s.at, 1.0) > 0.05
        });
        let mut slams = Vec::new();
        self.marks.retain_mut(|m| {
            m.age += dt;
            if m.age < m.delay {
                return true;
            }
            if m.at.distance(hero) < m.radius + 0.2 {
                hurt = hurt.max(m.harm);
            }
            slams.push((m.at, m.radius));
            false
        });
        for (at, radius) in slams {
            self.cues.push(Cue::Slam { at, radius });
            self.sound("slam2", 0.7);
            self.quake = self.quake.max(0.5);
        }
        // What lands in the same instant counts as one blow.
        if hurt > 0.0 {
            self.wound(hurt);
        }
        if std::mem::take(&mut self.arts.countered) && self.fighting() {
            self.counter(hero);
        }
        if let Some(held) = self.arts.stopped.take() {
            self.cues.push(Cue::Word { at: hero, high: 2.2, words: if held { "BLOCKED" } else { "GUARD BROKEN" } });
            self.cues.push(Cue::Ward { at: hero });
        }
        if std::mem::take(&mut self.near_miss) && self.roll > ROLL - PERFECT && !self.graceful && self.fighting() {
            self.perfect(hero);
        }
    }

    /// Begins whatever a foe does next, and marks the floor if it is heavy.
    fn wind_up(&mut self, f: &mut Foe, hero: Vec2, far: f32, reach: f32) {
        f.turn += 1;
        let lands = f.kind.nature().blow * LANDS;
        let mark = |at: Vec2, radius: f32, delay: f32| Mark { at, radius, age: 0.0, delay, harm: f.harm };
        f.blow = match f.kind {
            Kind::Hag => if f.turn.is_multiple_of(2) { Blow::BackCut } else { Blow::Cut },
            Kind::Hexer => Blow::Cast,
            Kind::Maw => Blow::Bite,
            Kind::Brute => {
                self.marks.push(mark(f.at + (hero - f.at).clamp_length_max(1.9), 1.7, lands));
                Blow::Smash
            }
            // Each Guardian has a manner of its own.
            Kind::Warden => match feel::manner(crate::gate::level(), f.turn) {
                feel::Plan::Sky => {
                    // Three blows out of the sky, following the hero.
                    for k in 0..3 {
                        let off = vec2((self.luck() - 0.5) * 2.6, (self.luck() - 0.5) * 2.6) * k as f32 * 0.7;
                        self.marks.push(mark(hero + off, 1.55, lands + 0.35 * k as f32));
                    }
                    Blow::Smash
                }
                feel::Plan::Ring => {
                    // All round it, first near and then further off: in close is the place to be.
                    for k in 0..9 {
                        let d = Vec2::from_angle(std::f32::consts::TAU * k as f32 / 9.0);
                        self.marks.push(mark(f.at + d * 3.4, 1.15, lands + 0.12));
                    }
                    Blow::Smash
                }
                feel::Plan::Line => {
                    // The floor breaks open towards the hero, a piece at a time.
                    let d = (hero - f.at).normalize_or(way(f.yaw));
                    for k in 0..6 {
                        self.marks.push(mark(f.at + d * (1.5 + 1.45 * k as f32), 1.05, lands + 0.11 * k as f32));
                    }
                    Blow::Smash
                }
                feel::Plan::Leap if far > 2.6 => {
                    self.marks.push(mark(hero, 2.1, LEAP));
                    f.mood = Mood::Leaping(0.0, f.at, hero);
                    self.sound("roar2", 0.5);
                    self.cues.push(Cue::Glint { at: f.at, high: 2.2, heavy: true });
                    f.blow = Blow::Smash;
                    return;
                }
                feel::Plan::Fan => Blow::Cast,
                // Far off, it charges; close by, it strikes.
                _ if far > 3.0 && far > reach => Blow::Charge,
                feel::Plan::Rush => Blow::Cut,
                _ => if f.turn.is_multiple_of(2) { Blow::Thrust } else { Blow::Cut },
            },
        };
        let heavy = matches!(f.blow, Blow::Smash | Blow::Charge);
        self.cues.push(Cue::Glint { at: f.at + way(f.yaw) * 0.35, high: 1.55 * f.kind.nature().size, heavy });
        f.mood = Mood::Striking(0.0, false);
        let near = f.kind == Kind::Warden || f.kind == Kind::Brute;
        self.sound(if near { "heavy2" } else if f.kind == Kind::Hexer { "orb1" } else { "claw1" }, 0.35);
    }

    /// The moment a foe's blow lands.
    fn land(&mut self, f: &mut Foe, hero: Vec2, far: f32) {
        let ahead = way(f.yaw);
        match f.blow {
            Blow::Cast => {
                let n = if f.kind == Kind::Warden { 5 } else { 1 };
                for k in 0..n {
                    let d = Vec2::from_angle((k as f32 - (n - 1) as f32 / 2.0) * 0.30).rotate((hero - f.at).normalize_or(ahead));
                    self.shots.push(Shot { at: f.at + d * (f.body() + 0.3), going: d * if n > 1 { 6.2 } else { 6.8 }, left: 2.2, harm: f.harm });
                }
                self.cues.push(Cue::Cast { at: f.at + ahead * 0.5 });
                self.sound("bolt1", 0.5);
            }
            // The marks on the floor do the harm.
            Blow::Smash => {}
            Blow::Charge => {
                f.yaw = yaw_to(hero - f.at);
                f.mood = Mood::Charging(0.55, false);
                self.sound("dash2", 0.8);
            }
            _ => {
                if far < f.kind.nature().reach + BODY_WIDE + 0.25 && (hero - f.at).normalize_or_zero().dot(ahead) > 0.35 {
                    self.wound(f.harm);
                }
            }
        }
    }

    /// Plays by itself: for the tests, and for the page when it is asked to.
    pub fn pilot(&self, p: &Player, town: &Town) -> Orders {
        let here = vec2(p.at.x, p.at.z);
        let mut o = Orders { drink: self.life < self.most * 0.42, ..default() };
        o.struck_now = matches!(self.phase, Phase::Calm | Phase::Lost);
        let Some(i) = self.nearest(here, 99.0) else { return o };
        let f = &self.foes[i];
        let to = f.at - here;
        let far = to.length();
        let near = far < f.body() + if self.who.melee { 1.9 } else { 6.0 };
        if !near {
            o.way = (town.paths.next(&town.ground, here, f.at, BODY_WIDE) - here).normalize_or_zero();
        } else if !self.who.melee && far < 3.2 {
            // Whoever shoots gives ground, and goes round when there is no more of it.
            let (back, round) = (-to.normalize_or(Vec2::Y), to.perp().normalize_or(Vec2::X));
            o.way = if town.ground.clear(here + back * 1.4, 0.3) > 0.8 { back } else { (back * 0.3 + round).normalize() };
        }
        o.strike = near;
        o.ult = self.arts.ult >= 100.0 && far < 4.5;
        o.bless = !self.held.is_empty() && self.warden().is_some() && self.blessed == [0.0; 5];
        o.fatal = self.arts.charge >= 100.0 && far < 5.0;
        o.skill = (0..4).find(|&i| {
            let ripe = match self.who.skills[i].3 {
                Does::Ward { .. } => self.life < self.most * 0.7,
                Does::Dash { .. } => if self.who.melee { far > 2.5 && far < 5.5 } else { far < 2.4 },
                Does::Nova { radius, .. } | Does::Whirl { radius, .. } => far < radius / crate::heroes::STEPS * 0.8,
                Does::Volley { .. } | Does::Trap { .. } => far < 3.2,
                Does::Storm { heal, .. } if heal > 0.0 => far < 2.4,
                _ => far < 6.5,
            };
            ripe && self.arts.cools[i] <= 0.0
        });
        let danger = self.marks.iter().find(|m| m.at.distance(here) < m.radius + 0.3 && m.delay - m.age < 0.32).map(|m| m.at)
            .or_else(|| self.shots.iter().find(|s| s.at.distance(here) < 1.5 && (here - s.at).dot(s.going) > 0.0).map(|s| s.at + s.going.perp()));
        if let Some(from) = danger {
            o.roll = true;
            o.way = (here - from).normalize_or(to.perp().normalize_or(Vec2::X));
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a whole fight at sixty frames a second. Gives how it ended, its length, and the Warden's.
    fn play(seed: u64, orders: impl Fn(&Battle, &Player, &Town, u32) -> Orders) -> (Phase, f32, f32, f32) {
        play_as(crate::heroes::DAWNSWORN, &Town::default(), seed, orders)
    }

    fn play_as(who: usize, town: &Town, seed: u64, orders: impl Fn(&Battle, &Player, &Town, u32) -> Orders) -> (Phase, f32, f32, f32) {
        let ground = &town.ground;
        let mut b = Battle { who: &HEROES[who], ..Battle::seeded(seed) };
        b.most = LIFE * b.who.vigour();
        b.life = b.most;
        let mut p = Player { at: vec3(0.0, 0.0, 3.4), yaw: std::f32::consts::PI, going: Vec3::ZERO };
        let (dt, mut warden, mut worst) = (1.0 / 60.0, 0.0, 0.0f32);
        for n in 0..60 * 60 * 12 {
            let before = b.life;
            let o = orders(&b, &p, town, n);
            b.act(&o, &mut p, dt);
            b.walk(&mut p, o.way, ground, dt);
            let here = vec2(p.at.x, p.at.z);
            b.run(here, town, dt);
            worst = worst.max((before - b.life) / b.most * LIFE);
            assert!(ground.clear(here, 0.3) > BODY_WIDE - 0.06, "the hero is in a wall at {here}");
            for f in &b.foes {
                assert!(f.at.is_finite() && ground.clear(f.at, 0.3) > 0.1, "{:?} is in a wall at {}", f.kind, f.at);
            }
            warden += if b.warden().is_some() { dt } else { 0.0 };
            b.cues.clear();
            if matches!(b.phase, Phase::Won | Phase::Lost) {
                break;
            }
        }
        (b.phase, b.clock, warden, worst)
    }

    #[test]
    fn a_careful_hero_wins_and_the_warden_takes_about_a_minute() {
        let (mut won, mut long, mut time) = (0, 0.0, 0.0);
        for seed in 1..=20 {
            let (end, clock, warden, worst) = play(seed, |b, p, town, _| b.pilot(p, town));
            println!("seed {seed}: {end:?} after {clock:.0} s, warden {warden:.0} s, worst blow {worst:.1}");
            assert!(worst <= LIFE * WORST + 0.01);
            assert!(end != Phase::Fight, "seed {seed}: it never ended");
            if end == Phase::Won {
                (won, long, time) = (won + 1, long + warden, time + clock);
            }
        }
        let n = won as f32;
        println!("won {won} of 20, in {:.0} s, warden {:.0} s", time / n, long / n);
        assert!(won >= 12, "too hard: {won} of 20");
        assert!((45.0..=95.0).contains(&(long / n)), "the Warden took {}", long / n);
    }

    /// The pilot plays plainly, so whoever it can win with, a person can.
    #[test]
    fn all_twelve_can_win_through_every_level() {
        for (who, hero) in HEROES.iter().enumerate() {
            let (mut won, mut long, mut time) = (0, 0.0, 0.0);
            for seed in 0..12 {
                let town = Town::level(seed as usize % crate::place::LEVELS);
                let (end, clock, warden, worst) = play_as(who, &town, seed + 40, |b, p, town, _| b.pilot(p, town));
                assert!(worst <= LIFE * WORST + 0.01 && end != Phase::Fight, "{} never ended", hero.name);
                if end == Phase::Won {
                    (won, long, time) = (won + 1, long + warden, time + clock);
                }
            }
            let n = won.max(1) as f32;
            println!("{:12} won {won} of 12 in {:.0} s, the Guardian took {:.0} s", hero.name, time / n, long / n);
            assert!(won >= 7, "too hard for the {}", hero.name);
            assert!((40.0..=100.0).contains(&(long / n)), "the Guardian took {}", long / n);
        }
    }

    #[test]
    fn every_skill_of_every_hero_strikes_somebody() {
        for (who, hero) in HEROES.iter().enumerate() {
            for i in 0..4 {
                let (mut b, mut p, town) = face_a(Kind::Brute, 2.4);
                (b.who, b.most) = (&HEROES[who], 90.0);
                b.life = 40.0;
                let full = b.foes[0].life;
                b.act(&Orders { skill: Some(i), ..default() }, &mut p, 1.0 / 60.0);
                for _ in 0..150 {
                    b.act(&Orders::default(), &mut p, 1.0 / 60.0);
                    b.walk(&mut p, Vec2::ZERO, &town.ground, 1.0 / 60.0);
                    let here = vec2(p.at.x, p.at.z);
                    b.thralls(here, &town, 1.0 / 60.0);
                    (b.hold, b.crawl) = (0.0, 0.0);
                }
                let does = &hero.skills[i];
                let helped = if matches!(does.3, Does::Ward { .. }) { b.life > 50.0 } else { b.foes[0].life < full };
                assert!(helped && b.arts.cools[i] > 0.0, "{} of the {} did nothing", does.0, hero.name);
            }
        }
    }

    #[test]
    fn someone_who_only_stands_there_falls() {
        let (end, ..) = play(3, |_, _, _, n| Orders { struck_now: n == 0, ..default() });
        assert_eq!(end, Phase::Lost);
    }

    #[test]
    fn nothing_begins_until_it_is_asked_for_and_a_fall_can_be_undone() {
        let town = Town::default();
        let mut b = Battle::default();
        let mut p = Player { at: vec3(0.0, 0.0, 3.4), yaw: 0.0, going: Vec3::ZERO };
        for _ in 0..600 {
            b.act(&Orders::default(), &mut p, 0.016);
            b.run(vec2(0.0, 3.4), &town, 0.016);
        }
        assert!(b.phase == Phase::Calm && b.foes.is_empty());
        b.begin(3);
        b.wound(17.0);
        b.life = 1.0;
        b.wound(17.0);
        assert_eq!(b.phase, Phase::Lost);
        for _ in 0..200 {
            b.act(&Orders::default(), &mut p, 0.016);
        }
        b.act(&Orders { struck_now: true, ..default() }, &mut p, 0.016);
        assert!(b.phase == Phase::Fight && b.wave == 3 && b.life == LIFE);
    }

    #[test]
    fn a_roll_goes_through_blows() {
        let mut b = Battle::default();
        let mut p = Player { at: Vec3::ZERO, yaw: 0.0, going: Vec3::ZERO };
        b.begin(1);
        b.act(&Orders { roll: true, ..default() }, &mut p, 0.016);
        b.wound(10.0);
        assert_eq!(b.life, LIFE);
    }

    /// A hero at the middle of the floor with a brute in front, already up.
    fn face_a(kind: Kind, far: f32) -> (Battle, Player, Town) {
        let mut b = Battle::default();
        let p = Player { at: Vec3::ZERO, yaw: 0.0, going: Vec3::ZERO };
        b.begin(1);
        b.to_come.clear();
        b.call(kind, vec2(0.0, far));
        b.foes[0].mood = Mood::Hunting;
        (b, p, Town::default())
    }

    fn pass(b: &mut Battle, p: &mut Player, town: &Town, o: Orders, secs: f32) {
        for n in 0..(secs * 60.0) as u32 {
            let o = if n == 0 { o } else { Orders { block: o.block, ..default() } };
            b.act(&o, p, 1.0 / 60.0);
            b.walk(p, o.way, &town.ground, 1.0 / 60.0);
        }
    }

    #[test]
    fn each_skill_does_its_work_and_then_has_to_wait() {
        let (mut b, mut p, town) = face_a(Kind::Brute, 4.0);
        b.life = 50.0;
        pass(&mut b, &mut p, &town, Orders { skill: Some(0), ..default() }, 0.1);
        b.wound(10.0);
        assert!((b.life - 65.0).abs() < 0.01, "a heal of 20 and then half of 10: {}", b.life);
        let full = b.foes[0].life;
        pass(&mut b, &mut p, &town, Orders { skill: Some(1), ..default() }, 0.5);
        assert!(b.foes[0].life < full && p.at.z > 3.0, "the charge: {} at {}", b.foes[0].life, p.at.z);
        for i in [2, 3] {
            let before = b.foes[0].life;
            pass(&mut b, &mut p, &town, Orders { skill: Some(i), ..default() }, 1.0);
            assert!(b.foes[0].life < before, "skill {i} missed");
        }
        assert!(b.arts.cools.iter().all(|&c| c > 0.0));
        let before = b.foes[0].life;
        pass(&mut b, &mut p, &town, Orders { skill: Some(3), ..default() }, 1.0);
        assert_eq!(b.foes[0].life, before);
    }

    #[test]
    fn the_ultimate_strikes_of_its_own_accord_for_six_seconds() {
        let (mut b, mut p, town) = face_a(Kind::Brute, 2.0);
        b.arts.ult = 100.0;
        let before = b.foes[0].life;
        pass(&mut b, &mut p, &town, Orders { ult: true, ..default() }, 2.0);
        assert!(b.foes[0].life < before - 100.0 && b.arts.ult < 1.0 && b.arts.ult_left > 3.5);
        pass(&mut b, &mut p, &town, Orders::default(), 6.0);
        assert_eq!(b.arts.ult_left, 0.0);
    }

    #[test]
    fn a_full_charge_kills_the_lesser_and_wounds_the_guardian() {
        for (kind, dies, share) in [(Kind::Hag, true, 1.0), (Kind::Warden, false, 0.07)] {
            let (mut b, mut p, town) = face_a(kind, 5.0);
            b.arts.charge = 100.0;
            let before = b.foes[0].life;
            pass(&mut b, &mut p, &town, Orders { fatal: true, ..default() }, 0.6);
            let lost = before - b.foes.first().map_or(0.0, |f| f.life.max(0.0));
            assert!(b.foes.first().is_none_or(|f| !f.up()) == dies && lost >= before * share - 0.1, "{kind:?} lost {lost} of {before}");
            assert!(b.arts.charge < 1.0 && p.at.z > 2.0, "{kind:?}: charge {} at {}", b.arts.charge, p.at.z);
        }
    }

    #[test]
    fn a_block_stops_every_blow_until_it_breaks_and_a_timely_one_turns_it_back() {
        let (mut b, mut p, town) = face_a(Kind::Hag, 2.0);
        let held = Orders { block: true, ..default() };
        pass(&mut b, &mut p, &town, held, 0.1);
        let before = b.foes[0].life;
        b.wound(10.0);
        b.run(Vec2::ZERO, &town, 0.0);
        assert!(b.life == LIFE && b.foes[0].life < before, "not turned back");
        let mut taken = 0;
        while b.arts.guard {
            assert_eq!(b.life, LIFE, "something got through");
            b.wound(10.0);
            taken += 1;
        }
        assert!(taken > 5 && b.life < LIFE, "the guard broke after {taken}, and that blow landed: {}", b.life);
        // It cannot be held for ever.
        b.arts = Arts::fresh(0.0);
        pass(&mut b, &mut p, &town, held, 3.2);
        assert!(!b.arts.guard);
    }
}
