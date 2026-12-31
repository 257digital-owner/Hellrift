//! What the open world puts on screen: the townsfolk, gates, waystones and altars, the words
//! people say and the traders' counters.

use macroquad::prelude::*;

use crate::actors::{Scenery, Stage};
use crate::art::{self, alpha, centered_text, decal, glow, mix, shadow_text, stamp, Art, GOLD};
use crate::art::{EMBER, GLOW, RUNE, STAR};
use crate::bag::{button, DIM};
use crate::dungeon::{Lights, View};
use crate::gait::Pose;
use crate::game::{Game};
use crate::hud::panel;
use crate::map::lands::WORLD;
use crate::online::Mode;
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
        Door::Golden => Color::new(1.0, 0.80, 0.26, 1.0),
        Door::Companions | Door::Match(Mode::Coop) => Color::new(0.36, 0.95, 0.42, 1.0),
        Door::Match(Mode::Royale) => Color::new(1.0, 0.52, 0.14, 1.0),
        Door::Match(Mode::Versus) => Color::new(1.0, 0.22, 0.26, 1.0),
        Door::Region(n) if n < WORLD => Color::new(0.18, 0.86, 0.76, 1.0),
        Door::Region(n) if crate::map::lands::title(n).is_some() => [
            Color::new(1.0, 0.76, 0.34, 1.0), Color::new(0.62, 0.52, 1.0, 1.0), Color::new(0.86, 0.90, 0.78, 1.0), Color::new(0.36, 0.95, 0.52, 1.0), Color::new(0.34, 0.78, 1.0, 1.0), Color::new(0.70, 0.34, 1.0, 1.0),
        ][usize::from(n - crate::map::lands::MAPS) % 6],
        Door::Oblivion | Door::Region(_) => Color::new(1.0, 0.42, 0.10, 1.0),
        Door::Between => Color::new(0.80, 0.52, 1.0, 1.0),
        Door::Home => Color::new(0.45, 0.66, 1.0, 1.0),
    }
}

/// A trader's greeting and what they offer, each with the number `buy` knows it by.
/// How tall a person of ordinary height stands on the screen.
const FOLK_HIGH: f32 = 108.0;

const REST: (&str, usize) = ("REST: ULTIMATE READY", 0);

fn counter(who: Who) -> (&'static str, &'static [(&'static str, usize)]) {
    match who {
        Who::Tovin => ("Gold for steel. I don't ask where either came from.", &[("BUY AN UNMARKED PIECE", 0)]),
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
    /// What somebody says over their counter, and what lies on it for this hero.
    fn wares(&self, who: Who) -> (&'static str, &'static [(&'static str, usize)]) {
        if who == Who::Mask {
            return self.mask_wares();
        }
        if who == Who::Dea {
            return (self.storm_says(), if self.storms_done() { &[] } else { &[("SEND ME BY LIGHTNING", 1)] });
        }
        if who == Who::Duce {
            const AGAIN: (&str, usize) = ("TELL ME ABOUT THE LOBBY AGAIN", 2);
            return (self.duce_says(), if self.duces_done() { &[AGAIN] } else { &[("SEND ME THERE", 1), AGAIN] });
        }
        if who != Who::Maera {
            return counter(who);
        }
        let offers: &'static [(&'static str, usize)] = match (self.story.side, self.lodges_heard()) {
            (0, false) => &[REST, ("TWO LODGES: HEAR THE CHOICE", 1)],
            (0, true) => &[REST, ("SWEAR TO THE OATHKEEPERS: PERMANENT", 2)],
            _ => &[REST],
        };
        ("Eight nails hold the Rift shut. Tonight, they are listening.", offers)
    }

    /// A tap or key while a trader's counter is open.
    pub fn counter_input(&mut self, tap: Option<Vec2>) {
        let Some(shop) = &self.shop else { return };
        // A thumb still on its way to the attack button must not spend gold.
        if shop.age < 0.5 {
            return;
        }
        let offers = self.wares(shop.who).1;
        let list = offers;
        let offers = offers.len();
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6];
        let chosen = (0..offers).find(|&i| is_key_pressed(keys[i]) || tap.is_some_and(|at| offer_rect(i, offers).contains(at)));
        if let Some(i) = chosen {
            self.buy(list[i].1);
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

    /// A person or monster standing still in a panel.
    fn draw_likeness(&self, art: &Art, who: Who, feet: Vec2) {
        let (pose, calm) = (self.likeness_pose(), self.duce_calm());
        // The Golden Mask brings his light with him. A panel is drawn flat, so its glow needs the effect ink.
        if who == Who::Mask {
            crate::art::flat(false);
            crate::adorn::gilded(feet, 143.0, pose.time, false, 1.0);
        }
        if who == Who::Duce {
            crate::art::flat(false);
            crate::adorn::forged(feet, 128.0, pose.time, false, 1.0 - calm);
            crate::adorn::settled(feet, 128.0, pose.time, calm);
        }
        let mut stage = Stage::plain(&art.gpu);
        match who {
            Who::Tale => {}
            _ => {
                if who == Who::Duce && calm > 0.0 {
                    stage.folk_halo(&art.cast, who, feet, 128.0, 0.0, pose.time, true, calm);
                }
                stage.folk(&art.cast, who, feet, 128.0, WHITE, 0.0, pose.time, true);
            }
        }
        stage.flush();
        if who == Who::Mask {
            crate::adorn::gilded(feet, 143.0, pose.time, true, 1.0);
            crate::art::flat(true);
        }
        if who == Who::Duce {
            crate::adorn::forged(feet, 128.0, pose.time, true, 1.0 - calm);
            crate::art::flat(true);
        }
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
        let (hello, offers) = self.wares(shop.who);
        let r = counter_rect(sw, sh, offers.len());
        panel(r.x, r.y, r.w, r.h, crate::hud::BRONZE);
        self.draw_likeness(art, shop.who, vec2(r.x + 70.0, r.y + 128.0));
        shadow_text(shop.who.name(), r.x + 140.0, r.y + 46.0, 32.0, GOLD);
        let line = if shop.said.is_empty() { hello } else { &shop.said };
        // More than fits above the offers is written smaller.
        let mut parts = wrap(line, 20, r.w - 170.0);
        let (mut size, mut top, mut step) = (20.0, 80.0, 24.0);
        if parts.len() > 2 {
            (size, top, step) = (17.0, 72.0, 19.0);
            parts = wrap(line, 17, r.w - 170.0);
        }
        for (n, part) in parts.into_iter().enumerate() {
            shadow_text(&part, r.x + 140.0, r.y + top + n as f32 * step, size, WHITE);
        }
        if shop.who == Who::Mask && offers.len() == 3 {
            // A riddle, and what hangs on it.
            shadow_text(crate::gold::ONE_ANSWER, r.x + 140.0, r.y + 127.0, 16.0, Color::new(1.0, 0.55, 0.30, 1.0));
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
        let mut named: Vec<(Vec2, f32)> = Vec::new();
        for (i, &p) in self.map.folk.iter().enumerate().filter(|(_, p)| view.sees(**p, 200.0)) {
            let at = view.screen(p) + vec2(0.0, 18.0 - FOLK_HIGH * 1.08);
            let who = self.map.who[i];
            // The top of the screen belongs to the life bar, the task and the little map.
            if crate::hud::covered(window, at) || who.name().contains(", ") && crate::hud::covered(window, at - vec2(0.0, 26.0)) {
                continue;
            }
            // What somebody is called stands small under who they are.
            let (name, called) = who.name().split_once(", ").unwrap_or((who.name(), ""));
            centered_text(name, at.x, at.y - if called.is_empty() { 0.0 } else { 15.0 }, 19.0, mix(GOLD, WHITE, 0.35));
            if !called.is_empty() {
                centered_text(called, at.x, at.y, 14.0, mix(GOLD, WHITE, 0.55));
            }
            named.push((at, crate::art::text_width(name, 19.0) / 2.0));
            // The Star Rift behind him is shut to everybody, until it is settled what opens it.
            if who == Who::Figre {
                centered_text("The Star Rift: locked", at.x, at.y - 24.0, 15.0, Color::new(0.78, 0.70, 1.0, 1.0));
            }
            // The tale waits on Maera until a hero has met her.
            if who == Who::Maren && self.story.now().goal == Goal::Speak || who == Who::Maera && !self.story.name_heard || who == Who::Mask && (self.story.golden == 0 || self.errands_open()) || who == Who::Dea && !self.storms_done() || who == Who::Duce && !self.duces_done() {
                let bob = (self.time * 4.0).sin() * 4.0;
                centered_text("!", at.x, at.y - if called.is_empty() { 20.0 } else { 35.0 } + bob, 40.0, GOLD);
            }
        }
        for &(p, door) in self.map.portals.iter().filter(|g| view.sees(g.0, 320.0)) {
            // Under the gate, where someone walking up to it can read it.
            let at = view.screen(p) + vec2(0.0, 52.0);
            if crate::hud::covered(window, at) {
                continue;
            }
            let open = self.story.open(door) || self.on_the_road();
            let name = match door {
                Door::Deep => format!("The Deep Gate - Rift {}", self.depth),
                Door::Furnace => "The Furnace Gate".to_owned(),
                Door::Throne => continue,
                Door::Maps | Door::Map(_) => "The Oathkeepers Gate".to_owned(),
                // It gives its name only to someone standing at it, or to its own.
                Door::Shadow if self.story.side == crate::story::OCCULTI || self.player.pos.distance(p) < 420.0 => "The Hidden Gate".to_owned(),
                Door::Shadow => continue,
                Door::Pilgrim => "The Pilgrim's Gate".to_owned(),
                Door::Golden => "The Golden Gate".to_owned(),
                Door::Companions if self.on_the_road() => "The Lobby".to_owned(),
                Door::Companions => "The Companion's Gate".to_owned(),
                Door::Between => "The Inter-Dimensional Gate".to_owned(),
                Door::Oblivion if self.on_the_road() => "Lastlight".to_owned(),
                Door::Oblivion => "The Oblivion Gate".to_owned(),
                Door::Region(n) => crate::map::lands::title(n).map_or_else(|| format!("Realm {}", crate::map::lands::number(n).0), str::to_owned),
                Door::Match(mode) => mode.sign().to_owned(),
                Door::Home => "Lastlight".to_owned(),
            };
            // Never through somebody's name: who stands before a gate goes first, until the hero is at it.
            let half = crate::art::text_width(&name, 21.0) / 2.0;
            if self.player.pos.distance(p) > 170.0 && named.iter().any(|(n, w)| (n.x - at.x).abs() < w + half + 8.0 && (n.y - at.y).abs() < 62.0) {
                continue;
            }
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
                centered_text(if door == Door::Oblivion { "Defeat level 5 to open" } else { "sealed" }, at.x, at.y + 20.0, 16.0, DIM);
            }
        }
    }

    /// A tear in the air full of stars, `high` pixels of figure tall and centred on `mid`.
    fn star_rift(&self, mid: Vec2, high: f32) {
        if high <= 1.0 {
            return;
        }
        let beat = 1.0 + 0.05 * (self.time * 2.2).sin();
        let (w, h) = (high * 0.58 * beat, high * 0.86 * beat);
        let violet = Color::new(0.62, 0.42, 1.0, 1.0);
        glow(mid, w * 1.9, h * 1.5, alpha(violet, 0.9));
        // The night inside it, darkest at the heart.
        for (size, c) in [(1.0, Color::new(0.10, 0.06, 0.26, 0.96)), (0.74, Color::new(0.05, 0.03, 0.16, 0.96)), (0.44, Color::new(0.01, 0.01, 0.07, 0.98))] {
            art::draw_ellipse(mid.x, mid.y, w * size, h * size, 0.0, c);
        }
        for (size, spin) in [(1.0, 0.5), (0.66, -0.8)] {
            let a: f32 = self.time * spin;
            let at = |x: f32, y: f32| mid + vec2(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos()) * vec2(w, h) * size;
            art::patch(RUNE, [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], [alpha(violet, 0.6); 4], 1.0, 0.6);
        }
        // Stars turning slowly inside it, each twinkling in its own time.
        for n in 0..22 {
            let n = n as f32;
            let (a, out) = (n * 2.4 + self.time * (0.12 + 0.01 * n), ((n + 1.0) / 23.0).sqrt());
            let p = mid + vec2(a.cos() * w * 0.82 * out, a.sin() * h * 0.82 * out);
            let shine = 0.35 + 0.65 * (self.time * 2.0 + n * 1.7).sin().abs();
            stamp(STAR, p, vec2(5.0, 5.0) * (0.6 + shine), 0.0, alpha(if n as u32 % 3 == 0 { GOLD } else { WHITE }, shine), 1.0, 1.0);
        }
        // Its bright lips.
        for n in 0..28 {
            let a = n as f32 / 28.0 * std::f32::consts::TAU + self.time * 0.6;
            let p = mid + vec2(a.cos() * w, a.sin() * h);
            glow(p, 16.0, 20.0, alpha(Color::new(0.78, 0.66, 1.0, 1.0), 0.80 + 0.20 * (self.time * 5.0 + n as f32).sin()));
            stamp(STAR, p, vec2(6.0, 6.0), a, alpha(WHITE, 0.8), 1.0, 1.0);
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
        let mut feet = feet;
        if who == Who::Figre {
            // The first time, the rift opens and then he comes down out of it.
            let since = self.figre_came_at.map_or(f32::MAX, |t| self.time - t);
            stage.flush();
            self.star_rift(feet - vec2(0.0, high * 0.95), high * (since / 0.9).clamp(0.0, 1.0));
            let down = ((since - 0.9) / 1.3).clamp(0.0, 1.0);
            if down <= 0.0 {
                return;
            }
            feet.y -= (1.0 - down * down * (3.0 - 2.0 * down)) * high * 0.8;
        }
        let golden = who == Who::Mask;
        if golden {
            stage.flush();
            crate::adorn::gilded(feet, high * 1.12, self.time, false, self.flare());
        }
        if who == Who::Duce {
            stage.flush();
            let calm = self.duce_calm();
            crate::adorn::forged(feet, high * 1.10, self.time, false, 1.0 - calm);
            crate::adorn::settled(feet, high * 1.10, self.time, calm);
            if calm > 0.0 {
                stage.folk_halo(&art.cast, who, feet, high, yaw, self.time + i as f32 * 1.7, false, calm);
            }
        }
        stage.folk(&art.cast, who, feet, high, WHITE, yaw, self.time + i as f32 * 1.7, false);
        if who == Who::Dea {
            // The crystal on his staff lights the air about him.
            stage.flush();
            let beat = 0.8 + 0.2 * (self.time * 3.1).sin();
            let top = feet + vec2(-high * 0.30 * yaw.cos() + high * 0.10 * yaw.sin(), -high * 1.02);
            glow(top, 46.0 * beat, 50.0 * beat, alpha(crate::errands::STORM, 0.55));
            glow(feet - vec2(0.0, high * 0.4), 80.0, 90.0, alpha(crate::errands::STORM, 0.10));
        }
        if golden {
            stage.flush();
            crate::adorn::gilded(feet, high * 1.12, self.time, true, self.flare());
        }
        if who == Who::Duce {
            stage.flush();
            crate::adorn::forged(feet, high * 1.10, self.time, true, 1.0 - self.duce_calm());
        }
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
