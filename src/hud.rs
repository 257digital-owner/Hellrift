//! HUD: top bar, minimap, globes, skill bar, banners, pause and death screens.

use macroquad::prelude::*;

use crate::art::{alpha, centered_text, glow, mix, scale, shadow_text, Batch};
use crate::dungeon::POOLS;
use crate::evolve::title;
use crate::game::{Game, WORLD};
use crate::player::{class_def};
use crate::skills::{skills, Kind};
use crate::touch::{self, Thumbs};
use crate::zones::{self, theme};

const BRONZE: Color = Color::new(0.62, 0.43, 0.18, 1.0);
const BRIGHT: Color = Color::new(1.00, 0.82, 0.42, 1.0);
const SLATE: Color = Color::new(0.09, 0.07, 0.12, 0.94);

/// A dark stone plate in a bronze frame with rivets.
pub fn panel(x: f32, y: f32, w: f32, h: f32, edge: Color) {
    draw_rectangle(x - 3.0, y - 3.0, w + 6.0, h + 6.0, Color::new(0.02, 0.01, 0.03, 0.9));
    draw_rectangle(x, y, w, h, SLATE);
    draw_rectangle(x, y, w, h * 0.32, Color::new(1.0, 0.9, 1.0, 0.05));
    draw_rectangle_lines(x, y, w, h, 5.0, scale(edge, 0.72));
    draw_rectangle_lines(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 2.0, edge);
    for (cx, cy) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
        draw_poly(cx, cy, 4, 6.0, 0.0, BRIGHT);
        draw_poly(cx, cy, 4, 3.0, 0.0, BRONZE);
    }
}

/// A glass orb filled with liquid to the level `frac`.
fn globe(cx: f32, cy: f32, frac: f32, fill: Color, label: &str, time: f32) {
    const R: f32 = 50.0;
    glow(vec2(cx, cy), 98.0, 98.0, alpha(fill, 0.20 + 0.25 * frac));
    draw_circle(cx, cy, 56.0, Color::new(0.05, 0.03, 0.08, 0.96));
    if frac > 0.0 {
        let level = cy + R - 2.0 * R * frac;
        let mut y = level;
        while y < cy + R {
            let dy = y + 1.5 - cy;
            let half = (R * R - dy * dy).max(0.0).sqrt();
            let depth = ((y - level) / (2.0 * R)).clamp(0.0, 1.0);
            let c = mix(mix(fill, WHITE, 0.22), scale(fill, 0.45), depth * 1.4);
            draw_rectangle(cx - half, y, half * 2.0, (cy + R - y).min(3.0), c);
            y += 3.0;
        }
        let dy = level - cy;
        let half = (R * R - dy * dy).max(0.0).sqrt();
        let mut x = -half;
        while x < half - 4.0 {
            let wave = |x: f32| level + (x * 0.11 + time * 4.0).sin() * 2.2;
            draw_line(cx + x, wave(x), cx + x + 4.0, wave(x + 4.0), 2.5, mix(fill, WHITE, 0.6));
            x += 4.0;
        }
        for n in 0..6 {
            let phase = (time * 0.35 + n as f32 * 0.17).fract();
            let y = cy + R - 8.0 - phase * (2.0 * R * frac - 10.0).max(0.0);
            let x = cx + (n as f32 * 2.3 + time).sin() * 24.0;
            draw_circle(x, y, 1.8, Color::new(1.0, 1.0, 1.0, 0.45));
        }
    }
    draw_ellipse(cx - 17.0, cy - 22.0, 17.0, 10.0, -35.0, Color::new(1.0, 1.0, 1.0, 0.20));
    draw_circle(cx - 22.0, cy - 27.0, 4.0, Color::new(1.0, 1.0, 1.0, 0.55));
    draw_circle_lines(cx, cy, 50.0, 8.0, BRONZE);
    draw_circle_lines(cx, cy, 55.0, 3.0, BRIGHT);
    draw_circle_lines(cx, cy, 58.0, 2.0, Color::new(0.02, 0.01, 0.03, 1.0));
    for n in 0..8 {
        let a = n as f32 * std::f32::consts::FRAC_PI_4 + 0.39;
        draw_circle(cx + a.cos() * 54.0, cy + a.sin() * 54.0, 3.2, BRIGHT);
    }
    let w = measure_text(label, None, 18, 1.0).width;
    draw_rectangle(cx - w / 2.0 - 6.0, cy + 58.0, w + 12.0, 14.0, Color::new(0.02, 0.01, 0.03, 0.85));
    shadow_text(label, cx - w / 2.0, cy + 70.0, 18.0, WHITE);
}

/// The picture for a kind of skill.
fn kind_icon(kind: Kind, p: Vec2, c: Color) {
    let hi = mix(c, WHITE, 0.55);
    glow(p, 26.0, 22.0, alpha(c, 0.55));
    let spoke = |a: f32| vec2(a.cos(), a.sin());
    let eighth = std::f32::consts::FRAC_PI_4;
    match kind {
        Kind::Nova { .. } => {
            draw_circle_lines(p.x, p.y, 11.0, 3.0, c);
            draw_circle(p.x, p.y, 4.0, hi);
            for n in 0..8 {
                let d = spoke(n as f32 * eighth);
                draw_line(p.x + d.x * 15.0, p.y + d.y * 15.0, p.x + d.x * 21.0, p.y + d.y * 21.0, 2.5, hi);
            }
        }
        Kind::Dash { .. } => {
            draw_triangle(p + vec2(21.0, 0.0), p + vec2(3.0, -13.0), p + vec2(3.0, 13.0), hi);
            for (y, x) in [(-7.0, -20.0), (0.0, -25.0), (7.0, -20.0)] {
                draw_line(p.x + x, p.y + y, p.x + 3.0, p.y + y, 3.0, c);
            }
        }
        Kind::Volley { .. } => {
            for n in 0..8 {
                let d = spoke(n as f32 * eighth);
                draw_triangle(p + d * 21.0, p + d * 8.0 + d.perp() * 4.0, p + d * 8.0 - d.perp() * 4.0, hi);
            }
            draw_circle(p.x, p.y, 5.0, c);
        }
        Kind::Fan { .. } => {
            for n in -2..=2 {
                let d = spoke(n as f32 * 0.36);
                let from = p - vec2(17.0, 0.0);
                let tip = from + d * 37.0;
                draw_line(from.x, from.y, tip.x, tip.y, 2.0, c);
                draw_triangle(tip + d * 4.0, tip - d * 6.0 + d.perp() * 4.0, tip - d * 6.0 - d.perp() * 4.0, hi);
            }
        }
        Kind::Slam { .. } => {
            draw_triangle(p + vec2(-10.0, -18.0), p + vec2(10.0, -18.0), p + vec2(0.0, 9.0), hi);
            draw_line(p.x - 21.0, p.y + 12.0, p.x + 21.0, p.y + 12.0, 3.0, c);
            for x in [-14.0, 0.0, 14.0] {
                draw_line(p.x, p.y + 12.0, p.x + x, p.y + 20.0, 2.0, c);
            }
        }
        Kind::Whirl { .. } => {
            for arm in 0..3 {
                for n in 0..7 {
                    let a = arm as f32 * 2.094 + n as f32 * 0.24;
                    let (q, r) = (p + spoke(a) * 18.0, p + spoke(a + 0.24) * 18.0);
                    draw_line(q.x, q.y, r.x, r.y, 1.0 + n as f32 * 0.9, hi);
                }
            }
            draw_circle(p.x, p.y, 5.0, c);
        }
        Kind::Storm { heal, .. } => {
            draw_ellipse(p.x, p.y + 13.0, 21.0, 7.0, 0.0, alpha(c, 0.8));
            if heal > 0.0 {
                draw_rectangle(p.x - 3.5, p.y - 18.0, 7.0, 28.0, hi);
                draw_rectangle(p.x - 11.0, p.y - 11.0, 22.0, 7.0, hi);
            } else {
                for (x, y) in [(-11.0, -2.0), (0.0, 7.0), (11.0, -4.0)] {
                    draw_triangle(p + vec2(x + 2.0, y - 16.0), p + vec2(x + 8.0, y - 14.0), p + vec2(x, y + 7.0), hi);
                }
            }
        }
        Kind::Summon { .. } => {
            let dark = Color::new(0.05, 0.03, 0.06, 1.0);
            let bone = Color::new(0.93, 0.89, 0.76, 1.0);
            draw_circle(p.x, p.y - 4.0, 14.0, bone);
            draw_rectangle(p.x - 8.0, p.y + 5.0, 16.0, 10.0, bone);
            for x in [-5.5, 5.5] {
                draw_circle(p.x + x, p.y - 3.0, 4.2, dark);
                draw_circle(p.x + x, p.y - 3.0, 1.8, c);
            }
            for x in [-3.0, 1.5] {
                draw_rectangle(p.x + x, p.y + 9.0, 1.8, 6.0, dark);
            }
        }
        Kind::Trap { .. } => {
            draw_ellipse(p.x, p.y + 10.0, 21.0, 8.0, 0.0, scale(c, 0.6));
            for n in -2..=2 {
                let x = n as f32 * 8.0;
                draw_triangle(p + vec2(x - 4.0, 9.0), p + vec2(x + 4.0, 9.0), p + vec2(x * 0.6, -13.0), hi);
            }
        }
        Kind::Beam { .. } => {
            draw_line(p.x - 20.0, p.y + 13.0, p.x + 20.0, p.y - 13.0, 10.0, alpha(c, 0.8));
            draw_line(p.x - 20.0, p.y + 13.0, p.x + 20.0, p.y - 13.0, 4.0, WHITE);
            draw_circle(p.x - 18.0, p.y + 12.0, 6.5, hi);
        }
        Kind::Ward { .. } => {
            draw_triangle(p + vec2(-15.0, -14.0), p + vec2(15.0, -14.0), p + vec2(15.0, 3.0), hi);
            draw_triangle(p + vec2(-15.0, -14.0), p + vec2(15.0, 3.0), p + vec2(-15.0, 3.0), hi);
            draw_triangle(p + vec2(-15.0, 3.0), p + vec2(15.0, 3.0), p + vec2(0.0, 19.0), hi);
            draw_circle(p.x, p.y - 1.0, 6.0, scale(c, 0.7));
        }
    }
}

/// The picture for the primary attack (slot 0) or the potion.
fn skill_icon(slot: usize, melee: bool, p: Vec2, c: Color) {
    let hi = mix(c, WHITE, 0.55);
    glow(p, 26.0, 22.0, alpha(c, 0.55));
    match slot {
        0 if melee => {
            draw_line(p.x - 11.0, p.y + 11.0, p.x + 13.0, p.y - 13.0, 6.0, hi);
            draw_line(p.x - 11.0, p.y + 1.0, p.x - 1.0, p.y + 11.0, 4.0, c);
        }
        0 => {
            draw_triangle(p + vec2(-5.0, -5.0), p + vec2(5.0, 5.0), p + vec2(-19.0, 14.0), alpha(c, 0.8));
            draw_circle(p.x + 2.0, p.y - 2.0, 10.0, c);
            draw_circle(p.x + 4.0, p.y - 4.0, 5.0, hi);
        }
        _ => {
            draw_rectangle(p.x - 4.0, p.y - 17.0, 8.0, 11.0, Color::new(0.75, 0.80, 0.90, 1.0));
            draw_rectangle(p.x - 5.0, p.y - 20.0, 10.0, 5.0, BRONZE);
            draw_circle(p.x, p.y + 4.0, 13.0, Color::new(0.75, 0.80, 0.90, 1.0));
            draw_circle(p.x, p.y + 5.0, 10.5, Color::new(0.90, 0.10, 0.18, 1.0));
            draw_circle(p.x - 4.0, p.y + 1.0, 3.0, Color::new(1.0, 0.8, 0.8, 1.0));
        }
    }
}

/// A round touch button's backing, lit round the rim when it can be used.
fn pad(p: Vec2, r: f32, ready: bool) {
    draw_circle(p.x, p.y, r + 5.0, Color::new(0.02, 0.01, 0.03, 0.70));
    draw_circle(p.x, p.y, r, Color::new(0.09, 0.07, 0.12, 0.78));
    let edge = if ready { BRIGHT } else { Color::new(0.34, 0.28, 0.30, 1.0) };
    draw_circle_lines(p.x, p.y, r, 4.0, edge);
}

/// A loudspeaker, crossed out when the sound is off.
pub fn speaker(p: Vec2, muted: bool) {
    draw_rectangle(p.x - 12.0, p.y - 4.0, 6.0, 8.0, WHITE);
    draw_triangle(p + vec2(-9.0, 0.0), p + vec2(1.0, -10.0), p + vec2(1.0, 10.0), WHITE);
    if muted {
        draw_line(p.x - 12.0, p.y + 12.0, p.x + 12.0, p.y - 12.0, 3.5, Color::new(1.0, 0.25, 0.22, 1.0));
    } else {
        for (x, h) in [(6.0, 5.0), (11.0, 9.0)] {
            draw_line(p.x + x, p.y - h, p.x + x, p.y + h, 2.5, WHITE);
        }
    }
}

/// A winged boot, for the dodge.
fn boot(p: Vec2) {
    let hide = Color::new(0.80, 0.60, 0.38, 1.0);
    draw_rectangle(p.x - 6.0, p.y - 15.0, 12.0, 21.0, hide);
    draw_ellipse(p.x + 4.0, p.y + 9.0, 14.0, 6.5, 0.0, hide);
    draw_rectangle(p.x - 10.0, p.y + 12.0, 28.0, 3.5, scale(hide, 0.55));
    for (y, w) in [(-10.0, 17.0), (-4.0, 13.0), (2.0, 9.0)] {
        draw_triangle(p + vec2(-7.0, y), p + vec2(-7.0, y + 5.0), p + vec2(-7.0 - w, y - 4.0), WHITE);
    }
}

/// A drawstring pouch.
fn satchel(p: Vec2) {
    let hide = Color::new(0.72, 0.50, 0.30, 1.0);
    draw_ellipse(p.x, p.y + 4.0, 12.0, 9.5, 0.0, hide);
    draw_triangle(p + vec2(-8.0, -1.0), p + vec2(8.0, -1.0), p + vec2(0.0, -9.0), hide);
    draw_triangle(p + vec2(-8.0, -13.0), p + vec2(8.0, -13.0), p + vec2(0.0, -5.0), hide);
    draw_line(p.x - 6.0, p.y - 6.5, p.x + 6.0, p.y - 6.5, 3.0, BRIGHT);
    draw_ellipse(p.x - 4.0, p.y + 2.0, 4.0, 3.0, 0.0, scale(hide, 1.35));
}

/// Fills a disc from the bottom up to `frac`.
fn fill_disc(p: Vec2, r: f32, frac: f32, color: Color) {
    let mut y = p.y + r - 2.0 * r * frac.clamp(0.0, 1.0);
    while y < p.y + r {
        let dy = y + 1.5 - p.y;
        let half = (r * r - dy * dy).max(0.0).sqrt();
        draw_rectangle(p.x - half, y, half * 2.0, (p.y + r - y).min(3.0), color);
        y += 3.0;
    }
}

fn label(text: &str, p: Vec2, size: f32, color: Color) {
    let w = measure_text(text, None, size as u16, 1.0).width;
    shadow_text(text, p.x - w / 2.0, p.y + size * 0.3, size, color);
}

/// The stick under the left thumb, or a faint ring showing where to put it.
fn stick(thumbs: Thumbs, sh: f32) {
    let ring = Color::new(1.0, 0.82, 0.42, if thumbs.origin.is_some() { 0.65 } else { 0.30 });
    let at = thumbs.origin.unwrap_or(vec2(140.0, sh - 130.0));
    draw_circle(at.x, at.y, touch::STICK_REACH, Color::new(0.02, 0.01, 0.03, 0.35));
    draw_circle_lines(at.x, at.y, touch::STICK_REACH, 4.0, ring);
    let knob = at + thumbs.stick * touch::STICK_REACH;
    draw_circle(knob.x, knob.y, 30.0, Color::new(ring.r, ring.g, ring.b, ring.a * 0.8));
    if thumbs.origin.is_none() {
        label("MOVE", knob, 18.0, WHITE);
    }
}

impl Game {
    fn thumb_buttons(&self, sw: f32, sh: f32) {
        let def = class_def(self.player.class);
        let kit = skills(self.player.class);
        for slot in 0..5 {
            let (p, r) = touch::button(slot, sw, sh);
            let cd = if slot == 0 { self.player.attack_cd } else { self.player.skill_cds[slot - 1] };
            // The attack button stays lit: it is held, not waited for.
            let ready = slot == 0 || cd <= 0.0;
            pad(p, r, ready);
            if slot == 0 {
                skill_icon(0, def.melee, p, self.player.color());
                continue;
            }
            let skill = &kit[slot - 1];
            kind_icon(skill.kind, p, self.player.color());
            if cd > 0.0 {
                fill_disc(p, r - 3.0, cd / self.player.cooldown(skill.cooldown), Color::new(0.0, 0.0, 0.0, 0.68));
                // Rounded up, so a button that is not ready never reads 0.0.
                label(&format!("{:.1}", (cd * 10.0).ceil() / 10.0), p, 26.0, WHITE);
            }
        }

        let (p, r) = touch::button(touch::ULT, sw, sh);
        let active = self.player.ult_timer > 0.0;
        let ready = self.player.ult >= 100.0;
        let (frac, text) = if active {
            (self.player.ult_timer / self.player.ult_secs(), format!("{:.0}s", self.player.ult_timer.ceil()))
        } else if ready {
            (1.0, "ULT!".to_owned())
        } else {
            (self.player.ult / 100.0, format!("{:.0}%", self.player.ult))
        };
        let fill = if active || ready { Color::new(0.98, 0.62, 0.08, 0.90) }
            else { Color::new(0.14, 0.40, 1.0, 0.85) };
        if ready {
            let pulse = 0.5 + 0.5 * (self.time * 6.0).sin();
            glow(p, r * 2.0, r * 2.0, Color::new(1.0, 0.75, 0.20, 0.35 + 0.30 * pulse));
        }
        pad(p, r, active || ready);
        fill_disc(p, r - 3.0, frac, fill);
        label(&text, p, 24.0, WHITE);

        let (p, r) = touch::button(touch::POTION, sw, sh);
        let cd = self.player.potion_cd;
        pad(p, r, cd <= 0.0 && self.player.potions > 0);
        skill_icon(5, def.melee, p, self.player.color());
        if cd > 0.0 {
            fill_disc(p, r - 3.0, cd / 8.0, Color::new(0.0, 0.0, 0.0, 0.68));
        }
        label(&format!("x{}", self.player.potions), p + vec2(r * 0.7, -r * 0.7), 20.0, GREEN);

        let (p, r) = touch::button(touch::PAUSE, sw, sh);
        pad(p, r, true);
        draw_rectangle(p.x - 8.0, p.y - 10.0, 5.0, 20.0, WHITE);
        draw_rectangle(p.x + 3.0, p.y - 10.0, 5.0, 20.0, WHITE);

        let (p, r) = touch::button(touch::SOUND, sw, sh);
        pad(p, r, true);
        speaker(p, self.muted);

        let (p, r) = touch::button(touch::BAG, sw, sh);
        pad(p, r, true);
        satchel(p);
        if self.player.points_left() > 0 {
            draw_circle(p.x + 17.0, p.y - 17.0, 8.0, Color::new(1.0, 0.30, 0.20, 1.0));
        }

        let (p, r) = touch::button(touch::DODGE, sw, sh);
        let cd = self.player.roll_cd;
        pad(p, r, cd <= 0.0);
        boot(p);
        if cd > 0.0 {
            fill_disc(p, r - 3.0, cd / 1.4, Color::new(0.0, 0.0, 0.0, 0.68));
        }
    }

    pub fn draw_hud(&self) {
        let touching = self.thumbs.active;
        let (sw, sh) = (screen_width(), screen_height());

        // Red edges when the hero is being hit.
        if self.feel.hurt > 0.0 && !self.dead {
            let red = Color::new(0.85, 0.0, 0.05, 0.50 * self.feel.hurt);
            let none = alpha(red, 0.0);
            let (ix, iy) = (sw * 0.14, sh * 0.18);
            let o = [vec2(0.0, 0.0), vec2(sw, 0.0), vec2(sw, sh), vec2(0.0, sh)];
            let i = [vec2(ix, iy), vec2(sw - ix, iy), vec2(sw - ix, sh - iy), vec2(ix, sh - iy)];
            let mut b = Batch::new(None);
            for n in 0..4 {
                let m = (n + 1) % 4;
                b.quad([o[n], o[m], i[m], i[n]], [red, red, none, none], (0.0, 0.0, 0.1, 0.1));
            }
            b.flush();
        }

        // Kill streak, bigger the longer it runs.
        if self.feel.streak >= 5 && !self.dead {
            let (word, hue) = match self.feel.streak {
                0..=14 => ("KILL STREAK", GOLD),
                15..=29 => ("RAMPAGE", ORANGE),
                30..=49 => ("SLAUGHTER", Color::new(1.0, 0.25, 0.12, 1.0)),
                _ => ("MASSACRE", Color::new(1.0, 0.15, 0.55, 1.0)),
            };
            let fade = (self.feel.streak_left * 1.5).min(1.0);
            // A short swell each time the count goes up.
            let pop = 1.0 + (self.feel.streak_left - 2.35).max(0.0) * 2.0;
            let size = (46.0 * pop).round();
            let count = format!("x{}", self.feel.streak);
            let w = measure_text(&count, None, size as u16, 1.0).width;
            // The buttons own the right edge on a phone, so the streak moves left.
            let (x, y) = if touching { (150.0, 100.0) } else { (sw - 24.0 - w, 300.0) };
            shadow_text(&count, x, y, size, alpha(hue, fade));
            let w = measure_text(word, None, 24, 1.0).width;
            let x = if touching { 150.0 } else { sw - 24.0 - w };
            shadow_text(word, x, y + 26.0, 24.0, alpha(WHITE, fade));
        }

        // top bar: level / xp / rift / kills / gold / time
        draw_rectangle(0.0, 0.0, sw, 46.0, Color::new(0.04, 0.02, 0.07, 0.86));
        draw_rectangle(0.0, 45.0, sw, 3.0, BRONZE);
        draw_rectangle(0.0, 45.0, sw, 1.0, BRIGHT);
        shadow_text(
            &format!("{}  Lv {}   Rift {}   Kills {}   Gold {}   {:02}:{:02}",
                format_args!("{} the {}", self.player.look.name(), title(self.player.class, self.player.form())), self.player.level, self.wave, self.kills, self.player.gold,
                (self.time / 60.0) as u32, (self.time % 60.0) as u32),
            16.0, 28.0, 24.0, WHITE);
        let xp = 320.0 * (self.player.xp / self.player.xp_next).clamp(0.0, 1.0);
        draw_rectangle(16.0, 35.0, 320.0, 7.0, Color::new(0.14, 0.10, 0.20, 1.0));
        draw_rectangle(16.0, 35.0, xp, 7.0, Color::new(0.66, 0.24, 0.95, 1.0));
        draw_rectangle(16.0, 35.0, xp, 2.5, Color::new(0.92, 0.66, 1.0, 1.0));
        draw_rectangle_lines(15.0, 34.0, 322.0, 9.0, 2.0, BRONZE);

        // minimap
        let (mx, my, ms) = (sw - 176.0, 60.0, 160.0);
        let k = ms / WORLD;
        panel(mx, my, ms, ms, BRONZE);
        const CELLS: usize = 11;
        let cell = (ms - 6.0) / CELLS as f32;
        for iy in 0..CELLS {
            for ix in 0..CELLS {
                let at = vec2(ix as f32 + 0.5, iy as f32 + 0.5) * (WORLD / CELLS as f32);
                let ground = scale(zones::blend(at, |t| t.stone), 0.55);
                let (x, y) = (mx + 3.0 + ix as f32 * cell, my + 3.0 + iy as f32 * cell);
                draw_rectangle(x, y, cell, cell, alpha(ground, 0.92));
            }
        }
        for &(x, y, rx, ry) in POOLS.iter() {
            let liquid = theme(zones::at(vec2(x, y))).shallow;
            draw_ellipse(mx + x * k, my + y * k, rx * k, ry * k, 0.0, alpha(liquid, 0.95));
        }
        for e in self.enemies.iter() {
            let (r, c) = if e.boss {
                (5.5, MAGENTA)
            } else if e.elite {
                (3.8, ORANGE)
            } else {
                (2.5, RED)
            };
            draw_circle(mx + e.pos.x * k, my + e.pos.y * k, r, c);
        }
        for l in self.loot.iter() {
            draw_circle(mx + l.pos.x * k, my + l.pos.y * k, 2.6, l.item.rarity.color());
        }
        let me = vec2(mx + self.player.pos.x * k, my + self.player.pos.y * k);
        glow(me, 12.0, 12.0, Color::new(1.0, 1.0, 0.8, 0.8));
        draw_circle(me.x, me.y, 4.0, WHITE);

        let here = theme(zones::at(self.player.pos));
        let w = measure_text(here.name, None, 18, 1.0).width;
        shadow_text(here.name, sw - 16.0 - w, my + ms + 22.0, 18.0, mix(here.mote, WHITE, 0.25));

        // health globe (bottom left, or top left when thumbs need the corners)
        let (hx, hy) = if touching { (74.0, 118.0) } else { (84.0, sh - 78.0) };
        globe(hx, hy, (self.player.hp / self.player.max_hp).clamp(0.0, 1.0),
            Color::new(0.92, 0.07, 0.14, 1.0),
            &format!("{:.0}/{:.0}", self.player.hp, self.player.max_hp), self.time);
        if touching {
            stick(self.thumbs, sh);
            self.thumb_buttons(sw, sh);
        } else {
            self.keyboard_bar(sw, sh);
        }

        if self.banner_timer > 0.0 {
            let a = (self.banner_timer * 2.0).min(1.0);
            let w = measure_text(&self.banner, None, 56, 1.0).width;
            glow(vec2(sw / 2.0, 112.0), w * 0.9 + 60.0, 52.0, Color::new(0.02, 0.0, 0.05, 0.75 * a));
            for side in [-1.0f32, 1.0] {
                let x = sw / 2.0 + side * (w / 2.0 + 22.0);
                draw_line(x, 112.0, x + side * 90.0, 112.0, 2.0, alpha(BRONZE, a));
                draw_poly(x, 112.0, 4, 8.0, 0.0, alpha(BRIGHT, a));
            }
            centered_text(&self.banner, sw / 2.0, 130.0, 56.0, alpha(GOLD, a));
        }
        if self.paused {
            self.draw_pause();
        }
        if self.dead {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.22, 0.0, 0.02, 0.70));
            panel(sw / 2.0 - 250.0, sh / 2.0 - 112.0, 500.0, 220.0, BRONZE);
            glow(vec2(sw / 2.0, sh / 2.0 - 56.0), 220.0, 60.0, Color::new(0.9, 0.05, 0.08, 0.55));
            centered_text("YOU DIED", sw / 2.0, sh / 2.0 - 34.0, 72.0, RED);
            centered_text(
                &format!("Rift {}   Level {}   Kills {}   Gold {}",
                    self.wave, self.player.level, self.kills, self.player.gold),
                sw / 2.0, sh / 2.0 + 24.0, 28.0, WHITE);
            if touching {
                for (which, text) in ["TRY AGAIN", "CLASS SELECT"].into_iter().enumerate() {
                    let b = touch::death_button(which, sw, sh);
                    panel(b.x, b.y, b.w, b.h, BRIGHT);
                    label(text, vec2(b.x + b.w / 2.0, b.y + b.h / 2.0), 28.0, WHITE);
                }
            } else {
                centered_text("ENTER: try again   ESC: class select", sw / 2.0, sh / 2.0 + 64.0, 24.0, LIGHTGRAY);
            }
        }
    }

    /// The globe, skill bar and key hints for keyboard and mouse.
    fn keyboard_bar(&self, sw: f32, sh: f32) {
        let def = class_def(self.player.class);
        let active = self.player.ult_timer > 0.0;
        let ready = self.player.ult >= 100.0;
        // While it runs the globe drains, showing the time left.
        let (fill, ult) = if active {
            (self.player.ult_timer / self.player.ult_secs(), format!("ACTIVE {:.0}s", self.player.ult_timer.ceil()))
        } else if ready {
            (1.0, "SPACE: ULT!".to_owned())
        } else {
            (self.player.ult / 100.0, format!("Ult {:.0}%", self.player.ult))
        };
        let ult_color = if active || ready { Color::new(0.98, 0.70, 0.10, 1.0) }
            else { Color::new(0.14, 0.40, 1.0, 1.0) };
        globe(sw - 84.0, sh - 78.0, fill, ult_color, &ult, self.time);

        // skill bar: primary + Q E R F + potion
        let keys = ["LMB", "Q", "E", "R", "F", "H"];
        let kit = skills(self.player.class);
        let names = [def.primary, kit[0].name, kit[1].name, kit[2].name, kit[3].name, "Potion"];
        let cds = [self.player.attack_cd, self.player.skill_cds[0], self.player.skill_cds[1],
            self.player.skill_cds[2], self.player.skill_cds[3], self.player.potion_cd];
        let full = |i: usize| self.player.cooldown(kit[i].cooldown);
        let max_cds = [1.0, full(0), full(1), full(2), full(3), 8.0];
        let box_w = 92.0;
        let start_x = sw / 2.0 - box_w * 3.0;
        for i in 0..6 {
            let x = start_x + i as f32 * box_w;
            let y = sh - 96.0;
            let ready = cds[i] <= 0.0;
            panel(x + 4.0, y, box_w - 8.0, 74.0, if ready { BRIGHT } else { Color::new(0.34, 0.28, 0.30, 1.0) });
            let at = vec2(x + box_w / 2.0, y + 34.0);
            match i {
                1..=4 => kind_icon(kit[i - 1].kind, at, self.player.color()),
                _ => skill_icon(i, def.melee, at, self.player.color()),
            }
            if cds[i] > 0.0 {
                let frac = (cds[i] / max_cds[i]).clamp(0.0, 1.0);
                draw_rectangle(x + 4.0, y, box_w - 8.0, 74.0 * frac, Color::new(0.0, 0.0, 0.0, 0.68));
                shadow_text(&format!("{:.1}", cds[i]), x + 33.0, y + 42.0, 26.0, WHITE);
            }
            shadow_text(keys[i], x + 10.0, y + 18.0, 18.0, GOLD);
            if i == 0 {
                // Where the combo stands: the third pip is the finisher.
                let lit = if self.player.combo_timer > 0.0 { self.player.step + 1 } else { 0 };
                for n in 0..3u8 {
                    let at = vec2(x + 50.0 + n as f32 * 13.0, y + 12.0);
                    let hue = if n == 2 { Color::new(1.0, 0.45, 0.10, 1.0) } else { GOLD };
                    let fill = if n < lit { hue } else { Color::new(0.20, 0.16, 0.22, 1.0) };
                    draw_poly(at.x, at.y, 4, if n == 2 { 7.0 } else { 5.0 }, 0.0, fill);
                }
            }
            // truncate long skill names to fit the box
            let name: String = names[i].chars().take(13).collect();
            shadow_text(&name, x + 9.0, y + 68.0, 15.0, LIGHTGRAY);
            if i == 5 {
                shadow_text(&format!("x{}", self.player.potions), x + 62.0, y + 18.0, 18.0, GREEN);
            }
        }
        centered_text("WASD / Right-click move   Hold LMB: 3-hit combo   Q E R F skills   Space Ult   H potion   Shift dodge   P pause   M sound   Tab hero",
            sw / 2.0, sh - 108.0, 17.0, Color::new(0.82, 0.80, 0.90, 0.95));
    }
}
