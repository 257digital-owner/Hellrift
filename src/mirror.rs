//! The mirror: the hero seen close up where they stand, and everything about their looks that
//! can be changed.

use macroquad::prelude::*;

use crate::actors::{Marks, Stage};
use crate::adorn::{self, Print};
use crate::art::{self, alpha, arc, centered_text, diamond, glow, mix, scale, shadow_text, Art, GOLD};
use crate::art::{draw_circle, draw_circle_lines, draw_ellipse, draw_rectangle};
use crate::bag::{button, frame, plate, DIM, EDGE, LIT};
use crate::evolve::title;
use crate::fx::{Effect, Shape};
use crate::game::Game;
use crate::hud::panel;
use crate::gait::{Pose, Turn};
use crate::look::{Look, Part};
use crate::panes::Tab;
use crate::player::{class_def, Class};
use crate::sound::Sfx;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    Stand,
    Walk,
    Fight,
}

pub struct Mirror {
    part: Part,
    /// 0 to 1 as the view moves in, and back again on leaving.
    pub near: f32,
    /// Direction shown in radians: 0 faces the player.
    turn: f32,
    /// Where a finger took hold to turn the hero.
    grip: Option<f32>,
    act: Act,
    clock: f32,
    /// How far into its walk the figure is, and which side of it shows.
    stride: f32,
    turned: Turn,
}

impl Default for Mirror {
    fn default() -> Self {
        Self { part: Part::Outfit, near: 0.0, turn: 0.4, grip: None, act: Act::Stand, clock: 0.0, stride: 0.0, turned: Turn::default() }
    }
}

/// Seconds from one shown attack to the next, and how long each takes.
const ROUND: f32 = 0.62;
const BLOW: f32 = 0.34;

impl Mirror {
    pub fn walking(&self) -> bool {
        self.act == Act::Walk
    }
    /// The way the hero faces, in the world.
    pub fn way(&self) -> Vec2 {
        vec2(self.turn.sin(), self.turn.cos())
    }
    pub fn pose(&self, time: f32) -> Pose {
        let since = self.clock.rem_euclid(ROUND);
        Pose {
            walk: self.clock * 11.5,
            run: self.stride,
            swing: if self.act == Act::Fight && since < BLOW { (since / BLOW).max(0.01) } else { 0.0 },
            step: ((self.clock / ROUND) as u32 % 3) as u8,
            turn: self.turned,
            ..Pose::still(self.way(), time)
        }
    }
}

/// The panel with the choices, to the right of the hero.
fn side() -> Rect {
    let f = frame();
    let x = f.x + 436.0;
    Rect::new(x, f.y, (screen_width() - 14.0 - x).min(700.0), f.h)
}
fn part_rect(i: usize) -> Rect {
    let s = side();
    Rect::new(s.x + 14.0 + (i / 8) as f32 * 112.0, s.y + 62.0 + (i % 8) as f32 * 56.5, 106.0, 50.0)
}
/// Where the options of a part go.
fn shelf() -> Rect {
    let s = side();
    Rect::new(s.x + 248.0, s.y + 62.0, s.w - 262.0, s.h - 74.0)
}
fn swatch_rect(i: usize) -> Rect {
    let s = shelf();
    let columns = ((s.w / 70.0) as usize).clamp(3, 6);
    let w = s.w / columns as f32;
    Rect::new(s.x + (i % columns) as f32 * w, s.y + (i / columns) as f32 * 62.0, w, 62.0)
}
fn tone_rect(i: usize) -> Rect {
    let s = shelf();
    let w = s.w / 7.0;
    Rect::new(s.x + i as f32 * w, s.y + s.h - 82.0, w, 50.0)
}
fn kind_rect(i: usize) -> Rect {
    let s = shelf();
    let (w, h) = (s.w / 2.0, s.h / 5.0);
    Rect::new(s.x + (i % 2) as f32 * w + 3.0, s.y + (i / 2) as f32 * h + 3.0, w - 6.0, h - 6.0)
}
/// The buttons under the hero: previous name, next name, a random look, the class's own look,
/// what the hero is doing, and the start of the adventure.
fn under(i: usize) -> Rect {
    let (y, mid) = (screen_height() - 62.0, side().x / 2.0);
    match i {
        0 => Rect::new(mid - 190.0, y - 56.0, 54.0, 48.0),
        1 => Rect::new(mid + 136.0, y - 56.0, 54.0, 48.0),
        2 => Rect::new(14.0, y, 142.0, 48.0),
        3 => Rect::new(164.0, y, 82.0, 48.0),
        4 => Rect::new(254.0, y, 88.0, 48.0),
        _ => Rect::new(352.0, y, side().x - 366.0, 48.0),
    }
}

/// How much closer than one pixel to a step the fight is watched. A phone's screen is small, so it
/// needs more, or nobody could see an arm move.
pub fn closeness() -> f32 {
    if tall() < 700.0 { 1.35 } else { 1.25 }
}

/// The height of the screen. The tests have no window to ask, so they play on a phone's.
pub fn tall() -> f32 {
    if cfg!(test) { 390.0 } else { screen_height() }
}

impl Game {
    pub fn mirror_open(&self) -> bool {
        self.bag_open && self.tab == Tab::Look
    }

    /// The part of the picture shown: all of it, or closer to the hero while the mirror is open.
    /// `feet` is where the hero stands on the screen.
    pub fn window(&self, feet: Vec2) -> Rect {
        let (sw, sh) = (screen_width(), screen_height());
        let k = self.mirror.near;
        let k = k * k * (3.0 - 2.0 * k);
        let near = self.eye.closeness();
        let zoom = near + (2.55 - near) * k;
        // In play the camera draws in about the middle of the screen.
        let middle = vec2(sw, sh) / 2.0;
        let to = (middle + (feet - middle) * near).lerp(vec2(side().x / 2.0, sh * 0.765), k);
        Rect::new(feet.x - to.x / zoom, feet.y - to.y / zoom, sw / zoom, sh / zoom)
    }

    /// Runs what can be seen in the mirror while the game itself stands still.
    pub fn update_mirror(&mut self, dt: f32) {
        if self.floor_new {
            return;
        }
        let open = self.mirror_open();
        self.mirror.near = (self.mirror.near + if open { dt * 2.6 } else { -dt * 4.0 }).clamp(0.0, 1.0);
        if !open {
            return;
        }
        self.time += dt;
        let was = self.mirror.clock;
        self.mirror.clock += dt;
        let goal = if self.mirror.act == Act::Walk { 0.85 } else { 0.0 };
        self.mirror.stride += (goal - self.mirror.stride) * (1.0 - (-dt * 9.0).exp());
        let way = self.mirror.way();
        self.mirror.turned.follow(way, dt, true);
        let struck = |clock: f32| ((clock - BLOW * 0.45) / ROUND).floor();
        if self.mirror.act == Act::Fight && struck(was) != struck(self.mirror.clock) {
            let d = class_def(self.player.class);
            let shape = Shape::Swing { dir: self.mirror.way(), reach: d.range.min(95.0), step: self.mirror.pose(0.0).step };
            if d.melee {
                self.effects.push(Effect::new(shape, self.player.pos, self.player.trail_color()));
            }
        }
        for f in self.effects.iter_mut() {
            f.age += dt;
        }
        self.effects.retain(|f| f.age < f.life);
        self.update_adorn(dt);
    }

    /// Turning the hero with a finger, the mouse or the keys.
    pub fn hold_mirror(&mut self) {
        let at = vec2(mouse_position().0, mouse_position().1);
        let m = &mut self.mirror;
        if is_mouse_button_pressed(MouseButton::Left) && at.x < side().x && at.y > 70.0 && at.y < screen_height() - 124.0 {
            m.grip = Some(at.x);
        }
        if !is_mouse_button_down(MouseButton::Left) {
            m.grip = None;
        }
        if let Some(x) = &mut m.grip {
            m.turn += (at.x - *x) * 0.013;
            *x = at.x;
        }
        let keys = |list: [KeyCode; 2]| list.into_iter().any(is_key_pressed);
        if keys([KeyCode::Left, KeyCode::A]) {
            m.turn -= std::f32::consts::FRAC_PI_4;
        }
        if keys([KeyCode::Right, KeyCode::D]) {
            m.turn += std::f32::consts::FRAC_PI_4;
        }
    }

    pub fn click_look(&mut self, at: Vec2) {
        let class = self.player.class;
        let mut look = self.player.look;
        for (i, part) in Part::ALL.into_iter().enumerate() {
            if part_rect(i).contains(at) {
                self.mirror.part = part;
                self.sfx.push(Sfx::Click);
                return;
            }
        }
        if part_rect(ART).contains(at) {
            look.sculpted = u8::from(look.sculpted == 0);
        }
        let part = self.mirror.part;
        for i in 0..Look::count(part) {
            let r = if is_color(part) { swatch_rect(i) } else { kind_rect(i) };
            if r.contains(at) {
                look.set(part, i);
                // Something that is only seen on the move is shown on the move.
                if part == Part::Steps && i > 0 {
                    self.mirror.act = Act::Walk;
                }
                if part == Part::Weapon && i > 0 && class_def(class).melee {
                    self.mirror.act = Act::Fight;
                }
            }
        }
        if part.mark().is_some() {
            for i in 0..7 {
                if tone_rect(i).contains(at) {
                    look.set_tone(part, i as i8 - 3);
                    look.sculpted = 1;
                }
            }
        }
        match (0..5).find(|&i| under(i).contains(at)) {
            Some(i @ (0 | 1)) => look.step(Part::Name, i == 1),
            Some(2) => look = Look { sculpted: look.sculpted, ..Look::surprise(look.name) },
            Some(3) => look = Look { name: look.name, ..Look::default() },
            Some(_) => {
                self.mirror.act = match self.mirror.act {
                    Act::Stand => Act::Walk,
                    Act::Walk => Act::Fight,
                    Act::Fight => Act::Stand,
                };
                self.sfx.push(Sfx::Click);
            }
            None => {}
        }
        if look != self.player.look {
            let old = std::mem::replace(&mut self.player.look, look);
            self.sfx.push(Sfx::Click);
            self.save_wanted = true;
            self.dress_wanted |= old.sculpted != look.sculpted;
            self.dress_wanted |= Part::ALL.into_iter().any(|p| p.painted() && (old.get(p) != look.get(p) || old.tone(p) != look.tone(p)));
        }
    }

    /// Whether the button that starts a new hero's adventure was tapped.
    pub fn begin_tapped(&self, at: Vec2) -> bool {
        self.fresh && self.tab == Tab::Look && under(5).contains(at)
    }

    pub fn draw_mirror(&self, art: &Art) {
        let p = &self.player;
        let look = &p.look;
        let (s, k) = (side(), self.mirror.near);
        // The hero's side darkens a little at the foot, so that the buttons stand out.
        let (sh, ink) = (screen_height(), Color::new(0.02, 0.0, 0.05, 0.80 * k));
        art::patch(art::SOLID, [vec2(0.0, sh - 170.0), vec2(s.x, sh - 170.0), vec2(s.x, sh), vec2(0.0, sh)], [alpha(ink, 0.0), alpha(ink, 0.0), ink, ink], 0.0, 0.0);
        panel(s.x, s.y, s.w, s.h, EDGE);
        for (i, part) in Part::ALL.into_iter().enumerate() {
            let r = part_rect(i);
            let on = part == self.mirror.part;
            plate(r, if on { LIT } else { alpha(EDGE, 0.55) });
            if on {
                draw_rectangle(r.x + 3.0, r.y + 3.0, r.w - 6.0, r.h - 6.0, Color::new(0.46, 0.28, 0.10, 0.55));
            }
            let seen = art.cast.shows(p.class, part);
            let c = if on { WHITE } else if seen { DIM } else { alpha(DIM, 0.45) };
            centered_text(part.title(), r.x + r.w / 2.0, r.y + 31.0, 19.0, c);
            // A small sign that something other than the class's own look is chosen.
            if look.get(part) > 0 || look.tone(part) != 0 {
                let dot = Look::option(part, look.get(part)).1.unwrap_or(LIT);
                draw_circle(r.x + r.w - 9.0, r.y + 9.0, 4.0, dot);
            }
        }
        let r = part_rect(ART);
        let painting = look.sculpted == 0;
        plate(r, GOLD);
        centered_text(if painting { "Face: painted" } else { "Face: carved" }, r.x + r.w / 2.0, r.y + 31.0, 19.0, WHITE);

        let part = self.mirror.part;
        if is_color(part) {
            self.draw_swatches(part, art.cast.shows(p.class, part));
        } else {
            self.draw_kinds(art, part);
        }

        let name = under(0);
        button(name, "<", true);
        button(under(1), ">", true);
        let mid = s.x / 2.0;
        centered_text(look.name(), mid, name.y + 23.0, 30.0, GOLD);
        centered_text(&format!("the {}, level {}", title(p.class, p.form()), p.level), mid, name.y + 45.0, 18.0, DIM);
        button(under(2), "SURPRISE ME", true);
        button(under(3), "RESET", true);
        button(under(4), match self.mirror.act { Act::Stand => "STAND", Act::Walk => "WALK", Act::Fight => "FIGHT" }, true);
        if self.fresh {
            let r = under(5);
            glow(vec2(r.x + r.w / 2.0, r.y + r.h / 2.0), 150.0, 60.0, Color::new(1.0, 0.62, 0.20, 0.35 + 0.15 * (self.time * 4.0).sin()));
            button(r, "BEGIN", true);
        }
        if self.mirror.grip.is_none() && k > 0.9 {
            centered_text("Drag to turn", mid, name.y - 8.0, 16.0, alpha(WHITE, 0.55));
        }
    }

    fn draw_swatches(&self, part: Part, seen: bool) {
        let look = &self.player.look;
        let s = shelf();
        for i in 0..Look::count(part) {
            let r = swatch_rect(i);
            let c = vec2(r.x + r.w / 2.0, r.y + 28.0);
            let on = look.get(part) == i;
            if on {
                glow(c, 40.0, 36.0, alpha(LIT, 0.5));
            }
            draw_circle(c.x, c.y, 24.0, Color::new(0.02, 0.01, 0.04, 1.0));
            match Look::option(part, i).1 {
                Some(tint) => {
                    draw_circle(c.x, c.y, 21.0, scale(tint, 0.72));
                    draw_circle(c.x - 1.5, c.y - 2.0, 17.5, tint);
                    draw_ellipse(c.x - 6.0, c.y - 8.5, 6.5, 4.0, -30.0, alpha(mix(tint, WHITE, 0.6), 0.75));
                }
                // The class's own colours: a ring cut in two.
                None => {
                    arc(c, 13.0, 20.0, 0.3, 2.8, class_def(self.player.class).color);
                    arc(c, 13.0, 20.0, 3.45, 5.95, DIM);
                    diamond(c.x, c.y, 6.0, class_def(self.player.class).color);
                }
            }
            draw_circle_lines(c.x, c.y, 22.5, if on { 4.0 } else { 1.5 }, if on { LIT } else { alpha(EDGE, 0.8) });
        }
        let (name, base) = Look::option(part, look.get(part));
        if part.mark().is_none() {
            let rows = swatch_rect(Look::count(part) - 1);
            centered_text(name, s.x + s.w / 2.0, rows.y + rows.h + 26.0, 24.0, WHITE);
            centered_text("The colour of your spells, swings and glowing extras", s.x + s.w / 2.0, rows.y + rows.h + 52.0, 17.0, DIM);
            return;
        }
        let y = tone_rect(0).y;
        centered_text(name, s.x + s.w / 2.0, y - 14.0, 24.0, WHITE);
        let shown = base.unwrap_or(Color::new(0.52, 0.48, 0.56, 1.0));
        for i in 0..7 {
            let r = tone_rect(i);
            let t = i as f32 - 3.0;
            let c = scale(shown, if t > 0.0 { 1.0 + 0.17 * t } else { 1.0 + 0.20 * t });
            let on = look.tone(part) == i as i8 - 3;
            draw_rectangle(r.x + 3.0, r.y + 3.0, r.w - 6.0, r.h - 6.0, if on { LIT } else { alpha(EDGE, 0.8) });
            let b = if on { 6.0 } else { 4.5 };
            draw_rectangle(r.x + b, r.y + b, r.w - 2.0 * b, r.h - 2.0 * b, Color::new(c.r, c.g, c.b, 1.0));
        }
        let note = if seen {
            "Darker   -   shade   -   lighter"
        } else if look.sculpted == 0 {
            "Shows on the carved face: tap Face to switch"
        } else {
            "Nothing this hero wears now has this colour"
        };
        centered_text(note, s.x + s.w / 2.0, y + 70.0, 16.0, DIM);
    }

    fn draw_kinds(&self, art: &Art, part: Part) {
        let p = &self.player;
        for i in 0..Look::count(part) {
            let r = kind_rect(i);
            let on = p.look.get(part) == i;
            plate(r, if on { LIT } else { alpha(EDGE, 0.7) });
            if on {
                draw_rectangle(r.x + 3.0, r.y + 3.0, r.w - 6.0, r.h - 6.0, Color::new(0.46, 0.28, 0.10, 0.45));
            }
            let name = Look::option(part, i).0;
            let x = r.x + if part == Part::Build { r.w / 2.0 } else { 84.0 + (r.w - 84.0) / 2.0 };
            centered_text(name, x, r.y + r.h / 2.0 + 6.0, 19.0, if on { WHITE } else { DIM });
        }
        if part == Part::Build {
            return;
        }
        // The pictures glow as the real thing does, so they need the effect ink.
        art::flat(false);
        for i in 0..Look::count(part) {
            let r = kind_rect(i);
            picture(art, part, i, vec2(r.x + 44.0, r.y + r.h / 2.0), p.class, p.color(), self.time);
        }
        art::flat(true);
    }
}

/// The place after the last part, where the switch between painting and model sits.
const ART: usize = Part::ALL.len();

/// Whether a part is chosen from colours.
fn is_color(part: Part) -> bool {
    part.mark().is_some() || part == Part::Magic
}

/// A small live picture of an option.
fn picture(art: &Art, part: Part, i: usize, mid: Vec2, class: Class, c: Color, t: f32) {
    let none = |p: Vec2| {
        draw_circle_lines(p.x, p.y, 13.0, 2.0, alpha(DIM, 0.6));
        art::draw_line(p.x - 9.0, p.y + 9.0, p.x + 9.0, p.y - 9.0, 2.0, alpha(DIM, 0.6));
    };
    if i == 0 && part != Part::Head {
        none(mid);
        return;
    }
    let marks = |a: Vec2, b: Vec2, unit: f32| Marks { weapon: (a, b), near: true, back: mid + vec2(0.0, 8.0), turn: std::f32::consts::PI, unit };
    match part {
        Part::Head => match i {
            0 => diamond(mid.x, mid.y, 11.0, class_def(class).color),
            1 => none(mid),
            _ => {
                let mut stage = Stage::plain(&art.gpu);
                stage.hat(&art.cast, i - 2, mid, 31.0);
                stage.flush();
            }
        },
        Part::Weapon => {
            let (a, b) = (mid + vec2(-20.0, 20.0), mid + vec2(17.0, -15.0));
            let steel = Color::new(0.62, 0.64, 0.72, 1.0);
            art::draw_line(a.x, a.y, b.x, b.y, 6.0, steel);
            art::draw_line(a.x, a.y, b.x, b.y, 2.0, mix(steel, WHITE, 0.6));
            art::draw_line(a.x - 2.0, a.y - 12.0, a.x + 12.0, a.y + 2.0, 5.0, EDGE);
            adorn::weapon(i, &marks(a.lerp(b, 0.3), b, 62.0), false, c, t);
        }
        Part::Wings => {
            let m = marks(mid, mid, 30.0);
            adorn::wings(i, &m, c, WHITE, t, true);
            adorn::wings(i, &m, c, WHITE, t, false);
        }
        Part::Aura => {
            let at = mid + vec2(0.0, if i == 7 { 0.0 } else { 11.0 });
            let k = if i == 7 { 0.32 } else { 0.46 };
            adorn::aura(i, at, k, c, t, false);
            adorn::aura(i, at, k, c, t, true);
        }
        Part::Steps => {
            for n in 0..4 {
                let q = n as f32;
                let left = n % 2 == 0;
                let step = Print { pos: vec2(q * 40.0, 7.0), way: vec2(1.0, -0.35).normalize(), age: 0.1 + (3.0 - q) * 0.32 };
                adorn::print(i, mid + vec2(-26.0 + 17.0 * q, 11.0 - 7.0 * q + if left { 5.0 } else { -5.0 }), &step, 0.85, c, t);
            }
        }
        _ => {
            let mut stage = Stage::plain(&art.gpu);
            adorn::friend(&mut stage, &art.cast, i, mid + vec2(0.0, 3.0), 1.05, c, t, vec2(0.25, 0.06));
        }
    }
}

/// The hint about dressing up, shown on the gear page.
pub fn hint(at: Vec2) {
    shadow_text("Colors, headgear, wings and more are under LOOK", at.x, at.y, 16.0, DIM);
}
