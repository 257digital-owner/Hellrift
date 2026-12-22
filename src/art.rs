//! Drawing helpers: colour maths, stable hashing, mesh batching and textures.
//!
//! Nothing here calls `rand`, so visuals can never change spawns or loot.

use macroquad::prelude::*;

use crate::actors::Cast;

/// Textures built at start-up.
pub struct Art {
    pub grain: Texture2D,
    /// Heroes, monsters and props.
    pub cast: Cast,
}

impl Art {
    pub fn new() -> Self {
        const N: usize = 256;
        let mut px = vec![0u8; N * N * 4];
        for y in 0..N {
            for x in 0..N {
                let (fx, fy) = (x as f32, y as f32);
                let n = noise(fx / 32.0, fy / 32.0) * 0.45
                    + noise(fx / 8.0, fy / 8.0) * 0.35
                    + noise(fx / 2.0, fy / 2.0) * 0.20;
                // Fine pits, and a few hairline scratches.
                let pit = ((noise(fx / 3.0 + 40.0, fy / 3.0) - 0.68).max(0.0) * 2.4).min(0.36);
                let vein = (1.0 - (noise(fx / 22.0, fy / 22.0 + 90.0) - 0.5).abs() * 38.0).max(0.0) * 0.28;
                let v = ((92.0 + n * 163.0) * (1.0 - pit) * (1.0 - vein)) as u8;
                px[(y * N + x) * 4..][..4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        Self { grain: Texture2D::from_rgba8(N as u16, N as u16, &px), cast: Cast::new() }
    }
}

/// Integer hash of two coordinates: the same input always looks the same.
pub fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

/// A value in 0..1 taken from a hash; `salt` picks an independent one.
pub fn unit(h: u32, salt: u32) -> f32 {
    (hash(h as i32, salt as i32) & 0xFFFF) as f32 / 65535.0
}

/// Smooth value noise in 0..1.
fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let v = |dx: i32, dy: i32| unit(hash(ix + dx, iy + dy), 7);
    let top = v(0, 0) + (v(1, 0) - v(0, 0)) * sx;
    let bottom = v(0, 1) + (v(1, 1) - v(0, 1)) * sx;
    top + (bottom - top) * sy
}

pub const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::new(r, g, b, 1.0)
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

pub fn scale(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

/// Collects quads and draws them in as few calls as possible.
pub struct Batch {
    mesh: Mesh,
}

impl Batch {
    /// macroquad cuts off any single draw at 5000 indices, so flush before that.
    const MAX_INDICES: usize = 4800;

    pub fn new(texture: Option<Texture2D>) -> Self {
        Self { mesh: Mesh { vertices: Vec::new(), indices: Vec::new(), texture } }
    }

    /// Corners go clockwise. `uv` is the texture region as (left, top, width, height).
    pub fn quad(&mut self, p: [Vec2; 4], c: [Color; 4], uv: (f32, f32, f32, f32)) {
        if self.mesh.indices.len() + 6 > Self::MAX_INDICES {
            self.flush();
        }
        let (u, v, w, h) = uv;
        let uvs = [vec2(u, v), vec2(u + w, v), vec2(u + w, v + h), vec2(u, v + h)];
        let base = self.mesh.vertices.len() as u16;
        for i in 0..4 {
            self.mesh.vertices.push(Vertex::new2(vec3(p[i].x, p[i].y, 0.0), uvs[i], c[i]));
        }
        self.mesh
            .indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn flush(&mut self) {
        if !self.mesh.indices.is_empty() {
            draw_mesh(&self.mesh);
            self.mesh.vertices.clear();
            self.mesh.indices.clear();
        }
    }
}

/// An elliptical ring whose colour fades from the inner edge to the outer edge.
pub fn ring(batch: &mut Batch, at: Vec2, inner: Vec2, outer: Vec2, ci: Color, co: Color) {
    const SIDES: usize = 32;
    let dir = |i: usize| {
        let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        vec2(a.cos(), a.sin())
    };
    for i in 0..SIDES {
        let (a, b) = (dir(i), dir(i + 1));
        batch.quad(
            [at + a * inner, at + b * inner, at + b * outer, at + a * outer],
            [ci, ci, co, co],
            (0.0, 0.0, 0.1, 0.1),
        );
    }
}

/// A soft round light bloom, brightest in the middle.
pub fn glow(at: Vec2, rx: f32, ry: f32, color: Color) {
    let mut batch = Batch::new(None);
    let mid = alpha(color, color.a * 0.45);
    ring(&mut batch, at, Vec2::ZERO, vec2(rx, ry) * 0.45, color, mid);
    ring(&mut batch, at, vec2(rx, ry) * 0.45, vec2(rx, ry), mid, alpha(color, 0.0));
    batch.flush();
}

/// Text with a dark drop shadow so it reads over any floor.
pub fn shadow_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let off = (size / 16.0).max(1.0);
    draw_text(text, x + off, y + off, size, Color::new(0.0, 0.0, 0.0, 0.85 * color.a));
    draw_text(text, x, y, size, color);
}

/// Shadowed text centred on `x`.
pub fn centered_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let w = measure_text(text, None, size as u16, 1.0).width;
    shadow_text(text, x - w / 2.0, y, size, color);
}
