//! The Golden Mask's quest: three places held by Algorithm Trolls, a riddle at each, the Golden Gate
//! west of town, and the Companion's Gate it opens for playing with others.

use macroquad::prelude::*;

use crate::actors::Foe;
use crate::art::GOLD;
use crate::cutscene::Cut;
use crate::enemy::{Enemy, GUARDS};
use crate::fx::{Effect, Shape};
use crate::game::{Game, TAU};
use crate::map::Map;
use crate::realm::Shop;
use crate::sound::Sfx;
use crate::story::{Door, Line, Place, Story, Who};

/// The steps of the quest, as `Story::golden` keeps them: 0 before it, then the three riddles.
const GATE: u8 = 4;
const GRANTED: u8 = 5;
const DONE: u8 = 6;

/// The trolls that hold a riddle's place.
const KEEPERS: usize = GUARDS * 4;
/// How near the hero comes before they wake, and before the riddle is put.
const WAKES: f32 = 150.0;
const READS: f32 = 95.0;
/// The share of lesser monsters that are trolls: on the way to the riddles, and anywhere afterwards.
const ON_THE_WAY: f32 = 0.40;
const EVER_AFTER: f32 = 0.08;

/// Where the Golden Mask stands, and the gate he opens, from the middle of the town.
pub const STAND: Vec2 = Vec2::new(330.0, -70.0);
pub const COMPANIONS: Vec2 = Vec2::new(-590.0, 250.0);
/// Which waystone each riddle lies by.
const PLACES: [usize; 3] = [1, 2, 3];
/// The place next to the town on its west side.
const WEST_ROOM: usize = 11;

struct Riddle {
    asks: &'static str,
    offers: &'static [(&'static str, usize)],
    right: usize,
    means: &'static [Line],
}

const RIDDLES: [Riddle; 3] = [
    Riddle {
        asks: "\"Speak and I am gone. Keep me and I am golden.\"",
        offers: &[("A SECRET", 0), ("SILENCE", 1), ("A CROWN", 2)],
        right: 1,
        means: &[(Who::Mask, "Silence. One golden thing is found. Two remain.")],
    },
    Riddle {
        asks: "\"I cost no coin, yet each day I turn every roof to gold.\"",
        offers: &[("DAWN", 0), ("FIRE", 1), ("HARVEST", 2)],
        right: 0,
        means: &[(Who::Mask, "Dawn. Two golden things are found. One remains.")],
    },
    Riddle {
        asks: "\"Share me and I grow. Lose me and no coin buys me back.\"",
        offers: &[("TREASURE", 0), ("FAME", 1), ("FRIENDSHIP", 2)],
        right: 2,
        means: &[(Who::Mask, "Friendship. All three are found. Come to the Golden Gate, west of town.")],
    },
];

const GREETING: &[Line] = &[
    (Who::Mask, "I am The Golden Mask. Find what is golden."),
    (Who::Mask, "Three places. Three riddles. Follow the arrow. Algorithm Trolls hold the way."),
];

/// What a counter with the Golden Mask behind it is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Counter {
    /// In town, about the arrow.
    #[default]
    Town,
    Riddle,
}

/// What goes on at the riddle's place; none of it is saved.
#[derive(Default)]
pub struct Hunt {
    woken: bool,
    fallen: bool,
    /// The riddle was put, and the hero has not walked away since.
    asked: bool,
    pub counter: Counter,
}

/// A place in a room with space to stand all round it, looking outwards from `from`.
fn open_place(map: &Map, room: usize, from: Vec2) -> Vec2 {
    let mid = map.rooms[room].mid + from;
    let clear = |p: Vec2| {
        map.free(p) > 70.0 && map.free(p + vec2(0.0, 60.0)) > 50.0
            && map.shrines.iter().chain(&map.vaults).chain(&map.stones).chain(&map.altars).all(|q| q.distance(p) > 170.0)
    };
    (0..13)
        .flat_map(|ring| (0..16).map(move |k| {
            let a = TAU * k as f32 / 16.0;
            vec2(a.cos(), a.sin()) * 32.0 * ring as f32
        }))
        .map(|off| mid + off)
        .find(|&p| map.room_at(p) == room && clear(p))
        .unwrap_or(mid)
}

/// Where riddle number `n`, from 0, waits.
pub fn riddle_place(map: &Map, n: usize) -> Vec2 {
    let room = map.room_at(map.stones[PLACES[n.min(2)]]);
    open_place(map, room, vec2(0.0, 130.0))
}

/// Stands the quest's gates: the Golden Gate while it is sought, and the Companion's Gate ever after.
pub fn raise_gates(map: &mut Map, story: &Story) {
    map.portals.retain(|p| p.1 != Door::Golden);
    if story.golden == GATE {
        let at = open_place(map, WEST_ROOM, Vec2::ZERO);
        map.portals.push((at, Door::Golden));
    } else if story.golden >= GRANTED && !map.portals.iter().any(|p| p.1 == Door::Companions) {
        let town = map.rooms[WEST_ROOM + 1].mid;
        map.portals.push((town + COMPANIONS, Door::Companions));
    }
}

/// The words of the scene at the Golden Gate.
pub const SCENE: [&str; 3] = [
    "THE GOLDEN MASK: Silence. Dawn. Friendship. You have found what is golden.",
    "THE GOLDEN MASK: You have been granted access to the Companion's Gate, in town.",
    "THE GOLDEN MASK: Walk through it to play with others, up to four of you. Co-op. Battle Royale. Versus.",
];

impl Game {
    /// Which riddle the hero is after, from 0.
    fn riddle(&self) -> Option<usize> {
        (1..GATE).contains(&self.story.golden).then(|| usize::from(self.story.golden) - 1)
    }

    /// Whether the arrow and the task belong to the Golden Mask just now.
    pub fn golden_road(&self) -> bool {
        (1..DONE).contains(&self.story.golden) && !self.story.golden_aside
    }

    pub fn golden_task(&self) -> String {
        match (self.riddle(), self.story.golden) {
            (Some(n), _) => format!("Find what is golden: riddle {} of 3", n + 1),
            (_, GATE) => "Go to the Golden Gate, west of town".to_owned(),
            _ => "Enter the Companion's Gate, in town".to_owned(),
        }
    }

    pub fn golden_goal(&self) -> Option<Vec2> {
        let gate = |d: Door| self.map.portals.iter().find(|p| p.1 == d).map(|p| p.0 + vec2(0.0, 60.0));
        match self.riddle() {
            // No arrow is wanted with his trolls all round.
            Some(_) if self.hunt.woken && !self.hunt.fallen => None,
            Some(n) => Some(riddle_place(&self.map, n)),
            None if self.story.golden == GATE => gate(Door::Golden),
            None => gate(Door::Companions),
        }
    }

    /// The share of lesser monsters that are Algorithm Trolls here and now.
    pub fn trolls(&self) -> f32 {
        if self.story.golden >= GRANTED {
            EVER_AFTER
        } else if self.riddle().is_some() && self.place == Place::Reach {
            ON_THE_WAY
        } else {
            0.0
        }
    }

    /// The hero has walked up to the Golden Mask in town.
    pub fn meet_mask(&mut self) {
        if self.story.golden == 0 {
            self.story.golden = 1;
            self.story.golden_aside = false;
            self.save_wanted = true;
            self.sfx.push(Sfx::Quest);
            self.populate_anew();
            self.open_talk(GREETING, false);
        } else {
            self.ask(Counter::Town);
        }
    }

    fn ask(&mut self, counter: Counter) {
        self.hunt.counter = counter;
        self.shop = Some(Shop { who: Who::Mask, age: 0.0, said: String::new() });
        self.player.move_target = None;
        self.player.vel = Vec2::ZERO;
    }

    /// What the Golden Mask says over his counter, and what may be answered.
    pub fn mask_wares(&self) -> (&'static str, &'static [(&'static str, usize)]) {
        match (self.hunt.counter, self.riddle()) {
            (Counter::Riddle, Some(n)) => (RIDDLES[n].asks, RIDDLES[n].offers),
            _ if self.story.golden >= DONE => ("You found what is golden. The Companion's Gate stands open.", &[]),
            _ if self.story.golden_aside => ("Find what is golden.", &[("FOLLOW MY ARROW", 0)]),
            _ => ("Find what is golden.", &[("SET MY ARROW ASIDE FOR NOW", 0)]),
        }
    }

    /// The hero has chosen one of them.
    pub fn answer_mask(&mut self, choice: usize) {
        let said = match (self.hunt.counter, self.riddle()) {
            (Counter::Riddle, Some(n)) if choice == RIDDLES[n].right => {
                self.shop = None;
                self.riddle_solved(n);
                return;
            }
            (Counter::Riddle, _) => {
                self.sfx.push(Sfx::Click);
                "That is not golden. Look again."
            }
            _ => {
                self.story.golden_aside = !self.story.golden_aside;
                self.save_wanted = true;
                self.sfx.push(Sfx::Click);
                self.shop = None;
                return;
            }
        };
        if let Some(shop) = &mut self.shop {
            shop.said = said.to_owned();
        }
    }

    fn riddle_solved(&mut self, n: usize) {
        let at = riddle_place(&self.map, n);
        self.story.golden += 1;
        (self.hunt.woken, self.hunt.fallen, self.hunt.asked) = (false, false, false);
        self.save_wanted = true;
        self.effects.push(Effect::new(Shape::Pillar, at, GOLD));
        self.effects.push(Effect::new(Shape::Nova { radius: 260.0 }, at, GOLD));
        self.sfx.push(Sfx::Legendary);
        self.banner = format!("RIDDLE {} OF 3 UNLOCKED", n + 1);
        self.banner_timer = 3.0;
        self.pending_talk = Some((1.2, RIDDLES[n].means));
        raise_gates(&mut self.map, &self.story);
    }

    /// The keepers of a riddle, and the riddle once they have fallen.
    pub fn update_gold(&mut self, at: Vec2) {
        let Some(n) = self.riddle() else { return };
        let place = riddle_place(&self.map, n);
        let far = at.distance(place);
        if !self.hunt.woken {
            if far < WAKES {
                self.wake_keepers(place);
            }
        } else if !self.hunt.fallen {
            if !self.enemies.iter().any(|e| e.pack == KEEPERS) {
                self.hunt.fallen = true;
                self.banner = "THE WAY IS CLEAR - READ THE RIDDLE".to_owned();
                self.banner_timer = 3.0;
                self.sfx.push(Sfx::Quest);
            }
        } else if far > READS * 1.6 {
            self.hunt.asked = false;
        } else if far < READS && !self.hunt.asked && self.talk.is_none() && self.shop.is_none() {
            self.hunt.asked = true;
            self.ask(Counter::Riddle);
        }
    }

    fn wake_keepers(&mut self, place: Vec2) {
        self.hunt.woken = true;
        for k in 0..7 {
            let a = TAU * k as f32 / 7.0;
            let spot = self.map.trace(place, place + vec2(a.cos() * 230.0, a.sin() * 180.0), 18.0);
            let i = self.spawn_at(spot, false, k == 0, KEEPERS);
            make_troll(&mut self.enemies[i]);
            self.effects.push(Effect::new(Shape::Pillar, spot, GOLD));
        }
        self.banner = "ALGORITHM TROLLS!".to_owned();
        self.banner_timer = 2.0;
        self.sfx.push(Sfx::Roar);
        self.feel.quake(8.0);
    }

    /// Standing in one of the quest's gates. Returns whether `door` was one.
    pub fn golden_gates(&mut self, door: Door, before: f32) -> bool {
        let through = before < crate::realm::GATE_HOLD && self.at_gate >= crate::realm::GATE_HOLD;
        match door {
            Door::Golden if through && self.story.golden == GATE => {
                self.story.golden = GRANTED;
                self.save_wanted = true;
                raise_gates(&mut self.map, &self.story);
                let gate = self.map.rooms[WEST_ROOM + 1].mid + COMPANIONS;
                self.props.retain(|p| p.pos.distance(gate) > 150.0);
                self.sfx.push(Sfx::Gate);
                // The page plays the film of it; elsewhere it is told in still pictures.
                if crate::phone::HAS_FILMS {
                    crate::phone::film("08_golden_mask_grants", "");
                } else {
                    self.pending_cut = Some((0.0, Cut::GoldenGate));
                }
                self.banner = "THE COMPANION'S GATE IS OPEN IN TOWN".to_owned();
                self.banner_timer = 6.0;
            }
            // Into the lobby, and from there through the gate of a mode, or home.
            Door::Companions if through => {
                if self.story.golden != DONE {
                    self.story.golden = DONE;
                    self.save_wanted = true;
                }
                self.diving = Some(Door::Companions);
                self.quest.depart = Some(crate::rift::LEAVE);
                self.sfx.push(Sfx::Gate);
            }
            // From town to the first map behind it, and from there home.
            // Shut until the fifth level is won; those already behind it can always leave.
            Door::Oblivion if self.place == Place::Reach && !self.story.open(door) => return false,
            Door::Oblivion if through => {
                self.diving = (self.place == Place::Reach).then_some(Door::Region(crate::map::lands::WORLD));
                self.quest.depart = Some(crate::rift::LEAVE);
                self.sfx.push(Sfx::Gate);
            }
            Door::Region(_) if through => {
                self.diving = Some(door);
                self.quest.depart = Some(crate::rift::LEAVE);
                self.sfx.push(Sfx::Gate);
            }
            Door::Match(mode) if through => {
                self.sfx.push(Sfx::Gate);
                if crate::phone::HAS_NET {
                    self.go_online(mode);
                } else {
                    self.banner = "ONLINE PLAY IS IN THE BROWSER AND THE ANDROID APP".to_owned();
                    self.banner_timer = 4.0;
                }
            }
            Door::Home if through => {
                self.quest.depart = Some(crate::rift::LEAVE);
                self.sfx.push(Sfx::Gate);
            }
            Door::Golden | Door::Companions | Door::Region(_) | Door::Oblivion | Door::Match(_) | Door::Home => {}
            _ => return false,
        }
        true
    }
}

/// Turns a monster just set down into an Algorithm Troll: slower than most, and heavier.
pub fn make_troll(e: &mut Enemy) {
    e.kind = Foe::Troll;
    e.gait.solid = true;
    e.speed *= 0.85;
    // They wear their own dirt, not the colours of the land.
    e.tint = if e.elite { e.tint } else { WHITE };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Flow;
    use crate::player::Class;

    fn clear(g: &mut Game) {
        (g.talk, g.shop, g.pending_talk, g.pending_cut) = (None, None, None, None);
    }

    /// Stands the hero somewhere for a while, without the rest of a frame, which wants a window.
    fn stand(g: &mut Game, at: Vec2, frames: usize) {
        for _ in 0..frames {
            g.player.pos = at;
            g.update_tale(1.0 / 30.0);
        }
    }

    #[test]
    fn the_quest_runs_from_the_golden_mask_to_the_companions_gate() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        let gates = |g: &Game| g.map.portals.iter().filter(|p| matches!(p.1, Door::Golden | Door::Companions)).map(|p| p.1).collect::<Vec<_>>();
        assert!(gates(&g).is_empty() && g.trolls() == 0.0);
        g.meet_mask();
        assert!(g.golden_road() && g.talk.is_some() && g.enemies.iter().any(|e| e.kind == Foe::Troll), "trolls on the way");
        for n in 0..3 {
            clear(&mut g);
            let place = riddle_place(&g.map, n);
            assert_eq!(g.golden_goal(), Some(place), "the arrow leads there");
            stand(&mut g, place, 2);
            let keepers = g.enemies.iter().filter(|e| e.pack == KEEPERS);
            assert!(keepers.clone().count() == 7 && keepers.clone().all(|e| e.kind == Foe::Troll));
            assert!(g.shop.is_none(), "no riddle while they stand");
            g.enemies.retain(|e| e.pack != KEEPERS);
            stand(&mut g, place, 3);
            assert!(g.shop.as_ref().is_some_and(|s| s.who == Who::Mask), "then the riddle");
            g.answer_mask((RIDDLES[n].right + 1) % 3);
            assert!(g.shop.is_some() && g.riddle() == Some(n), "a wrong answer opens nothing");
            g.answer_mask(RIDDLES[n].right);
            assert!(g.shop.is_none());
        }
        assert_eq!(gates(&g), [Door::Golden]);
        clear(&mut g);
        let gate = g.golden_goal().expect("the arrow leads to it");
        assert!(gate.x < g.map.rooms[WEST_ROOM + 1].mid.x, "west of town");
        stand(&mut g, gate, 40);
        assert!(g.pending_cut.is_some_and(|c| c.1 == Cut::GoldenGate));
        assert_eq!(gates(&g), [Door::Companions]);
        // It is still there when the hero comes back, and trolls may be met anywhere from now on.
        g.enter_reach(None);
        clear(&mut g);
        assert!(gates(&g) == [Door::Companions] && g.trolls() == EVER_AFTER);
        let gate = g.golden_goal().expect("the arrow leads to town");
        stand(&mut g, gate, 40);
        assert!(g.quest.depart.is_some() && !g.golden_road());
        while g.departing(0.1) {}
        assert_eq!(g.place, Place::Rift(Door::Companions), "it opens on the lobby");
        assert!(g.enemies.is_empty() && g.map.portals.len() == 5);
        let gate = |g: &Game, d: Door| g.map.portals.iter().find(|p| p.1 == d).expect("the lobby has it").0 + vec2(0.0, 44.0);
        for mode in crate::online::Mode::ALL {
            let at = gate(&g, Door::Match(mode));
            g.banner.clear();
            stand(&mut g, at, 40);
            assert!(crate::phone::HAS_NET || g.banner.starts_with("ONLINE PLAY"), "{mode:?}");
            let at = g.map.start;
            stand(&mut g, at, 2);
        }
        let at = gate(&g, Door::Home);
        stand(&mut g, at, 40);
        while g.departing(0.1) {}
        assert_eq!(g.place, Place::Reach, "and leads home");
        g.enter_rift(Door::Deep);
        let trolls = (0..600).filter(|_| { let i = g.spawn_at(g.map.start, false, false, 0); g.enemies[i].kind == Foe::Troll }).count();
        assert!((15..100).contains(&trolls), "{trolls} trolls among 600");
    }

    #[test]
    fn every_place_of_the_quest_can_be_walked_to_in_any_land() {
        for seed in 0..12u64 {
            let mut m = Map::world(seed * 977 + 5);
            let mut flow = Flow::default();
            m.lead(&mut flow, m.start);
            let town = m.rooms[WEST_ROOM + 1].mid;
            for p in (0..3).map(|n| riddle_place(&m, n)).chain([town + STAND + vec2(0.0, 60.0), town + COMPANIONS + vec2(0.0, 44.0)]) {
                assert!(m.free(p) > 20.0 && m.trek(&flow, p).is_some(), "land {seed}: {p:?}");
            }
            raise_gates(&mut m, &Story { golden: GATE, ..Default::default() });
            let gate = m.portals.iter().find(|p| p.1 == Door::Golden).expect("it stands").0;
            assert!(m.room_at(gate) == WEST_ROOM && m.free(gate + vec2(0.0, 44.0)) > 20.0 && m.trek(&flow, gate).is_some());
        }
    }
}
