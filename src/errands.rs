//! The Golden Mask's side quests. Once his Golden Gate and the Companion's Gate stand open and five levels are
//! won, he sends the hero to each of the ten maps behind the two gates, with one thing to do there.

use macroquad::prelude::*;

use crate::actors::{Scenery, Stage};
use crate::art::{alpha, decal, fire, glow, mix, smoke, stamp, unit, Art, GOLD};
use crate::art::{DISC, RAYS, RING, SHADE, SHAFT, SPARK, STAR};
use crate::dungeon::{Lights, View};
use crate::enemy::GUARDS;
use crate::fx::{Effect, Shape};
use crate::game::{Game, TAU};
use crate::gold::{make_troll, open_place, Counter, GRANTED, READS, WAKES};
use crate::loot::Rarity;
use crate::map::lands::{DROWNED, PINES, SALTWATCH};
use crate::map::{Flow, Role};
use crate::rift::LEAVE;
use crate::sound::Sfx;
use crate::story::{Door, Place, Who};

/// Whoever comes to one of a side quest's places; one band to each place.
const BANDS: usize = GUARDS * 5;
/// How wide the golden ring is, how near a fire is lit from and how long that takes.
const RING_WIDE: f32 = 190.0;
const KINDLES: f32 = 92.0;
const KINDLING: f32 = 1.3;

/// What is to be done.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Task {
    /// Golden coins, one to a hall.
    Coins(usize),
    /// Bands of Algorithm Trolls, each holding a hall.
    Trolls(usize),
    /// A riddle that Algorithm Trolls hold. One answer.
    Riddle(usize),
    /// Golden fires that have gone out. Whoever wakes one must first beat what comes for its light.
    Fires(usize),
    /// A golden ring to hold against so many waves.
    Ring(usize),
    /// The map's own Guardian.
    Guardian,
}

impl Task {
    fn places(self) -> usize {
        match self {
            Task::Coins(n) | Task::Trolls(n) | Task::Fires(n) => n,
            Task::Riddle(_) | Task::Ring(_) => 1,
            Task::Guardian => 0,
        }
    }
}

struct Errand {
    region: u8,
    task: Task,
    says: &'static str,
    /// What the map goes by on a second visit, and the colour of the light over it then. `None` on a
    /// land of the quest's own.
    again: Option<(&'static str, [f32; 3])>,
}

/// How many of his side quests there are.
pub const COUNT: u32 = 6;
const ERRANDS: [Errand; COUNT as usize] = [
    Errand { region: 0, task: Task::Coins(6), says: "Golden Quest 1 of 6. Six golden coins lie about the ruined village. Find them all.", again: Some(("The Gilded Ruins", [1.00, 0.72, 0.20])) },
    Errand { region: 2, task: Task::Riddle(0), says: "Golden Quest 2 of 6. A riddle waits by the church in the lake. You will have one answer.", again: Some(("The Chapel of Still Water", [0.20, 0.75, 0.70])) },
    Errand { region: 4, task: Task::Guardian, says: "Golden Quest 3 of 6. A Guardian stands at the broken altar. Clear the halls, then put it down.", again: Some(("The Altar of Broken Oaths", [0.80, 0.18, 0.22])) },
    Errand { region: 6, task: Task::Coins(8), says: "Golden Quest 4 of 6. Eight golden coins lie below the horned circle. Find them all.", again: Some(("The Horned Hollow", [0.42, 0.62, 0.20])) },
    Errand { region: 8, task: Task::Fires(4), says: "Golden Quest 5 of 6. Four golden fires went out under the skull cliff. Light them all.", again: Some(("Skullfire Reach", [0.95, 0.42, 0.10])) },
    Errand { region: PINES, task: Task::Coins(8), says: "Golden Quest 6 of 6. Eight golden coins are lost among the Whispering Pines. Find them all.", again: None },
];

/// Where Dea O'Duble stands: north-east of the circle, a little before the Oblivion Gate.
pub const DEA: Vec2 = Vec2::new(830.0, -190.0);
/// How many storm quests he has, and what they are.
pub const STORMS: u32 = 4;
const STORM_QUESTS: [Errand; STORMS as usize] = [
    Errand { region: 1, task: Task::Trolls(3), says: "Storm Quest 1 of 4. Three packs have fed on my lightning in the drowned towers. Put them down.", again: Some(("The Thunderdrowned Spires", [0.30, 0.34, 0.95])) },
    Errand { region: 3, task: Task::Fires(3), says: "Storm Quest 2 of 4. Three braziers by the bridges have gone cold. Wake them with my lightning. Something will come for it.", again: Some(("The Cold Brazier Crossing", [0.45, 0.70, 0.95])) },
    Errand { region: 5, task: Task::Ring(3), says: "Storm Quest 3 of 4. My lightning keeps striking one place in the burning marsh. Hold it against three waves.", again: Some(("The Stormscar Marsh", [0.62, 0.28, 0.90])) },
    Errand { region: SALTWATCH, task: Task::Fires(4), says: "Storm Quest 4 of 4. Four beacons on the Saltwatch Cliffs have gone dark. Wake them with my lightning.", again: None },
];
/// How many quests Duce The Maker has, and what they are.
pub const DUCES: u32 = 3;
const DUCE_QUESTS: [Errand; DUCES as usize] = [
    Errand { region: 7, task: Task::Ring(4), says: "Duce's Quest 1 of 3. My anvil stood by the mound of skulls. Hold the place against four waves. Eat The Dark, Bring Forth The Light.", again: Some(("The Anvil Barrows", [0.95, 0.56, 0.18])) },
    Errand { region: 9, task: Task::Guardian, says: "Duce's Quest 2 of 3. Something strong waits at the black throne. Clear the halls, then bring it down. Eat The Dark, Bring Forth The Light.", again: Some(("The Black Seat", [0.34, 0.10, 0.45])) },
    Errand { region: DROWNED, task: Task::Guardian, says: "Duce's Quest 3 of 3. A drowned king will not lie still, down in the Drowned Depths. Clear the halls, then bring him down. Eat The Dark, Bring Forth The Light.", again: None },
];
/// The orange of his forge.
pub const FORGE: Color = Color::new(1.0, 0.50, 0.16, 1.0);

/// Who sent the hero.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Giver {
    #[default]
    Mask,
    Dea,
    Duce,
}

/// The violet of his lightning.
pub const STORM: Color = Color::new(0.74, 0.46, 1.0, 1.0);

struct Riddle {
    asks: &'static str,
    offers: &'static [(&'static str, usize)],
    right: usize,
}

const RIDDLES: [Riddle; 2] = [
    Riddle { asks: "\"I lie on the lake all day and never get wet. At dusk I am gone.\"", offers: &[("A LEAF", 0), ("SUNLIGHT", 1), ("THE MOON", 2)], right: 1 },
    Riddle { asks: "\"No miner dug me. No smith forged me. Yet I am gold, and bears break doors for me.\"", offers: &[("AMBER", 0), ("A CROWN", 1), ("HONEY", 2)], right: 2 },
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Waiting,
    /// Its band is up and fighting.
    Fought,
    /// The band has fallen: a fire may be lit, a riddle read.
    Free,
    /// The riddle has been put, and the hero has not walked away since.
    Asked,
    Done,
}

/// One of the places a side quest is about.
#[derive(Clone, Copy)]
struct Spot {
    pos: Vec2,
    step: Step,
    /// Waves come so far, and how long the hero has stood by.
    waves: usize,
    held: f32,
}

/// The side quest on this floor; none of it is saved.
#[derive(Default)]
pub struct Job {
    which: Option<usize>,
    pub giver: Giver,
    spots: Vec<Spot>,
    over: bool,
    /// The hero is on the way back to whoever sent them, in the lobby.
    pub homeward: bool,
}

impl Game {
    /// Whether he has a side quest to give: both his gates open, and five levels won.
    pub fn errands_open(&self) -> bool {
        self.story.golden >= GRANTED && (self.story.fifth_defeated || self.story.fifth_rift) && !self.errands_done()
    }
    pub fn errands_done(&self) -> bool {
        usize::from(self.story.errand) >= ERRANDS.len()
    }
    /// What he says of the next one.
    pub fn errand_says(&self) -> &'static str {
        ERRANDS.get(usize::from(self.story.errand)).map_or("", |e| e.says)
    }

    /// Whether the hero is about one of his side quests on this floor, or on the way home from it.
    pub fn on_errand(&self) -> bool {
        self.hunt.job.which.is_some()
    }
    fn errand(&self) -> Option<&'static Errand> {
        self.hunt.job.which.map(|i| &self.quests()[i])
    }
    /// The quests of whoever sent the hero here.
    fn quests(&self) -> &'static [Errand] {
        match self.hunt.job.giver {
            Giver::Mask => &ERRANDS,
            Giver::Dea => &STORM_QUESTS,
            Giver::Duce => &DUCE_QUESTS,
        }
    }
    fn light(&self) -> Color {
        match self.hunt.job.giver {
            Giver::Mask => GOLD,
            Giver::Dea => STORM,
            Giver::Duce => FORGE,
        }
    }

    pub fn storms_done(&self) -> bool {
        u32::from(self.story.storm) >= STORMS
    }
    /// What Dea O'Duble says of his next quest.
    pub fn storm_says(&self) -> &'static str {
        STORM_QUESTS.get(usize::from(self.story.storm)).map_or("Every storm is stilled. The sky owes you one, and so do I. You can play as me now.", |e| e.says)
    }
    /// The hero takes his next one up, and is sent there on a bolt of lightning.
    pub fn take_storm(&mut self) {
        let Some(e) = STORM_QUESTS.get(usize::from(self.story.storm)) else { return };
        self.shop = None;
        (self.story.storm_on, self.story.errand_on, self.story.duce_on) = (true, false, false);
        self.save_wanted = true;
        self.diving = Some(Door::Region(e.region));
        self.quest.depart = Some(LEAVE);
        let at = self.player.pos;
        self.effects.push(Effect::new(Shape::Bolt { to: at }, at - vec2(60.0, 420.0), STORM));
        self.effects.push(Effect::new(Shape::Nova { radius: 220.0 }, at, STORM));
        self.sfx.push(Sfx::Gate);
    }

    /// The hero takes the next one up, and he sends them there.
    pub fn take_errand(&mut self) {
        let Some(e) = ERRANDS.get(usize::from(self.story.errand)) else { return };
        (self.story.errand_on, self.story.storm_on, self.story.duce_on) = (true, false, false);
        self.save_wanted = true;
        self.diving = Some(Door::Region(e.region));
        self.quest.depart = Some(LEAVE);
        let at = self.player.pos;
        self.effects.push(Effect::new(Shape::Pillar, at, GOLD));
        self.effects.push(Effect::new(Shape::Nova { radius: 220.0 }, at, GOLD));
        self.sfx.push(Sfx::Gate);
    }

    pub fn duces_done(&self) -> bool {
        u32::from(self.story.duce) >= DUCES
    }
    /// What Duce The Maker says of his next quest.
    pub fn duce_says(&self) -> &'static str {
        DUCE_QUESTS.get(usize::from(self.story.duce)).map_or("Nothing left to ask of you. You can play as me now.", |e| e.says)
    }
    /// The hero takes his next one up, and he sends them there.
    pub fn take_duce(&mut self) {
        let Some(e) = DUCE_QUESTS.get(usize::from(self.story.duce)) else { return };
        self.shop = None;
        (self.story.duce_on, self.story.errand_on, self.story.storm_on) = (true, false, false);
        self.save_wanted = true;
        self.diving = Some(Door::Region(e.region));
        self.quest.depart = Some(LEAVE);
        let at = self.player.pos;
        self.effects.push(Effect::new(Shape::Pillar, at, FORGE));
        self.effects.push(Effect::new(Shape::Nova { radius: 220.0 }, at, FORGE));
        self.sfx.push(Sfx::Gate);
    }
    /// Where whoever sent the hero stands, on a map that has them.
    pub fn giver_stands(&self, giver: Giver) -> Option<Vec2> {
        let who = match giver {
            Giver::Mask => Who::Mask,
            Giver::Dea => Who::Dea,
            Giver::Duce => Who::Duce,
        };
        self.map.who.iter().position(|&w| w == who).map(|i| self.map.folk[i])
    }

    /// Lays the side quest out on a floor just entered, if it is the one it is about.
    pub fn begin_errand(&mut self) {
        self.hunt.job = Job::default();
        let s = &self.story;
        let (giver, on, i) = if s.storm_on { (Giver::Dea, true, s.storm) } else if s.duce_on { (Giver::Duce, true, s.duce) } else { (Giver::Mask, s.errand_on, s.errand) };
        let i = usize::from(i);
        self.hunt.job.giver = giver;
        let Some(e) = self.quests().get(i).filter(|e| on && self.online.is_none() && self.place == Place::Rift(Door::Region(e.region))) else { return };
        self.hunt.job.which = Some(i);
        if e.again.is_some() {
            self.come_in_elsewhere();
        }
        let spots = self.errand_places(e.task.places());
        self.hunt.job.spots = spots.into_iter().map(|pos| Spot { pos, step: Step::Waiting, waves: 0, held: 0.0 }).collect();
        if let Task::Trolls(_) = e.task {
            for k in 0..self.hunt.job.spots.len() {
                let at = self.hunt.job.spots[k].pos;
                let from = self.spawn_group(at, 7, true, BANDS + k);
                for e in &mut self.enemies[from..] {
                    if giver == Giver::Mask {
                        make_troll(e);
                    }
                    e.awake = false;
                }
            }
        }
        self.banner = match self.errand_place() {
            Some(place) => format!("{}  -  {}", place.to_uppercase(), self.errand_title().unwrap_or_default()),
            None => self.errand_title().unwrap_or_default(),
        };
        self.banner_timer = 4.0;
        // His light comes through the gate after them, and goes to the arrow.
        if let Some(gate) = self.map.portals.first().map(|p| p.0) {
            self.give_arrow(gate, 96.0);
        }
    }

    /// What this map is called while the quest is on it, if it is one walked before.
    pub fn errand_place(&self) -> Option<&'static str> {
        self.errand().and_then(|e| e.again).map(|a| a.0)
    }

    /// A second visit starts at the far end of the map: the hero comes in there, and whoever was
    /// waiting there waits by the old way in instead.
    fn come_in_elsewhere(&mut self) {
        let was = self.map.start;
        let mut flow = Flow::default();
        self.map.lead(&mut flow, was);
        let far = (0..self.map.rooms.len())
            .filter(|&i| self.map.rooms[i].role == Role::Fight)
            .map(|i| open_place(&self.map, i, Vec2::ZERO))
            .filter(|p| p.distance(self.map.arena) > 700.0)
            .filter_map(|p| self.map.trek(&flow, p).map(|d| (d, p)))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, now)) = far else { return };
        for i in 0..self.map.packs.len() {
            let pos = self.map.packs[i].pos;
            if pos.distance(now) > 620.0 {
                continue;
            }
            let to = self.map.slide(was + (pos - now).clamp_length_max(160.0), 40.0);
            for e in self.enemies.iter_mut().filter(|e| e.pack == i && !e.boss) {
                e.pos = self.map.slide(to + (e.pos - pos), e.radius);
            }
            self.map.packs[i].pos = to;
        }
        self.map.start = now;
        self.set_down(now);
    }

    /// The light of a second visit: a wash of its colour, and motes of it on the air.
    pub fn draw_second_light(&self) {
        let Some((_, [r, g, b])) = self.errand().and_then(|e| e.again) else { return };
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(r, g, b, 0.13));
        for i in 0..36 {
            let u = |n| unit(crate::art::hash(i, 77), n);
            let p = vec2((u(1) * sw + self.time * (8.0 + u(2) * 22.0)) % sw, sh - (u(3) * sh + self.time * (14.0 + u(4) * 30.0)) % sh);
            glow(p, 7.0 + u(5) * 9.0, 7.0 + u(5) * 9.0, Color::new(r, g, b, 0.55));
        }
    }

    /// That many places in as many halls, from the near ones to the farthest.
    fn errand_places(&self, n: usize) -> Vec<Vec2> {
        let mut flow = Flow::default();
        self.map.lead(&mut flow, self.map.start);
        let mut halls: Vec<(f32, Vec2)> = (0..self.map.rooms.len()).filter(|&i| self.map.rooms[i].role == Role::Fight)
            .map(|i| open_place(&self.map, i, vec2(0.0, 40.0)))
            .filter_map(|p| self.map.trek(&flow, p).map(|far| (far, p)))
            .collect();
        halls.sort_by(|a, b| a.0.total_cmp(&b.0));
        (0..n.min(halls.len())).map(|k| halls[(k + 1) * halls.len() / n - 1].1).collect()
    }

    /// Goes on with the side quest, wherever on the floor the hero is.
    pub fn update_errand(&mut self, at: Vec2, dt: f32) {
        self.light_arrow(at, dt);
        let Some(e) = self.errand().filter(|_| !self.hunt.job.over) else { return };
        if e.task == Task::Guardian {
            if self.quest.open.is_some() {
                self.errand_won(at);
            }
            return;
        }
        for i in 0..self.hunt.job.spots.len() {
            let mut s = self.hunt.job.spots[i];
            let far = s.pos.distance(at);
            let beaten = !self.enemies.iter().any(|e| e.pack == BANDS + i && e.hp > 0.0);
            let was = s.step;
            match (e.task, s.step) {
                (_, Step::Done) => continue,
                (Task::Coins(_), _) if far < 66.0 => s.step = Step::Done,
                (Task::Trolls(_), _) if beaten => s.step = Step::Done,
                (Task::Fires(_) | Task::Riddle(_), Step::Waiting) if far < WAKES => {
                    self.call_band(s.pos, i, matches!(e.task, Task::Riddle(_)));
                    s.step = Step::Fought;
                }
                (Task::Fires(_) | Task::Riddle(_), Step::Fought) if beaten => {
                    s.step = Step::Free;
                    self.banner = if matches!(e.task, Task::Fires(_)) { "STAND BY THE FIRE AND LIGHT IT" } else { "THE WAY IS CLEAR - READ THE RIDDLE" }.to_owned();
                    self.banner_timer = 3.0;
                    self.sfx.push(Sfx::Quest);
                }
                (Task::Fires(_), Step::Free) => {
                    s.held = if far < KINDLES { s.held + dt } else { 0.0 };
                    if s.held >= KINDLING {
                        s.step = Step::Done;
                    }
                }
                (Task::Riddle(_), Step::Free) if far < READS && self.talk.is_none() && self.shop.is_none() => {
                    s.step = Step::Asked;
                    self.ask(Counter::Riddle);
                }
                (Task::Riddle(_), Step::Asked) if far > READS * 1.6 => s.step = Step::Free,
                // Each wave comes once the one before it is beaten and the hero stands in the ring.
                (Task::Ring(n), Step::Waiting | Step::Fought) if beaten && far < RING_WIDE => {
                    if s.waves < n {
                        s.waves += 1;
                        s.step = Step::Fought;
                        self.call_band(s.pos, i, s.waves == n);
                        self.banner = format!("WAVE {} OF {n}", s.waves);
                        self.banner_timer = 2.0;
                    } else {
                        s.step = Step::Done;
                    }
                }
                _ => {}
            }
            self.hunt.job.spots[i] = s;
            if s.step == Step::Done && was != Step::Done {
                self.errand_place_done(s.pos);
            }
        }
        // His task alone does not finish it: the map's halls must be cleared and its Guardian slain as well.
        if self.quest.open.is_some() && self.hunt.job.spots.iter().all(|s| s.step == Step::Done) {
            self.errand_won(at);
        }
    }

    /// A band rises all round a place, one of them mightier than the rest.
    fn call_band(&mut self, at: Vec2, i: usize, trolls: bool) {
        const MANY: usize = 7;
        for k in 0..MANY {
            let a = TAU * k as f32 / MANY as f32;
            let spot = self.map.trace(at, at + vec2(a.cos() * 245.0, a.sin() * 190.0), 18.0);
            let n = self.spawn_at(spot, false, k == 0, BANDS + i);
            if trolls {
                make_troll(&mut self.enemies[n]);
            }
            self.effects.push(Effect::new(Shape::Pillar, spot, self.light()));
        }
        if trolls {
            self.banner = "ALGORITHM TROLLS!".to_owned();
            self.banner_timer = 2.0;
        }
        self.sfx.push(Sfx::Roar);
        self.feel.quake(7.0);
    }

    fn errand_place_done(&mut self, pos: Vec2) {
        self.effects.push(Effect::new(Shape::Pillar, pos, self.light()));
        self.effects.push(Effect::new(Shape::Nova { radius: 170.0 }, pos, self.light()));
        if self.hunt.job.giver == Giver::Dea {
            self.effects.push(Effect::new(Shape::Bolt { to: pos }, pos - vec2(80.0, 460.0), STORM));
        }
        self.sfx.push(Sfx::Quest);
        self.flow_rest = 0.0;
        let (done, all) = self.errand_count();
        if done < all {
            self.banner = format!("{done} OF {all}");
            self.banner_timer = 2.0;
        }
    }

    fn errand_count(&self) -> (usize, usize) {
        let spots = &self.hunt.job.spots;
        (spots.iter().filter(|s| s.step == Step::Done).count(), spots.len())
    }

    /// The side quest is done: it is paid for, and a golden gate opens for the way back to him.
    fn errand_won(&mut self, at: Vec2) {
        self.hunt.job.over = true;
        let giver = self.hunt.job.giver;
        let s = &mut self.story;
        let (count, on) = match giver {
            Giver::Mask => (&mut s.errand, &mut s.errand_on),
            Giver::Dea => (&mut s.storm, &mut s.storm_on),
            Giver::Duce => (&mut s.duce, &mut s.duce_on),
        };
        *count += 1;
        *on = false;
        let done = *count;
        self.save_wanted = true;
        self.gain_xp(self.player.xp_next * 0.25);
        self.spill(at, 150 + 45 * self.wave, 18);
        let spot = self.map.slide(at + vec2(70.0, 60.0), 12.0);
        self.drop_item(spot, Rarity::Legendary, self.peril);
        if done.is_multiple_of(2) {
            self.drop_stone(self.map.slide(at + vec2(-70.0, 60.0), 12.0));
        }
        let gate = self.gate_place(at);
        // Back to whoever sent them: Dea O'Duble in town, and the others in the lobby.
        self.map.portals.push((gate, if giver == Giver::Dea { Door::Home } else { Door::Golden }));
        self.props.retain(|p| p.pos.distance(gate) > 130.0);
        self.effects.push(Effect::new(Shape::Pillar, gate, self.light()));
        self.effects.push(Effect::new(Shape::Nova { radius: 280.0 }, gate, self.light()));
        self.sfx.push(Sfx::Legendary);
        self.feel.quake(6.0);
        self.banner = format!("{} IS DONE", self.errand_title().unwrap_or_default());
        self.banner_timer = 4.0;
        self.give_arrow(gate, 96.0);
    }

    /// Room for a gate near the hero, but not on top of them.
    fn gate_place(&self, at: Vec2) -> Vec2 {
        let free = |p: Vec2| {
            self.map.free(p) > 60.0 && self.map.free(p + vec2(0.0, 60.0)) > 44.0 && self.map.sight(at, p)
                && self.map.portals.iter().all(|q| q.0.distance(p) > 330.0) && self.quest.vaults.iter().all(|v| v.pos.distance(p) > 170.0)
        };
        (0..10).flat_map(|ring| (0..16).map(move |k| {
            // Up the screen first.
            let a = -TAU / 4.0 + TAU / 16.0 * (k as f32 / 2.0).ceil() * if k % 2 == 0 { 1.0 } else { -1.0 };
            vec2(a.cos(), a.sin()) * (210.0 + 40.0 * ring as f32)
        }))
        .map(|off| at + off).find(|&p| free(p))
        .unwrap_or(self.map.start + vec2(260.0, 0.0))
    }

    /// The riddle of a side quest, and what may be answered.
    pub fn errand_riddle(&self) -> Option<(&'static str, &'static [(&'static str, usize)])> {
        match self.errand()?.task {
            Task::Riddle(k) => Some((RIDDLES[k].asks, RIDDLES[k].offers)),
            _ => None,
        }
    }

    pub fn answer_errand(&mut self, choice: usize) {
        let Some(Task::Riddle(k)) = self.errand().map(|e| e.task) else { return };
        if choice == RIDDLES[k].right {
            for s in &mut self.hunt.job.spots {
                s.step = Step::Done;
            }
        } else {
            // One answer: he takes the hero back, and it is all to do again.
            self.story.errand_on = false;
            self.hunt.job.homeward = true;
            self.hunt.job.over = true;
            self.diving = Some(Door::Companions);
            self.save_wanted = true;
            self.banner = "WRONG - THIS GOLDEN QUEST BEGINS AGAIN".to_owned();
            self.banner_timer = 4.0;
            self.quest.depart = Some(LEAVE);
            self.sfx.push(Sfx::Roar);
        }
    }

    /// Where his arrow leads: to the nearest place left, or home. `None` leaves it to the floor's own way on.
    pub fn errand_goal(&self) -> Option<Vec2> {
        self.errand()?;
        if self.hunt.job.over {
            let home = if self.hunt.job.giver == Giver::Dea { Door::Home } else { Door::Golden };
            return self.map.portals.iter().rfind(|p| p.1 == home).map(|p| p.0 + vec2(0.0, 60.0));
        }
        let far = |p: Vec2| self.map.trek(&self.flow, p).unwrap_or(f32::MAX);
        self.hunt.job.spots.iter().filter(|s| s.step != Step::Done).map(|s| s.pos).min_by(|a, b| far(*a).total_cmp(&far(*b)))
    }

    /// The places left, for the maps.
    pub fn errand_marks(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.hunt.job.spots.iter().filter(|s| s.step != Step::Done && !self.hunt.job.over).map(|s| s.pos)
    }

    /// The task as the screen has it, and how far along it is.
    pub fn errand_line(&self) -> Option<(String, f32)> {
        let i = self.hunt.job.which?;
        let (done, all) = self.errand_count();
        let share = done as f32 / all.max(1) as f32;
        let giver = self.hunt.job.giver;
        // What each of the three calls it.
        let word = |mask: &'static str, dea: &'static str, duce: &'static str| match giver { Giver::Mask => mask, Giver::Dea => dea, Giver::Duce => duce };
        let task = self.quests()[i].task;
        let (what, share) = match task {
            _ if self.hunt.job.over => (word("done: go home through the golden gate", "done: go back through the gate", "done: go back to Duce through the gate").to_owned(), 1.0),
            // His part is done; the map's own is not.
            _ if task != Task::Guardian && done == all && all > 0 => match self.halls_left() {
                0 => ("put the Guardian down".to_owned(), 1.0),
                n => (format!("now clear the halls, {n} left"), self.waking().unwrap_or(0.0)),
            },
            Task::Coins(_) => (format!("{} {done} of {all}", word("golden coins", "storm shards", "lumps of iron")), share),
            Task::Trolls(_) => (format!("{} beaten {done} of {all}", word("Algorithm Troll bands", "packs", "packs")), share),
            Task::Fires(_) => (format!("{} {done} of {all}", word("golden fires lit", "braziers woken", "forges lit")), share),
            Task::Ring(n) => {
                let waves = self.hunt.job.spots.first().map_or(0, |s| s.waves);
                (if waves == 0 { word("stand in the golden ring", "stand where the lightning falls", "stand in the burning ring").to_owned() } else { format!("hold the ring, wave {waves} of {n}") }, waves as f32 / n as f32)
            }
            Task::Riddle(_) => ("find the riddle. One answer".to_owned(), 0.0),
            Task::Guardian => match self.halls_left() {
                0 => ("put the Guardian down".to_owned(), 1.0),
                n => (format!("clear the halls, {n} left"), self.waking().unwrap_or(0.0)),
            },
        };
        let mut letters = what.chars();
        let what = letters.next().map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect());
        Some((what, share))
    }

    /// What heads the screen while one of them is under way, in place of the map's number.
    pub fn errand_title(&self) -> Option<String> {
        self.hunt.job.which.map(|i| format!("{} QUEST {} OF {}", match self.hunt.job.giver { Giver::Mask => "GOLDEN", Giver::Dea => "STORM", Giver::Duce => "DUCE'S" }, i + 1, self.quests().len()))
    }

    // ------------------------------------------------------------ how it looks

    pub fn errand_lights(&self, lights: &mut Lights) {
        for s in self.hunt.job.spots.iter() {
            let k = match self.errand().map(|e| e.task) {
                Some(Task::Trolls(_)) | None => continue,
                Some(Task::Fires(_)) => if s.step == Step::Done { 1.25 } else { 0.35 + 0.7 * s.held / KINDLING },
                _ if s.step == Step::Done => continue,
                _ => 0.8,
            };
            let flicker = 0.94 + 0.06 * (self.time * 7.0 + s.pos.x).sin();
            lights.lamp(s.pos, 52.0, match self.hunt.job.giver {
                Giver::Dea => Color::new(1.05 * k * flicker, 0.70 * k * flicker, 1.70 * k * flicker, 1.0),
                Giver::Mask => Color::new(1.75 * k * flicker, 1.20 * k * flicker, 0.40 * k * flicker, 1.0),
                Giver::Duce => Color::new(1.80 * k * flicker, 0.90 * k * flicker, 0.30 * k * flicker, 1.0),
            }, 250.0 + 90.0 * k);
        }
    }

    /// The braziers of a side quest, which stand among the figures.
    pub fn errand_fires(&self) -> impl Iterator<Item = (usize, Vec2)> + '_ {
        let fires = matches!(self.errand().map(|e| e.task), Some(Task::Fires(_)));
        self.hunt.job.spots.iter().enumerate().filter(move |_| fires).map(|(i, s)| (i, s.pos))
    }

    pub fn draw_fire(&self, stage: &mut Stage, art: &Art, view: &View, lights: &Lights, i: usize) {
        let s = &self.hunt.job.spots[i];
        let hue = self.light();
        let feet = view.screen(s.pos) + vec2(0.0, 10.0);
        stage.hand = lights.lit(WHITE, s.pos);
        stage.furniture(&art.cast, Scenery::Brazier, feet, 1.35, Color::new(1.0, 0.86, 0.55, 1.0), 1.0);
        stage.flush();
        let top = view.depth().raise(feet, 62.0);
        let lit = if s.step == Step::Done { 1.0 } else { s.held / KINDLING };
        let t = self.time + i as f32 * 3.1;
        if lit > 0.02 {
            let half = vec2(34.0, 68.0) * (0.35 + 0.65 * lit);
            glow(top, 130.0 * lit, 120.0 * lit, alpha(hue, 0.55));
            stamp(fire(t, i as u32), top - vec2(0.0, half.y - 14.0), half, 0.0, hue, 1.0, 1.0);
            stamp(fire(t * 1.2 + 2.0, i as u32 + 5), top - vec2(0.0, half.y * 0.7 - 10.0), half * 0.7, 0.0, hue, 1.0, 1.0);
        } else {
            for k in 0..3u32 {
                let age = (t * 0.35 + k as f32 / 3.0).fract();
                stamp(smoke(k), top - vec2(6.0 * (t + k as f32).sin(), 14.0 + 60.0 * age), vec2(16.0, 16.0) * (0.6 + age), age * 2.0, Color::new(0.5, 0.45, 0.40, 0.35 * (1.0 - age)), 0.0, 0.0);
            }
            glow(top, 30.0, 18.0, Color::new(1.0, 0.35, 0.10, 0.5 + 0.2 * (t * 2.0).sin()));
        }
        if s.step == Step::Free {
            decal(RING, feet, vec2(KINDLES, KINDLES), self.time * 0.6, alpha(hue, 0.55 + 0.3 * (self.time * 4.0).sin()), 1.0, 0.3);
        }
    }

    /// Coins, the ring and the place of a riddle; in the open world, the riddles of his first quest.
    pub fn draw_errand(&self, view: &View) {
        let t = self.time;
        if let Some(p) = self.riddle_stands().filter(|p| view.sees(*p, 300.0)) {
            riddle_light(view, p, t);
        }
        let Some(e) = self.errand() else { return };
        let hue = self.light();
        let metal = |k: Color| match self.hunt.job.giver {
            Giver::Mask => k,
            Giver::Dea => mix(k, STORM, 0.72),
            // Iron, not gold.
            Giver::Duce => mix(k, Color::new(0.42, 0.40, 0.42, 1.0), 0.80),
        };
        for (i, s) in self.hunt.job.spots.iter().enumerate().filter(|(_, s)| s.step != Step::Done && view.sees(s.pos, 320.0)) {
            let feet = view.screen(s.pos) + vec2(0.0, 10.0);
            match e.task {
                Task::Coins(_) => {
                    let at = view.depth().raise(feet, 46.0 + 6.0 * (t * 2.0 + i as f32).sin());
                    // It turns about itself: now its face, now its edge.
                    let turn = (t * 2.3 + i as f32 * 1.3).cos();
                    let wide = 25.0 * turn.abs().max(0.14);
                    stamp(SHADE, feet, vec2(26.0, 11.0), 0.0, alpha(WHITE, 0.7), 0.0, 0.0);
                    glow(at, 74.0, 74.0, alpha(hue, 0.55));
                    stamp(RAYS, at, vec2(62.0, 62.0), t * 0.5, alpha(hue, 0.45), 1.0, 0.0);
                    stamp(DISC, at, vec2(wide, 25.0), 0.0, metal(Color::new(0.45, 0.26, 0.05, 1.0)), 0.0, 0.0);
                    stamp(DISC, at - vec2(0.0, 1.0), vec2(wide * 0.92, 23.0), 0.0, metal(Color::new(1.0, 0.76, 0.24, 1.0)), 0.0, 0.0);
                    stamp(DISC, at, vec2(wide * 0.72, 18.0), 0.0, metal(Color::new(0.80, 0.52, 0.12, 1.0)), 0.0, 0.0);
                    glow(at - vec2(wide * 0.3, 8.0), wide * 0.5, 9.0, Color::new(1.0, 0.95, 0.75, 0.9));
                    let wink = (t * 0.7 + i as f32 * 0.37).fract();
                    if wink < 0.2 {
                        stamp(STAR, at + vec2(wide * 0.6, -14.0), vec2(26.0, 26.0) * (wink / 0.2 * std::f32::consts::PI).sin(), t, alpha(hue, 1.0), 1.0, 1.0);
                    }
                }
                Task::Riddle(_) => riddle_light(view, s.pos, t),
                Task::Ring(_) => {
                    let k = if s.step == Step::Fought { 1.0 } else { 0.7 + 0.2 * (t * 3.0).sin() };
                    decal(RING, feet, vec2(RING_WIDE, RING_WIDE), t * 0.30, alpha(hue, k), 1.0, 0.5);
                    decal(RING, feet, vec2(RING_WIDE, RING_WIDE) * 0.86, -t * 0.42, alpha(hue, 0.6 * k), 1.0, 0.2);
                    let out = (t * 0.5).fract();
                    decal(RING, feet, vec2(RING_WIDE, RING_WIDE) * out, 0.0, alpha(hue, 0.45 * (1.0 - out) * k), 1.0, 0.0);
                    for n in 0..24u32 {
                        let a = TAU * n as f32 / 24.0 + t * 0.2;
                        let age = (t * 0.6 + unit(n, 5)).fract();
                        let p = view.screen(s.pos + vec2(a.cos(), a.sin()) * RING_WIDE * 0.93);
                        stamp(SPARK, p - vec2(0.0, 70.0 * age), vec2(5.0, 5.0), 0.0, alpha(hue, 1.0 - age), 1.0, 1.0);
                    }
                }
                Task::Trolls(_) | Task::Fires(_) | Task::Guardian => {}
            }
        }
    }
}

/// A shaft of golden light, and a ring under it, where a riddle waits.
fn riddle_light(view: &View, p: Vec2, t: f32) {
    let feet = view.screen(p) + vec2(0.0, 10.0);
    let beat = 0.5 + 0.5 * (t * 1.8).sin();
    decal(RING, feet, vec2(READS, READS) * 0.8, t * 0.4, alpha(GOLD, 0.7), 1.0, 0.4);
    decal(RING, feet, vec2(READS, READS) * 0.55, -t * 0.6, alpha(GOLD, 0.45), 1.0, 0.2);
    glow(feet, 90.0, 40.0, alpha(GOLD, 0.45 + 0.15 * beat));
    stamp(SHAFT, feet - vec2(0.0, 118.0), vec2(56.0, 140.0), 0.0, alpha(GOLD, 0.50 + 0.15 * beat), 1.0, 0.0);
    for n in 0..12u32 {
        let age = (t * (0.25 + 0.15 * unit(n, 3)) + unit(n, 4)).fract();
        let a = TAU * unit(n, 6) + t * 0.6;
        stamp(SPARK, feet + vec2(a.cos() * 40.0 * (1.0 - 0.5 * age), a.sin() * 18.0 - 170.0 * age), vec2(5.0, 5.0), 0.0, alpha(GOLD, 1.0 - age), 1.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::Foe;
    use crate::map::lands::REGIONS;
    use crate::player::Class;

    /// A hero who has opened both gates and won five levels, standing in town.
    fn seasoned() -> Game {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        g.story.golden = GRANTED + 1;
        g.story.fifth_rift = true;
        g
    }

    fn clear(g: &mut Game) {
        (g.talk, g.shop, g.pending_talk, g.pending_cut) = (None, None, None, None);
    }

    fn stand(g: &mut Game, at: Vec2, frames: usize) {
        for _ in 0..frames {
            g.player.pos = at;
            g.update_tale(1.0 / 30.0);
        }
    }

    fn sent(g: &mut Game) {
        g.meet_mask();
        assert!(g.shop.is_some() && g.mask_wares().1.len() == 2, "he offers to send the hero");
        g.answer_mask(1);
        while g.departing(0.1) {}
        clear(g);
    }

    fn beat(g: &mut Game) {
        g.enemies.retain(|e| e.pack < BANDS);
    }

    #[test]
    fn he_has_side_quests_once_both_gates_are_open_and_five_levels_are_won() {
        let mut g = seasoned();
        assert!(g.errands_open());
        g.story.fifth_rift = false;
        assert!(!g.errands_open() && g.mask_wares().1.len() == 1 && g.mask_wares().0.contains("five levels"));
        g.story.fifth_defeated = true;
        assert!(g.errands_open());
        g.story.golden = GRANTED - 1;
        assert!(!g.errands_open(), "the gates come first");
    }

    #[test]
    fn there_is_one_for_every_new_map_and_all_of_them_can_be_done() {
        let mut maps: Vec<u8> = ERRANDS.iter().chain(STORM_QUESTS.iter()).chain(DUCE_QUESTS.iter()).map(|e| e.region).collect();
        maps.sort_unstable();
        assert_eq!(maps, (0..REGIONS).chain([PINES, SALTWATCH, DROWNED]).collect::<Vec<_>>());
        let mut g = seasoned();
        for (i, e) in ERRANDS.iter().enumerate() {
            assert!(e.says.starts_with(&format!("Golden Quest {} of 6.", i + 1)));
            sent(&mut g);
            assert_eq!(g.place, Place::Rift(Door::Region(e.region)));
            assert!(g.on_errand() && g.errand_line().is_some_and(|l| g.errand_title() == Some(format!("GOLDEN QUEST {} OF 6", i + 1)) && !l.0.contains("Quest")));
            // Every place it is about can be walked to, and no two are the same.
            let mut flow = Flow::default();
            g.map.lead(&mut flow, g.map.start);
            let spots: Vec<Vec2> = g.errand_marks().collect();
            assert_eq!(spots.len(), e.task.places());
            for (n, p) in spots.iter().enumerate() {
                assert!(g.map.trek(&flow, *p).is_some() && spots[..n].iter().all(|q| q.distance(*p) > 200.0), "quest {}: {p:?}", i + 1);
            }
            assert!(g.goal().is_some());
            let items = g.loot.len();
            for p in &spots {
                match e.task {
                    Task::Coins(_) => stand(&mut g, *p, 1),
                    Task::Trolls(_) => {
                        assert!(g.enemies.iter().filter(|e| e.pack >= BANDS && e.pack < BANDS + 9).all(|e| e.kind == Foe::Troll));
                        beat(&mut g);
                        stand(&mut g, *p, 1);
                    }
                    Task::Fires(_) => {
                        stand(&mut g, *p, 2);
                        assert!(g.enemies.iter().any(|e| e.pack >= BANDS && e.pack < BANDS + 9), "something comes for the light");
                        beat(&mut g);
                        stand(&mut g, *p, 60);
                    }
                    Task::Ring(n) => {
                        for wave in 1..=n {
                            stand(&mut g, *p, 2);
                            assert_eq!(g.hunt.job.spots[0].waves, wave);
                            beat(&mut g);
                        }
                        stand(&mut g, *p, 2);
                    }
                    Task::Riddle(k) => {
                        stand(&mut g, *p, 2);
                        assert!(g.shop.is_none(), "no riddle while they stand");
                        beat(&mut g);
                        stand(&mut g, *p, 3);
                        assert!(g.shop.is_some() && g.mask_wares().1.len() == 3);
                        g.answer_mask(RIDDLES[k].right);
                    }
                    Task::Guardian => {}
                }
            }
            if e.task != Task::Guardian {
                let near = spots.first().copied().unwrap_or(g.map.start);
                stand(&mut g, near, 2);
                assert_eq!(usize::from(g.story.errand), i, "not before the Guardian is down: {:?}", e.task);
            }
            {
                g.quest.open = Some(0.0);
                let at = g.map.arena;
                stand(&mut g, at, 1);
            }
            assert_eq!(usize::from(g.story.errand), i + 1, "{:?}", e.task);
            assert!(!g.story.errand_on && g.loot.len() > items, "it is paid for");
            // And home through the golden gate, to where he stands.
            let gate = g.map.portals.iter().find(|p| p.1 == Door::Golden).expect("it opens").0;
            assert!(g.map.free(gate + vec2(0.0, 44.0)) > 20.0 && g.errand_goal() == Some(gate + vec2(0.0, 60.0)));
            stand(&mut g, gate + vec2(0.0, 44.0), 40);
            while g.departing(0.1) {}
            clear(&mut g);
            assert!(g.in_lobby() && !g.on_errand());
            assert!(g.mask_stands().is_some_and(|p| p.distance(g.player.pos) < 260.0), "before him");
        }
        assert!(g.errands_done() && !g.errands_open() && g.mask_wares().1.len() == 1);
    }

    #[test]
    fn dea_sends_the_hero_out_and_takes_them_home_again() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        let at = g.map.folk[g.map.who.iter().position(|&w| w == crate::story::Who::Dea).expect("he is in town")];
        assert!(at.x > g.map.start.x + 300.0 && at.y < g.map.start.y - 200.0 && g.map.free(at) > 30.0 && g.in_town(), "north-east");
        for (i, e) in STORM_QUESTS.iter().enumerate() {
            clear(&mut g);
            g.take_storm();
            while g.departing(0.1) {}
            clear(&mut g);
            assert_eq!(g.place, Place::Rift(Door::Region(e.region)));
            assert_eq!(g.errand_title(), Some(format!("STORM QUEST {} OF 4", i + 1)));
            for s in &mut g.hunt.job.spots {
                s.step = Step::Done;
            }
            let start = g.map.start;
            stand(&mut g, start, 2);
            assert_eq!(usize::from(g.story.storm), i, "not before the Guardian is down");
            g.quest.open = Some(0.0);
            stand(&mut g, start, 1);
            assert_eq!((usize::from(g.story.storm), g.story.errand), (i + 1, 0));
            let gate = g.map.portals.last().expect("a gate opens").0;
            stand(&mut g, gate + vec2(0.0, 44.0), 40);
            while g.departing(0.1) {}
            assert_eq!(g.place, Place::Reach, "back in town");
        }
        assert!(g.storms_done() && g.pending_talk.is_some(), "he says that he can be played");
    }

    #[test]
    fn duce_teaches_then_sends_the_hero_out_five_times_and_then_joins() {
        let mut g = Game::new(Class::Monk);
        g.enter_rift(Door::Companions);
        let at = g.giver_stands(Giver::Duce).expect("he is in the lobby");
        assert!(g.map.free(at) > 24.0 && at.distance(g.mask_stands().expect("so is the Mask")) > 200.0);
        assert!(g.map.portals.iter().all(|p| p.0.distance(at) > 200.0) && at.distance(g.map.start) > crate::realm::HAIL);
        clear(&mut g);
        g.walk_up_to(Who::Duce);
        assert!(g.talk.is_some() && g.shop.is_none() && g.story.duce_met, "the lesson comes first");
        clear(&mut g);
        g.walk_up_to(Who::Duce);
        assert!(g.shop.is_some() && g.talk.is_none(), "and then there is work");
        g.buy(2);
        assert!(g.shop.is_none() && g.talk.is_some(), "the lesson can be heard again");
        for (i, e) in DUCE_QUESTS.iter().enumerate() {
            assert!(e.says.starts_with(&format!("Duce's Quest {} of 3.", i + 1)));
            clear(&mut g);
            assert!(!g.duces_done());
            g.walk_up_to(Who::Duce);
            g.buy(1);
            while g.departing(0.1) {}
            clear(&mut g);
            assert_eq!(g.place, Place::Rift(Door::Region(e.region)));
            assert_eq!(g.errand_title(), Some(format!("DUCE'S QUEST {} OF 3", i + 1)));
            assert_eq!(g.errand_marks().count(), e.task.places());
            for s in &mut g.hunt.job.spots {
                s.step = Step::Done;
            }
            let start = g.map.start;
            stand(&mut g, start, 2);
            assert_eq!(usize::from(g.story.duce), i, "not before the Guardian is down");
            g.quest.open = Some(0.0);
            stand(&mut g, start, 1);
            assert_eq!((usize::from(g.story.duce), g.story.errand, g.story.storm), (i + 1, 0, 0));
            let gate = g.map.portals.last().expect("a gate opens").0;
            stand(&mut g, gate + vec2(0.0, 44.0), 40);
            while g.departing(0.1) {}
            assert!(g.in_lobby() && g.giver_stands(Giver::Duce).is_some_and(|p| p.distance(g.player.pos) < 260.0), "before him");
        }
        assert!(g.duces_done() && g.pending_talk.is_some(), "he says that he can be played");
    }

    #[test]
    fn a_wrong_answer_starts_the_side_quest_over() {
        let mut g = seasoned();
        g.story.errand = 1;
        sent(&mut g);
        let p = g.errand_marks().next().expect("the riddle has a place");
        stand(&mut g, p, 2);
        beat(&mut g);
        stand(&mut g, p, 3);
        g.answer_mask((RIDDLES[0].right + 1) % 3);
        while g.departing(0.1) {}
        clear(&mut g);
        assert!(g.in_lobby() && g.story.errand == 1 && !g.story.errand_on && g.errands_open());
        sent(&mut g);
        assert_eq!(g.errand_marks().count(), 1, "and it is all to do again");
    }

    #[test]
    fn a_map_walked_without_him_has_nothing_golden_on_it() {
        let mut g = seasoned();
        g.enter_rift(Door::Region(0));
        assert!(!g.on_errand() && g.errand_line().is_none() && g.errand_marks().count() == 0);
        g.story.errand_on = true;
        g.enter_rift(Door::Region(1));
        assert!(!g.on_errand(), "another map");
        g.enter_rift(Door::Region(0));
        assert!(g.on_errand(), "taken up, it waits there however the hero comes");
    }
}

#[cfg(test)]
mod second_visit_tests {
    use super::*;
    use crate::player::Class;

    #[test]
    fn a_map_walked_again_has_another_name_and_another_way_in() {
        let mut names: Vec<&str> = Vec::new();
        for (e, giver) in ERRANDS.iter().map(|e| (e, 0)).chain(STORM_QUESTS.iter().map(|e| (e, 1))).chain(DUCE_QUESTS.iter().map(|e| (e, 2))) {
            assert_eq!(e.again.is_some(), e.region < 10, "region {}", e.region);
            let Some((name, _)) = e.again else { continue };
            assert!(!names.contains(&name), "{name}");
            names.push(name);
            let i = match giver { 0 => ERRANDS.iter().position(|x| x.region == e.region), 1 => STORM_QUESTS.iter().position(|x| x.region == e.region), _ => DUCE_QUESTS.iter().position(|x| x.region == e.region) }.expect("its place") as u8;
            let mut g = Game::new(Class::Barbarian);
            match giver {
                0 => (g.story.errand, g.story.errand_on) = (i, true),
                1 => (g.story.storm, g.story.storm_on) = (i, true),
                _ => (g.story.duce, g.story.duce_on) = (i, true),
            }
            g.enter_reach(None);
            g.enter_rift(Door::Region(e.region));
            let plain = crate::map::Map::of_region(e.region, g.floor_seed);
            assert_eq!(g.errand_place(), Some(name));
            assert!(g.map.start.distance(plain.start) > 700.0 && g.player.pos.distance(g.map.start) < 80.0, "{name}: the same way in");
            let mut flow = Flow::default();
            g.map.lead(&mut flow, g.map.start);
            assert!(g.map.trek(&flow, g.map.arena).is_some(), "{name}");
            assert!(g.enemies.iter().all(|m| m.pos.distance(g.player.pos) > 330.0), "{name}: ambushed");
        }
        assert_eq!(names.len(), 10);
    }
}
