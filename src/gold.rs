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
pub const GRANTED: u8 = 5;
const DONE: u8 = 6;

/// The trolls that hold a riddle's place.
pub const KEEPERS: usize = GUARDS * 4;
/// How near the hero comes before they wake, and before the riddle is put.
pub const WAKES: f32 = 150.0;
pub const READS: f32 = 95.0;
/// How long his light takes to reach the arrow, and from how far away it still does.
const COMES: f32 = 0.9;
const SIGHT: f32 = 700.0;
/// The colour of his arrow, and of the tale's.
pub const ARROW: Color = Color::new(1.0, 0.82, 0.30, 1.0);
/// The share of lesser monsters that are trolls: on the way to the riddles, and anywhere afterwards.
const ON_THE_WAY: f32 = 0.40;
const EVER_AFTER: f32 = 0.08;

/// Where the Golden Mask stands, and the gate he opens, from the middle of the town.
pub const STAND: Vec2 = Vec2::new(600.0, -480.0);
pub const COMPANIONS: Vec2 = Vec2::new(-900.0, 430.0);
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

/// What he will always do, wherever he stands.
const HINT: (&str, usize) = ("GIVE ME A HINT", 9);
const GREETING: &[Line] = &[
    (Who::Mask, "I am The Golden Mask. Find what is golden."),
    (Who::Mask, "Three places. Three riddles. Follow the arrow. Algorithm Trolls hold the way."),
];

/// What is said when an answer was wrong.
const OVER: &[Line] = &[(Who::Mask, "That is not golden. The quest begins again. Return to me in Lastlight.")];
/// What stands by every riddle.
pub const ONE_ANSWER: &str = "You have one answer. A wrong one, and you begin again.";

/// What a counter with the Golden Mask behind it is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Counter {
    /// In town, about the arrow and his side quests.
    #[default]
    Town,
    Riddle,
}

/// His light on its way to the golden arrow.
#[derive(Clone, Copy)]
struct Gift {
    from: Vec2,
    /// How high above the floor there it begins.
    high: f32,
    age: f32,
    /// Whether he has just given the arrow, rather than the hero having come back into his light.
    given: bool,
}

/// How that light looks just now: how much of the way it has come, and how bright it is.
pub struct Shine {
    pub from: Vec2,
    pub high: f32,
    pub far: f32,
    pub k: f32,
}

/// What goes on at the riddle's place; none of it is saved.
#[derive(Default)]
pub struct Hunt {
    woken: bool,
    fallen: bool,
    /// The riddle was put, and the hero has not walked away since.
    asked: bool,
    pub counter: Counter,
    gift: Option<Gift>,
    /// The side quest in hand.
    /// How many hints he has given since this place was entered.
    pub hints: usize,
    pub job: crate::errands::Job,
}

/// A place in a room with space to stand all round it, looking outwards from `from`.
pub fn open_place(map: &Map, room: usize, from: Vec2) -> Vec2 {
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

/// Where El Figre stands in town, from its middle, in front of the Star Rift.
pub const FIGRE: Vec2 = Vec2::new(90.0, -430.0);

/// Stands the quest's gates. The Golden Gate waits west of town while it is sought. Ever after it stands in town where
/// the Golden Mask stood, and leads to the lobby, where he is now; and the Companion's Gate opens on its own maps.
pub fn raise_gates(map: &mut Map, story: &Story) {
    map.regate(|map| stand_gates(map, story));
}

/// As `raise_gates`, before the floor has been told of them.
pub fn stand_gates(map: &mut Map, story: &Story) {
    map.portals.retain(|p| p.1 != Door::Golden);
    // El Figre stands by the Star Rift from the time the Golden Gate has been entered.
    if story.golden >= GRANTED && !map.who.contains(&Who::Figre) {
        map.who.push(Who::Figre);
        map.folk.push(map.rooms[WEST_ROOM + 1].mid + FIGRE);
    }
    if story.golden == GATE {
        let at = open_place(map, WEST_ROOM, Vec2::ZERO);
        map.portals.push((at, Door::Golden));
    } else if story.golden >= GRANTED {
        let town = map.rooms[WEST_ROOM + 1].mid;
        map.portals.push((town + STAND, Door::Golden));
        if !map.portals.iter().any(|p| p.1 == Door::Companions) {
            map.portals.push((town + COMPANIONS, Door::Companions));
        }
        if let Some(i) = map.who.iter().position(|&w| w == Who::Mask) {
            map.who.remove(i);
            map.folk.remove(i);
        }
    }
}

/// The words of the scene at the Golden Gate.
pub const SCENE: [&str; 3] = [
    "THE GOLDEN MASK: Silence. Dawn. Friendship. You have found what is golden.",
    "THE GOLDEN MASK: The Golden Gate opens on the lobby. You will find me there.",
    "THE GOLDEN MASK: Play with others there, up to four of you. Co-op. Battle Royale. Versus.",
];

impl Game {
    /// Which riddle the hero is after, from 0.
    fn riddle(&self) -> Option<usize> {
        (1..GATE).contains(&self.story.golden).then(|| usize::from(self.story.golden) - 1)
    }

    /// Where the riddle in hand stands in the open world.
    pub fn riddle_stands(&self) -> Option<Vec2> {
        self.riddle().filter(|_| self.place == Place::Reach).map(|n| riddle_place(&self.map, n))
    }

    /// Whether the arrow and the task belong to the Golden Mask just now.
    pub fn golden_road(&self) -> bool {
        (self.story.golden_again || (1..DONE).contains(&self.story.golden)) && !self.story.golden_aside
    }

    /// Where he stands, on a map that has him.
    pub fn mask_stands(&self) -> Option<Vec2> {
        self.map.who.iter().position(|&w| w == Who::Mask).map(|i| self.map.folk[i])
    }

    /// Whether the arrow at the hero's feet is his.
    pub fn golden_arrow(&self) -> bool {
        self.guide.is_some() && if self.place == Place::Reach { self.golden_road() } else { self.on_errand() }
    }

    /// The golden arrow is given, or given anew: his light goes out to it.
    pub fn give_arrow(&mut self, from: Vec2, high: f32) {
        self.hunt.gift = Some(Gift { from, high, age: 0.0, given: true });
        self.flow_rest = 0.0;
    }

    /// Keeps his light on the arrow for as long as the hero can see where it comes from.
    pub fn light_arrow(&mut self, at: Vec2, dt: f32) {
        if !(if self.place == Place::Reach { self.golden_road() } else { self.on_errand() }) {
            self.hunt.gift = None;
            return;
        }
        let Some(g) = &mut self.hunt.gift else {
            if let Some(from) = self.mask_stands().filter(|p| p.distance(at) < SIGHT * 0.6) {
                self.hunt.gift = Some(Gift { from, high: 62.0, age: 0.0, given: false });
            }
            return;
        };
        let before = g.age;
        g.age += dt;
        if g.given && before < COMES && g.age >= COMES {
            self.sfx.push(Sfx::Bless);
        }
        if g.from.distance(at) > SIGHT {
            self.hunt.gift = None;
        }
    }

    /// His light on the arrow, if it is on its way or there.
    pub fn gift(&self) -> Option<Shine> {
        let g = self.hunt.gift.filter(|_| self.golden_arrow())?;
        let near = ((SIGHT - g.from.distance(self.player.pos)) / 180.0).clamp(0.0, 1.0);
        // Brightest when it is given, and afterwards a quieter stream.
        let k = if g.given { 0.6 + 0.4 * ((8.0 - g.age) / 2.0).clamp(0.0, 1.0) } else { 0.6 };
        let u = (g.age / COMES).min(1.0);
        Some(Shine { from: g.from, high: g.high, far: u * u * (3.0 - 2.0 * u), k: k * near })
    }

    /// How brightly his aura burns: it flares up when he gives.
    pub fn flare(&self) -> f32 {
        1.0 + self.hunt.gift.filter(|g| g.given).map_or(0.0, |g| 0.75 * (-1.4 * g.age).exp())
    }

    pub fn golden_task(&self) -> String {
        match (self.riddle(), self.story.golden) {
            _ if self.story.golden_again => "Return to The Golden Mask, in Lastlight, and begin again".to_owned(),
            (Some(n), _) => format!("Find what is golden: riddle {} of 3", n + 1),
            (_, GATE) => "Go to the Golden Gate, west of town".to_owned(),
            _ => "Enter the Golden Gate, in town".to_owned(),
        }
    }

    pub fn golden_goal(&self) -> Option<Vec2> {
        let gate = |d: Door| self.map.portals.iter().find(|p| p.1 == d).map(|p| p.0 + vec2(0.0, 60.0));
        match self.riddle() {
            // No arrow is wanted with his trolls all round.
            Some(_) if self.hunt.woken && !self.hunt.fallen => None,
            Some(n) => Some(riddle_place(&self.map, n)),
            None if self.story.golden_again => self.mask_stands(),
            None => gate(Door::Golden),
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

    /// The first time in the lobby, his words about it are heard.
    pub fn first_in_lobby(&mut self) {
        if self.story.golden != GRANTED {
            return;
        }
        self.story.golden = DONE;
        self.save_wanted = true;
        // The page plays the film of it; elsewhere it is told in still pictures.
        if crate::phone::HAS_FILMS {
            crate::phone::film("08_golden_mask_grants", "");
        } else {
            self.pending_cut = Some((0.0, Cut::GoldenGate));
        }
    }

    /// The hero has walked up to the Golden Mask, in town or in the lobby.
    pub fn meet_mask(&mut self) {
        if self.story.golden == 0 {
            self.story.golden = 1;
            self.story.golden_aside = false;
            self.story.golden_again = false;
            self.save_wanted = true;
            self.sfx.push(Sfx::Quest);
            self.populate_anew();
            self.open_talk(GREETING, false);
            if let Some(from) = self.mask_stands() {
                self.give_arrow(from, 62.0);
            }
        } else {
            self.ask(Counter::Town);
        }
    }

    pub fn ask(&mut self, counter: Counter) {
        self.hunt.counter = counter;
        self.shop = Some(Shop { who: Who::Mask, age: 0.0, said: String::new() });
        self.player.move_target = None;
        self.player.vel = Vec2::ZERO;
    }

    /// What the Golden Mask says over his counter, and what may be answered.
    pub fn mask_wares(&self) -> (&'static str, &'static [(&'static str, usize)]) {
        match (self.hunt.counter, self.riddle()) {
            _ if self.on_errand() => self.errand_riddle().unwrap_or(("", &[])),
            (Counter::Riddle, Some(n)) => (RIDDLES[n].asks, RIDDLES[n].offers),
            _ if self.errands_open() => (self.errand_says(), &[("SEND ME THERE", 1), HINT]),
            _ if self.errands_done() => ("Every golden thing is found.", &[HINT]),
            _ if self.story.golden >= DONE => ("You found what is golden. Win five levels of the Rift, and I will send you further.", &[HINT]),
            _ if self.story.golden_aside => ("Find what is golden.", &[("FOLLOW MY ARROW", 0), HINT]),
            _ => ("Find what is golden.", &[("SET MY ARROW ASIDE FOR NOW", 0), HINT]),
        }
    }

    /// The hero has chosen one of them.
    pub fn answer_mask(&mut self, choice: usize) {
        self.shop = None;
        match (self.hunt.counter, self.riddle()) {
            _ if self.on_errand() => self.answer_errand(choice),
            (Counter::Riddle, Some(n)) if choice == RIDDLES[n].right => self.riddle_solved(n),
            (Counter::Riddle, _) => self.begin_again(),
            _ if choice == HINT.1 => self.give_hint(),
            _ if self.errands_open() => self.take_errand(),
            _ => {
                self.story.golden_aside = !self.story.golden_aside;
                self.save_wanted = true;
                self.sfx.push(Sfx::Click);
                if let (false, Some(from)) = (self.story.golden_aside, self.mask_stands()) {
                    self.give_arrow(from, 62.0);
                }
            }
        }
    }

    /// A wrong answer: every riddle is still to be found, and first the Golden Mask himself.
    fn begin_again(&mut self) {
        self.story.golden = 0;
        self.story.golden_again = true;
        self.story.golden_aside = false;
        self.hunt = Hunt::default();
        self.save_wanted = true;
        self.banner = "WRONG - THE GOLDEN QUEST BEGINS AGAIN".to_owned();
        self.banner_timer = 4.0;
        self.sfx.push(Sfx::Roar);
        self.feel.quake(9.0);
        self.pending_talk = Some((1.2, OVER));
        self.flow_rest = 0.0;
        raise_gates(&mut self.map, &self.story);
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
        // From here his light shows the way on.
        self.give_arrow(at, 40.0);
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
            // To the lobby, from west of town the first time and from the town itself ever after. A side quest's own
            // golden gate leads there as well, to where the Golden Mask stands.
            Door::Golden if through && (self.story.golden >= GATE || self.on_the_road()) => {
                if self.on_the_road() {
                    self.hunt.job.homeward = true;
                } else if self.story.golden == GATE {
                    self.story.golden = GRANTED;
                    self.save_wanted = true;
                }
                self.diving = Some(Door::Companions);
                self.quest.depart = Some(crate::rift::LEAVE);
                self.sfx.push(Sfx::Gate);
            }
            // To the first of its five maps.
            Door::Companions if through => {
                self.diving = Some(Door::Region(0));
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
            // The next map stays sealed until this one's halls are clear and its Guardian down, once and for all.
            Door::Region(next) if through && self.map.region().is_some_and(|n| next > n && self.quest.open.is_none() && self.story.roads & (1 << n) == 0) => {
                self.banner = "SEALED - CLEAR THE HALLS AND SLAY THE GUARDIAN".to_owned();
                self.banner_timer = 3.0;
            }
            Door::Region(_) if through => {
                self.diving = Some(door);
                self.quest.depart = Some(crate::rift::LEAVE);
                self.sfx.push(Sfx::Gate);
            }
            // Out of the picture altogether, or as far as this device can go.
            Door::Between if through => {
                self.sfx.push(Sfx::Gate);
                self.over_to = crate::sites::Site::from_3d(usize::from(self.story.plane) % 6 + 1);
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
            Door::Golden | Door::Companions | Door::Region(_) | Door::Oblivion | Door::Between | Door::Match(_) | Door::Home => {}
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
    fn the_quest_runs_from_the_golden_mask_to_the_lobby() {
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
            g.answer_mask(RIDDLES[n].right);
            assert!(g.shop.is_none() && g.story.golden == n as u8 + 2);
        }
        assert_eq!(gates(&g), [Door::Golden]);
        clear(&mut g);
        let gate = g.golden_goal().expect("the arrow leads to it");
        assert!(gate.x < g.map.rooms[WEST_ROOM + 1].mid.x, "west of town");
        stand(&mut g, gate, 40);
        assert!(g.quest.depart.is_some());
        while g.departing(0.1) {}
        assert_eq!(g.place, Place::Rift(Door::Companions), "it opens on the lobby");
        g.update_tale(1.0 / 30.0);
        assert!(g.pending_cut.is_some_and(|c| c.1 == Cut::GoldenGate) && !g.golden_road());
        let him = g.mask_stands().expect("he is there again");
        stand(&mut g, him + vec2(0.0, 80.0), 2);
        assert!(g.shop.as_ref().is_some_and(|s| s.who == Who::Mask), "and speaks");
        g.shop = None;
        // Both gates stand in town ever after, he is gone from there, and trolls may be met anywhere from now on.
        g.enter_reach(None);
        clear(&mut g);
        assert!(gates(&g) == [Door::Golden, Door::Companions] && g.trolls() == EVER_AFTER && g.mask_stands().is_none());
        let gate = |g: &Game, d: Door| g.map.portals.iter().find(|p| p.1 == d).expect("it stands").0 + vec2(0.0, 44.0);
        let at = gate(&g, Door::Companions);
        stand(&mut g, at, 40);
        while g.departing(0.1) {}
        assert_eq!(g.place, Place::Rift(Door::Region(0)), "the Companion's Gate leads to its maps");
        g.enter_reach(None);
        clear(&mut g);
        let at = gate(&g, Door::Golden);
        stand(&mut g, at, 40);
        while g.departing(0.1) {}
        assert_eq!(g.place, Place::Rift(Door::Companions));
        assert!(g.enemies.is_empty() && g.map.portals.len() == 5);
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
        assert!(g.place == Place::Reach && g.player.pos.distance(gate(&g, Door::Golden)) < 200.0, "and leads home");
        g.enter_rift(Door::Deep);
        let trolls = (0..600).filter(|_| { let i = g.spawn_at(g.map.start, false, false, 0); g.enemies[i].kind == Foe::Troll }).count();
        assert!((15..100).contains(&trolls), "{trolls} trolls among 600");
    }

    #[test]
    fn one_wrong_answer_and_the_quest_begins_again() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        g.meet_mask();
        clear(&mut g);
        for (n, right) in [(0, true), (1, false)] {
            let place = riddle_place(&g.map, n);
            stand(&mut g, place, 2);
            g.enemies.retain(|e| e.pack != KEEPERS);
            stand(&mut g, place, 3);
            assert!(g.shop.is_some());
            g.answer_mask(if right { RIDDLES[n].right } else { (RIDDLES[n].right + 1) % 3 });
            assert!(g.shop.is_none());
            clear(&mut g);
        }
        assert!(g.story.golden == 0 && g.story.golden_again && g.golden_road(), "not one riddle is left solved");
        assert_eq!(g.golden_goal(), g.mask_stands(), "the arrow leads back to him");
        assert!(g.golden_task().contains("begin again"));
        g.meet_mask();
        assert!(g.story.golden == 1 && !g.story.golden_again && g.talk.is_some());
        assert_eq!(g.golden_goal(), Some(riddle_place(&g.map, 0)), "and from him to the first of them");
    }

    #[test]
    fn his_light_goes_to_the_arrow_and_stays_while_he_is_near() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        g.guide = Some((vec2(1.0, 0.0), GOLD));
        assert!(g.gift().is_none() && !g.golden_arrow());
        g.meet_mask();
        clear(&mut g);
        let him = g.mask_stands().expect("he stands in town");
        assert!(g.gift().is_some_and(|s| s.far < 0.05) && g.flare() > 1.6);
        stand(&mut g, him + vec2(0.0, 90.0), 45);
        assert!(g.gift().is_some_and(|s| s.far > 0.99 && s.k > 0.9), "it has come to the arrow");
        stand(&mut g, him + vec2(0.0, 90.0), 300);
        assert!(g.gift().is_some_and(|s| (0.5..0.7).contains(&s.k)) && g.flare() < 1.05, "and grows quieter");
        g.light_arrow(him + vec2(900.0, 0.0), 0.1);
        assert!(g.gift().is_none(), "far away it is gone");
        g.light_arrow(him + vec2(200.0, 0.0), 0.1);
        assert!(g.gift().is_some(), "and there again near him");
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
