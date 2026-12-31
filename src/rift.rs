//! The flow of a floor: sleeping packs, the way to the gate, shrines, guarded vaults, the
//! gilded thief, and the step to the next Rift.

use macroquad::prelude::*;

use crate::art::{mix, GOLD};
use crate::actors::Foe;
use crate::boons::{Blessing, Boon};
use crate::enemy::{GUARDS, LONE};
use crate::fx::{burst, Effect, FloatText, Shape};
use crate::game::{Game, TAU};
use crate::loot::{Coin, Rarity};
use crate::map::painted::{ARENA, EAST, TRIGGER, WEST};
use crate::map::{Flow, Ground, Map, Role};
use crate::sound::Sfx;
use crate::stones::Peril;
use crate::story::{Door, Place};
use crate::zones::{theme, Zone};

pub struct Shrine {
    pub pos: Vec2,
    pub blessing: Blessing,
    /// Seconds since it was touched.
    pub used: Option<f32>,
}

/// A locked chest whose guardians have to be beaten first.
pub struct Vault {
    pub pos: Vec2,
    /// Waves of guardians still to come; `None` until it is touched.
    pub waves: Option<u8>,
    pub open: Option<f32>,
}

/// How far along the floor is.
#[derive(Default)]
pub struct Quest {
    /// Progress and what it takes to open the gate.
    pub toll: f32,
    pub goal: f32,
    pub boss: bool,
    /// Seconds since the gate opened.
    pub open: Option<f32>,
    pub surged: bool,
    pub shrines: Vec<Shrine>,
    pub vaults: Vec<Vault>,
    /// Boons on offer at the gate.
    pub offer: Vec<Boon>,
    /// Real seconds they have been on screen.
    pub offer_age: f32,
    /// Counts down to the next floor once a boon is taken.
    pub depart: Option<f32>,
    /// Seconds since this floor began.
    pub age: f32,
    /// Rooms the hero has walked into.
    pub visited: Vec<bool>,
    /// The room whose name is on show, and for how long.
    pub place: (usize, f32),
}

/// How long the picture takes to fade out when leaving a floor.
pub const LEAVE: f32 = 0.7;

/// The share of a floor's monsters that opens the gate where no Guardian holds it.
const SHARE: f32 = 0.70;

impl Quest {
    pub fn share(&self) -> f32 {
        (self.toll / self.goal.max(1.0)).clamp(0.0, 1.0)
    }
    /// The worth of everyone who was on the floor to begin with.
    pub fn whole(&self) -> f32 {
        self.goal / SHARE
    }
    pub fn choosing(&self) -> bool {
        !self.offer.is_empty() && self.depart.is_none()
    }
}

impl Game {
    /// Sweeps away everything that belonged to the place being left.
    pub fn clear_floor(&mut self) {
        self.floor_new = true;
        self.save_wanted = true;
        self.wind_spent = false;
        self.props = self.map.clutter(&mut self.rng);
        self.enemies.clear();
        self.projectiles.clear();
        self.shots.clear();
        self.dangers.clear();
        self.blazes.clear();
        self.loot.clear();
        self.orbs.clear();
        self.fallen_stones.clear();
        self.coins.clear();
        self.corpses.clear();
        self.gibs.clear();
        self.decals.clear();
        self.effects.clear();
        self.particles.clear();
        self.texts.clear();
        self.fuses.clear();
        self.works = Default::default();
        self.flow = Flow::default();
        self.path = Flow::default();
        self.lead = Flow::default();
        self.guide = None;
        self.ghost_boss = 1.0;
        self.talk = None;
        self.pending_talk = None;
        self.shop = None;
        self.near_folk = None;
        self.tokens.clear();
        self.lairs.clear();
        self.altar_fight = None;
        self.hunt = Default::default();
        self.diving = None;
        self.at_gate = 0.0;
        self.returned = false;
        self.sealed = false;
    }

    /// Puts the hero on the floor at a place, facing the camera.
    pub fn set_down(&mut self, at: Vec2) {
        let p = &mut self.player;
        p.pos = self.map.slide(at, 18.0);
        p.vel = Vec2::ZERO;
        p.move_target = None;
        p.facing = vec2(0.0, 1.0);
        let at = p.pos;
        self.cut_camera();
        self.map.lead(&mut self.flow, at);
        self.map.explore(at);
    }

    /// Builds the floor for the current Rift and sets the hero down at its start.
    pub fn enter_floor(&mut self) {
        self.pending = None;
        if self.place == Place::Reach {
            self.place = Place::Rift(Door::Deep);
        }
        let door = match self.place {
            Place::Rift(door) => door,
            Place::Reach => Door::Deep,
        };
        if door == Door::Deep {
            let before = self.depth;
            self.depth = self.wave;
            self.new_peril = Peril::ALL.into_iter().find(|p| (before + 1..=self.depth).contains(&p.opens_at())).or(self.new_peril);
        }
        let seed = u64::from(self.rng.below(u32::MAX as usize) as u32) | (u64::from(self.wave) << 32);
        self.lay_floor(seed);
    }

    /// Lays the floor grown from `seed` for the gate and depth the hero is at.
    pub fn lay_floor(&mut self, seed: u64) {
        let door = match self.place {
            Place::Rift(door) => door,
            Place::Reach => Door::Deep,
        };
        // The gates of the tale lead to a Guardian whatever the depth, under their own land.
        let lobby = door == Door::Companions;
        let boss = !lobby && (door != Door::Deep || self.wave.is_multiple_of(5));
        let only = match door {
            Door::Deep | Door::Throne => None,
            Door::Furnace => Some(Zone::Forge),
            Door::Maps | Door::Shadow | Door::Pilgrim | Door::Golden | Door::Companions | Door::Match(_) | Door::Region(_) | Door::Oblivion | Door::Between | Door::Home | Door::Map(_) => None,
        };
        self.floor_seed = seed;
        self.map = match door {
            Door::Map(site) => Map::site(site, seed),
            Door::Companions => Map::lobby(),
            Door::Region(n) => Map::of_region(n, seed),
            _ => Map::floor(seed, self.wave, boss, only),
        };
        // Back from a side quest, a hero stands before whoever sent them.
        let (homeward, giver) = (lobby && self.hunt.job.homeward, self.hunt.job.giver);
        self.clear_floor();
        self.set_down(self.giver_stands(giver).filter(|_| homeward).map_or(self.map.start, |p| p + vec2(40.0, 170.0)));
        self.near_folk = self.map.folk.iter().position(|p| p.distance(self.player.pos) < crate::realm::HAIL);
        if homeward && giver == crate::errands::Giver::Duce && self.duces_done() {
            self.pending_talk = Some((0.8, crate::story::DUCE_JOINS));
        }

        let shrines = self.map.shrines.iter().map(|&pos| Shrine { pos, blessing: Blessing::ALL[self.rng.below(5)], used: None }).collect();
        let vaults = self.map.vaults.iter().map(|&pos| Vault { pos, waves: None, open: None }).collect();
        self.quest = Quest { boss, shrines, vaults, visited: vec![false; self.map.rooms.len()], place: (0, 3.2), ..Default::default() };
        if lobby {
            self.quest.goal = f32::MAX;
        } else {
            self.populate(boss);
        }
        self.begin_errand();
        self.duce_heard = None;
        self.fight = 0.0;
        let zone = theme(self.map.zone_at(self.player.pos));
        self.banner = match door {
            _ if self.on_errand() => std::mem::take(&mut self.banner),
            Door::Deep => format!("RIFT {}  -  {}", self.wave, zone.name),
            Door::Map(site) => format!("{}  -  {}", site.title().to_uppercase(), site.hazard()),
            _ => self.whereabouts(),
        };
        self.banner_timer = 3.0;
        let at = self.player.pos;
        self.effects.push(Effect::new(Shape::Pillar, at, Color::new(0.45, 0.70, 1.0, 1.0)));
        self.effects.push(Effect::new(Shape::Nova { radius: 160.0 }, at, Color::new(0.45, 0.70, 1.0, 1.0)));
        self.sfx.push(Sfx::Gate);
    }

    /// Lays sleeping packs about the floor.
    fn populate(&mut self, boss: bool) {
        let packs = self.map.packs.clone();
        let total = (36 + 4 * self.wave as usize).min(104);
        let each = (total / packs.len().max(1)).clamp(3, 9);
        let lucky = self.rng.below(packs.len().max(1));
        for (i, pack) in packs.iter().enumerate() {
            let guard = self.map.rooms[pack.room].role == Role::Vault;
            let elite = match self.map.site {
                // The painted places keep their elites to the east.
                Some(_) => pack.room == EAST && (packs.iter().position(|q| q.room == EAST) == Some(i) || self.rng.chance(0.12)),
                None => i == lucky || guard || self.rng.chance(0.14),
            };
            let n = (each + self.rng.below(3)).saturating_sub(if self.map.site.is_some() { 2 } else { 1 }).max(3);
            let from = self.spawn_group(pack.pos, n, elite, i);
            for e in &mut self.enemies[from..] {
                e.awake = false;
            }
        }
        self.place_beasts();
        self.quest.goal = self.enemies.iter().map(|e| e.worth()).sum::<f32>() * SHARE;
        // A Guardian comes later, when the halls are clear: see `rites.rs`. But a thief with a sack
        // of gold is always somewhere in a painted place's.
        if self.map.site.is_some() || self.map.region().is_some() || (!boss && self.rng.chance(0.38)) {
            if let Some(at) = self.far_place(900.0, 6000.0) {
                let i = self.spawn_at(at, false, false, LONE);
                let e = &mut self.enemies[i];
                e.kind = Foe::Thief;
                e.thief = Some(16.0);
                e.awake = false;
                e.speed = 262.0;
                e.max_hp *= 9.0;
                e.hp = e.max_hp;
                e.tint = WHITE;
            }
        }
    }

    /// Wakes packs, runs shrines, vaults and the gate, and moves on when it is time.
    pub fn update_quest(&mut self, dt: f32) {
        self.quest.age += dt;
        // Thunder follows the brighter beat of the lightning.
        if self.map.zone_at(self.cam) == Zone::Storm {
            let (was, now) = (crate::dungeon::lightning(self.time - dt - 0.4).0, crate::dungeon::lightning(self.time - 0.4).0);
            if was < 0.8 && now >= 0.8 {
                self.sfx.push(Sfx::Thunder);
            }
        }
        let at = self.player.pos;
        // The way to the hero, for everyone who cannot see them.
        self.flow_rest -= dt;
        if self.flow_rest <= 0.0 {
            self.flow_rest = 0.22;
            self.map.lead(&mut self.flow, at);
            self.map.explore(at);
            self.wake_packs();
            self.guide = self.goal().and_then(|(goal, c)| {
                self.map.lead(&mut self.lead, goal);
                let step = self.map.follow(&self.lead, at, 18.0)?;
                (goal.distance(at) > 240.0).then(|| ((step - at).normalize_or_zero(), c))
            });
        }
        let room = self.map.room_at(at);
        if self.map.rooms[room].reach(at) < -40.0 && room != self.quest.place.0 {
            if !self.quest.visited[room] || self.map.rooms[room].zone != self.map.rooms[self.quest.place.0].zone {
                self.quest.place = (room, 2.6);
            } else {
                self.quest.place.0 = room;
            }
        }
        self.quest.visited[room] |= self.map.rooms[room].reach(at) < 0.0;
        self.quest.place.1 -= dt;

        self.shrines(dt);
        self.vaults(dt);
        self.surge();

        if let Some(age) = &mut self.quest.open {
            *age += dt;
            if *age > 0.6 && at.distance(self.map.gate + vec2(0.0, 44.0)) < 74.0 && self.quest.offer.is_empty() {
                self.quest.offer = Boon::offer(&self.player, &mut self.rng);
                self.quest.offer_age = 0.0;
                self.sfx.push(Sfx::Quest);
                if self.quest.offer.is_empty() {
                    // Every boon is held already: straight on.
                    self.quest.depart = Some(LEAVE);
                }
            }
        }
    }

    /// Takes a boon and leaves through the gate.
    pub fn take_boon(&mut self, i: usize) {
        let Some(&b) = self.quest.offer.get(i) else { return };
        self.player.boons.push(b);
        self.player.refresh();
        self.sfx.push(Sfx::Bless);
        self.sfx.push(Sfx::Gate);
        self.quest.depart = Some(LEAVE);
    }

    /// The fade between floors, which runs while everything else stands still.
    /// Returns whether the hero is still on the way.
    pub fn departing(&mut self, dt: f32) -> bool {
        let Some(left) = &mut self.quest.depart else { return false };
        *left -= dt;
        if *left <= 0.0 {
            self.quest.depart = None;
            if let Some(door) = self.diving.take() {
                let (from, homeward) = (self.place, self.hunt.job.homeward);
                self.enter_rift(door);
                // Out of the gate that leads back to where they were.
                // By the first of them one stands on the road already.
                let back = self.map.portals.iter().skip(1).find(|p| from == Place::Rift(p.1)).map(|p| p.0);
                if let (Some(at), true) = (back, self.map.land.is_some() && !homeward) {
                    self.set_down(at + vec2(0.0, 150.0));
                }
                return true;
            }
            self.player.potions = (self.player.potions + 1).min(5);
            self.player.heal(25.0);
            match self.place {
                Place::Rift(Door::Deep) => {
                    self.wave += 1;
                    self.enter_floor();
                }
                // One painted place leads on to the next, and the last of them home.
                Place::Rift(Door::Map(site)) => match site.next() {
                    Some(crate::sites::Site::Chapel) if self.story.side == 0 => {
                        self.enter_reach(Some(Door::Map(site)));
                        self.banner = "CHOOSE YOUR LODGE BEFORE THE ASHEN CHAPEL".to_owned();
                        self.banner_timer = 5.0;
                    }
                    Some(next) => self.enter_rift(Door::Map(next)),
                    None => {
                        self.enter_reach(Some(Door::Map(site)));
                        self.banner = "EVERY PAINTED LEVEL IS CLEARED".to_owned();
                        self.banner_timer = 4.0;
                    }
                },
                Place::Rift(door) => self.enter_reach(Some(door)),
                Place::Reach => {}
            }
        }
        true
    }

    /// A monster has fallen: the gate comes nearer.
    pub fn pay_toll(&mut self, worth: f32, boss: bool) {
        self.quest.toll += worth;
        let done = if self.quest.boss { boss } else { self.quest.toll >= self.quest.goal };
        if done && self.quest.open.is_none() {
            self.quest.open = Some(0.0);
            if self.place == Place::Rift(Door::Deep) && self.wave >= 5 && !self.story.fifth_rift {
                self.story.fifth_rift = true;
                self.save_wanted = true;
            }
            // The map is remembered as cleared, for the hero's journey.
            if let Some(n) = self.map.region().filter(|&n| n < crate::map::lands::EVERY && self.online.is_none()) {
                // The first time Malachor falls, the tale says what is won by it.
                if n == crate::map::lands::FORTRESS && self.story.roads & (1 << n) == 0 {
                    self.pending_talk = Some((2.6, crate::story::MALACHOR_FELL));
                }
                self.story.roads |= 1 << n;
                self.save_wanted = true;
            }
            self.banner = self.map.region().map_or_else(|| "THE GATE IS OPEN".to_owned(), |n| if n == crate::map::lands::FORTRESS { "MALACHOR IS DOWN - THE GOLDEN MASK IS UNLOCKED, AND A SECRET GATE HAS RISEN".to_owned() } else if n == crate::map::lands::ISLE {
                "THE ISLE OF RUINS IS CLEARED - ITS SECRET IS YOURS".to_owned()
            } else if n >= crate::map::lands::SHARED {
                format!("{} IS CLEARED", crate::map::lands::called(n).to_uppercase())
            } else if crate::map::lands::title(n).is_some() {
                format!("{} IS CLEARED - STORY LANDS {} OF 5", crate::map::lands::called(n).to_uppercase(), crate::journey::story_lands(&self.story))
            } else { format!("REALM {} IS CLEARED", crate::map::lands::number(n).0) });
            self.banner_timer = 3.0;
            self.sfx.push(Sfx::Level);
            self.feel.quake(7.0);
            if self.map.gate != Vec2::ZERO {
                self.effects.push(Effect::new(Shape::Pillar, self.map.gate, MAGENTA));
            }
        }
    }

    /// The circle that shuts, and the thorns.
    pub fn site_hazards(&mut self, dt: f32) {
        self.raise_warden();
        if self.map.site.is_none() && self.map.region().is_none() {
            return;
        }
        self.rites(dt);
        // Thorns cut whoever is lured into them. A great one hardly feels it.
        let beat = |age: f32| (age / 0.7) as u32;
        if beat(self.quest.age) != beat(self.quest.age - dt) {
            for e in self.enemies.iter_mut().filter(|e| e.awake && !e.boss) {
                if self.map.ground(e.pos) == Some(Ground::Thorns) {
                    e.hp -= e.max_hp * if e.elite { 0.008 } else { 0.07 };
                    e.flash = e.flash.max(0.10);
                    burst(&mut self.particles, e.pos, RED, 5, 90.0);
                }
            }
        }
        let from = self.player.pos - self.map.arena;
        let guardian = self.enemies.iter().position(|e| e.boss);
        match guardian {
            Some(i) if !self.sealed && from.length() < TRIGGER => {
                self.sealed = true;
                self.enemies[i].awake = true;
                if self.map.site == Some(crate::sites::Site::Chapel) {
                    self.saint_alone();
                }
                self.banner = "THE CIRCLE CLOSES".to_owned();
                self.banner_timer = 2.5;
                self.sfx.push(Sfx::Roar);
                self.feel.quake(8.0);
            }
            None => self.sealed = false,
            _ => {}
        }
        if self.sealed {
            let held = ARENA - 30.0;
            if from.length() > held {
                self.player.pos = self.map.arena + from.normalize_or_zero() * held;
                self.player.vel = Vec2::ZERO;
            }
        }
        self.thorn_cd = (self.thorn_cd - dt).max(0.0);
        if self.thorn_cd <= 0.0 && self.player.roll <= 0.0 && !self.player.guard.up && self.map.ground(self.player.pos) == Some(Ground::Thorns) {
            self.thorn_cd = 0.7;
            // A nick, never a death: thorns stop at the last tenth of life.
            let cut = (self.player.max_hp * 0.025).min(self.player.hp - self.player.max_hp * 0.1);
            if cut > 0.0 {
                self.player.hp -= cut;
                self.feel.hurt = self.feel.hurt.max(0.35);
                self.sfx.push(Sfx::step(self.map.zone_at(self.player.pos)));
                burst(&mut self.particles, self.player.pos, RED, 8, 110.0);
            }
        }
    }

    /// The great beasts of a painted place each lead a pack on their own side.
    fn place_beasts(&mut self) {
        let Some(site) = self.map.site else { return };
        let mut led = Vec::new();
        for &(west, kind, name) in site.beasts() {
            let side = if west { WEST } else { EAST };
            let Some(pack) = (0..self.map.packs.len()).find(|i| self.map.packs[*i].room == side && !led.contains(i)) else { continue };
            led.push(pack);
            // Whoever led it before gives way.
            self.enemies.retain(|e| e.pack != pack || !e.elite);
            let i = self.spawn_at(self.map.packs[pack].pos, false, true, pack);
            let e = &mut self.enemies[i];
            (e.kind, e.name, e.radius, e.awake) = (kind, Some(name), 40.0, false);
            e.gait.solid = true;
            // Its own colours show through those of its powers.
            e.tint = mix(WHITE, e.tint, 0.25);
        }
    }

    fn wake_packs(&mut self) {
        let at = self.player.pos;
        let map = &self.map;
        let mut roused: Vec<usize> = Vec::new();
        for e in self.enemies.iter_mut().filter(|e| !e.awake) {
            let d = e.pos.distance(at);
            let notice = if e.boss { 470.0 } else if e.thief.is_some() { 330.0 } else { 390.0 };
            if d < 95.0 || (d < notice && map.sight(e.pos, at)) {
                e.awake = true;
                roused.push(e.pack);
                if e.boss || e.name.is_some() {
                    self.sfx.push(Sfx::Roar);
                    self.banner = format!("{} WAKES", e.name.map_or_else(|| format!("The {}", e.kind.title()), str::to_owned).to_uppercase());
                    self.banner_timer = 2.5;
                } else if e.thief.is_some() {
                    self.sfx.push(Sfx::Gold);
                    self.banner = "A GILDED THIEF! CATCH IT!".to_owned();
                    self.banner_timer = 2.0;
                }
            }
        }
        // A pack-mate already hit from afar rouses the rest as well.
        roused.extend(self.enemies.iter().filter(|e| e.awake && e.pack != LONE).map(|e| e.pack));
        roused.sort_unstable();
        roused.dedup();
        for e in self.enemies.iter_mut().filter(|e| !e.awake && e.pack != LONE) {
            if roused.binary_search(&e.pack).is_ok() {
                e.awake = true;
                // Not all in the same instant.
                e.stagger = (e.speed * 3.7).fract() * 0.35;
            }
        }
    }

    fn shrines(&mut self, dt: f32) {
        let at = self.player.pos;
        for i in 0..self.quest.shrines.len() {
            let s = &mut self.quest.shrines[i];
            if let Some(age) = &mut s.used {
                *age += dt;
                continue;
            }
            if at.distance(s.pos) > 74.0 {
                continue;
            }
            s.used = Some(0.0);
            let (pos, b) = (s.pos, s.blessing);
            self.player.bless(b, Blessing::SECS);
            self.banner = format!("{}: {}", b.name(), b.effect());
            self.banner_timer = 3.0;
            self.sfx.push(Sfx::Bless);
            self.sfx.push(Sfx::Nova);
            self.effects.push(Effect::new(Shape::Nova { radius: 240.0 }, pos, b.color()));
            self.effects.push(Effect::new(Shape::Pillar, at, b.color()));
            burst(&mut self.particles, pos, b.color(), 60, 380.0);
        }
    }

    fn vaults(&mut self, dt: f32) {
        let at = self.player.pos;
        for i in 0..self.quest.vaults.len() {
            let pack = GUARDS + i;
            let v = &mut self.quest.vaults[i];
            if let Some(age) = &mut v.open {
                *age += dt;
                continue;
            }
            let pos = v.pos;
            let Some(left) = v.waves else {
                if at.distance(pos) < 70.0 {
                    v.waves = Some(2);
                    self.banner = "THE CHEST IS GUARDED!".to_owned();
                    self.banner_timer = 2.0;
                    self.sfx.push(Sfx::Roar);
                    self.feel.quake(8.0);
                }
                continue;
            };
            if self.enemies.iter().any(|e| e.pack == pack) {
                continue;
            }
            if left > 0 {
                v.waves = Some(left - 1);
                let n = 7 + (self.wave as usize / 2).min(5);
                for k in 0..n {
                    let a = TAU * k as f32 / n as f32;
                    let spot = self.map.trace(pos + vec2(0.0, 70.0), pos + vec2(a.cos() * 215.0, a.sin() * 165.0), 18.0);
                    self.spawn_at(spot, false, left == 1 && k == 0, pack);
                    self.effects.push(Effect::new(Shape::Pillar, spot, Color::new(0.75, 0.30, 1.0, 1.0)));
                }
                self.sfx.push(Sfx::Nova);
            } else {
                v.open = Some(0.0);
                self.sfx.push(Sfx::Legendary);
                self.feel.quake(9.0);
                self.banner = "THE CHEST OPENS".to_owned();
                self.banner_timer = 2.0;
                self.effects.push(Effect::new(Shape::Nova { radius: 200.0 }, pos, GOLD));
                self.effects.push(Effect::new(Shape::Pillar, pos, GOLD));
                let first = if self.rng.chance(0.30) { Rarity::Legendary } else { Rarity::Rare };
                for (k, rarity) in [first, Rarity::Rare, Rarity::Magic].into_iter().enumerate() {
                    let spot = self.map.slide(pos + vec2(-70.0 + 70.0 * k as f32, 78.0), 12.0);
                    self.drop_item(spot, rarity, self.peril);
                }
                if self.rng.chance(0.35) {
                    self.drop_stone(pos + vec2(0.0, 70.0));
                }
                self.spill(pos, 40 + 12 * self.wave, 16);
            }
        }
    }

    /// Half way through, the Rift sends a horde after the hero.
    fn surge(&mut self) {
        if self.quest.surged || self.quest.share() < 0.5 || self.quest.open.is_some() {
            return;
        }
        self.quest.surged = true;
        self.banner = "THE RIFT STIRS - THEY ARE COMING".to_owned();
        self.banner_timer = 2.5;
        self.sfx.push(Sfx::Roar);
        for k in 0..3 {
            if let Some(at) = self.far_place(560.0, 1150.0) {
                let n = 4 + (self.wave as usize / 3).min(4);
                self.spawn_group(at, n, k == 0, LONE);
            }
        }
    }

    /// Throws coins about, worth `gold` between them.
    pub fn spill(&mut self, pos: Vec2, gold: u32, pieces: u32) {
        let more = 1.0 + 0.25 * self.player.boonf(Boon::Lodestone) + if self.player.blessed(Blessing::Fortune) { 0.5 } else { 0.0 };
        let gold = (gold as f32 * more).round() as u32;
        let pieces = pieces.min(gold).max(1);
        for i in 0..pieces {
            let worth = gold / pieces + u32::from(i < gold % pieces);
            let a = self.rng.range(0.0, TAU);
            let far = self.rng.range(40.0, 190.0);
            self.coins.push(Coin { pos, vel: vec2(a.cos(), a.sin()) * far, high: 14.0, rise: self.rng.range(170.0, 330.0), worth, age: 0.0 });
        }
    }

    /// Coins bounce, rest a moment, then fly to the hero.
    pub fn update_coins(&mut self, dt: f32) {
        let at = self.player.pos;
        let mut got = 0;
        for c in &mut self.coins {
            c.age += dt;
            if c.high > 0.0 || c.rise > 0.0 {
                c.rise -= 900.0 * dt;
                c.high = (c.high + c.rise * dt).max(0.0);
                c.pos += c.vel * dt;
                if c.high == 0.0 {
                    c.rise = if c.rise < -150.0 { -c.rise * 0.4 } else { 0.0 };
                    c.vel *= 0.4;
                }
                c.pos = self.map.slide(c.pos, 6.0);
            }
            if c.age > 0.45 {
                let to = at - c.pos;
                let d = to.length();
                if d < 640.0 {
                    let pull = 160.0 + 900.0 * (c.age - 0.45);
                    c.pos += to / d.max(1.0) * (pull * dt).min(d);
                }
                if d < 26.0 {
                    got += c.worth;
                    c.worth = 0;
                }
            }
        }
        // Coins left behind find their way home in the end.
        for c in self.coins.iter_mut().filter(|c| c.age > 6.0) {
            got += c.worth;
            c.worth = 0;
        }
        self.coins.retain(|c| c.worth > 0);
        if got > 0 {
            self.player.gold += got;
            self.sfx.push(Sfx::Gold);
            self.gold_shown = (self.gold_shown.0 + got, 1.2);
        }
        self.gold_shown.1 -= dt;
        if self.gold_shown.1 <= 0.0 && self.gold_shown.0 > 0 {
            let pos = at + vec2(0.0, -62.0);
            FloatText::earn(&mut self.texts, pos, "", self.gold_shown.0, GOLD);
            self.gold_shown.0 = 0;
        }
    }

    /// Where the hero should be heading, for the arrow at the edge of the screen.
    pub fn goal(&self) -> Option<(Vec2, Color)> {
        if self.place == Place::Reach {
            return self.tale_goal();
        }
        if self.on_errand() {
            // The Golden Mask's arrow, whatever it leads to.
            let to = self.errand_goal().or_else(|| self.way_on().map(|g| g.0))?;
            return Some((to, crate::gold::ARROW));
        }
        self.way_on()
    }

    /// Where the floor itself leads next.
    fn way_on(&self) -> Option<(Vec2, Color)> {
        if self.map.region().is_some() {
            let road = Color::new(0.20, 0.90, 0.78, 1.0);
            if self.quest.open.is_some() {
                return self.map.portals.iter().rev().find(|p| p.1 != Door::Golden).map(|p| (p.0 + vec2(0.0, 60.0), road));
            }
            if self.waking().is_none() {
                return Some((self.map.arena, Color::new(1.0, 0.30, 0.30, 1.0)));
            }
        }
        if self.quest.open.is_some() {
            return Some((self.map.gate, Color::new(0.85, 0.50, 1.0, 1.0)));
        }
        if self.quest.boss && self.waking().is_none() {
            return Some((self.map.gate, Color::new(1.0, 0.30, 0.30, 1.0)));
        }
        // The nearest pack, once the fighting has died down.
        let at = self.player.pos;
        if self.enemies.iter().any(|e| e.awake && e.pos.distance(at) < 700.0) {
            return None;
        }
        self.enemies.iter().filter(|e| e.thief.is_none())
            .min_by(|a, b| {
                let far = |p: Vec2| self.map.trek(&self.flow, p).unwrap_or(f32::MAX);
                far(a.pos).total_cmp(&far(b.pos))
            })
            .map(|e| (e.pos, Color::new(1.0, 0.72, 0.30, 1.0)))
    }
}
