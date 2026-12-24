//! What the body does in a fight. The blows are those of the 2D game (`src/solid.rs` there), joint
//! for joint: drawn back, whipped through, carried past and brought home.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::camera::ease;
use crate::hero::{ARM, BODY, BONES, CAPE, CHEST, FORE, HEAD, HELD, LEG, LIMB, SHIN, TALL};
use crate::step::Foot;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Blow {
    /// Down and across, and back the other way.
    #[default]
    Cut,
    BackCut,
    /// Drawn back to the hip and driven straight out.
    Thrust,
    /// Both arms, from over the head to the ground.
    Smash,
    /// Both hands gather, then push out ahead.
    Cast,
    /// Jaws first, every limb with them.
    Bite,
    /// Crouched behind the spear.
    Charge,
    /// Right round on the spot, arms out.
    Spin,
}

/// What a figure is in the middle of besides walking.
#[derive(Clone, Copy, Default)]
pub struct Act {
    /// How far through a blow, 0 to 1; 0 is none.
    pub swing: f32,
    pub blow: Blow,
    /// 1 when just struck, falling to 0.
    pub reel: f32,
    /// How far over backwards.
    pub fallen: f32,
    /// How far through a roll.
    pub tumble: f32,
    /// How deep it still is in the floor, in metres.
    pub under: f32,
    /// How far up the shield is, 0 to 1.
    pub guard: f32,
    /// How far off the floor it is, in metres, and whether it was thrown there: 0 to 1.
    pub air: f32,
    pub tossed: f32,
    /// How badly it is reeling, and which way it leans just now.
    pub daze: f32,
    pub sway: f32,
}

/// What a fight adds to a pose.
pub struct Posture {
    pub turn: [Vec3; BONES],
    pub root: Vec3,
    pub feet: [Foot; 2],
    pub sink: f32,
    /// How far the hips go ahead of the feet, and how far the whole figure is lifted.
    pub drive: f32,
    pub lift: f32,
    /// How far each leg is let off standing.
    pub loose: [f32; 2],
    /// The height it turns head over heels about.
    pub about: f32,
}

/// `twin` is for whoever strikes with either hand, `run` how fast they are going.
pub fn posture(a: &Act, run: f32, twin: bool) -> Posture {
    let mut p = Posture { turn: [Vec3::ZERO; BONES], root: Vec3::ZERO, feet: [Foot::default(); 2], sink: 0.0, drive: 0.0, lift: 0.0, loose: [0.0; 2], about: 0.0 };
    if a.swing > 0.0 && a.fallen <= 0.0 {
        blow(a, run, twin, &mut p);
    }
    if a.guard > 0.0 && a.fallen <= 0.0 && a.tumble <= 0.0 {
        // Behind the shield: the left arm across, the knees bent.
        let k = a.guard;
        p.turn[ARM[0]] += vec3(-1.25, 0.0, -0.35) * k;
        p.turn[FORE[0]].x -= 1.35 * k;
        p.turn[ARM[1]] += vec3(0.25, 0.0, -0.20) * k;
        p.turn[CHEST] += vec3(0.16, -0.30, 0.0) * k;
        p.turn[HEAD].x += 0.08 * k;
        p.feet[0].ahead += 0.09 * k;
        p.feet[1].ahead -= 0.09 * k;
        p.sink += 0.05 * k;
    }
    if a.reel > 0.0 && a.fallen <= 0.0 {
        let k = a.reel;
        p.root.x -= 0.26 * k;
        p.turn[HEAD].x -= 0.36 * k;
        p.turn[ARM[0]].z += 0.35 * k;
        p.turn[ARM[1]].z -= 0.35 * k;
        p.feet[1].ahead -= 0.10 * k;
        p.sink += 0.025 * k;
        p.drive -= 0.030 * k;
    }
    if a.daze > 0.0 && a.fallen <= 0.0 && a.tossed <= 0.0 {
        // Bent over, arms hanging, not sure where the floor is.
        let k = a.daze;
        p.turn[CHEST] += vec3(0.42, 0.0, 0.14 * a.sway) * k;
        p.turn[HEAD] += vec3(0.38, 0.25 * a.sway, 0.0) * k;
        p.root.z += 0.09 * a.sway * k;
        for (s, side) in [(0, 1.0), (1, -1.0)] {
            p.turn[ARM[s]] += vec3(0.30 + 0.10 * a.sway * side, 0.0, side * 0.12) * k;
            p.turn[FORE[s]].x -= 0.25 * k;
            p.feet[s].ahead += side * 0.05 * k;
        }
        p.sink += 0.045 * k;
    }
    if a.tossed > 0.0 && a.fallen <= 0.0 {
        // Off its feet: thrown back, everything flying.
        let k = a.tossed;
        p.root.x -= 0.85 * k;
        p.loose = [k; 2];
        p.turn[HEAD].x -= 0.35 * k;
        for (s, side) in [(0, 1.0), (1, -1.0)] {
            p.turn[ARM[s]] += vec3(-0.9, 0.0, side * 1.1) * k;
            p.turn[LEG[s]].x -= if s == 0 { 0.95 } else { 0.45 } * k;
            p.turn[SHIN[s]].x += if s == 0 { 0.9 } else { 0.5 } * k;
        }
    }
    if a.fallen > 0.0 {
        // Over backwards, limbs loose.
        let k = ease(a.fallen);
        p.root.x -= 1.50 * k;
        p.lift += 0.13 * k;
        p.loose = [k; 2];
        for (s, side) in [(0, 1.0), (1, -1.0)] {
            p.turn[ARM[s]] += vec3(0.35, 0.0, side * 0.95) * k;
            p.turn[LEG[s]].z += side * 0.16 * k;
            p.turn[SHIN[s]].x += 0.35 * k * if s == 0 { 1.0 } else { 0.3 };
        }
        for i in 0..6 {
            p.turn[LIMB + i].z += if i % 2 == 0 { 0.7 } else { -0.7 } * k;
        }
    }
    if a.tumble > 0.0 {
        // Head over heels, curled up small.
        let k = (a.tumble * PI).sin().max(0.0).sqrt();
        p.loose = [k; 2];
        p.about = TALL * 0.30;
        p.root.x += TAU * ease(a.tumble);
        p.lift -= 0.10 * TALL * k;
        for s in 0..2 {
            p.turn[LEG[s]].x -= 1.9 * k;
            p.turn[SHIN[s]].x += 2.1 * k;
            p.turn[ARM[s]].x -= 1.2 * k;
            p.turn[FORE[s]].x -= 1.3 * k;
        }
        p.turn[CHEST].x += 0.75 * k;
        p.turn[HEAD].x += 0.45 * k;
        p.turn[CAPE].x += 0.5 * k;
    }
    p
}

fn blow(a: &Act, run: f32, twin: bool, p: &mut Posture) {
    let t = a.swing;
    let x = ((t - 0.18) / 0.18).clamp(0.0, 1.0);
    let past = ((t - 0.36) / 0.22).clamp(0.0, 1.0);
    let (cock, sweep, home) = (ease(t / 0.18), x * x * (3.0 - 2.0 * x) + 0.09 * (past * PI).sin(), ease((t - 0.66) / 0.34));
    let on = cock * (1.0 - home);
    // From here to there as the blow goes through, and only while it is on.
    let go = |from: f32, to: f32| (from + (to - from) * sweep) * on;
    let punch = (sweep.clamp(0.0, 1.0) * PI).sin().max(0.0) * on;
    // A runner keeps running under the blow; someone standing puts their legs into it.
    let set = 1.0 - (run * 1.5).min(0.92);
    // The hips go first, then the trunk, then the arm.
    let early = ease((t - 0.12) / 0.18);
    let lead = |from: f32, to: f32| (from + (to - from) * early) * on;
    let Posture { turn, root, feet, sink, drive, lift, .. } = p;
    let mut step = |fore: usize, deep: f32| {
        let (back, deep) = (1 - fore, deep * set);
        // The weight sinks onto the back leg, the front foot steps out, and the hips drive after it.
        feet[fore].ahead += lead(-0.02, 0.155) * deep;
        feet[fore].up += 0.050 * (early * PI).sin() * on * deep;
        feet[back].ahead -= lead(0.05, 0.110) * deep;
        feet[back].roll += lead(0.0, 0.50) * deep;
        *sink += lead(0.030, 0.052) * deep;
        *drive += lead(-0.045, 0.060) * deep;
    };
    match a.blow {
        Blow::Spin => {
            root.y += TAU * ease((t - 0.08) / 0.74);
            for (s, side) in [(0, 1.0), (1, -1.0)] {
                turn[ARM[s]].z += side * 1.25 * on;
                turn[ARM[s]].x -= 0.35 * on;
                turn[FORE[s]].x -= 0.25 * on;
            }
            turn[CHEST].x += 0.12 * on;
            *sink += 0.04 * on * set;
        }
        Blow::Bite => {
            root.x += go(-0.45, 0.55);
            *lift += go(0.22, -0.08);
            for i in 0..4 {
                let k = if i % 2 == 0 { 1.0 } else { -1.0 };
                turn[LIMB + i] += vec3(go(0.30, -0.95), 0.0, k * go(0.55, -0.30));
            }
        }
        Blow::Cast => {
            turn[ARM[0]].x -= go(0.5, 1.60);
            turn[FORE[0]].x -= go(1.8, 0.05);
            turn[ARM[1]].x -= go(0.2, 1.05);
            turn[FORE[1]].x -= go(1.3, 0.4);
            turn[HELD[1]].x += go(0.9, 0.9);
            turn[CHEST] += vec3(go(-0.24, 0.28), lead(0.45, -0.45), 0.0);
            step(0, 0.7);
        }
        Blow::Smash => {
            for (s, side) in [(0, 1.0), (1, -1.0)] {
                turn[ARM[s]].x -= go(2.30, 0.70);
                turn[FORE[s]].x -= go(1.20, 0.05);
                turn[ARM[s]].z -= side * go(0.10, 0.22);
            }
            turn[CHEST].x += go(-0.30, 0.55);
            turn[HEAD].x += go(0.15, -0.35);
            *lift += go(0.03, 0.0);
            step(0, 1.25);
        }
        Blow::Thrust | Blow::Charge => {
            turn[ARM[1]].x -= go(-0.75, 1.62);
            turn[FORE[1]].x -= go(1.90, 0.02);
            turn[HELD[1]].x += 1.45 * on;
            turn[ARM[0]].x -= go(1.10, -0.35);
            turn[FORE[0]].x -= go(1.10, 1.40);
            turn[CHEST] += vec3(go(-0.06, 0.30), lead(0.55, -0.40), 0.0);
            turn[BODY].y += lead(0.25, -0.25);
            turn[HEAD].y -= go(0.60, -0.40);
            step(0, 1.30);
        }
        // Backhanded, low to high, by whoever has only the one weapon.
        Blow::BackCut if !twin => {
            turn[ARM[1]].x -= go(0.70, 1.95);
            turn[FORE[1]].x -= go(1.35, 0.10);
            turn[ARM[1]].z -= go(-0.75, 0.95);
            turn[ARM[0]].x += go(0.45, -0.35);
            turn[CHEST] += vec3(go(0.30, -0.12), lead(-0.62, 0.60), 0.0);
            turn[BODY].y += lead(-0.28, 0.30);
            turn[HEAD].y -= go(-0.65, 0.65);
            step(0, 1.0);
        }
        Blow::Cut | Blow::BackCut => {
            let (s, o, k) = if a.blow == Blow::BackCut { (0, 1, 1.0) } else { (1, 0, -1.0) };
            turn[ARM[s]].x -= go(2.00, 0.75);
            turn[FORE[s]].x -= go(1.35, 0.05);
            turn[ARM[s]].z += k * go(0.65, -0.65);
            turn[ARM[o]].x += go(-0.45, 0.65);
            turn[CHEST] += vec3(go(-0.14, 0.38), k * lead(-0.62, 0.65), 0.0);
            turn[BODY].y += k * lead(-0.28, 0.32);
            turn[HEAD].y -= k * go(-0.65, 0.68);
            step(o, 1.0);
        }
    }
    root.x += go(-0.07, 0.13) * set * punch.max(0.4);
}
