//! The living water of the lobby's fountain: it runs down the spire, fills the bowl under it, spills over the lip in eight
//! falls and lands in a pool one sees the bottom of.
//! It lies over the paint of the model, a little under the top of the rim, and keeps a depth, so that the shrine, the posts
//! and the rim stand before it as they should.

use macroquad::models::Vertex;
use macroquad::prelude::*;

use crate::art::{alpha, glow, patch, stamp, unit, Batch, Ink, BEAM, EMBER, GLOW, MIST, RING, SPARK};
use crate::game::TAU;

/// In the measure of the model: how high the water stands, and from where to where it lies.
const LEVEL: f32 = 0.181;
const INNER: f32 = 0.262;
const OUTER: f32 = 0.634;
/// Where the falls leave the bowl, where they land, and how many there are.
const LIP: f32 = 0.312;
const LANDS: f32 = 0.425;
const FALLS: u32 = 8;
/// The water in the bowl: how high it stands and how far out it goes.
const BOWL: (f32, f32) = (0.628, 0.322);
/// The streams down the spire: how many, and from where to where.
const RILLS: u32 = 6;
const SPIRE: (f32, f32) = (1.52, 0.62);
/// How far the fountain is turned from facing straight out.
const TURNED: f32 = -0.24;

/// Draws it over a fountain just drawn at `feet`. `on` puts a place of the model on the screen.
pub fn draw(on: impl Fn(Vec3) -> Vec3, feet: Vec2, tint: Color) {
    let color: [u8; 4] = tint.into();
    let mut out = Batch::new(Ink::Water, None);
    let (sin, cos) = TURNED.sin_cos();
    let turned = |a: f32, r: f32, y: f32| {
        let (x, z) = (a.sin() * r, a.cos() * r);
        vec3(x * cos + z * sin, y, z * cos - x * sin)
    };
    // The pool. The shader is told the place, from which it works out all the rest.
    const AROUND: u16 = 64;
    let (mut points, mut told, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    for (inner, outer, y, kind) in [(INNER, OUTER, LEVEL, 0.0), (0.10, BOWL.1, BOWL.0, 2.0)] {
        let base = points.len() as u16;
        for i in 0..=AROUND {
            let a = TAU * f32::from(i) / f32::from(AROUND);
            for r in [inner, outer] {
                let p = turned(a, r, y);
                points.push(on(p));
                told.push((vec2(p.x, p.z), vec2(kind, 0.0)));
            }
        }
        for i in 0..AROUND {
            let k = base + i * 2;
            for f in [[k, k + 1, k + 3], [k, k + 3, k + 2]] {
                faces.extend([f, [f[0], f[2], f[1]]]);
            }
        }
    }
    // The falls, the farthest first: they are clear enough to see through.
    let mut all: Vec<(bool, u32)> = (0..RILLS).map(|n| (true, n)).chain((0..FALLS).map(|n| (false, n))).collect();
    let away = |&(rill, n): &(bool, u32)| turned(if rill { TAU * n as f32 / RILLS as f32 } else { fall(n) }, if rill { 0.1 } else { 1.0 }, 0.0).z;
    all.sort_by(|a, b| away(a).total_cmp(&away(b)));
    const STEPS: u16 = 8;
    for (rill, n) in all {
        let base = points.len() as u16;
        let a = if rill { TAU * n as f32 / RILLS as f32 } else { fall(n) };
        for j in 0..=STEPS {
            let s = f32::from(j) / f32::from(STEPS);
            // Over the lip it bends and falls free, drawing together as it goes faster; down the spire it clings to the stone.
            let (r, y, half) = if rill {
                let y = SPIRE.0 + (SPIRE.1 - SPIRE.0) * s;
                (0.176 * ((1.92 - y) / 1.32).max(0.0).powf(0.9) + 0.006, y, 0.020 + 0.016 * s)
            } else {
                (LIP + (LANDS - LIP) * s, BOWL.0 + (LEVEL - BOWL.0) * s * s, 0.088 - 0.030 * s)
            };
            for side in [-1.0, 1.0] {
                let (p, q) = (turned(a, r, y), turned(a + TAU / 4.0, half * side, 0.0));
                points.push(on(vec3(p.x + q.x, p.y, p.z + q.z)));
                told.push((vec2(side, s), vec2(1.0, n as f32 + if rill { 20.0 } else { 0.0 })));
            }
        }
        for j in 0..STEPS {
            let k = base + j * 2;
            for f in [[k, k + 1, k + 3], [k, k + 3, k + 2]] {
                faces.extend([f, [f[0], f[2], f[1]]]);
            }
        }
    }
    out.solid(&points, points.len(), &faces, |i| i, |i, position| {
        let (uv, kind) = told[usize::from(i)];
        Vertex { position, uv, color, normal: vec4(kind.x, kind.y, feet.x, feet.y) }
    });
    out.flush();
}

/// Which way each fall comes down: between two posts, not over a window.
fn fall(n: u32) -> f32 {
    TAU * n as f32 / FALLS as f32
}

/// Drops thrown up where the near falls land, and a little mist over them.
pub fn spray(on: impl Fn(Vec3) -> Vec3, size: f32, time: f32) {
    for n in 0..FALLS {
        let a = fall(n) + TURNED;
        let at = vec3(a.sin() * LANDS, LEVEL, a.cos() * LANDS);
        if at.z < 0.05 {
            continue;
        }
        let p = on(at);
        let foot = vec2(p.x, p.y);
        stamp(MIST, foot - vec2(0.0, 5.0 * size), vec2(26.0, 12.0) * size, 0.0, Color::new(0.62, 0.80, 0.84, 0.20 + 0.03 * (time * 3.0 + n as f32).sin()), 0.6, 0.0);
        for i in 0..12u32 {
            let h = n * 31 + i;
            let turn = time * (1.5 + 0.5 * unit(h, 1)) + unit(h, 2);
            let (q, round) = (turn.fract(), h + 97 * turn as u32);
            let out = (unit(round, 3) - 0.5) * 34.0;
            let up = 4.0 * q * (1.0 - q) * (10.0 + 20.0 * unit(round, 4));
            let wide = (1.1 + 1.1 * unit(round, 5)) * size;
            stamp(EMBER, foot + vec2(out * q, (unit(round, 6) - 0.4) * 9.0 * q - up) * size, vec2(wide, wide * 1.3), 0.0, alpha(Color::new(0.78, 0.92, 0.95, 1.0), 0.75 * (1.0 - q * q)), 0.8, 0.2);
        }
    }
}

/// How much a circle on the floor is flattened, as the fountain's own foot is.
const LAID: f32 = 0.70;
/// The colour of the water, as light.
const SHINE: Color = Color::new(0.16, 0.86, 0.80, 1.0);

/// Its aura: the same colour as the water, going round it. `wide` is the half width of the fountain at this size. `front`
/// draws what passes before it, and otherwise what lies on the floor and passes behind.
pub fn aura(feet: Vec2, wide: f32, time: f32, front: bool) {
    let k = wide / 205.0;
    let beat = 0.5 + 0.5 * (time * 1.1).sin();
    let mid = feet - vec2(0.0, 20.0 * k);
    if !front {
        stamp(GLOW, feet, vec2(1.0, LAID) * wide * 1.75, 0.0, alpha(SHINE, 0.34 + 0.08 * beat), 1.0, 0.0);
        stamp(RING, feet, vec2(1.0, LAID) * wide * 1.24, 0.0, alpha(SHINE, 0.55), 1.0, 0.2);
        // Rings that run out from it over the floor, like the ones on the water.
        for i in 0..2 {
            let q = (time * 0.22 + i as f32 * 0.5).fract();
            stamp(RING, feet, vec2(1.0, LAID) * wide * (1.10 + 0.55 * q), 0.0, alpha(SHINE, 0.42 * (1.0 - q) * (q * 8.0).min(1.0)), 1.0, 0.0);
        }
        glow(feet - vec2(0.0, 190.0 * k), 130.0 * k, 230.0 * k, alpha(SHINE, 0.20 + 0.05 * beat));
    }
    // Three streams of light that circle it, one above the other, each trailing off behind its head.
    const LONG: usize = 30;
    for i in 0..3u32 {
        let n = i as f32;
        let way = if i == 1 { -1.0 } else { 1.0 };
        let head = way * time * (0.75 + 0.12 * n) + n * TAU / 3.0;
        let at = |a: f32| {
            let r = wide * (1.18 - 0.13 * n) + 6.0 * k * (a * 3.0 + time).sin();
            mid + vec2(a.cos() * r, a.sin() * r * LAID - (12.0 + 34.0 * n + 9.0 * (a * 2.0 + time * 0.8).sin()) * k)
        };
        for j in 0..LONG {
            let (a, b) = (head - way * j as f32 * 0.075, head - way * (j + 1) as f32 * 0.075);
            if (a.sin() >= 0.0) == front {
                let left = |j: usize| (1.0 - j as f32 / LONG as f32).powf(1.4);
                let (p, q) = (at(a), at(b));
                let side = (q - p).normalize_or_zero().perp() * 11.0 * k;
                let (x, y) = (alpha(SHINE, 0.85 * left(j)), alpha(SHINE, 0.85 * left(j + 1)));
                let (u, v) = (0.35 + 0.65 * left(j), 0.35 + 0.65 * left(j + 1));
                patch(BEAM, [p - side * u, q - side * v, q + side * v, p + side * u], [x, y, y, x], 1.0, 0.4);
            }
        }
        if (head.sin() >= 0.0) == front {
            glow(at(head), 20.0 * k, 20.0 * k, alpha(SHINE, 0.75));
        }
    }
    // Motes that rise as they go round.
    for i in 0..26u32 {
        let age = (time * (0.10 + 0.08 * unit(i, 1)) + unit(i, 2)).fract();
        let a = unit(i, 3) * TAU + time * (0.30 + 0.25 * unit(i, 4));
        if (a.sin() >= 0.0) == front {
            let r = wide * (0.98 + 0.26 * unit(i, 5));
            let size = (2.6 + 2.6 * unit(i, 6)) * k;
            stamp(SPARK, feet + vec2(a.cos() * r, a.sin() * r * LAID - age * 190.0 * k), vec2(size, size), 0.0, alpha(SHINE, (age * 6.0).min(1.0) * (1.0 - age)), 1.0, 0.8);
        }
    }
}
