//! Pillars, tombs, crystals and other things that stand about the dungeon.

use macroquad::prelude::*;

use crate::actors::{Cast, Scenery, Stage};
use crate::art::{alpha, glow, stamp, unit, EMBER, STAR};
use crate::dungeon::{Lights, View};
use crate::zones::{theme, Zone};

pub struct Monument {
    pub pos: Vec2,
    pub kind: Scenery,
    /// How close anything can get. Zero for things lying flat.
    pub radius: f32,
}

impl Scenery {
    /// How close a body can come to it; zero for things that can be walked over.
    pub fn girth(self) -> f32 {
        use Scenery::{Anvil, Bones, Bookshelf, Candelabra, Candles, Crucible, Crystals, Fern, Font, Lamp, Mushrooms, Skulls, Stalagmite, Statue, Tomb};
        match self {
            // Loose bones and ferns are stepped through; everything that stands up stops whoever walks into it.
            Bones | Fern => 0.0,
            Candles => 14.0,
            Candelabra | Lamp => 18.0,
            Skulls => 25.0,
            Tomb => 48.0,
            Bookshelf => 38.0,
            Stalagmite | Crystals => 40.0,
            Mushrooms => 34.0,
            Crucible | Font | Anvil | Statue => 36.0,
            _ => 32.0,
        }
    }

    fn size(self) -> f32 {
        use Scenery::{Bones, Boiler, Candles, Column, Crystals, Fern, Mushrooms, Obelisk, Pillar, Skulls, Stalagmite, Statue, Tomb};
        match self {
            Pillar | Obelisk => 0.95,
            Column | Boiler | Statue => 0.98,
            Tomb => 0.95,
            Mushrooms | Stalagmite | Crystals => 0.92,
            Bones | Skulls => 0.70,
            Fern | Candles => 0.72,
            _ => 0.84,
        }
    }

    /// Tall enough to hide somebody standing behind it.
    fn tall(self) -> bool {
        use Scenery::{Boiler, Bookshelf, Column, Mushrooms, Obelisk, Pillar, Sarcophagus, Stalagmite, Statue};
        matches!(self, Pillar | Column | Boiler | Obelisk | Statue | Bookshelf | Sarcophagus | Mushrooms | Stalagmite)
    }

    /// The light it gives: height, colour, reach, and the size of its flame if it burns.
    pub fn light(self, zone: Zone) -> Option<(f32, Color, f32, f32)> {
        let t = theme(zone);
        let c = |v: [f32; 3], k: f32| Color::new(v[0] * k, v[1] * k, v[2] * k, 1.0);
        match self {
            Scenery::Brazier => Some((56.0, c(t.light, 0.95), 370.0, 1.15)),
            Scenery::Candelabra => Some((95.0, c([1.6, 1.0, 0.45], 0.55), 250.0, 0.0)),
            Scenery::Candles => Some((34.0, c([1.6, 1.0, 0.45], 0.55), 220.0, 0.0)),
            Scenery::Lamp => Some((86.0, c(t.light, 0.70), 290.0, 0.0)),
            Scenery::Crucible => Some((62.0, c([2.0, 0.95, 0.25], 0.75), 280.0, 0.0)),
            Scenery::Boiler => Some((42.0, c([2.0, 0.80, 0.20], 0.50), 220.0, 0.0)),
            Scenery::Mushrooms => Some((78.0, c([0.35, 1.30, 1.30], 0.70), 290.0, 0.0)),
            Scenery::Crystals => Some((46.0, c(Self::gleam(zone), 0.80), 300.0, 0.0)),
            Scenery::Obelisk => Some((80.0, c([1.6, 0.18, 0.26], 0.50), 230.0, 0.0)),
            Scenery::Font => Some((52.0, c([1.6, 0.14, 0.20], 0.60), 240.0, 0.0)),
            _ => None,
        }
    }

    /// The colour of a region's crystals.
    fn gleam(zone: Zone) -> [f32; 3] {
        match zone {
            Zone::Hall => [0.95, 0.45, 1.60],
            Zone::Crypt => [0.30, 1.10, 1.50],
            Zone::Forge => [1.80, 0.80, 0.25],
            Zone::Grotto => [0.40, 1.50, 0.95],
            Zone::Shrine => [1.70, 0.25, 0.40],
            Zone::Frost => [0.60, 1.00, 1.70],
            Zone::Crater => [1.05, 0.38, 1.80],
            Zone::Throne => [1.90, 0.30, 0.22],
            Zone::Bone => [1.70, 0.24, 0.20],
            Zone::Coast => [0.22, 1.25, 1.45],
            Zone::Glass => [1.85, 1.05, 0.28],
            Zone::Sky => [1.10, 0.48, 1.80],
            Zone::Heath | Zone::Mire | Zone::Chalk => [0.25, 1.15, 1.05],
            Zone::Cinder => [1.90, 0.34, 0.24],
            Zone::Sand => [1.75, 1.10, 0.40],
            Zone::Storm => [1.00, 0.62, 1.70],
            Zone::Marrow => [1.10, 0.62, 1.30],
            Zone::Library => [0.40, 1.55, 0.60],
            Zone::Mine => [0.34, 0.95, 1.80],
            Zone::Isle => [1.20, 0.40, 1.70],
        }
    }
}

impl Monument {
    fn tint(&self, zone: Zone) -> Color {
        let v = match (self.kind, zone) {
            (Scenery::Crystals, z) => Scenery::gleam(z).map(|v| (v * 0.62 + 0.10).min(1.0)),
            (Scenery::Statue | Scenery::Column, Zone::Hall) => [0.86, 0.76, 1.0],
            (Scenery::Statue | Scenery::Column | Scenery::Tomb | Scenery::Sarcophagus, Zone::Crypt) => [0.74, 0.98, 1.0],
            (Scenery::Statue | Scenery::Column, Zone::Shrine) => [1.0, 0.64, 0.66],
            (Scenery::Statue | Scenery::Column | Scenery::Sarcophagus, Zone::Frost) => [0.80, 0.92, 1.0],
            (Scenery::Pillar | Scenery::Column, Zone::Crater) => [0.80, 0.66, 0.58],
            (Scenery::Statue | Scenery::Column, Zone::Throne) => [0.62, 0.50, 0.50],
            (Scenery::Statue | Scenery::Column | Scenery::Sarcophagus | Scenery::Tomb, Zone::Bone) => [0.96, 0.80, 0.70],
            (Scenery::Statue | Scenery::Column, Zone::Coast) => [0.56, 0.72, 0.80],
            (Scenery::Statue | Scenery::Column | Scenery::Sarcophagus | Scenery::Tomb, Zone::Sand) => [1.0, 0.82, 0.58],
            (Scenery::Statue | Scenery::Column | Scenery::Tomb, Zone::Storm) => [0.62, 0.72, 0.80],
            (Scenery::Statue | Scenery::Pillar, Zone::Library) => [0.84, 0.96, 0.88],
            (Scenery::Fern, Zone::Marrow) => [0.62, 0.70, 0.62],
            (Scenery::Fern, Zone::Heath | Zone::Cinder) => [0.80, 0.50, 0.32],
            (Scenery::Fern, Zone::Mire | Zone::Chalk) => [0.52, 0.52, 0.48],
            (Scenery::Stalagmite, _) => [0.84, 1.0, 0.86],
            _ => [1.0; 3],
        };
        Color::new(v[0], v[1], v[2], 1.0)
    }

    pub fn shadow(&self, stage: &mut Stage, cast: &Cast, view: &View, lights: &Lights) {
        let feet = view.screen(self.pos) + vec2(0.0, 12.0);
        stage.furniture_shadow(cast, self.kind, feet, self.kind.size(), lights.away(self.pos));
    }

    /// `hero` lets tall things fade while the hero is behind them.
    pub fn draw(&self, stage: &mut Stage, cast: &Cast, view: &View, zone: Zone, hero: Vec2) {
        let feet = view.screen(self.pos) + vec2(0.0, 12.0);
        let behind = self.kind.tall()
            && (hero.x - self.pos.x).abs() < 58.0
            && (self.pos.y - 175.0..self.pos.y).contains(&hero.y);
        stage.furniture(cast, self.kind, feet, self.kind.size(), self.tint(zone), if behind { 0.42 } else { 1.0 });
    }

    /// Flames, gleams and the like, drawn over the figures.
    pub fn shine(&self, view: &View, zone: Zone, salt: u32) {
        let feet = view.screen(self.pos) + vec2(0.0, 12.0);
        let t = view.time;
        let beat = 0.5 + 0.5 * (t * 1.6 + salt as f32).sin();
        let depth = view.depth();
        let at = |x: f32, y: f32| depth.raise(feet, y) + vec2(x * depth.size(feet.y), 0.0);
        let warm = Color::new(1.0, 0.66, 0.26, 0.55);
        match self.kind {
            Scenery::Candelabra => {
                for (x, y) in [(20.5, 86.0), (10.0, 85.0), (-0.5, 84.5), (-11.0, 77.0), (-21.5, 70.0)] {
                    let p = at(x, y);
                    let flick = 1.0 + 0.25 * (t * 13.0 + x * 2.1).sin();
                    glow(p, 15.0 * flick, 15.0 * flick, warm);
                }
                glow(at(0.0, 80.0), 70.0, 58.0, alpha(warm, 0.24));
            }
            Scenery::Candles => {
                for (x, y) in [(-1.5, 25.0), (10.0, 22.0), (-8.6, 11.5), (20.0, 11.5), (12.0, 9.5), (1.0, 4.0)] {
                    let flick = 1.0 + 0.25 * (t * 12.0 + x).sin();
                    glow(at(x, y), 11.0 * flick, 11.0 * flick, warm);
                }
                glow(at(0.0, 18.0), 52.0, 38.0, alpha(warm, 0.22));
            }
            Scenery::Lamp => {
                let c = theme(zone).flame;
                glow(at(21.0, 83.0), 46.0, 46.0, alpha(c, 0.55));
                glow(at(21.0, 83.0), 13.0, 13.0, alpha(WHITE, 0.6));
            }
            Scenery::Crucible | Scenery::Font => {
                let c = if self.kind == Scenery::Font { Color::new(1.0, 0.10, 0.16, 0.45) } else { Color::new(1.0, 0.50, 0.10, 0.65) };
                glow(at(0.0, 46.0), 54.0, 32.0, alpha(c, c.a * (0.75 + 0.25 * beat)));
            }
            Scenery::Boiler => glow(at(16.0, 14.0), 30.0, 24.0, Color::new(1.0, 0.45, 0.10, 0.45 + 0.2 * beat)),
            Scenery::Mushrooms => {
                for (x, y, r) in [(-4.0, 92.0, 56.0), (48.0, 72.0, 38.0), (-34.0, 38.0, 38.0), (30.0, 12.0, 24.0)] {
                    glow(at(x, y), r, r * 0.8, Color::new(0.25, 0.85, 1.0, 0.26 + 0.12 * beat));
                }
            }
            Scenery::Crystals => {
                let [r, g, b] = Scenery::gleam(zone).map(|v| v.min(1.0));
                glow(at(0.0, 44.0), 66.0, 56.0, Color::new(r, g, b, 0.30 + 0.14 * beat));
                // A glint that wanders over the facets.
                let k = (t * 0.45 + unit(salt, 4) * 7.0).fract();
                if k < 0.28 {
                    let s = (k / 0.28 * std::f32::consts::PI).sin();
                    stamp(STAR, at(-16.0 + 40.0 * unit(salt + (t * 0.45) as u32, 5), 30.0 + 42.0 * unit(salt + (t * 0.45) as u32, 6)), vec2(17.0, 17.0) * s, 0.0, Color::new(1.0, 1.0, 1.0, 0.8 * s), 1.0, 0.5);
                }
            }
            Scenery::Obelisk => glow(at(8.0, 64.0), 30.0, 66.0, Color::new(1.0, 0.12, 0.20, 0.22 + 0.18 * beat)),
            Scenery::Anvil => glow(at(5.0, 41.0), 28.0, 19.0, Color::new(1.0, 0.48, 0.10, 0.35)),
            Scenery::Brazier => {
                for i in 0..3u32 {
                    let k = (t * 0.55 + unit(salt, i)).fract();
                    let p = at((unit(salt, i + 9) - 0.5) * 36.0 + (t * 3.0 + i as f32).sin() * 5.0, 70.0 + k * 90.0);
                    stamp(EMBER, p, vec2(3.4, 3.4), 0.0, alpha(theme(zone).flame, 0.9 * (1.0 - k)), 1.0, 1.0);
                }
            }
            _ => {}
        }
    }
}
