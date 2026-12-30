//! The painted places, laid out from their plans: the way in to the south, the Guardian's
//! circle in the middle, a place to fight on each side, the treasure to the north, and a walk
//! round the outside so the circle can be left for last.

use macroquad::prelude::*;

use super::{Form, Ground, Lamp, Map, Passage, Patch, Pool, Role, Room, Runner, SLAB};
use crate::actors::Scenery;
use crate::rng::Rng;
use crate::scenery::Monument;
use crate::sites::Site;

/// World units to the metre of the plans.
pub const METRE: f32 = 44.0;
/// Radius of the Guardian's circle, and how near its middle starts the fight.
pub const ARENA: f32 = 16.0 * METRE;
pub const TRIGGER: f32 = 15.0 * METRE;
/// Where the middle of the circle lies in the world.
const MIDDLE: Vec2 = Vec2::new(2832.0, 2592.0);
/// Which room is which.
pub const ENTRY: usize = 0;
pub const CIRCLE: usize = 1;
pub const WEST: usize = 2;
pub const EAST: usize = 3;
pub const NORTH: usize = 4;

fn snap(v: f32) -> f32 {
    (v / (SLAB / 2.0)).round() * SLAB / 2.0
}

/// A point given in metres from the middle of the circle.
fn at(x: f32, z: f32) -> Vec2 {
    MIDDLE + vec2(snap(x * METRE), snap(z * METRE))
}

fn plan(site: Site, rng: &mut Rng) -> (Vec<Room>, Vec<Passage>) {
    let zone = site.zone();
    let mut room = |x: f32, z: f32, w: f32, h: f32, form, role| {
        let half = vec2(snap(w * METRE / 2.0), snap(h * METRE / 2.0));
        Room { mid: at(x, z), half, inner: vec2(0.0, 2.0) * SLAB, form, role, zone, salt: rng.below(500) as i32 }
    };
    let rooms = vec![
        room(0.0, 34.0, 24.0, 18.0, Form::Cut, Role::Start),
        room(0.0, 0.0, 32.0, 32.0, Form::Round, Role::Arena),
        room(-38.0, -8.0, 28.0, 24.0, Form::Cut, Role::Fight),
        room(38.0, -8.0, 28.0, 24.0, Form::Cut, Role::Fight),
        room(0.0, -34.0, 30.0, 20.0, Form::Hall, Role::Shrine),
        // The turns of the outer walk.
        room(-38.0, 34.0, 11.0, 11.0, Form::Round, Role::Way),
        room(38.0, 34.0, 11.0, 11.0, Form::Round, Role::Way),
        room(-38.0, -34.0, 11.0, 11.0, Form::Round, Role::Way),
        room(38.0, -34.0, 11.0, 11.0, Form::Round, Role::Way),
    ];
    // Four ways from the circle, then the walk round: the pairs share a line across or down.
    let ways = [
        (ENTRY, CIRCLE, 4.0), (CIRCLE, WEST, 4.0), (CIRCLE, EAST, 4.0), (NORTH, CIRCLE, 4.0),
        (ENTRY, 5, 3.5), (ENTRY, 6, 3.5), (5, WEST, 3.5), (6, EAST, 3.5),
        (WEST, 7, 3.5), (EAST, 8, 3.5), (7, NORTH, 3.5), (8, NORTH, 3.5),
    ];
    let passages = ways
        .into_iter()
        .map(|(i, j, half)| {
            let (a, b) = (rooms[i].mid, rooms[j].mid);
            let (a, b) = if (a.x - b.x).abs() > (a.y - b.y).abs() {
                let y = snap((a.y + b.y) / 2.0);
                (vec2(a.x, y), vec2(b.x, y))
            } else {
                let x = snap((a.x + b.x) / 2.0);
                (vec2(x, a.y), vec2(x, b.y))
            };
            let door = |from: Vec2, to: Vec2, room: &Room| {
                let way = (to - from).normalize_or_zero();
                let mut p = from;
                while p.distance(to) > 8.0 && room.reach(p) > -24.0 {
                    p += way * 8.0;
                }
                p
            };
            Passage { a, b, half: snap(half * METRE), rooms: (i, j), doors: (door(b, a, &rooms[i]), door(a, b, &rooms[j])) }
        })
        .collect();
    (rooms, passages)
}

impl Map {
    /// The painted place, the same every time but for where its smaller things fall.
    pub fn site(site: Site, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let (rooms, passages) = plan(site, &mut rng);
        let (mut map, loops, rows) = Self::raise(rooms, passages).expect("the plans are closed");
        map.site = Some(site);
        map.build_walls(&loops, &mut rng);
        map.dress(site, &mut rng);
        map.space_out();
        map.settle();
        // Nobody wakes inside a crystal.
        for i in 0..map.packs.len() {
            map.packs[i].pos = map.slide(map.packs[i].pos, 40.0);
        }
        map.pave(rows, &mut rng);
        map
    }

    fn brazier(&mut self, pos: Vec2, rng: &mut Rng) {
        let kind = Scenery::Brazier;
        // Far enough from every wall to walk round it: a corner cut off leaves less room than it seems.
        let mid = self.rooms[self.room_at(pos)].mid;
        let mut pos = pos;
        while self.wall(pos) < kind.girth() + 62.0 && pos.distance(mid) > 100.0 {
            pos += (mid - pos).normalize_or_zero() * 8.0;
        }
        let zone = self.zone_at(pos);
        self.monuments.push(Monument { pos, kind, radius: kind.girth() });
        if let Some((high, color, radius, flame)) = kind.light(zone) {
            self.lamps.push(Lamp { pos, hook: pos, high, color, radius, flame, salt: rng.below(1000) as u32 });
        }
    }

    fn dress(&mut self, site: Site, rng: &mut Rng) {
        let zone = site.zone();
        let mid = |m: &Map, i: usize| m.rooms[i].mid;
        let (entry, circle, west, east, north) = (mid(self, ENTRY), mid(self, CIRCLE), mid(self, WEST), mid(self, EAST), mid(self, NORTH));
        self.start = entry + vec2(0.0, 144.0);
        self.arena = circle;
        // The way on stands at the edge of the circle, clear of the four ways in.
        self.gate = circle - vec2(300.0, 312.0);
        self.shrines = vec![north + vec2(384.0, 120.0)];
        self.vaults = vec![north + vec2(-384.0, 120.0)];
        self.colossus = Some(north + vec2(0.0, 168.0));
        for h in &self.passages {
            if h.rooms.0 == CIRCLE || h.rooms.1 == CIRCLE {
                let (a, b) = h.doors;
                let way = (b - a).normalize_or_zero();
                self.runners.push(Runner { a: a + way * 24.0, b: b - way * 24.0, zone });
            }
        }
        // Eight fires ring the circle, between the ways in.
        for k in 0..8 {
            let a = (k as f32 + 0.5) * std::f32::consts::TAU / 8.0;
            self.brazier(circle + vec2(a.cos(), a.sin()) * (ARENA - 84.0), rng);
        }
        for i in [ENTRY, WEST, EAST] {
            let (m, half) = (self.rooms[i].mid, self.rooms[i].half);
            for corner in [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0), vec2(1.0, 1.0)] {
                self.brazier(m + corner * (half - vec2(120.0, 120.0)), rng);
            }
        }
        let tall = match site {
            Site::Cathedral | Site::Candlewax | Site::Gallows | Site::Ironroot | Site::Chapel => Scenery::Column,
            Site::Nest => Scenery::Stalagmite,
            Site::Moor => Scenery::Obelisk,
            Site::Forge | Site::Foundry => Scenery::Boiler,
            Site::Temple | Site::Crater | Site::Catacombs | Site::Coast | Site::Ashfall | Site::Dock => Scenery::Column,
            Site::Ruins | Site::Throne | Site::Glass | Site::Sky | Site::Below | Site::Observatory | Site::Fen => Scenery::Obelisk,
            Site::Maw => Scenery::Stalagmite,
        };
        let small: &[Scenery] = match site {
            Site::Ironroot => &[Scenery::Rack, Scenery::Bones, Scenery::Skulls, Scenery::Brazier, Scenery::Crate],
            Site::Nest => &[Scenery::Mushrooms, Scenery::Bones, Scenery::Skulls, Scenery::Fern, Scenery::Mushrooms],
            Site::Moor => &[Scenery::Bones, Scenery::Fern, Scenery::Skulls, Scenery::Rack, Scenery::Fern],
            Site::Chapel => &[Scenery::Candles, Scenery::Candelabra, Scenery::Sarcophagus, Scenery::Candles, Scenery::Statue],
            Site::Fen => &[Scenery::Crystals, Scenery::Crystals, Scenery::Fern, Scenery::Bones],
            Site::Gallows => &[Scenery::Skulls, Scenery::Bones, Scenery::Lamp, Scenery::Rack, Scenery::Skulls],
            Site::Candlewax => &[Scenery::Candles, Scenery::Candles, Scenery::Candelabra, Scenery::Candles],
            Site::Cathedral => &[Scenery::Statue, Scenery::Sarcophagus, Scenery::Crystals, Scenery::Crystals, Scenery::Candles],
            Site::Forge | Site::Foundry => &[Scenery::Anvil, Scenery::Crucible, Scenery::Rack, Scenery::Crucible],
            Site::Temple => &[Scenery::Tomb, Scenery::Sarcophagus, Scenery::Bones, Scenery::Font, Scenery::Lamp],
            Site::Ruins => &[Scenery::Crystals, Scenery::Crystals, Scenery::Fern, Scenery::Statue, Scenery::Skulls],
            Site::Crater => &[Scenery::Crystals, Scenery::Crystals, Scenery::Crystals, Scenery::Bones, Scenery::Skulls],
            Site::Throne => &[Scenery::Crystals, Scenery::Crystals, Scenery::Statue, Scenery::Candelabra, Scenery::Candles],
            Site::Catacombs => &[Scenery::Tomb, Scenery::Sarcophagus, Scenery::Bones, Scenery::Skulls, Scenery::Candles, Scenery::Skulls],
            Site::Coast => &[Scenery::Crystals, Scenery::Crystals, Scenery::Bones, Scenery::Fern, Scenery::Lamp],
            Site::Glass => &[Scenery::Crystals, Scenery::Crystals, Scenery::Crystals, Scenery::Bones, Scenery::Skulls],
            Site::Sky => &[Scenery::Crystals, Scenery::Statue, Scenery::Crystals, Scenery::Candelabra, Scenery::Font],
            Site::Ashfall => &[Scenery::Statue, Scenery::Bones, Scenery::Skulls, Scenery::Candles, Scenery::Tomb],
            Site::Below => &[Scenery::Crystals, Scenery::Crystals, Scenery::Statue, Scenery::Candelabra],
            Site::Dock => &[Scenery::Barrel, Scenery::Crate, Scenery::Lamp, Scenery::Candles, Scenery::Barrel],
            Site::Observatory => &[Scenery::Crystals, Scenery::Crystals, Scenery::Statue, Scenery::Candles],
            Site::Maw => &[Scenery::Bones, Scenery::Skulls, Scenery::Bones, Scenery::Mushrooms, Scenery::Stalagmite],
        };
        for i in [WEST, EAST] {
            let (m, half) = (self.rooms[i].mid, self.rooms[i].half);
            for x in [-216.0, 216.0] {
                if let Some((_, _, color)) = site.mark() {
                    // Against the wall, too close to it for anyone to walk behind.
                    let pos = m + vec2(x, 26.0 - half.y);
                    self.marks.push(pos);
                    self.lamps.push(Lamp { pos: pos + vec2(0.0, 40.0), hook: pos, high: 90.0, color, radius: 380.0, flame: 0.0, salt: rng.below(1000) as u32 });
                } else {
                    self.stand(m + vec2(x, 96.0 - half.y), tall);
                }
                self.stand(m + vec2(x, half.y - 96.0), tall);
            }
        }
        for i in [ENTRY, WEST, EAST, NORTH] {
            let (m, half) = (self.rooms[i].mid, self.rooms[i].half);
            let (mut set, mut tries) = (0, 0);
            while set < 5 && tries < 60 {
                tries += 1;
                // Against the side walls, out of the fighting.
                let side = if rng.chance(0.5) { -1.0 } else { 1.0 };
                let p = m + vec2(side * (half.x - rng.range(70.0, 110.0)), rng.range(-0.8, 0.8) * half.y);
                // Nor in anybody's way through a door.
                if self.passages.iter().any(|h| h.doors.0.distance(p) < 230.0 || h.doors.1.distance(p) < 230.0) {
                    continue;
                }
                let kind = small[rng.below(small.len())];
                if self.stand(p, kind) {
                    if let Some((high, color, radius, flame)) = kind.light(zone) {
                        self.lamps.push(Lamp { pos: p, hook: p, high, color, radius, flame, salt: rng.below(1000) as u32 });
                    }
                    set += 1;
                }
            }
        }
        // What is underfoot.
        let patch = |mid: Vec2, half: Vec2, ground| Patch { mid, half, ground };
        match site {
            Site::Cathedral => {
                self.patches.push(patch(entry - vec2(0.0, 30.0), vec2(360.0, 110.0), Ground::Ice));
                for m in [west, east] {
                    self.patches.push(patch(m + vec2(0.0, 40.0), vec2(230.0, 130.0), Ground::Ice));
                }
            }
            Site::Fen | Site::Temple | Site::Coast | Site::Dock => {
                self.patches.push(patch(entry - vec2(0.0, 40.0), vec2(330.0, 140.0), Ground::Shallows));
                for m in [west, east] {
                    self.patches.push(patch(m, vec2(300.0, 190.0), Ground::Shallows));
                }
            }
            Site::Nest | Site::Moor | Site::Chapel | Site::Candlewax | Site::Gallows | Site::Ironroot | Site::Ruins | Site::Crater | Site::Throne | Site::Catacombs | Site::Glass | Site::Sky | Site::Maw | Site::Ashfall | Site::Below | Site::Observatory => {
                for m in [west, east] {
                    for d in [vec2(-260.0, 150.0), vec2(250.0, -140.0), vec2(40.0, 210.0)] {
                        self.patches.push(patch(m + d, vec2(80.0, 56.0), Ground::Thorns));
                    }
                }
                for d in [vec2(-250.0, 0.0), vec2(250.0, 40.0)] {
                    self.patches.push(patch(entry + d, vec2(70.0, 50.0), Ground::Thorns));
                }
            }
            Site::Forge | Site::Foundry => {
                // Channels of lava along the halls, with room to pass at either end.
                for m in [west, east] {
                    for y in [-150.0, 150.0] {
                        self.pools.push(Pool { mid: m + vec2(0.0, y), half: vec2(170.0, 48.0), square: true, zone });
                    }
                }
                for x in [-260.0, 260.0] {
                    self.pools.push(Pool { mid: entry + vec2(x, -20.0), half: vec2(70.0, 130.0), square: true, zone });
                }
            }
        }
        // The Hidden Gate, against the far wall of the first level's western hall.
        if site == Site::Cathedral {
            let (m, half) = (self.rooms[WEST].mid, self.rooms[WEST].half);
            let at = m + vec2(130.0 - half.x, 0.0);
            self.monuments.retain(|o| o.pos.distance(at + vec2(0.0, 30.0)) > 140.0);
            self.portals.push((at, crate::story::Door::Shadow));
        }
        self.medals.clear();
        self.place_packs(rng);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::player::Class;
    use crate::story::{Door, Place};

    #[test]
    fn every_part_of_each_painted_place_can_be_walked_to() {
        for &site in Site::ALL {
            for seed in 0..12u64 {
                let map = Map::site(site, seed * 977 + 5);
                assert!(map.joined(), "{site:?} {seed}: something is cut off");
                assert!(map.free(map.start) > 30.0 && map.free(map.arena) > 60.0, "{site:?} {seed}");
                for i in 0..map.rooms.len() {
                    let at = map.cell_mid(map.footing(map.rooms[i].mid));
                    assert!(at.distance(map.rooms[i].mid) < 200.0, "{site:?} {seed}: room {i} is shut");
                }
                for p in &map.packs {
                    assert!(map.free(p.pos) > 20.0, "{site:?} {seed}: a pack in the wall");
                }
            }
        }
    }

    #[test]
    fn the_circle_shuts_on_the_hero_until_the_guardian_falls() {
        for &site in Site::ALL {
            let mut g = Game::new(Class::Barbarian);
            g.enter_reach(None);
            g.enter_rift(Door::Map(site));
            assert_eq!(g.place, Place::Rift(Door::Map(site)));
            assert!(g.enemies.iter().any(|e| e.elite && !e.boss), "{site:?}: no elite");
            g.enemies.clear();
            g.site_hazards(0.016);
            assert!(!g.sealed, "{site:?}: shut at the way in");
            assert_eq!(g.enemies.iter().filter(|e| e.boss).count(), 1, "{site:?}");
            g.player.pos = g.map.arena + vec2(0.0, 300.0);
            g.site_hazards(0.016);
            assert!(g.sealed, "{site:?}");
            g.player.pos = g.map.arena + vec2(ARENA * 2.0, 0.0);
            g.site_hazards(0.016);
            assert!(g.player.pos.distance(g.map.arena) <= ARENA, "{site:?}: got out");
            g.enemies.retain(|e| !e.boss);
            g.quest.open = Some(0.0);
            g.site_hazards(0.016);
            assert!(!g.sealed, "{site:?}");
        }
    }

    #[test]
    fn thorns_cut_but_never_kill() {
        let mut g = Game::new(Class::Barbarian);
        g.enter_rift(Door::Map(Site::Ruins));
        g.player.pos = g.map.patches[0].mid;
        for _ in 0..600 {
            g.site_hazards(0.1);
        }
        assert!(g.player.hp < g.player.max_hp * 0.2 && g.player.hp >= g.player.max_hp * 0.099, "{}", g.player.hp);
    }
}
