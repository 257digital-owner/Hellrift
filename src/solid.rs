//! Champions and Guardians as solid models. Each is a painted skin over joints, read from a GLB
//! file that `tools/sculpt` makes from a sheet of paintings. It is posed afresh every frame, turned to
//! where the figure faces, and drawn corner by corner with real depth, so that limbs pass in front of
//! and behind the body and figures in front of and behind each other.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::art::Batch;
use crate::blows::Blow;
use crate::flesh::{Corner, Crowd, Flesh, Stand, ROWS};
use crate::gait::{Manner, Pose};
use crate::glb::{add, dot, sub, Glb, Place, V};
use crate::rig::ease;
use crate::step::{bend, Foot, Stride};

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
/// The feet, which the files do not have as joints: they are cut from the shins.
const FOOT: [usize; 2] = [24, 25];
pub const JOINTS: usize = 26;

/// How high the ankle is, and how far the toes and the heel are from it, in heights of the figure.
const ANKLE: f32 = 0.050;
const TOE: f32 = 0.066;
const HEEL: f32 = 0.022;

/// How far the camera looks down on a figure.
const TIP: f32 = 0.60;
/// How much deeper into the picture one pixel down the floor is, in the same terms.
const FLOOR: f32 = 1.462;
const UPRIGHT: f32 = 0.684;
/// The height every model is made to.
const HIGH: f32 = 1.9;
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
    Bite,
}

struct Part {
    /// Corners that touch share a point: its number, the way the surface faces there, and its place
    /// on the painting.
    corners: Vec<(u16, V, Vec2)>,
    points: Vec<V>,
    /// For each point, the joints that carry it and how much each does, the heaviest first.
    binds: Vec<[(u8, f32); 4]>,
    /// The faces by their points alone, for the shadow.
    outline: Vec<[u16; 3]>,
    faces: Vec<[u16; 3]>,
    /// Paint that gives light of its own.
    glow: bool,
    /// Skin, hair and footwear: they keep their painter's colours, and light lies calm on them.
    own: bool,
}

impl Part {
    /// What the shader reads from where the paint is taken: fours for paint that gives light, twos for calm skin.
    fn mark(&self) -> f32 {
        if self.glow { 4.0 } else if self.own { 2.0 } else { 0.0 }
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
    /// The same as the graphics chip keeps it.
    flesh: Option<Flesh>,
    /// It has no legs to walk on.
    crawls: bool,
    /// It has no chest to breathe with: a gate, which only stands.
    stone: bool,
    /// Its first two spare limbs are wings.
    winged: bool,
    /// It has neither legs nor wings but a tail: it rises from the floor like a snake.
    coils: bool,
    /// It stands on its spare limbs: six legs, and two hooks before them.
    treads: bool,
    /// What each spare limb hangs from: wings from the chest, a sleeve from its arm, hair from the head.
    over: [usize; 8],
    /// How freely each arm swings with the step: a shield or a staff is carried.
    swings: [f32; 2],
}

/// What the legs are asked to do, before the knees are worked out from it.
#[derive(Clone, Copy, Default)]
struct Stance {
    feet: [Foot; 2],
    /// How far each leg is let off standing, to kick or curl up.
    loose: [f32; 2],
    /// How far the hips are below, and ahead of, where they are at rest.
    sink: f32,
    drive: f32,
}

/// Where a point of a skin is, given what each of its joints would do with it.
fn carry(joints: &[Place; JOINTS], at: V, binds: &[(u8, f32); 4]) -> V {
    let mut to = [0.0; 3];
    // The heaviest comes first.
    for (j, w) in binds.iter().take_while(|b| b.1 > 0.0) {
        let q = joints[usize::from(*j)].point(at);
        to = [to[0] + q[0] * w, to[1] + q[1] * w, to[2] + q[2] * w];
    }
    to
}

/// A painting ready to be drawn with.
pub fn canvas(i: &Image) -> Texture2D {
    let t = Texture2D::from_rgba8(i.width, i.height, &i.bytes);
    t.set_filter(FilterMode::Linear);
    // Paintings are often drawn much smaller than they are; without smaller copies of themselves they
    // would glitter with every step. Some browsers only make those for sides that are powers of two.
    #[cfg(not(test))]
    if cfg!(not(target_arch = "wasm32")) || i.width.is_power_of_two() && i.height.is_power_of_two() {
        // SAFETY: nothing else holds the drawing context here, and it is let go at once.
        let context = unsafe { macroquad::window::get_internal_gl() }.quad_context;
        let id = t.raw_miniquad_id();
        context.texture_generate_mipmaps(id);
        context.texture_set_min_filter(id, macroquad::miniquad::FilterMode::Linear, macroquad::miniquad::MipmapFilterMode::Linear);
    }
    t
}

/// Hands what is below the ankle over from the shin to the foot, gently.
fn with_feet(mut b: [(u8, f32); 4], up: f32) -> [(u8, f32); 4] {
    let share = 1.0 - ease((up / HIGH - ANKLE * 0.75) / (ANKLE * 0.75));
    for s in 0..2 {
        if let (true, Some(i)) = (share > 0.0, b.iter().position(|(j, w)| usize::from(*j) == SHIN[s] && *w > 0.0)) {
            let whole = b[i].1;
            // The least of the four makes room for the foot.
            let spare = if b[3].1 <= 0.02 { 3 } else { i };
            b[i].1 = whole * (1.0 - share);
            b[spare] = if spare == i { (if share > 0.5 { FOOT[s] } else { SHIN[s] } as u8, whole) } else { (FOOT[s] as u8, whole * share) };
        }
    }
    b.sort_by(|a, b| b.1.total_cmp(&a.1));
    b
}

/// The joint of a skin with this name.
fn bone(name: &str) -> usize {
    const NAMES: [&str; 16] = ["body", "chest", "head", "arm_l", "arm_r", "forearm_l", "forearm_r", "held_l", "held_r", "leg_l", "leg_r", "shin_l", "shin_r", "cape", "skirt", "tail"];
    match name.strip_prefix("limb").and_then(|i| i.parse::<usize>().ok()) {
        Some(i) => CRAWL + i.min(7),
        None => NAMES.iter().position(|n| *n == name).unwrap_or(BODY),
    }
}

/// How one is to be drawn.
#[derive(Clone, Copy)]
pub struct Showing {
    pub feet: Vec2,
    /// Screen pixels to the figure's whole height, across and up.
    pub size: Vec2,
    pub tint: Color,
    pub flash: f32,
    /// Moves it away from the viewer, for ghosts of where it was.
    pub behind: f32,
    /// Only its shape, all in one colour.
    pub shape: bool,
}

impl Solid {
    /// Reads a model as `tools/sculpt` makes them.
    pub fn new(bytes: &[u8], fight: Fight) -> Self {
        let glb = Glb::read(bytes).expect("a model is damaged");
        let texture = glb.painting.as_ref().map(|b| canvas(&crate::art::picture(b)));
        let mut whole = Self::shaped(glb, fight, texture);
        whole.flesh = Some(whole.cast());
        whole
    }

    /// The model in one piece, for the graphics chip.
    fn cast(&self) -> Flesh {
        let (corners, faces) = self.whole();
        Flesh::new(&corners, &faces)
    }

    fn whole(&self) -> (Vec<Corner>, Vec<u16>) {
        let (mut corners, mut faces) = (Vec::new(), Vec::new());
        for p in &self.parts {
            let base = corners.len() as u16;
            faces.extend(p.faces.iter().flatten().map(|i| i + base));
            for (i, way, uv) in &p.corners {
                let binds = &p.binds[usize::from(*i)];
                let mut share = binds.map(|b| (b.1 * 255.0).round() as i32);
                // Rounded, they still have to make a whole.
                share[0] += 255 - share.iter().sum::<i32>();
                corners.push(Corner { place: p.points[usize::from(*i)], paint: [uv.x + p.mark(), uv.y], way: *way, joint: binds.map(|b| b.0), share: share.map(|v| v.clamp(0, 255) as u8) });
            }
        }
        (corners, faces)
    }

    /// The same with the painting ready, or without one where there is no screen to load it for.
    fn shaped(glb: Glb, fight: Fight, texture: Option<Texture2D>) -> Self {
        let slot: Vec<usize> = glb.joints.iter().map(|(n, _)| bone(n)).collect();
        let mut pivot = [[0.0; 3]; JOINTS];
        for (i, (_, at)) in slot.iter().zip(&glb.joints) {
            pivot[*i] = *at;
        }
        for s in 0..2 {
            pivot[FOOT[s]] = [pivot[SHIN[s]][0], ANKLE * HIGH, pivot[SHIN[s]][2]];
        }
        let has = |i: usize| slot.contains(&i);
        let parts: Vec<Part> = glb.pieces.into_iter().map(|p| {
            // Corners that touch share a point only if the same joints carry them.
            let mut seen = std::collections::HashMap::new();
            let (mut points, mut binds, mut corners) = (Vec::new(), Vec::new(), Vec::new());
            for (c, b) in p.corners.iter().zip(&p.binds) {
                let b = with_feet(b.map(|(j, w)| (slot.get(usize::from(j)).copied().unwrap_or(BODY) as u8, w)), c.at[1]);
                let key = (c.at.map(|v| (v * 4096.0).round() as i32), b.map(|(j, w)| (j, (w * 64.0) as u8)));
                let i = *seen.entry(key).or_insert_with(|| {
                    points.push(c.at);
                    binds.push(b);
                    points.len() as u16 - 1
                });
                corners.push((i, c.normal, c.uv));
            }
            let outline = p.faces.iter().map(|f| f.map(|i| corners[i as usize].0)).filter(|[a, b, c]| a != b && b != c && a != c).collect();
            Part { corners, points, binds, outline, faces: p.faces, glow: p.glow > 0.0, own: p.own }
        }).collect();
        let tip = [0, 1].map(|s| {
            let from = pivot[HELD[s]];
            // The end that is up counts for more: a spear is long below the hand as well.
            let far = |c: V| dot(sub(c, from), sub(c, from)) * if c[1] > from[1] { 2.5 } else { 1.0 };
            parts.iter().flat_map(|p| p.points.iter().zip(&p.binds)).filter(|(_, b)| usize::from(b[0].0) == HELD[s]).map(|(p, _)| *p).max_by(|a, b| far(*a).total_cmp(&far(*b)))
        });
        let swings = [0, 1].map(|s| {
            // From the lowest to the highest point of whatever is carried by these joints.
            let span = |on: &[usize]| parts.iter().flat_map(|p| p.points.iter().zip(&p.binds)).filter(|(_, b)| on.contains(&usize::from(b[0].0))).fold((f32::MAX, f32::MIN), |a, (p, _)| (a.0.min(p[1]), a.1.max(p[1])));
            let (held, arm) = (span(&[HELD[s]]), span(&[ARM[s], FORE[s]]));
            if held.1 - held.0 > 1.2 {
                0.45 // a staff
            } else if arm.0 < pivot[HELD[s]][1] - 0.20 {
                0.30 // a shield strapped to the arm
            } else {
                1.0
            }
        });
        let hip = if has(LEG[0]) { pivot[LEG[0]][1] } else { pivot[BODY][1] };
        // Wings reach far out to both sides. Loose cloth and hair do not.
        let reach = |j: usize| parts.iter().flat_map(|p| p.points.iter().zip(&p.binds)).filter(|(_, b)| usize::from(b[0].0) == j).map(|(p, _)| (p[0] - pivot[j][0]).abs()).fold(0.0, f32::max);
        let winged = has(LEG[0]) && reach(CRAWL).min(reach(CRAWL + 1)) > 0.55;
        let mut over = [if winged { CHEST } else { BODY }; 8];
        for (i, up) in slot.iter().zip(&glb.hangs).filter(|(i, _)| **i >= CRAWL && **i < CRAWL + 8 && !winged) {
            over[*i - CRAWL] = bone(up);
        }
        Self { parts, pivot, high: HIGH, hip, fight, tip, texture, flesh: None, crawls: !has(LEG[0]), stone: !has(CHEST), winged, over, coils: !has(LEG[0]) && has(TAIL) && !has(CRAWL + 7), treads: !has(LEG[0]) && has(CRAWL + 7), swings }
    }

    /// The painting in a model's file.
    pub fn painting(bytes: &[u8]) -> Option<Image> {
        Glb::read(bytes)?.painting.map(|b| crate::art::picture(&b))
    }

    /// Puts back what a dye should not have reached. `was` is the painting before it.
    pub fn keep_own(&self, dyed: &mut Image, was: &[u8]) {
        let (w, h) = (f32::from(dyed.width), f32::from(dyed.height));
        for p in self.parts.iter().filter(|p| p.own) {
            for f in &p.faces {
                let [a, b, c] = f.map(|i| p.corners[usize::from(i)].2 * vec2(w, h));
                let (from, to) = (a.min(b).min(c) - 1.5, a.max(b).max(c) + 1.5);
                let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
                let whole = cross(b - a, c - a);
                if whole.abs() < 1e-6 {
                    continue;
                }
                // A little past every edge, where neighbours are blended in.
                let out = |p: Vec2, a: Vec2, b: Vec2| cross(b - a, p - a) * whole.signum() < -1.5 * (b - a).length();
                for y in from.y.max(0.0) as usize..(to.y.min(h) as usize) {
                    for x in from.x.max(0.0) as usize..(to.x.min(w) as usize) {
                        let q = vec2(x as f32 + 0.5, y as f32 + 0.5);
                        if !(out(q, a, b) || out(q, b, c) || out(q, c, a)) {
                            let i = (y * usize::from(dyed.width) + x) * 4;
                            dyed.bytes[i..i + 4].copy_from_slice(&was[i..i + 4]);
                        }
                    }
                }
            }
        }
    }

    /// Puts on another painting, for a hero who has changed colours.
    pub fn repaint(&mut self, texture: Texture2D) {
        self.texture = Some(texture);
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
            turn[ARM[s]][0] -= 0.025 + 0.03 * rest * (t * 1.9 + k).sin();
            turn[ARM[s]][2] += k * 0.012;
            turn[FORE[s]][0] -= 0.07;
        }

        // The hips settle with each breath and shift from one leg to the other, over feet that stay put.
        let mut stance = Stance { sink: (0.006 + 0.004 * (t * 1.9).sin()) * rest, ..Default::default() };
        turn[BODY][2] += 0.018 * rest * (t * 0.62).sin();
        turn[CHEST][2] -= 0.022 * rest * (t * 0.62).sin();
        let (manner, p) = pose.manner;
        if manner != Manner::None && pose.swing <= 0.0 {
            // Gently into it and out again; `sway` goes one way and then the other.
            let k = rest * ease(p * 3.2) * ease((1.0 - p) * 3.0);
            let sway = rest * (p * TAU).sin();
            match manner {
                Manner::None => {}
                Manner::Look => {
                    turn[HEAD][1] += 0.58 * sway;
                    turn[HEAD][0] -= 0.05 * k;
                    turn[CHEST][1] += 0.20 * sway;
                    turn[BODY][1] += 0.05 * sway;
                }
                Manner::Show => {
                    turn[ARM[0]][0] -= 0.34 * k;
                    turn[FORE[0]][0] -= 0.46 * k;
                    turn[ARM[0]][2] += 0.08 * k;
                    turn[HEAD][1] += 0.30 * k;
                    turn[HEAD][0] += 0.12 * k;
                    turn[CHEST][1] += 0.10 * k;
                }
                Manner::Raise => {
                    let weigh = 0.10 * (p * TAU * 3.0).sin() * k;
                    turn[ARM[1]][0] -= 0.42 * k + weigh * 0.4;
                    turn[FORE[1]][0] -= 0.55 * k + weigh;
                    turn[ARM[1]][2] -= 0.08 * k;
                    turn[HEAD][1] -= 0.28 * k;
                    turn[HEAD][0] += 0.10 * k;
                    turn[CHEST][1] -= 0.10 * k;
                }
                Manner::Bow => {
                    turn[CHEST][0] += 0.20 * k;
                    turn[HEAD][0] += (0.16 + 0.07 * (p * TAU * 2.0).sin()) * k;
                    stance.sink += 0.010 * k;
                    for s in 0..2 {
                        turn[ARM[s]][0] += 0.10 * k;
                    }
                }
                Manner::Shift => {
                    turn[BODY][2] += 0.055 * k;
                    turn[CHEST][2] -= 0.080 * k;
                    turn[HEAD][2] += 0.045 * k;
                    turn[HEAD][1] += 0.22 * sway;
                    stance.sink += 0.008 * k;
                    for (s, side) in [(0, 1.0), (1, -1.0)] {
                        turn[ARM[s]][2] += side * 0.06 * k;
                        turn[ARM[s]][0] += 0.10 * (p * TAU).sin() * k;
                    }
                }
            }
        }

        // A walk and a run are different movements, and one turns into the other: a walk keeps a
        // foot down, stands tall and swings the arms low; a run leans in, kicks the heels up,
        // pumps bent arms and leaves the floor between strides.
        if run > 0.0 {
            let stride = Stride::new(if pose.run > 1.0 { pose.run * awake } else { run }, true);
            let gallop = stride.gallop;
            let mix = |walking: f32, running: f32| walking + (running - walking) * gallop;
            let k = (run * 4.0).min(1.0);
            // Shorter legs take in less at a time.
            let legs = (self.hip / (0.48 * self.high)).clamp(0.6, 1.1) * k;
            let since = w / TAU - 0.25;
            for s in 0..2 {
                let foot = stride.foot(since + 0.5 * s as f32);
                stance.feet[s] = Foot { ahead: foot.ahead * legs, up: foot.up * legs, roll: foot.roll * k };
                // The arm goes back as its own leg comes forward, a moment behind the hips.
                let sin = (w - 0.22 + PI * s as f32).sin();
                let swung = self.swings[s];
                turn[ARM[s]][0] += (sin * mix(0.28, 0.44) + mix(0.0, 0.10)) * k * swung;
                turn[FORE[s]][0] -= (mix(0.10, 0.58) - mix(0.10, 0.18) * sin) * k * swung;
                turn[ARM[s]][2] += if s == 0 { 0.06 } else { -0.06 } * gallop;
            }
            stance.sink += stride.sink(since) * k;
            turn[BODY][1] += mix(0.10, 0.17) * w.sin() * k;
            turn[CHEST][1] -= mix(0.13, 0.22) * (w - 0.12).sin() * k;
            turn[HEAD][1] += mix(0.07, 0.12) * (w - 0.12).sin() * k;
            // The chest gives a little as each foot takes the weight.
            let beat = (2.0 * TAU * (since - 0.10)).cos();
            turn[CHEST][0] += (mix(0.05, 0.20) + mix(0.012, 0.045) * beat) * k;
            turn[BODY][0] += mix(0.02, 0.09) * k;
            turn[HEAD][0] -= (mix(0.04, 0.20) + mix(0.008, 0.030) * beat) * k;
            // The hip drops on the side whose foot is in the air.
            turn[BODY][2] += mix(0.050, 0.040) * w.cos() * k;
            turn[CHEST][2] -= mix(0.055, 0.045) * w.cos() * k;
        }
        // Into a start, back against a stop, and banking round a turn.
        root[0] += 0.22 * pose.surge * awake;
        root[2] -= 0.30 * pose.bank * awake;
        // Cloth is late for everything: it flies back in a start, swings on after a stop and out in a turn.
        turn[CAPE][0] += 0.05 + 0.27 * run + 0.05 * (t * 2.3).sin() + 0.07 * run * (w * 2.0 - 0.9).sin() + 0.32 * pose.surge * awake;
        turn[CAPE][2] += 0.03 * (t * 1.7).sin() + (0.05 * run * (w - 0.7).sin() + 0.35 * pose.bank) * awake;
        turn[SKIRT][0] += 0.05 * run * (w * 2.0).sin();
        turn[SKIRT][1] += 0.10 * run * w.sin();
        turn[TAIL][1] += 0.35 * (t * 2.6 + w).sin();
        // A spider's legs go in two groups of four, each foot lifted as it comes forward.
        let crawls = self.crawls;
        if self.winged {
            // Folded a little at rest, and beating harder on the move and in a blow.
            let beat = (t * (2.2 + 5.0 * run)).sin();
            for (i, k) in [(0, 1.0), (1, -1.0)] {
                turn[CRAWL + i][1] += k * (0.30 + (0.13 + 0.22 * run) * beat);
                turn[CRAWL + i][2] += k * 0.10 * beat;
            }
        }
        if self.treads {
            // Three feet down and three in the air, by turns.
            for i in 0..6 {
                let k = if i % 2 == 0 { 1.0 } else { -1.0 };
                let a = w + if (i / 2 + i) % 2 == 0 { 0.0 } else { PI };
                turn[CRAWL + 2 + i][1] -= k * 0.34 * a.sin() * run;
                turn[CRAWL + 2 + i][2] += k * (0.30 * a.cos().max(0.0) * run + 0.015 * rest * (t * 1.6 + i as f32).sin());
            }
            for (i, k) in [(0, 1.0), (1, -1.0)] {
                turn[CRAWL + i][0] -= 0.10 + 0.10 * (t * 2.1 + k).sin();
                turn[CRAWL + i][2] += k * 0.06 * (t * 1.7).sin();
            }
            turn[TAIL][1] = 0.05 * (t * 1.3).sin() + 0.07 * run * w.sin();
            turn[TAIL][0] += 0.04 * (t * 1.9).sin();
            lift += 0.02 * run * (w * 2.0).cos();
        } else if crawls {
            // It hangs in the air: arms curling, shards circling it.
            for i in 0..6 {
                let a = t * 1.5 + i as f32 * 1.35;
                turn[CRAWL + i][2] += 0.17 * a.sin();
                turn[CRAWL + i][0] += 0.20 * (a * 0.8).cos() + 0.45 * run;
            }
            turn[CRAWL + 6][1] = (t * 0.45).rem_euclid(TAU);
            turn[BODY][0] += 0.05 * (t * 1.1).sin() + 0.14 * run;
            if self.coils {
                // Swaying from side to side over its own coils.
                turn[CHEST][2] += 0.07 * (t * 1.1).sin();
                turn[CHEST][1] += 0.10 * (t * 0.8).sin();
            } else {
                lift += 0.26 + 0.05 * (t * 1.7).sin();
            }
        }

        if self.stone {
            (turn, lift) = ([[0.0; 3]; JOINTS], 0.0);
        }

        if pose.swing > 0.0 && pose.fallen <= 0.0 {
            let (mut d, mut r, mut feet) = ([[0.0; 3]; JOINTS], [0.0; 3], Stance::default());
            self.blow(pose, &mut d, &mut r, &mut lift, &mut feet);
            // Whoever holds their weapon in the left hand does it all the other way round.
            let left = self.tip[1].is_none() && self.tip[0].is_some() && self.fight == Fight::Strike;
            let k = if left { -1.0 } else { 1.0 };
            if left {
                for [a, b] in [ARM, FORE, HELD, LEG, SHIN] {
                    d.swap(a, b);
                }
                feet.feet.swap(0, 1);
                feet.loose.swap(0, 1);
            }
            for s in 0..2 {
                let (to, by) = (&mut stance.feet[s], feet.feet[s]);
                *to = Foot { ahead: to.ahead + by.ahead, up: to.up + by.up, roll: to.roll + by.roll };
            }
            stance = Stance { feet: stance.feet, loose: feet.loose, sink: stance.sink + feet.sink, drive: stance.drive + feet.drive };
            for (to, by) in turn.iter_mut().zip(&d) {
                *to = add(*to, [by[0], by[1] * k, by[2] * k]);
            }
            root = add(root, [r[0], r[1] * k, r[2] * k]);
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
            // A foot goes back to catch the weight.
            stance.feet[1].ahead -= 0.10 * k;
            stance.sink += 0.025 * k;
            stance.drive -= 0.030 * k;
        }
        // Held things stay upright while the arm that carries them only sways.
        for s in 0..2 {
            let calm = if pose.swing > 0.0 { 0.0 } else { 0.85 };
            turn[HELD[s]][0] -= (turn[ARM[s]][0] + turn[FORE[s]][0]) * calm;
        }
        if !crawls && !self.winged && !self.stone {
            // Sleeves, coat-tails and locks of hair: each moves a little after what it hangs from, and hangs
            // down whatever its arm is doing.
            for i in 0..8 {
                let late = i as f32 * 0.7;
                let held = match self.over[i] {
                    HEAD => turn[HEAD][0] * 0.5,
                    j => (0..2).find(|&s| j == FORE[s] || j == ARM[s]).map_or(0.0, |s| (turn[ARM[s]][0] + if j == FORE[s] { turn[FORE[s]][0] } else { 0.0 }) * 0.6),
                };
                let c = &mut turn[CRAWL + i];
                c[0] += 0.022 * rest * (t * 1.9 - 0.8 - late).sin() + run * (0.13 + 0.07 * (w * 2.0 - 0.9 - late).sin()) + 0.22 * pose.surge * awake - held;
                c[2] += (0.022 * (t * 1.3 + late).sin() + 0.05 * run * (w - 0.8 - 0.3 * late).sin() + 0.25 * pose.bank) * awake;
            }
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
            stance.loose = [stance.loose[0].max(k), stance.loose[1].max(k)];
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
        let turned = Place::turn([0.0, pose.yaw, 0.0], [0.0; 3]);
        let high = self.high;
        let mut hips = Place::turn(root, about);
        if !crawls {
            lift -= stance.sink * high * awake;
            hips.at = add(hips.at, [0.0, 0.0, stance.drive * high * awake]);
        }
        hips.at[1] += lift;
        out[BODY] = turned.then(&hips).then(&Place::turn(turn[BODY], self.pivot[BODY]));
        if !crawls && awake > 0.0 {
            for s in 0..2 {
                self.plant(&turned, &out[BODY], s, stance.feet[s], (1.0 - stance.loose[s].clamp(0.0, 1.0)) * awake, root[0], &mut turn);
            }
        }
        let own = |i: usize| Place::turn(turn[i], self.pivot[i]);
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
            out[FOOT[s]] = out[SHIN[s]].then(&own(FOOT[s]));
        }
        for i in CRAWL..CRAWL + 8 {
            out[i] = out[self.over[i - CRAWL]].then(&own(i));
        }
        // Nobody's feet go through the floor.
        if !crawls && pose.fallen <= 0.0 && pose.tumble <= 0.0 {
            let sole = |s: usize| {
                let [x, _, z] = self.pivot[FOOT[s]];
                out[FOOT[s]].point([x, 0.0, z + TOE * high])[1].min(out[FOOT[s]].point([x, 0.0, z - HEEL * high])[1])
            };
            let under = -sole(0).min(sole(1)).min(0.0);
            for joint in &mut out {
                joint.at[1] += under;
            }
        }
        out
    }

    /// Bends a leg so that its foot is where the stance wants it, whatever the body above it does.
    #[allow(clippy::too_many_arguments)]
    fn plant(&self, turned: &Place, body: &Place, s: usize, foot: Foot, firm: f32, lean: f32, turn: &mut [V; JOINTS]) {
        let (hip, knee, ankle, high) = (self.pivot[LEG[s]], self.pivot[SHIN[s]], self.pivot[FOOT[s]], self.high);
        let (st, ct) = foot.roll.sin_cos();
        // Tipped onto the toes or the heel, the foot turns about whichever is on the floor.
        let end = if foot.roll > 0.0 { TOE } else { -HEEL } * high;
        let want = [ankle[0], foot.up * high + ankle[1] * ct + end * st, ankle[2] + foot.ahead * high + end + ankle[1] * st - end * ct];
        let off = sub(turned.point(want), body.point(hip));
        let v = [dot(off, body.x), dot(off, body.y), dot(off, body.z)];
        let (upper, lower) = (sub(knee, hip), sub(ankle, knee));
        let whole = sub(ankle, hip);
        let (t, b) = bend(upper[1].hypot(upper[2]), lower[1].hypot(lower[2]), v[2], (-v[1]).max(0.05).hypot(v[0]));
        // The model as it stands is not quite straight in the knee.
        let (thigh, shin) = (upper[2].atan2(-upper[1]) - t, lower[2].atan2(-lower[1]) - b);
        turn[LEG[s]][0] += thigh * firm;
        turn[LEG[s]][2] += (v[0].atan2((-v[1]).max(0.05)) - whole[0].atan2(-whole[1])) * firm;
        turn[SHIN[s]][0] += (shin - thigh) * firm;
        turn[FOOT[s]][0] += (foot.roll - lean - turn[BODY][0] - shin) * firm;
    }

    /// A blow: drawn back, whipped through, carried past and brought home. The game lands it
    /// where the sweep is fastest.
    fn blow(&self, pose: &Pose, turn: &mut [V; JOINTS], root: &mut V, lift: &mut f32, stance: &mut Stance) {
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
        // The hips go first, then the trunk, then the arm.
        let early = ((t - 0.12) / 0.18).clamp(0.0, 1.0);
        let early = early * early * (3.0 - 2.0 * early);
        let lead = |from: f32, to: f32| (from + (to - from) * early) * on;
        let mut step = |fore: usize, deep: f32| {
            let back = 1 - fore;
            let deep = deep * set;
            // The weight sinks onto the back leg, the front foot steps out, and the hips drive after it.
            stance.feet[fore].ahead += lead(-0.02, 0.155) * deep;
            stance.feet[fore].up += 0.050 * (early * PI).sin() * on * deep;
            stance.feet[back].ahead -= lead(0.05, 0.110) * deep;
            stance.feet[back].roll += lead(0.0, 0.50) * deep;
            stance.sink += lead(0.030, 0.052) * deep;
            stance.drive += lead(-0.045, 0.060) * deep;
        };
        match self.fight {
            Fight::Bite => {
                // Rears back and comes down jaws first, every arm with it.
                root[0] += go(-0.45, 0.55);
                *lift += go(0.22, -0.08);
                for i in 0..4 {
                    let k = if i % 2 == 0 { 1.0 } else { -1.0 };
                    turn[CRAWL + i][2] += k * go(0.55, -0.30);
                    turn[CRAWL + i][0] += go(0.30, -0.95);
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
                    turn[CHEST][1] += lead(0.55, -0.55);
                    step(0, 0.6);
                }
                // Everything gathered overhead and hurled.
                Blow::Great => {
                    for (s, k) in [(0, 1.0), (1, -1.0)] {
                        turn[ARM[s]][0] -= go(2.20, 1.20);
                        turn[FORE[s]][0] -= go(0.90, 0.05);
                        turn[ARM[s]][2] -= k * go(0.30, 0.05);
                    }
                    turn[HELD[1]][0] += go(0.6, 1.0);
                    turn[CHEST][0] += go(-0.42, 0.46);
                    turn[HEAD][0] += go(-0.20, -0.20);
                    *lift += go(0.07, 0.0);
                    step(0, 1.0);
                }
                // A sweep of the arm that scatters them across.
                Blow::Fan => {
                    turn[ARM[1]][0] -= go(1.35, 1.45);
                    turn[ARM[1]][1] += go(-1.20, 0.95);
                    turn[FORE[1]][0] -= go(0.45, 0.10);
                    turn[ARM[0]][0] += go(-0.30, 0.35);
                    turn[CHEST][1] += lead(-0.70, 0.75);
                    turn[HELD[1]][0] += 1.0 * on;
                    step(0, 0.6);
                }
                // Both hands gather, then push out ahead.
                _ => {
                    turn[ARM[0]][0] -= go(0.5, 1.60);
                    turn[FORE[0]][0] -= go(1.8, 0.05);
                    turn[ARM[1]][0] -= go(0.2, 1.05);
                    turn[FORE[1]][0] -= go(1.3, 0.4);
                    turn[HELD[1]][0] += go(0.9, 0.9);
                    turn[CHEST][0] += go(-0.24, 0.28);
                    turn[CHEST][1] += lead(0.45, -0.45);
                    step(0, 0.7);
                }
            },
            Fight::Strike => match pose.blow {
                // Both arms, from over the head to the ground.
                Blow::Smash | Blow::Fan | Blow::Great => {
                    for (a, side) in [(0, 1.0), (1, -1.0)] {
                        turn[ARM[a]][0] -= go(2.30, 0.70);
                        turn[FORE[a]][0] -= go(1.20, 0.05);
                        turn[ARM[a]][2] -= side * go(0.10, 0.22);
                    }
                    turn[CHEST][0] += go(-0.30, 0.55);
                    turn[HEAD][0] += go(0.15, -0.35);
                    *lift += go(0.03, 0.0);
                    step(0, 1.25);
                }
                // All the way round with the arms out, and a leg with them from the empty-handed.
                Blow::Spin => {
                    let round = ((t - 0.16) / 0.60).clamp(0.0, 1.0);
                    root[1] += TAU * round;
                    for (a, side) in [(0, 1.0), (1, -1.0)] {
                        turn[ARM[a]][2] += side * 1.00 * on;
                        turn[FORE[a]][0] -= 0.20 * on;
                    }
                    turn[CHEST][0] += 0.14 * on;
                    if self.tip.iter().all(Option::is_none) {
                        stance.loose[1] = on;
                        turn[LEG[1]][0] -= 0.55 * on;
                        turn[LEG[1]][2] -= 0.12 * on;
                        turn[BODY][0] -= 0.10 * on;
                        stance.sink += 0.04 * on;
                    } else {
                        step(0, 0.5);
                    }
                }
                // Drawn back to the hip and driven straight out.
                Blow::Thrust | Blow::Shot => {
                    let s = 1;
                    turn[ARM[s]][0] -= go(-0.75, 1.62);
                    turn[FORE[s]][0] -= go(1.90, 0.02);
                    // The empty-handed point nothing, and the left-handed have theirs swapped later.
                    turn[HELD[s]][0] += if self.tip.iter().any(Option::is_some) { 1.45 * on } else { 0.0 };
                    turn[ARM[0]][0] -= go(1.10, -0.35);
                    turn[FORE[0]][0] -= go(1.10, 1.40);
                    turn[CHEST][1] += lead(0.55, -0.40);
                    turn[BODY][1] += lead(0.25, -0.25);
                    turn[CHEST][0] += go(-0.06, 0.30);
                    turn[HEAD][1] -= go(0.60, -0.40);
                    step(0, 1.30);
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
                        turn[CHEST][1] -= k * lead(-0.62, 0.60);
                        turn[BODY][1] -= k * lead(-0.28, 0.30);
                        turn[CHEST][0] += go(0.30, -0.12);
                        turn[HEAD][1] += k * go(-0.65, 0.65);
                    } else {
                        turn[ARM[s]][0] -= go(2.00, 0.75);
                        turn[FORE[s]][0] -= go(1.35, 0.05);
                        turn[ARM[s]][2] += k * go(0.65, -0.65);
                        turn[ARM[o]][0] += go(-0.45, 0.65);
                        turn[CHEST][1] += k * lead(-0.62, 0.65);
                        turn[BODY][1] += k * lead(-0.28, 0.32);
                        turn[CHEST][0] += go(-0.14, 0.38);
                        turn[HEAD][1] -= k * go(-0.65, 0.68);
                    }
                    step(o, 1.0);
                }
            },
        }
        root[0] += go(-0.07, 0.13) * set * punch.max(0.4);
    }

    /// Where every joint is, as the shaders take it.
    fn rows(&self, pose: &Pose) -> [[f32; 4]; ROWS] {
        let joints = self.pose(pose);
        std::array::from_fn(|i| {
            let (j, a) = (&joints[i / 3], i % 3);
            [j.x[a], j.y[a], j.z[a], j.at[a]]
        })
    }

    /// Joins the crowd the graphics chip will draw. Returns whether it could.
    pub fn join(&self, crowd: &mut Crowd, pose: &Pose, s: &Showing) -> bool {
        let (Some(m), Some(t)) = (&self.flesh, &self.texture) else { return false };
        let (st, ct) = TIP.sin_cos();
        let flash = 10.0 * (s.flash.clamp(0.0, 1.0) * 10.0).round();
        let deep = [st / ct, 1.0 / REACH, (s.feet.y * FLOOR - s.behind) / REACH, if s.shape { 200.0 } else { flash }];
        crowd.add(m, Some(t.raw_miniquad_id()), &Stand { joints: self.rows(pose), feet: s.feet, size: s.size / self.high, deep, tint: s.tint });
        true
    }

    /// The same for its shadow, which lies flat along the floor, away from the light.
    pub fn join_shade(&self, crowd: &mut Crowd, pose: &Pose, feet: Vec2, size: Vec2, (lean, dark): (Vec2, f32)) -> bool {
        let Some(m) = &self.flesh else { return false };
        crowd.add(m, None, &Stand { joints: self.rows(pose), feet, size: size / self.high, deep: [lean.x, lean.y * 0.82 - 0.10, UNDER, 0.0], tint: Color::new(0.0, 0.0, 0.0, dark) });
        true
    }

    /// Puts it all into the batch, every point carried by up to four joints. What faces away from the
    /// viewer is left out.
    pub fn draw(&self, out: &mut Batch, pose: &Pose, s: &Showing) {
        let joints = self.pose(pose);
        let (st, ct) = TIP.sin_cos();
        let k = s.size / self.high;
        if let Some(t) = &self.texture {
            out.onto(t);
        }
        let flash = if s.shape { 200.0 } else { 10.0 * (s.flash.clamp(0.0, 1.0) * 10.0).round() };
        let (slope, base) = (st / ct, (s.feet.y * FLOOR - s.behind) / REACH);
        let color: [u8; 4] = s.tint.into();
        // Straight from the model's own terms to the screen's, in one step.
        let on = |v: V| [v[0] * k.x, (v[2] * slope - v[1]) * k.y, (v[1] * slope + v[2]) * k.y / REACH];
        let shown = joints.map(|j| Place { x: on(j.x), y: on(j.y), z: on(j.z), at: add(on(j.at), [s.feet.x, s.feet.y, base]) });
        let turn = |v: V| vec2(v[0], v[1] * ct - v[2] * st);
        let ways = joints.map(|j| (turn(j.x), turn(j.y), turn(j.z)));
        let mut points: Vec<Vec3> = Vec::new();
        for p in &self.parts {
            points.clear();
            points.extend(p.points.iter().zip(&p.binds).map(|(at, b)| Vec3::from(carry(&shown, *at, b))));
            let lamp = p.mark();
            out.solid(&points, p.corners.len(), &p.faces, |i| p.corners[i as usize].0, |i, position| {
                let (at, normal, uv) = p.corners[i as usize];
                let mut n = Vec2::ZERO;
                for (j, w) in p.binds[at as usize].iter().take_while(|b| b.1 > 0.0) {
                    let (x, y, z) = ways[*j as usize];
                    n += (x * normal[0] + y * normal[1] + z * normal[2]) * *w;
                }
                Vertex { position, uv: vec2(uv.x + lamp, uv.y + flash), color, normal: vec4(n.x, n.y, s.feet.x, s.feet.y) }
            });
        }
    }

    /// Where a place of the model is on the screen when it stands still at `feet`, `high` pixels tall, and how near.
    pub fn onto(&self, feet: Vec2, high: f32) -> impl Fn(Vec3) -> Vec3 {
        let (st, ct) = TIP.sin_cos();
        let (k, slope) = (high / self.high, st / ct);
        move |v| vec3(feet.x + v.x * k, feet.y + (v.z * slope - v.y) * k, (feet.y * FLOOR + (v.y * slope + v.z) * k) / REACH)
    }

    /// Lays it flat along the floor, away from the light.
    pub fn shade(&self, out: &mut Batch, pose: &Pose, feet: Vec2, size: Vec2, (lean, dark): (Vec2, f32)) {
        let joints = self.pose(pose);
        let k = size / self.high;
        let color: [u8; 4] = Color::new(0.0, 0.0, 0.0, dark).into();
        let mut points: Vec<Vec3> = Vec::new();
        for p in &self.parts {
            points.clear();
            points.extend(p.points.iter().zip(&p.binds).map(|(at, b)| {
                let a = carry(&joints, *at, b);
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
        let mut span = (f32::MAX, f32::MIN);
        for (c, b) in s.parts.iter().flat_map(|p| p.points.iter().zip(&p.binds)) {
            let x = carry(&joints, *c, b)[0];
            span = (span.0.min(x), span.1.max(x));
        }
        span.1 - span.0
    }

    #[test]
    fn no_dye_reaches_a_face_or_a_boot() {
        for bytes in [&include_bytes!("../models/painted/ravager.glb")[..], &include_bytes!("../models/painted/sunfist.glb")[..], &include_bytes!("../models/painted/assassin.glb")[..]] {
            let m = Solid::shaped(Glb::read(bytes).unwrap(), Fight::Strike, None);
            assert!(m.parts.iter().any(|p| p.own && p.faces.len() > 600), "a head and boots");
            let was = Solid::painting(bytes).unwrap();
            assert!(was.width == was.height && was.width.is_power_of_two(), "or browsers make no small copies");
            let mut dyed = Image { bytes: vec![7; was.bytes.len()], width: was.width, height: was.height };
            m.keep_own(&mut dyed, &was.bytes);
            let (w, side) = (usize::from(was.width), f32::from(was.width));
            for p in m.parts.iter().filter(|p| p.own) {
                for f in &p.faces {
                    let at = f.map(|i| p.corners[usize::from(i)].2 * side).iter().fold(Vec2::ZERO, |a, b| a + *b / 3.0);
                    let i = (at.y as usize * w + at.x as usize) * 4;
                    assert_eq!(dyed.bytes[i..i + 4], was.bytes[i..i + 4]);
                }
            }
            assert!(dyed.bytes.chunks(4).filter(|p| p[0] == 7 && p[1] == 7).count() * 2 > w * w, "clothes still take it");
        }
    }

    #[test]
    fn every_model_is_solid_from_every_side() {
        for (name, bytes, fight) in MODELS {
            let s = Solid::shaped(Glb::read(bytes).expect("a model"), fight, None);
            assert!(s.high > 0.5, "{name}");
            for a in [0.0, 45.0, 90.0, 135.0, 180.0, 270.0] {
                assert!(wide(&s, a) > s.high * 0.24, "{name} is only {} wide at {a}", wide(&s, a) / s.high);
            }
        }
    }

    #[test]
    fn a_gate_stands_still_with_its_fire_in_the_arch() {
        for bytes in crate::actors::GATES {
            let s = Solid::shaped(Glb::read(bytes).expect("a gate"), Fight::Cast, None);
            assert!(s.stone && s.parts.iter().any(|p| p.glow) && s.parts.iter().any(|p| !p.glow));
            let [a, b] = [0.0, 7.3].map(|time| s.pose(&Pose::still(vec2(0.0, 1.0), time))[BODY].point([0.3, 0.0, 0.1]));
            assert!(a == b && a[1].abs() < 0.01, "it sways: {a:?} {b:?}");
        }
    }

    #[test]
    fn limbs_move_in_depth() {
        for (name, bytes, fight) in MODELS {
            let s = Solid::shaped(Glb::read(bytes).expect("a model"), fight, None);
            if s.crawls || name == "hag" {
                continue; // no legs, or none that show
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
