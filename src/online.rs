//! Playing with others through the Companion's Gate: Co-op, Battle Royale and Versus. The server (see
//! `server/`) decides who stands where, who is hurt and who has won; the game sends what its own hero
//! does and shows what it is told. Friends find each other by the code of a room, a line that breaks in the middle
//! of a match is taken up again, and whoever wants another match stays for it. Every match is held in the Guardian's circle of one of the ten maps.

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
use crate::map::lands::{guardian, SHARED, ISLE, FORTRESS, REGIONS, WORLD};
use crate::player::{Class, CLASSES, ROLL};
use crate::sound::Sfx;
use crate::story::{Door, Place};

/// Where the server is. For tests, `?server=` in the page's address names one on the same machine.
pub const SERVER: &str = "wss://hellrift-online.onrender.com";
/// The circle a match is held in, and how often the hero's doings are sent.
const CIRCLE: f32 = 640.0;
const BEAT: f32 = 1.0 / 15.0;
/// How long a broken line is tried again: a little less than the server keeps the place.
const PATIENCE: f32 = 14.0;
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
    pub const ALL: [Mode; 3] = [Mode::Coop, Mode::Royale, Mode::Versus];
    /// How its gate in the lobby is named.
    pub fn sign(self) -> &'static str {
        ["Co-op - Up to 4", "Battle Royale - Up to 4", "Versus - 1 on 1"][self as usize]
    }
    fn name(self) -> &'static str {
        ["CO-OP", "BATTLE ROYALE", "VERSUS"][self as usize]
    }
    /// The one the server means by a word.
    pub fn spoken(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.word() == word)
    }
    pub fn spoken_as(self) -> &'static str {
        ["Co-op", "Battle Royale", "Versus"][self as usize]
    }
    fn word(self) -> &'static str {
        ["coop", "royale", "versus"][self as usize]
    }
}

/// Everything the server may say, under one roof: `t` tells which it is.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Told {
    pub t: String,
    pub id: i64,
    /// Who it is about, for friends and the lobby.
    pub soul: String,
    pub text: String,
    pub name: String,
    pub cls: String,
    pub level: u32,
    pub map: usize,
    pub n: usize,
    pub of: usize,
    #[serde(rename = "in")]
    pub soon: i32,
    pub who: Vec<Named>,
    pub mode: String,
    pub room: String,
    pub key: String,
    /// How many play at all just now.
    pub here: usize,
    pub k: f32,
    pub board: Vec<Ranked>,
    pub won: u8,
    pub felled: u32,
    pub time: f32,
    pub wave: u32,
    pub ring: f32,
    /// How far the platform reaches, across and down.
    pub rim: (f32, f32),
    pub round: u32,
    /// Co-op over a whole map: whether it is, how many bands are left of how many, and where the nearest is.
    pub wide: u8,
    pub left: u32,
    pub all: u32,
    pub goal: Vec<f32>,
    pub news: Vec<News>,
    pub p: Vec<There>,
    pub m: Vec<Creature>,
    pub o: Vec<Power>,
    pub c: Vec<Lid>,
    pub z: Vec<Falling>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Named {
    pub id: i64,
    pub name: String,
    pub cls: String,
    pub level: u32,
    pub soul: String,
    pub at: String,
    /// What a friend goes by on Discord, or an invitation to their server there.
    pub discord: String,
    /// The line over their head in the lobby.
    pub status: String,
}

/// How one of them did, for the board at the end.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Ranked {
    id: i64,
    name: String,
    cls: String,
    level: u32,
    felled: u32,
    wins: u32,
    won: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct News {
    e: String,
    id: i64,
    n: u32,
    of: u32,
    kind: String,
}

/// Something to be picked up in Battle Royale and Versus.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Power {
    pub kind: String,
    pub x: f32,
    pub y: f32,
}

/// A treasure chest, and how far somebody has got with its lid.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Lid {
    pub x: f32,
    pub y: f32,
    pub k: f32,
}

/// What a power-up is called and does, and its colour.
fn power(kind: &str) -> (&'static str, Color) {
    match kind {
        "rage" => ("RAGE", Color::new(1.0, 0.30, 0.18, 1.0)),
        "swift" => ("SWIFT", Color::new(0.30, 0.85, 1.0, 1.0)),
        "ward" => ("WARD", Color::new(0.95, 0.82, 0.35, 1.0)),
        _ => ("MEND", Color::new(0.40, 1.0, 0.48, 1.0)),
    }
}
const LASTING: [&str; 3] = ["rage", "swift", "ward"];

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct There {
    pub id: i64,
    pub x: f32,
    pub y: f32,
    pub fx: f32,
    pub fy: f32,
    pub s: f32,
    pub n: u8,
    pub b: u8,
    pub r: u8,
    l: f32,
    pub k: u8,
    d: u32,
    f: u32,
    w: u32,
    h: f32,
    a: u8,
    /// Seconds left of rage, swiftness and ward.
    q: [f32; 3],
    up: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Creature {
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
pub struct Falling {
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
    level: u32,
    pub pos: Vec2,
    to: Vec2,
    /// Which way they were going when last heard of, and how long ago that was.
    vel: Vec2,
    since: f32,
    /// Their line is broken; and how far a friend has got with lifting them.
    away: bool,
    lift: f32,
    powers: [f32; 3],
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
    /// At the gate: anybody, a new room, or a friend's.
    Choosing,
    /// Tapping in the code of a room.
    Typing,
    Calling,
    Waiting,
    Playing,
    /// The board, and whether to go again.
    Over,
}

pub struct Online {
    mode: Mode,
    phase: Phase,
    /// Whether the server has been called, and seconds since.
    called: bool,
    age: f32,
    /// The room's code if there is one, what has been tapped in of one, and what was wrong with the last.
    room: String,
    code: String,
    wrong: &'static str,
    /// What proves to the server that it is the same hero coming back, and seconds since the line broke.
    key: String,
    lost: Option<f32>,
    /// The time to the next look at how long a word takes there and back, and how long the last one took.
    knock: f32,
    ping: Option<f32>,
    here: usize,
    /// The friend this room was opened for.
    wish: Option<String>,
    /// A match has been fought since the gate; what was won in all of them; and how the last one went.
    fought: bool,
    spoils: usize,
    board: Vec<Ranked>,
    earned: (bool, f32),
    /// How many want another, of how many still here, and whether this hero does.
    again: (usize, usize, bool),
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
    /// How far a friend has got with lifting this hero.
    lift: f32,
    wave: (u32, u32),
    /// The whole map is walked, and not only its circle; and how many bands are left on it, of how many.
    wide: bool,
    left: (u32, u32),
    goal: Option<Vec2>,
    ring: f32,
    rim: Vec2,
    round: u32,
    /// What lies on the platform, and what this hero has picked up.
    lying: Vec<Power>,
    chests: Vec<Lid>,
    powers: [f32; 3],
    wins: (u32, u32),
    time: f32,
}

impl Online {
    fn new(mode: Mode) -> Self {
        Self {
            mode, phase: Phase::Choosing, called: false, age: 0.0, room: String::new(), code: String::new(), wrong: "", key: String::new(), lost: None,
            knock: 0.0, ping: None, here: 0, wish: None, fought: false, spoils: 0, board: Vec::new(), earned: (false, 0.0), again: (0, 0, false),
            me: 0, map: 0, names: Vec::new(), crowd: (1, 0, -1), peers: Vec::new(), beat: 0.0, rolled: false, lives: Vec::new(),
            falls: Vec::new(), fixes: 0, potions: 0, down: None, lift: 0.0, wave: (0, 6), wide: false, left: (0, 0), goal: None, ring: CIRCLE, rim: vec2(CIRCLE, CIRCLE), round: 1, lying: Vec::new(), chests: Vec::new(), powers: [0.0; 3], wins: (0, 0), time: 0.0,
        }
    }
}

/// Whether this one only stands for another player's hero, who is drawn as they are.
pub fn stands_for_hero(e: &Enemy) -> bool {
    (PEERS..PEERS + THEIRS).contains(&e.pack)
}

fn cancel_rect() -> Rect {
    Rect::new(screen_width() / 2.0 - 230.0, screen_height() / 2.0 + 88.0, 220.0, 50.0)
}
fn start_rect() -> Rect {
    Rect::new(screen_width() / 2.0 + 10.0, screen_height() / 2.0 + 88.0, 220.0, 50.0)
}
/// The three ways in, one under the other.
fn way_rect(i: usize) -> Rect {
    Rect::new(screen_width() / 2.0 - 230.0, screen_height() / 2.0 - 78.0 + 54.0 * i as f32, 460.0, 48.0)
}
/// The keys a code is tapped on: 1 to 9, then a step back, 0, and leaving.
fn key_rect(i: usize) -> Rect {
    Rect::new(screen_width() / 2.0 + 24.0 + 82.0 * (i % 3) as f32, screen_height() / 2.0 - 134.0 + 68.0 * (i / 3) as f32, 76.0, 62.0)
}
const KEYS: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "<", "0", "X"];

/// What a class goes by in the game, from the word the server passes on.
fn calling(cls: &str) -> &'static str {
    CLASSES.into_iter().find(|c| format!("{c:?}") == cls).map_or("", |c| crate::player::class_def(c).name)
}

/// Somebody in one line. A hero without a name goes by their class, and that is not said twice.
pub fn introduced(name: &str, cls: &str, level: u32) -> String {
    let class = calling(cls);
    if class.is_empty() || name.starts_with(class) { format!("{name}, level {level}") } else { format!("{name}, {class}, level {level}") }
}

impl Game {
    /// Asks at a gate of the lobby how the hero wants to be matched.
    pub fn go_online(&mut self, mode: Mode) {
        self.online = Some(Online::new(mode));
        self.shop = None;
    }

    /// The hero's name for the others, ready to be put into a message.
    pub fn called_online(&self) -> String {
        if !self.square.name.is_empty() {
            return crate::square::quoted(&self.square.name);
        }
        let look = self.player.look.name();
        serde_json::to_string(&if look == "Nameless" { crate::player::class_def(self.player.class).name } else { look }).unwrap_or_default()
    }
    /// Whom the room now being opened is for.
    pub fn wish(&mut self, soul: String) {
        if let Some(o) = &mut self.online {
            o.wish = Some(soul);
        }
    }
    /// Whether the hero waits in a room friends can be called into.
    pub fn room_open(&self) -> bool {
        self.online.as_ref().is_some_and(|o| o.phase == Phase::Waiting && !o.room.is_empty())
    }

    /// Calls the server: for anybody (""), for a room of one's own ("new"), or for the room with this code.
    pub fn call_server(&mut self, room: &str) {
        let name = self.called_online();
        let line = self.square.line();
        let map = self.road_ahead();
        let Some(o) = &mut self.online else { return };
        // The line of the lobby serves, if there is one.
        if !o.called && !line {
            crate::phone::net(&format!("o{SERVER}"));
        }
        (o.called, o.phase, o.age, o.wrong) = (true, Phase::Calling, 0.0, "");
        crate::phone::net(&format!(
            "s{{\"t\":\"join\",\"mode\":\"{}\",\"name\":{name},\"cls\":\"{:?}\",\"level\":{},\"room\":\"{room}\",\"map\":{map},\"v\":5}}",
            o.mode.word(), self.player.class, self.player.level
        ));
        self.sfx.push(Sfx::Click);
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
        if o.called {
            // Said, so that nobody is kept waiting for a hero who is not coming back.
            crate::phone::net("s{\"t\":\"bye\"}");
            if !self.square.line() {
                crate::phone::net("c");
            }
        }
        if o.fought {
            self.enter_rift(Door::Companions);
            if let Some(gate) = self.map.portals.iter().find(|p| p.1 == Door::Match(o.mode)).map(|p| p.0) {
                self.set_down(gate + vec2(0.0, 190.0));
            }
            self.player.hp = self.player.max_hp;
            for i in 0..o.spoils {
                let at = self.player.pos + vec2(60.0 * i as f32 - 30.0 * (o.spoils - 1) as f32, 80.0);
                self.drop_loot(at, o.mode != Mode::Coop, o.mode == Mode::Coop, self.peril);
            }
        }
        self.banner = banner.to_owned();
        self.banner_timer = 4.0;
        self.paused = false;
        self.save_wanted = true;
    }

    pub fn online_input(&mut self, tap: Option<Vec2>) {
        let room = self.room_open();
        let Some(o) = &mut self.online else { return };
        let on = |r: Rect| tap.is_some_and(|at| r.contains(at));
        let enter = is_key_pressed(KeyCode::Enter);
        match o.phase {
            Phase::Choosing => {
                if on(way_rect(0)) || enter {
                    self.call_server("");
                } else if on(way_rect(1)) {
                    self.call_server("new");
                } else if on(way_rect(2)) {
                    (o.phase, o.wrong) = (Phase::Typing, "");
                    o.code.clear();
                    self.sfx.push(Sfx::Click);
                } else if crate::pad::back() || on(way_rect(3)) {
                    self.leave_online("BACK IN THE LOBBY");
                }
            }
            Phase::Typing => {
                const DIGITS: [KeyCode; 10] = [
                    KeyCode::Key0, KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9,
                ];
                let typed = DIGITS.into_iter().position(is_key_pressed).map(|d| d.to_string());
                let key = (0..KEYS.len()).find(|&i| on(key_rect(i))).map(|i| KEYS[i].to_owned()).or(typed);
                let key = if is_key_pressed(KeyCode::Backspace) { Some("<".to_owned()) } else if crate::pad::back() { Some("X".to_owned()) } else { key };
                let Some(key) = key else { return };
                self.sfx.push(Sfx::Click);
                o.wrong = "";
                match key.as_str() {
                    "X" => (o.phase, o.wrong) = (Phase::Choosing, ""),
                    "<" => drop(o.code.pop()),
                    d => o.code.push_str(d),
                }
                if o.code.len() >= 4 {
                    let code = std::mem::take(&mut o.code);
                    self.call_server(&code);
                }
            }
            Phase::Over => {
                if o.may_again() && !o.again.2 && (enter || on(start_rect())) {
                    o.again.2 = true;
                    crate::phone::net("s{\"t\":\"again\"}");
                    self.sfx.push(Sfx::Click);
                } else if crate::pad::back() || on(cancel_rect()) {
                    self.leave_online("BACK IN THE LOBBY");
                }
            }
            _ => {
                if crate::pad::back() || on(cancel_rect()) {
                    self.leave_online("BACK IN THE LOBBY");
                } else if room && on(crate::square::call_rect()) {
                    self.call_friends();
                } else if o.may_start() && (enter || on(start_rect())) {
                    crate::phone::net("s{\"t\":\"go\"}");
                    self.sfx.push(Sfx::Click);
                }
            }
        }
    }

    /// Hears the server out and answers it. Runs every frame, whatever else stands still.
    pub fn update_online(&mut self, dt: f32) {
        self.update_square(dt);
        for line in crate::phone::heard().lines() {
            if line == "!" {
                self.square.broke();
                self.line_broke();
            } else if let Ok(told) = serde_json::from_str::<Told>(line) {
                if !self.told_square(&told) {
                    self.told(told);
                }
            }
        }
        let Some(o) = &mut self.online else { return };
        o.age += dt;
        // A free server sleeps when nobody plays, and takes up to a minute to wake.
        if o.phase == Phase::Calling && o.age > 100.0 {
            self.leave_online("THE SERVER DID NOT ANSWER - TRY AGAIN");
            return;
        }
        if let Some(t) = &mut o.lost {
            *t += dt;
            if *t > PATIENCE {
                self.leave_online("THE CONNECTION WAS LOST");
                return;
            }
        }
        let Some(o) = &mut self.online else { return };
        o.knock -= dt;
        if o.knock <= 0.0 && matches!(o.phase, Phase::Waiting | Phase::Playing) && o.lost.is_none() {
            o.knock = 3.0;
            crate::phone::net(&format!("s{{\"t\":\"n\",\"k\":{:.3}}}", o.age));
        }
        if self.in_match() {
            self.send_doings(dt);
        }
    }

    /// The line is broken. In a match it is taken up again; the server keeps the hero's place for a while.
    fn line_broke(&mut self) {
        let Some(o) = &mut self.online else { return };
        match o.phase {
            Phase::Playing if o.lost.is_none() && !o.key.is_empty() => {
                (o.lost, o.ping) = (Some(0.0), None);
                crate::phone::net(&format!("o{SERVER}"));
                crate::phone::net(&format!("s{{\"t\":\"back\",\"key\":\"{}\"}}", o.key));
                self.greet_square();
            }
            // The board stays to be read, but there is nobody to go again with.
            Phase::Over => (o.again, o.called) = ((0, 0, false), false),
            _ if o.called => self.leave_online("THE CONNECTION WAS LOST"),
            _ => {}
        }
    }

    pub fn told(&mut self, m: Told) {
        let Some(o) = &mut self.online else { return };
        match m.t.as_str() {
            "you" => {
                (o.me, o.map, o.phase, o.room, o.key) = (m.id, m.map, Phase::Waiting, m.room, m.key);
                // A friend's room may be of another kind than the gate it was asked for at.
                if let Some(mode) = Mode::spoken(&m.mode) {
                    o.mode = mode;
                }
                if let Some(soul) = o.wish.take() {
                    self.call_wished(&soul);
                }
            }
            "wait" => (o.crowd, o.names, o.here) = ((m.n, m.of, m.soon), m.who, m.here),
            "full" => self.leave_online("THE SERVER IS FULL - TRY AGAIN SOON"),
            "noroom" => (o.phase, o.wrong) = (Phase::Typing, "No open room has that code"),
            "start" => {
                o.wide = m.wide > 0;
                self.enter_match(m.map, m.rim);
            }
            "n" => o.ping = Some((o.age - m.k).max(0.0)),
            "back" => {
                o.lost = None;
                self.banner = "CONNECTED AGAIN".to_owned();
                self.banner_timer = 1.6;
            }
            "gone" => self.leave_online("THE MATCH WENT ON WITHOUT YOU"),
            "w" if o.phase == Phase::Playing => self.shown(m),
            "end" if o.phase == Phase::Playing => self.match_over(m.won > 0, m.felled, m.board),
            "again" => (o.again.0, o.again.1) = (m.n, m.of),
            _ => {}
        }
    }

    fn enter_match(&mut self, map: usize, rim: (f32, f32)) {
        if let Some(o) = self.online.as_mut().filter(|_| rim.0 > 0.0 && rim.1 > 0.0) {
            o.rim = vec2(rim.0, rim.1);
        }
        // Every match is held on one of the ten maps, in its Guardian's circle.
        let wide = self.online.as_ref().is_some_and(|o| o.wide);
        // Friends in co-op walk the whole of any map there is.
        let region = (map % usize::from(if wide { SHARED } else { REGIONS })) as u8;
        self.place = Place::Rift(Door::Region(region));
        self.wave = self.depth.max(1);
        self.lay_floor(1 + map as u64);
        self.enemies.clear();
        self.dangers.clear();
        self.props.clear();
        self.quest.boss = false;
        self.sealed = !wide;
        self.guide = None;
        self.set_down(if wide { self.map.start } else { self.map.arena + vec2(0.0, 110.0) });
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
        (o.phase, o.fixes, o.potions, o.fought, o.lost) = (Phase::Playing, 0, 3, true, None);
        (o.down, o.lift, o.wave, o.ring, o.round, o.wins, o.time) = (None, 0.0, (0, 6), CIRCLE, 1, (0, 0), 0.0);
        o.lying.clear();
        o.chests.clear();
        o.powers = [0.0; 3];
        o.peers.clear();
        o.lives.clear();
        o.falls.clear();
        self.player.potions = 3;
        self.banner = format!("{}: {}", o.mode.name(), here);
        self.banner_timer = 3.0;
        self.sfx.push(Sfx::Gate);
    }

    /// Takes over how things stand, as the server has them.
    fn shown(&mut self, m: Told) {
        let mid = self.map.arena;
        let Some(o) = &mut self.online else { return };
        let gap = (m.time - o.time).clamp(0.03, 0.5);
        o.time = m.time;
        o.ring = m.ring;
        o.round = m.round;
        o.wave.0 = m.wave;
        o.left = (m.left, m.all);
        o.goal = m.goal.first().zip(m.goal.get(1)).map(|(&x, &y)| mid + vec2(x, y));
        let wide = o.wide;
        o.lying.clone_from(&m.o);
        o.chests.clone_from(&m.c);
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
                o.lift = p.h;
                o.powers = p.q;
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
                o.peers.push(Peer::new(&Named { id: p.id, ..named }, at));
            }
            let Some(q) = o.peers.iter_mut().find(|q| q.id == p.id) else { continue };
            q.heard(at, gap, vec2(p.fx, p.fy), p.r > 0);
            (q.away, q.lift, q.powers) = (p.a > 0, p.h, p.q);
            q.act(p.s, p.n, p.b > 0);
            q.life = p.l;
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
                "Orc" => Foe::Orc,
                "Thief" => Foe::Thief,
                "Guardian" => self.map.region().map_or(Foe::Guardian, guardian),
                _ => Foe::Skeleton,
            };
            (THEIRS + c.id, mid + vec2(c.x, c.y), c.l, c.c, kind, match c.grade.as_str() { "boss" => 2, "elite" => 1, _ => 0 })
        }).collect();
        if fight {
            here.extend(m.p.iter().filter(|p| p.id != o.me && p.up > 0).map(|p| (PEERS + p.id as usize, mid + vec2(p.x, p.y), p.l, 0.0, Foe::Skeleton, 0)));
        }
        let gone: Vec<(Vec2, bool)> = self.enemies.iter().filter(|e| !here.iter().any(|h| h.0 == e.pack)).map(|e| (e.pos, e.boss)).collect();
        // On a whole map only those close by are told of: one left behind has not been felled.
        let me = self.player.pos;
        for (at, boss) in gone.into_iter().filter(|g| !wide || g.0.distance(me) < 950.0) {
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
                    let giant = self.map.region() == Some(FORTRESS) && grade == 2;
                    let named = self.map.region().filter(|_| grade == 2).and_then(crate::map::lands::boss_name);
                    let e = &mut self.enemies[i];
                    if grade == 2 {
                        e.radius = if giant { crate::rites::GIANT_SIZE } else { 70.0 };
                    }
                    (e.kind, e.pos, e.gait.solid) = (kind, at, true);
                    e.name = named;
                    e.affixes.clear();
                    e.shield = (0.0, 0.0);
                    e.tint = WHITE;
                    // It glitters with what it carries.
                    e.thief = (kind == Foe::Thief).then_some(1.0);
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
            "chest" => {
                say("OPENED", GOLD);
                self.sfx.push(Sfx::Gold);
                if mine {
                    self.feel.touch(30);
                }
            }
            "thief" => {
                self.banner = "A THIEF WITH A SACK FULL OF POWER".to_owned();
                self.banner_timer = 2.5;
                self.sfx.push(Sfx::Gold);
                self.feel.touch(40);
            }
            "fled" => {
                self.banner = "THE THIEF GOT AWAY".to_owned();
                self.banner_timer = 2.0;
            }
            "caught" => {
                self.banner = if mine { "YOU CAUGHT THE THIEF!".to_owned() } else { format!("{} CAUGHT THE THIEF", o.peers.iter().find(|p| p.id == n.id).map_or("SOMEBODY", |p| &p.name).to_uppercase()) };
                self.banner_timer = 2.0;
                self.sfx.push(Sfx::Legendary);
                if mine {
                    self.feel.touch(80);
                }
            }
            "power" => {
                let (name, c) = power(&n.kind);
                say(name, c);
                if let Some(at) = at {
                    self.effects.push(Effect::new(Shape::Pillar, at, c));
                    burst(&mut self.particles, at, c, 34, 240.0);
                }
                if mine {
                    self.feel.touch(45);
                }
                self.sfx.push(Sfx::Bless);
            }
            "lifted" => {
                self.banner = if mine { "YOU ARE BACK ON YOUR FEET".to_owned() } else { format!("{} IS BACK ON THEIR FEET", o.peers.iter().find(|p| p.id == n.id).map_or("SOMEBODY", |p| &p.name).to_uppercase()) };
                self.banner_timer = 2.0;
                self.sfx.push(Sfx::Bless);
            }
            "hall" => {
                self.banner = if n.n == 0 { "THE HALLS ARE CLEAR".to_owned() } else { format!("{} OF {} CLEARED", n.of - n.n.min(n.of), n.of) };
                self.banner_timer = 2.0;
                self.sfx.push(Sfx::Level);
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
        // Nothing is said into a broken line: it would all arrive at once, long after.
        let Some(o) = self.online.as_mut().filter(|o| o.lost.is_none()) else { return };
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
        let me = format!(
            "\"x\":{:.1},\"y\":{:.1},\"fx\":{:.2},\"fy\":{:.2},\"s\":{swing:.2},\"n\":{},\"b\":{},\"r\":{}",
            at.x, at.y, p.facing.x, p.facing.y, p.step, u8::from(p.guard.up), u8::from(std::mem::take(&mut o.rolled))
        );
        // Everybody struck since the last beat goes in the same breath: the server hears only so many words a second.
        let mut struck: Vec<String> = Vec::new();
        for e in &mut self.enemies {
            let Some(l) = o.lives.iter().find(|l| l.0 == e.pack) else { continue };
            let power = (l.1 * e.max_hp - e.hp) / blow;
            if power > 0.05 {
                e.hp = l.1 * e.max_hp;
                let id = if e.pack >= PEERS { -((e.pack - PEERS) as i64) } else { (e.pack - THEIRS) as i64 };
                struck.push(format!("[{id},{:.2}]", power.min(10.0)));
            }
        }
        crate::phone::net(&format!("s{{\"t\":\"s\",{me},\"h\":[{}]}}", struck.join(",")));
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
        if self.online.as_ref().is_some_and(|o| o.wide) {
            self.walk_wide(dt);
        } else {
        // Nobody leaves the circle.
        let rim = self.online.as_ref().map_or(vec2(CIRCLE, CIRCLE), |o| o.rim) - vec2(8.0, 8.0);
        let out = (self.player.pos - self.map.arena) / rim;
        if out.length() > 1.0 {
            self.player.pos = self.map.slide(self.map.arena + out.normalize_or_zero() * rim, 18.0);
        }
        }
        let Some(o) = &mut self.online else { return };
        if let Some(down) = &mut o.down {
            *down += dt;
        }
        for q in &mut o.peers {
            q.glide(dt);
        }
    }

    /// What a hero sees of a whole map as they go: the chart fills in, and an arrow leads to the nearest band.
    fn walk_wide(&mut self, dt: f32) {
        let at = self.player.pos;
        self.flow_rest -= dt;
        if self.flow_rest > 0.0 {
            return;
        }
        self.flow_rest = 0.22;
        self.map.explore(at);
        self.guide = self.online.as_ref().and_then(|o| o.goal).filter(|p| p.distance(at) > 340.0).and_then(|goal| {
            self.map.lead(&mut self.lead, goal);
            let step = self.map.follow(&self.lead, at, 18.0)?;
            Some(((step - at).normalize_or_zero(), crate::gold::ARROW))
        });
    }

    /// The map a hero would take friends to: the land the tale is at, or the first they have not cleared yet.
    fn road_ahead(&mut self) -> u8 {
        let s = &self.story;
        if let Some(n) = s.tale_land().filter(|&n| s.roads & (1 << n) == 0) {
            return n;
        }
        // The secret isle comes first, for a hero who has felled Malachor and not yet cleared it.
        if s.isle_open() && (s.roads & (1 << ISLE) == 0 || self.rng.below(12) == 0) {
            return ISLE;
        }
        let open = if s.fifth_defeated { FORTRESS + 1 } else { WORLD };
        (0..open).find(|n| s.roads & (1 << n) == 0).unwrap_or_else(|| self.rng.below(usize::from(open)) as u8)
    }

    fn match_over(&mut self, won: bool, felled: u32, board: Vec<Ranked>) {
        let depth = 1.0 + 0.22 * (self.depth.max(1) as f32 - 1.0);
        let cleared = self.map.region().filter(|_| won && self.online.as_ref().is_some_and(|o| o.wide));
        if let Some(n) = cleared {
            // What friends clear together counts for each of them.
            self.story.roads |= 1 << n;
        }
        self.guide = None;
        let Some(o) = &mut self.online else { return };
        // Paid as a level is: so much for each one felled, and more for a win.
        let xp = depth * (if o.wide { 5.0 } else { 7.0 } * felled as f32 + if o.wide && won { 180.0 } else { 0.0 } + match (o.mode, won) { (Mode::Coop, true) => 170.0, (_, true) => 110.0, _ => 25.0 });
        o.again = (0, board.len(), false);
        (o.phase, o.earned, o.board, o.down) = (Phase::Over, (won, xp), board, None);
        o.spoils += usize::from(won);
        self.gain_xp(xp);
        self.save_wanted = true;
        self.banner_timer = 0.0;
        self.sfx.push(if won { Sfx::Legendary } else { Sfx::Fallen });
    }

    /// The line under the name of the place while a match goes on.
    pub fn match_line(&self) -> Option<String> {
        let o = self.online.as_ref().filter(|o| o.phase == Phase::Playing)?;
        if let Some(t) = o.lost {
            return Some(format!("The line is broken - calling again   {:.0}", (PATIENCE - t).max(0.0)));
        }
        let up = o.peers.iter().filter(|p| p.fallen <= 0.0).count() + usize::from(o.down.is_none());
        let line = match o.mode {
            Mode::Coop if o.down.is_some() && o.lift > 0.0 => format!("A friend is lifting you   {:.0}%", o.lift * 100.0),
            Mode::Coop if o.down.is_some() && up > 0 => "A friend can lift you by standing close".to_owned(),
            Mode::Coop if o.wide => {
                let n = o.peers.len() + 1;
                let left = if o.left.0 > 0 { format!("{} of {} bands left", o.left.0, o.left.1) } else { "The Guardian".to_owned() };
                format!("Co-op   {left}   {n} {}", if n == 1 { "player" } else { "players" })
            }
            Mode::Coop => format!("Co-op   Wave {} of {}   {} {}", o.wave.0.max(1), o.wave.1, o.peers.len() + 1, if o.peers.is_empty() { "player" } else { "players" }),
            Mode::Royale if o.ring < CIRCLE - 1.0 => format!("Battle Royale   {up} left   The circle is closing"),
            Mode::Royale => format!("Battle Royale   {up} left   The circle closes in {:.0}", (20.0 - o.time).max(0.0)),
            Mode::Versus => format!("Versus   Round {}   {} to {}", o.round, o.wins.0, o.wins.1),
        };
        let own: String = LASTING.iter().zip(o.powers).filter(|(_, left)| *left > 0.0).map(|(k, left)| format!("   {} {:.0}", power(k).0, left.ceil())).collect();
        let line = format!("{line}{own}");
        Some(o.ping.map_or(line.clone(), |p| format!("{line}   {:.0} ms", p * 1000.0)))
    }

    pub fn draw_online(&self) {
        let Some(o) = self.online.as_ref().filter(|o| o.phase != Phase::Playing) else { return };
        crate::art::layer();
        let (sw, sh) = (screen_width(), screen_height());
        let (x, y) = (sw / 2.0, sh / 2.0);
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.0, 0.05, 0.55));
        panel(x - 290.0, y - 160.0, 580.0, 320.0, mix(crate::hud::BRONZE, GOLD, 0.4));
        let title = if o.phase == Phase::Over { if o.earned.0 { "VICTORY" } else { "DEFEATED" } } else { o.mode.name() };
        if o.phase != Phase::Typing {
            centered_text(title, x, y - 108.0, 38.0, GOLD);
        }
        match o.phase {
            Phase::Choosing => {
                for (i, text) in ["QUICK MATCH", "OPEN A ROOM FOR FRIENDS", "ENTER A FRIEND'S CODE", "LEAVE"].into_iter().enumerate() {
                    button(way_rect(i), text, true);
                }
            }
            Phase::Typing => {
                let left = x - 145.0;
                centered_text("ROOM CODE", left, y - 88.0, 30.0, GOLD);
                for i in 0..4 {
                    let at = left - 111.0 + 58.0 * i as f32;
                    panel(at, y - 50.0, 48.0, 62.0, if i == o.code.len() { GOLD } else { crate::hud::BRONZE });
                    if let Some(d) = o.code.get(i..=i) {
                        centered_text(d, at + 24.0, y - 5.0, 40.0, WHITE);
                    }
                }
                if o.wrong.is_empty() {
                    centered_text("Your friend sees it", left, y + 52.0, 19.0, LIGHTGRAY);
                    centered_text("in the room they opened.", left, y + 76.0, 19.0, LIGHTGRAY);
                } else {
                    centered_text(o.wrong, left, y + 60.0, 20.0, Color::new(1.0, 0.45, 0.38, 1.0));
                }
                for (i, text) in KEYS.into_iter().enumerate() {
                    button(key_rect(i), text, true);
                }
            }
            Phase::Over => {
                centered_text(&format!("+{:.0} XP{}", o.earned.1, if o.earned.0 { "   and spoils waiting in the lobby" } else { "" }), x, y - 78.0, 20.0, WHITE);
                for (i, who) in o.board.iter().take(4).enumerate() {
                    let c = if who.id == o.me { GOLD } else { LIGHTGRAY };
                    let rounds = if o.mode == Mode::Versus { format!("   {} rounds", who.wins) } else { String::new() };
                    let crown = if who.won > 0 { "Won" } else { "Fell" };
                    centered_text(&format!("{crown}   {}   {} felled{rounds}", introduced(&who.name, &who.cls, who.level), who.felled), x, y - 42.0 + 28.0 * i as f32, 20.0, c);
                }
                button(cancel_rect(), "LOBBY", true);
                let text = if o.again.2 { format!("WAITING {} OF {}", o.again.0.max(1), o.again.1) } else if o.again.0 > 0 { format!("AGAIN? {} READY", o.again.0) } else { "PLAY AGAIN".to_owned() };
                button(start_rect(), if o.may_again() { &text } else { "THEY HAVE LEFT" }, o.may_again());
            }
            Phase::Calling => {
                centered_text("Calling the server...", x, y - 50.0, 24.0, WHITE);
                centered_text("If nobody has played for a while it takes up to a minute to wake.", x, y - 18.0, 18.0, LIGHTGRAY);
                button(cancel_rect(), "LEAVE", true);
                button(start_rect(), "START NOW", false);
            }
            _ => {
                let (n, of, soon) = o.crowd;
                let line = if soon >= 0 { format!("{n} of {of} players   Begins in {soon}") } else { format!("{n} of {of} players   Waiting for others") };
                let mut at = y - 72.0;
                if !o.room.is_empty() {
                    centered_text(&format!("ROOM CODE  {}", o.room), x, at, 30.0, WHITE);
                    at += 26.0;
                }
                centered_text(&line, x, at, 21.0, WHITE);
                for (i, who) in o.names.iter().enumerate() {
                    let c = if who.id == o.me { GOLD } else { LIGHTGRAY };
                    centered_text(&introduced(&who.name, &who.cls, who.level), x, at + 27.0 * (i + 1) as f32, 20.0, c);
                }
                if o.room.is_empty() && o.here > 0 {
                    centered_text(&if o.here == 1 { "Nobody else is online just now. A room with a code brings a friend.".to_owned() } else { format!("{} players online now", o.here) }, x, y + 72.0, 17.0, LIGHTGRAY);
                }
                if self.room_open() {
                    button(crate::square::call_rect(), "INVITE", true);
                }
                button(cancel_rect(), "LEAVE", true);
                button(start_rect(), if o.mode == Mode::Coop && n < 2 { "START ALONE" } else { "START NOW" }, o.may_start());
            }
        }
    }

    // ------------------------------------------------------------ the other heroes on the screen

    /// The circle closing in, on the floor.
    /// How much quicker this hero is on their feet for what they have picked up. The server allows as much.
    pub fn quickened(&self) -> f32 {
        self.online.as_ref().filter(|o| o.phase == Phase::Playing && o.powers[1] > 0.0).map_or(1.0, |_| 1.3)
    }
    /// The chests of a match, and how far each is open.
    pub fn chests(&self) -> Vec<(Vec2, f32)> {
        self.online.as_ref().filter(|o| o.phase == Phase::Playing).map_or(Vec::new(), |o| o.chests.iter().map(|c| (self.map.arena + vec2(c.x, c.y), c.k)).collect())
    }
    /// What lies about to be picked up, and what shines about those who have.
    fn draw_powers_lying(&self, view: &View, o: &Online) {
        let mid = self.map.arena;
        for (i, p) in o.lying.iter().enumerate() {
            let at = mid + vec2(p.x, p.y);
            if !view.sees(at, 120.0) {
                continue;
            }
            let (name, c) = power(&p.kind);
            let feet = view.screen(at);
            let size = crate::art::depth().size(feet.y);
            let beat = (self.time * 2.6 + i as f32 * 1.7).sin();
            decal(RING, feet, vec2(46.0, 46.0) * size, self.time * 0.9, alpha(c, 0.85), 1.0, 0.4);
            decal(GLOW, feet, vec2(64.0, 64.0) * size, 0.0, alpha(c, 0.45), 1.0, 0.2);
            let orb = feet - vec2(0.0, (44.0 + 6.0 * beat) * size);
            glow(orb, 46.0 * size, 46.0 * size, alpha(c, 0.75));
            stamp(crate::art::STAR, orb, vec2(44.0, 44.0) * size, self.time * 0.8, c, 1.0, 1.0);
            centered_text(name, orb.x, orb.y - 32.0 * size, 17.0, mix(c, WHITE, 0.4));
        }
        let all = std::iter::once((self.player.pos, o.powers)).chain(o.peers.iter().filter(|q| q.fallen <= 0.0).map(|q| (q.pos, q.powers)));
        for (at, powers) in all.filter(|(at, _)| view.sees(*at, 100.0)) {
            for (k, (kind, left)) in LASTING.iter().zip(powers).enumerate().filter(|(_, (_, left))| *left > 0.0) {
                let wide = 44.0 + 11.0 * k as f32;
                decal(RING, view.screen(at) + vec2(0.0, 12.0), vec2(wide, wide), self.time * (1.2 - 0.5 * k as f32), alpha(power(kind).1, 0.9 * left.min(1.0)), 1.0, 0.5);
            }
        }
    }
    pub fn draw_ring(&self, view: &View) {
        if let Some(o) = self.online.as_ref().filter(|o| o.phase == Phase::Playing) {
            self.draw_powers_lying(view, o);
        }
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
        match &self.online {
            Some(o) if o.phase == Phase::Playing || o.phase == Phase::Over => &o.peers,
            _ if self.in_lobby() => &self.square.peers,
            _ => &[],
        }
    }
    pub fn draw_peer(&self, stage: &mut Stage, art: &Art, view: &View, lights: &Lights, i: usize) {
        let q = &self.peers()[i];
        let feet = view.screen(q.pos) + vec2(0.0, 18.0);
        stage.hand = lights.lit(WHITE, q.pos);
        let forged = q.class == Class::Duce;
        if forged {
            stage.flush();
            crate::adorn::circle(feet, self.time);
            if self.foe_near(q.pos) {
                crate::adorn::settled(feet, 118.0, self.time, 1.0);
                stage.hero_halo(&art.cast, q.class, feet, HERO_SIZE, self.peer_pose(q), 1.0);
            }
        }
        stage.hero(&art.cast, q.class, feet, HERO_SIZE, WHITE, self.peer_pose(q), 0.0);
        if q.blocking {
            stage.flush();
            let shell = feet - vec2(0.0, 50.0);
            stamp(RING, shell, vec2(58.0, 70.0), self.time * 0.8, alpha(SKYBLUE, 0.8), 1.0, 0.4);
            glow(shell, 60.0, 70.0, alpha(SKYBLUE, 0.25));
        }
    }
    pub fn draw_peer_names(&self, view: &View, clear: &dyn Fn(Vec2) -> bool) {
        if !self.in_match() {
            self.draw_square_names(view, clear);
            return;
        }
        let friends = self.online.as_ref().is_some_and(|o| o.mode == Mode::Coop);
        for q in self.peers().iter().filter(|q| view.sees(q.pos, 200.0)) {
            let at = view.screen(q.pos) - vec2(0.0, 118.0);
            if !clear(at) {
                continue;
            }
            let c = if friends { Color::new(0.45, 0.95, 0.52, 1.0) } else { Color::new(1.0, 0.42, 0.36, 1.0) };
            let bar = |at: Vec2, full: f32, c: Color| {
                draw_rectangle(at.x - 37.5, at.y - 1.5, 75.0, 9.0, Color::new(0.02, 0.0, 0.03, 0.88));
                draw_rectangle(at.x - 36.0, at.y, 72.0 * full.clamp(0.0, 1.0), 6.0, c);
            };
            if q.fallen <= 0.0 {
                let line = if q.away { format!("{} - lost the line", q.name) } else { q.title() };
                centered_text(&line, at.x, at.y - 6.0, 19.0, mix(c, WHITE, 0.35));
                bar(at, q.life, c);
            } else if friends {
                // Low over where they lie.
                let at = at + vec2(0.0, 64.0);
                centered_text(&format!("Stand close to lift {}", q.name), at.x, at.y - 6.0, 19.0, mix(GOLD, WHITE, 0.3));
                bar(at, q.lift, GOLD);
            }
        }
    }
}

/// The life the server last gave whoever belongs to this group.
fn known(o: &Option<Online>, pack: usize) -> f32 {
    o.as_ref().and_then(|o| o.lives.iter().find(|l| l.0 == pack)).map_or(0.0, |l| l.1)
}

impl Peer {
    pub fn new(who: &Named, at: Vec2) -> Self {
        let class = CLASSES.into_iter().find(|c| format!("{c:?}") == who.cls).unwrap_or(Class::Barbarian);
        let down = vec2(0.0, 1.0);
        Self { id: who.id, name: who.name.clone(), class, level: who.level, pos: at, to: at, vel: Vec2::ZERO, since: 0.0, away: false, lift: 0.0, powers: [0.0; 3], facing: down, gait: Gait::new(down, 0.0), swing: 0.0, step: 0, blocking: false, roll: 0.0, life: 1.0, fallen: 0.0 }
    }
    pub fn id(&self) -> i64 {
        self.id
    }
    pub fn moving(&self) -> Vec2 {
        self.vel
    }
    pub fn title(&self) -> String {
        format!("{}  {}", self.name, self.level.max(1))
    }
    /// Takes in where they are now, `gap` seconds after the last word of it.
    pub fn heard(&mut self, at: Vec2, gap: f32, facing: Vec2, rolls: bool) {
        // Someone set down elsewhere has not run there.
        let went = (at - self.to) / gap;
        self.vel = if went.length() < 900.0 { went.clamp_length_max(620.0) } else { Vec2::ZERO };
        if went.length() >= 900.0 {
            self.pos = at;
        }
        (self.to, self.since, self.facing) = (at, 0.0, facing);
        if rolls && self.roll <= 0.0 {
            self.roll = ROLL;
        }
    }
    /// Shows a blow or a block of theirs.
    pub fn act(&mut self, swing: f32, step: u8, blocking: bool) {
        (self.step, self.blocking) = (step.min(2), blocking);
        // A swing seen part way through goes on by itself until the next word of it.
        if swing > 0.0 && (self.swing <= 0.0 || swing < self.swing - 0.4 || swing > self.swing) {
            self.swing = swing;
        }
    }
    /// Moves them between one word and the next.
    pub fn glide(&mut self, dt: f32) {
        let before = self.pos;
        // They are shown where they have got to by now, not where they were last heard of.
        self.since += dt;
        let now = self.to + self.vel * self.since.min(0.16);
        self.pos += (now - self.pos) * (dt * 14.0).min(1.0);
        let gone = (self.pos - before) / dt.max(0.001);
        let look = if self.swing > 0.0 || gone.length() < 24.0 { self.facing } else { gone };
        self.gait.tick(look, gone, 230.0, 102.0, true, dt);
        if self.swing > 0.0 {
            self.swing += dt * 2.2;
            if self.swing >= 1.0 {
                self.swing = 0.0;
            }
        }
        self.roll = (self.roll - dt).max(0.0);
        if self.fallen > 0.0 {
            self.fallen += dt;
        }
    }
    pub fn class(&self) -> Class {
        self.class
    }
}

impl Online {
    fn may_start(&self) -> bool {
        self.phase == Phase::Waiting && (self.mode == Mode::Coop || self.crowd.0 >= 2)
    }
    /// Whether enough of them are still here for another.
    fn may_again(&self) -> bool {
        self.phase == Phase::Over && self.again.1 >= if self.mode == Mode::Coop { 1 } else { 2 }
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
        heard(&mut g, r#"{"t":"end","won":1,"by":[1],"felled":2,"board":[{"id":1,"name":"Bobby","cls":"Druid","level":9,"felled":2,"wins":2,"won":1},{"id":2,"name":"Joe","cls":"Monk","level":4,"felled":0,"wins":0,"won":0}]}"#);
        assert!(g.awaiting_match() && (g.player.level, g.player.xp) != xp && g.place == Place::Rift(Door::Region(1)), "the board is read where the match was");
        // Both want another: it begins afresh.
        heard(&mut g, r#"{"t":"again","n":2,"of":2}"#);
        heard(&mut g, r#"{"t":"you","id":1,"mode":"versus","map":4,"room":"4821","key":"k"}"#);
        heard(&mut g, r#"{"t":"start","map":4,"mode":"versus","rim":[600,400]}"#);
        assert!(g.in_match() && g.place == Place::Rift(Door::Region(4)) && g.peers().is_empty() && g.enemies.is_empty() && g.match_line().is_some_and(|l| l.contains("Round 1")));
        // The line breaks and is taken up again; nobody is sent home for it.
        g.line_broke();
        assert!(g.in_match() && g.match_line().is_some_and(|l| l.contains("broken")));
        heard(&mut g, r#"{"t":"back"}"#);
        assert!(g.online.as_ref().is_some_and(|o| o.lost.is_none()));
        g.leave_online("");
        assert!(g.online.is_none() && g.place == Place::Rift(Door::Companions) && !g.loot.is_empty(), "the spoils wait in the lobby");
    }

    #[test]
    fn friends_are_taken_to_the_isle_once_malachor_has_fallen() {
        let mut g = Game::new(crate::player::Class::Monk);
        g.enter_reach(None);
        g.story.fifth_defeated = true;
        assert!((0..40).all(|_| g.road_ahead() != ISLE));
        g.story.roads |= 1 << FORTRESS;
        assert_eq!(g.road_ahead(), ISLE);
        g.online = Some(Online::new(Mode::Coop));
        g.told(Told { t: "you".to_owned(), id: 1, mode: "coop".to_owned(), map: 16, ..Told::default() });
        g.told(Told { t: "start".to_owned(), map: 16, wide: 1, ..Told::default() });
        assert!(g.map.region() == Some(ISLE) && g.whereabouts() == "ISLE OF RUINS");
    }

    #[test]
    fn friends_walk_the_whole_of_a_map() {
        let mut g = Game::new(Class::Druid);
        g.enter_reach(None);
        assert_eq!(g.road_ahead(), 0);
        (g.story.roads, g.story.fifth_defeated) = (0b11_1111, true);
        assert_eq!(g.road_ahead(), 6);
        g.online = Some(Online::new(Mode::Coop));
        g.told(Told { t: "you".to_owned(), id: 1, mode: "coop".to_owned(), map: 12, ..Told::default() });
        g.told(Told { t: "start".to_owned(), map: 12, wide: 1, ..Told::default() });
        assert!(g.in_match() && g.map.region() == Some(12) && g.player.pos.distance(g.map.start) < 60.0 && !g.sealed);
        let start = g.map.start - g.map.arena;
        let me = || There { id: 1, x: start.x, y: start.y, l: 1.0, up: 1, ..There::default() };
        let far = g.map.packs[0].pos - g.map.arena;
        let foe = |x: f32, y: f32| Creature { id: 1001, kind: "Imp".to_owned(), grade: "lesser".to_owned(), x, y, l: 1.0, c: 0.0 };
        g.told(Told { t: "w".to_owned(), time: 1.0, p: vec![me()], m: vec![foe(start.x + 200.0, start.y)], left: 9, all: 22, goal: vec![far.x, far.y], ..Told::default() });
        assert_eq!(g.enemies.len(), 1);
        for _ in 0..10 {
            g.follow_online(0.05);
        }
        assert!(g.guide.is_some() && g.match_line().is_some_and(|l| l.contains("9 of 22")));
        // One that is left behind goes without a sound.
        g.enemies[0].pos = g.player.pos + vec2(1200.0, 0.0);
        g.sfx.clear();
        g.told(Told { t: "w".to_owned(), time: 1.1, p: vec![me()], left: 9, all: 22, ..Told::default() });
        assert!(g.enemies.is_empty() && g.sfx.is_empty());
        g.told(Told { t: "end".to_owned(), won: 1, felled: 3, ..Told::default() });
        assert!(g.story.roads & (1 << 12) != 0, "it counts for each of them");
    }

    #[test]
    fn a_wrong_code_is_asked_for_again() {
        let mut g = Game::new(Class::Druid);
        g.enter_reach(None);
        g.go_online(Mode::Coop);
        assert!(g.awaiting_match() && g.online.as_ref().is_some_and(|o| !o.called && o.phase == Phase::Choosing), "nobody is called before a way is chosen");
        g.call_server("1234");
        assert!(g.online.as_ref().is_some_and(|o| o.phase == Phase::Calling && o.called));
        g.told(Told { t: "noroom".to_owned(), ..Told::default() });
        assert!(g.online.as_ref().is_some_and(|o| o.phase == Phase::Typing && !o.wrong.is_empty()));
        g.line_broke();
        assert!(g.online.is_none(), "without a line there is nothing to wait for");
    }
}
