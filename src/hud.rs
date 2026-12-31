//! HUD: life, progress, the explored map, skill buttons, banners and the death screen.

use macroquad::prelude::*;

use crate::actors::Stage;
use crate::art::{GOLD, self, alpha, arc, centered_text, diamond, glow, mix, patch, plate, scale, shadow_text, stamp, Art, Batch, Chart, Ink};
use crate::art::{draw_circle, draw_circle_lines, draw_ellipse, draw_line, draw_rectangle, draw_rectangle_lines, draw_triangle, DISC, FRAME, SOLID, STAR};
use crate::boons::{Blessing, Boon};
use crate::dungeon::View;
use crate::evolve::title;
use crate::controls::{sign, Act};
use crate::game::Game;
use crate::skills::skills;
use crate::map::lands::WORLD;
use crate::story::{land, Door, Goal, Place};
use crate::touch::{self, Thumbs};
use crate::zones::theme;

pub const BRONZE: Color = Color::new(0.72, 0.52, 0.26, 1.0);
pub const BRIGHT: Color = Color::new(1.00, 0.84, 0.48, 1.0);
pub const NIGHT: Color = Color::new(0.045, 0.030, 0.075, 0.88);
const GREY: Color = Color::new(0.42, 0.38, 0.44, 1.0);

/// A dark plate with a bright rim.
pub fn panel(x: f32, y: f32, w: f32, h: f32, edge: Color) {
    let r = Rect::new(x, y, w, h);
    plate(Rect::new(x - 3.0, y - 3.0, w + 6.0, h + 6.0), 14.0, alpha(scale(edge, 0.85), edge.a));
    plate(r, 12.0, Color::new(0.17, 0.13, 0.25, 0.97 * edge.a));
}

/// A bar with a sheen, a slower ghost behind it, and a dark bed.
fn gauge(r: Rect, share: f32, ghost: f32, c: Color) {
    draw_rectangle(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0, NIGHT);
    let w = |k: f32| r.w * k.clamp(0.0, 1.0);
    draw_rectangle(r.x, r.y, w(ghost), r.h, Color::new(1.0, 0.86, 0.62, 0.75));
    let (hi, lo) = (mix(c, WHITE, 0.22), scale(c, 0.55));
    let x = r.x + w(share);
    patch(SOLID, [vec2(r.x, r.y), vec2(x, r.y), vec2(x, r.y + r.h), vec2(r.x, r.y + r.h)], [hi, hi, lo, lo], 0.0, 0.0);
    draw_rectangle(r.x, r.y + r.h * 0.12, w(share), (r.h * 0.16).max(1.0), Color::new(1.0, 1.0, 1.0, 0.30));
}

fn frame_ring(p: Vec2, r: f32, c: Color) {
    stamp(FRAME, p, vec2(r, r) * 1.03, 0.0, c, 0.0, 0.0);
}

/// A flask.
fn flask(p: Vec2) {
    glow(p, 26.0, 22.0, alpha(RED, 0.55));
    draw_rectangle(p.x - 4.0, p.y - 17.0, 8.0, 11.0, Color::new(0.75, 0.80, 0.90, 1.0));
    draw_rectangle(p.x - 5.0, p.y - 20.0, 10.0, 5.0, BRONZE);
    draw_circle(p.x, p.y + 4.0, 13.0, Color::new(0.75, 0.80, 0.90, 1.0));
    draw_circle(p.x, p.y + 5.0, 10.5, Color::new(0.90, 0.10, 0.18, 1.0));
    draw_circle(p.x - 4.0, p.y + 1.0, 3.0, Color::new(1.0, 0.8, 0.8, 1.0));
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

fn sight(p: Vec2) {
    let c = Color::new(1.0, 0.72, 0.42, 1.0);
    draw_circle_lines(p.x, p.y, 10.0, 3.0, c);
    draw_circle(p.x, p.y, 3.0, Color::new(1.0, 0.32, 0.20, 1.0));
    for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        draw_rectangle(p.x + x * 11.5 - 1.5 - 3.0 * f32::abs(x), p.y + y * 11.5 - 1.5 - 3.0 * f32::abs(y), 3.0 + 6.0 * f32::abs(x), 3.0 + 6.0 * f32::abs(y), c);
    }
}

fn shield(p: Vec2) {
    let steel = Color::new(0.74, 0.80, 0.90, 1.0);
    draw_rectangle(p.x - 12.0, p.y - 13.0, 24.0, 15.0, steel);
    draw_triangle(p + vec2(-12.0, 2.0), p + vec2(12.0, 2.0), p + vec2(0.0, 16.0), steel);
    draw_rectangle(p.x - 2.0, p.y - 9.0, 4.0, 18.0, scale(steel, 0.5));
}

fn house(p: Vec2) {
    let wall = Color::new(0.90, 0.84, 0.70, 1.0);
    draw_triangle(p + vec2(-13.0, -1.0), p + vec2(13.0, -1.0), p + vec2(0.0, -13.0), Color::new(0.45, 0.75, 1.0, 1.0));
    draw_rectangle(p.x - 9.0, p.y - 1.0, 18.0, 12.0, wall);
    draw_rectangle(p.x - 3.0, p.y + 3.0, 6.0, 8.0, scale(wall, 0.35));
}

/// A film camera.
fn lens(p: Vec2) {
    let body = Color::new(0.80, 0.84, 0.92, 1.0);
    draw_rectangle(p.x - 13.0, p.y - 7.0, 17.0, 14.0, body);
    draw_triangle(p + vec2(3.0, 0.0), p + vec2(13.0, -8.0), p + vec2(13.0, 8.0), body);
    draw_circle(p.x - 9.0, p.y - 11.0, 4.0, body);
    draw_circle(p.x - 1.0, p.y - 11.0, 4.0, body);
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

/// What stands on a round button.
struct Knob<'a> {
    at: Vec2,
    r: f32,
    /// Share of the wait still to go, and the seconds.
    wait: f32,
    secs: f32,
    ready: bool,
    lit: Color,
    label: &'a str,
}

/// The ground of a round button for whoever draws their own sign on it.
pub fn round(at: Vec2, r: f32, lit: Color, ready: bool) {
    knob(&Knob { at, r, wait: 0.0, secs: 0.0, ready, lit, label: "" }, |_| {});
}

/// A round button of the lobby, like the others on the screen: lit while it is on, with a number on it if there is one.
pub fn social(at: Vec2, r: f32, on: bool, text: &str, count: usize, icon: impl FnOnce(Vec2)) {
    knob(&Knob { at, r, wait: 0.0, secs: 0.0, ready: on, lit: Color::new(0.45, 0.95, 0.52, 1.0), label: text }, icon);
    if count > 0 {
        let p = at + vec2(r, -r) * 0.72;
        draw_circle(p.x, p.y, 11.0, NIGHT);
        draw_circle(p.x, p.y, 9.5, Color::new(0.86, 0.22, 0.18, 1.0));
        label(&count.min(99).to_string(), p, 15.0, WHITE);
    }
}

/// A toothed wheel.
fn gear(p: Vec2) {
    for i in 0..8 {
        let a = std::f32::consts::TAU * i as f32 / 8.0;
        let way = vec2(a.cos(), a.sin());
        let (from, to) = (p + way * 6.0, p + way * 11.5);
        draw_line(from.x, from.y, to.x, to.y, 4.6, WHITE);
    }
    arc(p, 3.6, 8.6, 0.0, std::f32::consts::TAU, WHITE);
}

/// Somebody, from the shoulders up.
fn bust(p: Vec2, k: f32, c: Color) {
    draw_circle(p.x, p.y - 5.0 * k, 4.4 * k, c);
    // The upper half of a circle, wider than it is high.
    for i in 0..9 {
        let h = i as f32 / 8.0;
        let w = 8.4 * k * (1.0 - h * h).max(0.0).sqrt();
        draw_rectangle(p.x - w, p.y + (7.4 - 7.0 * h) * k, w * 2.0, 1.1 * k, c);
    }
}
pub fn friends_icon(p: Vec2) {
    bust(p + vec2(6.0, -1.5), 0.86, Color::new(0.62, 0.60, 0.70, 1.0));
    draw_circle(p.x - 3.6, p.y - 4.0, 6.4, NIGHT);
    bust(p + vec2(-3.6, 1.5), 1.08, WHITE);
}

/// A microphone, struck through while it is off.
pub fn mic_icon(p: Vec2, live: bool) {
    let c = if live { WHITE } else { Color::new(0.62, 0.60, 0.70, 1.0) };
    draw_circle(p.x, p.y - 7.0, 4.3, c);
    draw_rectangle(p.x - 4.3, p.y - 7.0, 8.6, 7.4, c);
    draw_circle(p.x, p.y + 0.4, 4.3, c);
    // The cradle, its stem and its foot.
    let at = |i: usize| { let a = std::f32::consts::PI * i as f32 / 10.0; p + vec2(a.cos() * 7.8, a.sin() * 7.4 + 0.2) };
    for i in 0..10 {
        let (a, b) = (at(i), at(i + 1));
        draw_line(a.x, a.y, b.x, b.y, 2.0, c);
    }
    draw_line(p.x, p.y + 7.4, p.x, p.y + 11.0, 2.0, c);
    draw_line(p.x - 4.6, p.y + 11.4, p.x + 4.6, p.y + 11.4, 2.0, c);
    if !live {
        draw_line(p.x - 10.0, p.y - 11.0, p.x + 10.0, p.y + 11.0, 5.4, NIGHT);
        draw_line(p.x - 10.0, p.y - 11.0, p.x + 10.0, p.y + 11.0, 2.4, Color::new(1.0, 0.34, 0.28, 1.0));
    }
}

/// A speech bubble with three dots.
pub fn chat_icon(p: Vec2) {
    let (w, h, k) = (10.5, 7.2, 3.6);
    let q = p - vec2(0.0, 1.8);
    draw_rectangle(q.x - w + k, q.y - h, (w - k) * 2.0, h * 2.0, WHITE);
    draw_rectangle(q.x - w, q.y - h + k, w * 2.0, (h - k) * 2.0, WHITE);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        draw_circle(q.x + x * (w - k), q.y + y * (h - k), k, WHITE);
    }
    draw_triangle(q + vec2(-6.5, h - 0.6), q + vec2(0.5, h - 0.6), q + vec2(-6.5, h + 5.2), WHITE);
    for i in 0..3 {
        draw_circle(q.x + 5.0 * (i as f32 - 1.0), q.y, 1.6, NIGHT);
    }
}

fn knob(k: &Knob, icon: impl FnOnce(Vec2)) {
    let Knob { at, r, .. } = *k;
    stamp(DISC, at, vec2(r, r) * 1.0, 0.0, NIGHT, 0.0, 0.0);
    if k.ready {
        glow(at, r * 0.95, r * 0.95, alpha(k.lit, 0.42));
    }
    icon(at);
    if k.wait > 0.0 {
        // The dark wedge shrinks clockwise as the skill comes back.
        let from = std::f32::consts::TAU * (1.0 - k.wait.min(1.0));
        arc(at, 0.0, r * 0.86, from, std::f32::consts::TAU, Color::new(0.0, 0.0, 0.03, 0.58));
        arc(at, r * 0.80, r * 0.87, 0.0, from, alpha(k.lit, 0.9));
        // Rounded up, so a button that is not ready never reads 0.0.
        let text = if k.secs >= 9.95 { format!("{:.0}", k.secs.ceil()) } else { format!("{:.1}", (k.secs * 10.0).ceil() / 10.0) };
        label(&text, at, r * 0.62, WHITE);
    }
    frame_ring(at, r, if k.ready { mix(BRONZE, k.lit, 0.35) } else { GREY });
    if !k.label.is_empty() {
        label(k.label, at + vec2(0.0, r + 9.0), 15.0, BRIGHT);
    }
}

pub fn label(text: &str, p: Vec2, size: f32, color: Color) {
    let w = crate::art::text_width(text, size);
    shadow_text(text, p.x - w / 2.0, p.y + size * 0.3, size, color);
}

/// The stick under the left thumb, or a faint ring showing where to put it.
fn stick(thumbs: Thumbs, sw: f32, sh: f32) {
    let held = thumbs.origin.is_some();
    // Drawn whole even when the thumb comes down at the very edge; what it does is unchanged.
    let keep = touch::STICK_REACH + 12.0;
    let at = thumbs.origin.map_or(touch::rest(sw, sh), |o| vec2(o.x.clamp(keep, sw - keep), o.y.min(sh - keep)));
    stamp(DISC, at, vec2(1.0, 1.0) * touch::STICK_REACH * 1.12, 0.0, Color::new(0.04, 0.03, 0.08, if held { 0.42 } else { 0.28 }), 0.0, 0.0);
    draw_circle_lines(at.x, at.y, touch::STICK_REACH, 2.5, alpha(BRIGHT, if held { 0.65 } else { 0.30 }));
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2;
        let d = vec2(a.cos(), a.sin());
        let p = at + d * (touch::STICK_REACH - 13.0);
        draw_triangle(p + d * 7.0, p + d.perp() * 6.0, p - d.perp() * 6.0, alpha(BRIGHT, if held { 0.7 } else { 0.35 }));
    }
    let k = at + thumbs.stick * touch::STICK_REACH;
    stamp(DISC, k, vec2(29.0, 29.0), 0.0, Color::new(0.30, 0.22, 0.38, if held { 0.95 } else { 0.55 }), 0.0, 0.0);
    frame_ring(k, 31.0, alpha(BRIGHT, if held { 1.0 } else { 0.55 }));
}

/// Where the large map lies on screen, and how much it is shrunk.
/// Whether the life bar, the task or the little map lie over this spot, so that no name in the
/// world should be written there. `at` is a point of the view, and `window` the part of the view
/// that fills the screen.
pub fn covered(window: Rect, at: Vec2) -> bool {
    let at = (at - vec2(window.x, window.y)) * (screen_width() / window.w);
    let sw = screen_width();
    let life = at.y < 100.0 && at.x < 380.0;
    let task = at.y < 95.0 && (at.x - sw / 2.0).abs() < 200.0;
    life || task || (at.y < 185.0 && at.x > sw - 270.0)
}

pub fn atlas(size: Vec2, sw: f32, sh: f32) -> (Rect, f32) {
    let k = ((sw - 120.0) / size.x).min((sh - 130.0) / size.y);
    (Rect::new(sw / 2.0 - size.x * k / 2.0, sh / 2.0 + 14.0 - size.y * k / 2.0, size.x * k, size.y * k), k)
}

/// Where the small map lies.
pub fn chart_rect(sw: f32) -> Rect {
    Rect::new(sw - 206.0, 12.0, 194.0, 142.0)
}

/// An earned hero's name and what god they are.
fn god_name(class: crate::player::Class, title: &str) -> String {
    let name = crate::player::class_def(class).name;
    if class == crate::player::Class::Figre { format!("{name} ({title})") } else { format!("{name}, {title}") }
}

/// A hero's name with what they are called. One who has a name of his own already needs no "the".
fn known_as(name: &str, title: &str) -> String {
    if !title.contains(" The ") {
        format!("{name} the {title}")
    } else if name == crate::look::Look::default().name() {
        title.to_owned()
    } else {
        format!("{name}, {title}")
    }
}

impl Game {
    /// The attack the next press brings, which the button shows, and how much it swells as it changes.
    fn next_blow(&self) -> (usize, f32) {
        let p = &self.player;
        let step = if p.combo_timer > 0.0 { p.combo as usize } else { 0 };
        let since = (p.swing_len - p.swing).max(0.0);
        (step, if p.swing > 0.0 { 1.0 + 0.22 * (1.0 - since / 0.12).max(0.0) } else { 1.0 })
    }

    fn thumb_buttons(&self, art: &Art, sw: f32, sh: f32) {
        let kit = skills(self.player.class);
        let c = self.player.color();
        let place = |which| touch::button(which, sw, sh);
        let (at, r) = place(touch::ATTACK);
        let class = self.player.class;
        let (step, swell) = self.next_blow();
        knob(&Knob { at, r, wait: 0.0, secs: 0.0, ready: true, lit: c, label: "" }, |p| art.icon(class, step, p - vec2(0.0, 5.0), r * 0.72 * swell, WHITE));
        self.draw_charge(at, r);
        if self.fatal.ready() {
            let (at, r) = place(touch::FATAL);
            let beat = 0.5 + 0.5 * (self.time * 7.0).sin();
            glow(at, r * 2.1, r * 2.1, alpha(RED, 0.40 + 0.35 * beat));
            knob(&Knob { at, r: r * (1.0 + 0.05 * beat), wait: 0.0, secs: 0.0, ready: true, lit: ORANGE, label: "" }, |p| {
                art.icon(class, 2, p - vec2(0.0, 5.0), r * 0.78, WHITE);
            });
            label("FATAL BLOW", at + vec2(0.0, r - 4.0), 17.0, ORANGE);
        }
        // Three pips above it show where the combo stands; the last is the finisher.
        let lit = match self.player.combo {
            _ if self.player.combo_timer <= 0.0 => 0,
            0 => 3,
            n => n,
        };
        for n in 0..3u8 {
            let hue = if n == 2 { ORANGE } else { BRIGHT };
            diamond(at.x + (f32::from(n) - 1.0) * 15.0, at.y + r * 0.62, if n == 2 { 6.0 } else { 4.5 }, if n < lit { hue } else { GREY });
        }
        for (i, skill) in kit.iter().enumerate() {
            let (at, r) = place(i + 1);
            let secs = self.player.skill_cds[i];
            let held = self.thumbs.aim.is_some_and(|a| a.0 == i);
            let r = if held { r * 1.12 } else { r };
            knob(&Knob { at, r, wait: secs / self.player.cooldown(skill.cooldown), secs, ready: secs <= 0.0, lit: c, label: "" }, |p| {
                art.icon(class, 3 + i, p, r * 0.80, if secs > 0.0 { Color::new(0.68, 0.68, 0.74, 1.0) } else { WHITE });
            });
            // Its name along the lower rim.
            label(skill.name, at + vec2(0.0, r - 1.0), 13.0, if secs > 0.0 { LIGHTGRAY } else { mix(BRIGHT, WHITE, 0.5) });
        }
        self.ultimate_knob(place(touch::ULT), "");

        let (at, r) = place(touch::POTION);
        let cd = self.player.potion_cd;
        let drink = cd <= 0.0 && self.player.potions > 0;
        // Close to death, and there is something to be done about it.
        let r = if drink && self.player.hp < self.player.max_hp * 0.40 {
            let beat = 0.5 + 0.5 * (self.time * 10.0).sin();
            glow(at, r * 2.6, r * 2.6, alpha(RED, 0.55 + 0.45 * beat));
            arc(at, r * 1.32, r * 1.46, 0.0, std::f32::consts::TAU, alpha(WHITE, 0.45 + 0.55 * beat));
            label("DRINK!", at - vec2(0.0, r * 1.75), 20.0, WHITE);
            r * (1.12 + 0.08 * beat)
        } else {
            r
        };
        knob(&Knob { at, r, wait: cd / 8.0, secs: cd, ready: drink, lit: RED, label: "" }, flask);
        draw_circle(at.x + r * 0.72, at.y - r * 0.72, 12.0, Color::new(0.10, 0.38, 0.14, 1.0));
        label(&self.player.potions.to_string(), at + vec2(r * 0.72, -r * 0.72), 18.0, WHITE);

        let (at, r) = place(touch::PAUSE);
        // It leads to all the settings.
        knob(&Knob { at, r, wait: 0.0, secs: 0.0, ready: false, lit: WHITE, label: "" }, gear);
        let (at, r) = place(touch::CAMERA);
        knob(&Knob { at, r, wait: 0.0, secs: 0.0, ready: false, lit: WHITE, label: if self.eye.wide { "WIDE" } else { "CLOSE" } }, lens);
        let (at, r) = place(touch::BAG);
        knob(&Knob { at, r, wait: 0.0, secs: 0.0, ready: false, lit: WHITE, label: "" }, satchel);
        if self.player.points_left() > 0 {
            draw_circle(at.x + 14.0, at.y - 14.0, 7.0, Color::new(1.0, 0.30, 0.20, 1.0));
        }
        let (at, r) = place(touch::DODGE);
        let cd = self.player.roll_cd;
        knob(&Knob { at, r, wait: cd / 1.4, secs: cd, ready: cd <= 0.0, lit: SKYBLUE, label: "" }, boot);
        label("ROLL", at + vec2(0.0, r - 1.0), 14.0, WHITE);

        let (at, r) = place(touch::GUARD);
        let g = &self.player.guard;
        let spent = 1.0 - g.left / crate::guard::STRENGTH;
        knob(&Knob { at, r, wait: spent, secs: g.lock, ready: g.up || g.lock <= 0.0, lit: SKYBLUE, label: "" }, shield);
        label("BLOCK", at + vec2(0.0, r - 1.0), 14.0, WHITE);
        if !self.in_town() && !self.in_lobby() {
            let (at, r) = place(touch::LOCK);
            let held = self.locked().is_some();
            knob(&Knob { at, r, wait: 0.0, secs: 0.0, ready: held, lit: Color::new(1.0, 0.42, 0.22, 1.0), label: "" }, sight);
            label(if held { "LOCKED" } else { "LOCK" }, at + vec2(0.0, r - 1.0), 14.0, WHITE);
        }
        if !self.in_town() {
            let (at, r) = place(touch::HOME);
            knob(&Knob { at, r, wait: 0.0, secs: 0.0, ready: self.recalling.is_some(), lit: SKYBLUE, label: "" }, house);
        }
    }

    fn ultimate_knob(&self, (at, r): (Vec2, f32), key: &str) {
        let active = self.player.ult_timer > 0.0;
        let ready = self.player.ult >= 100.0;
        let share = if active { self.player.ult_timer / self.player.ult_secs() } else { self.player.ult / 100.0 };
        let c = if active || ready { Color::new(1.0, 0.70, 0.16, 1.0) } else { Color::new(0.32, 0.58, 1.0, 1.0) };
        if ready {
            let pulse = 0.5 + 0.5 * (self.time * 6.0).sin();
            glow(at, r * 2.0, r * 2.0, alpha(c, 0.45 + 0.35 * pulse));
        }
        knob(&Knob { at, r, wait: 0.0, secs: 0.0, ready: active || ready, lit: c, label: key }, |p| {
            stamp(STAR, p, vec2(r, r) * 1.1, self.time * if ready { 0.8 } else { 0.0 }, alpha(c, if ready || active { 1.0 } else { 0.55 }), 1.0, 0.6);
        });
        arc(at, r + 2.0, r + 8.0, 0.0, std::f32::consts::TAU, NIGHT);
        arc(at, r + 3.0, r + 7.0, 0.0, std::f32::consts::TAU * share.clamp(0.0, 1.0), c);
        let text = if active { format!("{:.0}s", self.player.ult_timer.ceil()) } else if ready { "ULT!".to_owned() } else { format!("{:.0}%", self.player.ult) };
        label(&text, at, if ready { 22.0 } else { 18.0 }, WHITE);
    }

    pub fn draw_hud(&self, art: &Art) {
        let touching = self.thumbs.active;
        let (sw, sh) = (screen_width(), screen_height());
        if !self.dead {
            self.draw_streak();
            self.draw_combo();
            if self.called.1 > 0.0 {
                label(self.called.0, vec2(sw / 2.0, sh - if touching { 26.0 } else { 150.0 }), 24.0, alpha(mix(self.player.color(), WHITE, 0.5), (self.called.1 * 3.0).min(1.0)));
            }
            self.draw_vitals(art);
            if !self.map_open {
                self.draw_tracker(sw);
            }
            self.draw_chart(art, sw);
            if touching {
                if !self.thumbs.pad {
                    stick(self.thumbs, sw, sh);
                }
                self.thumb_buttons(art, sw, sh);
                self.draw_bless_button(sw, sh, true);
                if self.thumbs.pad {
                    self.pad_signs(sw, sh);
                }
            } else {
                self.keyboard_bar(art, sw, sh);
                self.draw_bless_button(sw, sh, false);
            }
        }
        if let Some((spent, _)) = self.recalling {
            let (w, x, y) = (260.0, sw / 2.0 - 130.0, sh * 0.68);
            draw_rectangle(x, y, w, 12.0, Color::new(0.05, 0.05, 0.10, 0.85));
            draw_rectangle(x, y, w * spent / crate::checkpoint::RECALL, 12.0, SKYBLUE);
            label("RECALLING TO TOWN - stand still", vec2(sw / 2.0, y - 14.0), 18.0, WHITE);
        }
        art::layer();
        self.draw_banner(sw);
        if self.map_open {
            art::layer();
            self.draw_atlas(art, sw, sh);
        }
        self.draw_site_intro(art);
        self.draw_land_intro(art);
        if self.world_open {
            self.draw_world_map(art, sw, sh);
        } else if self.paused {
            art::layer();
            self.draw_pause();
        }
        if self.dead {
            self.draw_death(sw, sh, touching);
        }
        art::layer();
    }

    /// Kill streak, bigger the longer it runs.
    fn draw_streak(&self) {
        if self.feel.streak < 5 {
            return;
        }
        let (word, hue) = match self.feel.streak {
            0..=14 => ("KILL STREAK", GOLD),
            15..=29 => ("RAMPAGE", ORANGE),
            30..=49 => ("SLAUGHTER", Color::new(1.0, 0.25, 0.12, 1.0)),
            _ => ("MASSACRE", Color::new(1.0, 0.15, 0.55, 1.0)),
        };
        let fade = (self.feel.streak_left * 1.5).min(1.0);
        // A short swell each time the count goes up.
        let pop = 1.0 + (self.feel.streak_left - 2.35).max(0.0) * 2.4;
        shadow_text(&format!("x{}", self.feel.streak), 22.0, 196.0, (46.0 * pop).round(), alpha(hue, fade));
        shadow_text(word, 24.0, 220.0, 20.0, alpha(WHITE, fade));
    }

    /// Which button of the controller does what, on the upper left of each.
    fn pad_signs(&self, sw: f32, sh: f32) {
        for which in 0..touch::BUTTONS {
            let hidden = match which {
                touch::FATAL => !self.fatal.ready(),
                touch::BLESS => self.player.held.is_empty(),
                touch::HOME => true,
                touch::LOCK => self.in_town() || self.in_lobby(),
                _ => false,
            };
            let text = crate::pad::sign(which);
            if hidden || text.is_empty() {
                continue;
            }
            let (at, r) = touch::button(which, sw, sh);
            // The map's sign goes under it, clear of the picture.
            let p = if which == touch::MAP { at + vec2(-72.0, 86.0) } else { at - vec2(r, r) * 0.74 };
            let w = crate::art::text_width(text, 15.0).max(10.0) / 2.0 + 7.0;
            art::draw_rectangle(p.x - w, p.y - 10.0, 2.0 * w, 20.0, Color::new(0.03, 0.01, 0.06, 0.92));
            draw_rectangle_lines(p.x - w, p.y - 10.0, 2.0 * w, 20.0, 2.0, BRIGHT);
            label(text, p, 15.0, WHITE);
        }
    }

    /// Portrait, life, experience, gold, and what the hero has gathered.
    fn draw_vitals(&self, art: &Art) {
        let p = &self.player;
        let at = vec2(50.0, 50.0);
        stamp(DISC, at, vec2(38.0, 38.0), 0.0, scale(p.color(), 0.30), 0.0, 0.0);
        glow(at, 34.0, 34.0, alpha(p.color(), 0.55));
        let mut stage = Stage::plain(&art.gpu);
        stage.portrait(&art.cast, p.class, at, 38.0);
        stage.flush();
        frame_ring(at, 40.0, mix(BRONZE, p.color(), 0.30));
        draw_circle(at.x + 26.0, at.y + 28.0, 14.0, Color::new(0.30, 0.12, 0.48, 1.0));
        draw_circle_lines(at.x + 26.0, at.y + 28.0, 13.0, 2.0, BRIGHT);
        label(&p.level.to_string(), at + vec2(26.0, 28.0), 18.0, WHITE);

        let bar = Rect::new(98.0, 20.0, 268.0, 22.0);
        let share = p.hp / p.max_hp;
        let danger = share < 0.3 && (self.time * 9.0).sin() > 0.0;
        gauge(bar, share, self.ghost_hp, if danger { Color::new(1.0, 0.30, 0.26, 1.0) } else { Color::new(0.86, 0.07, 0.13, 1.0) });
        label(&format!("{:.0} / {:.0}", p.hp, p.max_hp), vec2(bar.x + bar.w / 2.0, bar.y + bar.h / 2.0), 19.0, WHITE);
        gauge(Rect::new(98.0, 48.0, 268.0, 5.0), p.xp / p.xp_next, 0.0, Color::new(0.68, 0.28, 0.98, 1.0));
        shadow_text(&if p.class.earned() { god_name(p.class, title(p.class, p.form())) } else { known_as(p.look.name(), title(p.class, p.form())) }, 98.0, 72.0, 17.0, Color::new(0.86, 0.82, 0.94, 1.0));
        draw_circle(105.0, 85.0, 6.5, Color::new(0.52, 0.32, 0.06, 1.0));
        draw_circle(105.0, 85.0, 4.8, Color::new(1.0, 0.82, 0.26, 1.0));
        shadow_text(&p.gold.to_string(), 117.0, 91.0, 18.0, GOLD);
        // One gem per boon held.
        let mut x = 186.0;
        for b in Boon::ALL {
            let n = p.boon(b);
            for _ in 0..n {
                diamond(x, 85.0, 6.5, scale(b.color(), 0.45));
                diamond(x, 85.0, 5.0, b.color());
                x += 10.0;
            }
            x += if n > 0 { 5.0 } else { 0.0 };
        }
        for (n, b) in Blessing::ALL.into_iter().filter(|b| p.blessed(*b)).enumerate() {
            let (y, left) = (101.0 + 18.0 * n as f32, p.blessings[b as usize]);
            gauge(Rect::new(98.0, y, 268.0, 15.0), left / crate::blessings::KEPT_SECS, 0.0, b.color());
            label(&format!("{}  {:.0}s", b.title(), left.ceil()), vec2(232.0, y + 7.0), 15.0, WHITE);
        }
        // Wounds closing: a light runs along the bar.
        if p.unhurt > crate::evolve::CALM && p.hp > 0.0 && share < 1.0 {
            let at = bar.x + bar.w * share * (self.time * 0.9).fract();
            glow(vec2(at, bar.y + bar.h / 2.0), 30.0, 14.0, Color::new(0.40, 1.0, 0.50, 0.75));
            label("+", vec2(bar.x + bar.w - 13.0, bar.y + bar.h / 2.0), 20.0, Color::new(0.55, 1.0, 0.60, 0.6 + 0.4 * (self.time * 5.0).sin()));
        }
    }

    /// What there is to do: the Rift's progress, or the boss.
    fn draw_tracker(&self, sw: f32) {
        let mid = sw / 2.0 - 10.0;
        if let Some(e) = self.enemies.iter().find(|e| e.boss && e.awake) {
            let r = Rect::new(mid - 250.0, 34.0, 500.0, 18.0);
            glow(vec2(mid, 38.0), 330.0, 44.0, Color::new(0.75, 0.10, 0.55, 0.35));
            label(&e.name.unwrap_or(e.kind.title()).to_uppercase(), vec2(mid, 19.0), 25.0, mix(GOLD, WHITE, 0.2));
            gauge(r, e.hp / e.max_hp, self.ghost_boss, Color::new(0.80, 0.10, 0.50, 1.0));
            // It grows furious below this mark.
            draw_rectangle(r.x + r.w * 0.4 - 1.0, r.y - 2.0, 2.0, r.h + 4.0, BRIGHT);
            draw_rectangle_lines(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, 4.0, BRONZE);
            for side in [r.x - 3.0, r.x + r.w + 3.0] {
                diamond(side, r.y + r.h / 2.0, 9.0, BRONZE);
                diamond(side, r.y + r.h / 2.0, 5.0, BRIGHT);
            }
            label(&format!("{:.0}%", (e.hp / e.max_hp * 100.0).ceil()), vec2(mid, 43.0), 16.0, WHITE);
            if e.stagger > 0.0 {
                label("DAZED - STRIKE NOW", vec2(mid, 68.0), 20.0, GOLD);
            }
            return;
        }
        let q = &self.quest;
        if self.place == Place::Reach {
            label(&self.whereabouts(), vec2(mid, 16.0), 24.0, GOLD);
            label(&self.chapter_line(), vec2(mid, 38.0), 17.0, mix(GOLD, WHITE, 0.55));
            label(&self.task(), vec2(mid, 58.0), 17.0, Color::new(0.90, 0.86, 0.96, 1.0));
            // The four seals, filled as they are won; then the eight nails.
            let (won, all) = if self.story.chapter >= crate::story::NAILS { (self.shards(), 8) } else { (self.story.seals() as usize, 4) };
            for n in 0..all {
                let x = mid - 9.0 * (all as f32 - 1.0) + n as f32 * 18.0;
                diamond(x, 77.0, 7.0, BRONZE);
                diamond(x, 77.0, 4.5, if n < won { Color::new(1.0, 0.86, 0.36, 1.0) } else { NIGHT });
            }
            return;
        }
        let r = Rect::new(mid - 150.0, 32.0, 300.0, 9.0);
        let (text, share, c) = if let Some(line) = self.match_line() {
            (line, 1.0, Color::new(0.36, 0.95, 0.42, 1.0))
        } else if let Some((line, share)) = self.errand_line() {
            (line, share, crate::gold::ARROW)
        } else if self.in_lobby() {
            (self.square_line(), 1.0, Color::new(0.20, 0.85, 0.74, 1.0))
        } else if q.open.is_some() && self.on_the_road() {
            ("The Guardian is down: take either road".to_owned(), 1.0, Color::new(0.20, 0.85, 0.74, 1.0))
        } else if q.open.is_some() {
            (match self.map.site.map(crate::sites::Site::next) {
                Some(Some(next)) => format!("Step through the gate: {}", next.title()),
                Some(None) => "The last level is won: step through the gate".to_owned(),
                None => "Step through the gate".to_owned(),
            }, 1.0, Color::new(0.78, 0.45, 1.0, 1.0))
        } else if let Some(k) = self.waking() {
            (format!("Boss door sealed   Hallways remaining: {}", self.halls_left()), k, Color::new(1.0, 0.58, 0.16, 1.0))
        } else if q.boss {
            (match self.enemies.iter().find(|e| e.boss) {
                Some(e) => format!("Find {}   {:.0} paces", crate::sites::called(e.name.unwrap_or(e.kind.title())), e.pos.distance(self.player.pos) / 40.0),
                None => "Find the Rift Guardian".to_owned(),
            }, self.enemies.iter().find(|e| e.boss).map_or(0.0, |e| 1.0 - e.pos.distance(self.player.pos) / e.pos.distance(self.map.start).max(1.0)).clamp(0.0, 1.0), Color::new(0.90, 0.25, 0.35, 1.0))
        } else {
            (format!("Clear the Rift   {:.0}%", q.share() * 100.0), q.share(), Color::new(1.0, 0.58, 0.16, 1.0))
        };
        label(&self.whereabouts(), vec2(mid, 16.0), 24.0, GOLD);
        gauge(r, share, share, c);
        draw_rectangle_lines(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, 3.0, BRONZE);
        diamond(r.x + r.w + 3.0, r.y + 4.5, 9.0, BRONZE);
        diamond(r.x + r.w + 3.0, r.y + 4.5, 5.5, if q.open.is_some() { WHITE } else { scale(c, 0.6) });
        label(&text, vec2(mid, 57.0), 17.0, Color::new(0.90, 0.86, 0.96, 1.0));
    }

    /// Lays part of the drawn map over a rectangle. `at` is the world point in its middle and
    /// `span` how many world units it is wide.
    fn lay_chart(chart: &Chart, r: Rect, at: Vec2, span: f32) {
        art::flush();
        let mut b = Batch::new(Ink::Plain, Some(chart.texture.clone()));
        let k = span / r.w;
        let size = chart.size * Chart::GRAIN;
        let from = at - vec2(r.w, r.h) * 0.5 * k;
        b.quad(
            [vec2(r.x, r.y), vec2(r.x + r.w, r.y), vec2(r.x + r.w, r.y + r.h), vec2(r.x, r.y + r.h)],
            [WHITE; 4],
            (from.x / size.x, from.y / size.y, r.w * k / size.x, r.h * k / size.y),
            [Vec4::ZERO; 4],
        );
        b.flush();
    }

    /// Everything worth marking on a map, as (place, half size, colour, importance).
    pub fn chart_marks(&self) -> Vec<(Vec2, f32, Color, bool)> {
        let known = |p: Vec2| self.map.seen[self.map.cell(p)];
        let mut out = Vec::new();
        if self.place == Place::Reach {
            self.world_marks(&mut out);
        } else if known(self.map.start) {
            out.push((self.map.start, 3.5, Color::new(0.45, 0.72, 1.0, 1.0), true));
        }
        // Friends are always on it, wherever they are.
        if self.in_match() {
            out.extend(self.peers().iter().map(|q| (q.pos, 5.0, Color::new(0.45, 0.95, 0.52, 1.0), true)));
        }
        for s in self.quest.shrines.iter().filter(|s| s.used.is_none() && known(s.pos)) {
            out.push((s.pos, 5.0, s.blessing.color(), true));
        }
        for v in self.quest.vaults.iter().filter(|v| v.open.is_none() && known(v.pos)) {
            out.push((v.pos, 5.0, GOLD, true));
        }
        if self.place != Place::Reach && self.map.gate != Vec2::ZERO && (known(self.map.gate) || self.quest.open.is_some()) {
            out.push((self.map.gate, 6.5, Color::new(0.85, 0.45, 1.0, 1.0), true));
        }
        if self.map.land.is_some() {
            out.extend(self.map.portals.iter().map(|&(p, door)| (p, 6.0, crate::realm_ui::gate_color(door), true)));
        }
        if self.on_the_road() {
            out.push((self.map.arena, 7.0, Color::new(1.0, 0.25, 0.22, 1.0), true));
            out.extend(self.errand_marks().map(|p| (p, 7.5, crate::gold::ARROW, true)));
        }
        // A painted place shows its circle, shrine and treasure from the start.
        if self.map.site.is_some() {
            out.push((self.map.arena, 7.0, Color::new(1.0, 0.25, 0.22, 1.0), true));
            out.push((self.map.start, 3.5, Color::new(0.45, 0.72, 1.0, 1.0), true));
            out.extend(self.quest.shrines.iter().filter(|s| s.used.is_none()).map(|s| (s.pos, 5.0, s.blessing.color(), true)));
            out.extend(self.quest.vaults.iter().filter(|v| v.open.is_none()).map(|v| (v.pos, 5.0, GOLD, true)));
        }
        for l in &self.loot {
            out.push((l.pos, 2.6, l.item.rarity.color(), true));
        }
        for e in self.enemies.iter().filter(|e| known(e.pos) && (e.awake || e.pos.distance(self.player.pos) < 700.0)) {
            let (r, c) = if e.boss { (6.0, MAGENTA) } else if e.thief.is_some() { (4.0, YELLOW) } else if e.elite { (3.8, ORANGE) } else { (2.3, RED) };
            out.push((e.pos, r, c, false));
        }
        out
    }

    /// The people, gates and stones of the open world, and where the tale points.
    fn world_marks(&self, out: &mut Vec<(Vec2, f32, Color, bool)>) {
        let known = |p: Vec2| self.map.seen[self.map.cell(p)];
        if let Some(&p) = self.map.folk.first() {
            out.push((p, 5.0, GOLD, true));
        }
        for &(p, door) in self.map.portals.iter().filter(|g| known(g.0) && (g.1 != Door::Shadow || self.story.side == crate::story::OCCULTI)) {
            out.push((p, 6.0, crate::realm_ui::gate_color(door), true));
        }
        for (i, &p) in self.map.stones.iter().enumerate().filter(|(_, p)| known(**p)) {
            let c = if self.story.stone_woken(i) { SKYBLUE } else { GREY };
            out.push((p, 4.6, c, true));
        }
        if matches!(self.story.now().goal, Goal::Cleanse(_)) {
            for (_, &p) in self.map.altars.iter().enumerate().filter(|a| !self.story.altar_done(a.0)) {
                out.push((p, 5.0, RED, true));
            }
        }
        for &p in &self.tokens {
            out.push((p, 3.0, LIME, true));
        }
        if let Some((p, _)) = self.tale_goal() {
            out.push((p, 7.0, Color::new(1.0, 0.92, 0.30, 1.0), true));
        }
        if let Some(p) = self.mask_stands().filter(|_| self.errands_open()) {
            out.push((p, 7.0, crate::gold::ARROW, true));
        }
    }

    fn draw_chart(&self, art: &Art, sw: f32) {
        let r = chart_rect(sw);
        const SPAN: f32 = 2500.0;
        plate(Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0), 14.0, BRONZE);
        plate(r, 10.0, Color::new(0.10, 0.075, 0.16, 0.98));
        let inner = Rect::new(r.x + 3.0, r.y + 3.0, r.w - 6.0, r.h - 6.0);
        if let Some(chart) = &art.chart {
            Self::lay_chart(chart, inner, self.player.pos, SPAN);
        }
        let k = inner.w / SPAN;
        let mid = vec2(inner.x + inner.w / 2.0, inner.y + inner.h / 2.0);
        for (p, size, c, big) in self.chart_marks() {
            let d = (p - self.player.pos) * k;
            let (hx, hy) = (inner.w / 2.0 - 5.0, inner.h / 2.0 - 5.0);
            let out = d.x.abs() > hx || d.y.abs() > hy;
            if out && !(big && size > 4.5) {
                continue;
            }
            let q = mid + vec2(d.x.clamp(-hx, hx), d.y.clamp(-hy, hy));
            if big {
                diamond(q.x, q.y, size + 1.6, NIGHT);
                diamond(q.x, q.y, size, c);
            } else {
                draw_circle(q.x, q.y, size, c);
            }
        }
        // The hero: a small arrow showing which way they face.
        let f = self.player.facing.normalize_or_zero();
        glow(mid, 13.0, 13.0, Color::new(1.0, 1.0, 0.85, 0.7));
        draw_triangle(mid + f * 8.5, mid - f * 5.0 + f.perp() * 5.5, mid - f * 5.0 - f.perp() * 5.5, WHITE);
        let here = self.map.zone_at(self.player.pos);
        let zone = theme(here);
        let room = self.map.room_at(self.player.pos);
        let name = if self.place == Place::Reach { land(here) } else { self.place_name(room).unwrap_or(zone.name) };
        let w = crate::art::text_width(name, 15.0);
        shadow_text(name, r.x + r.w - w, r.y + r.h + 19.0, 15.0, mix(zone.mote, WHITE, 0.3));
    }

    /// The whole floor, as far as it has been explored.
    fn draw_atlas(&self, art: &Art, sw: f32, sh: f32) {
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.015, 0.008, 0.035, 0.86));
        if self.draw_land_map(art, sw, sh) {
            return;
        }
        let Some(chart) = &art.chart else { return };
        let size = chart.size * Chart::GRAIN;
        let (r, k) = atlas(size, sw, sh);
        Self::lay_chart(chart, r, size * 0.5, size.x);
        let at = |p: Vec2| vec2(r.x, r.y) + p * k;
        for (p, s, c, big) in self.chart_marks() {
            let q = at(p);
            if big {
                diamond(q.x, q.y, s * 1.7 + 2.0, NIGHT);
                diamond(q.x, q.y, s * 1.7, c);
            } else {
                draw_circle(q.x, q.y, s, c);
            }
        }
        let (me, f) = (at(self.player.pos), self.player.facing.normalize_or_zero());
        glow(me, 26.0, 26.0, Color::new(1.0, 1.0, 0.85, 0.7));
        draw_triangle(me + f * 14.0, me - f * 8.0 + f.perp() * 9.0, me - f * 8.0 - f.perp() * 9.0, WHITE);
        centered_text(&self.whereabouts(), sw / 2.0, 42.0, 34.0, GOLD);
        let mut x = sw / 2.0 - 330.0;
        let legend = [
            (Color::new(0.45, 0.72, 1.0, 1.0), "You arrived here"), (Color::new(0.85, 0.45, 1.0, 1.0), "Gate"), (SKYBLUE, "Shrine"),
            (GOLD, "Chest"), (RED, "Monsters"),
        ];
        for (c, text) in legend {
            diamond(x, sh - 27.0, 7.0, c);
            shadow_text(text, x + 13.0, sh - 21.0, 18.0, LIGHTGRAY);
            x += 42.0 + crate::art::text_width(text, 18.0);
        }
        shadow_text("Tap to close", x + 16.0, sh - 21.0, 18.0, WHITE);
    }

    fn draw_banner(&self, sw: f32) {
        // Panels have the screen to themselves.
        if self.talk.is_some() || self.shop.is_some() || self.map_open || self.world_open || self.evolving() || self.quest.choosing() {
            return;
        }
        let place = &self.quest.place;
        if place.1 > 0.0 && self.quest.age > 3.0 && !self.dead {
            let a = (place.1 * 1.6).min(1.0) * ((2.6 - place.1) * 3.0).clamp(0.0, 1.0);
            let zone = self.map.rooms[place.0].zone;
            let t = theme(zone);
            let name = if self.place == Place::Reach { land(zone) } else if self.map.site.is_some() { self.place_name(place.0).unwrap_or("") } else { t.name };
            centered_text(name, sw / 2.0, 160.0, 26.0, alpha(mix(t.mote, WHITE, 0.25), a));
        }
        if self.whispered.1 > 0.0 && !self.dead {
            centered_text(&self.whispered.0, sw / 2.0, 205.0, 30.0, alpha(Color::new(0.80, 0.55, 1.0, 1.0), self.whispered.1.min(1.0)));
        }
        if self.banner_timer <= 0.0 {
            return;
        }
        let a = (self.banner_timer * 2.0).min(1.0);
        let size = if self.banner.len() > 26 { 34.0 } else { 46.0 };
        let w = crate::art::text_width(&self.banner, size);
        let y = 128.0;
        // A dark ribbon that fades out to both sides.
        let ink = Color::new(0.02, 0.0, 0.05, 0.62 * a);
        let clear = alpha(ink, 0.0);
        for side in [-1.0f32, 1.0] {
            let (x0, x1) = (sw / 2.0, sw / 2.0 + side * (w / 2.0 + 150.0));
            patch(SOLID, [vec2(x0, y - 34.0), vec2(x1, y - 34.0), vec2(x1, y + 24.0), vec2(x0, y + 24.0)], [ink, clear, clear, ink], 0.0, 0.0);
            let x = sw / 2.0 + side * (w / 2.0 + 22.0);
            patch(SOLID, [vec2(x, y - 6.0), vec2(x + side * 110.0, y - 5.0), vec2(x + side * 110.0, y - 5.0), vec2(x, y - 4.0)], [alpha(BRIGHT, a), alpha(BRONZE, 0.0), alpha(BRONZE, 0.0), alpha(BRIGHT, a)], 0.0, 0.0);
            diamond(x, y - 5.0, 7.0, alpha(BRIGHT, a));
        }
        centered_text(&self.banner, sw / 2.0, y + size * 0.16, size, alpha(GOLD, a));
    }

    fn draw_death(&self, sw: f32, sh: f32, touching: bool) {
        let a = (self.fallen * 1.4 - 0.4).clamp(0.0, 1.0);
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.12, 0.0, 0.01, 0.55 * a));
        glow(vec2(sw / 2.0, sh / 2.0 - 90.0), 420.0, 120.0, Color::new(0.9, 0.05, 0.08, 0.40 * a));
        centered_text("YOU DIED", sw / 2.0, sh / 2.0 - 62.0, 84.0, alpha(Color::new(0.95, 0.12, 0.14, 1.0), a));
        let place = match self.place {
            Place::Rift(Door::Deep | Door::Throne) => format!("Rift {}", self.wave),
            Place::Reach => "The Ashen Reach".to_owned(),
            Place::Rift(Door::Furnace) => "The Furnace Deep".to_owned(),
            Place::Rift(Door::Map(site)) => site.title().to_owned(),
            Place::Rift(Door::Maps) => "The Oathkeepers Gate".to_owned(),
            Place::Rift(Door::Shadow) => "The Hidden Gate".to_owned(),
            Place::Rift(Door::Pilgrim) => "The Pilgrim's Gate".to_owned(),
            Place::Rift(Door::Golden) => "The Golden Gate".to_owned(),
            Place::Rift(Door::Region(n)) if crate::map::lands::title(n).is_some() => crate::map::lands::called(n),
            Place::Rift(Door::Region(n)) => format!("{}, map {}", if n < WORLD { "The Companion's Gate" } else { "The Oblivion Gate" }, crate::map::lands::number(n).0),
            Place::Rift(Door::Between) => "The Inter-Dimensional Plane".to_owned(),
            Place::Rift(Door::Oblivion) => "The Oblivion Gate".to_owned(),
            Place::Rift(Door::Companions | Door::Match(_) | Door::Home) => "The Lobby".to_owned(),
        };
        centered_text(&format!("{place}   Level {}   Kills {}   Gold {}", self.player.level, self.kills, self.player.gold),
            sw / 2.0, sh / 2.0 + 4.0, 28.0, alpha(WHITE, a));
        if a < 0.5 {
            return;
        }
        centered_text("The Ferryman will not take you.", sw / 2.0, sh / 2.0 + 32.0, 20.0, LIGHTGRAY);
        if touching {
            for (which, text) in ["TRY AGAIN", "CLASS SELECT"].into_iter().enumerate() {
                let b = touch::death_button(which, sw, sh);
                panel(b.x, b.y, b.w, b.h, BRIGHT);
                label(text, vec2(b.x + b.w / 2.0, b.y + b.h / 2.0), 26.0, WHITE);
            }
        } else {
            centered_text("ENTER: try again   ESC: class select", sw / 2.0, sh / 2.0 + 64.0, 24.0, LIGHTGRAY);
        }
    }

    /// The black screen while a floor is being laid.
    pub fn draw_threshold(&self) {
        let (sw, sh) = (screen_width(), screen_height());
        let zone = theme(self.map.zone_at(self.player.pos));
        art::flat(true);
        glow(vec2(sw / 2.0, sh / 2.0), 460.0, 130.0, alpha(zone.mote, 0.30));
        let (title, under) = if self.place == Place::Reach { ("THE ASHEN REACH".to_owned(), "LASTLIGHT") } else { (self.whereabouts(), zone.name) };
        centered_text(&title, sw / 2.0, sh / 2.0 - 8.0, 64.0, GOLD);
        centered_text(under, sw / 2.0, sh / 2.0 + 36.0, 28.0, mix(zone.mote, WHITE, 0.3));
        art::flat(false);
    }

    /// The skill bar and key hints for keyboard and mouse.
    fn keyboard_bar(&self, art: &Art, sw: f32, sh: f32) {
        let kit = skills(self.player.class);
        let c = self.player.color();
        let y = sh - 62.0;
        let x = |i: f32| sw / 2.0 + (i - 3.5) * 82.0;
        let (step, swell) = self.next_blow();
        knob(&Knob { at: vec2(x(0.0), y), r: 34.0, wait: 0.0, secs: 0.0, ready: true, lit: c, label: "LMB" }, |p| art.icon(self.player.class, step, p, 25.0 * swell, WHITE));
        self.draw_charge(vec2(x(0.0), y), 34.0);
        if self.fatal.ready() {
            label(&format!("{}: FATAL BLOW", sign(Act::Fatal)), vec2(x(0.0), y - 60.0), 20.0, ORANGE);
        }
        for (i, skill) in kit.iter().enumerate() {
            let secs = self.player.skill_cds[i];
            let at = vec2(x(i as f32 + 1.0), y);
            knob(&Knob { at, r: 34.0, wait: secs / self.player.cooldown(skill.cooldown), secs, ready: secs <= 0.0, lit: c, label: sign([Act::Skill1, Act::Skill2, Act::Skill3, Act::Skill4][i]) }, |p| art.icon(self.player.class, 3 + i, p, 26.0, if secs > 0.0 { GRAY } else { WHITE }));
            label(skill.name, at - vec2(0.0, 46.0), 14.0, LIGHTGRAY);
        }
        self.ultimate_knob((vec2(x(5.0), y), 38.0), &format!("{}: ULT!", sign(Act::Ultimate)));
        let cd = self.player.potion_cd;
        let at = vec2(x(6.0), y);
        knob(&Knob { at, r: 34.0, wait: cd / 8.0, secs: cd, ready: cd <= 0.0 && self.player.potions > 0, lit: RED, label: sign(Act::Potion) }, flask);
        label(&format!("x{}", self.player.potions), at + vec2(26.0, -26.0), 18.0, GREEN);
        let cd = self.player.roll_cd;
        knob(&Knob { at: vec2(x(7.0), y), r: 34.0, wait: cd / 1.4, secs: cd, ready: cd <= 0.0, lit: SKYBLUE, label: sign(Act::Dodge) }, boot);
        centered_text(&format!("{}{}{}{} or right-click: move    Hold left mouse: attack    Hold {}: block    {} lock on    {} blessing    {} recall    {} camera    {} map    {} hero    {} pause    N sound",
            sign(Act::Up), sign(Act::Left), sign(Act::Down), sign(Act::Right), sign(Act::Block), sign(Act::Lock), sign(Act::Blessing), sign(Act::Recall), sign(Act::Camera), sign(Act::Map), sign(Act::Bag), sign(Act::Pause)),
            sw / 2.0, sh - 126.0, 16.0, Color::new(0.82, 0.80, 0.90, 0.75));
    }

    /// Where the arrow that points the way lies on the screen: its middle, and which way it points.
    pub fn arrow_at(&self, view: &View) -> Option<(Vec2, Vec2)> {
        let (way, _) = self.guide?;
        let d = vec2(way.x, way.y * 0.82).normalize_or_zero();
        Some((view.screen(self.player.pos) + vec2(0.0, 14.0) + vec2(d.x, d.y * 0.82) * 96.0, d))
    }

    /// The arrow by the hero's feet that points the way.
    pub fn draw_guide(&self, view: &View) {
        if let (true, Some((at, _))) = (self.golden_arrow(), self.arrow_at(view)) {
            // The Golden Mask's own arrow lies in a pool of his light.
            glow(at, 62.0, 40.0, alpha(crate::gold::ARROW, 0.30));
        }
        self.draw_chevrons(view, 1.0);
    }

    pub fn draw_chevrons(&self, view: &View, size: f32) {
        let Some((way, c)) = self.guide else { return };
        // Measured out on the floor and then seen, so they foreshorten as the ground does.
        let d = way.normalize_or_zero();
        let beat = (self.time * 2.6).fract();
        for i in 0..3 {
            let far = 70.0 + 19.0 * i as f32 + 8.0 * beat;
            let p = self.player.pos + d * far;
            let a = 0.85 * (1.0 - (beat - i as f32 * 0.25).abs()).clamp(0.25, 1.0);
            let side = d.perp() * 17.0 * size;
            let back = d * -13.0 * size;
            for s in [side, -side] {
                let quad = [p, p + back + s, p + back * 1.7 + s, p + back * 0.7].map(|q| view.screen(q) + vec2(0.0, 18.0));
                patch(SOLID, quad, [alpha(c, a); 4], 0.6, 0.0);
            }
        }
    }
}
