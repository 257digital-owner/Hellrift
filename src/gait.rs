//! How figures move: standing, walking, running, striking, dodging, reeling and falling. All of
//! it follows from a few numbers that change smoothly, so it is as smooth as the screen is fast,
//! and one movement can run into another: legs keep their stride while the arms strike.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::blows::Blow;
use crate::rig::{ease, Kind, Rig, ARM_L, ARM_R, BONES, CRAWL, FANG, FORE_L, HEAD, LEG_L, LEG_R, SACK};

/// Which side of a figure is seen, and how long it has been.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Turn {
    /// 0 the front, 1 the side, 2 the back.
    pub view: u8,
    /// Mirrored, to face left.
    pub left: bool,
    /// Seconds since either changed.
    pub age: f32,
}

impl Default for Turn {
    fn default() -> Self {
        Self { view: 0, left: false, age: 9.0 }
    }
}

impl Turn {
    /// Turns with the way a figure faces. It holds on a little to what was shown last, so that
    /// walking along the line between two views does not flicker. Someone painted from one
    /// side only just turns over.
    pub fn follow(&mut self, look: Vec2, dt: f32, round: bool) {
        const HOLD: f32 = 7.0;
        self.age = (self.age + dt).min(9.0);
        if look == Vec2::ZERO {
            return;
        }
        let turn = look.x.abs().atan2(look.y).to_degrees();
        let side = if self.view == 0 { 58.0 + HOLD } else { 58.0 - HOLD };
        let back = if self.view == 2 { 124.0 - HOLD } else { 124.0 + HOLD };
        let view = if round { u8::from(turn > side) + u8::from(turn > back) } else { 0 };
        let edge = 0.16 * look.length();
        let left = if self.left { look.x < edge } else { look.x < -edge };
        if (view, left) != (self.view, self.left) {
            *self = Self { view, left, age: 0.0 };
        }
    }
    /// For a figure that nobody keeps track of.
    pub fn toward(look: Vec2) -> Self {
        let mut t = Self::default();
        t.follow(look, 0.0, true);
        t.age = 9.0;
        t
    }
}

/// A direction on the floor as an angle: 0 towards the viewer, growing to the right.
pub fn heading(look: Vec2) -> f32 {
    look.x.atan2(look.y)
}

/// Keeps a moving figure's legs in step with the ground it covers.
#[derive(Clone, Copy, Default, Debug)]
pub struct Gait {
    pub look: Vec2,
    pub turn: Turn,
    /// Where the body has turned to so far, in radians: 0 towards the viewer, a quarter turn to the right.
    pub yaw: f32,
    pub walk: f32,
    pub run: f32,
    pub reel: f32,
    /// Leaning into a start (up) or against a stop (down).
    pub surge: f32,
    /// How hard it is turning on the run, to the right being up.
    pub bank: f32,
    /// A solid figure, which strides out as it runs. The painted ones keep an even step.
    pub solid: bool,
}

impl Gait {
    pub fn new(look: Vec2, walk: f32) -> Self {
        Self { look, turn: Turn::toward(look), yaw: heading(look), walk, ..Default::default() }
    }
    /// `vel` is how fast it is really going and `full` how fast it can; `tall` is its height in
    /// the same units. Returns whether a foot has just come down.
    pub fn tick(&mut self, look: Vec2, vel: Vec2, full: f32, tall: f32, round: bool, dt: f32) -> bool {
        if look != Vec2::ZERO {
            self.look = look.normalize();
        }
        self.turn.follow(self.look, dt, round);
        // The short way round, quickly but not at once.
        let off = (heading(self.look) - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw = (self.yaw + off * (1.0 - (-dt * 16.0).exp())).rem_euclid(TAU);
        self.reel = (self.reel - dt * 4.5).max(0.0);
        let lean = (off * self.run * 0.9).clamp(-0.6, 0.6);
        self.bank += (lean - self.bank) * (1.0 - (-dt * 9.0).exp());
        let pace = vel.length();
        let goal = if pace > 14.0 { (pace / (full * 0.92).max(1.0)).clamp(0.12, 1.0) } else { 0.0 };
        self.surge += ((goal - self.run).clamp(-1.0, 1.0) - self.surge) * (1.0 - (-dt * 10.0).exp());
        self.run += (goal - self.run) * (1.0 - (-dt * if goal > self.run { 15.0 } else { 11.0 }).exp());
        if self.run < 0.004 {
            self.run = 0.0;
            // The next step begins with the feet together.
            self.walk = (self.walk / PI).round() * PI + if self.solid { 0.0 } else { PI / 2.0 };
            return false;
        }
        // Someone who gives ground while facing the enemy steps backwards.
        let way = if vel.normalize_or_zero().dot(self.look) < -0.25 { -1.0 } else { 1.0 };
        // A footfall is when the legs are furthest apart.
        let phase = if self.solid { 0.5 } else { 0.0 };
        let was = (self.walk / PI - phase).floor();
        // Shorter steps at a slower pace, so that the feet do not slide.
        // The faster, the longer the stride, so the legs never whirr.
        let long = if self.solid { 0.125 + 0.105 * ease((self.run - 0.3) / 0.6) } else { 0.155 * self.run.sqrt().max(0.4) };
        self.walk += way * pace.max(full * 0.12) * dt / (tall * long);
        (self.walk / PI - phase).floor() != was
    }
    pub fn pose(&self, time: f32) -> Pose {
        Pose { look: self.look, turn: self.turn, yaw: self.yaw, walk: self.walk, run: self.run, swing: 0.0, step: 0, time, fallen: 0.0, dash: 0.0, reel: self.reel, tumble: 0.0, blow: Blow::Cut, surge: self.surge, bank: self.bank }
    }
}

/// How a figure is standing this frame.
#[derive(Clone, Copy)]
pub struct Pose {
    /// Direction faced, in world units.
    pub look: Vec2,
    pub turn: Turn,
    /// The same direction as an angle, for solid figures.
    pub yaw: f32,
    /// Walk-cycle angle.
    pub walk: f32,
    /// From 0, standing, to 1, at full speed.
    pub run: f32,
    /// Attack progress from 0 to 1, or 0 when not attacking.
    pub swing: f32,
    /// Which hit of the combo is playing, 0 to 2.
    pub step: u8,
    pub time: f32,
    /// How far the figure has fallen: 0 standing, 1 on the floor.
    pub fallen: f32,
    /// How deep in a dodge: 0 upright, 1 stretched out along it.
    pub dash: f32,
    /// Thrown back by a blow: 1 just now, 0 over it.
    pub reel: f32,
    /// How far round a tumbling roll has gone: 0 when not rolling, up to 1. It turns the whole picture,
    /// so it is no part of the key.
    pub tumble: f32,
    /// What kind of blow is being struck.
    pub blow: Blow,
    pub surge: f32,
    pub bank: f32,
}

impl Pose {
    pub fn still(look: Vec2, time: f32) -> Self {
        Self { look, turn: Turn::toward(look), yaw: heading(look), walk: 0.0, run: 0.0, swing: 0.0, step: 0, time, fallen: 0.0, dash: 0.0, reel: 0.0, tumble: 0.0, blow: Blow::Cut, surge: 0.0, bank: 0.0 }
    }
    /// Two poses with the same key look the same.
    pub fn key(&self) -> [u32; 11] {
        let Turn { view, left, age } = self.turn;
        [
            self.walk.to_bits(), self.run.to_bits(), self.swing.to_bits(), self.time.to_bits(), self.fallen.to_bits(),
            self.dash.to_bits(), self.reel.to_bits(), age.to_bits(), u32::from(self.step), u32::from(view), u32::from(left),
        ]
    }
}

/// What one joint does.
#[derive(Clone, Copy, Default, Debug)]
pub struct Limb {
    pub angle: f32,
    /// The elbow or the knee.
    pub bend: f32,
    pub shift: Vec2,
}

/// What the whole figure does. Angles are degrees clockwise on the screen; the figure faces
/// right, so clockwise leans forward. Lengths are in heights of the figure.
#[derive(Clone, Debug)]
pub struct Motion {
    pub angle: f32,
    pub shift: Vec2,
    pub size: Vec2,
    /// Everything above the legs, leaning from the hips.
    pub torso: f32,
    pub limbs: [Limb; BONES],
    /// The turns above as sines and cosines: each joint's angle and bend, the torso, the whole.
    pub turned: [(Vec2, Vec2); BONES],
    pub leaning: Vec2,
    pub standing: Vec2,
    /// Loose cloth: the phase of its waves, how wide they are, and how far it trails behind.
    pub billow: f32,
    pub flutter: f32,
    pub stream: f32,
    pub flicker: f32,
}

/// No turn at all, as (sine, cosine).
const RIGHT_UP: Vec2 = vec2(0.0, 1.0);

impl Motion {
    /// Works out every turn once, for the many corners that need them.
    fn settle(mut self) -> Self {
        let turn = |degrees: f32| {
            let (s, c) = degrees.to_radians().sin_cos();
            vec2(s, c)
        };
        for (to, limb) in self.turned.iter_mut().zip(&self.limbs) {
            *to = (turn(limb.angle), turn(limb.bend));
        }
        (self.leaning, self.standing) = (turn(self.torso), turn(self.angle));
        self
    }
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            angle: 0.0, shift: Vec2::ZERO, size: Vec2::ONE, torso: 0.0, limbs: [Limb::default(); BONES],
            turned: [(RIGHT_UP, RIGHT_UP); BONES], leaning: RIGHT_UP, standing: RIGHT_UP,
            billow: 0.0, flutter: 0.0, stream: 0.0, flicker: 0.0,
        }
    }
}

/// Drawn back (-1), thrown forward (+1), and home again. It starts already drawn back a good
/// way, because the game shows the first moment while a monster winds up.
fn lash(t: f32) -> f32 {
    if t < 0.20 {
        -0.75 - 0.25 * ease(t / 0.20)
    } else if t < 0.46 {
        -1.0 + 2.0 * ease((t - 0.20) / 0.26)
    } else if t < 0.62 {
        1.0
    } else {
        1.0 - ease((t - 0.62) / 0.38)
    }
}

/// How far a blow is through its sweep, and how far home again. The arm is cocked almost at
/// once, because the blow lands in the game as the swing starts; it sweeps gathering speed and
/// overshoots a little.
fn sweep(t: f32) -> (f32, f32, f32) {
    let x = ((t - 0.15) / 0.29).clamp(0.0, 1.0);
    let past = ((t - 0.44) / 0.22).clamp(0.0, 1.0);
    (ease(t / 0.09), x * x * (2.2 - 1.2 * x) + 0.05 * (past * PI).sin(), ease((t - 0.70) / 0.30))
}

/// How a figure holds itself in a pose.
pub fn motion(rig: &Rig, pose: &Pose) -> Motion {
    let mut m = Motion { flicker: TAU * pose.time * 0.6, billow: pose.time * 3.4 + pose.walk, flutter: 0.018, ..Default::default() };
    if rig.crawls {
        crawl(rig, pose, &mut m);
    } else {
        let awake = 1.0 - ease(pose.fallen * 3.0);
        let run = pose.run.clamp(0.0, 1.0) * awake;
        stand(pose, (1.0 - run) * awake, &mut m);
        if run > 0.0 {
            stride(rig, pose.walk, run, &mut m);
        }
        if pose.swing > 0.0 && pose.fallen <= 0.0 {
            match &rig.chops {
                Some(chops) => chop(rig, chops, pose, run, &mut m),
                None => maul(rig.moves[0], lash(pose.swing), &mut m),
            }
        }
        if pose.fallen > 0.0 {
            fall(ease(pose.fallen), pose.fallen, &mut m);
        }
    }
    if pose.dash > 0.0 {
        // Low and stretched out along the way, arms and cloth behind.
        let k = pose.dash;
        m.angle += 24.0 * k;
        m.size *= vec2(1.0 + 0.07 * k, 1.0 - 0.17 * k);
        m.limbs[ARM_L].angle += 34.0 * k;
        m.limbs[ARM_R].angle += 34.0 * k;
        m.limbs[LEG_L].angle += 16.0 * k;
        m.limbs[LEG_R].angle -= 14.0 * k;
        m.stream += 0.14 * k;
    }
    if pose.reel > 0.0 && pose.fallen <= 0.0 {
        let k = pose.reel;
        m.angle -= 11.0 * k;
        m.shift.x -= 0.035 * k;
        m.limbs[HEAD].angle -= 9.0 * k;
        m.limbs[ARM_L].angle -= 12.0 * k;
        m.limbs[ARM_R].angle -= 16.0 * k;
    }
    m.settle()
}

/// Breathing.
fn stand(pose: &Pose, k: f32, m: &mut Motion) {
    let a = TAU * pose.time * 0.42;
    let b = a.sin() * k;
    m.size += vec2(-0.005, 0.012) * b;
    m.limbs[ARM_L].angle += 1.6 * b;
    m.limbs[ARM_R].angle -= 1.6 * b;
    m.limbs[FORE_L].bend += 2.0 * (a - 0.7).sin() * k;
    m.limbs[HEAD].shift.y -= 0.003 * (a - 0.6).sin() * k;
    m.limbs[SACK].angle += 0.9 * (a - 1.0).sin() * k;
}

/// Walking, and running as `run` nears 1.
fn stride(rig: &Rig, walk: f32, run: f32, m: &mut Motion) {
    let (s, c) = walk.sin_cos();
    // Quick to lengthen, so that even a slow walk takes real steps.
    let long = run.sqrt();
    // Highest twice in each cycle, as one leg passes the other.
    let pass = 0.5 - 0.5 * (walk * 2.0).cos();
    m.flutter += 0.030 * run;
    m.limbs[HEAD].shift.y += 0.005 * (walk * 2.0 - 1.0).cos() * run;
    m.limbs[SACK].angle += 5.0 * (walk - 0.9).sin() * run;
    m.limbs[SACK].shift.y -= 0.018 * (0.5 - 0.5 * (walk * 2.0 - 1.4).cos()) * run;
    if rig.legs {
        let reach = 17.0 * rig.stride * long;
        let hip = -rig.hip().y;
        // The hips sink as the legs part, which keeps the foot that carries them on the floor.
        m.shift.y += hip * (1.0 - (reach * c.abs()).to_radians().cos()) * 0.92 - 0.012 * run * pass;
        m.torso += (2.0 + 5.0 * run) + 1.5 * (walk * 2.0 + 0.6).cos() * run;
        for (leg, way) in [(LEG_L, -1.0), (LEG_R, 1.0)] {
            m.limbs[leg].angle += reach * c * way - 3.0 * run;
            // The knee folds while the foot swings through, most of all early on.
            let through = (way * (walk + 0.55).sin()).max(0.0);
            m.limbs[leg].bend += (5.0 + 36.0 * rig.stride * through * through.sqrt()) * long;
        }
        m.limbs[ARM_R].angle -= 13.0 * c * long;
        m.limbs[ARM_R].bend -= (7.0 + 5.0 * c) * run;
        m.stream += (0.055 + 0.012 * (walk * 2.0).sin()) * run;
        return;
    }
    if rig.stride > 0.0 {
        // From the side, but the legs are hidden under a robe.
        m.torso += 4.0 * run;
        m.angle += (2.0 + 3.0 * run) * long;
        m.shift.y -= rig.bob * pass * run;
        m.limbs[ARM_R].angle -= 9.0 * c * long;
        // The robe swings with the knees inside it.
        m.flutter += 0.045 * run;
        m.stream += (0.05 + 0.02 * s) * run;
        return;
    }
    // From the front or behind: each foot goes towards or away from the viewer, which on the
    // screen is mostly down or up, and lifts as it comes forward.
    let ahead = if rig.facing >= 8.0 { vec2(0.10, -0.26) } else { vec2(0.42, 0.24) };
    m.angle += (if rig.facing >= 8.0 { 0.6 } else { 2.2 } + 1.6 * s) * run;
    m.shift += vec2(0.010 * s, -rig.bob * pass) * run;
    m.size += vec2(-0.006, 0.012) * pass * run;
    for (leg, way) in [(LEG_L, 1.0), (LEG_R, -1.0)] {
        let lift = (-way * s).max(0.0);
        m.limbs[leg].shift += (ahead * (0.17 * c * way) - vec2(0.0, 0.075 * lift)) * long;
        m.limbs[leg].angle += 2.5 * way * s * long;
    }
    m.limbs[ARM_L].angle -= 8.0 * c * long;
    m.limbs[ARM_R].angle += 8.0 * c * long;
    m.limbs[FORE_L].bend -= 4.0 * c * long;
}

/// A hero's blow. While running the legs go on running.
fn chop(rig: &Rig, chops: &[[Option<crate::rig::Chop>; 2]; 3], pose: &Pose, run: f32, m: &mut Motion) {
    let kind = rig.moves[(pose.step as usize).min(2)];
    let (on, go, home) = sweep(pose.swing);
    let still = on * (1.0 - home);
    let (w, h) = ((1.0 - go) * still, go * still);
    let heavy = if kind == Kind::Both { 1.6 } else { 1.0 } * rig.lean;
    let twist = (-9.0 * w + 13.0 * h) * heavy;
    if rig.legs {
        // From the hips, with the feet braced.
        m.torso += twist * 0.75;
        m.angle += twist * 0.35;
    } else {
        m.angle += twist;
    }
    m.shift.x += (-0.035 * w + 0.095 * h) * heavy;
    m.size += vec2(-0.015 * w + 0.045 * h, (0.035 * w - 0.065 * h) * heavy);
    m.flutter += 0.022 * still;
    m.stream += (0.05 * h - 0.05 * w) * rig.lean;
    if let Some(sides) = chops.get(kind as usize) {
        for (arm, turn) in [ARM_L, ARM_R].into_iter().zip(sides) {
            let Some(((a0, e0), (a1, e1))) = *turn else { continue };
            // An arm that came over the top finishes its circle on the way home.
            let back = |to: f32| if to > 180.0 { 360.0 } else { 0.0 };
            let along = |from: f32, to: f32| {
                let now = from * on + (to - from) * go;
                now + (back(to) - now) * home
            };
            // What the arm did in walking fades while it strikes.
            m.limbs[arm].angle = m.limbs[arm].angle * (1.0 - still) + along(a0, a1);
            m.limbs[arm].bend = m.limbs[arm].bend * (1.0 - still) + along(e0, e1);
        }
    }
    let brace = 1.0 - run;
    if rig.legs {
        m.limbs[LEG_R].angle += (-17.0 * h + 5.0 * w) * brace;
        m.limbs[LEG_L].angle += (17.0 * h - 6.0 * w) * brace;
        m.limbs[LEG_L].bend += 14.0 * h * brace;
    } else {
        let brace = brace * if rig.facing >= 8.0 { 0.4 } else { 1.0 };
        m.limbs[LEG_R].angle -= 9.0 * h * brace;
        m.limbs[LEG_R].shift.x += 0.045 * h * brace;
        m.limbs[LEG_L].angle += 9.0 * h * brace;
        m.limbs[LEG_L].shift.x -= 0.040 * h * brace;
    }
    m.limbs[HEAD].shift.y += 0.012 * h;
}

/// A monster's blow; `k` is how far back or forward it is.
fn maul(kind: Kind, k: f32, m: &mut Motion) {
    let (w, h) = ((-k).max(0.0), k.max(0.0));
    m.angle += -8.0 * w + 12.0 * h;
    m.shift.x += -0.022 * w + 0.075 * h;
    m.size += vec2(-0.012 * w + 0.040 * h, 0.022 * w - 0.050 * h);
    let limb = |m: &mut Motion, i: usize, back: f32, out: f32| m.limbs[i].angle += back * w + out * h;
    match kind {
        Kind::Right => {
            limb(m, ARM_R, -44.0, 30.0);
            limb(m, ARM_L, 8.0, -6.0);
        }
        Kind::Left => {
            limb(m, ARM_L, 40.0, -40.0);
            limb(m, ARM_R, -8.0, 6.0);
        }
        Kind::Both | Kind::Bite => {
            limb(m, ARM_R, -52.0, 24.0);
            limb(m, ARM_L, 46.0, -30.0);
            m.angle += -3.0 * w + 4.0 * h;
        }
    }
    m.limbs[LEG_R].shift.x += 0.022 * h;
    m.limbs[LEG_L].shift.x -= 0.022 * h;
    m.limbs[HEAD].shift.y += 0.012 * h;
    m.limbs[SACK].angle += -8.0 * w + 8.0 * h;
}

/// Over onto the back.
fn fall(e: f32, t: f32, m: &mut Motion) {
    m.angle -= 80.0 * e;
    // A small bounce as the back meets the floor.
    let land = ((t - 0.78) / 0.22).clamp(0.0, 1.0);
    m.shift += vec2(0.34 * e, -0.07 * e - 0.05 * (PI * t.min(1.0)).sin() - 0.018 * (land * PI).sin());
    m.size *= vec2(1.0 + 0.02 * e, 1.0 - 0.12 * e);
    m.limbs[ARM_L].angle -= 40.0 * e;
    m.limbs[ARM_R].angle += 12.0 * e;
    m.limbs[HEAD].angle -= 14.0 * e;
    m.limbs[LEG_R].angle -= 16.0 * e;
    m.limbs[LEG_L].bend += 24.0 * e;
    m.limbs[SACK].angle += 16.0 * e;
}

/// A many-legged thing: its legs step in turn, it rears and snaps forward to bite, and it goes
/// down flat with its legs drawn in.
fn crawl(rig: &Rig, pose: &Pose, m: &mut Motion) {
    let run = pose.run.clamp(0.0, 1.0);
    let b = (TAU * pose.time * 0.6).sin();
    m.size.y += 0.014 * b;
    m.limbs[SACK].angle += 1.6 * b;
    m.limbs[FANG].angle += 4.0 * b;
    m.limbs[FANG + 1].angle -= 4.0 * b;
    let a = pose.walk;
    m.shift.y -= rig.bob * (0.5 - 0.5 * (a * 4.0).cos()) * run;
    m.angle += 1.5 * a.sin() * run;
    m.limbs[SACK].angle += 2.5 * (a * 2.0 - 0.8).sin() * run;
    for i in 0..6 {
        // Three and three, each a little after the one in front.
        let way = if i % 2 == 0 { 1.0 } else { -1.0 };
        let q = a * 2.0 + (i / 2) as f32 * 0.5;
        m.limbs[CRAWL + i].angle += 11.0 * way * q.cos() * run;
        m.limbs[CRAWL + i].shift.y -= (way * q.sin()).max(0.0) * 0.06 * run;
    }
    if pose.swing > 0.0 {
        let k = lash(pose.swing);
        let (w, h) = ((-k).max(0.0), k.max(0.0));
        m.angle += -14.0 * w + 11.0 * h;
        m.shift += vec2(-0.05 * w + 0.16 * h, -0.05 * w);
        m.size.y += 0.04 * w - 0.06 * h;
        m.limbs[FANG].angle += 34.0 * w - 16.0 * h;
        m.limbs[FANG + 1].angle += -30.0 * w + 14.0 * h;
        for (i, turn) in [(4, -30.0), (5, -18.0), (3, 16.0)] {
            m.limbs[CRAWL + i].angle += turn * w - 0.3 * turn * h;
        }
    }
    if pose.fallen > 0.0 {
        let e = ease(pose.fallen);
        m.size *= vec2(1.0 + 0.08 * e, 1.0 - 0.45 * e);
        m.angle -= 8.0 * e;
        for i in 0..6 {
            m.limbs[CRAWL + i].angle += if i < 3 { 22.0 } else { -22.0 } * e;
        }
        m.limbs[SACK].angle += 8.0 * e;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(degrees: i32) -> Vec2 {
        let a = (degrees as f32).to_radians();
        vec2(a.sin(), a.cos())
    }

    #[test]
    fn a_hero_turns_with_the_way_they_face() {
        for (degrees, view, left) in [(0, 0, false), (45, 0, false), (90, 1, false), (270, 1, true), (225, 2, true), (180, 2, false), (315, 0, true)] {
            let t = Turn::toward(at(degrees));
            assert_eq!((t.view, t.left), (view, left), "{degrees}");
        }
    }

    #[test]
    fn a_wobble_does_not_turn_the_hero_back_and_forth() {
        for degrees in 0..360 {
            let mut t = Turn::toward(at(degrees));
            t.follow(at(degrees - 4), 0.02, true);
            t.follow(at(degrees + 4), 0.02, true);
            let settled = t;
            t.follow(at(degrees - 4), 0.02, true);
            assert_eq!((t.view, t.left), (settled.view, settled.left), "{degrees}");
        }
    }
}
