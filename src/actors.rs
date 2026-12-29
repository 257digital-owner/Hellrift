//! Heroes, monsters and props, drawn from pictures.
//!
//! The first six heroes, the monsters and the townsfolk are paintings that bend as they move
//! (`rig.rs`, `gait.rs`), posed afresh every frame. The six champions and the four great Guardians are
//! painted skins over solid models (`solid.rs`); menus, and browsers without shaders, show the
//! paintings those were made from.

use macroquad::prelude::*;

use crate::story::Who as Person;
use crate::art::{picture, unit, Batch, Ink};
use crate::gait::{Pose, Turn};
use crate::dye;
use crate::gpu::Gpu;
use crate::look::Look;
use crate::player::{Class, CLASSES, HEROES};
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
    walk: 0.0, run: 0.0, swing: 0.0, step: 0, time: 0.0, fallen: 0.0, dash: 0.0, reel: 0.0, tumble: 0.0, blow: crate::blows::Blow::Cut, surge: 0.0, bank: 0.0,
};
pub const PORTRAIT_SIZE: f32 = 1.55;

/// The painting that shows a hero in this pose.
fn hero(class: Class, pose: &Pose) -> Who {
    (class as usize, pose.turn.view as usize)
}

/// The model of a figure. A computer gets the fine ones the 3D game has too: finer meshes and four
/// times the paint. Over the web that would be a long wait, and a phone's screen could not show it.
#[cfg(target_arch = "wasm32")]
macro_rules! figure {
    ($name:literal) => {
        include_bytes!(concat!("../models/painted/", $name, ".glb"))
    };
}
#[cfg(not(target_arch = "wasm32"))]
macro_rules! figure {
    ($name:literal) => {
        include_bytes!(concat!("../proto3d/models/hd/", $name, ".glb"))
    };
}

/// The solid models: champions in the order of their classes, then Guardians in the order of their kinds.
pub static MODELS: [(&str, &[u8], Fight); 36] = [
    ("druid", figure!("druid"), Fight::Strike),
    ("sorceress", figure!("sorceress"), Fight::Cast),
    ("paladin", figure!("paladin"), Fight::Strike),
    ("hexer", figure!("hexer"), Fight::Cast),
    ("huntress", figure!("huntress"), Fight::Strike),
    ("assassin", figure!("assassin"), Fight::Strike),
    ("riftbrute", figure!("riftbrute"), Fight::Strike),
    ("hag", figure!("hag"), Fight::Cast),
    ("maw", figure!("maw"), Fight::Bite),
    ("valkyrie", figure!("valkyrie"), Fight::Strike),
    ("vharghul", figure!("vharghul"), Fight::Strike),
    ("malachor", figure!("malachor"), Fight::Strike),
    ("broodmother", figure!("broodmother"), Fight::Bite),
    ("furnace", figure!("furnace"), Fight::Strike),
    ("chain", figure!("chain"), Fight::Strike),
    ("priest", figure!("priest"), Fight::Cast),
    ("executioner", figure!("executioner"), Fight::Strike),
    ("vesskar", figure!("vesskar"), Fight::Cast),
    ("revenant", figure!("revenant"), Fight::Strike),
    ("azhgorath", figure!("azhgorath"), Fight::Bite),
    ("acolyte", figure!("acolyte"), Fight::Cast),
    ("stalker", figure!("stalker"), Fight::Bite),
    ("widow", figure!("widow"), Fight::Strike),
    ("usurper", figure!("usurper"), Fight::Strike),
    ("herald", figure!("herald"), Fight::Cast),
    ("wax", figure!("wax"), Fight::Strike),
    ("husk", figure!("husk"), Fight::Strike),
    ("reflect", figure!("reflect"), Fight::Strike),
    ("jailer", figure!("jailer"), Fight::Strike),
    ("toll", figure!("toll"), Fight::Cast),
    ("oracle", figure!("oracle"), Fight::Cast),
    ("saint", figure!("saint"), Fight::Cast),
    ("sythra", figure!("sythra"), Fight::Bite),
    ("gorath", figure!("gorath"), Fight::Bite),
    ("troll", figure!("troll"), Fight::Strike),
    ("golden_mask", figure!("golden_mask"), Fight::Cast),
];
/// How many classes there were before the champions, and which model a champion or a Guardian has.
const ELDERS: usize = 6;
fn champion(class: Class) -> Option<usize> {
    (class as usize).checked_sub(ELDERS)
}
/// The Golden Mask, the one townsman who is a solid figure.
const MASK: usize = MODELS.len() - 1;
/// How many of the models are always at hand. The rest are loaded for the levels they belong to.
const RESIDENT: usize = 10;
fn great(kind: Foe) -> Option<usize> {
    (kind as usize).checked_sub(Foe::RiftBrute as usize).map(|i| ELDERS + i)
}
/// Which painting stands in for a monster that has none of its own.
fn stand_in(kind: Foe) -> Who {
    (FOES, if great(kind).is_some() { Foe::Guardian as usize } else { kind as usize })
}
/// Where the middle of a champion's face is in their picture, up from the feet, and how much of the
/// picture a portrait shows to each side of it.
const FACES: [(Vec2, f32); ELDERS] = [
    (vec2(0.0, -376.0), 52.0), (vec2(2.0, -374.0), 42.0), (vec2(1.0, -378.0), 46.0),
    (vec2(5.0, -334.0), 56.0), (vec2(1.0, -372.0), 44.0), (vec2(-1.0, -372.0), 46.0),
];
/// How tall a champion is in their picture.
const PICTURED: f32 = 400.0;
/// The height of a hero on the screen at their own size, in the same terms as `HERO_SCALE`.
const HERO_HIGH: f32 = 142.0;

/// Every picture of a figure or a thing. They are loaded one at a time by `load`.
pub struct Cast {
    studio: Studio,
    /// Champions and Guardians, in the order of `MODELS`.
    solids: Vec<Solid>,
    /// The great ones of the painted level being walked, where it has some of its own.
    guests: [Option<Solid>; MODELS.len() - RESIDENT],
    /// The paintings the champions were made from, for the menus.
    champions: Option<Album>,
    /// Which heroes wear colours other than their painter's.
    dyed: [bool; HEROES],
    /// How large each hero is drawn, from their build and form.
    bulk: [Vec2; HEROES],
    pieces: usize,
    props: Option<Furniture>,
    /// The townsfolk and the solid furnishings, each a sheet of single pictures.
    folk: Option<Album>,
    /// The Golden Mask's picture, for menus and where solids cannot be drawn.
    mask: Option<Album>,
    /// Companions: five kinds with four frames each, seen from five directions.
    pets: Option<Furniture>,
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
    pub const PIECES: usize = 20;

    pub fn new() -> Self {
        Self { studio: Studio::new(), solids: Vec::new(), guests: [const { None }; MODELS.len() - RESIDENT], champions: None, dyed: [false; HEROES], bulk: [Vec2::ONE; HEROES], pieces: 0, props: None, folk: None, mask: None, pets: None }
    }

    /// Loads one more picture, dressing each hero in the given look and form. Returns how many
    /// pieces are done.
    pub fn load(&mut self, looks: &[(Look, usize); HEROES]) -> usize {
        const MODELLED: usize = 7 + RESIDENT;
        const FOLK: usize = MODELLED + 1;
        match self.pieces {
            n @ 0..=6 => {
                let look = looks[n.min(ELDERS - 1)].0;
                self.studio.add(PAINTINGS[n], |b| if n < ELDERS { dye::repaint(b, CLASSES[n], &look) });
            }
            n @ 7..MODELLED => {
                let (_, bytes, fight) = MODELS[n - 7];
                self.solids.push(Solid::new(bytes, fight));
            }
            MODELLED => {
                self.champions.get_or_insert_with(|| Album::new(include_bytes!("../assets/sprites/champions.jpg"), include_bytes!("../assets/sprites/champions.a.png"), include_bytes!("../assets/sprites/champions.idx"), 6));
                for (i, (look, form)) in looks.iter().enumerate() {
                    // The elders were painted in their colours just now.
                    self.dyed[i] = i < ELDERS && dye::dyed(CLASSES[i], look);
                    self.size_up(CLASSES[i], look, *form);
                    if i >= ELDERS {
                        self.dress(CLASSES[i], look, *form);
                    }
                }
            }
            FOLK => {
                self.folk.get_or_insert_with(|| Album::new(include_bytes!("../assets/sprites/folk.jpg"), include_bytes!("../assets/sprites/folk.a.png"), include_bytes!("../assets/sprites/folk.idx"), 4));
                self.mask.get_or_insert_with(|| Album::new(include_bytes!("../assets/sprites/golden_mask.jpg"), include_bytes!("../assets/sprites/golden_mask.a.png"), include_bytes!("../assets/sprites/golden_mask.idx"), 4));
            }
            _ => {
                self.props.get_or_insert_with(load_props);
                self.pets.get_or_insert_with(|| load_small(files!("companions"), 100));
            }
        }
        self.pieces += 1;
        self.pieces
    }

    fn size_up(&mut self, class: Class, look: &Look, form: usize) {
        self.bulk[class as usize] = look.bulk() * (1.0 + 0.045 * form as f32);
    }

    /// Sends for the great ones of a painted level, one at a time, and lets go of those of the last.
    /// Returns whether that took any work.
    pub fn invite(&mut self, site: Option<crate::sites::Site>) -> bool {
        let mut wanted: Vec<usize> = site.iter().flat_map(|s| std::iter::once(s.guardian()).chain(s.beasts().iter().map(|b| b.1))).filter_map(great).collect();
        // Trolls may turn up anywhere; the Golden Mask stays in the open land.
        wanted.extend(great(Foe::Troll));
        if site.is_none() {
            wanted.push(MASK);
        }
        for (i, guest) in (RESIDENT..).zip(&mut self.guests) {
            if !wanted.contains(&i) {
                *guest = None;
            } else if guest.is_none() {
                let (_, bytes, fight) = MODELS[i];
                *guest = Some(Solid::new(bytes, fight));
                return true;
            }
        }
        false
    }

    /// Repaints a hero after a change of looks or form.
    pub fn dress(&mut self, class: Class, look: &Look, form: usize) {
        self.size_up(class, look, form);
        let now = dye::dyed(class, look);
        if std::mem::replace(&mut self.dyed[class as usize], now) || now {
            let look = *look;
            match champion(class) {
                Some(i) => {
                    if let (Some(m), Some(mut p)) = (self.solids.get_mut(i), Solid::painting(MODELS[i].1)) {
                        dye::repaint(&mut p.bytes, class, &look);
                        m.repaint(crate::solid::canvas(&p));
                    }
                }
                None => self.studio.redo(class as usize, PAINTINGS[class as usize], |b| dye::repaint(b, class, &look)),
            }
        }
    }

    /// The solid model of a hero or a monster, if there is one.
    fn model(&self, class: Class) -> Option<&Solid> {
        champion(class).and_then(|i| self.solids.get(i))
    }
    fn beast(&self, kind: Foe) -> Option<&Solid> {
        great(kind).and_then(|i| if i < RESIDENT { self.solids.get(i) } else { self.guests[i - RESIDENT].as_ref() })
    }

    /// Poses everyone who will be drawn this frame, given their heights on the screen. This has
    /// to come before anything else is drawn.
    pub fn sit(&mut self, wanted: &[Sitting]) {
        let dense = screen_dpi_scale();
        let mut list: Vec<(Who, Pose, f32)> = Vec::with_capacity(wanted.len());
        for s in wanted {
            match *s {
                Sitting::Hero(class, ..) if class.champion() => {}
                Sitting::Hero(class, pose, scale) => {
                    let who = hero(class, &pose);
                    list.push((who, pose, self.studio.rig(who).units * 0.5 * HERO_SCALE * scale * dense));
                }
                Sitting::Foe(kind, pose, radius) => {
                    let who = stand_in(kind);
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

    /// Where the hero's head, weapon and back are.
    pub fn marks(&self, class: Class, feet: Vec2, s: f32, pose: &Pose, solid: bool) -> Marks {
        if let (true, Some(m)) = (solid, self.model(class)) {
            let size = self.solid_size(class, feet, s);
            let (back, weapon, near) = m.marks(pose, feet, size);
            return Marks { weapon, near, back, turn: pose.yaw, unit: size.y / 1.8 };
        }
        let size = self.hero_size(class, feet, s);
        if class.champion() {
            let at = |x: f32, y: f32| feet + vec2(x, y) * size;
            return Marks { weapon: (at(-34.0, -52.0), at(-46.0, -30.0)), near: true, back: at(0.0, -92.0), turn: 0.0, unit: 92.0 * size.y };
        }
        let rig = self.studio.rig(hero(class, pose));
        let side = if pose.turn.left { -1.0 } else { 1.0 };
        let [_, back, hand, tip] = rig.marks(pose).unwrap_or_default().map(|p| feet + vec2(p.x * side, p.y) * size * 0.5);
        Marks { weapon: (hand, tip), near: true, back, turn: rig.facing * std::f32::consts::FRAC_PI_8 * side, unit: 92.0 * size.y }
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
        if who == Person::Mask {
            let Some(m) = cast.guests[MASK - RESIDENT].as_ref().filter(|_| self.solid()) else {
                let Some(album) = &cast.mask else { return };
                let [x, y, w, h, ..] = album.boxes[0];
                let k = high * 1.08 / h;
                return self.breathing(&album.texture, [x, y, w, h], 0.43 * w, h * 0.985, feet, vec2(k, k), yaw < 0.0, tint, time);
            };
            let pose = Pose { yaw, ..Pose::still(vec2(yaw.sin(), yaw.cos()), time) };
            if let Some(b) = self.carve(Ink::Solid) {
                m.draw(b, &pose, &Showing { feet, size: vec2(high, high) * 1.12, tint, flash: 0.0, behind: 0.0 });
            }
            return;
        }
        let flip = yaw < 0.0;
        // In the order of `tools/sprites/folk.py`, with where the feet are across each picture. The fourth is nobody now.
        const ORDER: [(Person, f32); 8] = [
            (Person::Maren, 0.50), (Person::Tovin, 0.52), (Person::Ysolde, 0.56), (Person::Tale, 0.54),
            (Person::Fizz, 0.56), (Person::Silas, 0.40), (Person::Maera, 0.49), (Person::Mort, 0.45),
        ];
        let Some(i) = ORDER.iter().position(|o| o.0 == who) else { return };
        let Some(album) = &cast.folk else { return };
        let [x, y, w, h, ..] = album.boxes[i];
        // The painter gave the tall ones more pixels, so one scale keeps their heights apart.
        let k = high / 400.0;
        self.breathing(&album.texture, [x, y, w, h], ORDER[i].1 * w, h * 0.985, feet, vec2(k, k), flip, tint, time);
    }

    /// A single picture, cut across into bands that sway and rise with each breath. `left` and `up` are
    /// how far the feet are from its left and its top.
    #[allow(clippy::too_many_arguments)]
    fn breathing(&mut self, texture: &Texture2D, [x, y, w, h]: [f32; 4], left: f32, up: f32, feet: Vec2, k: Vec2, flip: bool, tint: Color, time: f32) {
        let side = if flip { -1.0 } else { 1.0 };
        const BANDS: usize = 8;
        let breath = (time * 1.9).sin();
        let edge = |n: usize| {
            let t = n as f32 / BANDS as f32;
            let rise = 1.0 - t;
            let lift = -breath * 1.3 * (rise * std::f32::consts::PI * 0.5).sin();
            let sway = (time * 0.8).sin() * 1.4 * rise * rise;
            let from = feet + vec2(-left * k.x * side + sway, (h * t - up) * k.y + lift);
            (from, from + vec2(w * k.x * side, 0.0), y + h * t)
        };
        let size = vec2(texture.width(), texture.height());
        let data = vec4(feet.x, feet.y, 0.0, 4000.0);
        let mut c = tint;
        if !self.gpu.on() {
            c = Color::new(c.r * self.hand.r, c.g * self.hand.g, c.b * self.hand.b, c.a);
        }
        self.onto(texture);
        for n in 0..BANDS {
            let ((a, b, v0), (d, e, v1)) = (edge(n), edge(n + 1));
            self.batch.quad([a, b, e, d], [c; 4], (x / size.x, v0 / size.y, w / size.x, (v1 - v0) / size.y), [data; 4]);
        }
    }

    /// A champion as painted, where there is no solid one to show.
    #[allow(clippy::too_many_arguments)]
    fn champion(&mut self, cast: &Cast, i: usize, feet: Vec2, size: Vec2, flip: bool, tint: Color, time: f32) {
        let Some(album) = &cast.champions else { return };
        let [x, y, w, h, fx, fy] = album.boxes[i];
        self.breathing(&album.texture, [x, y, w, h], fx, fy, feet, size * HERO_HIGH / PICTURED, flip, tint, time);
    }

    /// Draws one of the six heroes with its feet at `feet`.
    #[allow(clippy::too_many_arguments)]
    pub fn hero(&mut self, cast: &Cast, class: Class, feet: Vec2, s: f32, tint: Color, pose: Pose, flash: f32) {
        if let Some(m) = cast.model(class).filter(|_| self.solid()) {
            let show = Showing { feet, size: cast.solid_size(class, feet, s), tint, flash, behind: 0.0 };
            if let Some(b) = self.carve(Ink::Solid) {
                m.draw(b, &pose, &show);
            }
            return;
        }
        if let Some(i) = champion(class) {
            return self.champion(cast, i, feet, cast.hero_size(class, feet, s), pose.turn.left, tint, pose.time);
        }
        let p = Paint { feet, size: cast.hero_size(class, feet, s), flip: pose.turn.left, tint, flash };
        let Some((texture, f)) = cast.shot(hero(class, &pose), &pose) else { return };
        let p = Paint { size: p.size * 0.5, ..p };
        if pose.tumble > 0.0 {
            tumble(self, texture, crate::rig::STUDIO, &f, &p, pose.tumble);
        } else {
            put(self, texture, crate::rig::STUDIO, &f, &p);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hero_shadow(&mut self, cast: &Cast, class: Class, feet: Vec2, s: f32, pose: Pose, (lean, dark): (Vec2, f32)) {
        if class.champion() {
            if let (Some(m), true) = (cast.model(class), self.solid()) {
                if let Some(b) = self.carve(Ink::Shade) {
                    m.shade(b, &pose, feet, cast.solid_size(class, feet, s), (lean, dark));
                }
            }
            return;
        }
        let p = Paint { feet, size: cast.hero_size(class, feet, s), flip: pose.turn.left, tint: Color::new(0.0, 0.0, 0.0, dark), flash: 0.0 };
        let lean = lean * (1.0 - pose.fallen.min(1.0) * 0.75);
        let Some((texture, f)) = cast.shot(hero(class, &pose), &pose) else { return };
        lay(self, texture, crate::rig::STUDIO, &f, &Paint { size: p.size * 0.5, ..p }, lean);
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
        if let Some(m) = cast.beast(kind).filter(|_| self.solid()) {
            let high = kind.height(radius) * crate::art::depth().size(feet.y);
            // Someone seen through stands back, so as not to hide what is around them.
            let behind = (1.0 - tint.a) * high * 2.2;
            if let Some(b) = self.carve(Ink::Solid) {
                m.draw(b, &pose, &Showing { feet, size: bent * high, tint, flash, behind });
            }
            return;
        }
        let who = stand_in(kind);
        let Some((texture, f)) = cast.shot(who, &pose) else { return };
        let k = kind.height(radius) / cast.studio.rig(who).units * crate::art::depth().size(feet.y);
        let size = bent * k;
        put(self, texture, crate::rig::STUDIO, &f, &Paint { feet, size, flip: pose.turn.left, tint, flash });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn monster_shadow(&mut self, cast: &Cast, kind: Foe, feet: Vec2, radius: f32, pose: Pose, (lean, dark): (Vec2, f32), fade: f32) {
        if let Some(m) = cast.beast(kind).filter(|_| self.solid()) {
            let high = kind.height(radius) * crate::art::depth().size(feet.y);
            if let Some(b) = self.carve(Ink::Shade) {
                m.shade(b, &pose, feet, vec2(high, high), (lean, dark * fade));
            }
            return;
        }
        let who = stand_in(kind);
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
        if let Some(i) = champion(class) {
            let Some(album) = &cast.champions else { return };
            let ([x, y, _, _, fx, fy], (face, half)) = (album.boxes[i], FACES[i]);
            let (at, size) = (vec2(x + fx, y + fy) + face, vec2(album.texture.width(), album.texture.height()));
            self.onto(&album.texture);
            self.batch.quad([mid + vec2(-r, -r), mid + vec2(r, -r), mid + vec2(r, r), mid + vec2(-r, r)], [WHITE; 4],
                ((at.x - half) / size.x, (at.y - half) / size.y, half * 2.0 / size.x, half * 2.0 / size.y), [Vec4::ZERO; 4]);
            return;
        }
        // A little below the middle of the head.
        let (who, pose) = (hero(class, &PORTRAIT), PORTRAIT);
        let Some((texture, f)) = cast.shot(who, &pose) else { return };
        self.onto(texture);
        let head = cast.studio.rig(who).marks(&pose).map_or(vec2(0.0, -216.0), |m| m[0]);
        batch(self, crate::rig::STUDIO, head + vec2(0.0, 10.0), 58.0, &f, Vec2::ZERO, 1.0);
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
    /// The great Guardians, one for every fifth Rift in turn.
    RiftBrute,
    Hag,
    Maw,
    Valkyrie,
    /// The Guardians of the last two painted levels.
    Vharghul,
    Malachor,
    /// The great beasts of their halls.
    Broodmother,
    Furnace,
    Chained,
    Priest,
    /// Of the catacombs, the coast, the glass and the sky.
    Executioner,
    Vesskar,
    Revenant,
    Azhgorath,
    Acolyte,
    /// Of the Maw of the World.
    Stalker,
    /// The great beasts of Batch 2.
    Widow,
    Usurper,
    Herald,
    /// The six of the last Batch 2 sheets.
    Penitent,
    Husk,
    Reflection,
    Jailer,
    Toll,
    Oracle,
    /// Of the Ashen Chapel.
    Saint,
    /// Of the Rotwood Nest and the Red Moor.
    Sythra,
    Gorath,
    /// Of the Golden Mask's quest, and anywhere after it.
    Troll,
}

impl Foe {
    /// Everyone who may guard the way out: the great ones, and giants of the lesser kinds. No brutes:
    /// those are met on the way.
    pub const GUARDIANS: [Foe; 8] = [Foe::Hag, Foe::Skeleton, Foe::Maw, Foe::Spider, Foe::Valkyrie, Foe::Goatman, Foe::Guardian, Foe::Cultist];
    /// Who guards the floor grown from this seed, so that every new attempt may meet another, and a
    /// floor come back to has the same one.
    pub fn guard_of(seed: u64) -> Self {
        let n = (seed ^ (seed >> 32)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40;
        Self::GUARDIANS[n as usize % Self::GUARDIANS.len()]
    }
    pub fn modelled(self) -> bool {
        great(self).is_some()
    }
    /// Either kind of brute.
    pub fn brute(self) -> bool {
        matches!(self, Foe::Brute | Foe::RiftBrute)
    }
    /// What an elite of this kind is called, after its powers.
    pub fn rank(self) -> &'static str {
        match self {
            Foe::Imp => "Arch Imp",
            Foe::Spider => "Broodmother",
            Foe::Skeleton => "Bone Reaver",
            Foe::Goatman => "Horned Warlord",
            Foe::Cultist => "High Cultist",
            Foe::RiftBrute => "Ogre",
            Foe::Brute => "Brute",
            Foe::Troll => "Algorithm Troll",
            _ => "Champion",
        }
    }
    /// What it is called as a Guardian without a name of its own.
    pub fn title(self) -> &'static str {
        match self {
            Foe::Skeleton => "Bone Colossus",
            Foe::Spider => "Brood Queen",
            Foe::Goatman => "Horned Tyrant",
            Foe::Cultist => "Arch Cultist",
            Foe::Hag => "Rift Hag",
            Foe::Maw => "Rift Maw",
            Foe::Valkyrie => "Rift Valkyrie",
            Foe::Vharghul => "Worldbreaker",
            Foe::Malachor => "Prince of the Rift",
            Foe::Vesskar => "Drowned God",
            Foe::Azhgorath => "Rift Dragon",
            Foe::Stalker => "Gullet Stalker",
            Foe::Executioner => "Executioner",
            Foe::Sythra => "Mother of the Deep",
            Foe::Gorath => "Chain Titan",
            Foe::Revenant => "Revenant",
            _ => "Rift Guardian",
        }
    }
    /// A Guardian's next attack: 0 three blows from above, 1 a charge, 2 a ring of shots, 3 two rings.
    /// Each has its own order.
    pub fn attack(self, pattern: u32) -> u32 {
        let turn: &[u32] = match self {
            Foe::Skeleton => &[0, 2, 0, 1],
            Foe::Spider => &[1, 2, 1, 3],
            Foe::Goatman => &[1, 0, 1, 2],
            Foe::Cultist => &[2, 3, 0, 3],
            Foe::Hag => &[2, 0, 3, 0],
            Foe::Maw => &[3, 1, 2, 0],
            Foe::Valkyrie => &[1, 2, 1, 0],
            Foe::Vharghul => &[0, 1, 0, 3],
            Foe::Malachor => &[1, 3, 0, 2],
            Foe::Executioner => &[0, 0, 1, 2],
            Foe::Vesskar => &[2, 0, 3, 0],
            Foe::Revenant => &[1, 2, 1, 3],
            Foe::Azhgorath => &[1, 3, 0, 1],
            Foe::Stalker => &[1, 2, 1, 3],
            // Her brood's spit, then the pounce; his chain, then his weight.
            Foe::Sythra => &[2, 1, 3, 0],
            Foe::Gorath => &[1, 0, 1, 3],
            _ => &[0, 1, 2, 3],
        };
        turn[pattern as usize % turn.len()]
    }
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
            Foe::RiftBrute => radius * 4.0,
            Foe::Hag => radius * 5.0,
            Foe::Maw => radius * 4.4,
            Foe::Valkyrie => radius * 4.8,
            Foe::Vharghul => radius * 4.2,
            Foe::Malachor => radius * 4.6,
            Foe::Broodmother => radius * 3.8,
            Foe::Furnace | Foe::Chained => radius * 4.5,
            Foe::Priest | Foe::Revenant | Foe::Acolyte => radius * 4.8,
            Foe::Executioner => radius * 4.4,
            Foe::Vesskar => radius * 4.0,
            Foe::Azhgorath => radius * 3.8,
            Foe::Stalker => radius * 4.2,
            Foe::Widow | Foe::Herald => radius * 4.9,
            Foe::Usurper => radius * 4.5,
            Foe::Penitent | Foe::Reflection => radius * 4.7,
            Foe::Husk | Foe::Jailer => radius * 4.3,
            Foe::Toll | Foe::Oracle => radius * 4.9,
            Foe::Saint => radius * 5.2,
            Foe::Sythra => radius * 4.6,
            Foe::Gorath => radius * 4.4,
            Foe::Troll => radius * 5.0,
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
                    let pose = Pose { run: (t * 3.0).min(1.0), walk: t * 11.0, time: t, swing: if t > 2.0 { ((t - 2.0) / 0.34).min(1.0) } else { 0.0 }, ..still };
                    let m = motion(&rig, &pose);
                    assert!(m.angle.is_finite() && m.limbs.iter().all(|l| l.angle.is_finite() && l.bend.is_finite() && l.shift.is_finite()));
                    if i == FOES || t > 2.0 {
                        continue;
                    }
                    let now = rig.marks(&pose).expect("a hero has a head");
                    if let Some(last) = last {
                        // A sixtieth of a second: at most a twentieth of the hero's height, and a little more for
                        // the far end of a long weapon.
                        let far = now.iter().zip(&last).map(|(a, b)| a.distance(*b) / rig.units).collect::<Vec<_>>();
                        assert!(far[..3].iter().all(|d| *d < 0.05) && far[3] < 0.075, "{i} at {t}: {far:?}");
                    }
                    last = Some(now);
                }
            }
        }
    }
}
