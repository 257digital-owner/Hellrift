//! The figures. Their joints are turned by the same rules as in the 2D game (`src/solid.rs` and
//! `src/gait.rs` there), so the Paladin walks here exactly as he does in it.

use std::f32::consts::PI;

use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use crate::camera::{Cameras, ease, heading, short};
use crate::pad::Pad;
use crate::picture;
use crate::town::Town;

/// The joints a figure may have, by the names in its file.
const JOINTS: [&str; 14] = [
    "body", "chest", "head", "arm_l", "arm_r", "forearm_l", "forearm_r", "held_l", "held_r", "leg_l", "leg_r", "shin_l", "shin_r", "cape",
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
    joints: [Option<Entity>; 14],
    hang: [Vec3; 14],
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
    let mut rig = Rig { joints: [None; 14], hang: [Vec3::ZERO; 14] };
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
    let goal = if pace > 0.25 { (pace / (SPEED * 0.92)).clamp(0.12, 1.0) } else { 0.0 };
    f.surge += ((goal - f.run).clamp(-1.0, 1.0) - f.surge) * (1.0 - (-dt * 10.0).exp());
    f.run += (goal - f.run) * (1.0 - (-dt * if goal > f.run { 15.0 } else { 11.0 }).exp());
    if f.run < 0.004 {
        // The next step begins with the feet together.
        (f.run, f.walk) = (0.0, (f.walk / PI).round() * PI);
        return;
    }
    let way = if gone.dot(heading(p.yaw)) < -0.25 * gone.length() { -1.0 } else { 1.0 };
    let long = 0.125 + 0.105 * ease((f.run - 0.3) / 0.6);
    f.walk += way * pace.max(SPEED * 0.12) * dt / (TALL * long);
}

#[derive(Component)]
pub struct Played;

/// How far every joint has turned about its x, y and z axes, and the whole figure.
fn pose(f: &Figure, time: f32) -> ([Vec3; 14], Vec3, f32) {
    let mut turn = [Vec3::ZERO; 14];
    let (run, t, w) = (f.run, time + f.salt, f.walk);
    let rest = 1.0 - run;

    // Breathing, and weight shifting from foot to foot.
    turn[CHEST].x += 0.022 * rest * (t * 1.9).sin();
    turn[CHEST].y += 0.035 * rest * (t * 0.7).sin();
    turn[HEAD].y += 0.09 * rest * (t * 0.45).sin();
    for (s, k) in [(0, 1.0), (1, -1.0)] {
        turn[ARM[s]].x -= 0.025 + 0.03 * rest * (t * 1.9 + k).sin();
        turn[ARM[s]].z += k * 0.012;
        turn[FORE[s]].x -= 0.07;
    }

    // A walk keeps a foot down and stands tall; a run leans in and leaves the floor between strides.
    let gallop = ease((run - 0.45) / 0.35);
    let mix = |walking: f32, running: f32| walking + (running - walking) * gallop;
    let mut lift = 0.0;
    if run > 0.0 {
        let k = (run * 4.0).min(1.0);
        for (s, phase) in [(0, 0.0), (1, PI)] {
            let a = w + phase;
            let (sin, cos) = a.sin_cos();
            turn[LEG[s]].x -= (sin * mix(0.42, 0.78) + mix(0.0, 0.16)) * k;
            let fold = (a + mix(0.1, 0.55)).cos().max(0.0);
            let load = (-cos).max(0.0) * (a - 0.5).cos().max(0.0);
            turn[SHIN[s]].x += (0.06 + fold * fold.sqrt() * mix(0.95, 1.85) + load * mix(0.18, 0.55)) * k;
            turn[ARM[s]].x += (sin * mix(0.30, 0.66) + mix(0.0, 0.10)) * k;
            turn[FORE[s]].x -= (mix(0.05, 0.70) - mix(0.14, 0.24) * sin) * k;
            turn[ARM[s]].z += if s == 0 { 0.05 } else { -0.05 } * gallop;
        }
        turn[BODY] += vec3(mix(0.0, 0.08), mix(0.09, 0.15) * w.sin(), mix(0.045, 0.02) * w.cos()) * k;
        turn[CHEST] += vec3(mix(0.05, 0.20), -mix(0.18, 0.40) * w.sin(), -mix(0.035, 0.015) * w.cos()) * k;
        turn[HEAD] += vec3(-mix(0.03, 0.17), mix(0.09, 0.25) * w.sin(), 0.0) * k;
        lift = 0.085 * gallop * w.sin().powi(2);
    }
    turn[CAPE].x += 0.05 + 0.27 * run + 0.05 * (t * 2.3).sin() + 0.07 * run * (w * 2.0).sin();
    turn[CAPE].z += 0.03 * (t * 1.7).sin();
    // Held things stay upright while the arm that carries them only sways.
    for s in 0..2 {
        turn[HELD[s]].x -= (turn[ARM[s]].x + turn[FORE[s]].x) * 0.85;
    }
    // Into a start, back against a stop, and banking round a turn.
    (turn, vec3(0.22 * f.surge, 0.0, -0.30 * f.bank), lift)
}

fn turned(v: Vec3) -> Quat {
    Quat::from_euler(EulerRot::XYZ, v.x, v.y, v.z)
}

/// How high the sole of a foot is, for a figure turned this way.
fn sole(hang: &[Vec3; 14], turn: &[Vec3; 14], root: Vec3, s: usize) -> f32 {
    let below = hang[BODY].y + hang[LEG[s]].y + hang[SHIN[s]].y;
    let shin = hang[SHIN[s]] + turned(turn[SHIN[s]]) * vec3(0.0, -below, 0.0);
    let leg = hang[LEG[s]] + turned(turn[LEG[s]]) * shin;
    let body = hang[BODY] + turned(turn[BODY]) * leg;
    (turned(root) * body).y
}

/// Turns every joint of every figure to how it stands right now.
pub fn animate(time: Res<Time>, mut figures: Query<(&Figure, &Rig, &mut Transform)>, mut joints: Query<&mut Transform, Without<Figure>>) {
    for (f, rig, mut place) in &mut figures {
        let (turn, root, lift) = pose(f, time.elapsed_secs());
        for (joint, turn) in rig.joints.iter().zip(&turn) {
            if let Some(mut j) = joint.and_then(|e| joints.get_mut(e).ok()) {
                j.rotation = turned(*turn);
            }
        }
        // Whatever the legs are doing, the lower foot is on the floor.
        let foot = sole(&rig.hang, &turn, root, 0).min(sole(&rig.hang, &turn, root, 1));
        place.translation = f.at + Vec3::Y * (lift - foot);
        place.rotation = Quat::from_rotation_y(f.yaw) * turned(root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legs_swing_against_each_other_and_a_foot_goes_forward() {
        let f = Figure { run: 1.0, walk: PI / 2.0, ..default() };
        let (turn, ..) = pose(&f, 0.0);
        // Turning about x by a negative angle carries a hanging limb forwards.
        assert!(turn[LEG[0]].x < -0.5 && turn[LEG[1]].x > 0.3);
        assert!((turned(turn[LEG[0]]) * Vec3::NEG_Y).z > 0.5);
        assert!(turn[ARM[0]].x > 0.0 && turn[ARM[1]].x < 0.0);
    }

    #[test]
    fn someone_standing_has_both_feet_on_the_floor() {
        let mut hang = [Vec3::ZERO; 14];
        (hang[BODY], hang[LEG[0]], hang[LEG[1]]) = (vec3(0.0, 1.04, 0.0), vec3(0.14, -0.13, 0.0), vec3(-0.16, -0.13, 0.0));
        (hang[SHIN[0]], hang[SHIN[1]]) = (vec3(0.05, -0.35, 0.03), vec3(-0.06, -0.35, 0.03));
        let (turn, root, _) = pose(&Figure::default(), 1.0);
        for s in 0..2 {
            assert!(sole(&hang, &turn, root, s).abs() < 0.01);
        }
    }
}
