//! Champions and Guardians as solid models. Each is a painted skin over joints, read from a GLB
//! file that `tools/sculpt` makes from a sheet of paintings. It is posed afresh every frame, turned to
//! where the figure faces, and drawn corner by corner with real depth, so that limbs pass in front of
//! and behind the body and figures in front of and behind each other.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::art::Batch;
use crate::blows::Blow;
use crate::gait::Pose;
use crate::glb::{add, dot, sub, Glb, Place, V};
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
    /// It has no legs to walk on.
    crawls: bool,
    /// Its first two spare limbs are wings.
    winged: bool,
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
    t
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
}

impl Solid {
    /// Reads a model as `tools/sculpt` makes them.
    pub fn new(bytes: &[u8], fight: Fight) -> Self {
        let glb = Glb::read(bytes).expect("a model is damaged");
        let texture = glb.painting.as_ref().map(|b| canvas(&crate::art::picture(b)));
        Self::shaped(glb, fight, texture)
    }

    /// The same with the painting ready, or without one where there is no screen to load it for.
    fn shaped(glb: Glb, fight: Fight, texture: Option<Texture2D>) -> Self {
        let slot: Vec<usize> = glb.joints.iter().map(|(n, _)| bone(n)).collect();
        let mut pivot = [[0.0; 3]; JOINTS];
        for (i, (_, at)) in slot.iter().zip(&glb.joints) {
            pivot[*i] = *at;
        }
        let has = |i: usize| slot.contains(&i);
        let parts: Vec<Part> = glb.pieces.into_iter().map(|p| {
            // Corners that touch share a point only if the same joints carry them.
            let mut seen = std::collections::HashMap::new();
            let (mut points, mut binds, mut corners) = (Vec::new(), Vec::new(), Vec::new());
            for (c, b) in p.corners.iter().zip(&p.binds) {
                let b = b.map(|(j, w)| (slot.get(usize::from(j)).copied().unwrap_or(BODY) as u8, w));
                let key = (c.at.map(|v| (v * 4096.0).round() as i32), b.map(|(j, w)| (j, (w * 64.0) as u8)));
                let i = *seen.entry(key).or_insert_with(|| {
                    points.push(c.at);
                    binds.push(b);
                    points.len() as u16 - 1
                });
                corners.push((i, c.normal, c.uv));
            }
            let outline = p.faces.iter().map(|f| f.map(|i| corners[i as usize].0)).filter(|[a, b, c]| a != b && b != c && a != c).collect();
            Part { corners, points, binds, outline, faces: p.faces, glow: p.glow > 0.0 }
        }).collect();
        let tip = [0, 1].map(|s| {
            let from = pivot[HELD[s]];
            // The end that is up counts for more: a spear is long below the hand as well.
            let far = |c: V| dot(sub(c, from), sub(c, from)) * if c[1] > from[1] { 2.5 } else { 1.0 };
            parts.iter().flat_map(|p| p.points.iter().zip(&p.binds)).filter(|(_, b)| usize::from(b[0].0) == HELD[s]).map(|(p, _)| *p).max_by(|a, b| far(*a).total_cmp(&far(*b)))
        });
        let hip = if has(LEG[0]) { pivot[LEG[0]][1] } else { pivot[BODY][1] };
        Self { parts, pivot, high: 1.9, hip, fight, tip, texture, crawls: !has(LEG[0]), winged: has(LEG[0]) && has(CRAWL) }
    }

    /// The painting in a model's file.
    pub fn painting(bytes: &[u8]) -> Option<Image> {
        Glb::read(bytes)?.painting.map(|b| crate::art::picture(&b))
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
        let crawls = self.crawls;
        if self.winged {
            // Folded a little at rest, and beating harder on the move and in a blow.
            let beat = (t * (2.2 + 5.0 * run)).sin();
            for (i, k) in [(0, 1.0), (1, -1.0)] {
                turn[CRAWL + i][1] += k * (0.30 + (0.13 + 0.22 * run) * beat);
                turn[CRAWL + i][2] += k * 0.10 * beat;
            }
        }
        if crawls {
            // It hangs in the air: arms curling, shards circling it.
            for i in 0..6 {
                let a = t * 1.5 + i as f32 * 1.35;
                turn[CRAWL + i][2] += 0.17 * a.sin();
                turn[CRAWL + i][0] += 0.20 * (a * 0.8).cos() + 0.45 * run;
            }
            turn[CRAWL + 6][1] = (t * 0.45).rem_euclid(TAU);
            turn[BODY][0] += 0.05 * (t * 1.1).sin() + 0.14 * run;
            lift += 0.26 + 0.05 * (t * 1.7).sin();
        }

        if pose.swing > 0.0 && pose.fallen <= 0.0 {
            let (mut d, mut r) = ([[0.0; 3]; JOINTS], [0.0; 3]);
            self.blow(pose, &mut d, &mut r, &mut lift);
            // Whoever holds their weapon in the left hand does it all the other way round.
            let left = self.tip[1].is_none() && self.tip[0].is_some() && self.fight == Fight::Strike;
            let k = if left { -1.0 } else { 1.0 };
            if left {
                for [a, b] in [ARM, FORE, HELD, LEG, SHIN] {
                    d.swap(a, b);
                }
            }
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
            out[i] = out[if self.winged { CHEST } else { BODY }].then(&own(i));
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
            Fight::Strike => match pose.blow {
                // Both arms, from over the head to the ground.
                Blow::Smash | Blow::Fan | Blow::Great => {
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
                Blow::Thrust | Blow::Shot => {
                    let s = 1;
                    turn[ARM[s]][0] -= go(-0.75, 1.62);
                    turn[FORE[s]][0] -= go(1.90, 0.02);
                    // The empty-handed point nothing, and the left-handed have theirs swapped later.
                    turn[HELD[s]][0] += if self.tip.iter().any(Option::is_some) { 1.45 * on } else { 0.0 };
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

    /// Puts it all into the batch, every point carried by up to four joints. What faces away from the
    /// viewer is left out.
    pub fn draw(&self, out: &mut Batch, pose: &Pose, s: &Showing) {
        let joints = self.pose(pose);
        let (st, ct) = TIP.sin_cos();
        let k = s.size / self.high;
        if let Some(t) = &self.texture {
            out.onto(t);
        }
        let flash = 10.0 * (s.flash.clamp(0.0, 1.0) * 10.0).round();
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
            let lamp = if p.glow { 4.0 } else { 0.0 };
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
    fn limbs_move_in_depth() {
        for (name, bytes, fight) in MODELS {
            let s = Solid::shaped(Glb::read(bytes).expect("a model"), fight, None);
            if fight == Fight::Bite || name == "hag" {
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
