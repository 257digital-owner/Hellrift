//! The town square, laid out from the numbers of the 2D game: the same hall with its corners cut
//! off, the same four roads, braziers, gates and tavern, at 54 of its steps to the metre.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};

use crate::camera::FixedCameraZone;
use crate::gate;
use crate::ground::{Ground, Paths, Solid};
use crate::hero::{Figure, Played, Player};
use crate::heroes::HEROES;
use crate::painted::{Kind, Lamp, Lights, Painted};
use crate::place::{self, Paint, RELIEFS};
use crate::picture;
use crate::shape::{REPEAT, Shape};
use crate::show::{Hue, Look, Piece};

/// Half the square, what is cut off its corners, half the width of a road, and how long a road is.
const HALF: Vec2 = vec2(11.56, 8.0);
const CUT: f32 = 3.56;
const WIDE: f32 = 3.7;
const LONG: f32 = 10.0;
const WALL: f32 = 3.52;

const HOUSE: (Vec2, Vec2) = (vec2(5.95, -5.2), vec2(2.0, 1.45));
const BRAZIERS: [Vec2; 5] = [vec2(-4.6, -6.6), vec2(-8.6, 2.6), vec2(8.6, 2.6), vec2(-4.6, 6.6), vec2(4.6, 6.6)];
const GATES: [(Vec2, bool); 2] = [(vec2(-7.9, -4.9), true), (vec2(8.5, 5.2), false)];
const BARRELS: [Vec2; 3] = [vec2(3.35, -5.7), vec2(9.0, -5.0), vec2(-9.3, -2.9)];
const CRATES: [(Vec2, f32, f32); 3] = [(vec2(8.55, -4.2), 0.36, 0.3), (vec2(8.35, -3.35), 0.30, 0.9), (vec2(3.55, -6.6), 0.36, 0.1)];

#[derive(Resource)]
pub struct Town {
    pub ground: Ground,
    pub paths: Paths,
    /// Where the Rift lets its creatures in.
    pub doors: [Vec2; 6],
}

pub const DOORS: [Vec2; 6] = [vec2(-6.4, -3.6), vec2(6.9, 4.0), vec2(0.0, -7.4), vec2(-10.4, 0.0), vec2(10.4, 0.6), vec2(0.0, 7.4)];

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
        gate::level().map_or_else(Self::square, Self::level)
    }
}

impl Town {
    /// Lastlight's own square.
    fn square() -> Self {
        let mut solids: Vec<Solid> = Vec::from(BRAZIERS.map(|at| Solid::Round { at, radius: 0.30, high: 1.3 }));
        solids.push(Solid::Block { at: HOUSE.0, half: HOUSE.1, high: 4.2 });
        solids.extend(GATES.map(|(at, _)| Solid::Round { at, radius: 1.25, high: 2.9 }));
        solids.extend(CRATES.map(|(at, r, _)| Solid::Round { at, radius: r * 1.2, high: r * 2.0 }));
        solids.extend(BARRELS.map(|at| Solid::Round { at, radius: 0.36, high: 0.9 }));
        solids.extend(STANDING.map(|(_, at, _)| Solid::Round { at, radius: 0.60, high: 1.9 }));
        let veils = GATES.map(|(at, _)| (at, 1.40, 3.6)).to_vec();
        Self::on(Ground { ring: outline(), solids, veils, open: false }, DOORS)
    }

    /// One of the painted levels, counted from 0.
    pub fn level(n: usize) -> Self {
        let plan = place::plan(n);
        Self::on(plan.ground, plan.doors)
    }

    fn on(ground: Ground, doors: [Vec2; 6]) -> Self {
        let paths = Paths::new(&ground);
        Self { ground, paths, doors }
    }
}

/// The other two who are here, only to be looked at. They keep to the tavern door, out of the fight.
const STANDING: [(&str, Vec2, f32); 2] = [("druid", vec2(4.55, -3.0), -0.45), ("sorceress", vec2(7.45, -3.05), -0.65)];

impl Shape {
    /// One of the engine's own solids.
    fn solid(&mut self, mesh: impl Into<Mesh>, place: Transform) {
        let mesh: Mesh = mesh.into();
        let read = |a| match mesh.attribute(a) {
            Some(VertexAttributeValues::Float32x3(v)) => v.iter().map(|v| Vec3::from_array(*v)).collect(),
            _ => Vec::new(),
        };
        let uv = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(v)) => v.iter().map(|v| Vec2::from_array(*v)).collect(),
            _ => Vec::new(),
        };
        let faces = mesh.indices().map(|i| i.iter().map(|i| i as u32).collect()).unwrap_or_default();
        let s = Shape { at: read(Mesh::ATTRIBUTE_POSITION), out: read(Mesh::ATTRIBUTE_NORMAL), uv, faces, dyes: Vec::new() };
        assert!(s.at.len() == s.out.len() && s.at.len() == s.uv.len() && !s.faces.is_empty());
        self.add(s.moved(place));
    }
    /// The finished mesh, with the light that falls on each of its corners.
    fn lit(self, lights: &Lights, ground: &Ground) -> Mesh {
        let mut dyes = self.dyes.iter().peekable();
        let colors: Vec<[f32; 4]> = (0..self.at.len())
            .map(|i| {
                while dyes.peek().is_some_and(|d| d.0 <= i) {
                    dyes.next();
                }
                let (dye, shines) = dyes.peek().map_or((Vec3::ONE, false), |d| (d.1, d.2));
                if shines {
                    // What is bright is fire, and flickers; a faint light is steady.
                    return dye.extend(if dye.max_element() > 0.7 { 0.6 } else { 0.0 }).to_array();
                }
                let (at, out) = (self.at[i], self.out[i]);
                let light = lights.on(at, out, moonlit(at, lights.moon_from), open(at, out, ground));
                (light.truncate() * dye).extend(light.w).to_array()
            })
            .collect();
        self.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    }
    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at.iter().map(|v| v.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.out.iter().map(|v| v.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv.iter().map(|v| v.to_array()).collect::<Vec<_>>())
            .with_inserted_indices(Indices::U32(self.faces))
    }
    /// Its corners and where on the picture they are, four to a piece.
    pub fn corners(&self) -> Vec<(Vec3, Vec2)> {
        self.at.iter().copied().zip(self.uv.iter().copied()).collect()
    }
}

/// How much of the moon reaches a place: the tavern stands in its way.
fn moonlit(at: Vec3, moon: Vec3) -> f32 {
    if gate::level().is_some() {
        return 1.0;
    }
    // Its own walls and roof are shaded by which way they face.
    let off = (vec2(at.x, at.z) - HOUSE.0).abs() - HOUSE.1;
    if at.y > 0.06 && off.x < 0.95 && off.y < 0.8 {
        return 1.0;
    }
    let (mid, half) = (vec3(HOUSE.0.x, 1.75, HOUSE.0.y), vec3(HOUSE.1.x + 0.15, 1.75, HOUSE.1.y + 0.15));
    let from = at + moon * 0.12 - mid;
    let (mut near, mut far) = (0.0f32, 99.0f32);
    for k in 0..3 {
        let (a, b) = ((-half[k] - from[k]) / moon[k], (half[k] - from[k]) / moon[k]);
        (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
    }
    if near < far { 0.12 } else { 1.0 }
}

/// How much of the sky a place sees: corners and whatever stands close by take some of it.
fn open(at: Vec3, out: Vec3, ground: &Ground) -> f32 {
    let soft = |k: f32| k.clamp(0.0, 1.0) * k.clamp(0.0, 1.0) * (3.0 - 2.0 * k.clamp(0.0, 1.0));
    if out.y > 0.9 && at.y < 0.05 {
        let room = ground.clear(vec2(at.x, at.z), 0.3);
        return if room < -0.3 { 0.3 } else { 0.42 + 0.58 * soft(room / 1.1) };
    }
    if out.y < -0.5 {
        return 0.35;
    }
    0.55 + 0.45 * soft(at.y / 1.3)
}

/// Everything that gives light, wherever this is.
pub fn lights() -> Lights {
    gate::level().map_or_else(square_lights, level_lights)
}

fn square_lights() -> Lights {
    let mut lamps = vec![
        Lamp::new(vec3(HOUSE.0.x, 2.32, HOUSE.0.y + HOUSE.1.y + 0.75), Color::srgb(1.0, 0.62, 0.30), 170_000.0, 9.0, false),
        // Violet, from behind and above, which draws an edge round everybody.
        Lamp::new(vec3(1.0, 7.5, -10.5), Color::srgb(0.66, 0.40, 1.0), 1_500_000.0, 26.0, false),
    ];
    lamps.extend(BRAZIERS.map(firelight));
    lamps.extend(GATES.map(|(p, awake)| {
        let ahead = Quat::from_rotation_y((-p.x).atan2(-p.y)) * Vec3::Z * 0.8;
        let (color, lumens) = if awake { (GATE_LIGHT, 260_000.0) } else { (GATE_SEALED, 60_000.0) };
        Lamp::new(vec3(p.x, 1.55, p.y) + ahead, color, lumens, 9.0, false)
    }));
    all_lights(lamps, Color::srgb(0.80, 0.74, 1.0), vec3(0.0066, 0.0023, 0.0123))
}

fn level_lights(n: usize) -> Lights {
    let plan = place::plan(n);
    let mut lamps: Vec<Lamp> = plan.glows.iter().map(|&(at, color, lumens, range)| Lamp::new(at, color, lumens, range, false)).collect();
    lamps.extend(plan.fires.map(firelight));
    all_lights(lamps, plan.sky, plan.haze)
}

fn firelight(p: Vec2) -> Lamp {
    Lamp::new(vec3(p.x, 1.9, p.y), Color::srgb(1.0, 0.55, 0.24), 340_000.0, 10.0, true)
}

fn all_lights(lamps: Vec<Lamp>, sky: Color, haze: Vec3) -> Lights {
    Lights {
        lamps: lamps.try_into().unwrap_or_else(|_| panic!("the shader counts {} lamps", crate::painted::LAMPS)),
        sky: sky.to_linear().to_vec3() * 0.76,
        moon: Color::srgb(0.84, 0.86, 1.0).to_linear().to_vec3() * 2.6,
        moon_from: vec3(-5.0, 9.0, 6.0).normalize(),
        haze,
    }
}

const GATE_LIGHT: Color = Color::srgb(0.85, 0.45, 1.0);
const GATE_SEALED: Color = Color::srgb(0.50, 0.10, 0.12);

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

/// Puts up the town, or the level, and whoever is in it.
pub fn build(
    mut commands: Commands,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<Painted>>,
    images: ResMut<Assets<Image>>,
    files: Res<AssetServer>,
    lights: Res<Lights>,
    town: Res<Town>,
) {
    let model = |name: &str| WorldAssetRoot(files.load(GltfAssetLabel::Scene(0).from_asset(format!("models/hd/{name}.glb"))));
    let start = vec3(0.0, 0.0, 3.4);
    commands.spawn(Player { at: start, yaw: std::f32::consts::PI, going: Vec3::ZERO });
    let who = &HEROES[crate::heroes::chosen().who];
    commands.spawn((model(who.model), Figure::new(start, std::f32::consts::PI, 0.0), Played));
    for zone in shots() {
        commands.spawn(zone);
    }
    if let Some(n) = gate::level() {
        build_level(n, commands, meshes, materials, images, &lights, &town);
        return;
    }
    for (name, p, yaw) in STANDING {
        commands.spawn((model(name), Figure::new(vec3(p.x, 0.0, p.y), yaw, p.x * 3.0)));
    }
    build_square(commands, meshes, materials, images, &lights, &town);
}

/// One of the painted levels: everything `place.rs` has thought of, painted and lit.
fn build_level(n: usize, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<Painted>>, mut images: ResMut<Assets<Image>>, lights: &Lights, town: &Town) {
    let (gate, plan) = (&gate::GATES[n], place::plan(n));
    let mut paint = |bytes: &[u8]| images.add(picture::read(bytes, true));
    let flames = fires(&mut commands, &plan.fires);
    for (what, shape, places) in place::scenery(n) {
        let (shape, material) = match what {
            Paint::Ground => (shape, {
                let p = paint(gate.ground);
                lights.material(Some(p.clone()), Some((p, 0.10)), Kind::Lit)
            }),
            Paint::Circle => (shape, {
                let p = paint(gate.circle);
                lights.material(Some(p.clone()), Some((p, 0.45)), Kind::Lit)
            }),
            Paint::Sea => (shape, {
                let p = paint(gate.sea);
                let mut m = lights.material(Some(p.clone()), Some((p, plan.sea.1)), Kind::Flow);
                m.paint.glow.w += plan.sea.2;
                m
            }),
            Paint::Rock => (shape, lights.material(Some(paint(include_bytes!("../art/maps/rock.jpg"))), None, Kind::Lit)),
            Paint::Leaves => (shape, {
                let p = paint(include_bytes!("../art/maps/thicket.jpg"));
                lights.material(Some(p.clone()), Some((p, 0.12)), Kind::Lit)
            }),
            Paint::Window => (shape, lights.material(Some(paint(include_bytes!("../art/wall.jpg"))), Some((paint(include_bytes!("../art/wall_glow.jpg")), 2.6)), Kind::Lit)),
            Paint::Rose => (shape, {
                let p = paint(include_bytes!("../art/circle.jpg"));
                lights.material(Some(p.clone()), Some((p, 1.6)), Kind::Lit)
            }),
            Paint::Carpet => (shape, lights.material(Some(paint(include_bytes!("../art/carpet.jpg"))), None, Kind::Lit)),
            Paint::Plain => (shape, lights.material(None, None, Kind::Lit)),
            Paint::Relief(which) => {
                let (solid, picture, glow) = RELIEFS[which];
                let mut all = Shape::default();
                for place in places {
                    all.add(Shape::relief(solid).moved(place));
                }
                let p = paint(picture);
                (all, lights.material(Some(p.clone()), Some((p, glow)), Kind::Lit))
            }
        };
        commands.spawn((Mesh3d(meshes.add(shape.lit(lights, &town.ground))), MeshMaterial3d(materials.add(material))));
    }
    commands.spawn((Mesh3d(meshes.add(flames.lit(lights, &town.ground))), MeshMaterial3d(materials.add(lights.material(None, None, Kind::Lit)))));
    // The Pilgrim's Gate, which stands up once the Guardian has fallen: the way on.
    let rock = images.add(picture::read(include_bytes!("../art/maps/rock.jpg"), true));
    for (shape, picture) in gate_parts(crate::arch::gate(vec3(0.0, 0.0, -4.5 * place::GROW)), rock) {
        commands.spawn((Mesh3d(meshes.add(shape.lit(lights, &town.ground))), MeshMaterial3d(materials.add(lights.material(picture, None, Kind::Lit))), Visibility::Hidden, Risen));
    }
    let night = Painted { paint: lights.paint(plan.night, Kind::Sky), ..lights.material(Some(paint(include_bytes!("../art/sky.jpg"))), None, Kind::Sky) };
    commands.spawn((Mesh3d(meshes.add(heavens().lit(lights, &town.ground))), MeshMaterial3d(materials.add(night))));
}

/// The gate's parts, each with the picture it is painted with.
fn gate_parts(arch: crate::arch::Arch, rock: Handle<Image>) -> [(Shape, Option<Handle<Image>>); 3] {
    [(arch.stone.split(0.6), Some(rock)), (arch.bone, None), (arch.rest, None)]
}

/// What is not seen until the Guardian falls.
#[derive(Component)]
pub struct Risen;

pub fn rise(battle: Res<crate::battle::Battle>, mut gate: Query<&mut Visibility, With<Risen>>) {
    let seen = if battle.phase == crate::battle::Phase::Won { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut gate {
        v.set_if_neq(seen);
    }
}

/// Braziers with fire in them. Gives what they are made of.
fn fires(commands: &mut Commands, at: &[Vec2]) -> Shape {
    let mut plain = Shape::default();
    for (i, &p) in at.iter().enumerate() {
        let put = |high: f32| Transform::from_xyz(p.x, high, p.y);
        plain.solid(Cylinder::new(0.07, 0.95).mesh().resolution(8), put(0.48));
        plain.solid(Cylinder::new(0.26, 0.10).mesh().resolution(14), put(0.05));
        plain.solid(ConicalFrustum { radius_top: 0.36, radius_bottom: 0.13, height: 0.30 }.mesh().resolution(16), put(1.08));
        // Three legs, and fire in the bowl: painted tongues that change as they burn, and sparks.
        for k in 0..3 {
            let turn = Quat::from_rotation_y(k as f32 * 2.094 + 0.5);
            let mut leg = Shape::default();
            leg.turned(vec3(0.0, 0.42, 0.20), vec3(0.028, 0.46, 0.028), 1.0, Quat::from_rotation_x(-0.42));
            plain.add(leg.moved(put(0.0).with_rotation(turn)));
        }
        plain.dye(IRON);
        plain.solid(Cylinder::new(0.30, 0.03).mesh().resolution(14), put(1.22));
        plain.shine(vec3(9.0, 2.2, 0.3));
        for (k, (hue, size)) in [(Hue::Fire, 0.94), (Hue::Fire, 0.70), (Hue::Gold, 0.44)].into_iter().enumerate() {
            let salt = i as f32 * 5.3 + k as f32 * 3.7;
            let off = vec3((salt * 2.1).sin(), 0.0, (salt * 1.3).cos()) * 0.07;
            let place = put(1.14).with_scale(vec3(size, size * 0.72, size));
            commands.spawn((Look::flame(0, hue), Transform { translation: place.translation + off, ..place }, Tongue(salt, size, 13.0 + k as f32 * 2.0)));
        }
        for k in 0..4 {
            let salt = i as f32 * 1.7 + k as f32 * 0.27;
            commands.spawn((Look::new(Piece::Glow, Hue::Fire, 1.0), put(1.4), Wisp { from: vec3(p.x, 1.35, p.y), salt, high: 1.9, size: 0.07 }));
        }
        commands.spawn(halo(vec3(p.x, 1.5, p.y), 2.6));
    }
    plain
}

fn halo(at: Vec3, wide: f32) -> (Look, Transform, Halo) {
    (Look::new(Piece::Glow, Hue::Ember, 1.0), Transform::from_translation(at).with_scale(Vec3::splat(wide)), Halo)
}

const IRON: Color = Color::srgb(0.20, 0.17, 0.23);

fn build_square(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Painted>>,
    mut images: ResMut<Assets<Image>>,
    lights: &Lights,
    town: &Town,
) {
    let mut paint = |bytes: &[u8]| images.add(picture::read(bytes, true));
    let (floor, wall, planks) = (paint(include_bytes!("../art/floor.jpg")), paint(include_bytes!("../art/wall.jpg")), paint(include_bytes!("../art/planks.jpg")));
    let (circle, carpet, sky) = (paint(include_bytes!("../art/circle.jpg")), paint(include_bytes!("../art/carpet.jpg")), paint(include_bytes!("../art/sky.jpg")));
    let (wall_glow, circle_glow) = (paint(include_bytes!("../art/wall_glow.jpg")), paint(include_bytes!("../art/circle_glow.jpg")));
    let stone = paint(include_bytes!("../art/stone.jpg"));
    // Everything of one picture is one mesh, so the whole town is drawn in ten pieces.
    let mut put = |commands: &mut Commands, s: Shape, m: Painted| {
        commands.spawn((Mesh3d(meshes.add(s.lit(lights, &town.ground))), MeshMaterial3d(materials.add(m)))).id()
    };
    let lit = |picture: &Handle<Image>| lights.material(Some(picture.clone()), None, Kind::Lit);
    let (rock_dye, dark_dye, tile_dye) = (Color::srgb(0.80, 0.76, 0.84), Color::srgb(0.42, 0.34, 0.36), Color::srgb(0.78, 0.22, 0.20));
    let (mut rock, mut timber, mut plain) = (Shape::default(), Shape::default(), Shape::default());

    // The Pilgrim's Gate over the north road.
    for (shape, picture) in gate_parts(crate::arch::gate(vec3(0.0, 0.0, -HALF.y)), stone.clone()) {
        put(&mut commands, shape, lights.material(picture, None, Kind::Lit));
    }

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
    let mut s = s.split(0.5);
    s.dye(Color::WHITE);
    // The dark ground outside, which only the fixed camera sees.
    // No fire reaches it, so it has a little light of its own instead of lying there black.
    s.floor(rect(Vec2::splat(-60.0), Vec2::splat(60.0)), -0.05);
    s.shine(vec3(0.34, 0.24, 0.55));
    put(&mut commands, s, lit(&floor));
    for side in [false, true] {
        let e = put(&mut commands, walls(side).split(0.5), lights.material(Some(wall.clone()), Some((wall_glow.clone(), 2.6)), Kind::Lit));
        if side {
            commands.entity(e).insert(Near);
        }
        let mut s = stonework(side).split(0.7);
        s.dye(rock_dye);
        if side {
            let e = put(&mut commands, s, lit(&stone));
            commands.entity(e).insert(Near);
        } else {
            rock.add(s);
        }
    }

    // The great circle in the middle and a carpet along each road.
    let r = 2.67;
    let mut s = Shape::default();
    // Round, so that nothing of the picture's corners lies on the floor.
    for k in 0..32 {
        let on = |k: usize| Vec2::from_angle(-(k as f32) * std::f32::consts::TAU / 64.0) * 0.957;
        let corners = [Vec2::ZERO, on(k * 2), on(k * 2 + 1), on(k * 2 + 2)];
        s.quad(corners.map(|p| vec3(p.x * r, 0.01, p.y * r)), corners.map(|p| (p + Vec2::ONE) / 2.0));
    }
    put(&mut commands, s, lights.material(Some(circle), Some((circle_glow, 2.2)), Kind::Lit));
    let mut s = Shape::default();
    for turn in 0..4 {
        let edge = if turn % 2 == 0 { HALF.y } else { HALF.x };
        let q = Quat::from_rotation_y(turn as f32 * std::f32::consts::FRAC_PI_2);
        let (near, far, w) = (edge - 1.6, edge + LONG - 0.2, 0.95);
        let to = (far - near) / 5.4;
        s.quad([vec3(-w, 0.012, near), vec3(-w, 0.012, far), vec3(w, 0.012, far), vec3(w, 0.012, near)].map(|p| q * p), [Vec2::ZERO, vec2(to, 0.0), vec2(to, 1.0), Vec2::Y]);
    }
    put(&mut commands, s.split(0.6), lit(&carpet));
    put(&mut commands, heavens(), Painted { paint: lights.paint(Vec3::ONE, Kind::Sky), ..lights.material(Some(sky), None, Kind::Sky) });

    // The tavern: timber walls, posts, a steep red roof, and light in the windows.
    let (at, half) = (vec3(HOUSE.0.x, 0.0, HOUSE.0.y), HOUSE.1);
    let house = Transform::from_translation(at);
    let high = 2.5;
    let mut s = Shape::default();
    s.block(vec3(0.0, high / 2.0, 0.0), vec3(half.x, high / 2.0, half.y), 2.6);
    let mut s = s.split(0.6);
    s.dye(Color::WHITE);
    timber.add(s.moved(house));
    // A foot of stone, a chimney, and a step before the door.
    let mut s = Shape::default();
    s.block(vec3(0.0, 0.24, 0.0), vec3(half.x + 0.10, 0.24, half.y + 0.10), 5.0);
    s.block(vec3(-1.25, 3.2, -0.55), vec3(0.30, 1.5, 0.30), 5.0);
    s.block(vec3(-1.25, 4.74, -0.55), vec3(0.38, 0.09, 0.38), 5.0);
    s.block(vec3(0.0, 0.07, half.y + 0.42), vec3(0.75, 0.07, 0.32), 5.0);
    s.dye(rock_dye);
    rock.add(s.moved(house));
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
    s.dye(dark_dye);
    timber.add(s.moved(house));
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
    s.dye(tile_dye);
    timber.add(s.moved(house));
    let mut s = Shape::default();
    s.block(vec3(0.0, ridge + 0.07, 0.0), vec3(over.x + 0.04, 0.08, 0.10), 1.6);
    for side in [-1.0, 1.0] {
        for x in [-1.0, 1.0] {
            let long = over.y.hypot(ridge - high + 0.12) / 2.0;
            s.turned(vec3(x * (over.x + 0.02), (ridge + high - 0.12) / 2.0, side * over.y / 2.0), vec3(0.05, 0.09, long + 0.06), 1.6, Quat::from_rotation_x(side * slope));
        }
    }
    s.dye(dark_dye);
    timber.add(s.moved(house));
    let mut s = Shape::default();
    for x in [-1.0, 1.0] {
        let (e, top) = (x * half.x, vec3(x * half.x, ridge - 0.12, 0.0));
        let (a, b) = (vec3(e, high, half.y * x), vec3(e, high, -half.y * x));
        s.quad([a, b, top, top], [Vec2::Y, Vec2::ONE, vec2(0.5, 0.0), vec2(0.5, 0.0)]);
    }
    s.dye(Color::WHITE);
    timber.add(s.moved(house));
    let mut s = Shape::default();
    for x in [-1.25, 1.25] {
        for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let m = vec3(x + i * 0.17, 1.4 + j * 0.2, half.y + 0.02);
            let (w, h) = (Vec3::X * 0.14, Vec3::Y * 0.17);
            s.quad([m - w - h, m + w - h, m + w + h, m - w + h], [Vec2::Y, Vec2::ONE, Vec2::X, Vec2::ZERO]);
        }
    }
    let window = vec3(1.9, 0.85, 0.22);
    s.shine(window);
    plain.add(s.moved(house));
    let lantern = at + vec3(0.0, 2.32, half.y + 0.35);
    plain.solid(Cuboid::new(0.16, 0.24, 0.16), Transform::from_translation(lantern));
    plain.shine(window);
    commands.spawn(halo(lantern, 1.3));

    for (p, r, turn) in CRATES {
        let place = Transform::from_xyz(p.x, 0.0, p.y).with_rotation(Quat::from_rotation_y(turn));
        let mut s = Shape::default();
        s.block(vec3(0.0, r, 0.0), Vec3::splat(r), 1.1);
        s.dye(Color::WHITE);
        // Battens round its edges.
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            s.block(vec3(x * r, r, z * r), vec3(0.035, r + 0.01, 0.035), 1.1);
        }
        for y in [0.04, r * 2.0 - 0.03] {
            for q in 0..4 {
                let turn = Quat::from_rotation_y(q as f32 * std::f32::consts::FRAC_PI_2);
                s.turned(turn * vec3(0.0, 0.0, r) + Vec3::Y * y, vec3(r, 0.035, 0.03), 1.1, turn);
            }
        }
        s.dye(dark_dye);
        timber.add(s.moved(place));
    }
    for p in BARRELS {
        let put = |high: f32| Transform::from_xyz(p.x, high, p.y);
        timber.solid(Cylinder::new(0.30, 0.86).mesh().resolution(14), put(0.43));
        timber.solid(Cylinder::new(0.345, 0.30).mesh().resolution(14), put(0.43));
        for y in [0.24, 0.62] {
            plain.solid(Cylinder::new(0.355, 0.05).mesh().resolution(14), put(y));
        }
    }
    timber.dye(Color::WHITE);
    plain.dye(IRON);

    // Braziers.
    plain.add(fires(&mut commands, &BRAZIERS));

    // Two standing rings: the deep gate, awake, and the sealed one.
    for (p, awake) in GATES {
        let c = if awake { GATE_LIGHT } else { GATE_SEALED };
        let facing = Quat::from_rotation_y((-p.x).atan2(-p.y));
        let mid = vec3(p.x, 1.55, p.y);
        let mut s = Shape::default();
        s.block(vec3(0.0, 0.12, 0.0), vec3(1.5, 0.12, 0.55), REPEAT);
        s.block(vec3(0.0, 0.30, 0.0), vec3(0.9, 0.08, 0.36), REPEAT);
        s.dye(rock_dye);
        rock.add(s.moved(Transform::from_xyz(p.x, 0.0, p.y).with_rotation(facing)));
        // Cut stones in a ring, every other one standing proud, with light in the joints between them.
        let mut s = Shape::default();
        const STONES: usize = 18;
        for k in 0..STONES {
            let a = (k as f32 + 0.5) * std::f32::consts::TAU / STONES as f32;
            let turn = Quat::from_rotation_z(a);
            let big = if k % 3 == 0 { 0.06 } else { 0.0 };
            s.turned(turn * Vec3::X * (1.32 + big * 0.5), vec3(0.19 + big, 0.205, 0.20 + big), REPEAT * 0.4, turn);
        }
        s.dye(rock_dye);
        rock.add(s.moved(Transform::from_translation(mid).with_rotation(facing)));
        plain.solid(Torus::new(1.22, 1.38).mesh().major_resolution(32).minor_resolution(6), Transform::from_translation(mid).with_rotation(facing * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
        plain.shine(c.to_linear().to_vec3() * if awake { 3.0 } else { 0.8 });
        let hue = if awake { Hue::Violet } else { Hue::Red };
        for (piece, power, wide, spin) in [(Piece::Glow, 0.55, 2.7, 0.0), (Piece::Rune, if awake { 0.8 } else { 0.3 }, 2.3, if awake { 0.35 } else { 0.0 })] {
            commands.spawn((Look::new(piece, hue, power), Transform::from_translation(mid + facing * Vec3::Z * 0.03).with_rotation(facing).with_scale(Vec3::splat(wide)), Spin(spin)));
        }
    }
    put(&mut commands, rock, lit(&stone));
    put(&mut commands, timber, lit(&planks));
    put(&mut commands, plain, lights.material(None, None, Kind::Lit));
    for k in 0..5 {
        let from = vec3(HOUSE.0.x, 0.0, HOUSE.0.y) + vec3(-1.25, 4.9, -0.55);
        commands.spawn((Look::new(Piece::Smoke, Hue::Dust, 0.8), Transform::from_translation(from), Wisp { from, salt: k as f32 * 0.2, high: 2.6, size: -1.5 }));
    }
}

/// Three shots placed by hand. To add one, add another of these. Everywhere else the camera
/// stands off at one fixed distance.
pub fn shots() -> Vec<FixedCameraZone> {
    if gate::level().is_some() {
        // A level is seen whole from beyond its south edge, wherever anybody is on it.
        return vec![FixedCameraZone {
            bounds: Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(26.0)),
            position: vec3(0.0, 10.8, 17.0),
            rail: None,
            look_offset: vec3(0.0, 0.8, 0.0),
            rest: vec3(0.0, 0.2, -1.4),
            turn: 24.0,
            fov: 45.0,
            priority: 0,
        }];
    }
    vec![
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
    mut tongues: Query<(&Tongue, &mut Transform, &mut Look), (Without<Camera3d>, Without<Halo>, Without<Spin>)>,
    mut wisps: Query<(&Wisp, &mut Transform), (Without<Camera3d>, Without<Halo>, Without<Spin>, Without<Tongue>)>,
    mut halos: Query<&mut Transform, (With<Halo>, Without<Camera3d>, Without<Spin>)>,
    mut spins: Query<(&Spin, &mut Transform), Without<Camera3d>>,
    mut walls: Query<&mut Visibility, With<Near>>,
) {
    let t = time.elapsed_secs();
    // Fire stands upright and only turns to face the camera.
    let ahead = camera.rotation * Vec3::Z;
    let upright = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
    for (tongue, mut place, mut look) in &mut tongues {
        look.burn((t * tongue.2 + tongue.0) as usize);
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
        seen.set_if_neq(if outside { Visibility::Hidden } else { Visibility::Inherited });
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
        // Cut up small it is as large as it was, and every piece still faces the same way.
        let area = |s: &Shape| s.faces.chunks(3).map(|f| {
            let [a, b, c] = [s.at[f[0] as usize], s.at[f[1] as usize], s.at[f[2] as usize]];
            let way = (b - a).cross(c - a);
            assert!(way.length() < 1e-6 || way.dot(s.out[f[0] as usize]) > 0.0);
            way.length() / 2.0
        }).sum::<f32>();
        s.dye(Color::BLACK);
        let whole = area(&s);
        let s = s.split(0.3);
        assert!((area(&s) - whole).abs() < 0.001 && s.dyes == vec![(s.at.len(), Vec3::ZERO, false)]);
        // At the very top and bottom its pieces come to a point and face no way at all.
        assert!(heavens().at.iter().zip(&heavens().out).filter(|(p, _)| p.y.abs() < 80.0).all(|(p, n)| p.dot(*n) < 0.0));
    }

    #[test]
    fn the_town_is_lit_by_its_fires_and_shaded_by_its_tavern() {
        let (l, g) = (lights(), Town::default().ground);
        let floor = |x: f32, z: f32| {
            let at = vec3(x, 0.0, z);
            l.on(at, Vec3::Y, moonlit(at, l.moon_from), open(at, Vec3::Y, &g))
        };
        // Red by a fire, and only there.
        let (near, open_floor) = (floor(-7.6, 2.6), floor(0.0, 1.0));
        assert!(near.x > open_floor.x * 1.3 && near.w > 0.2 && open_floor.w < 0.05, "{near} {open_floor}");
        // Behind the tavern the moon does not come, nor inside it.
        assert!(moonlit(vec3(6.5, 0.0, -7.3), l.moon_from) < 0.5 && moonlit(vec3(0.0, 0.0, 0.0), l.moon_from) == 1.0);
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
