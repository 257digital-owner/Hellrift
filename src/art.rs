//! Drawing helpers: colour maths, stable hashing, batching, and stamps from the effect atlas.
//!
//! Nothing here calls `rand`, so visuals can never change spawns or loot.

use std::cell::RefCell;

use macroquad::prelude::{self as mq, *};

use crate::actors::Cast;
use crate::gpu::Gpu;
use crate::map::Map;
use crate::zones::{theme, Zone, ZONES};

/// Everything loaded at start-up, and the lighting engine.
pub struct Art {
    /// Heroes, monsters and props.
    pub cast: Cast,
    pub gpu: Gpu,
    /// Painted surfaces of each region, loaded when a floor first needs them.
    tiles: [Option<Texture2D>; ZONES.len()],
    /// The floor circle and colossus of a painted place, while one is being walked.
    pub site: Option<crate::site_scene::SiteArt>,
    /// Likewise for the lobby and the five maps, and the gate that leads to them.
    pub land: Option<crate::land_scene::LandArt>,
    pub wonders: crate::wonders::WonderArt,
    pub great_gates: Option<[(crate::solid::Solid, Texture2D); 2]>,
    /// The painted map of the world, and the land and the walked places it was painted for.
    pub world: Option<((u64, u64), Texture2D)>,
    pub chart: Option<Chart>,
    /// Pictures of every class's three blows and four skills: a row for each class.
    icons: Texture2D,
    /// The corner ornament of the world map, cut from the painted map sheet.
    pub world_corner: Texture2D,
}

/// The floor's map as a picture, filled in as the hero explores.
pub struct Chart {
    pub texture: Texture2D,
    /// Pixels per world unit, and the size of the picture.
    pub size: Vec2,
    image: Image,
    /// Cover of each pixel once it has been seen.
    ink: Vec<u8>,
    drawn: u32,
}

impl Chart {
    /// World units covered by one pixel.
    pub const GRAIN: f32 = 24.0;

    fn new(map: &Map) -> Self {
        let size = (map.extent() / Self::GRAIN).ceil();
        let (w, h) = (size.x as usize, size.y as usize);
        let mut bytes = Vec::with_capacity(w * h * 4);
        let mut ink = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let p = (vec2(x as f32, y as f32) + vec2(0.5, 0.5)) * Self::GRAIN;
                let d = map.wall(p);
                let t = theme(if d > -60.0 { map.zone_at(p) } else { Zone::Hall });
                let edge = ((38.0 - d) / 24.0).clamp(0.0, 1.0);
                let floor = mix(scale(t.stone, 0.42), scale(t.mote, 0.85), edge * 0.85);
                let c = if map.depth(p) > 0.0 { scale(t.pool, 0.9) } else { floor };
                bytes.extend([(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, 0]);
                ink.push((((d + 14.0) / 20.0).clamp(0.0, 1.0) * 235.0) as u8);
            }
        }
        let image = Image { bytes, width: w as u16, height: h as u16 };
        Self { texture: Texture2D::from_rgba8(image.width, image.height, &image.bytes), size, image, ink, drawn: 0 }
    }

    /// Uncovers what has been seen since the last time.
    fn refresh(&mut self, map: &Map) {
        if self.drawn == map.sketch {
            return;
        }
        self.drawn = map.sketch;
        let (w, nav) = (self.image.width as usize, map.nav_size().0);
        let look = |x: i32, y: i32| f32::from(u8::from(x >= 0 && y >= 0 && (x as usize) < nav && map.seen.get(y as usize * nav + x as usize).copied().unwrap_or(false)));
        let cells = crate::map::NAV / Self::GRAIN;
        for (i, (p, ink)) in self.image.bytes.chunks_exact_mut(4).zip(&self.ink).enumerate() {
            if *ink == 0 {
                continue;
            }
            let (x, y) = (((i % w) as f32 + 0.5) / cells - 0.5, ((i / w) as f32 + 0.5) / cells - 0.5);
            let (cx, cy, fx, fy) = (x.floor() as i32, y.floor() as i32, x - x.floor(), y - y.floor());
            let top = look(cx, cy) * (1.0 - fx) + look(cx + 1, cy) * fx;
            let low = look(cx, cy + 1) * (1.0 - fx) + look(cx + 1, cy + 1) * fx;
            p[3] = (f32::from(*ink) * (top * (1.0 - fy) + low * fy)) as u8;
        }
        self.texture.update(&self.image);
    }
}

/// Reads a JPEG or PNG that ships with the game.
pub fn picture(bytes: &[u8]) -> Image {
    let kind = if bytes.starts_with(&[0xFF, 0xD8]) { ImageFormat::Jpeg } else { ImageFormat::Png };
    Image::from_file_with_format(bytes, Some(kind)).expect("a picture is damaged")
}

macro_rules! surface {
    ($name:literal) => {
        [
            include_bytes!(concat!("../assets/tiles/", $name, ".jpg")) as &[u8],
            include_bytes!(concat!("../assets/tiles/", $name, ".map.jpg")),
            include_bytes!(concat!("../assets/tiles/", $name, ".glow.jpg")),
        ]
    };
}
static SURFACES: [[&[u8]; 3]; ZONES.len()] = [
    surface!("hall"), surface!("crypt"), surface!("forge"), surface!("grotto"), surface!("shrine"), surface!("frost"), surface!("crater"),
    surface!("throne"), surface!("bone"), surface!("coast"), surface!("glass"), surface!("sky"),
    surface!("heath"), surface!("mire"), surface!("chalk"), surface!("cinder"),
    surface!("sand"), surface!("storm"), surface!("marrow"), surface!("library"), surface!("mine"), surface!("isle"),
];

/// The painted colours take the left two thirds of a surface sheet; relief, shine and glow
/// sit beside them at half size. This puts them side by side on one sheet.
pub fn sheet([color, relief, glow]: [Image; 3]) -> Texture2D {
    let (h, n) = (color.height as usize, color.width as usize);
    let w = n + n / 2;
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let row = &mut out[y * w * 4..(y + 1) * w * 4];
        row[..n * 4].copy_from_slice(&color.bytes[y * n * 4..(y + 1) * n * 4]);
        if y < relief.height as usize {
            let m = relief.width as usize;
            let (r, g) = (&relief.bytes[y * m * 4..(y + 1) * m * 4], &glow.bytes[y * m * 4..(y + 1) * m * 4]);
            for (o, (r, g)) in row[n * 4..].chunks_exact_mut(4).zip(r.chunks_exact(4).zip(g.chunks_exact(4))) {
                o.copy_from_slice(&[r[0], r[1], r[2], g[0]]);
            }
        }
    }
    Texture2D::from_rgba8(w as u16, h as u16, &out)
}

impl Art {
    pub fn new() -> Self {
        let fx = picture(include_bytes!("../assets/fx/fx.png"));
        let atlas = Texture2D::from_rgba8(fx.width, fx.height, &fx.bytes);
        EASEL.with(|e| *e.borrow_mut() = Some(Easel { atlas: atlas.clone(), stamps: Batch::new(Ink::Fx, Some(atlas)), flat: false, words: Vec::new(), inks: None }));
        let gpu = Gpu::new();
        let i = picture(include_bytes!("../assets/ui/icons.png"));
        let icons = Texture2D::from_rgba8(i.width, i.height, &i.bytes);
        icons.set_filter(FilterMode::Linear);
        let corner = picture(include_bytes!("../assets/ui/world_corner.png"));
        let world_corner = Texture2D::from_rgba8(corner.width, corner.height, &corner.bytes);
        world_corner.set_filter(FilterMode::Linear);
        Self { cast: Cast::new(), gpu, tiles: [const { None }; ZONES.len()], site: None, land: None, wonders: crate::wonders::WonderArt::new(), great_gates: None, chart: None, world: None, icons, world_corner }
    }

    /// The picture of one of a class's attacks: 0 to 2 for the combo, 3 to 6 for the skills.
    pub fn icon(&self, class: crate::player::Class, which: usize, at: Vec2, r: f32, tint: Color) {
        flush();
        let mut b = Batch::new(Ink::Plain, Some(self.icons.clone()));
        let (w, h) = (1.0 / 7.0, 1.0 / 6.0);
        use crate::player::Class;
        let (class, which) = match (class, which) {
            (Class::Druid, 3) => (Class::Monk, 3),
            (Class::Druid, 5) => (Class::Crusader, 3),
            (Class::Sorceress, 3) => (Class::DemonHunter, 5),
            (Class::Paladin, 3) => (Class::Monk, 5),
            (Class::Hexer, 5) => (Class::Wizard, 3),
            (Class::Hexer, 2) => (Class::Wizard, 2),
            (Class::Assassin, n @ 0..=2) => (Class::Monk, n),
            (Class::Assassin, 5) => (Class::Barbarian, 3),
            (Class::Assassin, 6) => (Class::Barbarian, 6),
            // His light is gold, like the sun's and the crusader's.
            (Class::Mask, n @ 3..=5) => (Class::Monk, n),
            (Class::Mask, 6) => (Class::Crusader, 6),
            (Class::Duce, 5) => (Class::Monk, 5),
            (c, n) => (c.kin(), n),
        };
        b.quad([at + vec2(-r, -r), at + vec2(r, -r), at + vec2(r, r), at + vec2(-r, r)], [tint; 4],
            ((which as f32 + 0.005) * w, (class as u8 as f32 + 0.005) * h, w * 0.99, h * 0.99), [Vec4::ZERO; 4]);
        b.flush();
    }

    /// Gets ready to draw a new floor, one piece of work at a time so the screen never freezes
    /// for long. Returns true once everything is there.
    pub fn enter(&mut self, map: &Map) -> bool {
        for r in &map.rooms {
            if self.prepare(r.zone) {
                return false;
            }
        }
        if self.cast.invite(map) {
            return false;
        }
        // Regions this floor does not visit are let go, to spare the phone's memory.
        for z in ZONES {
            if map.rooms.iter().all(|r| r.zone != z) {
                self.tiles[z as usize] = None;
            }
        }
        if self.site.as_ref().map(|a| a.site) != map.site {
            self.site = map.site.map(crate::site_scene::SiteArt::load);
        }
        if self.land.as_ref().map(|a| a.land) != map.land {
            self.land = map.land.map(crate::land_scene::LandArt::load);
        }
        if map.open_world || map.land.is_some() {
            self.great_gates.get_or_insert_with(crate::land_scene::great_gates);
        } else {
            self.great_gates = None;
        }
        self.wonders.enter(map);
        self.gpu.enter(map);
        self.chart = Some(Chart::new(map));
        true
    }
    pub fn chart(&mut self, map: &Map) {
        if let Some(c) = &mut self.chart {
            c.refresh(map);
        }
    }

    /// Paints the map of the world, unless it is painted already.
    pub fn paint_world(&mut self, map: &Map, seed: u64, found: u64) {
        if self.world.as_ref().is_none_or(|w| w.0 != (seed, found)) {
            let image = crate::world_map::paint(map, found);
            let texture = Texture2D::from_rgba8(image.width, image.height, &image.bytes);
            texture.set_filter(FilterMode::Linear);
            self.world = Some(((seed, found), texture));
        }
    }

    /// Loads one region's surfaces if they are not here yet. Returns whether that took any work.
    pub fn prepare(&mut self, zone: Zone) -> bool {
        let slot = &mut self.tiles[zone as usize];
        if slot.is_some() {
            return false;
        }
        *slot = Some(sheet(SURFACES[zone as usize].map(picture)));
        true
    }
    pub fn surface(&self, zone: Zone) -> Option<Texture2D> {
        self.tiles[zone as usize].clone()
    }
}

/// Integer hash of two coordinates: the same input always looks the same.
pub fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

/// A value in 0..1 taken from a hash; `salt` picks an independent one.
pub fn unit(h: u32, salt: u32) -> f32 {
    (hash(h as i32, salt as i32) & 0xFFFF) as f32 / 65535.0
}

/// Smooth value noise in 0..1.
pub fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let v = |dx: i32, dy: i32| unit(hash(ix + dx, iy + dy), 7);
    let top = v(0, 0) + (v(1, 0) - v(0, 0)) * sx;
    let bottom = v(0, 1) + (v(1, 1) - v(0, 1)) * sx;
    top + (bottom - top) * sy
}

/// The game's own gold, warmer than the engine's.
pub const GOLD: Color = Color::new(1.0, 0.79, 0.34, 1.0);

pub const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::new(r, g, b, 1.0)
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

pub fn scale(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

// ---------------------------------------------------------------- batches

/// Which shader a batch is drawn with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    /// macroquad's own: texture times colour.
    Plain,
    /// The same, but it also writes how solid a picture is, for drawing into another one.
    Paste,
    Fx,
    Figure,
    /// Solid models, which keep out of sight what is behind them.
    Solid,
    /// Their shadows, which never darken a spot twice.
    Shade,
    Ground,
    Liquid,
    /// The water of the fountain, which keeps a depth like the stone about it.
    Water,
    /// Light about a shape, worked out from a picture of the shape alone.
    Halo,
}

/// Collects quads and draws them in as few calls as possible.
pub struct Batch {
    mesh: Mesh,
    /// Where the corners of a solid part have gone, kept only to use its memory again.
    place: Vec<u16>,
    ink: Ink,
}

pub type Region = (f32, f32, f32, f32);

impl Batch {
    /// Kept under the limits set in `window_conf`.
    const MAX_INDICES: usize = 4794;
    const MAX_CORNERS: usize = 3190;

    pub fn new(ink: Ink, texture: Option<Texture2D>) -> Self {
        Self { mesh: Mesh { vertices: Vec::new(), indices: Vec::new(), texture }, place: Vec::new(), ink }
    }

    /// Corners go clockwise. `uv` is the texture region as (left, top, width, height), and `data`
    /// four more numbers per corner whose meaning depends on the ink.
    pub fn quad(&mut self, p: [Vec2; 4], c: [Color; 4], uv: Region, data: [Vec4; 4]) {
        let (u, v, w, h) = uv;
        self.shape(p, c, [vec2(u, v), vec2(u + w, v), vec2(u + w, v + h), vec2(u, v + h)], data);
    }

    pub fn shape(&mut self, p: [Vec2; 4], c: [Color; 4], uv: [Vec2; 4], data: [Vec4; 4]) {
        if self.full() {
            self.flush();
        }
        let base = self.mesh.vertices.len() as u16;
        for i in 0..4 {
            // Pictures of figures stand upright at their feet; their shadows lie under everyone.
            let z = match self.ink {
                Ink::Figure if data[i].z < -0.5 => crate::solid::UNDER,
                Ink::Figure => crate::solid::nearness(data[i].y, p[i].y),
                _ => 0.0,
            };
            self.mesh.vertices.push(Vertex { position: vec3(p[i].x, p[i].y, z), uv: uv[i], color: c[i].into(), normal: data[i] });
        }
        self.mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Adds the faces of a solid part that look towards the viewer. Its corners share the `points`,
    /// each at the place `of` says, and are only worked out by `make` when a face needs them.
    pub fn solid(&mut self, points: &[Vec3], corners: usize, faces: &[[u16; 3]], of: impl Fn(u16) -> u16, make: impl Fn(u16, Vec3) -> Vertex) {
        const NONE: u16 = u16::MAX;
        let mut place = std::mem::take(&mut self.place);
        place.clear();
        place.resize(corners, NONE);
        let mut rest = faces;
        while !rest.is_empty() {
            // As many as are sure to fit.
            let room = (Self::MAX_CORNERS.saturating_sub(self.mesh.vertices.len()) / 3).min(Self::MAX_INDICES.saturating_sub(self.mesh.indices.len()) / 3);
            if room == 0 {
                self.flush();
                place.fill(NONE);
                continue;
            }
            let (now, later) = rest.split_at(room.min(rest.len()));
            rest = later;
            let (vertices, indices) = (&mut self.mesh.vertices, &mut self.mesh.indices);
            for f in now {
                let [p, q, r] = [points[of(f[0]) as usize], points[of(f[1]) as usize], points[of(f[2]) as usize]];
                if (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x) >= 0.0 {
                    continue;
                }
                let mut put = |i: u16, at: Vec3| {
                    let to = &mut place[i as usize];
                    if *to == NONE {
                        *to = vertices.len() as u16;
                        vertices.push(make(i, at));
                    }
                    *to
                };
                let face = [put(f[0], p), put(f[1], q), put(f[2], r)];
                indices.extend_from_slice(&face);
            }
        }
        self.place = place;
    }

    /// Switches to another texture, drawing what was collected for the last one.
    pub fn onto(&mut self, texture: &Texture2D) {
        if self.mesh.texture.as_ref() != Some(texture) {
            self.flush();
            self.mesh.texture = Some(texture.clone());
        }
    }

    /// Changes shaders, drawing what was collected for the last one.
    pub fn dip(&mut self, ink: Ink) {
        if self.ink != ink {
            self.flush();
            self.ink = ink;
        }
    }

    /// Draws with whatever shader is already in use.
    pub fn draw_now(&mut self) {
        draw_mesh(&self.mesh);
        self.mesh.vertices.clear();
        self.mesh.indices.clear();
    }

    fn full(&self) -> bool {
        self.mesh.indices.len() + 6 > Self::MAX_INDICES
    }

    pub fn is_empty(&self) -> bool {
        self.mesh.indices.is_empty()
    }

    pub fn flush(&mut self) {
        if self.is_empty() {
            return;
        }
        flush();
        take_up(self.ink);
        draw_mesh(&self.mesh);
        self.mesh.vertices.clear();
        self.mesh.indices.clear();
    }
}

/// The effect atlas and the stamps waiting to be drawn from it.
struct Easel {
    atlas: Texture2D,
    stamps: Batch,
    /// For the HUD and menus: stamps use the plain ink, and text waits so it lies on top of them.
    flat: bool,
    words: Vec<(String, f32, f32, f32, Color)>,
    inks: Option<crate::gpu::Inks>,
}

thread_local!(static EASEL: RefCell<Option<Easel>> = const { RefCell::new(None) });

/// Hands the shaders over once they are built.
pub fn give_inks(inks: crate::gpu::Inks) {
    EASEL.with(|e| {
        if let Some(e) = e.borrow_mut().as_mut() {
            e.inks = Some(inks);
        }
    });
}

fn take_up(ink: Ink) {
    EASEL.with(|e| match e.try_borrow().ok().as_ref().and_then(|e| e.as_ref()).and_then(|e| e.inks.as_ref()).and_then(|i| i.get(ink)) {
        Some(m) => gl_use_material(m),
        None => gl_use_default_material(),
    });
}

/// Draws the stamps collected so far. Anything drawn by other means must call this first.
pub fn flush() {
    // Taken out while drawing, because drawing a batch looks at the easel too.
    let waiting = EASEL.with(|e| {
        e.borrow_mut().as_mut().filter(|e| !e.stamps.is_empty()).map(|e| {
            let spare = Batch::new(e.stamps.ink, None);
            std::mem::replace(&mut e.stamps, spare)
        })
    });
    if let Some(mut b) = waiting {
        take_up(b.ink);
        b.draw_now();
        EASEL.with(|e| {
            if let Some(e) = e.borrow_mut().as_mut() {
                e.stamps = b;
            }
        });
    }
}

/// Goes back to macroquad's own shapes and text.
pub fn plain() {
    flush();
    gl_use_default_material();
}

/// Between `flat(true)` and `flat(false)`, stamps and text make up flat layers for the HUD and menus.
pub fn flat(on: bool) {
    layer();
    EASEL.with(|e| {
        if let Some(e) = e.borrow_mut().as_mut() {
            e.flat = on;
            e.stamps.ink = if on { Ink::Plain } else { Ink::Fx };
        }
    });
}

/// Finishes a layer: its shapes, then its text. What comes next lies over both.
pub fn layer() {
    plain();
    let words = EASEL.with(|e| e.borrow_mut().as_mut().map(|e| std::mem::take(&mut e.words)).unwrap_or_default());
    for (text, x, y, size, color) in words {
        write(&text, x, y, size, color);
    }
}

/// The sizes letters are kept at. The engine never forgets a letter in a size it was once written
/// in, so numbers that swell and shrink would fill the graphics memory: they are scaled instead.
const SIZES: [u16; 9] = [14, 17, 20, 24, 29, 36, 46, 62, 92];
/// Whether a letter is readied in a size before play begins. The largest are for titles, so only their capitals are.
fn readied(c: char, size: u16) -> bool {
    size < 60 || !c.is_ascii_lowercase() && (size < 90 || c.is_ascii_alphabetic() || c == ' ')
}
/// The size a line is written from, and how much it is stretched. A line with a letter that is not ready in the best size
/// is written from the next smaller one: letters met first in play would have the engine throw its sheet away for a larger
/// one in the middle of a picture.
fn kept(size: f32, text: &str) -> (u16, f32) {
    let best = SIZES.iter().position(|&s| f32::from(s) >= size.floor()).unwrap_or(SIZES.len() - 1);
    let to = SIZES[..=best].iter().rev().copied().find(|&s| text.chars().all(|c| readied(c, s))).unwrap_or(SIZES[best]);
    (to, size.floor() / f32::from(to))
}

/// Readies the letters in one size, for the loading screen to do one after another. Returns false
/// once there are none left. A letter first met in play has the engine send its whole sheet of
/// letters to the graphics chip again, and when the sheet is full it throws it away for a larger one
/// in the middle of a picture.
pub fn ready_letters(font: &mq::Font, i: usize) -> bool {
    let Some(&size) = SIZES.get(i) else { return false };
    let letters: Vec<char> = (' '..='~').filter(|c| readied(*c, size)).collect();
    font.populate_font_cache(&letters, (f32::from(size) * mq::screen_dpi_scale()).ceil() as u16);
    true
}

fn write(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let (font_size, font_scale) = kept(size, text);
    mq::draw_text_ex(text, x, y, mq::TextParams { font_size, font_scale, color, ..Default::default() });
}

/// How wide a line of text comes out.
pub fn text_width(text: &str, size: f32) -> f32 {
    let (font_size, font_scale) = kept(size, text);
    mq::measure_text(text, None, font_size, font_scale).width
}

/// Writes text now, or at the end of the layer when drawing flat.
pub fn say(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let waits = EASEL.with(|e| {
        e.borrow_mut().as_mut().filter(|e| e.flat).map(|e| e.words.push((text.to_owned(), x, y, size, color))).is_some()
    });
    if !waits {
        plain();
        write(text, x, y, size, color);
    }
}

// ---------------------------------------------------------------- the effect atlas

/// A piece of the effect atlas, in pixels: left, top, width, height.
#[derive(Clone, Copy)]
pub struct Piece(pub f32, pub f32, pub f32, pub f32);

pub const GLOW: Piece = Piece(0.0, 384.0, 128.0, 128.0);
pub const STAR: Piece = Piece(128.0, 384.0, 128.0, 128.0);
pub const RING: Piece = Piece(256.0, 384.0, 128.0, 128.0);
pub const SCORCH: Piece = Piece(896.0, 384.0, 128.0, 128.0);
pub const CRACK: Piece = Piece(0.0, 512.0, 128.0, 128.0);
pub const TARGET: Piece = Piece(128.0, 512.0, 128.0, 128.0);
pub const RAYS: Piece = Piece(256.0, 512.0, 128.0, 128.0);
pub const SLASH: Piece = Piece(384.0, 512.0, 256.0, 128.0);
pub const BEAM: Piece = Piece(642.0, 512.0, 252.0, 128.0);
pub const RUNE: Piece = Piece(512.0, 640.0, 256.0, 256.0);
pub const SHAFT: Piece = Piece(768.0, 640.0, 128.0, 256.0);
pub const MIST: Piece = Piece(0.0, 896.0, 256.0, 128.0);
pub const SHADE: Piece = Piece(768.0, 960.0, 128.0, 64.0);
pub const SOLID: Piece = Piece(906.0, 970.0, 12.0, 12.0);
pub const EMBER: Piece = Piece(768.0, 896.0, 32.0, 32.0);
pub const DOT: Piece = Piece(800.0, 896.0, 32.0, 32.0);
pub const LEAF: Piece = Piece(832.0, 896.0, 32.0, 32.0);
pub const SHARD: Piece = Piece(864.0, 896.0, 32.0, 32.0);
pub const BUBBLE: Piece = Piece(896.0, 896.0, 32.0, 32.0);
pub const SPARK: Piece = Piece(928.0, 896.0, 32.0, 32.0);
pub const CHIP: Piece = Piece(960.0, 896.0, 32.0, 32.0);
pub const WISP: Piece = Piece(992.0, 896.0, 32.0, 32.0);
pub const DISC: Piece = Piece(896.0, 512.0, 128.0, 128.0);
pub const FRAME: Piece = Piece(896.0, 640.0, 128.0, 128.0);
pub const PLATE: Piece = Piece(896.0, 768.0, 128.0, 128.0);

pub fn smoke(i: u32) -> Piece {
    Piece(384.0 + (i % 4) as f32 * 128.0, 384.0, 128.0, 128.0)
}
pub fn splat(i: u32) -> Piece {
    Piece(256.0 + (i % 8) as f32 * 64.0, 896.0, 64.0, 64.0)
}
pub fn bolt(i: u32) -> Piece {
    Piece(0.0, 640.0 + (i % 4) as f32 * 64.0, 512.0, 64.0)
}
/// A frame of the explosion; `t` runs from 0 to 1.
pub fn blast(t: f32) -> Piece {
    let k = ((t.clamp(0.0, 1.0) * 16.0) as u32).min(15);
    Piece((k % 8) as f32 * 128.0, (k / 8) as f32 * 128.0, 128.0, 128.0)
}
/// A frame of the looping torch flame.
pub fn fire(time: f32, salt: u32) -> Piece {
    let k = (time * 18.0 + salt as f32 * 3.7) as u32 % 16;
    Piece(k as f32 * 64.0, 256.0, 64.0, 128.0)
}

impl Piece {
    fn region(self) -> Region {
        // Half a pixel in from the edge, so neighbours never bleed.
        ((self.0 + 0.5) / 1024.0, (self.1 + 0.5) / 1024.0, (self.2 - 1.0) / 1024.0, (self.3 - 1.0) / 1024.0)
    }
}

/// How the camera looks along the floor: things grow smaller up the screen, and whatever stands
/// up leans away from the middle, as it does seen from above.
#[derive(Clone, Copy)]
pub struct Depth {
    pub mid: Vec2,
    pub tilt: f32,
    pub scale: f32,
}

/// How far a wall leans for each unit of its height, a unit away from the middle, next to the tilt.
const LEAN: f32 = 0.45;

impl Depth {
    pub const NONE: Depth = Depth { mid: Vec2::ZERO, tilt: 0.0, scale: 1.0 };
    /// How large things at this height of the screen are drawn.
    pub fn size(&self, y: f32) -> f32 {
        (1.0 + (y - self.mid.y) * self.tilt).clamp(0.45, 1.8) * self.scale
    }
    /// Sideways lean of whatever stands at `x`, for each pixel it is tall.
    pub fn lean(&self, x: f32) -> f32 {
        (x - self.mid.x) * self.tilt * LEAN
    }
    /// The place `h` above a point of the floor, both on the screen.
    pub fn raise(&self, foot: Vec2, h: f32) -> Vec2 {
        let h = h * self.size(foot.y);
        foot + vec2(self.lean(foot.x) * h, -h)
    }
}

thread_local!(static DEPTH: std::cell::Cell<Depth> = const { std::cell::Cell::new(Depth::NONE) });

/// Sets the depth that stamps and figures are drawn with; `Depth::NONE` for menus.
pub fn look(depth: Depth) {
    DEPTH.with(|d| d.set(depth));
}
pub fn depth() -> Depth {
    DEPTH.with(|d| d.get())
}

/// Lays a piece over four corners. `add` is how much it glows instead of covering (0 to 1) and
/// `heat` how far its brightest parts go to white.
pub fn patch(piece: Piece, p: [Vec2; 4], c: [Color; 4], add: f32, heat: f32) {
    if EASEL.with(|e| e.borrow().as_ref().is_some_and(|e| e.stamps.full())) {
        flush();
    }
    EASEL.with(|e| {
        if let Some(e) = e.borrow_mut().as_mut() {
            if e.stamps.mesh.texture.is_none() {
                e.stamps.mesh.texture = Some(e.atlas.clone());
            }
            e.stamps.quad(p, c, piece.region(), [vec4(add, heat, 0.0, 0.0); 4]);
        }
    });
}

/// Lays a piece centred on a point, turned by `angle`, with the given half width and height.
pub fn stamp(piece: Piece, at: Vec2, half: Vec2, angle: f32, c: Color, add: f32, heat: f32) {
    let (s, k) = angle.sin_cos();
    let half = half * depth().size(at.y);
    let turn = |x: f32, y: f32| at + vec2(x * k - y * s, x * s + y * k);
    patch(piece, [turn(-half.x, -half.y), turn(half.x, -half.y), turn(half.x, half.y), turn(-half.x, half.y)], [c; 4], add, heat);
}

/// A stamp lying on the floor: turned in the world, then squashed as the camera sees it.
pub fn decal(piece: Piece, at: Vec2, half: Vec2, angle: f32, c: Color, add: f32, heat: f32) {
    let (s, k) = angle.sin_cos();
    let depth = depth();
    let turn = |x: f32, y: f32| {
        // Laid out on the floor, so the far side is smaller than the near one.
        let r = vec2(x * k - y * s, (x * s + y * k) * 0.82) * depth.size(at.y);
        let far = 1.0 / (1.0 - r.y * depth.tilt).max(0.4);
        let slide = vec2((at.x - depth.mid.x) * (far - 1.0), 0.0);
        at + slide + r * far
    };
    patch(piece, [turn(-half.x, -half.y), turn(half.x, -half.y), turn(half.x, half.y), turn(-half.x, half.y)], [c; 4], add, heat);
}

/// A soft round bloom of light, brightest in the middle.
pub fn glow(at: Vec2, rx: f32, ry: f32, color: Color) {
    stamp(GLOW, at, vec2(rx, ry) * 1.25, 0.0, color, 1.0, 0.25);
}

/// An elliptical ring whose colour fades from the inner edge to the outer edge.
pub fn ring(at: Vec2, inner: Vec2, outer: Vec2, ci: Color, co: Color) {
    const SIDES: usize = 32;
    let dir = |i: usize| {
        let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        vec2(a.cos(), a.sin())
    };
    for i in 0..SIDES {
        let (a, b) = (dir(i), dir(i + 1));
        patch(SOLID, [at + a * inner, at + b * inner, at + b * outer, at + a * outer], [ci, ci, co, co], 0.0, 0.0);
    }
}

/// Part of a ring, from one angle to another, clockwise from the top.
pub fn arc(at: Vec2, inner: f32, outer: f32, from: f32, to: f32, c: Color) {
    let n = (((to - from).abs() / 0.22).ceil() as usize).max(1);
    let dir = |i: usize| {
        let a = from + (to - from) * i as f32 / n as f32;
        vec2(a.sin(), -a.cos())
    };
    for i in 0..n {
        let (a, b) = (dir(i), dir(i + 1));
        patch(SOLID, [at + a * inner, at + b * inner, at + b * outer, at + a * outer], [c; 4], 0.0, 0.0);
    }
}

// The same calls macroquad offers, drawn as stamps so that a whole frame of effects is one batch.

pub fn draw_triangle(a: Vec2, b: Vec2, c: Vec2, color: Color) {
    patch(SOLID, [a, b, c, c], [color; 4], 0.0, 0.0);
}
pub fn draw_line(x1: f32, y1: f32, x2: f32, y2: f32, thick: f32, color: Color) {
    let (a, b) = (vec2(x1, y1), vec2(x2, y2));
    let n = (b - a).normalize_or_zero().perp() * thick * 0.5;
    patch(SOLID, [a + n, b + n, b - n, a - n], [color; 4], 0.0, 0.0);
}
pub fn draw_ellipse(x: f32, y: f32, w: f32, h: f32, turn: f32, color: Color) {
    // The dot fills 8 of its 16 pixels of half width; the disc nearly all of its own.
    if w.max(h) < 11.0 {
        stamp(DOT, vec2(x, y), vec2(w, h) * 2.0, turn.to_radians(), color, 0.0, 0.0);
    } else {
        stamp(DISC, vec2(x, y), vec2(w, h) * 1.06, turn.to_radians(), color, 0.0, 0.0);
    }
}
pub fn draw_circle(x: f32, y: f32, r: f32, color: Color) {
    draw_ellipse(x, y, r, r, 0.0, color);
}
pub fn draw_rectangle(x: f32, y: f32, w: f32, h: f32, color: Color) {
    patch(SOLID, [vec2(x, y), vec2(x + w, y), vec2(x + w, y + h), vec2(x, y + h)], [color; 4], 0.0, 0.0);
}

pub fn draw_rectangle_lines(x: f32, y: f32, w: f32, h: f32, thick: f32, color: Color) {
    // As macroquad does: half the thickness is drawn, inside the edge.
    let t = thick / 2.0;
    draw_rectangle(x, y, w, t, color);
    draw_rectangle(x, y + h - t, w, t, color);
    draw_rectangle(x, y + t, t, h - 2.0 * t, color);
    draw_rectangle(x + w - t, y + t, t, h - 2.0 * t, color);
}
pub fn draw_circle_lines(x: f32, y: f32, r: f32, thick: f32, color: Color) {
    ring(vec2(x, y), vec2(r, r), vec2(r + thick, r + thick), color, color);
}
/// A small diamond, for rivets and pips.
pub fn diamond(x: f32, y: f32, r: f32, color: Color) {
    patch(SOLID, [vec2(x, y - r), vec2(x + r, y), vec2(x, y + r), vec2(x - r, y)], [color; 4], 0.0, 0.0);
}

/// Stretches a square piece over a rectangle without stretching its corners.
pub fn plate(r: Rect, corner: f32, c: Color) {
    let cut = 0.16;
    let (px, py) = ([r.x, r.x + corner, r.x + r.w - corner, r.x + r.w], [r.y, r.y + corner, r.y + r.h - corner, r.y + r.h]);
    let q = [0.0, cut, 1.0 - cut, 1.0].map(|k| k * PLATE.2);
    for j in 0..3 {
        for i in 0..3 {
            let piece = Piece(PLATE.0 + q[i], PLATE.1 + q[j], q[i + 1] - q[i], q[j + 1] - q[j]);
            patch(piece, [vec2(px[i], py[j]), vec2(px[i + 1], py[j]), vec2(px[i + 1], py[j + 1]), vec2(px[i], py[j + 1])], [c; 4], 0.0, 0.0);
        }
    }
}

/// Text with a dark drop shadow so it reads over any floor.
pub fn shadow_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let off = (size / 16.0).max(1.0);
    say(text, x + off, y + off, size, Color::new(0.0, 0.0, 0.0, 0.85 * color.a));
    say(text, x, y, size, color);
}

/// Shadowed text centred on `x`.
pub fn centered_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let w = text_width(text, size);
    shadow_text(text, x - w / 2.0, y, size, color);
}

#[cfg(test)]
mod letters {
    use super::*;

    #[test]
    fn no_line_asks_for_a_letter_that_is_not_ready() {
        for text in ["YOU DIED", "x48", "RIFT 5", "The Reach", "-1,204!"] {
            for size in [12.0, 25.0, 50.0, 60.0, 84.0, 110.0] {
                let (from, k) = kept(size, text);
                assert!(text.chars().all(|c| readied(c, from)), "{text} at {size}");
                assert!((f32::from(from) * k - size).abs() < 1.0);
            }
        }
        assert_eq!(kept(84.0, "YOU DIED").0, 92);
        assert_eq!(kept(110.0, "x48").0, 46);
    }
}
