//! Statues, columns, tombs and other solid things that stand about the dungeon.

use macroquad::prelude::*;

use crate::actors::{shadow, Cast, Scenery};
use crate::art::{hash, unit};
use crate::dungeon::{self, View};
use crate::game::WORLD;
use crate::zones::{self, Zone};

pub struct Monument {
    pub pos: Vec2,
    pub kind: Scenery,
    /// How close anything can get. Zero for things lying flat.
    pub radius: f32,
}

/// The same layout every time, chosen by hashing grid cells.
pub fn place() -> Vec<Monument> {
    const CELL: f32 = 235.0;
    let mid = vec2(WORLD / 2.0, WORLD / 2.0);
    let mut out: Vec<Monument> = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .map(|(x, y)| Monument { pos: mid + vec2(x * 385.0, y * 330.0), kind: Scenery::Column, radius: 34.0 })
        .collect();
    out.retain(|m| !dungeon::in_water(m.pos));
    let cells = (WORLD / CELL) as i32;
    for iy in 0..cells {
        for ix in 0..cells {
            let h = hash(ix * 47 + 3, iy * 61 + 11);
            let pos = vec2(ix as f32 + 0.25 + unit(h, 1) * 0.5, iy as f32 + 0.25 + unit(h, 2) * 0.5) * CELL;
            let wet = (0..8).any(|k| {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                dungeon::in_water(pos + vec2(a.cos(), a.sin()) * 62.0)
            });
            if h % 10 > 5 || wet || dungeon::in_water(pos) || dungeon::near_fixture(pos) || pos.distance(mid) < 430.0 {
                continue;
            }
            let (kind, radius) = match (zones::at(pos), (h >> 9) % 6) {
                (_, 0 | 1) => (Scenery::Bones, 0.0),
                (Zone::Crypt | Zone::Shrine, 2 | 3) => (Scenery::Tomb, 44.0),
                (Zone::Forge, 2..=4) => (Scenery::Rack, 30.0),
                (Zone::Shrine | Zone::Hall, 4) => (Scenery::Statue, 34.0),
                (Zone::Crypt, 4) => (Scenery::Statue, 34.0),
                _ => (Scenery::Column, 34.0),
            };
            out.push(Monument { pos, kind, radius });
        }
    }
    out
}

/// Pushes a round body of the given size out of anything solid.
pub fn keep_out(monuments: &[Monument], p: Vec2, body: f32) -> Vec2 {
    let mut p = p;
    for m in monuments.iter().filter(|m| m.radius > 0.0) {
        let away = p - m.pos;
        let gap = m.radius + body;
        let d = away.length();
        if d < gap {
            p = m.pos + if d > 0.01 { away / d } else { vec2(1.0, 0.0) } * gap;
        }
    }
    p
}

impl Monument {
    /// `hero` lets tall things fade while the hero is behind them.
    pub fn draw(&self, cast: &Cast, view: &View, light: [f32; 3], hero: Vec2) {
        let feet = view.screen(self.pos) + vec2(0.0, 14.0);
        let size = match self.kind {
            Scenery::Statue => 1.0,
            Scenery::Column => 0.92,
            Scenery::Tomb => 0.95,
            _ => 0.80,
        };
        let behind = self.radius > 0.0
            && (hero.x - self.pos.x).abs() < 60.0
            && (self.pos.y - 150.0..self.pos.y).contains(&hero.y)
            && matches!(self.kind, Scenery::Statue | Scenery::Column);
        if self.radius > 0.0 {
            shadow(feet, self.radius * 1.15, self.radius * 0.55);
        }
        cast.prop(self.kind, feet, size, light, if behind { 0.45 } else { 1.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_solid_blocks_the_start_and_bodies_are_pushed_clear() {
        let all = place();
        let mid = vec2(WORLD / 2.0, WORLD / 2.0);
        assert!(all.len() > 15, "the dungeon should not be bare");
        assert!(all.iter().all(|m| m.pos.distance(mid) > 250.0));
        for m in all.iter().filter(|m| m.radius > 0.0) {
            let p = keep_out(std::slice::from_ref(m), m.pos + vec2(3.0, 1.0), 20.0);
            assert!(p.distance(m.pos) >= m.radius + 19.9);
        }
    }
}
