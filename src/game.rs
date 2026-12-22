//! Game state: waves, XP, the per-frame update and world drawing.

use macroquad::prelude::*;

use crate::actors::{self, Cast, Foe, Pose};
use crate::art::{alpha, glow, ring, scale, shadow_text, centered_text, Art, Batch};
use crate::combat::Feel;
use crate::dungeon::{self, Lights, View};
use crate::enemy::{hurt_enemy, Enemy};
use crate::fx::{burst, Corpse, Decal, Effect, FloatText, Gib, Particle, Shape};
use crate::loot::{Loot, Orb, Rarity};
use crate::player::{class_def, Class, Player, SWING, ULT_SECS};
use crate::props::{self, Prop};
use crate::rng::Rng;
use crate::bag::Pick;
use crate::save::Hero;
use crate::skills::{skills, Kind, Projectile, Works};
use crate::sound::Sfx;
use crate::touch::{self, Thumbs};

pub const WORLD: f32 = 2600.0;
pub const TAU: f32 = std::f32::consts::TAU;

pub fn clamp_world(p: Vec2) -> Vec2 {
    vec2(p.x.clamp(30.0, WORLD - 30.0), p.y.clamp(30.0, WORLD - 30.0))
}

/// Slight vertical squash = cheap isometric feel without breaking WASD.
pub fn to_screen(world: Vec2, cam: Vec2) -> Vec2 {
    let d = world - cam;
    vec2(screen_width() / 2.0 + d.x, screen_height() / 2.0 + d.y * 0.82)
}
fn to_world(screen: Vec2, cam: Vec2) -> Vec2 {
    let d = screen - vec2(screen_width() / 2.0, screen_height() / 2.0);
    cam + vec2(d.x, d.y / 0.82)
}

/// Something standing on the floor, to be drawn back to front.
#[derive(Clone, Copy)]
enum Figure {
    Hero,
    Foe(usize),
    Prop(usize),
    Brazier(Vec2, u32),
    Minion(usize),
}

pub struct Game {
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    pub particles: Vec<Particle>,
    pub texts: Vec<FloatText>,
    pub loot: Vec<Loot>,
    pub orbs: Vec<Orb>,
    pub wave: u32,
    pub kills: u32,
    to_spawn: u32,
    spawn_timer: f32,
    pub time: f32,
    pub paused: bool,
    /// Only for drawing the speaker button; the sound itself lives in `Audio`.
    pub muted: bool,
    pub dead: bool,
    pub banner: String,
    pub banner_timer: f32,
    /// Spawns and loot draw their luck from here.
    pub rng: Rng,
    pub props: Vec<Prop>,
    pub feel: Feel,
    pub works: Works,
    pub bag_open: bool,
    pub pick: Option<Pick>,
    /// Set when something worth keeping has changed.
    pub save_wanted: bool,
    /// Sounds asked for since the last frame.
    pub sfx: Vec<Sfx>,
    /// Seconds since the hero fell.
    fallen: f32,
    /// Touch input for this frame; stays empty when playing with a keyboard.
    pub thumbs: Thumbs,
    // Visuals only; nothing below affects play.
    pub gibs: Vec<Gib>,
    pub corpses: Vec<Corpse>,
    pub effects: Vec<Effect>,
    pub decals: Vec<Decal>,
    wakes: Vec<(Vec2, f32)>,
    wake_timer: f32,
}

/// Monsters are drawn a little larger than their hit circle.
pub const FOE_SCALE: f32 = 1.15;
/// How large the hero is drawn.
const HERO_SIZE: f32 = 1.28;
/// No new pack arrives while this many monsters are alive.
const CROWD_CAP: usize = 45;

impl Game {
    pub fn new(class: Class) -> Self {
        let mut g = Self {
            player: Player::new(class),
            enemies: Vec::new(),
            projectiles: Vec::new(),
            particles: Vec::new(),
            texts: Vec::new(),
            loot: Vec::new(),
            orbs: Vec::new(),
            wave: 0,
            kills: 0,
            to_spawn: 0,
            spawn_timer: 0.0,
            time: 0.0,
            paused: false,
            muted: false,
            dead: false,
            banner: String::new(),
            banner_timer: 0.0,
            rng: Rng::new(u64::from(rand::rand())),
            props: props::place(),
            feel: Feel::default(),
            works: Works::default(),
            bag_open: false,
            pick: None,
            save_wanted: false,
            sfx: Vec::new(),
            fallen: 0.0,
            thumbs: Thumbs::default(),
            gibs: Vec::new(),
            corpses: Vec::new(),
            effects: Vec::new(),
            decals: Vec::new(),
            wakes: Vec::new(),
            wake_timer: 0.0,
        };
        g.next_wave();
        g
    }

    /// Picks a saved hero up at the start of the Rift they had reached.
    pub fn resume(hero: &Hero) -> Self {
        let mut g = Self::new(hero.class);
        g.player = Player::from_save(hero);
        g.kills = hero.kills;
        g.enemies.clear();
        g.sfx.clear();
        g.wave = hero.rift.max(1) - 1;
        g.next_wave();
        g
    }

    pub fn to_save(&self) -> Hero {
        let p = &self.player;
        Hero {
            class: p.class, level: p.level, xp: p.xp, gold: p.gold, rift: self.wave, kills: self.kills,
            gear: p.gear.clone(), bag: p.bag.clone(),
        }
    }

    fn next_wave(&mut self) {
        self.wave += 1;
        self.save_wanted = true;
        self.to_spawn = 10 + self.wave * 6;
        // Smashed props come back, but only out of sight.
        for p in self.props.iter_mut() {
            if p.pos.distance(self.player.pos) > 900.0 {
                p.broken = false;
            }
        }
        self.banner = if self.wave % 5 == 0 {
            format!("RIFT {} - BOSS INCOMING", self.wave)
        } else {
            format!("RIFT {}", self.wave)
        };
        self.banner_timer = 2.5;
        if self.wave % 5 == 0 {
            self.spawn_enemy(true, false);
            self.sfx.push(Sfx::Roar);
        }
    }

    pub fn gain_xp(&mut self, amount: f32) {
        self.player.xp += amount;
        while self.player.xp >= self.player.xp_next {
            self.player.xp -= self.player.xp_next;
            self.player.level += 1;
            self.player.xp_next *= 1.45;
            self.player.refresh();
            self.player.heal(35.0);
            self.banner = format!("LEVEL {}", self.player.level);
            self.banner_timer = 2.0;
            self.sfx.push(Sfx::Level);
            burst(&mut self.particles, self.player.pos, GOLD, 40, 260.0);
            self.effects.push(Effect::new(Shape::Pillar, self.player.pos, GOLD));
        }
    }

    /// Where a skill goes without a mouse: a dash follows the stick, or the way the
    /// hero faces; everything else finds the nearest monster.
    fn thumb_target(&self, slot: usize) -> Vec2 {
        let from = self.player.pos;
        let ahead = from + self.player.facing.normalize_or_zero() * 260.0;
        match skills(self.player.class)[slot].kind {
            Kind::Dash { .. } if self.thumbs.stick != Vec2::ZERO => from + self.thumbs.stick.normalize() * 260.0,
            Kind::Dash { .. } => ahead,
            _ => self
                .enemies
                .iter()
                .map(|e| e.pos)
                .filter(|p| p.distance(from) < 520.0)
                .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
                .unwrap_or(ahead),
        }
    }

    pub fn add_decal(&mut self, decal: Decal) {
        if self.decals.len() >= Decal::MAX {
            self.decals.remove(0);
        }
        self.decals.push(decal);
    }

    pub fn update(&mut self, dt: f32) {
        if self.dead {
            self.fallen += dt;
            return;
        }
        if self.paused || self.bag_open {
            return;
        }
        // Hit-stop: game time crawls for a moment after a heavy blow.
        let dt = self.feel.tick(dt);
        self.time += dt;
        self.banner_timer = (self.banner_timer - dt).max(0.0);

        // ---- timers
        self.player.attack_cd = (self.player.attack_cd - dt).max(0.0);
        self.player.potion_cd = (self.player.potion_cd - dt).max(0.0);
        self.player.ult_timer = (self.player.ult_timer - dt).max(0.0);
        self.player.ward = (self.player.ward - dt).max(0.0);
        self.player.tick_ult(dt);
        self.player.swing = (self.player.swing - dt).max(0.0);
        self.player.combo_timer = (self.player.combo_timer - dt).max(0.0);
        for cd in self.player.skill_cds.iter_mut() {
            *cd = (*cd - dt).max(0.0);
        }

        // On a touch screen the "mouse" is just the last finger down, so it is ignored.
        let thumbs = self.thumbs;
        let mouse = vec2(mouse_position().0, mouse_position().1);
        let mouse_world = to_world(mouse, self.player.pos);

        // ---- movement: WASD overrides click-to-move
        let def = class_def(self.player.class);
        let speed = self.player.speed();
        let before = self.player.pos;
        let mut dir = Vec2::ZERO;
        if is_key_down(KeyCode::W) { dir.y -= 1.0; }
        if is_key_down(KeyCode::S) { dir.y += 1.0; }
        if is_key_down(KeyCode::A) { dir.x -= 1.0; }
        if is_key_down(KeyCode::D) { dir.x += 1.0; }
        // A small push of the stick walks; anything near the rim runs.
        let mut pace = 1.0;
        if thumbs.stick != Vec2::ZERO {
            dir = thumbs.stick;
            pace = (thumbs.stick.length() * 1.25).min(1.0);
        }
        if dir != Vec2::ZERO {
            self.player.move_target = None;
            dir = dir.normalize();
            self.player.facing = dir;
            self.player.pos = clamp_world(self.player.pos + dir * speed * pace * dt);
        } else if is_mouse_button_down(MouseButton::Right) {
            self.player.move_target = Some(clamp_world(mouse_world));
        }
        if let Some(target) = self.player.move_target {
            let to = target - self.player.pos;
            if to.length() < 8.0 {
                self.player.move_target = None;
            } else {
                let d = to.normalize();
                self.player.facing = d;
                self.player.pos = clamp_world(self.player.pos + d * speed * dt);
            }
        }

        self.player.moving = self.player.pos != before;
        self.wake_timer -= dt;
        if self.player.moving {
            self.player.anim += dt * speed / 17.0;
            if self.wake_timer <= 0.0 && dungeon::in_water(self.player.pos) {
                self.wake_timer = 0.16;
                self.wakes.push((self.player.pos, 0.0));
            }
        }

        // ---- aim: nearest enemy in range, else mouse
        let mut aim = if thumbs.active {
            self.player.facing
        } else {
            (mouse_world - self.player.pos).normalize_or_zero()
        };
        let mut nearest: Option<(f32, Vec2)> = None;
        for e in self.enemies.iter() {
            let d = e.pos.distance(self.player.pos);
            if d < def.range + 120.0 && nearest.map_or(true, |(bd, _)| d < bd) {
                nearest = Some((d, e.pos));
            }
        }
        if let Some((_, epos)) = nearest {
            aim = (epos - self.player.pos).normalize_or_zero();
        }
        if aim != Vec2::ZERO {
            self.player.facing = aim;
        }

        // ---- primary attack (hold LMB or J)
        let attacking = thumbs.attack
            || is_key_down(KeyCode::J)
            || (!thumbs.active && is_mouse_button_down(MouseButton::Left));
        if attacking && self.player.attack_cd <= 0.0 {
            self.primary_attack(aim, nearest.map(|(d, _)| d));
        }

        // ---- skills / ultimate / potion
        if is_key_pressed(KeyCode::Q) { self.cast_skill(0, mouse_world); }
        if is_key_pressed(KeyCode::E) { self.cast_skill(1, mouse_world); }
        if is_key_pressed(KeyCode::R) { self.cast_skill(2, mouse_world); }
        if is_key_pressed(KeyCode::F) { self.cast_skill(3, mouse_world); }
        for slot in 0..4 {
            if thumbs.pressed[slot + 1] {
                let at = self.thumb_target(slot);
                self.cast_skill(slot, at);
            }
        }
        if (is_key_pressed(KeyCode::Space) || thumbs.pressed[touch::ULT]) && self.player.ult >= 100.0 {
            self.player.ult = 0.0;
            self.player.ult_timer = ULT_SECS;
            self.sfx.push(Sfx::Ultimate);
            self.banner = "ULTIMATE!".to_owned();
            self.banner_timer = 1.5;
            burst(&mut self.particles, self.player.pos, GOLD, 60, 420.0);
            self.effects.push(Effect::new(Shape::Nova { radius: 260.0 }, self.player.pos, GOLD));
            self.effects.push(Effect::new(Shape::Pillar, self.player.pos, GOLD));
        }
        if self.player.ult_timer > 0.0 && rand::gen_range(0.0, 1.0) < dt * 3.0 {
            // Ultimate pulse
            let ppos = self.player.pos;
            let dmg = self.player.damage() * 0.7;
            let crit = self.player.crit();
            self.effects.push(Effect::new(Shape::Nova { radius: 150.0 }, ppos, GOLD));
            for e in self.enemies.iter_mut() {
                if e.pos.distance(ppos) < 150.0 + e.radius {
                    hurt_enemy(e, dmg, crit, ppos, 90.0, &mut self.texts, &mut self.particles);
                }
            }
        }
        if (is_key_pressed(KeyCode::H) || thumbs.pressed[touch::POTION])
            && self.player.potions > 0
            && self.player.potion_cd <= 0.0
            && self.player.hp < self.player.max_hp
        {
            self.sfx.push(Sfx::Potion);
            self.player.potions -= 1;
            self.player.potion_cd = 8.0;
            self.player.heal(45.0);
            burst(&mut self.particles, self.player.pos, GREEN, 24, 160.0);
            self.effects.push(Effect::new(Shape::Pillar, self.player.pos, GREEN));
        }

        // ---- spawning / waves
        if self.to_spawn > 0 {
            self.spawn_timer -= dt;
            if self.spawn_timer <= 0.0 && self.enemies.len() < CROWD_CAP {
                let pack = (3 + self.rng.below(4) as u32).min(self.to_spawn);
                self.to_spawn -= pack;
                self.spawn_timer = 0.36 * pack as f32;
                self.spawn_pack(pack);
            }
        } else if self.enemies.is_empty() {
            self.player.potions = (self.player.potions + 1).min(5);
            self.next_wave();
        }

        self.update_works(dt);

        // ---- projectiles
        for p in self.projectiles.iter_mut() {
            p.pos += p.vel * dt;
            p.life -= dt;
        }
        let crit = self.player.crit();
        for i in 0..self.projectiles.len() {
            if self.projectiles[i].life <= 0.0 {
                continue;
            }
            let (ppos, pdmg, pierce) = (
                self.projectiles[i].pos,
                self.projectiles[i].damage,
                self.projectiles[i].pierce,
            );
            // Piercing bolts hit every frame they overlap, so they keep the old push.
            let knock = if pierce { 60.0 } else { 90.0 };
            for e in self.enemies.iter_mut() {
                if e.hp > 0.0 && e.pos.distance(ppos) < e.radius + 8.0 {
                    // A piercing bolt strikes the boss once, not on every frame it overlaps.
                    if pierce && e.boss {
                        if self.projectiles[i].hit_boss {
                            continue;
                        }
                        self.projectiles[i].hit_boss = true;
                    }
                    hurt_enemy(e, pdmg, crit, ppos - self.projectiles[i].vel.normalize_or_zero() * 10.0,
                        knock, &mut self.texts, &mut self.particles);
                    self.sfx.push(Sfx::Hit);
                    if !e.boss {
                        e.stagger = e.stagger.max(0.1);
                    }
                    if !pierce {
                        let spark = Shape::Impact { heavy: false };
                        self.effects.push(Effect::new(spark, e.pos, self.projectiles[i].color));
                        self.projectiles[i].life = 0.0;
                        break;
                    }
                }
            }
            self.smash(|at| at.distance(ppos) < 24.0);
        }
        self.projectiles.retain(|p| p.life > 0.0);

        // ---- enemies chase + hit player
        let ppos = self.player.pos;
        let mut player_damage = 0.0;
        for e in self.enemies.iter_mut() {
            e.attack_cd = (e.attack_cd - dt).max(0.0);
            e.slow = (e.slow - dt).max(0.0);
            e.flash = (e.flash - dt).max(0.0);
            e.stagger = (e.stagger - dt).max(0.0);
            e.pos = clamp_world(e.pos + e.knockback * dt);
            e.knockback *= (1.0 - dt * 8.0).max(0.0);
            if e.stagger > 0.0 {
                continue;
            }
            let to = ppos - e.pos;
            let dist = to.length();
            if dist > e.radius + 22.0 {
                let slow_mult = if e.slow > 0.0 { 0.45 } else { 1.0 };
                e.pos = clamp_world(e.pos + to.normalize_or_zero() * e.speed * slow_mult * dt);
            } else if e.attack_cd <= 0.0 {
                // The boss hits harder than the pack, but less often.
                e.attack_cd = if e.boss { 1.8 } else { 0.85 };
                player_damage += e.damage;
            }
        }
        self.crowd();
        if player_damage > 0.0 {
            self.sfx.push(Sfx::Hurt);
            self.feel.hurt = 1.0;
            self.feel.quake(3.0);
            if self.player.ward > 0.0 {
                player_damage *= 0.5;
            }
            self.player.hp -= player_damage;
            self.texts.push(FloatText {
                pos: self.player.pos + vec2(0.0, -42.0),
                text: format!("-{}", player_damage as i32),
                life: 0.8,
                color: RED,
            });
            if self.player.hp <= 0.0 {
                self.player.hp = 0.0;
                self.dead = true;
                self.save_wanted = true;
                self.sfx.push(Sfx::Fallen);
            }
        }

        // ---- deaths -> xp / loot / orbs
        self.reap();

        // ---- pickups: loot auto-equips if stronger, else salvages to gold
        let mut i = 0;
        while i < self.loot.len() {
            if self.loot[i].pos.distance(self.player.pos) < 46.0 {
                let item = self.loot.remove(i).item;
                self.sfx.push(if item.rarity == Rarity::Legendary { Sfx::Legendary } else { Sfx::Gold });
                let (text, color) = self.take_item(item);
                self.texts.push(FloatText { pos: self.player.pos + vec2(0.0, -58.0), text, life: 1.6, color });
                self.save_wanted = true;
            } else {
                i += 1;
            }
        }
        let mut i = 0;
        while i < self.orbs.len() {
            if self.orbs[i].pos.distance(self.player.pos) < 44.0 {
                self.orbs.remove(i);
                self.sfx.push(Sfx::Potion);
                self.player.heal(15.0);
                burst(&mut self.particles, self.player.pos, RED, 12, 140.0);
            } else {
                i += 1;
            }
        }

        // ---- fx
        for p in self.particles.iter_mut() {
            p.pos += p.vel * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        for t in self.texts.iter_mut() {
            t.pos.y -= 42.0 * dt;
            t.life -= dt;
        }
        self.texts.retain(|t| t.life > 0.0);
        for f in self.effects.iter_mut() {
            f.age += dt;
        }
        self.effects.retain(|f| f.age < f.life);
        self.gibs.retain_mut(|g| g.update(dt));
        self.corpses.retain_mut(|c| c.update(dt));
        for d in self.decals.iter_mut() {
            d.age += dt;
        }
        self.decals.retain(|d| d.age < Decal::LIFE);
        for w in self.wakes.iter_mut() {
            w.1 += dt;
        }
        self.wakes.retain(|w| w.1 < 1.1);
    }

    /// Every light in view: the hero's, the dungeon's, and whatever is glowing.
    fn lights(&self, view: &View) -> Lights {
        let mut lights = Lights::default();
        lights.add(self.player.pos, Color::new(0.58, 0.45, 0.32, 1.0), 360.0);
        dungeon::light_scene(view, &mut lights);
        for p in self.projectiles.iter().take(16) {
            lights.add(p.pos, scale(p.color, 0.70), 150.0);
        }
        for f in self.effects.iter().rev().filter_map(|f| f.light().map(|l| (f.pos, l))).take(10) {
            let (pos, (color, radius)) = f;
            lights.add(pos, color, radius);
        }
        let shiny = self.loot.iter().filter(|l| {
            matches!(l.item.rarity, Rarity::Rare | Rarity::Legendary) && view.sees(l.pos, 130.0)
        });
        for l in shiny.take(10) {
            lights.add(l.pos, scale(l.item.rarity.color(), 0.38), 130.0);
        }
        for e in self.enemies.iter().filter(|e| e.boss) {
            lights.add(e.pos, Color::new(0.85, 0.15, 0.70, 1.0), 290.0);
        }
        self.works.lights(&mut lights, class_def(self.player.class).color, self.player.pos);
        if self.player.ult_timer > 0.0 {
            lights.add(self.player.pos, Color::new(0.90, 0.66, 0.18, 1.0), 320.0);
        }
        lights
    }

    pub fn draw(&self, art: &Art) {
        clear_background(Color::new(0.018, 0.012, 0.03, 1.0));
        let view = View::new(self.player.pos + self.feel.offset(), self.time);
        let lights = self.lights(&view);

        dungeon::floor(art, &view, &lights);
        dungeon::walls(art, &view, &lights);
        dungeon::rune_circles(&view);
        dungeon::debris(&view, &lights);
        dungeon::water(&view, &lights, &self.wakes);
        for d in &self.decals {
            d.draw(&view, &lights);
        }
        dungeon::floor_fixtures(&view, &lights);
        for c in &self.corpses {
            c.draw(&art.cast, &view, &lights);
        }
        for g in &self.gibs {
            g.draw(&view, &lights);
        }
        for f in &self.effects {
            f.draw_floor(&view);
        }
        let color = class_def(self.player.class).color;
        self.works.draw_floor(&view, color);

        // move target marker
        if let Some(t) = self.player.move_target {
            let s = view.screen(t);
            let pulse = 1.0 + 0.18 * (self.time * 7.0).sin();
            glow(s, 24.0, 18.0, alpha(GOLD, 0.45));
            let mut b = Batch::new(None);
            let r = vec2(12.0, 9.8) * pulse;
            ring(&mut b, s, r, r + vec2(2.5, 2.0), GOLD, GOLD);
            b.flush();
        }

        for o in &self.loot {
            if view.sees(o.pos, 170.0) {
                o.draw(&view);
            }
        }
        for o in &self.orbs {
            o.draw(&view);
        }

        self.draw_figures(&art.cast, &view, &lights);

        for p in &self.projectiles {
            p.draw(self.player.class, &view);
        }
        for p in &self.particles {
            p.draw(&view);
        }
        self.works.draw_air(&view, color, self.player.pos);
        for f in &self.effects {
            f.draw_air(&view);
        }

        dungeon::atmosphere(&view);
        self.draw_nameplates(&view);
        self.draw_hud();
        if self.bag_open {
            self.draw_bag();
        }
    }

    fn hero_pose(&self) -> Pose {
        let p = &self.player;
        Pose {
            look: p.facing,
            walk: p.anim,
            moving: p.moving,
            swing: if p.swing > 0.0 { (1.0 - p.swing / SWING).max(0.01) } else { 0.0 },
            step: p.step,
            time: self.time,
            fallen: if self.dead { (self.fallen / 0.6).clamp(0.01, 1.0) } else { 0.0 },
        }
    }

    fn foe_pose(&self, e: &Enemy) -> Pose {
        let to = self.player.pos - e.pos;
        // An attack lasts 0.35 seconds from the moment it lands.
        let since = if e.boss { 1.8 } else { 0.85 } - e.attack_cd;
        let swing = if e.attack_cd > 0.0 && since < 0.35 { (since / 0.35).clamp(0.01, 1.0) } else { 0.0 };
        Pose {
            look: to.normalize_or_zero(),
            walk: self.time * e.speed / 13.0 + e.speed,
            moving: to.length() > e.radius + 22.0,
            swing,
            step: 0,
            time: self.time + e.speed,
            fallen: 0.0,
        }
    }

    /// The hero and the monsters, back to front.
    fn draw_figures(&self, cast: &Cast, view: &View, lights: &Lights) {
        let player = &self.player;
        let hero_feet = view.screen(player.pos) + vec2(0.0, 18.0);

        // Shadows and rank rings go under every figure.
        for e in &self.enemies {
            let feet = view.screen(e.pos) + vec2(0.0, e.radius * 0.65);
            actors::shadow(feet, e.radius * 0.95, e.radius * 0.42);
            if view.sees(e.pos, 260.0) {
                let kind = Foe::of(e.boss, e.elite, e.speed);
                cast.monster_shadow(kind, feet, e.radius * FOE_SCALE, self.foe_pose(e), 1.0);
            }
            if e.elite || e.boss {
                let c = if e.boss { Color::new(1.0, 0.20, 0.80, 0.85) } else { alpha(GOLD, 0.85) };
                glow(feet, e.radius * 1.9, e.radius, alpha(c, 0.30));
                let mut b = Batch::new(None);
                let r = vec2(e.radius * 1.3, e.radius * 0.66);
                ring(&mut b, feet, r, r + vec2(4.0, 2.5), c, alpha(c, 0.25));
                b.flush();
            }
        }
        actors::shadow(hero_feet, 21.0, 9.0);
        cast.hero_shadow(player.class, hero_feet, HERO_SIZE, self.hero_pose());
        if player.ult_timer > 0.0 {
            let pulse = 0.5 + 0.5 * (self.time * 9.0).sin();
            glow(hero_feet, 90.0, 56.0, Color::new(1.0, 0.78, 0.20, 0.28 + 0.14 * pulse));
            let at = |a: f32, r: f32| hero_feet + vec2(a.cos(), a.sin() * 0.6) * r;
            for i in 0..6 {
                let a = self.time * 2.4 + i as f32 * std::f32::consts::TAU / 6.0;
                let (p, q) = (at(a, 54.0), at(a + std::f32::consts::TAU / 3.0, 54.0));
                draw_line(p.x, p.y, q.x, q.y, 2.0, alpha(GOLD, 0.8));
                draw_circle(p.x, p.y - 20.0 - 10.0 * pulse, 3.5, WHITE);
            }
        }

        let mut order: Vec<(f32, Figure)> = self
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, e)| view.sees(e.pos, 260.0))
            .map(|(i, e)| (e.pos.y, Figure::Foe(i)))
            .collect();
        for (i, p) in self.props.iter().enumerate() {
            if !p.broken && view.sees(p.pos, 70.0) {
                order.push((p.pos.y, Figure::Prop(i)));
            }
        }
        for (p, h) in dungeon::braziers(view) {
            order.push((p.y, Figure::Brazier(p, h)));
        }
        order.extend(self.works.minions.iter().enumerate().map(|(i, m)| (m.pos.y, Figure::Minion(i))));
        order.push((player.pos.y, Figure::Hero));
        order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        for (_, who) in order {
            match who {
                Figure::Prop(i) => {
                    let p = &self.props[i];
                    p.draw(cast, view, lights.at(p.pos));
                }
                Figure::Brazier(p, h) => dungeon::brazier(cast, view, lights, p, h),
                Figure::Minion(i) => self.works.minions[i].draw(cast, view, lights, self.time),
                Figure::Hero => {
                    let pose = self.hero_pose();
                    let light = lights.at(player.pos);
                    // Lean into the blow.
                    let heave = if player.step == 2 { 13.0 } else { 7.0 };
                    let lean = vec2(player.facing.x, player.facing.y * 0.82) * ((pose.swing * std::f32::consts::PI).sin() * heave);
                    cast.hero(player.class, hero_feet + lean, HERO_SIZE, light, pose);
                    if player.ward > 0.0 {
                        let shell = hero_feet + vec2(0.0, -40.0);
                        let a = player.ward.min(1.0);
                        glow(shell, 58.0, 68.0, Color::new(1.0, 0.85, 0.35, 0.28 * a));
                        let mut b = Batch::new(None);
                        let (r, c) = (vec2(48.0, 58.0), Color::new(1.0, 0.90, 0.55, 0.75 * a));
                        ring(&mut b, shell, r, r + vec2(3.0, 3.0), c, alpha(c, 0.1));
                        b.flush();
                    }
                }
                Figure::Foe(i) => {
                    let e = &self.enemies[i];
                    let pose = self.foe_pose(e);
                    let mut light = actors::vary(lights.at(e.pos), e.speed);
                    if e.slow > 0.0 {
                        light = [light[0] * 0.55, light[1] * 0.95, light[2] * 1.60];
                    }
                    let lunge = pose.look * (pose.swing * std::f32::consts::PI).sin() * 9.0;
                    let feet = view.screen(e.pos) + vec2(0.0, e.radius * 0.65) + lunge;
                    // Big monsters flash less, or constant hits would bleach them.
                    let flash = (e.flash * 8.0).min(if e.boss || e.elite { 0.40 } else { 0.85 });
                    let kind = Foe::of(e.boss, e.elite, e.speed);
                    cast.monster(kind, feet, e.radius * FOE_SCALE, light, flash, pose, 1.0);
                }
            }
        }
    }

    /// Health bars, names, loot labels and floating text.
    fn draw_nameplates(&self, view: &View) {
        for l in &self.loot {
            if view.sees(l.pos, 80.0) {
                l.draw_label(view);
            }
        }
        for e in &self.enemies {
            if !view.sees(e.pos, 200.0) {
                continue;
            }
            let feet = view.screen(e.pos) + vec2(0.0, e.radius * 0.65);
            let top = feet.y - Foe::of(e.boss, e.elite, e.speed).height(e.radius * FOE_SCALE) - 10.0;
            if e.hp < e.max_hp {
                let w = e.radius * 2.0;
                let x = feet.x - w / 2.0;
                let left = w * (e.hp / e.max_hp).clamp(0.0, 1.0);
                draw_rectangle(x - 2.0, top - 2.0, w + 4.0, 10.0, Color::new(0.02, 0.0, 0.03, 0.9));
                draw_rectangle(x, top, left, 6.0, Color::new(0.90, 0.10, 0.14, 1.0));
                draw_rectangle(x, top, left, 2.0, Color::new(1.0, 0.55, 0.45, 1.0));
                draw_rectangle_lines(x - 2.0, top - 2.0, w + 4.0, 10.0, 2.0, Color::new(0.62, 0.46, 0.22, 1.0));
            }
            if e.boss {
                centered_text("RIFT GUARDIAN", feet.x, top - 8.0, 24.0, GOLD);
            }
        }
        for t in &self.texts {
            t.draw(view);
        }
        if self.player.hp > 0.0 && self.player.hp < self.player.max_hp * 0.3 {
            let s = view.screen(self.player.pos);
            shadow_text("!", s.x - 3.0, s.y - 70.0, 36.0, RED);
        }
    }
}
