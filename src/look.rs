//! Customising a hero: name, colours and build, and recolouring the sprite sheets to match.

use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use crate::player::Class;

/// Choices are indexes into the lists below; 0 always means the class's own look.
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
}

type Swatch = (&'static str, [f32; 3]);

pub const NAMES: [&str; 24] = [
    "Nameless", "Kaeldra", "Bram", "Isolde", "Torvek", "Maelis", "Orrin", "Sable", "Hadrik", "Yvaine", "Corvin", "Thessa",
    "Dunmar", "Elowen", "Rhogar", "Nyx", "Alaric", "Brisa", "Fenwick", "Morwen", "Ozrik", "Senna", "Ulric", "Vesper",
];
const OUTFITS: [Swatch; 10] = [
    ("Class colors", [0.0; 3]), ("Crimson", [0.62, 0.10, 0.10]), ("Midnight", [0.12, 0.16, 0.42]), ("Forest", [0.14, 0.38, 0.16]),
    ("Royal purple", [0.40, 0.14, 0.55]), ("Bone white", [0.78, 0.74, 0.64]), ("Coal", [0.17, 0.16, 0.19]),
    ("Sunset", [0.80, 0.38, 0.10]), ("Teal", [0.08, 0.44, 0.46]), ("Rose", [0.74, 0.32, 0.46]),
];
const SKINS: [Swatch; 8] = [
    ("Class default", [0.0; 3]), ("Porcelain", [0.88, 0.72, 0.64]), ("Fair", [0.80, 0.60, 0.48]), ("Olive", [0.68, 0.50, 0.34]),
    ("Bronze", [0.56, 0.37, 0.24]), ("Umber", [0.38, 0.24, 0.16]), ("Ebony", [0.24, 0.15, 0.11]), ("Moon-touched", [0.55, 0.62, 0.74]),
];
const HAIRS: [Swatch; 8] = [
    ("Class default", [0.0; 3]), ("Black", [0.12, 0.10, 0.11]), ("Brown", [0.34, 0.20, 0.11]), ("Blond", [0.80, 0.62, 0.30]),
    ("Red", [0.62, 0.22, 0.08]), ("Silver", [0.74, 0.75, 0.80]), ("Frost", [0.45, 0.68, 0.86]), ("Violet", [0.50, 0.26, 0.64]),
];
const METALS: [Swatch; 6] = [
    ("Class default", [0.0; 3]), ("Bronze", [0.66, 0.44, 0.24]), ("Gold", [0.86, 0.66, 0.26]), ("Black iron", [0.25, 0.25, 0.29]),
    ("Rose steel", [0.76, 0.50, 0.50]), ("Verdigris", [0.34, 0.60, 0.50]),
];
const MAGICS: [Swatch; 8] = [
    ("Class color", [0.0; 3]), ("Ember", [1.0, 0.42, 0.12]), ("Frost", [0.45, 0.80, 1.0]), ("Venom", [0.50, 1.0, 0.25]),
    ("Violet", [0.75, 0.40, 1.0]), ("Blood", [1.0, 0.18, 0.22]), ("Sun", [1.0, 0.85, 0.35]), ("Starlight", [0.88, 0.92, 1.0]),
];
const BUILDS: [&str; 3] = ["Balanced", "Lean", "Mighty"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part { Name, Outfit, Skin, Hair, Metal, Magic, Build }

impl Part {
    /// What can be changed for a class. Hoods and helms hide the hair of some.
    pub fn of(class: Class) -> Vec<Part> {
        let mut parts = vec![Part::Name, Part::Outfit, Part::Skin];
        if matches!(class, Class::Barbarian | Class::Wizard) {
            parts.push(Part::Hair);
        }
        parts.extend([Part::Metal, Part::Magic, Part::Build]);
        if class == Class::Crusader {
            parts.retain(|&p| p != Part::Skin);
        }
        parts
    }
    pub fn title(self) -> &'static str {
        ["Name", "Outfit", "Skin", "Hair", "Metal", "Magic", "Build"][self as usize]
    }
}

fn pick(list: &[Swatch], i: u8) -> Swatch {
    list[i as usize % list.len()]
}

impl Look {
    fn field(&mut self, part: Part) -> (&mut u8, usize) {
        match part {
            Part::Name => (&mut self.name, NAMES.len()),
            Part::Outfit => (&mut self.outfit, OUTFITS.len()),
            Part::Skin => (&mut self.skin, SKINS.len()),
            Part::Hair => (&mut self.hair, HAIRS.len()),
            Part::Metal => (&mut self.metal, METALS.len()),
            Part::Magic => (&mut self.magic, MAGICS.len()),
            Part::Build => (&mut self.build, BUILDS.len()),
        }
    }
    /// Steps a choice forwards or backwards, wrapping round.
    pub fn step(&mut self, part: Part, forward: bool) {
        let (v, n) = self.field(part);
        let n = n as u8;
        *v = (*v % n + if forward { 1 } else { n - 1 }) % n;
    }
    /// The chosen option's name and colour, if it has one.
    pub fn describe(&self, part: Part) -> (&'static str, Option<Color>) {
        let (name, c) = match part {
            Part::Name => (self.name(), [0.0; 3]),
            Part::Outfit => pick(&OUTFITS, self.outfit),
            Part::Skin => pick(&SKINS, self.skin),
            Part::Hair => pick(&HAIRS, self.hair),
            Part::Metal => pick(&METALS, self.metal),
            Part::Magic => pick(&MAGICS, self.magic),
            Part::Build => (BUILDS[self.build as usize % 3], [0.0; 3]),
        };
        (name, (c != [0.0; 3]).then(|| Color::new(c[0], c[1], c[2], 1.0)))
    }
    pub fn name(&self) -> &'static str {
        NAMES[self.name as usize % NAMES.len()]
    }
    /// The colour of this hero's spells and swings, if not the class's own.
    pub fn magic(&self) -> Option<Color> {
        self.describe(Part::Magic).1
    }
    /// How much wider and taller than usual the hero is drawn.
    pub fn bulk(&self) -> Vec2 {
        match self.build % 3 {
            1 => vec2(0.90, 1.01),
            2 => vec2(1.12, 1.04),
            _ => vec2(1.0, 1.0),
        }
    }

    /// Repaints a sheet. `mask` says which part each pixel belongs to: 1 outfit,
    /// 2 skin, 3 hair, 4 metal. Shading is kept, only the base colour changes.
    pub fn paint(&self, pixels: &mut [u8], mask: &[u8]) {
        let wanted = [Part::Outfit, Part::Skin, Part::Hair, Part::Metal].map(|p| self.describe(p).1);
        if wanted.iter().all(Option::is_none) {
            return;
        }
        let bright = |p: &[u8]| f32::from(p[0]) * 0.32 + f32::from(p[1]) * 0.52 + f32::from(p[2]) * 0.16;
        let mut total = [(0.0f64, 0u32); 4];
        for (p, m) in pixels.chunks_exact(4).zip(mask.chunks_exact(4)) {
            if let (1..=4, 201..) = (m[0], p[3]) {
                let t = &mut total[m[0] as usize - 1];
                t.0 += f64::from(bright(p));
                t.1 += 1;
            }
        }
        for (p, m) in pixels.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
            let Some(Some(c)) = (1..=4).contains(&m[0]).then(|| wanted[m[0] as usize - 1]) else {
                continue;
            };
            let (sum, n) = total[m[0] as usize - 1];
            let k = bright(p) / (sum / f64::from(n.max(1))).max(1.0) as f32;
            // Highlights run towards white, as they do on the originals.
            let shine = (k - 1.5).max(0.0) * 0.30;
            for (v, base) in p.iter_mut().zip([c.r, c.g, c.b]) {
                *v = ((base * k + shine).min(1.0) * 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_goes_all_the_way_round() {
        for part in Part::of(Class::Barbarian) {
            let mut look = Look::default();
            let n = look.field(part).1;
            for _ in 0..n {
                look.step(part, true);
            }
            assert_eq!(look, Look::default());
            look.step(part, false);
            look.step(part, true);
            assert_eq!(look, Look::default());
        }
    }

    #[test]
    fn paint_only_touches_its_own_part() {
        let look = Look { outfit: 1, ..Default::default() };
        let mut px = vec![100, 100, 100, 255, 100, 100, 100, 255, 0, 0, 0, 0];
        let mask = [1, 1, 1, 255, 2, 2, 2, 255, 0, 0, 0, 0];
        look.paint(&mut px, &mask);
        assert!(px[0] > px[1] * 3, "the outfit should be crimson");
        assert_eq!(px[4..], [100, 100, 100, 255, 0, 0, 0, 0]);
    }
}
