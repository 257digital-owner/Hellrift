//! Growing through XP: points to spend at every level, and evolutions that
//! change the hero's form and grant a power.

use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use crate::fx::{burst, Effect, Shape};
use crate::game::Game;
use crate::player::{Class, Player};
use crate::sound::Sfx;

/// The levels at which a hero evolves.
pub const EVOLVE_AT: [u32; 3] = [5, 10, 16];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attr { Might, Vigor, Grace, Focus }

impl Attr {
    pub const ALL: [Attr; 4] = [Attr::Might, Attr::Vigor, Attr::Grace, Attr::Focus];

    pub fn name(self) -> &'static str {
        ["Might", "Vigor", "Grace", "Focus"][self as usize]
    }
    pub fn effect(self) -> &'static str {
        ["+2.5% damage", "+8 life", "+0.8% crit, +0.6% speed", "-1% cooldowns, +2% Ult charge"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Perk {
    WideReach, Bloodthirst, QuickFeet,
    Shockwave, IronWill, SwiftMind,
    Echo, StormHeart, SecondWind,
}

impl Perk {
    /// The three powers offered at an evolution.
    pub fn offered(stage: usize) -> [Perk; 3] {
        use Perk::*;
        [[WideReach, Bloodthirst, QuickFeet], [Shockwave, IronWill, SwiftMind], [Echo, StormHeart, SecondWind]][stage.min(2)]
    }
    pub fn name(self) -> &'static str {
        ["Wide Reach", "Bloodthirst", "Quick Feet", "Shockwave", "Iron Will", "Swift Mind", "Echo", "Storm Heart", "Second Wind"][self as usize]
    }
    pub fn effect(self) -> [&'static str; 2] {
        [
            ["Skills cover a", "20% larger area"],
            ["Every kill restores", "1% of your life"],
            ["Dodge recovers a third", "sooner, +6% speed"],
            ["Your combo finisher", "blasts all around you"],
            ["You take 15%", "less damage"],
            ["Skills recover", "12% sooner"],
            ["1 in 4 skills is", "ready again at once"],
            ["Your Ultimate lasts", "3 seconds longer"],
            ["Once per Rift, a deadly", "blow leaves you at 30%"],
        ][self as usize]
    }
}

/// What the hero is called at each stage.
pub fn title(class: Class, form: usize) -> &'static str {
    let names = match class {
        Class::Barbarian => ["Barbarian", "Warbreaker", "Hornlord", "Avatar of Ruin"],
        Class::Wizard => ["Wizard", "Spellwright", "Starcaller", "Avatar of Storms"],
        Class::Monk => ["Monk", "Dawnfist", "Halo Sage", "Avatar of the Sun"],
        Class::Necromancer => ["Necromancer", "Gravecaller", "Bone Sovereign", "Avatar of the Grave"],
        Class::DemonHunter => ["Demon Hunter", "Nightstalker", "Ravenwing", "Avatar of Dusk"],
        Class::Druid => ["Thorn Druid", "Briarwarden", "Stagheart", "Avatar of the Wild"],
        Class::Sorceress => ["Ember Sorceress", "Flamecaller", "Pyre Queen", "Avatar of Embers"],
        Class::Paladin => ["Dawn Paladin", "Sunsworn", "Radiant Shield", "Avatar of Morning"],
        Class::Hexer => ["Mire Hexer", "Bogspeaker", "Rot Prophet", "Avatar of the Mire"],
        Class::Huntress => ["Javelin Huntress", "Hawkeye", "Spear Matron", "Avatar of the Hunt"],
        Class::Assassin => ["Veil Assassin", "Nightblade", "Silent Hand", "Avatar of the Veil"],
        Class::Crusader => ["Crusader", "Oathkeeper", "Winged Champion", "Avatar of Dawn"],
    };
    names[form.min(3)]
}

impl Player {
    /// How many times the hero has evolved.
    pub fn form(&self) -> usize {
        self.perks.len().min(3)
    }
    pub fn has(&self, perk: Perk) -> bool {
        self.perks.contains(&perk)
    }
    /// Whether an evolution is waiting for the player to choose a power.
    pub fn can_evolve(&self) -> bool {
        self.form() < 3 && self.level >= EVOLVE_AT[self.form()]
    }
    /// One point for every level after the first.
    pub fn points_left(&self) -> u32 {
        (self.level - 1).saturating_sub(self.attrs.iter().sum())
    }
    pub fn attr(&self, a: Attr) -> f32 {
        self.attrs[a as usize] as f32
    }
    pub fn spend(&mut self, a: Attr) -> bool {
        let ok = self.points_left() > 0;
        if ok {
            self.attrs[a as usize] += 1;
            self.refresh();
        }
        ok
    }
}

impl Game {
    /// Takes one of the powers on offer and changes form.
    pub fn evolve(&mut self, choice: usize) {
        if !self.player.can_evolve() {
            return;
        }
        let perk = Perk::offered(self.player.form())[choice.min(2)];
        self.player.perks.push(perk);
        self.player.refresh();
        self.player.hp = self.player.max_hp;
        self.dress_wanted = true;
        self.save_wanted = true;
        self.sfx.push(Sfx::Ultimate);
        self.sfx.push(Sfx::Level);
        self.banner = title(self.player.class, self.player.form()).to_uppercase();
        self.banner_timer = 3.0;
        let (at, color) = (self.player.pos, self.player.color());
        burst(&mut self.particles, at, color, 90, 460.0);
        self.effects.push(Effect::new(Shape::Nova { radius: 320.0 }, at, color));
        self.effects.push(Effect::new(Shape::Pillar, at, color));
        self.effects.push(Effect::new(Shape::Pillar, at, WHITE));
        self.feel.quake(12.0);
        // The blast of light throws the monsters back.
        for e in self.enemies.iter_mut().filter(|e| e.pos.distance(at) < 340.0) {
            e.knockback += (e.pos - at).normalize_or_zero() * 700.0;
        }
        self.dangers.clear();
        self.shots.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_and_evolutions_follow_the_level() {
        let mut p = Player::new(Class::Monk);
        assert_eq!((p.points_left(), p.can_evolve()), (0, false));
        p.level = 5;
        assert!(p.can_evolve());
        for _ in 0..4 {
            assert!(p.spend(Attr::Vigor));
        }
        assert!(!p.spend(Attr::Vigor), "spent more points than earned");
        p.perks.push(Perk::IronWill);
        assert!(!p.can_evolve() && p.form() == 1);
    }
}
