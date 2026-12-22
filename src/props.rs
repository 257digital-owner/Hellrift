//! Barrels, crates and urns. They do not block movement; hit one to break it.

use macroquad::prelude::*;

use crate::actors::{shadow, Cast, Scenery};
use crate::art::{glow, hash, rgb, unit};
use crate::dungeon::{self, View};
use crate::game::WORLD;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    Barrel,
    Crate,
    Urn,
    Chest,
}

pub struct Prop {
    pub pos: Vec2,
    pub kind: PropKind,
    pub broken: bool,
}

/// The same clusters every time: a fixed layout, chosen by hashing grid cells.
pub fn place() -> Vec<Prop> {
    const CELL: f32 = 290.0;
    let mid = vec2(WORLD / 2.0, WORLD / 2.0);
    let mut out = Vec::new();
    let cells = (WORLD / CELL) as i32;
    for iy in 0..cells {
        for ix in 0..cells {
            let h = hash(ix * 13 + 1, iy * 29 + 7);
            if h % 5 > 2 {
                continue;
            }
            let base = vec2(ix as f32 + 0.2 + unit(h, 1) * 0.6, iy as f32 + 0.2 + unit(h, 2) * 0.6) * CELL;
            let offsets = [(0.0, 0.0), (36.0, 8.0), (10.0, 34.0), (-30.0, 22.0)];
            for (n, &(x, y)) in offsets.iter().enumerate().take(2 + (h >> 8) as usize % 3) {
                let pos = base + vec2(x, y);
                let inside = pos.x > 80.0 && pos.y > 80.0 && pos.x < WORLD - 80.0 && pos.y < WORLD - 80.0;
                if !inside || pos.distance(mid) < 300.0 || dungeon::in_water(pos) || dungeon::near_fixture(pos) {
                    continue;
                }
                let kind = match hash(h as i32, n as i32) % 4 {
                    _ if n == 0 && h % 7 == 0 => PropKind::Chest,
                    0 | 1 => PropKind::Barrel,
                    2 => PropKind::Crate,
                    _ => PropKind::Urn,
                };
                out.push(Prop { pos, kind, broken: false });
            }
        }
    }
    out
}

impl PropKind {
    /// The colour of its splinters or shards.
    pub fn color(self) -> Color {
        match self {
            PropKind::Barrel => rgb(0.64, 0.38, 0.18),
            PropKind::Crate => rgb(0.78, 0.56, 0.28),
            PropKind::Urn => rgb(0.85, 0.46, 0.26),
            PropKind::Chest => rgb(0.80, 0.58, 0.24),
        }
    }
}

impl Prop {
    pub fn draw(&self, cast: &Cast, view: &View, light: [f32; 3]) {
        let feet = view.screen(self.pos) + vec2(0.0, 8.0);
        let (kind, size) = match self.kind {
            PropKind::Barrel => (Scenery::Barrel, 0.74),
            PropKind::Crate => (Scenery::Crate, 0.78),
            PropKind::Urn => (Scenery::Urn, 0.80),
            PropKind::Chest => (Scenery::Chest, 0.90),
        };
        shadow(feet, 20.0, 9.0);
        cast.prop(kind, feet, size, light, 1.0);
        if self.kind == PropKind::Chest {
            let beat = 0.5 + 0.5 * (view.time * 2.5).sin();
            glow(feet + vec2(0.0, -22.0), 46.0, 34.0, Color::new(1.0, 0.80, 0.30, 0.16 + 0.12 * beat));
        }
    }
}
