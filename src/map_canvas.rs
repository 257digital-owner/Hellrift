//! The lobby and the ten maps: laid out as they are painted, and built of stone like every other place. Where their
//! floors run is read from plans that `tools/maps/plan.py` makes from the paintings.

use macroquad::prelude::*;

use super::lands::{EVERY, MAPS};
use super::{lands, distances, outline, Form, Lamp, Map, Pack, Passage, Pool, Role, Room, SLAB, STEP};
use crate::actors::Scenery;
use crate::rng::Rng;
use crate::scenery::Monument;
use crate::story::{Door, Who};
use crate::wonders::Wonder;
use crate::zones::Zone;

#[path = "map_canvases.rs"]
mod others;
#[path = "map_fortress.rs"]
mod fortress;
#[path = "map_storylands.rs"]
mod tale;

/// The least half width and height of a hall, and of the Guardian's circle, in dots: as in `tools/maps/plan.py`.
const HALL: (f32, f32) = (88.0, 60.0);
const CIRCLE: (f32, f32) = (130.0, 94.0);

pub struct Canvas {
    /// The lobby is 0, then the maps in their order.
    land: u8,
    /// White where there is floor, at a quarter of the size.
    walk: &'static [u8],
    /// Dots across and down.
    size: (f32, f32),
    /// How much of the world one dot covers.
    dot: f32,
    /// Its places, in dots: what for, the middle, half the width and height, and the land whose air it has.
    halls: &'static [(Role, f32, f32, f32, f32, Zone)],
    /// Which of them lie next to each other.
    roads: &'static [(usize, usize)],
    /// The gates, that of the road in first, and where each leads.
    /// They stand in recesses beside the road, never on it: `tools/maps/plan.py` carves those.
    gates: &'static [(Door, f32, f32)],
    /// The great things that stand there, and about where.
    wonders: &'static [(Wonder, f32, f32)],
    /// Where one comes in, if not in the first hall.
    start: Option<(f32, f32)>,
    circle: (f32, f32),
    /// Where the Golden Mask stands, if he is here.
    folk: Option<(f32, f32)>,
    fires: &'static [(f32, f32)],
}

/// The burning ring over the marsh, and the gravel road to the north-east: the one with a height map of its own.
static RING: Canvas = Canvas {
        land: 6,
        walk: include_bytes!("../assets/maps/northeast_world_map_01.plan.png"),
        size: (2048.0, 1152.0),
        dot: 6.0,
        halls: &[
            (Role::Start, 1700.0, 1080.0, 130.0, 60.0, Zone::Mire),
            (Role::Fight, 1430.0, 890.0, 110.0, 80.0, Zone::Mire),
            (Role::Fight, 1150.0, 690.0, 110.0, 70.0, Zone::Heath),
            (Role::Fight, 890.0, 610.0, 120.0, 80.0, Zone::Heath),
            (Role::Fight, 1090.0, 480.0, 110.0, 70.0, Zone::Heath),
            (Role::Fight, 1040.0, 355.0, 120.0, 55.0, Zone::Heath),
            (Role::Fight, 1290.0, 345.0, 110.0, 55.0, Zone::Mire),
            (Role::Fight, 1580.0, 360.0, 100.0, 80.0, Zone::Heath),
            (Role::Fight, 1770.0, 580.0, 90.0, 100.0, Zone::Mire),
            (Role::Shrine, 1520.0, 740.0, 80.0, 50.0, Zone::Mire),
            (Role::Way, 1960.0, 70.0, 60.0, 60.0, Zone::Heath),
            (Role::Fight, 590.0, 940.0, 90.0, 60.0, Zone::Mire),
            (Role::Vault, 400.0, 1105.0, 70.0, 40.0, Zone::Mire),
            (Role::Arena, 610.0, 163.0, 160.0, 70.0, Zone::Cinder),
            (Role::Fight, 330.0, 520.0, 130.0, 40.0, Zone::Cinder),
            (Role::Way, 70.0, 690.0, 60.0, 40.0, Zone::Cinder),
            (Role::Way, 830.0, 320.0, 50.0, 40.0, Zone::Heath),
            (Role::Way, 375.0, 335.0, 40.0, 50.0, Zone::Cinder),
            (Role::Way, 1840.0, 250.0, 50.0, 50.0, Zone::Heath),
        ],
        roads: &[(0, 1), (1, 2), (2, 3), (2, 4), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (1, 9), (7, 18), (18, 10), (3, 11), (11, 12), (5, 16), (16, 13), (13, 17), (17, 14), (14, 15)],
        gates: &[(Door::Oblivion, 1806.0, 953.0), (Door::Region(6), 1840.0, 87.0)],
        wonders: &[(Wonder::Tree, 1050.0, 460.0), (Wonder::Tree, 1770.0, 520.0), (Wonder::Spires, 610.0, 105.0), (Wonder::Tree, 590.0, 920.0)],
        start: None,
        circle: (610.0, 163.0),
        folk: None,
        fires: &[(412.0, 157.0), (622.0, 72.0), (787.0, 155.0), (545.0, 237.0), (1360.0, 860.0), (1430.0, 815.0), (1650.0, 960.0), (1825.0, 1055.0), (650.0, 890.0), (1915.0, 685.0), (930.0, 600.0)],
};

/// The painting of a land, if it has one to walk on.
fn painted(land: u8) -> Option<&'static Canvas> {
    [&RING, &fortress::FORTRESS].into_iter().chain(&others::OTHERS).chain(&tale::STORYLANDS).find(|c| c.land == land)
}

/// Lays out one of the maps, or nothing if chance has shut a place off.
pub(super) fn region(region: u8, rng: &mut Rng) -> Option<Map> {
    painted(region % EVERY + 1)?.grow(rng)
}
pub(super) fn lobby(rng: &mut Rng) -> Option<Map> {
    painted(0)?.grow(rng)
}

/// Where Duce The Maker stands in the lobby, on its picture: by the fountain, in sight of whoever comes in.
const DUCE: (f32, f32) = (1110.0, 600.0);

impl Canvas {
    /// The view from above squeezes the way north, and the painter had already done so.
    fn dots(&self) -> Vec2 {
        vec2(self.dot, self.dot / 0.82)
    }
    fn wide(&self) -> Vec2 {
        vec2(self.size.0, self.size.1) * self.dots()
    }

    fn grow(&self, rng: &mut Rng) -> Option<Map> {
        let dots = self.dots();
        let at = |(x, y): (f32, f32)| vec2(x, y) * dots;
        let rooms: Vec<Room> = self.halls.iter().map(|&(role, x, y, w, h, zone)| {
            let least = match role {
                Role::Arena => CIRCLE,
                _ if self.land == 0 => (0.0, 0.0),
                _ => HALL,
            };
            Room { mid: at((x, y)), half: at((w.max(least.0), h.max(least.1))), inner: Vec2::ZERO, form: Form::Round, role, zone, salt: 0 }
        }).collect();
        let passages = self.roads.iter().map(|&(i, j)| {
            let (a, b) = (rooms[i].mid, rooms[j].mid);
            // Beside the fountain, not in it.
            let door = |p: Vec2| if self.wonders.iter().any(|w| at((w.1, w.2)).distance(p) < 200.0) { p + vec2(0.0, 340.0) } else { p };
            Passage { a, b, half: 150.0, rooms: (i, j), doors: (door(a), door(b)) }
        }).collect();

        let all = self.wide();
        let (cols, rows) = ((all.x / SLAB).ceil() as usize + 1, (all.y / SLAB).ceil() as usize + 1);
        let per = (SLAB / STEP) as usize;
        let size = (cols * per + 1, rows * per + 1);
        let plan = crate::art::picture(self.walk);
        let (w, h) = (usize::from(plan.width), usize::from(plan.height));
        // Half of the way from white to black is the edge.
        let mut floor = vec![-0.5; size.0 * size.1];
        let dot = |x: usize, y: usize| f32::from(plan.bytes[(y.min(h - 1) * w + x.min(w - 1)) * 4]) / 255.0 - 0.5;
        for j in 1..size.1 - 1 {
            for i in 1..size.0 - 1 {
                let p = vec2(i as f32, j as f32) * STEP / dots * vec2(w as f32, h as f32) / vec2(self.size.0, self.size.1) - vec2(0.5, 0.5);
                if p.x < 0.0 || p.y < 0.0 || p.x >= w as f32 - 1.0 || p.y >= h as f32 - 1.0 {
                    continue;
                }
                let (x, y, f) = (p.x as usize, p.y as usize, vec2(p.x.fract(), p.y.fract()));
                let top = dot(x, y) + (dot(x + 1, y) - dot(x, y)) * f.x;
                let low = dot(x, y + 1) + (dot(x + 1, y + 1) - dot(x, y + 1)) * f.x;
                floor[j * size.0 + i] = top + (low - top) * f.y;
            }
        }
        let loops = outline(&floor, size)?;
        let wall = distances(&floor, size, &loops);
        let mut map = Map::bare(rooms, passages, cols, rows, size, wall);
        map.land = Some(self.land);
        map.arena = at(self.circle);
        map.portals = self.gates.iter().map(|&(door, x, y)| (at((x, y)), door)).collect();
        // On the road, with the gate one came by standing beside it.
        map.start = self.start.map_or(map.rooms[0].mid, at);
        if let Some(p) = self.folk {
            (map.who, map.folk) = (vec![Who::Mask, Who::Duce], vec![at(p), at(DUCE)]);
        }
        let find = |role: Role| map.rooms.iter().filter(|r| r.role == role).map(|r| r.mid).collect::<Vec<_>>();
        (map.shrines, map.vaults) = (find(Role::Shrine), find(Role::Vault));
        map.build_walls(&loops, rng);
        self.furnish(&mut map, rng);
        map.space_out();
        // The middle of the circle is for fighting in.
        let arena = map.arena;
        map.monuments.retain(|m| m.radius == 0.0 || m.pos.distance(arena) - m.radius > 170.0);
        map.settle();
        // Two bands to a hall.
        for i in 0..map.rooms.len() {
            let (mid, half, role) = (map.rooms[i].mid, map.rooms[i].half, map.rooms[i].role);
            let many = match role { Role::Fight => 2, Role::Vault => 1, _ => 0 };
            let mut set: Vec<Vec2> = Vec::new();
            for _ in 0..200 {
                if set.len() == many {
                    break;
                }
                let p = mid + vec2(rng.range(-0.9, 0.9), rng.range(-0.9, 0.9)) * half;
                if map.free(p) > 70.0 && set.iter().all(|q| q.distance(p) > 230.0) && p.distance(map.start) > 620.0 {
                    set.push(p);
                }
            }
            if set.is_empty() && many > 0 {
                set.push(map.cell_mid(map.footing(mid)));
            }
            map.packs.extend(set.into_iter().map(|pos| Pack { pos, room: i }));
        }
        if !map.joined() {
            map.pools.clear();
            map.monuments.retain(|m| m.radius == 0.0);
            map.settle();
            while !map.joined() {
                map.wonders.pop()?;
                map.settle();
            }
        }
        map.pave(rows, rng);
        Some(map)
    }

    /// The floor circles, columns, pools, fires and all that stands about, as in every other place.
    fn furnish(&self, map: &mut Map, rng: &mut Rng) {
        let at = |(x, y): (f32, f32)| vec2(x, y) * self.dots();
        if self.land == lands::FORTRESS + 1 {
            for &(x, y, w, h) in &fortress::LAKES {
                map.pools.push(Pool { mid: at((x, y)), half: at((w, h)), square: false, zone: Zone::Cinder });
            }
        }
        if let Some(open) = usize::from(self.land).checked_sub(usize::from(MAPS) + 1).and_then(|i| tale::HOLLOWS.get(i)) {
            for &(x, y, w, h) in *open {
                let mid = at((x, y));
                let zone = map.zone_at(mid);
                map.pools.push(Pool { mid, half: at((w, h)), square: false, zone });
            }
        }
        self.raise_wonders(map, rng);
        // The fires of the painting, and more of them round the circle.
        let mut fires: Vec<Vec2> = self.fires.iter().map(|&p| at(p)).collect();
        if self.land > 0 {
            let half = map.rooms.iter().find(|r| r.role == Role::Arena).map_or(Vec2::ZERO, |r| r.half) - vec2(74.0, 74.0);
            fires.extend((0..6).map(|k| { let a = k as f32 * std::f32::consts::TAU / 6.0; map.arena + vec2(a.cos(), a.sin()) * half }));
        } else {
            fires.extend([(860.0, 385.0), (1140.0, 385.0), (900.0, 540.0), (1100.0, 540.0)].map(at));
            // A ring of fires round the great square, and columns between them.
            let ring = |k: f32, far: f32| { let a = k * std::f32::consts::TAU / 10.0; at(self.circle) + at((300.0, 200.0)) * far * vec2(a.cos(), a.sin()) };
            fires.extend((0..10).map(|k| ring(k as f32, 0.86)));
            for k in 0..10 {
                map.stand(ring(k as f32 + 0.5, 0.70), Scenery::Column);
            }
        }
        // Two or three to a hall, so that nowhere lies in the dark.
        for r in map.rooms.iter().filter(|r| !matches!(r.role, Role::Arena)) {
            fires.extend([(-0.62, -0.42), (0.62, -0.42), (0.0, 0.70)].map(|(x, y)| r.mid + r.half * vec2(x, y)));
        }
        for p in fires {
            let kind = Scenery::Brazier;
            let free = map.wall(p) > 40.0 && off_road(map, p) > 100.0 && map.monuments.iter().all(|m| m.pos.distance(p) > 100.0) && map.lamps.iter().all(|l| l.flame == 0.0 || l.pos.distance(p) > 240.0) && map.wonders.iter().all(|w| w.0.distance(p) > w.1.wide() + 60.0) && map.landmarks().all(|m| m.distance(p) > 170.0)
                && map.pools.iter().all(|w| w.depth(p) < -60.0) && map.start.distance(p) > 120.0;
            if free {
                map.monuments.push(Monument { pos: p, kind, radius: kind.girth() });
                if let Some((high, color, radius, flame)) = kind.light(map.zone_at(p)) {
                    map.lamps.push(Lamp { pos: p, hook: p, high, color, radius, flame, salt: rng.below(1000) as u32 });
                }
            }
        }
        for i in 0..map.rooms.len() {
            let (mid, half, role, zone) = (map.rooms[i].mid, map.rooms[i].half, map.rooms[i].role, map.rooms[i].zone);
            let circle = role == Role::Arena || (role == Role::Fight && rng.chance(0.35));
            let on = ((mid - vec2(1.5, 1.5) * SLAB) / SLAB + vec2(0.5, 0.5)).floor() * SLAB + vec2(1.5, 1.5) * SLAB;
            let clear = map.wall(on) > 190.0 && map.portals.iter().all(|p| p.0.distance(on) > 260.0) && map.wonders.iter().all(|w| w.0.distance(on) > w.1.wide() + 170.0);
            if circle && clear && map.medals.iter().all(|m| m.0.distance(on) > 420.0) {
                map.medals.push((on, zone));
            }
            // Pools a little off the road.
            if role == Role::Fight {
                for _ in 0..24 {
                    let size = vec2(rng.range(80.0, 170.0), rng.range(60.0, 110.0));
                    let p = mid + vec2(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * half;
                    let ring = |k: usize| { let a = k as f32 * std::f32::consts::TAU / 16.0; p + vec2(a.cos(), a.sin()) * (size + vec2(16.0, 16.0)) };
                    let fits = map.wall(p) > size.y + 60.0 && (0..16).all(|k| {
                        let q = ring(k);
                        map.wall(q) > 40.0 && map.medals.iter().all(|m| m.0.distance(q) > 190.0) && map.landmarks().all(|m| m.distance(q) > 170.0) && map.start.distance(q) > 230.0
                            && map.pools.iter().all(|w| w.depth(q) < -110.0) && off_road(map, q) > 112.0 && map.monuments.iter().all(|m| m.pos.distance(q) > 90.0) && map.wonders.iter().all(|w| w.0.distance(q) > w.1.wide() + 90.0)
                    });
                    if fits {
                        map.pools.push(Pool { mid: p, half: size, square: false, zone });
                        break;
                    }
                }
            }
            if self.land > 0 {
                map.pillars(i, true, rng);
                map.fittings(i, rng);
                if self.land > MAPS {
                    // The lands of the tale are fuller.
                    map.fittings(i, rng);
                }
            }
        }
    }
}

fn off_road(map: &Map, p: Vec2) -> f32 {
    map.off_road(p)
}

impl Canvas {
    /// Stands each of the great things by the wall nearest to where it is painted, out of everyone's way.
    fn raise_wonders(&self, map: &mut Map, rng: &mut Rng) {
        for &(which, x, y) in self.wonders {
            let near = vec2(x, y) * self.dots();
            let (wide, stops) = (which.wide(), which.stops());
            let ring = map.rooms.iter().find(|r| r.role == Role::Arena).map(|r| (r.mid, r.half));
            let fits = |p: Vec2| {
                let wall = map.wall(p);
                wall > wide * 0.5 && stops.iter().all(|&(dx, r)| map.wall(p + vec2(dx, 0.0)) > r * 0.55) && wall < wide + 150.0
                    && off_road(map, p) > wide * 0.7 + 90.0 && map.pools.iter().all(|w| w.depth(p) < -wide * 0.6)
                    && ring.is_none_or(|(mid, half)| ((p - mid) / (half + vec2(wide, wide * 0.8))).length_squared() > 1.0)
                    && map.landmarks().all(|m| m.distance(p) > wide + 210.0) && map.start.distance(p) > wide + 240.0
                    && map.shrines.iter().chain(&map.vaults).all(|s| s.distance(p) > wide + 130.0)
                    && map.wonders.iter().all(|w| w.0.distance(p) > w.1.wide() + wide + 160.0)
            };
            let at = if which == Wonder::Fountain {
                Some(near)
            } else {
                (0..60).flat_map(|k| (0..24).map(move |i| {
                    let a = i as f32 * std::f32::consts::TAU / 24.0;
                    near + vec2(a.cos(), a.sin()) * 32.0 * k as f32
                })).find(|&p| fits(p))
            };
            let Some(pos) = at else { continue };
            map.wonders.push((pos, which));
            if let Some((high, color, radius)) = which.light() {
                map.lamps.push(Lamp { pos, hook: pos, high, color, radius, flame: 0.0, salt: rng.below(1000) as u32 });
            }
        }
    }
}

impl Map {
    /// The size of that painting in the world.
    pub fn painting_size(&self) -> Vec2 {
        self.land.and_then(painted).map_or(Vec2::ONE, |c| c.wide())
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plan_can_be_built() {
        for land in 0..=EVERY {
            for seed in 0..4 {
                let map = painted(land).expect("every land has its plan").grow(&mut Rng::new(seed));
                let Some(map) = map else { panic!("land {land}: a place is cut off or its outline crosses itself") };
                for &(gate, door) in &map.portals {
                    let off = off_road(&map, gate);
                    assert!(off > 150.0, "land {land}: the gate {door:?} stands {off} from the middle of a road");
                }
                if seed == 0 {
                    println!("land {land}: {} fires, {:?}", map.monuments.iter().filter(|m| m.kind == Scenery::Brazier).count(), map.wonders);
                }
            }
        }
    }
}
