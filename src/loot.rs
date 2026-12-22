//! Loot: rarities, ground drops, health orbs and the drop table.

use macroquad::prelude::*;

use crate::art::{alpha, glow, mix, scale, Batch};
use crate::dungeon::View;
use crate::game::Game;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rarity { Common, Magic, Rare, Legendary }

impl Rarity {
    pub fn color(self) -> Color {
        match self {
            Rarity::Common => WHITE,
            Rarity::Magic => Color::new(0.45, 0.65, 1.0, 1.0),
            Rarity::Rare => Color::new(1.0, 0.85, 0.25, 1.0),
            Rarity::Legendary => Color::new(1.0, 0.50, 0.10, 1.0),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Rarity::Common => "Common",
            Rarity::Magic => "Magic",
            Rarity::Rare => "Rare",
            Rarity::Legendary => "LEGENDARY",
        }
    }
    fn mult(self) -> f32 {
        match self {
            Rarity::Common => 1.0,
            Rarity::Magic => 1.6,
            Rarity::Rare => 2.4,
            Rarity::Legendary => 4.0,
        }
    }
}

pub struct Loot {
    pub pos: Vec2,
    pub rarity: Rarity,
    pub power: f32,
    pub label: String,
}

pub struct Orb { pub pos: Vec2 }

impl Game {
    pub fn drop_loot(&mut self, pos: Vec2, elite: bool, boss: bool) {
        let roll = self.rng.unit();
        let rarity = if boss {
            Rarity::Legendary
        } else if elite {
            if roll < 0.35 { Rarity::Legendary } else { Rarity::Rare }
        } else if roll < 0.02 {
            Rarity::Legendary
        } else if roll < 0.14 {
            Rarity::Rare
        } else if roll < 0.45 {
            Rarity::Magic
        } else {
            Rarity::Common
        };
        let slots = ["Weapon", "Helm", "Chest", "Boots", "Ring", "Amulet"];
        let slot = slots[self.rng.below(slots.len())];
        let power = (4.0 + self.wave as f32 * 1.7 + self.player.level as f32)
            * rarity.mult() * self.rng.range(0.8, 1.25);
        self.loot.push(Loot {
            pos,
            rarity,
            power,
            label: format!("{} {} ({:.0})", rarity.name(), slot, power),
        });
    }
}

impl Loot {
    /// The beam of light and the item lying on the floor.
    pub fn draw(&self, view: &View) {
        let s = view.screen(self.pos);
        let c = self.rarity.color();
        let t = view.time + self.pos.x * 0.07;
        let (height, strength) = match self.rarity {
            Rarity::Common => (34.0, 0.30),
            Rarity::Magic => (58.0, 0.45),
            Rarity::Rare => (86.0, 0.55),
            Rarity::Legendary => (160.0, 0.75),
        };
        let pulse = 0.85 + 0.15 * (t * 3.0).sin();
        glow(s, 30.0, 18.0, alpha(c, strength * pulse));
        let mut b = Batch::new(None);
        for (w, a) in [(11.0, strength * 0.55), (3.5, strength)] {
            b.quad(
                [s + vec2(-w * 0.4, -height), s + vec2(w * 0.4, -height), s + vec2(w, 0.0), s + vec2(-w, 0.0)],
                [alpha(c, 0.0), alpha(c, 0.0), alpha(c, a * pulse), alpha(c, a * pulse)],
                (0.0, 0.0, 0.1, 0.1),
            );
        }
        b.flush();
        if self.rarity == Rarity::Legendary {
            for n in 0..7 {
                let phase = (t * 0.6 + n as f32 / 7.0).fract();
                let x = (t * 2.0 + n as f32 * 2.4).sin() * 13.0;
                draw_circle(s.x + x, s.y - phase * 120.0, 2.4 * (1.0 - phase) + 0.5, alpha(mix(c, WHITE, 0.5), 1.0 - phase));
            }
        }
        self.icon(s + vec2(0.0, -6.0 - (t * 2.5).sin() * 2.0), c);
    }

    /// A small picture of the item's kind.
    fn icon(&self, p: Vec2, c: Color) {
        let ink = Color::new(0.05, 0.02, 0.08, 1.0);
        draw_ellipse(p.x, p.y + 10.0, 11.0, 4.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.45));
        let at = |x: f32, y: f32| p + vec2(x, y);
        let quad = |a: Vec2, b: Vec2, d: Vec2, e: Vec2, col: Color| {
            draw_triangle(a, b, d, col);
            draw_triangle(a, d, e, col);
        };
        if self.label.contains("Weapon") {
            draw_line(p.x - 9.0, p.y + 9.0, p.x + 9.0, p.y - 9.0, 6.0, ink);
            draw_line(p.x - 4.0, p.y + 4.0, p.x + 9.0, p.y - 9.0, 3.5, mix(c, WHITE, 0.5));
            draw_line(p.x - 8.0, p.y + 1.0, p.x - 1.0, p.y + 8.0, 3.0, c);
        } else if self.label.contains("Helm") {
            draw_circle(p.x, p.y - 1.0, 10.0, ink);
            draw_circle(p.x, p.y - 1.0, 8.0, c);
            draw_rectangle(p.x - 8.0, p.y, 16.0, 6.0, scale(c, 0.7));
            draw_rectangle(p.x - 5.0, p.y - 1.0, 10.0, 2.5, ink);
        } else if self.label.contains("Chest") {
            quad(at(-12.0, -9.0), at(12.0, -9.0), at(8.0, 9.0), at(-8.0, 9.0), ink);
            quad(at(-10.0, -7.0), at(10.0, -7.0), at(6.5, 7.5), at(-6.5, 7.5), c);
            draw_circle(p.x, p.y - 8.0, 4.0, ink);
            draw_line(p.x, p.y - 2.0, p.x, p.y + 7.0, 1.5, ink);
        } else if self.label.contains("Boots") {
            for x in [-6.0, 4.0] {
                draw_rectangle(p.x + x - 1.0, p.y - 9.0, 7.0, 17.0, ink);
                draw_rectangle(p.x + x, p.y - 8.0, 5.0, 15.0, c);
                draw_rectangle(p.x + x, p.y + 3.0, 9.0, 5.0, scale(c, 0.75));
            }
        } else if self.label.contains("Ring") {
            draw_circle_lines(p.x, p.y + 1.0, 7.0, 3.5, c);
            draw_poly(p.x, p.y - 7.0, 4, 5.0, 0.0, mix(c, WHITE, 0.6));
        } else {
            draw_line(p.x - 8.0, p.y - 10.0, p.x, p.y, 2.0, scale(c, 0.8));
            draw_line(p.x + 8.0, p.y - 10.0, p.x, p.y, 2.0, scale(c, 0.8));
            draw_poly(p.x, p.y + 3.0, 6, 7.0, 0.0, ink);
            draw_poly(p.x, p.y + 3.0, 6, 5.0, 0.0, mix(c, WHITE, 0.35));
        }
    }

    /// The name plate, drawn above everything else.
    pub fn draw_label(&self, view: &View) {
        let s = view.screen(self.pos);
        let c = self.rarity.color();
        let w = measure_text(&self.label, None, 16, 1.0).width;
        draw_rectangle(s.x - w / 2.0 - 5.0, s.y - 53.0, w + 10.0, 18.0, Color::new(0.03, 0.02, 0.06, 0.78));
        draw_rectangle(s.x - w / 2.0 - 5.0, s.y - 36.0, w + 10.0, 1.5, alpha(c, 0.8));
        draw_text(&self.label, s.x - w / 2.0, s.y - 40.0, 16.0, c);
    }
}

impl Orb {
    /// A bobbing red vial of light that restores health.
    pub fn draw(&self, view: &View) {
        let bob = (view.time * 3.0 + self.pos.x * 0.05).sin() * 3.0;
        let s = view.screen(self.pos) + vec2(0.0, -8.0 + bob);
        draw_ellipse(s.x, view.screen(self.pos).y + 8.0, 11.0, 4.5, 0.0, Color::new(0.0, 0.0, 0.0, 0.4));
        glow(s, 30.0, 30.0, Color::new(1.0, 0.12, 0.18, 0.62));
        draw_circle(s.x, s.y, 10.0, Color::new(0.55, 0.02, 0.08, 1.0));
        draw_circle(s.x, s.y, 8.0, Color::new(0.98, 0.14, 0.20, 1.0));
        draw_circle(s.x - 2.8, s.y - 3.0, 2.8, Color::new(1.0, 0.85, 0.85, 1.0));
    }
}
