//! What the fight looks and sounds like: the figures of the foes, light on the blades, sparks, fire
//! and the marks on the floor. It reads the fight and its cues and changes nothing in it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{asset::RenderAssetUsages, camera::visibility::NoFrustumCulling, mesh::{Indices, PrimitiveTopology}, prelude::*};

use crate::battle::{Battle, Cue, Kind, Phase};
use crate::hero::{Figure, Foemark, Player, TALL};
pub use crate::heroes::Hue;
use crate::moves::Blow;
use crate::painted::{self, Lights, Painted};
use crate::pad::Pad;
use crate::picture;
use crate::shape::Shape;
use crate::town::Town;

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

/// How something that glows looks: which picture, in what colour, and how strongly.
#[derive(Component, Clone, Copy)]
#[require(Transform)]
pub struct Look {
    shape: usize,
    hue: Hue,
    pub power: f32,
}

const SLASH: usize = Piece::ALL.len();
const LANCE: usize = SLASH + 1;
const FLAMES: usize = LANCE + 1;
/// How many pictures of one flame there are.
const BURNS: usize = 16;

impl Look {
    pub fn new(piece: Piece, hue: Hue, power: f32) -> Self {
        Self { shape: piece as usize, hue, power }
    }
    pub fn flame(frame: usize, hue: Hue) -> Self {
        Self { shape: FLAMES + frame % BURNS, hue, power: 0.8 }
    }
    /// Shows another moment of the same flame.
    pub fn burn(&mut self, frame: usize) {
        self.shape = FLAMES + frame % BURNS;
    }
}

/// Everything that glows is one mesh, put together anew for every picture: hundreds of sparks cost a
/// phone no more than one of them would. So are the shadows under everybody's feet.
#[derive(Resource)]
pub struct Glows {
    shapes: Vec<Vec<(Vec3, Vec2)>>,
    light: Handle<Mesh>,
    shade: Handle<Mesh>,
    figures: Vec<Handle<WorldAsset>>,
    thrall: Option<Handle<WorldAsset>>,
}

/// The most pieces that are drawn at once.
const PIECES: usize = 620;
const SHADES: usize = 44;

/// A mesh of so many loose pieces, all of them nowhere yet.
fn blank(pieces: usize) -> Mesh {
    let n = pieces * 4;
    let faces = (0..pieces as u32).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|k| q * 4 + k)).collect();
    // Which way they face means nothing, but the engine asks for it.
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; n])
        .with_inserted_indices(Indices::U32(faces))
}

/// Loose pieces being gathered into such a mesh.
struct Sheaf {
    at: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 4]>,
    most: usize,
}

impl Sheaf {
    fn new(pieces: usize) -> Self {
        let n = pieces * 4;
        Self { at: Vec::with_capacity(n), uv: Vec::with_capacity(n), color: Vec::with_capacity(n), most: n }
    }
    fn put(&mut self, shape: &[(Vec3, Vec2)], place: &Transform, color: Vec4) {
        if self.at.len() + shape.len() > self.most || place.scale.x < 0.002 {
            return;
        }
        for (at, uv) in shape {
            self.at.push(place.transform_point(*at).to_array());
            self.uv.push(uv.to_array());
            self.color.push(color.to_array());
        }
    }
    /// The same number of pieces every time, so that the engine can go on using the same room.
    fn mesh(mut self) -> Mesh {
        self.at.resize(self.most, [0.0; 3]);
        self.uv.resize(self.most, [0.0; 2]);
        self.color.resize(self.most, [0.0; 4]);
        let mut m = blank(self.most / 4);
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.at);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.color);
        m
    }
}

/// An upright card one metre wide, `tall` high, standing on its middle or its foot.
fn card([x, y, w, h]: [f32; 4], tall: f32, foot: bool) -> Vec<(Vec3, Vec2)> {
    // A hair inside its edges, so that its neighbours on the sheet stay out of it.
    let (l, t, r, b) = ((x + 1.0) / 1024.0, (y + 1.0) / 1024.0, (x + w - 1.0) / 1024.0, (y + h - 1.0) / 1024.0);
    let (lo, hi) = if foot { (0.0, tall) } else { (-tall / 2.0, tall / 2.0) };
    let mut s = Shape::default();
    s.quad([vec3(-0.5, lo, 0.0), vec3(0.5, lo, 0.0), vec3(0.5, hi, 0.0), vec3(-0.5, hi, 0.0)], [vec2(l, b), vec2(r, b), vec2(r, t), vec2(l, t)]);
    s.corners()
}

/// The sheet of a blade's sweep: a band of light along an arc, lying flat, bright at its outer edge.
fn sweep() -> Vec<(Vec3, Vec2)> {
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
    s.corners()
}

/// A lance of light: from nothing at the hand to its widest and away to a point, seen from any side.
fn spike() -> Vec<(Vec3, Vec2)> {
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
    s.corners()
}

pub fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Painted>>,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
    files: Res<AssetServer>,
    lights: Res<Lights>,
) {
    // The game's own lettering instead of the engine's.
    let _ = fonts.insert(AssetId::default(), Font::from_bytes(include_bytes!("../../assets/fonts/CrimsonText-SemiBold.ttf").to_vec()));
    let sheet = images.add(picture::read(include_bytes!("../art/fx.jpg"), true));
    let mut shapes: Vec<_> = Piece::ALL.iter().map(|p| card(p.at(), 1.0, false)).collect();
    shapes.extend([sweep(), spike()]);
    shapes.extend((0..BURNS).map(|k| card([k as f32 * 64.0, 256.0, 64.0, 128.0], 2.0, true)));
    let (light, shade) = (meshes.add(blank(PIECES)), meshes.add(blank(SHADES)));
    for (mesh, kind) in [(&shade, painted::Kind::Shade), (&light, painted::Kind::Light)] {
        let m = materials.add(lights.material(Some(sheet.clone()), None, kind));
        // It is everywhere at once, so it is never out of the picture.
        commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m), NoFrustumCulling));
    }
    commands.insert_resource(Glows {
        shapes,
        light,
        shade,
        figures: Kind::ALL.map(|k| files.load(GltfAssetLabel::Scene(0).from_asset(format!("models/hd/{}.glb", crate::gate::model(k))))).to_vec(),
        // Only those who raise the dead need them.
        thrall: crate::heroes::HEROES[crate::heroes::chosen().who].skills.iter().any(|s| matches!(s.3, crate::heroes::Kind::Summon { .. }))
            .then(|| files.load(GltfAssetLabel::Scene(0).from_asset("models/hd/skeleton.glb"))),
    });
}

/// Puts everything that glows, and every shadow, into its mesh.
pub fn gather(
    glows: Res<Glows>,
    battle: Res<Battle>,
    time: Res<Time>,
    camera: Single<&Transform, With<Camera3d>>,
    looks: Query<(&Look, &Transform)>,
    figures: Query<&Figure>,
    player: Single<&Player>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let t = time.elapsed_secs();
    let mut s = Sheaf::new(PIECES);
    let color = |hue: Hue, k: f32| (hue.light() * k).extend(1.0);
    let own = battle.who.hue;
    let piece = |p: Piece| &glows.shapes[p as usize][..];
    for m in &battle.marks {
        // The floor that is about to be struck.
        let k = (m.age / m.delay).min(1.0);
        let place = Transform::from_xyz(m.at.x, 0.035, m.at.y).with_rotation(FLAT * Quat::from_rotation_z(t * 1.4)).with_scale(Vec3::splat(m.radius * 2.15 * (0.55 + 0.45 * k)));
        s.put(piece(Piece::Rune), &place, color(Hue::Red, 0.9));
        s.put(piece(Piece::Ring), &place, color(Hue::Fire, 1.0));
    }
    for shot in &battle.shots {
        let place = Transform::from_xyz(shot.at.x, 1.15 + 0.06 * (t * 11.0).sin(), shot.at.y).with_rotation(camera.rotation * Quat::from_rotation_z(t * 5.0)).with_scale(Vec3::splat(1.15));
        s.put(piece(Piece::Glow), &place, color(Hue::Green, 1.0));
        s.put(piece(Piece::Star), &place.with_scale(Vec3::splat(0.6)), color(Hue::White, 0.8));
    }
    // The stars on their way, the Aegis round the hero, and the shield held up.
    for bolt in &battle.arts.bolts {
        let place = Transform::from_xyz(bolt.at.x, 1.1, bolt.at.y).with_rotation(camera.rotation * Quat::from_rotation_z(t * 9.0)).with_scale(Vec3::splat(0.85 * bolt.big));
        s.put(piece(Piece::Glow), &place, color(own, 1.0));
        s.put(piece(Piece::Star), &place.with_scale(Vec3::splat(0.62 * bolt.big)), color(Hue::White, 0.9));
        // A tail behind it.
        let back = bolt.going.normalize_or_zero();
        for k in 1..4 {
            let at = bolt.at - back * 0.26 * k as f32 * bolt.big;
            let tail = Transform::from_xyz(at.x, 1.1, at.y).with_rotation(camera.rotation).with_scale(Vec3::splat((0.62 - 0.14 * k as f32) * bolt.big));
            s.put(piece(Piece::Glow), &tail, color(own, 0.7 - 0.17 * k as f32));
        }
    }
    for f in &battle.arts.fields {
        let fade = (f.left * 3.0).min(1.0) * if f.follows { 0.6 } else { 1.0 };
        let flat = Transform::from_xyz(f.at.x, 0.05, f.at.y).with_rotation(FLAT * Quat::from_rotation_z(t * 0.9)).with_scale(Vec3::splat(f.radius * 2.1));
        s.put(piece(Piece::Rune), &flat, color(own, 0.9 * fade));
        s.put(piece(Piece::Ring), &flat, color(Hue::White, 0.35 * fade));
        s.put(piece(Piece::Glow), &flat, color(own, 0.35 * fade));
        if f.follows {
            // Two blades of light going round, one after the other.
            for (k, hue) in [own, own, Hue::White].into_iter().enumerate() {
                let turn = Quat::from_rotation_y(t * -15.0 + k as f32 * PI) * Quat::from_rotation_z(0.10);
                let place = Transform::from_xyz(f.at.x, 1.05, f.at.y).with_rotation(turn).with_scale(Vec3::splat(if k == 2 { 0.96 } else { 1.05 }));
                s.put(&glows.shapes[SLASH], &place, color(hue, 0.9 * fade));
            }
            continue;
        }
        // Something keeps coming down inside it, each in a place of its own.
        for k in 0..9 {
            let run = t * 1.7 + k as f32 * 0.37;
            let (beat, on) = (run.floor() + k as f32 * 17.0, run.fract());
            let (a, r) = (beat * 2.4, (beat * 0.618).fract().sqrt() * f.radius * 0.9);
            let at = f.at + Vec2::from_angle(a) * r;
            let high = 4.5 * (1.0 - on * 1.35);
            if high > 0.0 {
                let place = Transform::from_xyz(at.x, high + 0.3, at.y).with_rotation(camera.rotation);
                s.put(piece(Piece::Star), &place.with_scale(Vec3::splat(0.75)), color(own, fade));
                s.put(piece(Piece::Glow), &Transform { translation: place.translation + Vec3::Y * 0.4, ..place }.with_scale(vec3(0.35, 1.3, 1.0)), color(own, 0.6 * fade));
            } else {
                let k = -high / 1.6;
                let flat = Transform::from_xyz(at.x, 0.06, at.y).with_rotation(FLAT).with_scale(Vec3::splat(0.4 + 1.2 * k));
                s.put(piece(Piece::Ring), &flat, color(own, (1.0 - k) * fade));
            }
        }
    }
    for t2 in &battle.arts.snares {
        let set = 1.0 - t2.arming / 0.35;
        let flat = Transform::from_xyz(t2.at.x, 0.04, t2.at.y).with_rotation(FLAT * Quat::from_rotation_z(t * 0.8)).with_scale(Vec3::splat(1.1 + 0.5 * set));
        s.put(piece(Piece::Rune), &flat, color(own, 0.85 * set));
        let core = Transform::from_xyz(t2.at.x, 0.30 + 0.05 * (t * 4.0).sin(), t2.at.y).with_rotation(camera.rotation).with_scale(Vec3::splat(0.55));
        s.put(piece(Piece::Glow), &core, color(own, 0.9 * set));
        s.put(piece(Piece::Star), &core.with_scale(Vec3::splat(0.35)), color(Hue::White, 0.8 * set));
    }
    for m in &battle.arts.thralls {
        let flat = Transform::from_xyz(m.at.x, 0.04, m.at.y).with_rotation(FLAT * Quat::from_rotation_z(t)).with_scale(Vec3::splat(1.5));
        s.put(piece(Piece::Rune), &flat, color(own, 0.7 * m.left.min(1.0)));
    }
    if let Some(ray) = &battle.arts.ray {
        let d = crate::camera::heading(ray.yaw);
        let from = player.at + Vec3::Y * 1.2 + d * 0.7;
        let fade = (ray.left * 5.0).min(1.0);
        for k in 0..18 {
            let far = (k as f32 + (t * 6.0).fract()) / 18.0 * ray.long;
            let wide = 0.62 + 0.16 * (t * 31.0 + k as f32 * 1.9).sin();
            let place = Transform::from_translation(from + d * far).with_rotation(camera.rotation).with_scale(Vec3::splat(wide));
            s.put(piece(Piece::Glow), &place.with_scale(Vec3::splat(wide * 1.7)), color(own, 0.8 * fade));
            s.put(piece(Piece::Star), &place.with_rotation(camera.rotation * Quat::from_rotation_z(t * 7.0 + k as f32)), color(Hue::White, 0.7 * fade));
        }
    }
    // Life left behind, and the stars round the heads of the dazed.
    for o in &battle.orbs {
        let fade = ((12.0 - o.age) * 0.7).min(1.0) * (o.age * 4.0).min(1.0);
        let core = Transform::from_xyz(o.at.x, 0.38 + 0.07 * (t * 3.0 + o.at.x).sin(), o.at.y).with_rotation(camera.rotation).with_scale(Vec3::splat(0.75));
        s.put(piece(Piece::Glow), &core, color(Hue::Red, fade));
        s.put(piece(Piece::Star), &core.with_scale(Vec3::splat(0.34)), color(Hue::White, 0.9 * fade));
    }
    for f in battle.foes.iter().filter(|f| f.dazed()) {
        let size = f.kind.nature().size;
        for k in 0..3 {
            let a = t * 5.0 + k as f32 * TAU / 3.0;
            let at = vec3(f.at.x + a.cos() * 0.36 * size, (TALL + 0.02) * size, f.at.y + a.sin() * 0.36 * size);
            s.put(piece(Piece::Star), &Transform::from_translation(at).with_rotation(camera.rotation).with_scale(Vec3::splat(0.34)), color(Hue::Gold, 0.9));
        }
    }
    {
        let at = vec2(player.at.x, player.at.z);
        for (n, b) in crate::battle::Boon::ALL.into_iter().filter(|b| battle.has(*b)).enumerate() {
            // It gutters before it goes out.
            let left = battle.blessed[b as usize];
            let k = if left < 4.0 { 0.45 + 0.55 * (left * 7.0).sin().abs() } else { 1.0 };
            let flat = Transform::from_xyz(at.x, 0.05, at.y).with_rotation(FLAT * Quat::from_rotation_z(if n % 2 == 0 { t } else { -t })).with_scale(Vec3::splat(2.0 + 0.45 * n as f32));
            s.put(piece(Piece::Rune), &flat, color(b.hue(), 0.55 * k));
            for i in 0..3 {
                let a = t * 2.4 + i as f32 * TAU / 3.0 + n as f32 * 0.7;
                let p = vec3(at.x + a.cos() * 0.72, 0.85 + 0.30 * n as f32 + 0.12 * (t * 2.0 + i as f32).sin(), at.y + a.sin() * 0.72);
                let place = Transform::from_translation(p).with_rotation(camera.rotation).with_scale(Vec3::splat(0.42));
                s.put(piece(Piece::Glow), &place, color(b.hue(), 0.8 * k));
                s.put(piece(Piece::Star), &place.with_scale(Vec3::splat(0.22)), color(Hue::White, 0.8 * k));
            }
        }
        if battle.sure > 0.0 {
            // The next blow is a sure one, and the hero's hands show it.
            let place = Transform::from_xyz(at.x, 1.15, at.y).with_rotation(camera.rotation).with_scale(Vec3::splat(1.5 + 0.2 * (t * 14.0).sin()));
            s.put(piece(Piece::Glow), &place, color(Hue::White, 0.30));
        }
        if battle.arts.ward > 0.0 || battle.arts.ult_left > 0.0 {
            let power = if battle.arts.ult_left > 0.0 { 1.0 } else { 0.7 };
            let place = Transform::from_xyz(at.x, 0.05, at.y).with_rotation(FLAT * Quat::from_rotation_z(-t * 2.0)).with_scale(Vec3::splat(2.3));
            s.put(piece(Piece::Rune), &place, color(own, power));
        }
        if battle.arts.guard {
            let ahead = crate::camera::heading(player.yaw);
            let place = Transform::from_xyz(at.x + ahead.x * 0.6, 1.05, at.y + ahead.z * 0.6).with_rotation(Quat::from_rotation_y(player.yaw)).with_scale(Vec3::splat(1.6));
            s.put(piece(Piece::Ring), &place, color(Hue::White, 0.8));
            s.put(piece(Piece::Glow), &place, color(own, 0.45));
        }
    }
    for (look, place) in &looks {
        s.put(&glows.shapes[look.shape], place, color(look.hue, look.power));
    }
    let _ = meshes.insert(&glows.light, s.mesh());

    // The moon stands to the south-west and high, so everybody's shadow falls short, to the north-east.
    let mut s = Sheaf::new(SHADES);
    let away = Quat::from_rotation_y(-0.69) * FLAT;
    for f in &figures {
        let here = (1.0 - (f.act.under / (TALL * f.size)).clamp(0.0, 1.0)) * f.size;
        let flat = 1.0 + 0.5 * f.act.fallen;
        let foot = Transform::from_xyz(f.at.x, 0.02, f.at.z).with_rotation(FLAT).with_scale(Vec3::splat(1.45 * here * flat));
        s.put(piece(Piece::Glow), &foot, vec4(0.0, 0.0, 0.0, 0.85));
        let long = Transform::from_xyz(f.at.x + 0.48 * here, 0.022, f.at.z - 0.58 * here).with_rotation(away).with_scale(vec3(1.0, 2.5, 1.0) * here);
        s.put(piece(Piece::Glow), &long, vec4(0.0, 0.0, 0.0, 0.80 * (1.0 - f.act.fallen)));
    }
    // Where somebody fell the floor stays dark for a while.
    for (n, (at, size, age)) in battle.stains.iter().enumerate() {
        let k = (age * 5.0).min(1.0) * ((14.0 - age) * 0.5).clamp(0.0, 1.0);
        for i in 0..2 {
            let a = n as f32 * 2.3 + i as f32 * 1.9;
            let off = Vec2::from_angle(a) * 0.28 * i as f32;
            let place = Transform::from_xyz(at.x + off.x, 0.016 + 0.001 * n as f32, at.y + off.y).with_rotation(FLAT * Quat::from_rotation_z(a)).with_scale(Vec3::splat(size * (1.35 - 0.45 * i as f32) * (0.6 + 0.4 * k)));
            s.put(piece(Piece::Smoke), &place, vec4(0.085, 0.004, 0.006, 0.92 * k));
        }
    }
    let _ = meshes.insert(&glows.shade, s.mesh());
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
    mut battle: ResMut<Battle>,
    mut news: ResMut<crate::hud::News>,
    mut seed: Local<u32>,
) {
    let mut luck = || {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut put = |shape: usize, at: Vec3, m: Mote| {
        let place = Transform::from_translation(at).with_scale(Vec3::splat(if m.age < 0.0 { 0.001 } else { m.size.0.max(0.001) })).with_rotation(m.lies.unwrap_or_default());
        commands.spawn((Look { shape, hue: m.hue, power: 1.0 }, place, m));
    };
    let up = |v: Vec2, high: f32| vec3(v.x, high, v.y);
    let own = battle.who.hue;
    for cue in std::mem::take(&mut battle.cues) {
        match cue {
            Cue::Swing { at, yaw, blow } => {
                let face = Quat::from_rotation_y(yaw);
                // Tilted as the arm goes: down across, straight on, or over the top.
                match blow {
                    Blow::Cut | Blow::BackCut => {
                        // The way back is tilted the other way and goes round the other way.
                        let side = if blow == Blow::Cut { 1.0 } else { -1.0 };
                        for (hue, k) in [(own, 1.0), (Hue::White, 0.93)] {
                            put(SLASH, up(at, 1.05), Mote { age: -0.06, lies: Some(face * Quat::from_rotation_z(-0.80 * side)), sweeps: 1.9 * side, ..mote(hue, 0.30, (0.88 * k, 1.05 * k)) });
                        }
                    }
                    Blow::Spin => {
                        for (hue, k, turn) in [(own, 1.0, 0.0), (own, 1.0, PI), (Hue::White, 0.92, 0.0)] {
                            put(SLASH, up(at, 1.05), Mote { age: -0.08, lies: Some(face * Quat::from_rotation_y(turn) * Quat::from_rotation_z(-0.10)), sweeps: 6.0, ..mote(hue, 0.42, (0.92 * k, 1.12 * k)) });
                        }
                    }
                    Blow::Thrust => {
                        for (hue, k) in [(own, 1.5), (Hue::White, 0.8)] {
                            put(LANCE, up(at, 1.2) + face * vec3(0.0, 0.0, 1.2), Mote { age: -0.08, lies: Some(face), going: face * Vec3::Z * 5.0, ..mote(hue, 0.26, (1.7 * k, 2.4 * k)) });
                        }
                    }
                    _ => {
                        for (hue, k) in [(own, 1.0), (Hue::White, 0.92)] {
                            put(SLASH, up(at, 0.95), Mote { age: -0.09, lies: Some(face * Quat::from_rotation_z(FRAC_PI_2 + 0.12)), sweeps: -2.2, ..mote(hue, 0.36, (0.95 * k, 1.1 * k)) });
                        }
                    }
                }
            }
            Cue::Hit { at, from: whence, high, amount, great, heavy } => {
                let from = up(at, high);
                let along = (at - whence).normalize_or(Vec2::Y);
                let along = vec3(along.x, 0.0, along.y);
                put(Piece::Star as usize, from, Mote { spin: 3.0, ..mote(Hue::White, 0.16, if great { (2.0, 0.4) } else { (1.2, 0.3) }) });
                put(Piece::Glow as usize, from, mote(own, 0.13, (1.7, 1.1)));
                // The cut itself: a streak across whoever was struck, never twice at the same slant.
                let across = Quat::from_rotation_arc(Vec3::Z, (Vec3::Y.cross(along) + Vec3::Y * (luck() * 1.6 - 0.8)).normalize());
                for (hue, k) in [(own, 1.25), (Hue::White, 0.7)] {
                    put(LANCE, from - along * 0.1, Mote { lies: Some(across), going: across * Vec3::Z * 1.5, ..mote(hue, if great { 0.20 } else { 0.14 }, (1.3 * k, if heavy { 2.5 } else { 1.8 } * k)) });
                }
                if heavy {
                    put(Piece::Ring as usize, from, mote(Hue::White, 0.24, (0.5, 2.6)));
                    put(Piece::Blast as usize, from, mote(own, 0.20, (0.9, 1.9)));
                }
                for _ in 0..if great || heavy { 12 } else { 6 } {
                    // Away from the blow, more or less.
                    let a = luck() * TAU;
                    let going = (along * 1.1 + vec3(a.cos() * 0.8, 0.3 + luck() * 1.3, a.sin() * 0.8)) * (1.6 + 2.8 * luck());
                    put(Piece::Glow as usize, from, Mote { going, fall: 9.0, drag: 1.0, ..mote(if luck() < 0.6 { Hue::Fire } else { Hue::Red }, 0.35 + 0.3 * luck(), (0.17, 0.02)) });
                }
                news.number(from + Vec3::Y * 0.5, format!("{amount:.0}"), if great { Color::srgb(1.0, 0.84, 0.28) } else { Color::WHITE }, great);
            }
            Cue::Word { at, high, words } => {
                let color = match words {
                    "PERFECT!" => Color::srgb(0.50, 0.86, 1.0),
                    "CRUSHED!" => Color::srgb(1.0, 0.55, 0.20),
                    _ => Color::srgb(1.0, 0.82, 0.30),
                };
                news.number(up(at, high), words.to_owned(), color, true);
            }
            Cue::Glint { at, high, heavy } => {
                let (hue, size) = if heavy { (Hue::Red, 1.7) } else { (Hue::White, 0.85) };
                put(Piece::Star as usize, up(at, high), Mote { spin: 7.0, ..mote(hue, if heavy { 0.42 } else { 0.26 }, (0.1, size)) });
                if heavy {
                    put(Piece::Glow as usize, up(at, high), mote(Hue::Red, 0.42, (0.3, 1.5)));
                }
            }
            Cue::Bolt { at } => {
                let down = Quat::from_rotation_x(FRAC_PI_2);
                for (hue, k) in [(Hue::Blue, 1.0), (Hue::White, 0.55)] {
                    put(LANCE, up(at, 2.6), Mote { lies: Some(down), ..mote(hue, 0.20, (5.6 * k + 1.6, 5.0 * k + 1.6)) });
                }
                put(Piece::Star as usize, up(at, 0.9), Mote { spin: 9.0, ..mote(Hue::White, 0.18, (1.8, 0.6)) });
                put(Piece::Ring as usize, up(at, 0.06), Mote { lies: Some(FLAT), ..mote(Hue::Blue, 0.30, (0.6, 2.6)) });
                for _ in 0..5 {
                    let a = luck() * TAU;
                    put(Piece::Glow as usize, up(at, 0.4), Mote { going: vec3(a.cos(), 1.2, a.sin()) * 2.6, fall: 9.0, ..mote(Hue::Blue, 0.35, (0.2, 0.02)) });
                }
                crate::web::sound("bolt1", 0.35);
            }
            Cue::Bless { at, boon } => {
                // Light comes down in a pillar, opens over the floor, and goes up again in stars.
                let hue = boon.hue();
                let down = Quat::from_rotation_x(FRAC_PI_2);
                for (h, k, life) in [(hue, 1.0, 0.95), (Hue::White, 0.5, 0.60), (hue, 1.5, 0.45)] {
                    put(LANCE, up(at, 3.4), Mote { lies: Some(down), ..mote(h, life, (4.0 * k + 2.0, 7.5 * k + 2.0)) });
                }
                for (piece, h, life, size) in [(Piece::Rune, hue, 1.4, (1.0, 5.2)), (Piece::Rays, hue, 1.0, (1.5, 7.0)), (Piece::Ring, Hue::White, 0.6, (0.8, 8.4)), (Piece::Ring, hue, 0.9, (0.4, 6.4))] {
                    put(piece as usize, up(at, 0.05), Mote { lies: Some(FLAT), spin: 1.2, ..mote(h, life, size) });
                }
                put(Piece::Blast as usize, up(at, 1.2), mote(hue, 0.35, (0.8, 3.4)));
                for k in 0..26 {
                    let a = k as f32 * 0.72;
                    let d = vec3(a.cos(), 0.0, a.sin());
                    put(Piece::Star as usize, up(at, 0.2) + d * 0.9, Mote { age: -0.022 * k as f32, going: d.cross(Vec3::Y) * 1.6 + Vec3::Y * (2.2 + 1.4 * luck()), ..mote(if k % 3 == 0 { Hue::White } else { hue }, 0.9, (0.42, 0.04)) });
                }
            }
            Cue::Thud { at } => {
                for _ in 0..5 {
                    let a = luck() * TAU;
                    put(Piece::Smoke as usize, up(at, 0.15), Mote { going: vec3(a.cos(), 0.35, a.sin()) * 1.7, drag: 2.4, ..mote(Hue::Dust, 0.6, (0.4, 1.2)) });
                }
                crate::web::sound("slam1", 0.25);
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
                put(Piece::Crack as usize, up(at, 0.03), Mote { lies: Some(FLAT * Quat::from_rotation_z(luck() * TAU)), ..mote(Hue::Fire, 0.9, (r * 1.1, r * 1.25)) });
                put(Piece::Ring as usize, up(at, 0.05), Mote { lies: Some(FLAT), ..mote(Hue::Gold, 0.45, (r * 0.3, r * 1.5)) });
                for _ in 0..7 {
                    let a = luck() * TAU;
                    let d = vec3(a.cos(), 0.0, a.sin());
                    put(Piece::Smoke as usize, up(at, 0.25) + d * radius * 0.5, Mote { going: d * 2.2 + Vec3::Y * 0.7, drag: 2.5, spin: luck() * 2.0 - 1.0, ..mote(Hue::Dust, 0.8 + 0.3 * luck(), (radius * 0.5, radius * 1.3)) });
                    put(Piece::Glow as usize, up(at, 0.1), Mote { going: d * (1.5 + 2.0 * luck()) + Vec3::Y * (2.5 + 2.5 * luck()), fall: 10.0, ..mote(Hue::Fire, 0.55, (0.14, 0.02)) });
                }
            }
            Cue::Dawn { at } => {
                for (piece, hue, life, size) in [(Piece::Rune, Hue::Gold, 1.1, (3.0, 9.5)), (Piece::Ring, Hue::White, 0.7, (1.0, 12.5)), (Piece::Rays, Hue::Gold, 0.9, (3.0, 10.0))] {
                    put(piece as usize, up(at, 0.05), Mote { lies: Some(FLAT), spin: 0.8, ..mote(hue, life, size) });
                }
                for k in 0..4 {
                    let turn = Quat::from_rotation_y(k as f32 * PI / 4.0);
                    put(Piece::Glow as usize, up(at, 2.0), Mote { lies: Some(turn), ..mote(Hue::Gold, 0.8, (2.0, 5.5)) });
                }
                for _ in 0..26 {
                    let a = luck() * TAU;
                    let d = vec3(a.cos(), 0.0, a.sin());
                    put(Piece::Star as usize, up(at, 0.4) + d, Mote { going: d * (3.0 + 5.0 * luck()) + Vec3::Y * (1.0 + 3.0 * luck()), drag: 1.8, ..mote(Hue::Gold, 0.7 + 0.5 * luck(), (0.35, 0.03)) });
                }
            }
            Cue::Cast { at } => put(Piece::Star as usize, up(at, 1.3), Mote { spin: 4.0, ..mote(Hue::Green, 0.3, (1.3, 0.2)) }),
            Cue::Rise { at, great } => {
                let r = if great { 4.4 } else { 2.2 };
                put(Piece::Rune as usize, up(at, 0.04), Mote { lies: Some(FLAT), spin: 1.2, ..mote(Hue::Violet, if great { 2.4 } else { 1.3 }, (r * 0.6, r)) });
                for _ in 0..if great { 24 } else { 9 } {
                    let (a, far) = (luck() * TAU, luck() * r * 0.42);
                    put(Piece::Glow as usize, up(at + vec2(a.cos(), a.sin()) * far, 0.1), Mote { going: Vec3::Y * (1.2 + 2.2 * luck()), ..mote(Hue::Violet, 0.7 + 0.7 * luck(), (0.22, 0.03)) });
                }
            }
            Cue::Fall { at, kind } => {
                let n = kind.nature();
                put(Piece::Blast as usize, up(at, 1.0 * n.size), mote(Hue::Violet, 0.35, (1.0, 2.2 * n.size)));
                for _ in 0..if kind == Kind::Warden { 40 } else { 10 } {
                    let a = luck() * TAU;
                    put(Piece::Glow as usize, up(at, 0.5 + luck() * n.size), Mote { going: vec3(a.cos() * 0.8, 1.0 + 1.8 * luck(), a.sin() * 0.8), drag: 0.6, ..mote(Hue::Violet, 0.8 + 0.8 * luck(), (0.24, 0.02)) });
                }
                if kind == Kind::Warden {
                    put(Piece::Ring as usize, up(at, 0.05), Mote { lies: Some(FLAT), ..mote(Hue::White, 1.0, (1.0, 16.0)) });
                }
            }
            Cue::Roll { at } => {
                for _ in 0..5 {
                    put(Piece::Smoke as usize, up(at, 0.2), Mote { going: vec3(luck() - 0.5, 0.3, luck() - 0.5) * 1.6, drag: 2.0, ..mote(Hue::Dust, 0.6, (0.4, 1.1)) });
                }
            }
            Cue::Ward { at } => {
                put(Piece::Rune as usize, up(at, 0.05), Mote { lies: Some(FLAT), spin: 1.5, ..mote(Hue::Gold, 0.9, (1.4, 3.2)) });
                for k in 0..4 {
                    let turn = Quat::from_rotation_y(k as f32 * PI / 4.0);
                    put(Piece::Glow as usize, up(at, 1.4), Mote { lies: Some(turn), ..mote(Hue::Gold, 0.6, (0.9, 2.8)) });
                }
            }
            Cue::Stars { at } => put(Piece::Ring as usize, up(at, 1.1), Mote { lies: Some(FLAT), ..mote(own, 0.35, (0.8, 3.4)) }),
            Cue::Muzzle { at } => put(Piece::Star as usize, up(at, 1.2), Mote { spin: 5.0, ..mote(own, 0.20, (1.0, 0.2)) }),
            Cue::Burst { at, radius } => {
                put(Piece::Ring as usize, up(at, 0.08), Mote { lies: Some(FLAT), ..mote(own, 0.50, (radius * 0.5, radius * 2.2)) });
                put(Piece::Rune as usize, up(at, 0.05), Mote { lies: Some(FLAT), spin: 1.4, ..mote(own, 0.70, (radius * 1.2, radius * 2.0)) });
                put(Piece::Blast as usize, up(at, 0.9), mote(own, 0.28, (radius * 0.5, radius * 1.3)));
                for _ in 0..(radius * 5.0) as usize + 4 {
                    let a = luck() * TAU;
                    let d = vec3(a.cos(), 0.0, a.sin());
                    put(Piece::Star as usize, up(at, 0.4) + d * radius * 0.4, Mote { going: d * radius * (1.0 + 1.2 * luck()) + Vec3::Y * (0.8 + 2.4 * luck()), drag: 1.6, fall: 3.0, ..mote(own, 0.45 + 0.3 * luck(), (0.42, 0.04)) });
                }
            }
            Cue::Falling { at } => {
                // It comes down out of the sky, as long as the blow takes to land.
                for (piece, hue, size) in [(Piece::Glow, own, 2.6), (Piece::Star, Hue::White, 1.6)] {
                    put(piece as usize, up(at, 7.4), Mote { going: Vec3::Y * -29.0, spin: 3.0, ..mote(hue, 0.24, (size, size * 0.8)) });
                }
                put(Piece::Rune as usize, up(at, 0.05), Mote { lies: Some(FLAT), spin: 2.0, ..mote(own, 0.40, (3.4, 4.6)) });
            }
            Cue::Pulse { at } => put(Piece::Ring as usize, up(at, 0.08), Mote { lies: Some(FLAT), ..mote(own, 0.4, (1.0, 5.6)) }),
            Cue::Counter { at } => {
                put(Piece::Ring as usize, up(at, 0.1), Mote { lies: Some(FLAT), ..mote(Hue::White, 0.5, (1.0, 6.4)) });
                put(Piece::Blast as usize, up(at, 1.2), mote(Hue::White, 0.25, (1.0, 2.6)));
            }
            Cue::Named(words) => news.call(words),
            Cue::Say(words, secs) => news.say(words, secs),
            Cue::Sound(name, loud) => crate::web::sound(name, loud),
        }
    }
}

/// Everything short-lived moves, fades and goes.
pub fn motes(
    mut commands: Commands,
    time: Res<Time>,
    camera: Single<&Transform, (With<Camera3d>, Without<Mote>)>,
    mut all: Query<(Entity, &mut Mote, &mut Transform, &mut Look)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut m, mut place, mut look) in &mut all {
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
        look.power = (1.0 - t * t).powf(1.4);
    }
}

/// Gives every foe a figure, and takes away those that are gone.
pub fn cast(mut commands: Commands, glows: Res<Glows>, battle: Res<Battle>, figures: Query<(Entity, &Foemark)>) {
    for (e, mark) in &figures {
        if !battle.foes.iter().any(|f| f.id == mark.0) && !battle.arts.thralls.iter().any(|t| t.id == mark.0) {
            commands.entity(e).despawn();
        }
    }
    for t in battle.arts.thralls.iter().filter(|t| !figures.iter().any(|m| m.1.0 == t.id)) {
        if let Some(model) = &glows.thrall {
            let mut figure = Figure::new(vec3(t.at.x, 0.0, t.at.y), t.yaw, t.id as f32 * 1.7);
            figure.size = 0.88;
            commands.spawn((WorldAssetRoot(model.clone()), figure, Foemark(t.id), Transform::from_xyz(t.at.x, -4.0, t.at.y)));
        }
    }
    for f in battle.foes.iter().filter(|f| !figures.iter().any(|m| m.1.0 == f.id)) {
        let n = f.kind.nature();
        let mut figure = Figure::new(vec3(f.at.x, 0.0, f.at.y), f.yaw, f.id as f32 * 1.7);
        (figure.size, figure.twin) = (n.size, matches!(f.kind, Kind::Hag | Kind::Brute));
        let hidden = Transform::from_xyz(f.at.x, -4.0, f.at.y);
        commands.spawn((WorldAssetRoot(glows.figures[f.kind as usize].clone()), figure, Foemark(f.id), hidden));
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
    mut told: Local<(u32, bool)>,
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
        crate::battle::Orders { way: vec2(way.x, way.z), strike: pad.strike, struck_now: pad.struck_now, roll: pad.roll, ult: pad.ult, skill: pad.skill, fatal: pad.fatal, block: pad.block, drink: pad.drink, bless: pad.bless }
    };
    battle.act(&orders, &mut player, dt);
    let here = vec2(player.at.x, player.at.z);
    battle.run(here, &town, dt);
    // The other game pays for what is done here: it is told each time somebody falls.
    let done = (battle.paid, battle.phase == Phase::Won);
    if *told != done {
        *told = done;
        crate::web::done(done.0, done.1);
    }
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
    let used = battle.arts.used;
    format!("\"used\":{used},\"phase\":\"{:?}\",\"wave\":{},\"life\":{:.2},\"foes\":{up},\"kills\":{},\"warden\":{:.3}", battle.phase, battle.wave, battle.life / battle.most, battle.kills, battle.warden().map_or(-1.0, |w| w.life / w.most))
}

