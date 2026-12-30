//! The pictures of what lies behind the Companion's Gate and the Oblivion Gate: the plaza and its fountain, the circles of the
//! five maps, each map's painting on the way in and on the map, and the great gate itself.

use macroquad::prelude::*;

use crate::art::{self, alpha, Batch, centered_text, diamond, glow, picture, Art, GOLD};
use crate::dungeon::{Lights, View};
use crate::actors::{Stage, GATES};
use crate::game::Game;
use crate::map::lands::{REGIONS, WORLD};
use crate::map::painted::ARENA;
use crate::solid::{Fight, Solid};
use crate::site_scene::{burning_ring, soft, textured};
use crate::story::{Door, Place};

/// How wide the great gate stands, and the fountain.
const GATE: f32 = 268.0;
const OBLIVION: f32 = 316.0;
const FOUNTAIN: f32 = 250.0;

macro_rules! land {
    ($n:literal) => {
        [include_bytes!(concat!("../assets/maps/", $n, ".jpg")) as &[u8], include_bytes!(concat!("../assets/maps/", $n, "_floor.jpg"))]
    };
}
/// The lobby, then the maps of both worlds in their order: the painting, and what lies in its circle.
static LANDS: [[&[u8]; 2]; REGIONS as usize + 1] = [
    land!("companions_lobby"), land!("companions_world_map_01"), land!("companions_world_map_02"), land!("companions_world_map_03"),
    land!("companions_world_map_04"), land!("companions_world_map_05"),
    land!("northeast_world_map_01"), land!("northeast_world_map_02"), land!("northeast_world_map_03"), land!("northeast_world_map_04"), land!("northeast_world_map_05"),
];

/// What a map that is its painting is drawn from: the picture, its relief and what shines in it, and the outlines of
/// whatever stands before a walker.
struct Ground {
    sheet: Texture2D,
    size: Vec2,
    covers: Vec<Cover>,
}

/// Something in the painting that a walker can pass behind, as rows of spans in its dots.
struct Cover {
    from: Vec2,
    to: Vec2,
    foot: f32,
    spans: Vec<[f32; 3]>,
}

macro_rules! ground {
    ($n:literal) => {
        [
            include_bytes!(concat!("../assets/maps/", $n, ".ground.jpg")) as &[u8], include_bytes!(concat!("../assets/maps/", $n, ".map.jpg")),
            include_bytes!(concat!("../assets/maps/", $n, ".glow.jpg")), include_bytes!(concat!("../assets/maps/", $n, ".covers")),
        ]
    };
}
/// By the number of the land they are.
static GROUNDS: [(u8, [&[u8]; 4]); 1] = [(6, ground!("northeast_world_map_01"))];

impl Ground {
    fn load(land: u8) -> Option<Self> {
        let [color, relief, glow, covers] = GROUNDS.iter().find(|g| g.0 == land)?.1;
        let color = picture(color);
        let size = vec2(f32::from(color.width), f32::from(color.height));
        let mut words = covers.chunks_exact(2).map(|b| f32::from(u16::from_le_bytes([b[0], b[1]])));
        let mut next = || words.next().unwrap_or(0.0);
        let covers = (0..next() as usize).map(|_| {
            let (from, to) = (vec2(next(), next()), vec2(next(), next()));
            let (foot, n) = (next(), next() as usize);
            Cover { from, to, foot, spans: (0..n).map(|_| [next(), next(), next()]).collect() }
        }).collect();
        Some(Self { sheet: art::sheet([color, picture(relief), picture(glow)]), size, covers })
    }
}

/// Tells the floor's shader that this is a whole painting and not one slab of many.
const WHOLE: Vec4 = vec4(1.0, 0.0, 0.0, 1.0);

pub struct LandArt {
    pub land: u8,
    ground: Option<Ground>,
    painting: Texture2D,
    circle: Texture2D,
    fountain: Option<Texture2D>,
}

impl LandArt {
    pub fn load(land: u8) -> Self {
        let [whole, floor] = LANDS[usize::from(land) % LANDS.len()];
        let mut floor = picture(floor);
        let (w, h) = (floor.width as usize, floor.height as usize);
        for (i, p) in floor.bytes.chunks_exact_mut(4).enumerate() {
            let d = vec2((i % w) as f32 / w as f32, (i / w) as f32 / h as f32) * 2.0 - Vec2::ONE;
            p[3] = (((1.0 - d.length()) / 0.12).clamp(0.0, 1.0) * 240.0) as u8;
        }
        Self {
            land, ground: Ground::load(land), painting: soft(picture(whole)), circle: soft(floor),
            fountain: (land == 0).then(|| soft(picture(include_bytes!("../assets/maps/companions_lobby_statue.png")))),
        }
    }
}

/// The Companion's Gate and the Oblivion Gate: the solid ones, and their cut-outs for where solids cannot be drawn.
pub fn great_gates() -> [(Solid, Texture2D); 2] {
    let [a, b] = GATES.map(|g| Solid::new(g, Fight::Cast));
    [(a, soft(picture(include_bytes!("../assets/gates/companions_gate_cut.png")))), (b, soft(picture(include_bytes!("../assets/gates/northeast_portal_small.png"))))]
}

/// Lays a piece of a painted ground, its corners given in the world. `clear` is how solid it is.
fn lay(b: &mut Batch, eye: (&Art, &View, &Lights), ring: [Vec2; 4], all: Vec2, clear: f32) {
    let (art, view, lights) = eye;
    let (from, to) = (ring[0] / all, ring[2] / all);
    let mut uv = (from.x, from.y, to.x - from.x, to.y - from.y);
    let mut c = [alpha(WHITE, clear); 4];
    if !art.gpu.on() {
        // Without shaders the sheet's first two thirds are the picture, and every corner is lit here.
        uv = (uv.0 * 2.0 / 3.0, uv.1, uv.2 * 2.0 / 3.0, uv.3);
        c = ring.map(|p| lights.lit(alpha(WHITE, clear), p));
    }
    b.quad(ring.map(|p| view.screen(p)), c, uv, [WHOLE; 4]);
}

/// Draws a cut-out standing with its foot at `feet`.
fn upright(t: &Texture2D, feet: Vec2, w: f32, c: Color) -> Rect {
    let h = w * t.height() / t.width();
    let r = Rect::new(feet.x - w / 2.0, feet.y - h, w, h);
    textured(t, [vec2(r.x, r.y), vec2(r.x + w, r.y), vec2(r.x + w, r.y + h), vec2(r.x, r.y + h)], [c; 4], (0.0, 0.0, 1.0, 1.0));
    r
}

impl Game {
    /// What lies on the floor in the middle of the plaza, or in a map's circle.
    pub fn draw_land_floor(&self, art: &Art, view: &View, lights: &Lights) {
        let Some(a) = art.land.as_ref().filter(|a| self.map.land == Some(a.land)) else { return };
        if let Some(g) = &a.ground {
            self.draw_ground(g, (art, view, lights));
            if self.sealed {
                burning_ring(view, self.map.arena, crate::zones::theme(self.map.zone_at(self.map.arena)).flame);
            }
            return;
        }
        const N: usize = 8;
        let r = if a.land == 0 { 560.0 } else { ARENA * 0.82 };
        if view.sees(self.map.arena, r) {
            for k in 0..N * N {
                let (u, v, n) = ((k % N) as f32, (k / N) as f32, N as f32);
                let at = |x: f32, y: f32| self.map.arena + (vec2(x, y) / n * 2.0 - Vec2::ONE) * r;
                let w = [at(u, v), at(u + 1.0, v), at(u + 1.0, v + 1.0), at(u, v + 1.0)];
                let c = w.map(|p| lights.lit(WHITE, p));
                textured(&a.circle, w.map(|p| view.screen(p)), c, (u / n, v / n, 1.0 / n, 1.0 / n));
            }
        }
        if self.sealed {
            burning_ring(view, self.map.arena, crate::zones::theme(self.map.zone_at(self.map.arena)).flame);
        }
    }

    /// The painting itself, laid out under everyone.
    fn draw_ground(&self, g: &Ground, eye: (&Art, &View, &Lights)) {
        let view = eye.1;
        const TILE: f32 = 128.0;
        let all = self.map.painting_size();
        let mut b = Batch::new(art::Ink::Ground, Some(g.sheet.clone()));
        let cell = |v: f32| (v / TILE).floor() as i32;
        for y in cell(view.min.y.max(0.0))..=cell(view.max.y.min(all.y - 1.0)) {
            for x in cell(view.min.x.max(0.0))..=cell(view.max.x.min(all.x - 1.0)) {
                let from = vec2(x as f32, y as f32) * TILE;
                let to = (from + vec2(TILE, TILE)).min(all);
                let ring = [from, vec2(to.x, from.y), to, vec2(from.x, to.y)];
                lay(&mut b, eye, ring, all, 1.0);
            }
        }
        b.flush();
    }

    /// How many things in the painting a walker can pass behind, and where the foot of each is.
    pub fn covers<'a>(&'a self, art: &'a Art, view: &'a View) -> impl Iterator<Item = (usize, f32)> + 'a {
        let ground = art.land.as_ref().filter(|a| self.map.land == Some(a.land)).and_then(|a| a.ground.as_ref());
        ground.into_iter().flat_map(move |g| {
            let k = self.map.painting_size() / g.size;
            g.covers.iter().enumerate().filter(move |(_, c)| {
                let (from, to) = (c.from * k, c.to * k);
                to.x > view.min.x && from.x < view.max.x && to.y > view.min.y && from.y < view.max.y
            }).map(move |(i, c)| (i, c.foot * k.y))
        })
    }

    /// Draws one of them again, over whoever is behind it. It is seen through when that is the hero.
    pub fn draw_cover(&self, art: &Art, view: &View, lights: &Lights, i: usize) {
        let Some(g) = art.land.as_ref().and_then(|a| a.ground.as_ref()) else { return };
        let (all, c) = (self.map.painting_size(), &g.covers[i]);
        let k = all / g.size;
        let hero = self.player.pos;
        let clear = if hero.y < c.foot * k.y && hero.y > c.from.y * k.y - 20.0 && hero.x > c.from.x * k.x - 30.0 && hero.x < c.to.x * k.x + 30.0 { 0.45 } else { 1.0 };
        art::flush();
        let mut b = Batch::new(art::Ink::Ground, Some(g.sheet.clone()));
        for &[x0, x1, y] in &c.spans {
            let (from, to) = (vec2(x0, y) * k, vec2(x1, y + 2.0) * k);
            lay(&mut b, (art, view, lights), [from, vec2(to.x, from.y), to, vec2(from.x, to.y)], all, clear);
        }
        b.flush();
    }

    /// The fountain of the plaza, with light rising in it.
    pub fn draw_fountain(&self, art: &Art, view: &View, lights: &Lights, at: Vec2) {
        let Some(t) = art.land.as_ref().and_then(|a| a.fountain.as_ref()) else { return };
        let feet = view.screen(at) + vec2(0.0, 44.0);
        let w = FOUNTAIN * view.depth().size(feet.y);
        let hero = self.player.pos;
        let behind = hero.y < at.y - 10.0 && hero.y > at.y - 420.0 && (hero.x - at.x).abs() < FOUNTAIN * 0.45;
        let c = lights.lit(WHITE, at);
        let r = upright(t, feet, w, Color::new(c.r.max(0.86), c.g.max(0.86), c.b.max(0.86), if behind { 0.45 } else { 1.0 }));
        let beat = 0.85 + 0.15 * (view.time * 1.9).sin();
        let teal = Color::new(0.10, 0.62, 0.52, 0.34 * beat);
        glow(vec2(feet.x, r.y + r.h * 0.34), w * 0.42, r.h * 0.42, teal);
        glow(feet - vec2(0.0, 36.0), w * 0.8, w * 0.26, teal);
    }

    /// A great gate, wherever a portal of its name stands. Returns whether `door` has one.
    pub fn draw_great_gate(&self, stage: &mut Stage, art: &Art, lights: &Lights, door: Door, at: Vec2, feet: Vec2) -> bool {
        let (which, wide, light) = match door {
            Door::Companions => (0, GATE, Color::new(0.12, 0.72, 0.62, 1.0)),
            Door::Oblivion => (1, OBLIVION, Color::new(0.95, 0.36, 0.06, 1.0)),
            _ => return false,
        };
        let Some((solid, t)) = art.great_gates.as_ref().map(|g| &g[which]) else { return false };
        let w = wide * art::depth().size(feet.y);
        let c = lights.lit(WHITE, at);
        let behind = self.player.pos.y < at.y - 10.0 && self.player.pos.distance(at) < 320.0;
        let shut = !self.story.open(door) && !self.on_the_road();
        let dim = if shut { 0.55 } else { 1.0 };
        let tint = Color::new(c.r.max(0.80) * dim, c.g.max(0.80) * dim, c.b.max(0.80) * dim, if behind { 0.5 } else { 1.0 });
        // The models are as high as wide by these, banner and thorns included.
        let high = wide * [1.36, 1.20][which];
        let r = if stage.standing(solid, feet, high, tint) {
            let h = high * art::depth().size(feet.y);
            Rect::new(feet.x - w / 2.0, feet.y - h, w, h)
        } else {
            upright(t, feet + vec2(0.0, 16.0), w, tint)
        };
        if shut {
            // Its fire is out until it opens.
            glow(vec2(r.x + w * 0.50, r.y + r.h * 0.57), w * 0.36, r.h * 0.34, Color::new(0.35, 0.08, 0.02, 0.10));
            return true;
        }
        let beat = 0.8 + 0.2 * (self.time * 1.6).sin();
        glow(vec2(r.x + w * 0.52, r.y + r.h * 0.57), w * 0.42, r.h * 0.40, alpha(light, 0.26 * beat));
        glow(feet + vec2(0.0, 12.0), w * 0.55, w * 0.17, alpha(light, 0.32 * beat));
        true
    }

    /// The painting on the way in, while the floor comes up behind it.
    pub fn draw_land_intro(&self, art: &Art) {
        const STAYS: f32 = 2.2;
        const FADES: f32 = 0.7;
        let Some(a) = art.land.as_ref().filter(|a| self.map.land == Some(a.land)) else { return };
        let k = ((STAYS + FADES - self.quest.age) / FADES).min(1.0);
        if k <= 0.0 || self.returned || self.dead {
            return;
        }
        art::layer();
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, alpha(BLACK, k));
        let size = (sw / a.painting.width()).max(sh / a.painting.height()) * (1.0 + 0.025 * self.quest.age);
        let (w, h) = (a.painting.width() * size, a.painting.height() * size);
        let (l, t) = ((sw - w) / 2.0, (sh - h) / 2.0);
        textured(&a.painting, [vec2(l, t), vec2(l + w, t), vec2(l + w, t + h), vec2(l, t + h)], [Color::new(0.96, 0.96, 0.96, k); 4], (0.0, 0.0, 1.0, 1.0));
        let ink = Color::new(0.01, 0.0, 0.03, 0.82 * k);
        art::patch(art::SOLID, [vec2(0.0, sh * 0.58), vec2(sw, sh * 0.58), vec2(sw, sh * 0.80), vec2(0.0, sh * 0.80)], [alpha(ink, 0.0), alpha(ink, 0.0), ink, ink], 0.0, 0.0);
        draw_rectangle(0.0, sh * 0.80, sw, sh * 0.20 + 1.0, ink);
        centered_text(if a.land > WORLD { "THE OBLIVION GATE" } else if a.land == 0 { "THE GOLDEN GATE" } else { "THE COMPANION'S GATE" }, sw / 2.0, sh * 0.82, 26.0, alpha(WHITE, k));
        let name = if a.land == 0 { "THE LOBBY".to_owned() } else { format!("MAP {} OF {WORLD}", (a.land - 1) % WORLD + 1) };
        centered_text(&name, sw / 2.0, sh * 0.92, 50.0, alpha(GOLD, k));
    }

    /// The painting as the map of the land being walked, with the hero, the gates and the Guardian's circle.
    /// Returns whether there was one to show.
    pub fn draw_land_map(&self, art: &Art, sw: f32, sh: f32) -> bool {
        let Some(a) = art.land.as_ref().filter(|a| a.land > 0 && self.map.land == Some(a.land)) else { return false };
        let k = ((sw - 60.0) / a.painting.width()).min((sh - 116.0) / a.painting.height());
        let (w, h) = (a.painting.width() * k, a.painting.height() * k);
        let r = Rect::new((sw - w) / 2.0, 60.0 + (sh - 116.0 - h) / 2.0, w, h);
        textured(&a.painting, [vec2(r.x, r.y), vec2(r.x + w, r.y), vec2(r.x + w, r.y + h), vec2(r.x, r.y + h)], [WHITE; 4], (0.0, 0.0, 1.0, 1.0));
        draw_rectangle_lines(r.x, r.y, w, h, 3.0, crate::hud::BRONZE);
        let at = |p: Vec2| {
            let q = self.map.on_painting(p);
            vec2(r.x + q.x.clamp(0.01, 0.99) * w, r.y + q.y.clamp(0.01, 0.99) * h)
        };
        let mark = |p: Vec2, c: Color, name: &str| {
            let q = at(p);
            glow(q, 30.0, 30.0, alpha(c, 0.7));
            diamond(q.x, q.y, 11.0, BLACK);
            diamond(q.x, q.y, 8.0, c);
            centered_text(name, q.x, q.y + 27.0, 18.0, WHITE);
        };
        for e in self.enemies.iter().filter(|e| !e.boss && e.thief.is_none()) {
            let q = at(e.pos);
            draw_circle(q.x, q.y, 2.6, Color::new(1.0, 0.25, 0.2, 0.9));
        }
        for &(p, door) in &self.map.portals {
            mark(p, crate::realm_ui::gate_color(door), &match door {
                Door::Region(n) => format!("To map {}", n % WORLD + 1),
                Door::Oblivion | Door::Home => "To Lastlight".to_owned(),
                Door::Golden => "To the Golden Mask".to_owned(),
                _ => "To the lobby".to_owned(),
            });
        }
        mark(self.map.arena, Color::new(1.0, 0.25, 0.22, 1.0), "Guardian");
        for p in self.errand_marks() {
            mark(p, crate::gold::ARROW, "Golden");
        }
        let (me, f) = (at(self.player.pos), self.player.facing.normalize_or_zero());
        glow(me, 34.0, 34.0, Color::new(1.0, 1.0, 0.85, 0.9));
        draw_triangle(me + f * 15.0, me - f * 9.0 + f.perp() * 10.0, me - f * 9.0 - f.perp() * 10.0, WHITE);
        centered_text(&self.whereabouts(), sw / 2.0, 42.0, 34.0, GOLD);
        centered_text("Tap to close", sw / 2.0, sh - 18.0, 18.0, WHITE);
        true
    }

    /// Whether the hero walks one of the ten maps.
    pub fn on_the_road(&self) -> bool {
        matches!(self.place, Place::Rift(Door::Region(_)))
    }
}
