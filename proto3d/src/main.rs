//! Hellrift in 3D: one complete level. The square of Lastlight, a Paladin, five waves out of the Rift
//! and its Warden, seen through either of two cameras.

mod battle;
mod camera;
mod ground;
mod hero;
mod hud;
mod moves;
mod pad;
mod painted;
mod picture;
mod show;
mod step;
mod town;
mod web;

use bevy::{
    asset::AssetMetaCheck,
    core_pipeline::tonemapping::Tonemapping,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    light::cluster::ClusterConfig,
    pbr::PbrPlugin,
    prelude::*,
    time::{TimeSystems, TimeUpdateStrategy},
    window::WindowResizeConstraints,
};
use std::time::Duration;

use camera::{CameraConfig, CameraMode, Cameras, FixedCameraZone, heading};
use hero::{Figure, Player, Rig};

fn main() {
    let window = Window {
        title: "Hellrift 3D".into(),
        canvas: Some("#game".into()),
        fit_canvas_to_parent: true,
        // The page may count the picture as very small and show it larger.
        resize_constraints: WindowResizeConstraints { min_width: 16.0, min_height: 16.0, ..default() },
        ..default()
    };
    // On the web the models lie beside the page; from a checkout they are the 2D game's own.
    let folder = if cfg!(target_arch = "wasm32") { "assets" } else { ".." };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin { primary_window: Some(window), ..default() })
                // Everything is painted straight onto the picture, so nothing need be made ready for lamps.
                .set(PbrPlugin { prepass_enabled: false, add_default_deferred_lighting_plugin: false, ..default() })
                .set(AssetPlugin { file_path: folder.into(), meta_check: AssetMetaCheck::Never, ..default() }),
        )
        .add_plugins((FrameTimeDiagnosticsPlugin::default(), painted::PaintedPlugin))
        .insert_resource(town::lights())
        .insert_resource(ClearColor(Color::srgb(0.035, 0.016, 0.055)))
        .init_resource::<CameraConfig>()
        .init_resource::<Cameras>()
        .init_resource::<town::Town>()
        .init_resource::<pad::Pad>()
        .init_resource::<battle::Battle>()
        .init_resource::<hud::News>()
        .add_observer(hero::string_up)
        .add_systems(First, film.before(TimeSystems))
        .add_systems(Startup, (show::prepare, (town::build, hud::lay_out, pad::lay_out, open_eye)).chain())
        .add_systems(
            Update,
            (
                (pad::read, camera::toggle, camera::basis, show::fight, hero::walk, show::cast, hero::stride, camera::drive).chain(),
                (hero::animate, town::liven, show::cues, show::motes, show::gather, pad::show, hud::show, hud::float, spare, report).chain(),
            )
                .chain(),
        )
        .run();
}

/// When the game is being filmed its clock stands still, except for one step each time it is asked.
fn film(mut clock: ResMut<TimeUpdateStrategy>, mut filmed: Local<Option<bool>>) {
    if *filmed.get_or_insert_with(web::filmed) {
        *clock = TimeUpdateStrategy::ManualDuration(if web::step() { Duration::from_millis(50) } else { Duration::ZERO });
    }
}

/// The one camera.
fn open_eye(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::from(PerspectiveProjection { near: 0.08, far: 200.0, ..default() }),
        // The game's own paint sees to the haze and the film curve, and there are no lamps to sort.
        Tonemapping::None,
        ClusterConfig::None,
        Msaa::Sample4,
    ));
}

/// Lets the smoothing of edges go when the phone cannot keep up. The page says when.
fn spare(time: Res<Time>, mut next: Local<f32>, mut eye: Single<&mut Msaa, With<Camera3d>>) {
    if time.elapsed_secs() > *next {
        *next = time.elapsed_secs() + 1.0;
        if **eye != Msaa::Off && web::hurried() {
            **eye = Msaa::Off;
        }
    }
}

/// Tells the page when everything has arrived, and a test what every frame looked like.
fn report(
    figures: Query<Has<Rig>, With<Figure>>,
    zones: Query<&FixedCameraZone>,
    player: Single<&Player>,
    cameras: Res<Cameras>,
    town: Res<town::Town>,
    pad: Res<pad::Pad>,
    battle: Res<battle::Battle>,
    time: Res<Time>,
    store: Res<DiagnosticsStore>,
    mut frames: Local<u32>,
    mut watched: Local<bool>,
) {
    if *frames < 12 {
        if figures.iter().all(|there| there) {
            *frames += 1;
        }
        if *frames == 12 {
            *watched = web::watched();
            web::ready();
        }
        return;
    }
    if !*watched {
        return;
    }
    let (s, p) = (cameras.shown, player.at);
    let ahead = s.turn * Vec3::NEG_Z;
    let zone = cameras.zone.and_then(|z| zones.get(z).ok()).map_or(-1, |z| z.priority);
    // How far the player is from the middle of the picture, right and up, in degrees.
    let to = s.turn.inverse() * (p + Vec3::Y - s.eye);
    let off = vec2(to.x.atan2(-to.z), to.y.atan2(-to.z)) * 57.29578;
    let way = cameras.basis.way(Vec2::Y);
    web::trace(&format!(
        "{{\"t\":{:.4},\"fixed\":{},\"mix\":{:.4},\"eye\":[{:.3},{:.3},{:.3}],\"yaw\":{:.4},\"tip\":{:.4},\"fov\":{:.3},\"at\":[{:.3},{:.3}],\"face\":{:.4},\"zone\":{zone},\"clear\":{:.3},\"off\":[{:.1},{:.1}],\"way\":{:.4},\"stick\":[{:.2},{:.2}],\"fps\":{:.1},{}}}",
        time.elapsed_secs(), cameras.mode == CameraMode::FixedCinematic, cameras.mix, s.eye.x, s.eye.y, s.eye.z,
        ahead.x.atan2(ahead.z), ahead.y.asin(), s.fov.to_degrees(), p.x, p.z, player.yaw,
        town.ground.gap(vec2(s.eye.x, s.eye.z), s.eye.y - 0.1, ground::THIN), off.x, off.y, way.x.atan2(way.z), pad.stick.x, pad.stick.y, pad::rate(&store), show::tally(&battle),
    ));
    debug_assert!((heading(player.yaw).length() - 1.0).abs() < 1e-3);
}
