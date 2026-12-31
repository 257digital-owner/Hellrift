//! The twelve heroes as they fight in 3D: the 2D game's own numbers (`src/player.rs`, `src/skills.rs`
//! and `src/blows.rs` there), in its steps of 54 to the metre.

use std::sync::OnceLock;

use bevy::prelude::*;

use crate::moves::Blow;

/// The colours light comes in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hue {
    Fire,
    Gold,
    Green,
    Violet,
    Red,
    White,
    Blue,
    Teal,
    Dust,
    /// The soft glow round a fire.
    Ember,
}

impl Hue {
    pub fn light(self) -> Vec3 {
        match self {
            Hue::Fire => vec3(3.0, 0.85, 0.12),
            Hue::Gold => vec3(2.6, 1.65, 0.45),
            Hue::Green => vec3(0.35, 2.4, 0.30),
            Hue::Violet => vec3(1.5, 0.45, 2.8),
            Hue::Red => vec3(2.8, 0.16, 0.12),
            Hue::White => vec3(2.2, 2.2, 2.6),
            Hue::Blue => vec3(0.35, 1.05, 3.0),
            Hue::Teal => vec3(0.15, 2.0, 1.95),
            Hue::Dust => vec3(0.16, 0.13, 0.15),
            Hue::Ember => vec3(0.80, 0.17, 0.02),
        }
    }
}

/// What a skill does. Lengths are the 2D game's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Nova { radius: f32, slow: f32 },
    Dash { reach: f32, width: f32 },
    Volley { shots: usize },
    Fan { shots: usize, spread: f32 },
    Slam { radius: f32 },
    Whirl { radius: f32, secs: f32 },
    Storm { radius: f32, secs: f32, heal: f32 },
    Summon { count: usize, secs: f32 },
    Trap { count: usize, radius: f32 },
    Beam { length: f32, secs: f32 },
    Ward { heal: f32, secs: f32 },
}

impl Kind {
    /// Its place among the pictures on the buttons.
    pub fn icon(self) -> usize {
        match self {
            Kind::Ward { .. } => 5,
            Kind::Dash { .. } => 6,
            Kind::Volley { .. } => 7,
            Kind::Slam { .. } => 8,
            Kind::Nova { .. } => 10,
            Kind::Fan { .. } => 11,
            Kind::Whirl { .. } => 12,
            Kind::Storm { .. } => 13,
            Kind::Summon { .. } => 14,
            Kind::Trap { .. } => 15,
            Kind::Beam { .. } => 16,
        }
    }
}

/// A skill: its name, seconds between uses, how many times the hero's damage it does, and what it is.
pub struct Skill(pub &'static str, pub f32, pub f32, pub Kind);

/// One blow of a combo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beat {
    Cut,
    Back,
    Thrust,
    Smash,
    Spin,
    Shot,
    Twin,
    Fan,
    Great,
}

pub struct Hero {
    /// As the 2D game saves it, and as it is called.
    pub class: &'static str,
    pub name: &'static str,
    pub model: &'static str,
    life: f32,
    speed: f32,
    damage: f32,
    range: f32,
    rate: f32,
    pub melee: bool,
    pub hue: Hue,
    pub combo: [Beat; 3],
    pub skills: [Skill; 4],
}

/// What one blow of a combo comes to in the 3D fight.
pub struct Swing {
    pub pose: Blow,
    pub secs: f32,
    pub harm: f32,
    /// How far it reaches and how narrow it is, for a blow.
    pub reach: f32,
    pub narrow: f32,
    /// How far to either side each shot goes, for whoever shoots, and how large they are.
    pub shots: &'static [f32],
    pub big: f32,
}

/// 2D steps to the metre.
pub const STEPS: f32 = 54.0;
/// The Dawnsworn's first blow, which everything was measured by when the 3D fight was made.
const BLOW: f32 = 26.0;

impl Hero {
    /// How much a skill's share is a share of.
    pub fn power(&self) -> f32 {
        BLOW * self.damage / 23.0
    }
    /// How much life beside the Dawnsworn's. A camera this close is hard on the frail, so they are
    /// not quite as frail as from above.
    pub fn vigour(&self) -> f32 {
        (self.life / 168.0).sqrt()
    }
    pub fn pace(&self) -> f32 {
        self.speed / 214.0
    }
    /// How far off a shot can start and still arrive.
    pub fn range(&self) -> f32 {
        self.range / STEPS
    }
    pub fn swing(&self, step: usize) -> Swing {
        // Those who strike often do it with shorter swings, as far as an eye can follow.
        let tempo = (1.3 / self.rate).clamp(0.62, 1.15);
        let one = BLOW * self.damage * self.rate / 29.9 * tempo;
        let long = self.range / 98.0;
        let blow = |pose, secs: f32, k: f32, reach: f32, narrow| Swing { pose, secs: secs * tempo, harm: one * k, reach: reach * long, narrow, shots: &[], big: 1.0 };
        let shot = |pose, secs: f32, k: f32, shots, big| Swing { pose, secs: secs * tempo, harm: one * k, reach: 0.0, narrow: 0.0, shots, big };
        match self.combo[step] {
            Beat::Cut => blow(Blow::Cut, 0.50, 1.0, 2.5, 0.10),
            Beat::Back => blow(Blow::BackCut, 0.50, 1.0, 2.5, 0.10),
            Beat::Thrust => blow(Blow::Thrust, 0.50, 1.08, 2.9, 0.45),
            Beat::Smash => blow(Blow::Smash, 0.70, 1.92, 2.7, 0.0),
            Beat::Spin => blow(Blow::Spin, 0.70, 1.80, 2.6, -2.0),
            Beat::Shot => shot(Blow::Cast, 0.50, 1.0, &[0.0], 1.0),
            Beat::Twin => shot(Blow::Cast, 0.50, 0.58, &[-0.055, 0.055], 0.85),
            Beat::Fan => shot(Blow::Cast, 0.70, 0.9, &[-0.17, 0.0, 0.17], 1.0),
            Beat::Great => shot(Blow::Smash, 0.70, 1.7, &[0.0], 2.0),
        }
    }
}

use Beat::{Back, Cut, Fan as Spread, Great, Shot, Smash, Spin, Thrust, Twin};
use Kind::*;

#[rustfmt::skip]
pub static HEROES: [Hero; 15] = [
    Hero { class: "Barbarian", name: "Ravager", model: "ravager", life: 150.0, speed: 235.0, damage: 22.0, range: 95.0, rate: 1.6, melee: true, hue: Hue::Fire, combo: [Cut, Back, Smash], skills: [
        Skill("Iron Gale", 8.0, 0.65, Whirl { radius: 140.0, secs: 2.5 }), Skill("Boar Charge", 5.0, 1.8, Dash { reach: 290.0, width: 85.0 }),
        Skill("Axe Wheel", 8.0, 1.2, Volley { shots: 8 }), Skill("Quake Blow", 12.0, 3.8, Slam { radius: 170.0 })] },
    Hero { class: "Wizard", name: "Stormcaller", model: "stormcaller", life: 95.0, speed: 225.0, damage: 19.0, range: 460.0, rate: 1.9, melee: false, hue: Hue::Blue, combo: [Shot, Twin, Great], skills: [
        Skill("Rime Ring", 6.0, 2.0, Nova { radius: 190.0, slow: 3.0 }), Skill("Blink Step", 4.5, 1.0, Dash { reach: 320.0, width: 60.0 }),
        Skill("Prism Ray", 9.0, 0.65, Beam { length: 520.0, secs: 2.0 }), Skill("Sky Ember", 12.0, 4.0, Slam { radius: 165.0 })] },
    Hero { class: "Monk", name: "Sunfist", model: "sunfist", life: 120.0, speed: 265.0, damage: 17.0, range: 85.0, rate: 2.4, melee: true, hue: Hue::Gold, combo: [Thrust, Back, Spin], skills: [
        Skill("Gale Circle", 5.5, 2.2, Nova { radius: 175.0, slow: 1.5 }), Skill("Heron Rush", 3.5, 1.7, Dash { reach: 270.0, width: 80.0 }),
        Skill("Dawn Ward", 14.0, 0.0, Ward { heal: 20.0, secs: 4.0 }), Skill("Lotus Crash", 11.0, 3.8, Slam { radius: 160.0 })] },
    Hero { class: "Necromancer", name: "Gravewright", model: "gravewright", life: 105.0, speed: 220.0, damage: 20.0, range: 430.0, rate: 1.5, melee: false, hue: Hue::Teal, combo: [Shot, Twin, Spread], skills: [
        Skill("Raise Bones", 12.0, 0.46, Summon { count: 3, secs: 20.0 }), Skill("Shade Slip", 5.0, 1.4, Dash { reach: 270.0, width: 75.0 }),
        Skill("Shard Ring", 8.0, 1.1, Volley { shots: 10 }), Skill("Rib Cage", 12.0, 0.85, Storm { radius: 150.0, secs: 3.0, heal: 0.0 })] },
    Hero { class: "DemonHunter", name: "Duskstalker", model: "duskstalker", life: 110.0, speed: 250.0, damage: 14.0, range: 500.0, rate: 2.6, melee: false, hue: Hue::Violet, combo: [Shot, Twin, Spread], skills: [
        Skill("Jaw Traps", 9.0, 1.9, Trap { count: 3, radius: 115.0 }), Skill("Shadow Hop", 4.5, 1.4, Dash { reach: 300.0, width: 70.0 }),
        Skill("Bolt Fan", 7.0, 1.0, Fan { shots: 7, spread: 0.9 }), Skill("Night Barrage", 12.0, 0.70, Storm { radius: 160.0, secs: 3.0, heal: 0.0 })] },
    Hero { class: "Crusader", name: "Aegisborn", model: "aegisborn", life: 165.0, speed: 215.0, damage: 23.0, range: 100.0, rate: 1.3, melee: true, hue: Hue::Gold, combo: [Cut, Thrust, Smash], skills: [
        Skill("Holy Ground", 10.0, 0.55, Storm { radius: 165.0, secs: 4.0, heal: 1.2 }), Skill("Lancer Rush", 5.5, 1.8, Dash { reach: 270.0, width: 85.0 }),
        Skill("Judging Mauls", 8.0, 1.4, Volley { shots: 7 }), Skill("Heaven Blade", 12.0, 3.8, Slam { radius: 160.0 })] },
    Hero { class: "Druid", name: "Briarkin", model: "druid", life: 155.0, speed: 222.0, damage: 22.0, range: 105.0, rate: 1.4, melee: true, hue: Hue::Green, combo: [Cut, Back, Smash], skills: [
        Skill("Briar Ring", 6.0, 2.1, Nova { radius: 180.0, slow: 3.0 }), Skill("Stag Rush", 5.0, 1.8, Dash { reach: 285.0, width: 85.0 }),
        Skill("Old Grove", 11.0, 0.55, Storm { radius: 165.0, secs: 4.0, heal: 1.2 }), Skill("Root Quake", 12.0, 3.8, Slam { radius: 168.0 })] },
    Hero { class: "Sorceress", name: "Pyrewitch", model: "sorceress", life: 95.0, speed: 228.0, damage: 19.0, range: 450.0, rate: 1.9, melee: false, hue: Hue::Fire, combo: [Shot, Twin, Great], skills: [
        Skill("Cinder Spray", 7.0, 1.0, Fan { shots: 7, spread: 0.9 }), Skill("Ember Step", 4.5, 1.0, Dash { reach: 315.0, width: 60.0 }),
        Skill("Furnace Breath", 9.0, 0.65, Beam { length: 510.0, secs: 2.0 }), Skill("Falling Sun", 12.0, 4.0, Slam { radius: 165.0 })] },
    Hero { class: "Paladin", name: "Dawnsworn", model: "paladin", life: 168.0, speed: 214.0, damage: 23.0, range: 98.0, rate: 1.3, melee: true, hue: Hue::Gold, combo: [Cut, Thrust, Smash], skills: [
        Skill("Sunlit Aegis", 14.0, 0.0, Ward { heal: 20.0, secs: 4.0 }), Skill("Dawn Charge", 5.5, 1.8, Dash { reach: 270.0, width: 85.0 }),
        Skill("Morning Stars", 8.0, 1.4, Volley { shots: 7 }), Skill("Zenith Hammer", 12.0, 3.8, Slam { radius: 160.0 })] },
    Hero { class: "Hexer", name: "Bogweaver", model: "hexer", life: 108.0, speed: 220.0, damage: 20.0, range: 430.0, rate: 1.5, melee: false, hue: Hue::Green, combo: [Shot, Twin, Great], skills: [
        Skill("Bog Thralls", 12.0, 0.46, Summon { count: 3, secs: 20.0 }), Skill("Mire Slip", 5.0, 1.4, Dash { reach: 270.0, width: 75.0 }),
        Skill("Hex Burst", 6.5, 2.0, Nova { radius: 185.0, slow: 3.0 }), Skill("Rot Cloud", 12.0, 0.85, Storm { radius: 155.0, secs: 3.0, heal: 0.0 })] },
    Hero { class: "Huntress", name: "Longspear", model: "huntress", life: 114.0, speed: 250.0, damage: 17.0, range: 420.0, rate: 2.1, melee: false, hue: Hue::Green, combo: [Shot, Twin, Spread], skills: [
        Skill("Snare Spikes", 9.0, 1.9, Trap { count: 3, radius: 115.0 }), Skill("Long Stride", 4.5, 1.4, Dash { reach: 300.0, width: 70.0 }),
        Skill("Hawk Volley", 7.0, 1.0, Fan { shots: 7, spread: 0.9 }), Skill("Javelin Rain", 12.0, 0.70, Storm { radius: 160.0, secs: 3.0, heal: 0.0 })] },
    Hero { class: "Assassin", name: "Veilblade", model: "assassin", life: 116.0, speed: 262.0, damage: 17.0, range: 88.0, rate: 2.4, melee: true, hue: Hue::Teal, combo: [Cut, Back, Spin], skills: [
        Skill("Trap Orbs", 9.0, 1.9, Trap { count: 3, radius: 115.0 }), Skill("Veil Step", 3.8, 1.6, Dash { reach: 290.0, width: 78.0 }),
        Skill("Blade Gyre", 8.0, 0.62, Whirl { radius: 135.0, secs: 2.5 }), Skill("Shadowfall", 11.5, 3.8, Slam { radius: 158.0 })] },
    Hero { class: "Duce", name: "Duce The Maker", model: "duce", life: 170.0, speed: 218.0, damage: 25.0, range: 104.0, rate: 1.35, melee: true, hue: Hue::Fire, combo: [Cut, Back, Smash], skills: [
        Skill("Hammer Spin", 8.0, 0.68, Whirl { radius: 145.0, secs: 2.5 }), Skill("Anvil Charge", 5.0, 1.9, Dash { reach: 280.0, width: 90.0 }),
        Skill("Forge Guard", 13.5, 0.0, Ward { heal: 20.0, secs: 4.5 }), Skill("Great Hammer", 11.5, 4.1, Slam { radius: 175.0 })] },
    Hero { class: "Dea", name: "Dea O'Duble", model: "dea", life: 125.0, speed: 228.0, damage: 22.0, range: 470.0, rate: 1.9, melee: false, hue: Hue::Violet, combo: [Shot, Twin, Great], skills: [
        Skill("Rime Ring", 6.0, 2.0, Nova { radius: 190.0, slow: 3.0 }), Skill("Blink Step", 4.5, 1.0, Dash { reach: 320.0, width: 60.0 }),
        Skill("Prism Ray", 9.0, 0.65, Beam { length: 520.0, secs: 2.0 }), Skill("Sky Ember", 12.0, 4.0, Slam { radius: 165.0 })] },
    Hero { class: "Figre", name: "Father Annunaki", model: "figre", life: 165.0, speed: 228.0, damage: 24.0, range: 106.0, rate: 1.35, melee: true, hue: Hue::Gold, combo: [Cut, Thrust, Smash], skills: [
        Skill("Holy Ground", 10.0, 0.55, Storm { radius: 165.0, secs: 4.0, heal: 1.2 }), Skill("Lancer Rush", 5.5, 1.8, Dash { reach: 270.0, width: 85.0 }),
        Skill("Judging Mauls", 8.0, 1.4, Volley { shots: 7 }), Skill("Heaven Blade", 12.0, 3.8, Slam { radius: 160.0 })] },
];

/// The Dawnsworn's place in the list: whoever comes without a hero of their own is them.
pub const DAWNSWORN: usize = 8;

/// Who is playing, and how much stronger and tougher their gear and choices have made them.
#[derive(Clone, Copy)]
pub struct Chosen {
    pub who: usize,
    pub might: f32,
    pub vigour: f32,
    /// The blessings that came along, by their places in the 2D game's list.
    held: [u8; crate::battle::CARRY],
}

impl Chosen {
    pub fn held(&self) -> Vec<crate::battle::Boon> {
        self.held.iter().filter_map(|&b| crate::battle::Boon::ALL.get(b as usize).copied()).collect()
    }
}

/// Reads what the 2D game left with the page: `class might vigour blessings`, the last a figure for each.
fn read(text: &str) -> Chosen {
    let mut words = text.split_whitespace();
    let who = words.next().and_then(|c| HEROES.iter().position(|h| h.class == c)).unwrap_or(DAWNSWORN);
    let mut share = |most: f32| words.next().and_then(|w| w.parse().ok()).filter(|v: &f32| v.is_finite()).unwrap_or(1.0f32).clamp(1.0, most);
    // Gear helps, but a level is still to be fought for.
    let (might, vigour) = (share(1.5), share(1.4));
    let mut held = [9; crate::battle::CARRY];
    for (to, c) in held.iter_mut().zip(words.next().unwrap_or("").bytes().filter(u8::is_ascii_digit)) {
        *to = c - b'0';
    }
    Chosen { who, might, vigour, held }
}

pub fn chosen() -> Chosen {
    static WHO: OnceLock<Chosen> = OnceLock::new();
    *WHO.get_or_init(|| read(&crate::web::hero()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hero_comes_over_from_the_other_game() {
        let c = read("Wizard 1.25 9");
        assert!(HEROES[c.who].name == "Stormcaller" && c.might == 1.25 && c.vigour == 1.4);
        let c = read("");
        assert!(HEROES[c.who].name == "Dawnsworn" && c.might == 1.0);
        assert!(read("Nobody x NaN").vigour == 1.0);
        use crate::battle::Boon;
        assert!(read("Monk 1 1 0427").held() == [Boon::Wrath, Boon::Storms, Boon::Stone] && read("Monk 1 1 -").held().is_empty());
        for (i, h) in HEROES.iter().enumerate() {
            assert!(HEROES.iter().skip(i + 1).all(|o| o.class != h.class && o.model != h.model));
            assert!(h.combo.iter().all(|b| h.melee != matches!(b, Shot | Twin | Spread | Great)));
        }
        // The one the fight was made with is as he was.
        let s = HEROES[DAWNSWORN].swing(0);
        assert!((s.harm - 26.0).abs() < 0.01 && (s.secs - 0.5).abs() < 0.001 && (s.reach - 2.5).abs() < 0.001);
    }
}
