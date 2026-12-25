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
use crate::story::{land, Champ, Door, Goal, Line, Place, Who, WARDEN_GREETS};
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
            Zone::Shrine | Zone::Frost | Zone::Crater | Zone::Throne | Zone::Bone | Zone::Coast | Zone::Glass | Zone::Sky => 4,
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
        self.inside = false;
        self.land = Zone::Hall;
        self.wave = self.tier(Zone::Hall);
        self.map = Map::world(self.story.seed);
        self.clear_floor();
        self.map.recall(self.story.found);
        self.props = self.map.clutter(&mut self.rng);
        // To one of the shadow's own, the town's road to the levels is The Hidden Gate.
        if self.story.side == crate::story::OCCULTI {
            for p in self.map.portals.iter_mut().filter(|p| p.1 == Door::Maps) {
                p.1 = Door::Shadow;
            }
        }
        let banner = if self.story.side == crate::story::OCCULTI { Door::Shadow } else { Door::Maps };
        let from = from.map(|d| if matches!(d, Door::Map(_) | Door::Maps) { banner } else { d });
        let gate = from.and_then(|d| self.map.portals.iter().find(|p| p.1 == d));
        let at = gate.map_or(self.map.start, |p| p.0 + vec2(0.0, 180.0));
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
        self.open_pilgrim_gate();
    }

    /// Where the Painted Gate leads.
    pub fn next_site(&self) -> Site {
        Site::ALL.get(self.painted).copied().unwrap_or(Site::ALL[0])
    }

    /// Goes down through a gate.
    pub fn enter_rift(&mut self, door: Door) {
        self.place = Place::Rift(door);
        self.inside = false;
        self.wave = match door {
            Door::Deep => self.depth,
            // Each painted level is a little harder than the one before it.
            Door::Map(site) => self.depth.max(1) + site.level() as u32,
            Door::Maps | Door::Shadow | Door::Pilgrim => self.depth.max(1),
            Door::Furnace => self.tier(Zone::Forge),
            Door::Throne => self.tier(Zone::Hall) + 4,
        };
        self.enter_floor();
        match door {
            Door::Map(site) => {
                if !self.scripted_arrival(site) {
                    self.cut_to(0.0, Cut::Gate(site));
                }
            }
            Door::Throne => self.cut_to(0.0, Cut::Throne),
            _ => {}
        }
        if door == Door::Throne {
            if let Some(boss) = self.enemies.iter_mut().find(|e| e.boss) {
                boss.name = Some(Who::Warden.name());
                boss.kind = crate::actors::Foe::Guardian;
                boss.gait.solid = false;
                // The end of the tale should last longer than any Guardian.
                boss.max_hp *= 1.2;
                boss.hp = boss.max_hp;
            }
            if self.story.now().goal == Goal::Delve(Door::Throne) {
                self.pending_talk = Some((1.2, WARDEN_GREETS));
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
            Champ::Ferryman => (Foe::Skeleton, Affix::Warded, 2.0),
            Champ::Skitter => (Foe::Spider, Affix::Teeming, 1.8),
            Champ::Prophet => (Foe::Cultist, Affix::Stormcaller, 2.4),
        };
        let e = &mut self.enemies[i];
        e.kind = kind;
        e.gait.solid = kind.modelled();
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
        if self.story.now().goal == Goal::Delve(Door::Throne) {
            self.cut_to(1.5, Cut::Ending);
        }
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
            self.talk = None;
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

    /// The hero has walked up to one of the townsfolk.
    fn meet(&mut self, who: Who) {
        if who == Who::Maera {
            self.meet_maera();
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
            // One line of advice, fitted to where the tale stands.
            self.open_talk(hint_lines(self.story.chapter as usize), false);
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
            (Who::Bram, _) => 40 + 15 * w,
            (Who::Fizz, _) => 250 + 120 * w,
            _ => 0,
        }
    }

    /// Takes up a trader's offer.
    pub fn buy(&mut self, choice: usize) {
        let Some(who) = self.shop.as_ref().map(|s| s.who) else { return };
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
            (Who::Bram, _) => {
                self.player.ult = 100.0;
                self.sfx.push(Sfx::Bless);
                "Down in one. You feel you could tear the roof off.".to_owned()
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
        }
        if self.place != Place::Reach {
            // The Hidden Gate waits in the first level, for whoever has not sworn yet.
            if self.place == Place::Rift(Door::Map(Site::Cathedral)) && self.story.side != crate::story::OCCULTI {
                let at = self.player.pos;
                self.gates(at, dt);
            }
            return;
        }
        if self.inside {
            self.greet();
            self.doors(dt);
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

        self.greet();
        self.doors(dt);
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
        // Story mode reaches the Ashen Chapel only once a lodge holds the hero's name.
        if door == Door::Pilgrim && self.story.side == 0 && self.next_site() == Site::Chapel {
            if just_came {
                self.banner = "CHOOSE YOUR LODGE BEFORE THE ASHEN CHAPEL".to_owned();
                self.banner_timer = 3.0;
            }
            self.at_gate += dt;
            return;
        }
        self.at_gate += dt;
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
            if let Some(oath) = self.story.swear(door) {
                self.banner = oath.to_owned();
                self.banner_timer = 3.0;
                self.save_wanted = true;
                crate::phone::film(if door == Door::Shadow { "joining_occulti_opus_dei_gated_lodge" } else { "joining_oathkeepers_gated_lodge" }, "");
            }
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

    /// Where the tale says to go next, for the arrow by the hero's feet.
    pub fn tale_goal(&self) -> Option<(Vec2, Color)> {
        if self.inside {
            return None;
        }
        let at = self.player.pos;
        let amber = Color::new(1.0, 0.82, 0.30, 1.0);
        let walk = |p: Vec2| self.map.trek(&self.flow, p).unwrap_or(f32::MAX);
        let nearest = |all: &mut dyn Iterator<Item = Vec2>| all.min_by(|a, b| walk(*a).total_cmp(&walk(*b)));
        let throne = |zone: Zone| self.map.thrones.iter().find(|t| t.1 == zone).map(|t| t.0);
        // While something is at hand there is no need of an arrow.
        let busy = self.enemies.iter().any(|e| e.awake && e.pos.distance(at) < 600.0);
        let prey = |zone: Zone| {
            let near = self.enemies.iter().filter(|e| self.map.zone_at(e.pos) == zone).map(|e| e.pos);
            nearest(&mut near.into_iter()).or_else(|| throne(zone).or_else(|| self.map.altars.first().copied()))
        };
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
            Goal::Free => None,
        };
        to.map(|p| (p, amber))
    }

    /// The task in hand, with how far along it is.
    pub fn task(&self) -> String {
        let c = self.story.now();
        match c.goal {
            Goal::Slay(_, n) | Goal::Gather(_, n) | Goal::Cleanse(n) => format!("{}  {}/{n}", c.task, self.story.count),
            _ => c.task.to_owned(),
        }
    }

    /// The name over the screen for where the hero is.
    pub fn whereabouts(&self) -> String {
        match self.place {
            Place::Reach if self.inside => crate::tavern::NAME.to_uppercase(),
            Place::Reach => land(self.land).to_owned(),
            Place::Rift(Door::Deep) if self.peril != Peril::Ashen => format!("RIFT {}  -  {}", self.wave, self.peril.name()),
            Place::Rift(Door::Deep) => format!("RIFT {}", self.wave),
            Place::Rift(Door::Furnace) => "THE FURNACE DEEP".to_owned(),
            Place::Rift(Door::Throne) => "THE WARDEN'S THRONE".to_owned(),
            Place::Rift(Door::Map(site)) => site.title().to_uppercase(),
            Place::Rift(Door::Maps) => "OATHKEEPERS PATH".to_owned(),
            Place::Rift(Door::Shadow) => "THE HIDDEN GATE".to_owned(),
            Place::Rift(Door::Pilgrim) => "PILGRIM'S GATE".to_owned(),
        }
    }
}

/// Set among the scenes a hero has seen once the choice of lodges has been put to them.
const LODGES_SEEN: u32 = 1 << 29;

/// The captain's advice for a chapter, as something that can be said.
fn hint_lines(chapter: usize) -> &'static [Line] {
    use std::sync::OnceLock;
    static HINTS: OnceLock<Vec<[Line; 1]>> = OnceLock::new();
    let all = HINTS.get_or_init(|| crate::story::CHAPTERS.iter().map(|c| [(Who::Maren, c.hint)]).collect());
    &all[chapter.min(all.len() - 1)]
}

#[cfg(test)]
mod hidden_gate {
    use super::*;
    use crate::player::Class;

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
