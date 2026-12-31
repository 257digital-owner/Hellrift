//! The pictures of what lies behind the Golden Gate, the Companion's Gate and the Oblivion Gate: their paintings on
//! the way in and on the chart, and the great gates themselves.

use macroquad::prelude::*;

use crate::art::{self, alpha, centered_text, diamond, glow, picture, Art, GOLD};
use crate::dungeon::{Lights, View};
use crate::actors::{Stage, GATES};
use crate::game::Game;
use crate::map::lands::{called, number, title, EVERY, MAPS, SHARED, WORLD};
use crate::solid::{Fight, Solid};
use crate::site_scene::{burning_ring, soft, textured};
use crate::story::{Door, Place};

/// How wide the great gates stand.
const GATE: f32 = 268.0;
const OBLIVION: f32 = 316.0;

macro_rules! land {
    ($n:literal) => {
        include_bytes!(concat!("../assets/maps/", $n, ".jpg"))
    };
}
/// The lobby, then the maps of both worlds in their order, as they are shown on the way in and on the chart.
static LANDS: [&[u8]; EVERY as usize + 1] = [
    land!("companions_lobby"), land!("companions_world_map_01"), land!("companions_world_map_02"), land!("companions_world_map_03"),
    land!("companions_world_map_04"), land!("companions_world_map_05"),
    land!("northeast_world_map_01"), land!("northeast_world_map_02"), land!("northeast_world_map_03"), land!("northeast_world_map_04"), land!("northeast_world_map_05"),
    land!("oblivion_fortress"),
    land!("story_sand"), land!("story_storm"), land!("story_marrow"), land!("story_library"), land!("story_mine"),
    land!("story_isle"), land!("story_pines"), land!("story_saltwatch"), land!("story_drowned"),
];

pub struct LandArt {
    pub land: u8,
    painting: Texture2D,
}

impl LandArt {
    pub fn load(land: u8) -> Self {
        Self { land, painting: soft(picture(LANDS[usize::from(land) % LANDS.len()])) }
    }
}

/// The Companion's Gate and the Oblivion Gate: the solid ones, and their cut-outs for where solids cannot be drawn.
pub fn great_gates() -> [(Solid, Texture2D); 2] {
    let [a, b] = GATES.map(|g| Solid::new(g, Fight::Cast));
    [(a, soft(picture(include_bytes!("../assets/gates/companions_gate_cut.png")))), (b, soft(picture(include_bytes!("../assets/gates/northeast_portal_small.png"))))]
}

/// Draws a cut-out standing with its foot at `feet`.
fn upright(t: &Texture2D, feet: Vec2, w: f32, c: Color) -> Rect {
    let h = w * t.height() / t.width();
    let r = Rect::new(feet.x - w / 2.0, feet.y - h, w, h);
    textured(t, [vec2(r.x, r.y), vec2(r.x + w, r.y), vec2(r.x + w, r.y + h), vec2(r.x, r.y + h)], [c; 4], (0.0, 0.0, 1.0, 1.0));
    r
}

impl Game {
    /// What burns on the ground of a map while its Guardian is fought.
    pub fn draw_land_floor(&self, view: &View) {
        if self.sealed && self.map.land.is_some() {
            burning_ring(view, self.map.arena, crate::zones::theme(self.map.zone_at(self.map.arena)).flame);
        }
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
        let r = if stage.facing(solid, feet, high, tint) {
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
        glow(vec2(r.x + w * 0.50, r.y + r.h * 0.57), w * 0.42, r.h * 0.40, alpha(light, 0.26 * beat));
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
        centered_text(if a.land > SHARED { "BEYOND THE GATES" } else if a.land > MAPS { "THE TALE OF THE NAILS" } else if a.land > WORLD { "THE OBLIVION GATE" } else if a.land == 0 { "THE GOLDEN GATE" } else { "THE COMPANION'S GATE" }, sw / 2.0, sh * 0.82, 26.0, alpha(WHITE, k));
        let name = if a.land == 0 { "THE LOBBY".to_owned() } else if let Some(place) = self.errand_place() { place.to_uppercase() } else if let Some(title) = self.errand_title() { title } else { called(a.land - 1).to_uppercase() };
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
                Door::Region(n) => title(n).map_or_else(|| format!("To map {}", number(n).0), |t| format!("To {t}")),
                Door::Oblivion | Door::Home => "To Lastlight".to_owned(),
                Door::Golden => "To the Golden Mask".to_owned(),
                _ => "To the lobby".to_owned(),
            });
        }
        mark(self.map.arena, Color::new(1.0, 0.25, 0.22, 1.0), "Guardian");
        for p in self.errand_marks() {
            mark(p, crate::gold::ARROW, "Golden");
        }
        for q in self.peers() {
            mark(q.pos, Color::new(0.45, 0.95, 0.52, 1.0), &q.title());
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
