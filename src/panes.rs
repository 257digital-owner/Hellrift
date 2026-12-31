//! The screens over the game: the hero's growth and looks, choosing a power
//! when evolving, and the pause menu with saving.

use macroquad::prelude::*;

use crate::art::{GOLD, self, alpha, centered_text, glow, shadow_text, stamp, RAYS, RUNE, STAR};
use crate::art::{draw_rectangle, draw_rectangle_lines};
use crate::bag::{button, frame, plate, DIM, EDGE, LIT};
use crate::evolve::{title, Attr, Perk, EVOLVE_AT};
use crate::game::Game;
use crate::hud::panel;
use crate::sound::Sfx;
use crate::stones::Peril;
use crate::story::{Door, Place};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab { Gear, Growth, Powers, Look }

/// What the pause menu was asked to do.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pause { Resume, Sound, Shake, Graphics, Peril, Save, Quit, World, Town, Codex, Subtitles, Controls }

pub fn tab_rect(i: usize) -> Rect {
    let f = frame();
    Rect::new(f.x + 478.0 + i as f32 * 104.0, f.y + 8.0, 98.0, 44.0)
}
fn attr_rect(i: usize) -> Rect {
    let f = frame();
    Rect::new(f.x + 330.0, f.y + 112.0 + i as f32 * 62.0, 54.0, 48.0)
}
pub fn power_rect(i: usize) -> Rect {
    Rect::new(screen_width() / 2.0 - 435.0 + i as f32 * 295.0, screen_height() / 2.0 - 60.0, 280.0, 210.0)
}
/// The first button is as wide as the panel and the rest stand in pairs, all of it `lift` above the middle.
fn pause_rect(i: usize, lift: f32) -> Rect {
    let (x, y) = (screen_width() / 2.0, screen_height() / 2.0 - 136.0 - lift);
    let row = i.div_ceil(2) as f32 * 62.0;
    match i {
        0 => Rect::new(x - 262.0, y + row, 524.0, 52.0),
        _ => Rect::new(x - 262.0 + if i.is_multiple_of(2) { 266.0 } else { 0.0 }, y + row, 258.0, 52.0),
    }
}

const PAUSE: [Pause; 11] =
    [Pause::Resume, Pause::Sound, Pause::Shake, Pause::Graphics, Pause::Peril, Pause::Save, Pause::Quit, Pause::World, Pause::Town, Pause::Codex, Pause::Subtitles];

/// How far above the middle of the screen the menu stands.
const LIFT: f32 = 31.0;

impl Game {
    /// Whether something is open that is tapped, rather than the field being played on.
    pub fn pointed_at(&self) -> bool {
        self.paused || self.bag_open || self.map_open || self.world_open || self.talk.is_some() || self.shop.is_some() || self.quest.choosing() || self.evolving() || self.dead || self.square.open() || self.awaiting_match()
    }

    /// Which pause-menu button is under `at`.
    pub fn pause_click(&self, at: Vec2) -> Option<Pause> {
        let lift = LIFT;
        if crate::controls::way_in(lift).contains(at) {
            return Some(Pause::Controls);
        }
        (0..PAUSE.len()).find(|&i| pause_rect(i, lift).contains(at)).map(|i| PAUSE[i])
    }

    pub fn click_growth(&mut self, at: Vec2) {
        for (i, a) in Attr::ALL.into_iter().enumerate() {
            if attr_rect(i).contains(at) && self.player.spend(a) {
                self.sfx.push(Sfx::Gold);
                self.save_wanted = true;
            }
        }
    }

    pub fn draw_growth(&self) {
        let f = frame();
        let p = &self.player;
        let left = p.points_left();
        shadow_text(&format!("Points to spend: {left}"), f.x + 24.0, f.y + 88.0, 24.0, if left > 0 { GOLD } else { DIM });
        for (i, a) in Attr::ALL.into_iter().enumerate() {
            let r = attr_rect(i);
            shadow_text(a.name(), f.x + 24.0, r.y + 22.0, 24.0, WHITE);
            shadow_text(a.effect(), f.x + 24.0, r.y + 43.0, 17.0, DIM);
            shadow_text(&format!("{:.0}", p.attr(a)), f.x + 288.0, r.y + 33.0, 28.0, GOLD);
            button(r, "+", left > 0);
        }
        let xp = (p.xp / p.xp_next).clamp(0.0, 1.0);
        let y = f.y + 392.0;
        shadow_text(&format!("Level {}   {:.0} / {:.0} XP to the next", p.level, p.xp, p.xp_next), f.x + 24.0, y, 19.0, WHITE);
        draw_rectangle(f.x + 24.0, y + 10.0, 360.0, 12.0, Color::new(0.14, 0.10, 0.20, 1.0));
        draw_rectangle(f.x + 24.0, y + 10.0, 360.0 * xp, 12.0, Color::new(0.66, 0.24, 0.95, 1.0));
        draw_rectangle_lines(f.x + 23.0, y + 9.0, 362.0, 14.0, 2.0, EDGE);

        shadow_text("Evolution", f.x + 440.0, f.y + 88.0, 24.0, GOLD);
        for stage in 0..=EVOLVE_AT.len() {
            let r = Rect::new(f.x + 440.0, f.y + 100.0 + stage as f32 * 68.0, 490.0, 61.0);
            let reached = p.form() >= stage;
            plate(r, if p.form() == stage { LIT } else { alpha(EDGE, 0.7) });
            let c = if reached { WHITE } else { alpha(DIM, 0.75) };
            shadow_text(title(p.class, stage), r.x + 16.0, r.y + 26.0, 23.0, c);
            let line = if stage == 0 {
                "Where every hero begins".to_owned()
            } else if let Some(k) = p.perks.get(stage - 1) {
                format!("{}: {} {}", k.name(), k.effect()[0], k.effect()[1])
            } else {
                format!("Reach level {} to evolve and choose a power", EVOLVE_AT[stage - 1])
            };
            shadow_text(&line, r.x + 16.0, r.y + 48.0, 17.0, if reached { Color::new(0.62, 0.82, 1.0, 1.0) } else { DIM });
        }
    }

    /// The powers to be earned, those the hero has lit.
    pub fn draw_earned(&self) {
        use crate::powers::Power;
        let f = frame();
        shadow_text("Powers earned by deeds. Each works by itself once it is yours.", f.x + 24.0, f.y + 88.0, 22.0, GOLD);
        for (i, power) in Power::ALL.into_iter().enumerate() {
            let r = Rect::new(f.x + 24.0 + (i % 2) as f32 * 462.0, f.y + 108.0 + (i / 2) as f32 * 126.0, 448.0, 112.0);
            let held = self.player.power(power);
            plate(r, if held { LIT } else { alpha(EDGE, 0.7) });
            shadow_text(power.name(), r.x + 16.0, r.y + 30.0, 25.0, if held { GOLD } else { alpha(DIM, 0.85) });
            shadow_text(power.does(), r.x + 16.0, r.y + 60.0, 18.0, if held { WHITE } else { DIM });
            let how = if held { "Yours".to_owned() } else { format!("Locked: {}", power.deed().to_lowercase()) };
            shadow_text(&how, r.x + 16.0, r.y + 90.0, 18.0, if held { Color::new(0.45, 0.95, 0.52, 1.0) } else { Color::new(0.62, 0.82, 1.0, 1.0) });
        }
    }

    pub fn draw_powers(&self) {
        art::layer();
        let (sw, sh) = (screen_width(), screen_height());
        let p = &self.player;
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.03, 0.0, 0.07, 0.72));
        glow(vec2(sw / 2.0, sh / 2.0 - 150.0), 420.0, 110.0, alpha(p.color(), 0.55));
        centered_text("YOUR HERO EVOLVES", sw / 2.0, sh / 2.0 - 158.0, 52.0, GOLD);
        centered_text(&format!("{} becomes {}. Choose a power.", title(p.class, p.form()), title(p.class, p.form() + 1)),
            sw / 2.0, sh / 2.0 - 108.0, 26.0, WHITE);
        for (i, k) in Perk::offered(p.form()).into_iter().enumerate() {
            let r = power_rect(i);
            panel(r.x, r.y, r.w, r.h, if self.evolve_age > 0.6 { LIT } else { EDGE });
            glow(vec2(r.x + r.w / 2.0, r.y + 52.0), 110.0, 46.0, alpha(p.color(), 0.35));
            centered_text(k.name(), r.x + r.w / 2.0, r.y + 62.0, 32.0, GOLD);
            for (n, line) in k.effect().into_iter().enumerate() {
                centered_text(line, r.x + r.w / 2.0, r.y + 112.0 + n as f32 * 26.0, 22.0, WHITE);
            }
            centered_text(&format!("Tap, or press {}", i + 1), r.x + r.w / 2.0, r.y + 186.0, 17.0, DIM);
        }
    }

    /// The boons on offer at the gate.
    pub fn draw_offer(&self) {
        art::layer();
        let (sw, sh) = (screen_width(), screen_height());
        let t = self.quest.offer_age;
        let k = (t * 3.0).min(1.0);
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.03, 0.0, 0.07, 0.70 * k));
        glow(vec2(sw / 2.0, sh / 2.0 - 160.0), 420.0, 110.0, Color::new(0.70, 0.35, 1.0, 0.50 * k));
        centered_text("CHOOSE A BOON", sw / 2.0, sh / 2.0 - 158.0, 52.0, alpha(GOLD, k));
        let beyond = if self.place == Place::Rift(Door::Deep) { format!("Rift {}", self.wave + 1) } else { "the Reach".to_owned() };
        centered_text(&format!("It stays with you. Beyond the gate lies {beyond}."), sw / 2.0, sh / 2.0 - 112.0, 24.0, alpha(WHITE, k));
        for (i, b) in self.quest.offer.iter().enumerate() {
            // The cards rise into place one after another.
            let rise = (1.0 - ((t - 0.08 * i as f32) * 4.0).clamp(0.0, 1.0)).powi(2) * 130.0;
            let r = power_rect(i);
            let y = r.y + rise;
            let c = b.color();
            let mid = vec2(r.x + r.w / 2.0, y + 58.0);
            panel(r.x, y, r.w, r.h + 26.0, if t > 0.5 { c } else { EDGE });
            glow(mid, 120.0, 62.0, alpha(c, 0.50));
            stamp(RUNE, mid, vec2(46.0, 46.0), t * 0.5, c, 1.0, 0.0);
            stamp(RAYS, mid, vec2(50.0, 50.0), -t * 0.3, alpha(c, 0.7), 1.0, 0.0);
            stamp(STAR, mid, vec2(36.0, 36.0), 0.0, WHITE, 1.0, 0.0);
            centered_text(b.name(), mid.x, y + 134.0, 30.0, GOLD);
            for (n, line) in b.effect().into_iter().enumerate() {
                centered_text(line, mid.x, y + 164.0 + n as f32 * 23.0, 20.0, WHITE);
            }
            let have = self.player.boon(*b);
            let note = if have > 0 { format!("You hold {have} of {}", crate::boons::MOST) } else { "New".to_owned() };
            centered_text(&note, mid.x, y + 218.0, 16.0, if have > 0 { LIT } else { DIM });
        }
    }

    /// Which boon was chosen this frame.
    pub fn picked_boon(&self, tap: Option<Vec2>) -> Option<usize> {
        if self.quest.offer_age < 0.6 {
            return None;
        }
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3];
        (0..self.quest.offer.len()).find(|&i| is_key_pressed(keys[i]) || tap.is_some_and(|at| power_rect(i).contains(at)))
    }

    /// Which power was chosen this frame, by tap or by key.
    pub fn picked_power(&self, tap: Option<Vec2>) -> Option<usize> {
        // A finger still hammering the attack button must not choose by accident.
        if self.evolve_age < 0.6 {
            return None;
        }
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3];
        (0..3).find(|&i| is_key_pressed(keys[i]) || tap.is_some_and(|at| power_rect(i).contains(at)))
    }

    pub fn draw_pause(&self) {
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.0, 0.06, 0.62));
        if self.controls.is_some() {
            self.draw_controls();
            return;
        }
        if let Some(chosen) = self.codex {
            self.draw_codex(chosen);
            return;
        }
        let lift = LIFT;
        use crate::chat_box::{filigree, slate, tile, Kind, Mark, LEAF};
        slate(Rect::new(sw / 2.0 - 292.0, sh / 2.0 - 212.0 - lift, 584.0, 516.0));
        centered_text("GAME MENU", sw / 2.0, sh / 2.0 - 166.0 - lift, 40.0, LEAF);
        filigree(vec2(sw / 2.0, sh / 2.0 - 149.0 - lift), 240.0);
        tile(crate::controls::way_in(lift), None, "CONTROLS", Kind::Plain);
        let shake = if self.still { "VIBRATION: OFF" } else { "VIBRATION: ON" };
        let (graphics, peril) = (format!("GRAPHICS: {}", self.graphics), format!("PERIL: {}", self.peril.name()));
        let rows = [
            (Mark::Play, "RESUME"), (Mark::Speaker, self.hear.label()), (Mark::Shake, shake), (Mark::Screen, &graphics), (Mark::Skull, &peril),
            (Mark::Disk, "SAVE GAME"), (Mark::Leave, "SAVE AND QUIT"), (Mark::Map, "WORLD MAP"), (Mark::Home, "RECALL TO TOWN"), (Mark::Book, "CODEX"),
            (Mark::Captions, if self.subtitles { "SUBTITLES: ON" } else { "SUBTITLES: OFF" }),
        ];
        for (i, (mark, text)) in rows.into_iter().enumerate() {
            let kind = if i == 0 { Kind::First } else { Kind::Plain };
            tile(pause_rect(i, lift), Some(mark), text, kind);
        }
        let last = pause_rect(PAUSE.len() - 1, lift);
        let y = last.y + last.h;
        // How dangerous the world is, and what it takes to make it worse.
        let locked = Peril::ALL.into_iter().find(|p| self.depth < p.opens_at());
        centered_text(&self.peril.terms(), sw / 2.0, y + 25.0, 17.0, self.peril.color());
        let (note, c) = if self.saved_for > 0.0 {
            ("Game saved".to_owned(), GREEN)
        } else if let Some(p) = locked {
            (format!("{} peril opens at Rift {}.", p.name(), p.opens_at()), DIM)
        } else {
            ("You will come back to this spot".to_owned(), DIM)
        };
        centered_text(&note, sw / 2.0, y + 49.0, 17.0, c);
    }
}
