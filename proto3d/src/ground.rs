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
    /// What only the camera keeps out of: place, how wide and how tall. A standing ring is wider and
    /// taller than the room a body needs by it, and its stones must not fill the picture.
    pub veils: Vec<(Vec2, f32, f32)>,
    /// There is no wall along the edge, only a drop, so the camera can go out over it.
    pub open: bool,
}

/// The ground cut into small squares, and how much room there is at the middle of each.
pub struct Paths {
    from: Vec2,
    wide: usize,
    room: Vec<f32>,
}

impl Paths {
    const SIDE: f32 = 0.25;

    pub fn new(ground: &Ground) -> Self {
        let (lo, hi) = ground.ring.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        // With an edge all round where nobody fits, so that no step leads off the end of a row.
        let from = lo - Vec2::splat(Self::SIDE * 2.0);
        let n = ((hi - from) / Self::SIDE).ceil() + Vec2::splat(3.0);
        let (wide, deep) = (n.x as usize, n.y as usize);
        let mut paths = Self { from, wide, room: Vec::new() };
        paths.room = (0..wide * deep).map(|c| ground.clear(paths.mid(c), 0.3)).collect();
        paths
    }

    fn mid(&self, c: usize) -> Vec2 {
        self.from + vec2((c % self.wide) as f32, (c / self.wide) as f32) * Self::SIDE
    }

    /// The square with room enough that somebody at `p` stands on, or can best get to.
    fn square(&self, ground: &Ground, p: Vec2, body: f32) -> Option<usize> {
        let at = ((p - self.from) / Self::SIDE).round().as_ivec2();
        let deep = self.room.len() / self.wide;
        let far = |c: usize| self.mid(c).distance(p) + if ground.walkable(p, self.mid(c), body) { 0.0 } else { 5.0 };
        (-3..=3)
            .flat_map(|y| (-3..=3).map(move |x| (at.x + x, at.y + y)))
            .filter(|&(x, y)| x >= 0 && y >= 0 && (x as usize) < self.wide && (y as usize) < deep)
            .map(|(x, y)| y as usize * self.wide + x as usize)
            .filter(|&c| self.room[c] >= body)
            .min_by(|&a, &b| far(a).total_cmp(&far(b)))
    }

    /// Where to go next to get from one place to another.
    pub fn next(&self, ground: &Ground, from: Vec2, to: Vec2, body: f32) -> Vec2 {
        const NOWHERE: usize = usize::MAX;
        if ground.walkable(from, to, body) {
            return to;
        }
        let (Some(start), Some(goal)) = (self.square(ground, from, body), self.square(ground, to, body)) else { return to };
        // From the goal outwards, until whoever asks is reached: each square knows which one leads on.
        let mut on = vec![NOWHERE; self.room.len()];
        let mut queue = std::collections::VecDeque::from([goal]);
        on[goal] = goal;
        let w = self.wide as isize;
        while on[start] == NOWHERE {
            let Some(c) = queue.pop_front() else { return to };
            for step in [1, -1, w, -w, w + 1, w - 1, 1 - w, -1 - w] {
                let n = c.wrapping_add_signed(step);
                if n < on.len() && on[n] == NOWHERE && self.room[n] >= body {
                    on[n] = c;
                    queue.push_back(n);
                }
            }
        }
        // The furthest place along that way that can be walked straight to.
        let (mut c, mut best) = (start, self.mid(start));
        for _ in 0..40 {
            if c == goal {
                break;
            }
            c = on[c];
            let at = self.mid(c);
            if ground.walkable(from, at, body) {
                best = at;
            } else if at.distance(from) > 1.0 {
                break;
            }
        }
        best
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
        if thin > 0.0 {
            if self.open {
                gap = f32::MAX;
            }
            for &(at, radius, top) in &self.veils {
                if top > high {
                    gap = gap.min(p.distance(at) - radius);
                }
            }
        }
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
        let open = [vec2(10.0, -1.0), vec2(0.0, -12.0), vec2(-10.5, 0.0), vec2(6.2, 5.6), vec2(0.0, 12.0), vec2(4.5, -2.6), vec2(9.9, 3.9), vec2(-6.0, -6.6)];
        // Behind the tavern and behind the gate there is room for a hero, but not for a brute.
        let tight = [vec2(5.9, -7.4), vec2(-9.2, -5.6)];
        for (body, places) in [(0.42, [&open[..], &tight[..]].concat()), (0.62, open.to_vec()), (0.70, open.to_vec())] {
            let places: Vec<_> = places.iter().map(|p| g.slide(*p, *p, body)).collect();
            for &from in &places {
                for &to in &places {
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
