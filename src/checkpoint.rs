//! Coming back to where you were, and recalling to town.
use crate::fx::{Effect, Shape};
use crate::game::Game;
use crate::sound::Sfx;
use crate::story::{Door, Place};
use crate::zones::Zone;
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

/// Seconds of standing still that a recall takes.
pub const RECALL: f32 = 2.0;

/// Which measure the lands and floors are laid to. They were smaller before 2.
pub const MEASURE: u8 = 2;

/// Where a hero was when the game was last saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    /// The gate gone down, or none in the open world.
    pub door: Option<Door>,
    /// Written by older versions for a hero in the inn, which is gone: they come back to the square.
    #[serde(default)]
    pub inn: bool,
    /// The measure of the land they stood in; none in older saves.
    #[serde(default)]
    pub measure: u8,
    pub x: f32,
    pub y: f32,
    /// Share of life.
    pub life: f32,
    // The rest describes a Rift floor, so the same one can be laid again.
    pub wave: u32,
    pub seed: u64,
    pub toll: f32,
    /// The gate stands open.
    pub open: bool,
    /// Packs with nobody left.
    pub cleared: Vec<usize>,
    pub shrines: Vec<usize>,
    pub vaults: Vec<usize>,
}

impl Game {
    pub fn mark(&self) -> Option<Mark> {
        if self.dead || self.in_match() {
            return None;
        }
        let door = match self.place {
            Place::Reach => None,
            Place::Rift(door) => Some(door),
        };
        let gone = |i: &usize| !self.enemies.iter().any(|e| e.pack == *i);
        Some(Mark {
            door,
            inn: false,
            measure: MEASURE,
            x: self.player.pos.x,
            y: self.player.pos.y,
            life: self.player.hp / self.player.max_hp,
            wave: self.wave,
            seed: self.floor_seed,
            toll: self.quest.toll,
            open: door.is_some() && self.quest.open.is_some(),
            cleared: if door.is_some() { (0..self.map.packs.len()).filter(gone).collect() } else { Vec::new() },
            shrines: self.quest.shrines.iter().enumerate().filter(|(_, s)| s.used.is_some()).map(|(i, _)| i).collect(),
            vaults: self.quest.vaults.iter().enumerate().filter(|(_, v)| v.open.is_some()).map(|(i, _)| i).collect(),
        })
    }

    /// Puts a hero who has just been set down in town back where the mark says.
    pub fn go_back(&mut self, m: &Mark) {
        if m.inn || m.door == Some(Door::Throne) {
            return;
        }
        // A place in a land that has grown since is no longer the same place: they come back to
        // the square, or to the beginning of the floor they were on.
        let grown = m.measure != MEASURE;
        if grown && m.door.is_none() {
            return;
        }
        if let Some(door) = m.door {
            self.place = Place::Rift(door);
            self.wave = m.wave;
            self.lay_floor(m.seed);
            if grown {
                self.returned = true;
                return;
            }
            self.enemies.retain(|e| !m.cleared.contains(&e.pack));
            self.quest.toll = m.toll;
            for (i, s) in self.quest.shrines.iter_mut().enumerate() {
                if m.shrines.contains(&i) {
                    s.used = Some(9.0);
                }
            }
            for (i, v) in self.quest.vaults.iter_mut().enumerate() {
                if m.vaults.contains(&i) {
                    v.open = Some(9.0);
                }
            }
            if m.open {
                self.quest.open = Some(9.0);
                self.quest.surged = true;
                self.enemies.retain(|e| !e.boss);
            }
        }
        self.set_down(vec2(m.x, m.y));
        self.near_folk = self.map.folk.iter().position(|p| p.distance(self.player.pos) < crate::realm::HAIL);
        self.player.hp = self.player.max_hp * m.life.clamp(0.3, 1.0);
        // A moment's grace, in case something is standing right there.
        self.player.ward = 3.0;
        self.returned = true;
        self.banner = "BACK WHERE YOU LEFT OFF".to_owned();
        self.banner_timer = 3.0;
    }

    pub fn in_town(&self) -> bool {
        self.place == Place::Reach && self.map.zone_at(self.player.pos) == Zone::Hall
    }

    /// Begins the recall to town, or calls off one already begun.
    pub fn recall(&mut self) {
        if self.in_match() {
            self.leave_online("YOU LEFT THE MATCH");
            return;
        }
        if self.recalling.take().is_some() || self.dead {
            return;
        }
        if self.in_town() {
            return;
        }
        self.recalling = Some((0.0, self.player.hp));
        self.player.move_target = None;
        self.sfx.push(Sfx::Bless);
    }

    /// From the menus: back to the middle of town from wherever the hero is.
    pub fn go_to_town(&mut self) {
        self.paused = false;
        self.close_world_map();
        if self.in_town() {
            self.recalling = None;
            self.arrive_in_town();
        } else if self.recalling.is_none() {
            self.recall();
        }
    }

    fn arrive_in_town(&mut self) {
        self.set_down(self.map.start);
        self.near_folk = self.map.folk.iter().position(|p| p.distance(self.player.pos) < crate::realm::HAIL);
        self.banner = "LASTLIGHT".to_owned();
        self.banner_timer = 3.0;
        self.effects.push(Effect::new(Shape::Pillar, self.player.pos, SKYBLUE));
        self.sfx.push(Sfx::Gate);
    }

    /// `busy` is whether the hero is moving, fighting or blocking.
    pub fn tick_recall(&mut self, busy: bool, dt: f32) {
        let Some((spent, life)) = self.recalling else { return };
        let hurt = self.player.hp < life - 0.5;
        if busy || hurt {
            self.recalling = None;
            self.banner = "RECALL BROKEN".to_owned();
            self.banner_timer = 1.2;
            return;
        }
        let spent = spent + dt;
        if spent < RECALL {
            self.recalling = Some((spent, self.player.hp));
            return;
        }
        self.recalling = None;
        if self.place == Place::Reach {
            self.arrive_in_town();
            return;
        }
        self.enter_reach(None);
        let at = self.player.pos;
        self.effects.push(Effect::new(Shape::Pillar, at, SKYBLUE));
        self.sfx.push(Sfx::Gate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    fn down_a_gate() -> Game {
        let mut g = Game::new(Class::Barbarian);
        g.enter_reach(None);
        g.enter_rift(Door::Deep);
        g
    }

    #[test]
    fn a_hero_comes_back_to_the_same_spot_on_the_same_floor() {
        let mut g = down_a_gate();
        let first = g.enemies.iter().find(|e| e.pack < g.map.packs.len()).unwrap().pack;
        g.enemies.retain(|e| e.pack != first);
        g.quest.toll = 3.0;
        let to = g.map.packs[first].pos;
        g.set_down(to);
        g.player.hp = g.player.max_hp * 0.6;
        let saved = g.to_save();
        let back = Game::resume(&saved);
        assert_eq!(back.place, Place::Rift(Door::Deep));
        assert!(back.player.pos.distance(g.player.pos) < 1.0, "{:?} {:?}", back.player.pos, g.player.pos);
        assert_eq!((back.floor_seed, back.wave, back.quest.toll), (g.floor_seed, g.wave, 3.0));
        assert!(back.enemies.iter().all(|e| e.pack != first), "a beaten pack came back");
        assert!((back.player.hp / back.player.max_hp - 0.6).abs() < 0.01);
    }

    #[test]
    fn a_fallen_hero_wakes_in_town() {
        let mut g = down_a_gate();
        g.dead = true;
        let back = Game::resume(&g.to_save());
        assert!(back.in_town());
    }

    #[test]
    fn recalling_takes_two_quiet_seconds_and_breaks_when_hit() {
        let mut g = down_a_gate();
        g.recall();
        g.tick_recall(false, 1.0);
        g.player.hp -= 10.0;
        g.tick_recall(false, 1.5);
        assert!(g.recalling.is_none() && !g.in_town(), "a blow must break it");
        g.recall();
        g.tick_recall(false, 1.0);
        g.tick_recall(false, 1.1);
        assert!(g.in_town());
    }
}

#[cfg(test)]
mod older_saves {
    use super::*;
    use crate::player::Class;
    use crate::sites::Site;

    #[test]
    fn a_hero_saved_in_the_smaller_lands_wakes_somewhere_sound() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        let home = g.player.pos;
        g.set_down(g.map.stones[2]);
        let mark = g.mark().expect("they live");
        g.enter_reach(None);
        g.go_back(&mark);
        assert!(g.player.pos.distance(g.map.stones[2]) < 80.0, "one of this measure is gone back to");
        g.enter_reach(None);
        g.go_back(&Mark { measure: 0, ..mark.clone() });
        assert_eq!(g.player.pos, home, "an older one leads to the square");
        g.go_back(&Mark { measure: 0, door: Some(Door::Map(Site::Forge)), cleared: vec![0, 1, 2], ..mark });
        assert!(g.place == Place::Rift(Door::Map(Site::Forge)) && g.player.pos.distance(g.map.start) < 1.0 && !g.enemies.is_empty());
    }
}
