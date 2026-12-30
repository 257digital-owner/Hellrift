//! The Ashen Reach: one open land with a town in the middle and four regions round it.
//!
//! The land is a five by five block of great halls and caves joined by wide ways, built from
//! the same stone as the Rift floors, so collision, sight, path-finding and light all work alike.

use macroquad::prelude::*;

use super::{Form, Map, Pack, Passage, Role, Room, Runner, MARGIN, SLAB};
use crate::actors::Scenery;
use crate::rng::Rng;
use crate::scenery::Monument;
use crate::story::{Door, Who};
use crate::zones::Zone;

pub const SIDE: i32 = 5;
/// Each of its places has this much room, in slabs: more than a Rift's.
const SLOT: (i32, i32) = (26, 21);
/// Half the width of a way between two places, far wider than a Rift's corridors.
const WIDE: f32 = 200.0;
const TOWN: (i32, i32) = (2, 2);
/// How much wider and deeper than the others the middle column and row are, in slabs: the town fills them.
const MORE: (i32, i32) = (12, 8);
/// The Oblivion Gate, from the middle of the town: in its north-east corner.
const OBLIVION: Vec2 = Vec2::new(1010.0, -480.0);
/// The far corner of each land, where its champion waits.
const CORNERS: [(i32, i32); 4] = [(0, 0), (4, 0), (4, 4), (0, 4)];
/// The four places next to the town.
const ROADS: [(i32, i32); 4] = [(1, 2), (2, 1), (3, 2), (2, 3)];
/// Where the waystones of the four lands stand, after the town's own.
const STONES: [(i32, i32); 4] = [(1, 1), (3, 1), (3, 3), (1, 3)];
const ALTARS: [(i32, i32); 3] = [(4, 2), (4, 3), (3, 4)];
/// Where the gate under the Cinderlands stands.
const FURNACE: (i32, i32) = (3, 0);

/// Which region a slot belongs to: the four lands turn like a pinwheel about the town.
pub fn region(x: i32, y: i32) -> Zone {
    match (x, y) {
        (2, 2) => Zone::Hall,
        (0..=1, 0..=2) => Zone::Crypt,
        (2..=4, 0..=1) => Zone::Forge,
        (3..=4, 2..=4) => Zone::Shrine,
        _ => Zone::Grotto,
    }
}

/// Where the column or the row `n` begins and how long it is, in slabs.
fn span(n: i32, slot: i32, more: i32) -> (i32, i32) {
    (MARGIN + n * slot + if n > 2 { more } else { 0 }, slot + if n == 2 { more } else { 0 })
}

/// Which slot of the land `p` lies in, as fractions: whole numbers are its corners.
pub fn slot_at(p: Vec2) -> Vec2 {
    let along = |v: f32, slot: i32, more: i32| {
        let n = (0..SIDE).rev().find(|&n| v >= span(n, slot, more).0 as f32).unwrap_or(0);
        let (from, long) = span(n, slot, more);
        n as f32 + (v - from as f32) / long as f32
    };
    vec2(along(p.x / SLAB, SLOT.0, MORE.0), along(p.y / SLAB, SLOT.1, MORE.1))
}

fn index(at: (i32, i32)) -> usize {
    (at.1 * SIDE + at.0) as usize
}

impl Map {
    /// Grows the open world. The same seed always gives the same land.
    pub fn world(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x5EA1_ED00);
        loop {
            if let Some(map) = Self::grow_world(&mut rng) {
                return map;
            }
        }
    }

    fn grow_world(rng: &mut Rng) -> Option<Self> {
        let (rooms, passages) = lay_world(rng);
        let (mut map, loops, rows) = Self::raise(rooms, passages)?;
        map.open_world = true;
        map.build_walls(&loops, rng);
        map.furnish_world(rng);
        map.space_out();
        map.settle();
        if !map.joined() {
            map.pools.clear();
            map.monuments.retain(|m| m.radius == 0.0);
            map.settle();
            if !map.joined() {
                return None;
            }
        }
        map.pave(rows, rng);
        let (mid, half) = map.slot(TOWN);
        let behind: Vec<Vec2> = map.rooms.iter().filter(|r| r.role == Role::Secret).map(|r| r.mid).collect();
        map.shelve(mid.x, mid.y - half.y, &behind);
        Some(map)
    }

    /// The room of a slot; rooms are laid row by row.
    fn slot(&self, at: (i32, i32)) -> (Vec2, Vec2) {
        let r = &self.rooms[index(at)];
        (r.mid, r.half)
    }

    fn furnish_world(&mut self, rng: &mut Rng) {
        let (town, _) = self.slot(TOWN);
        self.start = town + vec2(0.0, 96.0);
        // The deep gate under the old Hall. The lodge gate's place is kept clear, but it stands only
        // for a hero who has sworn: see `raise_town_gates`.
        self.gate = town + vec2(-760.0, -420.0);
        let (forge, forge_half) = self.slot(FURNACE);
        self.portals = vec![
            (self.gate, Door::Deep),
            (forge - vec2(0.0, (forge_half.y * 0.4 / 48.0).round() * 48.0), Door::Furnace),
            (self.start + crate::realm::LODGE_GATE, Door::Maps),
            (town + crate::gold::COMPANIONS, Door::Companions),
            (town + OBLIVION, Door::Oblivion),
            // Its place is kept clear, as the lodge gate's is.
            (self.start + crate::realm::TALE_GATE, Door::Region(crate::map::lands::MAPS)),
            (self.start + crate::realm::BETWEEN_GATE, Door::Between),
            (self.start + crate::realm::ISLE_GATE, Door::Region(crate::map::lands::ISLE)),
        ];
        let folk = [
            (Who::Maren, vec2(-250.0, -190.0)), (Who::Tovin, vec2(-560.0, 230.0)), (Who::Ysolde, vec2(570.0, 230.0)),
            (Who::Fizz, vec2(-290.0, 390.0)), (Who::Silas, vec2(290.0, 390.0)),
            (Who::Maera, vec2(-380.0, -360.0)), (Who::Mort, vec2(-820.0, -200.0)),
            (Who::Mask, crate::gold::STAND), (Who::Dea, crate::errands::DEA),
        ];
        (self.who, self.folk) = folk.iter().map(|&(who, at)| (who, town + at)).unzip();
        self.stones = std::iter::once(town + vec2(-330.0, 640.0))
            // Set back from the middle, which a shrine or a chest may want.
            .chain(STONES.iter().map(|&s| self.slot(s).0 - vec2(0.0, 192.0)))
            .collect();
        self.altars = ALTARS.iter().map(|&s| self.slot(s).0).collect();
        self.thrones = CORNERS.iter().map(|&s| (self.slot(s).0, region(s.0, s.1))).collect();
        self.shrines = self.rooms.iter().filter(|r| r.role == Role::Shrine).map(|r| r.mid).collect();
        self.vaults = self.rooms.iter().filter(|r| r.role == Role::Vault).map(|r| r.mid).collect();
        // Where the inn and the sealed gate stood.
        for (at, kind) in [(vec2(300.0, -640.0), Scenery::Statue), (vec2(205.0, -650.0), Scenery::Candelabra), (vec2(395.0, -650.0), Scenery::Candelabra),
            // Columns along both sides of the four roads.
            (vec2(-470.0, -165.0), Scenery::Column), (vec2(470.0, -165.0), Scenery::Column), (vec2(-820.0, 165.0), Scenery::Column), (vec2(820.0, 165.0), Scenery::Column),
            (vec2(820.0, -165.0), Scenery::Column), (vec2(-170.0, -430.0), Scenery::Column), (vec2(170.0, -430.0), Scenery::Column),
            (vec2(-170.0, 560.0), Scenery::Column), (vec2(170.0, 560.0), Scenery::Column)] {
            self.stand(town + at, kind);
        }
        // Carpets lead out of the town along the four roads.
        let town_room = index(TOWN);
        for h in self.passages.iter().filter(|h| (h.rooms.0 == town_room || h.rooms.1 == town_room) && h.half == WIDE) {
            let (a, b) = h.doors;
            let way = (b - a).normalize_or_zero();
            self.runners.push(Runner { a: a + way * 24.0, b: b - way * 24.0, zone: Zone::Hall });
        }

        for i in 0..self.rooms.len() {
            let (mid, zone, role) = {
                let r = &self.rooms[i];
                (r.mid, r.zone, r.role)
            };
            let corner = CORNERS.iter().any(|&c| index(c) == i);
            if i == town_room || corner {
                let at = ((mid - vec2(1.5, 1.5) * SLAB) / SLAB + vec2(0.5, 0.5)).floor() * SLAB + vec2(1.5, 1.5) * SLAB;
                self.medals.push((at, zone));
            }
            if role == Role::Fight && !corner && rng.chance(0.55) {
                self.dig(i, false, rng);
            }
            if i != town_room {
                self.pillars(i, corner, rng);
            }
            self.fittings(i, rng);
            // Fires in the open, so the wide places are not left in the dark.
            let half = self.rooms[i].half;
            let spots = if i == town_room {
                [(-170.0, -640.0), (170.0, -300.0), (-1080.0, 170.0), (1080.0, 170.0), (-1080.0, -190.0), (1080.0, -190.0), (-190.0, 700.0), (190.0, 700.0), (-640.0, 610.0), (640.0, 610.0), (-420.0, 170.0), (420.0, 170.0), (780.0, -640.0)]
                    .map(|(x, y)| vec2(x, y)).to_vec()
            } else {
                [(-0.45, -0.3), (0.45, -0.3), (-0.4, 0.45), (0.4, 0.45), (-0.78, 0.12), (0.78, 0.12), (0.16, -0.72), (-0.16, 0.76)].map(|(x, y)| half * vec2(x, y)).to_vec()
            };
            for at in spots {
                let pos = mid + at;
                if self.roomy(pos, 24.0) {
                    let kind = Scenery::Brazier;
                    self.monuments.push(Monument { pos, kind, radius: kind.girth() });
                    if let Some((high, color, radius, flame)) = kind.light(zone) {
                        self.lamps.push(super::Lamp { pos, hook: pos, high, color, radius, flame, salt: rng.below(1000) as u32 });
                    }
                }
            }
        }
        self.world_packs(rng);
        self.portals.retain(|p| !matches!(p.1, Door::Maps | Door::Companions));
    }

    /// Two bands of monsters in every wild place; none in the town.
    fn world_packs(&mut self, rng: &mut Rng) {
        for i in 0..self.rooms.len() {
            let slot = (i as i32 % SIDE, i as i32 / SIDE);
            let r = &self.rooms[i];
            let n = match r.role {
                Role::Start | Role::Shrine => 0,
                _ if CORNERS.contains(&slot) => 0,
                Role::Vault => 1,
                Role::Secret => 0,
                // Gentler going right outside the walls.
                _ if ROADS.contains(&slot) => 1,
                _ => 4,
            };
            let mut set: Vec<Vec2> = Vec::new();
            for _ in 0..80 {
                if set.len() == n {
                    break;
                }
                let p = r.mid + vec2(rng.range(-0.9, 0.9) * r.half.x, rng.range(-0.9, 0.9) * r.half.y);
                let clear = self.wall(p) > 95.0 && self.pools.iter().all(|w| w.depth(p) < -60.0)
                    && self.monuments.iter().all(|m| m.pos.distance(p) > m.radius + 46.0)
                    && self.landmarks().all(|s| s.distance(p) > 260.0);
                if clear && set.iter().all(|q| q.distance(p) > 260.0) {
                    set.push(p);
                }
            }
            self.packs.extend(set.into_iter().map(|pos| Pack { pos, room: i }));
        }
    }
}

/// The twenty-five places of the land, row by row, and the ways between them.
fn lay_world(rng: &mut Rng) -> (Vec<Room>, Vec<Passage>) {
    let mut rooms = Vec::new();
    // One shrine and one guarded chest somewhere in every land.
    let spare: Vec<(i32, i32)> = (0..SIDE * SIDE)
        .map(|i| (i % SIDE, i / SIDE))
        .filter(|s| *s != TOWN && !CORNERS.contains(s) && !ALTARS.contains(s) && *s != FURNACE)
        .collect();
    let mut special = Vec::new();
    for zone in [Zone::Crypt, Zone::Forge, Zone::Shrine, Zone::Grotto] {
        let here: Vec<(i32, i32)> = spare.iter().copied().filter(|s| region(s.0, s.1) == zone).collect();
        // Out of the way for choice; by a road or a waystone only if the land has no other room.
        let (mut near, mut far): (Vec<_>, Vec<_>) = here.into_iter().partition(|s| ROADS.contains(s) || STONES.contains(s));
        for role in [Role::Vault, Role::Shrine] {
            let pool = if far.is_empty() { &mut near } else { &mut far };
            if !pool.is_empty() {
                special.push((pool.swap_remove(rng.below(pool.len())), role));
            }
        }
    }
    for y in 0..SIDE {
        for x in 0..SIDE {
            let zone = region(x, y);
            let role = if (x, y) == TOWN { Role::Start } else { special.iter().find(|s| s.0 == (x, y)).map_or(Role::Fight, |s| s.1) };
            let pick = |rng: &mut Rng, lo: i32, hi: i32| lo + rng.below((hi - lo + 1) as usize) as i32;
            let (w, h, form) = if role == Role::Start {
                (26, 18, Form::Cut)
            } else if CORNERS.contains(&(x, y)) {
                (22, 17, Form::Round)
            } else if (x, y) == FURNACE || STONES.contains(&(x, y)) || ALTARS.contains(&(x, y)) {
                (20, 15, Form::Cut)
            } else {
                let form = match (zone, rng.below(4)) {
                    (Zone::Grotto, 0..=2) | (Zone::Crypt, 0) => Form::Cave,
                    (Zone::Forge, 0) | (Zone::Crypt, 1) => Form::Cross,
                    (Zone::Shrine, 0) => Form::Round,
                    (Zone::Shrine, 1) => Form::Apse,
                    (_, 2) => Form::Cut,
                    _ => Form::Hall,
                };
                // Rough caves wander past their measure, so they are laid shallower.
                let h = if form == Form::Cave { 14 } else { pick(rng, 14, 16) };
                (pick(rng, 19, 21), h, form)
            };
            // The places beside the town grow with it.
            let (w, h) = if role == Role::Start { (w, h) } else { (w + if x == TOWN.0 { 5 } else { 0 }, h + if y == TOWN.1 { 2 } else { 0 }) };
            let ((from, wide), (over, deep)) = (span(x, SLOT.0, MORE.0), span(y, SLOT.1, MORE.1));
            let left = from + (wide - w) / 2;
            let top = over + (deep - h) / 2;
            let half = vec2(w as f32, h as f32) * SLAB / 2.0;
            let inner = match form {
                Form::Cross => half - vec2(3.0, 2.0) * SLAB,
                _ => vec2(0.0, 2.0) * SLAB,
            };
            rooms.push(Room { mid: vec2(left as f32, top as f32) * SLAB + half, half, inner, form, role, zone, salt: rng.below(500) as i32 });
        }
    }

    // Every land hangs together and touches the town by its road; many other ways are open
    // besides, and a few cross from one land into the next.
    let mut links: Vec<(usize, usize)> = Vec::new();
    let mut joined = vec![index(TOWN)];
    for &road in &ROADS {
        links.push((index(TOWN), index(road)));
        joined.push(index(road));
    }
    let neighbours = |i: usize| {
        let (x, y) = (i as i32 % SIDE, i as i32 / SIDE);
        [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
            .into_iter()
            .filter(|&(x, y)| (0..SIDE).contains(&x) && (0..SIDE).contains(&y))
            .map(index)
    };
    while joined.len() < rooms.len() {
        let open: Vec<(usize, usize)> = joined
            .iter()
            .flat_map(|&i| neighbours(i).map(move |j| (i, j)))
            .filter(|&(i, j)| !joined.contains(&j) && rooms[i].zone == rooms[j].zone)
            .collect();
        let (i, j) = open[rng.below(open.len())];
        links.push((i, j));
        joined.push(j);
    }
    for i in 0..rooms.len() {
        for j in neighbours(i).filter(|&j| j > i) {
            let town = i == index(TOWN) || j == index(TOWN);
            let joined = links.contains(&(i, j)) || links.contains(&(j, i));
            let chance = if rooms[i].zone == rooms[j].zone { 0.6 } else { 0.3 };
            if !town && !joined && rng.chance(chance) {
                links.push((i, j));
            }
        }
    }

    let passages = links
        .iter()
        .map(|&(i, j)| {
            // Always run from left to right, or from top to bottom.
            let (i, j) = if i < j { (i, j) } else { (j, i) };
            let (a, b) = (rooms[i].mid, rooms[j].mid);
            let snap = |v: f32| (v / (SLAB / 2.0)).round() * SLAB / 2.0;
            let (a, b) = if i / SIDE as usize == j / SIDE as usize {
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
            Passage { a, b, half: WIDE, rooms: (i, j), doors: (door(b, a, &rooms[i]), door(a, b, &rooms[j])) }
        })
        .collect();
    // The hidden rooms behind the town's north wall, each with a narrow way down to it. They come after the places of
    // the land, which are found by their number.
    let mut passages: Vec<Passage> = passages;
    let (town, mid, top) = (index(TOWN), rooms[index(TOWN)].mid, rooms[index(TOWN)].mid.y - rooms[index(TOWN)].half.y);
    for x in crate::secrets::DOORS {
        let (hide, way) = (crate::secrets::ROOM, crate::secrets::WAY);
        let room = vec2(mid.x + x, top - crate::secrets::ROCK - hide.y);
        rooms.push(Room { mid: room, half: hide, inner: vec2(0.0, 2.0) * SLAB, form: Form::Cut, role: Role::Secret, zone: Zone::Hall, salt: 0 });
        let foot = vec2(room.x, top + 60.0);
        let door = vec2(room.x, top + 24.0);
        passages.push(Passage { a: room, b: foot, half: way, rooms: (rooms.len() - 1, town), doors: (room + vec2(0.0, hide.y - 24.0), door) });
    }
    (rooms, passages)
}

impl Map {
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Flow, TALL};

    #[test]
    fn every_part_of_the_world_can_be_walked_to() {
        for seed in 0..12u64 {
            let m = Map::world(seed * 977 + 5);
            assert!(m.joined(), "world {seed} is cut apart");
            // Twenty-five places, and the three rooms behind the town's shelves.
            assert_eq!(m.rooms.len(), 28);
            assert_eq!((m.portals.len(), m.folk.len(), m.altars.len(), m.stones.len(), m.thrones.len()), (6, 9, 3, 5, 4));
            assert_eq!((m.shrines.len(), m.vaults.len()), (4, 4), "world {seed}");
            // Enough prowling each land for the chapters that count kills there.
            for zone in [Zone::Crypt, Zone::Forge, Zone::Grotto, Zone::Shrine] {
                let bands = m.packs.iter().filter(|p| m.zone_at(p.pos) == zone).count();
                assert!(bands >= 6, "world {seed}: only {bands} bands in {zone:?}");
            }
            let mut flow = Flow::default();
            m.lead(&mut flow, m.start);
            let places = m.packs.iter().map(|p| p.pos).chain(m.thrones.iter().map(|t| t.0 + vec2(0.0, 90.0)));
            for p in places {
                assert!(m.trek(&flow, p).is_some(), "world {seed}: no way to {p:?}");
            }
            assert!(m.packs.iter().all(|p| m.zone_at(p.pos) != Zone::Hall), "world {seed}: monsters in town");
        }
    }

    #[test]
    fn world_walls_never_hide_floor_behind_them() {
        for seed in 0..12u64 {
            let m = Map::world(seed * 31 + 2);
            for e in m.edges.iter().filter(|e| e.high.0 == TALL && e.high.1 == TALL && e.faces()) {
                let mid = (e.a + e.b) * 0.5;
                for d in [40.0, 120.0, 200.0] {
                    assert!(m.wall(mid - vec2(0.0, d)) < 0.0, "world {seed}: floor behind the wall at {mid:?}");
                }
            }
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_world() {
        let (a, b) = (Map::world(9), Map::world(9));
        assert!(a.edges.len() == b.edges.len() && a.packs.len() == b.packs.len());
        assert!(a.packs.iter().zip(&b.packs).all(|(x, y)| x.pos == y.pos));
    }
}
