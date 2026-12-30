//! Legendary gems, which sit in the six places gear is worn and stay there when the gear is
//! changed, and the perils: how dangerous the hero has asked the world to be.

use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use crate::art::{alpha, decal, draw_triangle, glow, mix, patch, scale, stamp, GLOW, RAYS, RUNE, SHAFT, STAR};
use crate::dungeon::View;
use crate::enemy::hurt_enemy;
use crate::fx::{burst, Effect, FloatText, Shape};
use crate::game::Game;
use crate::player::Player;
use crate::sound::Sfx;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Stone {
    Cinderheart,
    Rimeglass,
    VultureEye,
    WidowsRuby,
    Stormknot,
    DancersPearl,
    BarrowMoss,
    Oathstone,
}

/// How many of a gem it takes to reach each rank.
const RANKS: [u16; 5] = [1, 3, 6, 10, 15];

impl Stone {
    pub const ALL: [Stone; 8] = [
        Stone::Cinderheart, Stone::Rimeglass, Stone::VultureEye, Stone::WidowsRuby,
        Stone::Stormknot, Stone::DancersPearl, Stone::BarrowMoss, Stone::Oathstone,
    ];
    pub const KINDS: usize = Self::ALL.len();

    pub fn name(self) -> &'static str {
        ["Cinderheart", "Rimeglass", "Vulture Eye", "Widow's Ruby", "Stormknot", "Dancer's Pearl", "Barrow Moss", "Oathstone"][self as usize]
    }
    pub fn color(self) -> Color {
        let (r, g, b) = [
            (1.0, 0.45, 0.10), (0.45, 0.85, 1.0), (1.0, 0.88, 0.25), (1.0, 0.15, 0.28),
            (0.58, 0.46, 1.0), (0.95, 0.92, 1.0), (0.40, 0.90, 0.35), (1.0, 0.70, 0.35),
        ][self as usize];
        Color::new(r, g, b, 1.0)
    }
    /// How strong it is at a rank: a percentage, except for the Stormknot's seconds.
    pub fn power(self, rank: u8) -> f32 {
        let r = f32::from(rank.clamp(1, 5)) - 1.0;
        match self {
            Stone::Cinderheart => 60.0 + 25.0 * r,
            Stone::Rimeglass => 12.0 + 5.0 * r,
            Stone::VultureEye => 12.0 + 6.0 * r,
            Stone::WidowsRuby => 0.4 + 0.15 * r,
            Stone::Stormknot => 4.0 - 0.4 * r,
            Stone::DancersPearl => 15.0 + 5.0 * r,
            Stone::BarrowMoss => 10.0 + 3.0 * r,
            Stone::Oathstone => 8.0 + 3.0 * r,
        }
    }
    pub fn effect(self, rank: u8) -> [String; 2] {
        let p = self.power(rank);
        match self {
            Stone::Cinderheart => ["Your third blow bursts into".into(), format!("flame for {p:.0}% damage")],
            Stone::Rimeglass => [format!("Blows have a {p:.0}% chance to"), "chill a foe for 2 seconds".into()],
            Stone::VultureEye => [format!("+{p:.0}% damage to foes below"), "a third of their life".into()],
            Stone::WidowsRuby => [format!("Critical blows restore {p:.2}%"), "of your life, twice a second".into()],
            Stone::Stormknot => [format!("Every {p:.1} seconds lightning"), "finds a foe for 180% damage".into()],
            Stone::DancersPearl => [format!("+{p:.0}% damage for 3 seconds"), "after you dodge".into()],
            Stone::BarrowMoss => [format!("{p:.0}% less damage taken while"), "below half your life".into()],
            Stone::Oathstone => [format!("+{p:.0}% damage to elites"), "and Guardians".into()],
        }
    }
    /// What rank so many of them make, and how many the next rank takes.
    pub fn rank(count: u16) -> (u8, Option<u16>) {
        let rank = RANKS.iter().filter(|&&n| count >= n).count();
        (rank as u8, RANKS.get(rank).copied())
    }
}

/// A cut gem, `r` pixels to each side, as bright as `lit`.
pub fn gem_icon(s: Stone, at: Vec2, r: f32, lit: f32) {
    let c = scale(s.color(), lit);
    let p = |x: f32, y: f32| at + vec2(x, y) * r;
    let ink = Color::new(0.05, 0.02, 0.08, 1.0);
    // Four outlines, two gems to each, so that they can be told apart without colour.
    let edge: &[(f32, f32)] = match s as usize % 4 {
        0 => &[(0.0, -1.0), (0.8, -0.3), (0.5, 0.9), (-0.5, 0.9), (-0.8, -0.3)],
        1 => &[(-0.6, -0.8), (0.6, -0.8), (1.0, -0.1), (0.0, 1.0), (-1.0, -0.1)],
        2 => &[(0.0, -1.0), (0.75, 0.0), (0.0, 1.0), (-0.75, 0.0)],
        _ => &[(-0.45, -0.9), (0.45, -0.9), (0.9, -0.45), (0.9, 0.45), (0.45, 0.9), (-0.45, 0.9), (-0.9, 0.45), (-0.9, -0.45)],
    };
    let n = edge.len();
    let shine = 0.45 * lit;
    for (big, front) in [(1.16, false), (1.0, true)] {
        for i in 0..n {
            let (a, b) = (edge[i], edge[(i + 1) % n]);
            // Each face catches the light by the way it leans.
            let lean = ((a.1 + b.1) * -0.5 + (a.0 + b.0) * -0.25).clamp(-1.0, 1.0);
            let face = if front { mix(scale(c, 0.62 + 0.22 * lean), WHITE, shine * (0.35 + 0.5 * lean.max(0.0))) } else { ink };
            draw_triangle(p(a.0 * big, a.1 * big), p(b.0 * big, b.1 * big), at, face);
        }
    }
    for i in 0..n {
        let (a, b) = (edge[i], edge[(i + 1) % n]);
        draw_triangle(p(a.0 * 0.45, a.1 * 0.45), p(b.0 * 0.45, b.1 * 0.45), at, mix(c, WHITE, shine));
    }
}

/// A gem lying on the floor.
pub struct Fallen {
    pub pos: Vec2,
    pub stone: Stone,
}

impl Fallen {
    pub fn draw(&self, view: &View) {
        let (s, c) = (view.screen(self.pos), self.stone.color());
        let t = view.time + self.pos.x * 0.05;
        let beat = 0.85 + 0.15 * (t * 3.2).sin();
        decal(GLOW, s, vec2(74.0, 74.0), 0.0, alpha(c, 0.45 * beat), 1.0, 0.0);
        decal(RUNE, s, vec2(40.0, 40.0), t * 0.7, alpha(c, 0.55), 1.0, 0.2);
        decal(RAYS, s, vec2(84.0, 84.0), -t * 0.4, alpha(c, 0.25), 1.0, 0.4);
        patch(SHAFT, [s + vec2(20.0, 4.0), s + vec2(-20.0, 4.0), s + vec2(-30.0, -300.0), s + vec2(30.0, -300.0)], [alpha(c, 0.5 * beat); 4], 1.0, 0.3);
        let at = s - vec2(0.0, 26.0 + (t * 2.4).sin() * 4.0);
        glow(at, 40.0, 40.0, alpha(c, 0.35));
        crate::art::layer();
        gem_icon(self.stone, at, 14.0, 1.0);
        stamp(STAR, at + vec2(5.0, -6.0), vec2(13.0, 13.0) * beat, t, alpha(WHITE, 0.8), 1.0, 1.0);
    }
}

/// How dangerous the world is, by the hero's own choice.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug, Default, Serialize, Deserialize)]
pub enum Peril {
    #[default]
    Ashen,
    Grim,
    Merciless,
    Hellforged,
}

impl Peril {
    pub const ALL: [Peril; 4] = [Peril::Ashen, Peril::Grim, Peril::Merciless, Peril::Hellforged];

    pub fn name(self) -> &'static str {
        ["ASHEN", "GRIM", "MERCILESS", "HELLFORGED"][self as usize]
    }
    pub fn color(self) -> Color {
        [Color::new(0.80, 0.76, 0.86, 1.0), Color::new(1.0, 0.80, 0.35, 1.0), Color::new(1.0, 0.45, 0.20, 1.0), Color::new(1.0, 0.18, 0.30, 1.0)][self as usize]
    }
    /// The Rift a hero must have reached to ask for it.
    pub fn opens_at(self) -> u32 {
        [1, 5, 12, 20][self as usize]
    }
    /// How much tougher monsters are, and how much harder they strike.
    pub fn foes(self) -> (f32, f32) {
        [(1.0, 1.0), (1.55, 1.3), (2.4, 1.7), (3.8, 2.2)][self as usize]
    }
    /// What experience and gold are multiplied by.
    pub fn pay(self) -> f32 {
        [1.0, 1.4, 2.0, 2.8][self as usize]
    }
    /// How much stronger the things found are.
    pub fn craft(self) -> f32 {
        [1.0, 1.15, 1.35, 1.6][self as usize]
    }
    /// The chance of a legendary from an elite and from anything lesser.
    pub fn legends(self) -> (f32, f32) {
        [(0.35, 0.02), (0.45, 0.03), (0.55, 0.04), (0.65, 0.06)][self as usize]
    }
    /// The chance of a gem from an elite.
    pub fn gems(self) -> f32 {
        [0.08, 0.12, 0.17, 0.24][self as usize]
    }
    /// What it means, in a few words.
    pub fn terms(self) -> String {
        let (life, harm) = self.foes();
        if self == Peril::Ashen {
            return "The world as it is".to_owned();
        }
        format!("Foes {:.0}% tougher, {:.0}% stronger. {:.1}x XP and gold, finer loot.", (life - 1.0) * 100.0, (harm - 1.0) * 100.0, self.pay())
    }
    /// The next one this hero may ask for, or back to the first.
    pub fn next(self, rift: u32) -> Self {
        Self::ALL.into_iter().find(|p| *p > self && rift >= p.opens_at()).unwrap_or(Peril::Ashen)
    }
}

impl Player {
    /// The strength of a gem that is worn, or nothing.
    pub fn stone(&self, s: Stone) -> Option<f32> {
        self.sockets.contains(&Some(s)).then(|| s.power(Stone::rank(self.stones[s as usize]).0))
    }

    /// Puts a gem where a piece of gear is worn, or takes it out if it is there already.
    pub fn set_stone(&mut self, slot: usize, s: Stone) {
        if self.stones[s as usize] == 0 {
            return;
        }
        let there = self.sockets[slot] == Some(s);
        for held in &mut self.sockets {
            if *held == Some(s) {
                *held = None;
            }
        }
        if !there {
            self.sockets[slot] = Some(s);
        }
    }
}

impl Game {
    pub fn drop_stone(&mut self, pos: Vec2) {
        let stone = Stone::ALL[self.rng.below(Stone::KINDS)];
        self.fallen_stones.push(Fallen { pos: self.map.slide(pos + vec2(0.0, 30.0), 14.0), stone });
    }

    /// Keeps a gem. The first of its kind goes straight into an empty place.
    pub fn take_stone(&mut self, s: Stone) {
        let p = &mut self.player;
        let before = Stone::rank(p.stones[s as usize]).0;
        p.stones[s as usize] = p.stones[s as usize].saturating_add(1);
        let (rank, next) = Stone::rank(p.stones[s as usize]);
        if before == 0 {
            if let Some(empty) = p.sockets.iter_mut().find(|k| k.is_none()) {
                *empty = Some(s);
            }
        }
        let have = p.stones[s as usize];
        self.banner = match (rank > before, next) {
            (true, _) if rank > 1 => format!("{} RISES TO RANK {rank}", s.name().to_uppercase()),
            (true, _) => format!("GEM FOUND: {}", s.name().to_uppercase()),
            (false, Some(n)) => format!("{}  {have}/{n} TO RANK {}", s.name().to_uppercase(), rank + 1),
            (false, None) => format!("{} IS AS FINE AS IT GETS", s.name().to_uppercase()),
        };
        self.banner_timer = 3.0;
        self.sfx.push(Sfx::Gem);
        self.sfx.push(Sfx::Rare);
        self.save_wanted = true;
        let (at, c) = (self.player.pos, s.color());
        self.effects.push(Effect::new(Shape::Pillar, at, c));
        burst(&mut self.particles, at, c, 40, 300.0);
        self.texts.push(FloatText { pos: at + vec2(0.0, -70.0), text: s.name().to_owned(), life: 1.6, color: c });
    }

    /// Gems on the floor, and what the worn ones do by themselves.
    pub fn update_stones(&mut self, dt: f32) {
        let at = self.player.pos;
        if let Some(i) = self.fallen_stones.iter().position(|f| f.pos.distance(at) < 54.0) {
            let found = self.fallen_stones.swap_remove(i);
            self.take_stone(found.stone);
        }
        let p = &mut self.player;
        p.dance = (p.dance - dt).max(0.0);
        p.ruby_rest = (p.ruby_rest - dt).max(0.0);
        p.storm_wait = (p.storm_wait - dt).max(0.0);
        let (vulture, oath) = (p.stone(Stone::VultureEye).unwrap_or(0.0), p.stone(Stone::Oathstone).unwrap_or(0.0));
        let (rime, ruby) = (p.stone(Stone::Rimeglass).unwrap_or(0.0), p.stone(Stone::WidowsRuby));
        let mut crits = false;
        for e in &mut self.enemies {
            e.frail = 1.0 + if e.hp < e.max_hp / 3.0 { vulture / 100.0 } else { 0.0 } + if e.elite || e.boss { oath / 100.0 } else { 0.0 };
            let (struck, crit) = std::mem::take(&mut e.struck);
            crits |= crit;
            // A blow that lands is felt, and a hard one more.
            if struck {
                self.feel.touch(if crit { 28 } else { 16 });
            }
            self.fatal.landed += u32::from(struck);
            if struck && rime > 0.0 && self.rng.chance(rime / 100.0) {
                e.slow = e.slow.max(2.0);
                burst(&mut self.particles, e.pos, Stone::Rimeglass.color(), 8, 130.0);
            }
        }
        if let (Some(heal), true, true) = (ruby, crits, self.player.ruby_rest <= 0.0) {
            self.player.heal(heal);
            self.player.ruby_rest = 0.5;
        }
        if let (Some(secs), true) = (self.player.stone(Stone::Stormknot), self.player.storm_wait <= 0.0) {
            let near = self.enemies.iter().enumerate()
                .filter(|(_, e)| e.awake && e.pos.distance(at) < 420.0 && self.map.sight(at, e.pos))
                .min_by(|a, b| a.1.pos.distance(at).total_cmp(&b.1.pos.distance(at)))
                .map(|(i, _)| i);
            if let Some(i) = near {
                self.player.storm_wait = secs;
                let (dmg, crit) = (self.player.damage() * 1.8, self.player.crit());
                let e = &mut self.enemies[i];
                self.effects.push(Effect::new(Shape::Bolt { to: e.pos }, e.pos - vec2(-60.0, 620.0), Stone::Stormknot.color()));
                hurt_enemy(e, dmg, crit, at, 60.0, &mut self.texts, &mut self.particles);
                self.sfx.push(Sfx::Bolt);
            }
        }
    }

    /// Tells the hero of a peril that has just opened, once the name of the place has been read.
    pub fn announce_peril(&mut self) {
        if self.quest.age < 3.4 {
            return;
        }
        if let Some(p) = self.new_peril.take() {
            self.banner = format!("{} PERIL IS OPEN - CHOOSE IT WHILE PAUSED", p.name());
            self.banner_timer = 4.0;
            self.sfx.push(Sfx::Quest);
        }
    }

    /// The hero asks for more, or less.
    pub fn change_peril(&mut self) {
        self.peril = self.peril.next(self.depth);
        self.save_wanted = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    #[test]
    fn gems_grow_with_their_number() {
        assert_eq!([0, 1, 2, 3, 6, 10, 14, 15, 99].map(|n| Stone::rank(n).0), [0, 1, 1, 2, 3, 4, 4, 5, 5]);
        for s in Stone::ALL {
            for r in 1..5 {
                // Seconds between strikes shrink; everything else grows.
                assert_eq!(s.power(r + 1) > s.power(r), s != Stone::Stormknot, "{s:?}");
            }
        }
    }

    #[test]
    fn a_gem_sits_in_one_place_only() {
        let mut p = Player::new(Class::Monk);
        p.set_stone(0, Stone::Oathstone);
        assert_eq!(p.sockets[0], None, "a gem that was never found cannot be worn");
        p.stones[Stone::Oathstone as usize] = 3;
        p.set_stone(0, Stone::Oathstone);
        p.set_stone(4, Stone::Oathstone);
        assert_eq!((p.sockets[0], p.sockets[4]), (None, Some(Stone::Oathstone)));
        assert_eq!(p.stone(Stone::Oathstone), Some(Stone::Oathstone.power(2)));
        p.set_stone(4, Stone::Oathstone);
        assert_eq!(p.stone(Stone::Oathstone), None);
    }

    #[test]
    fn perils_open_with_depth_and_come_round_again() {
        assert_eq!(Peril::Ashen.next(1), Peril::Ashen);
        assert_eq!(Peril::Ashen.next(5), Peril::Grim);
        assert_eq!(Peril::Grim.next(5), Peril::Ashen);
        assert_eq!(Peril::Merciless.next(27), Peril::Hellforged);
        assert_eq!(Peril::Hellforged.next(27), Peril::Ashen);
        // The first is the game as it has always been.
        assert_eq!((Peril::Ashen.foes(), Peril::Ashen.legends(), Peril::Ashen.pay()), ((1.0, 1.0), (0.35, 0.02), 1.0));
    }
}
