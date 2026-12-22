//! Barrels, crates and urns. They do not block movement; hit one to break it.

use macroquad::prelude::*;

use crate::art::{alpha, glow, hash, mix, rgb, scale, unit};
use crate::dungeon::{self, View};
use crate::game::WORLD;
use crate::zones::{self, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    Barrel,
    Crate,
    Urn,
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
        }
    }
}

impl Prop {
    pub fn draw(&self, view: &View, light: [f32; 3]) {
        let s = view.screen(self.pos) + vec2(0.0, 8.0);
        let tint = light.map(|l| (l * 0.62 + 0.45).clamp(0.6, 1.3));
        let lit = |c: Color| {
            Color::new((c.r * tint[0]).min(1.0), (c.g * tint[1]).min(1.0), (c.b * tint[2]).min(1.0), 1.0)
        };
        let ink = Color::new(0.07, 0.03, 0.08, 1.0);
        let wood = lit(self.kind.color());
        draw_ellipse(s.x, s.y, 22.0, 10.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.45));
        match self.kind {
            PropKind::Barrel => {
                draw_ellipse(s.x, s.y - 4.0, 17.0, 8.0, 0.0, ink);
                draw_rectangle(s.x - 17.0, s.y - 30.0, 34.0, 26.0, ink);
                draw_rectangle(s.x - 15.0, s.y - 30.0, 30.0, 26.0, scale(wood, 0.8));
                draw_rectangle(s.x - 9.0, s.y - 30.0, 14.0, 26.0, wood);
                draw_rectangle(s.x - 7.0, s.y - 30.0, 4.0, 26.0, scale(wood, 1.3));
                draw_ellipse(s.x, s.y - 4.0, 15.0, 6.0, 0.0, scale(wood, 0.7));
                for y in [s.y - 25.0, s.y - 9.0] {
                    draw_line(s.x - 17.0, y, s.x + 17.0, y, 4.0, lit(rgb(0.45, 0.45, 0.55)));
                }
                draw_ellipse(s.x, s.y - 30.0, 17.0, 8.0, 0.0, ink);
                draw_ellipse(s.x, s.y - 30.0, 14.0, 6.0, 0.0, scale(wood, 1.15));
                draw_line(s.x - 10.0, s.y - 30.0, s.x + 10.0, s.y - 30.0, 1.5, ink);
            }
            PropKind::Crate => {
                draw_rectangle(s.x - 19.0, s.y - 39.0, 38.0, 42.0, ink);
                draw_rectangle(s.x - 17.0, s.y - 37.0, 34.0, 13.0, scale(wood, 1.25));
                draw_rectangle(s.x - 17.0, s.y - 23.0, 34.0, 24.0, scale(wood, 0.85));
                for (a, b) in [((-15.0, -21.0), (15.0, -1.0)), ((15.0, -21.0), (-15.0, -1.0))] {
                    draw_line(s.x + a.0, s.y + a.1, s.x + b.0, s.y + b.1, 4.0, scale(wood, 1.15));
                }
                draw_rectangle_lines(s.x - 17.0, s.y - 23.0, 34.0, 24.0, 5.0, scale(wood, 0.6));
            }
            PropKind::Urn => {
                let zone = theme(zones::at(self.pos));
                draw_ellipse(s.x, s.y - 14.0, 17.0, 17.0, 0.0, ink);
                draw_ellipse(s.x, s.y - 14.0, 15.0, 15.0, 0.0, scale(wood, 0.8));
                draw_ellipse(s.x - 3.0, s.y - 17.0, 10.0, 10.0, 0.0, wood);
                draw_ellipse(s.x - 6.0, s.y - 21.0, 3.5, 3.5, 0.0, scale(wood, 1.4));
                draw_line(s.x - 15.0, s.y - 13.0, s.x + 15.0, s.y - 13.0, 5.0, zone.mote);
                draw_rectangle(s.x - 7.0, s.y - 36.0, 14.0, 9.0, scale(wood, 0.9));
                draw_ellipse(s.x, s.y - 36.0, 11.0, 4.5, 0.0, ink);
                draw_ellipse(s.x, s.y - 36.0, 8.0, 3.0, 0.0, mix(zone.mote, WHITE, 0.3));
                glow(s + vec2(0.0, -38.0), 20.0, 16.0, alpha(zone.mote, 0.35));
            }
        }
    }
}
