//! Playable classes and the player character.

use macroquad::prelude::*;

use crate::game::WORLD;

/// How long an attack animation lasts, in seconds.
pub const SWING: f32 = 0.22;
/// How long the Ultimate lasts, in seconds.
pub const ULT_SECS: f32 = 6.0;
/// The Ultimate charges at most this fast: about 45 seconds of fighting from
/// empty to full, whatever the class or the size of the crowd.
const ULT_PER_SEC: f32 = 2.2;
/// How much unused charge allowance can be saved up, for elites and skills.
const ULT_BANK: f32 = 8.0;

// ---------------------------------------------------------------- classes
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Barbarian,
    Wizard,
    Monk,
    Necromancer,
    DemonHunter,
    Crusader,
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
    pub primary: &'static str,
    pub skills: [&'static str; 4],
}

pub fn class_def(c: Class) -> ClassDef {
    match c {
        Class::Barbarian => ClassDef {
            name: "Barbarian", hp: 150.0, speed: 235.0, damage: 22.0, range: 95.0,
            attacks_per_sec: 1.6, melee: true, color: Color::new(0.85, 0.35, 0.20, 1.0),
            primary: "Cleaver Rush", skills: ["Iron Gale", "Boar Charge", "Axe Wheel", "Quake Blow"],
        },
        Class::Wizard => ClassDef {
            name: "Wizard", hp: 95.0, speed: 225.0, damage: 19.0, range: 460.0,
            attacks_per_sec: 1.9, melee: false, color: Color::new(0.35, 0.65, 1.00, 1.0),
            primary: "Spark Bolt", skills: ["Rime Ring", "Blink Step", "Star Burst", "Sky Ember"],
        },
        Class::Monk => ClassDef {
            name: "Monk", hp: 120.0, speed: 265.0, damage: 17.0, range: 85.0,
            attacks_per_sec: 2.4, melee: true, color: Color::new(0.95, 0.75, 0.25, 1.0),
            primary: "Storm Palms", skills: ["Gale Circle", "Heron Rush", "Dawn Ripple", "Lotus Crash"],
        },
        Class::Necromancer => ClassDef {
            name: "Necromancer", hp: 105.0, speed: 220.0, damage: 20.0, range: 430.0,
            attacks_per_sec: 1.5, melee: false, color: Color::new(0.45, 0.95, 0.55, 1.0),
            primary: "Marrow Lance", skills: ["Grave Bloom", "Shade Slip", "Shard Ring", "Rib Cage"],
        },
        Class::DemonHunter => ClassDef {
            name: "Demon Hunter", hp: 110.0, speed: 250.0, damage: 16.0, range: 500.0,
            attacks_per_sec: 2.6, melee: false, color: Color::new(0.75, 0.35, 0.95, 1.0),
            primary: "Seeker Shot", skills: ["Blade Ring", "Shadow Hop", "Bolt Circle", "Night Barrage"],
        },
        Class::Crusader => ClassDef {
            name: "Crusader", hp: 165.0, speed: 215.0, damage: 21.0, range: 100.0,
            attacks_per_sec: 1.3, melee: true, color: Color::new(0.95, 0.90, 0.65, 1.0),
            primary: "Oath Strike", skills: ["Holy Ground", "Lancer Rush", "Judging Mauls", "Heaven Blade"],
        },
    }
}

pub const CLASSES: [Class; 6] = [
    Class::Barbarian, Class::Wizard, Class::Monk,
    Class::Necromancer, Class::DemonHunter, Class::Crusader,
];

// ---------------------------------------------------------------- player
pub struct Player {
    pub class: Class,
    pub pos: Vec2,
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
    pub gear_power: f32,
    pub gear_damage: f32,
    pub gold: u32,
    // Animation only: walk-cycle angle, walking this frame, attack time left.
    pub anim: f32,
    pub moving: bool,
    pub swing: f32,
    // Combo: which hit comes next, which is animating, and how long it holds.
    pub combo: u8,
    pub step: u8,
    pub combo_timer: f32,
}

impl Player {
    pub fn new(class: Class) -> Self {
        let d = class_def(class);
        Self {
            class,
            pos: vec2(WORLD / 2.0, WORLD / 2.0),
            facing: vec2(1.0, 0.0),
            hp: d.hp,
            max_hp: d.hp,
            level: 1,
            xp: 0.0,
            xp_next: 60.0,
            attack_cd: 0.0,
            skill_cds: [0.0; 4],
            ult: 0.0,
            ult_timer: 0.0,
            ult_room: 0.0,
            potions: 3,
            potion_cd: 0.0,
            move_target: None,
            gear_power: 0.0,
            gear_damage: 0.0,
            gold: 0,
            anim: 0.0,
            moving: false,
            swing: 0.0,
            combo: 0,
            step: 0,
            combo_timer: 0.0,
        }
    }
    /// Charge from an attack, skill or kill. Nothing charges while it is running.
    pub fn charge_ult(&mut self, amount: f32) {
        if self.ult_timer > 0.0 {
            return;
        }
        let gained = amount.min(self.ult_room);
        self.ult_room -= gained;
        self.ult = (self.ult + gained).min(100.0);
    }
    /// Lets the meter accept more as time passes.
    pub fn tick_ult(&mut self, dt: f32) {
        self.ult_room = (self.ult_room + ULT_PER_SEC * dt).min(ULT_BANK);
    }
    pub fn damage(&self) -> f32 {
        let base = class_def(self.class).damage + self.gear_damage;
        let level_mult = 1.0 + (self.level as f32 - 1.0) * 0.12;
        let ult_mult = if self.ult_timer > 0.0 { 2.0 } else { 1.0 };
        base * level_mult * ult_mult
    }
}
