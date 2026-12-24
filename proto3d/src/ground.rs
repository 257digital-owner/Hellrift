//! Where one can stand: the outline of the square and its roads, and the solid things in it.
//! Everything lies flat, `x` to the east and `y` to the south, as in the 2D game.

use bevy::math::{Vec2, Vec3, vec2};

/// Round things no wider than this do not hold the camera back.
pub const THIN: f32 = 1.3;

pub enum Solid {
    Round { at: Vec2, radius: f32, high: f32 },
    Block { at: Vec2, half: Vec2, high: f32 },
}

pub struct Ground {
    /// Corners of the walls, clockwise as seen from above.
    pub ring: Vec<Vec2>,
    pub solids: Vec<Solid>,
}

impl Ground {
    /// How far a point is from the nearest wall or solid thing as tall as `high`. Negative inside one.
    pub fn clear(&self, p: Vec2, high: f32) -> f32 {
        self.gap(p, high, 0.0)
    }

    /// The same, leaving out round things thinner than `thin`.
    pub fn gap(&self, p: Vec2, high: f32, thin: f32) -> f32 {
        let (mut near, mut inside) = (f32::MAX, false);
        for (i, &a) in self.ring.iter().enumerate() {
            let b = self.ring[(i + 1) % self.ring.len()];
            let along = b - a;
            let t = ((p - a).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            near = near.min(p.distance(a + along * t));
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / along.y * along.x {
                inside = !inside;
            }
        }
        let mut gap = if inside { near } else { -near };
        for s in &self.solids {
            gap = gap.min(match s {
                Solid::Round { at, radius, high: top } if *top > high && *radius >= thin => p.distance(*at) - radius,
                Solid::Block { at, half, high: top } if *top > high => {
                    let q = (p - *at).abs() - *half;
                    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
                }
                _ => f32::MAX,
            });
        }
        gap
    }

    /// The nearest place to `p` where a body this wide fits, or `was` if there is none close by.
    pub fn slide(&self, was: Vec2, p: Vec2, body: f32) -> Vec2 {
        const E: f32 = 0.01;
        let mut at = p;
        for _ in 0..6 {
            let gap = self.clear(at, 0.3) - body;
            if gap >= 0.0 {
                return at;
            }
            let slope = vec2(
                self.clear(at + vec2(E, 0.0), 0.3) - self.clear(at - vec2(E, 0.0), 0.3),
                self.clear(at + vec2(0.0, E), 0.3) - self.clear(at - vec2(0.0, E), 0.3),
            );
            at += slope.normalize_or_zero() * (0.002 - gap);
        }
        if self.clear(at, 0.3) > body - 0.02 { at } else { was }
    }

    /// How much of the way from one point to another the camera can go, 0 to 1, with a ball this
    /// wide kept clear round it. Braziers, gates and people are too thin to hold it back: it would
    /// jump forward and back each time one went by.
    pub fn reach(&self, from: Vec3, to: Vec3, body: f32) -> f32 {
        let way = to - from;
        let long = way.length();
        let (mut gone, mut last) = (0.0, f32::MIN);
        while gone < long {
            let p = from + way * (gone / long);
            let gap = self.gap(vec2(p.x, p.z), p.y - body, THIN) - body;
            // Something already too near may still be left behind.
            if gap < 0.0 && gap <= last {
                return (gone - 0.03).max(0.0) / long;
            }
            last = gap;
            gone += gap.max(0.03);
        }
        1.0
    }
}
