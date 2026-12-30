//! The lobby as a place shared with everybody else who is in it, and friends: who stands there is seen by all, whoever is
//! asked and agrees is a friend from then on, and friends call each other to play. The server (`server/square.js`) only
//! passes this on; a player's friends are kept in their own save.

use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use crate::art::{alpha, centered_text, draw_rectangle, GOLD};
use crate::dungeon::View;
use crate::fx::{burst, Effect, Shape};
use crate::game::Game;
use crate::player::Class;
use crate::online::{introduced, Mode, Named, Peer, Told, SERVER};
use crate::save::Save;
use crate::sound::Sfx;
use crate::story::Door;

/// How often the hero's place is told, how long a question or a call stays, and how long to wait with a broken line.
const BEAT: f32 = 0.12;
const STAYS: f32 = 40.0;
const PAUSE: f32 = 6.0;
/// Most friends anybody has: as on the server.
const FRIENDS: usize = 60;
const ROWS: usize = 5;
/// What can be said to anybody, by its number on the server: strangers cannot write freely to each other.
const PHRASES: [&str; 12] = ["Hello!", "Follow me", "Need help", "Ready?", "Well fought", "Thank you", "Wait", "Let's go", "Good luck", "Yes", "No", "See you"];
/// How long what is said stays on the screen.
const SHOWN: f32 = 9.0;
const GREEN: Color = Color::new(0.45, 0.95, 0.52, 1.0);

/// A friend, as kept in the save.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Friend {
    pub soul: String,
    pub name: String,
}

/// A question to become friends, or a friend's call into a room or the lobby.
struct Notice {
    call: bool,
    from: Named,
    mode: Option<Mode>,
    room: String,
    age: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Friends,
    Here,
    Blocked,
}

/// Something that was said, and by whom; 0 is the player.
struct Said {
    id: i64,
    name: String,
    text: String,
    friend: bool,
    age: f32,
}

/// What is open over the game.
#[derive(Clone, PartialEq, Debug)]
enum Sheet {
    List(Tab, usize),
    /// Into which kind of match a friend is to be called.
    Call(String, String),
    /// A friend on Discord: their name, and what they go by there.
    Discord(String, String),
    /// What has been said, and what can be.
    Chat,
    /// Whether somebody is to be blocked, or reported too.
    Block(String, String),
    /// Whether a friend is to be let go.
    Part(String, String),
}

/// Voice is off until it is asked for, and works nowhere but in the lobby and in matches.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Voice {
    #[default]
    Off,
    /// The microphone has been asked for, and there is no answer yet.
    Asking,
    On,
    /// Hears the others, and says nothing.
    Muted,
}

#[derive(Default)]
pub struct Square {
    voice: Voice,
    /// The player wants to speak whenever they are online.
    speaks: bool,
    /// Who is heard just now, and for how much longer that is shown.
    heard: Vec<(String, f32)>,
    discord: String,
    pub name: String,
    named: bool,
    status: String,
    /// How long each skill and the Ultimate had to wait when last looked at, to see when one is cast.
    waits: [f32; 5],
    cast: u8,
    swung: bool,
    /// Until bumping into somebody is felt again.
    bumped: f32,
    blocked_last: bool,
    blocked: Vec<Friend>,
    /// The latest last.
    talk: Vec<Said>,
    /// How much has been said since the player last looked.
    unread: usize,
    /// The chat is folded into its strip at the edge of the screen.
    docked: bool,
    /// There is a line to the server, or one is being tried; the server has answered on it; and it is not to be tried
    /// again, because the same player is there from another window.
    line: bool,
    known: bool,
    twin: bool,
    rest: f32,
    beat: f32,
    knock: f32,
    here: bool,
    rolled: bool,
    me: i64,
    said: (Vec2, Vec2),
    crowd: Vec<Named>,
    pub peers: Vec<Peer>,
    /// The player's own secret, and their friends; and whether the save is to be written for them.
    key: String,
    pub friends: Vec<Friend>,
    changed: bool,
    read: bool,
    pals: Vec<Named>,
    /// Who has been asked, and who has been called, already.
    asked: Vec<String>,
    called: Vec<String>,
    notices: Vec<Notice>,
    sheet: Option<Sheet>,
}

fn tell(what: &str) {
    crate::phone::net(&format!("s{what}"));
}
/// Something the player has written, ready to be put into a message.
pub fn quoted(text: &str) -> String {
    serde_json::to_string(&text.to_owned()).unwrap_or_else(|_| "\"\"".to_owned())
}
/// Only what the server gives out is ever put into a message.
fn plain(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// Tests have neither a window nor keys.
fn screen() -> Vec2 {
    if cfg!(test) { vec2(1280.0, 720.0) } else { vec2(screen_width(), screen_height()) }
}
fn key(k: KeyCode) -> bool {
    !cfg!(test) && is_key_pressed(k)
}
fn back_key() -> bool {
    !cfg!(test) && crate::pad::back()
}

/// The three round buttons in a row under the hero's name: how large, and what a finger may touch of one.
const ROUND: f32 = 25.0;
fn around(x: f32) -> Rect {
    Rect::new(x - 32.0, 98.0, 64.0, 74.0)
}
fn middle(r: Rect) -> Vec2 {
    vec2(r.x + r.w / 2.0, 130.0)
}
/// Beside the button that closes the chat: the one that folds it.
fn fold_rect() -> Rect {
    let r = close_rect();
    Rect::new(r.x - 150.0, r.y, 142.0, r.h)
}
/// The folded chat, and its small buttons from the right: close, open, write.
fn strip_rect() -> Rect {
    Rect::new(12.0, 182.0, 316.0, 122.0)
}
fn strip_key(i: usize) -> Rect {
    let r = strip_rect();
    Rect::new(r.x + r.w - 38.0 * (i + 1) as f32, r.y, 38.0, 32.0)
}
fn friends_rect() -> Rect {
    around(46.0)
}
fn voice_rect() -> Rect {
    around(112.0)
}
fn chat_rect() -> Rect {
    around(178.0)
}
fn phrase_rect(i: usize) -> Rect {
    let r = sheet_rect();
    Rect::new(r.x + 20.0 + 181.0 * (i % 4) as f32, r.y + 232.0 + 50.0 * (i / 4) as f32, 176.0, 44.0)
}
fn sheet_rect() -> Rect {
    Rect::new(screen().x / 2.0 - 380.0, screen().y / 2.0 - 222.0, 760.0, 444.0)
}
fn tab_rect(i: usize) -> Rect {
    let r = sheet_rect();
    Rect::new(r.x + 20.0 + 188.0 * i as f32, r.y + 16.0, 180.0, 46.0)
}
fn close_rect() -> Rect {
    let r = sheet_rect();
    Rect::new(r.x + r.w - 142.0, r.y + 16.0, 122.0, 46.0)
}
fn row_rect(i: usize) -> Rect {
    let r = sheet_rect();
    Rect::new(r.x + 20.0, r.y + 74.0 + 60.0 * i as f32, r.w - 40.0, 54.0)
}
fn act_rect(i: usize) -> Rect {
    let r = row_rect(i);
    Rect::new(r.x + r.w - 172.0, r.y + 5.0, 164.0, 44.0)
}
fn part_rect(i: usize) -> Rect {
    let r = act_rect(i);
    Rect::new(r.x - 118.0, r.y, 110.0, r.h)
}
fn discord_rect(i: usize) -> Rect {
    let r = part_rect(i);
    Rect::new(r.x - 126.0, r.y, 118.0, r.h)
}
/// The player's own name, and that on Discord, under the list.
fn own_rect(i: usize) -> Rect {
    let r = sheet_rect();
    Rect::new(r.x + 20.0 + 220.0 * i as f32, r.y + r.h - 62.0, 212.0, 46.0)
}
fn page_rect(i: usize) -> Rect {
    let r = sheet_rect();
    Rect::new(r.x + r.w - 280.0 + 132.0 * i as f32, r.y + r.h - 62.0, 124.0, 46.0)
}
/// The answers on a sheet with one question, one under the other.
fn answer_rect(i: usize) -> Rect {
    let r = sheet_rect();
    Rect::new(r.x + r.w / 2.0 - 200.0, r.y + 118.0 + 60.0 * i as f32, 400.0, 52.0)
}
fn notice_rect() -> Rect {
    Rect::new(screen().x / 2.0 - 250.0, 92.0, 500.0, 96.0)
}
/// Yes, and no.
fn reply_rect(i: usize) -> Rect {
    let r = notice_rect();
    Rect::new(r.x + 24.0 + 232.0 * i as f32, r.y + 44.0, 220.0, 44.0)
}
/// On the panel of a room: the friends who can be called into it.
pub fn call_rect() -> Rect {
    Rect::new(screen().x / 2.0 + 146.0, screen().y / 2.0 - 150.0, 132.0, 42.0)
}

/// How a friend is doing.
fn doing(at: &str) -> &'static str {
    match at {
        "lobby" => "In the lobby",
        "match" => "In a match",
        "game" => "Playing",
        _ => "Offline",
    }
}

impl Square {
    /// Takes over what the save knows, for a hero who has just woken; and gives the save what is new.
    pub fn keep(&mut self, save: &mut Save) {
        if std::mem::take(&mut self.changed) {
            (save.name, save.named, save.blocked, save.status) = (self.name.clone(), self.named, self.blocked.clone(), self.status.clone());
            (save.soul, save.friends, save.discord, save.voice) = (self.key.clone(), self.friends.clone(), self.discord.clone(), self.speaks);
            save.write();
        } else if !self.read {
            (self.name, self.named, self.blocked, self.status) = (save.name.clone(), save.named, save.blocked.clone(), save.status.clone());
            (self.key, self.friends, self.discord, self.speaks) = (save.soul.clone(), save.friends.clone(), save.discord.clone(), save.voice);
        }
        self.read = true;
    }
    /// Whether something is open that is tapped.
    pub fn open(&self) -> bool {
        self.sheet.is_some()
    }
    pub fn line(&self) -> bool {
        self.line
    }
    fn is_friend(&self, soul: &str) -> bool {
        self.friends.iter().any(|f| f.soul == soul)
    }
    /// The others in the lobby.
    fn others(&self) -> impl Iterator<Item = &Named> {
        self.crowd.iter().filter(|n| n.id != self.me)
    }
    fn befriend(&mut self, who: &Named) {
        if !plain(&who.soul) {
            return;
        }
        self.asked.retain(|s| *s != who.soul);
        let room = self.friends.len() < FRIENDS;
        match self.friends.iter_mut().find(|f| f.soul == who.soul) {
            Some(f) => f.name.clone_from(&who.name),
            None if room => self.friends.push(Friend { soul: who.soul.clone(), name: who.name.clone() }),
            None => return,
        }
        self.changed = true;
    }
    /// The friends in the order they are listed: whoever is there comes first.
    fn listed(&self) -> Vec<(Friend, Option<&Named>)> {
        let mut all: Vec<_> = self.friends.iter().map(|f| (f.clone(), self.pals.iter().find(|p| p.soul == f.soul))).collect();
        all.sort_by_key(|(_, p)| match p.map(|p| p.at.as_str()) { Some("lobby") => 0, Some("game") => 1, Some(_) => 2, None => 3 });
        all
    }
    /// Never to be met again; and `why`, if they are to be reported too.
    fn block(&mut self, soul: &str, name: &str, why: Option<usize>) {
        if !plain(soul) {
            return;
        }
        tell(&match why {
            Some(n) => format!("{{\"t\":\"report\",\"soul\":\"{soul}\",\"why\":{n}}}"),
            None => format!("{{\"t\":\"block\",\"soul\":\"{soul}\"}}"),
        });
        self.friends.retain(|f| f.soul != soul);
        self.pals.retain(|p| p.soul != soul);
        self.notices.retain(|n| n.from.soul != soul);
        if let Some(id) = self.crowd.iter().find(|w| w.soul == soul).map(|w| w.id) {
            self.crowd.retain(|w| w.id != id);
            self.peers.retain(|p| p.id() != id);
            self.talk.retain(|t| t.id != id);
        }
        if self.blocked.len() < FRIENDS && self.blocked.iter().all(|b| b.soul != soul) {
            self.blocked.push(Friend { soul: soul.to_owned(), name: name.to_owned() });
        }
        self.changed = true;
    }
    fn hear(&mut self, id: i64, name: &str, text: &str, friend: bool) {
        self.talk.push(Said { id, name: name.to_owned(), text: text.chars().take(120).collect(), friend, age: 0.0 });
        self.unread += usize::from(id != 0);
        if self.talk.len() > 30 {
            self.talk.remove(0);
        }
    }
    fn ask(&mut self, soul: &str) {
        if plain(soul) && !self.asked.iter().any(|s| s == soul) {
            self.asked.push(soul.to_owned());
            tell(&format!("{{\"t\":\"ask\",\"soul\":\"{soul}\"}}"));
        }
    }
    fn call(&mut self, soul: &str) {
        if plain(soul) {
            self.called.push(soul.to_owned());
            tell(&format!("{{\"t\":\"call\",\"soul\":\"{soul}\"}}"));
        }
    }
    /// The last few things that were said.
    fn last(&self, n: usize) -> Vec<crate::chat_box::Line<'_>> {
        self.talk.iter().skip(self.talk.len().saturating_sub(n)).map(|t| crate::chat_box::Line { who: &t.name, text: &t.text, hue: if t.id == 0 { GOLD } else if t.friend { GREEN } else { WHITE } }).collect()
    }
    fn set_voice(&mut self, to: Voice) {
        if to == self.voice {
            return;
        }
        self.voice = to;
        crate::phone::net(match to { Voice::Off => "v0", Voice::Muted => "v2", Voice::On | Voice::Asking => "v1" });
        tell(&format!("{{\"t\":\"voice\",\"on\":{}}}", u8::from(to != Voice::Off)));
        if to == Voice::Off {
            self.heard.clear();
        }
    }
    /// What the button says.
    fn voice_sign(&self) -> &'static str {
        match self.voice { Voice::Off => "VOICE", Voice::Asking => "ASKING", Voice::On => "LIVE", Voice::Muted => "MUTED" }
    }
    /// The line is gone; everybody with it.
    pub fn broke(&mut self) {
        (self.line, self.known, self.here, self.rest) = (false, false, false, PAUSE);
        self.crowd.clear();
        self.peers.clear();
        self.pals.clear();
        self.asked.clear();
        self.notices.clear();
    }
}

impl Game {
    /// Opens the line to the server, and says who this is.
    fn step_onto_square(&mut self) {
        crate::phone::net(&format!("o{SERVER}"));
        self.greet_square();
    }
    /// Says who this is on a line that has just been opened.
    pub fn greet_square(&mut self) {
        let friends = self.square.friends.iter().filter(|f| plain(&f.soul)).map(|f| format!("\"{}\"", f.soul)).collect::<Vec<_>>().join(",");
        let blocked = self.square.blocked.iter().filter(|f| plain(&f.soul)).map(|f| format!("\"{}\"", f.soul)).collect::<Vec<_>>().join(",");
        let key = if plain(&self.square.key) { self.square.key.as_str() } else { "" };
        tell(&format!(
            "{{\"t\":\"hello\",\"key\":\"{key}\",\"name\":{},\"cls\":\"{:?}\",\"level\":{},\"friends\":[{friends}],\"blocked\":[{blocked}],\"discord\":{},\"status\":{}}}",
            self.called_online(), self.player.class, self.player.level, quoted(&self.square.discord), quoted(&self.square.status)
        ));
        (self.square.line, self.square.known, self.square.here) = (true, false, false);
    }

    /// Whoever comes into the lobby is there with everybody else. Runs every frame, whatever else stands still.
    pub fn update_square(&mut self, dt: f32) {
        let here = self.in_lobby();
        let past_gate = here || self.in_match();
        let (at, look, rolling) = (self.player.pos, self.player.facing, self.player.roll > 0.0);
        let p = &self.player;
        let swing = if p.swing > 0.0 { (1.0 - p.swing / p.swing_len.max(0.01)).clamp(0.01, 1.0) } else { 0.0 };
        let (step, block) = (p.step, p.guard.up);
        let waits = [p.skill_cds[0], p.skill_cds[1], p.skill_cds[2], p.skill_cds[3], p.ult_timer];
        let q = &mut self.square;
        if let Some(i) = (0..5).find(|&i| waits[i] > q.waits[i] + 0.2) {
            q.cast = i as u8 + 1;
        }
        q.waits = waits;
        q.rest -= dt;
        for n in &mut q.notices {
            n.age += dt;
        }
        q.notices.retain(|n| n.age < STAYS);
        for p in &mut q.peers {
            p.glide(dt);
        }
        for h in &mut q.heard {
            h.1 -= dt;
        }
        q.heard.retain(|h| h.1 > 0.0);
        for t in &mut q.talk {
            t.age += dt;
        }
        // The microphone is off the moment the hero is anywhere else.
        if !past_gate {
            q.set_voice(Voice::Off);
        } else if q.known && q.speaks && q.voice == Voice::Off {
            q.set_voice(Voice::Asking);
        }
        q.bumped -= dt;
        if here && self.online.is_none() {
            self.jostle();
        }
        let q = &mut self.square;
        if here && !q.line && !q.twin && q.rest <= 0.0 && self.online.is_none() && !self.fresh {
            self.step_onto_square();
            return;
        }
        if !q.known {
            return;
        }
        q.knock -= dt;
        if q.knock <= 0.0 {
            // So that the server knows the line still holds.
            q.knock = 10.0;
            tell("{\"t\":\"n\"}");
        }
        if q.here && !here {
            q.here = false;
            q.peers.clear();
            q.crowd.clear();
            tell("{\"t\":\"out\"}");
        }
        q.rolled |= rolling;
        q.beat -= dt;
        if here && q.beat <= 0.0 && (!q.here || q.said != (at, look) || swing > 0.0 || block != q.blocked_last || q.cast > 0 || q.swung) {
            (q.beat, q.here, q.said) = (BEAT, true, (at, look));
            let roll = u8::from(std::mem::take(&mut q.rolled));
            let cast = std::mem::take(&mut q.cast);
            // Once more after a blow, to say that it is over.
            (q.blocked_last, q.swung) = (block, swing > 0.0);
            tell(&format!("{{\"t\":\"at\",\"x\":{:.1},\"y\":{:.1},\"fx\":{:.2},\"fy\":{:.2},\"r\":{roll},\"s\":{swing:.2},\"n\":{step},\"b\":{},\"c\":{cast}}}", at.x, at.y, look.x, look.y, u8::from(block)));
        }
    }

    /// What the server says of the lobby and of friends. Returns whether it was that.
    pub fn told_square(&mut self, m: &Told) -> bool {
        let from = || Named { id: 0, name: m.name.clone(), cls: m.cls.clone(), level: m.level, soul: m.soul.clone(), ..Default::default() };
        let q = &mut self.square;
        match m.t.as_str() {
            "soul" => {
                q.known = true;
                if !q.name.is_empty() && m.name.is_empty() {
                    q.name.clear();
                    q.changed = true;
                    self.banner = "PLEASE CHOOSE ANOTHER NAME".to_owned();
                    self.banner_timer = 3.0;
                    crate::phone::net("dn");
                } else if !q.named {
                    // Once, the first time they come among others.
                    crate::phone::net("dn");
                }
                if q.voice != Voice::Off {
                    tell("{\"t\":\"voice\",\"on\":1}");
                }
                if q.key != m.key && plain(&m.key) {
                    q.key.clone_from(&m.key);
                    q.changed = true;
                }
            }
            // What the server did not find fit to be shown is asked for again.
            "named" => {
                (q.name, q.named, q.changed) = (m.name.chars().take(16).collect(), true, true);
                self.greet_square();
                // Still on the same line, and in the same place.
                self.square.known = true;
            }
            // The line over the hero's head; and then as the server lets it stand.
            "mood" => {
                q.status = m.name.chars().take(18).collect();
                q.changed = true;
                tell(&format!("{{\"t\":\"status\",\"text\":{}}}", quoted(&q.status)));
            }
            "status" => {
                if m.text != q.status {
                    self.banner = if m.text.is_empty() { "THAT STATUS CANNOT BE SHOWN" } else { "YOUR STATUS WAS SHORTENED" }.to_owned();
                    self.banner_timer = 2.5;
                    q.status.clone_from(&m.text);
                    q.changed = true;
                }
            }
            "typed" => {
                if !m.name.is_empty() {
                    tell(&format!("{{\"t\":\"say\",\"text\":{}}}", quoted(&m.name)));
                }
            }
            "say" => {
                q.hear(m.id, &m.name, &m.text, true);
                self.sfx.push(Sfx::Click);
            }
            "phrase" => {
                let friend = q.is_friend(&m.soul);
                if let Some(text) = PHRASES.get(m.n) {
                    q.hear(m.id, &m.name, text, friend);
                }
            }
            "said" => {
                q.hear(0, "You", &m.text, true);
                if m.n == 0 {
                    self.banner = "NO FRIEND IS HERE TO READ IT".to_owned();
                    self.banner_timer = 2.5;
                }
            }
            "unsaid" => {
                self.banner = "THAT CANNOT BE SENT".to_owned();
                self.banner_timer = 2.0;
            }
            "crowd" => {
                q.me = m.id;
                q.crowd.clone_from(&m.who);
                q.peers.retain(|p| m.who.iter().any(|w| w.id == p.id()));
            }
            "sq" => {
                let mut shown = Vec::new();
                for p in m.p.iter().filter(|p| p.id != q.me) {
                    let at = vec2(p.x, p.y);
                    let Some(who) = q.crowd.iter().find(|w| w.id == p.id) else { continue };
                    let i = q.peers.iter().position(|o| o.id() == p.id).unwrap_or_else(|| {
                        q.peers.push(Peer::new(who, at));
                        q.peers.len() - 1
                    });
                    let o = &mut q.peers[i];
                    o.heard(at, BEAT + 0.02, vec2(p.fx, p.fy), p.r > 0);
                    o.act(p.s, p.n, p.b > 0);
                    // A spell of theirs is light and nothing else: it is never among what this hero can hit or be hit by.
                    if p.k > 0 {
                        shown.push((o.class(), usize::from(p.k) - 1, o.pos, vec2(p.fx, p.fy)));
                    }
                }
                for (class, slot, at, way) in shown {
                    self.show_spell(class, slot, at, way);
                }
            }
            "pals" => {
                for p in &m.who {
                    if let Some(f) = q.friends.iter_mut().find(|f| f.soul == p.soul && f.name != p.name) {
                        f.name.clone_from(&p.name);
                        q.changed = true;
                    }
                }
                q.pals.clone_from(&m.who);
            }
            "ask" => {
                if !q.notices.iter().any(|n| !n.call && n.from.soul == m.soul) {
                    q.notices.push(Notice { call: false, from: from(), mode: None, room: String::new(), age: 0.0 });
                    self.sfx.push(Sfx::Bless);
                }
            }
            "friend" => {
                q.befriend(&from());
                q.notices.retain(|n| n.call || n.from.soul != m.soul);
                self.banner = format!("{} IS NOW YOUR FRIEND", m.name.to_uppercase());
                self.banner_timer = 2.5;
                self.sfx.push(Sfx::Bless);
            }
            "call" => {
                q.notices.retain(|n| !n.call || n.from.soul != m.soul);
                q.notices.push(Notice { call: true, from: from(), mode: Mode::spoken(&m.mode), room: m.room.clone(), age: 0.0 });
                self.sfx.push(Sfx::Gate);
            }
            "mic" => {
                if q.voice == Voice::Asking {
                    q.voice = Voice::On;
                    self.banner = "VOICE IS ON - ONLY YOUR FRIENDS HEAR YOU".to_owned();
                    self.banner_timer = 2.5;
                }
            }
            "nomic" => {
                (q.speaks, q.changed) = (false, true);
                q.set_voice(Voice::Off);
                self.banner = match m.name.as_str() {
                    "refused" => "THE MICROPHONE IS NOT ALLOWED - SEE YOUR DEVICE'S SETTINGS",
                    "old" => "VOICE NEEDS A NEWER BROWSER",
                    _ => "NO MICROPHONE WAS FOUND",
                }.to_owned();
                self.banner_timer = 4.0;
            }
            "talks" => match q.heard.iter_mut().find(|h| h.0 == m.soul) {
                Some(h) => h.1 = 0.6,
                None => q.heard.push((m.soul.clone(), 0.6)),
            },
            // What the player has written into the page's own field.
            "discord" => {
                q.discord = m.name.chars().take(80).collect();
                q.changed = true;
                tell(&format!("{{\"t\":\"discord\",\"name\":{}}}", quoted(&q.discord)));
            }
            "twin" => {
                q.broke();
                q.twin = true;
                self.banner = "YOU ARE IN THE LOBBY FROM ANOTHER WINDOW".to_owned();
                self.banner_timer = 4.0;
            }
            "missed" => {
                self.banner = "THEY HAVE JUST LEFT".to_owned();
                self.banner_timer = 2.0;
            }
            _ => return false,
        }
        true
    }

    /// Nobody in the lobby stands inside anybody: they are eased apart, and walking into somebody is felt by both.
    fn jostle(&mut self) {
        const ROOM: f32 = 38.0;
        let me = self.player.pos;
        let mut off = Vec2::ZERO;
        let mut hard = 0.0f32;
        for p in &self.square.peers {
            let gap = me - p.pos;
            let far = gap.length();
            if far < ROOM {
                let way = if far > 0.5 { gap / far } else { vec2(if p.id() % 2 == 0 { 1.0 } else { -1.0 }, 0.0) };
                // Half each: the other's own game does the other half.
                off += way * (ROOM - far) * 0.5;
                hard = hard.max((p.moving() - self.player.vel).dot(way));
            }
        }
        if off == Vec2::ZERO {
            return;
        }
        self.player.pos = self.map.slide(me + off.clamp_length_max(14.0), 18.0);
        if hard > 60.0 && self.square.bumped <= 0.0 {
            self.square.bumped = 0.45;
            self.feel.touch(24);
            self.feel.quake(1.5);
            burst(&mut self.particles, me - off, Color::new(0.75, 0.68, 0.58, 1.0), 9, 90.0);
        }
    }

    /// The light of somebody else's spell in the lobby, in the colour of their class. It hurts nobody.
    fn show_spell(&mut self, class: Class, slot: usize, at: Vec2, way: Vec2) {
        use crate::skills::Kind;
        let c = crate::player::class_def(class).color;
        let ahead = at + way.normalize_or_zero() * 110.0;
        let (shape, place) = match crate::skills::skills(class).get(slot).map(|s| s.kind) {
            // The Ultimate.
            None => {
                self.effects.push(Effect::new(Shape::Nova { radius: 230.0 }, at, GOLD));
                (Shape::Pillar, at)
            }
            Some(Kind::Nova { .. }) => (Shape::Nova { radius: 150.0 }, at),
            Some(Kind::Slam { .. } | Kind::Whirl { .. }) => (Shape::Slam { radius: 130.0 }, at),
            Some(Kind::Ward { .. } | Kind::Summon { .. }) => (Shape::Pillar, at),
            Some(Kind::Beam { .. }) => (Shape::Bolt { to: at + way.normalize_or_zero() * 260.0 }, at),
            Some(_) => (Shape::Blast { radius: 90.0 }, ahead),
        };
        self.effects.push(Effect::new(shape, place, c));
        burst(&mut self.particles, place, c, 26, 220.0);
    }

    /// The question or call on the screen, if there is one and nothing else is.
    fn notice(&self) -> Option<&Notice> {
        self.square.notices.first().filter(|_| self.online.is_none() && !self.dead && !self.floor_new && !self.square.open())
    }

    /// A tap in the field: on an answer, on the friends' button, or on somebody in the lobby. Returns whether it was one.
    pub fn touch_square(&mut self, tap: Option<Vec2>, view: impl Fn(Vec2) -> Vec2) -> bool {
        let on = |r: Rect| tap.is_some_and(|at| r.contains(at));
        if self.notice().is_some() {
            let yes = on(reply_rect(0));
            if yes || on(reply_rect(1)) {
                let n = self.square.notices.remove(0);
                self.answer(&n, yes);
                return true;
            }
            if on(notice_rect()) {
                return true;
            }
        }
        if self.square.docked && (self.in_lobby() || self.in_match()) && on(strip_rect()) {
            if on(strip_key(0)) {
                self.square.docked = false;
            } else if on(strip_key(1)) && !self.in_match() {
                (self.square.sheet, self.square.docked) = (Some(Sheet::Chat), false);
            } else if on(strip_key(if self.in_match() { 1 } else { 2 })) {
                crate::phone::net("dt");
            } else {
                return true;
            }
            self.square.unread = 0;
            self.sfx.push(Sfx::Click);
            return true;
        }
        if (self.in_lobby() || self.in_match()) && self.square.known && (on(voice_rect()) || key(KeyCode::K)) {
            let next = match self.square.voice { Voice::Off => Voice::Asking, Voice::On => Voice::Muted, Voice::Asking | Voice::Muted => Voice::Off };
            // Remembered for the next time online.
            (self.square.speaks, self.square.changed) = (next != Voice::Off, true);
            self.square.set_voice(next);
            self.sfx.push(Sfx::Click);
            return true;
        }
        if (self.in_lobby() || self.in_match()) && self.square.known && (on(chat_rect()) || key(KeyCode::L)) {
            self.square.unread = 0;
            // Nothing covers a fight: there it is only ever the strip.
            if self.in_match() { self.square.docked = !self.square.docked } else { (self.square.sheet, self.square.docked) = (Some(Sheet::Chat), false) }
            self.sfx.push(Sfx::Click);
            return true;
        }
        if !self.in_lobby() {
            return false;
        }
        if on(friends_rect()) || key(KeyCode::O) || crate::pad::pressed(crate::pad::LEFT_STICK) {
            let tab = if self.square.friends.is_empty() { Tab::Here } else { Tab::Friends };
            self.square.sheet = Some(Sheet::List(tab, 0));
            self.sfx.push(Sfx::Click);
            return true;
        }
        // Whoever is tapped is found in the list of those who are here.
        let Some(at) = tap else { return false };
        let who = self.square.peers.iter().find(|p| { let q = view(p.pos); (q.x - at.x).abs() < 46.0 && (-20.0..130.0).contains(&(q.y - at.y)) }).map(Peer::id);
        let Some(row) = who.and_then(|id| self.square.others().position(|n| n.id == id)) else { return false };
        self.square.sheet = Some(Sheet::List(Tab::Here, row / ROWS));
        self.sfx.push(Sfx::Click);
        true
    }

    fn answer(&mut self, n: &Notice, yes: bool) {
        self.sfx.push(Sfx::Click);
        if !n.call {
            if plain(&n.from.soul) {
                tell(&format!("{{\"t\":\"{}\",\"soul\":\"{}\"}}", if yes { "yes" } else { "no" }, n.from.soul));
            }
            return;
        }
        if !yes {
            return;
        }
        if !self.in_lobby() {
            self.enter_rift(Door::Companions);
        }
        if let Some(mode) = n.mode {
            self.go_online(mode);
            self.call_server(&n.room);
        }
    }

    /// Taps on whatever is open.
    pub fn square_input(&mut self, tap: Option<Vec2>) {
        let on = |r: Rect| tap.is_some_and(|at| r.contains(at));
        let Some(sheet) = self.square.sheet.clone() else { return };
        let room = self.room_open();
        let back = back_key() || key(KeyCode::O);
        let next = match sheet {
            Sheet::List(..) if back || on(close_rect()) => None,
            Sheet::List(tab, page) => {
                let many = match tab { Tab::Friends => self.square.friends.len(), Tab::Here => self.square.others().count(), Tab::Blocked => self.square.blocked.len() };
                let last = many.saturating_sub(1) / ROWS;
                let page = page.min(last);
                let row = (0..ROWS).find(|&i| on(act_rect(i)) || on(part_rect(i)) || on(discord_rect(i)));
                let mut next = Sheet::List(tab, page);
                if let Some(i) = (0..3).find(|&i| on(tab_rect(i))) {
                    next = Sheet::List([Tab::Friends, Tab::Here, Tab::Blocked][i], 0);
                } else if tab == Tab::Friends && on(own_rect(0)) {
                    crate::phone::net(&format!("dn{}", self.square.name));
                } else if tab == Tab::Friends && on(own_rect(1)) {
                    crate::phone::net(&format!("dp{}", self.square.discord));
                } else if on(page_rect(0)) {
                    next = Sheet::List(tab, page.saturating_sub(1));
                } else if on(page_rect(1)) {
                    next = Sheet::List(tab, (page + 1).min(last));
                } else if let Some(i) = row {
                    let n = page * ROWS + i;
                    let picked = match tab {
                        Tab::Friends => self.square.listed().get(n).map(|(f, p)| (f.soul.clone(), f.name.clone(), p.is_some())),
                        Tab::Here => self.square.others().nth(n).map(|w| (w.soul.clone(), w.name.clone(), true)),
                        Tab::Blocked => self.square.blocked.get(n).map(|b| (b.soul.clone(), b.name.clone(), false)),
                    };
                    if let Some((soul, name, there)) = picked {
                        if tab == Tab::Blocked {
                            if on(act_rect(i)) && plain(&soul) {
                                tell(&format!("{{\"t\":\"unblock\",\"soul\":\"{soul}\"}}"));
                                self.square.blocked.retain(|b| b.soul != soul);
                                self.square.changed = true;
                            }
                        } else if tab == Tab::Here && on(part_rect(i)) {
                            next = Sheet::Block(soul, name);
                        } else if !self.square.is_friend(&soul) {
                            if on(act_rect(i)) {
                                self.square.ask(&soul);
                            }
                        } else if on(part_rect(i)) && tab == Tab::Friends {
                            next = Sheet::Part(soul, name);
                        } else if tab == Tab::Friends && on(discord_rect(i)) {
                            if let Some(p) = self.square.pals.iter().find(|p| p.soul == soul && !p.discord.is_empty()) {
                                next = Sheet::Discord(name, p.discord.clone());
                            }
                        } else if on(act_rect(i)) && there {
                            if room { self.square.call(&soul) } else { next = Sheet::Call(soul, name) }
                        }
                    }
                }
                Some(next)
            }
            Sheet::Call(soul, name) => {
                let which = (0..5).find(|&i| on(answer_rect(i)));
                match which {
                    Some(i @ 0..=2) => {
                        self.go_online(Mode::ALL[i]);
                        self.call_server("new");
                        // Called as soon as the room is there.
                        self.wish(soul);
                        None
                    }
                    Some(3) => {
                        self.square.call(&soul);
                        self.banner = format!("{} IS CALLED TO THE LOBBY", name.to_uppercase());
                        self.banner_timer = 2.0;
                        None
                    }
                    _ if back || which.is_some() => Some(Sheet::List(Tab::Friends, 0)),
                    _ => Some(Sheet::Call(soul, name)),
                }
            }
            Sheet::Chat => {
                if let Some(i) = (0..PHRASES.len()).find(|&i| on(phrase_rect(i))) {
                    tell(&format!("{{\"t\":\"phrase\",\"n\":{i}}}"));
                    self.square.hear(0, "You", PHRASES[i], true);
                    None
                } else if on(own_rect(0)) {
                    crate::phone::net("dt");
                    Some(Sheet::Chat)
                } else if on(own_rect(1)) {
                    crate::phone::net(&format!("dh{}", self.square.status));
                    Some(Sheet::Chat)
                } else if on(fold_rect()) {
                    self.square.docked = true;
                    None
                } else if back || on(close_rect()) {
                    None
                } else {
                    Some(Sheet::Chat)
                }
            }
            Sheet::Block(soul, name) => {
                let which = (0..5).find(|&i| on(answer_rect(i)));
                match which {
                    Some(i @ 0..=3) => {
                        self.square.block(&soul, &name, [None, Some(0), Some(1), Some(2)][i]);
                        self.banner = if i == 0 { format!("{} IS BLOCKED", name.to_uppercase()) } else { format!("{} IS REPORTED AND BLOCKED", name.to_uppercase()) };
                        self.banner_timer = 2.5;
                        Some(Sheet::List(Tab::Here, 0))
                    }
                    _ if back || which.is_some() => Some(Sheet::List(Tab::Here, 0)),
                    _ => Some(Sheet::Block(soul, name)),
                }
            }
            Sheet::Discord(name, there) => {
                let server = there.starts_with("discord.gg/");
                if on(answer_rect(0)) {
                    crate::phone::net(&if server { format!("dohttps://{there}") } else { format!("dc{there}") });
                    if !server {
                        self.banner = "COPIED - PASTE IT UNDER ADD FRIEND IN DISCORD".to_owned();
                        self.banner_timer = 3.0;
                    }
                    self.sfx.push(Sfx::Click);
                } else if on(answer_rect(1)) && !server {
                    crate::phone::net("dohttps://discord.com/channels/@me");
                    self.sfx.push(Sfx::Click);
                }
                if back || on(answer_rect(2)) { Some(Sheet::List(Tab::Friends, 0)) } else { Some(Sheet::Discord(name, there)) }
            }
            Sheet::Part(soul, name) => {
                if on(answer_rect(0)) {
                    if plain(&soul) {
                        tell(&format!("{{\"t\":\"part\",\"soul\":\"{soul}\"}}"));
                    }
                    self.square.friends.retain(|f| f.soul != soul);
                    self.square.pals.retain(|p| p.soul != soul);
                    self.square.changed = true;
                    Some(Sheet::List(Tab::Friends, 0))
                } else if back || on(answer_rect(1)) {
                    Some(Sheet::List(Tab::Friends, 0))
                } else {
                    Some(Sheet::Part(soul, name))
                }
            }
        };
        if next != self.square.sheet {
            self.sfx.push(Sfx::Click);
        }
        self.square.sheet = next;
    }

    /// Opens the friends' list over the panel of a room.
    pub fn call_friends(&mut self) {
        self.square.called.clear();
        self.square.sheet = Some(Sheet::List(Tab::Friends, 0));
        self.sfx.push(Sfx::Click);
    }
    /// The room is there: whoever it was opened for is called into it.
    pub fn call_wished(&mut self, soul: &str) {
        self.square.called.clear();
        self.square.call(soul);
    }

    /// The line under the name of the lobby.
    pub fn square_line(&self) -> String {
        let others = self.square.others().count();
        match () {
            () if self.square.twin => "Walk into a gate to choose".to_owned(),
            () if !self.square.known => "Walk into a gate to choose   Calling the others...".to_owned(),
            () if others == 0 => "Walk into a gate to choose   You are the first one here".to_owned(),
            () => format!("Walk into a gate to choose   {} players here", others + 1),
        }
    }

    pub fn draw_square(&self) {
        if let Some(sheet) = &self.square.sheet {
            self.draw_sheet(sheet);
            return;
        }
        if self.online.is_some() || self.dead || self.floor_new {
            return;
        }
        if self.in_lobby() {
            let n = self.square.pals.len();
            crate::hud::social(middle(friends_rect()), ROUND, false, "FRIENDS", n, crate::hud::friends_icon);
        }
        if self.in_lobby() && self.square.known {
            self.draw_voice();
        }
        if let Some(n) = self.notice() {
            let r = notice_rect();
            crate::chat_box::slate(r);
            let text = match (n.call, n.mode) {
                (false, _) => format!("{} wants to be your friend", n.from.name),
                (true, None) => format!("{} calls you to the lobby", n.from.name),
                (true, Some(m)) => format!("{} calls you to play {}", n.from.name, m.spoken_as()),
            };
            centered_text(&text, r.x + r.w / 2.0, r.y + 29.0, 22.0, WHITE);
            crate::chat_box::tile(reply_rect(0), Some(crate::chat_box::Mark::Tick), if n.call { "JOIN" } else { "ACCEPT" }, crate::chat_box::Kind::First);
            crate::chat_box::tile(reply_rect(1), Some(crate::chat_box::Mark::Cross), "NOT NOW", crate::chat_box::Kind::Plain);
        }
    }

    /// Whether the folded chat lies at the edge of the screen.
    pub fn square_strip(&self) -> bool {
        self.square.docked && (self.in_lobby() || self.in_match())
    }
    /// The button for speaking, and who is heard just now. In matches too.
    pub fn draw_voice(&self) {
        let q = &self.square;
        let live = matches!(q.voice, Voice::On | Voice::Asking);
        crate::hud::social(middle(voice_rect()), ROUND, live, q.voice_sign(), 0, |p| crate::hud::mic_icon(p, live));
        crate::hud::social(middle(chat_rect()), ROUND, false, "CHAT", q.unread, crate::hud::chat_icon);
        if q.docked {
            let heard = q.heard.first().and_then(|h| q.friends.iter().find(|f| f.soul == h.0)).map(|f| f.name.as_str());
            use crate::chat_box::Mark;
            let mut keys = vec![(strip_key(0), Mark::Cross)];
            if !self.in_match() {
                keys.push((strip_key(1), Mark::Grow));
            }
            keys.push((strip_key(keys.len()), Mark::Quill));
            crate::chat_box::strip(strip_rect(), &keys, &q.last(4), heard);
            return;
        }
        // Whoever is heard, and under them what has just been written: small, along the left edge between these buttons
        // and the stick, so that nothing of it lies over the fight.
        let mut y = 184.0;
        let mut line = |name: &str, text: &str, c: Color, k: f32| {
            const MOST: f32 = 316.0;
            let who = if text.is_empty() { name.to_owned() } else { format!("{name}:") };
            let size = 18.0;
            let wide = crate::art::text_width(&who, size) + 8.0;
            let rows = folded(text, ((MOST - wide - 24.0) / (size * 0.45)) as usize);
            let long = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0) as f32 * size * 0.45;
            let high = 9.0 + 20.0 * rows.len().max(1) as f32;
            draw_rectangle(12.0, y, (wide + long + 24.0).min(MOST), high, Color::new(0.02, 0.01, 0.05, 0.74 * k));
            draw_rectangle(12.0, y, 3.0, high, alpha(c, k));
            crate::art::shadow_text(&who, 24.0, y + 20.0, size, alpha(c, k));
            for (i, row) in rows.iter().enumerate() {
                crate::art::shadow_text(row, 24.0 + wide, y + 20.0 + 20.0 * i as f32, size, alpha(WHITE, k));
            }
            y += high + 4.0;
        };
        for (soul, left) in q.heard.iter().take(1) {
            if let Some(f) = q.friends.iter().find(|f| f.soul == *soul) {
                line(&format!("{} is speaking", f.name), "", GREEN, (left * 4.0).min(1.0));
            }
        }
        let talk: Vec<&Said> = q.talk.iter().filter(|t| t.age < SHOWN).collect();
        for t in talk.iter().skip(talk.len().saturating_sub(2)) {
            let c = if t.id == 0 { GOLD } else if t.friend { GREEN } else { WHITE };
            line(&t.name, &t.text, c, ((SHOWN - t.age) * 2.0).min(1.0));
        }
    }

    fn draw_sheet(&self, sheet: &Sheet) {
        crate::art::layer();
        draw_rectangle(0.0, 0.0, screen().x, screen().y, Color::new(0.02, 0.0, 0.05, 0.55));
        let r = sheet_rect();
        let mid = r.x + r.w / 2.0;
        use crate::chat_box::{filigree, slate, tile, Kind, Mark, LEAF};
        if *sheet != Sheet::Chat {
            slate(r);
        }
        let key = |r: Rect, m: Mark, text: &str, on: bool| tile(r, Some(m), text, if on { Kind::Plain } else { Kind::Off });
        let q = &self.square;
        match sheet {
            Sheet::List(tab, page) => {
                let there = q.others().count();
                let open = |t: bool| if t { Kind::Open } else { Kind::Plain };
                tile(tab_rect(0), Some(Mark::People), &format!("FRIENDS  {}", q.friends.len()), open(*tab == Tab::Friends));
                tile(tab_rect(1), Some(Mark::Person), &format!("HERE NOW  {there}"), open(*tab == Tab::Here));
                tile(tab_rect(2), Some(Mark::Block), &format!("BLOCKED  {}", q.blocked.len()), open(*tab == Tab::Blocked));
                tile(close_rect(), None, "CLOSE  \u{d7}", Kind::Plain);
                // Under the row of tabs, in the middle of the sheet.
                filigree(vec2(mid, r.y + 7.0), r.w / 2.0 - 30.0);
                let rows: Vec<(String, String, Named, bool)> = match tab {
                    Tab::Friends => q.listed().into_iter().map(|(f, p)| (f.soul, f.name, p.cloned().unwrap_or_default(), p.is_some())).collect(),
                    Tab::Here => q.others().map(|w| (w.soul.clone(), w.name.clone(), w.clone(), true)).collect(),
                    Tab::Blocked => q.blocked.iter().map(|b| (b.soul.clone(), b.name.clone(), Named::default(), false)).collect(),
                };
                if rows.is_empty() {
                    let (a, b) = match tab {
                        Tab::Friends => ("No friends yet", "Under HERE NOW you can add anybody who is in the lobby with you."),
                        Tab::Blocked => ("Nobody is blocked", "Whoever you block never sees you, and you never see them."),
                        Tab::Here if !q.known => ("Calling the server...", "If nobody has played for a while it takes up to a minute to wake."),
                        Tab::Here => ("Nobody else is here just now", "Whoever comes into the lobby is seen here at once."),
                    };
                    centered_text(a, mid, r.y + 190.0, 28.0, LEAF);
                    centered_text(b, mid, r.y + 226.0, 19.0, LIGHTGRAY);
                }
                let page = (*page).min(rows.len().saturating_sub(1) / ROWS);
                for (i, (soul, name, who, on)) in rows.iter().skip(page * ROWS).take(ROWS).enumerate() {
                    let b = row_rect(i);
                    draw_rectangle(b.x, b.y, b.w, b.h, Color::new(0.0, 0.0, 0.0, 0.34));
                    let friend = q.is_friend(soul);
                    let most = if *tab == Tab::Friends { 280.0 } else { 390.0 };
                    let line = if *on { introduced(name, &who.cls, who.level) } else { name.clone() };
                    draw_text_fit(&line, b.x + 16.0, b.y + 25.0, 23.0, most, if !on { GRAY } else if friend { GREEN } else { WHITE });
                    let state = if *tab == Tab::Blocked { "You do not see each other" } else if *tab == Tab::Friends { doing(&who.at) } else if friend { "Your friend" } else { "In the lobby" };
                    draw_text_fit(state, b.x + 16.0, b.y + 46.0, 17.0, most, LIGHTGRAY);
                    if *tab == Tab::Here {
                        key(part_rect(i), Mark::Block, "BLOCK", true);
                    }
                    if *tab == Tab::Blocked {
                        key(act_rect(i), Mark::Tick, "UNBLOCK", true);
                    } else if friend {
                        let sent = self.room_open() && q.called.contains(soul);
                        key(act_rect(i), Mark::Arrow, if sent { "CALLED" } else { "INVITE" }, *on && !sent);
                        if *tab == Tab::Friends {
                            key(part_rect(i), Mark::Cross, "REMOVE", true);
                            if !who.discord.is_empty() {
                                key(discord_rect(i), Mark::Headset, "DISCORD", true);
                            }
                        }
                    } else {
                        let sent = q.asked.contains(soul);
                        key(act_rect(i), Mark::Plus, if sent { "ASKED" } else { "ADD FRIEND" }, !sent);
                    }
                }
                if *tab == Tab::Friends {
                    let own = if q.discord.is_empty() { "ADD YOUR DISCORD".to_owned() } else { format!("DISCORD: {}", q.discord.trim_start_matches("https://")) };
                    let name = if q.name.is_empty() { "CHOOSE A NAME".to_owned() } else { format!("NAME: {}", q.name) };
                    key(own_rect(0), Mark::Quill, &name, true);
                    key(own_rect(1), Mark::Headset, &own, true);
                }
                if rows.len() > ROWS {
                    key(page_rect(0), Mark::Fold, "BACK", page > 0);
                    key(page_rect(1), Mark::Plus, "MORE", (page + 1) * ROWS < rows.len());
                }
            }
            Sheet::Call(_, name) => {
                centered_text(&format!("CALL {} TO", name.to_uppercase()), mid, r.y + 70.0, 32.0, LEAF);
                for (i, text) in ["CO-OP", "BATTLE ROYALE", "VERSUS", "THE LOBBY", "BACK"].into_iter().enumerate() {
                    tile(answer_rect(i), None, text, Kind::Plain);
                }
            }
            Sheet::Chat => {
                let places = crate::chat_box::Places {
                    sheet: r, close: close_rect(), fold: fold_rect(), write: own_rect(0), status: own_rect(1),
                    phrases: std::array::from_fn(phrase_rect),
                };
                let status = if q.status.is_empty() { "SET A STATUS".to_owned() } else { format!("STATUS: {}", q.status) };
                crate::chat_box::window(&places, &q.last(4), &PHRASES, &status);
            }
            Sheet::Block(_, name) => {
                centered_text(&format!("BLOCK {}?", name.to_uppercase()), mid, r.y + 60.0, 32.0, LEAF);
                centered_text("You will not see each other again. A report also goes to the makers of the game.", mid, r.y + 94.0, 17.0, LIGHTGRAY);
                for (i, text) in ["BLOCK", "BLOCK AND REPORT THE NAME", "BLOCK AND REPORT WHAT THEY WROTE", "BLOCK AND REPORT WHAT THEY SAID ALOUD", "BACK"].into_iter().enumerate() {
                    tile(answer_rect(i), None, text, Kind::Plain);
                }
            }
            Sheet::Discord(name, there) => {
                let server = there.starts_with("discord.gg/");
                centered_text(&format!("{} ON DISCORD", name.to_uppercase()), mid, r.y + 58.0, 30.0, LEAF);
                centered_text(there, mid, r.y + 96.0, 26.0, WHITE);
                tile(answer_rect(0), None, if server { "JOIN THEIR SERVER" } else { "COPY THE NAME" }, Kind::Plain);
                if !server {
                    tile(answer_rect(1), None, "OPEN DISCORD", Kind::Plain);
                }
                tile(answer_rect(2), None, "BACK", Kind::Plain);
            }
            Sheet::Part(_, name) => {
                centered_text(&format!("REMOVE {}?", name.to_uppercase()), mid, r.y + 70.0, 32.0, LEAF);
                tile(answer_rect(0), None, "REMOVE", Kind::Plain);
                tile(answer_rect(1), None, "KEEP", Kind::Plain);
            }
        }
    }

    /// A status is for the lobby alone, and never seen in a match of any kind.
    fn status_shown(&self) -> bool {
        self.in_lobby() && !self.in_match()
    }
    /// The names of the others in the lobby, over their heads, wherever they do not lie under a button.
    pub fn draw_square_names(&self, view: &View, clear: &dyn Fn(Vec2) -> bool) {
        // The hero's own, as the others see it.
        if self.status_shown() && !self.square.status.is_empty() {
            let at = overhead(view, self.player.pos, 6.0);
            centered_text(&self.square.status, at.x, at.y, 17.0, GOLD);
        }
        for p in self.square.peers.iter().filter(|p| self.status_shown() && view.sees(p.pos, 200.0)) {
            let at = overhead(view, p.pos, 0.0);
            if !clear(at) {
                continue;
            }
            let friend = self.square.crowd.iter().any(|w| w.id == p.id() && self.square.is_friend(&w.soul));
            centered_text(&p.title(), at.x, at.y, 19.0, if friend { GREEN } else { WHITE });
            if let Some(w) = self.square.crowd.iter().find(|w| w.id == p.id() && !w.status.is_empty()) {
                centered_text(&w.status, at.x, at.y - 21.0, 17.0, GOLD);
            }
        }
    }
}

/// A place on the screen just over the head of a hero who stands at `p`, near or far.
fn overhead(view: &View, p: Vec2, more: f32) -> Vec2 {
    let feet = view.screen(p);
    feet - vec2(0.0, (116.0 + more) * crate::art::depth().size(feet.y))
}

/// A text in up to two rows of about `most` letters, broken between words.
fn folded(text: &str, most: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        let full = rows.len() == 2;
        match rows.last_mut() {
            Some(r) if r.chars().count() + 1 + word.chars().count() <= most => {
                r.push(' ');
                r.push_str(word);
            }
            Some(r) if full => {
                r.push_str("...");
                break;
            }
            _ => rows.push(word.chars().take(most.max(1)).collect()),
        }
    }
    rows
}

/// Text from the left, no wider than `most`.
fn draw_text_fit(text: &str, x: f32, y: f32, size: f32, most: f32, c: Color) {
    let size = crate::world_map::fitting(text, size, most);
    crate::art::shadow_text(text, x, y, size, c);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A word of the server's, as it would be read.
    fn heard(g: &mut Game, t: &str, say: impl FnOnce(&mut Told)) {
        let mut m = Told { t: t.to_owned(), ..Default::default() };
        say(&mut m);
        assert!(g.told_square(&m), "{t}");
    }
    fn one(id: i64, soul: &str, name: &str, cls: &str) -> Named {
        Named { id, soul: soul.to_owned(), name: name.to_owned(), cls: cls.to_owned(), level: 3, at: "match".to_owned(), discord: "joe_31".to_owned(), status: String::new() }
    }
    fn joe(m: &mut Told) {
        (m.soul, m.name, m.cls, m.level) = (JOE.to_owned(), "Joe".to_owned(), "Monk".to_owned(), 3);
    }
    const JOE: &str = "bbbbbbbbbbbb";

    #[test]
    fn a_status_is_shown_in_the_lobby_and_in_no_match() {
        for mode in ["coop", "royale", "versus"] {
            let mut g = Game::new(Class::Monk);
            g.enter_rift(Door::Companions);
            g.square.status = "ready".to_owned();
            assert!(g.status_shown());
            g.go_online(Mode::spoken(mode).expect("a mode"));
            g.told(Told { t: "you".to_owned(), id: 1, mode: mode.to_owned(), ..Default::default() });
            g.told(Told { t: "start".to_owned(), mode: mode.to_owned(), ..Default::default() });
            assert!(g.in_match() && !g.status_shown(), "{mode}");
            g.leave_online("");
            assert!(g.status_shown(), "and there again, back in the lobby");
        }
    }

    #[test]
    fn a_long_message_is_broken_between_words() {
        assert_eq!(folded("meet me at the fountain", 12), ["meet me at", "the fountain"]);
        assert_eq!(folded("one two three four five six", 9), ["one two", "three..."]);
        assert!(folded("", 9).is_empty());
    }

    #[test]
    fn strangers_in_the_lobby_become_friends_and_call_each_other() {
        let mut g = Game::new(Class::Druid);
        g.fresh = false;
        g.enter_rift(Door::Companions);
        g.floor_new = false;
        g.update_square(0.1);
        assert!(g.square.line() && !g.square.known, "the line is opened by itself");
        heard(&mut g, "soul", |m| m.key = "0f0f0f0f-0000-4000-8000-000000000000".to_owned());
        heard(&mut g, "crowd", |m| (m.id, m.who) = (1, vec![one(1, "aaaaaaaaaaaa", "Bobby", "Druid"), one(2, JOE, "Joe", "Monk")]));
        let near = g.player.pos + vec2(120.0, 0.0);
        heard(&mut g, "sq", |m| {
            for (id, at) in [(1, Vec2::ZERO), (2, near)] {
                m.p.push(Default::default());
                if let Some(p) = m.p.last_mut() {
                    (p.id, p.x, p.y, p.fx) = (id, at.x, at.y, 1.0);
                }
            }
        });
        assert!(g.peers().len() == 1 && g.peers()[0].class() == Class::Monk, "seen before anybody is anybody's friend");
        // Tapped, and asked.
        assert!(g.touch_square(Some(near - vec2(0.0, 40.0)), |p| p) && g.square.open());
        g.square_input(Some(act_rect(0).center()));
        assert_eq!(g.square.asked, [JOE]);
        g.square_input(Some(close_rect().center()));
        heard(&mut g, "friend", joe);
        let mut save = Save::default();
        g.square.keep(&mut save);
        assert!(save.friends.len() == 1 && save.friends[0].name == "Joe" && !save.soul.is_empty());
        let mut again = Square::default();
        again.keep(&mut save);
        assert_eq!(again.friends, save.friends);
        // The friend calls from a room of their own.
        heard(&mut g, "pals", |m| m.who = vec![one(2, JOE, "Joe", "Monk")]);
        heard(&mut g, "call", |m| {
            joe(m);
            (m.mode, m.room) = ("coop".to_owned(), "4821".to_owned());
        });
        assert!(g.touch_square(Some(reply_rect(0).center()), |p| p) && g.awaiting_match() && g.square.notices.is_empty());
        g.leave_online("");
        assert!(g.square.line(), "leaving a match does not leave the lobby");
        // And this hero calls them.
        g.square.sheet = Some(Sheet::List(Tab::Friends, 0));
        g.square_input(Some(act_rect(0).center()));
        assert!(matches!(g.square.sheet, Some(Sheet::Call(..))));
        g.square_input(Some(answer_rect(2).center()));
        assert!(!g.square.open() && g.awaiting_match());
        g.told(Told { t: "you".to_owned(), id: 1, mode: "versus".to_owned(), room: "1234".to_owned(), key: "k".to_owned(), ..Default::default() });
        assert_eq!(g.square.called, [JOE]);
        // A voice: asked for, heard, muted, and gone with the lobby.
        g.leave_online("");
        g.square.sheet = None;
        assert!(g.touch_square(Some(voice_rect().center()), |p| p) && g.square.voice == Voice::Asking);
        heard(&mut g, "mic", |_| {});
        heard(&mut g, "talks", |m| m.soul = JOE.to_owned());
        assert!(g.square.voice == Voice::On && g.square.heard.len() == 1);
        assert!(g.touch_square(Some(voice_rect().center()), |p| p) && g.square.voice == Voice::Muted);
        g.enter_reach(None);
        g.update_square(0.01);
        assert!(g.square.voice == Voice::Off && g.square.speaks, "off everywhere else, and wanted again the next time");
        g.enter_rift(Door::Companions);
        g.update_square(0.01);
        assert!(g.square.voice == Voice::Asking);
        heard(&mut g, "nomic", |m| m.name = "refused".to_owned());
        assert!(g.square.voice == Voice::Off && !g.square.speaks, "whoever says no is not asked every time");
        // And their name on Discord.
        g.square.sheet = Some(Sheet::List(Tab::Friends, 0));
        g.square_input(Some(discord_rect(0).center()));
        assert_eq!(g.square.sheet, Some(Sheet::Discord("Joe".to_owned(), "joe_31".to_owned())));
        g.square.sheet = None;
        // Words and phrases, and a name of one's own.
        heard(&mut g, "say", |m| (m.id, m.name, m.text) = (2, "Joe".to_owned(), "over here".to_owned()));
        heard(&mut g, "phrase", |m| (m.id, m.name, m.n) = (2, "Joe".to_owned(), 1));
        assert_eq!(g.square.talk.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["over here", "Follow me"]);
        g.square.sheet = Some(Sheet::Chat);
        g.square_input(Some(phrase_rect(0).center()));
        assert!(!g.square.open() && g.square.talk.last().is_some_and(|t| t.id == 0 && t.text == "Hello!"));
        heard(&mut g, "named", |m| m.name = "Bobby Joe".to_owned());
        assert!(g.square.name == "Bobby Joe" && g.square.named && g.square.known);
        heard(&mut g, "soul", |m| m.key = "0f".to_owned());
        assert!(g.square.name.is_empty(), "the server would not have it");
        // Folded away, the chat stays at the edge; from there it is opened again, or closed.
        g.square.sheet = Some(Sheet::Chat);
        g.square_input(Some(fold_rect().center()));
        assert!(!g.square.open() && g.square.docked);
        assert!(g.touch_square(Some(strip_key(1).center()), |p| p) && g.square.open() && !g.square.docked);
        g.square_input(Some(fold_rect().center()));
        assert!(g.touch_square(Some(strip_key(0).center()), |p| p) && !g.square.docked && !g.square.open());
        g.square.sheet = Some(Sheet::Chat);
        g.square_input(Some(close_rect().center()));
        assert!(!g.square.open() && !g.square.docked);
        // A status, and blows and spells that are seen and hurt nobody.
        heard(&mut g, "mood", |m| m.name = "looking for a co-op game".to_owned());
        assert_eq!(g.square.status, "looking for a co-o");
        heard(&mut g, "status", |m| m.text = String::new());
        assert!(g.square.status.is_empty());
        heard(&mut g, "crowd", |m| (m.id, m.who) = (1, vec![one(1, "aaaaaaaaaaaa", "Bobby", "Druid"), one(2, JOE, "Joe", "Monk")]));
        let (life, effects) = (g.player.hp, g.effects.len());
        for k in 1..=5 {
            let here = g.player.pos;
            heard(&mut g, "sq", |m| {
                m.p.push(Default::default());
                if let Some(p) = m.p.last_mut() {
                    (p.id, p.x, p.y, p.fx, p.s, p.n, p.b, p.k) = (2, here.x, here.y, 1.0, 0.3, 1, 1, k);
                }
            });
        }
        assert!(g.effects.len() >= effects + 5 && g.player.hp == life && g.enemies.is_empty());
        g.floor_new = false;
        for slot in 0..4 {
            g.cast_skill(slot, g.player.pos);
        }
        g.update_square(0.001);
        assert!(g.square.cast > 0 || g.square.waits.iter().any(|w| *w > 0.0), "the hero's own spells are told");
        assert!(g.enemies.is_empty() && g.dangers.is_empty() && g.player.hp == life);
        // Two who walk into each other are eased apart, and it is felt.
        let (here, was) = (g.player.pos, g.player.vel);
        g.square.peers[0].pos = here + vec2(20.0, 0.0);
        g.player.vel = vec2(200.0, 0.0);
        g.feel.felt = 0;
        g.jostle();
        assert!(g.feel.felt > 0 && g.player.pos.distance(g.square.peers[0].pos) > 24.0);
        (g.player.pos, g.player.vel) = (here, was);
        // Blocked: gone from the friends, from the lobby and from the talk, until they are let back in.
        heard(&mut g, "crowd", |m| (m.id, m.who) = (1, vec![one(1, "aaaaaaaaaaaa", "Bobby", "Druid"), one(2, JOE, "Joe", "Monk")]));
        g.square.sheet = Some(Sheet::List(Tab::Here, 0));
        g.square_input(Some(part_rect(0).center()));
        g.square_input(Some(answer_rect(2).center()));
        assert!(g.square.friends.is_empty() && g.square.others().count() == 0 && g.square.blocked.len() == 1 && g.square.talk.iter().all(|t| t.id == 0));
        g.square.sheet = Some(Sheet::List(Tab::Blocked, 0));
        g.square_input(Some(act_rect(0).center()));
        assert!(g.square.blocked.is_empty());
        g.square.friends.push(Friend { soul: JOE.to_owned(), name: "Joe".to_owned() });
        g.square.sheet = None;
        // Out of the lobby nobody is left standing about, and the line stays for a friend's call.
        g.leave_online("");
        g.enter_reach(None);
        g.update_square(0.2);
        assert!(g.peers().is_empty() && g.square.line());
        g.square.broke();
        assert!(!g.square.line() && g.square.friends.len() == 1);
    }

    #[test]
    fn a_no_is_said_and_a_friend_can_be_let_go() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        g.floor_new = false;
        heard(&mut g, "ask", |m| (m.soul, m.name) = ("cccccccccccc".to_owned(), "Ann".to_owned()));
        assert!(!g.touch_square(None, |p| p));
        assert!(g.touch_square(Some(reply_rect(1).center()), |p| p) && g.square.notices.is_empty() && g.square.friends.is_empty());
        g.square.friends.push(Friend { soul: "cccccccccccc".to_owned(), name: "Ann".to_owned() });
        g.square.sheet = Some(Sheet::Part("cccccccccccc".to_owned(), "Ann".to_owned()));
        g.square_input(Some(answer_rect(0).center()));
        assert!(g.square.friends.is_empty() && g.square.open());
    }
}
