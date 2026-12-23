//! Heroes, monsters and props, drawn from sprite sheets.
//!
//! The sheets are rendered from original 3D models by `tools/sprites`. Each one
//! holds five facings, from towards the camera round to away from it; the other
//! three are mirror images. The sheets named `p_` are different: they are made from
//! supplied paintings by `tools/sprites/painted.py` and hold one facing each. The heroes
//! have three such sheets: from the front, the side and behind.

use std::cell::Cell;

use macroquad::prelude::*;

use crate::art::{picture, unit, Batch, Ink};
use crate::gpu::Gpu;
use crate::look::{Look, Part};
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

/// Collects figures for one layer and keeps the figure shader told about the sheet in use.
pub struct Stage<'a> {
    gpu: &'a Gpu,
    batch: Batch,
    sheet: Option<Texture2D>,
    /// Without shaders, everything is tinted by this instead of being lit.
    pub hand: Color,
    /// Without shaders, the middle of the screen counts as lit for menus too.
    pub flat: bool,
}

impl<'a> Stage<'a> {
    pub fn new(gpu: &'a Gpu) -> Self {
        Self { gpu, batch: Batch::new(Ink::Figure, None), sheet: None, hand: WHITE, flat: false }
    }
    /// For menus: figures in their own colours, whatever the light.
    pub fn plain(gpu: &'a Gpu) -> Self {
        Self { batch: Batch::new(Ink::Plain, None), flat: true, ..Self::new(gpu) }
    }
    fn onto(&mut self, texture: &Texture2D) {
        if self.sheet.as_ref() != Some(texture) {
            self.flush();
            if !self.flat {
                self.gpu.sheet(texture);
            }
            self.batch.onto(texture);
            self.sheet = Some(texture.clone());
        }
    }
    pub fn flush(&mut self) {
        self.batch.flush();
    }
}

#[derive(Clone, Copy)]
struct Frame {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    /// Top-left corner relative to the feet.
    left: f32,
    top: f32,
}

/// Where things sit on one painted frame of a hero, in sheet pixels from the feet.
#[derive(Clone, Copy)]
struct Joint {
    head: Vec2,
    /// The view of the headgear that fits: which direction and mirrored or not, how far it nods,
    /// and how far it still has to be turned in the picture.
    view: usize,
    flip: bool,
    nod: usize,
    roll: f32,
    /// The two ends of the weapon, or both fists, and whether it is nearer than the body.
    weapon: (Vec2, Vec2),
    near: bool,
    back: Vec2,
    /// Direction faced in the picture: 0 towards the camera, positive to the right.
    turn: f32,
}

/// Where glowing extras belong on a hero as drawn, in screen pixels.
#[derive(Clone, Copy)]
pub struct Marks {
    pub weapon: (Vec2, Vec2),
    pub near: bool,
    pub back: Vec2,
    pub turn: f32,
    /// Pixels to one unit of the model; the hero is about 1.8 units tall.
    pub unit: f32,
}

struct Sheet {
    texture: Texture2D,
    size: Vec2,
    dirs: usize,
    idle: usize,
    walk: usize,
    attack: usize,
    steps: usize,
    death: usize,
    frames: Vec<Frame>,
    joints: Vec<Joint>,
}

/// A sheet as it comes from its files: colours, and a byte for each pixel telling how much of it
/// is covered (in quarters, the low three bits) and which part of the figure it shows.
struct Leaf {
    image: Image,
    marks: Vec<u8>,
}

impl Leaf {
    fn new(color: &[u8], marks: &[u8]) -> Self {
        let marks = picture(marks).bytes.chunks_exact(4).map(|p| p[0]).collect();
        Self { image: picture(color), marks }
    }

    /// Copies a rectangle from another sheet.
    fn copy(&mut self, from: &Leaf, (x, y, w, h): (usize, usize, usize, usize), to: (usize, usize)) {
        let (a, b) = (from.image.width as usize, self.image.width as usize);
        for row in 0..h {
            let (i, j) = ((y + row) * a + x, (to.1 + row) * b + to.0);
            self.marks[j..j + w].copy_from_slice(&from.marks[i..i + w]);
            self.image.bytes[j * 4..(j + w) * 4].copy_from_slice(&from.image.bytes[i * 4..(i + w) * 4]);
        }
    }

    /// Sets how solid each pixel is, with colours multiplied by it so that soft edges blend
    /// without a fringe.
    fn cover(&mut self) {
        for (p, m) in self.image.bytes.chunks_exact_mut(4).zip(&self.marks) {
            let a = u32::from(m & 7).min(4);
            if a < 4 {
                for c in &mut p[..3] {
                    *c = (u32::from(*c) * a / 4) as u8;
                }
            }
            p[3] = (a * 255 / 4) as u8;
        }
    }

    /// Which parts of a hero's look there is enough of to see.
    fn parts(&self) -> u8 {
        let mut n = [0u32; 8];
        for m in &self.marks {
            n[(m >> 3) as usize & 7] += u32::from(m & 7 != 0);
        }
        (1..8).filter(|&i| n[i] > 700).fold(0, |all, i| all | 1 << i)
    }
}

/// Colours multiplied by their cover, so soft edges blend without a dark fringe.
fn cover(bytes: &mut [u8]) {
    for p in bytes.chunks_exact_mut(4) {
        let a = u32::from(p[3]);
        if a < 255 {
            for c in &mut p[..3] {
                *c = (u32::from(*c) * a / 255) as u8;
            }
        }
    }
}

fn upload(image: &Image) -> Texture2D {
    Texture2D::from_rgba8(image.width, image.height, &image.bytes)
}

fn number(bytes: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]])
}

/// Reads the frames of an index, beginning at its number `from`, moved down by `down`.
fn read_frames(index: &[u8], from: usize, count: usize, down: f32) -> Vec<Frame> {
    let n = |i: usize| number(index, i);
    (0..count)
        .map(|k| {
            let at = from + k * 6;
            Frame {
                x: f32::from(n(at)), y: f32::from(n(at + 1)) + down, w: f32::from(n(at + 2)), h: f32::from(n(at + 3)),
                left: f32::from(n(at + 4) as i16), top: f32::from(n(at + 5) as i16),
            }
        })
        .collect()
}

impl Sheet {
    /// `down` is how far down the texture this sheet begins.
    fn new(texture: Texture2D, index: &[u8], down: f32) -> Self {
        let n = |i: usize| number(index, i) as usize;
        let count = n(7);
        let first = 8 + count * 6;
        let joints = (0..(index.len() / 2 - first) / 14)
            .map(|k| {
                let v = |i: usize| f32::from(number(index, first + k * 14 + i) as i16);
                let at = |i: usize| vec2(v(i), v(i + 1)) / 8.0;
                Joint {
                    head: at(0), view: v(2) as usize, flip: v(3) != 0.0, nod: v(4) as usize, roll: v(5) / 100.0,
                    weapon: (at(6), at(8)), near: v(10) != 0.0, back: at(11), turn: v(13) * std::f32::consts::FRAC_PI_8,
                }
            })
            .collect();
        Self {
            size: vec2(texture.width(), texture.height()),
            texture,
            dirs: n(0),
            idle: n(1),
            walk: n(2),
            attack: n(3),
            steps: n(4),
            death: n(5),
            frames: read_frames(index, 8, count, down),
            joints,
        }
    }

    /// Which frame fits a pose, and whether it is mirrored.
    fn pick(&self, pose: &Pose) -> (usize, bool) {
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
        // A painting is visibly another picture when mirrored, so it does not turn over on
        // every small wobble of someone walking straight up or down the screen.
        let edge = if self.dirs > 1 { -0.01 } else { -0.3 };
        (dir * (self.frames.len() / self.dirs) + k, pose.look.x < edge)
    }
}

/// How one frame is to be drawn.
struct Paint {
    feet: Vec2,
    size: Vec2,
    flip: bool,
    tint: Color,
    /// Whiteness after a blow.
    flash: f32,
}

fn put(stage: &mut Stage, texture: &Texture2D, size: Vec2, f: &Frame, p: &Paint) {
    let side = if p.flip { -1.0 } else { 1.0 };
    let corner = |x: f32, y: f32| p.feet + vec2((f.left + x) * side, f.top + y) * p.size;
    let half = (f.w * 0.5 * p.size.x).max(1.0) * side;
    place(stage, texture, size, f, p, half, [corner(0.0, 0.0), corner(f.w, 0.0), corner(f.w, f.h), corner(0.0, f.h)]);
}

fn place(stage: &mut Stage, texture: &Texture2D, size: Vec2, f: &Frame, p: &Paint, half: f32, corners: [Vec2; 4]) {
    let mut c = p.tint;
    if !stage.gpu.on() {
        c = Color::new(c.r * stage.hand.r, c.g * stage.hand.g, c.b * stage.hand.b, c.a);
    }
    let data = vec4(p.feet.x, p.feet.y, p.flash.max(0.0), half);
    stage.onto(texture);
    stage.batch.quad(
        corners,
        [c; 4],
        (f.x / size.x, f.y / size.y, f.w / size.x, f.h / size.y),
        [data; 4],
    );
}

/// The figure's own outline laid along the floor. `lean` points away from the light and is
/// longer the lower the light hangs.
fn lay(stage: &mut Stage, texture: &Texture2D, size: Vec2, f: &Frame, p: &Paint, lean: Vec2) {
    let side = if p.flip { -1.0 } else { 1.0 };
    let way = if lean.length() > 0.05 { lean.normalize() } else { vec2(0.0, -1.0) };
    // The figure's width lies across the light, never folding over.
    let mut wide = way.perp();
    if wide.x < 0.0 {
        wide = -wide;
    }
    let wide = (wide + vec2(0.55, 0.0)).normalize();
    let corner = |x: f32, y: f32| {
        let (ox, oy) = ((f.left + x) * side * p.size.x, (f.top + y) * p.size.y);
        let up = (-oy).max(0.0);
        p.feet + vec2(wide.x, wide.y * 0.82) * ox + vec2(lean.x, lean.y * 0.82 - 0.10) * up + vec2(0.0, oy.max(0.0))
    };
    stage.onto(texture);
    stage.batch.quad(
        [corner(0.0, 0.0), corner(f.w, 0.0), corner(f.w, f.h), corner(0.0, f.h)],
        [p.tint; 4],
        (f.x / size.x, f.y / size.y, f.w / size.x, f.h / size.y),
        [vec4(p.feet.x, p.feet.y, -1.0, 1.0); 4],
    );
}

/// A hero's sheet, what is worn on the head, and how large this hero is drawn.
struct Costume {
    sheet: Sheet,
    /// Headgear lies at the foot of the same texture: nine directions with four nods each.
    gear: Vec<Frame>,
    bulk: Vec2,
    /// How large the head is, next to the one the headgear was made for.
    head: f32,
    parts: u8,
    /// Sheet pixels for each pixel of a rendered sheet: 1, or more for a painting.
    fine: f32,
    /// A painting seen from the side and from behind, for the hero being played.
    round: Option<[Sheet; 2]>,
    /// The view shown last: 0 the front, 1 the side, 2 the back.
    view: Cell<u8>,
}

/// Which view of a painting fits the way a hero faces. It holds on a little to the one shown
/// last, so that walking along the line between two does not flicker.
fn view_for(look: Vec2, last: u8) -> u8 {
    const HOLD: f32 = 6.0;
    let turn = look.x.abs().atan2(look.y).to_degrees();
    let side = if last == 0 { 60.0 + HOLD } else { 60.0 - HOLD };
    let back = if last == 2 { 122.0 - HOLD } else { 122.0 + HOLD };
    u8::from(turn > side) + u8::from(turn > back)
}

/// The files of one sheet: colours, cover with parts, and index.
type Files = [&'static [u8]; 3];

macro_rules! files {
    ($name:literal) => {
        [
            include_bytes!(concat!("../assets/sprites/", $name, ".jpg")) as &[u8],
            include_bytes!(concat!("../assets/sprites/", $name, ".a.png")),
            include_bytes!(concat!("../assets/sprites/", $name, ".idx")),
        ]
    };
}

/// Each class in its first form, and as it looks once fully evolved. The second set of files
/// holds the patches that take the headgear of the class off again.
static HERO_ART: [[(Files, Option<Files>); 2]; 6] = [
    [(files!("barbarian"), None), (files!("barbarian2"), Some(files!("barbarian2_b")))],
    [(files!("wizard"), Some(files!("wizard_b"))), (files!("wizard2"), Some(files!("wizard2_b")))],
    [(files!("monk"), None), (files!("monk2"), Some(files!("monk2_b")))],
    [(files!("necromancer"), Some(files!("necromancer_b"))), (files!("necromancer2"), Some(files!("necromancer2_b")))],
    [(files!("hunter"), Some(files!("hunter_b"))), (files!("hunter2"), Some(files!("hunter2_b")))],
    [(files!("crusader"), Some(files!("crusader_b"))), (files!("crusader2"), Some(files!("crusader2_b")))],
];
/// The classes there is a painting of.
static HERO_PAINT: [Option<Files>; 6] = [
    Some(files!("p_barbarian")),
    Some(files!("p_wizard")),
    Some(files!("p_monk")),
    Some(files!("p_necromancer")),
    Some(files!("p_hunter")),
    Some(files!("p_crusader")),
];

/// The same heroes painted from the side and from behind.
static HERO_ROUND: [[Files; 2]; 6] = [
    [files!("p_barbarian_side"), files!("p_barbarian_back")],
    [files!("p_wizard_side"), files!("p_wizard_back")],
    [files!("p_monk_side"), files!("p_monk_back")],
    [files!("p_necromancer_side"), files!("p_necromancer_back")],
    [files!("p_hunter_side"), files!("p_hunter_back")],
    [files!("p_crusader_side"), files!("p_crusader_back")],
];

/// Whether this class can be shown as a painting.
pub fn has_painting(class: Class) -> bool {
    HERO_PAINT[class as usize].is_some()
}

/// A painted sheet: colours, and a whole byte of cover for each pixel.
fn painted(color: &[u8], cover_of: &[u8]) -> Image {
    let mut image = picture(color);
    for (p, m) in image.bytes.chunks_exact_mut(4).zip(picture(cover_of).bytes.chunks_exact(4)) {
        p[3] = m[0];
    }
    cover(&mut image.bytes);
    image
}

static HEADGEAR: Files = files!("headgear");
/// Nine directions of 32 frames: eight kinds with four nods each.
const VIEWS: usize = 9;

/// The frames of one kind of headgear, direction by direction.
fn headgear(kind: usize) -> Vec<Frame> {
    let all = read_frames(HEADGEAR[2], 8, VIEWS * 32, 0.0);
    (0..VIEWS * 4).map(|i| all[i / 4 * 32 + kind * 4 + i % 4]).collect()
}

impl Costume {
    fn new(class: Class, look: &Look, form: usize) -> Self {
        if let (Some([color, alpha, index]), true) = (HERO_PAINT[class as usize], look.sculpted == 0) {
            const FINE: f32 = 2.0;
            return Self {
                sheet: Sheet::new(upload(&painted(color, alpha)), index, 0.0),
                gear: Vec::new(),
                bulk: look.bulk() * (1.0 + 0.045 * form as f32) / FINE,
                head: 1.0,
                parts: 0,
                fine: FINE,
                round: None,
                view: Cell::new(0),
            };
        }
        let (files, bare) = &HERO_ART[class as usize][usize::from(form >= 2)];
        let mut leaf = Leaf::new(files[0], files[1]);
        let head = look.get(Part::Head);
        if let (Some([color, marks, index]), true) = (bare, head > 0) {
            let patch = Leaf::new(color, marks);
            let frames = read_frames(files[2], 8, number(files[2], 7) as usize, 0.0);
            for (i, f) in frames.iter().enumerate() {
                let n = |k: usize| number(index, i * 6 + k) as usize;
                leaf.copy(&patch, (n(0), n(1), n(2), n(3)), (f.x as usize + n(4), f.y as usize + n(5)));
            }
        }
        look.paint(&mut leaf.image.bytes, &leaf.marks);
        let mut parts = leaf.parts();
        let mut gear = Vec::new();
        if head > 1 {
            // Only the kind that is worn, laid out in rows below the hero.
            gear = headgear(head - 2);
            let all = Leaf::new(HEADGEAR[0], HEADGEAR[1]);
            let wide = leaf.image.width as usize;
            let (mut x, mut y, mut row) = (2, 2, 0);
            let spots: Vec<(usize, usize)> = gear.iter().map(|f| {
                let (w, h) = (f.w as usize, f.h as usize);
                if x + w + 2 > wide {
                    (x, y, row) = (2, y + row + 2, 0);
                }
                let at = (x, y);
                x += w + 2;
                row = row.max(h);
                at
            }).collect();
            let tall = y + row + 2;
            let mut own = Leaf { image: Image { bytes: vec![0; wide * tall * 4], width: wide as u16, height: tall as u16 }, marks: vec![0; wide * tall] };
            for (f, &to) in gear.iter_mut().zip(&spots) {
                own.copy(&all, (f.x as usize, f.y as usize, f.w as usize, f.h as usize), to);
                (f.x, f.y) = (to.0 as f32, to.1 as f32 + f32::from(leaf.image.height));
            }
            look.paint(&mut own.image.bytes, &own.marks);
            parts |= own.parts();
            leaf.image.bytes.append(&mut own.image.bytes);
            leaf.marks.append(&mut own.marks);
            leaf.image.height += tall as u16;
        }
        leaf.cover();
        Self {
            sheet: Sheet::new(upload(&leaf.image), files[2], 0.0),
            gear,
            bulk: look.bulk() * (1.0 + 0.045 * form as f32),
            head: [1.0, 0.95, 0.98, 0.94, 0.94, 0.97][class as usize],
            parts,
            fine: 1.0,
            round: None,
            view: Cell::new(0),
        }
    }

    /// The sheet to draw from, the frame in it, and whether that is mirrored.
    fn pick(&self, pose: &Pose) -> (&Sheet, usize, bool) {
        let Some([side, back]) = &self.round else {
            let (i, flip) = self.sheet.pick(pose);
            return (&self.sheet, i, flip);
        };
        self.view.set(view_for(pose.look, self.view.get()));
        let sheet = [&self.sheet, side, back][self.view.get() as usize];
        let (i, flip) = sheet.pick(pose);
        (sheet, i, if self.view.get() == 1 { pose.look.x < 0.0 } else { flip })
    }

    /// Draws the hero, then the headgear on top.
    fn draw(&self, stage: &mut Stage, feet: Vec2, s: f32, tint: Color, pose: &Pose, flash: f32) {
        let (sheet, i, flip) = self.pick(pose);
        let p = Paint { feet, size: self.bulk * (s * HERO_SCALE), flip, tint, flash };
        put(stage, &sheet.texture, sheet.size, &sheet.frames[i], &p);
        let (Some(j), false) = (sheet.joints.get(i), self.gear.is_empty()) else { return };
        let f = &self.gear[j.view.min(VIEWS - 1) * 4 + j.nod.min(3)];
        let (sin, cos) = j.roll.sin_cos();
        let corner = |x: f32, y: f32| {
            let q = vec2((f.left + x) * if j.flip { -1.0 } else { 1.0 }, f.top + y) * self.head;
            let q = j.head + vec2(q.x * cos - q.y * sin, q.x * sin + q.y * cos);
            feet + vec2(if flip { -q.x } else { q.x }, q.y) * p.size
        };
        let side = if flip != j.flip { -1.0 } else { 1.0 };
        let half = (f.w * 0.5 * p.size.x).max(1.0) * side;
        place(stage, &sheet.texture, sheet.size, f, &p, half, [corner(0.0, 0.0), corner(f.w, 0.0), corner(f.w, f.h), corner(0.0, f.h)]);
    }

    fn marks(&self, feet: Vec2, s: f32, pose: &Pose) -> Marks {
        let (sheet, i, flip) = self.pick(pose);
        let size = self.bulk * (s * HERO_SCALE);
        let side = if flip { -1.0 } else { 1.0 };
        let at = |p: Vec2| feet + vec2(p.x * side, p.y) * size;
        let j = &sheet.joints[i];
        Marks {
            weapon: (at(j.weapon.0), at(j.weapon.1)), near: j.near, back: at(j.back), turn: j.turn * side, unit: 92.0 * self.fine * size.y,
        }
    }
}

struct Furniture {
    texture: Texture2D,
    size: Vec2,
    frames: Vec<Frame>,
}

/// Every sprite sheet. They are loaded one at a time by `load`.
pub struct Cast {
    heroes: Vec<Costume>,
    foes: Vec<Sheet>,
    props: Option<Furniture>,
    /// Companions: five kinds with four frames each, seen from five directions.
    pets: Option<Furniture>,
    /// Every kind of headgear, for the pictures on the character screen.
    wardrobe: Option<Furniture>,
}

/// Everything but the Guardian shares one texture, so a mixed crowd is drawn in one go.
/// In the order of `Foe`.
fn load_crowd() -> [Sheet; 7] {
    let crowd = [
        files!("p_imp"), files!("p_spider"), files!("p_skeleton"), files!("p_brute"), files!("p_thief"),
        files!("p_goatman"), files!("p_cultist"),
    ];
    let mut all: Vec<u8> = Vec::new();
    let mut downs = [0u16; 7];
    let (mut wide, mut tall) = (0, 0);
    for (i, [color, marks, _]) in crowd.iter().enumerate() {
        let image = painted(color, marks);
        downs[i] = tall;
        wide = image.width;
        tall += image.height;
        all.extend_from_slice(&image.bytes);
    }
    let texture = Texture2D::from_rgba8(wide, tall, &all);
    [0, 1, 2, 3, 4, 5, 6].map(|i| Sheet::new(texture.clone(), crowd[i][2], f32::from(downs[i])))
}

fn load_guardian() -> Sheet {
    let [color, marks, index] = files!("p_warden");
    Sheet::new(upload(&painted(color, marks)), index, 0.0)
}

/// A sheet of single pictures in their own colours.
fn load_small([color, marks, index]: Files, count: usize) -> Furniture {
    let mut leaf = Leaf::new(color, marks);
    leaf.cover();
    let texture = upload(&leaf.image);
    Furniture { size: vec2(texture.width(), texture.height()), texture, frames: read_frames(index, 8, count, 0.0) }
}

fn load_props() -> Furniture {
    let mut image = picture(include_bytes!("../assets/sprites/props.jpg"));
    let mask = picture(include_bytes!("../assets/sprites/props.a.png"));
    for (p, m) in image.bytes.chunks_exact_mut(4).zip(mask.bytes.chunks_exact(4)) {
        p[3] = m[0];
    }
    cover(&mut image.bytes);
    let index: &[u8] = include_bytes!("../assets/sprites/props.idx");
    let frames = read_frames(index, 0, index.len() / 12, 0.0);
    let texture = upload(&image);
    Furniture { size: vec2(texture.width(), texture.height()), texture, frames }
}

impl Cast {
    /// How many pieces of work `load` is split into.
    pub const PIECES: usize = 9;

    pub fn new() -> Self {
        Self { heroes: Vec::new(), foes: Vec::new(), props: None, pets: None, wardrobe: None }
    }

    /// Loads one more sheet, dressing each hero in the given look and form. Returns how many
    /// pieces are done.
    pub fn load(&mut self, looks: &[(Look, usize); 6]) -> usize {
        let n = self.heroes.len();
        if n < 6 {
            let (look, form) = &looks[n];
            self.heroes.push(Costume::new(CLASSES[n], look, *form));
            return n + 1;
        }
        match self.foes.len() {
            0 => {
                self.foes.extend(load_crowd());
                7
            }
            7 => {
                self.foes.push(load_guardian());
                8
            }
            _ => {
                self.props.get_or_insert_with(load_props);
                self.pets.get_or_insert_with(|| load_small(files!("companions"), 100));
                Self::PIECES
            }
        }
    }

    /// Repaints a hero after a change of looks or form.
    pub fn dress(&mut self, class: Class, look: &Look, form: usize) {
        self.heroes[class as usize] = Costume::new(class, look, form);
    }

    /// Makes sure the hero being played can be seen from every side, if painted. The other
    /// heroes only ever face the viewer, and keeping theirs would take a phone's memory.
    pub fn turn_out(&mut self, class: Class) {
        for (i, hero) in self.heroes.iter_mut().enumerate() {
            if i != class as usize {
                hero.round = None;
                hero.view.set(0);
            } else if hero.fine > 1.0 && hero.round.is_none() {
                hero.round = Some(HERO_ROUND[i].map(|[color, alpha, index]| Sheet::new(upload(&painted(color, alpha)), index, 0.0)));
            }
        }
    }

    /// Whether a part of the look can be seen on this hero as they are dressed now.
    pub fn shows(&self, class: Class, part: Part) -> bool {
        let hero = &self.heroes[class as usize];
        // A painting cannot change its hat either.
        if part == Part::Head && hero.fine > 1.0 {
            return false;
        }
        part.mark().is_none_or(|m| hero.parts & (1 << m) != 0)
    }

    /// Where the hero's head, weapon and back are.
    pub fn marks(&self, class: Class, feet: Vec2, s: f32, pose: &Pose) -> Marks {
        self.heroes[class as usize].marks(feet, s * crate::art::depth().size(feet.y), pose)
    }

    /// How many frames this hero's blow is drawn in.
    pub fn attack_frames(&self, class: Class) -> usize {
        self.heroes[class as usize].sheet.attack
    }

    /// Gets the pictures of all headgear ready.
    pub fn open_wardrobe(&mut self) {
        self.wardrobe.get_or_insert_with(|| load_small(HEADGEAR, VIEWS * 32));
    }

    fn scenery(&self, kind: Scenery) -> (&Furniture, &Frame) {
        let f = self.props.as_ref().expect("the props are loaded before anything is drawn");
        (f, &f.frames[kind as usize])
    }
}

impl Stage<'_> {
    /// Draws one of the six heroes with its feet at `feet`.
    #[allow(clippy::too_many_arguments)]
    pub fn hero(&mut self, cast: &Cast, class: Class, feet: Vec2, s: f32, tint: Color, pose: Pose, flash: f32) {
        cast.heroes[class as usize].draw(self, feet, s * crate::art::depth().size(feet.y), tint, &pose, flash);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hero_shadow(&mut self, cast: &Cast, class: Class, feet: Vec2, s: f32, pose: Pose, (lean, dark): (Vec2, f32)) {
        let hero = &cast.heroes[class as usize];
        let (sheet, i, flip) = hero.pick(&pose);
        let s = s * crate::art::depth().size(feet.y);
        let p = Paint { feet, size: hero.bulk * (s * HERO_SCALE), flip, tint: Color::new(0.0, 0.0, 0.0, dark), flash: 0.0 };
        lay(self, &sheet.texture, sheet.size, &sheet.frames[i], &p, lean * (1.0 - pose.fallen.min(1.0) * 0.75));
    }

    /// Draws a monster with its feet at `feet`. `flash` whitens it when hit.
    #[allow(clippy::too_many_arguments)]
    pub fn monster(&mut self, cast: &Cast, kind: Foe, feet: Vec2, radius: f32, tint: Color, flash: f32, pose: Pose) {
        self.struck(cast, kind, feet, radius, tint, flash, 0.0, pose);
    }

    /// The same, squashed by a blow that has just landed: `jolt` runs from 1 down to 0.
    #[allow(clippy::too_many_arguments)]
    pub fn struck(&mut self, cast: &Cast, kind: Foe, feet: Vec2, radius: f32, tint: Color, flash: f32, jolt: f32, pose: Pose) {
        let sheet = &cast.foes[kind as usize];
        let (i, flip) = sheet.pick(&pose);
        let k = kind.scale(radius) * crate::art::depth().size(feet.y);
        let size = vec2(k * (1.0 + 0.16 * jolt), k * (1.0 - 0.13 * jolt));
        put(self, &sheet.texture, sheet.size, &sheet.frames[i], &Paint { feet, size, flip, tint, flash });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn monster_shadow(&mut self, cast: &Cast, kind: Foe, feet: Vec2, radius: f32, pose: Pose, (lean, dark): (Vec2, f32), fade: f32) {
        let sheet = &cast.foes[kind as usize];
        let (i, flip) = sheet.pick(&pose);
        let k = kind.scale(radius) * crate::art::depth().size(feet.y);
        let p = Paint { feet, size: vec2(k, k), flip, tint: Color::new(0.0, 0.0, 0.0, dark * fade), flash: 0.0 };
        lay(self, &sheet.texture, sheet.size, &sheet.frames[i], &p, lean * (1.0 - pose.fallen.min(1.0) * 0.75));
    }

    /// Head and shoulders of a hero facing the player, `r` pixels to each side of `mid`.
    pub fn portrait(&mut self, cast: &Cast, class: Class, mid: Vec2, r: f32) {
        let Costume { sheet, gear, head, fine, .. } = &cast.heroes[class as usize];
        // A little below the middle of the head, and 29 rendered pixels to each side of it.
        let half = 29.0 * fine;
        let look = sheet.joints.first().map_or(vec2(0.0, -108.0), |j| j.head) + vec2(0.0, 5.0 * fine);
        let window = Rect::new(look.x - half, look.y - half, half * 2.0, half * 2.0);
        self.onto(&sheet.texture);
        let mut cut = |f: &Frame, at: Vec2, k: f32| {
            // The part of the frame that falls inside the window.
            let (x, y) = (at.x + f.left * k, at.y + f.top * k);
            let (l, t) = ((window.x - x).max(0.0), (window.y - y).max(0.0));
            let (right, low) = ((window.x + window.w - x).min(f.w * k), (window.y + window.h - y).min(f.h * k));
            if right <= l || low <= t {
                return;
            }
            let p = |a: f32, b: f32| mid + (vec2(x + a, y + b) - look) * (r / half);
            self.batch.quad(
                [p(l, t), p(right, t), p(right, low), p(l, low)], [WHITE; 4],
                ((f.x + l / k) / sheet.size.x, (f.y + t / k) / sheet.size.y, (right - l) / k / sheet.size.x, (low - t) / k / sheet.size.y), [Vec4::ZERO; 4],
            );
        };
        cut(&sheet.frames[0], Vec2::ZERO, 1.0);
        if let (Some(j), false) = (sheet.joints.first(), gear.is_empty()) {
            cut(&gear[j.view * 4 + j.nod], j.head, *head);
        }
    }

    /// A picture of one kind of headgear, at most `r` pixels to each side of `mid`.
    pub fn hat(&mut self, cast: &Cast, kind: usize, mid: Vec2, r: f32) {
        let Some(w) = &cast.wardrobe else { return };
        // Turned a little to the side, head held level.
        let f = &w.frames[32 + kind * 4 + 1];
        let k = (r * 2.0 / f.w.max(f.h)).min(1.6);
        let half = vec2(f.w, f.h) * k * 0.5;
        self.onto(&w.texture);
        self.batch.quad(
            [mid - half, mid + vec2(half.x, -half.y), mid + half, mid + vec2(-half.x, half.y)], [WHITE; 4],
            (f.x / w.size.x, f.y / w.size.y, f.w / w.size.x, f.h / w.size.y), [Vec4::ZERO; 4],
        );
    }

    /// Draws a companion hovering at `at` and looking along `look`. `beat` runs through its frames.
    #[allow(clippy::too_many_arguments)]
    pub fn pet(&mut self, cast: &Cast, kind: usize, at: Vec2, look: Vec2, s: f32, tint: Color, beat: f32) {
        let Some(f) = &cast.pets else { return };
        let dir = ((look.x.abs().atan2(look.y) / std::f32::consts::PI * 4.0).round() as usize).min(4);
        let s = s * crate::art::depth().size(at.y);
        let frame = &f.frames[dir * 20 + kind * 4 + (beat.rem_euclid(1.0) * 4.0) as usize % 4];
        put(self, &f.texture, f.size, frame, &Paint { feet: at, size: vec2(s, s), flip: look.x < -0.01, tint, flash: 0.0 });
    }

    pub fn furniture(&mut self, cast: &Cast, kind: Scenery, feet: Vec2, s: f32, tint: Color, fade: f32) {
        let (f, frame) = cast.scenery(kind);
        // Colours are stored multiplied by cover, so fading scales the whole pixel.
        let tint = Color::new(tint.r, tint.g, tint.b, fade);
        let depth = crate::art::depth();
        let s = s * depth.size(feet.y);
        // Tall things lean away from the middle, like the walls do.
        let lean = depth.lean(feet.x);
        let corner = |x: f32, y: f32| {
            let q = vec2(frame.left + x, frame.top + y) * s;
            feet + vec2(q.x - q.y.min(0.0) * lean, q.y)
        };
        let half = (frame.w * 0.5 * s).max(1.0);
        let p = Paint { feet, size: vec2(s, s), flip: false, tint, flash: 0.0 };
        place(self, &f.texture, f.size, frame, &p, half, [corner(0.0, 0.0), corner(frame.w, 0.0), corner(frame.w, frame.h), corner(0.0, frame.h)]);
    }

    pub fn furniture_shadow(&mut self, cast: &Cast, kind: Scenery, feet: Vec2, s: f32, (lean, dark): (Vec2, f32)) {
        let (f, frame) = cast.scenery(kind);
        let s = s * crate::art::depth().size(feet.y);
        let p = Paint { feet, size: vec2(s, s), flip: false, tint: Color::new(0.0, 0.0, 0.0, dark), flash: 0.0 };
        lay(self, &f.texture, f.size, frame, &p, lean);
    }
}

/// Sheet pixels to game units at a figure scale of 1.
const HERO_SCALE: f32 = 0.60;

/// One-frame props, in the order `tools/sprites/props.py` packs them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scenery {
    Column,
    Statue,
    Tomb,
    Bones,
    Rack,
    Brazier,
    Barrel,
    Crate,
    Urn,
    Chest,
    Gate,
    Shrine,
    Archway,
    Pillar,
    Candelabra,
    Bookshelf,
    Skulls,
    Sarcophagus,
    Obelisk,
    Anvil,
    Crucible,
    Boiler,
    Mushrooms,
    Stalagmite,
    Crystals,
    Fern,
    Font,
    Candles,
    Lamp,
}

// ---------------------------------------------------------------- monsters

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Foe {
    Imp,
    Spider,
    Skeleton,
    Brute,
    /// Runs off with the gold.
    Thief,
    /// A horned spearman that lunges.
    Goatman,
    /// Stands off and throws green fire.
    Cultist,
    Guardian,
}

impl Foe {
    /// Height in screen pixels for a monster of the given collision radius.
    pub fn height(self, radius: f32) -> f32 {
        match self {
            Foe::Spider => radius * 3.5,
            Foe::Imp => radius * 3.5,
            Foe::Skeleton | Foe::Brute => radius * 3.8,
            Foe::Cultist => radius * 4.0,
            Foe::Goatman => radius * 4.3,
            Foe::Thief => radius * 4.3,
            Foe::Guardian => radius * 4.6,
        }
    }
    /// Sheet pixels to game units.
    fn scale(self, radius: f32) -> f32 {
        match self {
            // Paintings: the height wanted over the height of the figure on its sheet.
            Foe::Imp => self.height(radius) / 134.0,
            Foe::Skeleton => self.height(radius) / 170.0,
            Foe::Brute => self.height(radius) / 200.0,
            Foe::Thief => self.height(radius) / 146.0,
            Foe::Spider => self.height(radius) / 170.0,
            Foe::Goatman => self.height(radius) / 205.0,
            Foe::Cultist => self.height(radius) / 200.0,
            Foe::Guardian => self.height(radius) / 330.0,
        }
    }
}

/// Slightly different colouring for each monster of a kind.
pub fn vary(seed: f32) -> Color {
    let h = seed.to_bits();
    let k = |n: u32| 0.80 + 0.20 * unit(h, n);
    Color::new(k(1), k(2), k(3), 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_painted_hero_turns_with_the_way_they_face() {
        assert_eq!(view_for(vec2(0.0, 1.0), 0), 0);
        assert_eq!(view_for(vec2(0.7, 0.7), 0), 0);
        assert_eq!(view_for(vec2(1.0, 0.0), 0), 1);
        assert_eq!(view_for(vec2(-1.0, 0.0), 2), 1);
        assert_eq!(view_for(vec2(-0.7, -0.7), 1), 2);
        assert_eq!(view_for(vec2(0.0, -1.0), 0), 2);
    }

    #[test]
    fn a_wobble_does_not_turn_the_hero_back_and_forth() {
        for degrees in 0..180 {
            let at = |d: f32| vec2(d.to_radians().sin(), d.to_radians().cos());
            for last in 0..3 {
                let (low, high) = (at(degrees as f32 - 4.0), at(degrees as f32 + 4.0));
                let settled = view_for(high, view_for(low, last));
                assert_eq!(view_for(low, settled), settled);
            }
        }
    }

    #[test]
    fn every_view_moves_in_step_with_the_front() {
        for (front, round) in HERO_PAINT.iter().zip(&HERO_ROUND) {
            let shape = |f: &Files| (0..8).map(|i| number(f[2], i)).collect::<Vec<_>>();
            for view in round {
                assert_eq!(shape(front.as_ref().expect("every hero is painted")), shape(view));
            }
        }
    }
}
