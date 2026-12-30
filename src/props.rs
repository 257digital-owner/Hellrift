//! Barrels, crates and urns. They do not block movement; hit one to break it.

use macroquad::prelude::*;

use crate::actors::{Cast, Scenery, Stage};
use crate::art::{glow, rgb};
use crate::dungeon::{Lights, View};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    Barrel,
    Crate,
    Urn,
    Chest,
}

pub struct Prop {
    pub pos: Vec2,
    pub kind: PropKind,
    pub broken: bool,
}

impl PropKind {
    /// The colour of its splinters or shards.
    pub fn color(self) -> Color {
        match self {
            PropKind::Barrel => rgb(0.64, 0.38, 0.18),
            PropKind::Crate => rgb(0.78, 0.56, 0.28),
            PropKind::Urn => rgb(0.85, 0.46, 0.26),
            PropKind::Chest => rgb(0.80, 0.58, 0.24),
        }
    }
}

impl Prop {
    fn model(&self) -> (Scenery, f32) {
        match self.kind {
            PropKind::Barrel => (Scenery::Barrel, 0.74),
            PropKind::Crate => (Scenery::Crate, 0.78),
            PropKind::Urn => (Scenery::Urn, 0.80),
            PropKind::Chest => (Scenery::Chest, 0.90),
        }
    }
    /// How much room it takes up.
    pub fn girth(&self) -> f32 {
        match self.kind {
            PropKind::Urn => 15.0,
            PropKind::Barrel => 19.0,
            PropKind::Crate => 22.0,
            PropKind::Chest => 26.0,
        }
    }
    pub fn shadow(&self, stage: &mut Stage, cast: &Cast, view: &View, lights: &Lights) {
        let (kind, size) = self.model();
        stage.furniture_shadow(cast, kind, view.screen(self.pos) + vec2(0.0, 8.0), size, lights.away(self.pos));
    }
    pub fn draw(&self, stage: &mut Stage, cast: &Cast, view: &View) {
        let feet = view.screen(self.pos) + vec2(0.0, 8.0);
        let (kind, size) = self.model();
        stage.furniture(cast, kind, feet, size, WHITE, 1.0);
        if self.kind == PropKind::Chest {
            stage.flush();
            let beat = 0.5 + 0.5 * (view.time * 2.5).sin();
            glow(feet + vec2(0.0, -22.0), 54.0, 40.0, Color::new(1.0, 0.80, 0.30, 0.22 + 0.16 * beat));
        }
    }
}
