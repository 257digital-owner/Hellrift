//! The two cameras and the blend between them. There is only ever one camera in the world: each
//! frame both views are worked out afresh and it is put somewhere between the two.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::battle::{Battle, Phase};
use crate::hero::Player;
use crate::pad::Pad;
use crate::town::Town;

/// Every number worth tuning about the cameras. Lengths in metres, angles in degrees.
#[derive(Resource, Clone)]
pub struct CameraConfig {
    /// Over the shoulder: from the player to the camera, to the right, up and behind.
    pub offset: Vec3,
    /// Over the shoulder: from the player to what it looks at, to the right, up and in front.
    pub target: Vec3,
    pub shoulder_fov: f32,
    /// How far it tips up and down.
    pub pitch: (f32, f32),
    /// Degrees turned for each hundredth of the screen's height a finger or the mouse travels.
    pub look_speed: f32,
    /// How wide a ball is kept round the camera so that it never goes into a wall.
    pub ball: f32,
    /// How quickly the arm grows again once the way is clear; it shortens at once.
    pub arm_return: f32,
    /// How quickly it draws in from the shoulder when a corner goes by.
    pub shoulder_draw: f32,
    pub fixed_fov: f32,
    /// How far off the player may be before a fixed shot begins to draw them nearer.
    pub near_enough: f32,
    /// Where no zone is placed: how far up and to the south the fixed camera stands.
    pub fallback: Vec2,
    /// How far above the player's feet the fixed camera looks.
    pub look_height: f32,
    /// How far past the edge of a zone its shot is kept.
    pub zone_slack: f32,
    /// Seconds to go from one camera, or one shot, to the other.
    pub blend: f32,
}

impl CameraConfig {
    /// In a fight the close camera stands further back and higher, so that more can be seen coming.
    fn in_a_fight(&self, k: f32) -> Self {
        Self { offset: self.offset + vec3(0.10, 0.62, 1.55) * k, target: self.target + vec3(0.10, -0.12, 0.0) * k, shoulder_fov: self.shoulder_fov + 5.0 * k, ..self.clone() }
    }
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            offset: vec3(0.65, 1.75, 3.4),
            target: vec3(0.65, 1.40, 4.0),
            shoulder_fov: 49.0,
            pitch: (-20.0, 42.0),
            look_speed: 0.62,
            ball: 0.24,
            arm_return: 3.0,
            shoulder_draw: 9.0,
            fixed_fov: 42.0,
            near_enough: 15.0,
            fallback: vec2(7.0, 11.0),
            look_height: 1.2,
            zone_slack: 0.6,
            blend: 0.75,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CameraMode {
    OverShoulder,
    FixedCinematic,
}

/// A shot placed by hand. Spawn one as an entity of its own to add a shot; see `town.rs`.
#[derive(Component, Clone)]
pub struct FixedCameraZone {
    /// The stretch of floor it covers, east and south.
    pub bounds: Rect,
    /// Where the camera stands, unless it has a rail.
    pub position: Vec3,
    /// The camera slides from one end to the other as the player goes the same way.
    pub rail: Option<(Vec3, Vec3)>,
    /// Added to the player's place to give what the camera looks at.
    pub look_offset: Vec3,
    /// What it faces at rest, and how many degrees it may turn away from that after the player.
    pub rest: Vec3,
    pub turn: f32,
    pub fov: f32,
    pub priority: i32,
}

/// Where a camera is, which way it looks, and its lens.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub eye: Vec3,
    pub turn: Quat,
    pub fov: f32,
}

impl Shot {
    pub fn look(eye: Vec3, at: Vec3, fov: f32) -> Self {
        Self { eye, turn: Transform::from_translation(eye).looking_at(at, Vec3::Y).rotation, fov: fov.to_radians() }
    }
    pub fn blend(self, to: Self, k: f32) -> Self {
        Self { eye: self.eye.lerp(to.eye, k), turn: self.turn.slerp(to.turn, k), fov: self.fov + (to.fov - self.fov) * k }
    }
}

/// Slow, fast, slow.
pub fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The short way round from one heading to another.
pub fn short(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The way a heading points along the ground: 0 is south, a quarter turn is east.
pub fn heading(yaw: f32) -> Vec3 {
    vec3(yaw.sin(), 0.0, yaw.cos())
}

/// What is to the right of someone facing that way.
pub fn right_of(yaw: f32) -> Vec3 {
    vec3(-yaw.cos(), 0.0, yaw.sin())
}

/// What "forward" on the stick means. It follows the camera, except that a direction being held
/// while the camera changes keeps its meaning until the thumb lets go or clearly turns.
#[derive(Default, Debug)]
pub struct Basis {
    pub yaw: f32,
    held: Option<Vec2>,
}

impl Basis {
    pub fn hold(&mut self, stick: Vec2) {
        if stick != Vec2::ZERO {
            self.held = Some(stick);
        }
    }
    pub fn follow(&mut self, camera: f32, stick: Vec2, dt: f32) {
        if stick == Vec2::ZERO {
            (self.held, self.yaw) = (None, camera);
            return;
        }
        if self.held.is_some_and(|h| h.angle_to(stick).abs() > 0.7) {
            self.held = None;
        }
        if self.held.is_none() {
            self.yaw += short(camera - self.yaw) * (1.0 - (-dt * 18.0).exp());
        }
    }
    /// The way over the ground that the stick points, as long as it is pushed.
    pub fn way(&self, stick: Vec2) -> Vec3 {
        right_of(self.yaw) * stick.x + heading(self.yaw) * stick.y
    }
}

#[derive(Resource)]
pub struct Cameras {
    pub mode: CameraMode,
    /// 0 is over the shoulder, 1 is fixed.
    pub mix: f32,
    pub yaw: f32,
    pub pitch: f32,
    /// How much of the arm is out: sideways to the shoulder, then back from it.
    arm: Vec2,
    /// The zone in use, the one before it, and how far the change has come.
    pub zone: Option<Entity>,
    last: Option<Entity>,
    shift: f32,
    pub basis: Basis,
    pub shown: Shot,
    /// How far the close camera has drawn back for a fight, 0 to 1.
    wide: f32,
}

impl Default for Cameras {
    fn default() -> Self {
        let shown = Shot { eye: Vec3::ZERO, turn: Quat::IDENTITY, fov: 0.85 };
        Self { mode: CameraMode::OverShoulder, mix: 0.0, yaw: PI, pitch: 0.06, arm: Vec2::ONE, zone: None, last: None, shift: 1.0, basis: Basis { yaw: PI, held: None }, shown, wide: 0.0 }
    }
}

/// V or the button changes over.
pub fn toggle(pad: Res<Pad>, mut cameras: ResMut<Cameras>, player: Single<&Player>) {
    if !pad.toggled {
        return;
    }
    cameras.basis.hold(pad.stick);
    cameras.mode = match cameras.mode {
        CameraMode::OverShoulder => CameraMode::FixedCinematic,
        CameraMode::FixedCinematic => {
            // It comes in behind wherever the player is facing, so nobody has to turn round.
            if cameras.mix >= 1.0 {
                (cameras.yaw, cameras.pitch) = (player.yaw, 0.06);
            }
            CameraMode::OverShoulder
        }
    };
}

/// Works out what forward means before the player moves.
pub fn basis(pad: Res<Pad>, time: Res<Time>, mut cameras: ResMut<Cameras>) {
    let yaw = match cameras.mode {
        CameraMode::OverShoulder => cameras.yaw,
        CameraMode::FixedCinematic => {
            let ahead = cameras.shown.turn * Vec3::NEG_Z;
            ahead.x.atan2(ahead.z)
        }
    };
    // Half way over, the picture still turns: wait for it rather than chase it.
    let settled = match cameras.mode {
        CameraMode::OverShoulder => true,
        CameraMode::FixedCinematic => cameras.mix >= 1.0,
    };
    if settled || pad.stick == Vec2::ZERO {
        cameras.basis.follow(yaw, pad.stick, time.delta_secs());
    }
}

/// The view over the shoulder, before any wall gets in its way: the shoulder, and the camera.
pub fn shoulder(config: &CameraConfig, feet: Vec3, yaw: f32, pitch: f32) -> (Vec3, Vec3, Vec3) {
    let high = (config.offset.y + config.target.y) / 2.0;
    let slope = (config.offset.y - config.target.y) / (config.offset.z + config.target.z);
    let ahead = heading(yaw) * pitch.cos() - Vec3::Y * pitch.sin();
    let pivot = feet + right_of(yaw) * config.offset.x + Vec3::Y * high;
    let eye = pivot - ahead * config.offset.z + Vec3::Y * slope * config.offset.z;
    let at = pivot + ahead * config.target.z - Vec3::Y * slope * config.target.z;
    (pivot, eye, at)
}

/// The view of a zone, or the wide one where there is none.
pub fn fixed(config: &CameraConfig, zone: Option<&FixedCameraZone>, feet: Vec3) -> Shot {
    let Some(z) = zone else {
        let at = feet + Vec3::Y * config.look_height;
        return Shot::look(feet + vec3(0.0, config.fallback.x, config.fallback.y), at, config.fixed_fov);
    };
    let eye = z.rail.map_or(z.position, |(a, b)| {
        let along = (b - a).with_y(0.0);
        // The rail is level with the player's way, not above it, so only its run along the floor counts.
        let from = z.bounds.center();
        let gone = (vec3(feet.x - from.x, 0.0, feet.z - from.y)).dot(along) / along.length_squared().max(0.01);
        a.lerp(b, (0.5 + gone).clamp(0.0, 1.0))
    });
    // Whoever is far off is drawn nearer, so that nobody fights as a speck in the distance; a closer
    // picture has to turn further to keep them in it.
    let near = if z.rail.is_some() { 1.0 } else { (config.near_enough / eye.distance(feet)).clamp(0.66, 1.0) };
    let rest = Shot::look(eye, eye + (z.rest - z.position), z.fov * near);
    let want = Shot::look(eye, feet + z.look_offset, z.fov * near);
    let off = rest.turn.angle_between(want.turn);
    let most = (z.turn + (1.0 - near) * 70.0).to_radians();
    if off <= most { want } else { rest.blend(want, most / off) }
}

pub fn drive(
    time: Res<Time>,
    pad: Res<Pad>,
    config: Res<CameraConfig>,
    town: Res<Town>,
    battle: Res<Battle>,
    zones: Query<(Entity, &FixedCameraZone)>,
    player: Single<&Player>,
    mut cameras: ResMut<Cameras>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    let (dt, feet, c) = (time.delta_secs(), player.at, &mut *cameras);
    let goal = if battle.phase == Phase::Calm { 0.0 } else { 1.0 };
    c.wide += (goal - c.wide) * (1.0 - (-dt * 1.6).exp());
    let config = config.in_a_fight(c.wide);

    // Only the camera over the shoulder can be turned.
    if c.mode == CameraMode::OverShoulder {
        let k = (config.look_speed * 100.0).to_radians();
        c.yaw = short(c.yaw - pad.look.x * k);
        c.pitch = (c.pitch + pad.look.y * k).clamp(config.pitch.0.to_radians(), config.pitch.1.to_radians());
        // One thumb is busy striking: the camera comes round by itself to whoever is being fought,
        // but only when they are leaving the picture.
        let here = vec2(feet.x, feet.z);
        if battle.fighting() && pad.look == Vec2::ZERO
            && let Some(f) = battle.nearest(here, 7.0)
        {
            let to = battle.foes[f].at - here;
            let off = short(to.x.atan2(to.y) - c.yaw);
            let beyond = (off.abs() - 0.42).max(0.0) * off.signum();
            c.yaw = short(c.yaw + beyond * (1.0 - (-dt * 2.4).exp()));
        }
    }
    let (pivot, eye, at) = shoulder(&config, feet, c.yaw, c.pitch);
    let spine = feet.with_y(pivot.y);
    let give = 1.0 - (-dt * config.arm_return).exp();
    let stretch = |arm: f32, room: f32| if room < arm { room } else { arm + (room - arm) * give };
    let room = town.ground.reach(spine, pivot, config.ball);
    let joint = spine.lerp(pivot, room.min(c.arm.x));
    c.arm.y = stretch(c.arm.y, town.ground.reach(joint, joint + (eye - pivot), config.ball));
    let stand = |side: f32| spine.lerp(pivot, side) + (eye - pivot) * c.arm.y;
    // Drawing in from the shoulder takes a moment, as the camera is well behind it; but only if
    // that leaves the camera itself clear.
    let soft = if room < c.arm.x { room + (c.arm.x - room) * (-dt * config.shoulder_draw).exp() } else { stretch(c.arm.x, room) };
    let clear = |p: Vec3| town.ground.gap(vec2(p.x, p.z), p.y - config.ball, crate::ground::THIN) >= config.ball;
    let side = if clear(stand(soft)) { soft } else { room.min(soft) };
    let close = Shot { eye: stand(side), ..Shot::look(eye, at, config.shoulder_fov) };
    c.arm.x = side;

    // Which shot: the most important zone the player is in, keeping the present one a little past its edge.
    let here = vec2(feet.x, feet.z);
    let get = |e: Option<Entity>| e.and_then(|e| zones.get(e).ok()).map(|z| z.1);
    let mut best = zones.iter().filter(|(_, z)| z.bounds.contains(here)).max_by_key(|(_, z)| z.priority).map(|(e, z)| (e, z.priority));
    if let Some((e, z)) = c.zone.and_then(|e| zones.get(e).ok())
        && z.bounds.inflate(config.zone_slack).contains(here)
        && best.is_none_or(|b| b.1 <= z.priority)
    {
        best = Some((e, z.priority));
    }
    let best = best.map(|b| b.0);
    if c.mix <= 0.0 {
        // Nobody is watching: take the new shot up at once.
        (c.zone, c.last, c.shift) = (best, best, 1.0);
    } else if best != c.zone && c.shift >= 1.0 {
        (c.last, c.zone, c.shift) = (c.zone, best, 0.0);
        c.basis.hold(pad.stick);
    }
    c.shift = (c.shift + dt / config.blend).min(1.0);
    let mut wide = fixed(&config, get(c.zone), feet);
    if c.shift < 1.0 {
        wide = fixed(&config, get(c.last), feet).blend(wide, ease(c.shift));
    }

    let step = dt / config.blend;
    c.mix = (c.mix + if c.mode == CameraMode::FixedCinematic { step } else { -step }).clamp(0.0, 1.0);
    c.shown = close.blend(wide, ease(c.mix));

    let (mut place, mut lens) = camera.into_inner();
    // Heavy blows shake the picture, not the camera's own idea of where it is.
    let t = time.elapsed_secs();
    let shake = vec3((t * 71.0).sin(), (t * 83.0 + 1.0).sin(), 0.0) * battle.quake.min(1.6) * 0.052;
    (place.translation, place.rotation) = (c.shown.eye + c.shown.turn * shake, c.shown.turn);
    if let Projection::Perspective(p) = &mut *lens {
        // The picture jumps at what was struck, and settles.
        p.fov = c.shown.fov * (1.0 - 0.075 * battle.punch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shoulder_camera_stands_where_the_brief_puts_it() {
        let config = CameraConfig::default();
        // Facing north, so right is east and behind is south.
        let (_, eye, at) = shoulder(&config, Vec3::ZERO, PI, 0.0);
        assert!(eye.distance(vec3(0.65, 1.75, 3.4)) < 0.02, "{eye}");
        assert!(at.distance(vec3(0.65, 1.40, -4.0)) < 0.02, "{at}");
    }

    #[test]
    fn forward_is_away_from_the_camera_and_right_is_right() {
        let mut b = Basis::default();
        for yaw in [0.0, 1.0, PI, -2.0] {
            b.follow(yaw, Vec2::ZERO, 0.016);
            assert!(b.way(Vec2::Y).distance(heading(yaw)) < 1e-4);
            let right = heading(yaw).cross(Vec3::Y);
            assert!(b.way(Vec2::X).distance(right) < 1e-4);
        }
    }

    #[test]
    fn a_held_direction_survives_a_change_of_camera() {
        let mut b = Basis::default();
        b.follow(PI, Vec2::ZERO, 0.016);
        b.hold(Vec2::Y);
        let before = b.way(Vec2::Y);
        for _ in 0..120 {
            b.follow(0.0, Vec2::Y, 0.016);
            assert!(b.way(Vec2::Y).distance(before) < 1e-4);
        }
        // Letting go gives the new camera's directions.
        b.follow(0.0, Vec2::ZERO, 0.016);
        assert!(b.way(Vec2::Y).distance(before) > 1.9);
    }

    #[test]
    fn the_fixed_camera_turns_no_further_than_it_may_and_ignores_facing() {
        let config = CameraConfig::default();
        let zone = FixedCameraZone {
            bounds: Rect::from_center_half_size(Vec2::ZERO, vec2(10.0, 8.0)),
            position: vec3(0.0, 8.0, 13.0), rail: None, look_offset: Vec3::Y, rest: Vec3::ZERO, turn: 12.0, fov: 42.0, priority: 0,
        };
        let rest = fixed(&config, Some(&zone), Vec3::ZERO).turn;
        for x in [-10.0, -4.0, 0.0, 6.0, 10.0] {
            let s = fixed(&config, Some(&zone), vec3(x, 0.0, 0.0));
            assert!(s.eye.distance(zone.position) < 1e-4);
            // Its own twelve degrees, and a little for how much nearer it draws.
            assert!(s.turn.angle_between(rest).to_degrees() < 12.0 + 0.34 * 70.0 + 0.5);
        }
    }

    /// The real systems, sixty times a second, with thumbs that do as they are told.
    fn play() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 60.0)))
            .init_resource::<CameraConfig>()
            .init_resource::<Cameras>()
            .init_resource::<Town>()
            .init_resource::<Pad>()
            .init_resource::<Battle>()
            .add_systems(Update, (toggle, basis, crate::hero::walk, drive).chain());
        let world = app.world_mut();
        world.spawn((Camera3d::default(), Transform::default(), Projection::from(PerspectiveProjection::default())));
        world.spawn(Player { at: vec3(0.0, 0.0, 3.4), yaw: PI, going: Vec3::ZERO });
        for zone in crate::town::shots() {
            world.spawn(zone);
        }
        app.update();
        app
    }

    fn step(app: &mut App, stick: Vec2, look: Vec2, toggled: bool) -> (Shot, Vec3, f32) {
        {
            let mut pad = app.world_mut().resource_mut::<Pad>();
            (pad.stick, pad.look, pad.toggled) = (stick, look, toggled);
        }
        app.update();
        let shown = app.world().resource::<Cameras>().shown;
        let mut players = app.world_mut().query::<&Player>();
        let p = players.single(app.world()).unwrap();
        (shown, p.going, p.yaw)
    }

    fn tell(app: &mut App) -> String {
        let mut players = app.world_mut().query::<&Player>();
        let at = players.single(app.world()).unwrap().at;
        let c = app.world().resource::<Cameras>();
        format!("player {at}, camera {}, mode {:?} mix {} arm {} zone {:?} from {:?} shift {}", c.shown.eye, c.mode, c.mix, c.arm, c.zone, c.last, c.shift)
    }

    #[test]
    fn changing_over_is_smooth_takes_three_quarters_of_a_second_and_never_turns_the_player_round() {
        for held in [Vec2::ZERO, Vec2::Y, Vec2::X, vec2(-0.7, -0.7)] {
            let mut app = play();
            // Look the other way first, so that the two cameras disagree about everything.
            for _ in 0..60 {
                step(&mut app, Vec2::ZERO, vec2(0.035, 0.0), false);
            }
            for _ in 0..30 {
                step(&mut app, held, Vec2::ZERO, false);
            }
            let (mut last, going, _) = step(&mut app, held, Vec2::ZERO, false);
            for over in 0..2 {
                let (mut frames, mut pace) = (0, 0.07f32);
                loop {
                    let (now, way, _) = step(&mut app, held, Vec2::ZERO, frames == 0);
                    frames += 1;
                    // The two may stand twenty metres apart, so it is quick in the middle, but it gets
                    // there and stops there gently.
                    let went = now.eye.distance(last.eye);
                    assert!(went < 1.0 && (went - pace).abs() < 0.3, "jumped {went} after {pace} at {frames}, {held}: {}", tell(&mut app));
                    pace = went;
                    assert!(now.turn.angle_between(last.turn) < 0.16, "spun {} at {frames}, {held}", now.turn.angle_between(last.turn));
                    assert!((now.fov - last.fov).abs() < 0.01);
                    if held != Vec2::ZERO && way.length() > 1.0 {
                        assert!(way.angle_between(going) < 0.2, "turned {} at {frames}, {held}", way.angle_between(going));
                    }
                    last = now;
                    let mix = app.world().resource::<Cameras>().mix;
                    if mix == (1 - over) as f32 {
                        break;
                    }
                }
                assert!((44..=47).contains(&frames), "{frames} frames");
            }
        }
    }

    #[test]
    fn the_fixed_camera_takes_no_notice_of_the_look_thumb_and_the_close_one_does() {
        let mut app = play();
        let (before, ..) = step(&mut app, Vec2::ZERO, Vec2::ZERO, false);
        let (after, ..) = step(&mut app, Vec2::ZERO, vec2(0.2, 0.0), false);
        assert!(before.turn.angle_between(after.turn) > 0.1);
        step(&mut app, Vec2::ZERO, Vec2::ZERO, true);
        for _ in 0..60 {
            step(&mut app, Vec2::ZERO, Vec2::ZERO, false);
        }
        let (before, ..) = step(&mut app, Vec2::ZERO, Vec2::ZERO, false);
        let (after, ..) = step(&mut app, Vec2::ZERO, vec2(0.4, 0.3), false);
        assert!(before.turn.angle_between(after.turn) < 1e-3 && before.eye.distance(after.eye) < 1e-3);
    }

    #[test]
    fn the_close_camera_is_never_in_a_wall_and_the_player_is_never_out_of_a_shot() {
        let mut app = play();
        for fixed in [false, true] {
            for i in 0..5400 {
                // Up and down the town, looking about.
                let a = i as f32 * 0.004;
                let stick = Vec2::from_angle(a * 2.3 + (a * 0.7).sin() * 2.0);
                let (s, ..) = step(&mut app, stick, vec2((a * 1.7).sin() * 0.02, (a * 2.9).cos() * 0.008), i == 0 && fixed);
                let mut players = app.world_mut().query::<&Player>();
                let at = players.single(app.world()).unwrap().at;
                if !fixed {
                    let gap = app.world().resource::<Town>().ground.gap(vec2(s.eye.x, s.eye.z), s.eye.y - 0.24, crate::ground::THIN);
                    assert!(gap > 0.1, "camera {gap} from a wall at {} with the player at {at}", s.eye);
                } else if i > 60 {
                    let to = s.turn.inverse() * (at + Vec3::Y - s.eye);
                    // Sixteen to nine is the squarest screen a phone held sideways has.
                    let (x, y) = ((to.x / -to.z) / 1.77, to.y / -to.z);
                    let edge = (s.fov / 2.0).tan();
                    assert!(to.z < 0.0 && x.abs() < edge && y.abs() < edge, "out of the picture at {at}: {x} {y} of {edge}");
                }
            }
        }
    }
}
