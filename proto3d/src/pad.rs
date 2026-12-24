//! What the thumbs, the keys and the mouse are doing, and the few things drawn on the screen.
//! The screen is laid out as if it were 412 high, whatever its real size.

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    input::{mouse::AccumulatedMouseMotion, touch::Touch},
    prelude::*,
    ui::UiScale,
};

use crate::camera::{CameraMode, Cameras};

const HIGH: f32 = 412.0;
/// How far a thumb travels for full speed, and where the stick rests.
const REACH: f32 = 52.0;
const REST: Vec2 = vec2(104.0, HIGH - 100.0);
/// The camera button: from the right edge, and from the top.
const BUTTON: Vec2 = vec2(62.0, 56.0);
const BUTTON_SIZE: f32 = 64.0;

#[derive(Resource, Default)]
pub struct Pad {
    /// Right and up, no longer than 1.
    pub stick: Vec2,
    /// How far the look finger or mouse went this frame, as a share of the screen's height.
    pub look: Vec2,
    /// The camera is to change over.
    pub toggled: bool,
    /// The stick thumb: which finger, and where it came down.
    thumb: Option<(u64, Vec2)>,
    /// The look finger, and where it was last frame.
    eye: Option<(u64, Vec2)>,
    touched: bool,
}

#[derive(Component)]
pub struct Rim;
#[derive(Component)]
pub struct Knob;
#[derive(Component)]
pub struct ModeName;
#[derive(Component)]
pub struct Rate;

pub fn read(
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    moved: Res<AccumulatedMouseMotion>,
    window: Single<&Window>,
    mut pad: ResMut<Pad>,
    mut scale: ResMut<UiScale>,
) {
    let size = vec2(window.width(), window.height()).max(Vec2::ONE);
    let k = size.y / HIGH;
    if scale.0 != k {
        scale.0 = k;
    }
    let wide = size.x / k;
    // Fingers are reported where they are on the page, not on the smaller picture; the mouse is not.
    let finger = |t: &Touch| t.position() * crate::web::shrink() / k;
    let on_button = |p: Vec2| p.distance(vec2(wide - BUTTON.x, BUTTON.y)) < BUTTON_SIZE * 0.5 + 10.0;

    pad.toggled = keys.just_pressed(KeyCode::KeyV);
    pad.look = Vec2::ZERO;
    for t in touches.iter_just_pressed() {
        pad.touched = true;
        let p = finger(t);
        if on_button(p) {
            pad.toggled = true;
        } else if p.x < wide * 0.45 {
            if pad.thumb.is_none_or(|(id, _)| touches.get_pressed(id).is_none()) {
                pad.thumb = Some((t.id(), p));
            }
        } else if pad.eye.is_none_or(|(id, _)| touches.get_pressed(id).is_none()) {
            pad.eye = Some((t.id(), p));
        }
    }
    pad.stick = Vec2::ZERO;
    if let Some((id, from)) = pad.thumb {
        match touches.get_pressed(id) {
            Some(t) => {
                let pull = (finger(t) - from) / REACH;
                // A little play in the middle.
                if pull.length() > 0.12 {
                    pad.stick = (pull * vec2(1.0, -1.0)).clamp_length_max(1.0);
                }
            }
            None => pad.thumb = None,
        }
    }
    if let Some((id, was)) = pad.eye {
        match touches.get_pressed(id) {
            Some(t) => {
                // Not the engine's own difference, which stays as it was while a finger rests.
                pad.look = (finger(t) - was) / HIGH;
                pad.eye = Some((id, finger(t)));
            }
            None => pad.eye = None,
        }
    }

    // Keys and mouse. The mouse turns the camera while a button is held.
    let key = |a: KeyCode, b: KeyCode| f32::from(u8::from(keys.pressed(a) || keys.pressed(b)));
    let walk = vec2(
        key(KeyCode::KeyD, KeyCode::ArrowRight) - key(KeyCode::KeyA, KeyCode::ArrowLeft),
        key(KeyCode::KeyW, KeyCode::ArrowUp) - key(KeyCode::KeyS, KeyCode::ArrowDown),
    );
    if walk != Vec2::ZERO {
        pad.stick = walk.normalize();
    }
    if let Some(p) = window.cursor_position()
        && mouse.just_pressed(MouseButton::Left)
        && on_button(p / k)
    {
        pad.toggled = true;
    }
    if mouse.any_pressed([MouseButton::Left, MouseButton::Right]) {
        pad.look += moved.delta / size.y;
    }
}

pub fn lay_out(mut commands: Commands) {
    let gold = Color::srgb(0.95, 0.76, 0.36);
    let night = Color::srgba(0.06, 0.03, 0.12, 0.55);
    let round = |d: f32| Node {
        position_type: PositionType::Absolute,
        width: px(d),
        height: px(d),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::MAX,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let words = |size: f32| TextFont { font_size: FontSize::Px(size), ..default() };
    commands.spawn((Rim, round(REACH * 2.0 + 8.0), BorderColor::all(gold.with_alpha(0.55)), BackgroundColor(night.with_alpha(0.30))));
    commands.spawn((Knob, round(46.0), BorderColor::all(gold.with_alpha(0.8)), BackgroundColor(night)));
    let button = Node { right: px(BUTTON.x - BUTTON_SIZE / 2.0), top: px(BUTTON.y - BUTTON_SIZE / 2.0), flex_direction: FlexDirection::Column, ..round(BUTTON_SIZE) };
    commands.spawn((
        button,
        BorderColor::all(gold),
        BackgroundColor(night),
        children![(Text::new("CAM"), words(15.0), TextColor(gold)), (ModeName, Text::new("CLOSE"), words(12.0), TextColor(Color::WHITE))],
    ));
    commands.spawn((
        Rate,
        Text::new(""),
        words(12.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.75)),
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, left: px(14), top: px(10), ..default() },
    ));
}

pub fn show(
    pad: Res<Pad>,
    cameras: Res<Cameras>,
    store: Res<DiagnosticsStore>,
    time: Res<Time>,
    mut next: Local<f32>,
    mut rims: Query<&mut Node, (With<Rim>, Without<Knob>)>,
    mut knobs: Query<&mut Node, (With<Knob>, Without<Rim>)>,
    mut names: Query<&mut Text, (With<ModeName>, Without<Rate>)>,
    mut rates: Query<&mut Text, (With<Rate>, Without<ModeName>)>,
) {
    let from = pad.thumb.map_or(REST, |t| t.1);
    let at = from + pad.stick * vec2(1.0, -1.0) * REACH;
    for mut n in &mut rims {
        (n.left, n.top) = (px(from.x - REACH - 4.0), px(from.y - REACH - 4.0));
    }
    for mut n in &mut knobs {
        (n.left, n.top) = (px(at.x - 23.0), px(at.y - 23.0));
    }
    let name = match cameras.mode {
        CameraMode::OverShoulder => "CLOSE",
        CameraMode::FixedCinematic => "FIXED",
    };
    for mut t in &mut names {
        if t.0 != name {
            t.0 = name.to_owned();
        }
    }
    // Four times a second, or nobody could read it.
    if time.elapsed_secs() > *next {
        *next = time.elapsed_secs() + 0.25;
        let fps = rate(&store);
        let how = if pad.touched { "left thumb: walk   right thumb: look round" } else { "WASD: walk   hold mouse: look round   V: camera" };
        for mut t in &mut rates {
            t.0 = format!("Hellrift 3D prototype   {fps:.0} fps\n{how}");
        }
    }
}

pub fn rate(store: &DiagnosticsStore) -> f64 {
    store.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()).unwrap_or(0.0)
}
