//! The playtest bot, behind `?bot=1` and `?bot=all` in the page's address. It plays with fingers of
//! its own on the same on-screen controls a thumb uses, keeps score, and never touches a saved hero.

use std::cell::Cell;

use macroquad::prelude::*;

use crate::art::{self, centered_text, shadow_text, GOLD};
use crate::foes::Mood;
use crate::game::Game;
use crate::map::Flow;
use crate::phone;
use crate::player::{class_def, Class, CLASSES};
use crate::rng::Rng;
use crate::skills::skills;
use crate::story::Door;
use crate::touch::{self, button, death_button, Finger, STICK_REACH};

/// Real seconds each hero plays unless the address says otherwise.
const TURN: f32 = 120.0;
/// Standing within this many units for this many seconds is a stop worth writing down.
const SPOT: f32 = 24.0;
const STILL: f32 = 3.0;
/// The most game time one frame may cover; anything slower than this does slow the game down.
pub const LONGEST: f32 = 0.1;
const STICK: u64 = 9001;
const STRIKE: u64 = 9002;
const PRESS: u64 = 9003;

thread_local! {
    /// Life taken from monsters and from the hero since the bot last looked.
    static DEALT: Cell<f32> = const { Cell::new(0.0) };
    static TAKEN: Cell<f32> = const { Cell::new(0.0) };
}
/// Notes life a monster lost. Only the bot ever reads it.
pub fn dealt(life: f32) {
    DEALT.with(|d| d.set(d.get() + life));
}
/// Notes life the hero lost.
pub fn taken(life: f32) {
    TAKEN.with(|d| d.set(d.get() + life));
}

fn heading_of(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}

/// How one hero got on.
#[derive(Clone, Default)]
struct Score {
    rift: u32,
    level: u32,
    kills: u32,
    deaths: u32,
    dealt: f32,
    taken: f32,
    potions: u32,
    loot: u32,
    /// Seconds of play: in all, since the last death, and the longest life.
    played: f32,
    life: f32,
    longest: f32,
    frames: u32,
    clock: f32,
    worst: f32,
    /// Seconds spent in the game's own code, as the page measured them.
    work: f32,
    graphics: &'static str,
    /// Times the page was put away.
    aways: u32,
    stops: u32,
    /// Stops where the stick was pushed and the hero did not move.
    blocked: u32,
    last: String,
}

impl Score {
    fn fps(&self) -> f32 {
        if self.clock > 0.0 { self.frames as f32 / self.clock } else { 0.0 }
    }
}

impl Score {
    fn work_ms(&self) -> f32 {
        if self.frames > 0 { self.work * 1000.0 / self.frames as f32 } else { 0.0 }
    }
}

/// A press on one of the buttons or a card, by the bot's third finger.
#[derive(Clone, Copy)]
struct Press {
    at: Vec2,
    /// How far it slides before it is let go.
    slide: Vec2,
    age: f32,
    down: bool,
}

/// Where the hero has been standing.
#[derive(Default)]
struct Rest {
    at: Vec2,
    secs: f32,
    pushed: f32,
    /// Ground covered all the same, going back and forth.
    went: f32,
    from: Vec2,
    noted: bool,
}

pub struct Pilot {
    queue: Vec<Class>,
    turn: usize,
    left: f32,
    secs: f32,
    scores: Vec<(Class, Score)>,
    rng: Rng,
    flow: Flow,
    floor: (u64, u32),
    // Fingers.
    stick: Vec2,
    holding: bool,
    strike: bool,
    press: Option<Press>,
    // Judgement.
    circle: f32,
    turned: f32,
    detour: (Vec2, f32),
    /// The find being walked to and for how long, and finds given up on.
    find: (Vec2, f32),
    spurned: Vec<Vec2>,
    was: (u32, usize, bool),
    rest: Rest,
    beat: f32,
    skip: u8,
    /// Where the hero was last headed.
    aim: Vec2,
    /// Seconds left of sticking to that, so two equal choices do not have the hero pacing.
    firm: f32,
}

impl Pilot {
    /// The bot the page's address asks for, if any.
    pub fn called(seed: u64) -> Option<Self> {
        let mode = phone::bot(0);
        if mode == 0 {
            return None;
        }
        let mut rng = Rng::new(seed);
        let queue = match (mode, usize::try_from(phone::bot(1)).ok().and_then(|i| CLASSES.get(i))) {
            (2, _) => CLASSES.to_vec(),
            (_, Some(&class)) => vec![class],
            _ => vec![CLASSES[rng.below(CLASSES.len())]],
        };
        let secs = phone::bot(2);
        Some(Self::new(queue, if secs > 0 { secs as f32 } else { TURN }, rng))
    }

    fn new(queue: Vec<Class>, secs: f32, rng: Rng) -> Self {
        Self {
            queue, turn: 0, left: secs, secs, scores: Vec::new(), rng, flow: Flow::default(), floor: (0, 0),
            stick: Vec2::ZERO, holding: false, strike: false, press: None,
            circle: 1.0, turned: 0.0, detour: (Vec2::ZERO, 0.0), find: (Vec2::ZERO, 0.0), spurned: Vec::new(),
            was: (0, 0, false), rest: Rest::default(), beat: 0.0, skip: 0, aim: Vec2::ZERO, firm: 0.0,
        }
    }

    pub fn finished(&self) -> bool {
        self.turn >= self.queue.len()
    }

    /// A brand new hero of the class whose turn it is, set down in the first Rift.
    pub fn begin(&mut self) -> Option<Game> {
        let class = *self.queue.get(self.turn)?;
        let mut g = Game::new(class);
        g.dress_wanted = true;
        g.enter_rift(Door::Deep);
        self.left = self.secs;
        self.scores.push((class, Score::default()));
        self.settle();
        self.was = (g.player.potions, 0, false);
        DEALT.with(|d| d.set(0.0));
        TAKEN.with(|d| d.set(0.0));
        phone::log(&format!("BOT start hero={} turn={}/{} secs={:.0}", class_def(class).name, self.turn + 1, self.queue.len(), self.secs));
        Some(g)
    }

    /// Forgets everything tied to one floor.
    fn settle(&mut self) {
        self.flow = Flow::default();
        self.spurned.clear();
        self.rest = Rest::default();
        self.detour.1 = 0.0;
        self.find.1 = 0.0;
        self.firm = 0.0;
        // The frames that follow a floor being built say nothing about play.
        self.skip = 3;
    }

    /// Where the bot's fingers are this frame, for the same reader that follows real ones.
    pub fn fingers(&mut self, game: Option<&Game>, dt: f32) -> Vec<Finger> {
        let (sw, sh) = (screen_width(), screen_height());
        let dt = dt.min(LONGEST);
        match game {
            Some(g) if !g.floor_new => self.decide(g, sw, sh, dt),
            _ => (self.stick, self.strike) = (Vec2::ZERO, false),
        }
        let playing = game.is_some_and(|g| !g.dead && !g.floor_new);
        self.lay_fingers(playing, sw, sh, dt)
    }

    fn lay_fingers(&mut self, playing: bool, sw: f32, sh: f32, dt: f32) -> Vec<Finger> {
        let mut out = Vec::new();
        let base = vec2(130.0, sh - 130.0);
        // A finger still on "Try again" counts as the stick thumb until it lifts, so wait for it.
        let playing = playing && (self.holding || self.press.is_none());
        // The stick thumb comes down in the middle and slides; it stays down between pushes.
        if playing {
            let at = if self.holding { base + self.stick * STICK_REACH } else { base };
            out.push(Finger { id: STICK, at, phase: TouchPhase::Moved });
        }
        self.holding = playing;
        if playing && self.strike {
            out.push(Finger { id: STRIKE, at: button(touch::ATTACK, sw, sh).0, phase: TouchPhase::Stationary });
        }
        if let Some(p) = &mut self.press {
            // Down, a short slide if it is an aimed skill, and up.
            let share = (p.age / 0.10).min(1.0);
            let last = p.down && p.age > if p.slide == Vec2::ZERO { 0.05 } else { 0.18 };
            let phase = if last { TouchPhase::Ended } else if p.down { TouchPhase::Moved } else { TouchPhase::Started };
            out.push(Finger { id: PRESS, at: p.at + p.slide * share, phase });
            p.down = true;
            p.age += dt;
            if last {
                self.press = None;
            }
        }
        out
    }

    fn tap(&mut self, at: Vec2) {
        self.drag(at, Vec2::ZERO);
    }
    fn drag(&mut self, at: Vec2, slide: Vec2) {
        if self.press.is_none() {
            self.press = Some(Press { at, slide, age: 0.0, down: false });
        }
    }

    fn decide(&mut self, g: &Game, sw: f32, sh: f32, dt: f32) {
        (self.stick, self.strike) = (Vec2::ZERO, false);
        // Cards and buttons in the way of play are tapped like anyone would.
        if g.dead {
            if g.fallen > 1.2 {
                self.tap(death_button(0, sw, sh).center());
            }
            return;
        }
        if g.talk.as_ref().is_some_and(|t| t.age > 0.5) {
            return self.tap(vec2(sw / 2.0, sh - 120.0));
        }
        if g.quest.choosing() {
            if g.quest.offer_age > 0.9 {
                let i = self.rng.below(g.quest.offer.len());
                self.tap(crate::panes::power_rect(i).center());
            }
            return;
        }
        if g.evolving() {
            if g.evolve_age > 0.9 {
                let i = self.rng.below(3);
                self.tap(crate::panes::power_rect(i).center());
            }
            return;
        }
        if g.talk.is_some() || g.quest.depart.is_some() {
            return;
        }
        self.firm -= dt;
        let me = g.player.pos;
        let reach = class_def(g.player.class).range;
        let ranged = reach > 200.0;
        let hp = g.player.hp / g.player.max_hp;
        let foes: Vec<(f32, Vec2)> = g.enemies.iter().filter(|e| e.awake && e.thief.is_none())
            .map(|e| ((e.pos.distance(me) - e.radius).max(0.0), e.pos))
            .filter(|f| f.0 < 800.0 && g.map.sight(me, f.1)).collect();
        let near = foes.iter().copied().min_by(|a, b| a.0.total_cmp(&b.0));

        // ---- left thumb
        let mut way = self.heading(g, me, near, if ranged { reach * 0.72 } else { reach * 0.55 }, ranged, hp, dt);
        if self.detour.1 > 0.0 {
            self.detour.1 -= dt;
            way = self.detour.0;
        }
        let hot = g.dangers.iter().any(|d| d.covers(me) && d.delay - d.age < 0.30)
            || g.shots.iter().any(|s| s.pos.distance(me) < 70.0 && (me - s.pos).dot(s.vel) > 0.0)
            || g.enemies.iter().any(|e| matches!(e.mood, Mood::Rush { .. }) && e.pos.distance(me) < 120.0);
        if hot && way == Vec2::ZERO {
            way = near.map_or(vec2(1.0, 0.0), |f| (me - f.1).normalize_or_zero().perp());
        }
        self.stick = way.clamp_length_max(1.0);

        // ---- right thumb: one press at a time, the most pressing first
        self.strike = near.is_some_and(|f| f.0 < reach + 60.0);
        if hp < 0.45 && g.player.potions > 0 && g.player.potion_cd <= 0.0 {
            return self.tap(button(touch::POTION, sw, sh).0);
        }
        if hot && g.player.roll_cd <= 0.0 && g.player.roll <= 0.0 {
            return self.tap(button(touch::DODGE, sw, sh).0);
        }
        let grim = g.enemies.iter().any(|e| (e.elite || e.boss) && e.awake && e.pos.distance(me) < 420.0);
        let close = foes.iter().filter(|f| f.0 < 300.0).count();
        if g.fatal.ready() && (close >= 3 || grim) {
            return self.tap(button(touch::FATAL, sw, sh).0);
        }
        if g.bless.open > 0.0 && !g.player.held.is_empty() {
            return self.tap(crate::blessings::choice(0, sw, sh).0);
        }
        if !g.player.held.is_empty() && g.enemies.iter().any(|e| e.boss && e.awake) && g.player.blessings.iter().all(|s| *s <= 0.0) {
            return self.tap(button(touch::BLESS, sw, sh).0);
        }
        if g.player.ult >= 100.0 && (close >= 3 || grim) {
            return self.tap(button(touch::ULT, sw, sh).0);
        }
        let Some((gap, foe)) = near else { return };
        if self.press.is_some() || !(close >= 2 || grim) || gap > 480.0 {
            return;
        }
        for (slot, skill) in skills(g.player.class).iter().enumerate() {
            if g.player.skill_cds[slot] > 0.0 {
                continue;
            }
            let at = button(slot + 1, sw, sh).0;
            if !skill.kind.aimed() {
                // Bursts around the hero are worth nothing at a distance.
                if gap < 190.0 {
                    return self.tap(at);
                }
                continue;
            }
            // The same pull a thumb would make: a share of full reach, in screen directions.
            let to = foe - me;
            let pull = vec2(to.x, to.y * 0.82) / 520.0 * 95.0;
            let pull = if pull.length() < 30.0 { pull.normalize_or_zero() * 30.0 } else { pull.clamp_length_max(95.0) };
            // A hunter's dash carries them away from trouble, a fighter's into it.
            let dash = matches!(skill.kind, crate::skills::Kind::Dash { .. });
            if dash && ranged && gap > 200.0 {
                continue;
            }
            return self.drag(at, if dash && ranged { -pull } else { pull });
        }
    }

    /// Which way to push the stick.
    #[allow(clippy::too_many_arguments)]
    fn heading(&mut self, g: &Game, me: Vec2, near: Option<(f32, Vec2)>, keep: f32, ranged: bool, hp: f32, dt: f32) -> Vec2 {
        let weak = hp < 0.35;
        if let Some((gap, _)) = near {
            if (ranged && gap < keep * 0.7) || (weak && gap < 330.0) {
                return self.away(g, me);
            }
        }
        // Finds on the ground, once nothing is close.
        let calm = near.is_none_or(|f| f.0 > 380.0);
        let finds = g.loot.iter().map(|l| l.pos).chain(g.fallen_stones.iter().map(|f| f.pos))
            .chain(g.orbs.iter().map(|o| o.pos).filter(|_| hp < 0.9));
        let find = finds
            .filter(|p| !self.spurned.iter().any(|s| s.distance(*p) < 8.0))
            .map(|p| (p.distance(me), p))
            .filter(|f| f.0 < if calm { 900.0 } else { 130.0 })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, p)) = find {
            // Something that cannot be reached in a while is left alone.
            self.find = if self.find.0.distance(p) < 8.0 { (p, self.find.1 + dt) } else { (p, 0.0) };
            if self.find.1 > 8.0 {
                self.spurned.push(p);
            }
            return self.towards(g, me, p);
        }
        if let Some((gap, foe)) = near {
            if gap > keep {
                return self.towards(g, me, foe);
            }
            // In reach: keep circling, which is what makes blows miss.
            self.turned -= dt;
            if self.turned <= 0.0 {
                (self.circle, self.turned) = (if self.rng.chance(0.5) { 1.0 } else { -1.0 }, self.rng.range(1.2, 2.8));
            }
            let round = (me - foe).normalize_or_zero().perp() * self.circle;
            if !g.map.walkable(me, me + round * 70.0, 18.0) {
                self.circle = -self.circle;
            }
            return round * 0.75;
        }
        // Nobody about: shrines and chests on the way, then the gate, then the nearest pack.
        let share = g.quest.share();
        let goal = g.quest.open.map(|_| g.map.gate + vec2(0.0, 40.0))
            .or_else(|| g.quest.shrines.iter().find(|s| s.used.is_none() && share > 0.25).map(|s| s.pos + vec2(0.0, 60.0)))
            .or_else(|| g.quest.vaults.iter().find(|v| v.waves.is_none() && share > 0.5).map(|v| v.pos + vec2(0.0, 55.0)))
            .or_else(|| {
                let far = |p: Vec2| g.map.trek(&g.flow, p).unwrap_or(1e9);
                g.enemies.iter().filter(|e| e.thief.is_none()).map(|e| e.pos).min_by(|a, b| far(*a).total_cmp(&far(*b)))
            });
        goal.map_or(Vec2::ZERO, |p| self.towards(g, me, p))
    }

    fn towards(&mut self, g: &Game, me: Vec2, p: Vec2) -> Vec2 {
        let p = if self.firm > 0.0 && self.aim.distance(p) > 80.0 && self.aim.distance(me) > 50.0 {
            self.aim
        } else {
            if self.aim.distance(p) > 80.0 {
                self.firm = 1.2;
            }
            self.aim = p;
            p
        };
        if g.map.walkable(me, p, 18.0) {
            return (p - me).normalize_or_zero();
        }
        g.map.lead(&mut self.flow, p);
        (g.map.follow(&self.flow, me, 18.0).unwrap_or(p) - me).normalize_or_zero()
    }

    /// The most open way out from everything that is after the hero.
    fn away(&self, g: &Game, me: Vec2) -> Vec2 {
        let worth = |way: Vec2| {
            let p = me + way * 120.0;
            let fear: f32 = g.enemies.iter().filter(|e| e.awake).map(|e| e.pos.distance(p)).filter(|d| *d < 500.0).map(|d| 130.0 / (d + 30.0)).sum();
            let floor = if g.dangers.iter().any(|d| d.covers(p)) { 4.0 } else { 0.0 };
            fear + floor - g.map.free(p).min(160.0) / 160.0 - way.dot(self.stick) * 0.15
        };
        (0..16).map(|i| heading_of(i as f32 * std::f32::consts::TAU / 16.0))
            .filter(|w| g.map.walkable(me, me + *w * 60.0, 18.0))
            .min_by(|a, b| worth(*a).total_cmp(&worth(*b)))
            .unwrap_or(Vec2::ZERO)
    }

    /// Keeps score after the game has moved on by `frame` real seconds. Returns true once this hero's turn is over.
    pub fn watch(&mut self, g: &mut Game, frame: f32) -> bool {
        // There is no thumb gesture worth testing in spending points, so they are simply spent.
        while g.player.points_left() > 0 {
            let k = g.player.points_left() as usize % 4;
            g.player.spend(crate::evolve::Attr::ALL[k]);
        }
        let floor = (g.floor_seed, g.wave);
        let name = class_def(g.player.class).name;
        if self.floor != floor {
            self.floor = floor;
            self.settle();
            phone::log(&format!("BOT rift hero={name} rift={} seed={} level={}", g.wave, g.floor_seed, g.player.level));
        }
        let Some((_, s)) = self.scores.last_mut() else { return true };
        s.dealt += DEALT.with(|d| d.replace(0.0));
        s.taken += TAKEN.with(|d| d.replace(0.0));
        (s.rift, s.level, s.kills) = (s.rift.max(g.wave), g.player.level, g.kills);
        if g.player.potions < self.was.0 {
            s.potions += self.was.0 - g.player.potions;
        }
        s.loot += self.was.1.saturating_sub(g.loot.len()) as u32;
        // Paused from a keyboard: nothing to judge.
        if g.paused {
            return false;
        }
        if g.floor_new || self.skip > 0 {
            self.skip = self.skip.saturating_sub(u8::from(!g.floor_new));
            self.was = (g.player.potions, g.loot.len(), g.dead);
            return false;
        }
        // The page was in the background, or the phone asleep: that says nothing about the game.
        if phone::bot(4) == 1 || frame > 5.0 {
            s.aways += 1;
            self.skip = 10;
            phone::log(&format!("BOT away hero={name} for={frame:.1}s, not counted"));
            return false;
        }
        s.graphics = g.graphics;
        s.work += phone::bot(3) as f32 / 1e6;
        s.frames += 1;
        s.clock += frame;
        s.worst = s.worst.max(frame);
        self.left -= frame;
        let dt = frame.min(LONGEST);
        let place = g.player.pos;
        if g.dead && !self.was.2 {
            s.deaths += 1;
            phone::log(&format!("BOT death hero={name} rift={} survived={:.1}s at=({:.0},{:.0}) seed={}", g.wave, s.life, place.x, place.y, g.floor_seed));
            s.life = 0.0;
        }
        self.was = (g.player.potions, g.loot.len(), g.dead);
        if !g.dead {
            s.played += dt;
            s.life += dt;
            s.longest = s.longest.max(s.life);
        }

        // Standing still, whether something is in the way or the bot chose to.
        let free = !g.dead && !g.quest.choosing() && !g.evolving() && g.quest.depart.is_none() && g.talk.is_none();
        let r = &mut self.rest;
        if !free || r.at.distance(place) > SPOT {
            if r.noted {
                phone::log(&format!("BOT moving again hero={name} after={:.1}s", r.secs));
            }
            *r = Rest { at: place, from: place, ..Rest::default() };
        } else {
            r.secs += dt;
            r.went += r.from.distance(place);
            r.from = place;
            r.pushed += if self.stick.length() > 0.3 { dt } else { 0.0 };
            if r.secs >= STILL && !r.noted {
                r.noted = true;
                // Pushing and getting nowhere is the game's fault; pacing to and fro is the bot's.
                let pacing = r.went > SPOT * 3.0;
                let blocked = !pacing && r.pushed > r.secs * 0.5;
                s.stops += 1;
                s.blocked += u32::from(blocked);
                let why = if blocked { "blocked" } else if pacing { "pacing" } else { "idle" };
                s.last = format!("({:.0},{:.0}) rift {} {why}", place.x, place.y, g.wave);
                let touching = g.enemies.iter().filter(|e| e.pos.distance(place) < e.radius + 40.0).count();
                phone::log(&format!("BOT STUCK hero={name} rift={} at=({:.0},{:.0}) seed={} stick=({:.2},{:.2}) {why} room={:.0} monsters_touching={touching} went={:.0} goal=({:.0},{:.0})",
                    g.wave, place.x, place.y, g.floor_seed, self.stick.x, self.stick.y, g.map.free(place), r.went, self.aim.x, self.aim.y));
                // Then somewhere else for a moment, so one bad spot does not end the test.
                self.detour = (heading_of(self.rng.range(0.0, std::f32::consts::TAU)), 0.9);
            }
        }
        self.beat += frame;
        if self.beat > 10.0 {
            self.beat = 0.0;
            self.report("status");
        }
        if self.left <= 0.0 {
            self.report("RESULT");
            self.turn += 1;
            (self.press, self.stick, self.strike) = (None, Vec2::ZERO, false);
            if self.finished() {
                phone::log(&format!("BOT finished heroes={}", self.scores.len()));
            }
            return true;
        }
        false
    }

    fn report(&self, word: &str) {
        let Some((class, s)) = self.scores.last() else { return };
        phone::log(&format!(
            "BOT {word} hero={} rift={} level={} time={:.0}s longest_life={:.0}s kills={} deaths={} dealt={:.0} taken={:.0} potions={} loot={} fps_avg={:.1} worst_frame={:.0}ms code={:.1}ms graphics={} canvas={:.0}x{:.0} stuck={} blocked={}",
            class_def(*class).name, s.rift, s.level, s.played, s.longest, s.kills, s.deaths, s.dealt, s.taken, s.potions, s.loot, s.fps(), s.worst * 1000.0, s.work_ms(), s.graphics, screen_width() * screen_dpi_scale(), screen_height() * screen_dpi_scale(), s.stops, s.blocked));
    }

    /// The running score, at the left of the play picture.
    pub fn draw_panel(&self) {
        let Some((class, s)) = self.scores.last() else { return };
        let lines = [
            format!("{}  {}/{}   {:.0}s left", class_def(*class).name, (self.turn + 1).min(self.queue.len()), self.queue.len(), self.left.max(0.0)),
            format!("Rift {}   Level {}   Alive {:.0}s", s.rift, s.level, s.life),
            format!("Kills {}   Deaths {}   Loot {}", s.kills, s.deaths, s.loot),
            format!("Dealt {:.0}   Taken {:.0}", s.dealt, s.taken),
            format!("FPS {:.0}   Worst frame {:.0} ms", s.fps(), s.worst * 1000.0),
            format!("Code {:.1} ms   Graphics {}", s.work_ms(), s.graphics),
            format!("Stuck {} ({} blocked)", s.stops, s.blocked),
            s.last.clone(),
        ];
        art::flat(true);
        art::draw_rectangle(12.0, 124.0, 296.0, 182.0, Color::new(0.03, 0.02, 0.07, 0.78));
        shadow_text("BOT PLAYTEST", 22.0, 143.0, 17.0, GOLD);
        for (i, l) in lines.iter().enumerate() {
            shadow_text(l, 22.0, 163.0 + i as f32 * 18.5, 16.0, WHITE);
        }
        art::flat(false);
    }

    /// Everyone's results, once the last hero is done.
    pub fn draw_results(&self) {
        let (sw, sh) = (screen_width(), screen_height());
        let (w, h) = (1100.0, 130.0 + self.scores.len() as f32 * 40.0);
        let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
        art::flat(true);
        crate::hud::panel(x, y, w, h, crate::hud::BRONZE);
        centered_text("BOT PLAYTEST RESULTS", sw / 2.0, y + 34.0, 28.0, GOLD);
        let columns = [("Hero", 0.0), ("Rift", 150.0), ("Time", 205.0), ("Longest life", 270.0), ("Kills", 385.0), ("Deaths", 445.0), ("Dealt", 520.0), ("Taken", 610.0), ("FPS", 695.0), ("Worst", 750.0), ("Code", 830.0), ("Stuck", 900.0), ("Blocked", 965.0)];
        for (name, at) in columns {
            shadow_text(name, x + 30.0 + at, y + 66.0, 17.0, LIGHTGRAY);
        }
        for (i, (class, s)) in self.scores.iter().enumerate() {
            let cells = [
                class_def(*class).name.to_owned(), s.rift.to_string(), format!("{:.0}s", s.played), format!("{:.0}s", s.longest), s.kills.to_string(), s.deaths.to_string(),
                format!("{:.0}", s.dealt), format!("{:.0}", s.taken), format!("{:.0}", s.fps()), format!("{:.0} ms", s.worst * 1000.0), format!("{:.1} ms", s.work_ms()), s.stops.to_string(), s.blocked.to_string(),
            ];
            for (cell, (_, at)) in cells.iter().zip(columns) {
                shadow_text(cell, x + 30.0 + at, y + 98.0 + i as f32 * 40.0, 20.0, WHITE);
            }
        }
        let end = self.scores.last().map_or("", |s| s.1.graphics);
        let aways: u32 = self.scores.iter().map(|s| s.1.aways).sum();
        let last = format!("Graphics {end}   Canvas {:.0} x {:.0}   Put away {aways} times, not counted   Every stop is in the browser console", sw * screen_dpi_scale(), sh * screen_dpi_scale());
        centered_text(&last, sw / 2.0, y + h - 16.0, 17.0, LIGHTGRAY);
        art::flat(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::touch::Tracker;

    const SW: f32 = 1332.0;
    const SH: f32 = 600.0;
    const DT: f32 = 1.0 / 60.0;

    fn bot() -> Pilot {
        Pilot::new(vec![Class::Wizard], 10.0, Rng::new(5))
    }

    #[test]
    fn nobody_plays_unless_asked() {
        assert!(Pilot::called(1).is_none());
    }

    #[test]
    fn its_fingers_work_the_stick_and_the_attack_button() {
        let (mut p, mut t) = (bot(), Tracker::default());
        (p.stick, p.strike) = (vec2(0.6, -0.8), true);
        let mut now = touch::Thumbs::default();
        for _ in 0..3 {
            now = t.follow([true; 4], SW, SH, &p.lay_fingers(true, SW, SH, DT));
        }
        assert!(now.stick.distance(vec2(0.6, -0.8)) < 0.01, "{:?}", now.stick);
        assert!(now.attack && now.active);
    }

    #[test]
    fn the_stick_still_works_after_trying_again() {
        let (mut p, mut t) = (bot(), Tracker::default());
        p.tap(death_button(0, SW, SH).center());
        p.stick = vec2(1.0, 0.0);
        let mut now = touch::Thumbs::default();
        for frame in 0..30 {
            now = t.follow([true; 4], SW, SH, &p.lay_fingers(frame > 0, SW, SH, DT));
        }
        assert!(now.stick.x > 0.9, "{:?}", now.stick);
    }

    #[test]
    fn its_fingers_tap_and_aim() {
        let (mut p, mut t) = (bot(), Tracker::default());
        p.tap(button(touch::POTION, SW, SH).0);
        let mut taps = 0;
        for _ in 0..20 {
            taps += usize::from(t.follow([true; 4], SW, SH, &p.lay_fingers(true, SW, SH, DT)).pressed[touch::POTION]);
        }
        assert_eq!(taps, 1);
        p.drag(button(2, SW, SH).0, vec2(57.0, 0.0));
        let mut loosed = Vec::new();
        for _ in 0..30 {
            loosed.extend(t.follow([true; 4], SW, SH, &p.lay_fingers(true, SW, SH, DT)).loosed);
        }
        assert_eq!(loosed.len(), 1);
        let (slot, aim) = loosed[0];
        assert!(slot == 1 && aim.is_some_and(|a| a.distance(vec2(0.6, 0.0)) < 0.02), "{aim:?}");
    }
}
