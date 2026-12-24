//! The figures. Their joints are turned by the same rules as in the 2D game (`src/solid.rs`,
//! `src/gait.rs` and `src/step.rs` there), so the Paladin walks here exactly as he does in it.

use std::f32::consts::{PI, TAU};

use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use crate::camera::{Cameras, heading, short};
use crate::pad::Pad;
use crate::picture;
use crate::step::{Foot, Stride, bend};
use crate::town::Town;

/// The joints a figure may have, by the names in its file.
const JOINTS: [&str; BONES] = [
    "body", "chest", "head", "arm_l", "arm_r", "forearm_l", "forearm_r", "held_l", "held_r", "leg_l", "leg_r", "shin_l", "shin_r", "cape", "foot_l", "foot_r",
];
const BODY: usize = 0;
const CHEST: usize = 1;
const HEAD: usize = 2;
const ARM: [usize; 2] = [3, 4];
const FORE: [usize; 2] = [5, 6];
const HELD: [usize; 2] = [7, 8];
const LEG: [usize; 2] = [9, 10];
const SHIN: [usize; 2] = [11, 12];
const CAPE: usize = 13;
/// Cut from the shins by `tools/feet.py`, as the 2D game does for itself.
const FOOT: [usize; 2] = [14, 15];
const BONES: usize = 16;

/// How high the ankle is, and how far the toes and the heel are from it, in heights of the figure.
const ANKLE: f32 = 0.050;
const TOE: f32 = 0.066;
const HEEL: f32 = 0.022;

/// How tall a figure is, and how fast the Paladin runs: 214 of the 2D game's steps a second,
/// where a hero stands 102 high.
const TALL: f32 = 1.9;
const SPEED: f32 = 214.0 / 102.0 * TALL;
/// How wide a berth he needs.
pub const BODY_WIDE: f32 = 0.42;

/// Whoever stands here, and how they are moving.
#[derive(Component, Default)]
pub struct Figure {
    pub at: Vec3,
    pub yaw: f32,
    walk: f32,
    run: f32,
    surge: f32,
    bank: f32,
    /// Sets the idle ones breathing out of step.
    salt: f32,
}

impl Figure {
    pub fn new(at: Vec3, yaw: f32, salt: f32) -> Self {
        Self { at, yaw, salt, ..default() }
    }
}

/// The one being played.
#[derive(Component)]
pub struct Player {
    pub at: Vec3,
    pub yaw: f32,
    pub going: Vec3,
}

/// The joints of a figure once its file has arrived, and where each hangs from the one before it.
#[derive(Component)]
pub struct Rig {
    joints: [Option<Entity>; BONES],
    hang: [Vec3; BONES],
}

/// Finds the joints of a figure that has just appeared.
pub fn string_up(
    ready: On<WorldInstanceReady>,
    children: Query<&Children>,
    nodes: Query<(&Name, &Transform)>,
    skins: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let mut rig = Rig { joints: [None; BONES], hang: [Vec3::ZERO; BONES] };
    let mut paintings = Vec::new();
    for e in children.iter_descendants(ready.entity) {
        if let Ok((name, place)) = nodes.get(e)
            && let Some(i) = JOINTS.iter().position(|j| *j == name.as_str())
        {
            (rig.joints[i], rig.hang[i]) = (Some(e), place.translation);
        }
        if let Ok(skin) = skins.get(e)
            && let Some(mut m) = materials.get_mut(skin.id())
        {
            m.reflectance = 0.25;
            // The shading is in the paint already, so some of it shows whatever the light.
            if m.emissive == LinearRgba::BLACK {
                m.emissive = LinearRgba::rgb(0.34, 0.33, 0.38);
                m.emissive_texture = m.base_color_texture.clone();
            }
            if let Some(painting) = &m.base_color_texture {
                paintings.push(painting.id());
            }
        }
    }
    for id in paintings {
        if let Some(mut image) = images.get_mut(id) {
            picture::shrink(&mut image);
        }
    }
    commands.entity(ready.entity).insert(rig);
}

/// Moves the player over the ground.
pub fn walk(pad: Res<Pad>, time: Res<Time>, cameras: Res<Cameras>, town: Res<Town>, mut player: Single<&mut Player>) {
    let dt = time.delta_secs().min(0.05);
    let p = &mut **player;
    let want = cameras.basis.way(pad.stick) * SPEED;
    // Quick to start, quicker to stop.
    let grip = if want == Vec3::ZERO { 18.0 } else { 13.0 };
    p.going += (want - p.going) * (dt * grip).min(1.0);
    let was = vec2(p.at.x, p.at.z);
    let at = town.ground.slide(was, was + vec2(p.going.x, p.going.z) * dt, BODY_WIDE);
    p.at = vec3(at.x, 0.0, at.y);
    if want != Vec3::ZERO {
        let off = short(want.x.atan2(want.z) - p.yaw);
        p.yaw = short(p.yaw + off * (1.0 - (-dt * 12.0).exp()));
    }
}

/// Puts the played figure where the player is, and keeps its legs in step with the ground it covers.
pub fn stride(time: Res<Time>, player: Single<&Player>, mut figure: Single<&mut Figure, With<Played>>) {
    let dt = time.delta_secs().clamp(0.0001, 0.05);
    let (f, p) = (&mut **figure, &**player);
    let gone = p.at - f.at;
    f.at = p.at;
    let off = short(p.yaw - f.yaw);
    f.yaw = p.yaw;
    let lean = (off / dt * 0.06 * f.run).clamp(-0.6, 0.6);
    f.bank += (lean - f.bank) * (1.0 - (-dt * 9.0).exp());
    let pace = gone.length() / dt;
    let goal = if pace > 0.25 { (pace / (TALL * 1.70)).clamp(0.12, 1.0) } else { 0.0 };
    f.surge += ((goal - f.run).clamp(-1.0, 1.0) - f.surge) * (1.0 - (-dt * 10.0).exp());
    f.run += (goal - f.run) * (1.0 - (-dt * if goal > f.run { 15.0 } else { 11.0 }).exp());
    if f.run < 0.004 {
        // The next step begins with the feet together.
        (f.run, f.walk) = (0.0, (f.walk / PI).round() * PI);
        return;
    }
    let way = if gone.dot(heading(p.yaw)) < -0.25 * gone.length() { -1.0 } else { 1.0 };
    f.walk += way * pace.max(SPEED * 0.12) * dt / (TALL * Stride::new(f.run).long);
}

#[derive(Component)]
pub struct Played;

/// What a figure is doing: how far every joint has turned about its x, y and z axes, the whole
/// figure, where its feet are to be, and how far its hips are below their place.
struct Pose {
    turn: [Vec3; BONES],
    root: Vec3,
    feet: [Foot; 2],
    sink: f32,
}

fn pose(f: &Figure, time: f32) -> Pose {
    let mut turn = [Vec3::ZERO; BONES];
    let (run, t, w) = (f.run, time + f.salt, f.walk);
    let rest = 1.0 - run;

    // Breathing, and weight shifting from foot to foot over feet that stay put.
    turn[CHEST].x += 0.022 * rest * (t * 1.9).sin();
    turn[CHEST].y += 0.035 * rest * (t * 0.7).sin();
    turn[HEAD].y += 0.09 * rest * (t * 0.45).sin();
    turn[BODY].z += 0.018 * rest * (t * 0.62).sin();
    turn[CHEST].z -= 0.022 * rest * (t * 0.62).sin();
    for (s, k) in [(0, 1.0), (1, -1.0)] {
        turn[ARM[s]].x -= 0.025 + 0.03 * rest * (t * 1.9 + k).sin();
        turn[ARM[s]].z += k * 0.012;
        turn[FORE[s]].x -= 0.07;
    }
    let mut feet = [Foot::default(); 2];
    let mut sink = (0.006 + 0.004 * (t * 1.9).sin()) * rest;

    // A walk keeps a foot down and stands tall; a run leans in and leaves the floor between strides.
    if run > 0.0 {
        let stride = Stride::new(run);
        let gallop = stride.gallop;
        let mix = |walking: f32, running: f32| walking + (running - walking) * gallop;
        let k = (run * 4.0).min(1.0);
        let since = w / TAU - 0.25;
        for s in 0..2 {
            let foot = stride.foot(since + 0.5 * s as f32);
            feet[s] = Foot { ahead: foot.ahead * k, up: foot.up * k, roll: foot.roll * k };
            // The arm goes back as its own leg comes forward, a moment behind the hips.
            let sin = (w - 0.22 + PI * s as f32).sin();
            // On the left is the shield, or whatever is held up: carried, not swung.
            let swung = if s == 0 { 0.30 } else { 1.0 };
            turn[ARM[s]].x += (sin * mix(0.34, 0.62) + mix(0.0, 0.12)) * k * swung;
            turn[FORE[s]].x -= (mix(0.10, 0.80) - mix(0.14, 0.26) * sin) * k * swung;
            turn[ARM[s]].z += if s == 0 { 0.06 } else { -0.06 } * gallop;
        }
        sink += stride.sink(since) * k;
        let beat = (2.0 * TAU * (since - 0.10)).cos();
        turn[BODY] += vec3(mix(0.02, 0.09), mix(0.10, 0.17) * w.sin(), mix(0.050, 0.040) * w.cos()) * k;
        turn[CHEST] += vec3(mix(0.05, 0.20) + mix(0.012, 0.045) * beat, -mix(0.20, 0.36) * (w - 0.12).sin(), -mix(0.055, 0.045) * w.cos()) * k;
        turn[HEAD] += vec3(-mix(0.04, 0.20) - mix(0.008, 0.030) * beat, mix(0.10, 0.19) * (w - 0.12).sin(), 0.0) * k;
    }
    // Cloth is late for everything: it flies back in a start, swings on after a stop and out in a turn.
    turn[CAPE].x += 0.05 + 0.27 * run + 0.05 * (t * 2.3).sin() + 0.07 * run * (w * 2.0 - 0.9).sin() + 0.32 * f.surge;
    turn[CAPE].z += 0.03 * (t * 1.7).sin() + 0.05 * run * (w - 0.7).sin() + 0.35 * f.bank;
    // Held things stay upright while the arm that carries them only sways.
    for s in 0..2 {
        turn[HELD[s]].x -= (turn[ARM[s]].x + turn[FORE[s]].x) * 0.85;
    }
    // Into a start, back against a stop, and banking round a turn.
    Pose { turn, root: vec3(0.22 * f.surge, 0.0, -0.30 * f.bank), feet, sink }
}

fn turned(v: Vec3) -> Quat {
    Quat::from_euler(EulerRot::XYZ, v.x, v.y, v.z)
}

/// Bends the legs so that the feet are where they should be, whatever the body above does. The
/// figure stands at `lift`; everything is measured in it before it is turned to where it faces.
fn plant(hang: &[Vec3; BONES], pose: &mut Pose, lift: f32) {
    let whole = turned(pose.root);
    let body = whole * turned(pose.turn[BODY]);
    let hips = Vec3::Y * lift + whole * hang[BODY];
    for s in 0..2 {
        let foot = pose.feet[s];
        let (st, ct) = foot.roll.sin_cos();
        let high = ANKLE * TALL;
        // Tipped onto the toes or the heel, the foot turns about whichever is on the floor.
        let end = if foot.roll > 0.0 { TOE } else { -HEEL } * TALL;
        // Where the ankle is in someone standing.
        let knee = hang[BODY] + hang[LEG[s]] + hang[SHIN[s]];
        let want = vec3(knee.x, foot.up * TALL + high * ct + end * st, knee.z + foot.ahead * TALL + end + high * st - end * ct);
        let v = body.inverse() * (want - hips) - hang[LEG[s]];
        let (upper, lower) = (hang[SHIN[s]], vec3(0.0, high - knee.y, 0.0));
        let (t, b) = bend(upper.y.hypot(upper.z), lower.length(), v.z, (-v.y).max(0.05).hypot(v.x));
        // The figure as it stands is not quite straight in the knee.
        let (thigh, shin) = (upper.z.atan2(-upper.y) - t, -b);
        pose.turn[LEG[s]] += vec3(thigh, 0.0, v.x.atan2((-v.y).max(0.05)) - upper.x.atan2(knee.y - upper.y - high));
        pose.turn[SHIN[s]].x += shin - thigh;
        pose.turn[FOOT[s]].x += foot.roll - pose.root.x - pose.turn[BODY].x - shin;
    }
}

/// Where the sole under an ankle is, for a figure turned this way and standing at `lift`.
#[cfg(test)]
fn sole(hang: &[Vec3; BONES], pose: &Pose, lift: f32, s: usize) -> Vec3 {
    let turn = &pose.turn;
    let knee = hang[BODY] + hang[LEG[s]] + hang[SHIN[s]];
    let foot = vec3(0.0, ANKLE * TALL - knee.y, 0.0) + turned(turn[FOOT[s]]) * vec3(0.0, -ANKLE * TALL, 0.0);
    let leg = hang[LEG[s]] + turned(turn[LEG[s]]) * (hang[SHIN[s]] + turned(turn[SHIN[s]]) * foot);
    Vec3::Y * lift + turned(pose.root) * (hang[BODY] + turned(turn[BODY]) * leg)
}

/// Turns every joint of every figure to how it stands right now.
pub fn animate(time: Res<Time>, mut figures: Query<(&Figure, &Rig, &mut Transform)>, mut joints: Query<&mut Transform, Without<Figure>>) {
    for (f, rig, mut place) in &mut figures {
        let mut pose = pose(f, time.elapsed_secs());
        let lift = -pose.sink * TALL;
        plant(&rig.hang, &mut pose, lift);
        for (joint, turn) in rig.joints.iter().zip(&pose.turn) {
            if let Some(mut j) = joint.and_then(|e| joints.get_mut(e).ok()) {
                j.rotation = turned(*turn);
            }
        }
        place.translation = f.at + Vec3::Y * lift;
        place.rotation = Quat::from_rotation_y(f.yaw) * turned(pose.root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Paladin's own joints.
    fn hang() -> [Vec3; BONES] {
        let mut hang = [Vec3::ZERO; BONES];
        (hang[BODY], hang[LEG[0]], hang[LEG[1]]) = (vec3(0.0, 1.041, 0.0), vec3(0.14, -0.129, 0.011), vec3(-0.161, -0.129, 0.011));
        (hang[SHIN[0]], hang[SHIN[1]]) = (vec3(0.054, -0.354, 0.033), vec3(-0.060, -0.354, 0.033));
        hang
    }

    #[test]
    fn someone_standing_has_both_feet_on_the_floor() {
        let mut p = pose(&Figure::default(), 1.0);
        let lift = -p.sink * TALL;
        plant(&hang(), &mut p, lift);
        for s in 0..2 {
            let at = sole(&hang(), &p, lift, s);
            assert!(at.y.abs() < 0.012 && at.z.abs() < 0.07, "{at:?}");
        }
    }

    #[test]
    fn a_foot_that_is_down_stays_where_it_was_put() {
        for run in [0.35, 1.0] {
            let stride = Stride::new(run);
            // The left foot, from just after it is flat until just before the heel comes up.
            let at = |since: f32| {
                let walk = (since + 0.25) * TAU;
                let mut p = pose(&Figure { run, walk, ..default() }, 0.0);
                let lift = -p.sink * TALL;
                plant(&hang(), &mut p, lift);
                sole(&hang(), &p, lift, 0) + Vec3::Z * walk * stride.long * TALL
            };
            let (a, b) = (at(stride.down * 0.22), at(stride.down * 0.54));
            assert!(a.y.abs() < 0.015 && b.y.abs() < 0.015 && (a.z - b.z).abs() < 0.03, "{run}: {a:?} {b:?}");
        }
    }
}
