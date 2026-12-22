//! The screens over the game: the hero's growth and looks, choosing a power
//! when evolving, and the pause menu with saving.

use macroquad::prelude::*;

use crate::actors::{shadow, Cast, Pose};
use crate::art::{alpha, centered_text, glow, shadow_text};
use crate::bag::{button, frame, plate, DIM, EDGE, LIT};
use crate::evolve::{title, Attr, Perk, EVOLVE_AT};
use crate::game::Game;
use crate::hud::panel;
use crate::look::Part;
use crate::sound::Sfx;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab { Gear, Growth, Look }

/// What the pause menu was asked to do.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pause { Resume, Save, Quit }

pub fn tab_rect(i: usize) -> Rect {
    let f = frame();
    Rect::new(f.x + 478.0 + i as f32 * 138.0, f.y + 8.0, 130.0, 44.0)
}
fn attr_rect(i: usize) -> Rect {
    let f = frame();
    Rect::new(f.x + 330.0, f.y + 112.0 + i as f32 * 62.0, 54.0, 48.0)
}
fn arrow_rect(row: usize, right: bool) -> Rect {
    let f = frame();
    Rect::new(f.x + if right { 548.0 } else { 150.0 }, f.y + 74.0 + row as f32 * 57.0, 56.0, 48.0)
}
pub fn begin_rect() -> Rect {
    let f = frame();
    Rect::new(f.x + 674.0, f.y + f.h - 72.0, 220.0, 52.0)
}
fn power_rect(i: usize) -> Rect {
    Rect::new(screen_width() / 2.0 - 435.0 + i as f32 * 295.0, screen_height() / 2.0 - 60.0, 280.0, 210.0)
}
fn pause_rect(i: usize) -> Rect {
    Rect::new(screen_width() / 2.0 - 170.0, screen_height() / 2.0 - 78.0 + i as f32 * 66.0, 340.0, 54.0)
}

/// Which pause-menu button is under `at`.
pub fn pause_click(at: Vec2) -> Option<Pause> {
    let all = [Pause::Resume, Pause::Save, Pause::Quit];
    (0..3).find(|&i| pause_rect(i).contains(at)).map(|i| all[i])
}

impl Game {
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
        for stage in 0..4 {
            let r = Rect::new(f.x + 440.0, f.y + 104.0 + stage as f32 * 84.0, 490.0, 74.0);
            let reached = p.form() >= stage;
            plate(r, if p.form() == stage { LIT } else { alpha(EDGE, 0.7) });
            let c = if reached { WHITE } else { alpha(DIM, 0.75) };
            shadow_text(title(p.class, stage), r.x + 16.0, r.y + 31.0, 24.0, c);
            let line = if stage == 0 {
                "Where every hero begins".to_owned()
            } else if let Some(k) = p.perks.get(stage - 1) {
                format!("{}: {} {}", k.name(), k.effect()[0], k.effect()[1])
            } else {
                format!("Reach level {} to evolve and choose a power", EVOLVE_AT[stage - 1])
            };
            shadow_text(&line, r.x + 16.0, r.y + 56.0, 17.0, if reached { Color::new(0.62, 0.82, 1.0, 1.0) } else { DIM });
        }
    }

    pub fn click_look(&mut self, at: Vec2) {
        for (row, part) in Part::of(self.player.class).into_iter().enumerate() {
            for right in [false, true] {
                if arrow_rect(row, right).contains(at) {
                    self.player.look.step(part, right);
                    self.sfx.push(Sfx::Click);
                    self.save_wanted = true;
                    // Names and magic do not change the painted figure.
                    self.dress_wanted |= !matches!(part, Part::Name | Part::Magic);
                }
            }
        }
    }

    pub fn draw_look(&self, cast: &Cast) {
        let f = frame();
        let p = &self.player;
        for (row, part) in Part::of(p.class).into_iter().enumerate() {
            let (l, r) = (arrow_rect(row, false), arrow_rect(row, true));
            shadow_text(part.title(), f.x + 24.0, l.y + 32.0, 23.0, DIM);
            button(l, "<", true);
            button(r, ">", true);
            let (name, color) = p.look.describe(part);
            let mid = (l.x + l.w + r.x) / 2.0;
            plate(Rect::new(l.x + l.w + 8.0, l.y, r.x - l.x - l.w - 16.0, l.h), alpha(EDGE, 0.7));
            match color {
                Some(c) => {
                    draw_circle(l.x + l.w + 40.0, l.y + 24.0, 14.0, c);
                    draw_circle_lines(l.x + l.w + 40.0, l.y + 24.0, 14.0, 2.0, WHITE);
                    centered_text(name, mid + 20.0, l.y + 32.0, 23.0, WHITE);
                }
                None => centered_text(name, mid, l.y + 32.0, 23.0, WHITE),
            }
        }
        // The hero, turning slowly.
        let t = get_time() as f32;
        let feet = vec2(f.x + 784.0, f.y + 390.0);
        let a = t * 0.7;
        let pose = Pose {
            look: vec2(a.sin(), a.cos()), walk: t * 8.0, moving: t.rem_euclid(8.0) > 4.0,
            swing: 0.0, step: 0, time: t, fallen: 0.0,
        };
        glow(feet + vec2(0.0, -110.0), 170.0, 190.0, alpha(p.color(), 0.38));
        draw_ellipse(feet.x, feet.y, 92.0, 38.0, 0.0, Color::new(0.24, 0.20, 0.26, 1.0));
        draw_ellipse(feet.x, feet.y - 3.0, 84.0, 33.0, 0.0, Color::new(0.35, 0.30, 0.37, 1.0));
        shadow(feet, 40.0, 15.0);
        cast.hero(p.class, feet, 2.35, [1.15, 1.1, 1.1], pose, 1.0);
        centered_text(&format!("{} the {}", p.look.name(), title(p.class, p.form())), feet.x, f.y + 440.0, 22.0, GOLD);
        if self.fresh {
            button(begin_rect(), "BEGIN", true);
        }
    }

    pub fn draw_powers(&self) {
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
        panel(sw / 2.0 - 220.0, sh / 2.0 - 160.0, 440.0, 330.0, EDGE);
        centered_text("PAUSED", sw / 2.0, sh / 2.0 - 104.0, 46.0, GOLD);
        for (i, text) in ["RESUME", "SAVE GAME", "SAVE AND QUIT"].into_iter().enumerate() {
            button(pause_rect(i), text, true);
        }
        let (note, c) = if self.saved_for > 0.0 {
            ("Game saved", GREEN)
        } else {
            ("You return to the start of this Rift", DIM)
        };
        centered_text(note, sw / 2.0, sh / 2.0 + 148.0, 19.0, c);
    }
}
