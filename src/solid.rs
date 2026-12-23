//! Heroes, monsters and townsfolk as solid models. Each is read from a GLB file whose parts have
//! names; the parts are hung on joints, posed afresh every frame, turned to where the figure
//! faces, and drawn corner by corner with real depth, so that limbs pass in front of and behind
//! the body and figures in front of and behind each other.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::art::Batch;
use crate::blows::Blow;
use crate::gait::Pose;
use crate::glb::{add, dot, sub, Corner, Glb, Piece, Place, V};
use crate::look::{Look, Part as Dyed};
use crate::rig::ease;

// Joints.
const BODY: usize = 0;
const CHEST: usize = 1;
const HEAD: usize = 2;
const ARM: [usize; 2] = [3, 4];
const FORE: [usize; 2] = [5, 6];
const HELD: [usize; 2] = [7, 8];
const LEG: [usize; 2] = [9, 10];
const SHIN: [usize; 2] = [11, 12];
const CAPE: usize = 13;
const SKIRT: usize = 14;
const TAIL: usize = 15;
/// The eight legs of a spider: the four on the left, then those on the right.
const CRAWL: usize = 16;
const JOINTS: usize = 24;

/// How far the camera looks down on a figure.
const TIP: f32 = 0.60;
/// How much deeper into the picture one pixel down the floor is, in the same terms.
const FLOOR: f32 = 1.462;
const UPRIGHT: f32 = 0.684;
/// Everything in view fits between -1 and 1.
const REACH: f32 = 4000.0;

/// How near something standing at `foot` is, `y` down the screen: bigger is nearer.
pub fn nearness(foot: f32, y: f32) -> f32 {
    ((foot * FLOOR + (foot - y) * UPRIGHT) / REACH).clamp(-0.97, 0.97)
}
/// For what lies on the floor, under everyone.
pub const UNDER: f32 = -0.99;

/// How a figure fights.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fight {
    Strike,
    Cast,
    Shoot,
    Bite,
}

struct Part {
    joint: usize,
    /// Corners that touch share a point: its number, the way the surface faces there, and its place
    /// on the painting.
    corners: Vec<(u16, V, Vec2)>,
    points: Vec<V>,
    /// The faces by their points alone, for the shadow.
    outline: Vec<[u16; 3]>,
    faces: Vec<[u16; 3]>,
    color: [f32; 3],
    metal: f32,
    glow: f32,
    painted: bool,
    dye: Option<Dyed>,
    worn: Worn,
}

/// When a part is seen. Numbers are options of the look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Worn {
    Always,
    Cape(usize),
    Shoulders(usize),
    Head(usize),
    /// Hair under a hood, seen only when nothing covers the head.
    Bald,
    Detail,
    /// Small extras of the shoulders and of the headgear a class comes with.
    Spikes,
    Crest,
    /// The light about a charmed weapon.
    Charm,
}

impl Worn {
    fn of(name: &str) -> Self {
        let has = |w: &str| name.contains(w);
        let alt = if has("_alt") { 2 } else { 0 };
        if has("custom_weapon_glow") {
            Self::Charm
        } else if has("custom_cape") {
            Self::Cape(alt)
        } else if has("detail_cape") {
            Self::Cape(0)
        } else if has("custom_shoulder") {
            Self::Shoulders(alt)
        } else if has("custom_halo") {
            Self::Head(9)
        } else if has("custom_headgear") {
            Self::Head(if alt > 0 { 10 } else { 0 })
        } else if has("detail_pauldron") || has("detail_shoulder_spike") {
            Self::Spikes
        } else if has("detail_helm") || has("detail_hood") {
            Self::Crest
        } else if has("detail_") {
            Self::Detail
        } else {
            Self::Always
        }
    }
    fn seen(self, look: &Look) -> bool {
        let is = |part, i| look.get(part) == i;
        let full = is(Dyed::Detail, 0);
        match self {
            Self::Always => true,
            Self::Cape(i) => is(Dyed::Cape, i),
            Self::Shoulders(i) => is(Dyed::Shoulders, i),
            Self::Head(i) => is(Dyed::Head, i),
            Self::Bald => matches!(look.get(Dyed::Head), 1 | 4 | 8 | 9 | 10),
            Self::Detail => full,
            Self::Spikes => full && is(Dyed::Shoulders, 0),
            Self::Crest => is(Dyed::Head, 0),
            Self::Charm => !is(Dyed::Weapon, 0),
        }
    }
}

pub struct Solid {
    parts: Vec<Part>,
    pivot: [V; JOINTS],
    high: f32,
    hip: f32,
    fight: Fight,
    /// The far end of what each hand holds.
    tip: [Option<V>; 2],
    texture: Option<Texture2D>,
}

/// How one is to be drawn.
#[derive(Clone, Copy)]
pub struct Showing {
    pub feet: Vec2,
    /// Screen pixels to the figure's whole height, across and up.
    pub size: Vec2,
    pub tint: Color,
    pub flash: f32,
    pub look: Look,
    /// The class's own colour, for a weapon charmed with it.
    pub own: Color,
    /// Moves it away from the viewer, for ghosts of where it was.
    pub behind: f32,
}

/// The joint a part belongs to, from its name, or nothing for one that has to be worked out.
fn joint(name: &str) -> Option<usize> {
    let n = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    let side = usize::from(!(n.contains("_l_") || n.ends_with("_l")));
    // A spider's legs are numbered.
    if let Some(rest) = ["leg_upper_", "leg_lower_", "leg_tip_"].iter().find_map(|p| n.strip_prefix(p)) {
        if let Some((_, i)) = rest.split_once('_') {
            return i.parse::<usize>().ok().map(|i| CRAWL + side * 4 + i.min(3));
        }
    }
    if n.starts_with("detail_") && !has(&["cape", "tatter", "skirt", "robe", "mantle", "chest", "belt", "beard", "hair", "horn", "plume", "brim", "tabard", "apron", "shield"]) {
        return None;
    }
    Some(if n.starts_with("weapon_l") || n.starts_with("prop_l") || (n.starts_with("detail_shield") && !n.contains("_r")) {
        HELD[0]
    } else if n.starts_with("weapon_r") || n.starts_with("prop_r") {
        HELD[1]
    } else if has(&["leg_upper", "leg_l", "leg_r"]) && !n.contains("lower") {
        LEG[side]
    } else if has(&["leg_lower", "boot", "shin"]) {
        SHIN[side]
    } else if has(&["arm_lower", "hand_", "forearm"]) && !n.starts_with("detail_") {
        FORE[side]
    } else if has(&["arm_upper", "shoulder", "arm_l", "arm_r"]) && !n.starts_with("detail_") {
        ARM[side]
    } else if has(&["cape", "ponytail", "tatter"]) {
        CAPE
    } else if has(&["mantle", "chest", "tabard", "apron"]) {
        CHEST
    } else if has(&["skirt", "robe"]) {
        SKIRT
    } else if n.contains("belt") || n == "hips" {
        BODY
    } else if has(&["tail"]) {
        TAIL
    } else if has(&["head", "hat_", "halo", "hood", "helm", "hair", "beard", "eye", "horn", "ear_", "jaw", "tooth", "muzzle", "goggle", "neck", "plume", "brim", "fang", "pedipalp"]) {
        HEAD
    } else if n.contains("orb") {
        return None;
    } else {
        CHEST
    })
}

#[derive(Clone, Copy)]
struct Span {
    low: V,
    high: V,
}

impl Span {
    const NONE: Self = Self { low: [f32::MAX; 3], high: [f32::MIN; 3] };
    fn hold(&mut self, p: V) {
        for (i, p) in p.into_iter().enumerate() {
            self.low[i] = self.low[i].min(p);
            self.high[i] = self.high[i].max(p);
        }
    }
    fn real(&self) -> bool {
        self.low[0] <= self.high[0]
    }
    fn mid(&self) -> V {
        std::array::from_fn(|i| (self.low[i] + self.high[i]) / 2.0)
    }
    /// The middle of the top.
    fn top(&self) -> V {
        let m = self.mid();
        [m[0], self.high[1], m[2]]
    }
    fn gap(&self, p: V) -> f32 {
        let d: V = std::array::from_fn(|i| (self.low[i] - p[i]).max(p[i] - self.high[i]).max(0.0));
        dot(d, d).sqrt()
    }
}

/// Makes the headgear a hero can choose: plain shapes about the head, in the manner of the rest.
fn hats(pieces: &mut Vec<Piece>) {
    let mut head = Span::NONE;
    pieces.iter().filter(|p| p.name == "head").flat_map(|p| &p.corners).for_each(|c| head.hold(c.at));
    if !head.real() {
        return;
    }
    let mid = head.mid();
    let look = |material: &str, usual: [f32; 3]| pieces.iter().find(|p| p.material == material).map_or((usual, 0.0), |p| (p.color, p.metal));
    let (metal, trim, bone) = (look("MAT_Metal", [0.56, 0.58, 0.64]), look("MAT_Accent", [0.80, 0.62, 0.24]), ([0.85, 0.80, 0.68], 0.0));
    let (cloth, leather, hair) = (look("MAT_Primary", [0.35, 0.22, 0.16]), look("MAT_Leather", [0.36, 0.22, 0.13]), look("MAT_Hair", [0.30, 0.20, 0.13]));
    let combed = pieces.iter().any(|p| p.material == "MAT_Hair");
    let mut out = Vec::new();
    let mut add = |kind: &str, material: &str, (color, metal): ([f32; 3], f32), from: V, to: V, radii: (f32, f32), flat: f32| {
        let (corners, faces) = taper(add(mid, from), add(mid, to), radii, flat);
        out.push(Piece { name: format!("hat_{kind}"), material: material.to_owned(), corners, faces, color, metal, glow: 0.0, painted: false });
    };
    const M: &str = "MAT_Metal";
    const T: &str = "MAT_Accent";
    const B: &str = "MAT_Bone";
    const L: &str = "MAT_Leather";
    const C: &str = "MAT_Primary";
    let mut dome = |kind: &str, material: &str, c, r: f32, low: f32, z: f32| {
        for (a, b, ra, rb) in [(low, 0.13, 1.0, 0.94), (0.13, 0.21, 0.94, 0.62), (0.21, 0.255, 0.62, 0.12)] {
            add(kind, material, c, [0.0, a, z], [0.0, b, z], (r * ra, r * rb), 1.0);
        }
    };
    dome("2", M, metal, 0.215, 0.02, -0.01);
    dome("3", M, metal, 0.215, 0.02, -0.01);
    dome("5", B, bone, 0.225, 0.0, -0.01);
    dome("6", C, cloth, 0.250, -0.12, -0.085);
    if !combed {
        dome("hair", "MAT_Hair", hair, 0.198, 0.02, -0.03);
    }
    for kind in ["2", "3"] {
        add(kind, T, trim, [0.0, 0.0, -0.01], [0.0, 0.045, -0.01], (0.225, 0.225), 1.0);
        add(kind, T, trim, [0.0, 0.05, 0.205], [0.0, -0.08, 0.215], (0.026, 0.016), 0.6);
    }
    for s in [-1.0f32, 1.0] {
        // Horns.
        add("2", B, bone, [s * 0.18, 0.10, 0.0], [s * 0.35, 0.15, 0.02], (0.062, 0.050), 1.0);
        add("2", B, bone, [s * 0.34, 0.14, 0.02], [s * 0.42, 0.36, 0.05], (0.050, 0.006), 1.0);
        // Wings, three feathers each.
        for i in 0..3u8 {
            let k = f32::from(i);
            add("3", T, trim, [s * 0.20, 0.09 - 0.02 * k, -0.01 - 0.02 * k], [s * (0.25 + 0.03 * k), 0.43 - 0.10 * k, -0.12 - 0.07 * k], (0.062, 0.010), 0.30);
        }
        // Eyes and cheeks of a skull worn over the brow.
        add("5", "MAT_Dark", ([0.10, 0.08, 0.10], 0.0), [s * 0.075, 0.10, 0.17], [s * 0.080, 0.10, 0.216], (0.046, 0.050), 1.0);
        add("5", B, bone, [s * 0.17, 0.02, 0.10], [s * 0.13, -0.12, 0.13], (0.045, 0.020), 0.6);
        add("5", B, bone, [s * 0.03, 0.01, 0.205], [s * 0.03, -0.045, 0.200], (0.018, 0.010), 0.8);
        // Antlers.
        add("8", B, bone, [s * 0.12, 0.17, 0.0], [s * 0.26, 0.38, -0.04], (0.034, 0.026), 1.0);
        add("8", B, bone, [s * 0.26, 0.37, -0.04], [s * 0.22, 0.64, -0.02], (0.026, 0.005), 1.0);
        add("8", B, bone, [s * 0.20, 0.29, -0.02], [s * 0.36, 0.40, 0.08], (0.022, 0.005), 1.0);
        add("8", B, bone, [s * 0.25, 0.45, -0.03], [s * 0.40, 0.58, 0.02], (0.020, 0.005), 1.0);
    }
    // A crown of six points.
    add("4", T, trim, [0.0, 0.10, -0.01], [0.0, 0.18, -0.01], (0.208, 0.218), 1.0);
    for i in 0..6u8 {
        let (s, c) = (f32::from(i) * TAU / 6.0).sin_cos();
        add("4", T, trim, [s * 0.200, 0.17, c * 0.200 - 0.01], [s * 0.215, 0.31, c * 0.215 - 0.01], (0.045, 0.004), 1.0);
    }
    // A hood falls to a point behind, over a cowl.
    add("6", C, cloth, [0.0, 0.14, -0.13], [0.0, 0.10, -0.40], (0.15, 0.02), 1.0);
    add("6", C, cloth, [0.0, -0.30, -0.03], [0.0, -0.12, -0.05], (0.33, 0.21), 1.0);
    // A hat with a wide brim and a band.
    add("7", C, cloth, [0.0, 0.085, 0.0], [0.0, 0.110, 0.0], (0.43, 0.40), 1.0);
    add("7", T, trim, [0.0, 0.110, 0.0], [0.0, 0.155, 0.0], (0.212, 0.206), 1.0);
    add("7", C, cloth, [0.0, 0.155, 0.0], [0.0, 0.36, -0.02], (0.200, 0.120), 1.0);
    add("8", L, leather, [0.0, 0.10, -0.01], [0.0, 0.15, -0.01], (0.206, 0.206), 1.0);
    pieces.extend(out);
}

/// A round thing that narrows from one end to the other, `flat` as deep as it is wide.
fn taper(from: V, to: V, (wide, thin): (f32, f32), flat: f32) -> (Vec<Corner>, Vec<[u16; 3]>) {
    const SIDES: u16 = 9;
    let unit = |v: V| {
        let l = dot(v, v).sqrt().max(1e-6);
        v.map(|c| c / l)
    };
    let cross = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let along = unit(sub(to, from));
    let u = unit(if along[1].abs() > 0.95 { [1.0, 0.0, 0.0] } else { cross(along, [0.0, 1.0, 0.0]) });
    let v = cross(along, u);
    let spot = |i: u16, at: V, r: f32| {
        let (s, c) = (f32::from(i % SIDES) * TAU / f32::from(SIDES)).sin_cos();
        add(at, std::array::from_fn(|k| (u[k] * c * flat + v[k] * s) * r))
    };
    let (mut corners, mut faces) = (Vec::new(), Vec::new());
    let middle = std::array::from_fn(|k| (from[k] + to[k]) / 2.0);
    let mut face = |mut p: [V; 3]| {
        let mut n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        if dot(n, n) < 1e-14 {
            return;
        }
        if dot(n, sub(p[0], middle)) < 0.0 {
            p.swap(1, 2);
            n = n.map(|c| -c);
        }
        let first = corners.len() as u16;
        corners.extend(p.map(|at| Corner { at, normal: unit(n), uv: Vec2::ZERO }));
        faces.push([first, first + 1, first + 2]);
    };
    for i in 0..SIDES {
        let (a, b, c, d) = (spot(i, from, wide), spot(i + 1, from, wide), spot(i + 1, to, thin), spot(i, to, thin));
        face([a, b, c]);
        face([a, c, d]);
        face([from, a, b]);
        face([to, c, d]);
    }
    (corners, faces)
}

/// The way from the nearest point in the middle of a long thing to `to`.
fn nearest_along(corners: &[Corner], to: V) -> V {
    let mut s = Span::NONE;
    corners.iter().for_each(|c| s.hold(c.at));
    let long = (0..3).max_by(|a, b| (s.high[*a] - s.low[*a]).total_cmp(&(s.high[*b] - s.low[*b]))).unwrap_or(1);
    let half = s.mid()[long];
    let end = |upper: bool| {
        let mut e = Span::NONE;
        corners.iter().filter(|c| (c.at[long] > half) == upper).for_each(|c| e.hold(c.at));
        e.mid()
    };
    let (a, b) = (end(false), end(true));
    let way = sub(b, a);
    let t = (dot(sub(to, a), way) / dot(way, way).max(1e-9)).clamp(0.12, 0.88);
    sub(to, add(a, way.map(|w| w * t)))
}

impl Solid {
    pub fn new(bytes: &[u8], fight: Fight) -> Self {
        let mut glb = Glb::read(bytes).expect("a model is damaged");
        // Parts that are only shown when chosen are named so. They belong to heroes.
        let hero = glb.pieces.iter().any(|p| p.name.starts_with("custom_weapon_glow"));
        // The left hand of a figure facing the viewer is on the viewer's right. Some packs have it
        // the other way round.
        let left: f32 = glb.pieces.iter().filter(|p| joint(&p.name).is_some_and(|j| j == LEG[0] || j == ARM[0] || (CRAWL..CRAWL + 4).contains(&j)))
            .flat_map(|p| &p.corners).map(|c| c.at[0]).sum();
        if left < 0.0 {
            for c in glb.pieces.iter_mut().flat_map(|p| &mut p.corners) {
                c.at[0] = -c.at[0];
                c.normal[0] = -c.normal[0];
            }
            for p in &mut glb.pieces {
                p.faces.iter_mut().for_each(|f| f.swap(1, 2));
            }
        }
        if hero {
            hats(&mut glb.pieces);
        }
        // Where the parts with plain names are.
        let mut span = [Span::NONE; JOINTS];
        let mut hands = [Span::NONE; 2];
        let mut whole = Span::NONE;
        let known: Vec<Option<usize>> = glb.pieces.iter().map(|p| joint(&p.name)).collect();
        for (p, j) in glb.pieces.iter().zip(&known) {
            let Some(j) = j.filter(|_| !p.name.contains("_alt")) else { continue };
            for c in &p.corners {
                span[j].hold(c.at);
                whole.hold(c.at);
                if p.name.to_ascii_lowercase().starts_with("hand") {
                    hands[usize::from(j == FORE[1])].hold(c.at);
                }
            }
        }
        let hip = if span[LEG[0]].real() { span[LEG[0]].high[1] } else { whole.mid()[1] };
        let mut pivot = [[0.0, hip, 0.0]; JOINTS];
        for (i, s) in span.iter().enumerate().filter(|(_, s)| s.real()) {
            let top = s.top();
            pivot[i] = match i {
                BODY | CHEST | SKIRT => [0.0, hip, 0.0],
                HEAD => [top[0], s.low[1], s.mid()[2] * 0.5],
                TAIL => [top[0], s.mid()[1], s.high[2]],
                // A sleeve or plate widens the shoulder, but the joint is nearer the body.
                _ if ARM.contains(&i) => [top[0] * 0.90, top[1] - (top[1] - s.low[1]) * 0.18, top[2]],
                _ if i >= CRAWL => {
                    let m = s.mid();
                    let inner = if m[0] > 0.0 { s.low[0] } else { s.high[0] };
                    [inner, whole.mid()[1], m[2]]
                }
                _ => top,
            };
        }
        for s in 0..2 {
            let grip = if hands[s].real() { hands[s].mid() } else { let f = span[FORE[s]]; if f.real() { [f.mid()[0], f.low[1] + 0.05, f.mid()[2]] } else { pivot[ARM[s]] } };
            pivot[HELD[s]] = grip;
        }
        // Whatever is held is moved into the hand by its handle.
        for s in 0..2 {
            let Some(grip) = glb.pieces.iter().zip(&known).filter(|(_, j)| **j == Some(HELD[s])).map(|(p, _)| p)
                .find(|p| ["handle", "pole", "grip", "cane", "club", "stock", "gauntlet"].iter().any(|w| p.name.contains(w))) else { continue };
            let by = nearest_along(&grip.corners, pivot[HELD[s]]);
            for (p, _) in glb.pieces.iter_mut().zip(&known).filter(|(_, j)| **j == Some(HELD[s])) {
                p.corners.iter_mut().for_each(|c| c.at = add(c.at, by));
            }
        }
        let mut parts: Vec<(Part, Vec<Corner>)> = Vec::new();
        for (p, j) in glb.pieces.into_iter().zip(known) {
            // Small extras hang on whatever they touch.
            let j = j.unwrap_or_else(|| {
                let mut s = Span::NONE;
                p.corners.iter().for_each(|c| s.hold(c.at));
                let near = |i: &usize| span[*i].gap(s.mid());
                (0..JOINTS).filter(|i| span[*i].real() && ![SKIRT, CAPE, CHEST].contains(i)).min_by(|a, b| near(a).total_cmp(&near(b)))
                    .filter(|i| near(i) < 0.12 || near(i) < span[CHEST].gap(s.mid())).unwrap_or(CHEST)
            });
            let dye = match p.material.as_str() {
                "MAT_Primary" => Some(Dyed::Outfit),
                "MAT_Secondary" => Some(Dyed::Lining),
                "MAT_Leather" => Some(Dyed::Leather),
                "MAT_Metal" => Some(Dyed::Metal),
                "MAT_Accent" => Some(Dyed::Trim),
                "MAT_Skin" => Some(Dyed::Skin),
                "MAT_Hair" => Some(Dyed::Hair),
                "MAT_Glow" => Some(Dyed::Magic),
                _ => None,
            };
            let worn = Worn::of(&p.name);
            let worn = if let Some(i) = p.name.strip_prefix("hat_") { i.parse().map_or(Worn::Bald, Worn::Head) } else { worn };
            // Parts of one surface on one joint are drawn as one.
            let same = parts.iter_mut().find(|(q, _)| q.joint == j && q.worn == worn && q.dye == dye && q.painted == p.painted && q.color == p.color && q.metal == p.metal && q.glow == p.glow);
            match same {
                Some((q, c)) if c.len() + p.corners.len() < 60000 => {
                    let base = c.len() as u16;
                    c.extend(p.corners);
                    q.faces.extend(p.faces.iter().map(|f| f.map(|i| i + base)));
                }
                _ => parts.push((Part { joint: j, corners: Vec::new(), points: Vec::new(), outline: Vec::new(), faces: p.faces, color: p.color, metal: p.metal, glow: p.glow, painted: p.painted, dye, worn }, p.corners)),
            }
        }
        let parts: Vec<Part> = parts.into_iter().map(|(mut p, corners)| {
            let mut seen = std::collections::HashMap::new();
            for c in corners {
                // To a tenth of a millimetre or so.
                let key = c.at.map(|v| (v * 8192.0).round() as i32);
                let i = *seen.entry(key).or_insert_with(|| {
                    p.points.push(c.at);
                    p.points.len() as u16 - 1
                });
                p.corners.push((i, c.normal, c.uv));
            }
            p.outline = p.faces.iter().map(|f| f.map(|i| p.corners[i as usize].0)).filter(|[a, b, c]| a != b && b != c && a != c).collect();
            p
        }).collect();
        let tip = [0, 1].map(|s| {
            let from = pivot[HELD[s]];
            let far = |c: V| dot(sub(c, from), sub(c, from));
            parts.iter().filter(|p| p.joint == HELD[s] && p.worn != Worn::Charm).flat_map(|p| &p.points).copied().max_by(|a, b| far(*a).total_cmp(&far(*b)))
        });
        let texture = glb.painting.map(|b| {
            let i = crate::art::picture(&b);
            let t = Texture2D::from_rgba8(i.width, i.height, &i.bytes);
            t.set_filter(FilterMode::Linear);
            t
        });
        let high = if span[LEG[0]].real() { glb.high.unwrap_or(whole.high[1]) } else { whole.high[1] };
        Self { parts, pivot, high, hip, fight, tip, texture }
    }

    /// Whether any of it is dyed with the colour chosen for this part.
    pub fn wears(&self, part: Dyed, look: &Look) -> bool {
        self.parts.iter().any(|p| p.dye == Some(part) && p.worn.seen(look))
    }

    /// Where every joint has turned to.
    fn pose(&self, pose: &Pose) -> [Place; JOINTS] {
        let mut turn = [[0.0f32; 3]; JOINTS];
        let awake = 1.0 - ease(pose.fallen * 3.0);
        let run = pose.run.clamp(0.0, 1.0) * awake;
        let (rest, t, w) = ((1.0 - run) * awake, pose.time, pose.walk);
        let mut lift = 0.0;
        // Turning about x by a negative angle carries a hanging limb forwards.
        let mut root = [0.0f32; 3];

        // Breathing, and weight shifting from foot to foot.
        turn[CHEST][0] += 0.022 * rest * (t * 1.9).sin();
        turn[CHEST][1] += 0.035 * rest * (t * 0.7).sin();
        turn[HEAD][1] += 0.09 * rest * (t * 0.45).sin();
        for (s, k) in [(0, 1.0), (1, -1.0)] {
            turn[ARM[s]][0] -= 0.10 + 0.03 * rest * (t * 1.9 + k).sin();
            turn[ARM[s]][2] += k * 0.05;
            turn[FORE[s]][0] -= 0.28;
        }

        // A walk and a run are different movements, and one turns into the other: a walk keeps a
        // foot down, stands tall and swings the arms low; a run leans in, kicks the heels up,
        // pumps bent arms and leaves the floor between strides.
        let gallop = ease((run - 0.45) / 0.35);
        let mix = |walking: f32, running: f32| walking + (running - walking) * gallop;
        if run > 0.0 {
            let k = (run * 4.0).min(1.0);
            for (s, phase) in [(0, 0.0), (1, PI)] {
                let a = w + phase;
                let (sin, cos) = a.sin_cos();
                // The leg swings forward while the cosine is up, and carries the weight while it is down.
                turn[LEG[s]][0] -= (sin * mix(0.42, 0.78) + mix(0.0, 0.16)) * k;
                let fold = (a + mix(0.1, 0.55)).cos().max(0.0);
                let load = (-cos).max(0.0) * (a - 0.5).cos().max(0.0);
                turn[SHIN[s]][0] += (0.06 + fold * fold.sqrt() * mix(0.95, 1.85) + load * mix(0.18, 0.55)) * k;
                turn[ARM[s]][0] += (sin * mix(0.30, 0.66) + mix(0.0, 0.10)) * k;
                turn[FORE[s]][0] -= (mix(0.05, 0.70) - mix(0.14, 0.24) * sin) * k;
                turn[ARM[s]][2] += if s == 0 { 0.05 } else { -0.05 } * gallop;
            }
            turn[BODY][1] += mix(0.09, 0.15) * w.sin() * k;
            turn[CHEST][1] -= mix(0.18, 0.40) * w.sin() * k;
            turn[HEAD][1] += mix(0.09, 0.25) * w.sin() * k;
            turn[CHEST][0] += mix(0.05, 0.20) * k;
            turn[BODY][0] += mix(0.0, 0.08) * k;
            turn[HEAD][0] -= mix(0.03, 0.17) * k;
            turn[BODY][2] += mix(0.045, 0.02) * w.cos() * k;
            turn[CHEST][2] -= mix(0.035, 0.015) * w.cos() * k;
            // Off the floor when the legs are furthest apart.
            lift += 0.085 * gallop * w.sin().powi(2);
        }
        // Into a start, back against a stop, and banking round a turn.
        root[0] += 0.22 * pose.surge * awake;
        root[2] -= 0.30 * pose.bank * awake;
        turn[CAPE][0] += 0.05 + 0.27 * run + 0.05 * (t * 2.3).sin() + 0.07 * run * (w * 2.0).sin();
        turn[CAPE][2] += 0.03 * (t * 1.7).sin();
        turn[SKIRT][0] += 0.05 * run * (w * 2.0).sin();
        turn[SKIRT][1] += 0.10 * run * w.sin();
        turn[TAIL][1] += 0.35 * (t * 2.6 + w).sin();
        // A spider's legs go in two groups of four, each foot lifted as it comes forward.
        let crawls = !self.parts.iter().any(|p| p.joint == LEG[0]);
        if crawls {
            for i in 0..8 {
                let (k, side) = ((i % 4) as f32, if i < 4 { 1.0 } else { -1.0 });
                let a = w * 1.4 + if (i % 4 + i / 4) % 2 == 0 { 0.0 } else { PI } + k * 0.25;
                turn[CRAWL + i][1] = -side * a.sin() * 0.30 * run;
                turn[CRAWL + i][2] = side * (a.cos().max(0.0) * 0.26 * run + 0.03 * rest * (t * 2.0 + k).sin());
            }
            lift += 0.02 * run * (w * 2.8).sin();
        }

        if pose.swing > 0.0 && pose.fallen <= 0.0 {
            self.blow(pose, &mut turn, &mut root, &mut lift);
        }

        if pose.dash > 0.0 {
            let k = pose.dash;
            root[0] += 0.55 * k * f32::from(u8::from(pose.tumble <= 0.0));
            for s in 0..2 {
                turn[ARM[s]][0] += 0.7 * k;
            }
            turn[CAPE][0] += 0.5 * k;
        }
        if pose.reel > 0.0 && pose.fallen <= 0.0 {
            let k = pose.reel;
            root[0] -= 0.20 * k;
            turn[HEAD][0] -= 0.28 * k;
            turn[ARM[0]][2] += 0.35 * k;
            turn[ARM[1]][2] -= 0.35 * k;
        }
        // Held things stay upright while the arm that carries them only sways.
        for s in 0..2 {
            let calm = if pose.swing > 0.0 { 0.0 } else { 0.85 };
            turn[HELD[s]][0] -= (turn[ARM[s]][0] + turn[FORE[s]][0]) * calm;
        }
        let mut about = [0.0, 0.0, 0.0];
        if pose.fallen > 0.0 {
            // Over backwards, limbs loose.
            let k = ease(pose.fallen);
            root[0] -= 1.50 * k;
            lift += 0.13 * k;
            about = [0.0, 0.0, 0.0];
            for (s, k2) in [(0, 1.0), (1, -1.0)] {
                turn[ARM[s]][2] += k2 * 0.95 * k;
                turn[ARM[s]][0] += 0.35 * k;
                turn[LEG[s]][2] += k2 * 0.16 * k;
                turn[SHIN[s]][0] += 0.35 * k * if s == 0 { 1.0 } else { 0.3 };
            }
            turn[CAPE][0] = 0.0;
        }
        if pose.tumble > 0.0 {
            // Head over heels, curled up small.
            let k = (pose.tumble * PI).sin().max(0.0).sqrt();
            about = [0.0, self.high * 0.30, 0.0];
            root[0] += TAU * ease(pose.tumble);
            lift -= 0.10 * self.high * k;
            for s in 0..2 {
                turn[LEG[s]][0] -= 1.9 * k;
                turn[SHIN[s]][0] += 2.1 * k;
                turn[ARM[s]][0] -= 1.2 * k;
                turn[FORE[s]][0] -= 1.3 * k;
            }
            turn[CHEST][0] += 0.75 * k;
            turn[HEAD][0] += 0.45 * k;
        }

        let mut out = [Place::HERE; JOINTS];
        let own = |i: usize| Place::turn(turn[i], self.pivot[i]);
        out[BODY] = Place::turn([0.0, pose.yaw, 0.0], [0.0; 3]).then(&Place::turn(root, about)).then(&own(BODY));
        out[CHEST] = out[BODY].then(&own(CHEST));
        out[HEAD] = out[CHEST].then(&own(HEAD));
        out[CAPE] = out[CHEST].then(&own(CAPE));
        out[SKIRT] = out[BODY].then(&own(SKIRT));
        out[TAIL] = out[BODY].then(&own(TAIL));
        for s in 0..2 {
            out[ARM[s]] = out[CHEST].then(&own(ARM[s]));
            out[FORE[s]] = out[ARM[s]].then(&own(FORE[s]));
            out[HELD[s]] = out[FORE[s]].then(&own(HELD[s]));
            out[LEG[s]] = out[BODY].then(&own(LEG[s]));
            out[SHIN[s]] = out[LEG[s]].then(&own(SHIN[s]));
        }
        for i in CRAWL..JOINTS {
            out[i] = out[BODY].then(&own(i));
        }
        // Whatever the legs are doing, the lower foot is on the floor, so nobody floats or sinks.
        if !crawls && pose.fallen <= 0.0 && pose.tumble <= 0.0 {
            let foot = |s: usize| out[SHIN[s]].point([self.pivot[SHIN[s]][0], 0.0, self.pivot[SHIN[s]][2]])[1];
            lift -= foot(0).min(foot(1));
        }
        for joint in &mut out {
            joint.at[1] += lift;
        }
        out
    }

    /// A blow: drawn back, whipped through, carried past and brought home. The game lands it
    /// where the sweep is fastest.
    fn blow(&self, pose: &Pose, turn: &mut [V; JOINTS], root: &mut V, lift: &mut f32) {
        let t = pose.swing;
        let x = ((t - 0.18) / 0.18).clamp(0.0, 1.0);
        let past = ((t - 0.36) / 0.22).clamp(0.0, 1.0);
        let (cock, sweep, home) = (ease(t / 0.18), x * x * (3.0 - 2.0 * x) + 0.09 * (past * PI).sin(), ease((t - 0.66) / 0.34));
        let on = cock * (1.0 - home);
        // From here to there as the blow goes through, and only while it is on.
        let go = |from: f32, to: f32| (from + (to - from) * sweep) * on;
        let punch = (sweep.clamp(0.0, 1.0) * PI).sin().max(0.0) * on;
        // A runner keeps running under the blow; someone standing puts their legs into it.
        let set = 1.0 - (pose.run * 1.5).min(0.92);
        let step = |turn: &mut [V; JOINTS], fore: usize, deep: f32| {
            let back = 1 - fore;
            turn[LEG[fore]][0] -= go(0.10, 0.62 * deep) * set;
            turn[SHIN[fore]][0] += go(0.18, 0.62 * deep) * set;
            turn[LEG[back]][0] += go(0.08, 0.48 * deep) * set;
            turn[SHIN[back]][0] += go(0.22, 0.14) * set;
        };
        match self.fight {
            Fight::Bite => {
                root[0] += go(-0.30, 0.32);
                *lift += go(0.12, 0.0);
                turn[HEAD][0] += go(-0.35, 0.45);
                for (i, k) in [(0, 1.0), (4, -1.0)] {
                    turn[CRAWL + i][2] += k * go(0.75, -0.10);
                    turn[CRAWL + i + 1][2] += k * go(0.35, 0.0);
                }
            }
            Fight::Cast => match pose.blow {
                // One hand, then the other.
                Blow::Twin => {
                    for (s, k) in [(0, 1.0), (1, -1.0)] {
                        let (from, to) = if s == 0 { (0.4, 1.60) } else { (1.60, 0.6) };
                        turn[ARM[s]][0] -= go(from, to);
                        turn[FORE[s]][0] -= go(1.2, 0.25);
                        turn[ARM[s]][2] -= k * 0.22 * on;
                    }
                    turn[CHEST][1] += go(0.55, -0.55);
                    step(turn, 0, 0.6);
                }
                // Everything gathered overhead and hurled.
                Blow::Great => {
                    for (s, k) in [(0, 1.0), (1, -1.0)] {
                        turn[ARM[s]][0] -= go(2.90, 1.25);
                        turn[FORE[s]][0] -= go(0.90, 0.05);
                        turn[ARM[s]][2] -= k * go(0.30, 0.05);
                    }
                    turn[HELD[1]][0] += go(0.6, 1.0);
                    turn[CHEST][0] += go(-0.42, 0.46);
                    turn[HEAD][0] += go(-0.20, -0.20);
                    *lift += go(0.07, 0.0);
                    step(turn, 0, 1.0);
                }
                // A sweep of the arm that scatters them across.
                Blow::Fan => {
                    turn[ARM[1]][0] -= go(1.35, 1.45);
                    turn[ARM[1]][1] += go(-1.20, 0.95);
                    turn[FORE[1]][0] -= go(0.45, 0.10);
                    turn[ARM[0]][0] += go(-0.30, 0.35);
                    turn[CHEST][1] += go(-0.70, 0.75);
                    turn[HELD[1]][0] += 1.0 * on;
                    step(turn, 0, 0.6);
                }
                // Both hands gather, then push out ahead.
                _ => {
                    turn[ARM[0]][0] -= go(0.5, 1.60);
                    turn[FORE[0]][0] -= go(1.8, 0.05);
                    turn[ARM[1]][0] -= go(0.2, 1.05);
                    turn[FORE[1]][0] -= go(1.3, 0.4);
                    turn[HELD[1]][0] += go(0.9, 0.9);
                    turn[CHEST][0] += go(-0.24, 0.28);
                    turn[CHEST][1] += go(0.45, -0.45);
                    step(turn, 0, 0.7);
                }
            },
            Fight::Shoot => {
                // Brought up, loosed, and kicked back by it.
                let kick = (((t - 0.28) / 0.22).clamp(0.0, 1.0) * PI).sin();
                for (s, k) in [(0, 1.0), (1, -1.0)] {
                    let mine = if pose.blow == Blow::Twin && s == 0 { 0.5 } else { 1.0 };
                    turn[ARM[s]][0] -= (1.50 + 0.34 * kick * mine) * on;
                    turn[FORE[s]][0] += (0.20 - 0.45 * kick * mine) * on;
                    turn[ARM[s]][2] -= k * if pose.blow == Blow::Fan { 0.42 } else { 0.10 } * on;
                    // What is held points along the arm.
                    turn[HELD[s]][0] += 1.35 * on;
                }
                turn[CHEST][0] -= 0.16 * kick * on;
                turn[CHEST][1] += if pose.blow == Blow::Fan { 0.0 } else { -0.30 * on };
                step(turn, 0, if pose.blow == Blow::Fan { 1.1 } else { 0.6 });
            }
            Fight::Strike => match pose.blow {
                // Both arms, from over the head to the ground.
                Blow::Smash => {
                    for (a, side) in [(0, 1.0), (1, -1.0)] {
                        turn[ARM[a]][0] -= go(3.00, 0.70);
                        turn[FORE[a]][0] -= go(1.20, 0.05);
                        turn[ARM[a]][2] -= side * go(0.10, 0.22);
                    }
                    turn[CHEST][0] += go(-0.48, 0.74);
                    turn[HEAD][0] += go(0.15, -0.35);
                    *lift += go(0.10, 0.0);
                    step(turn, 0, 1.25);
                }
                // All the way round with the arms out, and a leg with them from the empty-handed.
                Blow::Spin => {
                    let round = ((t - 0.16) / 0.60).clamp(0.0, 1.0);
                    root[1] += TAU * round;
                    for (a, side) in [(0, 1.0), (1, -1.0)] {
                        turn[ARM[a]][2] += side * 1.35 * on;
                        turn[FORE[a]][0] -= 0.20 * on;
                    }
                    turn[CHEST][0] += 0.14 * on;
                    if self.tip.iter().all(Option::is_none) {
                        turn[LEG[1]][0] -= 1.50 * on;
                        turn[LEG[1]][2] -= 0.35 * on;
                        turn[BODY][0] -= 0.28 * on;
                        turn[SHIN[0]][0] += 0.30 * on;
                    } else {
                        step(turn, 0, 0.5);
                    }
                }
                // Drawn back to the hip and driven straight out.
                Blow::Thrust => {
                    let s = 1;
                    turn[ARM[s]][0] -= go(-0.75, 1.62);
                    turn[FORE[s]][0] -= go(1.90, 0.02);
                    turn[HELD[s]][0] += if self.tip[s].is_some() { 1.45 * on } else { 0.0 };
                    turn[ARM[0]][0] -= go(1.10, -0.35);
                    turn[FORE[0]][0] -= go(1.10, 1.40);
                    turn[CHEST][1] += go(0.85, -0.55);
                    turn[BODY][1] += go(0.25, -0.25);
                    turn[CHEST][0] += go(-0.06, 0.30);
                    turn[HEAD][1] -= go(0.60, -0.40);
                    step(turn, 0, 1.30);
                }
                // Down and across, with the whole trunk behind it: one way, then back again.
                _ => {
                    let back = pose.blow == Blow::BackCut || pose.step == 1;
                    // The other hand answers when it is as well armed as the first.
                    let other = back && self.tip[0].is_some() == self.tip[1].is_some();
                    let (s, o, k) = if other { (0, 1, 1.0) } else { (1, 0, -1.0) };
                    if back && !other {
                        // Backhanded, low to high.
                        turn[ARM[s]][0] -= go(0.70, 1.95);
                        turn[FORE[s]][0] -= go(1.35, 0.10);
                        turn[ARM[s]][2] += k * go(-0.75, 0.95);
                        turn[ARM[o]][0] += go(0.45, -0.35);
                        turn[CHEST][1] -= k * go(-0.95, 0.90);
                        turn[BODY][1] -= k * go(-0.28, 0.30);
                        turn[CHEST][0] += go(0.30, -0.12);
                        turn[HEAD][1] += k * go(-0.65, 0.65);
                    } else {
                        turn[ARM[s]][0] -= go(2.55, 0.75);
                        turn[FORE[s]][0] -= go(1.35, 0.05);
                        turn[ARM[s]][2] += k * go(0.65, -0.65);
                        turn[ARM[o]][0] += go(-0.45, 0.65);
                        turn[CHEST][1] += k * go(-0.95, 0.95);
                        turn[BODY][1] += k * go(-0.28, 0.32);
                        turn[CHEST][0] += go(-0.14, 0.38);
                        turn[HEAD][1] -= k * go(-0.65, 0.68);
                    }
                    step(turn, o, 1.0);
                }
            },
        }
        root[0] += go(-0.07, 0.13) * set * punch.max(0.4);
    }

    /// Puts it all into the batch. What faces away from the viewer is left out.
    pub fn draw(&self, out: &mut Batch, pose: &Pose, s: &Showing) {
        let joints = self.pose(pose);
        let (st, ct) = TIP.sin_cos();
        let k = s.size / self.high;
        if let Some(t) = &self.texture {
            out.onto(t);
        }
        let flash = 10.0 * (s.flash.clamp(0.0, 1.0) * 10.0).round();
        let mut points: Vec<Vec3> = Vec::new();
        let (slope, base) = (st / ct, (s.feet.y * FLOOR - s.behind) / REACH);
        let charm = s.look.weapon_color(s.look.magic().unwrap_or(s.own)).map(|c| [c.r, c.g, c.b]);
        for p in self.parts.iter().filter(|p| p.worn.seen(&s.look)) {
            let j = &joints[p.joint];
            let (mut c, mut glow) = (p.color, p.glow);
            if let Some(d) = p.dye {
                if let Some(d) = Look::option(d, s.look.get(d)).1 {
                    c = [d.r, d.g, d.b];
                }
                let tone = 1.0 + 0.16 * f32::from(s.look.tone(d));
                c = c.map(|c| c * tone);
            }
            if let Some(charm) = charm.filter(|_| HELD.contains(&p.joint)) {
                // The light itself, or steel that has caught it.
                let k = if p.worn == Worn::Charm { 1.0 } else if p.dye == Some(Dyed::Metal) { 0.55 } else { 0.0 };
                c = std::array::from_fn(|i| c[i] + (charm[i] - c[i]) * k);
                glow = glow.max(k * 0.6);
            }
            let color: [u8; 4] = Color::new((c[0] * s.tint.r).min(1.0), (c[1] * s.tint.g).min(1.0), (c[2] * s.tint.b).min(1.0), s.tint.a).into();
            points.clear();
            // Straight from the part's own terms to the screen's, in one step.
            let on = |v: V| [v[0] * k.x, (v[2] * slope - v[1]) * k.y, (v[1] * slope + v[2]) * k.y / REACH];
            let shown = Place { x: on(j.x), y: on(j.y), z: on(j.z), at: add(on(j.at), [s.feet.x, s.feet.y, base]) };
            points.extend(p.points.iter().map(|at| Vec3::from(shown.point(*at))));
            let turn = |v: V| vec2(v[0], v[1] * ct - v[2] * st);
            let (nx, ny, nz) = (turn(j.x), turn(j.y), turn(j.z));
            let plain = vec2(2.0 + glow, p.metal * 0.9 + flash);
            out.solid(&points, p.corners.len(), &p.faces, |i| p.corners[i as usize].0, |i, position| {
                let (_, normal, uv) = p.corners[i as usize];
                let n = nx * normal[0] + ny * normal[1] + nz * normal[2];
                let uv = if p.painted { vec2(uv.x, uv.y + flash) } else { plain };
                Vertex { position, uv, color, normal: vec4(n.x, n.y, s.feet.x, s.feet.y) }
            });
        }
    }

    /// Lays it flat along the floor, away from the light.
    pub fn shade(&self, out: &mut Batch, pose: &Pose, look: &Look, feet: Vec2, size: Vec2, (lean, dark): (Vec2, f32)) {
        let joints = self.pose(pose);
        let k = size / self.high;
        let color: [u8; 4] = Color::new(0.0, 0.0, 0.0, dark).into();
        let mut points: Vec<Vec3> = Vec::new();
        for p in self.parts.iter().filter(|p| p.worn.seen(look)) {
            let j = &joints[p.joint];
            points.clear();
            points.extend(p.points.iter().map(|at| {
                let a = j.point(*at);
                let up = a[1].max(0.0) * k.y;
                let at = feet + vec2(a[0] * k.x, a[2] * k.y * 0.82) + vec2(lean.x, lean.y * 0.82 - 0.10) * up;
                vec3(at.x, at.y, UNDER)
            }));
            // Half the faces are enough: the other half of a closed shape falls on the same spot.
            out.solid(&points, points.len(), &p.outline, |i| i, |_, position| Vertex { position, uv: Vec2::ZERO, color, normal: Vec4::ZERO });
        }
    }

    /// The back, the hand that strikes and the far end of what it holds, on the screen, and whether
    /// the hand is on the near side of the body.
    pub fn marks(&self, pose: &Pose, feet: Vec2, size: Vec2) -> (Vec2, (Vec2, Vec2), bool) {
        let joints = self.pose(pose);
        let (st, ct) = TIP.sin_cos();
        let k = size / self.high;
        let on = |a: V| feet + vec2(a[0] * k.x, -(a[1] - a[2] * st / ct) * k.y);
        let answering = pose.swing > 0.0 && matches!(self.fight, Fight::Strike) && pose.blow == Blow::BackCut && self.tip[0].is_some() == self.tip[1].is_some();
        let s = usize::from(!(answering || self.tip[1].is_none() && self.tip[0].is_some()));
        let hand = joints[HELD[s]].point(self.pivot[HELD[s]]);
        let tip = self.tip[s].map_or(add(hand, joints[HELD[s]].way([0.0, -0.2, 0.0])), |t| joints[HELD[s]].point(t));
        let back = joints[CHEST].point([0.0, self.hip + (self.pivot[ARM[0]][1] - self.hip) * 0.75, -0.12]);
        (on(back), (on(hand), on(tip)), hand[2] > back[2])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::MODELS;

    fn facing(degrees: f32) -> Pose {
        let a = degrees.to_radians();
        Pose::still(vec2(a.sin(), a.cos()), 0.0)
    }
    fn wide(s: &Solid, degrees: f32) -> f32 {
        let joints = s.pose(&facing(degrees));
        let mut span = Span::NONE;
        for p in s.parts.iter().filter(|p| p.worn.seen(&Look::default())) {
            p.points.iter().for_each(|c| span.hold(joints[p.joint].point(*c)));
        }
        span.high[0] - span.low[0]
    }

    #[test]
    fn every_model_is_solid_from_every_side() {
        for (name, bytes, fight) in MODELS {
            let s = Solid::new(bytes, fight);
            assert!(s.high > 0.5, "{name}");
            for a in [0.0, 45.0, 90.0, 135.0, 180.0, 270.0] {
                assert!(wide(&s, a) > s.high * 0.24, "{name} is only {} wide at {a}", wide(&s, a) / s.high);
            }
        }
    }

    #[test]
    fn limbs_move_in_depth() {
        for (name, bytes, fight) in MODELS {
            let s = Solid::new(bytes, fight);
            if fight == Fight::Bite {
                continue;
            }
            let foot = |walk: f32, side: usize| {
                let j = s.pose(&Pose { walk, run: 1.0, ..facing(0.0) });
                let p = s.pivot[SHIN[side]];
                j[SHIN[side]].point([p[0], 0.0, p[2]])[2]
            };
            let (a, b) = (foot(PI / 2.0, 0), foot(PI / 2.0, 1));
            assert!(a > b + s.high * 0.12, "{name}: left {a} right {b}");
            let (a, b) = (foot(-PI / 2.0, 0), foot(-PI / 2.0, 1));
            assert!(b > a + s.high * 0.12, "{name}: left {a} right {b}");
        }
    }

    #[test]
    fn turning_and_undoing_leaves_a_place_alone() {
        let p = Place::turn([0.4, -1.1, 0.3], [1.0, 2.0, 3.0]);
        let q = p.point([1.0, 2.0, 3.0]);
        assert!((0..3).all(|i| (q[i] - [1.0, 2.0, 3.0][i]).abs() < 1e-4), "{q:?}");
        let n = p.way([0.0, 1.0, 0.0]);
        assert!((dot(n, n) - 1.0).abs() < 1e-4);
        // Forwards is towards the viewer for someone facing down the screen, and right is right.
        let f = Place::turn([0.0, facing(90.0).yaw, 0.0], [0.0; 3]).way([0.0, 0.0, 1.0]);
        assert!(f[0] > 0.99, "{f:?}");
    }
}
