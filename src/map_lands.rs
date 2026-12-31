//! What lies behind the Golden Gate, the lobby, a round plaza with a gate for each way of playing with others; the five maps
//! behind the Companion's Gate, joined by roads one after another; and the five behind the Oblivion Gate. All are laid out
//! as they are painted: see `map_canvas.rs`.

use macroquad::prelude::*;

use super::Map;
use crate::actors::Foe;
use crate::rng::Rng;

/// How many maps a world has, and how many there are in both: the Companion's Gate's, then the Oblivion Gate's. The server holds its matches on the same ones: see `MAPS` in `server/match.js`.
pub const WORLD: u8 = 5;
pub const REGIONS: u8 = 2 * WORLD;
/// The last map of the Oblivion Gate, where the main boss of the game stands. It is no field for matches.
pub const FORTRESS: u8 = REGIONS;
/// Every map behind the two gates.
pub const MAPS: u8 = REGIONS + 1;

/// All of them, with the five lands the tale itself crosses, which are never numbered.
/// And last a secret one, whose gate rises only once Malachor has fallen.
pub const ISLE: u8 = MAPS + 5;
/// The lands that friends can walk together, which the server knows: every one up to the isle.
pub const SHARED: u8 = ISLE + 1;
/// And three after those, each the field of one side quest, walked alone.
pub const PINES: u8 = SHARED;
pub const SALTWATCH: u8 = SHARED + 1;
pub const DROWNED: u8 = SHARED + 2;
pub const EVERY: u8 = SHARED + 3;
const TALE_LANDS: [&str; 9] = ["The Buried Desert City", "The Storm Coast", "The Valley of the Dead Giant", "The Drowned Library", "The Crystal Mine", "Isle Of Ruins", "The Whispering Pines", "The Saltwatch Cliffs", "The Drowned Depths"];

/// The name of a land of the tale, if this is one.
pub fn title(region: u8) -> Option<&'static str> {
    TALE_LANDS.get(usize::from(region.checked_sub(MAPS)?)).copied()
}

/// Who waits in its circle, by the place alone.
pub fn keeper(region: u8) -> Option<&'static str> {
    match region {
        PINES => return Some("The Ancient Treant"),
        DROWNED => return Some("The Drowned King"),
        _ => {}
    }
    const OF: [&str; 6] = ["Skelezar the Undead", "Nathan the Shipwrecked", "Bloq the Bonecrusher", "Daom Dominion", "Odin Cristal", "Guardian of the Isle Of Ruins"];
    OF.get(usize::from(region.checked_sub(MAPS)?)).copied()
}

/// What a map is called wherever it is spoken of.
pub fn called(region: u8) -> String {
    title(region).map_or_else(|| { let (n, of) = number(region); format!("Realm {n} of {of}") }, str::to_owned)
}

/// What the Guardian of a map is called, if it has a name.
pub fn boss_name(region: u8) -> Option<&'static str> {
    if region == FORTRESS { Some("Malachor, Prince of the Rift") } else { keeper(region) }
}

/// Which map of its gate this is, from 1, and how many that gate has.
pub fn number(region: u8) -> (u8, u8) {
    if region < WORLD { (region + 1, WORLD) } else { (region - WORLD + 1, MAPS - WORLD) }
}

/// The Guardian of each map.
const GUARDIANS: [Foe; EVERY as usize] = [
    Foe::RiftBrute, Foe::Hag, Foe::Valkyrie, Foe::Maw, Foe::Executioner,
    Foe::NorthOne, Foe::Hag, Foe::NorthThree, Foe::NorthFour, Foe::NorthFive,
    Foe::Malachor,
    // Those of the tale.
    Foe::Skelezar, Foe::Nathan, Foe::Bloq, Foe::Daom, Foe::Odin,
    // Until the isle has a boss of its own.
    Foe::Vharghul,
    // The side quests' own, standing in until they have shapes of their own.
    Foe::RiftBrute, Foe::Valkyrie, Foe::Vesskar,
];

/// The Guardian of a map.
pub fn guardian(region: u8) -> Foe {
    GUARDIANS[usize::from(region) % GUARDIANS.len()]
}

impl Map {
    /// Which of the ten maps this is, from 0, if it is one of them.
    pub fn region(&self) -> Option<u8> {
        self.land.and_then(|l| l.checked_sub(1))
    }

    /// Where a point lies on the map's painting, from 0 to 1 both ways.
    pub fn on_painting(&self, p: Vec2) -> Vec2 {
        p / self.painting_size()
    }

    /// One of the maps. The ground always lies the same, as it is painted; who waits where follows the seed.
    pub fn of_region(region: u8, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        loop {
            if let Some(map) = super::canvas::region(region, &mut rng) {
                return map;
            }
        }
    }

    /// The lobby: the plaza of its painting, with the fountain in the middle and a gate on each road.
    pub fn lobby() -> Self {
        let mut rng = Rng::new(0xC00B);
        loop {
            if let Some(map) = super::canvas::lobby(&mut rng) {
                return map;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::painted::ARENA;
    use crate::online::Mode;
    use crate::story::{Door, Who};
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
        assert!(m.who == [Who::Mask, Who::Duce] && m.free(m.folk[0] + vec2(40.0, 100.0)) > 30.0 && m.folk[0].distance(m.start) > 150.0);
        reachable(&m);
    }

    #[test]
    fn each_map_can_be_walked_from_end_to_end() {
        for region in 0..EVERY {
            for seed in 0..10 {
                let m = Map::of_region(region, seed * 977 + 5);
                reachable(&m);
                let mut flow = Flow::default();
                m.lead(&mut flow, m.start);
                assert!(m.trek(&flow, m.arena).is_some() && m.free(m.arena) > 160.0, "{region}: the circle");
                assert!((0..m.rooms.len()).all(|i| m.trek(&flow, m.cell_mid(m.footing(m.rooms[i].mid))).is_some()), "{region}: a place is cut off");
                assert!(m.packs.iter().all(|p| p.pos.distance(m.start) > 500.0), "{region}: ambushed at the gate");
                let size = m.on_painting(m.arena);
                assert!((0.0..1.0).contains(&size.x) && (0.0..1.0).contains(&size.y));
            }
            // Far larger than the painted levels.
            let (a, b) = (Map::of_region(region, 1).extent(), Map::site(crate::sites::Site::Cathedral, 1).extent());
            assert!(a.x * a.y > 1.1 * b.x * b.y, "{a:?} {b:?}");
        }
    }

    /// The server walks co-op's creatures over these maps, so it must know them as they are. Run with
    /// `HELLRIFT_WRITE_LANDS=1` to write them down anew.
    #[test]
    fn the_server_walks_the_same_maps() {
        const CELL: f32 = 48.0;
        let lands: Vec<String> = (0..SHARED).map(|n| {
            let m = Map::of_region(n, 1 + u64::from(n));
            let size = (m.extent() / CELL).floor();
            let (w, h) = (size.x as usize, size.y as usize);
            let (mut runs, mut floor, mut long) = (Vec::new(), false, 0);
            for i in 0..w * h {
                let p = (vec2((i % w) as f32, (i / w) as f32) + vec2(0.5, 0.5)) * CELL;
                let edge = i % w == 0 || i % w == w - 1 || i < w || i >= w * (h - 1);
                let here = !edge && m.free(p) > 14.0;
                if here != floor {
                    runs.push(long.to_string());
                    (floor, long) = (here, 0);
                }
                long += 1;
            }
            runs.push(long.to_string());
            let at = |p: Vec2| format!("{:.0},{:.0}", p.x - m.arena.x, p.y - m.arena.y);
            let list = |all: Vec<String>| all.join(",");
            format!("{{\"w\":{w},\"h\":{h},\"mid\":[{:.0},{:.0}],\"start\":[{}],\"shrines\":[{}],\"packs\":[{}],\"runs\":[{}]}}",
                m.arena.x, m.arena.y, at(m.start), list(m.shrines.iter().map(|&p| format!("[{}]", at(p))).collect()),
                list(m.packs.iter().map(|k| format!("[{},{}]", at(k.pos), u8::from(m.rooms[k.room].role == crate::map::Role::Vault))).collect()), runs.join(","))
        }).collect();
        let now = format!("[\n{}\n]\n", lands.join(",\n"));
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/server/lands.json");
        if std::env::var("HELLRIFT_WRITE_LANDS").is_ok() {
            std::fs::write(path, &now).expect("written down");
        } else if let Ok(was) = std::fs::read_to_string(path) {
            assert!(was == now, "the maps have changed: write server/lands.json anew and put the server out again");
        }
    }

    #[test]
    fn walls_never_hide_floor_behind_them() {
        for region in 0..EVERY {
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
            // The road on is sealed until it falls.
            if n + 1 < first + WORLD {
                through(g, Door::Region(n + 1));
                assert_eq!(g.place, Place::Rift(Door::Region(n)), "sealed");
                g.at_gate = 0.0;
                g.player.pos = g.map.start;
                g.update_tale(0.1);
                g.pay_toll(0.0, true);
            }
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
