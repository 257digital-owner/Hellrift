//! Playable classes and the player character.

use macroquad::prelude::*;

use serde::{Deserialize, Serialize};

use crate::boons::{Blessing, Boon};
use crate::evolve::{Attr, Perk};
use crate::gait::Gait;
use crate::gear::{Item, Stats};
use crate::look::Look;
use crate::save::Hero;
use crate::stones::Stone;

/// How long an attack animation lasts, in seconds.
/// How long a blow is shown for; long enough to watch the arm go up and come down.
pub const SWING: f32 = 0.34;
/// The heavy third blow takes longer.
pub const SWING_HEAVY: f32 = 0.46;
/// How long a dodge lasts, and how fast it goes.
pub const ROLL: f32 = 0.40;
pub const ROLL_SPEED: f32 = 520.0;
/// How long the Ultimate lasts, in seconds.
pub const ULT_SECS: f32 = 6.0;
/// The Ultimate charges at most this fast: about 45 seconds of fighting from
/// empty to full, whatever the class or the size of the crowd.
const ULT_PER_SEC: f32 = 2.2;
/// How much unused charge allowance can be saved up, for elites and skills.
const ULT_BANK: f32 = 8.0;

// ---------------------------------------------------------------- classes
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Class {
    Barbarian,
    Wizard,
    Monk,
    Necromancer,
    DemonHunter,
    Crusader,
    Druid,
    Sorceress,
    Paladin,
    Hexer,
    Huntress,
    Assassin,
    /// The Golden Mask, for whoever has finished everything there is to finish.
    Mask,
    /// Duce The Maker, for whoever has done all of his quests.
    Duce,
    /// Dea O'Duble, the Great Stormcaller, for whoever has done all of his storm quests.
    Dea,
    /// El Figre The Annunaki, for whoever has finished the Oblivion Gate.
    Figre,
}

impl Class {
    /// Which of the first six fights most like this one: it lends its sounds and the shape of its
    /// effects, in the class's own colours.
    pub fn kin(self) -> Class {
        match self {
            Class::Druid | Class::Duce => Class::Barbarian,
            Class::Sorceress | Class::Mask | Class::Dea => Class::Wizard,
            Class::Paladin | Class::Figre => Class::Crusader,
            Class::Hexer => Class::Necromancer,
            Class::Huntress | Class::Assassin => Class::DemonHunter,
            own => own,
        }
    }
    /// Whether this is one of those who joined later.
    pub fn champion(self) -> bool {
        self.kin() != self
    }
}

#[cfg(test)]
impl Class {
    pub const ALL: [Class; HEROES] = CLASSES;
}

pub struct ClassDef {
    pub name: &'static str,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub range: f32,
    pub attacks_per_sec: f32,
    pub melee: bool,
    pub color: Color,
}

pub fn class_def(c: Class) -> ClassDef {
    match c {
        Class::Barbarian => ClassDef {
            name: "Ravager", hp: 150.0, speed: 235.0, damage: 22.0, range: 95.0,
            attacks_per_sec: 1.6, melee: true, color: Color::new(0.85, 0.35, 0.20, 1.0),
        },
        Class::Wizard => ClassDef {
            name: "Stormcaller", hp: 95.0, speed: 225.0, damage: 19.0, range: 460.0,
            attacks_per_sec: 1.9, melee: false, color: Color::new(0.35, 0.65, 1.00, 1.0),
        },
        Class::Monk => ClassDef {
            name: "Sunfist", hp: 120.0, speed: 265.0, damage: 17.0, range: 85.0,
            attacks_per_sec: 2.4, melee: true, color: Color::new(0.95, 0.75, 0.25, 1.0),
        },
        Class::Necromancer => ClassDef {
            name: "Gravewright", hp: 105.0, speed: 220.0, damage: 20.0, range: 430.0,
            attacks_per_sec: 1.5, melee: false, color: Color::new(0.45, 0.95, 0.55, 1.0),
        },
        Class::DemonHunter => ClassDef {
            name: "Duskstalker", hp: 110.0, speed: 250.0, damage: 14.0, range: 500.0,
            attacks_per_sec: 2.6, melee: false, color: Color::new(0.75, 0.35, 0.95, 1.0),
        },
        Class::Crusader => ClassDef {
            name: "Aegisborn", hp: 165.0, speed: 215.0, damage: 23.0, range: 100.0,
            attacks_per_sec: 1.3, melee: true, color: Color::new(0.95, 0.90, 0.65, 1.0),
        },
        Class::Druid => ClassDef {
            name: "Briarkin", hp: 155.0, speed: 222.0, damage: 22.0, range: 105.0,
            attacks_per_sec: 1.4, melee: true, color: Color::new(0.38, 0.92, 0.32, 1.0),
        },
        Class::Sorceress => ClassDef {
            name: "Pyrewitch", hp: 95.0, speed: 228.0, damage: 19.0, range: 450.0,
            attacks_per_sec: 1.9, melee: false, color: Color::new(1.00, 0.42, 0.12, 1.0),
        },
        Class::Paladin => ClassDef {
            name: "Dawnsworn", hp: 168.0, speed: 214.0, damage: 23.0, range: 98.0,
            attacks_per_sec: 1.3, melee: true, color: Color::new(1.00, 0.80, 0.36, 1.0),
        },
        Class::Hexer => ClassDef {
            name: "Bogweaver", hp: 108.0, speed: 220.0, damage: 20.0, range: 430.0,
            attacks_per_sec: 1.5, melee: false, color: Color::new(0.52, 0.95, 0.22, 1.0),
        },
        Class::Huntress => ClassDef {
            name: "Longspear", hp: 114.0, speed: 250.0, damage: 17.0, range: 420.0,
            attacks_per_sec: 2.1, melee: false, color: Color::new(0.62, 0.86, 0.30, 1.0),
        },
        Class::Assassin => ClassDef {
            name: "Veilblade", hp: 116.0, speed: 262.0, damage: 17.0, range: 88.0,
            attacks_per_sec: 2.4, melee: true, color: Color::new(0.16, 0.86, 0.84, 1.0),
        },
        Class::Mask => ClassDef {
            name: "Golden Mask", hp: 145.0, speed: 245.0, damage: 22.0, range: 470.0,
            attacks_per_sec: 1.9, melee: false, color: Color::new(1.00, 0.78, 0.26, 1.0),
        },
        Class::Duce => ClassDef {
            name: "Duce The Maker", hp: 170.0, speed: 218.0, damage: 25.0, range: 104.0,
            attacks_per_sec: 1.35, melee: true, color: Color::new(1.00, 0.50, 0.16, 1.0),
        },
        Class::Figre => ClassDef {
            name: "Father Annunaki", hp: 165.0, speed: 228.0, damage: 24.0, range: 106.0,
            attacks_per_sec: 1.35, melee: true, color: Color::new(1.00, 0.60, 0.20, 1.0),
        },
        Class::Dea => ClassDef {
            name: "Dea O'Duble", hp: 125.0, speed: 228.0, damage: 22.0, range: 470.0,
            attacks_per_sec: 1.9, melee: false, color: Color::new(0.74, 0.46, 1.0, 1.0),
        },
    }
}

/// How many heroes there are to choose from.
pub const HEROES: usize = 16;
pub const CLASSES: [Class; HEROES] = [
    Class::Barbarian, Class::Wizard, Class::Monk,
    Class::Necromancer, Class::DemonHunter, Class::Crusader,
    Class::Druid, Class::Sorceress, Class::Paladin,
    Class::Hexer, Class::Huntress, Class::Assassin,
    Class::Mask, Class::Duce, Class::Dea,
    Class::Figre,
];

// ---------------------------------------------------------------- player
pub struct Player {
    pub class: Class,
    pub pos: Vec2,
    pub vel: Vec2,
    /// Seconds of dodge left, its direction, and the wait before the next.
    pub roll: f32,
    pub roll_dir: Vec2,
    pub roll_cd: f32,
    pub guard: crate::guard::Guard,
    pub look: Look,
    /// Looks put by to be worn again.
    pub wardrobe: [Option<Look>; 3],
    /// Points spent, in `Attr` order.
    pub attrs: [u32; 4],
    /// The powers earned by deeds, a bit to each: see `powers.rs`.
    pub powers: u8,
    /// Powers chosen, one per evolution.
    pub perks: Vec<Perk>,
    /// Boons taken at gates; the same one can be held more than once.
    pub boons: Vec<Boon>,
    /// The seconds each blessing has left, in `Blessing` order, and those carried for later.
    pub blessings: [f32; 5],
    pub held: Vec<Blessing>,
    /// Seconds since the hero was last hurt.
    pub unhurt: f32,
    /// Counts attacks for Cinder Fist.
    pub fifth: u8,
    /// Seconds in which the next blow is sure to be critical, after a perfect dodge.
    pub sure_crit: f32,
    /// Seconds left reeling from a bottle over the head: slower on their feet.
    pub woozy: f32,
    /// This dodge has already been rewarded.
    pub graceful: bool,
    pub facing: Vec2,
    pub hp: f32,
    pub max_hp: f32,
    pub level: u32,
    pub xp: f32,
    pub xp_next: f32,
    pub attack_cd: f32,
    pub skill_cds: [f32; 4],
    pub ult: f32,          // 0..=100
    pub ult_timer: f32,    // >0 while Ultimate is active
    /// Charge the meter may still take right now.
    ult_room: f32,
    pub potions: u32,
    pub potion_cd: f32,
    pub move_target: Option<Vec2>,
    /// Worn items, in `Slot` order.
    pub gear: [Option<Item>; 6],
    pub bag: Vec<Item>,
    pub stats: Stats,
    /// How many of each gem have been found, and which is worn with each piece of gear.
    pub stones: [u16; Stone::KINDS],
    pub sockets: [Option<Stone>; 6],
    /// Seconds left of the Dancer's Pearl, and until the Ruby and the Stormknot can act again.
    pub dance: f32,
    pub ruby_rest: f32,
    pub storm_wait: f32,
    /// Seconds left of taking half damage.
    pub ward: f32,
    pub gold: u32,
    // Animation only: walking this frame, how the legs go, attack time left.
    pub moving: bool,
    pub gait: Gait,
    pub swing: f32,
    /// How long the blow now showing lasts from start to finish.
    pub swing_len: f32,
    /// A jump, only for show: seconds left, how long it takes, and how high it goes.
    pub leap: (f32, f32, f32),
    /// Where a dash began, and the seconds until the eye has caught up with it.
    pub rush: (Vec2, f32),
    // Combo: which hit comes next, which is animating, and how long it holds.
    pub combo: u8,
    pub step: u8,
    pub blow: crate::blows::Blow,
    pub combo_timer: f32,
}

impl Player {
    pub fn new(class: Class) -> Self {
        let d = class_def(class);
        let mut p = Self {
            class,
            pos: Vec2::ZERO,
            vel: Vec2::ZERO,
            roll: 0.0,
            roll_dir: vec2(1.0, 0.0),
            roll_cd: 0.0, guard: crate::guard::Guard::fresh(),
            leap: (0.0, 1.0, 0.0),
            rush: (Vec2::ZERO, 0.0),
            look: Look::default(),
            wardrobe: [None; 3],
            attrs: [0; 4],
            powers: 0,
            perks: Vec::new(),
            boons: Vec::new(),
            blessings: [0.0; 5],
            held: Vec::new(),
            unhurt: 0.0,
            fifth: 0,
            sure_crit: 0.0,
            woozy: 0.0,
            graceful: false,
            facing: vec2(1.0, 0.0),
            hp: d.hp,
            max_hp: d.hp,
            level: 1,
            xp: 0.0,
            xp_next: crate::evolve::xp_for(1),
            attack_cd: 0.0,
            skill_cds: [0.0; 4],
            ult: 0.0,
            ult_timer: 0.0,
            ult_room: 0.0,
            potions: 3,
            potion_cd: 0.0,
            move_target: None,
            gear: Default::default(),
            bag: Vec::new(),
            stats: Stats::default(),
            stones: [0; Stone::KINDS],
            sockets: [None; 6],
            dance: 0.0,
            ruby_rest: 0.0,
            storm_wait: 0.0,
            ward: 0.0,
            gold: 0,
            moving: false,
            gait: Gait { solid: true, ..Gait::new(vec2(0.0, 1.0), 0.0) },
            swing: 0.0,
            swing_len: SWING,
            combo: 0,
            step: 0,
            blow: crate::blows::Blow::Cut,
            combo_timer: 0.0,
        };
        p.ascend();
        p
    }
    /// A saved hero, back at full health.
    pub fn from_save(h: &Hero) -> Self {
        let mut p = Self::new(h.class);
        p.level = h.level.max(1);
        p.xp_next = crate::evolve::xp_for(p.level);
        p.xp = h.xp.clamp(0.0, p.xp_next * 0.999);
        p.gold = h.gold;
        p.gear = h.gear.clone();
        p.look = h.look;
        p.wardrobe = h.wardrobe;
        p.attrs = h.attrs;
        p.perks = h.perks.clone();
        p.perks.truncate(crate::evolve::EVOLVE_AT.len());
        p.held = h.held.clone();
        p.held.truncate(crate::blessings::CARRY);
        p.boons = h.boons.clone();
        if p.attrs.iter().sum::<u32>() >= p.level {
            p.attrs = [0; 4]; // more points than the level allows: hand them back
        }
        p.bag = h.bag.clone();
        p.stones = h.stones;
        p.sockets = h.sockets;
        p.refresh();
        p.hp = p.max_hp;
        p.ascend();
        p
    }
    /// Works out life and bonuses again after a level or a change of gear.
    pub fn refresh(&mut self) {
        self.stats = Stats::of(&self.gear);
        let health = self.hp / self.max_hp;
        self.max_hp = class_def(self.class).hp + (self.level as f32 - 1.0) * 14.0 + self.stats.life
            + self.attr(Attr::Vigor) * 8.0 + self.form() as f32 * 12.0;
        self.max_hp *= 1.0 + 0.10 * self.boonf(Boon::ThickHide);
        self.hp = (health * self.max_hp).min(self.max_hp);
    }
    /// The colour of this hero's magic.
    pub fn color(&self) -> Color {
        self.look.magic().unwrap_or(class_def(self.class).color)
    }
    /// The colour the hero's blows leave in the air.
    pub fn trail_color(&self) -> Color {
        self.look.weapon_color(self.color()).unwrap_or(self.color())
    }
    pub fn ult_secs(&self) -> f32 {
        ULT_SECS + if self.has(Perk::StormHeart) { 3.0 } else { 0.0 }
    }
    /// Restores a percentage of full life.
    pub fn heal(&mut self, percent: f32) {
        self.hp = (self.hp + self.max_hp * percent / 100.0).min(self.max_hp);
    }
    pub fn crit(&self) -> f32 {
        0.15 + self.stats.crit / 100.0 + self.attr(Attr::Grace) * 0.008 + 0.05 * self.boonf(Boon::HawkEye)
    }
    pub fn speed(&self) -> f32 {
        let perk = if self.has(Perk::QuickFeet) { 6.0 } else { 0.0 } + 6.0 * self.boonf(Boon::LongStride)
            + if self.blessed(Blessing::Gales) { 25.0 } else { 0.0 };
        class_def(self.class).speed * (1.0 + (self.stats.speed + perk + self.attr(Attr::Grace) * 0.6) / 100.0)
    }
    /// A cooldown after the bonus from gear.
    pub fn cooldown(&self, secs: f32) -> f32 {
        let perk = if self.has(Perk::SwiftMind) { 0.88 } else { 1.0 };
        let earned = if self.power(crate::powers::Power::ClockworkHeart) { 0.9 } else { 1.0 };
        secs * perk * earned * (1.0 - 0.06 * self.boonf(Boon::QuickHands)) * (1.0 - ((self.stats.cooldown + self.attr(Attr::Focus)) / 100.0).min(0.5))
    }
    /// Charge from an attack, skill or kill. Nothing charges while it is running.
    pub fn charge_ult(&mut self, amount: f32) {
        if self.ult_timer > 0.0 {
            return;
        }
        let amount = amount * self.ult_rate();
        let gained = amount.min(self.ult_room);
        self.ult_room -= gained;
        self.ult = (self.ult + gained).min(100.0);
    }
    /// Lets the meter accept more as time passes.
    pub fn tick_ult(&mut self, dt: f32) {
        self.ult_room = (self.ult_room + ULT_PER_SEC * self.ult_rate() * dt).min(ULT_BANK);
    }
    fn ult_rate(&self) -> f32 {
        (1.0 + self.attr(Attr::Focus) * 0.02) * (1.0 + 0.12 * self.boonf(Boon::WarDrum))
    }
    pub fn damage(&self) -> f32 {
        let base = (class_def(self.class).damage + self.stats.damage) * (1.0 + self.stats.more_damage / 100.0)
            * (1.0 + self.attr(Attr::Might) * 0.025 + self.form() as f32 * 0.06);
        let level_mult = 1.0 + (self.level as f32 - 1.0) * 0.12;
        let earned = 1.0 + if self.power(crate::powers::Power::HuntersOath) { 0.10 } else { 0.0 } + if self.power(crate::powers::Power::TitansGrip) { 0.15 } else { 0.0 };
        let ult_mult = if self.ult_timer > 0.0 { 2.0 } else { 1.0 };
        let boons = 1.0 + 0.10 * self.boonf(Boon::KeenFang) + if self.blessed(Blessing::Wrath) { 0.35 } else { 0.0 }
            + if self.dance > 0.0 { self.stone(Stone::DancersPearl).unwrap_or(0.0) / 100.0 } else { 0.0 };
        base * level_mult * ult_mult * boons * earned
    }
}
