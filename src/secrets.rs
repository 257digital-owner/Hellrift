//! The bookshelves of Lastlight, set in rows against the town's north wall, and the three of them that are doors. A hero who
//! stands before one of those hears it give; it slides along the wall and shows a small room cut into the rock behind,
//! where something is kept and where a secret of the tale is kept.

use macroquad::prelude::*;

use crate::actors::Scenery;
use crate::game::Game;
use crate::map::Map;
use crate::props::{Prop, PropKind};
use crate::scenery::Monument;
use crate::sound::Sfx;
use crate::story::{Line, Who};

/// Where along the north wall the doors are, from the middle of the town.
pub const DOORS: [f32; 3] = [-720.0, -384.0, 576.0];
/// Half the width of the way behind a shelf: the shelf alone stops it.
pub const WAY: f32 = 46.0;
/// The room behind, and the rock between it and the town.
pub const ROOM: Vec2 = Vec2::new(144.0, 144.0);
pub const ROCK: f32 = 192.0;
/// How far in front of the wall a shelf stands.
const OUT: f32 = 22.0;
/// How far a door slides along the wall, and how long it must be stood before.
const SLIDE: f32 = 84.0;
const STAND: f32 = 0.7;
/// The chapters that must be over before each door will give: the last one speaks of what is known only near the end.
const AFTER: [u8; 3] = [1, 1, 34];

/// One of the doors.
pub struct Door {
    /// Which of the three it is.
    pub which: usize,
    /// Where its shelf stands when shut, and the middle of the room behind it.
    pub shelf: Vec2,
    pub room: Vec2,
    /// How far it has slid, from 0 to 1, and how long it has been stood before.
    pub open: f32,
    pub stood: f32,
}

/// What each room keeps: the Warden's, Maera's, and the one where the Golden Mask was made.
const KEPT: [&[Line]; 3] = [
    &[
        (Who::Tale, "A Warden's coat hangs on the wall. His ledger lies open at the last page."),
        (Who::Tale, "\"The four seals keep us out of the Rift. The eight nails keep something in. I have heard it breathing.\""),
        (Who::Tale, "\"It is as tall as a tower, and it burns. It waits at the end of the road behind the Oblivion Gate.\""),
    ],
    &[
        (Who::Tale, "A narrow bed, and a rope that runs up through the ceiling to the gate bell. A note is pinned to it."),
        (Who::Maera, "If the bell tolls and I am not in this room, then it is not I who rings it. Do not answer it alone."),
    ],
    &[
        (Who::Tale, "A mould lies on the bench, in the shape of a face. There is gold dust in the corners, and it is empty."),
        (Who::Mask, "So you found where I was made. I was somebody, once, and I stood where you stand."),
        (Who::Mask, "Finish everything there is to finish. Then come and wear my face, and be somebody again."),
    ],
];
fn words(which: usize) -> &'static [Line] {
    KEPT[which.min(2)]
}

impl Map {
    /// Stands the rows of shelves along the town's north wall. `top` is where that wall is, and `rooms` the middles of
    /// the rooms cut behind it. Done once everything else is in place and known to be joined, as a shut door parts
    /// its room from the rest.
    pub fn shelve(&mut self, mid: f32, top: f32, rooms: &[Vec2]) {
        let y = top + OUT;
        for (which, (&x, &room)) in DOORS.iter().zip(rooms).enumerate() {
            let shelf = vec2(mid + x, y);
            // Whatever else was dropped here makes way.
            self.monuments.retain(|m| m.pos.distance(shelf) > 210.0 || m.radius == 0.0);
            for dx in [-80.0, SLIDE + 84.0] {
                let pos = shelf + vec2(dx, 0.0);
                self.monuments.push(Monument { pos, kind: Scenery::Bookshelf, radius: Scenery::Bookshelf.girth() });
            }
            let kind = Scenery::Bookshelf;
            self.secrets.push(Door { which, shelf, room, open: 0.0, stood: 0.0 });
            self.monuments.push(Monument { pos: shelf, kind, radius: kind.girth() });
        }
        for d in &self.secrets {
            let pos = d.room - vec2(0.0, ROOM.y - 46.0);
            self.monuments.push(Monument { pos, kind: Scenery::Candles, radius: Scenery::Candles.girth() });
            if let Some((high, color, radius, flame)) = Scenery::Candles.light(crate::zones::Zone::Hall) {
                self.lamps.push(crate::map::Lamp { pos, hook: pos, high, color, radius, flame, salt: d.which as u32 * 97 });
            }
        }
        self.settle();
    }

    /// Slides a door to `open` of the way. Once it is clear of the way it stops nobody.
    fn slide_door(&mut self, i: usize, open: f32) {
        let d = &mut self.secrets[i];
        // Known by where it stands, not by its place in the list: the town's gates clear things away after this is made.
        let was = d.shelf + vec2(SLIDE * d.open, 0.0);
        d.open = open;
        let pos = d.shelf + vec2(SLIDE * open, 0.0);
        let Some(at) = self.monuments.iter().position(|m| m.kind == Scenery::Bookshelf && m.pos.distance(was) < 1.0) else { return };
        self.monuments[at].pos = pos;
        if open >= 1.0 {
            // It comes to rest just before its neighbour, out of the way.
            self.monuments[at].radius = 0.0;
            self.settle();
        }
    }

    /// The doors a hero opened before stand open.
    pub fn leave_open(&mut self, found: u8) {
        for i in 0..self.secrets.len() {
            if found & (1 << self.secrets[i].which) != 0 {
                self.slide_door(i, 1.0);
            }
        }
    }

    /// Whether `p` lies in a room whose door is still shut, and so is not to be drawn on the map.
    pub fn hidden_at(&self, p: Vec2) -> bool {
        self.secrets.iter().any(|d| d.open < 1.0 && (p.x - d.room.x).abs() < ROOM.x + 20.0 && p.y < d.shelf.y - OUT - 8.0 && p.y > d.room.y - ROOM.y - 20.0)
    }

    /// What is left lying in the rooms behind the doors.
    pub fn hoards(&self) -> impl Iterator<Item = Prop> + '_ {
        self.secrets.iter().map(|d| Prop { pos: d.room, kind: PropKind::Chest, broken: false })
    }
}

impl Game {
    /// Whether this hero has come far enough for the door to give.
    pub fn door_gives(&self, which: usize) -> bool {
        self.story.chapter >= AFTER[which]
    }

    pub fn update_secrets(&mut self, dt: f32) {
        let hero = self.player.pos;
        for i in 0..self.map.secrets.len() {
            let d = &self.map.secrets[i];
            let (which, open, shelf, room) = (d.which, d.open, d.shelf, d.room);
            if open >= 1.0 {
                let read = 16 << which;
                if self.story.secrets & read == 0 && hero.distance(room) < 110.0 && self.talk.is_none() && self.pending_talk.is_none() {
                    self.story.secrets |= read;
                    self.pending_talk = Some((0.3, words(which)));
                }
            } else if open > 0.0 {
                self.map.slide_door(i, (open + dt / 0.9).min(1.0));
            } else if self.door_gives(which) && hero.distance(shelf + vec2(0.0, 52.0)) < 46.0 {
                self.map.secrets[i].stood += dt;
                if self.map.secrets[i].stood >= STAND {
                    self.story.secrets |= 1 << which;
                    self.map.slide_door(i, 0.02);
                    self.sfx.push(Sfx::Gate);
                    self.banner = "A HIDDEN WAY".to_owned();
                    self.banner_timer = 2.4;
                }
            } else {
                self.map.secrets[i].stood = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    #[test]
    fn every_door_parts_its_room_from_the_town_until_it_is_stood_before() {
        for seed in [1, 2, 3, 77] {
            let mut map = Map::world(seed);
            assert_eq!(map.secrets.len(), 3, "seed {seed}");
            for i in 0..3 {
                let (shelf, room) = (map.secrets[i].shelf, map.secrets[i].room);
                let front = shelf + vec2(0.0, 80.0);
                assert!(map.free(front) > 16.0, "seed {seed} door {i}: nowhere to stand");
                assert!(!map.walkable(front, room, 16.0), "seed {seed} door {i}: open when shut");
                assert!(map.hidden_at(room));
                map.slide_door(i, 1.0);
                assert!(map.walkable(front, room, 16.0), "seed {seed} door {i}: shut when open");
                assert!(!map.hidden_at(room));
            }
        }
    }

    #[test]
    fn a_hero_who_stands_before_a_shelf_finds_the_way_and_keeps_it() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        g.enemies.clear();
        g.story.chapter = 1;
        g.player.pos = g.map.secrets[0].shelf + vec2(0.0, 52.0);
        for _ in 0..90 {
            g.update_secrets(1.0 / 30.0);
        }
        assert_eq!(g.story.secrets & 1, 1);
        assert!(g.map.secrets[0].open >= 1.0);
        let (shelf, room) = (g.map.secrets[0].shelf, g.map.secrets[0].room);
        assert!(g.map.walkable(shelf + vec2(0.0, 80.0), room, 16.0), "the shelf itself has moved out of the way");
        g.player.pos = g.map.secrets[0].room;
        g.update_secrets(1.0 / 30.0);
        assert_eq!(g.pending_talk.map(|t| t.1.len()), Some(3));
        // The last door waits for the end of the tale.
        g.player.pos = g.map.secrets[2].shelf + vec2(0.0, 52.0);
        for _ in 0..90 {
            g.update_secrets(1.0 / 30.0);
        }
        assert_eq!(g.map.secrets[2].open, 0.0);
    }
}
