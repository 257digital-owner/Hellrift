//! Heroes and monsters, built from shapes. All designs are original.
//!
//! Figures are drawn in their own units with the feet at (0, 0) and up as
//! negative y, then mirrored to face left or right.

use macroquad::prelude::*;

use crate::art::{alpha, glow, hash, mix, rgb, scale, unit};
use crate::player::{class_def, Class};

const INK: Color = Color::new(0.07, 0.03, 0.09, 1.0);
const SKIN: Color = Color::new(0.90, 0.66, 0.50, 1.0);
const STEEL: Color = Color::new(0.76, 0.80, 0.90, 1.0);
const GILT: Color = Color::new(1.00, 0.78, 0.25, 1.0);
const BONE: Color = Color::new(0.92, 0.88, 0.74, 1.0);
const LEATHER: Color = Color::new(0.45, 0.27, 0.15, 1.0);

/// How a figure is standing this frame.
#[derive(Clone, Copy)]
pub struct Pose {
    /// Direction faced, in world units.
    pub look: Vec2,
    /// Walk-cycle angle.
    pub walk: f32,
    pub moving: bool,
    /// Attack progress from 0 to 1, or 0 when not attacking.
    pub swing: f32,
    /// Which hit of the combo is playing, 0 to 2.
    pub step: u8,
    pub time: f32,
}

struct Brush {
    feet: Vec2,
    s: f32,
    flip: f32,
    tint: [f32; 3],
    flash: f32,
}

impl Brush {
    fn new(feet: Vec2, s: f32, look: Vec2, light: [f32; 3], flash: f32) -> Self {
        let flip = if look.x < -0.05 { -1.0 } else { 1.0 };
        let tint = light.map(|l| (l * 0.62 + 0.48).clamp(0.72, 1.28));
        Self { feet, s, flip, tint, flash }
    }
    fn c(&self, c: Color) -> Color {
        let lit = Color::new(
            (c.r * self.tint[0]).min(1.0),
            (c.g * self.tint[1]).min(1.0),
            (c.b * self.tint[2]).min(1.0),
            c.a,
        );
        mix(lit, alpha(WHITE, c.a), self.flash)
    }
    fn p(&self, x: f32, y: f32) -> Vec2 {
        self.feet + vec2(x * self.flip, y) * self.s
    }
    fn oval(&self, x: f32, y: f32, rx: f32, ry: f32, c: Color) {
        let p = self.p(x, y);
        draw_ellipse(p.x, p.y, rx * self.s, ry * self.s, 0.0, self.c(c));
    }
    /// A rounded body part with an ink outline and a highlight.
    fn ball(&self, x: f32, y: f32, rx: f32, ry: f32, c: Color) {
        self.oval(x, y, rx + 1.6, ry + 1.6, INK);
        self.oval(x, y, rx, ry, scale(c, 0.78));
        self.oval(x - rx * 0.12, y - ry * 0.14, rx * 0.80, ry * 0.78, c);
        self.oval(x - rx * 0.32, y - ry * 0.40, rx * 0.34, ry * 0.28, scale(c, 1.32));
    }
    fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: Color) {
        let (a, b) = (self.p(a.0, a.1), self.p(b.0, b.1));
        draw_line(a.x, a.y, b.x, b.y, w * self.s, self.c(c));
    }
    fn limb(&self, a: (f32, f32), b: (f32, f32), w: f32, c: Color) {
        self.line(a, b, w + 3.0, INK);
        self.oval(a.0, a.1, w / 2.0 + 1.5, w / 2.0 + 1.5, INK);
        self.oval(b.0, b.1, w / 2.0 + 1.5, w / 2.0 + 1.5, INK);
        self.line(a, b, w, c);
        self.oval(a.0, a.1, w / 2.0, w / 2.0, c);
        self.oval(b.0, b.1, w / 2.0, w / 2.0, c);
    }
    /// A filled outline. The first point must be able to "see" all the others.
    fn shape(&self, pts: &[(f32, f32)], c: Color) {
        let first = self.p(pts[0].0, pts[0].1);
        for pair in pts[1..].windows(2) {
            let (a, b) = (self.p(pair[0].0, pair[0].1), self.p(pair[1].0, pair[1].1));
            draw_triangle(first, a, b, self.c(c));
        }
        for i in 0..pts.len() {
            self.line(pts[i], pts[(i + 1) % pts.len()], 1.6, INK);
        }
    }
    fn tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Color) {
        draw_triangle(self.p(a.0, a.1), self.p(b.0, b.1), self.p(c.0, c.1), self.c(col));
    }
    fn shine(&self, x: f32, y: f32, r: f32, c: Color) {
        glow(self.p(x, y), r * self.s, r * self.s, c);
    }
    fn eye(&self, x: f32, y: f32, r: f32, c: Color) {
        self.shine(x, y, r * 3.6, alpha(c, 0.55));
        self.oval(x, y, r, r, c);
        self.oval(x, y, r * 0.45, r * 0.45, mix(c, WHITE, 0.7));
    }
}

pub fn shadow(at: Vec2, rx: f32, ry: f32) {
    draw_ellipse(at.x, at.y, rx * 1.25, ry * 1.25, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
    draw_ellipse(at.x, at.y, rx, ry, 0.0, Color::new(0.0, 0.0, 0.0, 0.45));
}

// ---------------------------------------------------------------- heroes

/// Draws one of the six heroes with its feet at `feet`.
pub fn hero(class: Class, feet: Vec2, s: f32, light: [f32; 3], pose: Pose) {
    let b = Brush::new(feet, s, pose.look, light, 0.0);
    let back = pose.look.y < -0.72;
    let bob = if pose.moving { -(pose.walk.sin().abs()) * 2.4 } else { (pose.time * 2.4).sin() * 0.9 };
    let stride = if pose.moving { pose.walk.sin() * 8.0 } else { 0.0 };
    let lift = if pose.moving { pose.walk.cos() * 4.0 } else { 0.0 };
    let color = class_def(class).color;
    // Weapon angle: raised at rest, sweeping down and forward when attacking.
    // Forehand down, backhand up, then an overhead finisher.
    let a = match (pose.swing > 0.0, pose.step) {
        (false, _) => -1.15,
        (true, 0) => -2.3 + 3.0 * pose.swing,
        (true, 1) => 0.9 - 3.0 * pose.swing,
        (true, _) => -3.4 + 4.6 * pose.swing,
    };
    let (dx, dy) = (a.cos(), a.sin());
    let aim = (pose.look.y * 0.82).atan2(pose.look.x.abs());
    let (ax, ay) = (aim.cos(), aim.sin());
    let hand = (15.0, -33.0 + bob);
    let thrust = (pose.swing * std::f32::consts::PI).sin();

    let cape = |c: Color| {
        let sway = if pose.moving { pose.walk.sin() * 3.0 - 5.0 } else { (pose.time * 1.7).sin() * 1.5 };
        b.shape(
            &[(-9.0, -48.0 + bob), (11.0, -48.0 + bob), (15.0 + sway * 0.4, -8.0), (sway, -12.0), (-17.0 + sway, -5.0)],
            c,
        );
    };
    let legs = |cloth: Color, boot: Color| {
        b.limb((-6.0, -24.0), (-8.0 + stride, -3.0 - lift.max(0.0)), 8.0, cloth);
        b.limb((6.0, -24.0), (8.0 - stride, -3.0 - (-lift).max(0.0)), 8.0, cloth);
        b.ball(-7.0 + stride, -3.0 - lift.max(0.0), 6.0, 4.0, boot);
        b.ball(9.0 - stride, -3.0 - (-lift).max(0.0), 6.0, 4.0, boot);
    };
    let torso = |c: Color| {
        b.shape(&[(-11.0, -23.0), (11.0, -23.0), (15.0, -47.0 + bob), (-15.0, -47.0 + bob)], c);
        b.tri((-11.0, -26.0), (-15.0, -46.0 + bob), (-4.0, -45.0 + bob), scale(c, 1.28));
        b.tri((11.0, -24.0), (14.0, -45.0 + bob), (4.0, -26.0), scale(c, 0.70));
    };
    let head_y = -57.0 + bob;

    match class {
        Class::Barbarian => {
            if !back {
                cape(rgb(0.36, 0.20, 0.12));
            }
            legs(rgb(0.45, 0.28, 0.18), rgb(0.24, 0.15, 0.10));
            torso(rgb(0.86, 0.58, 0.40));
            b.line((-9.0, -44.0 + bob), (7.0, -29.0 + bob), 3.0, color);
            b.line((-11.0, -37.0 + bob), (-1.0, -28.0 + bob), 2.5, color);
            b.shape(&[(-12.0, -25.0), (12.0, -25.0), (14.0, -13.0), (0.0, -10.0), (-14.0, -13.0)], scale(color, 0.82));
            b.line((-12.0, -25.0), (12.0, -25.0), 5.0, LEATHER);
            b.oval(0.0, -25.0, 3.5, 3.5, GILT);
            if back {
                cape(rgb(0.36, 0.20, 0.12));
            }
            b.ball(0.0, head_y, 9.0, 10.0, SKIN);
            b.ball(-2.0, head_y - 6.0, 10.0, 6.0, rgb(0.62, 0.22, 0.08));
            b.limb((-8.0, head_y - 4.0), (-12.0, head_y + 14.0), 5.0, rgb(0.62, 0.22, 0.08));
            if !back {
                b.shape(&[(-4.0, head_y + 4.0), (9.0, head_y + 3.0), (5.0, head_y + 15.0), (0.0, head_y + 13.0)], rgb(0.55, 0.20, 0.08));
                b.eye(3.5, head_y - 1.0, 1.4, rgb(0.25, 0.10, 0.05));
            }
            for side in [-1.0f32, 1.0] {
                b.ball(side * 14.0, -46.0 + bob, 8.0, 6.0, rgb(0.55, 0.40, 0.26));
                for k in 0..3 {
                    let x = side * (10.0 + k as f32 * 4.5);
                    b.tri((x - 2.5, -46.0 + bob), (x + 2.5, -46.0 + bob), (x + side * 3.0, -38.0 + bob), rgb(0.66, 0.50, 0.32));
                }
            }
            // Double-bladed axe.
            let tip = (hand.0 + dx * 30.0, hand.1 + dy * 30.0);
            b.limb((hand.0 - dx * 10.0, hand.1 - dy * 10.0), tip, 4.0, LEATHER);
            let (nx, ny) = (-dy, dx);
            for side in [-1.0f32, 1.0] {
                let at = |along: f32, out: f32| (tip.0 + dx * along + nx * out * side, tip.1 + dy * along + ny * out * side);
                b.shape(&[at(-4.0, 0.0), at(-13.0, 13.0), at(-4.0, 17.0), at(7.0, 14.0), at(4.0, 0.0)], STEEL);
                b.line(at(-13.0, 13.0), at(7.0, 14.0), 2.0, WHITE);
            }
            b.limb((12.0, -43.0 + bob), hand, 8.0, SKIN);
            b.ball(hand.0, hand.1, 4.5, 4.5, LEATHER);
        }
        Class::Wizard => {
            let robe = rgb(0.18, 0.38, 0.92);
            b.ball(-7.0 + stride * 0.5, -2.0, 6.0, 3.5, rgb(0.20, 0.12, 0.30));
            b.ball(8.0 - stride * 0.5, -2.0, 6.0, 3.5, rgb(0.20, 0.12, 0.30));
            b.shape(&[(0.0, -48.0 + bob), (12.0, -45.0 + bob), (19.0 + stride * 0.3, -4.0), (-19.0 + stride * 0.3, -4.0), (-12.0, -45.0 + bob)], robe);
            b.tri((0.0, -46.0 + bob), (-18.0, -6.0), (-7.0, -6.0), scale(robe, 1.35));
            b.tri((3.0, -46.0 + bob), (18.0, -6.0), (8.0, -6.0), scale(robe, 0.62));
            b.line((-18.0, -7.0), (18.0, -7.0), 3.0, GILT);
            b.line((0.0, -44.0 + bob), (1.0, -8.0), 2.5, GILT);
            b.line((-11.0, -27.0 + bob), (11.0, -27.0 + bob), 4.0, rgb(0.62, 0.25, 0.85));
            b.ball(0.0, head_y, 8.5, 9.0, SKIN);
            if !back {
                b.shape(&[(-5.0, head_y + 2.0), (10.0, head_y + 2.0), (6.0, head_y + 22.0), (1.0, head_y + 17.0)], rgb(0.93, 0.93, 0.98));
                b.eye(3.5, head_y - 1.0, 1.4, rgb(0.20, 0.80, 1.0));
            }
            b.ball(0.0, head_y - 7.0, 18.0, 4.5, scale(robe, 0.85));
            let tail = (pose.time * 2.0).sin() * 2.0;
            b.shape(&[(-10.0, head_y - 9.0), (10.0, head_y - 9.0), (3.0, head_y - 24.0), (-13.0 + tail, head_y - 34.0), (-5.0, head_y - 22.0)], robe);
            b.line((-10.0, head_y - 11.0), (10.0, head_y - 11.0), 3.0, GILT);
            let top = (21.0 + thrust * 7.0, -68.0 + bob + thrust * 6.0);
            b.limb((16.0, -2.0), top, 3.5, rgb(0.55, 0.36, 0.18));
            b.limb((11.0, -42.0 + bob), (18.0, -32.0 + bob), 7.0, robe);
            b.ball(18.0, -32.0 + bob, 3.8, 3.8, SKIN);
            b.shine(top.0, top.1 - 5.0, 22.0 + thrust * 16.0, Color::new(0.35, 0.80, 1.0, 0.75));
            b.ball(top.0, top.1 - 5.0, 5.5, 5.5, rgb(0.55, 0.92, 1.0));
        }
        Class::Monk => {
            let saffron = rgb(1.0, 0.64, 0.10);
            legs(rgb(0.58, 0.14, 0.10), rgb(0.35, 0.22, 0.14));
            torso(saffron);
            b.line((-12.0, -44.0 + bob), (10.0, -26.0), 6.0, rgb(0.75, 0.12, 0.10));
            b.shape(&[(-12.0, -25.0), (12.0, -25.0), (15.0, -10.0), (-15.0, -10.0)], scale(saffron, 0.84));
            b.line((-12.0, -25.0), (12.0, -25.0), 5.0, rgb(0.75, 0.12, 0.10));
            b.ball(0.0, head_y, 9.5, 10.0, SKIN);
            if !back {
                b.eye(3.5, head_y, 1.3, rgb(0.20, 0.10, 0.05));
                b.line((-2.0, head_y - 5.0), (8.0, head_y - 4.0), 1.8, rgb(0.30, 0.16, 0.08));
                b.oval(3.0, head_y - 7.0, 1.5, 1.5, rgb(0.85, 0.15, 0.10));
            }
            let lead = (15.0 + thrust * 20.0, -36.0 + bob - thrust * 3.0);
            let rear = (-15.0, -30.0 + bob);
            b.limb((-12.0, -43.0 + bob), rear, 7.0, SKIN);
            b.limb((12.0, -43.0 + bob), lead, 7.0, SKIN);
            for fist in [rear, lead] {
                b.shine(fist.0, fist.1, 15.0, Color::new(1.0, 0.85, 0.30, 0.65));
                b.ball(fist.0, fist.1, 4.8, 4.8, rgb(1.0, 0.86, 0.45));
            }
        }
        Class::Necromancer => {
            let robe = rgb(0.13, 0.27, 0.22);
            let ghost = rgb(0.40, 1.0, 0.55);
            b.shine(0.0, -10.0, 36.0, Color::new(0.20, 1.0, 0.45, 0.22));
            b.shape(&[(0.0, -48.0 + bob), (13.0, -45.0 + bob), (18.0, -2.0), (10.0, -7.0), (3.0, 0.0), (-4.0, -7.0), (-11.0, -1.0), (-19.0, -4.0), (-13.0, -45.0 + bob)], robe);
            b.tri((0.0, -46.0 + bob), (-17.0, -6.0), (-8.0, -8.0), scale(robe, 1.45));
            b.line((-2.0, -44.0 + bob), (-4.0, -8.0), 2.0, ghost);
            b.line((4.0, -44.0 + bob), (6.0, -8.0), 2.0, ghost);
            b.line((-11.0, -27.0 + bob), (11.0, -27.0 + bob), 4.0, LEATHER);
            b.ball(0.0, -27.0 + bob, 4.0, 4.5, BONE);
            for side in [-1.0f32, 1.0] {
                b.ball(side * 13.0, -46.0 + bob, 6.0, 5.0, BONE);
                b.tri((side * 11.0, -50.0 + bob), (side * 17.0, -48.0 + bob), (side * 18.0, -59.0 + bob), BONE);
            }
            b.shape(&[(0.0, head_y - 17.0), (11.0, head_y - 7.0), (11.0, head_y + 9.0), (-11.0, head_y + 9.0), (-12.0, head_y - 6.0)], scale(robe, 1.2));
            if !back {
                b.oval(2.0, head_y + 1.0, 7.0, 8.0, INK);
                b.eye(0.0, head_y, 1.5, ghost);
                b.eye(5.5, head_y, 1.5, ghost);
            }
            let top = (20.0 + thrust * 8.0, -66.0 + bob + thrust * 5.0);
            b.limb((17.0, -1.0), top, 3.5, scale(BONE, 0.72));
            b.limb((11.0, -42.0 + bob), (18.0, -31.0 + bob), 7.0, robe);
            b.ball(18.0, -31.0 + bob, 3.6, 3.6, scale(BONE, 0.9));
            b.shine(top.0, top.1 - 7.0, 24.0 + thrust * 16.0, Color::new(0.25, 1.0, 0.45, 0.70));
            b.ball(top.0, top.1 - 6.0, 6.5, 6.0, BONE);
            b.oval(top.0 - 2.4, top.1 - 7.0, 1.8, 2.0, INK);
            b.oval(top.0 + 2.4, top.1 - 7.0, 1.8, 2.0, INK);
            let lick = (pose.time * 10.0).sin() * 3.0;
            b.tri((top.0 - 5.0, top.1 - 11.0), (top.0 + 5.0, top.1 - 11.0), (top.0 + lick, top.1 - 24.0), alpha(ghost, 0.85));
        }
        Class::DemonHunter => {
            let cloak = rgb(0.46, 0.14, 0.66);
            if !back {
                cape(cloak);
            }
            legs(rgb(0.24, 0.18, 0.30), rgb(0.16, 0.10, 0.18));
            torso(rgb(0.34, 0.24, 0.40));
            b.line((-11.0, -45.0 + bob), (10.0, -28.0), 3.5, LEATHER);
            b.line((11.0, -45.0 + bob), (-10.0, -28.0), 3.5, LEATHER);
            b.line((-11.0, -25.0), (11.0, -25.0), 5.0, LEATHER);
            b.oval(0.0, -25.0, 3.0, 3.0, STEEL);
            if back {
                cape(cloak);
            }
            b.shape(&[(1.0, head_y - 16.0), (11.0, head_y - 5.0), (10.0, head_y + 9.0), (-10.0, head_y + 9.0), (-15.0, head_y - 3.0)], cloak);
            if !back {
                b.oval(3.0, head_y + 1.0, 6.5, 7.0, SKIN);
                b.tri((-4.0, head_y + 2.0), (10.0, head_y + 2.0), (3.0, head_y + 10.0), rgb(0.20, 0.08, 0.26));
                b.eye(1.0, head_y - 1.0, 1.4, rgb(1.0, 0.45, 0.95));
                b.eye(6.0, head_y - 1.0, 1.4, rgb(1.0, 0.45, 0.95));
            }
            // Crossbow held toward the target.
            let grip = (12.0, -34.0 + bob);
            let at = |along: f32, out: f32| (grip.0 + ax * along - ay * out, grip.1 + ay * along + ax * out);
            b.limb(at(-6.0, 0.0), at(20.0, 0.0), 5.0, LEATHER);
            b.limb(at(12.0, -14.0), at(19.0, 0.0), 3.0, STEEL);
            b.limb(at(19.0, 0.0), at(12.0, 14.0), 3.0, STEEL);
            b.line(at(12.0, -14.0), at(4.0, 0.0), 1.2, WHITE);
            b.line(at(4.0, 0.0), at(12.0, 14.0), 1.2, WHITE);
            b.line(at(4.0, 0.0), at(25.0, 0.0), 2.0, rgb(0.90, 0.60, 1.0));
            b.shine(at(25.0, 0.0).0, at(25.0, 0.0).1, 10.0 + thrust * 14.0, Color::new(0.85, 0.40, 1.0, 0.70));
            b.limb((10.0, -43.0 + bob), grip, 7.0, rgb(0.34, 0.24, 0.40));
            b.ball(grip.0, grip.1, 4.0, 4.0, LEATHER);
        }
        Class::Crusader => {
            if !back {
                cape(rgb(0.78, 0.10, 0.12));
            }
            legs(scale(STEEL, 0.72), scale(STEEL, 0.55));
            torso(STEEL);
            b.shape(&[(-7.0, -45.0 + bob), (7.0, -45.0 + bob), (9.0, -12.0), (0.0, -8.0), (-9.0, -12.0)], rgb(0.96, 0.88, 0.58));
            b.line((-11.0, -26.0), (11.0, -26.0), 4.0, LEATHER);
            b.oval(0.0, -36.0 + bob, 4.0, 4.0, GILT);
            if back {
                cape(rgb(0.78, 0.10, 0.12));
            }
            for side in [-1.0f32, 1.0] {
                b.ball(side * 15.0, -45.0 + bob, 8.5, 7.0, STEEL);
                b.line((side * 15.0 - 7.0, -41.0 + bob), (side * 15.0 + 7.0, -41.0 + bob), 2.0, GILT);
            }
            b.shape(&[(-9.0, head_y + 9.0), (-10.0, head_y - 6.0), (-4.0, head_y - 12.0), (5.0, head_y - 12.0), (11.0, head_y - 6.0), (10.0, head_y + 9.0)], scale(STEEL, 1.08));
            b.line((0.0, head_y - 12.0), (-2.0, head_y - 21.0), 4.0, rgb(0.85, 0.12, 0.14));
            b.line((-9.0, head_y - 7.0), (10.0, head_y - 7.0), 2.0, GILT);
            if !back {
                b.line((-2.0, head_y - 1.0), (10.0, head_y - 1.0), 3.0, INK);
                b.eye(5.0, head_y - 1.0, 1.1, rgb(1.0, 0.85, 0.35));
            }
            // Flail.
            let tip = (hand.0 + dx * 16.0, hand.1 + dy * 16.0);
            b.limb((hand.0 - dx * 6.0, hand.1 - dy * 6.0), tip, 4.0, LEATHER);
            let whirl = a + 0.9;
            let end = (tip.0 + whirl.cos() * 19.0, tip.1 + whirl.sin() * 19.0);
            for k in 1..4 {
                let f = k as f32 / 4.0;
                b.oval(tip.0 + (end.0 - tip.0) * f, tip.1 + (end.1 - tip.1) * f, 2.2, 2.2, STEEL);
            }
            for k in 0..8 {
                let q = k as f32 * std::f32::consts::FRAC_PI_4;
                b.tri((end.0 + (q - 0.4).cos() * 5.0, end.1 + (q - 0.4).sin() * 5.0), (end.0 + (q + 0.4).cos() * 5.0, end.1 + (q + 0.4).sin() * 5.0), (end.0 + q.cos() * 11.0, end.1 + q.sin() * 11.0), STEEL);
            }
            b.ball(end.0, end.1, 6.0, 6.0, scale(STEEL, 0.8));
            b.limb((12.0, -43.0 + bob), hand, 8.0, STEEL);
            b.ball(hand.0, hand.1, 4.5, 4.5, scale(STEEL, 0.6));
            // Shield.
            let y = bob;
            b.shape(&[(-17.0, -48.0 + y), (-5.0, -43.0 + y), (-7.0, -24.0 + y), (-17.0, -10.0 + y), (-27.0, -24.0 + y), (-29.0, -43.0 + y)], GILT);
            b.shape(&[(-17.0, -44.0 + y), (-8.0, -40.0 + y), (-10.0, -25.0 + y), (-17.0, -15.0 + y), (-24.0, -25.0 + y), (-26.0, -40.0 + y)], rgb(0.72, 0.12, 0.14));
            b.ball(-17.0, -31.0 + y, 4.5, 4.5, GILT);
        }
    }
}

// ---------------------------------------------------------------- monsters

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Foe {
    Imp,
    Ghoul,
    Skeleton,
    Brute,
    Guardian,
}

impl Foe {
    /// Trash monsters take their look from their walking speed, which never changes.
    pub fn of(boss: bool, elite: bool, speed: f32) -> Foe {
        if boss {
            Foe::Guardian
        } else if elite {
            Foe::Brute
        } else {
            match hash(speed.to_bits() as i32, 3) % 3 {
                0 => Foe::Imp,
                1 => Foe::Ghoul,
                _ => Foe::Skeleton,
            }
        }
    }
    /// Height in screen pixels for a monster of the given collision radius.
    pub fn height(self, radius: f32) -> f32 {
        match self {
            Foe::Imp | Foe::Ghoul => radius * 2.8,
            Foe::Skeleton => radius * 3.2,
            Foe::Brute => radius * 3.2,
            Foe::Guardian => radius * 3.5,
        }
    }
    fn design_radius(self) -> f32 {
        match self {
            Foe::Brute => 28.0,
            Foe::Guardian => 46.0,
            _ => 20.0,
        }
    }
}

/// Draws a monster with its feet at `feet`. `flash` whitens it when hit.
pub fn monster(kind: Foe, feet: Vec2, radius: f32, light: [f32; 3], flash: f32, pose: Pose) {
    let b = Brush::new(feet, radius / kind.design_radius(), pose.look, light, flash);
    let step = pose.walk.sin() * if pose.moving { 6.0 } else { 0.0 };
    let bob = -(pose.walk.cos().abs()) * if pose.moving { 2.0 } else { 0.0 };
    let lunge = (pose.swing * std::f32::consts::PI).sin();
    match kind {
        Foe::Imp => {
            let hide = rgb(0.86, 0.18, 0.12);
            let dark = scale(hide, 0.62);
            let wag = (pose.time * 6.0 + pose.walk).sin() * 4.0;
            b.line((-8.0, -15.0), (-19.0, -12.0 + wag), 3.5, dark);
            b.line((-19.0, -12.0 + wag), (-24.0, -24.0 + wag), 2.5, dark);
            b.tri((-28.0, -22.0 + wag), (-20.0, -23.0 + wag), (-25.0, -32.0 + wag), dark);
            b.limb((-5.0, -15.0), (-10.0 + step, -2.0), 6.0, dark);
            b.limb((5.0, -15.0), (9.0 - step, -2.0), 6.0, dark);
            b.limb((-7.0, -28.0 + bob), (-14.0, -14.0 + bob), 5.0, dark);
            b.ball(0.0, -23.0 + bob, 11.0, 12.0, hide);
            b.oval(2.0, -20.0 + bob, 6.0, 7.0, rgb(1.0, 0.52, 0.28));
            for side in [-1.0f32, 1.0] {
                b.shape(&[(side * 8.0, -44.0 + bob), (side * 22.0, -50.0 + bob), (side * 9.0, -36.0 + bob)], hide);
                b.shape(&[(side * 3.0, -47.0 + bob), (side * 8.0, -46.0 + bob), (side * 12.0, -58.0 + bob)], BONE);
            }
            b.ball(2.0, -39.0 + bob, 11.0, 9.5, hide);
            b.eye(0.0, -41.0 + bob, 2.1, rgb(1.0, 0.92, 0.15));
            b.eye(8.0, -41.0 + bob, 2.1, rgb(1.0, 0.92, 0.15));
            b.line((-1.0, -34.0 + bob), (10.0, -34.0 + bob), 3.0, INK);
            b.tri((1.0, -35.0 + bob), (4.0, -35.0 + bob), (2.5, -31.0 + bob), WHITE);
            b.tri((6.0, -35.0 + bob), (9.0, -35.0 + bob), (7.5, -31.0 + bob), WHITE);
            let claw = (15.0 + lunge * 9.0, -23.0 + bob - lunge * 5.0);
            b.limb((8.0, -29.0 + bob), claw, 5.0, hide);
            for k in -1..=1 {
                b.line(claw, (claw.0 + 7.0, claw.1 + k as f32 * 4.0), 1.8, BONE);
            }
        }
        Foe::Ghoul => {
            let hide = rgb(0.44, 0.68, 0.30);
            let dark = scale(hide, 0.62);
            b.limb((-5.0, -18.0), (-9.0 + step, -2.0), 6.0, dark);
            b.limb((5.0, -18.0), (8.0 - step, -2.0), 6.0, dark);
            b.limb((-7.0, -34.0 + bob), (-17.0 - step * 0.4, -5.0), 5.5, dark);
            b.ball(-2.0, -29.0 + bob, 11.0, 14.0, hide);
            for k in 0..3 {
                let y = -40.0 + k as f32 * 8.0 + bob;
                b.tri((-9.0, y), (-9.0, y + 6.0), (-18.0, y - 2.0), BONE);
            }
            b.shape(&[(-9.0, -21.0), (9.0, -21.0), (10.0, -9.0), (3.0, -14.0), (-3.0, -7.0), (-10.0, -11.0)], rgb(0.42, 0.28, 0.40));
            b.line((-4.0, -34.0 + bob), (5.0, -31.0 + bob), 1.5, dark);
            b.line((-4.0, -29.0 + bob), (5.0, -26.0 + bob), 1.5, dark);
            b.ball(6.0, -44.0 + bob, 9.0, 8.5, hide);
            b.eye(6.0, -46.0 + bob, 1.9, rgb(1.0, 0.45, 0.08));
            b.eye(12.0, -46.0 + bob, 1.9, rgb(1.0, 0.45, 0.08));
            b.oval(10.0, -39.0 + bob, 4.0, 3.0 + lunge * 2.0, INK);
            let claw = (19.0 + lunge * 9.0, -12.0 + bob - lunge * 14.0);
            b.limb((6.0, -34.0 + bob), claw, 5.5, hide);
            for k in -1..=1 {
                b.line(claw, (claw.0 + 7.0, claw.1 + 4.0 + k as f32 * 4.0), 2.0, BONE);
            }
        }
        Foe::Skeleton => {
            let bone = BONE;
            b.limb((-4.0, -20.0), (-8.0 + step, -2.0), 3.5, bone);
            b.limb((4.0, -20.0), (7.0 - step, -2.0), 3.5, bone);
            b.shape(&[(-7.0, -23.0), (7.0, -23.0), (4.0, -17.0), (-4.0, -17.0)], scale(bone, 0.8));
            b.limb((-8.0, -39.0 + bob), (-14.0, -22.0 + bob), 3.0, scale(bone, 0.8));
            b.line((0.0, -22.0), (0.0, -41.0 + bob), 3.5, bone);
            for k in 0..4 {
                let y = -38.0 + k as f32 * 4.6 + bob;
                let w = 10.0 - k as f32 * 1.2;
                b.line((-w, y + 2.0), (0.0, y), 2.6, bone);
                b.line((0.0, y), (w, y + 2.0), 2.6, bone);
            }
            b.ball(1.0, -50.0 + bob, 9.0, 9.0, bone);
            b.shape(&[(-3.0, -45.0 + bob), (9.0, -45.0 + bob), (7.0, -39.0 + bob), (-1.0, -39.0 + bob)], scale(bone, 0.86));
            b.oval(0.0, -50.0 + bob, 2.8, 3.0, INK);
            b.oval(7.0, -50.0 + bob, 2.8, 3.0, INK);
            b.eye(0.0, -50.0 + bob, 1.2, rgb(1.0, 0.20, 0.15));
            b.eye(7.0, -50.0 + bob, 1.2, rgb(1.0, 0.20, 0.15));
            b.line((0.0, -42.0 + bob), (7.0, -42.0 + bob), 1.4, INK);
            let a = -1.1 + lunge * 1.7;
            let hand = (14.0, -28.0 + bob);
            let tip = (hand.0 + a.cos() * 27.0, hand.1 + a.sin() * 27.0);
            b.limb(hand, tip, 4.0, rgb(0.66, 0.50, 0.42));
            b.line(hand, tip, 1.2, rgb(0.92, 0.86, 0.82));
            b.line((hand.0 + a.sin() * 6.0, hand.1 - a.cos() * 6.0), (hand.0 - a.sin() * 6.0, hand.1 + a.cos() * 6.0), 3.0, LEATHER);
            b.limb((7.0, -39.0 + bob), hand, 3.0, bone);
        }
        Foe::Brute => {
            let hide = rgb(0.90, 0.44, 0.10);
            let iron = rgb(0.38, 0.36, 0.44);
            b.limb((-11.0, -26.0), (-15.0 + step, -4.0), 13.0, scale(hide, 0.62));
            b.limb((11.0, -26.0), (15.0 - step, -4.0), 13.0, scale(hide, 0.62));
            b.ball(-15.0 + step, -4.0, 9.0, 6.0, iron);
            b.ball(15.0 - step, -4.0, 9.0, 6.0, iron);
            b.limb((-20.0, -52.0 + bob), (-30.0, -26.0 + bob), 11.0, scale(hide, 0.8));
            b.ball(-30.0, -25.0 + bob, 8.0, 8.0, scale(hide, 0.8));
            b.ball(0.0, -43.0 + bob, 23.0, 22.0, hide);
            b.oval(3.0, -37.0 + bob, 13.0, 13.0, rgb(1.0, 0.64, 0.30));
            b.line((-19.0, -55.0 + bob), (16.0, -28.0 + bob), 5.0, LEATHER);
            b.line((-19.0, -26.0), (19.0, -26.0), 8.0, LEATHER);
            b.ball(2.0, -25.0, 5.5, 6.0, BONE);
            b.oval(0.0, -26.0, 1.6, 1.8, INK);
            b.oval(4.5, -26.0, 1.6, 1.8, INK);
            for side in [-1.0f32, 1.0] {
                b.ball(side * 21.0, -58.0 + bob, 12.0, 10.0, iron);
                for k in -1..=1 {
                    let x = side * 21.0 + k as f32 * 7.0;
                    b.shape(&[(x - 3.0, -65.0 + bob), (x + 3.0, -65.0 + bob), (x + side * 3.0, -78.0 + bob)], STEEL);
                }
            }
            b.ball(4.0, -68.0 + bob, 13.0, 11.0, hide);
            for side in [-1.0f32, 1.0] {
                b.shape(&[(4.0 + side * 8.0, -76.0 + bob), (4.0 + side * 12.0, -69.0 + bob), (4.0 + side * 25.0, -84.0 + bob), (4.0 + side * 18.0, -80.0 + bob)], BONE);
                b.shape(&[(5.0 + side * 6.0, -60.0 + bob), (5.0 + side * 10.0, -61.0 + bob), (5.0 + side * 9.0, -71.0 + bob)], WHITE);
            }
            b.eye(2.0, -70.0 + bob, 2.4, rgb(1.0, 0.95, 0.20));
            b.eye(11.0, -70.0 + bob, 2.4, rgb(1.0, 0.95, 0.20));
            let a = -1.4 + lunge * 2.0;
            let hand = (30.0, -38.0 + bob);
            let (dx, dy) = (a.cos(), a.sin());
            let at = |along: f32, out: f32| (hand.0 + dx * along - dy * out, hand.1 + dy * along + dx * out);
            b.limb(at(-8.0, 0.0), at(22.0, 0.0), 6.0, LEATHER);
            b.shape(&[at(16.0, -3.0), at(44.0, -6.0), at(48.0, 14.0), at(34.0, 19.0), at(18.0, 12.0)], STEEL);
            b.line(at(44.0, -6.0), at(48.0, 14.0), 2.0, WHITE);
            b.limb((20.0, -52.0 + bob), hand, 12.0, hide);
            b.ball(hand.0, hand.1, 8.0, 8.0, iron);
        }
        Foe::Guardian => {
            let hide = rgb(0.46, 0.07, 0.42);
            let wing = rgb(0.30, 0.02, 0.22);
            let magma = rgb(1.0, 0.56, 0.08);
            let flap = (pose.time * 3.4).sin();
            for side in [-1.0f32, 1.0] {
                let root = (side * 18.0, -108.0 + bob);
                let elbow = (side * 74.0, -164.0 - flap * 15.0);
                let tip = (side * 124.0, -124.0 - flap * 30.0);
                let low = [(side * 104.0, -74.0 - flap * 20.0), (side * 78.0, -62.0 - flap * 10.0), (side * 52.0, -48.0), (side * 22.0, -66.0)];
                let edge = [elbow, tip, low[0], low[1], low[2], low[3]];
                for pair in edge.windows(2) {
                    b.tri(root, pair[0], pair[1], wing);
                }
                for pair in edge.windows(2) {
                    b.line(pair[0], pair[1], 2.5, INK);
                }
                b.limb(root, elbow, 7.0, scale(hide, 1.25));
                b.limb(elbow, tip, 4.0, scale(hide, 1.25));
                b.line(elbow, low[0], 3.0, scale(hide, 1.1));
                b.line(elbow, low[1], 3.0, scale(hide, 1.1));
                b.tri((elbow.0 - 4.0, elbow.1), (elbow.0 + 4.0, elbow.1), (elbow.0 + side * 5.0, elbow.1 - 17.0), BONE);
            }
            for side in [-1.0f32, 1.0] {
                let foot = side * 24.0 + side * step;
                b.limb((side * 14.0, -50.0), (side * 30.0, -30.0), 20.0, scale(hide, 0.75));
                b.limb((side * 30.0, -30.0), (foot, -6.0), 13.0, scale(hide, 0.62));
                b.shape(&[(foot - 10.0, 0.0), (foot + 12.0, 0.0), (foot + 5.0, -12.0), (foot - 5.0, -12.0)], rgb(0.16, 0.12, 0.16));
            }
            b.ball(0.0, -80.0 + bob, 34.0, 36.0, hide);
            let throb = 0.75 + 0.25 * (pose.time * 4.0).sin();
            b.shine(2.0, -82.0 + bob, 40.0, Color::new(1.0, 0.45, 0.05, 0.60 * throb));
            b.ball(2.0, -82.0 + bob, 9.0, 11.0, magma);
            for k in 0..7u32 {
                let q = k as f32 * 0.9 + 0.2;
                let mid = (2.0 + q.cos() * 16.0, -82.0 + q.sin() * 16.0 + bob);
                let end = (mid.0 + q.cos() * 10.0 + (unit(k, 1) - 0.5) * 12.0, mid.1 + q.sin() * 10.0);
                b.line((2.0 + q.cos() * 9.0, -82.0 + q.sin() * 10.0 + bob), mid, 2.8, magma);
                b.line(mid, end, 1.6, magma);
            }
            b.ball(4.0, -126.0 + bob, 18.0, 17.0, hide);
            for side in [-1.0f32, 1.0] {
                let p0 = (4.0 + side * 12.0, -137.0 + bob);
                let p1 = (4.0 + side * 32.0, -148.0 + bob);
                let p2 = (4.0 + side * 37.0, -170.0 + bob);
                let p3 = (4.0 + side * 27.0, -183.0 + bob);
                b.limb(p0, p1, 9.0, BONE);
                b.limb(p1, p2, 6.0, BONE);
                b.limb(p2, p3, 3.0, scale(BONE, 1.1));
            }
            b.eye(-1.0, -129.0 + bob, 3.2, rgb(1.0, 0.90, 0.10));
            b.eye(12.0, -129.0 + bob, 3.2, rgb(1.0, 0.90, 0.10));
            b.oval(6.0, -117.0 + bob, 10.0, 4.5 + lunge * 4.0, INK);
            b.shine(6.0, -117.0 + bob, 14.0, Color::new(1.0, 0.40, 0.05, 0.55));
            for k in 0..4 {
                let x = -1.0 + k as f32 * 4.5;
                b.tri((x, -121.0 + bob), (x + 3.0, -121.0 + bob), (x + 1.5, -115.0 + bob), WHITE);
            }
            for side in [-1.0f32, 1.0] {
                let reach = if side > 0.0 { lunge * 18.0 } else { 0.0 };
                let elbow = (side * 46.0, -76.0 + bob);
                let fist = (side * 48.0 + reach, -44.0 + bob - reach * 0.4);
                b.ball(side * 30.0, -102.0 + bob, 14.0, 13.0, scale(hide, 1.15));
                b.limb((side * 30.0, -100.0 + bob), elbow, 16.0, hide);
                b.limb(elbow, fist, 13.0, hide);
                b.ball(fist.0, fist.1, 12.0, 11.0, scale(hide, 0.85));
                for k in -1..=1 {
                    let x = fist.0 + k as f32 * 7.0;
                    b.tri((x - 3.0, fist.1 + 7.0), (x + 3.0, fist.1 + 7.0), (x + side * 3.0, fist.1 + 22.0), BONE);
                }
            }
        }
    }
}
