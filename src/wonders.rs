//! The great solid things of the lobby and the ten maps, after those in their paintings, and the arch of every ordinary
//! gate. They are figures in three dimensions, sculpted by `tools/sprites/landmarks.py`.

use macroquad::prelude::*;

use crate::actors::Stage;
use crate::art::{self, alpha, glow, stamp, SHADE};
use crate::dungeon::{Lights, View};
use crate::map::Map;
use crate::solid::{Fight, Solid};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wonder {
    Fountain,
    Ribs,
    Mound,
    Spires,
    Tree,
    Shards,
}

macro_rules! solid {
    ($n:literal) => {
        include_bytes!(concat!("../models/painted/", $n, ".glb"))
    };
}

impl Wonder {
    fn bytes(self) -> &'static [u8] {
        match self {
            Wonder::Fountain => solid!("fountain"),
            Wonder::Ribs => solid!("ribs"),
            Wonder::Mound => solid!("mound"),
            Wonder::Spires => solid!("spires"),
            Wonder::Tree => solid!("deadtree"),
            Wonder::Shards => solid!("shards"),
        }
    }

    fn high(self) -> f32 {
        match self {
            Wonder::Fountain => 440.0,
            Wonder::Ribs => 250.0,
            Wonder::Mound => 250.0,
            Wonder::Spires => 380.0,
            Wonder::Tree => 380.0,
            Wonder::Shards => 320.0,
        }
    }

    /// Half of its width as it is seen.
    pub fn wide(self) -> f32 {
        match self {
            Wonder::Fountain => 205.0,
            Wonder::Ribs => 290.0,
            Wonder::Mound => 165.0,
            Wonder::Spires => 125.0,
            Wonder::Tree => 90.0,
            Wonder::Shards => 135.0,
        }
    }

    /// The round shapes nobody walks through: how far to the side, and how large.
    pub fn stops(self) -> &'static [(f32, f32)] {
        match self {
            Wonder::Fountain => &[(-50.0, 142.0), (50.0, 142.0)],
            Wonder::Ribs => &[(-210.0, 84.0), (-70.0, 100.0), (70.0, 100.0), (210.0, 84.0)],
            Wonder::Mound => &[(0.0, 128.0)],
            Wonder::Spires => &[(0.0, 100.0)],
            Wonder::Tree => &[(0.0, 44.0)],
            Wonder::Shards => &[(-30.0, 88.0), (30.0, 88.0)],
        }
    }

    /// The light it gives: height, colour and reach.
    pub fn light(self) -> Option<(f32, Color, f32)> {
        match self {
            Wonder::Fountain => Some((130.0, Color::new(0.22, 1.15, 1.00, 1.0), 620.0)),
            Wonder::Spires => Some((70.0, Color::new(0.80, 0.30, 1.50, 1.0), 420.0)),
            Wonder::Shards => Some((110.0, Color::new(0.30, 1.05, 1.15, 1.0), 460.0)),
            _ => None,
        }
    }
}

/// How high an ordinary gate stands.
const GATE: f32 = 214.0;

/// The solids of the place one is in.
pub struct WonderArt {
    gate: Solid,
    all: Vec<(Wonder, Solid)>,
}

impl WonderArt {
    pub fn new() -> Self {
        Self { gate: Solid::new(solid!("portal"), Fight::Cast), all: Vec::new() }
    }

    /// Has those of `map` ready, and lets the others go.
    pub fn enter(&mut self, map: &Map) {
        self.all.retain(|a| map.wonders.iter().any(|w| w.1 == a.0));
        for &(_, w) in &map.wonders {
            if self.all.iter().all(|a| a.0 != w) {
                self.all.push((w, Solid::new(w.bytes(), Fight::Cast)));
            }
        }
    }

    /// An ordinary gate in the colour of where it leads. Returns whether it could be drawn.
    pub fn gate(&self, stage: &mut Stage, lights: &Lights, at: Vec2, feet: Vec2, hue: Color, over: bool) -> bool {
        let c = lights.lit(WHITE, at);
        let part = |c: f32, h: f32| c.max(0.72) * (0.80 + 0.36 * h);
        stage.standing(&self.gate, feet, GATE, Color::new(part(c.r, hue.r), part(c.g, hue.g), part(c.b, hue.b), if over { 0.5 } else { 1.0 }))
    }

    pub fn draw(&self, stage: &mut Stage, view: &View, lights: &Lights, at: Vec2, which: Wonder, hero: Vec2) {
        let Some((_, solid)) = self.all.iter().find(|a| a.0 == which) else { return };
        let feet = view.screen(at);
        let (high, wide) = (which.high(), which.wide());
        stamp(SHADE, feet, vec2(wide * 1.12, wide * 0.62), 0.0, alpha(WHITE, 0.55), 0.0, 0.0);
        let behind = (hero.x - at.x).abs() < wide * 0.9 && hero.y < at.y - 12.0 && hero.y > at.y - high * 1.05;
        let c = lights.lit(WHITE, at);
        let tint = Color::new(c.r.max(0.62), c.g.max(0.62), c.b.max(0.62), if behind { 0.5 } else { 1.0 });
        stage.standing(solid, feet, high, tint);
        if let Some((up, c, _)) = which.light() {
            stage.flush();
            let size = art::depth().size(feet.y);
            let beat = 0.85 + 0.15 * (view.time * 1.7 + at.x).sin();
            glow(feet - vec2(0.0, up * size), wide * 0.95 * size, up * 1.5 * size, alpha(Color::new(c.r.min(1.0), c.g.min(1.0), c.b.min(1.0), 1.0), 0.20 * beat));
        }
    }
}
