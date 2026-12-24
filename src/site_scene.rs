//! What the painted places add to the picture: the circle on the arena floor, what lies
//! underfoot, the colossus, the closed circle, and the cards at the Painted Gate.

use macroquad::prelude::*;

use crate::art::{self, alpha, centered_text, glow, picture, Art, Batch, Ink, GOLD};
use crate::hud::BRONZE;
use crate::dungeon::{Lights, View, SQUASH};
use crate::game::Game;
use crate::map::painted::{ARENA, NORTH};
use crate::map::Ground;
use crate::sites::Site;

/// The floor circle and colossus of the place being walked.
pub struct SiteArt {
    pub site: Site,
    circle: Texture2D,
    statue: Texture2D,
    /// What its patches of floor look like.
    ground: Option<Texture2D>,
}

fn soft(image: Image) -> Texture2D {
    let t = Texture2D::from_rgba8(image.width, image.height, &image.bytes);
    t.set_filter(FilterMode::Linear);
    t
}

impl SiteArt {
    pub fn load(site: Site) -> Self {
        let [_, floor, statue] = site.paintings();
        let mut floor = picture(floor);
        // Round, and fading into the stone at its rim.
        let (w, h) = (floor.width as usize, floor.height as usize);
        for (i, p) in floor.bytes.chunks_exact_mut(4).enumerate() {
            let d = vec2((i % w) as f32 / w as f32, (i / w) as f32 / h as f32) * 2.0 - Vec2::ONE;
            p[3] = (((1.0 - d.length()) / 0.16).clamp(0.0, 1.0) * 235.0) as u8;
        }
        Self { site, circle: soft(floor), statue: soft(picture(statue)), ground: site.underfoot().map(|g| soft(picture(g))) }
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

/// The four paintings, small, for the gate's cards.
pub fn cards() -> [Texture2D; 4] {
    Site::ALL.map(|s| soft(picture(s.paintings()[0])))
}

fn textured(texture: &Texture2D, p: [Vec2; 4], c: [Color; 4], uv: (f32, f32, f32, f32)) {
    art::flush();
    let mut b = Batch::new(Ink::Plain, Some(texture.clone()));
    b.quad(p, c, uv, [Vec4::ZERO; 4]);
    b.flush();
}

/// Where the card of the `i`th place is drawn.
pub fn card_rect(i: usize, sw: f32, sh: f32) -> Rect {
    let h = ((sh - 190.0) / 2.0).min((sw - 90.0) / 2.0 * 9.0 / 16.0);
    let w = h * 16.0 / 9.0;
    let x = sw / 2.0 + if i.is_multiple_of(2) { -w - 14.0 } else { 14.0 };
    let y = 104.0 + if i < 2 { 0.0 } else { h + 44.0 };
    Rect::new(x, y, w, h)
}

pub fn close_rect(sw: f32) -> Rect {
    Rect::new(sw - 190.0, 22.0, 164.0, 56.0)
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
        // The closed circle burns round its edge.
        if self.sealed {
            let c = crate::zones::theme(site.zone()).flame;
            for k in 0..84 {
                let a = k as f32 / 84.0 * std::f32::consts::TAU;
                let p = self.map.arena + vec2(a.cos(), a.sin()) * (ARENA - 10.0);
                if view.sees(p, 40.0) {
                    let at = view.screen(p);
                    let tall = 30.0 + 14.0 * (view.time * 5.0 + k as f32 * 1.7).sin();
                    glow(at - vec2(0.0, tall * 0.5), 20.0, tall, alpha(c, 0.75));
                }
            }
        }
    }

    /// The great statue of the north place, with its foot at `map.colossus`.
    pub fn draw_colossus(&self, art: &Art, view: &View, lights: &Lights) {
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
        [(0, entry), (1, "The Guardian's Circle"), (2, west), (3, east), (NORTH, north)]
            .into_iter()
            .find(|p| p.0 == room)
            .map(|p| p.1)
    }

    pub fn draw_site_choice(&self, art: &Art) {
        let Some(age) = self.choosing_site else { return };
        art::layer();
        let (sw, sh) = (screen_width(), screen_height());
        let k = (age * 3.0).min(1.0);
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.0, 0.05, 0.86 * k));
        centered_text("THE PAINTED GATE", sw / 2.0, 62.0, 40.0, alpha(GOLD, k));
        for (i, site) in Site::ALL.into_iter().enumerate() {
            let r = card_rect(i, sw, sh);
            draw_rectangle(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, BRONZE);
            textured(&art.cards[i], [vec2(r.x, r.y), vec2(r.x + r.w, r.y), vec2(r.x + r.w, r.y + r.h), vec2(r.x, r.y + r.h)], [alpha(WHITE, k); 4], (0.0, 0.0, 1.0, 1.0));
            art::layer();
            centered_text(&format!("{}. {}", i + 1, site.title()), r.x + r.w / 2.0, r.y + r.h + 24.0, 20.0, alpha(WHITE, k));
            let won = self.sites_won[i];
            if won > 0 {
                let words = if won == 1 { "CLEARED".to_owned() } else { format!("CLEARED x{won}") };
                draw_rectangle(r.x, r.y, 24.0 + 11.0 * words.len() as f32, 30.0, Color::new(0.05, 0.03, 0.09, 0.85 * k));
                crate::art::shadow_text(&words, r.x + 10.0, r.y + 21.0, 18.0, alpha(GOLD, k));
            }
        }
        let r = close_rect(sw);
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.10, 0.07, 0.16, 0.95));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 4.0, BRONZE);
        centered_text("Not now", r.x + r.w / 2.0, r.y + 36.0, 24.0, WHITE);
    }

    /// A tap or a key while the gate's cards are up.
    pub fn site_input(&mut self, tap: Option<Vec2>) {
        let Some(age) = self.choosing_site else { return };
        if age < 0.5 {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4];
        let picked = (0..4).find(|&i| is_key_pressed(keys[i]) || tap.is_some_and(|at| card_rect(i, sw, sh).contains(at)));
        if let Some(i) = picked {
            self.choose_site(Site::ALL[i]);
        } else if is_key_pressed(KeyCode::Escape) || tap.is_some_and(|at| close_rect(sw).contains(at)) {
            self.choosing_site = None;
        }
    }

    pub fn choose_site(&mut self, site: Site) {
        self.choosing_site = None;
        self.diving = Some(crate::story::Door::Map(site));
        self.quest.depart = Some(crate::rift::LEAVE);
        self.sfx.push(crate::sound::Sfx::Gate);
    }
}
