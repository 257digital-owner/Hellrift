//! The five areas of the dungeon and their colours. Visual only.

use macroquad::prelude::*;

use crate::art::rgb;
use crate::game::WORLD;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Hall,
    Crypt,
    Forge,
    Grotto,
    Shrine,
}

pub const ZONES: [Zone; 5] = [Zone::Hall, Zone::Crypt, Zone::Forge, Zone::Grotto, Zone::Shrine];

pub struct Theme {
    pub name: &'static str,
    pub stone: Color,
    pub stone_alt: Color,
    pub mortar: Color,
    /// Light rising from between the flagstones; alpha is how strong it is.
    pub seam: Color,
    pub ambient: [f32; 3],
    /// Outer and inner colours of this area's fires, and the light they throw.
    pub flame: Color,
    pub core: Color,
    pub light: Color,
    /// Middle and edge colours of its pools.
    pub deep: Color,
    pub shallow: Color,
    /// Drifting motes and the area's accent colour.
    pub mote: Color,
}

static HALL: Theme = Theme {
    name: "THE SUMMONING HALL",
    stone: rgb(0.54, 0.40, 0.74),
    stone_alt: rgb(0.70, 0.52, 0.36),
    mortar: rgb(0.17, 0.09, 0.26),
    seam: Color::new(0.62, 0.30, 1.00, 0.16),
    ambient: [0.44, 0.36, 0.66],
    flame: rgb(1.00, 0.40, 0.04),
    core: rgb(1.00, 0.92, 0.45),
    light: rgb(1.00, 0.60, 0.20),
    deep: rgb(0.02, 0.10, 0.40),
    shallow: rgb(0.10, 0.45, 0.85),
    mote: rgb(0.85, 0.70, 1.00),
};
static CRYPT: Theme = Theme {
    name: "THE FLOODED CRYPT",
    stone: rgb(0.22, 0.56, 0.66),
    stone_alt: rgb(0.30, 0.46, 0.76),
    mortar: rgb(0.02, 0.15, 0.20),
    seam: Color::new(0.10, 0.90, 1.00, 0.22),
    ambient: [0.30, 0.54, 0.70],
    flame: rgb(0.05, 0.55, 1.00),
    core: rgb(0.75, 1.00, 1.00),
    light: rgb(0.15, 0.75, 1.00),
    deep: rgb(0.00, 0.20, 0.30),
    shallow: rgb(0.05, 0.78, 0.76),
    mote: rgb(0.45, 0.95, 1.00),
};
static FORGE: Theme = Theme {
    name: "THE EMBER FORGE",
    stone: rgb(0.44, 0.27, 0.26),
    stone_alt: rgb(0.56, 0.32, 0.20),
    mortar: rgb(0.24, 0.06, 0.02),
    seam: Color::new(1.00, 0.42, 0.02, 1.00),
    ambient: [0.66, 0.40, 0.34],
    flame: rgb(1.00, 0.30, 0.00),
    core: rgb(1.00, 0.95, 0.35),
    light: rgb(1.00, 0.45, 0.05),
    deep: rgb(1.00, 0.66, 0.06),
    shallow: rgb(0.86, 0.14, 0.02),
    mote: rgb(1.00, 0.60, 0.15),
};
static GROTTO: Theme = Theme {
    name: "THE VENOM GROTTO",
    stone: rgb(0.32, 0.60, 0.26),
    stone_alt: rgb(0.50, 0.58, 0.20),
    mortar: rgb(0.05, 0.17, 0.04),
    seam: Color::new(0.45, 1.00, 0.10, 0.30),
    ambient: [0.36, 0.62, 0.34],
    flame: rgb(0.20, 0.85, 0.05),
    core: rgb(0.90, 1.00, 0.55),
    light: rgb(0.35, 1.00, 0.20),
    deep: rgb(0.08, 0.28, 0.02),
    shallow: rgb(0.50, 0.95, 0.05),
    mote: rgb(0.65, 1.00, 0.25),
};
static SHRINE: Theme = Theme {
    name: "THE BLOOD SHRINE",
    stone: rgb(0.66, 0.22, 0.32),
    stone_alt: rgb(0.54, 0.22, 0.48),
    mortar: rgb(0.24, 0.01, 0.05),
    seam: Color::new(1.00, 0.04, 0.16, 0.34),
    ambient: [0.66, 0.30, 0.44],
    flame: rgb(0.95, 0.02, 0.22),
    core: rgb(1.00, 0.62, 0.72),
    light: rgb(1.00, 0.12, 0.32),
    deep: rgb(0.20, 0.00, 0.02),
    shallow: rgb(0.72, 0.01, 0.07),
    mote: rgb(1.00, 0.35, 0.45),
};

pub fn theme(z: Zone) -> &'static Theme {
    match z {
        Zone::Hall => &HALL,
        Zone::Crypt => &CRYPT,
        Zone::Forge => &FORGE,
        Zone::Grotto => &GROTTO,
        Zone::Shrine => &SHRINE,
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much each zone contributes at `p`, in `ZONES` order; they add up to one.
/// The hall fills the middle and the other four take a quarter of the map each.
pub fn weights(p: Vec2) -> [f32; 5] {
    let d = p - vec2(WORLD / 2.0, WORLD / 2.0);
    let hall = smooth((620.0 - d.length()) / 200.0);
    let east = smooth(d.x / 220.0 + 0.5);
    let south = smooth(d.y / 220.0 + 0.5);
    let rest = 1.0 - hall;
    [
        hall,
        rest * (1.0 - east) * (1.0 - south),
        rest * east * (1.0 - south),
        rest * (1.0 - east) * south,
        rest * east * south,
    ]
}

/// The zone that dominates at `p`.
pub fn at(p: Vec2) -> Zone {
    let w = weights(p);
    let mut best = 0;
    for i in 1..5 {
        if w[i] > w[best] {
            best = i;
        }
    }
    ZONES[best]
}

/// A colour taken from each nearby zone's theme and mixed by weight.
pub fn blend(p: Vec2, pick: impl Fn(&Theme) -> Color) -> Color {
    let mut out = Color::new(0.0, 0.0, 0.0, 0.0);
    for (i, k) in weights(p).into_iter().enumerate() {
        if k > 0.0 {
            let c = pick(theme(ZONES[i]));
            out.r += c.r * k;
            out.g += c.g * k;
            out.b += c.b * k;
            out.a += c.a * k;
        }
    }
    out
}

/// The unlit base colour of everything at `p`.
pub fn ambient(p: Vec2) -> [f32; 3] {
    let c = blend(p, |t| Color::new(t.ambient[0], t.ambient[1], t.ambient[2], 1.0));
    [c.r, c.g, c.b]
}
