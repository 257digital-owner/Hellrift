//! The figures. Their joints are turned by the same rules as in the 2D game (`src/solid.rs`,
//! `src/gait.rs` and `src/step.rs` there), so the Paladin walks here exactly as he does in it.

use std::f32::consts::{PI, TAU};

use bevy::{platform::collections::HashMap, prelude::*, world_serialization::WorldInstanceReady};

use crate::battle::{Battle, Mood, Phase, ROLL};
use crate::camera::{Cameras, heading, short};
use crate::moves::{Act, posture};
use crate::pad::Pad;
use crate::painted::{self, Lights, Painted};
use crate::picture;
use crate::step::{Foot, Stride, bend};
use crate::town::Town;

/// The joints a figure may have, by the names in its file.
const JOINTS: [&str; BONES] = [
    "body", "chest", "head", "arm_l", "arm_r", "forearm_l", "forearm_r", "held_l", "held_r", "leg_l", "leg_r", "shin_l", "shin_r", "cape", "foot_l", "foot_r",
    "limb0", "limb1", "limb2", "limb3", "limb4", "limb5", "limb6",
];
pub const BODY: usize = 0;
pub const CHEST: usize = 1;
pub const HEAD: usize = 2;
pub const ARM: [usize; 2] = [3, 4];
pub const FORE: [usize; 2] = [5, 6];
pub const HELD: [usize; 2] = [7, 8];
pub const LEG: [usize; 2] = [9, 10];
pub const SHIN: [usize; 2] = [11, 12];
pub const CAPE: usize = 13;
/// Cut from the shins by `tools/feet.py`, as the 2D game does for itself.
const FOOT: [usize; 2] = [14, 15];
/// The arms of something that hangs in the air instead of walking.
pub const LIMB: usize = 16;
pub const BONES: usize = 23;

/// How high the ankle is, and how far the toes and the heel are from it, in heights of the figure.
const ANKLE: f32 = 0.050;
const TOE: f32 = 0.066;
const HEEL: f32 = 0.022;

/// How tall a figure is, and how fast the Paladin runs: 214 of the 2D game's steps a second,
/// where a hero stands 102 high.
pub const TALL: f32 = 1.9;
pub const SPEED: f32 = 214.0 / 102.0 * TALL;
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
    /// How large it stands beside a hero.
    pub size: f32,
    /// Whether it strikes with either hand.
    pub twin: bool,
    pub act: Act,
}

impl Figure {
    pub fn new(at: Vec3, yaw: f32, salt: f32) -> Self {
        Self { at, yaw, salt, size: 1.0, ..default() }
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

impl Rig {
    /// Whether it hangs in the air, having no legs.
    fn floats(&self) -> bool {
        self.joints[LEG[0]].is_none()
    }
}

/// Finds the joints of a figure that has just appeared.
pub fn string_up(
    ready: On<WorldInstanceReady>,
    children: Query<&Children>,
    nodes: Query<(&Name, &Transform)>,
    skins: Query<&MeshMaterial3d<StandardMaterial>>,
    materials: Res<Assets<StandardMaterial>>,
    mut painted: ResMut<Assets<Painted>>,
    mut known: Local<HashMap<AssetId<StandardMaterial>, Handle<Painted>>>,
    lights: Res<Lights>,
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
            && let Some(m) = materials.get(skin.id())
        {
            // The game's own paint instead of the engine's, which a phone cannot keep up with. One for
            // everyone of a kind.
            let paint = known.entry(skin.id()).or_insert_with(|| {
                paintings.extend(m.base_color_texture.as_ref().map(Handle::id));
                // The shading is in the paint already, so some of it shows whatever the light.
                let own = if m.emissive == LinearRgba::BLACK { vec3(0.22, 0.21, 0.26) } else { m.emissive.to_vec3() };
                painted.add(Painted { paint: lights.paint(own, painted::Kind::Lit), picture: m.base_color_texture.clone(), glow: None, mode: AlphaMode::Opaque })
            });
            commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(paint.clone()));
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
pub fn walk(pad: Res<Pad>, time: Res<Time>, cameras: Res<Cameras>, town: Res<Town>, mut battle: ResMut<Battle>, mut player: Single<&mut Player>) {
    let want = pad.way.unwrap_or_else(|| {
        let way = cameras.basis.way(pad.stick);
        vec2(way.x, way.z)
    });
    battle.walk(&mut player, want, &town.ground, time.delta_secs().min(0.05));
}

/// Puts every figure of the fight where it is, and keeps its legs in step with the ground it covers.
pub fn stride(time: Res<Time>, battle: Res<Battle>, player: Single<&Player>, mut figures: Query<(&mut Figure, Option<&Foemark>, Has<Played>)>) {
    let dt = time.delta_secs().clamp(0.0001, 0.05);
    for (mut f, foe, played) in &mut figures {
        if played {
            f.go(player.at, player.yaw, SPEED, dt);
            let lost = battle.phase == Phase::Lost;
            f.act = Act {
                swing: battle.swing, blow: battle.blow(), reel: battle.reel * 0.8,
                fallen: if lost { (battle.ended / 0.75).min(1.0) } else { 0.0 },
                tumble: if battle.roll > 0.0 { 1.0 - battle.roll / ROLL } else { 0.0 },
                under: 0.0,
                guard: if battle.arts.guard { 1.0 } else { 0.0 },
                // Off the ground into the heavy blow.
                air: if battle.swing > 0.05 && battle.swing < 0.33 && battle.step == 2 && !lost && matches!(battle.blow(), crate::moves::Blow::Smash | crate::moves::Blow::Spin) {
                    0.30 * ((battle.swing - 0.05) / 0.28 * PI).sin()
                } else {
                    0.0
                },
                ..default()
            };
        } else if let Some(t) = foe.and_then(|m| battle.arts.thralls.iter().find(|t| t.id == m.0)) {
            f.go(vec3(t.at.x, 0.0, t.at.y), t.yaw, 3.6, dt);
            // It comes up out of the floor, and goes back into it.
            let under = ((t.left - 19.5).max(0.0) * 2.0).max(1.0 - t.left.min(1.0));
            f.act = Act { swing: t.swing, blow: crate::moves::Blow::Cut, under: under * TALL, ..default() };
        } else if let Some(foe) = foe.and_then(|m| battle.foes.iter().find(|f| f.id == m.0)) {
            f.go(vec3(foe.at.x, 0.0, foe.at.y), foe.yaw, 3.6, dt);
            let mut act = Act { reel: foe.reel, blow: foe.blow, ..default() };
            match foe.mood {
                Mood::Rising(t) => act.under = (1.0 - t.min(1.0)).powi(2) * TALL * f.size * 1.05,
                Mood::Striking(t, _) => act.swing = t.max(0.001),
                Mood::Charging(..) => act.swing = 0.42,
                // The weapon goes up on the way up and is on its way down when it lands.
                Mood::Leaping(t, ..) => act.swing = 0.02 + (crate::battle::LANDS - 0.02) * t,
                Mood::Fallen(t) => (act.fallen, act.under) = ((t / 0.55).min(1.0), (t - 1.5).max(0.0) * 0.7 * f.size),
                Mood::Hunting => {}
            }
            act.air = foe.high;
            if !matches!(foe.mood, Mood::Leaping(..)) {
                act.tossed = (foe.high / 0.35).min(1.0);
            }
            (act.daze, act.sway) = (((foe.stagger - 0.2) / 0.3).clamp(0.0, 1.0), (time.elapsed_secs() * 7.0 + f.salt).sin());
            f.act = act;
        }
    }
}

/// Which foe of the fight a figure is.
#[derive(Component)]
pub struct Foemark(pub u32);

impl Figure {
    fn go(&mut self, at: Vec3, yaw: f32, top: f32, dt: f32) {
        let f = self;
        let tall = TALL * f.size;
        let gone = at - f.at;
        f.at = at;
        let off = short(yaw - f.yaw);
        f.yaw = yaw;
        let lean = (off / dt * 0.06 * f.run).clamp(-0.6, 0.6);
        f.bank += (lean - f.bank) * (1.0 - (-dt * 9.0).exp());
        let pace = gone.length() / dt;
        let goal = if pace > 0.25 { (pace / (tall * 1.70)).clamp(0.12, 1.0) } else { 0.0 };
        f.surge += ((goal - f.run).clamp(-1.0, 1.0) - f.surge) * (1.0 - (-dt * 10.0).exp());
        f.run += (goal - f.run) * (1.0 - (-dt * if goal > f.run { 15.0 } else { 11.0 }).exp());
        if f.run < 0.004 {
            // The next step begins with the feet together.
            (f.run, f.walk) = (0.0, (f.walk / PI).round() * PI);
            return;
        }
        let way = if gone.dot(heading(yaw)) < -0.25 * gone.length() { -1.0 } else { 1.0 };
        f.walk += way * pace.max(top * 0.12) * dt / (tall * Stride::new(f.run).long);
    }
}

#[derive(Component)]
pub struct Played;

/// What a figure is doing: how far every joint has turned about its x, y and z axes, the whole
/// figure, and where its feet are to be.
struct Pose {
    turn: [Vec3; BONES],
    root: Vec3,
    feet: [Foot; 2],
    /// How far the whole figure is lifted and carried forward, how far each leg is let off standing,
    /// and the height it turns over about.
    shift: Vec3,
    loose: [f32; 2],
    about: f32,
}

fn pose(f: &Figure, time: f32, floats: bool) -> Pose {
    let mut turn = [Vec3::ZERO; BONES];
    // The fallen neither breathe nor walk.
    let awake = 1.0 - crate::camera::ease(f.act.fallen * 3.0);
    let (run, t, w) = (f.run * awake, time + f.salt, f.walk);
    let rest = (1.0 - run) * awake;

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
            turn[ARM[s]].x += (sin * mix(0.28, 0.44) + mix(0.0, 0.10)) * k * swung;
            turn[FORE[s]].x -= (mix(0.10, 0.58) - mix(0.10, 0.18) * sin) * k * swung;
            turn[ARM[s]].z += if s == 0 { 0.06 } else { -0.06 } * gallop;
        }
        sink += stride.sink(since) * k;
        let beat = (2.0 * TAU * (since - 0.10)).cos();
        turn[BODY] += vec3(mix(0.02, 0.09), mix(0.10, 0.17) * w.sin(), mix(0.050, 0.040) * w.cos()) * k;
        turn[CHEST] += vec3(mix(0.05, 0.20) + mix(0.012, 0.045) * beat, -mix(0.13, 0.22) * (w - 0.12).sin(), -mix(0.055, 0.045) * w.cos()) * k;
        turn[HEAD] += vec3(-mix(0.04, 0.20) - mix(0.008, 0.030) * beat, mix(0.07, 0.12) * (w - 0.12).sin(), 0.0) * k;
    }
    // Cloth is late for everything: it flies back in a start, swings on after a stop and out in a turn.
    turn[CAPE].x += 0.05 + 0.27 * run + 0.05 * (t * 2.3).sin() + 0.07 * run * (w * 2.0 - 0.9).sin() + 0.32 * f.surge;
    turn[CAPE].z += 0.03 * (t * 1.7).sin() + 0.05 * run * (w - 0.7).sin() + 0.35 * f.bank;
    let extra = posture(&f.act, run, f.twin);
    for (to, by) in turn.iter_mut().zip(&extra.turn) {
        *to += *by;
    }
    for (to, by) in feet.iter_mut().zip(&extra.feet) {
        *to = Foot { ahead: to.ahead + by.ahead, up: to.up + by.up, roll: to.roll + by.roll };
    }
    // Held things stay upright while the arm that carries them only sways.
    if f.act.swing <= 0.0 {
        for s in 0..2 {
            turn[HELD[s]].x -= (turn[ARM[s]].x + turn[FORE[s]].x) * 0.85;
        }
    }
    let mut lift = extra.lift;
    if floats {
        // It hangs in the air: arms curling, shards circling it.
        for i in 0..6 {
            let a = t * 1.5 + i as f32 * 1.35;
            turn[LIMB + i] += vec3(0.20 * (a * 0.8).cos() + 0.45 * run, 0.0, 0.17 * a.sin()) * awake;
        }
        turn[LIMB + 6].y = (t * 0.45).rem_euclid(TAU);
        turn[BODY].x += (0.05 * (t * 1.1).sin() + 0.14 * run) * awake;
        lift += (0.26 + 0.05 * (t * 1.7).sin()) * awake;
    } else {
        lift -= (sink + extra.sink) * TALL * awake;
    }
    // Into a start, back against a stop, and banking round a turn.
    let root = vec3(0.22 * f.surge, 0.0, -0.30 * f.bank) * awake + extra.root;
    Pose { turn, root, feet, shift: vec3(0.0, lift, extra.drive * TALL * awake), loose: extra.loose, about: extra.about }
}

fn turned(v: Vec3) -> Quat {
    Quat::from_euler(EulerRot::XYZ, v.x, v.y, v.z)
}

/// Bends the legs so that the feet are where they should be, whatever the body above does. The
/// figure stands off by `pose.shift`; everything is measured in it before it is turned to where it faces.
fn plant(hang: &[Vec3; BONES], pose: &mut Pose) {
    let whole = turned(pose.root);
    let body = whole * turned(pose.turn[BODY]);
    let hips = pose.shift + whole * hang[BODY];
    for s in 0..2 {
        let (foot, firm) = (pose.feet[s], 1.0 - pose.loose[s].clamp(0.0, 1.0));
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
        pose.turn[LEG[s]] += vec3(thigh, 0.0, v.x.atan2((-v.y).max(0.05)) - upper.x.atan2(knee.y - upper.y - high)) * firm;
        pose.turn[SHIN[s]].x += (shin - thigh) * firm;
        pose.turn[FOOT[s]].x += (foot.roll - pose.root.x - pose.turn[BODY].x - shin) * firm;
    }
}

/// Where the sole under an ankle is, for a figure turned this way.
#[cfg(test)]
fn sole(hang: &[Vec3; BONES], pose: &Pose, s: usize) -> Vec3 {
    let turn = &pose.turn;
    let knee = hang[BODY] + hang[LEG[s]] + hang[SHIN[s]];
    let foot = vec3(0.0, ANKLE * TALL - knee.y, 0.0) + turned(turn[FOOT[s]]) * vec3(0.0, -ANKLE * TALL, 0.0);
    let leg = hang[LEG[s]] + turned(turn[LEG[s]]) * (hang[SHIN[s]] + turned(turn[SHIN[s]]) * foot);
    pose.shift + turned(pose.root) * (hang[BODY] + turned(turn[BODY]) * leg)
}

/// Turns every joint of every figure to how it stands right now.
pub fn animate(time: Res<Time>, mut figures: Query<(&Figure, &Rig, &mut Transform)>, mut joints: Query<&mut Transform, Without<Figure>>) {
    for (f, rig, mut place) in &mut figures {
        let mut pose = pose(f, time.elapsed_secs(), rig.floats());
        if !rig.floats() {
            plant(&rig.hang, &mut pose);
        }
        for (joint, turn) in rig.joints.iter().zip(&pose.turn) {
            if let Some(mut j) = joint.and_then(|e| joints.get_mut(e).ok()) {
                j.rotation = turned(*turn);
            }
        }
        let (face, root) = (Quat::from_rotation_y(f.yaw), turned(pose.root));
        let about = Vec3::Y * pose.about;
        place.translation = f.at + face * (pose.shift + about - root * about) * f.size + Vec3::Y * (f.act.air - f.act.under);
        place.rotation = face * root;
        place.scale = Vec3::splat(f.size);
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
        let mut p = pose(&Figure::new(Vec3::ZERO, 0.0, 0.0), 1.0, false);
        plant(&hang(), &mut p);
        for s in 0..2 {
            let at = sole(&hang(), &p, s);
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
                let mut p = pose(&Figure { run, walk, size: 1.0, ..default() }, 0.0, false);
                plant(&hang(), &mut p);
                sole(&hang(), &p, 0) + Vec3::Z * walk * stride.long * TALL
            };
            let (a, b) = (at(stride.down * 0.22), at(stride.down * 0.54));
            assert!(a.y.abs() < 0.015 && b.y.abs() < 0.015 && (a.z - b.z).abs() < 0.03, "{run}: {a:?} {b:?}");
        }
    }
    #[test]
    fn feet_stay_on_the_floor_through_every_blow() {
        use crate::moves::Blow;
        for blow in [Blow::Cut, Blow::BackCut, Blow::Thrust, Blow::Smash, Blow::Cast, Blow::Spin] {
            for i in 1..50 {
                let act = Act { swing: i as f32 / 50.0, blow, ..default() };
                let mut p = pose(&Figure { act, size: 1.0, ..default() }, 0.0, false);
                plant(&hang(), &mut p);
                for s in 0..2 {
                    let at = sole(&hang(), &p, s);
                    assert!(at.y > -0.09 && at.y < 0.35 && at.is_finite(), "{blow:?} {i}: {at:?}");
                }
            }
        }
    }
}
