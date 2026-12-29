//! The lobby behind the Companion's Gate: one great hall with a gate for each way of playing with
//! others, and one back to town. Nothing lives here.

use macroquad::prelude::*;

use super::{Form, Lamp, Map, Role, Room, MARGIN, SLAB};
use crate::actors::Scenery;
use crate::online::Mode;
use crate::rng::Rng;
use crate::scenery::Monument;
use crate::story::Door;
use crate::zones::Zone;

/// Half the hall's width and depth, in slabs.
const HALF: Vec2 = Vec2::new(11.0, 7.0);
/// From the middle of the hall to its gates, which stand in a row along the far wall.
const ROW: f32 = -290.0;
const GATES: [(f32, Door); 4] = [(-660.0, Door::Match(Mode::Coop)), (-220.0, Door::Match(Mode::Royale)), (220.0, Door::Match(Mode::Versus)), (660.0, Door::Home)];

impl Map {
    pub fn lobby() -> Self {
        let mut rng = Rng::new(0xC0_0B);
        let mid = (HALF + vec2(MARGIN as f32, MARGIN as f32)) * SLAB;
        let hall = Room { mid, half: HALF * SLAB, inner: vec2(0.0, 2.0) * SLAB, form: Form::Cut, role: Role::Start, zone: Zone::Hall, salt: 7 };
        let (mut map, loops, rows) = Self::raise(vec![hall], Vec::new()).expect("one plain hall is closed");
        map.start = mid + vec2(0.0, 200.0);
        map.arena = mid;
        map.portals = GATES.iter().map(|&(x, door)| (mid + vec2(x, ROW), door)).collect();
        map.build_walls(&loops, &mut rng);
        map.medals.push((mid, Zone::Hall));
        for x in [-880.0, -440.0, 440.0, 880.0] {
            map.light(mid + vec2(x, ROW + 30.0), &mut rng);
        }
        for x in [-700.0, 700.0] {
            map.light(mid + vec2(x, 330.0), &mut rng);
            map.stand(mid + vec2(x * 0.6, 420.0), Scenery::Statue);
        }
        map.space_out();
        map.settle();
        map.pave(rows, &mut rng);
        map
    }

    fn light(&mut self, pos: Vec2, rng: &mut Rng) {
        let kind = Scenery::Brazier;
        self.monuments.push(Monument { pos, kind, radius: kind.girth() });
        if let Some((high, color, radius, flame)) = kind.light(Zone::Hall) {
            self.lamps.push(Lamp { pos, hook: pos, high, color, radius, flame, salt: rng.below(1000) as u32 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Flow;

    #[test]
    fn every_gate_of_the_lobby_can_be_walked_to() {
        let m = Map::lobby();
        assert!(m.joined() && m.packs.is_empty() && m.free(m.start) > 60.0);
        let mut flow = Flow::default();
        m.lead(&mut flow, m.start);
        assert_eq!(m.portals.len(), Mode::ALL.len() + 1);
        for &(p, door) in &m.portals {
            let at = p + vec2(0.0, 44.0);
            assert!(m.free(at) > 18.0 && m.trek(&flow, at).is_some(), "{door:?}");
        }
    }
}
