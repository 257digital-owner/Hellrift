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
use crate::ground::{Ground, Solid};
use crate::hero::{Figure, Played, Player};
use crate::picture;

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
const CRATES: [(Vec2, f32, f32); 3] = [(vec2(8.55, -4.2), 0.36, 0.3), (vec2(8.35, -3.35), 0.30, 0.9), (vec2(3.55, -6.6), 0.36, 0.1)];

#[derive(Resource)]
pub struct Town {
    pub ground: Ground,
}

#[derive(Component)]
pub struct Flame(f32);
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
        solids.extend(STANDING.map(|(_, at, _)| Solid::Round { at, radius: 0.45, high: 1.9 }));
        Self { ground: Ground { ring: outline(), solids } }
    }
}

/// The other two who are here, only to be looked at.
const STANDING: [(&str, Vec2, f32); 2] = [("druid", vec2(-4.3, -1.2), 0.9), ("sorceress", vec2(3.7, -0.6), -0.9)];

/// A mesh put together from flat pieces.
#[derive(Default)]
struct Shape {
    at: Vec<Vec3>,
    out: Vec<Vec3>,
    uv: Vec<Vec2>,
    faces: Vec<u32>,
}

impl Shape {
    /// Four corners, anticlockwise as seen from the front.
    fn quad(&mut self, corners: [Vec3; 4], uv: [Vec2; 4]) {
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
    }
    fn mesh(self, bumps: bool) -> Mesh {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at.iter().map(|v| v.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.out.iter().map(|v| v.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv.iter().map(|v| v.to_array()).collect::<Vec<_>>())
            .with_inserted_indices(Indices::U32(self.faces));
        if bumps { mesh.with_generated_tangents().expect("a mesh has no tangents") } else { mesh }
    }
}

/// The walls all the way round, facing in. From outside there is nothing to see, so the fixed
/// camera can stand beyond a wall and look over it.
fn walls() -> Shape {
    let (ring, mut s, mut u) = (outline(), Shape::default(), 0.0);
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let to = u + a.distance(b) / REPEAT;
        let p = |v: Vec2, high: f32| vec3(v.x, high, v.y);
        s.quad([p(a, 0.0), p(b, 0.0), p(b, WALL), p(a, WALL)], [vec2(u, 0.998), vec2(to, 0.998), vec2(to, 0.004), vec2(u, 0.004)]);
        u = to;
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
fn halo() -> Image {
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
    let rock = materials.add(StandardMaterial { base_color: Color::srgb(0.46, 0.40, 0.58), ..stone });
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
    commands.spawn((Mesh3d(meshes.add(walls().mesh(true))), MeshMaterial3d(wall), NotShadowCaster));

    // The great circle in the middle and a carpet along each road.
    let r = 2.67;
    let mut s = Shape::default();
    s.quad([vec3(-r, 0.01, -r), vec3(-r, 0.01, r), vec3(r, 0.01, r), vec3(r, 0.01, -r)], [Vec2::ZERO, Vec2::Y, Vec2::ONE, Vec2::X]);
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
    let mut s = Shape::default();
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        s.block(vec3(x * half.x, high / 2.0, z * half.y), vec3(0.11, high / 2.0, 0.11), 2.0);
    }
    s.block(vec3(0.0, high - 0.08, half.y), vec3(half.x, 0.10, 0.09), 2.0);
    s.block(vec3(0.0, 1.0, half.y + 0.02), vec3(0.46, 1.0, 0.05), 1.1);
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
    house(&mut commands, meshes.add(s.mesh(false)), &tiles);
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
    }

    // Braziers.
    let stand = meshes.add(Cylinder::new(0.07, 0.95));
    let foot = meshes.add(Cylinder::new(0.26, 0.10));
    let bowl = meshes.add(ConicalFrustum { radius_top: 0.36, radius_bottom: 0.13, height: 0.30 });
    let coals = meshes.add(Cylinder::new(0.30, 0.03));
    let tongue = meshes.add(Cone::new(0.5, 1.0));
    let ember = materials.add(shine(LinearRgba::rgb(9.0, 2.2, 0.3)));
    let fire = [(0.42, 0.62, LinearRgba::rgb(2.6, 0.55, 0.05)), (0.26, 0.46, LinearRgba::rgb(4.0, 1.9, 0.28))].map(|(w, h, c)| (w, h, materials.add(shine(c))));
    for (i, p) in BRAZIERS.into_iter().enumerate() {
        let put = |high: f32| Transform::from_xyz(p.x, high, p.y);
        commands.spawn((Mesh3d(stand.clone()), MeshMaterial3d(iron.clone()), put(0.48)));
        commands.spawn((Mesh3d(foot.clone()), MeshMaterial3d(iron.clone()), put(0.05)));
        commands.spawn((Mesh3d(bowl.clone()), MeshMaterial3d(iron.clone()), put(1.08)));
        commands.spawn((Mesh3d(coals.clone()), MeshMaterial3d(ember.clone()), put(1.22), NotShadowCaster));
        for (w, h, m) in &fire {
            commands.spawn((Mesh3d(tongue.clone()), MeshMaterial3d(m.clone()), put(1.22 + h / 2.0).with_scale(vec3(*w, *h, *w)), Flame(i as f32 * 2.1 + w), NotShadowCaster));
        }
        commands.spawn((Mesh3d(card.clone()), MeshMaterial3d(warm.clone()), put(1.5).with_scale(Vec3::splat(2.6)), Halo, NotShadowCaster));
        commands.spawn((PointLight { color: Color::srgb(1.0, 0.55, 0.24), intensity: 330_000.0, range: 10.0, ..default() }, put(1.9), Flame(i as f32)));
    }

    // Two standing rings: the deep gate, awake, and the sealed one.
    let hoop = meshes.add(Torus::new(1.12, 1.46));
    let disc = meshes.add(Circle::new(1.18));
    for (p, awake) in GATES {
        let c = if awake { Color::srgb(0.85, 0.45, 1.0) } else { Color::srgb(0.50, 0.10, 0.12) };
        let facing = Quat::from_rotation_y((-p.x).atan2(-p.y));
        let mid = vec3(p.x, 1.55, p.y);
        let mut s = Shape::default();
        s.block(vec3(0.0, 0.12, 0.0), vec3(1.5, 0.12, 0.55), REPEAT);
        s.block(vec3(0.0, 0.30, 0.0), vec3(0.9, 0.08, 0.36), REPEAT);
        commands.spawn((Mesh3d(meshes.add(s.mesh(false))), MeshMaterial3d(rock.clone()), Transform::from_xyz(p.x, 0.0, p.y).with_rotation(facing)));
        commands.spawn((Mesh3d(hoop.clone()), MeshMaterial3d(rock.clone()), Transform::from_translation(mid).with_rotation(facing * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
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
    commands.insert_resource(GlobalAmbientLight { color: Color::srgb(0.72, 0.62, 1.0), brightness: 1_050.0, ..default() });
    commands.spawn((
        DirectionalLight { color: Color::srgb(0.74, 0.76, 1.0), illuminance: 5_200.0, shadow_maps_enabled: true, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 30.0, ..default() }.build(),
        Transform::from_xyz(-5.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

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
    camera: Single<&Transform, With<Camera3d>>,
    mut flames: Query<(&Flame, Option<&mut PointLight>, &mut Transform), (Without<Camera3d>, Without<Halo>, Without<Spin>)>,
    mut halos: Query<&mut Transform, (With<Halo>, Without<Camera3d>, Without<Spin>)>,
    mut spins: Query<(&Spin, &mut Transform), Without<Camera3d>>,
) {
    let t = time.elapsed_secs();
    for (f, light, mut place) in &mut flames {
        let k = 0.5 + 0.22 * (t * 9.0 + f.0 * 7.0).sin() + 0.16 * (t * 15.7 + f.0 * 3.0).sin() + 0.12 * (t * 4.1 + f.0).sin();
        if let Some(mut light) = light {
            light.intensity = 250_000.0 + 120_000.0 * k;
        } else {
            let tall = place.scale.x * (1.25 + 0.75 * k);
            place.scale.y = tall;
            place.translation.y = 1.22 + tall / 2.0;
            place.rotation = Quat::from_rotation_z(0.16 * (t * 6.3 + f.0 * 5.0).sin());
        }
    }
    for mut place in &mut halos {
        place.rotation = camera.rotation;
    }
    for (spin, mut place) in &mut spins {
        place.rotate_local_z(spin.0 * time.delta_secs());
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
        let w = walls();
        for (at, out) in w.at.chunks(4).zip(w.out.chunks(4)) {
            let mid = (at[0] + at[1]) / 2.0 + out[0] * 0.2;
            assert!(Town::default().ground.clear(vec2(mid.x, mid.z), 9.0) > 0.0, "{mid}");
        }
        let mut s = Shape::default();
        s.floor([vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)], 0.0);
        s.block(Vec3::ZERO, Vec3::ONE, 1.0);
        assert!(s.out[0].y > 0.99);
        assert!(s.at.iter().zip(&s.out).skip(4).all(|(p, n)| p.dot(*n) > 0.9));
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
