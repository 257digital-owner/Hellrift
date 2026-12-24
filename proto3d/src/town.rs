//! The town square, laid out from the numbers of the 2D game: the same hall with its corners cut
//! off, the same four roads, braziers, gates and tavern, at 54 of its steps to the metre.

use bevy::{
    asset::RenderAssetUsages,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::Face,
};

use crate::camera::FixedCameraZone;
use crate::ground::{Ground, Paths, Solid};
use crate::hero::{Figure, Played, Player};
use crate::picture;
use crate::show::{Glows, Hue, Piece};

/// Half the square, what is cut off its corners, half the width of a road, and how long a road is.
const HALF: Vec2 = vec2(11.56, 8.0);
const CUT: f32 = 3.56;
const WIDE: f32 = 3.7;
const LONG: f32 = 10.0;
const WALL: f32 = 3.52;
/// How much wall, and how much floor, the pictures cover before they repeat.
const REPEAT: f32 = 14.22;

const HOUSE: (Vec2, Vec2) = (vec2(5.95, -5.2), vec2(2.0, 1.45));
const BRAZIERS: [Vec2; 5] = [vec2(-4.6, -6.6), vec2(-8.6, 2.6), vec2(8.6, 2.6), vec2(-4.6, 6.6), vec2(4.6, 6.6)];
const GATES: [(Vec2, bool); 2] = [(vec2(-7.9, -4.9), true), (vec2(8.5, 5.2), false)];
const BARRELS: [Vec2; 3] = [vec2(3.35, -5.7), vec2(9.0, -5.0), vec2(-9.3, -2.9)];
const CRATES: [(Vec2, f32, f32); 3] = [(vec2(8.55, -4.2), 0.36, 0.3), (vec2(8.35, -3.35), 0.30, 0.9), (vec2(3.55, -6.6), 0.36, 0.1)];

#[derive(Resource)]
pub struct Town {
    pub ground: Ground,
    pub paths: Paths,
}

/// A light that flickers.
#[derive(Component)]
pub struct Flame(f32);
/// A tongue of fire: which of them it is, how large, and how quickly it burns.
#[derive(Component)]
pub struct Tongue(f32, f32, f32);
/// Smoke and sparks over the chimney and the fires: where from, how high, how large.
#[derive(Component)]
pub struct Wisp { from: Vec3, salt: f32, high: f32, size: f32 }
/// The walls on the near side, which the wide camera looks through.
#[derive(Component)]
pub struct Near;
#[derive(Component)]
pub struct Spin(f32);
/// Always turned to the camera.
#[derive(Component)]
pub struct Halo;

pub fn outline() -> Vec<Vec2> {
    let (x, y, cx, cy, w, l) = (HALF.x, HALF.y, HALF.x - CUT, HALF.y - CUT, WIDE, LONG);
    // One quarter after another, clockwise from the north-west.
    vec![
        vec2(-cx, -y), vec2(-w, -y), vec2(-w, -y - l), vec2(w, -y - l), vec2(w, -y), vec2(cx, -y),
        vec2(x, -cy), vec2(x, -w), vec2(x + l, -w), vec2(x + l, w), vec2(x, w), vec2(x, cy),
        vec2(cx, y), vec2(w, y), vec2(w, y + l), vec2(-w, y + l), vec2(-w, y), vec2(-cx, y),
        vec2(-x, cy), vec2(-x, w), vec2(-x - l, w), vec2(-x - l, -w), vec2(-x, -w), vec2(-x, -cy),
    ]
}

impl Default for Town {
    fn default() -> Self {
        let mut solids = vec![Solid::Block { at: HOUSE.0, half: HOUSE.1, high: 4.2 }];
        solids.extend(BRAZIERS.map(|at| Solid::Round { at, radius: 0.30, high: 1.3 }));
        solids.extend(GATES.map(|(at, _)| Solid::Round { at, radius: 1.25, high: 2.9 }));
        solids.extend(CRATES.map(|(at, r, _)| Solid::Round { at, radius: r * 1.2, high: r * 2.0 }));
        solids.extend(BARRELS.map(|at| Solid::Round { at, radius: 0.36, high: 0.9 }));
        solids.extend(STANDING.map(|(_, at, _)| Solid::Round { at, radius: 0.45, high: 1.9 }));
        let ground = Ground { ring: outline(), solids };
        let paths = Paths::new(&ground, 0.62);
        Self { ground, paths }
    }
}

/// The other two who are here, only to be looked at. They keep to the tavern door, out of the fight.
const STANDING: [(&str, Vec2, f32); 2] = [("druid", vec2(4.55, -3.0), -0.45), ("sorceress", vec2(7.45, -3.05), -0.65)];

/// A mesh put together from flat pieces.
#[derive(Default)]
pub struct Shape {
    at: Vec<Vec3>,
    out: Vec<Vec3>,
    uv: Vec<Vec2>,
    faces: Vec<u32>,
}

impl Shape {
    /// Four corners, anticlockwise as seen from the front.
    pub fn quad(&mut self, corners: [Vec3; 4], uv: [Vec2; 4]) {
        let n = self.at.len() as u32;
        let out = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        self.at.extend(corners);
        self.uv.extend(uv);
        self.out.extend([out; 4]);
        self.faces.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }
    /// A stretch of floor, its corners clockwise as seen from above, painted by where it lies.
    fn floor(&mut self, corners: [Vec2; 4], high: f32) {
        let [a, b, c, d] = corners;
        self.quad([a, d, c, b].map(|p| vec3(p.x, high, p.y)), [a, d, c, b].map(|p| p / REPEAT));
    }
    /// A box without a bottom, its picture as large everywhere as `size` says.
    fn block(&mut self, mid: Vec3, half: Vec3, size: f32) {
        self.turned(mid, half, size, Quat::IDENTITY);
    }
    /// The same, turned about its middle.
    fn turned(&mut self, mid: Vec3, half: Vec3, size: f32, turn: Quat) {
        let from = self.at.len();
        for (out, right) in [(Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::NEG_X), (Vec3::X, Vec3::NEG_Z), (Vec3::NEG_X, Vec3::Z)] {
            let (r, o) = (right * half.dot(right.abs()), out * half.dot(out.abs()));
            let up = Vec3::Y * half.y;
            let (w, h) = (r.length() * 2.0 / size, half.y * 2.0 / size);
            let m = mid + o;
            self.quad([m - r - up, m + r - up, m + r + up, m - r + up], [vec2(0.0, h), vec2(w, h), vec2(w, 0.0), Vec2::ZERO]);
        }
        let (x, y, z) = (Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z);
        let (w, h) = (half.x * 2.0 / size, half.z * 2.0 / size);
        self.quad([mid - x + y + z, mid + x + y + z, mid + x + y - z, mid - x + y - z], [vec2(0.0, h), vec2(w, h), vec2(w, 0.0), Vec2::ZERO]);
        if turn != Quat::IDENTITY {
            // Tipped over, its underside can be seen as well.
            self.quad([mid - x - y - z, mid + x - y - z, mid + x - y + z, mid - x - y + z], [vec2(0.0, h), vec2(w, h), vec2(w, 0.0), Vec2::ZERO]);
            for (at, out) in self.at[from..].iter_mut().zip(&mut self.out[from..]) {
                (*at, *out) = (mid + turn * (*at - mid), turn * *out);
            }
        }
    }
    pub fn mesh(self, bumps: bool) -> Mesh {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at.iter().map(|v| v.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.out.iter().map(|v| v.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv.iter().map(|v| v.to_array()).collect::<Vec<_>>())
            .with_inserted_indices(Indices::U32(self.faces));
        if bumps { mesh.with_generated_tangents().expect("a mesh has no tangents") } else { mesh }
    }
}

/// Whether the wall from `a` to `b` is one the wide camera has to look over.
fn near(a: Vec2, b: Vec2) -> bool {
    let way = (b - a).normalize_or_zero();
    // Clockwise as seen from above, so the inside is to the right of the way along it.
    let inside = vec2(-way.y, way.x);
    inside.y < -0.3 || (a.y + b.y) / 2.0 > 4.4
}

/// The walls all the way round, facing in: those on the near side, or the others.
fn walls(side: bool) -> Shape {
    let (ring, mut s, mut u) = (outline(), Shape::default(), 0.0);
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let to = u + a.distance(b) / REPEAT;
        let p = |v: Vec2, high: f32| vec3(v.x, high, v.y);
        if near(a, b) == side {
            s.quad([p(a, 0.0), p(b, 0.0), p(b, WALL), p(a, WALL)], [vec2(u, 0.998), vec2(to, 0.998), vec2(to, 0.004), vec2(u, 0.004)]);
        }
        u = to;
    }
    s
}

/// The stonework that stands out from the walls: a foot, pillars between the windows, a coping and
/// battlements. This is what catches the light and gives the walls their thickness.
fn stonework(side: bool) -> Shape {
    const BAY: f32 = REPEAT / 4.0;
    let (ring, mut s, mut gone) = (outline(), Shape::default(), 0.0);
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let long = a.distance(b);
        let from = gone;
        gone += long;
        if near(a, b) != side {
            continue;
        }
        let way = (b - a) / long;
        let inside = vec2(-way.y, way.x);
        let turn = Quat::from_rotation_y((-way.y).atan2(way.x));
        let mut put = |along: f32, out: f32, high: f32, half: Vec3| {
            let p = a + way * along + inside * out;
            s.turned(vec3(p.x, high, p.y), half, REPEAT * 0.5, turn);
        };
        let mid = long / 2.0;
        put(mid, 0.02, 0.17, vec3(mid, 0.17, 0.13));
        put(mid, -0.05, WALL + 0.02, vec3(mid + 0.1, 0.13, 0.26));
        put(mid, -0.12, WALL + 0.21, vec3(mid + 0.1, 0.07, 0.17));
        // Pillars where the painting has them, and one at every corner.
        let first = (from / BAY).ceil() * BAY - from;
        let mut spots = vec![0.0];
        let mut at = first;
        while at < long {
            if at > 0.8 && at < long - 0.8 {
                spots.push(at);
            }
            at += BAY;
        }
        for at in spots {
            put(at, 0.05, WALL / 2.0, vec3(0.17, WALL / 2.0, 0.15));
            put(at, 0.07, 0.24, vec3(0.25, 0.24, 0.22));
            put(at, 0.07, WALL - 0.24, vec3(0.24, 0.12, 0.21));
            put(at, -0.05, WALL + 0.42, vec3(0.22, 0.30, 0.22));
        }
        let n = (long / 1.18).floor().max(1.0);
        for k in 0..n as usize {
            put((k as f32 + 0.5) * long / n, -0.12, WALL + 0.44, vec3(0.30, 0.18, 0.13));
        }
    }
    s
}

/// The inside of the night, all the way round.
fn heavens() -> Shape {
    const AROUND: usize = 40;
    const UP: usize = 16;
    let mut s = Shape::default();
    let p = |i: usize, j: usize| {
        let (a, b) = (i as f32 / AROUND as f32, j as f32 / UP as f32);
        let ((sa, ca), (sb, cb)) = ((a * std::f32::consts::TAU).sin_cos(), (b * std::f32::consts::PI).sin_cos());
        (vec3(sa * sb, cb, ca * sb) * 90.0, vec2(a, b))
    };
    for j in 0..UP {
        for i in 0..AROUND {
            let c = [p(i + 1, j + 1), p(i, j + 1), p(i, j), p(i + 1, j)];
            s.quad(c.map(|c| c.0), c.map(|c| c.1));
        }
    }
    s
}

/// A soft round light, drawn rather than read from a file.
pub fn halo() -> Image {
    const N: usize = 64;
    let mut data = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let d = vec2(x as f32 + 0.5, y as f32 + 0.5) / (N as f32 / 2.0) - Vec2::ONE;
            let k = (1.0 - d.length()).max(0.0).powf(2.2);
            data.extend([(k * 255.0) as u8; 4]);
        }
    }
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD)
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    files: Res<AssetServer>,
    glows: Res<Glows>,
) {
    let mut paint = |bytes: &[u8]| images.add(picture::read(bytes, true));
    let (floor, wall, planks) = (paint(include_bytes!("../art/floor.jpg")), paint(include_bytes!("../art/wall.jpg")), paint(include_bytes!("../art/planks.jpg")));
    let (circle, carpet, sky) = (paint(include_bytes!("../art/circle.jpg")), paint(include_bytes!("../art/carpet.jpg")), paint(include_bytes!("../art/sky.jpg")));
    let (wall_glow, circle_glow) = (paint(include_bytes!("../art/wall_glow.jpg")), paint(include_bytes!("../art/circle_glow.jpg")));
    let floor_bumps = images.add(picture::read(include_bytes!("../art/floor_normal.jpg"), false));
    let wall_bumps = images.add(picture::read(include_bytes!("../art/wall_normal.jpg"), false));
    let halo = images.add(halo());

    let bare = floor.clone();
    let stone = StandardMaterial { perceptual_roughness: 0.78, reflectance: 0.35, ..default() };
    let floor = materials.add(StandardMaterial { base_color_texture: Some(floor), normal_map_texture: Some(floor_bumps), ..stone.clone() });
    let wall = materials.add(StandardMaterial {
        base_color_texture: Some(wall), normal_map_texture: Some(wall_bumps), emissive: LinearRgba::rgb(2.6, 2.6, 2.6), emissive_texture: Some(wall_glow), ..stone.clone()
    });
    let wood = materials.add(StandardMaterial { base_color_texture: Some(planks.clone()), perceptual_roughness: 0.9, reflectance: 0.2, ..default() });
    let dark_wood = materials.add(StandardMaterial { base_color: Color::srgb(0.42, 0.34, 0.36), base_color_texture: Some(planks.clone()), perceptual_roughness: 0.9, reflectance: 0.2, ..default() });
    let tiles = materials.add(StandardMaterial { base_color: Color::srgb(0.78, 0.22, 0.20), base_color_texture: Some(planks), perceptual_roughness: 0.8, ..default() });
    let iron = materials.add(StandardMaterial { base_color: Color::srgb(0.16, 0.14, 0.19), perceptual_roughness: 0.5, metallic: 0.6, ..default() });
    let dressed = images.add(picture::read(include_bytes!("../art/stone.jpg"), true));
    let rock = materials.add(StandardMaterial { base_color: Color::srgb(0.80, 0.76, 0.84), base_color_texture: Some(dressed), ..stone });
    let shine = |c: LinearRgba| StandardMaterial { base_color: Color::BLACK, emissive: c, ..default() };

    // The floor: the square in three pieces and the four roads.
    let mut s = Shape::default();
    let (x, y, cx, cy) = (HALF.x, HALF.y, HALF.x - CUT, HALF.y - CUT);
    let rect = |a: Vec2, b: Vec2| [a, vec2(b.x, a.y), b, vec2(a.x, b.y)];
    s.floor(rect(vec2(-cx, -y), vec2(cx, y)), 0.0);
    s.floor([vec2(-x, -cy), vec2(-cx, -y), vec2(-cx, y), vec2(-x, cy)], 0.0);
    s.floor([vec2(cx, -y), vec2(x, -cy), vec2(x, cy), vec2(cx, y)], 0.0);
    s.floor(rect(vec2(-WIDE, -y - LONG), vec2(WIDE, -y)), 0.0);
    s.floor(rect(vec2(-WIDE, y), vec2(WIDE, y + LONG)), 0.0);
    s.floor(rect(vec2(-x - LONG, -WIDE), vec2(-x, WIDE)), 0.0);
    s.floor(rect(vec2(x, -WIDE), vec2(x + LONG, WIDE)), 0.0);
    commands.spawn((Mesh3d(meshes.add(s.mesh(true))), MeshMaterial3d(floor), NotShadowCaster));
    // The dark ground outside, which only the fixed camera sees.
    let outside = materials.add(StandardMaterial { base_color: Color::srgb(0.16, 0.13, 0.20), base_color_texture: Some(bare), perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
    let mut s = Shape::default();
    s.floor(rect(Vec2::splat(-60.0), Vec2::splat(60.0)), -0.05);
    commands.spawn((Mesh3d(meshes.add(s.mesh(false))), MeshMaterial3d(outside), NotShadowCaster));
    for side in [false, true] {
        let mut e = commands.spawn((Mesh3d(meshes.add(walls(side).mesh(true))), MeshMaterial3d(wall.clone()), NotShadowCaster));
        if side {
            e.insert(Near);
        }
        let mut e = commands.spawn((Mesh3d(meshes.add(stonework(side).mesh(false))), MeshMaterial3d(rock.clone()), NotShadowCaster));
        if side {
            e.insert(Near);
        }
    }

    // The great circle in the middle and a carpet along each road.
    let r = 2.67;
    let mut s = Shape::default();
    // Round, so that nothing of the picture's corners lies on the floor.
    for k in 0..32 {
        let on = |k: usize| Vec2::from_angle(-(k as f32) * std::f32::consts::TAU / 64.0) * 0.985;
        let corners = [Vec2::ZERO, on(k * 2), on(k * 2 + 1), on(k * 2 + 2)];
        s.quad(corners.map(|p| vec3(p.x * r, 0.01, p.y * r)), corners.map(|p| (p + Vec2::ONE) / 2.0));
    }
    let m = materials.add(StandardMaterial {
        base_color_texture: Some(circle), emissive: LinearRgba::rgb(2.2, 2.2, 2.2), emissive_texture: Some(circle_glow.clone()), perceptual_roughness: 0.6, ..default()
    });
    commands.spawn((Mesh3d(meshes.add(s.mesh(false))), MeshMaterial3d(m), NotShadowCaster));
    let mut s = Shape::default();
    for turn in 0..4 {
        let edge = if turn % 2 == 0 { HALF.y } else { HALF.x };
        let q = Quat::from_rotation_y(turn as f32 * std::f32::consts::FRAC_PI_2);
        let (near, far, w) = (edge - 1.6, edge + LONG - 0.2, 0.95);
        let to = (far - near) / 5.4;
        s.quad([vec3(-w, 0.012, near), vec3(-w, 0.012, far), vec3(w, 0.012, far), vec3(w, 0.012, near)].map(|p| q * p), [Vec2::ZERO, vec2(to, 0.0), vec2(to, 1.0), Vec2::Y]);
    }
    let m = materials.add(StandardMaterial { base_color_texture: Some(carpet), perceptual_roughness: 1.0, reflectance: 0.1, ..default() });
    commands.spawn((Mesh3d(meshes.add(s.mesh(false))), MeshMaterial3d(m), NotShadowCaster));

    let m = materials.add(StandardMaterial { base_color_texture: Some(sky), unlit: true, fog_enabled: false, ..default() });
    commands.spawn((Mesh3d(meshes.add(heavens().mesh(false))), MeshMaterial3d(m), NotShadowCaster));

    // The tavern: timber walls, posts, a steep red roof, and light in the windows.
    let (at, half) = (vec3(HOUSE.0.x, 0.0, HOUSE.0.y), HOUSE.1);
    let house = |commands: &mut Commands, mesh: Handle<Mesh>, m: &Handle<StandardMaterial>| {
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(m.clone()), Transform::from_translation(at)));
    };
    let high = 2.5;
    let mut s = Shape::default();
    s.block(vec3(0.0, high / 2.0, 0.0), vec3(half.x, high / 2.0, half.y), 2.6);
    house(&mut commands, meshes.add(s.mesh(false)), &wood);
    // A foot of stone, a chimney, and a step before the door.
    let mut s = Shape::default();
    s.block(vec3(0.0, 0.24, 0.0), vec3(half.x + 0.10, 0.24, half.y + 0.10), 5.0);
    s.block(vec3(-1.25, 3.2, -0.55), vec3(0.30, 1.5, 0.30), 5.0);
    s.block(vec3(-1.25, 4.74, -0.55), vec3(0.38, 0.09, 0.38), 5.0);
    s.block(vec3(0.0, 0.07, half.y + 0.42), vec3(0.75, 0.07, 0.32), 5.0);
    house(&mut commands, meshes.add(s.mesh(false)), &rock);
    let mut s = Shape::default();
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        s.block(vec3(x * half.x, high / 2.0, z * half.y), vec3(0.11, high / 2.0, 0.11), 2.0);
    }
    s.block(vec3(0.0, high - 0.08, half.y), vec3(half.x, 0.10, 0.09), 2.0);
    s.block(vec3(0.0, 1.0, half.y + 0.02), vec3(0.46, 1.0, 0.05), 1.1);
    // The frame of the door, a sill and a lintel for each window, and braces across the corners.
    for x in [-1.0, 1.0] {
        s.block(vec3(x * 0.54, 1.06, half.y + 0.05), vec3(0.08, 1.06, 0.09), 1.6);
        for y in [0.94, 1.86] {
            s.block(vec3(x * 1.25, y, half.y + 0.05), vec3(0.42, 0.05, 0.09), 1.6);
        }
        for k in [-0.40, 0.40] {
            s.block(vec3(x * 1.25 + k, 1.40, half.y + 0.04), vec3(0.04, 0.45, 0.07), 1.6);
        }
        s.turned(vec3(x * (half.x - 0.24), 2.1, half.y + 0.03), vec3(0.05, 0.42, 0.05), 1.6, Quat::from_rotation_z(x * -0.72));
    }
    s.block(vec3(0.0, 2.16, half.y + 0.07), vec3(0.70, 0.08, 0.12), 1.6);
    // The sign on its bracket.
    s.block(vec3(half.x + 0.42, 2.25, half.y - 0.05), vec3(0.42, 0.04, 0.04), 1.6);
    s.block(vec3(half.x + 0.50, 1.88, half.y - 0.05), vec3(0.26, 0.20, 0.03), 0.9);
    house(&mut commands, meshes.add(s.mesh(false)), &dark_wood);
    let (over, ridge) = (vec2(half.x + 0.35, half.y + 0.45), high + 1.7);
    let (l, r) = (vec3(-over.x, ridge, 0.0), vec3(over.x, ridge, 0.0));
    let eave = |x: f32, z: f32| vec3(x * over.x, high - 0.12, z * over.y);
    let uv = [vec2(0.0, 1.0), vec2(2.0, 1.0), vec2(2.0, 0.0), Vec2::ZERO];
    let mut s = Shape::default();
    s.quad([eave(-1.0, 1.0), eave(1.0, 1.0), r, l], uv);
    s.quad([eave(1.0, -1.0), eave(-1.0, -1.0), l, r], uv);
    // The undersides, which can be seen from the ground.
    s.quad([l, r, eave(1.0, 1.0), eave(-1.0, 1.0)], uv);
    s.quad([r, l, eave(-1.0, -1.0), eave(1.0, -1.0)], uv);
    // Courses of shingles, each a little proud of the one below it, and beams along the edges.
    let slope = (ridge - (high - 0.12)).atan2(over.y);
    for side in [-1.0, 1.0] {
        let turn = Quat::from_rotation_x(side * slope);
        for k in 0..9 {
            let t = (k as f32 + 0.5) / 9.0;
            let mid = vec3(0.0, high - 0.12 + (ridge - high + 0.12) * t, side * over.y * (1.0 - t));
            s.turned(mid + turn * Vec3::Y * (0.05 + 0.02 * (k % 2) as f32), vec3(over.x, 0.035, over.y / 9.0 * 0.66 / slope.cos()), 1.9, turn * Quat::from_rotation_x(side * 0.10));
        }
    }
    house(&mut commands, meshes.add(s.mesh(false)), &tiles);
    let mut s = Shape::default();
    s.block(vec3(0.0, ridge + 0.07, 0.0), vec3(over.x + 0.04, 0.08, 0.10), 1.6);
    for side in [-1.0, 1.0] {
        for x in [-1.0, 1.0] {
            let long = over.y.hypot(ridge - high + 0.12) / 2.0;
            s.turned(vec3(x * (over.x + 0.02), (ridge + high - 0.12) / 2.0, side * over.y / 2.0), vec3(0.05, 0.09, long + 0.06), 1.6, Quat::from_rotation_x(side * slope));
        }
    }
    house(&mut commands, meshes.add(s.mesh(false)), &dark_wood);
    let mut s = Shape::default();
    for x in [-1.0, 1.0] {
        let (e, top) = (x * half.x, vec3(x * half.x, ridge - 0.12, 0.0));
        let (a, b) = (vec3(e, high, half.y * x), vec3(e, high, -half.y * x));
        s.quad([a, b, top, top], [Vec2::Y, Vec2::ONE, vec2(0.5, 0.0), vec2(0.5, 0.0)]);
    }
    house(&mut commands, meshes.add(s.mesh(false)), &wood);
    let mut s = Shape::default();
    for x in [-1.25, 1.25] {
        for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let m = vec3(x + i * 0.17, 1.4 + j * 0.2, half.y + 0.02);
            let (w, h) = (Vec3::X * 0.14, Vec3::Y * 0.17);
            s.quad([m - w - h, m + w - h, m + w + h, m - w + h], [Vec2::Y, Vec2::ONE, Vec2::X, Vec2::ZERO]);
        }
    }
    let m = materials.add(shine(LinearRgba::rgb(1.9, 0.85, 0.22)));
    house(&mut commands, meshes.add(s.mesh(false)), &m);
    let glare = |c: Color| StandardMaterial { base_color: c, base_color_texture: Some(halo.clone()), unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Add, ..default() };
    let warm = materials.add(glare(Color::srgb(0.95, 0.45, 0.14)));
    let card = meshes.add(Rectangle::new(1.0, 1.0));
    let lantern = at + vec3(0.0, 2.32, half.y + 0.35);
    commands.spawn((PointLight { color: Color::srgb(1.0, 0.62, 0.30), intensity: 170_000.0, range: 9.0, ..default() }, Transform::from_translation(lantern + Vec3::Z * 0.4)));
    commands.spawn((Mesh3d(meshes.add(Cuboid::new(0.16, 0.24, 0.16))), MeshMaterial3d(m), Transform::from_translation(lantern), NotShadowCaster));
    commands.spawn((Mesh3d(card.clone()), MeshMaterial3d(warm.clone()), Transform::from_translation(lantern).with_scale(Vec3::splat(1.3)), Halo, NotShadowCaster));

    for (p, r, turn) in CRATES {
        let mut s = Shape::default();
        s.block(vec3(0.0, r, 0.0), Vec3::splat(r), 1.1);
        commands.spawn((Mesh3d(meshes.add(s.mesh(false))), MeshMaterial3d(wood.clone()), Transform::from_xyz(p.x, 0.0, p.y).with_rotation(Quat::from_rotation_y(turn))));
        // Battens round its edges.
        let mut s = Shape::default();
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            s.block(vec3(x * r, r, z * r), vec3(0.035, r + 0.01, 0.035), 1.1);
        }
        for y in [0.04, r * 2.0 - 0.03] {
            for q in 0..4 {
                let turn = Quat::from_rotation_y(q as f32 * std::f32::consts::FRAC_PI_2);
                s.turned(turn * vec3(0.0, 0.0, r) + Vec3::Y * y, vec3(r, 0.035, 0.03), 1.1, turn);
            }
        }
        commands.spawn((Mesh3d(meshes.add(s.mesh(false))), MeshMaterial3d(dark_wood.clone()), Transform::from_xyz(p.x, 0.0, p.y).with_rotation(Quat::from_rotation_y(turn))));
    }
    let staves = meshes.add(Cylinder::new(0.30, 0.86));
    let girth = meshes.add(Cylinder::new(0.345, 0.30));
    let band = meshes.add(Torus::new(0.325, 0.365));
    for p in BARRELS {
        commands.spawn((Mesh3d(staves.clone()), MeshMaterial3d(wood.clone()), Transform::from_xyz(p.x, 0.43, p.y)));
        commands.spawn((Mesh3d(girth.clone()), MeshMaterial3d(wood.clone()), Transform::from_xyz(p.x, 0.43, p.y)));
        for y in [0.24, 0.62] {
            commands.spawn((Mesh3d(band.clone()), MeshMaterial3d(iron.clone()), Transform::from_xyz(p.x, y, p.y)));
        }
    }

    // Braziers.
    let stand = meshes.add(Cylinder::new(0.07, 0.95));
    let foot = meshes.add(Cylinder::new(0.26, 0.10));
    let bowl = meshes.add(ConicalFrustum { radius_top: 0.36, radius_bottom: 0.13, height: 0.30 });
    let coals = meshes.add(Cylinder::new(0.30, 0.03));
    let ember = materials.add(shine(LinearRgba::rgb(9.0, 2.2, 0.3)));
    for (i, p) in BRAZIERS.into_iter().enumerate() {
        let put = |high: f32| Transform::from_xyz(p.x, high, p.y);
        commands.spawn((Mesh3d(stand.clone()), MeshMaterial3d(iron.clone()), put(0.48)));
        commands.spawn((Mesh3d(foot.clone()), MeshMaterial3d(iron.clone()), put(0.05)));
        commands.spawn((Mesh3d(bowl.clone()), MeshMaterial3d(iron.clone()), put(1.08)));
        commands.spawn((Mesh3d(coals.clone()), MeshMaterial3d(ember.clone()), put(1.22), NotShadowCaster));
        // Three legs, and fire in the bowl: painted tongues that change as they burn, and sparks.
        for k in 0..3 {
            let turn = Quat::from_rotation_y(k as f32 * 2.094 + 0.5);
            let mut leg = Shape::default();
            leg.turned(vec3(0.0, 0.42, 0.20), vec3(0.028, 0.46, 0.028), 1.0, Quat::from_rotation_x(-0.42));
            commands.spawn((Mesh3d(meshes.add(leg.mesh(false))), MeshMaterial3d(iron.clone()), put(0.0).with_rotation(turn)));
        }
        for (k, (hue, size)) in [(Hue::Fire, 0.94), (Hue::Fire, 0.78), (Hue::Fire, 0.60), (Hue::Gold, 0.42)].into_iter().enumerate() {
            let salt = i as f32 * 5.3 + k as f32 * 3.7;
            let off = vec3((salt * 2.1).sin(), 0.0, (salt * 1.3).cos()) * 0.07;
            let place = put(1.14).with_scale(vec3(size, size * 0.72, size));
            commands.spawn((Mesh3d(glows.flames[0].clone()), MeshMaterial3d(glows.paint(hue, 0.8)), Transform { translation: place.translation + off, ..place }, Tongue(salt, size, 13.0 + k as f32 * 2.0), NotShadowCaster));
        }
        for k in 0..4 {
            let salt = i as f32 * 1.7 + k as f32 * 0.27;
            commands.spawn((Mesh3d(glows.card(Piece::Glow)), MeshMaterial3d(glows.paint(Hue::Fire, 1.0)), put(1.4), Wisp { from: vec3(p.x, 1.35, p.y), salt, high: 1.9, size: 0.07 }, NotShadowCaster));
        }
        commands.spawn((Mesh3d(card.clone()), MeshMaterial3d(warm.clone()), put(1.5).with_scale(Vec3::splat(2.6)), Halo, NotShadowCaster));
        commands.spawn((PointLight { color: Color::srgb(1.0, 0.55, 0.24), intensity: 330_000.0, range: 10.0, ..default() }, put(1.9), Flame(i as f32)));
    }

    // Two standing rings: the deep gate, awake, and the sealed one.
    let hoop = meshes.add(Torus::new(1.22, 1.38));
    let disc = meshes.add(Circle::new(1.18));
    for (p, awake) in GATES {
        let c = if awake { Color::srgb(0.85, 0.45, 1.0) } else { Color::srgb(0.50, 0.10, 0.12) };
        let facing = Quat::from_rotation_y((-p.x).atan2(-p.y));
        let mid = vec3(p.x, 1.55, p.y);
        let mut s = Shape::default();
        s.block(vec3(0.0, 0.12, 0.0), vec3(1.5, 0.12, 0.55), REPEAT);
        s.block(vec3(0.0, 0.30, 0.0), vec3(0.9, 0.08, 0.36), REPEAT);
        commands.spawn((Mesh3d(meshes.add(s.mesh(false))), MeshMaterial3d(rock.clone()), Transform::from_xyz(p.x, 0.0, p.y).with_rotation(facing)));
        // Cut stones in a ring, every other one standing proud, with light in the joints between them.
        let mut s = Shape::default();
        const STONES: usize = 18;
        for k in 0..STONES {
            let a = (k as f32 + 0.5) * std::f32::consts::TAU / STONES as f32;
            let turn = Quat::from_rotation_z(a);
            let big = if k % 3 == 0 { 0.06 } else { 0.0 };
            s.turned(turn * Vec3::X * (1.32 + big * 0.5), vec3(0.19 + big, 0.205, 0.20 + big), REPEAT * 0.4, turn);
        }
        commands.spawn((Mesh3d(meshes.add(s.mesh(false))), MeshMaterial3d(rock.clone()), Transform::from_translation(mid).with_rotation(facing)));
        let glow = materials.add(shine(c.to_linear() * if awake { 3.0 } else { 0.8 }));
        commands.spawn((Mesh3d(hoop.clone()), MeshMaterial3d(glow), Transform::from_translation(mid).with_rotation(facing * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)), NotShadowCaster));
        for (tex, k, spin) in [(&halo, 0.9, 0.0), (&circle_glow, 1.0, if awake { 0.35 } else { 0.0 })] {
            let m = materials.add(StandardMaterial {
                base_color: c.darker(1.0 - k), base_color_texture: Some(tex.clone()), unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None::<Face>, ..default()
            });
            commands.spawn((Mesh3d(disc.clone()), MeshMaterial3d(m), Transform::from_translation(mid + facing * Vec3::Z * k * 0.03).with_rotation(facing), Spin(spin), NotShadowCaster));
        }
        let power = if awake { 260_000.0 } else { 60_000.0 };
        commands.spawn((PointLight { color: c, intensity: power, range: 9.0, ..default() }, Transform::from_translation(mid + facing * Vec3::Z * 0.8)));
    }

    // Moonlight, which throws the one real shadow, and the glow of the sky.
    commands.insert_resource(DirectionalLightShadowMap { size: 2048 });
    commands.insert_resource(GlobalAmbientLight { color: Color::srgb(0.80, 0.74, 1.0), brightness: 760.0, ..default() });
    commands.spawn((
        DirectionalLight { color: Color::srgb(0.84, 0.86, 1.0), illuminance: 8_200.0, shadow_maps_enabled: true, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 30.0, ..default() }.build(),
        Transform::from_xyz(-5.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Violet light from behind and above, which draws an edge round everybody. (A phone's browser is
    // allowed only one light like the moon, so this one is a lamp.)
    commands.spawn((PointLight { color: Color::srgb(0.66, 0.40, 1.0), intensity: 1_500_000.0, range: 26.0, ..default() }, Transform::from_xyz(1.0, 7.5, -10.5)));
    for k in 0..5 {
        let from = at + vec3(-1.25, 4.9, -0.55);
        commands.spawn((Mesh3d(glows.card(Piece::Smoke)), MeshMaterial3d(glows.paint(Hue::Dust, 0.8)), Transform::from_translation(from), Wisp { from, salt: k as f32 * 0.2, high: 2.6, size: -1.5 }, NotShadowCaster));
    }

    // The Paladin, and two others to look at.
    let model = |name: &str| WorldAssetRoot(files.load(GltfAssetLabel::Scene(0).from_asset(format!("models/painted/{name}.glb"))));
    let start = vec3(0.0, 0.0, 3.4);
    commands.spawn(Player { at: start, yaw: std::f32::consts::PI, going: Vec3::ZERO });
    commands.spawn((model("paladin"), Figure::new(start, std::f32::consts::PI, 0.0), Played));
    for (name, p, yaw) in STANDING {
        commands.spawn((model(name), Figure::new(vec3(p.x, 0.0, p.y), yaw, p.x * 3.0)));
    }

    for zone in shots() {
        commands.spawn(zone);
    }
}

/// Three shots placed by hand. To add one, add another of these. Everywhere else the camera
/// stands off at one fixed distance.
pub fn shots() -> [FixedCameraZone; 3] {
    [
        // The whole square, from beyond the south wall.
        FixedCameraZone {
            bounds: Rect::from_center_half_size(Vec2::ZERO, HALF),
            position: vec3(0.0, 8.2, 14.2),
            rail: None,
            look_offset: vec3(0.0, 0.8, 0.0),
            rest: vec3(0.0, 0.4, -0.4),
            turn: 20.0,
            fov: 42.0,
            priority: 0,
        },
        // Up the north road, on a rail behind the player.
        FixedCameraZone {
            bounds: Rect::new(-WIDE, -HALF.y - LONG, WIDE, -HALF.y + 0.4),
            position: vec3(2.4, 3.9, -6.2),
            rail: Some((vec3(2.4, 3.9, -1.2), vec3(2.4, 3.9, -11.2))),
            look_offset: vec3(0.0, 1.1, 0.0),
            rest: vec3(0.0, 1.1, -13.0),
            turn: 30.0,
            fov: 40.0,
            priority: 1,
        },
        // Low and close in front of the tavern.
        FixedCameraZone {
            bounds: Rect::new(3.6, -3.8, 9.6, -1.4),
            position: vec3(9.6, 2.3, 2.4),
            rail: None,
            look_offset: vec3(0.0, 1.2, 0.0),
            rest: vec3(5.8, 1.5, -3.4),
            turn: 36.0,
            fov: 42.0,
            priority: 2,
        },
    ]
}

/// Fires flicker, gates turn, and soft lights face whoever is looking.
pub fn liven(
    time: Res<Time>,
    glows: Res<Glows>,
    camera: Single<&Transform, With<Camera3d>>,
    mut flames: Query<(&Flame, &mut PointLight)>,
    mut tongues: Query<(&Tongue, &mut Transform, &mut Mesh3d), (Without<Camera3d>, Without<Halo>, Without<Spin>)>,
    mut wisps: Query<(&Wisp, &mut Transform), (Without<Camera3d>, Without<Halo>, Without<Spin>, Without<Tongue>)>,
    mut halos: Query<&mut Transform, (With<Halo>, Without<Camera3d>, Without<Spin>)>,
    mut spins: Query<(&Spin, &mut Transform), Without<Camera3d>>,
    mut walls: Query<&mut Visibility, With<Near>>,
) {
    let t = time.elapsed_secs();
    for (f, mut light) in &mut flames {
        let k = 0.5 + 0.22 * (t * 9.0 + f.0 * 7.0).sin() + 0.16 * (t * 15.7 + f.0 * 3.0).sin() + 0.12 * (t * 4.1 + f.0).sin();
        light.intensity = 270_000.0 + 150_000.0 * k;
    }
    // Fire stands upright and only turns to face the camera.
    let ahead = camera.rotation * Vec3::Z;
    let upright = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
    for (tongue, mut place, mut mesh) in &mut tongues {
        let now = &glows.flames[(t * tongue.2 + tongue.0) as usize % glows.flames.len()];
        if mesh.0 != *now {
            mesh.0 = now.clone();
        }
        place.rotation = upright;
        place.scale.y = tongue.1 * (0.72 + 0.10 * (t * 7.0 + tongue.0).sin());
    }
    for (w, mut place) in &mut wisps {
        let k = (t * if w.size > 0.0 { 0.55 } else { 0.16 } + w.salt).fract();
        let sway = vec3((t * 1.3 + w.salt * 20.0).sin(), 0.0, (t * 1.1 + w.salt * 31.0).cos()) * 0.22 * k;
        place.translation = w.from + sway + Vec3::Y * w.high * k;
        place.rotation = camera.rotation;
        // Sparks shrink as they rise; smoke spreads.
        let size = if w.size > 0.0 { w.size * (1.0 - k) } else { -w.size * (0.3 + 0.7 * k) * (1.0 - k).sqrt() };
        place.scale = Vec3::splat(size.max(0.001));
    }
    for mut place in &mut halos {
        place.rotation = camera.rotation;
    }
    for (spin, mut place) in &mut spins {
        place.rotate_local_z(spin.0 * time.delta_secs());
    }
    // From beyond the near walls the wide camera has to see in.
    let eye = camera.translation;
    let outside = eye.z > 3.0 && eye.y > WALL + 0.7;
    for mut seen in &mut walls {
        *seen = if outside { Visibility::Hidden } else { Visibility::Inherited };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hero::BODY_WIDE;

    /// Every way out of the middle: along each road to its end, and up against everything.
    #[test]
    fn nobody_can_walk_out_of_the_town_or_into_anything() {
        let g = Town::default().ground;
        let mut furthest = 0.0f32;
        for i in 0..720 {
            let a = i as f32 * 0.5f32.to_radians();
            let mut at = vec2(0.0, 1.0);
            for _ in 0..600 {
                at = g.slide(at, at + Vec2::from_angle(a) * 0.066, BODY_WIDE);
                assert!(g.clear(at, 0.3) > BODY_WIDE - 0.03, "{at} going {a}");
            }
            furthest = furthest.max(at.length());
        }
        assert!(furthest > HALF.x + LONG - 1.0, "{furthest}");
    }

    #[test]
    fn the_camera_ball_stops_short_of_a_wall_and_goes_free_in_the_open() {
        let g = Town::default().ground;
        assert_eq!(g.reach(vec3(0.0, 1.5, 1.0), vec3(0.0, 1.5, 4.0), 0.24), 1.0);
        let (from, to) = (vec3(-6.0, 1.5, 7.0), vec3(-6.0, 1.5, 10.0));
        let k = g.reach(from, to, 0.24);
        let end = from.lerp(to, k);
        assert!(k < 1.0 && g.clear(vec2(end.x, end.z), 1.3) >= 0.22, "{k} {end}");
    }

    #[test]
    fn walls_face_the_middle_and_floors_face_up() {
        let (mut w, other) = (walls(false), walls(true));
        assert_eq!(w.at.len() + other.at.len(), outline().len() * 4);
        w.at.extend(other.at);
        w.out.extend(other.out);
        for (at, out) in w.at.chunks(4).zip(w.out.chunks(4)) {
            let mid = (at[0] + at[1]) / 2.0 + out[0] * 0.2;
            assert!(Town::default().ground.clear(vec2(mid.x, mid.z), 9.0) > 0.0, "{mid}");
        }
        let mut s = Shape::default();
        s.floor([vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)], 0.0);
        s.block(Vec3::ZERO, Vec3::ONE, 1.0);
        assert!(s.out[0].y > 0.99);
        assert!(s.at.iter().zip(&s.out).skip(4).all(|(p, n)| p.dot(*n) > 0.9));
        // A turned block faces outwards all round as well.
        let mut s = Shape::default();
        s.turned(Vec3::ONE, Vec3::splat(0.5), 1.0, Quat::from_rotation_y(0.7) * Quat::from_rotation_x(0.4));
        assert!(s.at.iter().zip(&s.out).all(|(p, n)| (*p - Vec3::ONE).dot(*n) > 0.4));
        // At the very top and bottom its pieces come to a point and face no way at all.
        assert!(heavens().at.iter().zip(&heavens().out).filter(|(p, _)| p.y.abs() < 80.0).all(|(p, n)| p.dot(*n) < 0.0));
    }

    #[test]
    fn the_player_and_the_shots_are_where_they_should_be() {
        let g = Town::default().ground;
        assert!(g.clear(vec2(0.0, 3.4), 0.3) > BODY_WIDE);
        for (_, p, _) in STANDING {
            assert!(g.clear(p, 9.0) > 0.5);
        }
    }
}
