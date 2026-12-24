//! Footwork, the same for every figure. A foot that is down stays where it was put while the body
//! passes over it, so nobody skates; then it rolls off its toes, is picked up, carried through and
//! set down heel first. All lengths are in heights of the figure.

use std::f32::consts::{PI, TAU};

use crate::rig::ease;

/// How someone moves at a given pace: `run` goes from a stroll at 0.1 to a full run at 1, and past it
/// for whoever is faster still.
#[derive(Clone, Copy, Debug)]
pub struct Stride {
    /// Ground covered for each radian of the walk.
    pub long: f32,
    /// The share of a whole step, of two feet, for which each foot is down.
    pub down: f32,
    /// 0 for a walk, 1 for a run.
    pub gallop: f32,
    /// How far the foot is ahead of the hip as it comes down, as a share of the way it then goes back.
    front: f32,
    /// How high it is carried.
    pick: f32,
}

/// Where a foot is.
#[derive(Clone, Copy, Default, Debug)]
pub struct Foot {
    /// In front of the hip.
    pub ahead: f32,
    /// The sole above the floor.
    pub up: f32,
    /// How far it is tipped onto its toes, in radians; onto the heel is below nothing.
    pub roll: f32,
}

impl Stride {
    /// `solid` figures have long legs that show; the painted ones have theirs half under cloth, and
    /// run with more air between their steps.
    pub fn new(run: f32, solid: bool) -> Self {
        let gallop = ease((run - 0.42) / 0.40);
        let mix = |walking: f32, running: f32| walking + (running - walking) * gallop;
        let slow = ease(run / 0.35);
        // Beyond a plain run the steps grow longer, not quicker, with more of each spent in the air: legs
        // that only sped up would whirr.
        let fly = 1.0 + 0.85 * (run - 1.0).max(0.0);
        let mut s = if solid {
            Self { long: (0.095 + 0.030 * slow) + 0.080 * gallop, down: mix(0.60, 0.35), gallop, front: mix(0.50, 0.38), pick: mix(0.045, 0.150) }
        } else {
            Self { long: (0.088 + 0.032 * slow) + 0.074 * gallop, down: mix(0.58, 0.26), gallop, front: mix(0.50, 0.42), pick: mix(0.035, 0.095) }
        };
        (s.long, s.down) = (s.long * fly, s.down / fly);
        s
    }

    /// A foot `since` whole steps after it came down.
    pub fn foot(&self, since: f32) -> Foot {
        let u = since.rem_euclid(1.0);
        let far = TAU * self.long * self.down;
        let (front, back) = (far * self.front, -far * (1.0 - self.front));
        // How far it is up on its toes as it leaves the floor, and onto the heel as it comes back.
        let (off, on) = (0.55 + 0.35 * self.gallop, -0.26 + 0.14 * self.gallop);
        if u < self.down {
            let q = u / self.down;
            let roll = on * (1.0 - ease(q / 0.20)) + off * ease((q - 0.55) / 0.45).powi(2);
            return Foot { ahead: front + (back - front) * q, up: 0.0, roll };
        }
        let q = (u - self.down) / (1.0 - self.down);
        // It leaves going backwards with the floor and meets it going backwards again.
        let m = -far * (1.0 - self.down) / self.down * 0.55;
        let (q2, q3) = (q * q, q * q * q);
        let ahead = (2.0 * q3 - 3.0 * q2 + 1.0) * back + (q3 - 2.0 * q2 + q) * m + (3.0 * q2 - 2.0 * q3) * front + (q3 - q2) * m;
        // Picked up quickly behind, let down gently in front.
        let up = self.pick * (PI * q.powf(0.80 - 0.10 * self.gallop)).sin().max(0.0);
        let roll = off * (1.0 - ease(q / 0.65)) + on * ease((q - 0.55) / 0.40);
        Foot { ahead, up, roll }
    }

    /// How far the hips are below where they are in someone standing, `since` whole steps after either
    /// foot came down. A walker vaults over the leg that is down; a runner sinks onto it and springs off.
    pub fn sink(&self, since: f32) -> f32 {
        let beat = (2.0 * TAU * (since - self.down * 0.5)).cos();
        let walking = 0.016 - 0.010 * beat;
        let running = 0.040 + 0.022 * beat;
        walking + (running - walking) * self.gallop
    }
}

/// Bends a leg of a thigh and a shin so that it reaches `ahead` and `below` the hip. Returns which way
/// the thigh and the shin then point: 0 straight down, up to forwards. The knee goes forwards.
pub fn bend(thigh: f32, shin: f32, ahead: f32, below: f32) -> (f32, f32) {
    let d = ahead.hypot(below).clamp((thigh - shin).abs() + 1e-3, (thigh + shin) * 0.9995);
    let way = ahead.atan2(below);
    let hip = ((thigh * thigh + d * d - shin * shin) / (2.0 * thigh * d)).clamp(-1.0, 1.0).acos();
    let foot = ((shin * shin + d * d - thigh * thigh) / (2.0 * shin * d)).clamp(-1.0, 1.0).acos();
    (way + hip, way - foot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> impl Iterator<Item = Stride> {
        (1..=46).flat_map(|i| [true, false].map(|s| Stride::new(i as f32 / 20.0, s)))
    }

    #[test]
    fn a_foot_that_is_down_goes_back_exactly_as_fast_as_the_body_goes_on() {
        for s in all() {
            let (a, b) = (s.foot(0.02), s.foot(0.02 + 0.10));
            assert!((a.ahead - b.ahead - TAU * 0.10 * s.long).abs() < 1e-4 && a.up == 0.0 && b.up == 0.0, "{s:?}");
        }
    }

    #[test]
    fn a_foot_never_jumps() {
        for s in all() {
            for i in 0..400 {
                let (a, b) = (s.foot(i as f32 / 400.0), s.foot((i + 1) as f32 / 400.0));
                assert!((a.ahead - b.ahead).abs() < 0.012 && (a.up - b.up).abs() < 0.012 && (a.roll - b.roll).abs() < 0.085, "{s:?} at {i}: {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_walker_always_has_a_foot_down_and_a_runner_does_not() {
        for solid in [true, false] {
            assert!(Stride::new(0.3, solid).down > 0.5 && Stride::new(1.0, solid).down < 0.5);
        }
    }

    #[test]
    fn a_bent_leg_reaches_where_it_is_told() {
        for (ahead, below) in [(0.0, 0.40), (0.15, 0.35), (-0.2, 0.3), (0.05, 0.2)] {
            let (t, s) = bend(0.22, 0.20, ahead, below);
            let at = (0.22 * t.sin() + 0.20 * s.sin(), 0.22 * t.cos() + 0.20 * s.cos());
            assert!((at.0 - ahead).abs() < 1e-3 && (at.1 - below).abs() < 1e-3 && t >= s, "{at:?}");
        }
    }
}
