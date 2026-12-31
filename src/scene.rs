//! Draws the world: the dungeon, everyone in it, and the effects over them.

use std::f32::consts::PI;

use macroquad::prelude::*;

use crate::online::stands_for_hero;
use crate::story::Door;
use crate::actors::{Foe, Scenery, Sitting, Stage};
use crate::adorn;
use crate::art::{GOLD, self, alpha, centered_text, decal, glow, hash, mix, patch, scale, stamp, unit, Art};
use crate::art::{EMBER, GLOW, RAYS, RING, RUNE, SHADE, SOLID, STAR, TARGET, WISP};
use crate::dungeon::{self, Lights, View, SQUASH};
use crate::enemy::{Affix, Enemy};
use crate::foes::Mood;
use crate::fx::streak;
use crate::game::{Game, foe_size, HERO_SIZE, TAU};
use crate::lock::FIGHT_FADES;
use crate::gpu;
use crate::loot::Rarity;
use crate::look::Part;
use crate::player::{class_def, Class};
use crate::gait::{idling, Manner, Pose};
use crate::realm_ui::gate_color;
use crate::rift::LEAVE;
use crate::skills::{skills, Kind, Minion};
use crate::sound::Scene;
use crate::zones::{self, Zone};

/// Something standing on the floor, to be drawn back to front.
#[derive(Clone, Copy)]
enum Figure {
    Hero,
    /// Another player's hero.
    Peer(usize),
    Foe(usize),
    Prop(usize),
    Minion(usize),
    Monument(usize),
    Gate,
    Arch(Vec2),
    Shrine(usize),
    Vault(usize),
    Folk(usize),
    Stone(usize),
    Altar(usize),
    Portal(usize),
    Colossus,
    Wonder(usize),
    /// A chest in a match.
    Treasure(usize),
    Mark(usize),
    /// Something of a painted ground that one can pass behind.
    /// A golden fire of a side quest.
    Fire(usize),
}

/// Whether a gate at `p` stands in front of a hero.
fn hides(p: Vec2, hero: Vec2) -> bool {
    (hero.x - p.x).abs() < 92.0 && hero.y < p.y - 10.0 && hero.y > p.y - 210.0
}

impl Game {
    /// Every light near the view: the hero's, the dungeon's, and whatever is glowing.
    fn lights<'a>(&'a self, view: &View) -> Lights<'a> {
        let mut lights = Lights::new(&self.map);
        let bright = |c: Color, k: f32| Color::new(c.r * k, c.g * k, c.b * k, 1.0);
        dungeon::light_scene(&self.map, view, &mut lights);
        if self.player.class == Class::Wizard && !self.dead {
            // The flame held in their hand lights the floor and whatever stands near.
            let beat = 1.0 + 0.10 * (self.time * 7.0).sin();
            lights.add(self.player.pos + self.player.facing * 24.0, Color::new(0.80 * beat, 0.42 * beat, 1.45 * beat, 1.0), 190.0);
        }
        for p in self.shots.iter().take(10) {
            lights.add(p.pos, Color::new(1.7, 0.70, 0.18, 1.0), 170.0);
        }
        for p in self.projectiles.iter().take(14) {
            lights.add(p.pos, bright(p.color, 1.3), 180.0);
        }
        for (pos, (color, radius)) in self.effects.iter().rev().filter_map(|f| f.light().map(|l| (f.pos, l))).take(10) {
            lights.add(pos, color, radius);
        }
        for b in self.blazes.iter().step_by(3).take(5) {
            lights.add(b.pos, Color::new(1.2, 0.5, 0.12, 1.0), 170.0);
        }
        let shiny = self.loot.iter().filter(|l| matches!(l.item.rarity, Rarity::Rare | Rarity::Legendary));
        for l in shiny.take(8) {
            lights.add(l.pos, bright(l.item.rarity.color(), 0.8), 160.0);
        }
        for e in self.enemies.iter().filter(|e| view.sees(e.pos, 300.0)) {
            if e.boss {
                // The keepers carry a light of their own, soft enough to leave them the colours they were painted in.
                match crate::rites::own_light(e.kind) {
                    Some(c) => lights.add(e.pos, scale(mix(WHITE, c, 0.45), 0.16), 330.0),
                    None => lights.add(e.pos, Color::new(1.4, 0.30, 1.15, 1.0), 330.0),
                }
            } else if e.thief.is_some() {
                lights.add(e.pos, Color::new(1.3, 1.0, 0.35, 1.0), 200.0);
            } else if let Some(a) = e.affixes.first() {
                lights.add(e.pos, bright(a.color(), 0.75), 190.0);
            }
        }
        for s in &self.quest.shrines {
            lights.lamp(s.pos, 90.0, bright(s.blessing.color(), if s.used.is_some() { 0.25 } else { 1.5 }), 330.0);
        }
        for v in &self.quest.vaults {
            lights.lamp(v.pos, 50.0, Color::new(1.3, 0.95, 0.35, 1.0), 260.0);
        }
        self.works.lights(&mut lights, self.player.color(), self.player.pos);
        // The Golden Mask's own light falls on everything around him.
        for (p, _) in self.map.folk.iter().zip(&self.map.who).filter(|(_, w)| **w == crate::story::Who::Mask) {
            lights.lamp(*p, 58.0, scale(Color::new(1.9, 1.32, 0.46, 1.0), (0.92 + 0.08 * (self.time * 1.7).sin()) * self.flare()), 380.0);
        }
        // And on the ground about the arrow, once it has got there.
        if let (Some(g), Some((way, _))) = (self.gift(), self.guide) {
            lights.add(g.from.lerp(self.player.pos + way * 96.0, g.far), scale(Color::new(1.7, 1.15, 0.36, 1.0), g.k), 270.0);
        }
        self.errand_lights(&mut lights);
        self.adorn_lights(&mut lights);
        if self.player.ult_timer > 0.0 {
            lights.add(self.player.pos, Color::new(1.7, 1.25, 0.40, 1.0), 380.0);
        }
        lights.choose(view);
        // The hero's own light always counts, whatever else is burning.
        let own = self.player.color();
        let c = mix(Color::new(1.0, 0.82, 0.62, 1.0), own, 0.22);
        lights.list.insert(0, gpu::Light { pos: self.player.pos, high: 70.0, color: bright(c, 0.72 - 0.12 * self.mirror.near), radius: 430.0, shadow: true });
        lights.list.truncate(gpu::LAMPS);
        lights
    }

    /// A tap in the field, if it means something to the lobby or a friend.
    pub fn touch_field(&mut self, tap: Option<Vec2>) -> bool {
        let view = View::tilted(self.cam + self.feel.offset(), self.time, 1.0 - self.mirror.near, self.eye.scale());
        let window = self.window(view.screen(self.player.seen_at()) + vec2(0.0, 18.0));
        self.touch_square(tap, |p| (view.screen(p) - vec2(window.x, window.y)) * screen_width() / window.w)
    }

    pub fn draw(&self, art: &mut Art) {
        if self.floor_new {
            // The floor is still being laid.
            clear_background(BLACK);
            self.draw_threshold();
            return;
        }
        // Close to the mirror the camera comes down to look at the hero squarely.
        let view = View::tilted(self.cam + self.feel.offset(), self.time, 1.0 - self.mirror.near, self.eye.scale());
        art::look(view.depth());
        let lights = self.lights(&view);
        self.draw_void();
        let feet = view.screen(self.player.seen_at()) + vec2(0.0, 18.0);
        let window = self.window(feet);
        let sitters = self.sitters(&view, screen_width() / window.w, art.gpu.on());
        art.cast.sit(&sitters);
        art.gpu.begin(&self.map, &view, &lights.list, |p| self.map.under_clouds(p, view.time, lights.ambient(p)), window);
        let art = &*art;
        self.draw_world(art, &view, &lights);
        let low = 1.0 - (self.player.hp / self.player.max_hp / 0.35).min(1.0);
        let pulse = 0.65 + 0.35 * (self.time * 5.0).sin();
        let leaving = self.quest.depart.map_or(0.0, |left| 1.0 - left / LEAVE);
        let arriving = (1.0 - (self.quest.age / 0.6).min(1.0)) * (1.0 - self.mirror.near);
        art.gpu.end(gpu::Mood {
            shade: self.map.mood(view.cam, |t| t.shade),
            hurt: (self.feel.hurt * 0.55).max(low * pulse * 0.85).min(1.0),
            drain: if self.dead { (self.fallen * 1.2).min(0.85) } else if self.feel.crawl > 0.0 { 0.45 } else { 0.0 },
            dark: leaving.max(arriving).clamp(0.0, 1.0),
            far: 1.0 - self.mirror.near,
            // Seen close up, everything that glows is larger, so it needs less help.
            glow: 1.0 - 0.62 * self.mirror.near,
            warm: self.map.mood(view.cam, |t| t.light),
            haze: self.map.mood(view.cam, |t| [t.mist.r, t.mist.g, t.mist.b]),
            rush: if self.player.roll > 0.0 && !self.still { self.player.roll_dir * vec2(0.008, 0.012) * (self.player.roll / crate::player::ROLL * 3.2).sin().clamp(0.0, 1.0) } else { Vec2::ZERO },
            hero: (feet - vec2(0.0, 46.0) - vec2(window.x, window.y)) / vec2(window.w, window.h),
        });
        let mirror = self.mirror_open();
        if !mirror && self.mirror.near < 0.02 {
            // Names and numbers sit on the figures, so they are seen through the same lens.
            set_camera(&gpu::Glass(window));
            self.draw_nameplates(&view, window);
            set_default_camera();
        }
        art::look(art::Depth::NONE);
        art::flat(true);
        if !mirror {
            self.draw_hud(art);
        }
        if !self.bag_open && self.talk.is_none() && !self.awaiting_match() {
            self.draw_square();
        }
        if self.in_match() && !self.bag_open && !self.dead {
            self.draw_voice();
        }
        if self.bag_open {
            self.draw_bag(art);
        } else if self.talk.is_some() {
            self.draw_talk(art);
        } else if self.awaiting_match() {
            self.draw_online();
            if self.square.open() {
                self.draw_square();
            }
        } else if self.shop.is_some() {
            self.draw_counter(art);
        } else if self.quest.choosing() {
            self.draw_offer();
        } else if self.evolving() {
            self.draw_powers();
        }
        art::flat(false);
    }

    fn draw_world(&self, art: &Art, view: &View, lights: &Lights) {
        let cast = &art.cast;
        dungeon::floor(art, &self.map, view, lights);
        dungeon::pools(art, &self.map, view, lights);
        self.draw_site_floor(art, view, lights);
        self.draw_land_floor(view);
        for d in &self.decals {
            d.draw(view, lights);
        }
        dungeon::circles(&self.map, view, self.quest.open.is_some(), 1.0 - 0.9 * self.mirror.near);
        self.draw_marks(view);
        self.draw_world_marks(view);
        for b in &self.blazes {
            if view.sees(b.pos, 90.0) {
                b.draw_floor(view);
            }
        }
        for f in &self.effects {
            f.draw_floor(view);
        }
        let color = self.player.color();
        self.works.draw_floor(view, color);
        let feet = view.screen(self.player.seen_at()) + vec2(0.0, 18.0);
        if self.mirror.near <= 0.0 {
            self.draw_adorn_floor(view, feet);
        }
        self.draw_strikes(view, true);
        for d in &self.dangers {
            d.draw(view);
        }
        dungeon::walls(art, &self.map, view, lights);
        dungeon::front_walls(art, &self.map, view, lights, self.player.pos.y, false);

        // Everything lying down, then everyone's shadow, then everyone.
        let mut stage = Stage::new(&art.gpu);
        for c in &self.corpses {
            c.draw(&mut stage, cast, view, lights);
        }
        stage.flush();
        for g in &self.gibs {
            g.draw(view, lights);
        }
        for &(p, _, age) in &self.dust {
            let k = age / 0.6;
            let s = view.screen(p) + vec2(0.0, 10.0 - k * 12.0);
            let c = lights.lit(Color::new(0.80, 0.74, 0.66, 0.40 * (1.0 - k)), p);
            stamp(art::smoke(p.x as u32), s, vec2(15.0, 12.0) * (0.6 + k), p.y, c, 0.0, 0.0);
        }
        for o in &self.loot {
            if view.sees(o.pos, 220.0) {
                o.draw(view);
            }
        }
        for o in &self.orbs {
            if view.sees(o.pos, 80.0) {
                o.draw(view);
            }
        }
        for f in self.fallen_stones.iter().filter(|f| view.sees(f.pos, 320.0)) {
            f.draw(view);
        }
        if self.mirror.near > 0.0 {
            self.draw_backdrop(feet);
            self.draw_adorn_floor(view, feet);
        }
        self.draw_figures(art, view, lights);
        dungeon::front_walls(art, &self.map, view, lights, self.player.pos.y, true);
        self.draw_friend(art, view, lights);
        self.draw_errand(view);
        self.draw_second_light();
        // The Golden Mask's light, pouring into the arrow he gave.
        if let (Some(g), Some((arrow, _))) = (self.gift(), self.arrow_at(view)) {
            let feet = view.screen(g.from) + vec2(0.0, 18.0);
            adorn::gift(view.depth().raise(feet, g.high), arrow, g.far, g.k, self.time);
            // The arrow itself lies on top of all that light, plain to read.
            if g.far >= 1.0 {
                self.draw_chevrons(view, 1.25);
            }
        }

        for (i, m) in self.map.monuments.iter().enumerate() {
            if view.sees(m.pos, 240.0) {
                m.shine(view, self.map.zone_at(m.pos), i as u32 * 7 + 3);
            }
        }
        for l in self.map.lamps.iter().filter(|l| l.flame > 0.0 && l.hook == l.pos && view.sees(l.pos, 200.0)) {
            dungeon::flame(view, view.above(l.pos, l.high - 12.0), self.map.zone_at(l.pos), l.salt, l.flame);
        }
        for b in &self.blazes {
            if view.sees(b.pos, 90.0) {
                b.draw_air(view);
            }
        }
        for c in &self.coins {
            if view.sees(c.pos, 60.0) {
                c.draw(view);
            }
        }
        for p in &self.projectiles {
            p.draw(self.player.class, view);
        }
        for s in &self.shots {
            s.draw(view);
        }
        for p in &self.particles {
            p.draw(view);
        }
        self.draw_strikes(view, false);
        self.works.draw_air(view, color, self.player.pos, self.player.class);
        if self.player.woozy > 0.0 {
            crate::blows::stars(view.screen(self.player.seen_at()), self.time, self.player.woozy.min(1.0));
        }
        for f in &self.effects {
            f.draw_air(view);
        }
        self.draw_through(art, view, lights);
        for d in self.dangers.iter().filter(|d| view.sees(d.pos, 420.0)) {
            d.draw_edge(view);
        }
        dungeon::atmosphere(&self.map, view);
    }

    /// What lies past the floor is never black: a haze in the zone's own colour, lighter far off and darker near.
    fn draw_void(&self) {
        let t = crate::zones::theme(self.map.zone_at(self.player.pos));
        let (w, h) = (screen_width(), screen_height());
        let far = Color::new(t.ambient[0] * 0.5, t.ambient[1] * 0.5, t.ambient[2] * 0.5, 1.0);
        let near = Color::new(t.shade[0] * 2.0 + 0.01, t.shade[1] * 2.0 + 0.01, t.shade[2] * 2.0 + 0.01, 1.0);
        art::patch(art::SOLID, [vec2(0.0, 0.0), vec2(w, 0.0), vec2(w, h), vec2(0.0, h)], [far, far, near, near], 0.0, 0.0);
    }

    /// In front of the mirror the world steps back into the dark, and a soft light stands behind the hero.
    fn draw_backdrop(&self, feet: Vec2) {
        let k = self.mirror.near;
        let (w, h) = (screen_width(), screen_height());
        let ink = Color::new(0.030, 0.016, 0.060, 0.80 * k);
        let quad = |from: f32, to: f32| [vec2(feet.x - w, from), vec2(feet.x + w, from), vec2(feet.x + w, to), vec2(feet.x - w, to)];
        let clear = Color::new(ink.r, ink.g, ink.b, 0.66 * k);
        art::patch(art::SOLID, quad(feet.y - h, feet.y - 90.0), [ink; 4], 0.0, 0.0);
        art::patch(art::SOLID, quad(feet.y - 90.0, feet.y), [ink, ink, clear, clear], 0.0, 0.0);
        art::patch(art::SOLID, quad(feet.y, feet.y + h), [clear; 4], 0.0, 0.0);
        let own = mix(self.player.color(), Color::new(0.72, 0.62, 1.0, 1.0), 0.55);
        glow(feet - vec2(0.0, 52.0), 92.0, 96.0, alpha(own, 0.26 * k));
        glow(feet, 84.0, 26.0, alpha(mix(own, WHITE, 0.5), 0.30 * k));
    }

    /// The hero again, faintly, over the spells and over a giant standing in the way: however
    /// bright or crowded the fight gets, the arms and weapon stay in sight.
    fn draw_through(&self, art: &Art, view: &View, lights: &Lights) {
        let player = &self.player;
        let near = self.effects.iter().filter(|f| f.pos.distance(player.pos) < 240.0).count();
        let hidden = self.enemies.iter().filter(|e| e.kind.height(foe_size(e.radius)) > 190.0).map(|e| self.hides_hero(e)).fold(0.0, f32::max);
        // Or behind the fountain of the lobby, which never turns to glass for it.
        let stone = self.map.wonders.iter().filter(|w| w.1 == crate::wonders::Wonder::Fountain).map(|&(at, _)| {
            let (him, feet) = (view.screen(player.pos), view.screen(at));
            let size = crate::art::depth().size(feet.y);
            crate::wonders::hidden((feet.y - him.y) / size, (him.x - feet.x) / size)
        }).fold(0.0, f32::max);
        let hidden = hidden.max(stone);
        if self.dead || player.roll > 0.0 || (near == 0 && hidden < 0.05) || self.mirror_open() {
            return;
        }
        let pose = self.hero_pose();
        let heave = if player.step == 2 { 13.0 } else { 7.0 };
        let lean = vec2(player.facing.x, player.facing.y * SQUASH) * ((pose.swing * PI).sin() * heave);
        let feet = view.screen(player.seen_at()) + vec2(0.0, 18.0 - player.lift()) + lean;
        let mut stage = Stage::new(&art.gpu);
        stage.hand = lights.lit(WHITE, player.pos);
        let fade = if near > 0 { (0.38 + 0.12 * near as f32).min(0.68) } else { 0.0 }.max(hidden * 0.72);
        // Dimmed a little, so that it reads against the glare.
        stage.hero_over(&art.cast, player.class, feet, HERO_SIZE, Color::new(0.80, 0.80, 0.80, fade), pose);
        stage.flush();
    }

    /// Rings on the floor: the click target, the monster being aimed at, ranks of the mighty.
    fn draw_marks(&self, view: &View) {
        if let Some(t) = self.player.move_target {
            let r = 17.0 + 3.0 * (self.time * 7.0).sin();
            decal(TARGET, view.screen(t), vec2(r, r) * 1.2, self.time * 2.0, alpha(GOLD, 0.9), 1.0, 0.4);
        }
        if !self.in_match() || self.guide.is_some() {
            self.draw_guide(view);
        }
        self.draw_ring(view);
        self.draw_aim(view);
        let alone = self.mirror_open();
        for (i, e) in self.enemies.iter().enumerate().filter(|(_, e)| !alone && view.sees(e.pos, 200.0)) {
            let feet = self.feet(view, e);
            stamp(SHADE, feet, vec2(e.radius * 1.35, e.radius * 0.62), 0.0, alpha(WHITE, 0.62), 0.0, 0.0);
            if e.locked {
                self.draw_lock_ring(feet, e.radius * 1.75);
            } else if self.mark == Some(i) {
                let r = e.radius * 1.75;
                let c = mix(self.player.color(), WHITE, 0.25);
                decal(TARGET, feet, vec2(r, r), self.time * 1.4, alpha(c, 0.85), 1.0, 0.5);
            }
            if e.boss {
                let c = alpha(crate::rites::own_light(e.kind).unwrap_or(Color::new(1.0, 0.24, 0.80, 1.0)), 0.75);
                decal(GLOW, feet, vec2(110.0, 110.0), 0.0, alpha(c, 0.45), 1.0, 0.0);
                decal(RUNE, feet, vec2(78.0, 78.0), self.time * 0.4, c, 1.0, 0.3);
            }
            for (k, a) in e.affixes.iter().enumerate() {
                let r = e.radius * (1.9 + 0.55 * k as f32);
                decal(RUNE, feet, vec2(r, r), self.time * if k == 0 { 0.8 } else { -0.6 }, alpha(a.color(), 0.75), 1.0, 0.3);
                decal(GLOW, feet, vec2(r, r) * 1.2, 0.0, alpha(a.color(), 0.30), 1.0, 0.0);
            }
        }
        // The shrine's light and the seal around a guarded chest.
        for s in &self.quest.shrines {
            let c = s.blessing.color();
            let k = s.used.map_or(1.0, |age| (1.0 - age).max(0.0)) * 0.7;
            decal(RUNE, view.screen(s.pos), vec2(112.0, 112.0), self.time * 0.25, alpha(c, k), 1.0, 0.3);
            decal(GLOW, view.screen(s.pos), vec2(150.0, 150.0), 0.0, alpha(c, k * 0.6), 1.0, 0.0);
        }
        for v in &self.quest.vaults {
            let (c, k) = match (v.open, v.waves) {
                (Some(age), _) => (GOLD, (1.0 - age * 0.5).max(0.25)),
                (None, None) => (GOLD, 0.65),
                _ => (Color::new(0.80, 0.25, 1.0, 1.0), 0.95),
            };
            decal(RUNE, view.screen(v.pos), vec2(118.0, 118.0), -self.time * 0.3, alpha(c, k), 1.0, 0.3);
        }
    }

    /// Where a skill being dragged from its button would go.
    fn draw_aim(&self, view: &View) {
        let Some((slot, a)) = self.thumbs.aim else { return };
        let from = self.player.pos;
        let to = self.aimed_at(slot, a);
        let ready = self.player.skill_cds[slot] <= 0.0;
        let c = if ready { mix(self.player.color(), WHITE, 0.25) } else { GRAY };
        let way = (to - from).normalize_or_zero();
        let lane = |a: Vec2, z: Vec2, wa: f32, wz: f32| {
            let (p, q) = (way.perp() * wa, way.perp() * wz);
            let corners = [a - p, z - q, z + q, a + p].map(|p| view.screen(p));
            patch(art::SOLID, corners, [alpha(c, 0.10), alpha(c, 0.42), alpha(c, 0.42), alpha(c, 0.10)], 0.6, 0.0);
            decal(TARGET, view.screen(z), vec2(34.0, 34.0), self.time * 2.0, alpha(c, 0.9), 1.0, 0.4);
        };
        match skills(self.player.class)[slot].kind {
            Kind::Dash { width, .. } => lane(from, self.map.trace(from, to, 18.0), width * 0.5, width * 0.5),
            Kind::Beam { length, .. } => lane(from, from + way * length, 16.0, 26.0),
            Kind::Fan { spread, .. } => lane(from, from + way * 430.0, 8.0, 430.0 * (spread * 0.5).tan()),
            Kind::Trap { radius, .. } => lane(from, from + way * 95.0, 30.0, radius * 0.6),
            Kind::Slam { radius } | Kind::Storm { radius, .. } => {
                let s = view.screen(to);
                decal(RUNE, s, vec2(radius, radius), self.time * 0.8, alpha(c, 0.85), 1.0, 0.3);
                decal(GLOW, s, vec2(radius, radius) * 1.2, 0.0, alpha(c, 0.45), 1.0, 0.0);
                decal(TARGET, view.screen(from), vec2(520.0, 520.0) * 1.22, 0.0, alpha(c, 0.18), 1.0, 0.0);
            }
            _ => {}
        }
    }

    pub fn feet(&self, view: &View, e: &Enemy) -> Vec2 {
        view.screen(e.pos) + vec2(0.0, e.radius * 0.65)
    }

    pub fn hero_pose(&self) -> Pose {
        // A painting is not turned about during a spinning blow: flipping between its front, side and
        // back several times a second read as a flicker. The rings of light carry the turn.
        self.hero_stance()
    }

    fn hero_stance(&self) -> Pose {
        if self.mirror_open() {
            let pose = self.mirror.pose(self.time);
            return Pose { blow: crate::blows::combo(self.player.class)[pose.step as usize % 3], ..pose };
        }
        let p = &self.player;
        let roll = (p.roll / 0.10).min((crate::player::ROLL - p.roll) / 0.05);
        let rush = p.rush.1 / crate::blows::RUSH;
        Pose {
            swing: if p.swing > 0.0 { (1.0 - p.swing / p.swing_len).max(0.01) } else { 0.0 },
            step: p.step,
            blow: p.blow,
            fallen: if self.dead { (self.fallen / 0.6).clamp(0.01, 1.0) } else { self.down_online().map_or(0.0, |t| (t / 0.6).clamp(0.01, 1.0)) },
            dash: if p.roll > 0.0 { roll.clamp(0.0, 1.0) } else { rush.clamp(0.0, 1.0) * 0.8 },
            tumble: if p.roll > 0.0 { (1.0 - p.roll / crate::player::ROLL).clamp(0.001, 1.0) } else { 0.0 },
            // Standing still between fights, they look about them.
            manner: idling(&[Manner::Look, Manner::Shift, Manner::Look, Manner::Raise], self.time, 7.0, p.class as u32),
            ..p.gait.pose(self.time)
        }
    }

    fn foe_pose(&self, e: &Enemy) -> Pose {
        /// How long a monster takes to draw back, in seconds.
        const COCK: f32 = 0.24;
        if !e.awake {
            // Asleep on their feet, swaying a little.
            let manner = idling(&[Manner::Look, Manner::Shift, Manner::Look], self.time * 0.8 + e.speed, 5.0, e.speed as u32);
            return Pose { manner, ..Pose::still(e.rest, self.time * 0.5 + e.speed) };
        }
        // An attack lasts 0.35 seconds from the moment it lands.
        let since = if e.boss { 1.8 } else { 0.85 } - e.attack_cd;
        let swing = match e.mood {
            // Weapon drawn back while winding up, then thrown forward.
            Mood::Wind(left) => 0.01 + 0.17 * crate::rig::ease(1.0 - left / 0.6),
            Mood::Rush { .. } => 0.55,
            Mood::Chase if e.attack_cd > 0.0 && since < 0.35 => (0.18 + 0.82 * since / 0.35).clamp(0.18, 1.0),
            // The arm goes back in time for the next blow, for the hero to see it coming.
            Mood::Chase if e.attack_cd > 0.0 && e.attack_cd < COCK && e.pos.distance(self.player.pos) < e.radius + 40.0 => 0.01 + 0.17 * crate::rig::ease(1.0 - e.attack_cd / COCK),
            Mood::Chase => 0.0,
        };
        // A Guardian's blows take turns, to match what they do.
        use crate::blows::Blow;
        let blow = if e.boss { [Blow::Smash, Blow::Thrust, Blow::Great, Blow::Spin][e.kind.attack(e.pattern) as usize % 4] } else { Blow::Cut };
        Pose { swing, blow, ..e.gait.pose(self.time + e.speed) }
    }

    /// Where the game is, for the music.
    pub fn scene_heard(&self) -> Scene {
        let zone = self.map.zone_at(self.player.pos);
        if self.dead {
            return Scene::Silence;
        }
        if self.enemies.iter().any(|e| e.boss && e.awake) {
            return Scene::Boss(zone);
        }
        if self.in_lobby() {
            return Scene::Lobby;
        }
        // One stray imp is not a battle; a pack or a brute is.
        let danger: f32 = self.enemies.iter().filter(|e| e.awake && e.pos.distance(self.player.pos) < 620.0).map(|e| if e.elite { 1.0 } else { 0.3 }).sum();
        if danger < 0.1 && self.map.open_world && zone == Zone::Hall {
            return Scene::Town;
        }
        Scene::Wilds { zone, heat: danger.min(1.0) }
    }

    /// Keeps the legs of every monster in step, and turns them to where they look.
    pub fn tick_gaits(&mut self, dt: f32) {
        let hero = self.player.pos;
        for e in self.enemies.iter_mut().filter(|e| e.awake) {
            let going = if e.stagger > 0.0 { Vec2::ZERO } else { e.vel };
            // Round a corner they look where they are going.
            let ahead = going.length() > 24.0 && (e.thief.is_some() || e.step.distance(hero) > 60.0);
            let look = if ahead { going } else { hero - e.pos };
            e.gait.tick(look, going, e.speed, e.kind.height(foe_size(e.radius)), false, dt);
            let hit = (e.flash / 0.11).clamp(0.0, 1.0) * if e.boss { 0.12 } else if e.elite { 0.4 } else { 1.0 };
            e.gait.reel = e.gait.reel.max(hit);
        }
    }

    /// Everyone who has to be posed before this frame is drawn. It has to agree with what is
    /// drawn afterwards: whoever is missing here is not seen.
    fn sitters(&self, view: &View, zoom: f32, solid: bool) -> Vec<Sitting> {
        let deep = |p: Vec2| view.depth().size(view.screen(p).y) * zoom;
        // Solid figures need no painter.
        if solid || self.mirror_open() {
            return Vec::new();
        }
        let mut all: Vec<Sitting> = self.enemies.iter().filter(|e| !stands_for_hero(e) && view.sees(e.pos, 260.0)).map(|e| (e.kind, self.foe_pose(e), foe_size(e.radius) * deep(e.pos))).collect();
        all.extend(self.corpses.iter().filter_map(|c| c.sitting(view)));
        all.extend(self.works.minions.iter().map(|m| (Foe::Skeleton, m.pose(self.time), Minion::SIZE * deep(m.pos))));
        all
    }

    /// Everyone and everything that stands, back to front.
    fn draw_figures(&self, art: &Art, view: &View, lights: &Lights) {
        let cast = &art.cast;
        let player = &self.player;
        let hero_feet = view.screen(player.seen_at()) + vec2(0.0, 18.0);
        let mut stage = Stage::new(&art.gpu);

        let seen = |p: Vec2, pad: f32| view.sees(p, pad);
        // A thin light under a shelf that will give, which is all that tells it from its neighbours.
        for d in self.map.secrets.iter().filter(|d| d.open == 0.0 && self.door_gives(d.which) && seen(d.shelf, 90.0)) {
            let at = view.screen(d.shelf) + vec2(0.0, 12.0);
            let k = 0.34 + 0.12 * (self.time * 2.2 + d.which as f32).sin() + 0.5 * (d.stood / 0.7).min(1.0);
            stage.flush();
            glow(at, 74.0, 20.0, alpha(Color::new(0.45, 0.95, 1.0, 1.0), k));
        }
        for m in self.map.monuments.iter().filter(|m| seen(m.pos, 220.0)) {
            m.shadow(&mut stage, cast, view, lights);
        }
        for p in self.props.iter().filter(|p| !p.broken && seen(p.pos, 90.0)) {
            p.shadow(&mut stage, cast, view, lights);
        }
        // Nobody else is in the mirror.
        let alone = self.mirror_open();
        for q in self.peers() {
            let feet = view.screen(q.pos) + vec2(0.0, 18.0);
            stage.hero_shadow(cast, q.class(), feet, HERO_SIZE, self.peer_pose(q), lights.away(q.pos));
        }
        for e in self.enemies.iter().filter(|e| !alone && !stands_for_hero(e) && seen(e.pos, 260.0)) {
            stage.monster_shadow(cast, e.kind, self.feet(view, e), foe_size(e.radius), self.foe_pose(e), lights.away(e.pos), 1.0);
        }
        stage.hero_shadow(cast, player.class, hero_feet, HERO_SIZE, self.hero_pose(), lights.away(player.pos));
        stage.flush();
        stamp(SHADE, hero_feet, vec2(27.0, 12.0), 0.0, alpha(WHITE, 0.62), 0.0, 0.0);
        self.draw_ultimate(hero_feet);

        let mut order: Vec<(f32, Figure)> = Vec::with_capacity(96);
        order.extend(self.peers().iter().enumerate().map(|(i, q)| (q.pos.y, Figure::Peer(i))));
        order.extend(self.enemies.iter().enumerate().filter(|(_, e)| !alone && !stands_for_hero(e) && seen(e.pos, 260.0)).map(|(i, e)| (e.pos.y, Figure::Foe(i))));
        order.extend(self.props.iter().enumerate().filter(|(_, p)| !p.broken && seen(p.pos, 90.0)).map(|(i, p)| (p.pos.y, Figure::Prop(i))));
        // Flat things go under anyone standing on them.
        order.extend(self.map.monuments.iter().enumerate().filter(|(_, m)| seen(m.pos, 240.0))
            .map(|(i, m)| (m.pos.y - if m.radius > 0.0 { 0.0 } else { 40.0 }, Figure::Monument(i))));
        order.extend(self.works.minions.iter().enumerate().map(|(i, m)| (m.pos.y, Figure::Minion(i))));
        order.extend(self.quest.shrines.iter().enumerate().filter(|(_, s)| seen(s.pos, 200.0)).map(|(i, s)| (s.pos.y, Figure::Shrine(i))));
        order.extend(self.quest.vaults.iter().enumerate().filter(|(_, v)| seen(v.pos, 200.0)).map(|(i, v)| (v.pos.y, Figure::Vault(i))));
        order.extend(self.chests().into_iter().enumerate().map(|(i, (p, _))| (p.y, Figure::Treasure(i))));
        for &p in self.map.arches.iter().filter(|p| seen(**p, 330.0)) {
            order.push((p.y, Figure::Arch(p)));
        }
        if !self.map.open_world && self.map.gate != Vec2::ZERO && seen(self.map.gate, 330.0) {
            order.push((self.map.gate.y, Figure::Gate));
        }
        order.extend(self.map.portals.iter().enumerate().filter(|(_, p)| seen(p.0, 330.0)).map(|(i, p)| (p.0.y, Figure::Portal(i))));
        order.extend(self.map.folk.iter().enumerate().filter(|(_, p)| !alone && seen(**p, 200.0)).map(|(i, p)| (p.y, Figure::Folk(i))));
        order.extend(self.map.stones.iter().enumerate().filter(|(_, p)| seen(**p, 250.0)).map(|(i, p)| (p.y, Figure::Stone(i))));
        order.extend(self.errand_fires().filter(|(_, p)| seen(*p, 200.0)).map(|(i, p)| (p.y, Figure::Fire(i))));
        order.extend(self.map.altars.iter().enumerate().filter(|(_, p)| seen(**p, 200.0)).map(|(i, p)| (p.y, Figure::Altar(i))));
        order.extend(self.map.wonders.iter().enumerate().filter(|(_, w)| seen(w.0, 620.0)).map(|(i, w)| (w.0.y, Figure::Wonder(i))));
        if let Some(at) = self.map.colossus.filter(|p| seen(*p, 700.0)) {
            order.push((at.y, Figure::Colossus));
        }
        order.extend(self.map.marks.iter().enumerate().filter(|(_, p)| seen(**p, 320.0)).map(|(i, p)| (p.y, Figure::Mark(i))));
        order.push((player.pos.y, Figure::Hero));
        order.sort_by(|a, b| a.0.total_cmp(&b.0));

        for (_, who) in order {
            match who {
                Figure::Prop(i) => {
                    let p = &self.props[i];
                    stage.hand = lights.lit(WHITE, p.pos);
                    p.draw(&mut stage, cast, view);
                }
                Figure::Monument(i) => {
                    let m = &self.map.monuments[i];
                    stage.hand = lights.lit(WHITE, m.pos);
                    m.draw(&mut stage, cast, view, self.map.zone_at(m.pos), player.pos);
                }
                Figure::Minion(i) => self.works.minions[i].draw(&mut stage, cast, view, lights, self.time),
                Figure::Arch(p) => {
                    stage.hand = lights.lit(WHITE, p);
                    let t = zones::theme(self.map.zone_at(p + vec2(0.0, 60.0))).stone;
                    let tint = mix(WHITE, t, 0.55);
                    // One standing in front of the hero is seen through, so that it never hides the fight.
                    let gap = p - player.pos;
                    let over = (gap.y / 20.0).min((300.0 - gap.y) / 60.0).min((190.0 - gap.x.abs()) / 50.0).clamp(0.0, 1.0);
                    stage.furniture(cast, Scenery::Archway, view.screen(p) + vec2(0.0, 8.0), 0.96, tint, 1.0 - 0.65 * over);
                }
                Figure::Gate => {
                    stage.hand = lights.lit(WHITE, self.map.gate);
                    let feet = view.screen(self.map.gate) + vec2(0.0, 14.0);
                    stage.flush();
                    let over = hides(self.map.gate, player.pos);
                    self.draw_doorway(&stage, feet, self.quest.open, Color::new(0.78, 0.42, 1.0, 1.0), over);
                    if !art.wonders.gate(&mut stage, lights, self.map.gate, feet, WHITE, over) {
                        stage.furniture(cast, Scenery::Gate, feet, 0.98, WHITE, 1.0);
                    }
                }
                Figure::Shrine(i) => {
                    let s = &self.quest.shrines[i];
                    stage.hand = lights.lit(WHITE, s.pos);
                    let c = mix(WHITE, s.blessing.color(), 0.45);
                    let feet = view.screen(s.pos) + vec2(0.0, 10.0);
                    stage.furniture(cast, Scenery::Shrine, feet, 1.15, if s.used.is_some() { scale(c, 0.45) } else { c }, 1.0);
                    if s.used.is_none() {
                        stage.flush();
                        let orb = art::depth().raise(feet, 77.0);
                        let beat = 1.0 + 0.10 * (self.time * 3.0).sin();
                        glow(orb, 80.0 * beat, 80.0 * beat, alpha(s.blessing.color(), 0.75));
                        stamp(STAR, orb, vec2(58.0, 58.0) * beat, self.time * 0.6, alpha(s.blessing.color(), 0.9), 1.0, 1.0);
                    }
                }
                Figure::Vault(i) => {
                    let v = &self.quest.vaults[i];
                    stage.hand = lights.lit(WHITE, v.pos);
                    let feet = view.screen(v.pos) + vec2(0.0, 12.0);
                    let c = if v.open.is_some() { Color::new(0.55, 0.50, 0.45, 1.0) } else { WHITE };
                    stage.furniture(cast, Scenery::Chest, feet, 1.55, c, 1.0);
                    if v.open.is_none() {
                        stage.flush();
                        let c = if v.waves.is_some() { Color::new(0.85, 0.30, 1.0, 1.0) } else { GOLD };
                        glow(feet - vec2(0.0, 34.0), 90.0, 66.0, alpha(c, 0.40 + 0.15 * (self.time * 2.6).sin()));
                    }
                }
                Figure::Treasure(i) => {
                    let (p, k) = self.chests()[i];
                    stage.hand = lights.lit(WHITE, p);
                    let feet = view.screen(p) + vec2(0.0, 12.0);
                    stage.furniture(cast, Scenery::Chest, feet, 1.35, WHITE, 1.0);
                    stage.flush();
                    glow(feet - vec2(0.0, 30.0), 84.0, 62.0, alpha(GOLD, 0.45 + 0.15 * (self.time * 3.0).sin()));
                    if k > 0.0 {
                        // How far the lid has got.
                        let at = art::depth().raise(feet, 84.0);
                        art::arc(at, 13.0, 18.0, 0.0, TAU, Color::new(0.03, 0.02, 0.05, 0.8));
                        art::arc(at, 13.5, 17.5, 0.0, TAU * k, GOLD);
                    }
                }
                Figure::Portal(i) => {
                    let (p, door) = self.map.portals[i];
                    stage.hand = lights.lit(WHITE, p);
                    let feet = view.screen(p) + vec2(0.0, 14.0);
                    stage.flush();
                    if self.draw_great_gate(&mut stage, art, lights, door, p, feet) {
                        continue;
                    }
                    let c = if door == Door::Between {
                        // It is of every colour, one after another.
                        let hue = |k: f32| 0.62 + 0.38 * (self.time * 0.9 + k * TAU / 3.0).sin();
                        Color::new(hue(0.0), hue(1.0), hue(2.0), 1.0)
                    } else {
                        gate_color(door)
                    };
                    // The Hidden Gate is dark stone until someone comes near, and then it wakes.
                    let near = if door == Door::Shadow { ((440.0 - self.player.pos.distance(p)) / 300.0).clamp(0.0, 1.0) } else { 1.0 };
                    self.draw_doorway(&stage, feet, (self.story.open(door) && near > 0.05).then_some(9.0), c, hides(p, player.pos));
                    if !art.wonders.gate(&mut stage, lights, p, feet, c, hides(p, player.pos)) {
                        stage.furniture(cast, Scenery::Gate, feet, 0.98, mix(WHITE, c, 0.22), 1.0);
                    }
                    if door == Door::Shadow && near > 0.0 {
                        stage.flush();
                        glow(feet - vec2(0.0, 80.0), 170.0, 150.0, alpha(Color::new(1.0, 0.10, 0.24, 1.0), near * (0.55 + 0.15 * (self.time * 3.0).sin())));
                    }
                }
                Figure::Mark(i) => {
                    stage.flush();
                    self.draw_mark(art, view, lights, i);
                }
                Figure::Wonder(i) => {
                    let (p, which) = self.map.wonders[i];
                    stage.flush();
                    art.wonders.draw(&mut stage, view, lights, p, which, player.pos);
                }
                Figure::Colossus => {
                    stage.flush();
                    self.draw_colossus(art, view, lights);
                }
                Figure::Folk(i) => self.draw_folk(&mut stage, art, view, lights, i),
                Figure::Stone(i) => self.draw_waystone(&mut stage, art, view, lights, i),
                Figure::Altar(i) => self.draw_altar(&mut stage, art, view, lights, i),
                Figure::Fire(i) => self.draw_fire(&mut stage, art, view, lights, i),
                Figure::Hero => self.draw_hero(&mut stage, art, view, lights, hero_feet),
                Figure::Peer(i) => self.draw_peer(&mut stage, art, view, lights, i),
                Figure::Foe(i) => self.draw_foe(&mut stage, art, view, lights, &self.enemies[i]),
            }
        }
        stage.flush();
    }

    /// How much of the hero someone standing in front of them covers, from 0 to 1.
    fn hides_hero(&self, e: &Enemy) -> f32 {
        let gap = e.pos - self.player.pos;
        let high = e.kind.height(foe_size(e.radius));
        ((high * 0.85 - gap.y) / 40.0).min(gap.y / 12.0).min((high * 0.32 + 34.0 - gap.x.abs()) / 24.0).clamp(0.0, 1.0)
    }

    fn draw_foe(&self, stage: &mut Stage, art: &Art, view: &View, lights: &Lights, e: &Enemy) {
        let pose = self.foe_pose(e);
        stage.hand = lights.lit(WHITE, e.pos);
        let mut tint = e.tint;
        if e.slow > 0.0 {
            tint = Color::new(tint.r * 0.55, tint.g * 0.92, 1.0, 1.0);
        }
        if !e.awake {
            tint = scale(tint, 0.72);
        }
        let lunge = pose.look * (pose.swing * PI).sin() * 9.0;
        let dazed = if e.boss && e.stagger > 0.0 { vec2((self.time * 26.0).sin() * 3.0, 0.0) } else { Vec2::ZERO };
        let feet = self.feet(view, e) + lunge + dazed - vec2(0.0, e.air * art::depth().size(view.screen(e.pos).y));
        // Big monsters flash less, or constant hits would bleach them.
        let flash = (e.flash * 8.0).min(if e.boss { 0.15 } else if e.elite { 0.24 } else { 0.62 });
        // A blow knocks them out of shape for a moment.
        let jolt = (e.flash / 0.11).clamp(0.0, 1.0) * if e.boss { 0.3 } else if e.elite { 0.6 } else { 1.0 };
        // Whatever stands in front of the hero thins out, so the fight stays in view.
        let over = self.hides_hero(e);
        tint.a = 1.0 - over * 0.45;
        stage.struck(&art.cast, e.kind, feet, foe_size(e.radius), tint, flash, jolt, pose);
        let middle = feet - vec2(0.0, e.kind.height(foe_size(e.radius)) * 0.45);
        if e.shield.0 > 0.0 {
            stage.flush();
            let k = e.shield.0 / e.shield.1;
            let c = Affix::Warded.color();
            let r = vec2(e.radius * 2.0, e.radius * 2.3);
            stamp(RING, middle, r, self.time * 0.7, alpha(c, 0.45 + 0.45 * k), 1.0, 0.4);
            stamp(GLOW, middle, r * 1.1, 0.0, alpha(c, 0.30 * k), 1.0, 0.0);
        }
        if e.thief.is_some() {
            stage.flush();
            glow(middle, 46.0, 46.0, Color::new(1.0, 0.82, 0.25, 0.55));
            for i in 0..4u32 {
                let k = (self.time * 1.3 + i as f32 * 0.25).fract();
                let x = (unit(hash(i as i32, (self.time * 1.3 + i as f32 * 0.25) as i32), 1) - 0.5) * 50.0;
                stamp(STAR, middle + vec2(x, 20.0 - 60.0 * k), vec2(14.0, 14.0) * (1.0 - k), 0.0, Color::new(1.0, 0.9, 0.5, 1.0), 1.0, 1.0);
            }
        }
    }

    /// What the eye follows in a blow: the path the weapon has just cut through the air,
    /// taken from where it is painted on each frame, or the flash of a shot leaving it.
    fn draw_blow(&self, art: &Art, stand: Vec2, size: f32, pose: Pose) {
        let player = &self.player;
        let color = player.trail_color();
        let at = |swing: f32| art.cast.marks(player.class, stand, size, &Pose { swing, ..pose }, art.gpu.on()).weapon;
        if !class_def(player.class).melee {
            let k = 1.0 - pose.swing / 0.55;
            if k > 0.0 {
                let tip = at(pose.swing).1;
                glow(tip, 30.0 * k + 8.0, 30.0 * k + 8.0, alpha(color, 0.9 * k));
                stamp(STAR, tip, vec2(58.0, 58.0) * (0.5 + 0.5 * k), pose.swing * 6.0, alpha(color, k), 1.0, 1.0);
            }
            return;
        }
        const FRAMES: f32 = 14.0;
        let frames = FRAMES;
        let now = ((pose.swing * frames) as i32).min(frames as i32 - 1);
        // It lingers a moment after the sweep, then goes.
        let fade = ((0.85 - pose.swing) * 4.0).clamp(0.0, 1.0);
        if fade <= 0.0 {
            return;
        }
        for f in (now - 2).max(1)..=now {
            let (h0, t0) = at((f as f32 - 0.5) / frames);
            let (h1, t1) = at((f as f32 + 0.5) / frames);
            let (a0, a1) = (t0 - h0, t1 - h1);
            // Swung round the hand rather than straight from place to place.
            let from = a0.y.atan2(a0.x);
            // The short way round, from minus half a turn to plus half.
            let turn = (a1.y.atan2(a1.x) - from + PI).rem_euclid(TAU) - PI;
            if !turn.is_finite() || turn.abs() < 0.25 {
                continue;
            }
            const STEPS: i32 = 8;
            let point = |i: i32| {
                let q = i as f32 / STEPS as f32;
                let hand = h0.lerp(h1, q);
                let way = Vec2::new((from + turn * q).cos(), (from + turn * q).sin());
                let long = a0.length() + (a1.length() - a0.length()) * q;
                (hand + way * long * 0.45, hand + way * long * 1.25)
            };
            for i in 0..STEPS {
                let ((in0, out0), (in1, out1)) = (point(i), point(i + 1));
                // Faintest where it began.
                let age = |i: i32| ((f - now) as f32 + i as f32 / STEPS as f32 + 2.0) / 3.0;
                let (e0, e1) = (age(i).clamp(0.0, 1.0) * fade, age(i + 1).clamp(0.0, 1.0) * fade);
                patch(SOLID, [out0, out1, in1, in0], [alpha(color, e0 * 0.8), alpha(color, e1 * 0.8), alpha(color, 0.0), alpha(color, 0.0)], 1.0, 1.0);
                streak(out0, out1, 3.5, WHITE, e1 * 0.9);
            }
        }
    }

    fn draw_hero(&self, stage: &mut Stage, art: &Art, view: &View, lights: &Lights, feet: Vec2) {
        let player = &self.player;
        let pose = self.hero_pose();
        stage.hand = lights.lit(WHITE, player.pos);
        // Lean into the blow.
        let heave = if player.step == 2 { 13.0 } else { 7.0 };
        let lean = vec2(player.facing.x, player.facing.y * SQUASH) * ((pose.swing * PI).sin() * heave);
        for (at, pose, age) in &self.trail {
            let c = player.color();
            let ghost = view.screen(*at) + vec2(0.0, 18.0);
            stage.hero(&art.cast, player.class, ghost, HERO_SIZE, alpha(c, 0.45 * (1.0 - age / 0.28)), *pose, 0.35);
        }
        stage.flush();
        self.draw_aura(feet, false);
        // Duce stands in his blue circle always; his aura comes out only for a fight.
        let duce = player.class == Class::Duce && !self.dead;
        let aura = if duce { (self.fight / FIGHT_FADES).min(1.0) } else { 0.0 };
        if duce {
            adorn::circle(feet, self.time);
        }
        if aura > 0.0 {
            adorn::settled(feet, 118.0, self.time, aura);
        }
        self.draw_blessed(feet, false);
        if !self.dead && !duce {
            // Tight under the boots, loose and faint while head over heels.
            let air = (player.roll / crate::player::ROLL).clamp(0.0, 1.0);
            adorn::footing(feet, player.color(), self.time, air);
        }
        let size = HERO_SIZE;
        let stand = feet + lean - vec2(0.0, player.lift());
        let marks = art.cast.marks(player.class, stand, size, &pose, art.gpu.on());
        let (look, own, t) = (&player.look, player.color(), self.time);
        let (wings, charm) = (look.get(Part::Wings), look.get(Part::Weapon));
        let fists = player.class == Class::Monk;
        // Nothing hangs on a hero who is head over heels.
        let worn = !self.dead && player.roll <= 0.0;
        if worn {
            adorn::wings(wings, &marks, own, stage.hand, t, false);
            if !marks.near {
                adorn::weapon(charm, &marks, fists, own, t);
            }
        }
        if aura > 0.0 {
            stage.hero_halo(&art.cast, player.class, stand, size, pose, aura);
        }
        if player.class == Class::Wizard && !self.dead {
            // Always about them, and brighter for a fight.
            let k = 0.45 + 0.45 * (self.fight / FIGHT_FADES).min(1.0);
            stage.hero_shell(&art.cast, player.class, stand, size, pose, k);
        }
        stage.hero(&art.cast, player.class, stand, size, WHITE, pose, if player.sure_crit > 0.0 { 0.22 } else { 0.0 });
        stage.flush();
        if worn && pose.swing > 0.0 {
            self.draw_blow(art, stand, size, pose);
        }
        if worn {
            if marks.near {
                adorn::weapon(charm, &marks, fists, own, t);
            }
            adorn::wings(wings, &marks, own, stage.hand, t, true);
            adorn::aura(look.get(Part::Aura), feet, 1.0, own, t, true);
        }
        self.draw_aura(feet, true);
        self.draw_blessed(feet, true);
        self.draw_guard(view);
        self.draw_lock(view);
        if player.ward > 0.0 || player.blessed(crate::boons::Blessing::Stone) {
            let shell = feet - vec2(0.0, 50.0);
            let a = player.ward.max(player.blessings[crate::boons::Blessing::Stone as usize]).min(1.0);
            let c = Color::new(1.0, 0.86, 0.42, 1.0);
            stamp(RING, shell, vec2(66.0, 78.0), self.time * 0.8, alpha(c, 0.80 * a), 1.0, 0.4);
            stamp(GLOW, shell, vec2(74.0, 84.0), 0.0, alpha(c, 0.30 * a), 1.0, 0.0);
        }
    }

    /// What fills an ordinary gate: the light of a solid one, or of its cut-out where solids cannot be drawn.
    fn draw_doorway(&self, stage: &Stage, feet: Vec2, open: Option<f32>, hue: Color, over: bool) {
        if stage.solid() {
            crate::wonders::doorway(feet, self.time, open, hue, if over { 0.5 } else { 1.0 });
        } else {
            self.draw_portal(feet, open, hue);
        }
    }

    /// Light swirling inside the cut-out of a gate.
    fn draw_portal(&self, feet: Vec2, open: Option<f32>, hue: Color) {
        let mid = art::depth().raise(feet, 96.0);
        let t = self.time;
        let (c, k) = match open {
            Some(age) => (hue, (age * 1.6).min(1.0)),
            None => (scale(hue, 0.6), 0.22 + 0.05 * (t * 1.3).sin()),
        };
        let r = vec2(76.0, 57.0);
        stamp(GLOW, mid, r * 1.5, 0.0, alpha(c, k), 1.0, 0.3 * k);
        // Rings of runes turning inside the frame, squeezed to its shape.
        for (i, (size, spin)) in [(1.0, 0.8), (0.72, -1.3), (0.45, 2.1)].into_iter().enumerate() {
            let a = t * spin;
            let at = |x: f32, y: f32| mid + vec2(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos()) * r * size;
            patch(RUNE, [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], [alpha(c, k * (0.55 + 0.2 * i as f32)); 4], 1.0, 0.6);
        }
        stamp(RAYS, mid, r * 1.1, -t * 0.5, alpha(c, k * 0.8), 1.0, 0.6);
        if open.is_some() {
            stamp(STAR, mid, vec2(70.0, 70.0) * (0.9 + 0.15 * (t * 4.0).sin()), t * 0.3, alpha(c, k), 1.0, 1.0);
            for i in 0..10u32 {
                // Sparks drawn in towards the light.
                let q = (t * 0.7 + i as f32 * 0.1).fract();
                let a = unit(i, 3) * TAU + t * 0.4;
                let p = mid + vec2(a.cos(), a.sin()) * r * (1.9 * (1.0 - q));
                stamp(EMBER, p, vec2(7.0, 7.0) * q, 0.0, alpha(c, q), 1.0, 1.0);
            }
        }
    }

    fn draw_ultimate(&self, feet: Vec2) {
        if self.player.ult_timer <= 0.0 {
            return;
        }
        let k = self.player.ult_timer.min(1.0);
        let c = Color::new(1.0, 0.80, 0.26, k);
        decal(GLOW, feet, vec2(170.0, 170.0), 0.0, alpha(c, 0.75 * k), 1.0, 0.2);
        decal(RUNE, feet, vec2(104.0, 104.0), self.time * 1.6, c, 1.0, 0.7);
        decal(RAYS, feet, vec2(130.0, 130.0), -self.time, alpha(c, 0.6 * k), 1.0, 0.4);
    }

    /// The marks of an evolved hero: a ring of light, then rising motes, then a blazing outline.
    fn draw_aura(&self, feet: Vec2, front: bool) {
        let form = self.player.form();
        if form == 0 || self.dead {
            return;
        }
        let c = self.player.color();
        let t = self.time;
        let f = form as f32;
        if form >= 4 && !front {
            // The last form burns in a ring of its own.
            decal(RAYS, feet, vec2(104.0, 104.0), -t * 0.35, alpha(mix(c, WHITE, 0.35), 0.50), 1.0, 0.4);
            decal(RUNE, feet, vec2(88.0, 88.0), -t * 0.5, alpha(c, 0.42), 1.0, 0.3);
        }
        if !front {
            decal(GLOW, feet, vec2(76.0 + 14.0 * f, 76.0 + 14.0 * f), 0.0, alpha(c, 0.14 + 0.06 * f), 1.0, 0.0);
            decal(RUNE, feet, vec2(1.0, 1.0) * (40.0 + 7.0 * f), t * 0.7, alpha(c, 0.36), 1.0, 0.08);
            if form >= 3 {
                stamp(RAYS, feet - vec2(0.0, 74.0), vec2(120.0, 130.0), t * 0.25, alpha(c, 0.42 + 0.08 * (t * 3.0).sin()), 1.0, 0.3);
            }
        } else if form >= 2 {
            for i in 0..8 * (form as i32 - 1) {
                let h = hash(i, 77);
                let u = |n| unit(h, n);
                let k = (t * (0.5 + u(1) * 0.5) + u(2)).fract();
                let x = (u(3) - 0.5) * 66.0 + (t * 2.0 + u(4) * 6.0).sin() * 5.0;
                let piece = if i % 3 == 0 { WISP } else { EMBER };
                stamp(piece, vec2(feet.x + x, feet.y - k * 118.0), vec2(8.0, 8.0) * (1.15 - k), 0.0, alpha(c, 0.9 * (1.0 - k)), 1.0, 1.0);
            }
        }
    }

    /// Health bars, names, loot labels and floating text.
    fn draw_nameplates(&self, view: &View, window: Rect) {
        self.draw_signs(view, window);
        art::plain();
        for l in &self.loot {
            if view.sees(l.pos, 80.0) {
                l.draw_label(view);
            }
        }
        // Seen through the lens: where on the screen a place of the picture comes to lie, and whether a button is there.
        let clear = |at: Vec2| {
            let (sw, p) = (screen_width(), (at - vec2(window.x, window.y)) * screen_width() / window.w);
            !(p.x < 235.0 && p.y < if self.square_strip() { 312.0 } else { 182.0 } || p.x > sw - 330.0 && p.y < 186.0 || (p.x - sw / 2.0).abs() < 235.0 && p.y < 74.0)
        };
        self.draw_peer_names(view, &clear);
        let mut named: Vec<Vec2> = Vec::new();
        for e in self.enemies.iter().filter(|e| view.sees(e.pos, 200.0) && !e.boss && !stands_for_hero(e)) {
            let feet = self.feet(view, e);
            let top = feet.y - e.kind.height(foe_size(e.radius)) - 10.0;
            // A name that would lie over another is left out; the bar still shows.
            let at = vec2(feet.x, top - 8.0);
            let free = named.iter().all(|n| (n.x - at.x).abs() > 170.0 || (n.y - at.y).abs() > 20.0);
            if (e.elite || e.kind == crate::actors::Foe::Orc) && e.awake && free && !crate::hud::covered(window, at) {
                named.push(at);
                let c = mix(e.affixes.first().map_or(GOLD, |a| a.color()), WHITE, 0.25);
                centered_text(&e.title(), feet.x, top - 8.0, 19.0, c);
            }
            if e.hp < e.max_hp || (e.elite && e.awake) {
                let w = e.radius * if e.elite { 2.7 } else { 2.0 };
                let x = feet.x - w / 2.0;
                let left = w * (e.hp / e.max_hp).clamp(0.0, 1.0);
                let ink = Color::new(0.02, 0.0, 0.03, 0.88);
                draw_rectangle(x - 1.5, top - 1.5, w + 3.0, 8.0, ink);
                draw_rectangle(x, top, left, 5.0, if e.elite { Color::new(1.0, 0.48, 0.10, 1.0) } else { Color::new(0.90, 0.10, 0.14, 1.0) });
                draw_rectangle(x, top, left, 1.6, Color::new(1.0, 0.70, 0.55, 0.9));
                if e.shield.0 > 0.0 {
                    draw_rectangle(x, top - 5.0, w * (e.shield.0 / e.shield.1), 3.0, Affix::Warded.color());
                }
            }
        }
        for t in &self.texts {
            t.draw(view);
        }
    }
}
