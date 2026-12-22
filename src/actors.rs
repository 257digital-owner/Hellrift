//! Heroes, monsters and props, drawn from sprite sheets.
//!
//! The sheets are rendered from original 3D models by `tools/sprites`. Each one
//! holds five facings, from towards the camera round to away from it; the other
//! three are mirror images.

use macroquad::prelude::*;

use crate::art::{hash, unit, Batch};
use crate::look::Look;
use crate::player::{Class, CLASSES};

/// How a figure is standing this frame.
#[derive(Clone, Copy)]
pub struct Pose {
    /// Direction faced, in world units.
    pub look: Vec2,
    /// Walk-cycle angle.
    pub walk: f32,
    pub moving: bool,
    /// Attack progress from 0 to 1, or 0 when not attacking.
    pub swing: f32,
    /// Which hit of the combo is playing, 0 to 2.
    pub step: u8,
    pub time: f32,
    /// How far the figure has fallen: 0 standing, 1 on the floor.
    pub fallen: f32,
}

struct Frame {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    /// Top-left corner relative to the feet.
    left: f32,
    top: f32,
}

struct Sheet {
    texture: Texture2D,
    /// The same shapes in plain white, for the flash when a monster is hit.
    white: Option<Texture2D>,
    size: Vec2,
    dirs: usize,
    idle: usize,
    walk: usize,
    attack: usize,
    steps: usize,
    death: usize,
    frames: Vec<Frame>,
}

impl Sheet {
    fn new(png: &[u8], index: &[u8], flashes: bool) -> Self {
        Self::of(&decode(png), index, flashes)
    }

    fn of(image: &Image, index: &[u8], flashes: bool) -> Self {
        let n = |i: usize| u16::from_le_bytes([index[i * 2], index[i * 2 + 1]]);
        let count = n(7) as usize;
        let frames = (0..count)
            .map(|k| {
                let at = 8 + k * 6;
                Frame {
                    x: f32::from(n(at)),
                    y: f32::from(n(at + 1)),
                    w: f32::from(n(at + 2)),
                    h: f32::from(n(at + 3)),
                    left: f32::from(n(at + 4) as i16),
                    top: f32::from(n(at + 5) as i16),
                }
            })
            .collect();
        let white = flashes.then(|| {
            let mut bytes = image.bytes.clone();
            for p in bytes.chunks_exact_mut(4) {
                p[..3].fill(255);
            }
            Texture2D::from_rgba8(image.width, image.height, &bytes)
        });
        Self {
            texture: Texture2D::from_rgba8(image.width, image.height, &image.bytes),
            white,
            size: vec2(f32::from(image.width), f32::from(image.height)),
            dirs: n(0) as usize,
            idle: n(1) as usize,
            walk: n(2) as usize,
            attack: n(3) as usize,
            steps: n(4) as usize,
            death: n(5) as usize,
            frames,
        }
    }

    /// The frame for a pose, and whether it is mirrored.
    fn pick(&self, pose: &Pose) -> (&Frame, bool) {
        let turn = pose.look.x.abs().atan2(pose.look.y) / std::f32::consts::PI;
        let dir = ((turn * (self.dirs - 1) as f32).round() as usize).min(self.dirs - 1);
        let part = |t: f32, n: usize| ((t.max(0.0) * n as f32) as usize).min(n.saturating_sub(1));
        let k = if pose.fallen > 0.0 && self.death > 0 {
            self.idle + self.walk + self.attack * self.steps + part(pose.fallen, self.death)
        } else if pose.swing > 0.0 && self.attack > 0 {
            let step = (pose.step as usize).min(self.steps - 1);
            self.idle + self.walk + step * self.attack + part(pose.swing, self.attack)
        } else if pose.moving && self.walk > 0 {
            self.idle + part((pose.walk / std::f32::consts::TAU).rem_euclid(1.0), self.walk)
        } else {
            part((pose.time * 0.6).rem_euclid(1.0), self.idle)
        };
        (&self.frames[dir * (self.frames.len() / self.dirs) + k], pose.look.x < -0.01)
    }

    /// Draws one frame through `place`, which turns an offset from the feet into a screen position.
    fn draw(&self, texture: &Texture2D, f: &Frame, flip: bool, c: Color, place: impl Fn(Vec2) -> Vec2) {
        let side = if flip { -1.0 } else { 1.0 };
        let corner = |x: f32, y: f32| place(vec2((f.left + x) * side, f.top + y));
        let mut b = Batch::new(Some(texture.clone()));
        b.quad(
            [corner(0.0, 0.0), corner(f.w, 0.0), corner(f.w, f.h), corner(0.0, f.h)],
            [c; 4],
            (f.x / self.size.x, f.y / self.size.y, f.w / self.size.x, f.h / self.size.y),
        );
        b.flush();
    }
}

fn decode(png: &[u8]) -> Image {
    Image::from_file_with_format(png, Some(ImageFormat::Png)).expect("a sprite sheet is damaged")
}

/// A hero's sheet, and how large this hero is drawn.
struct Costume {
    sheet: Sheet,
    bulk: Vec2,
}

/// The files for one form of a hero: picture, index, and which pixel is which part.
type HeroArt = [&'static [u8]; 3];

macro_rules! hero_art {
    ($name:literal) => {
        [
            include_bytes!(concat!("../assets/sprites/", $name, ".png")) as &[u8],
            include_bytes!(concat!("../assets/sprites/", $name, ".idx")),
            include_bytes!(concat!("../assets/sprites/", $name, ".mask.png")),
        ]
    };
}

/// Each class in its first form, and as it looks once fully evolved.
static HERO_ART: [[HeroArt; 2]; 6] = [
    [hero_art!("barbarian"), hero_art!("barbarian2")],
    [hero_art!("wizard"), hero_art!("wizard2")],
    [hero_art!("monk"), hero_art!("monk2")],
    [hero_art!("necromancer"), hero_art!("necromancer2")],
    [hero_art!("hunter"), hero_art!("hunter2")],
    [hero_art!("crusader"), hero_art!("crusader2")],
];

impl Costume {
    fn new(class: Class, look: &Look, form: usize) -> Self {
        let [png, index, mask] = HERO_ART[class as usize][usize::from(form >= 2)];
        let mut image = decode(png);
        look.paint(&mut image.bytes, &decode(mask).bytes);
        Self { sheet: Sheet::of(&image, index, false), bulk: look.bulk() * (1.0 + 0.045 * form as f32) }
    }
}

/// Every sprite sheet.
pub struct Cast {
    heroes: [Costume; 6],
    foes: [Sheet; 5],
    props: [Sheet; 10],
}

macro_rules! sheet {
    ($name:literal, $flashes:expr) => {
        Sheet::new(
            include_bytes!(concat!("../assets/sprites/", $name, ".png")),
            include_bytes!(concat!("../assets/sprites/", $name, ".idx")),
            $flashes,
        )
    };
}

impl Cast {
    pub fn new() -> Self {
        Self {
            heroes: CLASSES.map(|c| Costume::new(c, &Look::default(), 0)),
            foes: [
                sheet!("imp", true), sheet!("ghoul", true), sheet!("skeleton", true),
                sheet!("brute", true), sheet!("guardian", true),
            ],
            props: [
                sheet!("barrel", false), sheet!("crate", false), sheet!("urn", false), sheet!("brazier", false),
                sheet!("column", false), sheet!("statue", false), sheet!("tomb", false),
                sheet!("chest", false), sheet!("bones", false), sheet!("rack", false),
            ],
        }
    }

    /// Repaints a hero after a change of looks or form.
    pub fn dress(&mut self, class: Class, look: &Look, form: usize) {
        self.heroes[class as usize] = Costume::new(class, look, form);
    }

    /// Draws one of the six heroes with its feet at `feet`.
    #[allow(clippy::too_many_arguments)]
    pub fn hero(&self, class: Class, feet: Vec2, s: f32, light: [f32; 3], pose: Pose, fade: f32) {
        let Costume { sheet, bulk } = &self.heroes[class as usize];
        let (f, flip) = sheet.pick(&pose);
        let k = *bulk * (s * HERO_SCALE);
        let mut c = lit(light);
        c.a = fade;
        sheet.draw(&sheet.texture, f, flip, c, |o| feet + o * k);
    }

    pub fn hero_shadow(&self, class: Class, feet: Vec2, s: f32, pose: Pose) {
        let Costume { sheet, bulk } = &self.heroes[class as usize];
        cast_shadow(sheet, feet, s * bulk.y * HERO_SCALE, &pose, 1.0);
    }

    /// Draws a monster with its feet at `feet`. `flash` whitens it when hit.
    pub fn monster(&self, kind: Foe, feet: Vec2, radius: f32, light: [f32; 3], flash: f32, pose: Pose, fade: f32) {
        let sheet = &self.foes[kind as usize];
        let (f, flip) = sheet.pick(&pose);
        let k = kind.scale(radius);
        let mut c = lit(light);
        c.a = fade;
        sheet.draw(&sheet.texture, f, flip, c, |o| feet + o * k);
        if let (true, Some(white)) = (flash > 0.0, &sheet.white) {
            sheet.draw(white, f, flip, Color::new(1.0, 0.95, 0.88, flash * 0.75), |o| feet + o * k);
        }
    }

    pub fn monster_shadow(&self, kind: Foe, feet: Vec2, radius: f32, pose: Pose, fade: f32) {
        cast_shadow(&self.foes[kind as usize], feet, kind.scale(radius), &pose, fade);
    }

    pub fn prop(&self, kind: Scenery, feet: Vec2, s: f32, light: [f32; 3], fade: f32) {
        let sheet = &self.props[kind as usize];
        cast_shadow(sheet, feet, s, &STILL, 1.0);
        let (f, _) = sheet.pick(&STILL);
        let mut c = lit(light);
        c.a = fade;
        sheet.draw(&sheet.texture, f, false, c, |o| feet + o * s);
    }
}

const STILL: Pose = Pose {
    look: vec2(0.0, 1.0), walk: 0.0, moving: false, swing: 0.0, step: 0, time: 0.0, fallen: 0.0,
};

/// Sheet pixels to game units at a figure scale of 1.
const HERO_SCALE: f32 = 0.60;

/// How bright a figure is, given the light where it stands.
fn lit(light: [f32; 3]) -> Color {
    let mean = (light[0] + light[1] + light[2]) / 3.0;
    let [r, g, b] = light.map(|l| ((l + (mean - l) * 0.45) * 0.42 + 0.60).clamp(0.62, 1.0));
    Color::new(r, g, b, 1.0)
}

/// The figure's own outline laid along the floor, away from the light at the upper left.
fn cast_shadow(sheet: &Sheet, feet: Vec2, k: f32, pose: &Pose, fade: f32) {
    let (f, flip) = sheet.pick(pose);
    let lie = 1.0 - pose.fallen.min(1.0) * 0.75;
    sheet.draw(&sheet.texture, f, flip, Color::new(0.0, 0.0, 0.0, 0.46 * fade), |o| {
        feet + vec2(o.x - o.y * 0.62 * lie, o.y * if o.y < 0.0 { 0.36 } else { 1.0 }) * k
    });
}

/// The soft dark patch right under a figure.
pub fn shadow(at: Vec2, rx: f32, ry: f32) {
    draw_ellipse(at.x, at.y, rx * 1.25, ry * 1.25, 0.0, Color::new(0.0, 0.0, 0.0, 0.20));
    draw_ellipse(at.x, at.y, rx * 0.9, ry * 0.9, 0.0, Color::new(0.0, 0.0, 0.0, 0.32));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scenery {
    Barrel,
    Crate,
    Urn,
    Brazier,
    Column,
    Statue,
    Tomb,
    Chest,
    Bones,
    Rack,
}

// ---------------------------------------------------------------- monsters

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Foe {
    Imp,
    Ghoul,
    Skeleton,
    Brute,
    Guardian,
}

impl Foe {
    /// Trash monsters take their look from their walking speed, which never changes.
    pub fn of(boss: bool, elite: bool, speed: f32) -> Foe {
        if boss {
            Foe::Guardian
        } else if elite {
            Foe::Brute
        } else {
            match hash(speed.to_bits() as i32, 3) % 3 {
                0 => Foe::Imp,
                1 => Foe::Ghoul,
                _ => Foe::Skeleton,
            }
        }
    }
    /// Height in screen pixels for a monster of the given collision radius.
    pub fn height(self, radius: f32) -> f32 {
        match self {
            Foe::Imp => radius * 3.2,
            Foe::Ghoul => radius * 3.1,
            Foe::Skeleton => radius * 3.7,
            Foe::Brute => radius * 3.7,
            Foe::Guardian => radius * 4.3,
        }
    }
    /// Sheet pixels to game units.
    fn scale(self, radius: f32) -> f32 {
        match self {
            Foe::Imp | Foe::Ghoul => radius / 26.0,
            Foe::Skeleton => radius / 28.0,
            Foe::Brute => radius / 40.0,
            Foe::Guardian => radius / 50.0,
        }
    }
}

/// Slightly different colouring for each monster of a kind.
pub fn vary(light: [f32; 3], seed: f32) -> [f32; 3] {
    let h = seed.to_bits();
    [light[0] * (0.86 + 0.28 * unit(h, 1)), light[1] * (0.86 + 0.28 * unit(h, 2)), light[2] * (0.86 + 0.28 * unit(h, 3))]
}
