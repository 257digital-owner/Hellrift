//! What the painted places add to the picture: the circle on the arena floor, what lies
//! underfoot, the colossus, the closed circle, and the painting shown on the way in.

use macroquad::prelude::*;

use crate::art::{self, alpha, centered_text, glow, picture, Art, Batch, Ink, GOLD};
use crate::dungeon::{Lights, View, SQUASH};
use crate::game::Game;
use crate::map::painted::{ARENA, EAST, ENTRY, NORTH, WEST};
use crate::map::Ground;
use crate::sites::Site;

/// The floor circle and colossus of the place being walked.
pub struct SiteArt {
    pub site: Site,
    circle: Texture2D,
    statue: Texture2D,
    painting: Texture2D,
    /// What its patches of floor look like.
    ground: Option<Texture2D>,
    /// What stands along its walls.
    mark: Option<Texture2D>,
    /// The chapel's nail and its broken pews.
    extra: Option<[Texture2D; 2]>,
}

pub fn soft(image: Image) -> Texture2D {
    let t = Texture2D::from_rgba8(image.width, image.height, &image.bytes);
    t.set_filter(FilterMode::Linear);
    t
}

impl SiteArt {
    pub fn load(site: Site) -> Self {
        let [whole, floor, statue] = site.paintings();
        let mut floor = picture(floor);
        // Round, and fading into the stone at its rim.
        let (w, h) = (floor.width as usize, floor.height as usize);
        for (i, p) in floor.bytes.chunks_exact_mut(4).enumerate() {
            let d = vec2((i % w) as f32 / w as f32, (i / w) as f32 / h as f32) * 2.0 - Vec2::ONE;
            p[3] = (((1.0 - d.length()) / 0.16).clamp(0.0, 1.0) * 235.0) as u8;
        }
        Self { site, circle: soft(floor), statue: soft(picture(statue)), painting: soft(picture(whole)), ground: site.underfoot().map(|g| soft(picture(g))), mark: site.mark().map(|m| soft(picture(m.0))),
            extra: (site == Site::Chapel).then(|| [soft(picture(include_bytes!("../assets/maps/chapel_nail.png"))), soft(picture(include_bytes!("../assets/maps/chapel_pew.png")))]) }
    }
}

fn ring(at: Vec2, half: Vec2, thick: f32, c: Color) {
    let p = |k: usize| {
        let a = k as f32 / 20.0 * std::f32::consts::TAU;
        at + vec2(a.cos(), a.sin()) * half
    };
    for k in 0..20 {
        let (a, b) = (p(k), p(k + 1));
        draw_line(a.x, a.y, b.x, b.y, thick, c);
    }
}

pub fn textured(texture: &Texture2D, p: [Vec2; 4], c: [Color; 4], uv: (f32, f32, f32, f32)) {
    art::flush();
    let mut b = Batch::new(Ink::Plain, Some(texture.clone()));
    b.quad(p, c, uv, [Vec4::ZERO; 4]);
    b.flush();
}

/// The closed circle burns round its edge.
pub fn burning_ring(view: &View, mid: Vec2, c: Color) {
    for k in 0..84 {
        let a = k as f32 / 84.0 * std::f32::consts::TAU;
        let p = mid + vec2(a.cos(), a.sin()) * (ARENA - 10.0);
        if view.sees(p, 40.0) {
            let at = view.screen(p);
            let tall = 30.0 + 14.0 * (view.time * 5.0 + k as f32 * 1.7).sin();
            glow(at - vec2(0.0, tall * 0.5), 20.0, tall, alpha(c, 0.75));
        }
    }
}

impl Game {
    /// Lies on the floor, under everyone.
    pub fn draw_site_floor(&self, art: &Art, view: &View, lights: &Lights) {
        let Some(site) = self.map.site else { return };
        if let Some(a) = art.site.as_ref().filter(|a| a.site == site) {
            const N: usize = 6;
            let r = ARENA * 0.6;
            if view.sees(self.map.arena, r) {
                for k in 0..N * N {
                    let (u, v, n) = ((k % N) as f32, (k / N) as f32, N as f32);
                    let at = |x: f32, y: f32| self.map.arena + (vec2(x, y) / n * 2.0 - Vec2::ONE) * r;
                    let w = [at(u, v), at(u + 1.0, v), at(u + 1.0, v + 1.0), at(u, v + 1.0)];
                    let c = w.map(|p| lights.lit(Color::new(1.0, 1.0, 1.0, 1.0), p));
                    textured(&a.circle, w.map(|p| view.screen(p)), c, (u / n, v / n, 1.0 / n, 1.0 / n));
                }
            }
        }
        for (n, q) in self.map.patches.iter().enumerate() {
            if !view.sees(q.mid, q.half.x.max(q.half.y) + 40.0) {
                continue;
            }
            let seed = |k: u32| art::unit(art::hash(n as i32, k as i32), 3);
            if let Some(t) = art.site.as_ref().filter(|a| a.site == site).and_then(|a| a.ground.as_ref()) {
                // A little wider than what is felt, as its edge is ragged. In pieces, so the light falls right.
                const N: usize = 4;
                let half = q.half * 1.16;
                let (fx, fy) = (n % 2 == 1, n % 3 == 1);
                for k in 0..N * N {
                    let (u, v, m) = ((k % N) as f32, (k / N) as f32, N as f32);
                    let at = |x: f32, y: f32| q.mid + (vec2(x, y) / m * 2.0 - Vec2::ONE) * half;
                    let w = [at(u, v), at(u + 1.0, v), at(u + 1.0, v + 1.0), at(u, v + 1.0)];
                    let c = w.map(|p| lights.lit(WHITE, p));
                    let uv = |i: f32, flip: bool| if flip { (1.0 - i / m, -1.0 / m) } else { (i / m, 1.0 / m) };
                    let ((x, w1), (y, h1)) = (uv(u, fx), uv(v, fy));
                    textured(t, w.map(|p| view.screen(p)), c, (x, y, w1, h1));
                }
            }
            if q.ground == Ground::Shallows {
                art::layer();
                let at = view.screen(q.mid);
                let half = view.screen(q.mid + q.half) - at;
                for k in 0..6u32 {
                    let t = (view.time * 0.35 + seed(k)).fract();
                    let p = at + vec2(seed(k + 9) - 0.5, seed(k + 17) - 0.5) * half * 1.2;
                    ring(p, vec2(1.0, SQUASH) * (8.0 + 46.0 * t), 1.6, Color::new(0.50, 1.0, 0.95, 0.45 * (1.0 - t)));
                }
            }
        }
        if let Some([_, pew]) = art.site.as_ref().filter(|a| a.site == site).and_then(|a| a.extra.as_ref()) {
            for (n, room) in [ENTRY, WEST, EAST].into_iter().enumerate() {
                let mid = self.map.rooms[room].mid;
                for k in 0..8 {
                    // Two ragged rows, with the aisle left clear between them.
                    let seed = |j: u32| art::unit(art::hash((n * 8 + k) as i32, j as i32), 3);
                    let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                    let p = mid + vec2(side * (150.0 + seed(1) * 40.0), (k / 2) as f32 * 105.0 - 160.0 + seed(2) * 30.0);
                    if !view.sees(p, 140.0) {
                        continue;
                    }
                    let at = view.screen(p);
                    let w = 150.0 * view.depth().size(at.y);
                    let h = w * pew.height() / pew.width();
                    let c = lights.lit(WHITE, p);
                    let (u, across) = if side < 0.0 { (0.0, 1.0) } else { (1.0, -1.0) };
                    let (l, t) = (at.x - w / 2.0, at.y - h / 2.0);
                    textured(pew, [vec2(l, t), vec2(l + w, t), vec2(l + w, t + h), vec2(l, t + h)], [c; 4], (u, 0.0, across, 1.0));
                }
            }
        }
        if self.sealed {
            burning_ring(view, self.map.arena, crate::zones::theme(site.zone()).flame);
        }
    }

    /// The crystals or the portal at one of the place's marks.
    pub fn draw_mark(&self, art: &Art, view: &View, lights: &Lights, i: usize) {
        let Some((site, (_, wide, glows))) = self.map.site.and_then(|s| Some((s, s.mark()?))) else { return };
        let Some(t) = art.site.as_ref().filter(|a| a.site == site).and_then(|a| a.mark.as_ref()) else { return };
        let at = self.map.marks[i];
        let feet = view.screen(at);
        let w = wide * view.depth().size(feet.y);
        let h = w * t.height() / t.width();
        let beat = 0.86 + 0.14 * (view.time * 1.7 + i as f32 * 2.1).sin();
        let lit = lights.lit(WHITE, at);
        let c = Color::new(lit.r.max(0.85) * beat, lit.g.max(0.85) * beat, lit.b.max(0.85) * beat, 1.0);
        let (l, top) = (feet.x - w / 2.0, feet.y - h + 14.0);
        // Every other one is turned over, so that no two neighbours are alike.
        let (u, across) = if i.is_multiple_of(2) { (0.0, 1.0) } else { (1.0, -1.0) };
        textured(t, [vec2(l, top), vec2(l + w, top), vec2(l + w, top + h), vec2(l, top + h)], [c; 4], (u, 0.0, across, 1.0));
        glow(vec2(feet.x, top + h * 0.55), w * 0.55, h * 0.55, Color::new(glows.r * 0.5, glows.g * 0.5, glows.b * 0.5, 0.30 * beat));
    }

    /// The great statue of the north place, with its foot at `map.colossus`.
    pub fn draw_colossus(&self, art: &Art, view: &View, lights: &Lights) {
        if let (Some(0), Some(at)) = (self.map.land, self.map.colossus) {
            return self.draw_fountain(art, view, lights, at);
        }
        let (Some(site), Some(at)) = (self.map.site, self.map.colossus) else { return };
        let Some(a) = art.site.as_ref().filter(|a| a.site == site) else { return };
        let feet = view.screen(at);
        let w = site.colossus_width() * view.depth().size(feet.y);
        let h = w * a.statue.height() / a.statue.width();
        let hero = self.player.pos;
        let behind = hero.y < at.y - 20.0 && (hero.x - at.x).abs() < site.colossus_width() * 0.5;
        let mut c = lights.lit(WHITE, at);
        // Never lost in the dark: it is the landmark of the place.
        c = Color::new(c.r.max(0.72), c.g.max(0.72), c.b.max(0.72), if behind { 0.45 } else { 1.0 });
        let (l, t) = (feet.x - w / 2.0, feet.y - h + 24.0);
        textured(&a.statue, [vec2(l, t), vec2(l + w, t), vec2(l + w, t + h), vec2(l, t + h)], [c; 4], (0.0, 0.0, 1.0, 1.0));
        if let Some([nail, _]) = &a.extra {
            // The breathing nail, driven into the altar: it swells and sinks, and light beats in it.
            let breath = (view.time * 1.4).sin();
            let (nw, nh) = (w * 0.34 * (1.0 + 0.05 * breath), w * 0.34 * 2.1 * (1.0 + 0.025 * breath));
            let tip = vec2(feet.x, t + h * 0.74);
            glow(vec2(tip.x, tip.y - nh * 0.55), nw * 1.2, nh * 0.6, Color::new(0.75, 0.25, 1.0, 0.28 + 0.16 * breath));
            let (nl, nt) = (tip.x - nw / 2.0, tip.y - nh);
            textured(nail, [vec2(nl, nt), vec2(nl + nw, nt), vec2(nl + nw, tip.y), vec2(nl, tip.y)], [c; 4], (0.0, 0.0, 1.0, 1.0));
        }
        if site == Site::Forge {
            // Chains down to the pillars at its sides, and embers behind its visor.
            for side in [-1.0f32, 1.0] {
                let from = vec2(feet.x + side * w * 0.33, t + h * 0.52);
                let to = view.screen(at + vec2(side * 430.0, 110.0)) - vec2(0.0, 80.0);
                for k in 0..=26 {
                    let s = k as f32 / 26.0;
                    let p = from.lerp(to, s) + vec2(0.0, (s * std::f32::consts::PI).sin() * 55.0);
                    let (rx, ry) = if k % 2 == 0 { (9.0, 6.0) } else { (6.0, 9.0) };
                    ring(p, vec2(rx, ry), 4.0, Color::new(0.30, 0.22, 0.20, 1.0));
                }
                let eye = vec2(feet.x + side * w * 0.043 - w * 0.01, t + h * 0.125);
                let beat = 0.8 + 0.2 * (view.time * 2.2).sin();
                glow(eye, 22.0 * beat, 14.0 * beat, Color::new(1.0, 0.35, 0.05, 0.95));
                draw_circle(eye.x, eye.y, 3.0, Color::new(1.0, 0.85, 0.45, 1.0));
            }
        }
    }

    /// The name of one of the place's rooms, if it has one.
    pub fn place_name(&self, room: usize) -> Option<&'static str> {
        let site = self.map.site?;
        let [entry, west, east, north] = site.places();
        [(0, entry), (1, site.circle()), (2, west), (3, east), (NORTH, north)]
            .into_iter()
            .find(|p| p.0 == room)
            .map(|p| p.1)
    }

    /// The whole painting on the way in, with the number and name of the level, while the floor
    /// comes up behind it.
    pub fn draw_site_intro(&self, art: &Art) {
        const STAYS: f32 = 2.2;
        const FADES: f32 = 0.7;
        let Some(a) = art.site.as_ref().filter(|a| self.map.site == Some(a.site)) else { return };
        let k = ((STAYS + FADES - self.quest.age) / FADES).min(1.0);
        if k <= 0.0 || self.returned || self.dead {
            return;
        }
        art::layer();
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, alpha(BLACK, k));
        // It fills the screen, drawing slowly nearer.
        let size = (sw / a.painting.width()).max(sh / a.painting.height()) * (1.0 + 0.025 * self.quest.age);
        let (w, h) = (a.painting.width() * size, a.painting.height() * size);
        let (l, t) = ((sw - w) / 2.0, (sh - h) / 2.0);
        let c = Color::new(0.80, 0.80, 0.80, k);
        textured(&a.painting, [vec2(l, t), vec2(l + w, t), vec2(l + w, t + h), vec2(l, t + h)], [c; 4], (0.0, 0.0, 1.0, 1.0));
        let ink = Color::new(0.01, 0.0, 0.03, 0.86 * k);
        art::patch(art::SOLID, [vec2(0.0, sh * 0.52), vec2(sw, sh * 0.52), vec2(sw, sh * 0.74), vec2(0.0, sh * 0.74)], [alpha(ink, 0.0), alpha(ink, 0.0), ink, ink], 0.0, 0.0);
        draw_rectangle(0.0, sh * 0.74, sw, sh * 0.26 + 1.0, ink);
        // The painting has notes and a numbering of its own at its sides and in its upper corners,
        // which are not the game's.
        for (edge, solid, clear) in [(0.0, 0.13, 0.26), (1.0, 0.82, 0.69)] {
            let (ink, none) = (alpha(ink, k), alpha(ink, 0.0));
            art::patch(art::SOLID, [vec2(sw * edge, 0.0), vec2(sw * solid, 0.0), vec2(sw * solid, sh), vec2(sw * edge, sh)], [ink; 4], 0.0, 0.0);
            art::patch(art::SOLID, [vec2(sw * solid, 0.0), vec2(sw * clear, 0.0), vec2(sw * clear, sh), vec2(sw * solid, sh)], [ink, none, none, ink], 0.0, 0.0);
        }
        let (x, y) = (sw * 0.30, sh * 0.34);
        let (full, none) = (alpha(ink, 0.97 * k), alpha(ink, 0.0));
        for right in [false, true] {
            let at = |u: f32, v: f32| vec2(if right { sw - u * x * 0.8 } else { u * x }, v * y);
            art::patch(art::SOLID, [at(0.0, 0.0), at(0.72, 0.0), at(0.72, 0.72), at(0.0, 0.72)], [full; 4], 0.0, 0.0);
            art::patch(art::SOLID, [at(0.72, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.72, 0.72)], [full, none, none, full], 0.0, 0.0);
            art::patch(art::SOLID, [at(0.0, 0.72), at(0.72, 0.72), at(1.0, 1.0), at(0.0, 1.0)], [full, full, none, none], 0.0, 0.0);
        }
        centered_text(&format!("LEVEL {} OF {}", a.site.level() + 1, Site::ALL.len()), sw / 2.0, sh * 0.74, 28.0, alpha(WHITE, k));
        centered_text(&a.site.title().to_uppercase(), sw / 2.0, sh * 0.84, 50.0, alpha(GOLD, k));
        let won = self.sites_won.get(a.site.slot()).copied().unwrap_or(0);
        let under = if won > 0 { format!("{}    -    cleared {won} time{}", a.site.hazard(), if won == 1 { "" } else { "s" }) } else { a.site.hazard().to_owned() };
        centered_text(&under, sw / 2.0, sh * 0.92, 24.0, alpha(LIGHTGRAY, k));
    }
}
