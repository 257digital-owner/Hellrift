//! The Pilgrim's Gate as the painting has it, built all the way round: two piers and a pointed arch,
//! ribs of bone, the crown of nails with its purple shard, the toll bell and the chains.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::shape::Shape;

/// Half the width of the way through.
pub const HALF_WAY: f32 = 2.1;
/// Where the straight piers end and the arch begins.
const SPRING: f32 = 3.0;
/// The height of the arch's point.
const PEAK: f32 = 4.9;

/// The gate in three parts, each drawn its own way.
pub struct Arch {
    pub stone: Shape,
    pub bone: Shape,
    /// Iron, candles and whatever shines.
    pub rest: Shape,
}

/// Something round through these places, thicker at one end than the other.
fn tube(s: &mut Shape, points: &[Vec3], thick: (f32, f32), sides: usize) {
    let n = points.len() - 1;
    let along = |i: usize| (points[(i + 1).min(n)] - points[i.saturating_sub(1)]).normalize_or(Vec3::Y);
    let on = |i: usize, k: usize| {
        let (d, r) = (along(i), thick.0 + (thick.1 - thick.0) * i as f32 / n as f32);
        let x = d.cross(if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize_or(Vec3::X);
        let y = d.cross(x);
        let a = k as f32 * TAU / sides as f32;
        points[i] + (x * a.cos() + y * a.sin()) * r
    };
    for i in 0..n {
        for k in 0..sides {
            let (u, v, t) = (k as f32 / sides as f32, (k + 1) as f32 / sides as f32, i as f32 * 0.3);
            s.quad([on(i, k), on(i, k + 1), on(i + 1, k + 1), on(i + 1, k)], [vec2(u, t), vec2(v, t), vec2(v, t + 0.3), vec2(u, t + 0.3)]);
        }
    }
}

/// The inner edge of the way through, from the foot of one side to the point of the arch.
fn inner(side: f32, k: f32) -> Vec2 {
    if k < 0.5 {
        vec2(side * HALF_WAY, SPRING * k * 2.0)
    } else {
        let a = (k - 0.5) * PI;
        vec2(side * HALF_WAY * a.cos(), SPRING + (PEAK - SPRING) * a.sin())
    }
}

/// A chain hanging from one place to another, its links turned one across the next.
fn chain(s: &mut Shape, from: Vec3, to: Vec3, sag: f32, links: usize) {
    let at = |k: f32| from.lerp(to, k) - Vec3::Y * sag * 4.0 * k * (1.0 - k);
    for i in 0..links {
        let (a, b) = (at(i as f32 / links as f32), at((i + 1) as f32 / links as f32));
        let (mid, d) = ((a + b) / 2.0, (b - a).normalize_or(Vec3::Y));
        let x = d.cross(if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize_or(Vec3::X);
        let across = if i % 2 == 0 { x } else { d.cross(x) };
        let long = a.distance(b) * 0.68;
        let ring: Vec<Vec3> = (0..=8).map(|k| k as f32 / 8.0 * TAU).map(|t| mid + d * t.cos() * long + across * t.sin() * 0.085).collect();
        tube(s, &ring, (0.028, 0.028), 4);
    }
}

/// Builds the gate with its middle on the ground here, facing south.
pub fn gate(at: Vec3) -> Arch {
    let p = |x: f32, y: f32, z: f32| at + vec3(x, y, z);
    let (mut stone, mut bone, mut rest) = (Shape::default(), Shape::default(), Shape::default());

    // The piers, and the wall filled in between the arch and its square head.
    for side in [-1.0f32, 1.0] {
        let x = side * (HALF_WAY + 0.65);
        stone.block(p(x, 0.18, 0.0), vec3(0.85, 0.18, 0.75), 2.0);
        stone.block(p(x, 2.7, 0.0), vec3(0.65, 2.7, 0.55), 2.0);
        stone.block(p(x, 5.55, 0.0), vec3(0.78, 0.16, 0.68), 2.0);
        for k in [-0.45, 0.1, 0.55] {
            stone.block(p(x + k * 0.9, 5.95, 0.0), vec3(0.17, 0.25, 0.55), 2.0);
        }
    }
    const STEPS: usize = 12;
    for side in [-1.0f32, 1.0] {
        for i in 0..STEPS {
            let (a, b) = (inner(side, 0.5 + 0.5 * i as f32 / STEPS as f32), inner(side, 0.5 + 0.5 * (i + 1) as f32 / STEPS as f32));
            let (lo, hi) = if side > 0.0 { (b, a) } else { (a, b) };
            for z in [0.45f32, -0.45] {
                let c = [p(lo.x, lo.y, z), p(hi.x, hi.y, z), p(hi.x, 5.7, z), p(lo.x, 5.7, z)];
                let c = if z > 0.0 { c } else { [c[1], c[0], c[3], c[2]] };
                stone.quad(c, c.map(|v| vec2(v.x, -v.y) / 2.0));
            }
            // The underside of the arch.
            let c = [p(lo.x, lo.y, -0.45), p(hi.x, hi.y, -0.45), p(hi.x, hi.y, 0.45), p(lo.x, lo.y, 0.45)];
            stone.quad(c, [Vec2::ZERO, Vec2::X * 0.2, vec2(0.2, 0.5), Vec2::Y * 0.5]);
        }
    }
    stone.block(p(0.0, 5.85, 0.0), vec3(HALF_WAY, 0.18, 0.55), 2.0);
    stone.dye(Color::srgb(0.46, 0.42, 0.52));

    // A rim of bone along the way through, and ribs that wrap round each pier.
    for side in [-1.0f32, 1.0] {
        let rim: Vec<Vec3> = (0..=20).map(|k| inner(side, k as f32 / 20.0)).map(|v| p(v.x * 0.99, v.y, 0.62)).collect();
        tube(&mut bone, &rim, (0.20, 0.13), 7);
        for i in 0..7 {
            let k = i as f32 / 6.0;
            let from = inner(side, 0.10 + 0.82 * k);
            let out = vec2(side * (HALF_WAY + 2.0 - 0.5 * k * k), from.y + 0.25 + 0.9 * k);
            let rib: Vec<Vec3> = (0..=10)
                .map(|j| {
                    let t = j as f32 / 10.0;
                    let v = from.lerp(out, t);
                    p(v.x, v.y + (t * PI).sin() * 0.45, 0.50 + (t * PI).sin() * 0.55 - t * t * 0.6)
                })
                .collect();
            tube(&mut bone, &rib, (0.26, 0.05), 8);
        }
        // Its foot spread on the ground like a claw.
        for z in [0.9f32, -0.2] {
            let foot: Vec<Vec3> = (0..=8).map(|j| j as f32 / 8.0).map(|t| p(side * (HALF_WAY + 0.4 + 1.5 * t), 1.5 * (1.0 - t) * (1.0 - t) + 0.08, 0.55 + z * t)).collect();
            tube(&mut bone, &foot, (0.22, 0.05), 6);
        }
    }
    bone.dye(Color::srgb(0.62, 0.53, 0.42));

    // The crown: a ring of bone, and eight nails driven in toward the shard.
    let crown = p(0.0, 6.25, 0.55);
    let ring: Vec<Vec3> = (0..=24).map(|k| k as f32 / 24.0 * TAU).map(|a| crown + vec3(a.cos(), a.sin(), 0.0) * 1.25).collect();
    tube(&mut bone, &ring, (0.20, 0.20), 7);
    bone.dye(Color::srgb(0.56, 0.48, 0.39));
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0 + TAU / 16.0;
        let d = vec3(a.cos(), a.sin(), 0.0);
        let z = Vec3::Z * 0.22;
        tube(&mut rest, &[crown + d * 1.85 + z, crown + d * 1.72 + z], (0.16, 0.16), 6);
        tube(&mut rest, &[crown + d * 1.74 + z, crown + d * 0.28 + z], (0.09, 0.008), 4);
    }
    rest.dye(Color::srgb(0.16, 0.13, 0.20));
    // The shard: a jagged splinter of light, and sparks of it on the nails.
    let jag = [(0.0, 0.85), (-0.16, 0.38), (0.10, 0.10), (-0.12, -0.28), (0.02, -0.80)];
    let bolt: Vec<Vec3> = jag.iter().map(|&(x, y)| crown + vec3(x, y, 0.36)).collect();
    tube(&mut rest, &bolt, (0.10, 0.03), 4);
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0 + TAU / 16.0;
        let d = vec3(a.cos(), a.sin(), 0.0);
        tube(&mut rest, &[crown + d * 0.16 + Vec3::Z * 0.30, crown + d * 0.55 + Vec3::Z * 0.30], (0.035, 0.005), 4);
    }
    rest.shine(vec3(1.5, 0.12, 4.2));

    // The toll bell on its chain, and the chains slung across the way.
    let bell = p(0.0, 3.25, 0.75);
    chain(&mut rest, crown + vec3(0.0, -1.25, 0.15), bell + Vec3::Y * 0.82, 0.0, 8);
    for side in [-1.0f32, 1.0] {
        chain(&mut rest, p(side * HALF_WAY, 3.1, 0.85), p(-side * HALF_WAY * 0.15, 1.35, 0.85), 0.25, 14);
        chain(&mut rest, p(side * (HALF_WAY + 0.1), 3.6, 0.75), bell + vec3(side * 0.12, 0.85, 0.0), 0.3, 11);
    }
    rest.dye(Color::srgb(0.22, 0.19, 0.24));
    // The bell's shape, from its lip to its crown.
    let shape = [(0.0, 0.56), (0.10, 0.49), (0.28, 0.40), (0.58, 0.33), (0.70, 0.24), (0.76, 0.03)];
    for w in shape.windows(2) {
        rest.drum(16, 1.0, (bell + Vec3::Y * w[0].0, w[0].1), (bell + Vec3::Y * w[1].0, w[1].1), 0.0);
    }
    rest.turned(bell + Vec3::Y * 0.80, vec3(0.12, 0.08, 0.08), 1.0, Quat::IDENTITY);
    rest.turned(bell + Vec3::Y * 0.02, vec3(0.07, 0.12, 0.07), 1.0, Quat::IDENTITY);
    rest.dye(Color::srgb(0.62, 0.46, 0.22));

    // Candles at the foot of each pier.
    for side in [-1.0f32, 1.0] {
        for k in 0..7 {
            let (x, z, h) = (side * (HALF_WAY + 0.2 + 0.17 * k as f32), 0.85 + 0.12 * (k % 3) as f32, 0.18 + 0.07 * (k * 5 % 4) as f32);
            rest.drum(6, 1.0, (p(x, 0.0, z), 0.05), (p(x, h, z), 0.045), 0.0);
            rest.dye(Color::srgb(0.90, 0.84, 0.70));
            rest.drum(5, 1.0, (p(x, h + 0.02, z), 0.028), (p(x, h + 0.13, z), 0.004), 0.0);
            rest.shine(vec3(8.0, 2.6, 0.5));
        }
    }
    Arch { stone, bone, rest }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gate_is_whole_solid_and_leaves_the_way_open() {
        let a = gate(Vec3::ZERO);
        for s in [&a.stone, &a.bone, &a.rest] {
            assert!(!s.at.is_empty() && s.at.len() == s.out.len() && s.at.len() == s.uv.len());
            assert!(s.faces.iter().all(|&i| (i as usize) < s.at.len()));
            assert!(s.at.iter().all(|p| p.is_finite() && p.y > -0.3 && p.y < 9.0));
            // Somebody a man's height walks through the middle without touching it.
            assert!(s.at.iter().all(|p| p.x.abs() > HALF_WAY - 0.45 || p.y > 1.0), "something bars the way");
        }
        // It has depth from front to back: not a flat picture stood up.
        let (near, far) = a.stone.at.iter().fold((f32::MIN, f32::MAX), |m, p| (m.0.max(p.z), m.1.min(p.z)));
        assert!(near - far > 1.0);
    }
}
