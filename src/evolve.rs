//! Growing through XP: points to spend at every level, and evolutions that
//! change the hero's form and grant a power.

use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use crate::fx::{burst, Effect, Shape};
use crate::game::Game;
use crate::player::{Class, Player};
use crate::sound::Sfx;

/// The levels at which a hero evolves.
pub const EVOLVE_AT: [u32; 4] = [5, 10, 16, 24];

/// What it takes to get from this level to the next. Steep while a hero learns the trade, and gentler
/// after the tenth, so that there is always another level in sight.
pub fn xp_for(level: u32) -> f32 {
    let early = level.clamp(1, 10) as i32 - 1;
    let late = level.saturating_sub(10) as i32;
    60.0 * 1.45f32.powi(early) * 1.26f32.powi(late)
}

/// Seconds without a wound after which life begins to come back, and how long it takes to get going.
pub const CALM: f32 = 4.0;
const WARMS: f32 = 2.0;


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attr { Might, Vigor, Grace, Focus }

impl Attr {
    pub const ALL: [Attr; 4] = [Attr::Might, Attr::Vigor, Attr::Grace, Attr::Focus];

    pub fn name(self) -> &'static str {
        ["Might", "Vigor", "Grace", "Focus"][self as usize]
    }
    pub fn effect(self) -> &'static str {
        ["+2.5% damage", "+8 life, wounds close faster", "+0.8% crit, +0.6% speed", "-1% cooldowns, +2% Ult charge"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Perk {
    WideReach, Bloodthirst, QuickFeet,
    Shockwave, IronWill, SwiftMind,
    Echo, StormHeart, SecondWind,
    Phoenix, Devout, Deathblow,
}

impl Perk {
    /// The three powers offered at an evolution.
    pub fn offered(stage: usize) -> [Perk; 3] {
        use Perk::*;
        [[WideReach, Bloodthirst, QuickFeet], [Shockwave, IronWill, SwiftMind], [Echo, StormHeart, SecondWind], [Phoenix, Devout, Deathblow]][stage.min(3)]
    }
    pub fn name(self) -> &'static str {
        ["Wide Reach", "Bloodthirst", "Quick Feet", "Shockwave", "Iron Will", "Swift Mind", "Echo", "Storm Heart", "Second Wind", "Phoenix Blood", "Devout", "Deathblow"][self as usize]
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
            ["Life returns twice as fast,", "even in the thick of it"],
            ["Blessings last half as long", "again and heal you 20%"],
            ["The Fatal Blow is ready", "a third sooner"],
        ][self as usize]
    }
}

/// What the hero is called at each stage.
pub fn title(class: Class, form: usize) -> &'static str {
    let names = match class {
        Class::Barbarian => ["Ravager", "Warbreaker", "Hornlord", "Avatar of Ruin"],
        Class::Wizard => ["Stormcaller", "Spellwright", "Starcaller", "Avatar of Storms"],
        Class::Monk => ["Sunfist", "Dawnfist", "Halo Sage", "Avatar of the Sun"],
        Class::Necromancer => ["Gravewright", "Gravecaller", "Bone Sovereign", "Avatar of the Grave"],
        Class::DemonHunter => ["Duskstalker", "Nightstalker", "Ravenwing", "Avatar of Dusk"],
        Class::Druid => ["Briarkin", "Briarwarden", "Stagheart", "Avatar of the Wild"],
        Class::Sorceress => ["Pyrewitch", "Flamecaller", "Pyre Queen", "Avatar of Embers"],
        Class::Paladin => ["Dawnsworn", "Daybringer", "Radiant Shield", "Avatar of Morning"],
        Class::Hexer => ["Bogweaver", "Bogspeaker", "Rot Prophet", "Avatar of the Mire"],
        Class::Huntress => ["Longspear", "Hawkeye", "Spear Matron", "Avatar of the Hunt"],
        Class::Assassin => ["Veilblade", "Nightblade", "Silent Hand", "Avatar of the Veil"],
        Class::Mask => ["Golden Mask", "Keeper of Silence", "Keeper of Dawn", "Avatar of Gold"],
        Class::Duce => ["Duce The Maker", "Forgehand", "Hammer Lord", "Avatar of the Forge"],
        Class::Dea => ["Dea O'Duble", "Great Stormcaller", "Starcaller", "Avatar of Storms"],
        Class::Figre => ["Father Annunaki", "The Annunaki", "Winged Champion", "Avatar of Dawn"],
        Class::Crusader => ["Aegisborn", "Oathkeeper", "Winged Champion", "Avatar of Dawn"],
    };
    let last = match class {
        Class::Barbarian => "Ruin Ascendant",
        Class::Wizard => "Storm Ascendant",
        Class::Monk => "Sun Ascendant",
        Class::Necromancer => "Grave Ascendant",
        Class::DemonHunter => "Dusk Ascendant",
        Class::Druid => "Wild Ascendant",
        Class::Sorceress => "Ember Ascendant",
        Class::Paladin => "Morning Ascendant",
        Class::Hexer => "Mire Ascendant",
        Class::Huntress => "Hunt Ascendant",
        Class::Assassin => "Veil Ascendant",
        Class::Mask => "God of the Silent Dawn",
        Class::Duce => "God of the Forge",
        Class::Dea => "God of Storms",
        Class::Crusader => "Dawn Ascendant",
        Class::Figre => "The God",
    };
    names.get(form).copied().unwrap_or(last)
}

/// The level the earned heroes are, and stay.
pub const GOD_LEVEL: u32 = 40;

impl Class {
    /// Whether this is one of those who must be earned. They come as Gods, and are as they are.
    pub fn earned(self) -> bool {
        matches!(self, Class::Mask | Class::Duce | Class::Dea | Class::Figre)
    }
}

impl Player {
    /// What the hero is called: an earned one by who they are, and any other by the name chosen.
    pub fn name(&self) -> &'static str {
        if self.class.earned() { crate::player::class_def(self.class).name } else { self.look.name() }
    }
    /// Makes an earned hero the God they are: the last level, every form, and no other look than their own.
    pub fn ascend(&mut self) {
        if !self.class.earned() {
            return;
        }
        (self.level, self.xp) = (GOD_LEVEL, 0.0);
        self.xp_next = xp_for(GOD_LEVEL);
        if self.perks.len() < EVOLVE_AT.len() {
            self.perks = vec![Perk::WideReach, Perk::IronWill, Perk::Echo, Perk::Deathblow];
        }
        if self.attrs.iter().sum::<u32>() == 0 {
            self.attrs = [10, 10, 10, 9];
        }
        (self.look, self.wardrobe) = (Default::default(), [None; 3]);
        self.refresh();
        self.hp = self.max_hp;
    }
    /// How many times the hero has evolved.
    pub fn form(&self) -> usize {
        self.perks.len().min(EVOLVE_AT.len())
    }
    /// The form as it is painted: the last is the one before it, in a greater light.
    pub fn figure(&self) -> usize {
        self.form().min(3)
    }
    pub fn has(&self, perk: Perk) -> bool {
        self.perks.contains(&perk)
    }
    /// Whether an evolution is waiting for the player to choose a power.
    pub fn can_evolve(&self) -> bool {
        self.form() < EVOLVE_AT.len() && self.level >= EVOLVE_AT[self.form()]
    }
    /// One point for every level after the first.
    pub fn points_left(&self) -> u32 {
        (self.level - 1).saturating_sub(self.attrs.iter().sum())
    }
    /// Life that comes back every second, as a percentage of the whole: a little all the time for those
    /// who have grown, and a good deal once nothing has hurt them for a while.
    pub fn regrowth(&self) -> f32 {
        let (vigor, form) = (self.attr(Attr::Vigor), self.form() as f32);
        let fighting = 0.02 * vigor + 0.06 * form;
        let resting = 2.0 + 0.10 * vigor + 0.5 * form;
        let k = ((self.unhurt - CALM) / WARMS).clamp(0.0, 1.0);
        let phoenix = if self.has(Perk::Phoenix) { 2.0 } else { 1.0 };
        (fighting + (resting - fighting) * k) * phoenix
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
    /// Wounds close by themselves.
    pub fn regrow(&mut self, dt: f32) {
        let p = &mut self.player;
        p.unhurt += dt;
        if p.hp > 0.0 && p.hp < p.max_hp {
            let rate = p.regrowth();
            p.heal(rate * dt);
        }
    }

    /// How much more is learnt from a kill in the middle of a long combo: up to half again.
    pub fn lesson(&self) -> f32 {
        1.0 + 0.01 * self.fatal.chain.min(50) as f32
    }

    /// Takes one of the powers on offer and changes form.
    pub fn evolve(&mut self, choice: usize) {
        if !self.player.can_evolve() {
            return;
        }
        let perk = Perk::offered(self.player.form())[choice.min(2)];
        self.player.perks.push(perk);
        self.player.refresh();
        self.player.hp = self.player.max_hp;
        self.player.ult = 100.0;
        // A new form comes with a blessing, if there is a hand free to take it.
        self.player.keep(crate::boons::Blessing::ALL[self.player.form() % 5]);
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

    #[test]
    fn levels_never_get_cheaper_and_grow_gently_later_on() {
        for l in 1..60 {
            assert!(xp_for(l + 1) > xp_for(l) * 1.2);
            assert!(xp_for(l) <= 60.0 * 1.45f32.powi(l as i32 - 1) * 1.001, "dearer than it was at {l}");
        }
        assert_eq!(xp_for(1), 60.0);
    }

    #[test]
    fn wounds_close_when_nothing_has_hurt_for_a_while() {
        let mut g = Game::new(Class::Barbarian);
        g.player.hp = g.player.max_hp * 0.5;
        for _ in 0..180 {
            g.regrow(1.0 / 60.0);
        }
        assert!((g.player.hp / g.player.max_hp - 0.5).abs() < 0.001, "a new hero does not heal in the middle of a fight");
        for _ in 0..600 {
            g.regrow(1.0 / 60.0);
        }
        let share = g.player.hp / g.player.max_hp;
        assert!((0.60..0.70).contains(&share), "{share}");
        // Those who have grown heal faster, and the dead not at all.
        let slow = g.player.regrowth();
        g.player.perks = vec![Perk::IronWill, Perk::Echo, Perk::Echo, Perk::Phoenix];
        assert!(g.player.regrowth() > slow * 2.0 && g.player.form() == 4);
        g.player.hp = 0.0;
        g.regrow(1.0);
        assert_eq!(g.player.hp, 0.0);
    }

    #[test]
    fn the_last_evolution_comes_at_twenty_four_with_its_own_name() {
        let mut g = Game::new(Class::Hexer);
        g.player.level = 24;
        for _ in 0..5 {
            g.evolve(1);
        }
        assert_eq!(g.player.perks, [Perk::Bloodthirst, Perk::IronWill, Perk::StormHeart, Perk::Devout]);
        assert_eq!((title(Class::Hexer, 4), g.player.figure()), ("Mire Ascendant", 3));
        assert_eq!(g.player.held.len(), crate::blessings::CARRY);
    }
}

#[cfg(test)]
mod god_tests {
    use super::*;
    use crate::skills::{skills, Kind};

    #[test]
    fn the_earned_are_gods_at_forty_and_stay_as_they_are() {
        for class in [Class::Mask, Class::Duce, Class::Dea, Class::Figre] {
            let mut g = Game::new(class);
            assert!(g.player.level == GOD_LEVEL && g.player.form() == 4 && !g.player.can_evolve(), "{class:?}");
            g.gain_xp(1e9);
            assert_eq!(g.player.level, GOD_LEVEL);
            // A save from before, or one that has been given another look, comes back a God in their own.
            let mut old = g.to_save();
            (old.level, old.perks, old.attrs, old.look.name) = (3, Vec::new(), [0; 4], 4);
            let p = Player::from_save(&old);
            assert!(p.level == GOD_LEVEL && p.form() == 4 && p.look == Default::default(), "{class:?}");
            assert_eq!(p.name(), crate::player::class_def(class).name);
        }
        assert_eq!(Game::new(Class::Monk).player.level, 1);
    }

    #[test]
    fn no_two_gods_share_a_move_and_every_one_works() {
        let mut seen: Vec<&str> = Vec::new();
        for class in crate::player::CLASSES {
            if !class.earned() {
                seen.extend(skills(class).iter().map(|s| s.name));
            }
        }
        for class in [Class::Mask, Class::Duce, Class::Dea, Class::Figre] {
            for (slot, def) in skills(class).iter().enumerate() {
                assert!(!seen.contains(&def.name), "{}", def.name);
                seen.push(def.name);
                let mut g = Game::new(class);
                g.enemies.clear();
                let i = g.spawn_at(g.player.pos + vec2(90.0, 0.0), false, false, 0);
                (g.enemies[i].hp, g.enemies[i].max_hp) = (1e9, 1e9);
                let at = g.enemies[i].pos;
                g.cast_skill(slot, at);
                for _ in 0..240 {
                    g.update_works(1.0 / 60.0);
                }
                if matches!(def.kind, Kind::Fan { shots, .. } if g.projectiles.len() != shots as usize) {
                    panic!("{} loosed nothing", def.name);
                }
                if !matches!(def.kind, Kind::Ward { .. } | Kind::Fan { .. }) {
                    assert!(g.enemies[i].hp < 1e9, "{} hurt nothing", def.name);
                }
            }
        }
    }
}
