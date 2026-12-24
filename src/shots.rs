//! The fixed camera's shots: where it stands for each room of a floor. It never follows the way
//! the hero faces or runs; it only slides or turns a little as they cross the room.

use macroquad::prelude::*;

use crate::camera::CAMERA;
use crate::map::{Map, Role};

/// One authored shot. The floor is seen at one fixed tilt, so where a shot stands and what it
/// looks at come to the same thing: the point of floor in the middle of the picture.
pub struct FixedCameraZone {
    /// The hero has to be in here for the shot to be taken up.
    pub bounds: Rect,
    /// The middle of the picture while the shot rests.
    pub look: Vec2,
    /// A track the shot slides along as the hero goes; without one it stays by `look`.
    pub rail: Option<(Vec2, Vec2)>,
    /// How far it may turn after the hero from `look`, each way.
    pub pan: Vec2,
    /// How close it stands (the follow camera's closeness is about 1.6).
    pub closeness: f32,
    /// Where zones overlap, the higher one wins.
    pub priority: u8,
}

impl FixedCameraZone {
    /// The middle of the picture for a hero standing at `hero`.
    pub fn aim(&self, hero: Vec2) -> Vec2 {
        match self.rail {
            Some((a, b)) => {
                let along = b - a;
                let t = ((hero - a).dot(along) / along.length_squared().max(1.0)).clamp(0.0, 1.0);
                a + along * t
            }
            None => self.look + ((hero - self.look) * CAMERA.pan_share).clamp(-self.pan, self.pan),
        }
    }
}

/// The closeness at which a room of this size fits a screen of this size.
fn fit(half: Vec2, screen: Vec2) -> f32 {
    let room = vec2(half.x, half.y * crate::dungeon::SQUASH) * 2.0 + vec2(CAMERA.room_margin, CAMERA.room_margin);
    (screen.x / room.x).min(screen.y / room.y).clamp(CAMERA.widest, CAMERA.nearest_shot)
}

/// Every shot of a floor, for a screen of this size. Each room has a plain one; the ones further
/// down are placed by hand and are the pattern to copy when adding more.
pub fn zones(map: &Map, screen: Vec2) -> Vec<FixedCameraZone> {
    let mut all: Vec<FixedCameraZone> = map
        .rooms
        .iter()
        .map(|r| {
            let closeness = fit(r.half, screen);
            // What of the room does not fit is reached by turning further.
            let seen = screen / (2.0 * closeness) / vec2(1.0, crate::dungeon::SQUASH);
            FixedCameraZone {
                bounds: Rect::new(r.mid.x - r.half.x, r.mid.y - r.half.y, r.half.x * 2.0, r.half.y * 2.0),
                look: r.mid,
                rail: None,
                pan: (r.half - seen).max(CAMERA.least_pan),
                closeness,
                priority: 0,
            }
        })
        .collect();

    // By hand, 1: a Guardian's hall is seen from as far back as the camera goes, held still.
    for (r, zone) in map.rooms.iter().zip(0..) {
        if matches!(r.role, Role::Arena | Role::Gate) {
            let zone: &mut FixedCameraZone = &mut all[zone];
            (zone.closeness, zone.priority) = (CAMERA.widest, 1);
        }
    }
    if map.open_world && !map.boards {
        if let Some((town, r)) = map.rooms.iter().enumerate().find(|(_, r)| r.role == Role::Start) {
            // By hand, 2: the town square, looking a little north towards the houses.
            all.push(FixedCameraZone {
                bounds: all[town].bounds,
                look: r.mid - vec2(0.0, 70.0),
                rail: None,
                pan: vec2(150.0, 130.0),
                closeness: CAMERA.widest,
                priority: 2,
            });
            // By hand, 3: the way north out of town, on a rail from one hall to the next.
            let north = map.passages.iter().find(|h| {
                let other = if h.rooms.0 == town { h.rooms.1 } else { h.rooms.0 };
                (h.rooms.0 == town || h.rooms.1 == town) && map.rooms[other].mid.y < r.mid.y - r.half.y
            });
            if let Some(h) = north {
                let (top, bottom) = (h.doors.0.min(h.doors.1), h.doors.0.max(h.doors.1));
                all.push(FixedCameraZone {
                    bounds: Rect::new(top.x - h.half, top.y - 60.0, h.half * 2.0, bottom.y - top.y + 120.0),
                    look: (top + bottom) / 2.0,
                    rail: Some((top - vec2(0.0, 200.0), bottom + vec2(0.0, 200.0))),
                    pan: Vec2::ZERO,
                    closeness: CAMERA.widest,
                    priority: 3,
                });
            }
        }
    }
    all
}

/// The zone the hero is in. The one already in use is kept a little past its edge, so that the
/// camera does not flicker between two while the hero stands on the line.
pub fn choose(zones: &[FixedCameraZone], hero: Vec2, last: Option<usize>) -> Option<usize> {
    let held = last.filter(|&i| {
        zones.get(i).is_some_and(|z| {
            let k = CAMERA.zone_slack;
            Rect::new(z.bounds.x - k, z.bounds.y - k, z.bounds.w + 2.0 * k, z.bounds.h + 2.0 * k).contains(hero)
        })
    });
    let inside = (0..zones.len()).filter(|&i| zones[i].bounds.contains(hero)).max_by_key(|&i| zones[i].priority);
    match (held, inside) {
        (Some(h), Some(i)) if zones[i].priority <= zones[h].priority => Some(h),
        (held, inside) => inside.or(held),
    }
}
