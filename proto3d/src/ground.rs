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

/// Places from which one can see round things, and how far each is from those it sees.
pub struct Paths {
    spots: Vec<Vec2>,
    links: Vec<Vec<(usize, f32)>>,
}

impl Paths {
    pub fn new(ground: &Ground, body: f32) -> Self {
        let mut spots = vec![Vec2::ZERO];
        for s in &ground.solids {
            let (at, out) = match s {
                Solid::Round { at, radius, .. } => (*at, Vec2::splat(radius + body + 0.12)),
                Solid::Block { at, half, .. } => (*at, *half + Vec2::splat(body + 0.12)),
            };
            for k in [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
                let p = at + out * k;
                if ground.clear(p, 0.3) > body {
                    spots.push(p);
                }
            }
        }
        let links = spots
            .iter()
            .map(|&a| spots.iter().enumerate().filter(|&(_, &b)| a != b && ground.walkable(a, b, body)).map(|(i, &b)| (i, a.distance(b))).collect())
            .collect();
        Self { spots, links }
    }

    /// Where to go next to get from one place to another.
    pub fn next(&self, ground: &Ground, from: Vec2, to: Vec2, body: f32) -> Vec2 {
        if ground.walkable(from, to, body) {
            return to;
        }
        // How far each spot is from the goal, found by going round until nothing gets any shorter.
        let mut far: Vec<f32> = self.spots.iter().map(|&s| if ground.walkable(s, to, body) { s.distance(to) } else { f32::MAX }).collect();
        for _ in 0..self.spots.len() {
            let mut shorter = false;
            for i in 0..far.len() {
                let best = self.links[i].iter().map(|&(j, d)| far[j] + d).fold(far[i], f32::min);
                shorter |= best < far[i];
                far[i] = best;
            }
            if !shorter {
                break;
            }
        }
        (0..far.len())
            .filter(|&i| far[i] < f32::MAX && self.spots[i].distance(from) > 0.15 && ground.walkable(from, self.spots[i], body))
            .min_by(|&a, &b| (far[a] + self.spots[a].distance(from)).total_cmp(&(far[b] + self.spots[b].distance(from))))
            .map_or(to, |i| self.spots[i])
    }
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

    /// Whether a body this wide can go straight from one place to another. The first pace is let off,
    /// so that somebody pressed against a wall can leave it.
    pub fn walkable(&self, a: Vec2, b: Vec2, body: f32) -> bool {
        let long = a.distance(b);
        let way = (b - a).normalize_or_zero();
        let mut t = 0.25;
        while t < long {
            let gap = self.clear(a + way * t, 0.3) - body + 0.05;
            if gap < 0.0 {
                return false;
            }
            t += gap.max(0.12);
        }
        true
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

#[cfg(test)]
mod tests {
    use bevy::math::vec2;

    /// From everywhere in the town to everywhere else, by the steps the paths give.
    #[test]
    fn everybody_finds_their_way_round_the_house_and_the_gates() {
        let town = crate::town::Town::default();
        let g = &town.ground;
        let places = [vec2(10.0, -1.0), vec2(5.9, -7.4), vec2(0.0, -12.0), vec2(-10.5, 0.0), vec2(8.6, 6.0), vec2(-9.2, -5.6), vec2(0.0, 12.0), vec2(4.5, -2.6)];
        // A hero, and the widest of the foes but the Warden.
        for body in [0.42, 0.62] {
            for from in places.map(|p| g.slide(p, p, body)) {
                for to in places.map(|p| g.slide(p, p, body)) {
                    let (mut at, mut n) = (from, 0);
                    while at.distance(to) > 0.9 {
                        let next = town.paths.next(g, at, to, body);
                        at = g.slide(at, at + (next - at).normalize_or_zero() * 0.05, body);
                        n += 1;
                        assert!(n < 1200, "{body} wide, from {from} to {to}: lost at {at}, heading for {next}");
                    }
                }
            }
        }
    }
}
