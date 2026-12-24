//! What the fight looks and sounds like: the figures of the foes, light on the blades, sparks, fire
//! and the marks on the floor. It reads the fight and its cues and changes nothing in it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{light::NotShadowCaster, prelude::*};

use crate::battle::{Battle, Cue, Kind, LIFE, Phase};
use crate::hero::{Figure, Foemark, Player};
use crate::pad::Pad;
use crate::picture;
use crate::town::{Shape, Town};

/// A picture on the sheet of effects: left, top, width and height, of 1024.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Glow,
    Star,
    Ring,
    Smoke,
    Crack,
    Rays,
    Rune,
    Blast,
}

impl Piece {
    const ALL: [Piece; 8] = [Piece::Glow, Piece::Star, Piece::Ring, Piece::Smoke, Piece::Crack, Piece::Rays, Piece::Rune, Piece::Blast];
    fn at(self) -> [f32; 4] {
        match self {
            Piece::Glow => [0.0, 384.0, 128.0, 128.0],
            Piece::Star => [128.0, 384.0, 128.0, 128.0],
            Piece::Ring => [256.0, 384.0, 128.0, 128.0],
            Piece::Smoke => [512.0, 384.0, 128.0, 128.0],
            Piece::Crack => [0.0, 512.0, 128.0, 128.0],
            Piece::Rays => [256.0, 512.0, 128.0, 128.0],
            Piece::Rune => [512.0, 640.0, 256.0, 256.0],
            Piece::Blast => [512.0, 0.0, 128.0, 128.0],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hue {
    Fire,
    Gold,
    Green,
    Violet,
    Red,
    White,
    Dust,
}

impl Hue {
    const ALL: [Hue; 7] = [Hue::Fire, Hue::Gold, Hue::Green, Hue::Violet, Hue::Red, Hue::White, Hue::Dust];
    fn light(self) -> LinearRgba {
        match self {
            Hue::Fire => LinearRgba::rgb(3.0, 0.85, 0.12),
            Hue::Gold => LinearRgba::rgb(2.6, 1.65, 0.45),
            Hue::Green => LinearRgba::rgb(0.35, 2.4, 0.30),
            Hue::Violet => LinearRgba::rgb(1.5, 0.45, 2.8),
            Hue::Red => LinearRgba::rgb(2.8, 0.16, 0.12),
            Hue::White => LinearRgba::rgb(2.2, 2.2, 2.6),
            Hue::Dust => LinearRgba::rgb(0.16, 0.13, 0.15),
        }
    }
}

/// Everything that glows is drawn with these: one paint for each hue at each of these strengths.
const FADES: usize = 5;

#[derive(Resource)]
pub struct Glows {
    cards: Vec<Handle<Mesh>>,
    paints: Vec<[Handle<StandardMaterial>; FADES]>,
    slash: Handle<Mesh>,
    lance: Handle<Mesh>,
    /// Sixteen pictures of one flame.
    pub flames: Vec<Handle<Mesh>>,
    figures: Vec<Handle<WorldAsset>>,
    shade: (Handle<Mesh>, Handle<StandardMaterial>),
}

impl Glows {
    pub fn card(&self, piece: Piece) -> Handle<Mesh> {
        self.cards[piece as usize].clone()
    }
    pub fn paint(&self, hue: Hue, strength: f32) -> Handle<StandardMaterial> {
        self.paints[hue as usize][((strength.clamp(0.0, 1.0) * FADES as f32).ceil() as usize).clamp(1, FADES) - 1].clone()
    }
    /// The soft dark patch under whoever stands there.
    pub fn shade(&self, wide: f32) -> (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform, NotShadowCaster) {
        (Mesh3d(self.shade.0.clone()), MeshMaterial3d(self.shade.1.clone()), Transform::from_xyz(0.0, 0.02, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(Vec3::splat(wide)), NotShadowCaster)
    }
}

/// An upright card one metre wide, `tall` high, standing on its middle or its foot.
fn card([x, y, w, h]: [f32; 4], tall: f32, foot: bool) -> Mesh {
    // A hair inside its edges, so that its neighbours on the sheet stay out of it.
    let (l, t, r, b) = ((x + 1.0) / 1024.0, (y + 1.0) / 1024.0, (x + w - 1.0) / 1024.0, (y + h - 1.0) / 1024.0);
    let (lo, hi) = if foot { (0.0, tall) } else { (-tall / 2.0, tall / 2.0) };
    let mut s = Shape::default();
    s.quad([vec3(-0.5, lo, 0.0), vec3(0.5, lo, 0.0), vec3(0.5, hi, 0.0), vec3(-0.5, hi, 0.0)], [vec2(l, b), vec2(r, b), vec2(r, t), vec2(l, t)]);
    s.mesh(false)
}

/// The sheet of a blade's sweep: a band of light along an arc, lying flat, bright at its outer edge.
fn sweep() -> Mesh {
    const N: usize = 18;
    let (mut s, wide) = (Shape::default(), 2.5f32);
    let p = |i: usize, r: f32| {
        let a = (i as f32 / N as f32 - 0.5) * wide;
        // It narrows towards where it came from.
        let r = if r < 1.0 { 2.25 - 1.15 * (i as f32 / N as f32).powf(0.8) } else { 2.25 };
        vec3(a.sin() * r, 0.0, a.cos() * r)
    };
    for i in 0..N {
        let u = |i: usize| (642.0 + 250.0 * i as f32 / N as f32) / 1024.0;
        // Only the lower half of the beam, so that the edge is hard and the inside soft.
        let (edge, inside) = (572.0 / 1024.0, 638.0 / 1024.0);
        s.quad([p(i, 0.0), p(i, 2.0), p(i + 1, 2.0), p(i + 1, 0.0)], [vec2(u(i), inside), vec2(u(i), edge), vec2(u(i + 1), edge), vec2(u(i + 1), inside)]);
    }
    s.mesh(false)
}

/// A lance of light: from nothing at the hand to its widest and away to a point, seen from any side.
fn spike() -> Mesh {
    let mut s = Shape::default();
    let (v, u0, u1) = (576.0 / 1024.0, 660.0 / 1024.0, 880.0 / 1024.0);
    let edge = 636.0 / 1024.0;
    for side in [Vec3::X, Vec3::Y] {
        for k in [-1.0, 1.0] {
            let wide = side * 0.27 * k;
            let (tail, waist, tip) = (Vec3::NEG_Z * 0.5, Vec3::Z * 0.12, Vec3::Z * 0.6);
            s.quad([tail, waist, waist + wide, tail], [vec2(u0, v), vec2(u1, v), vec2(u1, edge), vec2(u0, edge)]);
            s.quad([waist, tip, tip, waist + wide], [vec2(u0, v), vec2(u1, v), vec2(u1, edge), vec2(u0, edge)]);
        }
    }
    s.mesh(false)
}

pub fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
    files: Res<AssetServer>,
) {
    // The game's own lettering instead of the engine's.
    let _ = fonts.insert(AssetId::default(), Font::from_bytes(include_bytes!("../../assets/fonts/CrimsonText-SemiBold.ttf").to_vec()));
    let sheet = images.add(picture::read(include_bytes!("../art/fx.jpg"), true));
    let paints = Hue::ALL
        .map(|hue| {
            std::array::from_fn(|k| {
                let c = hue.light() * ((k + 1) as f32 / FADES as f32).powf(1.4);
                materials.add(StandardMaterial {
                    base_color: Color::LinearRgba(c.with_alpha(1.0)), base_color_texture: Some(sheet.clone()), unlit: true, fog_enabled: false,
                    alpha_mode: AlphaMode::Add, cull_mode: None, ..default()
                })
            })
        })
        .to_vec();
    let dark = images.add(crate::town::halo());
    commands.insert_resource(Glows {
        cards: Piece::ALL.map(|p| meshes.add(card(p.at(), 1.0, false))).to_vec(),
        paints,
        slash: meshes.add(sweep()),
        lance: meshes.add(spike()),
        flames: (0..16).map(|k| meshes.add(card([k as f32 * 64.0, 256.0, 64.0, 128.0], 2.0, true))).collect(),
        figures: Kind::ALL.map(|k| files.load(GltfAssetLabel::Scene(0).from_asset(format!("models/painted/{}.glb", k.nature().model)))).to_vec(),
        shade: (
            meshes.add(Rectangle::new(1.0, 1.0)),
            materials.add(StandardMaterial { base_color: Color::srgba(0.0, 0.0, 0.02, 0.85), base_color_texture: Some(dark), unlit: true, alpha_mode: AlphaMode::Blend, ..default() }),
        ),
    });
    // A light that flares with the great blows. It is always there, so that nothing has to be rebuilt.
    commands.spawn((Flare(0.0), PointLight { color: Color::srgb(1.0, 0.82, 0.5), intensity: 0.0, range: 14.0, ..default() }, Transform::from_xyz(0.0, 2.0, 0.0)));
    commands.spawn((Fill, PointLight { color: Color::srgb(1.0, 0.90, 0.78), intensity: 210_000.0, range: 9.0, ..default() }, Transform::default()));
    for _ in 0..10 {
        commands.spawn((Orb, Visibility::Hidden, Transform::default()));
    }
    for _ in 0..8 {
        commands.spawn((Warning, Visibility::Hidden, Transform::default()));
    }
}

/// Dresses the pools of orbs and warnings, which need the meshes made above.
pub fn dress(mut commands: Commands, glows: Res<Glows>, orbs: Query<Entity, With<Orb>>, warnings: Query<Entity, With<Warning>>) {
    for e in &orbs {
        commands.entity(e).insert((Mesh3d(glows.card(Piece::Glow)), MeshMaterial3d(glows.paint(Hue::Green, 1.0)), NotShadowCaster)).with_child((
            Mesh3d(glows.card(Piece::Star)), MeshMaterial3d(glows.paint(Hue::White, 0.8)), Transform::from_scale(Vec3::splat(0.5)), NotShadowCaster,
        ));
    }
    for e in &warnings {
        commands.entity(e).insert((Mesh3d(glows.card(Piece::Rune)), MeshMaterial3d(glows.paint(Hue::Red, 0.9)), NotShadowCaster)).with_child((
            Mesh3d(glows.card(Piece::Ring)), MeshMaterial3d(glows.paint(Hue::Fire, 1.0)), Transform::from_xyz(0.0, 0.0, 0.01), NotShadowCaster,
        ));
    }
}

#[derive(Component)]
pub struct Orb;
#[derive(Component)]
pub struct Warning;
#[derive(Component)]
pub struct Flare(f32);
/// A soft light that stays between the camera and the hero, so that nobody fights in the dark.
#[derive(Component)]
pub struct Fill;

pub fn fill(player: Single<&Player>, camera: Single<&Transform, (With<Camera3d>, Without<Fill>)>, mut fill: Single<&mut Transform, With<Fill>>) {
    let back = (camera.translation - player.at).with_y(0.0).normalize_or_zero();
    fill.translation = player.at + back * 1.6 + Vec3::Y * 2.9;
}

/// Something short-lived that glows.
#[derive(Component)]
pub struct Mote {
    age: f32,
    life: f32,
    going: Vec3,
    /// How fast it falls, and how much of its speed it loses each second.
    fall: f32,
    drag: f32,
    size: (f32, f32),
    spin: f32,
    hue: Hue,
    /// How it is turned, if not towards whoever is looking.
    lies: Option<Quat>,
    /// It turns about its own upright by this much over its life: a blade's sweep.
    sweeps: f32,
}

fn mote(hue: Hue, life: f32, size: (f32, f32)) -> Mote {
    Mote { age: 0.0, life, going: Vec3::ZERO, fall: 0.0, drag: 0.0, size, spin: 0.0, hue, lies: None, sweeps: 0.0 }
}

const FLAT: Quat = Quat::from_xyzw(-std::f32::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2);

/// Shows and sounds what has happened since the last picture.
pub fn cues(
    mut commands: Commands,
    glows: Res<Glows>,
    mut battle: ResMut<Battle>,
    mut flare: Single<(&mut Flare, &mut Transform)>,
    mut news: ResMut<crate::hud::News>,
    mut seed: Local<u32>,
) {
    let mut luck = || {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut put = |mesh: Handle<Mesh>, at: Vec3, m: Mote| {
        let place = Transform::from_translation(at).with_scale(Vec3::splat(if m.age < 0.0 { 0.001 } else { m.size.0.max(0.001) })).with_rotation(m.lies.unwrap_or_default());
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(glows.paint(m.hue, 1.0)), place, NotShadowCaster, m));
    };
    let up = |v: Vec2, high: f32| vec3(v.x, high, v.y);
    for cue in std::mem::take(&mut battle.cues) {
        match cue {
            Cue::Swing { at, yaw, step } => {
                let face = Quat::from_rotation_y(yaw);
                // Tilted as the arm goes: down across, straight on, or over the top.
                match step {
                    0 => {
                        for (hue, k) in [(Hue::Gold, 1.0), (Hue::White, 0.93)] {
                            put(glows.slash.clone(), up(at, 1.05), Mote { age: -0.06, lies: Some(face * Quat::from_rotation_z(-0.80)), sweeps: 1.9, ..mote(hue, 0.30, (0.88 * k, 1.05 * k)) });
                        }
                    }
                    1 => {
                        for (hue, k) in [(Hue::Gold, 1.5), (Hue::White, 0.8)] {
                            put(glows.lance.clone(), up(at, 1.2) + face * vec3(0.0, 0.0, 1.2), Mote { age: -0.08, lies: Some(face), going: face * Vec3::Z * 5.0, ..mote(hue, 0.26, (1.7 * k, 2.4 * k)) });
                        }
                    }
                    _ => {
                        for (hue, k) in [(Hue::Gold, 1.0), (Hue::White, 0.92)] {
                            put(glows.slash.clone(), up(at, 0.95), Mote { age: -0.09, lies: Some(face * Quat::from_rotation_z(FRAC_PI_2 + 0.12)), sweeps: -2.2, ..mote(hue, 0.36, (0.95 * k, 1.1 * k)) });
                        }
                    }
                }
            }
            Cue::Hit { at, high, amount, great } => {
                let from = up(at, high);
                put(glows.card(Piece::Star), from, Mote { spin: 3.0, ..mote(Hue::White, 0.16, if great { (2.0, 0.4) } else { (1.2, 0.3) }) });
                for _ in 0..if great { 12 } else { 6 } {
                    let a = luck() * TAU;
                    let going = vec3(a.cos(), 0.4 + luck() * 1.5, a.sin()) * (1.6 + 2.6 * luck());
                    put(glows.card(Piece::Glow), from, Mote { going, fall: 9.0, drag: 1.0, ..mote(if luck() < 0.6 { Hue::Fire } else { Hue::Red }, 0.35 + 0.3 * luck(), (0.17, 0.02)) });
                }
                news.number(from + Vec3::Y * 0.5, format!("{amount:.0}"), if great { Color::srgb(1.0, 0.84, 0.28) } else { Color::WHITE }, great);
            }
            Cue::Hurt { amount } => {
                news.hurt = 1.0;
                news.number_on_hero(format!("-{amount:.0}"), Color::srgb(1.0, 0.30, 0.24));
            }
            Cue::Healed { amount } => {
                news.number_on_hero(format!("+{amount:.0}"), Color::srgb(0.45, 1.0, 0.45));
            }
            Cue::Slam { at, radius } => {
                let r = radius * 2.0;
                put(glows.card(Piece::Crack), up(at, 0.03), Mote { lies: Some(FLAT * Quat::from_rotation_z(luck() * TAU)), ..mote(Hue::Fire, 0.9, (r * 1.1, r * 1.25)) });
                put(glows.card(Piece::Ring), up(at, 0.05), Mote { lies: Some(FLAT), ..mote(Hue::Gold, 0.45, (r * 0.3, r * 1.5)) });
                for _ in 0..7 {
                    let a = luck() * TAU;
                    let d = vec3(a.cos(), 0.0, a.sin());
                    put(glows.card(Piece::Smoke), up(at, 0.25) + d * radius * 0.5, Mote { going: d * 2.2 + Vec3::Y * 0.7, drag: 2.5, spin: luck() * 2.0 - 1.0, ..mote(Hue::Dust, 0.8 + 0.3 * luck(), (radius * 0.5, radius * 1.3)) });
                    put(glows.card(Piece::Glow), up(at, 0.1), Mote { going: d * (1.5 + 2.0 * luck()) + Vec3::Y * (2.5 + 2.5 * luck()), fall: 10.0, ..mote(Hue::Fire, 0.55, (0.14, 0.02)) });
                }
            }
            Cue::Dawn { at } => {
                for (piece, hue, life, size) in [(Piece::Rune, Hue::Gold, 1.1, (3.0, 9.5)), (Piece::Ring, Hue::White, 0.7, (1.0, 12.5)), (Piece::Rays, Hue::Gold, 0.9, (3.0, 10.0))] {
                    put(glows.card(piece), up(at, 0.05), Mote { lies: Some(FLAT), spin: 0.8, ..mote(hue, life, size) });
                }
                for k in 0..4 {
                    let turn = Quat::from_rotation_y(k as f32 * PI / 4.0);
                    put(glows.card(Piece::Glow), up(at, 2.0), Mote { lies: Some(turn), ..mote(Hue::Gold, 0.8, (2.0, 5.5)) });
                }
                for _ in 0..26 {
                    let a = luck() * TAU;
                    let d = vec3(a.cos(), 0.0, a.sin());
                    put(glows.card(Piece::Star), up(at, 0.4) + d, Mote { going: d * (3.0 + 5.0 * luck()) + Vec3::Y * (1.0 + 3.0 * luck()), drag: 1.8, ..mote(Hue::Gold, 0.7 + 0.5 * luck(), (0.35, 0.03)) });
                }
                (flare.0.0, flare.1.translation) = (1.0, up(at, 2.2));
            }
            Cue::Cast { at } => put(glows.card(Piece::Star), up(at, 1.3), Mote { spin: 4.0, ..mote(Hue::Green, 0.3, (1.3, 0.2)) }),
            Cue::Rise { at, great } => {
                let r = if great { 4.4 } else { 2.2 };
                put(glows.card(Piece::Rune), up(at, 0.04), Mote { lies: Some(FLAT), spin: 1.2, ..mote(Hue::Violet, if great { 2.4 } else { 1.3 }, (r * 0.6, r)) });
                for _ in 0..if great { 24 } else { 9 } {
                    let (a, far) = (luck() * TAU, luck() * r * 0.42);
                    put(glows.card(Piece::Glow), up(at + vec2(a.cos(), a.sin()) * far, 0.1), Mote { going: Vec3::Y * (1.2 + 2.2 * luck()), ..mote(Hue::Violet, 0.7 + 0.7 * luck(), (0.22, 0.03)) });
                }
            }
            Cue::Fall { at, kind } => {
                let n = kind.nature();
                put(glows.card(Piece::Blast), up(at, 1.0 * n.size), mote(Hue::Violet, 0.35, (1.0, 2.2 * n.size)));
                for _ in 0..if kind == Kind::Warden { 40 } else { 10 } {
                    let a = luck() * TAU;
                    put(glows.card(Piece::Glow), up(at, 0.5 + luck() * n.size), Mote { going: vec3(a.cos() * 0.8, 1.0 + 1.8 * luck(), a.sin() * 0.8), drag: 0.6, ..mote(Hue::Violet, 0.8 + 0.8 * luck(), (0.24, 0.02)) });
                }
                if kind == Kind::Warden {
                    (flare.0.0, flare.1.translation) = (1.0, up(at, 2.2));
                    put(glows.card(Piece::Ring), up(at, 0.05), Mote { lies: Some(FLAT), ..mote(Hue::White, 1.0, (1.0, 16.0)) });
                }
            }
            Cue::Roll { at } => {
                for _ in 0..5 {
                    put(glows.card(Piece::Smoke), up(at, 0.2), Mote { going: vec3(luck() - 0.5, 0.3, luck() - 0.5) * 1.6, drag: 2.0, ..mote(Hue::Dust, 0.6, (0.4, 1.1)) });
                }
            }
            Cue::Say(words, secs) => news.say(words, secs),
            Cue::Sound(name, loud) => crate::web::sound(name, loud),
        }
    }
}

/// Everything short-lived moves, fades and goes.
pub fn motes(
    mut commands: Commands,
    glows: Res<Glows>,
    time: Res<Time>,
    battle: Res<Battle>,
    camera: Single<&Transform, (With<Camera3d>, Without<Mote>)>,
    mut all: Query<(Entity, &mut Mote, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
    mut flare: Single<(&mut Flare, &mut PointLight)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut m, mut place, mut paint) in &mut all {
        m.age += dt;
        let t = m.age / m.life;
        if t < 0.0 {
            // Not yet.
            place.scale = Vec3::splat(0.001);
            continue;
        }
        if t >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        let (fall, drag) = (m.fall, m.drag);
        m.going.y -= fall * dt;
        m.going *= 1.0 - (drag * dt).min(0.9);
        place.translation += m.going * dt;
        let out = 1.0 - (1.0 - t) * (1.0 - t);
        place.scale = Vec3::splat((m.size.0 + (m.size.1 - m.size.0) * out).max(0.001));
        let turn = Quat::from_rotation_z(m.spin * m.age);
        place.rotation = match m.lies {
            Some(q) => q * turn * Quat::from_rotation_y(m.sweeps * (out - 0.5)),
            None => camera.rotation * turn,
        };
        let now = glows.paint(m.hue, 1.0 - t * t);
        if paint.0 != now {
            paint.0 = now;
        }
    }
    flare.0.0 = (flare.0.0 - dt * 1.6).max(0.0);
    let glow = if battle.phase == Phase::Lost { 0.0 } else { flare.0.0 };
    flare.1.intensity = 2_600_000.0 * glow * glow;
}

/// Gives every foe a figure, takes away those that are gone, and places fire and warnings.
pub fn cast(
    mut commands: Commands,
    glows: Res<Glows>,
    battle: Res<Battle>,
    time: Res<Time>,
    camera: Single<&Transform, (With<Camera3d>, Without<Orb>, Without<Warning>)>,
    figures: Query<(Entity, &Foemark)>,
    mut orbs: Query<(&mut Transform, &mut Visibility), (With<Orb>, Without<Warning>)>,
    mut warnings: Query<(&mut Transform, &mut Visibility), (With<Warning>, Without<Orb>)>,
) {
    for (e, mark) in &figures {
        if !battle.foes.iter().any(|f| f.id == mark.0) {
            commands.entity(e).despawn();
        }
    }
    for f in battle.foes.iter().filter(|f| !figures.iter().any(|m| m.1.0 == f.id)) {
        let n = f.kind.nature();
        let mut figure = Figure::new(vec3(f.at.x, 0.0, f.at.y), f.yaw, f.id as f32 * 1.7);
        (figure.size, figure.twin) = (n.size, matches!(f.kind, Kind::Hag | Kind::Brute));
        let hidden = Transform::from_xyz(f.at.x, -4.0, f.at.y);
        commands.spawn((WorldAssetRoot(glows.figures[f.kind as usize].clone()), figure, Foemark(f.id), hidden));
    }
    let t = time.elapsed_secs();
    let mut shots = battle.shots.iter();
    for (mut place, mut seen) in &mut orbs {
        let shot = shots.next();
        *seen = if shot.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if let Some(s) = shot {
            place.translation = vec3(s.at.x, 1.15 + 0.06 * (t * 11.0).sin(), s.at.y);
            place.rotation = camera.rotation * Quat::from_rotation_z(t * 5.0);
            place.scale = Vec3::splat(1.15);
        }
    }
    let mut marks = battle.marks.iter();
    for (mut place, mut seen) in &mut warnings {
        let mark = marks.next();
        *seen = if mark.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if let Some(m) = mark {
            let k = (m.age / m.delay).min(1.0);
            place.translation = vec3(m.at.x, 0.035, m.at.y);
            place.rotation = FLAT * Quat::from_rotation_z(t * 1.4);
            place.scale = Vec3::splat(m.radius * 2.15 * (0.55 + 0.45 * k));
        }
    }
}

/// Soft shade follows everybody's feet.
#[derive(Component)]
pub struct Shade(Entity);

pub fn shades(
    mut commands: Commands,
    glows: Res<Glows>,
    figures: Query<(Entity, &Figure)>,
    mut shades: Query<(Entity, &Shade, &mut Transform)>,
    mut known: Local<bevy::platform::collections::HashSet<Entity>>,
) {
    for (e, f) in &figures {
        if known.insert(e) {
            commands.spawn((glows.shade(1.5 * f.size), Shade(e)));
        }
    }
    for (e, shade, mut place) in &mut shades {
        if let Ok((_, f)) = figures.get(shade.0) {
            (place.translation.x, place.translation.z) = (f.at.x, f.at.z);
            place.scale = Vec3::splat(1.5 * f.size * (1.0 - (f.act.under / (1.9 * f.size)).clamp(0.0, 1.0)).max(0.01));
        } else {
            known.remove(&shade.0);
            commands.entity(e).despawn();
        }
    }
}

/// Carries out what the player, or the pilot, wants, and lets everybody else have their turn.
pub fn fight(
    mut pad: ResMut<Pad>,
    time: Res<Time>,
    cameras: Res<crate::camera::Cameras>,
    town: Res<Town>,
    mut battle: ResMut<Battle>,
    mut player: Single<&mut Player>,
    mut pilot: Local<Option<u32>>,
    mut playing: Local<&'static str>,
) {
    let dt = time.delta_secs().min(0.05);
    let from = *pilot.get_or_insert_with(crate::web::pilot);
    let orders = if from > 0 {
        if battle.phase == Phase::Calm {
            battle.wave = from as usize;
        }
        let o = battle.pilot(&player, &town);
        pad.way = Some(o.way);
        o
    } else {
        let way = cameras.basis.way(pad.stick);
        crate::battle::Orders { way: vec2(way.x, way.z), strike: pad.strike, struck_now: pad.struck_now, roll: pad.roll, dawn: pad.dawn, drink: pad.drink }
    };
    battle.act(&orders, &mut player, dt);
    let here = vec2(player.at.x, player.at.z);
    battle.run(here, &town, dt);
    let music = match battle.phase {
        Phase::Calm | Phase::Won | Phase::Lost => "town",
        _ if battle.wave == crate::battle::WAVES => "boss",
        _ => "battle",
    };
    if *playing != music {
        *playing = music;
        crate::web::music(music);
    }
}

/// How the player is doing, for a test.
pub fn tally(battle: &Battle) -> String {
    let up = battle.foes.iter().filter(|f| f.up()).count();
    format!("\"phase\":\"{:?}\",\"wave\":{},\"life\":{:.2},\"foes\":{up},\"kills\":{},\"warden\":{:.3}", battle.phase, battle.wave, battle.life / LIFE, battle.kills, battle.warden().map_or(-1.0, |w| w.life / w.most))
}

