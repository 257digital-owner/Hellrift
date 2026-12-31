//! The map of the world: the whole Ashen Reach from anywhere, with where the hero is, how far the
//! painted levels and the tale have come, and the way back to town.

use macroquad::prelude::*;

use crate::art::{self, alpha, centered_text, diamond, glow, hash, mix, noise, rgb, scale, shadow_text, stamp, unit, Art, Batch, Ink, GOLD, RUNE};
use crate::art::{draw_line, draw_rectangle, draw_triangle};
use crate::bag::{button, DIM, EDGE, LIT};
use crate::game::Game;
use crate::hud::{panel, NIGHT};
use crate::map::{world::{region, slot_at, SIDE}, Map};
use crate::realm_ui::gate_color;
use crate::sites::Site;
use crate::story::{land, Door, Place};
use crate::zones::{theme, Zone};

/// What was tapped on the map.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touch {
    Town,
    Close,
    /// A waystone, by its number.
    Stone(usize),
}

/// Where everything on the screen goes: the land, the notes beside it and the two buttons.
struct Sheet {
    land: Rect,
    /// Screen pixels per unit of the world.
    k: f32,
    notes: Rect,
    town: Rect,
    close: Rect,
}

impl Sheet {
    fn new(size: Vec2, sw: f32, sh: f32) -> Self {
        let notes_wide = (sw * 0.36).clamp(330.0, 480.0);
        let room = vec2(sw - notes_wide - 72.0, sh - 104.0);
        let k = (room.x / size.x).min(room.y / size.y);
        let land = Rect::new(24.0 + (room.x - size.x * k) / 2.0, 64.0 + (room.y - size.y * k) / 2.0, size.x * k, size.y * k);
        let notes = Rect::new(sw - notes_wide - 24.0, 64.0, notes_wide, sh - 88.0);
        let (y, h, half) = (notes.y + notes.h - 68.0, 54.0, (notes.w - 42.0) / 2.0);
        Self {
            land, k, notes,
            town: Rect::new(notes.x + 14.0, y, half * 1.24, h),
            close: Rect::new(notes.x + 28.0 + half * 1.24, y, half * 0.76, h),
        }
    }
}

/// The ornate corners of the map sheet, one in each corner of the screen.
fn draw_corners(art: &Art, sw: f32, sh: f32) {
    let (cw, ch) = (124.0 * sw / 1344.0, 72.0 * sw / 1344.0);
    let mut b = Batch::new(Ink::Plain, Some(art.world_corner.clone()));
    let (x1, y1) = (sw, sh);
    // Each corner is the same picture turned: the far edges are mirrored, not stretched.
    let quads = [
        [vec2(0.0, 0.0), vec2(cw, 0.0), vec2(cw, ch), vec2(0.0, ch)],
        [vec2(x1, 0.0), vec2(x1 - cw, 0.0), vec2(x1 - cw, ch), vec2(x1, ch)],
        [vec2(x1, y1), vec2(x1 - cw, y1), vec2(x1 - cw, y1 - ch), vec2(x1, y1 - ch)],
        [vec2(0.0, y1), vec2(cw, y1), vec2(cw, y1 - ch), vec2(0.0, y1 - ch)],
    ];
    for q in quads {
        b.quad(q, [WHITE; 4], (0.0, 0.0, 1.0, 1.0), [Vec4::ZERO; 4]);
    }
    art::flush();
    b.flush();
}

impl Game {
    /// Walking the open land, rather than below ground.
    fn outdoors(&self) -> bool {
        self.place == Place::Reach
    }

    /// Unrolls the map. Away from the open land, the land is laid out again just to look at.
    pub fn open_world_map(&mut self) {
        self.far_land = (!self.outdoors()).then(|| {
            let mut map = Map::world(self.story.seed);
            map.recall(self.story.found);
            crate::realm::raise_town_gates(&mut map, &self.story);
            Box::new(map)
        });
        self.map_open = false;
        self.world_open = true;
    }

    pub fn close_world_map(&mut self) {
        self.world_open = false;
        self.far_land = None;
    }

    /// The Ashen Reach, whether the hero is out in it or not.
    pub fn reach_map(&self) -> &Map {
        self.far_land.as_deref().unwrap_or(&self.map)
    }

    pub fn world_touch(&self, at: Vec2, sw: f32, sh: f32) -> Option<Touch> {
        let map = self.reach_map();
        let s = Sheet::new(map.extent(), sw, sh);
        if s.town.contains(at) {
            return Some(Touch::Town);
        }
        if s.close.contains(at) {
            return Some(Touch::Close);
        }
        if !self.outdoors() {
            return None;
        }
        (0..map.stones.len())
            .filter(|&i| self.story.stone_woken(i))
            .find(|&i| (vec2(s.land.x, s.land.y) + map.stones[i] * s.k).distance(at) < 30.0)
            .map(Touch::Stone)
    }

    pub fn draw_world_map(&self, art: &Art, sw: f32, sh: f32) {
        art::layer();
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.020, 0.012, 0.042, 0.97));
        let map = self.reach_map();
        let s = Sheet::new(map.extent(), sw, sh);
        let r = s.land;
        panel(r.x - 10.0, r.y - 6.0, r.w + 20.0, r.h + 12.0, EDGE);
        let at = |p: Vec2| vec2(r.x, r.y) + p * s.k;
        let lands = [Zone::Crypt, Zone::Forge, Zone::Grotto, Zone::Shrine];
        if let Some((_, picture)) = &art.world {
            art::flush();
            let mut b = Batch::new(Ink::Plain, Some(picture.clone()));
            let corners = [vec2(r.x, r.y), vec2(r.x + r.w, r.y), vec2(r.x + r.w, r.y + r.h), vec2(r.x, r.y + r.h)];
            b.quad(corners, [WHITE; 4], (0.0, 0.0, 1.0, 1.0), [Vec4::ZERO; 4]);
            b.flush();
        }
        draw_growth(map, self.story.found, &at, s.k);
        self.mark_places(map, &at);
        for zone in lands {
            if let Some(t) = map.thrones.iter().find(|t| t.1 == zone) {
                let q = at(t.0.lerp(map.start, 0.25));
                centered_text(land(zone), q.x, q.y, 23.0, mix(theme(zone).mote, WHITE, 0.55));
            }
        }
        let town = at(map.start);
        centered_text(land(Zone::Hall), town.x, town.y + 48.0, 20.0, GOLD);

        // The hero, while they walk this land. Behind a gate they are nowhere on it.
        if self.outdoors() {
            let me = at(self.player.pos);
            let beat = (self.time * 2.2).sin() * 0.5 + 0.5;
            glow(me, 30.0 + 12.0 * beat, 30.0 + 12.0 * beat, Color::new(1.0, 1.0, 0.80, 0.75));
            stamp(RUNE, me, vec2(20.0 + 5.0 * beat, 20.0 + 5.0 * beat), self.time * 0.4, alpha(GOLD, 0.8), 1.0, 0.0);
            let f = self.player.facing.normalize_or_zero();
            draw_triangle(me + f * 13.0, me - f * 8.0 + f.perp() * 8.5, me - f * 8.0 - f.perp() * 8.5, WHITE);
            centered_text("YOU", me.x, me.y - 20.0, 17.0, WHITE);
        }

        centered_text("THE ASHEN REACH", sw / 2.0, 42.0, 36.0, GOLD);
        self.draw_notes(&s);
        draw_corners(art, sw, sh);
    }

    /// Gates, waystones, the captain, the task, and anything hunting the hero.
    fn mark_places(&self, map: &Map, at: &dyn Fn(Vec2) -> Vec2) {
        let mark = |p: Vec2, size: f32, c: Color| {
            let q = at(p);
            diamond(q.x, q.y, size + 2.2, NIGHT);
            diamond(q.x, q.y, size, c);
        };
        if self.outdoors() {
            for (p, size, c, big) in self.chart_marks() {
                if big {
                    mark(p, size * 1.6, c);
                } else {
                    let q = at(p);
                    art::draw_circle(q.x, q.y, size, c);
                }
            }
        }
        for &(p, door) in map.portals.iter().filter(|g| g.1 != Door::Shadow || self.story.side == crate::story::OCCULTI) {
            let c = gate_color(door);
            mark(p, 7.0, if self.story.open(door) { c } else { scale(c, 0.45) });
        }
        for (i, &p) in map.stones.iter().enumerate() {
            mark(p, 6.5, if self.story.stone_woken(i) { SKYBLUE } else { Color::new(0.42, 0.40, 0.48, 1.0) });
        }
    }

    /// The panel beside the land.
    fn draw_notes(&self, s: &Sheet) {
        let n = s.notes;
        panel(n.x, n.y, n.w, n.h, EDGE);
        let (x, wide) = (n.x + 18.0, n.w - 36.0);
        let mut y = n.y + 30.0;
        shadow_text("YOU ARE IN", x, y, 16.0, DIM);
        y += 25.0;
        shadow_text(&self.whereabouts(), x, y, fitting(&self.whereabouts(), 24.0, wide), GOLD);
        y += 32.0;
        shadow_text("PAINTED LEVELS", x, y, 16.0, DIM);
        let total = format!("{} OF {} CLEARED", self.sites_won.iter().filter(|&&w| w > 0).count(), Site::ALL.len());
        shadow_text(&total, x + wide - crate::art::text_width(&total, 16.0), y, 16.0, DIM);
        // As many as can be read, about the one the hero is at or has come to.
        let room = s.town.y - 150.0 - y;
        let rows = ((room / 23.0) as usize).clamp(3, Site::ALL.len());
        let step = (room / rows as f32).min(33.0);
        let at = Site::ALL.iter().position(|&site| self.place == Place::Rift(Door::Map(site))).unwrap_or(self.painted);
        let first = at.saturating_sub(rows / 2).min(Site::ALL.len() - rows);
        for (i, &site) in Site::ALL.iter().enumerate().skip(first).take(rows) {
            y += step;
            let won = self.sites_won.get(site.slot()).is_some_and(|&w| w > 0);
            let here = self.place == Place::Rift(Door::Map(site));
            let next = i == self.painted && !here;
            let c = if here { WHITE } else if next { LIT } else if won { Color::new(0.62, 0.90, 0.62, 1.0) } else { DIM };
            diamond(x + 7.0, y - 6.0, 6.0, c);
            let state = if here { "here" } else if next { "next" } else if won { "cleared" } else { "ahead" };
            let size = 20.0f32.min(step - 4.0);
            let w = crate::art::text_width(state, size);
            let title = format!("{}  {}", i + 1, site.title());
            shadow_text(&title, x + 22.0, y, fitting(&title, size, wide - w - 34.0), c);
            shadow_text(state, x + wide - w, y, size, c);
        }
        y += 28.0;
        shadow_text(&format!("The Deep Gate: Rift {}", self.depth), x, y, 18.0, WHITE);
        let seals = format!("Seals {} of 4   Nails {} of 8", self.story.seals(), self.shards());
        let w = crate::art::text_width(&seals, 18.0);
        shadow_text(&seals, x + wide - w, y, 18.0, WHITE);
        y += 27.0;
        let task = self.chapter_line();
        shadow_text(&task, x, y, 18.0, Color::new(1.0, 0.92, 0.30, 1.0));

        // What the marks are.
        let stone = if self.outdoors() { "Waystone: tap to travel" } else { "Waystone" };
        let mut marks = vec![(SKYBLUE, stone), (gate_color(Door::Deep), "Deep Gate"), (gate_color(Door::Furnace), "Furnace Gate")];
        // Only the gates that stand are spoken of.
        for (door, name) in [(Door::Pilgrim, "The Pilgrim's Gate"), (Door::Maps, "The Oathkeepers Gate"), (Door::Shadow, "The Hidden Gate"), (Door::Golden, "The Golden Gate"), (Door::Companions, "The Companion's Gate"), (Door::Oblivion, "The Oblivion Gate"), (Door::Between, "The Inter-Dimensional Gate")] {
            if self.reach_map().portals.iter().any(|p| p.1 == door) {
                marks.push((gate_color(door), name));
            }
        }
        let mut y = s.town.y - 62.0;
        let mut at = x;
        for (c, text) in marks {
            let w = crate::art::text_width(text, 16.0);
            if at + 12.0 + w > x + wide {
                (at, y) = (x, y + 20.0);
            }
            diamond(at + 5.0, y - 5.0, 5.5, c);
            shadow_text(text, at + 15.0, y, 16.0, LIGHTGRAY);
            at += 30.0 + w;
        }
        if !self.in_town() {
            shadow_text("Returning takes 2 seconds of standing still", x, s.town.y - 12.0, 15.0, DIM);
        }
        button(s.town, "RETURN TO TOWN", true);
        button(s.close, "CLOSE", true);
    }
}

/// World units covered by one pixel of the painted map.
const GRAIN: f32 = 15.0;
const SEA: Color = rgb(0.040, 0.062, 0.120);

/// The colour of a land as a painter of maps would have it.
fn wash(zone: Zone) -> Color {
    match zone {
        Zone::Hall => rgb(0.36, 0.29, 0.44),
        Zone::Crypt => rgb(0.16, 0.36, 0.37),
        Zone::Forge => rgb(0.45, 0.25, 0.12),
        Zone::Grotto => rgb(0.22, 0.35, 0.15),
        Zone::Shrine | Zone::Frost | Zone::Crater | Zone::Throne | Zone::Bone | Zone::Coast | Zone::Glass | Zone::Sky | Zone::Heath | Zone::Mire | Zone::Chalk | Zone::Cinder | Zone::Sand | Zone::Storm | Zone::Marrow | Zone::Library | Zone::Mine | Zone::Isle => rgb(0.42, 0.15, 0.17),
    }
}

/// The lie of the land, 0 to 1: broad hills with smaller ones on them.
fn hill(p: Vec2) -> f32 {
    let p = p / 620.0;
    noise(p.x, p.y) * 0.55 + noise(p.x * 2.3 + 9.0, p.y * 2.3) * 0.28 + noise(p.x * 5.1, p.y * 5.1 + 4.0) * 0.17
}

/// How far out to sea a point is: below 0 is land. The coast bends round every place there is.
fn shore(map: &Map, p: Vec2) -> f32 {
    let q = ((p / map.extent()) * 2.0 - vec2(1.0, 1.0)).abs();
    let square = (q.x.powi(8) + q.y.powi(8)).powf(0.125);
    let ragged = (noise(p.x / 430.0, p.y / 430.0) - 0.5) * 0.15 + (noise(p.x / 150.0, p.y / 150.0) - 0.5) * 0.05;
    (square + ragged - 0.95).min((-map.wall(p) - 150.0) / 2000.0)
}

/// The place whose ground this is, by row and column.
fn slot_of(p: Vec2) -> (i32, i32) {
    let q = slot_at(p);
    ((q.x.floor() as i32).clamp(0, SIDE - 1), (q.y.floor() as i32).clamp(0, SIDE - 1))
}

/// Paints the whole world: sea, coast, the four lands in their own colours with hills in slanting
/// light, and the halls and ways between them. What nobody has walked yet lies in shadow.
pub fn paint(map: &Map, found: u64) -> Image {
    let size = (map.extent() / GRAIN).ceil();
    let (w, h) = (size.x as usize, size.y as usize);
    let mut bytes = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let p = (vec2(x as f32, y as f32) + vec2(0.5, 0.5)) * GRAIN;
            let mut c = shade(map, found, p);
            // Land not yet won is out of focus: it is averaged over a wider patch, and comes clear
            // once the level beside it is cleared.
            if shore(map, p) <= 0.0 && !known_slot(found, slot_of(p)) {
                let (mut r, mut g, mut b) = (0.0f32, 0.0f32, 0.0f32);
                for (dx, dy) in SOFT {
                    let s = shade(map, found, p + vec2(dx, dy));
                    (r, g, b) = (r + s.r, g + s.g, b + s.b);
                }
                let n = SOFT.len() as f32;
                c = Color::new(r / n, g / n, b / n, 1.0);
            }
            // Darker towards the edges, like something kept rolled up for years.
            let q = ((vec2(x as f32, y as f32) / size) * 2.0 - vec2(1.0, 1.0)).abs();
            let c = scale(c, 1.0 - 0.45 * q.x.max(q.y).powi(6));
            bytes.extend([(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, 255]);
        }
    }
    Image { bytes, width: w as u16, height: h as u16 }
}

/// Spread of the blur on land not yet won, in world units.
const SOFT: [(f32, f32); 9] = [(-45.0, -45.0), (0.0, -45.0), (45.0, -45.0), (-45.0, 0.0), (0.0, 0.0), (45.0, 0.0), (-45.0, 45.0), (0.0, 45.0), (45.0, 45.0)];

/// Whether a region has been won, or is the town.
fn known_slot(found: u64, s: (i32, i32)) -> bool {
    region(s.0, s.1) == Zone::Hall || found & (1 << (s.1 * SIDE + s.0)) != 0
}

/// The colour of one point of the painted land, before the edges are darkened.
fn shade(map: &Map, found: u64, p: Vec2) -> Color {
    let known = |s: (i32, i32)| known_slot(found, s);
        let out = shore(map, p);
    let c = if out > 0.0 {
            // Shallows by the coast, and slow swells further out.
            let swell = noise(p.x / 260.0, p.y / 60.0) * 0.35 + 0.80;
            mix(scale(SEA, swell), rgb(0.12, 0.24, 0.32), (1.0 - out / 0.045).clamp(0.0, 1.0) * 0.75)
        } else {
            // Borders wander, and one land runs into the next over a little way.
            let bend = vec2(noise(p.x / 300.0, p.y / 300.0) - 0.5, noise(p.x / 300.0 + 40.0, p.y / 300.0) - 0.5) * 520.0;
            let (mut tint, mut seen) = (Color::new(0.0, 0.0, 0.0, 1.0), 0.0);
            for (dx, dy) in [(-90.0, -90.0), (90.0, -90.0), (-90.0, 90.0), (90.0, 90.0)] {
                let s = slot_of(p + bend + vec2(dx, dy));
                let c = wash(region(s.0, s.1));
                (tint.r, tint.g, tint.b) = (tint.r + c.r * 0.25, tint.g + c.g * 0.25, tint.b + c.b * 0.25);
                seen += if known(s) { 0.25 } else { 0.0 };
            }
            let here = hill(p);
            let slope = (here - hill(p - vec2(70.0, 90.0))) * 3.2;
            let mut c = scale(tint, (0.52 + 0.30 * here + slope).clamp(0.22, 1.25));
            let d = map.wall(p);
            let seen = if d > -20.0 { f32::from(u8::from(known(slot_of(p)))) } else { seen };
            // Halls and ways, with a dark bank round them.
            let floor = ((d + 8.0) / 16.0).clamp(0.0, 1.0);
            let bank = (1.0 - (d + 26.0).abs() / 26.0).clamp(0.0, 1.0);
            let trod = if map.depth(p) > 0.0 { scale(theme(map.zone_at(p)).pool, 0.8) } else { mix(tint, rgb(0.86, 0.74, 0.54), 0.52) };
            c = mix(scale(c, 1.0 - 0.6 * bank), trod, floor * (0.30 + 0.62 * seen));
            let grey = c.r * 0.3 + c.g * 0.5 + c.b * 0.2;
            c = mix(scale(mix(c, rgb(grey, grey, grey), 0.35), 0.62), c, seen);
            // The coast itself.
            mix(c, rgb(0.80, 0.70, 0.50), (1.0 + out / 0.007).clamp(0.0, 1.0) * 0.55)
        };
    c
}

/// Small drawings on the open ground: peaks in the Cinderlands, trees in the Rotwood, reeds in the
/// March and standing stones on the Moor.
fn draw_growth(map: &Map, found: u64, at: &dyn Fn(Vec2) -> Vec2, k: f32) {
    let size = map.extent();
    const ACROSS: i32 = 26;
    let step = size.x / ACROSS as f32;
    for y in 0..(size.y / step) as i32 {
        for x in 0..ACROSS {
            let h = hash(x + 71, y + 13);
            let p = (vec2(x as f32, y as f32) + vec2(0.2 + 0.6 * unit(h, 1), 0.3 + 0.6 * unit(h, 2))) * step;
            if map.wall(p) > -120.0 || shore(map, p) > -0.02 {
                continue;
            }
            let s = slot_of(p);
            let zone = region(s.0, s.1);
            let shown = if found & (1 << (s.1 * SIDE + s.0)) != 0 { 0.85 } else { 0.40 };
            let (q, r) = (at(p), (95.0 + 55.0 * unit(h, 3)) * k);
            let dark = Color::new(0.03, 0.02, 0.05, 0.55 * shown);
            let c = alpha(scale(wash(zone), 1.7), shown);
            match zone {
                Zone::Forge => {
                    draw_triangle(q + vec2(-r, r * 0.6), q + vec2(0.0, -r), q + vec2(r, r * 0.6), dark);
                    draw_triangle(q + vec2(-r * 0.9, r * 0.5), q + vec2(0.0, -r), q + vec2(r * 0.1, r * 0.5), c);
                }
                Zone::Grotto => {
                    draw_line(q.x, q.y, q.x, q.y + r * 0.9, 2.0, dark);
                    draw_triangle(q + vec2(-r * 0.55, r * 0.45), q + vec2(0.0, -r), q + vec2(r * 0.55, r * 0.45), dark);
                    draw_triangle(q + vec2(-r * 0.5, r * 0.4), q + vec2(0.0, -r), q + vec2(r * 0.05, r * 0.4), c);
                }
                Zone::Shrine | Zone::Frost => {
                    draw_rectangle(q.x - r * 0.28, q.y - r * 0.7, r * 0.56, r * 1.2, dark);
                    draw_rectangle(q.x - r * 0.28, q.y - r * 0.7, r * 0.26, r * 1.1, c);
                }
                Zone::Crypt => {
                    for i in -1..=1 {
                        let x = i as f32 * r * 0.4;
                        draw_line(q.x + x, q.y + r * 0.5, q.x + x * 1.6, q.y - r * (0.7 - 0.2 * x.abs() / r), 1.6, c);
                    }
                }
                // The last levels lie below, and the town has no wild ground.
                Zone::Hall | Zone::Crater | Zone::Throne | Zone::Bone | Zone::Coast | Zone::Glass | Zone::Sky | Zone::Heath | Zone::Mire | Zone::Chalk | Zone::Cinder | Zone::Sand | Zone::Storm | Zone::Marrow | Zone::Library | Zone::Mine | Zone::Isle => {}
            }
        }
    }
}

/// The largest size up to `size` at which `text` is no wider than `wide`.
pub fn fitting(text: &str, size: f32, wide: f32) -> f32 {
    let w = crate::art::text_width(text, size);
    if w > wide { (size * wide / w).floor() } else { size }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    #[test]
    fn the_map_opens_anywhere_and_its_button_leads_to_town() {
        let (sw, sh) = (1332.0, 600.0);
        let places: [fn(&mut Game); 4] =
            [|g| g.enter_rift(Door::Map(Site::Chapel)), |g| g.enter_rift(Door::Deep), |g| g.enter_rift(Door::Map(Site::Temple)), |_| {}];
        for (i, go) in places.into_iter().enumerate() {
            let mut g = Game::new(Class::Monk);
            let land = (g.map.portals.clone(), g.map.stones.clone());
            go(&mut g);
            g.floor_new = false;
            g.paused = true;
            g.open_world_map();
            assert_eq!((&g.reach_map().portals, &g.reach_map().stones), (&land.0, &land.1), "another land than the hero's own");
            let s = Sheet::new(g.reach_map().extent(), sw, sh);
            // Only a hero who walks this land is marked on it, and nothing lies over anything else.
            assert_eq!(g.outdoors(), i == 3);
            assert!(s.land.x + s.land.w < s.notes.x && s.land.y + s.land.h < sh);
            assert!(s.town.x + s.town.w < s.close.x && s.close.x + s.close.w < s.notes.x + s.notes.w);
            assert_eq!(g.world_touch(s.town.center(), sw, sh), Some(Touch::Town));
            assert_eq!(g.world_touch(s.close.center(), sw, sh), Some(Touch::Close));
            let stone = g.world_touch(vec2(s.land.x, s.land.y) + g.reach_map().stones[0] * s.k, sw, sh);
            assert_eq!(stone, (i == 3).then_some(Touch::Stone(0)));
            g.go_to_town();
            assert!(!g.world_open && !g.paused);
            for _ in 0..90 {
                g.tick_recall(false, 1.0 / 30.0);
            }
            assert!(g.in_town(), "place {i}: not back in town");
        }
    }
}
