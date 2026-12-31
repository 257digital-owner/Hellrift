//! Life in the Ashen Reach: the town and its people, the monsters of the four lands, the
//! gates down into Rifts, and the chapters of the tale.

use macroquad::prelude::*;

use crate::cutscene::Cut;
use crate::actors::Foe;
use crate::art::{mix, GOLD};
use crate::boons::Blessing;
use crate::enemy::{Affix, Enemy, GUARDS};
use crate::foes::Mood;
use crate::fx::{burst, Effect, FloatText, Shape};
use crate::game::{Game, TAU};
use crate::loot::Rarity;
use crate::map::Map;
use crate::sites::Site;
use crate::rift::{Quest, Shrine, Vault, LEAVE};
use crate::sound::Sfx;
use crate::stones::Peril;
use crate::story::{land, Champ, Door, Goal, Line, Place, Story, Who};
use crate::zones::Zone;

/// The group round a champion, and the group defending an altar.
pub const CHAMPION: usize = GUARDS * 2;
pub const DEFENDERS: usize = GUARDS * 3;
/// Seconds a wiped-out band stays gone, and how far off the hero must be for it to return.
const RESPAWN: f32 = 90.0;
const UNSEEN: f32 = 1500.0;
/// How close the hero walks up to someone to speak with them.
pub const HAIL: f32 = 100.0;
/// How long the hero must stand in a gate to be taken through, so that nobody is pulled
/// down by running past one.
pub const GATE_HOLD: f32 = 0.9;
/// Seconds in the hidden gate before the oath is taken.
pub const SWEAR_HOLD: f32 = 4.5;
/// The town's room: the middle of the five by five.
const TOWN_ROOM: usize = 12;

/// Words on screen, one line at a time.
pub struct Talk {
    pub lines: &'static [Line],
    pub at: usize,
    pub age: f32,
    /// Closing it ends the chapter.
    pub ends: bool,
}

/// A trader's counter.
pub struct Shop {
    pub who: Who,
    pub age: f32,
    /// What came of the last bargain.
    pub said: String,
}

impl Game {
    /// How deep a Rift the monsters of a land are a match for. A hero who has been far down
    /// finds the lands grown dangerous to match.
    pub fn tier(&self, zone: Zone) -> u32 {
        let base = match zone {
            Zone::Hall | Zone::Crypt => 1,
            Zone::Grotto => 2,
            Zone::Forge => 3,
            Zone::Shrine | Zone::Frost | Zone::Crater | Zone::Throne | Zone::Bone | Zone::Coast | Zone::Glass | Zone::Sky | Zone::Heath | Zone::Mire | Zone::Chalk | Zone::Cinder | Zone::Sand | Zone::Storm | Zone::Marrow | Zone::Library | Zone::Mine | Zone::Isle => 4,
        };
        base + self.depth.saturating_sub(3)
    }

    /// Sets the hero in the open world: at the gate they came out of, or in the town.
    pub fn enter_reach(&mut self, from: Option<Door>) {
        self.pending = None;
        if self.story.seed == 0 {
            self.story.seed = 1 + self.rng.below(u32::MAX as usize - 1) as u64;
        }
        self.place = Place::Reach;
        self.land = Zone::Hall;
        self.wave = self.tier(Zone::Hall);
        self.map = Map::world(self.story.seed);
        self.clear_floor();
        // Back from the last of his storm quests, which is the one to the cliffs.
        if from == Some(Door::Region(crate::map::lands::SALTWATCH)) && self.storms_done() {
            self.pending_talk = Some((0.8, crate::story::DEA_JOINS));
        }
        // The first time home after the Golden Gate, the Star Rift opens and he steps out of it.
        if self.story.golden >= crate::gold::GRANTED && !self.story.figre_came && self.pending_talk.is_none() {
            self.story.figre_came = true;
            self.figre_came_at = Some(self.time);
            self.pending_talk = Some((2.4, crate::story::FIGRE_ARRIVES));
            self.save_wanted = true;
        }
        self.map.recall(self.story.found);
        self.map.leave_open(self.story.secrets);
        self.props = self.map.clutter(&mut self.rng);
        self.props.extend(self.map.hoards());
        if let Some(Door::Region(n)) = from.filter(|d| matches!(d, Door::Region(n) if (crate::map::lands::MAPS..crate::map::lands::ISLE).contains(n))) {
            self.story.trod = n - crate::map::lands::MAPS;
        }
        raise_town_gates(&mut self.map, &self.story);
        // Out of a level, a hero comes up by the gate of their lodge, or by Pilgrim's Gate.
        let banner = match self.story.side {
            crate::story::OCCULTI => Door::Shadow,
            crate::story::OATHKEEPER => Door::Maps,
            _ => Door::Pilgrim,
        };
        let from = from.map(|d| match d {
            Door::Map(_) | Door::Maps => banner,
            Door::Region(crate::map::lands::ISLE) => d,
            Door::Region(n) if n >= crate::map::lands::SHARED => Door::Companions,
            Door::Region(n) if crate::map::lands::title(n).is_some() => self.story.tale_land().map_or(Door::Oblivion, Door::Region),
            Door::Region(n) if n >= crate::map::lands::WORLD => Door::Oblivion,
            Door::Region(_) => Door::Companions,
            // Out of the lobby.
            Door::Companions | Door::Match(_) | Door::Home => Door::Golden,
            d => d,
        });
        let gate = from.and_then(|d| self.map.portals.iter().find(|p| p.1 == d));
        // Not on top of Maera, who stands before hers.
        let at = gate.map_or(self.map.start, |p| p.0 + vec2(if p.1 == Door::Pilgrim { 130.0 } else { 0.0 }, 180.0));
        self.set_down(at);

        let shrines = self.map.shrines.iter().map(|&pos| Shrine { pos, blessing: Blessing::ALL[self.rng.below(5)], used: None }).collect();
        let vaults = self.map.vaults.iter().enumerate()
            .map(|(i, &pos)| Vault { pos, waves: None, open: self.story.chest_open(i).then_some(9.0) })
            .collect();
        let room = self.map.room_at(at);
        self.quest = Quest { shrines, vaults, visited: vec![false; self.map.rooms.len()], place: (room, 0.0), goal: f32::MAX, ..Default::default() };
        self.populate_reach();
        self.banner = if from.is_some() { "BACK IN THE REACH".to_owned() } else { "LASTLIGHT".to_owned() };
        self.banner_timer = 3.0;
        // Coming up beside somebody should not start them talking.
        self.near_folk = self.map.folk.iter().position(|p| p.distance(at) < HAIL);
    }

    /// Where the Painted Gate leads.
    pub fn next_site(&self) -> Site {
        Site::ALL.get(self.painted).copied().unwrap_or(Site::ALL[0])
    }

    /// Goes down through a gate.
    pub fn enter_rift(&mut self, door: Door) {
        self.place = Place::Rift(door);
        self.wave = match door {
            Door::Deep | Door::Throne => self.depth,
            // Each painted level is a little harder than the one before it.
            Door::Map(site) => self.depth.max(1) + site.level() as u32,
            Door::Maps | Door::Shadow | Door::Pilgrim | Door::Golden | Door::Companions | Door::Match(_) | Door::Oblivion | Door::Between | Door::Home => self.depth.max(1),
            Door::Furnace => self.tier(Zone::Forge),
            // The side quests' own lands are as hard as the last realm of a gate.
            Door::Region(n) if n >= crate::map::lands::SHARED => self.depth.max(1) + u32::from(crate::map::lands::WORLD - 1),
            // Each map is a little harder than the one before it.
            Door::Region(n) if crate::map::lands::title(n).is_some() => self.depth.max(1) + 1 + u32::from(n - crate::map::lands::MAPS),
            Door::Region(n) => self.depth.max(1) + u32::from(crate::map::lands::number(n).0 - 1),
        };
        self.enter_floor();
        if let Door::Map(site) = door {
            if !self.scripted_arrival(site) {
                self.cut_to(0.0, Cut::Gate(site));
            }
        }
    }

    /// Asks for a cut scene, if this hero has not seen it.
    fn cut_to(&mut self, wait: f32, cut: Cut) {
        if self.seen & cut.bit() == 0 {
            self.seen |= cut.bit();
            self.pending_cut = Some((wait, cut));
        }
    }

    /// Sends every sleeping band of the land away and raises others in their place.
    pub fn populate_anew(&mut self) {
        self.enemies.retain(|e| e.awake || e.pack >= self.map.packs.len());
        for i in 0..self.map.packs.len() {
            if !self.enemies.iter().any(|e| e.pack == i) {
                self.raise_pack(i);
            }
        }
    }

    fn populate_reach(&mut self) {
        self.lairs = vec![0.0; self.map.packs.len()];
        for i in 0..self.map.packs.len() {
            self.raise_pack(i);
        }
        self.post_champion();
    }

    /// One sleeping band where it belongs.
    fn raise_pack(&mut self, i: usize) {
        let pack = self.map.packs[i];
        let was = self.wave;
        self.wave = self.tier(self.map.zone_at(pack.pos));
        let elite = self.map.rooms[pack.room].role == crate::map::Role::Vault || self.rng.chance(0.12);
        let n = 4 + self.rng.below(3);
        let from = self.spawn_group(pack.pos, n, elite, i);
        for e in &mut self.enemies[from..] {
            e.awake = false;
        }
        self.wave = was;
    }

    /// The named foe of this chapter, waiting in the far corner of its land.
    pub fn post_champion(&mut self) {
        let Goal::Champion(c) = self.story.now().goal else { return };
        if self.place != Place::Reach || self.enemies.iter().any(|e| e.pack == CHAMPION) {
            return;
        }
        let Some(&(at, zone)) = self.map.thrones.iter().find(|t| t.1 == c.zone()) else { return };
        let was = self.wave;
        self.wave = self.tier(zone);
        let i = self.spawn_at(at, false, true, CHAMPION);
        let (kind, affix, tough) = match c {
            Champ::Collector => (Foe::Skeleton, Affix::Warded, 2.0),
            Champ::Skitter => (Foe::Spider, Affix::Teeming, 1.8),
            Champ::Prophet => (Foe::Cultist, Affix::Stormcaller, 2.4),
        };
        let e = &mut self.enemies[i];
        e.kind = kind;
        e.gait.solid = true;
        e.radius = 38.0;
        e.speed = 125.0;
        e.affixes = vec![affix];
        e.max_hp *= tough;
        e.hp = e.max_hp;
        let ward = if affix == Affix::Warded { e.max_hp * 0.18 } else { 0.0 };
        e.shield = (ward, ward);
        e.tint = mix(WHITE, affix.color(), 0.30);
        e.name = Some(c.name());
        e.awake = false;
        let from = self.spawn_group(at + vec2(0.0, 120.0), 4, false, CHAMPION);
        for e in &mut self.enemies[from..] {
            e.awake = false;
        }
        self.wave = was;
    }

    // ------------------------------------------------------------ the tale

    /// Ends the chapter, pays for it and, after a breath, says what came of it.
    pub fn finish_chapter(&mut self) {
        let lines = self.story.advance();
        if !lines.is_empty() {
            self.pending_talk = Some((1.8, lines));
        }
        self.reward_chapter();
    }

    fn reward_chapter(&mut self) {
        self.tokens.clear();
        self.save_wanted = true;
        self.banner = "CHAPTER COMPLETE".to_owned();
        self.banner_timer = 2.5;
        self.sfx.push(Sfx::Level);
        let wave = self.wave;
        self.gain_xp(60.0 + 25.0 * wave as f32);
        self.spill(self.player.pos, 80 + 40 * wave, 14);
        self.post_champion();
        if self.place == Place::Reach {
            self.turn_tale_gate();
        }
    }

    /// Raises the gate of the tale, or turns it to the land the tale has come to.
    fn turn_tale_gate(&mut self) {
        let tale = |p: &&(Vec2, Door)| matches!(p.1, Door::Region(_) | Door::Between);
        let was: Vec<Door> = self.map.portals.iter().filter(tale).map(|p| p.1).collect();
        raise_town_gates(&mut self.map, &self.story);
        let now: Vec<(Vec2, Door)> = self.map.portals.iter().filter(tale).copied().collect();
        for (at, door) in now.into_iter().filter(|p| !was.contains(&p.1)) {
            self.props.retain(|p| p.pos.distance(at) > 150.0);
            self.effects.push(Effect::new(Shape::Pillar, at, crate::realm_ui::gate_color(door)));
            self.sfx.push(Sfx::Gate);
        }
    }

    /// Whether what a chapter of the nails asks for has been done, whenever that was.
    fn chapter_met(&self) -> bool {
        let s = &self.story;
        match s.now().goal {
            Goal::Named => s.name_heard,
            Goal::Win(site) => self.sites_won.get(site.slot()).is_some_and(|&w| w > 0),
            Goal::Road(n) => s.roads & (1 << n) != 0,
            Goal::Sworn => s.side != 0,
            Goal::Storms(n) => s.storm >= n,
            Goal::Quests(n) => s.errand >= n,
            Goal::Golden => s.golden >= crate::gold::GRANTED,
            Goal::Secret(n) => s.secrets & (1 << n) != 0,
            Goal::Speak | Goal::Slay(..) | Goal::Gather(..) | Goal::Champion(_) | Goal::Delve(_) | Goal::Cleanse(_) | Goal::Meet(_) | Goal::Free => false,
        }
    }

    pub fn open_talk(&mut self, lines: &'static [Line], ends: bool) {
        if !lines.is_empty() {
            self.talk = Some(Talk { lines, at: 0, age: 0.0, ends });
            self.player.move_target = None;
            self.player.vel = Vec2::ZERO;
        }
    }

    /// Turns to the next line, or closes the talk.
    pub fn next_line(&mut self) {
        let Some(t) = &mut self.talk else { return };
        t.at += 1;
        t.age = 0.0;
        self.sfx.push(Sfx::Click);
        if t.at >= t.lines.len() {
            let ends = t.ends;
            // Having spoken, Maera has rest to offer, and an oath.
            let maera = t.lines.last().is_some_and(|l| l.0 == Who::Maera) && self.story.name_heard && self.place == Place::Reach;
            self.talk = None;
            if maera {
                self.shop = Some(Shop { who: Who::Maera, age: 0.0, said: String::new() });
            }
            if ends {
                self.story.advance();
                self.reward_chapter();
            }
        }
    }

    /// Speaking with whoever the hero walks up to, once each time.
    fn greet(&mut self) {
        let at = self.player.pos;
        let still = self.near_folk.filter(|&i| self.map.folk[i].distance(at) < HAIL * 1.5);
        let near = still.or_else(|| self.map.folk.iter().position(|p| p.distance(at) < HAIL));
        // Running past is not a greeting, unless the captain has news.
        let news = near.is_some_and(|i| self.map.who[i] == Who::Maren) && self.story.now().goal == Goal::Speak;
        if near.is_none() {
            self.near_folk = None;
        } else if near != self.near_folk && (news || self.player.vel.length() < 20.0) {
            self.near_folk = near;
            if let Some(i) = near {
                self.meet(self.map.who[i]);
            }
        }
    }

    /// How far his aura has gone from the black flames he waits in to the light he wears once spoken to, from 0 to 1.
    pub fn duce_calm(&self) -> f32 {
        self.duce_heard.map_or(0.0, |t| ((self.time - t - 0.2) / 1.2).clamp(0.0, 1.0))
    }

    #[cfg(test)]
    pub fn walk_up_to(&mut self, who: Who) {
        self.meet(who);
    }

    /// The hero has walked up to one of the townsfolk.
    fn meet(&mut self, who: Who) {
        if self.story.now().goal == Goal::Meet(who) {
            self.story.storm_met |= who == Who::Dea;
            self.open_talk(self.story.now().after, true);
            return;
        }
        if who == Who::Figre {
            self.open_talk(if self.story.isle_open() { crate::story::FIGRE_JOINS } else { crate::story::FIGRE_WAITS }, false);
            return;
        }
        if who == Who::Maera {
            self.meet_maera();
            return;
        }
        if who == Who::Mask {
            self.meet_mask();
            return;
        }
        // Dea O'Duble says who he is once, and then has work.
        if who == Who::Dea && !self.story.storm_met {
            self.story.storm_met = true;
            self.save_wanted = true;
            self.open_talk(crate::story::DEA_GREETS, false);
            return;
        }
        if who == Who::Duce && self.duce_heard.is_none() {
            self.duce_heard = Some(self.time);
        }
        // Duce The Maker shows a hero round the lobby once, and then has quests. The last one makes him theirs to play.
        if who == Who::Duce && !self.story.duce_met {
            self.story.duce_met = true;
            self.save_wanted = true;
            self.open_talk(crate::story::DUCE_LESSON, false);
            return;
        }
        let tale = match who {
            Who::Mort => Some(crate::story::MORT_TALE),
            _ => None,
        };
        if let Some(lines) = tale {
            self.open_talk(lines, false);
            return;
        }
        if who != Who::Maren {
            self.shop = Some(Shop { who, age: 0.0, said: String::new() });
            self.player.move_target = None;
            self.player.vel = Vec2::ZERO;
            return;
        }
        let chapter = self.story.now();
        if chapter.goal == Goal::Speak {
            self.open_talk(chapter.after, true);
        } else {
            if chapter.goal == Goal::Free && self.nail_step().is_some() {
                self.open_talk(NAILS_HINT, false);
                return;
            }
            // One line of advice, fitted to where the tale stands.
            self.open_talk(hint_lines(self.story.chapter as usize, Who::Maren), false);
        }
    }

    /// The deepest the hero's gear should match, for what the smith sells.
    fn market(&self) -> u32 {
        self.depth.max(self.tier(Zone::Grotto))
    }
    pub fn price(&self, who: Who, choice: usize) -> u32 {
        let w = self.market();
        match (who, choice) {
            (Who::Tovin, 0) => 120 + 60 * w,
            (Who::Ysolde, 1..) => 60 + 20 * w,
            (Who::Maera, 0) => 40 + 15 * w,
            (Who::Fizz, _) => 250 + 120 * w,
            _ => 0,
        }
    }

    /// Takes up a trader's offer.
    pub fn buy(&mut self, choice: usize) {
        let Some(who) = self.shop.as_ref().map(|s| s.who) else { return };
        if who == Who::Mask {
            self.answer_mask(choice);
            return;
        }
        if who == Who::Dea {
            self.take_storm();
            return;
        }
        if who == Who::Duce {
            if choice == 1 {
                self.take_duce();
            } else {
                self.shop = None;
                self.open_talk(crate::story::DUCE_LESSON, false);
            }
            return;
        }
        let price = self.price(who, choice);
        if self.player.gold < price {
            if let Some(shop) = &mut self.shop {
                shop.said = "Not enough gold.".to_owned();
            }
            return;
        }
        if who == Who::Ysolde && choice > 0 && self.player.held.len() >= crate::blessings::CARRY {
            if let Some(shop) = &mut self.shop {
                shop.said = format!("You carry {} already. A soul can hold no more light than that. Go and use one.", crate::blessings::CARRY);
            }
            return;
        }
        self.player.gold -= price;
        let said = match (who, choice) {
            (Who::Tovin, _) => {
                let roll = self.rng.unit();
                let rarity = if roll < 0.10 { Rarity::Legendary } else if roll < 0.45 { Rarity::Rare } else { Rarity::Magic };
                let base = 4.0 + self.market() as f32 * 1.7 + self.player.level as f32;
                let item = crate::gear::Item::roll(&mut self.rng, rarity, base);
                self.sfx.push(if rarity == Rarity::Legendary { Sfx::Legendary } else { Sfx::Gold });
                self.take_item(item).0
            }
            (Who::Maera, 1) => {
                // The choice is put first; coming back from it, she takes the oath.
                self.seen |= LODGES_SEEN;
                self.shop = None;
                self.play_scene(5);
                self.pending_talk = Some((0.6, LODGES));
                return;
            }
            (Who::Maera, 2) => {
                self.shop = None;
                self.take_oath(Door::Maps);
                return;
            }
            (Who::Maera, _) => {
                self.player.ult = 100.0;
                self.sfx.push(Sfx::Bless);
                "Ultimate ready.".to_owned()
            }
            (Who::Fizz, _) => {
                let gem = crate::stones::Stone::ALL[self.rng.below(crate::stones::Stone::KINDS)];
                self.take_stone(gem);
                self.sfx.push(Sfx::Legendary);
                format!("Careful, still warm. One {}.", gem.name())
            }
            (Who::Silas, _) => {
                let gold: u32 = self.player.bag.drain(..).map(|i| i.gold() * 3 / 2).sum();
                self.player.gold += gold;
                if gold == 0 {
                    "Your bag is empty, friend. Come back heavier.".to_owned()
                } else {
                    self.sfx.push(Sfx::Gold);
                    format!("A pleasure. {gold} gold, and no questions.")
                }
            }
            (Who::Ysolde, 0) => {
                self.player.hp = self.player.max_hp;
                self.player.potions = 5;
                self.sfx.push(Sfx::Bless);
                "Whole again, and five potions in your belt.".to_owned()
            }
            _ => {
                let b = Blessing::ALL[(choice - 1).min(4)];
                self.player.keep(b);
                self.sfx.push(Sfx::Bless);
                format!("The {} is yours. Call it when you need it. You carry {} of {}.", b.title(), self.player.held.len(), crate::blessings::CARRY)
            }
        };
        self.save_wanted = true;
        if let Some(shop) = &mut self.shop {
            shop.said = said;
        }
    }

    /// What a death means to the tale.
    pub fn tale_kill(&mut self, e: &Enemy) {
        if e.boss && self.place == Place::Rift(Door::Map(Site::Throne)) {
            self.story_ends();
        }
        let here = self.place == Place::Reach;
        let zone = self.map.zone_at(e.pos);
        match self.story.now().goal {
            Goal::Slay(z, n) if here && z == zone => {
                self.story.count += 1;
                if self.story.count >= n {
                    self.finish_chapter();
                }
            }
            Goal::Gather(z, _) if here && z == zone => {
                if e.elite || self.rng.chance(0.45) {
                    self.tokens.push(self.map.slide(e.pos, 16.0));
                }
            }
            Goal::Champion(c) if here && e.name == Some(c.name()) => self.finish_chapter(),
            Goal::Delve(d) if e.boss && self.place == Place::Rift(d) => self.finish_chapter(),
            _ => {}
        }
    }

    /// Everything about the tale and the open world that moves with time.
    pub fn update_tale(&mut self, dt: f32) {
        self.update_story(dt);
        if let Some((left, lines)) = &mut self.pending_talk {
            *left -= dt;
            if *left <= 0.0 {
                let lines = *lines;
                self.pending_talk = None;
                self.open_talk(lines, false);
            }
        } else if self.talk.is_none() && self.shop.is_none() && self.pending_cut.is_none() && self.quest.depart.is_none() && !self.in_match()
            && self.chapter_met() && !self.enemies.iter().any(|e| e.awake && e.hp > 0.0 && e.pos.distance(self.player.pos) < 700.0) {
            self.finish_chapter();
        }
        if self.place == Place::Reach {
            self.update_secrets(dt);
        }
        if self.place != Place::Reach {
            let at = self.player.pos;
            self.update_errand(at, dt);
            // The Hidden Gate waits in the first level, for whoever has not sworn yet; the lobby is all gates.
            if self.map.land.is_some() && !self.in_match() || self.place == Place::Rift(Door::Map(Site::Cathedral)) && self.story.side != crate::story::OCCULTI {
                let at = self.player.pos;
                self.gates(at, dt);
            }
            if self.in_lobby() && self.online.is_none() {
                self.first_in_lobby();
                self.greet();
            }
            return;
        }
        let at = self.player.pos;
        let here = self.map.zone_at(at);
        if here != self.land {
            self.land = here;
            self.wave = self.tier(here);
        }
        for (i, _) in self.quest.visited.iter().enumerate().take(64).filter(|v| *v.1) {
            self.story.found |= 1 << i;
        }
        for (i, v) in self.quest.vaults.iter().enumerate() {
            if v.open.is_some() && !self.story.chest_open(i) {
                self.story.open_chest(i);
                self.save_wanted = true;
            }
        }

        // Nothing crosses the lamps of the town, and nothing follows to the ends of the world.
        let safe = self.map.rooms[TOWN_ROOM].reach(at) < 0.0;
        for e in &mut self.enemies {
            if safe || (e.awake && e.pos.distance(at) > UNSEEN) {
                e.awake = false;
                e.mood = Mood::Chase;
                e.vel = Vec2::ZERO;
                e.hp = e.max_hp;
            }
        }
        if safe {
            self.shots.clear();
            self.dangers.clear();
            self.blazes.clear();
            self.player.heal(self.player.max_hp * 0.2 * dt);
        }
        for i in 0..self.lairs.len() {
            if self.enemies.iter().any(|e| e.pack == i) {
                self.lairs[i] = 0.0;
            } else {
                self.lairs[i] += dt;
                if self.lairs[i] > RESPAWN && self.map.packs[i].pos.distance(at) > UNSEEN {
                    self.raise_pack(i);
                }
            }
        }

        self.waystones(at);
        self.altars(at);
        self.sacs(at);
        self.gates(at, dt);
        self.update_gold(at);
        self.light_arrow(at, dt);

        self.greet();
    }

    fn waystones(&mut self, at: Vec2) {
        for i in 1..self.map.stones.len() {
            let p = self.map.stones[i];
            if !self.story.stone_woken(i) && at.distance(p) < 120.0 {
                self.story.wake_stone(i);
                self.save_wanted = true;
                self.banner = "WAYSTONE WOKEN - TAP IT ON THE MAP TO TRAVEL".to_owned();
                self.banner_timer = 3.5;
                self.sfx.push(Sfx::Quest);
                self.sfx.push(Sfx::Bless);
                self.effects.push(Effect::new(Shape::Pillar, p, SKYBLUE));
                self.effects.push(Effect::new(Shape::Nova { radius: 180.0 }, p, SKYBLUE));
            }
        }
    }

    /// Leaps to a woken waystone, if nothing is at the hero's heels.
    pub fn travel(&mut self, i: usize) {
        if self.place != Place::Reach || i >= self.map.stones.len() || !self.story.stone_woken(i) {
            return;
        }
        let from = self.player.pos;
        if self.enemies.iter().any(|e| e.awake && e.pos.distance(from) < 600.0) {
            self.banner = "NOT WHILE YOU ARE BEING HUNTED".to_owned();
            self.banner_timer = 2.0;
        } else {
            let to = self.map.stones[i] + vec2(0.0, 80.0);
            self.set_down(to);
            self.near_folk = None;
            self.effects.push(Effect::new(Shape::Pillar, self.player.pos, SKYBLUE));
            self.sfx.push(Sfx::Gate);
        }
        self.map_open = false;
    }

    fn altars(&mut self, at: Vec2) {
        let Goal::Cleanse(n) = self.story.now().goal else { return };
        match self.altar_fight {
            None => {
                let next = self.map.altars.iter().enumerate().find(|(i, p)| !self.story.altar_done(*i) && at.distance(**p) < 100.0);
                let Some((i, &p)) = next else { return };
                self.altar_fight = Some(i);
                for k in 0..9 {
                    let a = TAU * k as f32 / 9.0;
                    let spot = self.map.trace(p + vec2(0.0, 70.0), p + vec2(a.cos() * 230.0, a.sin() * 180.0), 18.0);
                    self.spawn_at(spot, false, k == 0, DEFENDERS);
                    self.effects.push(Effect::new(Shape::Pillar, spot, Color::new(1.0, 0.25, 0.30, 1.0)));
                }
                self.banner = "THE ALTAR IS DEFENDED!".to_owned();
                self.banner_timer = 2.0;
                self.sfx.push(Sfx::Roar);
                self.feel.quake(8.0);
            }
            Some(i) => {
                if self.enemies.iter().any(|e| e.pack == DEFENDERS) {
                    return;
                }
                self.altar_fight = None;
                self.story.cleanse(i);
                self.story.count = (0..self.map.altars.len()).filter(|&k| self.story.altar_done(k)).count() as u32;
                self.save_wanted = true;
                let p = self.map.altars[i];
                self.effects.push(Effect::new(Shape::Pillar, p, GOLD));
                self.effects.push(Effect::new(Shape::Nova { radius: 260.0 }, p, GOLD));
                self.sfx.push(Sfx::Legendary);
                if self.story.count >= n {
                    self.finish_chapter();
                } else {
                    self.banner = format!("ALTAR CLEANSED  {}/{n}", self.story.count);
                    self.banner_timer = 2.5;
                }
            }
        }
    }

    fn sacs(&mut self, at: Vec2) {
        let Goal::Gather(_, n) = self.story.now().goal else { return };
        let before = self.tokens.len();
        self.tokens.retain(|t| t.distance(at) > 64.0);
        let got = (before - self.tokens.len()) as u32;
        if got == 0 {
            return;
        }
        self.story.count = (self.story.count + got).min(n);
        self.save_wanted = true;
        self.sfx.push(Sfx::Quest);
        burst(&mut self.particles, at, LIME, 20, 170.0);
        self.texts.push(FloatText { pos: at - vec2(0.0, 70.0), text: format!("Venom sac {}/{n}", self.story.count), life: 1.4, color: LIME });
        if self.story.count >= n {
            self.finish_chapter();
        }
    }

    fn gates(&mut self, at: Vec2, dt: f32) {
        let gate = self.map.portals.iter().find(|p| at.distance(p.0 + vec2(0.0, 44.0)) < 64.0).map(|p| p.1);
        let Some(door) = gate else {
            self.at_gate = 0.0;
            return;
        };
        if self.quest.depart.is_some() {
            return;
        }
        // The first time at either lodge's gate, with no oath taken, Maera puts the choice.
        if matches!(door, Door::Maps | Door::Shadow) && self.story.side == 0 && self.seen & LODGES_SEEN == 0 {
            self.seen |= LODGES_SEEN;
            self.play_scene(5);
            return;
        }
        let just_came = self.at_gate == 0.0;
        // The Ashen Chapel is reached only once a lodge holds the hero's name.
        if door == Door::Pilgrim && self.story.side == 0 && self.next_site() == Site::Chapel {
            if just_came {
                self.banner = "CHOOSE YOUR LODGE BEFORE THE ASHEN CHAPEL".to_owned();
                self.banner_timer = 3.0;
            }
            self.at_gate += dt;
            return;
        }
        let before = self.at_gate;
        self.at_gate += dt;
        if self.golden_gates(door, before) {
            return;
        }
        if !self.story.open(door) {
            if just_came {
                self.banner = "THE GATE IS SEALED - FOR NOW".to_owned();
                self.banner_timer = 2.5;
            }
        } else if matches!(door, Door::Maps | Door::Shadow) && self.story.side == 0 && self.at_gate < SWEAR_HOLD {
            // An oath that cannot be taken back is warned of, and asks for a long stand.
            let lodge = if door == Door::Shadow { "OCCULTI OPUS DEI" } else { "THE OATHKEEPERS" };
            self.banner = format!("SWEAR TO {lodge}? NO TURNING BACK - STAY TO SWEAR, WALK AWAY TO REFUSE");
            self.banner_timer = 0.5;
        } else if self.at_gate >= GATE_HOLD {
            self.take_oath(door);
            // Either path opens on the first level, or the one a hero has got to.
            self.diving = Some(match door {
                // Sworn inside the first level, the way leads on to the second.
                Door::Shadow if self.place != Place::Reach => Door::Map(Site::Cathedral.next().unwrap_or(Site::Cathedral)),
                Door::Maps | Door::Shadow | Door::Pilgrim => Door::Map(self.next_site()),
                _ => door,
            });
            self.quest.depart = Some(LEAVE);
            self.sfx.push(Sfx::Gate);
        }
    }

    /// Swears the hero to a gate's lodge, if they are sworn to none, and raises its gate in town.
    fn take_oath(&mut self, door: Door) {
        let Some(oath) = self.story.swear(door) else { return };
        self.banner = oath.to_owned();
        self.banner_timer = 3.0;
        self.save_wanted = true;
        if self.place == Place::Reach {
            raise_town_gates(&mut self.map, &self.story);
            let at = self.map.start + LODGE_GATE;
            self.props.retain(|p| p.pos.distance(at) > 150.0);
            self.effects.push(Effect::new(Shape::Pillar, at, GOLD));
            self.sfx.push(Sfx::Gate);
        }
        crate::phone::film(if door == Door::Shadow { "joining_occulti_opus_dei_gated_lodge" } else { "joining_oathkeepers_gated_lodge" }, "");
    }

    /// Whether the choice of lodges has been put to this hero.
    pub fn lodges_heard(&self) -> bool {
        self.seen & LODGES_SEEN != 0
    }

    /// Where the tale says to go next, for the arrow by the hero's feet.
    pub fn tale_goal(&self) -> Option<(Vec2, Color)> {
        let at = self.player.pos;
        let amber = crate::gold::ARROW;
        if self.golden_road() {
            return self.golden_goal().map(|p| (p, amber));
        }
        let walk = |p: Vec2| self.map.trek(&self.flow, p).unwrap_or(f32::MAX);
        let nearest = |all: &mut dyn Iterator<Item = Vec2>| all.min_by(|a, b| walk(*a).total_cmp(&walk(*b)));
        let throne = |zone: Zone| self.map.thrones.iter().find(|t| t.1 == zone).map(|t| t.0);
        // While something is at hand there is no need of an arrow.
        let busy = self.enemies.iter().any(|e| e.awake && e.pos.distance(at) < 600.0);
        let prey = |zone: Zone| {
            let near = self.enemies.iter().filter(|e| self.map.zone_at(e.pos) == zone).map(|e| e.pos);
            nearest(&mut near.into_iter()).or_else(|| throne(zone).or_else(|| self.map.altars.first().copied()))
        };
        let gate = |door: Door| self.map.portals.iter().find(|p| p.1 == door).map(|p| p.0 + vec2(0.0, 60.0));
        let person = |who: Who| self.map.who.iter().position(|&w| w == who).map(|i| self.map.folk[i]);
        let to = match self.story.now().goal {
            Goal::Speak => self.map.folk.first().copied(),
            Goal::Slay(z, _) => if busy && self.land == z { None } else { prey(z) },
            Goal::Gather(z, _) => nearest(&mut self.tokens.iter().copied()).or_else(|| if busy && self.land == z { None } else { prey(z) }),
            Goal::Champion(c) => self.enemies.iter().find(|e| e.name == Some(c.name())).map(|e| e.pos).or_else(|| throne(c.zone())),
            Goal::Delve(d) => self.map.portals.iter().find(|p| p.1 == d).map(|p| p.0 + vec2(0.0, 60.0)),
            Goal::Cleanse(_) => {
                let left = self.map.altars.iter().enumerate().filter(|a| !self.story.altar_done(a.0)).map(|a| *a.1);
                if self.altar_fight.is_some() { None } else { nearest(&mut left.into_iter()) }
            }
            Goal::Road(n) => gate(if n >= crate::map::lands::MAPS { Door::Region(n) } else { Door::Oblivion }),
            Goal::Storms(_) => person(Who::Dea),
            Goal::Meet(who) => person(who).or_else(|| gate(Door::Golden)),
            Goal::Golden | Goal::Quests(_) => person(Who::Mask).or_else(|| gate(Door::Golden)),
            Goal::Secret(n) => self.map.secrets.iter().find(|d| d.which == usize::from(n)).map(|d| d.shelf + vec2(0.0, 52.0)),
            Goal::Free | Goal::Named | Goal::Win(_) | Goal::Sworn => {
                let maera = || self.map.who.iter().position(|&w| w == Who::Maera).map(|i| self.map.folk[i]);
                match self.nail_step() {
                    Some(Step::Maera | Step::Lodge) => maera(),
                    Some(Step::Gate(_)) => self.map.portals.iter().find(|p| p.1 == Door::Pilgrim).map(|p| p.0 + vec2(0.0, 60.0)),
                    None => None,
                }
            }
        };
        to.map(|p| (p, amber))
    }

    /// How many of the eight nails' shards the hero has claimed.
    pub fn shards(&self) -> usize {
        Site::ALL.iter().filter(|s| s.nail().is_some() && self.sites_won.get(s.slot()).is_some_and(|&w| w > 0)).count()
    }

    /// The next step of the tale of the nails, once the captain has nothing more to ask.
    fn nail_step(&self) -> Option<Step> {
        let nails = match self.story.now().goal {
            Goal::Free => !self.story.story_complete,
            Goal::Named | Goal::Win(_) | Goal::Sworn => true,
            _ => false,
        };
        if !nails {
            None
        } else if !self.story.name_heard {
            Some(Step::Maera)
        } else if self.story.side == 0 && (self.next_site() == Site::Chapel || self.story.now().goal == Goal::Sworn) {
            Some(Step::Lodge)
        } else {
            Some(Step::Gate(self.next_site()))
        }
    }

    /// The title of the chapter the tale has come to.
    pub fn chapter_title(&self) -> &'static str {
        if self.golden_road() { "What Is Golden" } else if self.story.now().goal == Goal::Free && self.nail_step().is_some() { "The Eight Nails" } else { self.story.now().title }
    }

    /// The same with its number, for as long as there are chapters left.
    pub fn chapter_line(&self) -> String {
        let (at, all) = (usize::from(self.story.chapter) + 1, crate::story::CHAPTERS.len() - 1);
        if self.golden_road() || at > all { self.chapter_title().to_owned() } else { format!("Chapter {at} of {all}:  {}", self.chapter_title()) }
    }

    /// The task in hand, with how far along it is.
    pub fn task(&self) -> String {
        if self.golden_road() {
            return self.golden_task();
        }
        if let Some(step) = self.nail_step() {
            return match step {
                Step::Maera => "Speak with Maera Vane".to_owned(),
                Step::Lodge => "Choose who holds your name: Maera Vane, or The Hidden Gate".to_owned(),
                Step::Gate(site) => format!("Through The Pilgrim's Gate: {}", site.title()),
            };
        }
        let c = self.story.now();
        match c.goal {
            Goal::Slay(_, n) | Goal::Gather(_, n) | Goal::Cleanse(n) => format!("{}  {}/{n}", c.task, self.story.count),
            Goal::Storms(n) => format!("{}  {}/{n}", c.task, self.story.storm.min(n)),
            Goal::Quests(n) => format!("{}  {}/{n}", c.task, self.story.errand.min(n)),
            _ => c.task.to_owned(),
        }
    }

    /// The name over the screen for where the hero is.
    pub fn whereabouts(&self) -> String {
        match self.place {
            Place::Reach => land(self.land).to_owned(),
            Place::Rift(Door::Deep) if self.peril != Peril::Ashen => format!("RIFT {}  -  {}", self.wave, self.peril.name()),
            Place::Rift(Door::Deep | Door::Throne) => format!("RIFT {}", self.wave),
            Place::Rift(Door::Furnace) => "THE FURNACE DEEP".to_owned(),
            Place::Rift(Door::Map(site)) => site.title().to_uppercase(),
            Place::Rift(Door::Maps) => "THE OATHKEEPERS GATE".to_owned(),
            Place::Rift(Door::Shadow) => "THE HIDDEN GATE".to_owned(),
            Place::Rift(Door::Pilgrim) => "THE PILGRIM'S GATE".to_owned(),
            Place::Rift(Door::Golden) => "THE GOLDEN GATE".to_owned(),
            Place::Rift(Door::Region(n)) => self.errand_place().map(str::to_uppercase).or_else(|| self.errand_title()).unwrap_or_else(|| crate::map::lands::called(n).to_uppercase()),
            Place::Rift(Door::Between) => "THE INTER-DIMENSIONAL PLANE".to_owned(),
            Place::Rift(Door::Oblivion) => "THE OBLIVION GATE".to_owned(),
            Place::Rift(Door::Companions | Door::Match(_) | Door::Home) => "THE LOBBY".to_owned(),
        }
    }
}

/// A step of the tale of the nails.
enum Step {
    Maera,
    Lodge,
    Gate(Site),
}

/// Where the gate to the lands of the tale stands in town, from where a hero arrives.
pub const TALE_GATE: Vec2 = Vec2::new(550.0, 400.0);
/// Where the Inter-Dimensional Gate stands, from the same place: between Dea O'Duble, the Golden Gate and the circle.
pub const BETWEEN_GATE: Vec2 = Vec2::new(390.0, -396.0);
/// Where the gate to the Isle Of Ruins stands once Malachor has fallen, from the same place: south of the Oblivion Gate.
pub const ISLE_GATE: Vec2 = Vec2::new(1000.0, -80.0);
/// Where a lodge's gate stands, from the same place.
pub const LODGE_GATE: Vec2 = Vec2::new(900.0, 334.0);

/// The captain's advice while the nails still stand.
const NAILS_HINT: &[Line] = &[(Who::Maren, "The seals only ever held a door. It is the eight nails that hold the Rift. Speak with Maera Vane.")];

/// The script's line for the choice of lodges.
const LODGES: &[Line] = &[(Who::Maera, "Two lodges. Two locks for the same door. Choose who holds your name when you cannot.")];

/// Stands the gates in town that a hero's own tale has opened: Pilgrim's Gate once Maera has opened
/// it, and the gate of their lodge once they have sworn. Until then there is no such gate at all.
pub fn raise_town_gates(map: &mut Map, story: &Story) {
    map.regate(|map| stand_town_gates(map, story));
}

fn stand_town_gates(map: &mut Map, story: &Story) {
    crate::gold::stand_gates(map, story);
    let start = map.start;
    map.portals.retain(|p| !matches!(p.1, Door::Region(_) | Door::Between));
    let mut raise = |at: Vec2, door: Door| {
        if !map.portals.iter().any(|p| p.1 == door) {
            map.portals.push((at, door));
        }
    };
    if let Some(n) = story.tale_land() {
        raise(start + TALE_GATE, Door::Region(n));
    }
    if story.isle_open() {
        raise(start + ISLE_GATE, Door::Region(crate::map::lands::ISLE));
    }
    if story.deep_open() {
        raise(start + BETWEEN_GATE, Door::Between);
    }
    if story.name_heard {
        // Behind Maera.
        raise(start - vec2(380.0, 640.0), Door::Pilgrim);
    }
    match story.side {
        crate::story::OATHKEEPER => raise(start + LODGE_GATE, Door::Maps),
        crate::story::OCCULTI => raise(start + LODGE_GATE, Door::Shadow),
        _ => {}
    }
}

/// Set among the scenes a hero has seen once the choice of lodges has been put to them.
const LODGES_SEEN: u32 = 1 << 29;

/// The captain's advice for a chapter, as something that can be said.
pub fn hint_lines(chapter: usize, who: Who) -> &'static [Line] {
    use std::sync::OnceLock;
    static HINTS: OnceLock<Vec<[[Line; 1]; 2]>> = OnceLock::new();
    let all = HINTS.get_or_init(|| crate::story::CHAPTERS.iter().map(|c| [[(Who::Maren, c.hint)], [(Who::Mask, c.hint)]]).collect());
    &all[chapter.min(all.len() - 1)][usize::from(who == Who::Mask)]
}

#[cfg(test)]
mod hidden_gate {
    use super::*;
    use crate::player::Class;

    #[test]
    fn the_tale_of_the_nails_moves_on_by_what_has_been_done() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        g.story.chapter = crate::story::NAILS;
        let steps = |g: &mut Game| {
            for _ in 0..120 {
                (g.talk, g.pending_cut) = (None, None);
                g.enemies.clear();
                g.update_tale(1.0 / 20.0);
            }
        };
        steps(&mut g);
        assert_eq!(g.story.chapter, 9, "nothing done, nothing told");
        g.story.name_heard = true;
        steps(&mut g);
        assert_eq!(g.story.now().goal, Goal::Win(Site::Forge));
        // Nails already won are told of one after another, and the gate of the tale rises.
        g.sites_won = vec![1; Site::ALL.len()];
        steps(&mut g);
        steps(&mut g);
        assert_eq!(g.story.now().goal, Goal::Road(11));
        let gate = |g: &Game| g.map.portals.iter().find(|p| matches!(p.1, Door::Region(_))).copied();
        let (at, door) = gate(&g).expect("it stands in town");
        assert_eq!(door, Door::Region(11));
        assert!(g.tale_goal().is_some_and(|p| p.0.distance(at) < 100.0));
        g.enter_rift(door);
        assert!(g.map.region() == Some(11) && g.whereabouts() == "THE BURIED DESERT CITY");
        g.enemies.clear();
        g.quest.toll = g.quest.whole();
        g.raise_warden();
        assert!(g.enemies.iter().any(|e| e.boss && e.kind == crate::actors::Foe::Skelezar));
        g.pay_toll(1.0, true);
        assert!(g.banner.contains("STORY LANDS 1 OF 5"));
        g.enter_reach(Some(door));
        assert!(g.player.pos.distance(at) < 300.0, "back by the gate they left by");
        steps(&mut g);
        steps(&mut g);
        assert_eq!(g.story.now().goal, Goal::Road(12), "the stone, chain and sky nails were won before");
        assert_eq!(gate(&g).map(|p| p.1), Some(Door::Region(12)));
    }

    #[test]
    fn nobody_walks_through_a_gate_whenever_it_was_raised() {
        for side in [crate::story::OCCULTI, crate::story::OATHKEEPER] {
            let mut m = Map::world(7);
            let story = Story { chapter: 13, golden: 6, side, name_heard: true, roads: u32::MAX, ..Default::default() };
            raise_town_gates(&mut m, &story);
            assert!(m.portals.len() > 6, "{:?}", m.portals);
            for &(at, door) in &m.portals {
                for x in [-50.0, 0.0, 50.0] {
                    assert!(m.free(at + vec2(x, 0.0)) < 0.0, "{door:?} can be walked through at {x}");
                }
                // And it can still be walked up to.
                assert!(m.free(at + vec2(0.0, 58.0)) > 10.0, "{door:?}");
            }
        }
    }

    #[test]
    fn there_is_room_for_the_gate_of_the_tale() {
        for seed in 1..12 {
            let mut m = Map::world(seed);
            for (chapter, door) in [(13, Door::Region(11)), (37, Door::Between), (37, Door::Region(crate::map::lands::ISLE))] {
            raise_town_gates(&mut m, &Story { chapter, golden: 6, roads: 1 << crate::map::lands::FORTRESS, ..Default::default() });
            let at = m.portals.iter().find(|p| p.1 == door).expect("it stands").0;
            if seed < 3 { println!("{door:?} {at:?}"); }
            assert!(m.free(at + vec2(0.0, 44.0)) > 12.0 && m.free(at + vec2(0.0, 180.0)) > 20.0, "{seed}: {}", m.free(at + vec2(0.0, 44.0)));
            assert!(m.folk.iter().chain(&m.stones).all(|p| p.distance(at) > 190.0), "{seed}: too close to somebody");
            assert!(m.portals.iter().all(|p| p.1 == door || p.0.distance(at) > 260.0), "{seed}: {door:?} stands on another gate");
            }
        }
    }

    #[test]
    fn the_isle_is_hidden_until_the_giant_falls_and_leads_home_to_its_own_gate() {
        use crate::map::lands::{FORTRESS, ISLE};
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        let gate = |g: &Game| g.map.portals.iter().find(|p| p.1 == Door::Region(ISLE)).map(|p| p.0);
        assert!(gate(&g).is_none());
        g.enter_rift(Door::Region(FORTRESS));
        (g.enemies, g.quest.toll) = (Vec::new(), g.quest.whole());
        g.raise_warden();
        g.pay_toll(1.0, true);
        assert!(g.banner.contains("SECRET GATE"));
        g.enter_reach(Some(Door::Region(FORTRESS)));
        let at = gate(&g).expect("it has risen");
        g.enter_rift(Door::Region(ISLE));
        assert_eq!(g.whereabouts(), "ISLE OF RUINS");
        (g.enemies, g.quest.toll) = (Vec::new(), g.quest.whole());
        g.raise_warden();
        g.pay_toll(1.0, true);
        assert!(g.story.roads & (1 << ISLE) != 0 && crate::journey::story_lands(&g.story) == 0);
        g.enter_reach(Some(Door::Region(ISLE)));
        assert!(g.player.pos.distance(at) < 300.0);
    }

    #[test]
    fn a_lodge_has_no_gate_in_town_until_the_hero_swears_to_it() {
        let lodge = |g: &Game| g.map.portals.iter().filter(|p| matches!(p.1, Door::Maps | Door::Shadow)).map(|p| p.1).collect::<Vec<_>>();
        let mut g = Game::new(Class::Barbarian);
        g.enter_reach(None);
        assert!(lodge(&g).is_empty(), "no gate, so nothing to see, touch or find on the map");
        g.story.name_heard = true;
        g.shop = Some(Shop { who: Who::Maera, age: 0.0, said: String::new() });
        g.player.gold = 0;
        g.buy(1);
        assert!(g.lodges_heard() && g.story.side == 0 && g.pending_cut.is_some(), "the choice is put before the oath");
        g.shop = Some(Shop { who: Who::Maera, age: 0.0, said: String::new() });
        g.buy(2);
        assert_eq!((g.story.side, lodge(&g)), (crate::story::OATHKEEPER, vec![Door::Maps]), "it stands at once");
        assert!(g.map.free(g.map.start + LODGE_GATE + vec2(0.0, 44.0)) > 20.0, "and can be walked into");
        g.enter_reach(None);
        assert_eq!(lodge(&g), [Door::Maps]);
        // The other lodge never raises it.
        let mut g = Game::new(Class::Barbarian);
        g.story.side = crate::story::OCCULTI;
        g.enter_reach(None);
        assert_eq!(lodge(&g), [Door::Shadow]);
    }

    #[test]
    fn the_last_level_of_pilgrims_gate_opens_3d() {
        let mut g = Game::new(Class::Monk);
        g.site_won(Site::Cathedral);
        assert!(!g.story.pilgrims_gate_defeated);
        g.site_won(Site::Throne);
        assert!(g.story.pilgrims_gate_defeated);
    }

    #[test]
    fn standing_in_it_on_level_one_swears_the_hero_for_good() {
        let mut g = Game::new(Class::Monk);
        g.enter_rift(Door::Map(Site::Cathedral));
        let gate = g.map.portals.iter().find(|p| p.1 == Door::Shadow).expect("level one hides it").0;
        assert!(g.map.free(gate + vec2(0.0, 44.0)) > 20.0);
        g.enemies.clear();
        g.player.pos = gate + vec2(0.0, 44.0);
        // A short stand only warns.
        for _ in 0..60 {
            g.update_tale(1.0 / 30.0);
        }
        assert_eq!(g.story.side, 0);
        for _ in 0..120 {
            g.update_tale(1.0 / 30.0);
        }
        assert_eq!(g.story.side, crate::story::OCCULTI);
        assert!(!g.story.open(Door::Maps));
    }
}
