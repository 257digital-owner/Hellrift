//! The Last Lamp, the town's tavern: the house in Lastlight, its door, and the room behind it.

use macroquad::prelude::*;

use crate::map::Map;
use crate::game::Game;
use crate::sound::Sfx;

/// The solid furnishings, in the order `tools/sprites/town.py` pictures them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Furnish {
    House,
    Counter,
    Table,
    Hearth,
}

impl Furnish {
    /// How much larger than pictured it stands in the world.
    pub fn size(self) -> f32 {
        match self {
            Furnish::House => 1.05,
            Furnish::Counter | Furnish::Hearth => 1.2,
            Furnish::Table => 1.15,
        }
    }
    /// What bodies cannot walk through: the middle of a box, from the thing's anchor, and its half size.
    pub fn footprint(self) -> (Vec2, Vec2) {
        match self {
            Furnish::House => (vec2(0.0, -170.0), vec2(139.0, 132.0)),
            Furnish::Counter => (vec2(0.0, -72.0), vec2(186.0, 68.0)),
            Furnish::Table => (vec2(0.0, -34.0), vec2(48.0, 30.0)),
            Furnish::Hearth => (vec2(0.0, -48.0), vec2(104.0, 44.0)),
        }
    }
}

/// The name over the door.
pub const NAME: &str = "The Last Lamp";
/// The doorstep of the house, from its anchor.
pub const STEP_IN: Vec2 = vec2(24.0, -14.0);
/// The doorway of the room, from its middle.
pub const STEP_OUT: Vec2 = vec2(0.0, 306.0);
/// How close to the doorstep takes a hero in, how far to either side of the middle still counts
/// as the way out, and for how long they have to stand there.
const REACH: f32 = 34.0;
const WIDE: f32 = 78.0;
const HOLD: f32 = 0.2;

impl Map {
    /// Where the doorway of this map is: the tavern's own in town, the way out inside.
    pub fn doorway(&self, inside: bool) -> Option<Vec2> {
        if inside {
            self.rooms.first().map(|r| r.mid + STEP_OUT)
        } else {
            self.things.iter().find(|t| t.1 == Furnish::House).map(|t| t.0 + STEP_IN)
        }
    }
}

impl Game {
    pub fn enter_tavern(&mut self) {
        self.pending = None;
        self.inside = true;
        self.map = Map::tavern();
        self.clear_floor();
        self.inside = true;
        self.props.clear();
        self.lairs.clear();
        let door = self.map.doorway(true).expect("a tavern has a door");
        self.set_down(door - vec2(0.0, 80.0));
        self.player.facing = vec2(0.0, -1.0);
        self.quest = crate::rift::Quest { visited: vec![false; self.map.rooms.len()], place: (0, 0.0), goal: f32::MAX, ..Default::default() };
        self.banner = NAME.to_uppercase();
        self.banner_timer = 2.5;
        self.sfx.push(Sfx::Click);
    }

    pub fn leave_tavern(&mut self) {
        self.pending = None;
        self.enter_reach(None);
        if let Some(door) = self.map.doorway(false) {
            self.set_down(door + vec2(0.0, 56.0));
        }
        self.banner = "LASTLIGHT".to_owned();
        self.sfx.push(Sfx::Click);
    }

    /// Takes a hero who stands in a doorway through it.
    pub fn doors(&mut self, dt: f32) {
        let Some(door) = self.map.doorway(self.inside) else { return };
        let off = self.player.pos - door;
        // The way out reaches all the way to the wall, so nobody can walk past it and be stuck.
        let there = if self.inside { off.x.abs() < WIDE && off.y > -REACH } else { off.length() <= REACH };
        if !there {
            self.at_door = 0.0;
            return;
        }
        self.at_door += dt;
        if self.at_door >= HOLD {
            self.at_door = 0.0;
            if self.inside {
                self.leave_tavern();
            } else {
                self.enter_tavern();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;
    use crate::story::Who;

    fn walk_to(g: &mut Game, goal: Vec2, near: f32) -> bool {
        let mut flow = crate::map::Flow::default();
        g.map.lead(&mut flow, goal);
        let mut at = g.player.pos;
        for _ in 0..2000 {
            if at.distance(goal) < near {
                g.player.pos = at;
                return true;
            }
            let to = if g.map.walkable(at, goal, 18.0) { goal } else { g.map.follow(&flow, at, 18.0).unwrap_or(goal) };
            at = g.map.slide(at + (to - at).normalize_or_zero() * 3.5, 18.0);
        }
        false
    }

    #[test]
    fn a_hero_can_walk_in_meet_the_innkeeper_and_walk_out() {
        let mut g = Game::new(Class::Barbarian);
        let door = g.map.doorway(false).expect("the town has a tavern");
        assert!(walk_to(&mut g, door, 20.0), "the door cannot be reached");
        for _ in 0..30 {
            g.doors(1.0 / 60.0);
        }
        assert!(g.inside && g.in_town());
        assert_eq!(g.map.who, [Who::Bram]);
        let bram = g.map.folk[0];
        assert!(walk_to(&mut g, bram + vec2(0.0, 60.0), 20.0), "the innkeeper cannot be reached");
        let back = Game::resume(&g.to_save());
        assert!(back.inside && back.player.pos.distance(g.player.pos) < 1.0, "comes back inside");
        let out = g.map.doorway(true).unwrap();
        assert!(walk_to(&mut g, out, 20.0), "the way out cannot be reached");
        for _ in 0..30 {
            g.doors(1.0 / 60.0);
        }
        assert!(!g.inside && g.map.who.len() == 7);
    }

    /// Walking firmly at the way out leads out, however fast the hero is and wherever they come
    /// at it from: the wall must not stop them somewhere the door does not reach.
    #[test]
    fn pushing_at_the_way_out_always_leaves() {
        for boots in [0.0, 30.0, 80.0] {
            for from in [vec2(0.0, 0.0), vec2(-46.0, 60.0), vec2(46.0, 120.0), vec2(0.0, 58.0)] {
                let mut g = Game::new(Class::Monk);
                g.enter_tavern();
                g.player.stats.speed += boots;
                let mid = g.map.rooms[0].mid;
                g.set_down(mid + from);
                let step = g.player.speed() / 30.0;
                for _ in 0..240 {
                    g.player.pos = g.map.slide(g.player.pos + vec2(0.0, step), 18.0);
                    g.update_tale(1.0 / 30.0);
                    if !g.inside {
                        break;
                    }
                }
                assert!(!g.inside, "boots {boots}, from {from:?}: stuck at {:?}", g.player.pos - mid);
            }
        }
    }

    #[test]
    fn everyone_in_town_can_be_walked_up_to() {
        let mut g = Game::new(Class::Wizard);
        for (p, who) in g.map.folk.clone().into_iter().zip(g.map.who.clone()) {
            let from = g.map.start;
            g.set_down(from);
            assert!(walk_to(&mut g, p, 60.0), "{who:?} cannot be reached");
        }
    }
}
