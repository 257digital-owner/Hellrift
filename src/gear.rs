//! Gear: the six slots, rolled bonuses, and what they add up to.

use serde::{Deserialize, Serialize};

use crate::loot::Rarity;
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Slot { Weapon, Helm, Chest, Boots, Ring, Amulet }

impl Slot {
    pub const ALL: [Slot; 6] = [Slot::Weapon, Slot::Helm, Slot::Chest, Slot::Boots, Slot::Ring, Slot::Amulet];

    pub fn name(self) -> &'static str {
        ["Weapon", "Helm", "Chest", "Boots", "Ring", "Amulet"][self as usize]
    }
    /// How much of an item's power becomes damage.
    fn weight(self) -> f32 {
        if self == Slot::Weapon { 0.32 } else { 0.07 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Bonus { Damage, Life, Crit, Speed, Cooldown }

impl Bonus {
    const ALL: [Bonus; 5] = [Bonus::Damage, Bonus::Life, Bonus::Crit, Bonus::Speed, Bonus::Cooldown];

    pub fn describe(self, value: f32) -> String {
        match self {
            Bonus::Damage => format!("+{value:.0}% damage"),
            Bonus::Life => format!("+{value:.0} life"),
            Bonus::Crit => format!("+{value:.0}% critical chance"),
            Bonus::Speed => format!("+{value:.0}% move speed"),
            Bonus::Cooldown => format!("-{value:.0}% cooldowns"),
        }
    }
    fn epithet(self) -> &'static str {
        match self {
            Bonus::Damage => "of Ruin",
            Bonus::Life => "of the Ox",
            Bonus::Crit => "of the Keen Eye",
            Bonus::Speed => "of the Gale",
            Bonus::Cooldown => "of Quickening",
        }
    }
    /// How much one point is worth when judging which item is better.
    fn worth(self) -> f32 {
        match self {
            Bonus::Damage => 2.2,
            Bonus::Life => 0.35,
            Bonus::Crit => 2.2,
            Bonus::Speed => 1.0,
            Bonus::Cooldown => 1.4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub slot: Slot,
    pub rarity: Rarity,
    pub power: f32,
    pub name: String,
    pub bonuses: Vec<(Bonus, f32)>,
    /// How many times it has been tempered with gold.
    #[serde(default)]
    pub plus: u32,
}

/// The most an item can be tempered.
pub const MOST_PLUS: u32 = 10;
/// A weapon can be taken twice as far.
pub const MOST_WEAPON_PLUS: u32 = 20;

impl Item {
    /// `base` is what a common item of this depth is worth.
    pub fn roll(rng: &mut Rng, rarity: Rarity, base: f32) -> Self {
        let slot = Slot::ALL[rng.below(6)];
        let power = (base * rarity.mult() * rng.range(0.8, 1.25)).round();
        let (count, lift) = match rarity {
            Rarity::Common => (0, 1.0),
            Rarity::Magic => (1, 1.0),
            Rarity::Rare => (2, 1.25),
            Rarity::Legendary => (3, 1.6),
        };
        let mut left = Bonus::ALL.to_vec();
        let bonuses: Vec<(Bonus, f32)> = (0..count)
            .map(|_| {
                let kind = left.swap_remove(rng.below(left.len()));
                let value = match kind {
                    Bonus::Damage => rng.range(3.0, 8.0),
                    Bonus::Life => rng.range(0.8, 1.5) * base,
                    Bonus::Crit => rng.range(2.0, 5.0),
                    Bonus::Speed => rng.range(2.0, 5.0),
                    Bonus::Cooldown => rng.range(2.0, 6.0),
                };
                (kind, (value * lift).round().max(1.0))
            })
            .collect();
        let word = ["Iron", "Blackened", "Rune-cut", "Barrow", "Ashen", "Oathbound"][rng.below(6)];
        let name = match (rarity, bonuses.first()) {
            (Rarity::Legendary, _) => {
                let names: [[&str; 2]; 6] = [
                    ["Emberfall", "Winter's Answer"],
                    ["Crown of Cinders", "The Hollow Visage"],
                    ["Hide of the First Brute", "Mantle of Nine Storms"],
                    ["Ferryman's Tread", "Ashwalkers"],
                    ["Loop of the Drowned King", "The Third Promise"],
                    ["Heart of the Rift", "Tear of the Grotto"],
                ];
                names[slot as usize][rng.below(2)].to_owned()
            }
            (_, Some((kind, _))) => format!("{word} {} {}", slot.name(), kind.epithet()),
            (_, None) => format!("{word} {}", slot.name()),
        };
        Self { slot, rarity, power, name, bonuses, plus: 0 }
    }

    /// Damage from the item's power alone. Each tempering adds a fourteenth.
    pub fn damage(&self) -> f32 {
        self.power * self.slot.weight() * (1.0 + 0.07 * self.plus as f32)
    }
    /// Each tempering makes every bonus a twentieth better.
    pub fn bonus(&self, value: f32) -> f32 {
        value * (1.0 + 0.05 * self.plus as f32)
    }
    /// What the next tempering costs, or nothing if it is as good as it gets.
    pub fn temper_cost(&self) -> Option<u32> {
        let most = if self.slot == Slot::Weapon { MOST_WEAPON_PLUS } else { MOST_PLUS };
        // Past the tenth the price climbs more gently, or nobody would ever pay it.
        let (early, late) = (self.plus.min(MOST_PLUS) as i32, self.plus.saturating_sub(MOST_PLUS) as i32);
        (self.plus < most).then(|| ((35.0 + self.power * 1.4) * 1.32f32.powi(early) * 1.18f32.powi(late)) as u32)
    }
    pub fn label(&self) -> String {
        if self.plus > 0 { format!("{} +{}", self.name, self.plus) } else { self.name.clone() }
    }

    /// One number for deciding whether to wear it.
    pub fn score(&self) -> f32 {
        self.damage() * 2.0 + self.bonuses.iter().map(|&(kind, v)| kind.worth() * self.bonus(v)).sum::<f32>()
    }

    pub fn gold(&self) -> u32 {
        (self.power * 2.0) as u32 + 5
    }
}

/// Everything worn, added together.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Stats {
    pub damage: f32,
    /// The rest are percentages, except life.
    pub more_damage: f32,
    pub life: f32,
    pub crit: f32,
    pub speed: f32,
    pub cooldown: f32,
}

impl Stats {
    pub fn of(worn: &[Option<Item>; 6]) -> Self {
        let mut s = Self::default();
        for item in worn.iter().flatten() {
            s.damage += item.damage();
            for &(kind, v) in &item.bonuses {
                *match kind {
                    Bonus::Damage => &mut s.more_damage,
                    Bonus::Life => &mut s.life,
                    Bonus::Crit => &mut s.crit,
                    Bonus::Speed => &mut s.speed,
                    Bonus::Cooldown => &mut s.cooldown,
                } += item.bonus(v);
            }
        }
        // Limits that keep the pace of the game intact.
        s.crit = s.crit.min(45.0);
        s.speed = s.speed.min(30.0);
        s.cooldown = s.cooldown.min(35.0);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_match_their_rarity() {
        let mut rng = Rng::new(9);
        for _ in 0..500 {
            for (rarity, n) in [(Rarity::Common, 0), (Rarity::Magic, 1), (Rarity::Rare, 2), (Rarity::Legendary, 3)] {
                let item = Item::roll(&mut rng, rarity, 20.0);
                assert_eq!(item.bonuses.len(), n);
                assert!(item.power > 0.0 && item.bonuses.iter().all(|b| b.1 >= 1.0));
                let mut kinds: Vec<_> = item.bonuses.iter().map(|b| b.0 as u8).collect();
                kinds.sort_unstable();
                kinds.dedup();
                assert_eq!(kinds.len(), n, "a bonus was rolled twice");
            }
        }
    }

    #[test]
    fn stats_are_capped() {
        let item = |slot| Item {
            slot, rarity: Rarity::Legendary, power: 100.0, name: String::new(),
            bonuses: vec![(Bonus::Crit, 40.0), (Bonus::Speed, 40.0), (Bonus::Cooldown, 40.0)], plus: 0,
        };
        let s = Stats::of(&Slot::ALL.map(|s| Some(item(s))));
        assert_eq!((s.crit, s.speed, s.cooldown), (45.0, 30.0, 35.0));
        assert!((s.damage - 67.0).abs() < 0.01);
    }
}
