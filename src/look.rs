//! Customising a hero: colours, headgear, glowing extras and build, and recolouring the
//! what it means for the hero.

use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

/// Choices are indexes into the lists below; 0 always means the class's own look, or nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub name: u8,
    pub outfit: u8,
    pub skin: u8,
    pub hair: u8,
    pub metal: u8,
    pub magic: u8,
    pub build: u8,
    // Added later. Heroes saved before these existed load with 0 everywhere.
    pub lining: u8,
    pub leather: u8,
    pub trim: u8,
    /// Lighter or darker, -3 to 3, for the dyed parts in the order of `Part`.
    pub tone: [i8; 7],
    pub head: u8,
    pub weapon: u8,
    pub wings: u8,
    pub aura: u8,
    pub steps: u8,
    pub friend: u8,
    // Added with the solid heroes.
    pub cape: u8,
    pub shoulders: u8,
    pub detail: u8,
}

type Swatch = (&'static str, [f32; 3]);

pub const NAMES: [&str; 24] = [
    "Nameless", "Kaeldra", "Bram", "Isolde", "Torvek", "Maelis", "Orrin", "Sable", "Hadrik", "Yvaine", "Corvin", "Thessa",
    "Dunmar", "Elowen", "Rhogar", "Nyx", "Alaric", "Brisa", "Fenwick", "Morwen", "Ozrik", "Senna", "Ulric", "Vesper",
];
// New colours go at the end, so that saved choices keep their meaning.
const CLOTHS: [Swatch; 24] = [
    ("Class colors", [0.0; 3]), ("Crimson", [0.62, 0.10, 0.10]), ("Midnight", [0.12, 0.16, 0.42]), ("Forest", [0.14, 0.38, 0.16]),
    ("Royal purple", [0.40, 0.14, 0.55]), ("Bone white", [0.78, 0.74, 0.64]), ("Coal", [0.17, 0.16, 0.19]),
    ("Sunset", [0.80, 0.38, 0.10]), ("Teal", [0.08, 0.44, 0.46]), ("Rose", [0.74, 0.32, 0.46]),
    ("Scarlet", [0.86, 0.12, 0.12]), ("Wine", [0.36, 0.06, 0.15]), ("Sky", [0.30, 0.56, 0.86]), ("Cobalt", [0.10, 0.25, 0.72]),
    ("Mint", [0.45, 0.76, 0.60]), ("Moss", [0.34, 0.40, 0.14]), ("Cloth of gold", [0.82, 0.62, 0.16]), ("Lavender", [0.62, 0.52, 0.84]),
    ("Magenta", [0.74, 0.12, 0.54]), ("Chestnut", [0.40, 0.21, 0.11]), ("Sand", [0.76, 0.62, 0.42]), ("Ash", [0.46, 0.46, 0.50]),
    ("Snow", [0.92, 0.93, 0.96]), ("Ink", [0.07, 0.08, 0.12]),
];
const SKINS: [Swatch; 12] = [
    ("Class default", [0.0; 3]), ("Porcelain", [0.88, 0.72, 0.64]), ("Fair", [0.80, 0.60, 0.48]), ("Olive", [0.68, 0.50, 0.34]),
    ("Bronze", [0.56, 0.37, 0.24]), ("Umber", [0.38, 0.24, 0.16]), ("Ebony", [0.24, 0.15, 0.11]), ("Moon-touched", [0.55, 0.62, 0.74]),
    ("Ghostly", [0.80, 0.84, 0.86]), ("Ashen", [0.42, 0.42, 0.44]), ("Jade", [0.36, 0.56, 0.42]), ("Ember-touched", [0.62, 0.24, 0.20]),
];
const HAIRS: [Swatch; 18] = [
    ("Class default", [0.0; 3]), ("Black", [0.12, 0.10, 0.11]), ("Brown", [0.34, 0.20, 0.11]), ("Blond", [0.80, 0.62, 0.30]),
    ("Red", [0.62, 0.22, 0.08]), ("Silver", [0.74, 0.75, 0.80]), ("Frost", [0.45, 0.68, 0.86]), ("Violet", [0.50, 0.26, 0.64]),
    ("Copper", [0.74, 0.38, 0.16]), ("Platinum", [0.92, 0.88, 0.76]), ("Sea green", [0.20, 0.54, 0.44]), ("Rose", [0.86, 0.44, 0.56]),
    ("Navy", [0.12, 0.18, 0.42]), ("Snow", [0.93, 0.94, 0.96]), ("Ash brown", [0.46, 0.38, 0.30]), ("Scarlet", [0.82, 0.10, 0.08]),
    ("Emerald", [0.10, 0.48, 0.20]), ("Lilac", [0.72, 0.60, 0.90]),
];
const METALS: [Swatch; 12] = [
    ("Class default", [0.0; 3]), ("Bronze", [0.66, 0.44, 0.24]), ("Gold", [0.86, 0.66, 0.26]), ("Black iron", [0.25, 0.25, 0.29]),
    ("Rose steel", [0.76, 0.50, 0.50]), ("Verdigris", [0.34, 0.60, 0.50]), ("Steel", [0.60, 0.63, 0.70]), ("Silver", [0.84, 0.87, 0.92]),
    ("Cobalt steel", [0.30, 0.43, 0.70]), ("Blood steel", [0.58, 0.16, 0.16]), ("Emerald steel", [0.20, 0.52, 0.32]), ("Obsidian", [0.13, 0.12, 0.17]),
];
const LEATHERS: [Swatch; 12] = [
    ("Class default", [0.0; 3]), ("Tan", [0.62, 0.44, 0.26]), ("Chestnut", [0.40, 0.22, 0.12]), ("Dark brown", [0.22, 0.14, 0.10]),
    ("Black", [0.11, 0.10, 0.11]), ("Oxblood", [0.42, 0.10, 0.10]), ("Grey", [0.42, 0.40, 0.40]), ("Moss", [0.26, 0.31, 0.16]),
    ("Navy", [0.12, 0.17, 0.30]), ("White fur", [0.82, 0.79, 0.72]), ("Rust", [0.58, 0.28, 0.12]), ("Plum", [0.30, 0.14, 0.31]),
];
const MAGICS: [Swatch; 12] = [
    ("Class color", [0.0; 3]), ("Ember", [1.0, 0.42, 0.12]), ("Frost", [0.45, 0.80, 1.0]), ("Venom", [0.50, 1.0, 0.25]),
    ("Violet", [0.75, 0.40, 1.0]), ("Blood", [1.0, 0.18, 0.22]), ("Sun", [1.0, 0.85, 0.35]), ("Starlight", [0.88, 0.92, 1.0]),
    ("Rose", [1.0, 0.45, 0.72]), ("Sea", [0.20, 0.95, 0.80]), ("Void", [0.46, 0.26, 1.0]), ("Amber", [1.0, 0.62, 0.10]),
];
/// A finished look: its name, then outfit, trim, magic, weapon, wings, aura, footsteps and companion.
type Set = (&'static str, [u8; 8]);
const SETS: [Set; 8] = [
    ("Emberlord", [6, 1, 1, 1, 2, 2, 2, 6]), ("Winter Court", [12, 7, 2, 2, 4, 3, 3, 1]),
    ("Nightveil", [23, 11, 10, 5, 3, 5, 6, 2]), ("Dawnsworn", [22, 2, 6, 6, 1, 7, 7, 4]),
    ("Wildwood", [3, 5, 3, 4, 7, 6, 4, 5]), ("Thunderhead", [13, 8, 7, 3, 6, 4, 5, 7]),
    ("Bloodmoon", [11, 9, 5, 7, 3, 1, 1, 3]), ("High Court", [4, 2, 4, 7, 5, 1, 7, 1]),
];
/// Colours that go together, for a look made up on the spot: outfit, trim and magic.
const PALETTES: [[u8; 3]; 14] = [
    [1, 2, 6], [2, 7, 2], [3, 1, 3], [4, 2, 4], [5, 2, 11], [6, 9, 5], [8, 7, 9], [11, 4, 8], [12, 7, 7], [15, 5, 3],
    [16, 3, 1], [18, 11, 10], [22, 8, 2], [23, 2, 11],
];
const BUILDS: [&str; 5] = ["Balanced", "Lean", "Mighty", "Towering", "Stout"];
const HEADS: [&str; 11] = [
    "Class default", "Bare head", "Horned helm", "Winged helm", "Crown", "Skull helm", "Deep hood", "Wide hat", "Antlers", "Halo", "Circlet",
];
const CAPES: [&str; 3] = ["Class default", "No cape", "Long cape"];
const SHOULDERS: [&str; 3] = ["Class default", "Bare shoulders", "Trim plates"];
const DETAILS: [&str; 2] = ["All details", "Plain"];
const WEAPONS: [&str; 8] = ["Plain", "Flame", "Frost", "Storm", "Venom", "Shadow", "Radiant", "Magic color"];
const WINGS: [&str; 8] = ["None", "Light wings", "Ember wings", "Night wings", "Frost shards", "Rune disc", "Spirit blades", "Leaf wings"];
const AURAS: [&str; 8] = ["None", "Rune circle", "Ring of fire", "Frost mist", "Static", "Shadow", "Petals", "Sunburst"];
const STEPS: [&str; 8] = ["None", "Glowing prints", "Embers", "Frost", "Petals", "Sparks", "Shadow", "Stardust"];
const FRIENDS: [&str; 8] = ["None", "Wisp", "Raven", "Skull", "Lantern", "Moth", "Little comet", "Rune stone"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Outfit, Lining, Leather, Metal, Trim, Skin, Hair,
    Magic, Head, Weapon, Wings, Aura, Steps, Friend, Build, Cape, Shoulders, Detail, Name,
}

impl Part {
    /// Everything shown as a category: colours and build, then what is worn, then what glows.
    pub const ALL: [Part; 18] = [
        Part::Outfit, Part::Lining, Part::Leather, Part::Metal, Part::Trim, Part::Skin, Part::Hair, Part::Magic, Part::Build,
        Part::Head, Part::Shoulders, Part::Cape, Part::Detail, Part::Weapon, Part::Wings, Part::Aura, Part::Steps, Part::Friend,
    ];
    pub fn title(self) -> &'static str {
        ["Outfit", "Lining", "Leather", "Metal", "Trim", "Skin", "Hair", "Magic", "Headgear", "Weapon", "Wings", "Aura", "Footsteps", "Companion", "Build", "Cape", "Shoulders", "Details", "Name"][self as usize]
    }
    /// Its number among the dyed parts.
    pub fn mark(self) -> Option<usize> {
        Some(match self {
            Part::Outfit => 1,
            Part::Skin => 2,
            Part::Hair => 3,
            Part::Metal => 4,
            Part::Trim => 5,
            Part::Lining => 6,
            Part::Leather => 7,
            _ => return None,
        })
    }
}

impl Look {
    fn field(&mut self, part: Part) -> &mut u8 {
        match part {
            Part::Outfit => &mut self.outfit,
            Part::Lining => &mut self.lining,
            Part::Leather => &mut self.leather,
            Part::Metal => &mut self.metal,
            Part::Trim => &mut self.trim,
            Part::Skin => &mut self.skin,
            Part::Hair => &mut self.hair,
            Part::Magic => &mut self.magic,
            Part::Head => &mut self.head,
            Part::Weapon => &mut self.weapon,
            Part::Wings => &mut self.wings,
            Part::Aura => &mut self.aura,
            Part::Steps => &mut self.steps,
            Part::Friend => &mut self.friend,
            Part::Build => &mut self.build,
            Part::Cape => &mut self.cape,
            Part::Shoulders => &mut self.shoulders,
            Part::Detail => &mut self.detail,
            Part::Name => &mut self.name,
        }
    }
    /// The number of options a part has.
    pub fn count(part: Part) -> usize {
        match part {
            Part::Outfit | Part::Lining => CLOTHS.len(),
            Part::Leather => LEATHERS.len(),
            Part::Metal | Part::Trim => METALS.len(),
            Part::Skin => SKINS.len(),
            Part::Hair => HAIRS.len(),
            Part::Magic => MAGICS.len(),
            Part::Head => HEADS.len(),
            Part::Weapon => WEAPONS.len(),
            Part::Wings => WINGS.len(),
            Part::Aura => AURAS.len(),
            Part::Steps => STEPS.len(),
            Part::Friend => FRIENDS.len(),
            Part::Build => BUILDS.len(),
            Part::Cape => CAPES.len(),
            Part::Shoulders => SHOULDERS.len(),
            Part::Detail => DETAILS.len(),
            Part::Name => NAMES.len(),
        }
    }
    /// Which option is chosen. A number this version does not know counts as the first.
    pub fn get(&self, part: Part) -> usize {
        let mut copy = *self;
        let i = *copy.field(part) as usize;
        if i < Self::count(part) { i } else { 0 }
    }
    pub fn set(&mut self, part: Part, option: usize) {
        *self.field(part) = option as u8;
    }
    /// Steps a choice forwards or backwards, wrapping round.
    pub fn step(&mut self, part: Part, forward: bool) {
        let n = Self::count(part);
        self.set(part, (self.get(part) + if forward { 1 } else { n - 1 }) % n);
    }
    /// An option's name, and its colour if it is one.
    pub fn option(part: Part, i: usize) -> (&'static str, Option<Color>) {
        let swatch = |list: &[Swatch]| {
            let (name, c) = list[i % list.len()];
            (name, (c != [0.0; 3]).then(|| Color::new(c[0], c[1], c[2], 1.0)))
        };
        let plain = |list: &[&'static str]| (list[i % list.len()], None);
        match part {
            Part::Outfit | Part::Lining => swatch(&CLOTHS),
            Part::Leather => swatch(&LEATHERS),
            Part::Metal | Part::Trim => swatch(&METALS),
            Part::Skin => swatch(&SKINS),
            Part::Hair => swatch(&HAIRS),
            Part::Magic => swatch(&MAGICS),
            Part::Head => plain(&HEADS),
            Part::Weapon => plain(&WEAPONS),
            Part::Wings => plain(&WINGS),
            Part::Aura => plain(&AURAS),
            Part::Steps => plain(&STEPS),
            Part::Friend => plain(&FRIENDS),
            Part::Build => plain(&BUILDS),
            Part::Cape => plain(&CAPES),
            Part::Shoulders => plain(&SHOULDERS),
            Part::Detail => plain(&DETAILS),
            Part::Name => plain(&NAMES),
        }
    }
    pub fn name(&self) -> &'static str {
        NAMES[self.get(Part::Name)]
    }
    /// The colour of this hero's spells and swings, if not the class's own.
    pub fn magic(&self) -> Option<Color> {
        Self::option(Part::Magic, self.get(Part::Magic)).1
    }
    /// How light or dark a dyed part is, -3 to 3.
    pub fn tone(&self, part: Part) -> i8 {
        self.tone.get(part as usize).copied().unwrap_or(0).clamp(-3, 3)
    }
    pub fn set_tone(&mut self, part: Part, tone: i8) {
        if let Some(t) = self.tone.get_mut(part as usize) {
            *t = tone.clamp(-3, 3);
        }
    }
    /// How much wider and taller than usual the hero is drawn.
    pub fn bulk(&self) -> Vec2 {
        match self.get(Part::Build) {
            1 => vec2(0.90, 1.01),
            2 => vec2(1.12, 1.04),
            3 => vec2(1.04, 1.12),
            4 => vec2(1.10, 0.93),
            _ => vec2(1.0, 1.0),
        }
    }
    /// The weapon's enchantment as a colour: the look of it, and of the swings it leaves.
    pub fn weapon_color(&self, own: Color) -> Option<Color> {
        let c = |r, g, b| Some(Color::new(r, g, b, 1.0));
        match self.get(Part::Weapon) {
            1 => c(1.0, 0.45, 0.10),
            2 => c(0.45, 0.82, 1.0),
            3 => c(0.62, 0.66, 1.0),
            4 => c(0.45, 1.0, 0.22),
            5 => c(0.55, 0.18, 0.85),
            6 => c(1.0, 0.86, 0.42),
            7 => Some(own),
            _ => None,
        }
    }

    /// A look made up on the spot. It draws on the engine's luck, not on the game's.
    pub fn surprise(name: u8) -> Self {
        let [outfit, trim, magic] = PALETTES[rand::gen_range(0, PALETTES.len() as i32) as usize];
        let mut look = Self { name, outfit, trim, magic, ..Self::default() };
        for part in Part::ALL.into_iter().filter(|p| !matches!(p, Part::Outfit | Part::Trim | Part::Magic)) {
            // Most of the extras stay off, so that a random hero is not dressed in everything at once.
            let extra = matches!(part, Part::Weapon | Part::Wings | Part::Aura | Part::Steps | Part::Friend);
            if !extra || rand::gen_range(0, 100) < 45 {
                look.set(part, rand::gen_range(0, Self::count(part) as i32) as usize);
            }
        }
        look.set_tone(Part::Outfit, rand::gen_range(-1, 2) as i8);
        look
    }

    pub const SETS: usize = SETS.len();
    /// One of the finished looks, and its name. The hero keeps their own name and build.
    pub fn set_of(&self, i: usize) -> (&'static str, Self) {
        let (title, [outfit, trim, magic, weapon, wings, aura, steps, friend]) = SETS[i % SETS.len()];
        (title, Self { name: self.name, build: self.build, outfit, trim, magic, weapon, wings, aura, steps, friend, ..Self::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_goes_all_the_way_round() {
        for part in Part::ALL.into_iter().chain([Part::Name]) {
            let mut look = Look::default();
            for _ in 0..Look::count(part) {
                look.step(part, true);
            }
            assert_eq!(look, Look::default());
            look.step(part, false);
            look.step(part, true);
            assert_eq!(look, Look::default());
        }
    }

    #[test]
    fn every_option_has_its_own_name() {
        for part in Part::ALL.into_iter().chain([Part::Name]) {
            let names: std::collections::HashSet<_> = (0..Look::count(part)).map(|i| Look::option(part, i).0).collect();
            assert_eq!(names.len(), Look::count(part), "{part:?}");
        }
    }

    #[test]
    fn finished_looks_choose_only_what_there_is() {
        let own = Look { name: 5, build: 2, tone: [1; 7], ..Default::default() };
        for i in 0..Look::SETS {
            let (_, look) = own.set_of(i);
            assert_eq!((look.name, look.build), (5, 2));
            for part in [Part::Outfit, Part::Trim, Part::Magic, Part::Weapon, Part::Wings, Part::Aura, Part::Steps, Part::Friend] {
                assert!(look.get(part) > 0, "{i} {part:?}");
            }
        }
        for [outfit, trim, magic] in PALETTES {
            assert!((outfit as usize) < CLOTHS.len() && (trim as usize) < METALS.len() && (magic as usize) < MAGICS.len());
        }
    }

    #[test]
    fn choices_from_a_newer_version_fall_back() {
        let look = Look { wings: 200, ..Default::default() };
        assert_eq!(look.get(Part::Wings), 0);
    }
}
