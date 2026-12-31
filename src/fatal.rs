//! The combo and what it charges. Every blow that lands lengthens the chain and fills the charge,
//! faster the longer the chain runs. A full charge is spent on the Fatal Blow: one strike that
//! kills any lesser monster it touches and tears a great piece out of anything larger.

use macroquad::prelude::*;

use crate::art::{alpha, arc, glow, mix, shadow_text, GOLD};
use crate::blows::Blow;
use crate::combat::{Pending, CONTACT};
use crate::enemy::hurt_enemy;
use crate::fx::{burst, Effect, FloatText, Shape};
use crate::game::Game;
use crate::player::{class_def, Class};
use crate::sound::Sfx;

/// Seconds without landing a blow that end the chain.
pub const LAPSE: f32 = 3.0;
/// The charge fills at most this fast, so a Fatal Blow takes at least 22 seconds of fighting.
const PER_SEC: f32 = 4.5;
const BANK: f32 = 9.0;
/// How far away it can find its mark, and how far around the mark it reaches.
const SEEK: f32 = 360.0;
const REACH: f32 = 170.0;
/// How far Skyfall and the Last Silence are felt.
const SKY: f32 = 760.0;
/// The share of full life it takes from an elite and from a Guardian.
const ELITE: f32 = 0.40;
const GUARDIAN: f32 = 0.07;
/// How long the strike takes from start to finish.
const SWING: f32 = 0.80;
const BLOOD: Color = Color::new(1.0, 0.24, 0.10, 1.0);
/// The gold-white of El Figre's Star Bomb.
const STARLIGHT: Color = Color::new(1.0, 0.82, 0.40, 1.0);

#[derive(Default)]
pub struct Fatal {
    /// Blows landed without a pause, and the seconds left to land the next.
    pub chain: u32,
    pub left: f32,
    /// From 0 to 100.
    pub charge: f32,
    room: f32,
    /// Blows landed since this was last counted.
    pub landed: u32,
    /// How much faster than usual it fills; 0 counts as 1.
    pub haste: f32,
}

impl Fatal {
    pub fn ready(&self) -> bool {
        self.charge >= 100.0
    }
    /// Counts what has landed. Returns true at the moment the charge is full.
    pub fn tick(&mut self, dt: f32) -> bool {
        let was = self.ready();
        let haste = self.haste.max(1.0);
        self.room = (self.room + PER_SEC * haste * dt).min(BANK);
        let landed = std::mem::take(&mut self.landed);
        if landed > 0 {
            self.chain += landed;
            self.left = LAPSE;
            // From 1.5 a blow at the start of a chain to 4 when it is 40 long.
            let each = 1.5 + 2.5 * (self.chain as f32 / 40.0).min(1.0);
            let gain = (each * haste * landed.min(3) as f32).min(self.room);
            self.room -= gain;
            self.charge = (self.charge + gain).min(100.0);
        } else {
            self.left = (self.left - dt).max(0.0);
            if self.left == 0.0 {
                self.chain = 0;
                // What is not full ebbs away between fights; a full charge is kept.
                if !self.ready() {
                    self.charge = (self.charge - dt * 2.0).max(0.0);
                }
            }
        }
        self.ready() && !was
    }
    /// What the chain is called.
    fn praise(&self) -> (&'static str, Color) {
        match self.chain {
            0..=9 => ("COMBO", WHITE),
            10..=24 => ("SAVAGE COMBO", GOLD),
            25..=49 => ("BRUTAL COMBO", ORANGE),
            _ => ("MERCILESS COMBO", BLOOD),
        }
    }
}

impl Game {
    /// Spends a full charge.
    pub fn fatal_blow(&mut self) {
        if !self.fatal.ready() || self.dead || self.player.roll > 0.0 || self.player.guard.up {
            return;
        }
        let from = self.player.pos;
        // The greatest threat in reach first, then the nearest.
        let mark = self.enemies.iter()
            .filter(|e| e.awake && e.pos.distance(from) < SEEK + e.radius && self.map.sight(from, e.pos))
            .min_by(|a, b| {
                let worth = |e: &crate::enemy::Enemy| e.pos.distance(from) - if e.boss { 900.0 } else if e.elite { 300.0 } else { 0.0 };
                worth(a).total_cmp(&worth(b))
            })
            .map(|e| (e.pos, e.radius));
        // Whoever is locked on to, if they are in reach.
        let held = self.locked().map(|i| &self.enemies[i]).filter(|e| e.pos.distance(from) < SEEK + e.radius && self.map.sight(from, e.pos)).map(|e| (e.pos, e.radius));
        let mark = held.or(mark);
        let Some((at, wide)) = mark else {
            // It is kept, but say why nothing happens.
            self.called = ("No foe in reach for the Fatal Blow", 1.4);
            return;
        };
        self.fatal.charge = 0.0;
        self.pending = None;
        let aim = (at - from).normalize_or_zero();
        let aim = if aim == Vec2::ZERO { self.player.facing } else { aim };
        let gap = from.distance(at);
        let melee = class_def(self.player.class).melee;
        let p = &mut self.player;
        p.facing = aim;
        p.step = 2;
        p.combo = 0;
        p.blow = if melee { Blow::Smash } else { Blow::Great };
        p.swing_len = SWING;
        p.swing = SWING;
        p.attack_cd = SWING * 0.8;
        // Nothing breaks the strike off half way.
        p.ward = p.ward.max(SWING);
        p.leap(SWING * CONTACT * 1.6, if melee { 70.0 } else { 30.0 });
        let wait = SWING * CONTACT;
        // Up to arm's length of it, however large it is.
        let stride = if melee { (gap - wide - 46.0).max(0.0) } else { 0.0 };
        self.pending = Some(Pending::fatal(wait, aim, at, self.player.damage(), stride));
        self.feel.slow(0.34);
        if self.player.class == Class::Figre {
            let mut star = Effect::new(Shape::StarFall, at, STARLIGHT);
            star.life = wait;
            self.effects.push(star);
        }
        self.sfx.push(Sfx::Ultimate);
        burst(&mut self.particles, from, BLOOD, 30, 300.0);
    }

    /// The moment it comes down.
    pub fn land_fatal(&mut self, at: Vec2, dmg: f32) {
        let color = mix(self.player.color(), BLOOD, 0.45);
        let class = self.player.class;
        // Skyfall finds every monster on the screen.
        let far = if class == Class::Dea { SKY } else { REACH };
        let mut felled = 0;
        for e in self.enemies.iter_mut().filter(|e| e.pos.distance(at) < far + e.radius) {
            e.shield.0 = 0.0;
            let share = if e.boss { GUARDIAN } else if e.elite { ELITE } else { 1.3 };
            // It always strikes true, which doubles it.
            hurt_enemy(e, (e.max_hp * share * 0.5).max(dmg * 3.0), 1.0, at, 420.0, &mut self.texts, &mut self.particles);
            felled += u32::from(e.hp <= 0.0);
            e.launch(330.0);
            if !e.boss {
                e.stagger = e.stagger.max(0.9);
            }
            if class == Class::Dea {
                self.effects.push(Effect::new(Shape::Bolt { to: e.pos }, e.pos - vec2(50.0, 420.0), self.player.color()));
            }
            self.effects.push(Effect::new(Shape::Impact { heavy: true }, e.pos, color));
        }
        if self.player.class == Class::Figre {
            self.effects.push(Effect::new(Shape::StarBomb { radius: REACH }, at, STARLIGHT));
        } else {
            self.effects.push(Effect::new(Shape::Crash { radius: REACH, class: self.player.class }, at, color));
        }
        self.effects.push(Effect::new(Shape::Slam { radius: REACH * 1.15 }, at, BLOOD));
        match class {
            // A sunburst, and after it not a sound: whatever lives stands still.
            Class::Mask => {
                for k in 1..=3 {
                    self.effects.push(Effect::new(Shape::Nova { radius: REACH * k as f32 }, at, GOLD));
                }
                self.effects.push(Effect::new(Shape::Pillar, at, GOLD));
                for e in self.enemies.iter_mut().filter(|e| !e.boss && e.pos.distance(at) < SKY) {
                    e.stagger = e.stagger.max(3.0);
                }
            }
            // A ring of fire that gives him back his strength.
            Class::Duce => {
                let fire = Color::new(1.0, 0.50, 0.16, 1.0);
                for k in 0..10 {
                    let a = k as f32 * std::f32::consts::TAU / 10.0;
                    self.effects.push(Effect::new(Shape::Blast { radius: 80.0 }, at + vec2(a.cos(), a.sin()) * REACH, fire));
                }
                self.player.heal(35.0);
            }
            _ => {}
        }
        burst(&mut self.particles, at, color, 46, 460.0);
        self.feel.stop(0.16);
        self.feel.quake(17.0);
        self.sfx.push(Sfx::Slam);
        self.sfx.push(Sfx::Crunch);
        self.player.charge_ult(5.0);
        self.smash(|p| p.distance(at) < REACH);
        let name = match class {
            Class::Figre => "STAR BOMB",
            Class::Mask => "THE LAST SILENCE",
            Class::Duce => "LIGHT FROM THE DARK",
            Class::Dea => "SKYFALL",
            _ => "FATAL BLOW",
        };
        let word = if felled > 1 { format!("{name}  x{felled}") } else { name.to_owned() };
        self.texts.push(FloatText { pos: at + vec2(0.0, -118.0), text: word, life: 1.3, color: BLOOD });
    }

    /// The chain on the left of the screen, and the charge under it.
    pub fn draw_combo(&self) {
        let f = &self.fatal;
        if f.chain < 3 {
            return;
        }
        let (word, hue) = f.praise();
        let fade = (f.left * 2.0).min(1.0);
        let pop = 1.0 + ((f.left - LAPSE + 0.14).max(0.0) / 0.14) * 0.22;
        let y = 268.0;
        shadow_text(&f.chain.to_string(), 24.0, y, (40.0 * pop).round(), alpha(hue, fade));
        shadow_text(word, 24.0, y + 21.0, 18.0, alpha(WHITE, fade));
        draw_rectangle(24.0, y + 28.0, 120.0, 4.0, Color::new(0.0, 0.0, 0.0, 0.6 * fade));
        draw_rectangle(24.0, y + 28.0, 120.0 * f.left / LAPSE, 4.0, alpha(hue, fade));
    }

    /// The charge, as a ring round the attack button.
    pub fn draw_charge(&self, at: Vec2, r: f32) {
        let share = self.fatal.charge / 100.0;
        if share <= 0.0 {
            return;
        }
        let c = mix(GOLD, BLOOD, share);
        if self.fatal.ready() {
            glow(at, r * 1.9, r * 1.9, alpha(BLOOD, 0.35 + 0.20 * (self.time * 7.0).sin()));
        }
        arc(at, r + 5.0, r + 12.0, 0.0, std::f32::consts::TAU, Color::new(0.03, 0.02, 0.05, 0.8));
        arc(at, r + 6.0, r + 11.0, 0.0, std::f32::consts::TAU * share, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_chain_fills_the_charge_but_not_in_under_twenty_seconds() {
        let mut f = Fatal::default();
        let mut full = 0.0;
        for i in 0..6000 {
            f.landed = u32::from(i % 12 == 0) * 4;
            if f.tick(1.0 / 60.0) {
                full = i as f32 / 60.0;
                break;
            }
        }
        assert!((20.0..30.0).contains(&full), "{full}");
    }

    #[test]
    fn a_pause_ends_the_chain_but_keeps_a_full_charge() {
        let mut f = Fatal { charge: 100.0, chain: 9, left: 1.0, ..Default::default() };
        for _ in 0..600 {
            f.tick(1.0 / 60.0);
        }
        assert_eq!((f.chain, f.charge), (0, 100.0));
    }

    #[test]
    fn el_figres_fatal_blow_is_a_star_that_falls_and_bursts() {
        let mut g = Game::new(Class::Figre);
        g.enter_rift(crate::story::Door::Deep);
        let mut foe = g.enemies.swap_remove(0);
        (foe.pos, foe.awake) = (g.player.pos + vec2(60.0, 0.0), true);
        g.enemies = vec![foe];
        g.fatal.charge = 100.0;
        g.fatal_blow();
        assert!(g.effects.iter().any(|e| matches!(e.shape, Shape::StarFall)), "the star is on its way");
        g.land_fatal(g.player.pos + vec2(60.0, 0.0), g.player.damage());
        assert!(g.effects.iter().any(|e| matches!(e.shape, Shape::StarBomb { .. })));
        assert!(g.texts.iter().any(|t| t.text.starts_with("STAR BOMB")));
    }
}
