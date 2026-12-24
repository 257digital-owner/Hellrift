//! Shapes put together out of flat pieces, each with its own picture, dye and light.

use bevy::prelude::*;

/// How much wall, and how much floor, the town's pictures cover before they repeat.
pub const REPEAT: f32 = 14.22;

/// A mesh put together from flat pieces.
#[derive(Default)]
pub struct Shape {
    pub at: Vec<Vec3>,
    pub out: Vec<Vec3>,
    pub uv: Vec<Vec2>,
    pub faces: Vec<u32>,
    /// What each stretch of corners, up to the number given, is dyed, and whether it shines by itself.
    pub dyes: Vec<(usize, Vec3, bool)>,
}

impl Shape {
    /// Four corners, anticlockwise as seen from the front.
    pub fn quad(&mut self, corners: [Vec3; 4], uv: [Vec2; 4]) {
        let n = self.at.len() as u32;
        let out = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        self.at.extend(corners);
        self.uv.extend(uv);
        self.out.extend([out; 4]);
        self.faces.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }
    /// A stretch of floor, its corners clockwise as seen from above, painted by where it lies.
    pub fn floor(&mut self, corners: [Vec2; 4], high: f32) {
        let [a, b, c, d] = corners;
        self.quad([a, d, c, b].map(|p| vec3(p.x, high, p.y)), [a, d, c, b].map(|p| p / REPEAT));
    }
    /// A box without a bottom, its picture as large everywhere as `size` says.
    pub fn block(&mut self, mid: Vec3, half: Vec3, size: f32) {
        self.turned(mid, half, size, Quat::IDENTITY);
    }
    /// The same, turned about its middle.
    pub fn turned(&mut self, mid: Vec3, half: Vec3, size: f32, turn: Quat) {
        let from = self.at.len();
        for (out, right) in [(Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::NEG_X), (Vec3::X, Vec3::NEG_Z), (Vec3::NEG_X, Vec3::Z)] {
            let (r, o) = (right * half.dot(right.abs()), out * half.dot(out.abs()));
            let up = Vec3::Y * half.y;
            let (w, h) = (r.length() * 2.0 / size, half.y * 2.0 / size);
            let m = mid + o;
            self.quad([m - r - up, m + r - up, m + r + up, m - r + up], [vec2(0.0, h), vec2(w, h), vec2(w, 0.0), Vec2::ZERO]);
        }
        let (x, y, z) = (Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z);
        let (w, h) = (half.x * 2.0 / size, half.z * 2.0 / size);
        self.quad([mid - x + y + z, mid + x + y + z, mid + x + y - z, mid - x + y - z], [vec2(0.0, h), vec2(w, h), vec2(w, 0.0), Vec2::ZERO]);
        if turn != Quat::IDENTITY {
            // Tipped over, its underside can be seen as well.
            self.quad([mid - x - y - z, mid + x - y - z, mid + x - y + z, mid - x - y + z], [vec2(0.0, h), vec2(w, h), vec2(w, 0.0), Vec2::ZERO]);
            for (at, out) in self.at[from..].iter_mut().zip(&mut self.out[from..]) {
                (*at, *out) = (mid + turn * (*at - mid), turn * *out);
            }
        }
    }
    /// Dyes everything added since the last time.
    pub fn dye(&mut self, color: Color) {
        self.dyes.push((self.at.len(), color.to_linear().to_vec3(), false));
    }
    /// Has everything added since the last time shine by itself.
    pub fn shine(&mut self, light: Vec3) {
        self.dyes.push((self.at.len(), light, true));
    }
    /// Moves everything to where it stands.
    pub fn moved(mut self, place: Transform) -> Self {
        for (at, out) in self.at.iter_mut().zip(&mut self.out) {
            (*at, *out) = (place.transform_point(*at), place.rotation * *out);
        }
        self
    }
    pub fn add(&mut self, other: Shape) {
        let n = self.at.len() as u32;
        self.at.extend(other.at);
        self.out.extend(other.out);
        self.uv.extend(other.uv);
        self.faces.extend(other.faces.iter().map(|i| i + n));
        self.dyes.extend(other.dyes.iter().map(|d| (d.0 + n as usize, d.1, d.2)));
    }
    /// Cuts its pieces into smaller ones, so that light worked out at their corners is right between
    /// them as well. Only for shapes made of nothing but `quad`s.
    pub fn split(self, step: f32) -> Self {
        assert_eq!(self.at.len() * 6, self.faces.len() * 4);
        let mut s = Shape { dyes: Vec::new(), ..default() };
        let mut dyes = self.dyes.iter().peekable();
        for q in 0..self.at.len() / 4 {
            let i = q * 4;
            while dyes.peek().is_some_and(|d| d.0 <= i) {
                s.dyes.extend(dyes.next().map(|d| (s.at.len(), d.1, d.2)));
            }
            let c: [Vec3; 4] = std::array::from_fn(|k| self.at[i + k]);
            let t: [Vec2; 4] = std::array::from_fn(|k| self.uv[i + k]);
            let along = (c[0].distance(c[1]).max(c[3].distance(c[2])) / step).ceil().max(1.0) as u32;
            let up = (c[0].distance(c[3]).max(c[1].distance(c[2])) / step).ceil().max(1.0) as u32;
            let n = s.at.len() as u32;
            for y in 0..=up {
                for x in 0..=along {
                    let (x, y) = (x as f32 / along as f32, y as f32 / up as f32);
                    s.at.push(c[0].lerp(c[1], x).lerp(c[3].lerp(c[2], x), y));
                    s.uv.push(t[0].lerp(t[1], x).lerp(t[3].lerp(t[2], x), y));
                    s.out.push(self.out[i]);
                }
            }
            for y in 0..up {
                for x in 0..along {
                    let a = n + y * (along + 1) + x;
                    let d = a + along + 1;
                    s.faces.extend([a, a + 1, d + 1, a, d + 1, d]);
                }
            }
        }
        s.dyes.extend(dyes.map(|d| (s.at.len(), d.1, d.2)));
        s
    }

    /// A flat piece lying at this height, whichever way round its corners are given.
    pub fn top(&mut self, corners: [Vec2; 4], high: f32, size: f32) {
        let [a, b, c, d] = corners;
        let c4 = if (b - a).perp_dot(c - a) + (c - a).perp_dot(d - a) > 0.0 { [d, c, b, a] } else { corners };
        self.quad(c4.map(|p| vec3(p.x, high, p.y)), c4.map(|p| p / size));
    }
    /// A ring of flat sides from one height to the next, each with its middle, how wide it is and how
    /// far it is turned.
    pub fn drum(&mut self, sides: usize, size: f32, low: (Vec3, f32), top: (Vec3, f32), turn: f32) {
        let on = |k: usize, (mid, r): (Vec3, f32)| {
            let a = turn - k as f32 * std::f32::consts::TAU / sides as f32;
            mid + vec3(a.sin(), 0.0, a.cos()) * r
        };
        let round = (low.1 + top.1) * std::f32::consts::PI / size;
        let tall = low.0.distance(top.0) / size;
        for k in 0..sides {
            let (u, v) = (k as f32 / sides as f32 * round, (k + 1) as f32 / sides as f32 * round);
            self.quad([on(k + 1, low), on(k, low), on(k, top), on(k + 1, top)], [vec2(v, tall), vec2(u, tall), vec2(u, 0.0), vec2(v, 0.0)]);
        }
    }
    /// Something solid read from a file made by `tools/maps3d/relief.py`.
    pub fn relief(bytes: &[u8]) -> Self {
        let word = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        let (corners, faces) = (word(0) as usize, word(4) as usize);
        let mut s = Self::default();
        for c in 0..corners {
            let f = |k: usize| f32::from_bits(word(8 + c * 32 + k * 4));
            s.at.push(vec3(f(0), f(1), f(2)));
            s.out.push(vec3(f(3), f(4), f(5)));
            s.uv.push(vec2(f(6), f(7)));
        }
        let from = 8 + corners * 32;
        s.faces = (0..faces * 3).map(|i| u32::from(u16::from_le_bytes([bytes[from + i * 2], bytes[from + i * 2 + 1]]))).collect();
        s
    }
}
