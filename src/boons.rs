//! Boons: small powers, one chosen at every gate, and the blessings of shrines.

use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use crate::enemy::hurt_enemy;
use crate::fx::{Effect, Shape};
use crate::game::Game;
use crate::player::Player;
use crate::rng::Rng;
use crate::sound::Sfx;

/// The most of one boon a hero can hold.
pub const MOST: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Boon {
    KeenFang,
    ThickHide,
    LongStride,
    HawkEye,
    ArcSpark,
    CinderFist,
    RedThirst,
    QuickHands,
    Lodestone,
    GraveBurst,
    WarDrum,
    ThornCoat,
}

impl Boon {
    pub const ALL: [Boon; 12] = [
        Boon::KeenFang, Boon::ThickHide, Boon::LongStride, Boon::HawkEye, Boon::ArcSpark, Boon::CinderFist,
        Boon::RedThirst, Boon::QuickHands, Boon::Lodestone, Boon::GraveBurst, Boon::WarDrum, Boon::ThornCoat,
    ];

    pub fn name(self) -> &'static str {
        ["Keen Fang", "Thick Hide", "Long Stride", "Hawk Eye", "Arc Spark", "Cinder Fist",
         "Red Thirst", "Quick Hands", "Lodestone", "Grave Burst", "War Drum", "Thorn Coat"][self as usize]
    }
    pub fn effect(self) -> [&'static str; 2] {
        [
            ["You deal", "10% more damage"],
            ["+10% life, and you", "take 4% less damage"],
            ["You run 6% faster and", "dodge 8% sooner"],
            ["Your blows are 5% more", "likely to be critical"],
            ["Blows may leap as lightning", "to three more foes"],
            ["Every fifth attack", "bursts into flame"],
            ["Every kill restores", "0.7% of your life"],
            ["Your skills recover", "6% sooner"],
            ["+25% gold, and pickups", "fly to you from afar"],
            ["Slain foes may explode,", "hurting those around"],
            ["Your Ultimate charges", "12% faster"],
            ["When you are struck, foes", "beside you are struck back"],
        ][self as usize]
    }
    pub fn color(self) -> Color {
        match self {
            Boon::KeenFang | Boon::RedThirst => Color::new(1.0, 0.26, 0.24, 1.0),
            Boon::ThickHide | Boon::ThornCoat => Color::new(0.52, 0.90, 0.36, 1.0),
            Boon::LongStride | Boon::QuickHands => Color::new(0.40, 0.92, 1.0, 1.0),
            Boon::HawkEye | Boon::Lodestone => Color::new(1.0, 0.82, 0.30, 1.0),
            Boon::ArcSpark => Color::new(0.52, 0.66, 1.0, 1.0),
            Boon::CinderFist | Boon::WarDrum => Color::new(1.0, 0.54, 0.16, 1.0),
            Boon::GraveBurst => Color::new(0.80, 0.44, 1.0, 1.0),
        }
    }

    /// Three different boons the hero can still take.
    pub fn offer(player: &Player, rng: &mut Rng) -> Vec<Boon> {
        let mut left: Vec<Boon> = Boon::ALL.into_iter().filter(|&b| player.boon(b) < MOST).collect();
        let n = left.len().min(3);
        (0..n).map(|_| left.swap_remove(rng.below(left.len()))).collect()
    }
}

impl Player {
    /// How many of a boon the hero holds.
    pub fn boon(&self, b: Boon) -> usize {
        self.boons.iter().filter(|&&x| x == b).count()
    }
    pub fn boonf(&self, b: Boon) -> f32 {
        self.boon(b) as f32
    }
}

/// What touching a shrine gives, for a while.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Blessing {
    Wrath,
    Gales,
    Stone,
    Fortune,
    Storms,
}

impl Blessing {
    pub const ALL: [Blessing; 5] = [Blessing::Wrath, Blessing::Gales, Blessing::Stone, Blessing::Fortune, Blessing::Storms];
    pub const SECS: f32 = 30.0;

    pub fn name(self) -> &'static str {
        ["Shrine of Wrath", "Shrine of Gales", "Shrine of Stone", "Shrine of Fortune", "Shrine of Storms"][self as usize]
    }
    /// What it is called when it is carried.
    pub fn title(self) -> &'static str {
        ["Blessing of Wrath", "Blessing of Gales", "Blessing of Stone", "Blessing of Fortune", "Blessing of Storms"][self as usize]
    }
    pub fn effect(self) -> &'static str {
        ["+35% damage", "+25% speed, skills recover faster", "half damage taken", "richer loot and gold", "lightning strikes your foes"][self as usize]
    }
    pub fn color(self) -> Color {
        match self {
            Blessing::Wrath => Color::new(1.0, 0.30, 0.20, 1.0),
            Blessing::Gales => Color::new(0.45, 1.0, 0.85, 1.0),
            Blessing::Stone => Color::new(1.0, 0.80, 0.36, 1.0),
            Blessing::Fortune => Color::new(1.0, 0.90, 0.24, 1.0),
            Blessing::Storms => Color::new(0.48, 0.66, 1.0, 1.0),
        }
    }
}

impl Game {
    /// Called once for every swing or shot that starts.
    pub fn boon_attack(&mut self, aim: Vec2) {
        let n = self.player.boonf(Boon::CinderFist);
        if n == 0.0 {
            return;
        }
        self.player.fifth = (self.player.fifth + 1) % 5;
        if self.player.fifth == 0 {
            let at = self.map.throw(self.player.pos, self.player.pos + aim * 90.0);
            let radius = 95.0 + 15.0 * n;
            let dmg = self.player.damage() * (0.5 + 0.5 * n);
            self.blast(at, radius, dmg, Color::new(1.0, 0.55, 0.16, 1.0));
        }
    }

    /// Fire that hurts every monster around a place.
    pub fn blast(&mut self, at: Vec2, radius: f32, dmg: f32, color: Color) {
        let crit = self.player.crit();
        self.effects.push(Effect::new(Shape::Blast { radius }, at, color));
        self.sfx.push(Sfx::Smash);
        self.feel.quake(4.0);
        for e in self.enemies.iter_mut().filter(|e| e.pos.distance(at) < radius + e.radius) {
            hurt_enemy(e, dmg, crit, at, 160.0, &mut self.texts, &mut self.particles);
        }
    }

    /// Called when a primary attack lands: lightning may leap onwards from there.
    pub fn boon_hit(&mut self, at: Vec2) {
        let n = self.player.boonf(Boon::ArcSpark);
        if n == 0.0 || self.spark_rest > 0.0 || !self.rng.chance(0.14 + 0.08 * n) {
            return;
        }
        self.spark_rest = 0.35;
        self.lightning(at, 3, self.player.damage() * (0.35 + 0.25 * n));
    }

    /// Lightning from a place to the nearest few monsters in turn.
    pub fn lightning(&mut self, from: Vec2, leaps: usize, dmg: f32) {
        let color = Color::new(0.55, 0.75, 1.0, 1.0);
        let crit = self.player.crit();
        let mut at = from;
        let mut struck: Vec<usize> = Vec::new();
        for _ in 0..leaps {
            let next = self.enemies.iter().enumerate()
                .filter(|(i, e)| e.hp > 0.0 && !struck.contains(i) && (6.0..260.0).contains(&e.pos.distance(at)) && self.map.sight(at, e.pos))
                .min_by(|a, b| a.1.pos.distance(at).total_cmp(&b.1.pos.distance(at)))
                .map(|(i, _)| i);
            let Some(i) = next else { break };
            let to = self.enemies[i].pos;
            self.effects.push(Effect::new(Shape::Bolt { to }, at, color));
            hurt_enemy(&mut self.enemies[i], dmg, crit, at, 40.0, &mut self.texts, &mut self.particles);
            struck.push(i);
            at = to;
        }
        if !struck.is_empty() {
            self.sfx.push(Sfx::Bolt);
        }
    }

    /// Called for every monster that falls.
    pub fn boon_kill(&mut self, at: Vec2) {
        let thirst = self.player.boonf(Boon::RedThirst);
        if thirst > 0.0 {
            self.player.heal(0.7 * thirst);
        }
        let grave = self.player.boonf(Boon::GraveBurst);
        // Explosions queue up instead of calling each other, so a crowd cannot recurse.
        if grave > 0.0 && self.rng.chance(0.10 + 0.07 * grave) {
            let dmg = self.player.damage() * (0.4 + 0.3 * grave);
            self.fuses.push((at, 0.12, dmg));
        }
    }

    /// Called when the hero is struck.
    pub fn boon_hurt(&mut self) {
        let n = self.player.boonf(Boon::ThornCoat);
        if n == 0.0 || self.thorn_rest > 0.0 {
            return;
        }
        self.thorn_rest = 1.0;
        let (at, crit, dmg) = (self.player.pos, self.player.crit(), self.player.damage() * 0.55 * n);
        self.effects.push(Effect::new(Shape::Nova { radius: 120.0 }, at, Boon::ThornCoat.color()));
        for e in self.enemies.iter_mut().filter(|e| e.pos.distance(at) < 120.0 + e.radius) {
            hurt_enemy(e, dmg, crit, at, 220.0, &mut self.texts, &mut self.particles);
        }
    }

    /// The storm, the fuses and the rests that run down with time.
    pub fn update_boons(&mut self, dt: f32) {
        self.spark_rest -= dt;
        self.thorn_rest -= dt;
        let mut lit = std::mem::take(&mut self.fuses);
        for f in &mut lit {
            f.1 -= dt;
        }
        let (now, later): (Vec<_>, Vec<_>) = lit.into_iter().partition(|f| f.1 <= 0.0);
        self.fuses = later;
        for (at, _, dmg) in now {
            self.blast(at, 100.0, dmg, Boon::GraveBurst.color());
        }
        if self.player.blessed(Blessing::Storms) {
            self.storm_rest -= dt;
            if self.storm_rest <= 0.0 {
                self.storm_rest = 0.5;
                let at = self.player.pos;
                self.lightning(at, 1, self.player.damage() * 1.3);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    #[test]
    fn three_different_boons_are_offered_until_they_run_out() {
        let mut p = Player::new(Class::Wizard);
        let mut rng = Rng::new(3);
        let mut taken = 0;
        loop {
            let o = Boon::offer(&p, &mut rng);
            let mut seen: Vec<u8> = o.iter().map(|b| *b as u8).collect();
            seen.dedup();
            assert_eq!(seen.len(), o.len());
            let Some(&b) = o.first() else { break };
            p.boons.push(b);
            taken += 1;
        }
        assert_eq!(taken, Boon::ALL.len() * MOST);
    }
}
