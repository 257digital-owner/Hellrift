//! Maps that are their painting: the picture itself is the ground, and where one can walk, wade or fall is read from
//! outlines that `tools/maps/canvas.py` makes from the painting and its height map.

use macroquad::prelude::*;

use super::lands::REGIONS;
use super::{distances, outline, Form, Lamp, Map, Pack, Passage, Role, Room, FAR, SLAB, STEP};
use crate::rng::Rng;
use crate::story::{Door, Who};
use crate::zones::Zone;

#[path = "map_canvases.rs"]
mod others;

pub struct Canvas {
    /// The lobby is 0, then the maps in their order.
    land: u8,
    /// Where one can walk (red) and where there is ground or water (green), at half size.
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
    gates: &'static [(Door, f32, f32)],
    /// Where one comes in, if not just before the first of them.
    start: Option<(f32, f32)>,
    circle: (f32, f32),
    /// Where the Golden Mask stands, if he is here.
    folk: Option<(f32, f32)>,
    fires: &'static [(f32, f32)],
}

/// The burning ring over the marsh, and the gravel road to the north-east: the one with a height map of its own.
static RING: Canvas = Canvas {
        land: 6,
        walk: include_bytes!("../assets/maps/northeast_world_map_01.walk.png"),
        size: (2048.0, 1152.0),
        dot: 3.4,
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
        gates: &[(Door::Oblivion, 1790.0, 1022.0), (Door::Region(6), 1965.0, 52.0)],
        start: None,
        circle: (610.0, 163.0),
        folk: None,
        fires: &[(412.0, 157.0), (622.0, 72.0), (787.0, 155.0), (545.0, 237.0), (1360.0, 860.0), (1430.0, 815.0), (1650.0, 960.0), (1825.0, 1055.0), (650.0, 890.0), (1915.0, 685.0), (930.0, 600.0)],
};

/// The painting of a land, if it has one to walk on.
fn painted(land: u8) -> Option<&'static Canvas> {
    std::iter::once(&RING).chain(&others::OTHERS).find(|c| c.land == land)
}

/// Lays out one of the ten maps, or nothing if chance has shut a place off.
pub(super) fn region(region: u8, stretch: f32, rng: &mut Rng) -> Option<Map> {
    painted(region % REGIONS + 1)?.grow(stretch, rng)
}
pub(super) fn lobby(rng: &mut Rng) -> Option<Map> {
    painted(0)?.grow(1.0, rng)
}

impl Canvas {
    /// The view from above squeezes the way north, and the painter had already done so.
    fn dots(&self) -> Vec2 {
        vec2(self.dot, self.dot / 0.82)
    }
    fn wide(&self) -> Vec2 {
        vec2(self.size.0, self.size.1) * self.dots()
    }

    fn grow(&self, stretch: f32, rng: &mut Rng) -> Option<Map> {
        let dots = self.dots() * stretch;
        let at = |(x, y): (f32, f32)| vec2(x, y) * dots;
        let rooms: Vec<Room> = self.halls.iter().map(|&(role, x, y, w, h, zone)| {
            Room { mid: at((x, y)), half: at((w, h)), inner: Vec2::ZERO, form: Form::Round, role, zone, salt: 0 }
        }).collect();
        let passages = self.roads.iter().map(|&(i, j)| {
            let (a, b) = (rooms[i].mid, rooms[j].mid);
            Passage { a, b, half: 150.0, rooms: (i, j), doors: (a, b) }
        }).collect();

        let all = self.wide() * stretch;
        let (cols, rows) = ((all.x / SLAB).ceil() as usize + 1, (all.y / SLAB).ceil() as usize + 1);
        let per = (SLAB / STEP) as usize;
        let size = (cols * per + 1, rows * per + 1);
        let picture = crate::art::picture(self.walk);
        let (w, h) = (usize::from(picture.width), usize::from(picture.height));
        // Half of the way from one to the other is the edge.
        let read = |channel: usize| -> Vec<f32> {
            let dot = |x: usize, y: usize| f32::from(picture.bytes[(y.min(h - 1) * w + x.min(w - 1)) * 4 + channel]) / 255.0 - 0.5;
            let mut out = vec![-0.5; size.0 * size.1];
            for j in 1..size.1 - 1 {
                for i in 1..size.0 - 1 {
                    let p = vec2(i as f32, j as f32) * STEP / dots / 2.0 - vec2(0.5, 0.5);
                    if p.x < 0.0 || p.y < 0.0 || p.x >= w as f32 - 1.0 || p.y >= h as f32 - 1.0 {
                        continue;
                    }
                    let (x, y, f) = (p.x as usize, p.y as usize, vec2(p.x.fract(), p.y.fract()));
                    let top = dot(x, y) + (dot(x + 1, y) - dot(x, y)) * f.x;
                    let low = dot(x, y + 1) + (dot(x + 1, y + 1) - dot(x, y + 1)) * f.x;
                    out[j * size.0 + i] = top + (low - top) * f.y;
                }
            }
            out
        };
        let (ground, floor) = (read(0), read(1));
        let wall = distances(&floor, size, &outline(&floor, size)?);
        let dry = distances(&ground, size, &outline(&ground, size)?);
        let mut map = Map::bare(rooms, passages, cols, rows, size, wall);
        // Water is where there is floor but no ground.
        map.lake = dry.iter().zip(&map.wall).map(|(d, w)| if *w > 0.0 { (-d).max(-FAR) } else { -FAR }).collect();
        (map.land, map.stretch) = (Some(self.land), stretch);
        map.arena = at(self.circle);
        map.portals = self.gates.iter().map(|&(door, x, y)| (at((x, y)), door)).collect();
        map.start = self.start.map_or(map.portals[0].0 + vec2(0.0, 180.0), at);
        if let Some(p) = self.folk {
            (map.who, map.folk) = (vec![Who::Mask], vec![at(p)]);
        }
        let find = |role: Role| map.rooms.iter().filter(|r| r.role == role).map(|r| r.mid).collect::<Vec<_>>();
        (map.shrines, map.vaults) = (find(Role::Shrine), find(Role::Vault));
        for &(x, y) in self.fires {
            // The flame itself is painted; this one moves in its place, and lights what comes near.
            let pos = at((x, y)) + vec2(0.0, 34.0);
            map.lamps.push(Lamp { pos, hook: pos, high: 40.0, color: Color::new(1.5, 0.62, 0.20, 1.0), radius: 420.0, flame: 0.8, salt: rng.below(1000) as u32 });
        }
        map.settle();
        // A statue may stand in the very middle of a place: its road ends beside that.
        for i in 0..map.passages.len() {
            let beside = |p: Vec2| map.cell_mid(map.footing(p));
            map.passages[i].doors = (beside(map.passages[i].a), beside(map.passages[i].b));
        }
        // Two bands to a hall.
        for i in 0..map.rooms.len() {
            let (mid, half, role) = (map.rooms[i].mid, map.rooms[i].half, map.rooms[i].role);
            let many = match role { Role::Fight => 2, Role::Vault => 1, _ => 0 };
            let mut set: Vec<Vec2> = Vec::new();
            for _ in 0..200 {
                if set.len() == many {
                    break;
                }
                let p = mid + vec2(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * half;
                if map.free(p) > 70.0 && set.iter().all(|q| q.distance(p) > 230.0) && p.distance(map.start) > 560.0 {
                    set.push(p);
                }
            }
            if set.is_empty() && many > 0 {
                set.push(map.cell_mid(map.footing(mid)));
            }
            map.packs.extend(set.into_iter().map(|pos| Pack { pos, room: i }));
        }
        map.joined().then_some(map)
    }
}

impl Map {
    /// Whether its ground is its painting.
    pub fn is_painting(&self) -> bool {
        !self.lake.is_empty()
    }
    /// The size of that painting in the world.
    pub fn painting_size(&self) -> Vec2 {
        self.land.and_then(painted).map_or(Vec2::ONE, |c| c.wide() * self.stretch)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_painting_can_be_walked() {
        for land in 0..=REGIONS {
            for seed in 0..4 {
                let map = painted(land).expect("every land has its painting").grow(1.0, &mut Rng::new(seed));
                assert!(map.is_some(), "land {land}: a place is cut off or its outline crosses itself");
            }
        }
    }
}
