//! Playing with others through the Companion's Gate: Co-op, Battle Royale and Versus. The server (see
//! `server/`) decides who stands where, who is hurt and who has won; the game sends what its own hero
//! does and shows what it is told. Every match is held in the Guardian's circle of one of the ten maps.

use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use crate::actors::{Foe, Stage};
use crate::art::{alpha, centered_text, decal, glow, mix, stamp, Art, GLOW, GOLD, RING};
use crate::bag::button;
use crate::blows::combo;
use crate::dungeon::{Lights, View};
use crate::enemy::Enemy;
use crate::foes::{Danger, Mood};
use crate::fx::{burst, Effect, FloatText, Shape};
use crate::gait::{Gait, Pose};
use crate::game::{Game, HERO_SIZE};
use crate::hud::panel;
use crate::map::lands::{guardian, REGIONS};
use crate::player::{Class, CLASSES, ROLL};
use crate::sound::Sfx;
use crate::story::{Door, Place};

/// Where the server is. For tests, `?server=` in the page's address names one on the same machine.
const SERVER: &str = "wss://hellrift-online.onrender.com";
/// The circle a match is held in, and how often the hero's doings are sent.
const CIRCLE: f32 = 640.0;
const BEAT: f32 = 1.0 / 15.0;
/// The groups the server's creatures and the other heroes belong to, with their numbers added.
const THEIRS: usize = 100_000_000;
const PEERS: usize = 200_000_000;
/// How many ordinary blows a full life is counted as here. The server keeps the real count.
const BLOWS: f32 = 1000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mode {
    Coop,
    Royale,
    Versus,
}

impl Mode {
    #[cfg(test)]
    pub const ALL: [Mode; 3] = [Mode::Coop, Mode::Royale, Mode::Versus];
    /// How its gate in the lobby is named.
    pub fn sign(self) -> &'static str {
        ["Co-op - Up to 4", "Battle Royale - Up to 4", "Versus - 1 on 1"][self as usize]
    }
    fn name(self) -> &'static str {
        ["CO-OP", "BATTLE ROYALE", "VERSUS"][self as usize]
    }
    fn word(self) -> &'static str {
        ["coop", "royale", "versus"][self as usize]
    }
}

/// Everything the server may say, under one roof: `t` tells which it is.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Told {
    t: String,
    id: i64,
    map: usize,
    n: usize,
    of: usize,
    #[serde(rename = "in")]
    soon: i32,
    who: Vec<Named>,
    won: u8,
    felled: u32,
    time: f32,
    wave: u32,
    ring: f32,
    /// How far the platform reaches, across and down.
    rim: (f32, f32),
    round: u32,
    news: Vec<News>,
    p: Vec<There>,
    m: Vec<Creature>,
    z: Vec<Falling>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Named {
    id: i64,
    name: String,
    cls: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct News {
    e: String,
    id: i64,
    n: u32,
    of: u32,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct There {
    id: i64,
    x: f32,
    y: f32,
    fx: f32,
    fy: f32,
    s: f32,
    n: u8,
    b: u8,
    r: u8,
    l: f32,
    k: u8,
    d: u32,
    f: u32,
    w: u32,
    up: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Creature {
    id: usize,
    kind: String,
    grade: String,
    x: f32,
    y: f32,
    l: f32,
    c: f32,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Falling {
    id: i64,
    x: f32,
    y: f32,
    wide: f32,
    left: f32,
    delay: f32,
}

/// Another player's hero.
pub struct Peer {
    id: i64,
    name: String,
    class: Class,
    pub pos: Vec2,
    to: Vec2,
    facing: Vec2,
    gait: Gait,
    swing: f32,
    step: u8,
    blocking: bool,
    roll: f32,
    life: f32,
    fallen: f32,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum Phase {
    Calling,
    Waiting,
    Playing,
}

pub struct Online {
    mode: Mode,
    phase: Phase,
    age: f32,
    me: i64,
    map: usize,
    names: Vec<Named>,
    /// Players there, players wanted, and seconds until it begins, or less than none.
    crowd: (usize, usize, i32),
    pub peers: Vec<Peer>,
    /// What was said since the last beat, and the time to the next.
    beat: f32,
    rolled: bool,
    /// What life each creature and hero was last said to have, by their group.
    lives: Vec<(usize, f32)>,
    falls: Vec<i64>,
    fixes: u32,
    potions: u32,
    down: Option<f32>,
    wave: (u32, u32),
    ring: f32,
    rim: Vec2,
    round: u32,
    wins: (u32, u32),
    time: f32,
}

impl Online {
    fn new(mode: Mode) -> Self {
        Self {
            mode, phase: Phase::Calling, age: 0.0, me: 0, map: 0, names: Vec::new(), crowd: (1, 0, -1), peers: Vec::new(), beat: 0.0, rolled: false, lives: Vec::new(),
            falls: Vec::new(), fixes: 0, potions: 0, down: None, wave: (0, 6), ring: CIRCLE, rim: vec2(CIRCLE, CIRCLE), round: 1, wins: (0, 0), time: 0.0,
        }
    }
}

/// Whether this one only stands for another player's hero, who is drawn as they are.
pub fn stands_for_hero(e: &Enemy) -> bool {
    (PEERS..PEERS + THEIRS).contains(&e.pack)
}

fn cancel_rect() -> Rect {
    Rect::new(screen_width() / 2.0 - 230.0, screen_height() / 2.0 + 78.0, 220.0, 50.0)
}
fn start_rect() -> Rect {
    Rect::new(screen_width() / 2.0 + 10.0, screen_height() / 2.0 + 78.0, 220.0, 50.0)
}

impl Game {
    pub fn go_online(&mut self, mode: Mode) {
        crate::phone::net(&format!("o{SERVER}"));
        let name = serde_json::to_string(&self.player.look.name().to_owned()).unwrap_or_default();
        crate::phone::net(&format!("s{{\"t\":\"join\",\"mode\":\"{}\",\"name\":{name},\"cls\":\"{:?}\",\"v\":2}}", mode.word(), self.player.class));
        self.online = Some(Online::new(mode));
        self.shop = None;
    }

    /// Whether the hero is behind the Companion's Gate, choosing whom to meet.
    pub fn in_lobby(&self) -> bool {
        self.place == Place::Rift(Door::Companions)
    }
    /// Whether the hero is in a match, and not only waiting for one.
    pub fn in_match(&self) -> bool {
        self.online.as_ref().is_some_and(|o| o.phase == Phase::Playing)
    }
    pub fn awaiting_match(&self) -> bool {
        self.online.is_some() && !self.in_match()
    }
    /// Seconds since the hero fell in a match they may yet rise in.
    pub fn down_online(&self) -> Option<f32> {
        self.online.as_ref().and_then(|o| o.down)
    }

    /// Leaves the match or the wait for one. After a match the hero is back in the lobby, before the gate they took.
    pub fn leave_online(&mut self, banner: &str) {
        let Some(o) = self.online.take() else { return };
        crate::phone::net("c");
        if o.phase == Phase::Playing {
            self.enter_rift(Door::Companions);
            if let Some(gate) = self.map.portals.iter().find(|p| p.1 == Door::Match(o.mode)).map(|p| p.0) {
                self.set_down(gate + vec2(0.0, 190.0));
            }
            self.player.hp = self.player.max_hp;
        }
        self.banner = banner.to_owned();
        self.banner_timer = 4.0;
        self.paused = false;
        self.save_wanted = true;
    }

    pub fn online_input(&mut self, tap: Option<Vec2>) {
        let ready = self.online.as_ref().is_some_and(Online::may_start);
        if crate::pad::back() || tap.is_some_and(|at| cancel_rect().contains(at)) {
            self.leave_online("BACK IN THE LOBBY");
        } else if ready && (is_key_pressed(KeyCode::Enter) || tap.is_some_and(|at| start_rect().contains(at))) {
            crate::phone::net("s{\"t\":\"go\"}");
            self.sfx.push(Sfx::Click);
        }
    }

    /// Hears the server out and answers it. Runs every frame, whatever else stands still.
    pub fn update_online(&mut self, dt: f32) {
        let Some(o) = &mut self.online else { return };
        o.age += dt;
        // A free server sleeps when nobody plays, and takes up to a minute to wake.
        if o.phase == Phase::Calling && o.age > 100.0 {
            self.leave_online("THE SERVER DID NOT ANSWER - TRY AGAIN");
            return;
        }
        for line in crate::phone::heard().lines() {
            if line == "!" {
                self.leave_online("THE CONNECTION WAS LOST");
                return;
            }
            if let Ok(told) = serde_json::from_str::<Told>(line) {
                self.told(told);
            }
            if self.online.is_none() {
                return;
            }
        }
        if self.in_match() {
            self.send_doings(dt);
        }
    }

    fn told(&mut self, m: Told) {
        let Some(o) = &mut self.online else { return };
        match m.t.as_str() {
            "you" => (o.me, o.map, o.phase) = (m.id, m.map, Phase::Waiting),
            "wait" => (o.crowd, o.names) = ((m.n, m.of, m.soon), m.who),
            "full" => self.leave_online("THE SERVER IS FULL - TRY AGAIN SOON"),
            "start" => self.enter_match(m.map, m.rim),
            "w" if o.phase == Phase::Playing => self.shown(m),
            "end" => self.match_over(m.won > 0, m.felled),
            _ => {}
        }
    }

    fn enter_match(&mut self, map: usize, rim: (f32, f32)) {
        if let Some(o) = self.online.as_mut().filter(|_| rim.0 > 0.0 && rim.1 > 0.0) {
            o.rim = vec2(rim.0, rim.1);
        }
        // Every match is held on one of the ten maps, in its Guardian's circle.
        let region = (map % usize::from(REGIONS)) as u8;
        self.place = Place::Rift(Door::Region(region));
        self.wave = self.depth.max(1);
        self.lay_floor(1 + map as u64);
        self.enemies.clear();
        self.props.clear();
        self.quest.boss = false;
        self.sealed = true;
        self.set_down(self.map.arena + vec2(0.0, 110.0));
        self.player.hp = self.player.max_hp;
        self.player.skill_cds = [0.0; 4];
        self.talk = None;
        self.shop = None;
        self.paused = false;
        self.bag_open = false;
        self.map_open = false;
        self.close_world_map();
        let here = self.whereabouts();
        let Some(o) = &mut self.online else { return };
        (o.phase, o.fixes, o.potions) = (Phase::Playing, 0, 3);
        self.player.potions = 3;
        self.banner = format!("{}: {}", o.mode.name(), here);
        self.banner_timer = 3.0;
        self.sfx.push(Sfx::Gate);
    }

    /// Takes over how things stand, as the server has them.
    fn shown(&mut self, m: Told) {
        let mid = self.map.arena;
        let Some(o) = &mut self.online else { return };
        o.time = m.time;
        o.ring = m.ring;
        o.round = m.round;
        o.wave.0 = m.wave;
        let fight = o.mode != Mode::Coop;
        o.peers.retain(|q| m.p.iter().any(|p| p.id == q.id));
        for p in &m.p {
            let at = mid + vec2(p.x, p.y);
            if p.id == o.me {
                o.wins.0 = p.w;
                // The server would not have it: the hero is where it says.
                if p.f != o.fixes {
                    o.fixes = p.f;
                    self.player.pos = self.map.slide(at, 18.0);
                    self.player.vel = Vec2::ZERO;
                }
                let hp = p.l * self.player.max_hp;
                if hp < self.player.hp - self.player.max_hp * 0.004 {
                    self.sfx.push(Sfx::Hurt);
                    self.feel.hurt = 1.0;
                    self.feel.quake(3.0);
                    self.texts.push(FloatText { pos: self.player.pos + vec2(0.0, -42.0), text: format!("-{:.0}%", ((self.player.hp - hp) / self.player.max_hp * 100.0).ceil()), life: 0.8, color: RED });
                }
                self.player.hp = hp;
                self.player.potions = p.d;
                o.potions = p.d;
                if p.k > 0 {
                    (self.player.guard.up, self.player.guard.left) = (false, 0.0);
                    self.player.guard.lock = self.player.guard.lock.max(0.3);
                }
                match (p.up > 0, o.down) {
                    (false, None) => {
                        o.down = Some(0.0);
                        self.sfx.push(Sfx::Fallen);
                    }
                    (true, Some(_)) => o.down = None,
                    _ => {}
                }
                continue;
            }
            o.wins.1 = o.wins.1.max(p.w);
            if !o.peers.iter().any(|q| q.id == p.id) {
                let named = o.names.iter().find(|n| n.id == p.id).cloned().unwrap_or_default();
                let class = CLASSES.into_iter().find(|c| format!("{c:?}") == named.cls).unwrap_or(Class::Barbarian);
                o.peers.push(Peer { id: p.id, name: named.name, class, pos: at, to: at, facing: vec2(0.0, 1.0), gait: Gait::new(vec2(0.0, 1.0), 0.0), swing: 0.0, step: 0, blocking: false, roll: 0.0, life: 1.0, fallen: 0.0 });
            }
            let Some(q) = o.peers.iter_mut().find(|q| q.id == p.id) else { continue };
            q.to = at;
            q.facing = vec2(p.fx, p.fy);
            (q.step, q.blocking, q.life) = (p.n.min(2), p.b > 0, p.l);
            // A swing seen part way through goes on by itself until the next word of it.
            if p.s > 0.0 && (q.swing <= 0.0 || p.s < q.swing - 0.4 || p.s > q.swing) {
                q.swing = p.s;
            }
            if p.r > 0 && q.roll <= 0.0 {
                q.roll = ROLL;
            }
            if p.up == 0 {
                q.fallen = q.fallen.max(0.01);
            } else {
                q.fallen = 0.0;
            }
        }
        // The creatures, and in a fight the other heroes, stand among the enemies, so that every blow
        // and skill a hero has finds them as it would any other.
        let mut here: Vec<(usize, Vec2, f32, f32, Foe, u8)> = m.m.iter().map(|c| {
            let kind = match c.kind.as_str() {
                "Imp" => Foe::Imp,
                "Goatman" => Foe::Goatman,
                "Troll" => Foe::Troll,
                "Guardian" => self.map.region().map_or(Foe::Guardian, guardian),
                _ => Foe::Skeleton,
            };
            (THEIRS + c.id, mid + vec2(c.x, c.y), c.l, c.c, kind, match c.grade.as_str() { "boss" => 2, "elite" => 1, _ => 0 })
        }).collect();
        if fight {
            here.extend(m.p.iter().filter(|p| p.id != o.me && p.up > 0).map(|p| (PEERS + p.id as usize, mid + vec2(p.x, p.y), p.l, 0.0, Foe::Skeleton, 0)));
        }
        let gone: Vec<(Vec2, bool)> = self.enemies.iter().filter(|e| !here.iter().any(|h| h.0 == e.pack)).map(|e| (e.pos, e.boss)).collect();
        for (at, boss) in gone {
            burst(&mut self.particles, at, ORANGE, if boss { 70 } else { 24 }, 240.0);
            self.sfx.push(if boss { Sfx::Roar } else { Sfx::Bones });
        }
        self.enemies.retain(|e| here.iter().any(|h| h.0 == e.pack));
        let blow = self.player.damage().max(1.0);
        for (pack, at, life, wind, kind, grade) in here {
            let i = match self.enemies.iter().position(|e| e.pack == pack) {
                Some(i) => i,
                None => {
                    let i = self.spawn_at(at, grade == 2, grade == 1, pack);
                    let e = &mut self.enemies[i];
                    (e.kind, e.pos, e.gait.solid) = (kind, at, true);
                    e.affixes.clear();
                    e.shield = (0.0, 0.0);
                    e.tint = WHITE;
                    i
                }
            };
            let e = &mut self.enemies[i];
            // Blows struck since the last beat have not been told yet, and stay off its life.
            let owed = (known(&self.online, pack) * e.max_hp - e.hp).max(0.0);
            e.max_hp = blow * BLOWS;
            e.hp = life * e.max_hp - owed;
            e.step = at;
            if wind > 0.0 {
                e.mood = Mood::Wind((1.0 - wind) * 0.6);
            } else if matches!(e.mood, Mood::Wind(_)) {
                e.mood = Mood::Chase;
                e.attack_cd = if e.boss { 1.8 } else { 0.85 };
            }
            if let Some(o) = &mut self.online {
                match o.lives.iter_mut().find(|l| l.0 == pack) {
                    Some(l) => l.1 = life,
                    None => o.lives.push((pack, life)),
                }
            }
        }
        let Some(o) = &mut self.online else { return };
        o.lives.retain(|l| self.enemies.iter().any(|e| e.pack == l.0));
        for z in &m.z {
            if !o.falls.contains(&z.id) {
                o.falls.push(z.id);
                self.dangers.push(Danger { pos: mid + vec2(z.x, z.y), to: None, radius: z.wide, age: z.delay - z.left, delay: z.delay, damage: 0.0, bolt: false, tint: None, venom: false });
            }
        }
        o.falls.retain(|id| m.z.iter().any(|z| z.id == *id));
        for n in m.news {
            self.announce(&n);
        }
    }

    fn announce(&mut self, n: &News) {
        let Some(o) = &mut self.online else { return };
        let mine = n.id == o.me;
        let at = if mine { Some(self.player.pos) } else { o.peers.iter().find(|p| p.id == n.id).map(|p| p.pos) };
        let mut say = |text: &str, color: Color| {
            if let Some(at) = at {
                self.texts.push(FloatText { pos: at + vec2(0.0, -84.0), text: text.to_owned(), life: 0.9, color });
            }
        };
        match n.e.as_str() {
            "block" => {
                say("BLOCKED", SKYBLUE);
                self.sfx.push(Sfx::Slam);
            }
            "broken" => {
                say("GUARD BROKEN", RED);
                self.sfx.push(Sfx::Smash);
            }
            "fell" => {
                self.banner = if mine { "YOU HAVE FALLEN".to_owned() } else { format!("{} HAS FALLEN", o.peers.iter().find(|p| p.id == n.id).map_or("SOMEBODY", |p| &p.name).to_uppercase()) };
                self.banner_timer = 2.5;
            }
            "wave" => {
                o.wave = (n.n, n.of);
                self.banner = if n.n == n.of { "THE GUARDIAN COMES".to_owned() } else { format!("WAVE {} OF {}", n.n, n.of) };
                self.banner_timer = 2.5;
                self.sfx.push(Sfx::Roar);
            }
            "round" => {
                self.banner = format!("ROUND {}", n.n);
                self.banner_timer = 2.0;
                self.sfx.push(Sfx::Gate);
            }
            _ => {}
        }
    }

    /// Tells the server where the hero is, what they are doing and whom they have struck.
    fn send_doings(&mut self, dt: f32) {
        let mid = self.map.arena;
        let blow = self.player.damage().max(1.0);
        let Some(o) = &mut self.online else { return };
        o.rolled |= self.player.roll > 0.0;
        if self.player.potions < o.potions {
            o.potions = self.player.potions;
            crate::phone::net("s{\"t\":\"d\"}");
        }
        o.beat -= dt;
        if o.beat > 0.0 {
            return;
        }
        o.beat = BEAT;
        let p = &self.player;
        let at = p.pos - mid;
        let swing = if p.swing > 0.0 { (1.0 - p.swing / p.swing_len.max(0.01)).clamp(0.01, 1.0) } else { 0.0 };
        crate::phone::net(&format!(
            "s{{\"t\":\"s\",\"x\":{:.1},\"y\":{:.1},\"fx\":{:.2},\"fy\":{:.2},\"s\":{swing:.2},\"n\":{},\"b\":{},\"r\":{}}}",
            at.x, at.y, p.facing.x, p.facing.y, p.step, u8::from(p.guard.up), u8::from(std::mem::take(&mut o.rolled))
        ));
        for e in &mut self.enemies {
            let Some(l) = o.lives.iter().find(|l| l.0 == e.pack) else { continue };
            let power = (l.1 * e.max_hp - e.hp) / blow;
            if power > 0.05 {
                e.hp = l.1 * e.max_hp;
                let id = if e.pack >= PEERS { -((e.pack - PEERS) as i64) } else { (e.pack - THEIRS) as i64 };
                crate::phone::net(&format!("s{{\"t\":\"h\",\"id\":{id},\"p\":{:.2}}}", power.min(10.0)));
            }
        }
    }

    /// Moves everything the server has a say in between one word from it and the next.
    pub fn follow_online(&mut self, dt: f32) {
        // The name of the place fades from the screen by this.
        self.quest.age += dt;
        let glide = (dt * 11.0).min(1.0);
        for e in &mut self.enemies {
            let before = e.pos;
            e.pos += (e.step - e.pos) * glide;
            e.vel = (e.pos - before) / dt.max(0.001);
            e.flash = (e.flash - dt).max(0.0);
            e.attack_cd = (e.attack_cd - dt).max(0.0);
            (e.air, e.rise, e.stagger, e.knockback) = (0.0, 0.0, 0.0, Vec2::ZERO);
            if let Mood::Wind(left) = &mut e.mood {
                *left = (*left - dt * 0.6).max(0.0);
            }
        }
        for d in &mut self.dangers {
            d.age += dt;
        }
        for d in self.dangers.iter().filter(|d| d.age >= d.delay) {
            self.effects.push(Effect::new(Shape::Blast { radius: d.radius }, d.pos, ORANGE));
            self.sfx.push(Sfx::Slam);
        }
        self.dangers.retain(|d| d.age < d.delay);
        self.loot.clear();
        self.orbs.clear();
        // Nobody leaves the circle.
        let rim = self.online.as_ref().map_or(vec2(CIRCLE, CIRCLE), |o| o.rim) - vec2(8.0, 8.0);
        let out = (self.player.pos - self.map.arena) / rim;
        if out.length() > 1.0 {
            self.player.pos = self.map.slide(self.map.arena + out.normalize_or_zero() * rim, 18.0);
        }
        let Some(o) = &mut self.online else { return };
        if let Some(down) = &mut o.down {
            *down += dt;
        }
        for q in &mut o.peers {
            let before = q.pos;
            q.pos += (q.to - q.pos) * glide;
            let gone = (q.pos - before) / dt.max(0.001);
            let look = if q.swing > 0.0 || gone.length() < 24.0 { q.facing } else { gone };
            q.gait.tick(look, gone, 230.0, 102.0, true, dt);
            if q.swing > 0.0 {
                q.swing += dt * 2.2;
                if q.swing >= 1.0 {
                    q.swing = 0.0;
                }
            }
            q.roll = (q.roll - dt).max(0.0);
            if q.fallen > 0.0 {
                q.fallen += dt;
            }
        }
    }

    fn match_over(&mut self, won: bool, felled: u32) {
        let Some(o) = &self.online else { return };
        let mode = o.mode;
        // Paid as a level is: so much for each one felled, and more for a win.
        let depth = 1.0 + 0.22 * (self.depth.max(1) as f32 - 1.0);
        let xp = depth * (7.0 * felled as f32 + match (mode, won) { (Mode::Coop, true) => 170.0, (_, true) => 110.0, _ => 25.0 });
        self.leave_online("");
        self.gain_xp(xp);
        if won {
            let at = self.player.pos + vec2(0.0, 80.0);
            self.drop_loot(at, mode != Mode::Coop, mode == Mode::Coop, self.peril);
        }
        self.banner = format!("{}   +{xp:.0} XP", if won { "VICTORY" } else { "DEFEATED" });
        self.banner_timer = 5.0;
        self.sfx.push(if won { Sfx::Legendary } else { Sfx::Fallen });
    }

    /// The line under the name of the place while a match goes on.
    pub fn match_line(&self) -> Option<String> {
        let o = self.online.as_ref().filter(|o| o.phase == Phase::Playing)?;
        let up = o.peers.iter().filter(|p| p.fallen <= 0.0).count() + usize::from(o.down.is_none());
        Some(match o.mode {
            Mode::Coop => format!("Co-op   Wave {} of {}   {} {}", o.wave.0.max(1), o.wave.1, o.peers.len() + 1, if o.peers.is_empty() { "player" } else { "players" }),
            Mode::Royale if o.ring < CIRCLE - 1.0 => format!("Battle Royale   {up} left   The circle is closing"),
            Mode::Royale => format!("Battle Royale   {up} left   The circle closes in {:.0}", (20.0 - o.time).max(0.0)),
            Mode::Versus => format!("Versus   Round {}   {} to {}", o.round, o.wins.0, o.wins.1),
        })
    }

    pub fn draw_online(&self) {
        let Some(o) = self.online.as_ref().filter(|o| o.phase != Phase::Playing) else { return };
        crate::art::layer();
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.0, 0.05, 0.55));
        panel(sw / 2.0 - 290.0, sh / 2.0 - 150.0, 580.0, 300.0, mix(crate::hud::BRONZE, GOLD, 0.4));
        centered_text(o.mode.name(), sw / 2.0, sh / 2.0 - 102.0, 38.0, GOLD);
        if o.phase == Phase::Calling {
            centered_text("Calling the server...", sw / 2.0, sh / 2.0 - 50.0, 24.0, WHITE);
            centered_text("If nobody has played for a while it takes up to a minute to wake.", sw / 2.0, sh / 2.0 - 18.0, 18.0, LIGHTGRAY);
        } else {
            let (n, of, soon) = o.crowd;
            let line = if soon >= 0 { format!("{n} of {of} players   Begins in {soon}") } else { format!("{n} of {of} players   Waiting for others") };
            centered_text(&line, sw / 2.0, sh / 2.0 - 54.0, 24.0, WHITE);
            for (i, who) in o.names.iter().enumerate() {
                let c = if who.id == o.me { GOLD } else { LIGHTGRAY };
                centered_text(&format!("{}   {}", who.name, who.cls), sw / 2.0, sh / 2.0 - 22.0 + 24.0 * i as f32, 20.0, c);
            }
        }
        button(cancel_rect(), "LEAVE", true);
        button(start_rect(), if o.mode == Mode::Coop && o.crowd.0 < 2 { "START ALONE" } else { "START NOW" }, o.may_start());
    }

    // ------------------------------------------------------------ the other heroes on the screen

    /// The circle closing in, on the floor.
    pub fn draw_ring(&self, view: &View) {
        let Some(o) = self.online.as_ref().filter(|o| o.phase == Phase::Playing && o.mode == Mode::Royale) else { return };
        for k in 0..72 {
            let a = crate::game::TAU * k as f32 / 72.0;
            let p = self.map.arena + vec2(a.cos(), a.sin()) * o.rim * (o.ring / CIRCLE);
            if view.sees(p, 60.0) {
                decal(GLOW, view.screen(p), vec2(34.0, 34.0), 0.0, Color::new(1.0, 0.22, 0.14, 0.75), 1.0, 0.2);
            }
        }
    }

    pub fn peer_pose(&self, q: &Peer) -> Pose {
        Pose {
            swing: if q.swing > 0.0 { q.swing.clamp(0.01, 0.99) } else { 0.0 },
            step: q.step,
            blow: combo(q.class)[q.step as usize % 3],
            fallen: (q.fallen / 0.6).clamp(0.0, 1.0),
            dash: if q.roll > 0.0 { 0.8 } else { 0.0 },
            tumble: if q.roll > 0.0 { (1.0 - q.roll / ROLL).clamp(0.001, 1.0) } else { 0.0 },
            ..q.gait.pose(self.time)
        }
    }
    pub fn peers(&self) -> &[Peer] {
        self.online.as_ref().map_or(&[], |o| &o.peers)
    }
    pub fn draw_peer(&self, stage: &mut Stage, art: &Art, view: &View, lights: &Lights, i: usize) {
        let q = &self.peers()[i];
        let feet = view.screen(q.pos) + vec2(0.0, 18.0);
        stage.hand = lights.lit(WHITE, q.pos);
        stage.hero(&art.cast, q.class, feet, HERO_SIZE, WHITE, self.peer_pose(q), 0.0);
        if q.blocking {
            stage.flush();
            let shell = feet - vec2(0.0, 50.0);
            stamp(RING, shell, vec2(58.0, 70.0), self.time * 0.8, alpha(SKYBLUE, 0.8), 1.0, 0.4);
            glow(shell, 60.0, 70.0, alpha(SKYBLUE, 0.25));
        }
    }
    pub fn draw_peer_names(&self, view: &View) {
        let friends = self.online.as_ref().is_some_and(|o| o.mode == Mode::Coop);
        for q in self.peers().iter().filter(|q| view.sees(q.pos, 200.0) && q.fallen <= 0.0) {
            let at = view.screen(q.pos) - vec2(0.0, 118.0);
            let c = if friends { Color::new(0.45, 0.95, 0.52, 1.0) } else { Color::new(1.0, 0.42, 0.36, 1.0) };
            centered_text(&q.name, at.x, at.y - 6.0, 19.0, mix(c, WHITE, 0.35));
            draw_rectangle(at.x - 37.5, at.y - 1.5, 75.0, 9.0, Color::new(0.02, 0.0, 0.03, 0.88));
            draw_rectangle(at.x - 36.0, at.y, 72.0 * q.life.clamp(0.0, 1.0), 6.0, c);
        }
    }
}

/// The life the server last gave whoever belongs to this group.
fn known(o: &Option<Online>, pack: usize) -> f32 {
    o.as_ref().and_then(|o| o.lives.iter().find(|l| l.0 == pack)).map_or(0.0, |l| l.1)
}

impl Peer {
    pub fn class(&self) -> Class {
        self.class
    }
}

impl Online {
    fn may_start(&self) -> bool {
        self.phase == Phase::Waiting && (self.mode == Mode::Coop || self.crowd.0 >= 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(g: &mut Game, line: &str) {
        g.told(serde_json::from_str(line).expect("the server speaks like this"));
    }

    #[test]
    fn a_match_is_joined_fought_and_come_home_from() {
        let mut g = Game::new(Class::Druid);
        g.enter_reach(None);
        g.online = Some(Online::new(Mode::Versus));
        heard(&mut g, r#"{"t":"you","id":1,"mode":"versus","map":1}"#);
        heard(&mut g, r#"{"t":"wait","mode":"versus","n":2,"of":2,"in":3,"who":[{"id":1,"name":"Bobby","cls":"Druid"},{"id":2,"name":"Joe","cls":"Monk"}]}"#);
        assert!(g.awaiting_match());
        heard(&mut g, r#"{"t":"start","map":1,"mode":"versus"}"#);
        assert!(g.in_match() && g.place == Place::Rift(Door::Region(1)) && g.mark().is_none(), "a match is not somewhere to come back to");
        let world = r#"{"t":"w","time":1,"wave":0,"ring":640,"round":1,"news":[{"e":"round","n":1}],"p":[{"id":1,"x":0,"y":100,"fx":0,"fy":1,"s":0,"n":0,"b":0,"r":0,"l":0.8,"g":2,"k":0,"d":3,"f":1,"w":0,"up":1},{"id":2,"x":0,"y":160,"fx":0,"fy":-1,"s":0.3,"n":1,"b":1,"r":0,"l":0.5,"g":2,"k":0,"d":3,"f":1,"w":1,"up":1}],"m":[],"z":[{"id":9,"x":0,"y":100,"wide":72,"left":0.5,"delay":0.85}]}"#;
        heard(&mut g, world);
        heard(&mut g, world);
        assert!((g.player.hp / g.player.max_hp - 0.8).abs() < 0.01);
        assert_eq!((g.peers().len(), g.enemies.len(), g.dangers.len()), (1, 1, 1));
        assert!(stands_for_hero(&g.enemies[0]) && g.peers()[0].class() == Class::Monk && g.player.pos.distance(g.map.arena + vec2(0.0, 100.0)) < 30.0);
        // A blow not yet told is not forgotten when the next word comes.
        let blow = g.player.damage();
        g.enemies[0].hp -= blow * 2.0;
        heard(&mut g, world);
        let owed = (0.5 * g.enemies[0].max_hp - g.enemies[0].hp) / blow;
        assert!((owed - 2.0).abs() < 0.1, "{owed}");
        let xp = (g.player.level, g.player.xp);
        heard(&mut g, r#"{"t":"end","won":1,"by":[1],"felled":2}"#);
        assert!(g.online.is_none() && g.place == Place::Rift(Door::Companions) && (g.player.level, g.player.xp) != xp && !g.loot.is_empty());
    }
}
