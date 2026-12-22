//! Game state: waves, XP, the per-frame update and world drawing.

use macroquad::prelude::*;

use crate::actors::{self, Cast, Foe, Pose};
use crate::art::{alpha, glow, ring, scale, shadow_text, centered_text, Art, Batch};
use crate::combat::Feel;
use crate::dungeon::{self, Lights, View};
use crate::enemy::{hurt_enemy, Enemy};
use crate::foes::{Danger, Mood, Shot};
use crate::fx::{burst, Corpse, Decal, Effect, FloatText, Gib, Particle, Shape};
use crate::loot::{Loot, Orb, Rarity};
use crate::panes::Tab;
use crate::player::{class_def, Class, Player, ROLL, ROLL_SPEED, SWING};
use crate::props::{self, Prop};
use crate::rng::Rng;
use crate::scenery::{self, keep_out, Monument};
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
    Monument(usize),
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
    pub monuments: Vec<Monument>,
    pub dangers: Vec<Danger>,
    pub shots: Vec<Shot>,
    /// Dust off the floor: place, drift and age.
    pub dust: Vec<(Vec2, Vec2, f32)>,
    /// Fading afterimages of a dodge.
    trail: Vec<(Vec2, Pose, f32)>,
    step_timer: f32,
    /// A skill pressed a moment too early, and how long to remember it.
    queued: Option<(usize, f32)>,
    /// Second Wind has been used this Rift.
    pub wind_spent: bool,
    pub tab: Tab,
    /// A brand new hero, still being customised.
    pub fresh: bool,
    /// The hero's sprites need repainting.
    pub dress_wanted: bool,
    /// Counts down after a level up before the choice of power appears.
    evolve_wait: f32,
    /// Real seconds the choice has been on screen.
    pub evolve_age: f32,
    /// Seconds left of saying that the game was saved.
    pub saved_for: f32,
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
            monuments: scenery::place(),
            dangers: Vec::new(),
            shots: Vec::new(),
            dust: Vec::new(),
            trail: Vec::new(),
            step_timer: 0.0,
            queued: None,
            wind_spent: false,
            tab: Tab::Gear,
            fresh: false,
            dress_wanted: true,
            evolve_wait: 0.0,
            evolve_age: 0.0,
            saved_for: 0.0,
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
            gear: p.gear.clone(), bag: p.bag.clone(), look: p.look, attrs: p.attrs, perks: p.perks.clone(),
        }
    }

    fn next_wave(&mut self) {
        self.wave += 1;
        self.save_wanted = true;
        self.wind_spent = false;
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
            self.evolve_wait = 1.4;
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

    /// Whether the game is waiting for the player to choose a power.
    pub fn evolving(&self) -> bool {
        self.player.can_evolve() && self.evolve_wait <= 0.0 && !self.dead && !self.bag_open && !self.paused
    }

    /// Casts a skill, or remembers it if it is about to be ready.
    fn try_skill(&mut self, slot: usize, at: Vec2) {
        if (0.001..0.35).contains(&self.player.skill_cds[slot]) || self.player.roll > 0.0 {
            self.queued = Some((slot, 0.4));
        } else {
            self.cast_skill(slot, at);
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.saved_for = (self.saved_for - dt).max(0.0);
        if self.dead {
            self.fallen += dt;
            return;
        }
        if self.paused || self.bag_open {
            return;
        }
        self.evolve_wait -= dt;
        if self.evolving() {
            self.evolve_age += dt;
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
        self.evolve_age = 0.0;
        self.player.roll_cd = (self.player.roll_cd - dt).max(0.0);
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
        let mut want = Vec2::ZERO;
        if dir != Vec2::ZERO {
            self.player.move_target = None;
            want = dir.normalize() * pace;
        } else if is_mouse_button_down(MouseButton::Right) {
            self.player.move_target = Some(clamp_world(mouse_world));
        }
        if let Some(target) = self.player.move_target {
            let to = target - self.player.pos;
            if to.length() < 10.0 {
                self.player.move_target = None;
            } else {
                // Slow down over the last few steps instead of stopping dead.
                want = to.normalize() * (to.length() / 40.0).clamp(0.35, 1.0);
            }
        }
        if want != Vec2::ZERO {
            self.player.facing = want.normalize();
        }
        if thumbs.pressed[touch::DODGE] || is_key_pressed(KeyCode::LeftShift) || is_key_pressed(KeyCode::C) {
            self.dodge(want);
        }
        if self.player.roll > 0.0 {
            self.player.roll = (self.player.roll - dt).max(0.0);
            // Fast off the mark, easing out at the end.
            let k = 0.45 + 0.75 * (self.player.roll / ROLL);
            self.player.vel = self.player.roll_dir * ROLL_SPEED * k;
            self.player.facing = self.player.roll_dir;
            if self.trail.last().is_none_or(|t| t.0.distance(self.player.pos) > 26.0) {
                let pose = self.hero_pose();
                self.trail.push((self.player.pos, pose, 0.0));
            }
        } else {
            // Quick to start, quicker to stop: weighty, but never sluggish.
            let grip = if want == Vec2::ZERO { 18.0 } else { 13.0 };
            let goal = want * speed;
            let v = self.player.vel;
            self.player.vel = v + (goal - v) * (dt * grip).min(1.0);
        }
        let next = clamp_world(self.player.pos + self.player.vel * dt);
        self.player.pos = keep_out(&self.monuments, next, 18.0);
        let pace = self.player.vel.length();
        self.player.moving = pace > 28.0 && self.player.pos != before;
        self.wake_timer -= dt;
        self.step_timer -= dt;
        if self.player.moving {
            self.player.anim += dt * pace / 17.0;
            if dungeon::in_water(self.player.pos) {
                if self.wake_timer <= 0.0 {
                    self.wake_timer = 0.16;
                    self.wakes.push((self.player.pos, 0.0));
                }
            } else if self.step_timer <= 0.0 {
                self.step_timer = 0.22;
                let back = self.player.vel.normalize_or_zero() * -18.0;
                self.puff(self.player.pos + back * 0.5, back);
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
        let attacking = self.player.roll <= 0.0 && (thumbs.attack
            || is_key_down(KeyCode::J)
            || (!thumbs.active && is_mouse_button_down(MouseButton::Left)));
        if attacking && self.player.attack_cd <= 0.0 {
            self.primary_attack(aim, nearest.map(|(d, _)| d));
        }

        // ---- skills / ultimate / potion
        if is_key_pressed(KeyCode::Q) { self.try_skill(0, mouse_world); }
        if is_key_pressed(KeyCode::E) { self.try_skill(1, mouse_world); }
        if is_key_pressed(KeyCode::R) { self.try_skill(2, mouse_world); }
        if is_key_pressed(KeyCode::F) { self.try_skill(3, mouse_world); }
        for slot in 0..4 {
            if thumbs.pressed[slot + 1] {
                let at = self.thumb_target(slot);
                self.try_skill(slot, at);
            }
        }
        if let Some((slot, left)) = self.queued.take() {
            if self.player.skill_cds[slot] <= 0.0 && self.player.roll <= 0.0 {
                let at = if thumbs.active { self.thumb_target(slot) } else { mouse_world };
                self.cast_skill(slot, at);
            } else if left > dt {
                self.queued = Some((slot, left - dt));
            }
        }
        if (is_key_pressed(KeyCode::Space) || thumbs.pressed[touch::ULT]) && self.player.ult >= 100.0 {
            self.player.ult = 0.0;
            self.player.ult_timer = self.player.ult_secs();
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
                    if !e.boss && !e.elite {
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

        self.update_foes(dt);
        self.crowd();
        for e in self.enemies.iter_mut() {
            e.pos = keep_out(&self.monuments, e.pos, e.radius * 0.7);
        }
        if self.dead {
            return;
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
        for d in self.dust.iter_mut() {
            d.0 += d.1 * dt;
            d.2 += dt;
        }
        self.dust.retain(|d| d.2 < 0.6);
        for t in self.trail.iter_mut() {
            t.2 += dt;
        }
        self.trail.retain(|t| t.2 < 0.28);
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
        for p in self.shots.iter().take(10) {
            lights.add(p.pos, Color::new(0.75, 0.30, 0.08, 1.0), 130.0);
        }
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
        self.works.lights(&mut lights, self.player.color(), self.player.pos);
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
        let color = self.player.color();
        self.works.draw_floor(&view, color);
        for d in &self.dangers {
            d.draw(&view);
        }
        for &(p, _, age) in &self.dust {
            let k = age / 0.6;
            let s = view.screen(p) + vec2(0.0, 12.0 - k * 9.0);
            let c = lights.lit(Color::new(0.75, 0.68, 0.60, 0.34 * (1.0 - k)), p);
            draw_ellipse(s.x, s.y, 6.0 + k * 13.0, 4.0 + k * 8.0, 0.0, c);
        }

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
        for s in &self.shots {
            s.draw(&view);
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
            self.draw_bag(&art.cast);
        } else if self.evolving() {
            self.draw_powers();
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
        let swing = match e.mood {
            // Weapon drawn back while winding up, then thrown forward.
            Mood::Wind(_) => 0.12,
            Mood::Rush { .. } => 0.55,
            Mood::Chase if e.attack_cd > 0.0 && since < 0.35 => (since / 0.35).clamp(0.01, 1.0),
            Mood::Chase => 0.0,
        };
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
        for (i, m) in self.monuments.iter().enumerate() {
            if view.sees(m.pos, 190.0) {
                // Flat things go under anyone standing on them.
                order.push((m.pos.y - if m.radius > 0.0 { 0.0 } else { 40.0 }, Figure::Monument(i)));
            }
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
                Figure::Monument(i) => {
                    let m = &self.monuments[i];
                    m.draw(cast, view, lights.at(m.pos), player.pos);
                }
                Figure::Minion(i) => self.works.minions[i].draw(cast, view, lights, self.time),
                Figure::Hero => {
                    let pose = self.hero_pose();
                    let light = lights.at(player.pos);
                    // Lean into the blow.
                    let heave = if player.step == 2 { 13.0 } else { 7.0 };
                    let lean = vec2(player.facing.x, player.facing.y * 0.82) * ((pose.swing * std::f32::consts::PI).sin() * heave);
                    for (at, pose, age) in &self.trail {
                        let feet = view.screen(*at) + vec2(0.0, 18.0);
                        let c = player.color();
                        cast.hero(player.class, feet, HERO_SIZE, [c.r, c.g, c.b], *pose, 0.45 * (1.0 - age / 0.28));
                    }
                    self.draw_aura(hero_feet, false);
                    // Low and stretched while rolling.
                    let tuck = if player.roll > 0.0 { vec2(0.0, 6.0) } else { Vec2::ZERO };
                    let size = if player.roll > 0.0 { HERO_SIZE * 0.86 } else { HERO_SIZE };
                    cast.hero(player.class, hero_feet + lean + tuck, size, light, pose, 1.0);
                    self.draw_aura(hero_feet, true);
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

    /// The marks of an evolved hero: a ring of light, then rising motes, then wings of flame.
    fn draw_aura(&self, feet: Vec2, front: bool) {
        let form = self.player.form();
        if form == 0 || self.dead {
            return;
        }
        let c = self.player.color();
        let t = self.time;
        if !front {
            glow(feet, 62.0 + 9.0 * form as f32, 34.0 + 5.0 * form as f32, alpha(c, 0.20 + 0.06 * form as f32));
            let mut b = Batch::new(None);
            let r = vec2(38.0, 21.0) * (1.0 + 0.10 * form as f32);
            ring(&mut b, feet, r, r + vec2(2.5, 1.6), alpha(c, 0.75), alpha(c, 0.15));
            b.flush();
            for i in 0..form * 3 {
                let a = t * 1.2 + i as f32 * TAU / (form * 3) as f32;
                let p = feet + vec2(a.cos() * r.x, a.sin() * r.y);
                draw_poly(p.x, p.y, 4, 4.5, 0.0, alpha(WHITE, 0.85));
            }
            if form >= 3 {
                glow(feet + vec2(0.0, -62.0), 74.0, 86.0, alpha(c, 0.32 + 0.08 * (t * 3.0).sin()));
            }
        } else if form >= 2 {
            for i in 0..8 * (form - 1) {
                let h = crate::art::hash(i as i32, 77);
                let u = |n| crate::art::unit(h, n);
                let k = (t * (0.5 + u(1) * 0.5) + u(2)).fract();
                let x = (u(3) - 0.5) * 66.0 + (t * 2.0 + u(4) * 6.0).sin() * 5.0;
                draw_circle(feet.x + x, feet.y - k * 112.0, 2.6 * (1.0 - k) + 0.6, alpha(c, 0.9 * (1.0 - k)));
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
