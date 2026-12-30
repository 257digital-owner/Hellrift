//! The regions of the Rift and their colours.

use macroquad::prelude::*;

use crate::art::rgb;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Hall,
    Crypt,
    Forge,
    Grotto,
    Shrine,
    /// The frozen cathedral.
    Frost,
    /// The crater, split by the Rift.
    Crater,
    /// The throne of the Rift.
    Throne,
    /// The catacombs, grown through with red roots.
    Bone,
    /// The black coast.
    Coast,
    /// The desert that melted into glass.
    Glass,
    /// The islands above the storm.
    Sky,
    /// Open ground, woven from the paintings of the maps behind the two gates: heath, marsh, white rock
    /// and burning rock.
    Heath,
    Mire,
    Chalk,
    Cinder,
    /// The five story lands: the buried city, the storm coast, the giant's valley, the drowned library, the crystal mine.
    Sand,
    Storm,
    Marrow,
    Library,
    Mine,
    /// The Isle Of Ruins: cold slate, cracked by lava, over nothing.
    Isle,
}

/// Rifts grow from the first five.
pub const ZONES: [Zone; 22] = [
    Zone::Hall, Zone::Crypt, Zone::Forge, Zone::Grotto, Zone::Shrine, Zone::Frost, Zone::Crater, Zone::Throne, Zone::Bone, Zone::Coast, Zone::Glass, Zone::Sky, Zone::Heath, Zone::Mire, Zone::Chalk, Zone::Cinder,
    Zone::Sand, Zone::Storm, Zone::Marrow, Zone::Library, Zone::Mine, Zone::Isle,
];

/// What fills a region's pools.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Liquid {
    /// Clear water, glowing faintly.
    Water,
    /// Burns whatever falls in.
    Lava,
    Blood,
    /// Bright and poisonous.
    Venom,
    /// A pit that draws the sand down and round.
    Sand,
    /// Black and slow, with a skin on it.
    Tar,
}

pub struct Theme {
    pub name: &'static str,
    /// The light where no lamp reaches.
    pub ambient: [f32; 3],
    /// Mixed into the darkest parts of the finished picture.
    pub shade: [f32; 3],
    /// Colour of its fires, and the light they throw.
    pub flame: Color,
    pub light: [f32; 3],
    /// Dressed stone around its pools.
    pub stone: Color,
    pub liquid: Liquid,
    pub pool: Color,
    /// Drifting motes, and the region's accent on the map.
    pub mote: Color,
    /// Low mist; alpha is how thick.
    pub mist: Color,
}

static HEATH: Theme = Theme {
    name: "OPEN HEATH",
    ambient: [0.56, 0.54, 0.54],
    shade: [0.010, 0.012, 0.018],
    flame: rgb(1.00, 0.56, 0.20),
    light: [1.70, 0.98, 0.44],
    stone: rgb(0.46, 0.46, 0.44),
    liquid: Liquid::Water,
    pool: rgb(0.10, 0.26, 0.30),
    mote: rgb(0.92, 0.82, 0.60),
    mist: Color::new(0.62, 0.68, 0.76, 0.10),
};
static MIRE: Theme = Theme {
    name: "THE MARSH",
    ambient: [0.46, 0.56, 0.60],
    shade: [0.004, 0.014, 0.018],
    flame: rgb(0.96, 0.52, 0.20),
    light: [1.60, 0.90, 0.42],
    stone: rgb(0.38, 0.42, 0.40),
    liquid: Liquid::Water,
    pool: rgb(0.03, 0.30, 0.28),
    mote: rgb(0.50, 0.95, 0.85),
    mist: Color::new(0.50, 0.70, 0.72, 0.16),
};
static CHALK: Theme = Theme {
    name: "THE WHITE ROCK",
    ambient: [0.56, 0.54, 0.54],
    shade: [0.010, 0.012, 0.018],
    flame: rgb(1.00, 0.44, 0.20),
    light: [1.60, 0.80, 0.42],
    stone: rgb(0.70, 0.68, 0.62),
    liquid: Liquid::Water,
    pool: rgb(0.05, 0.20, 0.26),
    mote: rgb(0.95, 0.90, 0.80),
    mist: Color::new(0.66, 0.70, 0.78, 0.11),
};
static CINDER: Theme = Theme {
    name: "THE BURNING ROCK",
    ambient: [0.56, 0.45, 0.47],
    shade: [0.022, 0.008, 0.008],
    flame: rgb(1.00, 0.36, 0.08),
    light: [2.00, 0.66, 0.22],
    stone: rgb(0.34, 0.30, 0.32),
    liquid: Liquid::Lava,
    pool: rgb(1.00, 0.30, 0.05),
    mote: rgb(1.00, 0.46, 0.18),
    mist: Color::new(0.80, 0.34, 0.26, 0.10),
};
static HALL: Theme = Theme {
    name: "THE SUMMONING HALL",
    ambient: [0.30, 0.22, 0.52],
    shade: [0.030, 0.012, 0.060],
    flame: rgb(1.00, 0.52, 0.16),
    light: [1.60, 0.92, 0.38],
    stone: rgb(0.62, 0.52, 0.80),
    liquid: Liquid::Water,
    pool: rgb(0.16, 0.30, 0.92),
    mote: rgb(0.86, 0.66, 1.00),
    mist: Color::new(0.52, 0.36, 0.95, 0.10),
};
static CRYPT: Theme = Theme {
    name: "THE FLOODED CRYPT",
    ambient: [0.12, 0.34, 0.42],
    shade: [0.000, 0.030, 0.046],
    flame: rgb(0.24, 0.90, 1.00),
    light: [0.35, 1.30, 1.30],
    stone: rgb(0.46, 0.68, 0.68),
    liquid: Liquid::Water,
    pool: rgb(0.02, 0.62, 0.62),
    mote: rgb(0.45, 1.00, 0.95),
    mist: Color::new(0.30, 0.90, 0.95, 0.15),
};
static FORGE: Theme = Theme {
    name: "THE EMBER FORGE",
    ambient: [0.40, 0.21, 0.19],
    shade: [0.050, 0.014, 0.010],
    flame: rgb(1.00, 0.42, 0.06),
    light: [2.00, 0.80, 0.18],
    stone: rgb(0.52, 0.40, 0.40),
    liquid: Liquid::Lava,
    pool: rgb(1.00, 0.42, 0.06),
    mote: rgb(1.00, 0.56, 0.12),
    mist: Color::new(1.00, 0.34, 0.10, 0.09),
};
static GROTTO: Theme = Theme {
    name: "THE VENOM GROTTO",
    ambient: [0.18, 0.36, 0.26],
    shade: [0.004, 0.034, 0.022],
    flame: rgb(0.50, 1.00, 0.24),
    light: [0.55, 1.45, 0.50],
    stone: rgb(0.50, 0.62, 0.44),
    liquid: Liquid::Venom,
    pool: rgb(0.40, 0.92, 0.10),
    mote: rgb(0.70, 1.00, 0.36),
    mist: Color::new(0.46, 1.00, 0.52, 0.12),
};
static SHRINE: Theme = Theme {
    name: "THE BLOOD SHRINE",
    ambient: [0.44, 0.16, 0.23],
    shade: [0.054, 0.004, 0.020],
    flame: rgb(1.00, 0.28, 0.20),
    light: [1.70, 0.55, 0.32],
    stone: rgb(0.62, 0.36, 0.40),
    liquid: Liquid::Blood,
    pool: rgb(0.62, 0.02, 0.08),
    mote: rgb(1.00, 0.34, 0.40),
    mist: Color::new(1.00, 0.18, 0.28, 0.10),
};

static FROST: Theme = Theme {
    name: "THE FROZEN CATHEDRAL",
    ambient: [0.22, 0.33, 0.52],
    shade: [0.004, 0.018, 0.054],
    flame: rgb(0.45, 0.78, 1.00),
    light: [0.65, 1.05, 1.65],
    stone: rgb(0.66, 0.76, 0.90),
    liquid: Liquid::Water,
    pool: rgb(0.30, 0.62, 0.95),
    mote: rgb(0.86, 0.94, 1.00),
    mist: Color::new(0.62, 0.80, 1.00, 0.13),
};

static CRATER: Theme = Theme {
    name: "THE BROKEN CRATER",
    ambient: [0.40, 0.33, 0.33],
    shade: [0.030, 0.018, 0.026],
    flame: rgb(0.66, 0.30, 1.00),
    light: [1.35, 0.92, 1.45],
    stone: rgb(0.56, 0.47, 0.42),
    liquid: Liquid::Lava,
    pool: rgb(0.58, 0.20, 1.00),
    mote: rgb(0.74, 0.44, 1.00),
    mist: Color::new(0.52, 0.42, 0.50, 0.07),
};
static THRONE: Theme = Theme {
    name: "THE RIFT THRONE",
    ambient: [0.40, 0.29, 0.29],
    shade: [0.050, 0.008, 0.008],
    flame: rgb(1.00, 0.40, 0.10),
    light: [1.80, 1.00, 0.52],
    stone: rgb(0.42, 0.38, 0.40),
    liquid: Liquid::Lava,
    pool: rgb(1.00, 0.24, 0.06),
    mote: rgb(1.00, 0.40, 0.16),
    mist: Color::new(1.00, 0.26, 0.16, 0.05),
};

static BONE: Theme = Theme {
    name: "THE BLOODROOT CATACOMBS",
    ambient: [0.36, 0.27, 0.27],
    shade: [0.040, 0.008, 0.010],
    flame: rgb(1.00, 0.24, 0.16),
    light: [1.75, 0.78, 0.42],
    stone: rgb(0.52, 0.47, 0.42),
    liquid: Liquid::Blood,
    pool: rgb(0.60, 0.03, 0.06),
    mote: rgb(1.00, 0.30, 0.24),
    mist: Color::new(0.60, 0.26, 0.24, 0.10),
};
static COAST: Theme = Theme {
    name: "THE OBSIDIAN COAST",
    ambient: [0.22, 0.34, 0.40],
    shade: [0.004, 0.026, 0.040],
    flame: rgb(0.20, 0.94, 1.00),
    light: [0.50, 1.25, 1.40],
    stone: rgb(0.38, 0.44, 0.48),
    liquid: Liquid::Water,
    pool: rgb(0.10, 0.72, 0.78),
    mote: rgb(0.52, 0.96, 1.00),
    mist: Color::new(0.50, 0.82, 0.90, 0.13),
};
static GLASS: Theme = Theme {
    name: "THE GLASSWASTE",
    ambient: [0.42, 0.35, 0.30],
    shade: [0.034, 0.020, 0.030],
    flame: rgb(1.00, 0.66, 0.16),
    light: [1.75, 1.20, 0.50],
    stone: rgb(0.48, 0.42, 0.38),
    liquid: Liquid::Lava,
    pool: rgb(1.00, 0.62, 0.14),
    mote: rgb(1.00, 0.76, 0.30),
    mist: Color::new(0.90, 0.62, 0.36, 0.06),
};
static SKY: Theme = Theme {
    name: "THE SHATTERED SKY",
    ambient: [0.44, 0.38, 0.50],
    shade: [0.022, 0.012, 0.044],
    flame: rgb(0.78, 0.42, 1.00),
    light: [1.60, 1.10, 1.30],
    stone: rgb(0.56, 0.52, 0.62),
    liquid: Liquid::Water,
    pool: rgb(0.50, 0.30, 0.95),
    mote: rgb(0.86, 0.70, 1.00),
    mist: Color::new(0.82, 0.74, 0.96, 0.15),
};

static SAND: Theme = Theme {
    name: "THE BURIED DESERT CITY",
    ambient: [0.66, 0.54, 0.40],
    shade: [0.030, 0.018, 0.008],
    flame: rgb(1.00, 0.60, 0.20),
    light: [1.80, 1.05, 0.46],
    stone: rgb(0.72, 0.58, 0.40),
    liquid: Liquid::Sand,
    pool: rgb(0.70, 0.50, 0.29),
    mote: rgb(1.00, 0.84, 0.54),
    mist: Color::new(0.92, 0.74, 0.48, 0.12),
};
static STORM: Theme = Theme {
    name: "THE STORM COAST",
    ambient: [0.36, 0.46, 0.56],
    shade: [0.004, 0.012, 0.024],
    flame: rgb(1.00, 0.54, 0.20),
    light: [1.75, 0.95, 0.40],
    stone: rgb(0.34, 0.40, 0.44),
    liquid: Liquid::Water,
    pool: rgb(0.05, 0.32, 0.36),
    mote: rgb(0.80, 0.66, 1.00),
    mist: Color::new(0.52, 0.64, 0.76, 0.17),
};
static MARROW: Theme = Theme {
    name: "THE VALLEY OF THE DEAD GIANT",
    ambient: [0.42, 0.48, 0.56],
    shade: [0.006, 0.010, 0.020],
    flame: rgb(1.00, 0.56, 0.22),
    light: [1.70, 0.92, 0.40],
    stone: rgb(0.60, 0.61, 0.58),
    liquid: Liquid::Tar,
    pool: rgb(0.035, 0.032, 0.040),
    mote: rgb(0.84, 0.90, 0.96),
    mist: Color::new(0.66, 0.74, 0.82, 0.20),
};
static LIBRARY: Theme = Theme {
    name: "THE DROWNED LIBRARY",
    ambient: [0.40, 0.52, 0.48],
    shade: [0.004, 0.018, 0.014],
    flame: rgb(0.34, 1.00, 0.44),
    light: [0.55, 1.55, 0.72],
    stone: rgb(0.62, 0.68, 0.64),
    liquid: Liquid::Water,
    pool: rgb(0.02, 0.16, 0.15),
    mote: rgb(0.62, 1.00, 0.72),
    mist: Color::new(0.56, 0.76, 0.70, 0.15),
};
static MINE: Theme = Theme {
    name: "THE CRYSTAL MINE",
    ambient: [0.40, 0.42, 0.52],
    shade: [0.010, 0.010, 0.026],
    flame: rgb(1.00, 0.56, 0.20),
    light: [1.75, 0.92, 0.38],
    stone: rgb(0.42, 0.33, 0.26),
    liquid: Liquid::Water,
    pool: rgb(0.10, 0.46, 0.80),
    mote: rgb(0.50, 0.82, 1.00),
    mist: Color::new(0.42, 0.62, 0.86, 0.13),
};

static ISLE: Theme = Theme {
    name: "ISLE OF RUINS",
    ambient: [0.38, 0.45, 0.52],
    shade: [0.006, 0.014, 0.022],
    flame: rgb(1.00, 0.50, 0.16),
    light: [1.85, 0.86, 0.34],
    stone: rgb(0.32, 0.38, 0.42),
    liquid: Liquid::Lava,
    pool: rgb(1.00, 0.36, 0.06),
    mote: rgb(1.00, 0.56, 0.24),
    mist: Color::new(0.34, 0.50, 0.58, 0.14),
};

pub fn theme(z: Zone) -> &'static Theme {
    match z {
        Zone::Hall => &HALL,
        Zone::Crypt => &CRYPT,
        Zone::Forge => &FORGE,
        Zone::Grotto => &GROTTO,
        Zone::Shrine => &SHRINE,
        Zone::Frost => &FROST,
        Zone::Crater => &CRATER,
        Zone::Throne => &THRONE,
        Zone::Bone => &BONE,
        Zone::Coast => &COAST,
        Zone::Glass => &GLASS,
        Zone::Sky => &SKY,
        Zone::Heath => &HEATH,
        Zone::Mire => &MIRE,
        Zone::Chalk => &CHALK,
        Zone::Cinder => &CINDER,
        Zone::Sand => &SAND,
        Zone::Storm => &STORM,
        Zone::Marrow => &MARROW,
        Zone::Library => &LIBRARY,
        Zone::Mine => &MINE,
        Zone::Isle => &ISLE,
    }
}

/// Mixes something from every theme by the given weights.
pub fn blend(weights: [f32; ZONES.len()], pick: impl Fn(&Theme) -> [f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for (z, k) in ZONES.into_iter().zip(weights) {
        if k > 0.0 {
            for (o, c) in out.iter_mut().zip(pick(theme(z))) {
                *o += c * k;
            }
        }
    }
    out
}

impl Zone {
    /// Whether the sky is open above it.
    pub fn open_sky(self) -> bool {
        matches!(self, Zone::Heath | Zone::Mire | Zone::Chalk | Zone::Sand | Zone::Storm | Zone::Marrow | Zone::Isle)
    }

    /// The lands behind the great gates, which have roads instead of carpets.
    pub fn wild(self) -> bool {
        matches!(self, Zone::Heath | Zone::Mire | Zone::Chalk | Zone::Cinder | Zone::Sand | Zone::Storm | Zone::Marrow | Zone::Library | Zone::Mine | Zone::Isle)
    }
}
