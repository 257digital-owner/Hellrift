//! Loot: rarities, ground drops, health orbs and the drop table.

use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use crate::art::{alpha, decal, draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle, glow, mix, patch, ring, scale, stamp};
use crate::art::{EMBER, GLOW, RAYS, RING, SHADE, SHAFT, STAR};
use crate::dungeon::View;
use crate::game::Game;
use crate::gear::{Item, Slot};
use crate::stones::Peril;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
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
    pub fn name(self) -> &'static str {
        match self {
            Rarity::Common => "Common",
            Rarity::Magic => "Magic",
            Rarity::Rare => "Rare",
            Rarity::Legendary => "Legendary",
        }
    }
    pub fn mult(self) -> f32 {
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
    pub item: Item,
}

pub struct Orb { pub pos: Vec2 }

/// Gold on its way from a monster to the purse.
pub struct Coin {
    pub pos: Vec2,
    pub vel: Vec2,
    /// Height above the floor and how fast it is rising.
    pub high: f32,
    pub rise: f32,
    pub worth: u32,
    pub age: f32,
}

impl Game {
    pub fn drop_loot(&mut self, pos: Vec2, elite: bool, boss: bool, peril: Peril) {
        let roll = self.rng.unit();
        let (from_elite, from_any) = peril.legends();
        let rarity = if boss {
            Rarity::Legendary
        } else if elite {
            if roll < from_elite { Rarity::Legendary } else { Rarity::Rare }
        } else if roll < from_any {
            Rarity::Legendary
        } else if roll < 0.14 {
            Rarity::Rare
        } else if roll < 0.45 {
            Rarity::Magic
        } else {
            Rarity::Common
        };
        self.drop_item(pos, rarity, peril);
    }

    pub fn drop_item(&mut self, pos: Vec2, rarity: Rarity, peril: Peril) {
        let base = (4.0 + self.wave as f32 * 1.7 + self.player.level as f32) * peril.craft();
        let item = Item::roll(&mut self.rng, rarity, base);
        self.loot.push(Loot { pos: self.map.slide(pos, 14.0), item });
    }
}

impl Loot {
    /// The beam of light and the item lying on the floor.
    pub fn draw(&self, view: &View) {
        let s = view.screen(self.pos);
        let c = self.item.rarity.color();
        let t = view.time + self.pos.x * 0.07;
        let (height, strength) = match self.item.rarity {
            Rarity::Common => (34.0, 0.30),
            Rarity::Magic => (58.0, 0.45),
            Rarity::Rare => (86.0, 0.55),
            Rarity::Legendary => (160.0, 0.75),
        };
        let pulse = 0.85 + 0.15 * (t * 3.0).sin();
        decal(GLOW, s, vec2(46.0, 46.0) * (0.7 + strength), 0.0, alpha(c, strength * pulse), 1.0, 0.0);
        decal(RING, s, vec2(24.0, 24.0), 0.0, alpha(c, strength * pulse), 1.0, 0.3);
        let w = 15.0 + 9.0 * strength;
        patch(SHAFT, [s + vec2(w, 4.0), s + vec2(-w, 4.0), s + vec2(-w * 1.4, -height * 1.7), s + vec2(w * 1.4, -height * 1.7)], [alpha(c, (strength * 1.3 * pulse).min(1.0)); 4], 1.0, 0.5);
        if self.item.rarity == Rarity::Legendary {
            decal(RAYS, s, vec2(70.0, 70.0), t * 0.5, alpha(c, 0.55), 1.0, 0.4);
            for n in 0..8 {
                let phase = (t * 0.6 + n as f32 / 8.0).fract();
                let x = (t * 2.0 + n as f32 * 2.4).sin() * 16.0;
                stamp(EMBER, vec2(s.x + x, s.y - phase * 150.0), vec2(8.0, 8.0) * (1.0 - phase), 0.0, alpha(c, 1.0 - phase), 1.0, 1.0);
            }
        }
        item_icon(self.item.slot, s + vec2(0.0, -8.0 - (t * 2.5).sin() * 2.0), c);
    }

    /// The name plate, drawn above everything else.
    pub fn draw_label(&self, view: &View) {
        let s = view.screen(self.pos);
        let c = self.item.rarity.color();
        let w = crate::art::text_width(&self.item.name, 16.0);
        crate::art::plain();
        use macroquad::prelude::draw_rectangle;
        draw_rectangle(s.x - w / 2.0 - 5.0, s.y - 53.0, w + 10.0, 18.0, Color::new(0.03, 0.02, 0.06, 0.78));
        draw_rectangle(s.x - w / 2.0 - 5.0, s.y - 36.0, w + 10.0, 1.5, alpha(c, 0.8));
        crate::art::say(&self.item.name, s.x - w / 2.0, s.y - 40.0, 16.0, c);
    }
}

impl Orb {
    /// A bobbing red vial of light that restores health.
    pub fn draw(&self, view: &View) {
        let bob = (view.time * 3.0 + self.pos.x * 0.05).sin() * 3.0;
        let floor = view.screen(self.pos);
        let s = floor + vec2(0.0, -12.0 + bob);
        let c = Color::new(1.0, 0.14, 0.20, 1.0);
        stamp(SHADE, floor + vec2(0.0, 8.0), vec2(18.0, 8.0), 0.0, alpha(WHITE, 0.5), 0.0, 0.0);
        decal(GLOW, floor, vec2(44.0, 44.0), 0.0, alpha(c, 0.45), 1.0, 0.0);
        glow(s, 34.0, 34.0, alpha(c, 0.8));
        draw_circle(s.x, s.y, 10.0, Color::new(0.50, 0.02, 0.08, 1.0));
        draw_circle(s.x, s.y, 8.0, Color::new(0.98, 0.14, 0.20, 1.0));
        draw_circle(s.x - 2.8, s.y - 3.0, 2.8, Color::new(1.0, 0.85, 0.85, 1.0));
    }
}

impl Coin {
    pub fn draw(&self, view: &View) {
        let floor = view.screen(self.pos);
        let s = floor - vec2(0.0, self.high + 5.0);
        // A turning disc: its width swings as it spins.
        let spin = (view.time * 9.0 + self.pos.x).cos().abs() * 0.75 + 0.25;
        stamp(SHADE, floor + vec2(0.0, 2.0), vec2(8.0, 4.0), 0.0, alpha(WHITE, 0.45), 0.0, 0.0);
        draw_ellipse(s.x, s.y, 5.6 * spin, 5.6, 0.0, Color::new(0.52, 0.30, 0.04, 1.0));
        draw_ellipse(s.x, s.y, 4.4 * spin, 4.4, 0.0, Color::new(1.0, 0.82, 0.24, 1.0));
        let k = (view.time * 1.7 + self.pos.y * 0.13).fract();
        if k < 0.18 {
            stamp(STAR, s, vec2(13.0, 13.0) * (k / 0.18 * std::f32::consts::PI).sin(), 0.0, Color::new(1.0, 0.95, 0.7, 1.0), 1.0, 1.0);
        }
    }
}

/// A small picture of the item's kind.
pub fn item_icon(slot: Slot, p: Vec2, c: Color) {
    let ink = Color::new(0.05, 0.02, 0.08, 1.0);
    draw_ellipse(p.x, p.y + 10.0, 11.0, 4.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.45));
    let at = |x: f32, y: f32| p + vec2(x, y);
    let quad = |a: Vec2, b: Vec2, d: Vec2, e: Vec2, col: Color| {
        draw_triangle(a, b, d, col);
        draw_triangle(a, d, e, col);
    };
    if slot == Slot::Weapon {
        draw_line(p.x - 9.0, p.y + 9.0, p.x + 9.0, p.y - 9.0, 6.0, ink);
        draw_line(p.x - 4.0, p.y + 4.0, p.x + 9.0, p.y - 9.0, 3.5, mix(c, WHITE, 0.5));
        draw_line(p.x - 8.0, p.y + 1.0, p.x - 1.0, p.y + 8.0, 3.0, c);
    } else if slot == Slot::Helm {
        draw_circle(p.x, p.y - 1.0, 10.0, ink);
        draw_circle(p.x, p.y - 1.0, 8.0, c);
        draw_rectangle(p.x - 8.0, p.y, 16.0, 6.0, scale(c, 0.7));
        draw_rectangle(p.x - 5.0, p.y - 1.0, 10.0, 2.5, ink);
    } else if slot == Slot::Chest {
        quad(at(-12.0, -9.0), at(12.0, -9.0), at(8.0, 9.0), at(-8.0, 9.0), ink);
        quad(at(-10.0, -7.0), at(10.0, -7.0), at(6.5, 7.5), at(-6.5, 7.5), c);
        draw_circle(p.x, p.y - 8.0, 4.0, ink);
        draw_line(p.x, p.y - 2.0, p.x, p.y + 7.0, 1.5, ink);
    } else if slot == Slot::Boots {
        for x in [-6.0, 4.0] {
            draw_rectangle(p.x + x - 1.0, p.y - 9.0, 7.0, 17.0, ink);
            draw_rectangle(p.x + x, p.y - 8.0, 5.0, 15.0, c);
            draw_rectangle(p.x + x, p.y + 3.0, 9.0, 5.0, scale(c, 0.75));
        }
    } else if slot == Slot::Ring {
        ring(p + vec2(0.0, 1.0), vec2(7.0, 7.0), vec2(10.5, 10.5), c, c);
        let gem = mix(c, WHITE, 0.6);
        quad(at(0.0, -13.0), at(5.0, -7.5), at(0.0, -2.0), at(-5.0, -7.5), gem);
    } else {
        draw_line(p.x - 8.0, p.y - 10.0, p.x, p.y, 2.0, scale(c, 0.8));
        draw_line(p.x + 8.0, p.y - 10.0, p.x, p.y, 2.0, scale(c, 0.8));
        draw_circle(p.x, p.y + 3.0, 7.0, ink);
        draw_circle(p.x, p.y + 3.0, 5.0, mix(c, WHITE, 0.35));
    }
}
