//! Figures that bend. A painting is stored in layers (body, arms, legs) on meshes whose corners
//! know which joints pull on them, made by `tools/sprites/painted.py`. Every frame each figure in
//! view is bent into the pose it holds right then and drawn once into a shared picture, the
//! studio; from there the rest of the game uses it like any other sprite.

use std::cell::RefCell;
use std::collections::HashMap;

use macroquad::prelude::*;

use crate::art::{picture, Batch, Ink};
use crate::gait::{motion, Motion, Pose};
use crate::gpu::Sheet;

// Joints, in the order the files name them.
pub const ARM_L: usize = 0;
pub const ARM_R: usize = 1;
pub const FORE_L: usize = 2;
pub const FORE_R: usize = 3;
pub const LEG_L: usize = 4;
pub const LEG_R: usize = 5;
pub const HEAD: usize = 6;
pub const SACK: usize = 7;
pub const CRAWL: usize = 8;
pub const FANG: usize = 14;
pub const BONES: usize = 16;

/// Which way a blow goes; the last is a bite.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Right,
    Left,
    Both,
    Bite,
}

/// Shoulder and elbow, cocked and struck, in degrees.
pub type Chop = ((f32, f32), (f32, f32));

/// A corner of a mesh. Places are measured from the feet in heights of the figure.
#[derive(Clone, Copy)]
struct Corner {
    at: Vec2,
    uv: Vec2,
    flame: f32,
    pull: [(usize, f32); 3],
}

struct Layer {
    bone: Option<usize>,
    shade: f32,
    corners: Vec<Corner>,
    cells: Vec<[u16; 4]>,
}

/// Where the extras of a hero belong: the head, the back, and what is held at rest and in each
/// of the three blows.
struct Marked {
    head: Corner,
    back: Corner,
    held: [(usize, Corner, Corner); 4],
}

pub struct Rig {
    /// Height in the units the game sizes figures by.
    pub units: f32,
    /// How far the painting is turned from the viewer, in eighths of a half turn.
    pub facing: f32,
    pub bob: f32,
    pub lean: f32,
    pub stride: f32,
    /// Where the loose cloth begins, in heights below the top.
    hem: f32,
    knee: f32,
    top: f32,
    pub crawls: bool,
    /// The legs are layers of their own.
    pub legs: bool,
    pub joints: [Option<Vec2>; BONES],
    pub moves: [Kind; 3],
    /// For each kind of blow, what the left and the right arm do.
    pub chops: Option<[[Option<Chop>; 2]; 3]>,
    marked: Option<Marked>,
    layers: Vec<Layer>,
    /// For the legs that are layers of their own, left and right: the knee, the ankle and how far
    /// down the sole is.
    pub shanks: [(Vec2, Vec2, f32); 2],
}

/// Reads the little-endian numbers of a file one after another.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (now, rest) = self.0.split_at(N);
        self.0 = rest;
        now.try_into().expect("the slice is as long as asked")
    }
    fn whole(&mut self) -> usize {
        u16::from_le_bytes(self.take()) as usize
    }
    fn signed(&mut self) -> i16 {
        i16::from_le_bytes(self.take())
    }
    fn real(&mut self) -> f32 {
        f32::from_le_bytes(self.take())
    }
    fn yes(&mut self) -> bool {
        self.real() != 0.0
    }
    fn corner(&mut self) -> Corner {
        let mut n = || f32::from(self.signed());
        let (at, uv) = (vec2(n(), n()) / 8192.0, vec2(n(), n()) / 8.0);
        let b: [u8; 8] = self.take();
        let share = |i: usize| f32::from(b[i]) / 255.0;
        Corner { at, uv, flame: share(0), pull: [(b[2] as usize, share(3)), (b[4] as usize, share(5)), (b[6] as usize, share(7))] }
    }
    fn rig(&mut self) -> Rig {
        self.whole(); // how many numbers follow, for the tool's own use
        let [units, facing, bob, lean, stride, hem, knee, top] = std::array::from_fn(|_| self.real());
        let (crawls, legs) = (self.yes(), self.yes());
        let joints = std::array::from_fn(|_| {
            let (there, at) = (self.yes(), vec2(self.real(), self.real()));
            there.then_some(at)
        });
        let moves = std::array::from_fn(|_| [Kind::Right, Kind::Left, Kind::Both, Kind::Bite][self.real() as usize]);
        let chops = self.yes();
        let table = std::array::from_fn(|_| {
            std::array::from_fn(|_| {
                let there = self.yes();
                let turn = ((self.real(), self.real()), (self.real(), self.real()));
                there.then_some(turn)
            })
        });
        let marked = (self.whole() > 0).then(|| Marked {
            head: self.corner(),
            back: self.corner(),
            held: std::array::from_fn(|_| (self.whole(), self.corner(), self.corner())),
        });
        let layers: Vec<Layer> = (0..self.whole())
            .map(|_| {
                let (bone, shade) = (self.signed(), self.whole() as f32 / 255.0);
                let (corners, cells) = (self.whole(), self.whole());
                Layer {
                    bone: usize::try_from(bone).ok(),
                    shade,
                    corners: (0..corners).map(|_| self.corner()).collect(),
                    cells: (0..cells).map(|_| std::array::from_fn(|_| self.whole() as u16)).collect(),
                }
            })
            .collect();
        // Where a leg is thinnest across is not marked in the file, but its middle can be found.
        let shanks = [LEG_L, LEG_R].map(|leg| {
            let of = |low: f32, high: f32| {
                let near = layers.iter().filter(|l: &&Layer| l.bone == Some(leg)).flat_map(|l| &l.corners).filter(|c| (low..high).contains(&c.at.y));
                let (sum, n) = near.fold((0.0, 0.0), |a, c| (a.0 + c.at.x, a.1 + 1.0));
                (n > 0.0).then_some(sum / n)
            };
            let hip = joints[leg].unwrap_or(Vec2::ZERO);
            let floor = layers.iter().filter(|l| l.bone == Some(leg)).flat_map(|l| &l.corners).map(|c| c.at.y).fold(f32::MIN, f32::max);
            let ankle = floor - 0.055;
            (vec2(of(knee - 0.05, knee + 0.05).unwrap_or(hip.x), knee), vec2(of(ankle - 0.05, ankle + 0.01).unwrap_or(hip.x), ankle), floor)
        });
        Rig { shanks, units, facing, bob, lean, stride, hem, knee, top, crawls, legs, joints, moves, chops: chops.then_some(table), marked, layers }
    }
}

/// Turns a point about another, clockwise on the screen, by a turn given as its sine and cosine.
fn about(p: Vec2, pivot: Vec2, turn: Vec2) -> Vec2 {
    let q = p - pivot;
    pivot + vec2(q.x * turn.y - q.y * turn.x, q.x * turn.x + q.y * turn.y)
}

pub fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Rig {
    pub fn joint(&self, bone: usize) -> Vec2 {
        self.joints[bone].unwrap_or(Vec2::ZERO)
    }
    /// Where the hips are, for figures whose legs are layers of their own.
    pub fn hip(&self) -> Vec2 {
        self.joint(LEG_R)
    }

    /// Where a corner of a layer lands, measured from the feet in heights of the figure.
    fn bend(&self, corner: &Corner, layer: Option<usize>, m: &Motion) -> Vec2 {
        let p = corner.at;
        let mut out = p;
        match layer {
            Some(bone @ (FORE_L | FORE_R)) => {
                // The elbow bends first, then the whole thing swings from the shoulder.
                let (angle, bend) = m.turned[bone - 2];
                out = about(about(p, self.joint(bone), bend), self.joint(bone - 2), angle) + m.limbs[bone - 2].shift;
            }
            Some(bone @ (LEG_L | LEG_R)) => {
                let ((angle, bend), hip) = (m.turned[bone], self.joint(bone));
                let (knee, ankle, _) = self.shanks[bone - LEG_L];
                let foot = ease((p.y - ankle.y) / 0.05 + 0.6);
                let p = p.lerp(about(p, ankle, m.soles[bone - LEG_L].1), foot);
                let shin = ease((p.y - self.knee) / 0.07 + 0.5);
                let bent = p.lerp(about(p, knee, bend), shin);
                // The top of the thigh stays under the clothes.
                let free = ease((p.y - hip.y + 0.02) / 0.12);
                out = bent.lerp(about(bent, hip, angle), free) + m.limbs[bone].shift;
            }
            _ => {
                for &(bone, pull) in &corner.pull {
                    if pull > 0.0 {
                        let pivot = self.joint(bone);
                        // A leg that is part of the body stretches towards where its foot is put.
                        let reach = if bone == LEG_L || bone == LEG_R { ((p.y - pivot.y) / -pivot.y).clamp(0.0, 1.1) } else { 1.0 };
                        out += (about(p, pivot, m.turned[bone].0) + m.limbs[bone].shift * reach - p) * pull;
                    }
                }
            }
        }
        if corner.flame > 0.0 {
            let (x, y) = (p.x * 530.0, p.y * 530.0);
            out.x += corner.flame * (y * 0.11 + m.flicker * 2.0 + x * 0.05).sin() * 0.008;
            out.y += corner.flame * ((y * 0.07 + x * 0.13 - m.flicker * 2.0).sin() - 0.6) * 0.011;
        }
        if layer.is_none() {
            let low = (p.y - self.top - self.hem).clamp(0.0, 1.0);
            if low > 0.0 {
                out.x += low * ((m.billow + p.y * 15.9 + p.x * 9.5).sin() * m.flutter - m.stream * low * 2.6);
            }
        }
        if self.legs && !matches!(layer, Some(LEG_L | LEG_R)) {
            out = about(out, self.hip(), m.leaning);
        }
        about(out * m.size, Vec2::ZERO, m.standing) + m.shift
    }

    /// The head, the back and the two ends of the weapon in this pose, in the game's units.
    pub fn marks(&self, pose: &Pose) -> Option<[Vec2; 4]> {
        let marked = self.marked.as_ref()?;
        let m = motion(self, pose);
        let (bone, a, b) = &marked.held[if pose.swing > 0.0 { 1 + (pose.step as usize).min(2) } else { 0 }];
        let at = |c: &Corner, layer: Option<usize>| self.bend(c, layer, &m) * self.units;
        Some([at(&marked.head, None), at(&marked.back, None), at(a, Some(*bone)), at(b, Some(*bone))])
    }
}

/// A picture with the layers of one or more figures.
struct Folio {
    texture: Texture2D,
    size: Vec2,
    /// Rows below this hold everything again at half the size.
    full: f32,
    rigs: Vec<Rig>,
}

/// The files of one folio: colours, cover, and meshes.
pub type Pages = [&'static [u8]; 3];

impl Folio {
    fn new([color, cover, meshes]: Pages, paint: impl FnOnce(&mut [u8])) -> Self {
        let (mut image, mask) = (picture(color), picture(cover));
        paint(&mut image.bytes);
        let (w, h) = (image.width as usize, image.height as usize);
        let mut bytes = vec![0u8; w * (h + h / 2) * 4];
        for (i, (p, m)) in image.bytes.chunks_exact(4).zip(mask.bytes.chunks_exact(4)).enumerate() {
            let a = u32::from(m[0]);
            // Colours multiplied by their cover, so that soft edges blend without a dark fringe.
            for c in 0..3 {
                bytes[i * 4 + c] = (u32::from(p[c]) * a / 255) as u8;
            }
            bytes[i * 4 + 3] = m[0];
        }
        // Figures far smaller on the screen than here would shimmer, so there is a half-size copy.
        for y in 0..h / 2 {
            for x in 0..w / 2 {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| u32::from(bytes[((y * 2 + dy) * w + x * 2 + dx) * 4 + c]);
                    let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2;
                    bytes[((h + y) * w + x) * 4 + c] = (sum / 4) as u8;
                }
            }
        }
        let mut reader = Reader(meshes);
        let rigs = (0..reader.whole()).map(|_| reader.rig()).collect();
        let texture = Texture2D::from_rgba8(w as u16, (h + h / 2) as u16, &bytes);
        Self { size: vec2(texture.width(), texture.height()), texture, full: h as f32, rigs }
    }
}

/// Which figure: the folio and the number in it.
pub type Who = (usize, usize);

/// Where a posed figure lies in the studio. The place in the world is in the game's units.
#[derive(Clone, Copy)]
pub struct Shot {
    pub at: Vec2,
    pub size: Vec2,
    /// The top left corner measured from the feet, and the game's units in one pixel.
    pub corner: Vec2,
    pub unit: f32,
}

/// Pixels between two shots, enough for the light along their edges to look around.
const GAP: f32 = 5.0;
pub const STUDIO: Vec2 = vec2(2048.0, 1024.0);

pub struct Studio {
    folios: Vec<Folio>,
    target: Option<RenderTarget>,
    shots: RefCell<HashMap<(Who, [u32; 11]), Shot>>,
}

impl Studio {
    pub fn new() -> Self {
        Self { folios: Vec::new(), target: None, shots: RefCell::default() }
    }
    /// Adds one more folio, letting `paint` change its colours first.
    pub fn add(&mut self, pages: Pages, paint: impl FnOnce(&mut [u8])) {
        self.folios.push(Folio::new(pages, paint));
    }
    /// Does one of them again in other colours.
    pub fn redo(&mut self, which: usize, pages: Pages, paint: impl FnOnce(&mut [u8])) {
        if let Some(f) = self.folios.get_mut(which) {
            *f = Folio::new(pages, paint);
            self.shots.borrow_mut().clear();
        }
    }
    pub fn rig(&self, who: Who) -> &Rig {
        &self.folios[who.0].rigs[who.1]
    }
    pub fn texture(&self) -> Option<&Texture2D> {
        self.target.as_ref().map(|t| &t.texture)
    }
    pub fn shot(&self, who: Who, pose: &Pose) -> Option<Shot> {
        self.shots.borrow().get(&(who, pose.key())).copied()
    }

    /// Bends and draws every figure that will be needed this frame. Each comes with its height
    /// on the screen in real pixels.
    pub fn sit(&mut self, wanted: &[(Who, Pose, f32)]) {
        let mut shots = self.shots.borrow_mut();
        shots.clear();
        if wanted.is_empty() {
            return;
        }
        // Bent, and measured in heights of the figure.
        struct Sitter {
            who: Who,
            key: [u32; 11],
            places: Vec<Vec<Vec2>>,
            low: Vec2,
            size: Vec2,
            tall: f32,
        }
        let mut sitters: Vec<Sitter> = Vec::with_capacity(wanted.len());
        for (who, pose, tall) in wanted {
            let key = pose.key();
            if let Some(same) = sitters.iter_mut().find(|s| s.who == *who && s.key == key) {
                same.tall = same.tall.max(*tall);
                continue;
            }
            let rig = &self.folios[who.0].rigs[who.1];
            let m = motion(rig, pose);
            let (mut low, mut high) = (vec2(f32::MAX, f32::MAX), vec2(f32::MIN, f32::MIN));
            let places = rig
                .layers
                .iter()
                .map(|l| {
                    l.corners
                        .iter()
                        .map(|c| {
                            let p = rig.bend(c, l.bone, &m);
                            (low, high) = (low.min(p), high.max(p));
                            p
                        })
                        .collect()
                })
                .collect();
            sitters.push(Sitter { who: *who, key, places, low, size: high - low, tall: tall.clamp(40.0, rig.units * 2.2) });
        }
        // Tall ones first, side by side on shelves; all a little smaller if they do not fit.
        sitters.sort_by(|a, b| (b.size.y * b.tall).total_cmp(&(a.size.y * a.tall)));
        let mut spots = Vec::with_capacity(sitters.len());
        let mut k = 1.0;
        loop {
            spots.clear();
            let (mut x, mut y, mut row) = (GAP, GAP, 0.0f32);
            for s in &sitters {
                let size = (s.size * s.tall * k).ceil();
                if x + size.x + GAP > STUDIO.x {
                    (x, y, row) = (GAP, y + row + GAP, 0.0);
                }
                spots.push(vec2(x, y));
                x += size.x + GAP;
                row = row.max(size.y);
            }
            if y + row + GAP <= STUDIO.y || k < 0.2 {
                break;
            }
            k *= 0.85;
        }
        let target = self.target.get_or_insert_with(|| {
            let t = render_target(STUDIO.x as u32, STUDIO.y as u32);
            t.texture.set_filter(FilterMode::Linear);
            t
        });
        set_camera(&Sheet(target, Rect::new(0.0, 0.0, STUDIO.x, STUDIO.y)));
        clear_background(BLANK);
        let mut order: Vec<usize> = (0..sitters.len()).collect();
        order.sort_by_key(|&i| sitters[i].who.0);
        let mut batch = Batch::new(Ink::Paste, None);
        for i in order {
            let (s, spot) = (&sitters[i], spots[i]);
            let folio = &self.folios[s.who.0];
            let rig = &folio.rigs[s.who.1];
            let tall = s.tall * k;
            batch.onto(&folio.texture);
            // The painting is stored 1.5 or 1.75 pixels to the unit.
            let half = tall < rig.units * 0.85;
            let (scale, down) = if half { (0.5, folio.full) } else { (1.0, 0.0) };
            for (layer, places) in rig.layers.iter().zip(&s.places) {
                let shade = Color::new(layer.shade, layer.shade, layer.shade, 1.0);
                for cell in &layer.cells {
                    let p = cell.map(|c| spot + (places[c as usize] - s.low) * tall);
                    let uv = cell.map(|c| (layer.corners[c as usize].uv * scale + vec2(0.0, down)) / folio.size);
                    batch.shape(p, [shade; 4], uv, [Vec4::ZERO; 4]);
                }
            }
            let unit = rig.units / tall;
            shots.insert((s.who, s.key), Shot { at: spot, size: s.size * tall, corner: s.low * rig.units, unit });
        }
        batch.flush();
        crate::art::plain();
        set_default_camera();
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn read(bytes: &[u8]) -> Vec<Rig> {
        let mut reader = Reader(bytes);
        let rigs = (0..reader.whole()).map(|_| reader.rig()).collect();
        assert!(reader.0.is_empty(), "the file is longer than its figures");
        rigs
    }

    #[test]
    fn a_figure_at_rest_stands_as_it_was_painted() {
        for rig in read(include_bytes!("../assets/sprites/p_monk.rig")) {
            let m = Motion::default();
            for l in &rig.layers {
                for c in &l.corners {
                    let moved = rig.bend(c, l.bone, &m) - c.at;
                    // Flame drifts by itself; everything else keeps its place.
                    assert!(moved.length() < 0.002 + c.flame * 0.03, "{moved:?}");
                }
            }
        }
    }
}
