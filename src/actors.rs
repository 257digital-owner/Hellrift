//! Heroes, monsters and props, drawn from pictures.
//!
//! Heroes and monsters are paintings that bend as they move (`rig.rs`, `gait.rs`), posed afresh
//! every frame. A hero can also be shown as a model that can be dressed; those come as sheets
//! of ready pictures from `tools/sprites`, five facings each, the other three being mirrored.

use macroquad::prelude::*;

use crate::story::Who as Person;
use crate::tavern::Furnish;
use crate::art::{picture, unit, Batch, Ink};
use crate::gait::{Pose, Turn};
use crate::gpu::Gpu;
use crate::look::{Look, Part};
use crate::player::{Class, CLASSES};
use crate::rig::{Studio, Who};
use crate::solid::{Fight, Showing, Solid};

/// Collects figures for one layer and keeps the figure shader told about the sheet in use.
pub struct Stage<'a> {
    gpu: &'a Gpu,
    batch: Batch,
    solid: Option<Batch>,
    sheet: Option<Texture2D>,
    /// Without shaders, everything is tinted by this instead of being lit.
    pub hand: Color,
    /// Without shaders, the middle of the screen counts as lit for menus too.
    pub flat: bool,
}

impl<'a> Stage<'a> {
    pub fn new(gpu: &'a Gpu) -> Self {
        Self { gpu, batch: Batch::new(Ink::Figure, None), solid: gpu.on().then(|| Batch::new(Ink::Solid, None)), sheet: None, hand: WHITE, flat: false }
    }
    /// For menus: figures in their own colours, whatever the light.
    pub fn plain(gpu: &'a Gpu) -> Self {
        Self { batch: Batch::new(Ink::Plain, None), solid: None, flat: true, ..Self::new(gpu) }
    }
    fn onto(&mut self, texture: &Texture2D) {
        // Pictures and solid figures keep their order.
        if let Some(b) = &mut self.solid {
            b.flush();
        }
        if self.sheet.as_ref() != Some(texture) {
            self.batch.flush();
            if !self.flat {
                self.gpu.sheet(texture);
            }
            self.batch.onto(texture);
            self.sheet = Some(texture.clone());
        }
    }
    pub fn flush(&mut self) {
        self.batch.flush();
        if let Some(b) = &mut self.solid {
            b.flush();
        }
    }
    /// Whether figures are solid here. Menus show them as paintings, and so does a browser without
    /// shaders.
    pub fn solid(&self) -> bool {
        self.solid.is_some()
    }
    /// The batch for solid figures, once whatever comes before them is drawn.
    fn carve(&mut self, ink: Ink) -> Option<&mut Batch> {
        self.batch.flush();
        let b = self.solid.as_mut()?;
        b.dip(ink);
        Some(b)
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
    /// How large one of its pixels is, in the units figures are measured in.
    unit: f32,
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
                left: f32::from(n(at + 4) as i16), top: f32::from(n(at + 5) as i16), unit: 1.0,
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
        } else if pose.run > 0.35 && self.walk > 0 {
            self.idle + part((pose.walk / std::f32::consts::TAU).rem_euclid(1.0), self.walk)
        } else {
            part((pose.time * 0.6).rem_euclid(1.0), self.idle)
        };
        (dir * (self.frames.len() / self.dirs) + k, pose.look.x < -0.01)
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
    let (w, h) = (f.w * f.unit, f.h * f.unit);
    let half = (w * 0.5 * p.size.x).max(1.0) * side;
    place(stage, texture, size, f, p, half, [corner(0.0, 0.0), corner(w, 0.0), corner(w, h), corner(0.0, h)]);
}

/// A head-over-heels roll: the figure draws into a ball about its own middle, turns right round
/// the way it is going and dips to the floor half way. `t` runs from 0 to 1.
fn tumble(stage: &mut Stage, texture: &Texture2D, size: Vec2, f: &Frame, p: &Paint, t: f32) {
    let side = if p.flip { -1.0 } else { 1.0 };
    let (w, h) = (f.w * f.unit, f.h * f.unit);
    // The middle of the body, a little below the middle of the picture.
    let middle = p.feet + vec2((f.left + w * 0.5) * side, f.top + h * 0.56) * p.size;
    let low = (std::f32::consts::PI * t).sin();
    let at = middle + vec2(0.0, (p.feet.y - middle.y) * 0.38 * low);
    let (s, c) = (t * std::f32::consts::TAU * side).sin_cos();
    let ball = 1.0 - 0.34 * low;
    let corner = |x: f32, y: f32| {
        let d = (p.feet + vec2((f.left + x) * side, f.top + y) * p.size - middle) * ball;
        at + vec2(d.x * c - d.y * s, d.x * s + d.y * c)
    };
    let half = (w * 0.5 * p.size.x).max(1.0) * side;
    place(stage, texture, size, f, p, half, [corner(0.0, 0.0), corner(w, 0.0), corner(w, h), corner(0.0, h)]);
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
    let (w, h) = (f.w * f.unit, f.h * f.unit);
    stage.batch.quad(
        [corner(0.0, 0.0), corner(w, 0.0), corner(w, h), corner(0.0, h)],
        [p.tint; 4],
        (f.x / size.x, f.y / size.y, f.w / size.x, f.h / size.y),
        [vec4(p.feet.x, p.feet.y, -1.0, 1.0); 4],
    );
}

/// A hero as a model: the sheet, what is worn on the head, and how large the head is.
struct Costume {
    sheet: Sheet,
    /// Headgear lies at the foot of the same texture: nine directions with four nods each.
    gear: Vec<Frame>,
    /// How large the head is, next to the one the headgear was made for.
    head: f32,
    parts: u8,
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
macro_rules! pages {
    ($name:literal) => {
        [
            include_bytes!(concat!("../assets/sprites/", $name, ".jpg")) as &[u8],
            include_bytes!(concat!("../assets/sprites/", $name, ".a.png")),
            include_bytes!(concat!("../assets/sprites/", $name, ".rig")),
        ]
    };
}

/// The paintings: each class from the front, the side and behind, then all the monsters.
static PAINTINGS: [crate::rig::Pages; 7] = [
    pages!("p_barbarian"), pages!("p_wizard"), pages!("p_monk"), pages!("p_necromancer"), pages!("p_hunter"), pages!("p_crusader"),
    pages!("p_foes"),
];
const FOES: usize = 6;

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
            head: [1.0, 0.95, 0.98, 0.94, 0.94, 0.97][class as usize],
            parts,
        }
    }

    /// Draws the hero, then the headgear on top.
    fn draw(&self, stage: &mut Stage, p: &Paint, pose: &Pose) {
        let sheet = &self.sheet;
        let (i, flip) = sheet.pick(pose);
        let p = &Paint { flip, ..*p };
        put(stage, &sheet.texture, sheet.size, &sheet.frames[i], p);
        let (Some(j), false) = (sheet.joints.get(i), self.gear.is_empty()) else { return };
        let f = &self.gear[j.view.min(VIEWS - 1) * 4 + j.nod.min(3)];
        let (sin, cos) = j.roll.sin_cos();
        let corner = |x: f32, y: f32| {
            let q = vec2((f.left + x) * if j.flip { -1.0 } else { 1.0 }, f.top + y) * self.head;
            let q = j.head + vec2(q.x * cos - q.y * sin, q.x * sin + q.y * cos);
            p.feet + vec2(if flip { -q.x } else { q.x }, q.y) * p.size
        };
        let side = if flip != j.flip { -1.0 } else { 1.0 };
        let half = (f.w * 0.5 * p.size.x).max(1.0) * side;
        place(stage, &sheet.texture, sheet.size, f, p, half, [corner(0.0, 0.0), corner(f.w, 0.0), corner(f.w, f.h), corner(0.0, f.h)]);
    }

    fn marks(&self, feet: Vec2, size: Vec2, pose: &Pose) -> Marks {
        let (i, flip) = self.sheet.pick(pose);
        let side = if flip { -1.0 } else { 1.0 };
        let at = |p: Vec2| feet + vec2(p.x * side, p.y) * size;
        let j = &self.sheet.joints[i];
        Marks { weapon: (at(j.weapon.0), at(j.weapon.1)), near: j.near, back: at(j.back), turn: j.turn * side, unit: 92.0 * size.y }
    }
}

struct Furniture {
    texture: Texture2D,
    size: Vec2,
    frames: Vec<Frame>,
}

/// Someone who has to be posed before the frame is drawn, and how large they will be.
pub enum Sitting {
    Hero(Class, Pose, f32),
    Foe(Foe, Pose, f32),
}

/// The pose for the small portrait beside the life bar, and the size to sit for it at.
pub const PORTRAIT: Pose = Pose {
    look: vec2(0.0, 1.0), turn: Turn { view: 0, left: false, age: 9.0 }, yaw: 0.0,
    walk: 0.0, run: 0.0, swing: 0.0, step: 0, time: 0.0, fallen: 0.0, dash: 0.0, reel: 0.0, tumble: 0.0,
};
pub const PORTRAIT_SIZE: f32 = 1.55;

/// The painting that shows a hero in this pose.
fn hero(class: Class, pose: &Pose) -> Who {
    (class as usize, pose.turn.view as usize)
}

/// The solid models: heroes in the order of their classes, monsters in the order of their kinds, then
/// the townsfolk.
pub static MODELS: [(&str, &[u8], Fight); 22] = [
    ("barbarian", include_bytes!("../models/heroes/barbarian.glb"), Fight::Strike),
    ("wizard", include_bytes!("../models/heroes/wizard.glb"), Fight::Cast),
    ("monk", include_bytes!("../models/heroes/monk.glb"), Fight::Strike),
    ("necromancer", include_bytes!("../models/heroes/necromancer.glb"), Fight::Cast),
    ("hunter", include_bytes!("../models/heroes/hunter.glb"), Fight::Shoot),
    ("crusader", include_bytes!("../models/heroes/crusader.glb"), Fight::Strike),
    ("imp", include_bytes!("../models/enemies/imp.glb"), Fight::Strike),
    ("spider", include_bytes!("../models/enemies/spider.glb"), Fight::Bite),
    ("skeleton", include_bytes!("../models/enemies/skeleton.glb"), Fight::Strike),
    ("brute", include_bytes!("../models/enemies/brute.glb"), Fight::Strike),
    ("thief", include_bytes!("../models/enemies/thief.glb"), Fight::Strike),
    ("goatman", include_bytes!("../models/enemies/goatman.glb"), Fight::Strike),
    ("cultist", include_bytes!("../models/enemies/cultist.glb"), Fight::Cast),
    ("guardian", include_bytes!("../models/enemies/guardian.glb"), Fight::Strike),
    ("maren", include_bytes!("../models/npcs/maren.glb"), Fight::Strike),
    ("tovin", include_bytes!("../models/npcs/tovin.glb"), Fight::Strike),
    ("ysolde", include_bytes!("../models/npcs/ysolde.glb"), Fight::Cast),
    ("bram", include_bytes!("../models/npcs/bram.glb"), Fight::Strike),
    ("fizz", include_bytes!("../models/npcs/fizz.glb"), Fight::Cast),
    ("silas", include_bytes!("../models/npcs/silas.glb"), Fight::Strike),
    ("corwin", include_bytes!("../models/npcs/corwin.glb"), Fight::Cast),
    ("mort", include_bytes!("../models/npcs/mort.glb"), Fight::Strike),
];
/// Where the monsters and the townsfolk begin.
const MONSTERS: usize = 6;
const TOWNSFOLK: usize = 14;
/// The height of a hero on the screen at their own size, in the same terms as `HERO_SCALE`.
const HERO_HIGH: f32 = 142.0;

/// Every picture of a figure or a thing. They are loaded one at a time by `load`.
pub struct Cast {
    studio: Studio,
    /// Everyone as they walk about in the world.
    solids: Vec<Solid>,
    looks: [Look; 6],
    /// Models of the heroes whose player has chosen to see one.
    models: [Option<Costume>; 6],
    /// How large each hero is drawn, from their build and form.
    bulk: [Vec2; 6],
    pieces: usize,
    props: Option<Furniture>,
    /// The townsfolk and the solid furnishings, each a sheet of single pictures.
    folk: Option<Album>,
    things: Option<Album>,
    /// Companions: five kinds with four frames each, seen from five directions.
    pets: Option<Furniture>,
    /// Every kind of headgear, for the pictures on the character screen.
    wardrobe: Option<Furniture>,
}

/// Pictures packed into one sheet, with a line of numbers for each: left, top, width, height, and
/// for some the place of the thing's foot within it.
struct Album {
    texture: Texture2D,
    boxes: Vec<[f32; 6]>,
}

impl Album {
    fn new(color: &[u8], cover: &[u8], index: &[u8], numbers: usize) -> Self {
        let mut image = picture(color);
        let mask = picture(cover);
        for (p, m) in image.bytes.chunks_exact_mut(4).zip(mask.bytes.chunks_exact(4)) {
            p[3] = m[0];
        }
        self::cover(&mut image.bytes);
        let boxes = index
            .chunks_exact(numbers * 2)
            .map(|b| std::array::from_fn(|i| if i < numbers { f32::from(number(b, i)) } else { 0.0 }))
            .collect();
        Self { texture: upload(&image), boxes }
    }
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
    pub const PIECES: usize = 18;

    pub fn new() -> Self {
        Self { studio: Studio::new(), solids: Vec::new(), looks: [Look::default(); 6], models: Default::default(), bulk: [Vec2::ONE; 6], pieces: 0, props: None, folk: None, things: None, pets: None, wardrobe: None }
    }

    /// Loads one more picture, dressing each hero in the given look and form. Returns how many
    /// pieces are done.
    pub fn load(&mut self, looks: &[(Look, usize); 6]) -> usize {
        match self.pieces {
            n @ 0..=6 => self.studio.add(PAINTINGS[n]),
            n @ 7..=12 => {
                let (look, form) = &looks[n - 7];
                self.dress(CLASSES[n - 7], look, *form);
            }
            13 => {
                self.folk.get_or_insert_with(|| Album::new(include_bytes!("../assets/sprites/folk.jpg"), include_bytes!("../assets/sprites/folk.a.png"), include_bytes!("../assets/sprites/folk.idx"), 4));
            }
            14 => {
                self.things.get_or_insert_with(|| Album::new(include_bytes!("../assets/sprites/town.jpg"), include_bytes!("../assets/sprites/town.a.png"), include_bytes!("../assets/sprites/town.idx"), 6));
            }
            15 | 16 => {
                let half = MODELS.len() / 2;
                let part = if self.solids.is_empty() { &MODELS[..half] } else { &MODELS[half..] };
                self.solids.extend(part.iter().map(|(_, bytes, fight)| Solid::new(bytes, *fight)));
            }
            _ => {
                self.props.get_or_insert_with(load_props);
                self.pets.get_or_insert_with(|| load_small(files!("companions"), 100));
            }
        }
        self.pieces += 1;
        self.pieces
    }

    /// Repaints a hero after a change of looks or form.
    pub fn dress(&mut self, class: Class, look: &Look, form: usize) {
        let i = class as usize;
        self.looks[i] = *look;
        self.bulk[i] = look.bulk() * (1.0 + 0.045 * form as f32);
        self.models[i] = (look.sculpted > 0).then(|| Costume::new(class, look, form));
    }

    /// Poses everyone who will be drawn this frame, given their heights on the screen. This has
    /// to come before anything else is drawn.
    pub fn sit(&mut self, wanted: &[Sitting]) {
        let dense = screen_dpi_scale();
        let mut list: Vec<(Who, Pose, f32)> = Vec::with_capacity(wanted.len());
        for s in wanted {
            match *s {
                // A model comes from its sheet.
                Sitting::Hero(class, pose, _) if self.models[class as usize].is_some() && pose.run >= 0.0 => {}
                Sitting::Hero(class, pose, scale) => {
                    let who = hero(class, &pose);
                    list.push((who, pose, self.studio.rig(who).units * 0.5 * HERO_SCALE * scale * dense));
                }
                Sitting::Foe(kind, pose, radius) => {
                    let who = (FOES, kind as usize);
                    list.push((who, pose, kind.height(radius) * dense));
                }
            }
        }
        self.studio.sit(&list);
    }

    /// The size of a solid hero, in screen pixels to their whole height.
    fn solid_size(&self, class: Class, feet: Vec2, s: f32) -> Vec2 {
        self.hero_size(class, feet, s) * HERO_HIGH
    }

    /// The picture of a posed figure, if it sat for one this frame.
    fn shot(&self, who: Who, pose: &Pose) -> Option<(&Texture2D, Frame)> {
        let shot = self.studio.shot(who, pose)?;
        let frame = Frame { x: shot.at.x, y: shot.at.y, w: shot.size.x, h: shot.size.y, left: shot.corner.x, top: shot.corner.y, unit: shot.unit };
        Some((self.studio.texture()?, frame))
    }

    /// The size to draw a hero at, in screen pixels to one unit.
    fn hero_size(&self, class: Class, feet: Vec2, s: f32) -> Vec2 {
        self.bulk[class as usize] * (s * HERO_SCALE * crate::art::depth().size(feet.y))
    }

    /// Whether a part of the look can be seen on this hero as they are dressed now.
    pub fn shows(&self, class: Class, part: Part) -> bool {
        if self.solids.get(class as usize).is_some_and(|m| m.wears(part)) {
            return true;
        }
        match &self.models[class as usize] {
            Some(model) => part.mark().is_none_or(|m| model.parts & (1 << m) != 0),
            // A painting changes neither its clothes nor its hat.
            None => part != Part::Head && part.mark().is_none(),
        }
    }

    /// Where the hero's head, weapon and back are.
    pub fn marks(&self, class: Class, feet: Vec2, s: f32, pose: &Pose, solid: bool) -> Marks {
        if let (true, Some(m)) = (solid, self.solids.get(class as usize)) {
            let size = self.solid_size(class, feet, s);
            let (back, weapon, near) = m.marks(pose, feet, size);
            return Marks { weapon, near, back, turn: pose.yaw, unit: size.y / 1.8 };
        }
        let size = self.hero_size(class, feet, s);
        if let Some(model) = &self.models[class as usize] {
            return model.marks(feet, size, pose);
        }
        let rig = self.studio.rig(hero(class, pose));
        let side = if pose.turn.left { -1.0 } else { 1.0 };
        let [_, back, hand, tip] = rig.marks(pose).unwrap_or_default().map(|p| feet + vec2(p.x * side, p.y) * size * 0.5);
        Marks { weapon: (hand, tip), near: true, back, turn: rig.facing * std::f32::consts::FRAC_PI_8 * side, unit: 92.0 * size.y }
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
    /// One of the townsfolk, `high` screen pixels tall for someone of ordinary height. The
    /// picture is cut across into bands that sway and rise with each breath.
    #[allow(clippy::too_many_arguments)]
    pub fn folk(&mut self, cast: &Cast, who: Person, feet: Vec2, high: f32, tint: Color, yaw: f32, time: f32) {
        let flip = yaw < 0.0;
        // In the order of the models and of `tools/sprites/folk.py`, with where the feet are across each picture.
        const ORDER: [(Person, f32); 8] = [
            (Person::Maren, 0.50), (Person::Tovin, 0.52), (Person::Ysolde, 0.56), (Person::Bram, 0.54),
            (Person::Fizz, 0.56), (Person::Silas, 0.40), (Person::Corwin, 0.50), (Person::Mort, 0.45),
        ];
        let Some(i) = ORDER.iter().position(|o| o.0 == who) else { return };
        if let Some(m) = cast.solids.get(TOWNSFOLK + i).filter(|_| self.solid()) {
            let pose = Pose { yaw, ..Pose::still(vec2(yaw.sin(), yaw.cos()), time) };
            if let Some(b) = self.carve(Ink::Solid) {
                m.draw(b, &pose, &Showing { feet, size: vec2(high, high), tint, flash: 0.0, look: None, behind: 0.0 });
            }
            return;
        }
        let Some(album) = &cast.folk else { return };
        let [x, y, w, h, ..] = album.boxes[i];
        // The painter gave the tall ones more pixels, so one scale keeps their heights apart.
        let k = high / 400.0;
        let side = if flip { -1.0 } else { 1.0 };
        const BANDS: usize = 8;
        let breath = (time * 1.9).sin();
        let edge = |n: usize| {
            let t = n as f32 / BANDS as f32;
            let up = 1.0 - t;
            let lift = -breath * 1.3 * (up * std::f32::consts::PI * 0.5).sin();
            let sway = (time * 0.8).sin() * 1.4 * up * up;
            let left = feet + vec2(-ORDER[i].1 * w * k * side + sway, -(h * k) * up * 0.985 + lift);
            (left, left + vec2(w * k * side, 0.0), y + h * t)
        };
        let size = vec2(album.texture.width(), album.texture.height());
        let data = vec4(feet.x, feet.y, 0.0, 4000.0);
        let mut c = tint;
        if !self.gpu.on() {
            c = Color::new(c.r * self.hand.r, c.g * self.hand.g, c.b * self.hand.b, c.a);
        }
        self.onto(&album.texture);
        for n in 0..BANDS {
            let ((a, b, v0), (d, e, v1)) = (edge(n), edge(n + 1));
            self.batch.quad([a, b, e, d], [c; 4], (x / size.x, v0 / size.y, w / size.x, (v1 - v0) / size.y), [data; 4]);
        }
    }

    /// A solid furnishing with its foot at `feet`, `scale` times the size it was pictured at.
    pub fn thing(&mut self, cast: &Cast, thing: Furnish, feet: Vec2, scale: f32) {
        let Some(album) = &cast.things else { return };
        let [x, y, w, h, ax, ay] = album.boxes[thing as usize];
        // Stored at one and a half pixels to a unit of the world.
        let k = scale / 1.5;
        let at = feet - vec2(ax, ay) * k;
        let size = vec2(album.texture.width(), album.texture.height());
        let data = vec4(feet.x, feet.y, 0.0, 4000.0);
        let mut c = WHITE;
        if !self.gpu.on() {
            c = self.hand;
        }
        self.onto(&album.texture);
        self.batch.quad(
            [at, at + vec2(w, 0.0) * k, at + vec2(w, h) * k, at + vec2(0.0, h) * k],
            [c; 4],
            (x / size.x, y / size.y, w / size.x, h / size.y),
            [data; 4],
        );
    }

    /// Draws one of the six heroes with its feet at `feet`.
    #[allow(clippy::too_many_arguments)]
    pub fn hero(&mut self, cast: &Cast, class: Class, feet: Vec2, s: f32, tint: Color, pose: Pose, flash: f32) {
        if let Some(m) = cast.solids.get(class as usize).filter(|_| self.solid()) {
            let show = Showing { feet, size: cast.solid_size(class, feet, s), tint, flash, look: Some(&cast.looks[class as usize]), behind: 0.0 };
            if let Some(b) = self.carve(Ink::Solid) {
                m.draw(b, &pose, &show);
            }
            return;
        }
        let p = Paint { feet, size: cast.hero_size(class, feet, s), flip: pose.turn.left, tint, flash };
        match &cast.models[class as usize] {
            Some(model) => model.draw(self, &p, &pose),
            None => {
                let Some((texture, f)) = cast.shot(hero(class, &pose), &pose) else { return };
                let p = Paint { size: p.size * 0.5, ..p };
                if pose.tumble > 0.0 {
                    tumble(self, texture, crate::rig::STUDIO, &f, &p, pose.tumble);
                } else {
                    put(self, texture, crate::rig::STUDIO, &f, &p);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hero_shadow(&mut self, cast: &Cast, class: Class, feet: Vec2, s: f32, pose: Pose, (lean, dark): (Vec2, f32)) {
        if let Some(m) = cast.solids.get(class as usize).filter(|_| self.solid()) {
            if let Some(b) = self.carve(Ink::Shade) {
                m.shade(b, &pose, feet, cast.solid_size(class, feet, s), lean, dark);
            }
            return;
        }
        let p = Paint { feet, size: cast.hero_size(class, feet, s), flip: pose.turn.left, tint: Color::new(0.0, 0.0, 0.0, dark), flash: 0.0 };
        let lean = lean * (1.0 - pose.fallen.min(1.0) * 0.75);
        match &cast.models[class as usize] {
            Some(Costume { sheet, .. }) => {
                let (i, flip) = sheet.pick(&pose);
                lay(self, &sheet.texture, sheet.size, &sheet.frames[i], &Paint { flip, ..p }, lean);
            }
            None => {
                let Some((texture, f)) = cast.shot(hero(class, &pose), &pose) else { return };
                lay(self, texture, crate::rig::STUDIO, &f, &Paint { size: p.size * 0.5, ..p }, lean);
            }
        }
    }

    /// Draws a monster with its feet at `feet`. `flash` whitens it when hit.
    #[allow(clippy::too_many_arguments)]
    pub fn monster(&mut self, cast: &Cast, kind: Foe, feet: Vec2, radius: f32, tint: Color, flash: f32, pose: Pose) {
        self.struck(cast, kind, feet, radius, tint, flash, 0.0, pose);
    }

    /// The same, squashed by a blow that has just landed: `jolt` runs from 1 down to 0.
    #[allow(clippy::too_many_arguments)]
    pub fn struck(&mut self, cast: &Cast, kind: Foe, feet: Vec2, radius: f32, tint: Color, flash: f32, jolt: f32, pose: Pose) {
        let bent = vec2(1.0 + 0.16 * jolt, 1.0 - 0.13 * jolt);
        if let Some(m) = cast.solids.get(MONSTERS + kind as usize).filter(|_| self.solid()) {
            let high = kind.height(radius) * crate::art::depth().size(feet.y);
            // Someone seen through stands back, so as not to hide what is around them.
            let behind = (1.0 - tint.a) * high * 2.2;
            if let Some(b) = self.carve(Ink::Solid) {
                m.draw(b, &pose, &Showing { feet, size: bent * high, tint, flash, look: None, behind });
            }
            return;
        }
        let who = (FOES, kind as usize);
        let Some((texture, f)) = cast.shot(who, &pose) else { return };
        let k = kind.height(radius) / cast.studio.rig(who).units * crate::art::depth().size(feet.y);
        let size = bent * k;
        put(self, texture, crate::rig::STUDIO, &f, &Paint { feet, size, flip: pose.turn.left, tint, flash });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn monster_shadow(&mut self, cast: &Cast, kind: Foe, feet: Vec2, radius: f32, pose: Pose, (lean, dark): (Vec2, f32), fade: f32) {
        if let Some(m) = cast.solids.get(MONSTERS + kind as usize).filter(|_| self.solid()) {
            let high = kind.height(radius) * crate::art::depth().size(feet.y);
            if let Some(b) = self.carve(Ink::Shade) {
                m.shade(b, &pose, feet, vec2(high, high), lean, dark * fade);
            }
            return;
        }
        let who = (FOES, kind as usize);
        let Some((texture, f)) = cast.shot(who, &pose) else { return };
        let k = kind.height(radius) / cast.studio.rig(who).units * crate::art::depth().size(feet.y);
        let p = Paint { feet, size: vec2(k, k), flip: pose.turn.left, tint: Color::new(0.0, 0.0, 0.0, dark * fade), flash: 0.0 };
        lay(self, texture, crate::rig::STUDIO, &f, &p, lean * (1.0 - pose.fallen.min(1.0) * 0.75));
    }

    /// Head and shoulders of a hero facing the player, `r` pixels to each side of `mid`.
    pub fn portrait(&mut self, cast: &Cast, class: Class, mid: Vec2, r: f32) {
        let batch = |stage: &mut Self, size: Vec2, look: Vec2, half: f32, f: &Frame, at: Vec2, k: f32| {
            // The part of the frame that falls inside the window.
            let k = k * f.unit;
            let window = Rect::new(look.x - half, look.y - half, half * 2.0, half * 2.0);
            let (x, y) = (at.x + f.left * k / f.unit, at.y + f.top * k / f.unit);
            let (l, t) = ((window.x - x).max(0.0), (window.y - y).max(0.0));
            let (right, low) = ((window.x + window.w - x).min(f.w * k), (window.y + window.h - y).min(f.h * k));
            if right <= l || low <= t {
                return;
            }
            let p = |a: f32, b: f32| mid + (vec2(x + a, y + b) - look) * (r / half);
            stage.batch.quad(
                [p(l, t), p(right, t), p(right, low), p(l, low)], [WHITE; 4],
                ((f.x + l / k) / size.x, (f.y + t / k) / size.y, (right - l) / k / size.x, (low - t) / k / size.y), [Vec4::ZERO; 4],
            );
        };
        // A little below the middle of the head, and 29 of a model's pixels to each side of it.
        if let Some(Costume { sheet, gear, head, .. }) = &cast.models[class as usize] {
            self.onto(&sheet.texture);
            let look = sheet.joints.first().map_or(vec2(0.0, -108.0), |j| j.head) + vec2(0.0, 5.0);
            batch(self, sheet.size, look, 29.0, &sheet.frames[0], Vec2::ZERO, 1.0);
            if let (Some(j), false) = (sheet.joints.first(), gear.is_empty()) {
                batch(self, sheet.size, look, 29.0, &gear[j.view * 4 + j.nod], j.head, *head);
            }
            return;
        }
        let (who, pose) = (hero(class, &PORTRAIT), PORTRAIT);
        let Some((texture, f)) = cast.shot(who, &pose) else { return };
        self.onto(texture);
        let head = cast.studio.rig(who).marks(&pose).map_or(vec2(0.0, -216.0), |m| m[0]);
        batch(self, crate::rig::STUDIO, head + vec2(0.0, 10.0), 58.0, &f, Vec2::ZERO, 1.0);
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
    use crate::gait::motion;

    #[test]
    fn every_painting_comes_with_its_figures() {
        for (i, [_, _, meshes]) in PAINTINGS.iter().enumerate() {
            let rigs = crate::rig::tests::read(meshes);
            assert_eq!(rigs.len(), if i == FOES { 8 } else { 3 });
            if i != FOES {
                assert_eq!([0, 1, 2].map(|k| rigs[k].facing), [0.0, 4.0, 8.0]);
            }
        }
    }

    /// Nothing in a figure may jump from one screen frame to the next.
    #[test]
    fn movement_has_no_jumps() {
        for (i, [_, _, meshes]) in PAINTINGS.iter().enumerate() {
            for rig in crate::rig::tests::read(meshes) {
                let still = Pose::still(vec2(0.0, 1.0), 0.0);
                let mut last: Option<[Vec2; 4]> = None;
                for f in 0..240 {
                    let t = f as f32 / 60.0;
                    let pose = Pose { run: (t * 3.0).min(1.0), walk: t * 13.0, time: t, swing: if t > 2.0 { ((t - 2.0) / 0.34).min(1.0) } else { 0.0 }, ..still };
                    let m = motion(&rig, &pose);
                    assert!(m.angle.is_finite() && m.limbs.iter().all(|l| l.angle.is_finite() && l.bend.is_finite() && l.shift.is_finite()));
                    if i == FOES || t > 2.0 {
                        continue;
                    }
                    let now = rig.marks(&pose).expect("a hero has a head");
                    if let Some(last) = last {
                        // A sixtieth of a second: at most a twentieth of the hero's height.
                        assert!(now.iter().zip(&last).all(|(a, b)| a.distance(*b) < rig.units * 0.05), "{i} at {t}");
                    }
                    last = Some(now);
                }
            }
        }
    }
}
