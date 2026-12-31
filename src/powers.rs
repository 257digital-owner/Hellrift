//! Powers that are earned by deeds. They are not chosen or bought: once the deed is done they work of themselves.
//! None of it is saved, for every deed can be read from the hero as they are.

use macroquad::prelude::*;

use crate::enemy::hurt_enemy;
use crate::fx::{Effect, Shape};
use crate::game::Game;
use crate::sound::Sfx;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power {
    HuntersOath,
    ClockworkHeart,
    WintersBreath,
    Starfall,
    LastLight,
    TitansGrip,
}

/// Seconds between two falling stars, two cold breaths, and two times the Last Light can save.
const STAR_EVERY: f32 = 7.0;
const BREATH_EVERY: f32 = 9.0;
const LIGHT_EVERY: f32 = 60.0;
/// How far the star and the breath reach.
const STAR_REACH: f32 = 420.0;
const BREATH_REACH: f32 = 200.0;

impl Power {
    pub const ALL: [Power; 6] = [Power::HuntersOath, Power::ClockworkHeart, Power::WintersBreath, Power::Starfall, Power::LastLight, Power::TitansGrip];

    pub fn name(self) -> &'static str {
        ["Hunter's Oath", "Clockwork Heart", "Winter's Breath", "Starfall", "Last Light", "Titan's Grip"][self as usize]
    }
    pub fn does(self) -> &'static str {
        [
            "You deal 10% more damage",
            "Your skills recover 10% sooner",
            "Every 9 seconds, foes beside you are slowed",
            "Every 7 seconds, a star strikes a foe",
            "Near death, heal 35% (once a minute)",
            "You deal 15% more damage",
        ][self as usize]
    }
    pub fn deed(self) -> &'static str {
        ["Slay 500 foes", "Win 3 levels", "Reach level 15", "Win 8 levels", "Reach level 25", "Wear a weapon tempered to +15"][self as usize]
    }
    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// How the powers stand on this floor.
#[derive(Default)]
pub struct Powers {
    /// Those the hero has, a bit to each; nothing until it has first been looked into.
    held: Option<u8>,
    star: f32,
    breath: f32,
    light: f32,
}

impl crate::player::Player {
    pub fn power(&self, p: Power) -> bool {
        self.powers & p.bit() != 0
    }
}

impl Game {
    fn deed_done(&self, p: Power) -> bool {
        let won = self.sites_won.iter().filter(|&&w| w > 0).count();
        match p {
            Power::HuntersOath => self.kills >= 500,
            Power::ClockworkHeart => won >= 3,
            Power::WintersBreath => self.player.level >= 15,
            Power::Starfall => won >= 8,
            Power::LastLight => self.player.level >= 25,
            Power::TitansGrip => self.player.gear[0].as_ref().is_some_and(|w| w.plus >= 15),
        }
    }

    /// Looks into what has been earned, says so when something new has been, and lets the powers work.
    pub fn update_powers(&mut self, dt: f32) {
        let held = Power::ALL.into_iter().filter(|&p| self.deed_done(p)).fold(0, |all, p| all | p.bit());
        if let Some(had) = self.powers.held {
            if let Some(new) = Power::ALL.into_iter().find(|p| held & !had & p.bit() != 0) {
                self.banner = format!("NEW POWER: {}", new.name().to_uppercase());
                self.banner_timer = 4.0;
                self.sfx.push(Sfx::Level);
            }
        }
        self.powers.held = Some(held);
        self.player.powers = held;

        let at = self.player.pos;
        self.powers.star = (self.powers.star - dt).max(0.0);
        self.powers.breath = (self.powers.breath - dt).max(0.0);
        self.powers.light = (self.powers.light - dt).max(0.0);
        if self.dead {
            return;
        }
        if self.player.power(Power::Starfall) && self.powers.star == 0.0 {
            let prey = self.enemies.iter().filter(|e| e.awake && e.hp > 0.0 && e.pos.distance(at) < STAR_REACH)
                .min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at))).map(|e| e.pos);
            if let Some(mark) = prey {
                self.powers.star = STAR_EVERY;
                let (hit, crit) = (self.player.damage() * 2.5, self.player.crit());
                self.effects.push(Effect::new(Shape::StarBomb { radius: 90.0 }, mark, Color::new(1.0, 0.86, 0.45, 1.0)));
                self.sfx.push(Sfx::Slam);
                for e in self.enemies.iter_mut().filter(|e| e.pos.distance(mark) < 90.0 + e.radius) {
                    hurt_enemy(e, hit, crit, mark, 160.0, &mut self.texts, &mut self.particles);
                }
            }
        }
        if self.player.power(Power::WintersBreath) && self.powers.breath == 0.0 && self.enemies.iter().any(|e| e.awake && e.pos.distance(at) < BREATH_REACH) {
            self.powers.breath = BREATH_EVERY;
            self.effects.push(Effect::new(Shape::Frost { radius: BREATH_REACH }, at, Color::new(0.55, 0.85, 1.0, 1.0)));
            self.sfx.push(Sfx::Frost);
            for e in self.enemies.iter_mut().filter(|e| e.pos.distance(at) < BREATH_REACH + e.radius) {
                e.slow = e.slow.max(2.5);
            }
        }
        if self.player.power(Power::LastLight) && self.powers.light == 0.0 && self.player.hp > 0.0 && self.player.hp < self.player.max_hp * 0.3 {
            self.powers.light = LIGHT_EVERY;
            self.player.heal(35.0);
            self.effects.push(Effect::new(Shape::Pillar, at, WHITE));
            self.sfx.push(Sfx::Bless);
            self.banner = "LAST LIGHT".to_owned();
            self.banner_timer = 2.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::{Item, Slot, MOST_PLUS, MOST_WEAPON_PLUS};
    use crate::loot::Rarity;
    use crate::player::Class;
    use crate::rng::Rng;

    #[test]
    fn powers_come_with_their_deeds_and_do_what_they_say() {
        let mut g = Game::new(Class::Barbarian);
        g.update_powers(0.1);
        assert!(Power::ALL.into_iter().all(|p| !g.player.power(p)));
        let before = g.player.damage();
        g.kills = 500;
        g.update_powers(0.1);
        assert!(g.player.power(Power::HuntersOath) && (g.player.damage() / before - 1.1).abs() < 0.01 && g.banner.contains("NEW POWER"));
        // A star for whoever is near, and life for a hero nearly gone.
        (g.player.level, g.sites_won) = (25, vec![1; 8]);
        g.enemies.clear();
        let i = g.spawn_at(g.player.pos + vec2(100.0, 0.0), false, false, 0);
        (g.enemies[i].hp, g.enemies[i].max_hp, g.enemies[i].awake) = (1e9, 1e9, true);
        g.player.hp = g.player.max_hp * 0.1;
        g.update_powers(0.1);
        assert!(g.enemies[i].hp < 1e9 && g.player.hp > g.player.max_hp * 0.4 && g.enemies[i].slow > 2.0);
    }

    #[test]
    fn a_weapon_is_tempered_further_than_the_rest() {
        let mut rng = Rng::new(3);
        let mut item = Item::roll(&mut rng, Rarity::Rare, 40.0);
        item.slot = Slot::Weapon;
        item.plus = MOST_PLUS;
        let ten = item.damage();
        let mut last = 0;
        while let Some(cost) = item.temper_cost() {
            assert!(cost > last);
            (last, item.plus) = (cost, item.plus + 1);
        }
        assert!(item.plus == MOST_WEAPON_PLUS && item.damage() > ten * 1.3);
        item.slot = Slot::Helm;
        item.plus = MOST_PLUS;
        assert!(item.temper_cost().is_none());
    }
}
