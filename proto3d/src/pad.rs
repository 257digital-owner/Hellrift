//! What the thumbs, the keys and the mouse are doing, and the few things drawn on the screen.
//! The screen is laid out as if it were 412 high, whatever its real size.

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    input::{mouse::AccumulatedMouseMotion, touch::Touch},
    prelude::*,
    ui::UiScale,
};

use crate::battle::{Battle, Phase};
use crate::camera::{CameraMode, Cameras};

const HIGH: f32 = 412.0;
/// How far a thumb travels for full speed, and where the stick rests.
const REACH: f32 = 52.0;
const REST: Vec2 = vec2(104.0, HIGH - 100.0);
/// The camera button: from the right edge, and from the top.
const BUTTON: Vec2 = vec2(300.0 * FLAT, 36.0 * FLAT + 8.0);
const BUTTON_SIZE: f32 = 44.0;
/// The 2D game lays its screen out 720 high. Its buttons are here just where they are there.
const FLAT: f32 = HIGH / 720.0;
/// One of its buttons: from the right edge, from the bottom, and its radius, in its own measure.
const fn as_flat(x: f32, y: f32, r: f32) -> Vec3 {
    vec3(x * FLAT, y * FLAT, r * 2.0 * FLAT)
}
/// The fighting buttons: from the right edge, from the bottom, and how wide.
pub const STRIKE: Vec3 = as_flat(112.0, 112.0, 64.0);
pub const ROLL: Vec3 = as_flat(298.0, 300.0, 40.0);
pub const BLOCK: Vec3 = as_flat(182.0, 348.0, 36.0);
pub const ULT: Vec3 = as_flat(374.0, 62.0, 44.0);
pub const DRINK: Vec3 = as_flat(374.0, 170.0, 34.0);
pub const FATAL: Vec3 = as_flat(488.0, 76.0, 50.0);
/// The blessing that was kept.
pub const BLESS: Vec3 = as_flat(488.0, 196.0, 38.0);
/// The four skills, in an arc round the strike button, from its left to above it.
pub const SKILL: [Vec3; 4] = [as_flat(280.0, 112.0, 40.0), as_flat(257.5, 196.0, 40.0), as_flat(196.0, 257.5, 40.0), as_flat(112.0, 280.0, 40.0)];

#[derive(Resource, Default)]
pub struct Pad {
    /// Right and up, no longer than 1.
    pub stick: Vec2,
    /// How far the look finger or mouse went this frame, as a share of the screen's height.
    pub look: Vec2,
    /// The camera is to change over.
    pub toggled: bool,
    /// The strike button is held, and has just been pressed.
    pub strike: bool,
    pub struck_now: bool,
    pub roll: bool,
    pub ult: bool,
    pub skill: Option<usize>,
    pub fatal: bool,
    /// The block is being held.
    pub block: bool,
    pub drink: bool,
    pub bless: bool,
    /// The finger on the block button.
    shield: Option<u64>,
    /// Which way to go over the ground, when it is not the stick that says so.
    pub way: Option<Vec2>,
    /// The finger on the strike button.
    hand: Option<u64>,
    /// The stick thumb: which finger, and where it came down.
    thumb: Option<(u64, Vec2)>,
    /// The look finger, and where it was last frame.
    eye: Option<(u64, Vec2)>,
    pub touched: bool,
}

#[derive(Component)]
pub struct Rim;
#[derive(Component)]
pub struct Knob;
#[derive(Component)]
pub struct ModeName;
#[derive(Component)]
pub struct Rate;

/// Whether a place on a screen this wide is on one of the round buttons.
fn on(button: Vec3, p: Vec2, wide: f32) -> bool {
    p.distance(vec2(wide - button.x, HIGH - button.y)) < button.z * 0.5 + 2.0
}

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
    let on_button = |p: Vec2| p.distance(vec2(wide - BUTTON.x, BUTTON.y)) < BUTTON_SIZE * 0.5 + 10.0;

    pad.toggled = keys.just_pressed(KeyCode::KeyV);
    pad.look = Vec2::ZERO;
    pad.way = None;
    pad.struck_now = keys.just_pressed(KeyCode::KeyJ);
    // The same keys as the 2D game.
    pad.roll = keys.just_pressed(KeyCode::ShiftLeft) || keys.just_pressed(KeyCode::KeyC);
    pad.ult = keys.just_pressed(KeyCode::Space);
    pad.drink = keys.just_pressed(KeyCode::KeyH);
    pad.fatal = keys.just_pressed(KeyCode::KeyX);
    pad.bless = keys.just_pressed(KeyCode::KeyB);
    pad.skill = [KeyCode::KeyQ, KeyCode::KeyE, KeyCode::KeyR, KeyCode::KeyF].iter().position(|&k| keys.just_pressed(k));
    let down = fingers(&touches, k);
    let still = |id: u64| down.iter().any(|f| f.id == id);
    for f in down.iter().filter(|f| f.new) {
        pad.touched |= !f.mouse;
        if on_button(f.at) {
            pad.toggled = true;
        } else if on(ROLL, f.at, wide) {
            pad.roll = true;
        } else if on(ULT, f.at, wide) {
            pad.ult = true;
        } else if on(FATAL, f.at, wide) {
            pad.fatal = true;
        } else if on(BLESS, f.at, wide) {
            pad.bless = true;
        } else if on(BLOCK, f.at, wide) {
            pad.shield = Some(f.id);
        } else if let Some(i) = SKILL.iter().position(|&b| on(b, f.at, wide)) {
            pad.skill = Some(i);
        } else if on(DRINK, f.at, wide) {
            pad.drink = true;
        } else if f.at.x < wide * 0.45 {
            if pad.thumb.is_none_or(|(id, _)| !still(id) || id == f.id) {
                pad.thumb = Some((f.id, f.at));
            }
        } else {
            // The thumb that strikes can slide to look round as well.
            if on(STRIKE, f.at, wide) {
                pad.struck_now = true;
                pad.hand = Some(f.id);
            }
            if pad.eye.is_none_or(|(id, _)| !still(id) || id == f.id) {
                pad.eye = Some((f.id, f.at));
            }
        }
    }
    if pad.hand.is_some_and(|id| !still(id)) {
        pad.hand = None;
    }
    pad.strike = pad.hand.is_some() || keys.pressed(KeyCode::KeyJ);
    if pad.shield.is_some_and(|id| !still(id)) {
        pad.shield = None;
    }
    pad.block = pad.shield.is_some() || keys.pressed(KeyCode::KeyG);
    let at = |id: u64| down.iter().find(|f| f.id == id).map(|f| f.at);
    pad.stick = Vec2::ZERO;
    if let Some((id, from)) = pad.thumb {
        match at(id) {
            Some(now) => {
                let pull = (now - from) / REACH;
                // A little play in the middle.
                if pull.length() > 0.12 {
                    pad.stick = (pull * vec2(1.0, -1.0)).clamp_length_max(1.0);
                }
            }
            None => pad.thumb = None,
        }
    }
    if let Some((id, was)) = pad.eye {
        match at(id) {
            Some(now) => {
                // Not the engine's own difference, which stays as it was while a finger rests.
                pad.look = (now - was) / HIGH;
                pad.eye = Some((id, now));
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
    // On the web the page reports the mouse along with the fingers.
    if cfg!(not(target_arch = "wasm32")) {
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
}

/// A finger on the screen, where the screen is 412 high.
struct Finger {
    id: u64,
    at: Vec2,
    new: bool,
    mouse: bool,
}

/// The fingers that are down, or came and went since last asked.
fn fingers(touches: &Touches, k: f32) -> Vec<Finger> {
    if cfg!(target_arch = "wasm32") {
        return crate::web::fingers().split(';').filter_map(from_page).collect();
    }
    let new: Vec<u64> = touches.iter_just_pressed().map(Touch::id).collect();
    touches
        .iter()
        .chain(touches.iter_just_released().filter(|t| new.contains(&t.id())))
        .map(|t| Finger { id: t.id(), at: t.position() / k, new: new.contains(&t.id()), mouse: false })
        .collect()
}

/// One finger as the page writes it: `id x y new`, x and y in shares of the page's height.
fn from_page(line: &str) -> Option<Finger> {
    let mut words = line.split(' ');
    let id = words.next()?.parse().ok()?;
    let x: f32 = words.next()?.parse().ok()?;
    let y: f32 = words.next()?.parse().ok()?;
    let new = words.next()? == "1";
    // A browser numbers the mouse 1 and fingers from 2 up.
    Some(Finger { id, at: vec2(x, y) * HIGH, new, mouse: id == 1 })
}

pub fn lay_out(mut commands: Commands) {
    let gold = Color::srgb(0.95, 0.76, 0.36);
    let night = Color::srgba(0.06, 0.03, 0.12, 0.55);
    commands.spawn((Rim, round(REACH * 2.0 + 8.0), BorderColor::all(gold.with_alpha(0.55)), BackgroundColor(night.with_alpha(0.30))));
    commands.spawn((Knob, round(46.0), BorderColor::all(gold.with_alpha(0.8)), BackgroundColor(night)));
    let button = Node { right: px(BUTTON.x - BUTTON_SIZE / 2.0), top: px(BUTTON.y - BUTTON_SIZE / 2.0), flex_direction: FlexDirection::Column, ..round(BUTTON_SIZE) };
    commands.spawn((
        button,
        BorderColor::all(gold),
        BackgroundColor(night),
        children![(Text::new("VIEW"), words(13.0), TextColor(gold)), (ModeName, Text::new("CLOSE"), words(12.0), TextColor(Color::WHITE))],
    ));
    commands.spawn((
        Rate,
        Text::new(""),
        words(12.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.75)),
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, left: px(16), top: px(54), ..default() },
    ));
}

/// A round thing on the screen, this wide.
pub fn round(d: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: px(d),
        height: px(d),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::MAX,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

/// Puts something on the screen, and leaves it alone if it is there already: whatever is touched has
/// the engine lay out the whole screen again.
pub fn put(node: &mut Mut<Node>, at: Vec2) {
    let (left, top) = (px(at.x.round()), px(at.y.round()));
    if node.left != left || node.top != top {
        (node.left, node.top) = (left, top);
    }
}

pub fn words(size: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(size), ..default() }
}

pub fn show(
    pad: Res<Pad>,
    cameras: Res<Cameras>,
    battle: Res<Battle>,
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
        put(&mut n, from - REACH - 4.0);
    }
    for mut n in &mut knobs {
        put(&mut n, at - 23.0);
    }
    let name = match cameras.mode {
        CameraMode::OverShoulder => "CLOSE",
        CameraMode::FixedCinematic => "WIDE",
    };
    for mut t in &mut names {
        if t.0 != name {
            t.0 = name.to_owned();
        }
    }
    // Four times a second, or nobody could read it.
    if time.elapsed_secs() > *next {
        *next = time.elapsed_secs() + 0.25;
        // A filmed game runs to the camera's clock, so its frame rate would mean nothing.
        // The frame rate only when somebody goes looking for it.
        let mut line = if std::env::var_os("HELLRIFT_FPS").is_none() { String::new() } else { format!("{:.0} fps  {}", rate(&store), crate::web::cost()) };
        if battle.phase == Phase::Calm {
            line += if pad.touched { "\nLeft thumb walks, right thumb looks round" } else { "\nWASD walk   J strike   Q E R F skills   Space ultimate   X fatal   G block   C roll   H potion   B blessing" };
        }
        for mut t in &mut rates {
            if t.0 != line {
                t.0.clone_from(&line);
            }
        }
    }
}

pub fn rate(store: &DiagnosticsStore) -> f64 {
    store.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_buttons_share_a_place() {
        let all = [STRIKE, ROLL, BLOCK, ULT, DRINK, FATAL, BLESS, SKILL[0], SKILL[1], SKILL[2], SKILL[3]];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.truncate().distance(b.truncate()) > (a.z + b.z) * 0.5, "{a} and {b}");
            }
        }
    }

    #[test]
    fn a_finger_from_the_page_is_read() {
        let f = from_page("7 2 0.5 1").unwrap();
        assert!(f.id == 7 && f.new && !f.mouse && f.at.distance(vec2(824.0, 206.0)) < 0.01);
        assert!(from_page("").is_none());
    }
}
