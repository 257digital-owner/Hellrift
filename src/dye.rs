//! Recolours the painted heroes. A painting has no parts to dye, so each class says which of its
//! colours are cloth and which are trim, and those are repainted in the chosen colour, keeping the
//! light and shade the painter gave them.

use macroquad::prelude::*;

use crate::look::{Look, Part};
use crate::player::Class;

/// Colours from one hue to another in degrees, by how strong and how bright they are.
struct Zone {
    hue: (f32, f32),
    strong: (f32, f32),
    bright: (f32, f32),
    /// The usual brightness of this paint, which becomes the chosen colour itself.
    usual: f32,
}

const fn zone(hue: (f32, f32), strong: (f32, f32), bright: (f32, f32), usual: f32) -> Zone {
    Zone { hue, strong, bright, usual }
}

const GOLD: Zone = zone((28.0, 52.0), (0.42, 1.0), (0.30, 1.0), 0.62);

fn cloth(class: Class) -> Zone {
    match class {
        // Fur and dark cloth: weak colours, none of them bright.
        // Steel has no colour at all, which is how the axes stay out of it.
        Class::Barbarian => zone((0.0, 60.0), (0.17, 0.52), (0.03, 0.48), 0.30),
        Class::Necromancer | Class::DemonHunter => zone((0.0, 360.0), (0.0, 0.48), (0.03, 0.42), 0.24),
        Class::Druid => zone((0.0, 80.0), (0.14, 0.56), (0.03, 0.50), 0.32),
        Class::Wizard => zone((196.0, 262.0), (0.30, 1.0), (0.04, 0.72), 0.42),
        Class::Monk => zone((20.0, 44.0), (0.74, 1.0), (0.30, 1.0), 0.78),
        Class::Crusader => zone((0.0, 360.0), (0.0, 0.24), (0.42, 1.0), 0.78),
        Class::Paladin => zone((0.0, 60.0), (0.0, 0.34), (0.42, 1.0), 0.80),
        Class::Sorceress => zone((340.0, 373.0), (0.62, 1.0), (0.10, 0.80), 0.50),
        Class::Hexer => zone((52.0, 160.0), (0.22, 0.80), (0.05, 0.72), 0.42),
        Class::Huntress => zone((56.0, 160.0), (0.18, 1.0), (0.05, 0.70), 0.40),
        Class::Mask => zone((70.0, 175.0), (0.20, 1.0), (0.04, 0.80), 0.40),
        // His cloak and leather. His plate is steel and keeps its colour.
        Class::Duce => zone((0.0, 60.0), (0.22, 0.80), (0.05, 0.60), 0.30),
        // His violet robe.
        Class::Figre => zone((0.0, 40.0), (0.45, 1.0), (0.25, 1.0), 0.55),
        Class::Dea => zone((230.0, 320.0), (0.12, 0.80), (0.05, 0.60), 0.30),
        Class::Assassin => zone((160.0, 206.0), (0.28, 1.0), (0.08, 0.90), 0.46),
    }
}

/// How far the dye goes in. Where it cannot tell cloth from leather, fur and horn, it only stains
/// them, so that what they are made of still shows.
fn depth(class: Class) -> f32 {
    match class {
        Class::Druid => 0.56,
        Class::Barbarian => 0.74,
        Class::Necromancer | Class::DemonHunter => 0.76,
        _ => 0.92,
    }
}

fn trimmed(class: Class) -> bool {
    matches!(class, Class::Wizard | Class::Crusader | Class::Paladin)
}

/// The choices that show on this hero, in the order of the buttons.
pub fn offered(class: Class) -> Vec<Part> {
    let mut all = vec![Part::Outfit, Part::Trim, Part::Magic, Part::Build, Part::Weapon, Part::Wings, Part::Aura, Part::Steps, Part::Friend];
    all.retain(|p| *p != Part::Trim || trimmed(class));
    all
}

/// How much of a zone's paint a pixel is, from 0 to 1, with soft limits so that no edge shows.
fn share(z: &Zone, (h, s, v): (f32, f32, f32)) -> f32 {
    let within = |x: f32, (from, to): (f32, f32), soft: f32| {
        let low = if from <= 0.0 { 1.0 } else { ((x - from) / soft + 0.5).clamp(0.0, 1.0) };
        let high = if to >= 1.0 && soft < 1.0 { 1.0 } else { ((to - x) / soft + 0.5).clamp(0.0, 1.0) };
        low.min(high)
    };
    // Reds lie on both sides of the join of the circle.
    let hue = if z.hue.1 - z.hue.0 >= 359.0 { 1.0 } else { within(h, z.hue, 10.0).max(within(h + 360.0, z.hue, 10.0)) };
    hue * within(s, z.strong, 0.12) * within(v, z.bright, 0.10)
}

fn hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let d = most - least;
    let h = if d < 1e-4 {
        0.0
    } else if most == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if most == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if most > 0.0 { d / most } else { 0.0 }, most)
}

/// Whether anything about this hero's paint was changed.
pub fn dyed(class: Class, look: &Look) -> bool {
    let touched = |p| look.get(p) > 0 || look.tone(p) != 0;
    touched(Part::Outfit) || (trimmed(class) && touched(Part::Trim))
}

/// Repaints a picture of four bytes to a pixel in the colours of a look.
pub fn repaint(bytes: &mut [u8], class: Class, look: &Look) {
    if !dyed(class, look) {
        return;
    }
    let pots: Vec<(Zone, Option<Color>, f32)> = [(cloth(class), Part::Outfit), (GOLD, Part::Trim)].into_iter()
        .filter(|(_, p)| *p == Part::Outfit || trimmed(class))
        .map(|(z, p)| (z, Look::option(p, look.get(p)).1, 1.0 + 0.16 * f32::from(look.tone(p))))
        .collect();
    let deep = depth(class);
    for p in bytes.chunks_exact_mut(4) {
        let [r, g, b] = [p[0], p[1], p[2]].map(|c| f32::from(c) / 255.0);
        let (h, s, v) = hsv(r, g, b);
        let mut c = [r, g, b];
        for (z, dye, tone) in &pots {
            let k = share(z, (h, s, v)) * if dye.is_some() { deep } else { 1.0 };
            if k <= 0.0 {
                continue;
            }
            let new = match dye {
                Some(d) => {
                    let lit = v / z.usual * tone;
                    // Folds are richer than the light on them, as in real cloth, and highlights go
                    // towards white rather than past the colour.
                    let grey = d.r * 0.30 + d.g * 0.59 + d.b * 0.11;
                    let rich = 1.0 - 0.34 * ((lit - 0.55) / 0.9).clamp(0.0, 1.0);
                    [d.r, d.g, d.b].map(|c| ((grey + (c - grey) * rich) * lit.min(1.30) + (lit - 1.05).max(0.0) * 0.26).min(1.0))
                }
                None => [r, g, b].map(|c| (c * tone).min(1.0)),
            };
            c = std::array::from_fn(|i| c[i] + (new[i] - c[i]) * k);
        }
        for (to, c) in p.iter_mut().zip(c) {
            *to = (c * 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_cloth_changes_colour() {
        let mut look = Look::default();
        look.set(Part::Outfit, 2);
        // A monk's orange robe, and skin beside it.
        let mut p = [230, 130, 20, 255, 190, 130, 100, 255];
        repaint(&mut p, Class::Monk, &look);
        assert!(p[2] > p[0], "{p:?}");
        assert_eq!(p[4..], [190, 130, 100, 255]);
    }

    #[test]
    fn no_choice_leaves_the_painting_alone() {
        let mut p = [230, 130, 20, 255];
        repaint(&mut p, Class::Monk, &Look::default());
        assert_eq!(p, [230, 130, 20, 255]);
    }
}
