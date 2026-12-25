//! What the open world puts on screen: the townsfolk, gates, waystones and altars, the words
//! people say and the traders' counters.

use macroquad::prelude::*;

use crate::actors::{Foe, Scenery, Sitting, Stage};
use crate::art::{self, alpha, centered_text, decal, glow, mix, shadow_text, stamp, Art, GOLD};
use crate::art::{EMBER, GLOW, RUNE, STAR};
use crate::bag::{button, DIM};
use crate::dungeon::{Lights, View};
use crate::gait::Pose;
use crate::game::{Game};
use crate::hud::panel;
use crate::story::{Door, Goal, Who};

/// Three gates, told apart by the light in them.
pub fn gate_color(door: Door) -> Color {
    match door {
        Door::Deep => Color::new(0.78, 0.42, 1.0, 1.0),
        Door::Furnace => Color::new(1.0, 0.55, 0.14, 1.0),
        Door::Throne => Color::new(1.0, 0.18, 0.24, 1.0),
        Door::Maps | Door::Map(_) => Color::new(0.35, 0.95, 0.85, 1.0),
        Door::Shadow => Color::new(0.62, 0.04, 0.16, 1.0),
        // The purple light behind Maera's doors.
        Door::Pilgrim => Color::new(0.72, 0.36, 1.0, 1.0),
    }
}

/// A trader's greeting and what they offer, each with the number `buy` knows it by.
/// How tall a person of ordinary height stands on the screen.
const FOLK_HIGH: f32 = 108.0;

fn counter(who: Who) -> (&'static str, &'static [(&'static str, usize)]) {
    match who {
        Who::Tovin => ("Gold for steel. I don't ask where either came from.", &[("BUY AN UNMARKED PIECE", 0)]),
        Who::Bram => ("Pull up a stool. Nobody dies in my house without a drink in them.", &[("A ROUND OF ALE: ULTIMATE READY", 0)]),
        Who::Fizz => ("Don't touch that one. Or that one. Care for a gem, fresh distilled?", &[("DISTIL A GEM", 0)]),
        Who::Silas => ("Half again what the salvage heap pays. For everything you carry.", &[("SELL ME YOUR WHOLE BAG", 0)]),
        _ => ("Sit a moment. You're bleeding on my floor.", &[
            ("REST: FULL LIFE AND POTIONS", 0), ("WRATH: +35% DAMAGE", 1), ("GALES: SPEED, QUICK SKILLS", 2), ("STONE: HALF DAMAGE", 3),
            ("FORTUNE: RICHER LOOT", 4), ("STORMS: LIGHTNING", 5),
        ]),
    }
}

/// Breaks a line of speech to fit a width.
fn wrap(text: &str, size: u16, width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if crate::art::text_width(&format!("{line} {word}"), f32::from(size)) <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

pub fn talk_rect(sw: f32, sh: f32) -> Rect {
    let w = (sw - 60.0).min(900.0);
    Rect::new(sw / 2.0 - w / 2.0, sh - 224.0, w, 196.0)
}

/// A counter is as tall as what lies on it.
fn counter_rect(sw: f32, sh: f32, offers: usize) -> Rect {
    let h = (200.0 + offers as f32 * step(offers)).max(360.0).min(sh - 8.0);
    Rect::new(sw / 2.0 - 320.0, sh / 2.0 - h / 2.0, 640.0, h)
}
fn step(offers: usize) -> f32 {
    if offers > 3 { 52.0 } else { 58.0 }
}
fn offer_rect(i: usize, offers: usize) -> Rect {
    let c = counter_rect(screen_width(), screen_height(), offers);
    Rect::new(c.x + 40.0, c.y + 134.0 + i as f32 * step(offers), c.w - 80.0, step(offers) - 7.0)
}
fn leave_rect(offers: usize) -> Rect {
    let c = counter_rect(screen_width(), screen_height(), offers);
    Rect::new(c.x + c.w / 2.0 - 100.0, c.y + c.h - 60.0, 200.0, 44.0)
}

impl Game {
    /// A tap or key while a trader's counter is open.
    pub fn counter_input(&mut self, tap: Option<Vec2>) {
        let Some(shop) = &self.shop else { return };
        // A thumb still on its way to the attack button must not spend gold.
        if shop.age < 0.5 {
            return;
        }
        let offers = counter(shop.who).1.len();
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6];
        let chosen = (0..offers).find(|&i| is_key_pressed(keys[i]) || tap.is_some_and(|at| offer_rect(i, offers).contains(at)));
        if let Some(i) = chosen {
            self.buy(counter(shop.who).1[i].1);
        } else if crate::pad::back() || tap.is_some_and(|at| leave_rect(offers).contains(at)) {
            self.shop = None;
            self.sfx.push(crate::sound::Sfx::Click);
        }
    }

    /// A tap or key while somebody is speaking.
    pub fn talk_input(&mut self, tap: bool) {
        let Some(talk) = &self.talk else { return };
        let key = [KeyCode::Enter, KeyCode::Space, KeyCode::E].into_iter().any(is_key_pressed);
        if talk.age > 0.45 && (tap || key) {
            self.next_line();
        }
    }

    /// The clock of the panel runs on while the world waits.
    fn likeness_pose(&self) -> Pose {
        Pose::still(vec2(0.0, 1.0), self.talk.as_ref().map_or(0.0, |t| t.age) + self.shop.as_ref().map_or(0.0, |s| s.age))
    }

    /// Whoever has to be posed for the open panel.
    pub fn likeness(&self) -> Option<Sitting> {
        let who = match (&self.talk, &self.shop) {
            (Some(t), _) => t.lines.get(t.at)?.0,
            (None, Some(s)) => s.who,
            _ => return None,
        };
        let pose = self.likeness_pose();
        Some(match who {
            Who::Tale => return None,
            Who::Warden => Sitting::Foe(Foe::Guardian, pose, 30.0),
            // The townsfolk are pictures and need no posing.
            _ => return None,
        })
    }

    /// A person or monster standing still in a panel.
    fn draw_likeness(&self, art: &Art, who: Who, feet: Vec2) {
        let pose = self.likeness_pose();
        let mut stage = Stage::plain(&art.gpu);
        match who {
            Who::Tale => {}
            Who::Warden => stage.struck(&art.cast, Foe::Guardian, feet, 30.0, WHITE, 0.0, 0.0, pose),
            _ => stage.folk(&art.cast, who, feet, 128.0, WHITE, 0.0, pose.time),
        }
        stage.flush();
    }

    pub fn draw_talk(&self, art: &Art) {
        let Some(talk) = &self.talk else { return };
        let Some(&(who, text)) = talk.lines.get(talk.at) else { return };
        art::layer();
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.0, 0.05, 0.35));
        let r = talk_rect(sw, sh);
        let c = match who {
            Who::Tale => Color::new(0.62, 0.56, 0.78, 1.0),
            Who::Warden => Color::new(1.0, 0.24, 0.26, 1.0),
            _ => GOLD,
        };
        panel(r.x, r.y, r.w, r.h, mix(crate::hud::BRONZE, c, 0.4));
        let left = if who == Who::Tale { 34.0 } else { 172.0 };
        if who != Who::Tale {
            let feet = vec2(r.x + 88.0, r.y + r.h - 16.0);
            glow(feet - vec2(0.0, 66.0), 90.0, 90.0, alpha(c, 0.35));
            self.draw_likeness(art, who, feet);
            shadow_text(who.name(), r.x + left, r.y + 40.0, 27.0, c);
        }
        let top = if who == Who::Tale { r.y + 62.0 } else { r.y + 76.0 };
        for (n, line) in wrap(text, 24, r.w - left - 30.0).into_iter().enumerate() {
            shadow_text(&line, r.x + left, top + n as f32 * 29.0, 24.0, if who == Who::Tale { c } else { WHITE });
        }
        let more = if talk.at + 1 < talk.lines.len() { "Tap to go on" } else { "Tap to close" };
        let w = crate::art::text_width(more, 18.0);
        let beat = 0.65 + 0.35 * (get_time() as f32 * 4.0).sin();
        shadow_text(more, r.x + r.w - w - 24.0, r.y + r.h - 16.0, 18.0, alpha(DIM, beat));
    }

    pub fn draw_counter(&self, art: &Art) {
        let Some(shop) = &self.shop else { return };
        art::layer();
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.0, 0.05, 0.45));
        let (hello, offers) = counter(shop.who);
        let r = counter_rect(sw, sh, offers.len());
        panel(r.x, r.y, r.w, r.h, crate::hud::BRONZE);
        self.draw_likeness(art, shop.who, vec2(r.x + 70.0, r.y + 128.0));
        shadow_text(shop.who.name(), r.x + 140.0, r.y + 46.0, 32.0, GOLD);
        let line = if shop.said.is_empty() { hello } else { &shop.said };
        for (n, part) in wrap(line, 20, r.w - 170.0).into_iter().enumerate() {
            shadow_text(&part, r.x + 140.0, r.y + 80.0 + n as f32 * 24.0, 20.0, WHITE);
        }
        for (i, &(name, choice)) in offers.iter().enumerate() {
            let price = self.price(shop.who, choice);
            let text = if price == 0 { name.to_owned() } else { format!("{name}  -  {price} GOLD") };
            let at = offer_rect(i, offers.len());
            let kept = shop.who == Who::Ysolde && choice > 0;
            button(at, &text, self.player.gold >= price && !(kept && self.player.held.len() >= crate::blessings::CARRY));
            if kept {
                let b = crate::boons::Blessing::ALL[choice - 1];
                crate::blessings::sign(b, vec2(at.x + 26.0, at.y + at.h / 2.0), 14.0, mix(b.color(), WHITE, 0.3));
                let n = self.player.held.iter().filter(|h| **h == b).count();
                for k in 0..n {
                    crate::art::diamond(at.x + at.w - 20.0 - 16.0 * k as f32, at.y + at.h / 2.0, 6.0, b.color());
                }
            }
        }
        button(leave_rect(offers.len()), "LEAVE", true);
        if shop.who == Who::Ysolde {
            let text = format!("Carrying {} of {} blessings", self.player.held.len(), crate::blessings::CARRY);
            let w = crate::art::text_width(&text, 18.0);
            shadow_text(&text, r.x + r.w - 24.0 - w, r.y + r.h - 30.0, 18.0, GOLD);
        }
        shadow_text(&format!("Gold {}", self.player.gold), r.x + 24.0, r.y + r.h - 30.0, 20.0, GOLD);
    }

    /// Names over the people and gates of the open world.
    pub fn draw_signs(&self, view: &View, window: Rect) {
        for (i, &p) in self.map.folk.iter().enumerate().filter(|(_, p)| view.sees(**p, 200.0)) {
            let at = view.screen(p) + vec2(0.0, 18.0 - FOLK_HIGH * 1.08);
            let who = self.map.who[i];
            // The top of the screen belongs to the life bar, the task and the little map.
            if crate::hud::covered(window, at) {
                continue;
            }
            centered_text(who.name(), at.x, at.y, 19.0, mix(GOLD, WHITE, 0.35));
            // Story mode waits on Maera until a hero has met her.
            if who == Who::Maren && self.story.now().goal == Goal::Speak || who == Who::Maera && !self.story.name_heard {
                let bob = (self.time * 4.0).sin() * 4.0;
                centered_text("!", at.x, at.y - 20.0 + bob, 40.0, GOLD);
            }
        }
        if let Some(door) = self.map.doorway(self.inside).filter(|p| view.sees(*p, 200.0)) {
            let at = view.screen(door) + vec2(0.0, if self.inside { 22.0 } else { 40.0 });
            if !crate::hud::covered(window, at) {
                let name = if self.inside { "Way out" } else { crate::tavern::NAME };
                centered_text(name, at.x, at.y, 21.0, mix(GOLD, WHITE, 0.35));
            }
        }
        for &(p, door) in self.map.portals.iter().filter(|g| view.sees(g.0, 320.0)) {
            // Under the gate, where someone walking up to it can read it.
            let at = view.screen(p) + vec2(0.0, 52.0);
            if crate::hud::covered(window, at) {
                continue;
            }
            let open = self.story.open(door);
            let name = match door {
                Door::Deep => format!("The Deep Gate - Rift {}", self.depth),
                Door::Furnace => "The Furnace Gate".to_owned(),
                Door::Throne => "The Sealed Gate".to_owned(),
                Door::Maps | Door::Map(_) => "Oathkeepers Path".to_owned(),
                // It gives its name only to someone standing at it, or to its own.
                Door::Shadow if self.story.side == crate::story::OCCULTI || self.player.pos.distance(p) < 420.0 => "The Hidden Gate".to_owned(),
                Door::Shadow => continue,
                Door::Pilgrim => "Pilgrim's Gate - Story Mode".to_owned(),
            };
            let c = gate_color(door);
            centered_text(&name, at.x, at.y, 21.0, if open { mix(c, WHITE, 0.45) } else { DIM });
            let near = self.player.pos.distance(p + vec2(0.0, 44.0)) < 64.0;
            if open && near && self.at_gate > 0.0 {
                // Filling while the hero stands in the gate.
                let share = (self.at_gate / crate::realm::GATE_HOLD).min(1.0);
                draw_rectangle(at.x - 62.0, at.y + 9.0, 124.0, 9.0, Color::new(0.02, 0.0, 0.05, 0.8));
                draw_rectangle(at.x - 60.0, at.y + 11.0, 120.0 * share, 5.0, c);
                centered_text("Stay to enter", at.x, at.y + 36.0, 16.0, WHITE);
            }
            if !open {
                let why = if door == Door::Throne { format!("sealed - {} of 4 seals", self.story.seals()) } else { "sealed".to_owned() };
                centered_text(&why, at.x, at.y + 20.0, 16.0, DIM);
            }
        }
    }

    /// They turn to a hero who comes near.
    /// One of the townsfolk, breathing, and turned towards a hero who is near.
    pub fn draw_folk(&self, stage: &mut Stage, art: &Art, view: &View, lights: &Lights, i: usize) {
        let (p, who) = (self.map.folk[i], self.map.who[i]);
        stage.hand = lights.lit(WHITE, p);
        let feet = view.screen(p) + vec2(0.0, 18.0);
        // Towards the square, or towards a hero who comes near.
        let (gap, idle) = (self.player.pos - p, 0.35 * (i as f32 * 2.4).sin());
        let near = ((420.0 - gap.length()) / 140.0).clamp(0.0, 1.0);
        let off = (crate::gait::heading(gap) - idle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let yaw = idle + off * near;
        let high = FOLK_HIGH * view.depth().size(feet.y);
        stage.folk(&art.cast, who, feet, high, WHITE, yaw, self.time + i as f32 * 1.7);
    }

    pub fn draw_waystone(&self, stage: &mut Stage, art: &Art, view: &View, lights: &Lights, i: usize) {
        let p = self.map.stones[i];
        let woken = self.story.stone_woken(i);
        stage.hand = lights.lit(WHITE, p);
        let feet = view.screen(p) + vec2(0.0, 10.0);
        let c = if woken { Color::new(0.62, 0.88, 1.0, 1.0) } else { Color::new(0.55, 0.55, 0.62, 1.0) };
        stage.furniture(&art.cast, Scenery::Obelisk, feet, 0.78, c, 1.0);
        stage.flush();
        if woken {
            let beat = 0.85 + 0.15 * (self.time * 2.4).sin();
            let orb = view.depth().raise(feet, 116.0);
            glow(orb, 62.0 * beat, 62.0 * beat, alpha(SKYBLUE, 0.70));
            stamp(STAR, orb, vec2(36.0, 36.0) * beat, self.time * 0.8, alpha(SKYBLUE, 0.95), 1.0, 1.0);
        }
    }

    pub fn draw_altar(&self, stage: &mut Stage, art: &Art, view: &View, lights: &Lights, i: usize) {
        let p = self.map.altars[i];
        stage.hand = lights.lit(WHITE, p);
        let feet = view.screen(p) + vec2(0.0, 12.0);
        let done = self.story.altar_done(i);
        let c = if done { Color::new(0.95, 0.90, 0.72, 1.0) } else { Color::new(1.0, 0.50, 0.50, 1.0) };
        stage.furniture(&art.cast, Scenery::Font, feet, 1.5, c, 1.0);
        stage.flush();
        let c = if done { GOLD } else { Color::new(1.0, 0.15, 0.20, 1.0) };
        glow(view.depth().raise(feet, 56.0), 70.0, 52.0, alpha(c, 0.50 + 0.15 * (self.time * 3.0).sin()));
    }

    /// Rings on the ground under the waystones, altars and fallen sacs.
    pub fn draw_world_marks(&self, view: &View) {
        if let Some(door) = self.map.doorway(true).filter(|p| self.inside && view.sees(*p, 260.0)) {
            // The night outside falls in through the open door, across a mat.
            let at = |x: f32, y: f32| view.screen(door + vec2(x, y));
            let night = Color::new(0.55, 0.42, 1.0, 1.0);
            art::patch(art::SOLID, [at(-70.0, -34.0), at(70.0, -34.0), at(70.0, 62.0), at(-70.0, 62.0)], [Color::new(0.10, 0.03, 0.07, 0.72); 4], 0.0, 0.0);
            let (far, near) = (alpha(night, 0.0), alpha(night, 0.55));
            art::patch(art::SOLID, [at(-104.0, -96.0), at(104.0, -96.0), at(66.0, 78.0), at(-66.0, 78.0)], [far, far, near, near], 1.0, 0.0);
            for (a, b) in [((-70.0, -34.0), (70.0, -34.0)), ((-70.0, -34.0), (-70.0, 62.0)), ((70.0, -34.0), (70.0, 62.0))] {
                let (a, b) = (at(a.0, a.1), at(b.0, b.1));
                art::draw_line(a.x, a.y, b.x, b.y, 3.0, alpha(GOLD, 0.75));
            }
            for i in 0..3 {
                let k = (self.time * 0.9 + i as f32 / 3.0).fract();
                let c = alpha(GOLD, 0.9 * (k * std::f32::consts::PI).sin());
                let y = -30.0 + 70.0 * k;
                let (a, b, tip) = (at(-20.0, y), at(20.0, y), at(0.0, y + 18.0));
                art::draw_line(a.x, a.y, tip.x, tip.y, 4.0, c);
                art::draw_line(tip.x, tip.y, b.x, b.y, 4.0, c);
            }
        }
        for (i, &p) in self.map.stones.iter().enumerate().filter(|(_, p)| view.sees(**p, 160.0)) {
            let k = if self.story.stone_woken(i) { 0.75 } else { 0.25 };
            decal(RUNE, view.screen(p), vec2(86.0, 86.0), self.time * 0.3, alpha(SKYBLUE, k), 1.0, 0.3);
        }
        for (i, &p) in self.map.altars.iter().enumerate().filter(|(_, p)| view.sees(**p, 200.0)) {
            let c = if self.story.altar_done(i) { GOLD } else { Color::new(1.0, 0.15, 0.20, 1.0) };
            decal(RUNE, view.screen(p), vec2(120.0, 120.0), -self.time * 0.3, alpha(c, 0.75), 1.0, 0.3);
        }
        for (n, &p) in self.tokens.iter().enumerate().filter(|(_, p)| view.sees(**p, 80.0)) {
            let bob = (self.time * 3.0 + n as f32).sin() * 4.0;
            let s = view.screen(p) + vec2(0.0, bob - 4.0);
            decal(GLOW, view.screen(p) + vec2(0.0, 8.0), vec2(44.0, 44.0), 0.0, alpha(LIME, 0.7), 1.0, 0.0);
            stamp(GLOW, s, vec2(20.0, 24.0), 0.0, alpha(LIME, 0.95), 1.0, 0.2);
            stamp(EMBER, s, vec2(12.0, 14.0), 0.0, WHITE, 1.0, 1.0);
        }
    }
}
