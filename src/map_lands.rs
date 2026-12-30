//! What lies behind the Companion's Gate, the lobby, a round plaza with a gate for each way of playing
//! with others, and five maps joined by roads one after another; and the five behind the Oblivion Gate. Each map's halls and ways are laid out
//! as they lie in its painting, seen from the south.

use macroquad::prelude::*;

use super::{Form, Lamp, Map, Passage, Role, Room, MARGIN, SLAB};
use crate::actors::{Foe, Scenery};
use crate::map::painted::ARENA;
use crate::online::Mode;
use crate::rng::Rng;
use crate::scenery::Monument;
use crate::story::{Door, Who};
use crate::zones::Zone;

/// How many maps a world has, and how many there are in both: the Companion's Gate's, then the Oblivion Gate's. The server holds its matches on the same ones: see `MAPS` in `server/match.js`.
pub const WORLD: u8 = 5;
pub const REGIONS: u8 = 2 * WORLD;
/// The places of a map stand in this many columns and rows, each in a slot of so many slabs.
const COLS: usize = 5;
const ROWS: usize = 4;
const SLOT: (f32, f32) = (23.0, 20.0);
/// Half the width of a way.
const WIDE: f32 = 192.0;

/// A map: its places and the ways between them. `S` is where the road comes in, `E` where it goes on, `A`
/// the Guardian's circle, `H` a shrine and `C` a chest; small letters are halls to fight in, by their land.
struct Plan {
    rows: [&'static str; ROWS * 2 - 1],
    base: Zone,
    arena: Zone,
    guardian: Foe,
}

const PLANS: [Plan; REGIONS as usize] = [
    // The ruined village, with lava to the north-west, the marsh to the east and the ring of stones.
    Plan { rows: ["f-E-g-C .", "| | |    ", "f-h-h-g-c", "  | | | |", "o-A-h-g-c", "|   |    ", "H-g-S   ."], base: Zone::Heath, arena: Zone::Mire, guardian: Foe::RiftBrute },
    // The drowned towers: the broken dome, the burning keep, and the split disc in the water.
    Plan { rows: ["C c-E-g-b", "| |   | |", "g-c-c-o-b", "|   | | |", "g-g-g-A-g", "|   |   |", "H-g-S-g-f"], base: Zone::Mire, arena: Zone::Mire, guardian: Foe::Hag },
    // The church in the lake, the cliff stair to the west and the field of bones to the east.
    Plan { rows: ["c E-c-b-b", "| | |   |", "c-g-o-o-b", "|   | | |", "g-o-A-b-C", "|   | |  ", "c-S-o-H ."], base: Zone::Mire, arena: Zone::Mire, guardian: Foe::Valkyrie },
    // The crossing of the bridges, the castle to the north-east and the crystals to the east.
    Plan { rows: ["g-g-g-E-f", "|   | |  ", "g-c-o-l-l", "|   | | |", "o-g-o-A-l", "|   |   |", "C-o-S-H-f"], base: Zone::Heath, arena: Zone::Heath, guardian: Foe::Maw },
    // The rift itself in the north-east, over the plaza of the broken altar.
    Plan { rows: ["c-t-c-f-A", "| |   | |", "c-c-t-l-f", "|   | | |", "c-f-t-c-l", "|   |   |", "H-c-S-l-C"], base: Zone::Cinder, arena: Zone::Cinder, guardian: Foe::Executioner },
    // Beyond the Oblivion Gate. The burning ring over the marsh, and the gravel road to the north-east.
    Plan { rows: ["g-A-g-c-E", "| | |   |", "c-f-c-g-c", "|   |   |", "g-g-c-g-g", "|   |   |", "c-H-g-C-S"], base: Zone::Mire, arena: Zone::Cinder, guardian: Foe::NorthOne },
    // The horned circle on its rock, the camp under it, and the boardwalks to the east.
    Plan { rows: ["A-c g-E-c", "| | |   |", "c-c-g-g-l", "|   |   |", "c-l-g-g-C", "|   |   |", "g-H-g-g-S"], base: Zone::Heath, arena: Zone::Heath, guardian: Foe::Hag },
    // The mound of skulls, the mushrooms to the north-west and the cracked circle to the north-east.
    Plan { rows: ["g-c-b-A E", "|   | | |", "c-g-b-g-g", "|   |   |", "c-g-g-g-c", "|   |   |", "C-S-g-H-c"], base: Zone::Heath, arena: Zone::Cinder, guardian: Foe::NorthThree },
    // The skull cliff with its red spiral, the shrine in the lake and the chasm of fire.
    Plan { rows: ["c-b-g-A-E", "|   | | |", "b-g-t-g-f", "|   |   |", "c-g-g-g-f", "|   |   |", "S-g-C-f-H"], base: Zone::Heath, arena: Zone::Cinder, guardian: Foe::NorthFour },
    // The black throne of the last circle, the dead tree in the middle and the crystals to the south-east.
    Plan { rows: ["A-c-c-g-S", "| |   | |", "g-g-c-c-l", "|   |   |", "g-c-c-g-l", "|   |   |", "H-g-C-l-l"], base: Zone::Heath, arena: Zone::Heath, guardian: Foe::NorthFive },
];

fn land(letter: u8) -> Option<Zone> {
    Some(match letter {
        b'f' => Zone::Cinder,
        b'g' | b'o' => Zone::Mire,
        b'c' | b'h' | b't' | b'l' => Zone::Heath,
        b'b' => Zone::Chalk,
        _ => return None,
    })
}

fn lay(plan: &Plan, rng: &mut Rng) -> (Vec<Room>, Vec<Passage>) {
    let letter = |x: usize, y: usize| plan.rows[y].as_bytes().get(x).copied().unwrap_or(b' ');
    let mut rooms: Vec<Room> = Vec::new();
    let mut at = [[None; COLS]; ROWS];
    for (y, line) in at.iter_mut().enumerate() {
        for (x, slot) in line.iter_mut().enumerate() {
            let c = letter(x * 2, y * 2);
            let (role, zone) = match c {
                b'S' => (Role::Start, plan.base),
                b'E' => (Role::Way, plan.base),
                b'A' => (Role::Arena, plan.arena),
                b'H' => (Role::Shrine, plan.base),
                b'C' => (Role::Vault, plan.base),
                c => match land(c) {
                    Some(zone) => (Role::Fight, zone),
                    None => continue,
                },
            };
            let (w, h, form) = match role {
                Role::Arena => (ARENA * 2.0 / SLAB, ARENA * 2.0 / SLAB, Form::Round),
                Role::Start | Role::Way => (15.0, 12.0, Form::Cut),
                Role::Shrine | Role::Vault => (11.0, 10.0, Form::Cut),
                _ => {
                    let form = match (zone, rng.below(4)) {
                        (Zone::Mire | Zone::Cinder, 0..=2) | (_, 0) => Form::Cave,
                        (_, 1) => Form::Round,
                        _ => Form::Cut,
                    };
                    (13.0 + 2.0 * rng.below(3) as f32, 10.0 + 2.0 * rng.below(2) as f32, form)
                }
            };
            let half = vec2(w, h) * SLAB / 2.0;
            let inner = vec2(0.0, 2.0) * SLAB;
            let mid = vec2(MARGIN as f32 + (x as f32 + 0.5) * SLOT.0, MARGIN as f32 + (y as f32 + 0.5) * SLOT.1) * SLAB;
            *slot = Some(rooms.len());
            rooms.push(Room { mid, half, inner, form, role, zone, salt: rng.below(500) as i32 });
        }
    }
    let mut passages = Vec::new();
    let mut join = |i: usize, j: usize| {
        let (a, b) = (rooms[i].mid, rooms[j].mid);
        let door = |from: Vec2, to: Vec2, room: &Room| {
            let way = (to - from).normalize_or_zero();
            let mut p = from;
            while p.distance(to) > 8.0 && room.reach(p) > -24.0 {
                p += way * 8.0;
            }
            p
        };
        passages.push(Passage { a, b, half: WIDE, rooms: (i, j), doors: (door(b, a, &rooms[i]), door(a, b, &rooms[j])) });
    };
    for y in 0..ROWS {
        for x in 0..COLS {
            let Some(i) = at[y][x] else { continue };
            if x + 1 < COLS && letter(x * 2 + 1, y * 2) == b'-' {
                if let Some(j) = at[y][x + 1] {
                    join(i, j);
                }
            }
            if y + 1 < ROWS && letter(x * 2, y * 2 + 1) == b'|' {
                if let Some(j) = at[y + 1][x] {
                    join(i, j);
                }
            }
        }
    }
    (rooms, passages)
}

/// The Guardian of a map.
pub fn guardian(region: u8) -> Foe {
    PLANS[usize::from(region) % PLANS.len()].guardian
}

impl Map {
    /// Which of the ten maps this is, from 0, if it is one of them.
    pub fn region(&self) -> Option<u8> {
        self.land.and_then(|l| l.checked_sub(1))
    }

    /// Where a point lies on the map's painting, from 0 to 1 both ways.
    pub fn on_painting(&self, p: Vec2) -> Vec2 {
        if self.is_painting() {
            return p / self.painting_size();
        }
        (p / SLAB - vec2(MARGIN as f32, MARGIN as f32)) / vec2(COLS as f32 * SLOT.0, ROWS as f32 * SLOT.1)
    }

    /// One of the maps. The halls always lie the same; what stands in them follows the seed.
    pub fn of_region(region: u8, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let region = region % REGIONS;
        loop {
            let grown = match super::canvas::painted(region) {
                Some(c) => c.grow(region, &mut rng),
                None => Self::grow_region(region, &mut rng),
            };
            if let Some(map) = grown {
                return map;
            }
        }
    }

    fn grow_region(region: u8, rng: &mut Rng) -> Option<Self> {
        let (rooms, passages) = lay(&PLANS[usize::from(region)], rng);
        let (mut map, loops, rows) = Self::raise(rooms, passages)?;
        map.land = Some(region + 1);
        map.build_walls(&loops, rng);
        map.furnish(rng);
        // The roads are the only gates here.
        map.gate = Vec2::ZERO;
        // No carved emblems or doorways under the open sky.
        map.medals.clear();
        map.arches.clear();
        let find = |role: Role| map.rooms.iter().find(|r| r.role == role).map(|r| r.mid);
        let (from, circle) = (find(Role::Start)?, find(Role::Arena)?);
        map.arena = circle;
        let back = match region {
            0 => Door::Home,
            WORLD => Door::Oblivion,
            _ => Door::Region(region - 1),
        };
        map.portals = vec![(from + vec2(-380.0, -150.0), back)];
        if let (Some(to), true) = (find(Role::Way), region % WORLD + 1 < WORLD) {
            map.portals.push((to + vec2(0.0, -190.0), Door::Region(region + 1)));
        }
        map.start = map.portals[0].0 + vec2(0.0, 180.0);
        // Room to come and go at the gates, and nothing but open floor in the circle.
        let gates: Vec<Vec2> = map.portals.iter().map(|p| p.0 + vec2(0.0, 90.0)).collect();
        map.monuments.retain(|m| gates.iter().all(|g| g.distance(m.pos) > 210.0 + m.radius) && (m.pos.distance(circle) > ARENA + 40.0 || m.pos.distance(circle) > ARENA - 130.0));
        map.pools.retain(|q| gates.iter().all(|&g| q.depth(g) < -190.0) && q.mid.distance(circle) > ARENA);
        let stands = map.monuments.iter().map(|m| m.pos).collect::<Vec<_>>();
        map.lamps.retain(|l| l.flame == 0.0 || map.edges.iter().any(|e| ((e.a + e.b) * 0.5).distance(l.hook) < 140.0) || stands.iter().any(|s| s.distance(l.pos) < 4.0));
        // Two bands to a hall, so that clearing them all is a fight and not a day's work.
        let mut seen = vec![0; map.rooms.len()];
        map.packs.retain(|p| {
            seen[p.room] += 1;
            seen[p.room] <= 2
        });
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
        Some(map)
    }

    /// The lobby: the plaza of its painting, with the fountain in the middle and the gates along the far side.
    pub fn lobby() -> Self {
        const HALF: Vec2 = Vec2::new(13.0, 9.0);
        let gates = [
            (-820.0, Door::Home), (-410.0, Door::Region(0)), (0.0, Door::Match(Mode::Coop)), (410.0, Door::Match(Mode::Royale)), (820.0, Door::Match(Mode::Versus)),
        ];
        let mut rng = Rng::new(0xC00B);
        let mid = (HALF + vec2(MARGIN as f32, MARGIN as f32)) * SLAB;
        let hall = Room { mid, half: HALF * SLAB, inner: vec2(0.0, 2.0) * SLAB, form: Form::Cut, role: Role::Start, zone: Zone::Heath, salt: 7 };
        let (mut map, loops, rows) = Self::raise(vec![hall], Vec::new()).expect("one plain hall is closed");
        map.land = Some(0);
        map.arena = mid + vec2(0.0, 60.0);
        map.colossus = Some(map.arena);
        map.start = map.arena + vec2(0.0, 330.0);
        // The Golden Mask is here once his gate is open, beside the way in.
        map.who = vec![Who::Mask];
        map.folk = vec![map.start + vec2(-250.0, -60.0)];
        map.portals = gates.iter().map(|&(x, door)| (mid + vec2(x, -520.0), door)).collect();
        map.build_walls(&loops, &mut rng);
        // Fires round the plaza, as in the painting.
        for (x, y) in [(-1040.0, -430.0), (1040.0, -430.0), (-760.0, 60.0), (760.0, 60.0), (-560.0, 560.0), (560.0, 560.0), (-1040.0, 480.0), (1040.0, 480.0)] {
            map.fire(mid + vec2(x, y), &mut rng);
        }
        map.space_out();
        map.settle();
        map.pave(rows, &mut rng);
        map
    }

    fn fire(&mut self, pos: Vec2, rng: &mut Rng) {
        let kind = Scenery::Brazier;
        self.monuments.push(Monument { pos, kind, radius: kind.girth() });
        if let Some((high, color, radius, flame)) = kind.light(Zone::Heath) {
            self.lamps.push(Lamp { pos, hook: pos, high, color, radius, flame, salt: rng.below(1000) as u32 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::map::Flow;
    use crate::player::Class;
    use crate::story::Place;

    fn reachable(m: &Map) {
        let mut flow = Flow::default();
        m.lead(&mut flow, m.start);
        for at in m.portals.iter().map(|p| p.0 + vec2(0.0, 44.0)).chain(m.packs.iter().map(|p| p.pos)) {
            assert!(m.trek(&flow, at).is_some(), "{:?}: no way to {at:?}", m.land);
        }
        assert!(m.free(m.start) > 40.0, "{:?}: {}", m.land, m.free(m.start));
        for p in &m.portals {
            assert!(m.free(p.0 + vec2(0.0, 44.0)) > 12.0, "{:?} {:?}", m.land, p.1);
        }
    }

    #[test]
    fn every_gate_of_the_lobby_can_be_walked_to() {
        let m = Map::lobby();
        assert!(m.joined() && m.packs.is_empty() && m.portals.len() == Mode::ALL.len() + 2);
        assert!(m.who == [Who::Mask] && m.free(m.folk[0] + vec2(40.0, 100.0)) > 30.0 && m.folk[0].distance(m.start) > 150.0);
        reachable(&m);
    }

    #[test]
    fn each_map_can_be_walked_from_end_to_end() {
        for region in 0..REGIONS {
            for seed in 0..10 {
                let m = Map::of_region(region, seed * 977 + 5);
                reachable(&m);
                let mut flow = Flow::default();
                m.lead(&mut flow, m.start);
                assert!(m.trek(&flow, m.arena).is_some() && m.free(m.arena) > 200.0, "{region}: the circle");
                assert!((0..m.rooms.len()).all(|i| m.trek(&flow, m.cell_mid(m.footing(m.rooms[i].mid))).is_some()), "{region}: a place is cut off");
                assert!(m.packs.iter().all(|p| p.pos.distance(m.start) > 500.0), "{region}: ambushed at the gate");
                let size = m.on_painting(m.arena);
                assert!((0.0..1.0).contains(&size.x) && (0.0..1.0).contains(&size.y));
            }
            // Far larger than the painted levels.
            let (a, b) = (Map::of_region(region, 1).extent(), Map::site(crate::sites::Site::Cathedral, 1).extent());
            assert!(a.x * a.y > 2.2 * b.x * b.y, "{a:?} {b:?}");
        }
    }

    #[test]
    fn walls_never_hide_floor_behind_them() {
        for region in 0..REGIONS {
            let m = Map::of_region(region, 3);
            for e in m.edges.iter().filter(|e| e.high.0 == crate::map::TALL && e.high.1 == crate::map::TALL && e.faces()) {
                let mid = (e.a + e.b) * 0.5;
                for d in [40.0, 120.0, 200.0] {
                    assert!(m.wall(mid - vec2(0.0, d)) < 0.0, "{region}: floor behind the wall at {mid:?}");
                }
            }
        }
    }

    #[test]
    fn the_road_runs_through_each_world_and_back() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        let through = |g: &mut Game, door: Door| {
            let at = g.map.portals.iter().find(|p| p.1 == door).unwrap_or_else(|| panic!("no road to {door:?} from {:?}", g.place)).0;
            (g.enemies, g.pending_cut) = (Vec::new(), None);
            for _ in 0..40 {
                g.player.pos = at + vec2(0.0, 44.0);
                g.update_tale(1.0 / 30.0);
            }
            while g.departing(0.1) {}
        };
        let level = (g.player.level, g.player.gold);
        let gate = g.map.portals.iter().find(|p| p.1 == Door::Oblivion).expect("it stands in town").0;
        let from = gate - g.map.start;
        assert!(from.x > 300.0 && from.y < -200.0 && g.in_town(), "north-east of the square");
        let both = |g: &mut Game, first: u8, out: Door| {
        for n in first..first + WORLD {
            through(g, if n == WORLD && g.place == Place::Reach { Door::Oblivion } else { Door::Region(n) });
            assert_eq!(g.place, Place::Rift(Door::Region(n)));
            assert!(g.player.pos.distance(g.map.start) < 40.0 && g.halls_left() > 6);
            // The Guardian comes only when every hall is clear, and alone.
            g.raise_warden();
            assert!(!g.enemies.iter().any(|e| e.boss));
            g.enemies.clear();
            g.raise_warden();
            g.raise_warden();
            assert_eq!(g.enemies.iter().filter(|e| e.boss).count(), 1);
            assert!(g.enemies[0].pos.distance(g.map.arena) < ARENA);
        }
        for n in (first..first + WORLD - 1).rev() {
            through(g, if n == WORLD && g.place == Place::Reach { Door::Oblivion } else { Door::Region(n) });
            assert_eq!(g.place, Place::Rift(Door::Region(n)));
            let on = g.map.portals.iter().find(|p| p.1 == Door::Region(n + 1)).expect("the road goes on").0;
            assert!(g.player.pos.distance(on) < 260.0, "back out of the gate they went in by");
        }
        through(g, out);
        };
        // The Oblivion Gate opens straight on its first map, and lets out beside itself.
        g.site_won(crate::sites::Site::ALL[3]);
        assert!(!g.story.open(Door::Oblivion), "shut until the fifth level is won");
        g.site_won(crate::sites::Site::ALL[4]);
        assert!(g.story.open(Door::Oblivion));
        g.enter_rift(Door::Region(WORLD));
        g.enter_reach(None);
        both(&mut g, WORLD, Door::Oblivion);
        assert!(g.place == Place::Reach && g.player.pos.distance(gate) < 260.0);
        g.enter_rift(Door::Companions);
        both(&mut g, 0, Door::Home);
        assert_eq!(g.place, Place::Reach);
        assert_eq!((g.player.level, g.player.gold), level, "the same hero all the way");
    }
}
