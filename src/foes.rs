//! What monsters do besides walk: thrown fire, pounces, ground slams and the
//! boss's patterns. Everything heavy is shown on the floor before it lands.

use macroquad::prelude::*;

use crate::actors::Foe;
use crate::art::{GOLD, alpha, blast, decal, draw_line, fire, glow, mix, patch, ring, stamp, unit, EMBER, GLOW, RUNE, SCORCH, SHADE, SOLID};
use crate::boons::{Blessing, Boon};
use crate::combat::turned;
use crate::dungeon::{View, SQUASH};
use crate::enemy::Affix;
use crate::fx::{burst, streak, Effect, FloatText, Shape};
use crate::game::{foe_size, Game, TAU};
use crate::map::Ground;
use crate::sound::Sfx;
use crate::stones::Stone;
use crate::zones::{theme, Liquid};

/// The share of its life a bloodfed monster wins back with each blow that lands. At 0.03 it outran
/// much of what a strong hero could deal, and one elite took a minute instead of 20 to 30 seconds.
const BLOOD: f32 = 0.012;
/// No single blow may take more than this share of the hero's life.
pub const WORST_HIT: f32 = 0.18;
const RED_HOT: Color = Color::new(1.0, 0.22, 0.10, 1.0);

/// What a monster is in the middle of.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mood {
    #[default]
    Chase,
    /// Drawing back before an attack: seconds left.
    Wind(f32),
    /// Hurtling in a straight line: seconds left, and whether it has hit yet.
    Rush { left: f32, dir: Vec2, speed: f32, hit: bool },
}

/// The light in the cracks that hammers and chains leave.
const SLAG: Color = Color::new(1.0, 0.45, 0.10, 1.0);
/// And of the drowned and the glass.
const TIDE: Color = Color::new(0.20, 0.90, 1.0, 1.0);
/// How far a drowned acolyte's lantern mends its fellows, and how much of their life it gives back.
const MENDS: (f32, f32) = (420.0, 0.12);

/// A patch of floor about to be struck.
#[derive(Default)]
pub struct Danger {
    pub pos: Vec2,
    /// For a charge, where the lane ends.
    pub to: Option<Vec2>,
    pub radius: f32,
    pub age: f32,
    pub delay: f32,
    pub damage: f32,
    /// Lightning falls here instead of a blow.
    pub bolt: bool,
    /// A colour of its own, for the rites of the painted places.
    pub tint: Option<Color>,
    /// Spat poison: it leaves a pool behind.
    pub venom: bool,
}

/// The colour of what is in Oz Jacobson's bottles; nothing else is marked with it.
pub const BEER: Color = Color::new(1.0, 0.66, 0.14, 1.0);
/// How long a bottle over the head keeps a hero unsteady.
const WOOZY: f32 = 1.4;

/// Burning ground.
pub struct Blaze {
    pub pos: Vec2,
    pub radius: f32,
    pub left: f32,
    pub salt: u32,
    /// A pool of poison rather than fire.
    pub venom: bool,
}

impl Blaze {
    pub fn draw_floor(&self, view: &View) {
        let k = (self.left * 2.0).min(1.0);
        let s = view.screen(self.pos);
        decal(SCORCH, s, vec2(self.radius, self.radius) * 1.3, self.salt as f32, alpha(WHITE, 0.6 * k), 0.0, 0.0);
        let c = if self.venom { Color::new(0.35, 0.95, 0.10, 0.75 * k) } else { Color::new(1.0, 0.36, 0.08, 0.65 * k) };
        decal(GLOW, s, vec2(self.radius, self.radius) * 1.5, 0.0, c, 1.0, 0.2);
        if self.venom {
            ring(s, Vec2::ZERO, vec2(self.radius, self.radius * SQUASH), alpha(c, 0.35 * k), alpha(c, 0.10 * k));
        }
    }
    pub fn draw_air(&self, view: &View) {
        let k = (self.left * 2.0).min(1.0);
        if self.venom {
            for i in 0..5u32 {
                let a = unit(self.salt, i) * TAU;
                let p = view.screen(self.pos + vec2(a.cos(), a.sin()) * self.radius * 0.7 * unit(self.salt, i + 5));
                let rise = (view.time * 0.9 + unit(self.salt, i + 9)).fract();
                glow(p - vec2(0.0, 22.0 * rise), 7.0, 7.0, Color::new(0.55, 1.0, 0.20, 0.8 * k * (1.0 - rise)));
            }
            return;
        }
        for i in 0..3u32 {
            let a = unit(self.salt, i) * TAU;
            let p = view.screen(self.pos + vec2(a.cos(), a.sin()) * self.radius * 0.55 * unit(self.salt, i + 5));
            let half = vec2(15.0, 30.0) * (0.7 + 0.5 * unit(self.salt, i + 9)) * k;
            stamp(fire(view.time, self.salt + i * 7), p - vec2(0.0, half.y - 6.0), half, 0.0, Color::new(1.0, 0.44, 0.10, k), 1.0, 1.0);
        }
    }
}

impl Danger {
    pub fn covers(&self, p: Vec2) -> bool {
        match self.to {
            None => p.distance(self.pos) < self.radius,
            Some(to) => {
                let way = (to - self.pos).normalize_or_zero();
                let on = (p - self.pos).dot(way).clamp(0.0, self.pos.distance(to));
                p.distance(self.pos + way * on) < self.radius
            }
        }
    }

    /// Its edge once more, over every spell and flash, so that no glare can hide it.
    pub fn draw_edge(&self, view: &View) {
        let t = (self.age / self.delay).clamp(0.0, 1.0);
        let c = if let Some(c) = self.tint { c } else if self.bolt { SKYBLUE } else if self.venom { LIME } else { Color::new(1.0, 0.16, 0.08, 1.0) };
        let dark = Color::new(0.05, 0.0, 0.0, 0.75);
        let ways: Vec<Vec2> = match self.to {
            None => (0..=40).map(|i| {
                let a = i as f32 / 40.0 * std::f32::consts::TAU;
                self.pos + vec2(a.cos(), a.sin()) * self.radius
            }).collect(),
            Some(to) => {
                let side = (to - self.pos).normalize_or_zero().perp() * self.radius;
                vec![self.pos + side, to + side, to - side, self.pos - side, self.pos + side]
            }
        };
        for (wide, c) in [(7.0, dark), (3.5, alpha(mix(c, WHITE, 0.25 * t), 0.75 + 0.25 * t))] {
            for w in ways.windows(2) {
                let (a, z) = (view.screen(w[0]), view.screen(w[1]));
                draw_line(a.x, a.y, z.x, z.y, wide, c);
            }
        }
    }

    pub fn draw(&self, view: &View) {
        let t = (self.age / self.delay).clamp(0.0, 1.0);
        let beat = 0.75 + 0.25 * (self.age * 16.0).sin();
        let hot = if let Some(c) = self.tint {
            c
        } else if self.bolt {
            Color::new(0.35, 0.62, 1.0, 1.0)
        } else if self.venom {
            Color::new(0.45, 0.95, 0.12, 1.0)
        } else {
            RED_HOT
        };
        match self.to {
            None => {
                let s = view.screen(self.pos);
                let r = vec2(self.radius, self.radius * SQUASH);
                decal(GLOW, s, vec2(self.radius, self.radius) * 1.35, 0.0, alpha(hot, 0.45), 1.0, 0.0);
                decal(RUNE, s, vec2(self.radius, self.radius), self.age * 0.9, alpha(hot, 0.35 + 0.45 * t), 1.0, 0.3 * t);
                ring(s, Vec2::ZERO, r * t, alpha(hot, 0.12), alpha(hot, 0.42));
                let rim = if self.tint.is_some() { mix(hot, WHITE, 0.4) } else if self.bolt { SKYBLUE } else if self.venom { LIME } else { ORANGE };
                ring(s, r * 0.965, r * 1.015, alpha(rim, 0.95 * beat), alpha(hot, 0.4));
            }
            Some(to) => {
                let side = (to - self.pos).normalize_or_zero().perp() * self.radius;
                let near = self.pos.lerp(to, t);
                let lane = |a: Vec2, z: Vec2, k: f32| {
                    let c = alpha(hot, k);
                    patch(SOLID, [a + side, z + side, z - side, a - side].map(|p| view.screen(p)), [c; 4], 0.0, 0.0);
                };
                lane(self.pos, to, 0.20);
                lane(self.pos, near, 0.26);
                for k in [-1.0, 1.0] {
                    let (a, z) = (view.screen(self.pos + side * k), view.screen(to + side * k));
                    draw_line(a.x, a.y, z.x, z.y, 3.0, alpha(self.tint.unwrap_or(ORANGE), 0.9 * beat));
                }
            }
        }
    }
}

/// Fire thrown by a monster.
pub struct Shot {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub damage: f32,
    /// A cultist's green fire.
    pub venom: bool,
}

impl Shot {
    pub fn draw(&self, view: &View) {
        let floor = view.screen(self.pos);
        let s = floor + vec2(0.0, -26.0);
        let d = vec2(self.vel.x, self.vel.y * SQUASH).normalize_or_zero();
        let c = if self.venom { Color::new(0.42, 1.0, 0.22, 1.0) } else { Color::new(1.0, 0.42, 0.10, 1.0) };
        stamp(SHADE, floor + vec2(0.0, 5.0), vec2(15.0, 7.0), 0.0, alpha(WHITE, 0.45), 0.0, 0.0);
        decal(GLOW, floor, vec2(46.0, 46.0), 0.0, alpha(c, 0.45), 1.0, 0.0);
        streak(s - d * 66.0, s, 17.0, c, 1.0);
        glow(s, 40.0, 40.0, alpha(c, 0.8));
        stamp(blast(0.12 + 0.10 * (view.time * 9.0 + self.pos.x * 0.01).fract()), s, vec2(30.0, 30.0), view.time * 5.0, c, 1.0, 1.0);
        stamp(EMBER, s, vec2(15.0, 15.0), 0.0, c, 1.0, 1.0);
    }
}

impl Game {
    /// Moves every monster, runs its attacks and applies what lands on the hero.
    pub fn update_foes(&mut self, dt: f32) {
        let ppos = self.player.pos;
        let pvel = self.player.vel;
        let worst = self.player.max_hp * WORST_HIT;
        let mut hurt = 0.0;
        let mut blows = 0;
        let map = &self.map;
        let mut escaped = Vec::new();
        let mut mended = Vec::new();
        for (n, e) in self.enemies.iter_mut().enumerate() {
            e.attack_cd = (e.attack_cd - dt).max(0.0);
            e.special_cd = (e.special_cd - dt).max(0.0);
            e.slow = (e.slow - dt).max(0.0);
            e.flash = (e.flash - dt).max(0.0);
            e.stagger = (e.stagger - dt).max(0.0);
            if e.fall(dt) {
                self.effects.push(Effect::new(Shape::Smoke { size: 40.0 }, e.pos, Color::new(0.55, 0.50, 0.48, 0.6)));
            }
            // The greatest are let through where they would be wedged.
            let body = (e.radius * 0.7).min(40.0);
            let shoved = e.knockback.length();
            if shoved > 4.0 {
                let to = e.pos + e.knockback * dt;
                if shoved > 150.0 && !e.elite && !e.boss && e.thief.is_none() && map.depth(to) > -2.0 {
                    // Over the edge: pools are deadlier than blades.
                    e.hp = 0.0;
                    e.pos = to;
                    let liquid = theme(map.zone_at(to)).liquid;
                    let (word, c) = match liquid {
                        Liquid::Lava => ("BURNED!", ORANGE),
                        Liquid::Venom => ("DISSOLVED!", LIME),
                        Liquid::Sand | Liquid::Tar => ("SWALLOWED!", GOLD),
                        _ => ("DROWNED!", SKYBLUE),
                    };
                    self.texts.push(FloatText { pos: to - vec2(0.0, 34.0), text: word.to_owned(), life: 1.1, color: c });
                    self.effects.push(Effect::new(Shape::Blast { radius: 62.0 }, to + e.knockback.normalize_or_zero() * 26.0, theme(map.zone_at(to)).pool));
                    self.sfx.push(Sfx::Smash);
                    continue;
                }
                e.pos = map.slide(to, body);
            }
            e.knockback *= (1.0 - dt * 8.0).max(0.0);
            if !e.awake {
                continue;
            }
            if e.stagger > 0.0 {
                // A solid hit interrupts whatever a lesser monster was about to do.
                e.mood = Mood::Chase;
                continue;
            }
            let to = ppos - e.pos;
            let dist = to.length();
            let dir = to.normalize_or_zero();
            let kind = e.kind;
            if let Some(left) = &mut e.thief {
                // Run for whichever way leads furthest from the hero.
                *left -= dt;
                if *left <= 0.0 {
                    escaped.push(n);
                    continue;
                }
                e.think -= dt;
                if e.think <= 0.0 || e.pos.distance(e.step) < 24.0 {
                    e.think = 0.35;
                    let score = |p: Vec2| map.trek(&self.flow, p).unwrap_or(0.0) + p.distance(ppos) * 0.5;
                    let ways = (0..12).map(|i| {
                        let a = TAU * i as f32 / 12.0;
                        map.trace(e.pos, e.pos + vec2(a.cos(), a.sin()) * 190.0, 14.0)
                    });
                    e.step = ways.max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(e.pos);
                }
                let way = (e.step - e.pos).normalize_or_zero();
                let k = if e.slow > 0.0 { 0.55 } else { 1.0 };
                e.vel += (way * e.speed * k - e.vel) * (dt * 8.0).min(1.0);
                e.pos = map.slide(e.pos + e.vel * dt, body);
                continue;
            }
            match e.mood {
                Mood::Wind(left) if left > dt => {
                    e.mood = Mood::Wind(left - dt);
                    continue;
                }
                Mood::Wind(_) => {
                    e.mood = Mood::Chase;
                    // What a great one throws is harder to step out of than a slam, so it bites less.
                    let bite = if e.elite { 0.60 } else { 1.0 };
                    match kind {
                        // Whatever kind it is, a Guardian fights as one.
                        k if e.boss && k.attack(e.pattern) == 1 => {
                            e.mood = Mood::Rush { left: 0.60, dir: e.aim, speed: 860.0, hit: false };
                            self.sfx.push(Sfx::Dash);
                        }
                        k if e.boss && k.attack(e.pattern) == 0 => {}
                        Foe::Imp if !e.boss => {
                            self.shots.push(Shot { pos: e.pos + dir * 20.0, vel: dir * 330.0, life: 1.7, damage: e.damage * 0.8 * bite, venom: false });
                            self.sfx.push(Sfx::Bolt);
                        }
                        Foe::Cultist if !e.boss => {
                            // A fan of three, with room to step between them.
                            for side in [-0.30, 0.0, 0.30] {
                                let d = turned(dir, side);
                                self.shots.push(Shot { pos: e.pos + d * 24.0, vel: d * 265.0, life: 2.0, damage: e.damage * 0.7 * bite, venom: true });
                            }
                            self.sfx.push(Sfx::Bolt);
                        }
                        // It spits and pounces by turns; the spit is already on its way.
                        Foe::Spider if !e.boss && e.pattern % 2 == 1 => e.mood = Mood::Rush { left: 0.40, dir, speed: 500.0, hit: false },
                        // A pounce from much further off than her young can manage.
                        Foe::Broodmother if !e.boss && e.pattern % 2 == 1 => e.mood = Mood::Rush { left: 0.42, dir, speed: 600.0, hit: false },
                        Foe::Priest if !e.boss => {
                            // Five candle flames, slow enough to walk between.
                            for side in [-0.56, -0.28, 0.0, 0.28, 0.56] {
                                let d = turned(dir, side);
                                self.shots.push(Shot { pos: e.pos + d * 34.0, vel: d * 225.0, life: 2.4, damage: e.damage * 0.8 * bite, venom: false });
                            }
                            self.sfx.push(Sfx::Bolt);
                        }
                        Foe::Acolyte if !e.boss && e.pattern % 2 == 1 => mended.push(e.pos),
                        Foe::Goatman if !e.boss => {
                            // Down the lane it marked on the floor.
                            e.mood = Mood::Rush { left: 0.32, dir: e.aim, speed: 640.0, hit: false };
                            self.sfx.push(Sfx::Dash);
                        }
                        _ if e.boss => {
                            // A full ring, then two rings with the gaps swapped.
                            let rings = if kind.attack(e.pattern) == 3 { 2 } else { 1 };
                            for ring in 0..rings {
                                for i in 0..16 {
                                    let a = TAU * (i as f32 + 0.5 * ring as f32) / 16.0 + e.pattern as f32 * 0.2;
                                    let d = vec2(a.cos(), a.sin());
                                    self.shots.push(Shot { pos: e.pos + d * 40.0, vel: d * (260.0 - 70.0 * ring as f32), life: 2.6, damage: e.damage * 0.9, venom: matches!(kind, Foe::Hag | Foe::Spider | Foe::Cultist | Foe::Sythra) });
                                }
                            }
                            self.sfx.push(Sfx::Volley);
                        }
                        _ => {}
                    }
                    continue;
                }
                Mood::Rush { left, dir, speed, hit } => {
                    let goal = e.pos + dir * speed * dt;
                    let at = map.slide(goal, body);
                    // Running into a wall or a pillar ends the charge; a boss is left dazed.
                    let crash = at.distance(goal) > speed * dt * 0.6;
                    e.pos = at;
                    let touching = dist < e.radius + 24.0;
                    if touching && !hit && !e.boss {
                        hurt += (e.damage * if e.elite { 0.6 } else { 0.9 }).min(worst);
                        blows += 1;
                    }
                    e.mood = if left > dt && !crash { Mood::Rush { left: left - dt, dir, speed, hit: hit || touching } } else { Mood::Chase };
                    if crash && e.boss {
                        e.stagger = 1.6;
                        e.special_cd = e.special_cd.max(2.4);
                        self.sfx.push(Sfx::Slam);
                        self.feel.quake(13.0);
                        self.effects.push(Effect::new(Shape::Slam { radius: 120.0 }, at + dir * 40.0, GOLD));
                        self.texts.push(FloatText { pos: at - vec2(0.0, 150.0), text: "DAZED!".to_owned(), life: 1.4, color: GOLD });
                    }
                    continue;
                }
                Mood::Chase => {}
            }
            e.affix_cd -= dt;
            if e.affix_cd <= 0.0 && !e.affixes.is_empty() {
                e.affix_cd = 0.45;
                if e.is(Affix::Molten) && e.vel.length() > 30.0 && self.blazes.len() < 40 {
                    self.blazes.push(Blaze { pos: e.pos, radius: 34.0, left: 3.2, salt: (e.pos.x + e.pos.y * 7.0) as u32, venom: false });
                }
                if e.is(Affix::Stormcaller) && dist < 620.0 {
                    e.affix_cd = 2.6;
                    for k in 0..2 {
                        let pos = map.throw(ppos, ppos + pvel * (0.45 * k as f32));
                        self.dangers.push(Danger { pos, to: None, radius: 68.0, age: 0.0, delay: 0.85 + 0.35 * k as f32, damage: (e.damage * 1.2).min(worst), bolt: true, tint: None, venom: false });
                    }
                }
            }
            if e.special_cd <= 0.0 && map.sight(e.pos, ppos) {
                let ready = match kind {
                    _ if e.boss => (dist < 520.0).then_some((0.95, if e.hp < e.max_hp * 0.4 { 2.7 } else { 3.8 })),
                    Foe::Imp => (110.0..340.0).contains(&dist).then_some((0.45, 2.8)),
                    Foe::Spider => (80.0..270.0).contains(&dist).then_some((0.45, 3.4)),
                    Foe::Goatman => (70.0..230.0).contains(&dist).then_some((0.55, 3.6)),
                    Foe::Cultist => (60.0..430.0).contains(&dist).then_some((0.70, 3.0)),
                    Foe::Skeleton if !e.elite => None,
                    Foe::Thief => None,
                    Foe::Broodmother => (90.0..330.0).contains(&dist).then_some((0.60, 3.6)),
                    Foe::Priest => (60.0..430.0).contains(&dist).then_some((0.80, 3.2)),
                    Foe::Acolyte => (dist < 430.0).then_some((0.90, 3.4)),
                    Foe::Revenant => (60.0..360.0).contains(&dist).then_some((0.85, 3.8)),
                    Foe::Furnace => (dist < 230.0).then_some((0.95, 4.2)),
                    Foe::Chained => (dist < 330.0).then_some((0.90, 4.2)),
                    // He plants his feet and chops, wide and slow.
                    Foe::Orc => (dist < 135.0).then_some((0.70, 3.6)),
                    // Brutes and the great skeletons bring their weight down.
                    Foe::Brute | Foe::RiftBrute | Foe::Troll | Foe::Skeleton => (dist < 170.0).then_some((0.95, 4.2)),
                    _ => None,
                };
                if let Some((wind, rest)) = ready {
                    // Elites of the quicker kinds take longer between attacks, about as long as a brute.
                    let rest = if e.elite { f32::max(rest, 4.4) } else { rest };
                    // Monsters of a pack should not all act on the same beat.
                    e.special_cd = rest * (0.85 + (e.speed * 7.31).fract() * 0.4) + wind;
                    e.mood = Mood::Wind(wind);
                    e.pattern = e.pattern.wrapping_add(1);
                    let blow = |pos: Vec2, radius: f32, delay: f32, k: f32| Danger {
                        pos: map.throw(ppos, pos), to: None, radius, age: 0.0, delay, damage: (e.damage * k).min(worst), bolt: false, tint: None, venom: false,
                    };
                    if e.boss {
                        match kind.attack(e.pattern) {
                            0 => {
                                for (i, delay) in [0.95, 1.30, 1.65].into_iter().enumerate() {
                                    self.dangers.push(blow(ppos + pvel * (0.35 * i as f32), 100.0, delay, 2.0));
                                }
                            }
                            1 => {
                                e.aim = dir;
                                let to = map.throw(e.pos, e.pos + dir * 520.0);
                                // As wide as whoever comes down it.
                                self.dangers.push(Danger { to: Some(to), pos: e.pos, ..blow(e.pos, 62.0f32.max(e.radius * 0.95), wind + 0.12, 2.4) });
                            }
                            _ => {}
                        }
                    } else if kind == Foe::Goatman {
                        // Only the warning: the lunge itself does the harm.
                        e.aim = dir;
                        let to = map.throw(e.pos, e.pos + dir * 205.0);
                        self.dangers.push(Danger { to: Some(to), pos: e.pos, ..blow(e.pos, 26.0, wind, 0.0) });
                    } else if kind == Foe::Spider && e.pattern % 2 == 0 {
                        self.dangers.push(Danger { venom: true, ..blow(ppos + pvel * 0.3, 60.0, 0.85, 0.8) });
                    } else if kind == Foe::Broodmother && e.pattern % 2 == 0 {
                        // Three gouts at once: where the hero is going, and to either side.
                        let side = dir.perp() * 130.0;
                        for (off, late) in [(Vec2::ZERO, 0.0), (side, 0.18), (-side, 0.36)] {
                            self.dangers.push(Danger { venom: true, ..blow(ppos + pvel * 0.3 + off, 62.0, 0.95 + late, 0.8) });
                        }
                    } else if kind == Foe::Acolyte && e.pattern % 2 == 0 {
                        // The drowned reach up: once where the hero is, once where they are going.
                        for (far, late) in [(0.0, 0.0), (0.7, 0.45)] {
                            self.dangers.push(Danger { tint: Some(TIDE), ..blow(ppos + pvel * far, 70.0, 0.95 + late, 1.0) });
                        }
                    } else if kind == Foe::Revenant {
                        // Three splinters of glass, with room between them.
                        for side in [-0.36, 0.0, 0.36] {
                            let to = map.throw(e.pos, e.pos + turned(dir, side) * 380.0);
                            self.dangers.push(Danger { to: Some(to), pos: e.pos, tint: Some(TIDE), ..blow(e.pos, 28.0, wind, 1.3) });
                        }
                    } else if kind == Foe::Furnace {
                        // The hammer comes down, and by turns the floor splits beyond it.
                        self.dangers.push(blow(e.pos + dir * dist.min(110.0), 115.0, wind, 1.7));
                        if e.pattern % 2 == 0 {
                            let to = map.throw(e.pos, e.pos + dir * 460.0);
                            self.dangers.push(Danger { to: Some(to), pos: e.pos, tint: Some(SLAG), ..blow(e.pos, 40.0, wind + 0.45, 1.2) });
                        }
                    } else if kind == Foe::Chained {
                        // The ball goes out along its chain.
                        let to = map.throw(e.pos, e.pos + dir * 370.0);
                        self.dangers.push(Danger { to: Some(to), pos: e.pos, tint: Some(SLAG), ..blow(e.pos, 54.0, wind, 1.7) });
                    } else if kind == Foe::Orc && e.pattern % 2 == 1 {
                        // Every other time he reaches for a bottle, and it is meant for the hero's head.
                        let over = map.throw(e.pos, e.pos + dir * dist.min(105.0));
                        self.dangers.push(Danger { tint: Some(BEER), ..blow(over, 52.0, wind, 1.0) });
                        let hand = e.kind.height(foe_size(e.radius));
                        self.effects.push(Effect { life: wind, ..Effect::new(Shape::Bottle { to: over, hand }, e.pos, BEER) });
                    } else if kind == Foe::Orc {
                        self.dangers.push(blow(e.pos + dir * dist.min(72.0), 78.0, wind, 1.25));
                    } else if kind.brute() || matches!(kind, Foe::Troll | Foe::Skeleton) {
                        self.dangers.push(blow(e.pos + dir * dist.min(80.0), 105.0, wind, 1.7));
                    }
                    continue;
                }
            }
            // A cultist holds its ground at a distance it likes, while it can see the hero.
            let stands_off = !e.boss && matches!(kind, Foe::Cultist | Foe::Priest | Foe::Acolyte) && (150.0..300.0).contains(&dist) && map.sight(e.pos, ppos);
            if stands_off {
                e.vel = Vec2::ZERO;
            } else if dist > e.radius + 22.0 {
                e.think -= dt;
                if e.think <= 0.0 {
                    // Straight at the hero when the way is clear, else along the floor's paths.
                    e.think = 0.16 + (e.speed * 0.37).fract() * 0.10;
                    e.step = if dist < 760.0 && map.walkable(e.pos, ppos, body.min(18.0)) {
                        ppos
                    } else {
                        map.follow(&self.flow, e.pos, body).unwrap_or(ppos)
                    };
                }
                if e.step.distance(e.pos) < 14.0 {
                    e.think = 0.0;
                }
                let way = (if e.step.distance(ppos) < 40.0 { ppos } else { e.step } - e.pos).normalize_or_zero();
                let k = if e.slow > 0.0 { 0.45 } else { 1.0 };
                // What is underfoot slows and slides them as it does the hero.
                let (k, grip) = match map.ground(e.pos) {
                    Some(Ground::Shallows) => (k * 0.78, 7.0),
                    Some(Ground::Ice) => (k, 1.8),
                    _ => (k, 7.0),
                };
                // Ease into a run instead of snapping to full speed.
                e.vel += (way * e.speed * k - e.vel) * (dt * grip).min(1.0);
                e.pos = map.slide(e.pos + e.vel * dt, body);
            } else {
                e.vel = Vec2::ZERO;
                if e.attack_cd <= 0.0 {
                    // The boss hits harder than the pack, but less often.
                    e.attack_cd = if e.boss { 1.8 } else { 0.85 };
                    hurt += e.damage.min(worst);
                    blows += 1;
                    if e.is(Affix::Bloodfed) && self.player.roll <= 0.0 {
                        e.hp = (e.hp + e.max_hp * BLOOD).min(e.max_hp);
                        self.effects.push(Effect::new(Shape::Soul, e.pos, Affix::Bloodfed.color()));
                    }
                }
            }
        }
        for from in mended {
            // Its lantern flares, and whoever of its own stands in the light is mended. Never
            // a Guardian: that fight is not to be made longer.
            self.effects.push(Effect::new(Shape::Nova { radius: MENDS.0 * 0.6 }, from, TIDE));
            self.sfx.push(Sfx::Bless);
            for e in self.enemies.iter_mut().filter(|e| !e.boss && e.hp > 0.0 && e.hp < e.max_hp && e.pos.distance(from) < MENDS.0) {
                let gain = (e.max_hp * MENDS.1).min(e.max_hp - e.hp);
                e.hp += gain;
                self.texts.push(FloatText { pos: e.pos - vec2(0.0, e.radius * 3.0), text: format!("+{gain:.0}"), life: 0.9, color: TIDE });
            }
        }
        for n in escaped.into_iter().rev() {
            let e = self.enemies.swap_remove(n);
            self.effects.push(Effect::new(Shape::Pillar, e.pos, GOLD));
            self.effects.push(Effect::new(Shape::Smoke { size: 70.0 }, e.pos, Color::new(0.6, 0.5, 0.3, 0.8)));
            self.banner = "THE THIEF GOT AWAY".to_owned();
            self.banner_timer = 1.6;
        }

        for d in self.dangers.iter_mut() {
            d.age += dt;
        }
        let landed: Vec<Danger> = {
            let (done, waiting) = std::mem::take(&mut self.dangers).into_iter().partition(|d| d.age >= d.delay);
            self.dangers = waiting;
            done
        };
        let mut soaked = false;
        for d in landed {
            if d.damage <= 0.0 {
                continue;
            }
            if d.venom && self.blazes.len() < 40 {
                self.blazes.push(Blaze { pos: d.pos, radius: d.radius * 0.8, left: 2.6, salt: (d.pos.x + d.pos.y * 7.0) as u32, venom: true });
            }
            if d.covers(ppos) {
                hurt += d.damage;
                blows += 1;
            }
            if d.bolt {
                self.sfx.push(Sfx::Bolt);
                self.feel.quake(4.0);
                let sky = d.pos - vec2(-60.0, 620.0);
                self.effects.push(Effect::new(Shape::Bolt { to: d.pos }, sky, SKYBLUE));
                self.effects.push(Effect::new(Shape::Nova { radius: d.radius }, d.pos, SKYBLUE));
                continue;
            }
            if d.venom {
                self.sfx.push(Sfx::Bug);
                burst(&mut self.particles, d.pos, LIME, 16, 200.0);
                continue;
            }
            if d.tint == Some(BEER) {
                let caught = d.covers(ppos);
                soaked |= caught;
                self.sfx.push(Sfx::Bottle);
                self.feel.quake(4.0);
                self.effects.push(Effect::new(Shape::Suds, if caught { ppos } else { d.pos }, BEER));
                continue;
            }
            self.sfx.push(Sfx::Slam);
            self.feel.quake(7.0);
            if let Some(c) = d.tint {
                // A rite: the whole length of it goes up at once.
                let end = d.to.unwrap_or(d.pos);
                let n = (d.pos.distance(end) / (d.radius * 2.2)) as usize;
                for k in 0..=n {
                    let p = d.pos.lerp(end, k as f32 / n.max(1) as f32);
                    self.effects.push(Effect::new(Shape::Slam { radius: d.radius }, p, c));
                    burst(&mut self.particles, p, c, 9, 280.0);
                }
                continue;
            }
            if d.to.is_none() {
                self.effects.push(Effect::new(Shape::Slam { radius: d.radius }, d.pos, RED_HOT));
                burst(&mut self.particles, d.pos, RED_HOT, 18, 260.0);
            }
        }

        // Burning ground bites twice a second.
        self.scorch -= dt;
        for b in self.blazes.iter_mut() {
            b.left -= dt;
        }
        self.blazes.retain(|b| b.left > 0.0);
        if self.scorch <= 0.0 && self.blazes.iter().any(|b| b.pos.distance(ppos) < b.radius + 6.0) {
            self.scorch = 0.5;
            hurt += self.player.max_hp * 0.03;
            blows += 1;
        }

        for s in self.shots.iter_mut() {
            s.pos += s.vel * dt;
            s.life -= dt;
            if self.map.wall(s.pos) < 0.5 {
                s.life = 0.0;
                burst(&mut self.particles, s.pos, RED_HOT, 6, 160.0);
            } else if s.pos.distance(ppos) < 22.0 {
                if self.player.roll <= 0.0 {
                    s.life = 0.0;
                    hurt += s.damage.min(worst);
                    blows += 1;
                    burst(&mut self.particles, s.pos, RED_HOT, 10, 200.0);
                } else {
                    // Slipped through by a hair.
                    self.near_miss = true;
                }
            }
        }
        self.shots.retain(|s| s.life > 0.0);
        if blows > 0 {
            // Blows that land in the same instant count as one, so no moment takes more than one may.
            let before = self.player.hp;
            self.wound(hurt.min(worst));
            // A bottle that is rolled under or caught on a guard only makes a mess of the floor.
            if soaked && self.player.hp < before {
                self.player.woozy = WOOZY;
                self.texts.push(FloatText { pos: ppos + vec2(0.0, -128.0), text: "SMASHED!".to_owned(), life: 1.1, color: BEER });
            }
        }
        if std::mem::take(&mut self.near_miss) {
            self.perfect_dodge();
        }
    }

    /// Rolling clear of a blow at the last moment slows the world and readies a sure critical.
    fn perfect_dodge(&mut self) {
        let p = &mut self.player;
        if p.roll < crate::player::ROLL - 0.17 || p.graceful {
            return;
        }
        p.graceful = true;
        p.sure_crit = 1.8;
        p.charge_ult(12.0);
        self.feel.slow(0.55);
        self.sfx.push(Sfx::Bless);
        let at = p.pos;
        let c = p.color();
        self.texts.push(FloatText { pos: at + vec2(0.0, -80.0), text: "PERFECT!".to_owned(), life: 1.1, color: SKYBLUE });
        self.effects.push(Effect::new(Shape::Nova { radius: 120.0 }, at, c));
    }

    /// The hero takes damage, unless mid-dodge.
    fn wound(&mut self, damage: f32) {
        use crate::evolve::Perk;
        if self.player.roll > 0.0 {
            self.near_miss = true;
            return;
        }
        let Some(mut damage) = self.blocked(damage) else { return };
        let p = &mut self.player;
        if p.ward > 0.0 || p.blessed(Blessing::Stone) {
            damage *= 0.5;
        }
        damage *= 1.0 - 0.04 * p.boonf(Boon::ThickHide);
        if p.hp < p.max_hp * 0.5 {
            damage *= 1.0 - p.stone(Stone::BarrowMoss).unwrap_or(0.0) / 100.0;
        }
        if p.has(Perk::IronWill) {
            damage *= 0.85;
        }
        crate::pilot::taken(damage.min(p.hp.max(0.0)));
        p.hp -= damage;
        p.unhurt = 0.0;
        self.sfx.push(Sfx::Hurt);
        self.feel.hurt = 1.0;
        self.feel.quake(3.0);
        self.texts.push(FloatText { pos: p.pos + vec2(0.0, -42.0), text: format!("-{}", damage.ceil() as i32), life: 0.8, color: RED });
        if p.hp <= 0.0 && p.has(Perk::SecondWind) && !self.wind_spent {
            self.wind_spent = true;
            p.hp = p.max_hp * 0.30;
            p.ward = p.ward.max(2.0);
            self.banner = "SECOND WIND".to_owned();
            self.banner_timer = 1.5;
            self.effects.push(Effect::new(Shape::Pillar, p.pos, GOLD));
        }
        if p.hp <= 0.0 {
            p.hp = 0.0;
            self.dead = true;
            self.save_wanted = true;
            self.sfx.push(Sfx::Fallen);
        }
        self.boon_hurt();
    }

    /// Starts a dodge: a quick roll that nothing can hit.
    /// Whether the hero is off.
    pub fn dodge(&mut self, want: Vec2) -> bool {
        use crate::evolve::Perk;
        if self.player.roll > 0.0 || self.player.roll_cd > 0.0 {
            return false;
        }
        // A blow already on its way lands as they go.
        if let Some(blow) = self.pending.take() {
            self.land_blow(blow);
        }
        let p = &mut self.player;
        let dir = if want == Vec2::ZERO { p.facing } else { want };
        p.roll = crate::player::ROLL;
        p.roll_dir = dir.normalize_or_zero();
        p.roll_cd = if p.has(Perk::QuickFeet) { 0.95 } else { 1.4 } * (1.0 - 0.08 * p.boonf(Boon::LongStride));
        p.graceful = false;
        p.dance = crate::player::ROLL + 3.0;
        p.move_target = None;
        p.swing = 0.0;
        self.sfx.push(Sfx::Dash);
        let (at, back) = (p.pos, p.roll_dir * -1.0);
        for i in 0..8 {
            self.puff(at + turned(back, (i as f32 - 3.5) * 0.35) * 14.0, back * 60.0);
        }
        true
    }

    /// A little dust off the floor.
    pub fn puff(&mut self, pos: Vec2, vel: Vec2) {
        if self.dust.len() < 80 {
            self.dust.push((pos, vel, 0.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_block_costs_no_life_whatever_strikes_it() {
        let mut g = Game::new(crate::player::Class::Barbarian);
        let full = g.player.hp;
        let worst = g.player.max_hp * WORST_HIT;
        // Every blow, shot, rite and fire comes to `wound`: a small one, and the worst a Guardian has.
        g.player.guard.tick(true, true, 0.3);
        g.player.guard.tick(true, true, 0.3);
        for blow in [5.0, worst, worst] {
            g.wound(blow);
            assert_eq!(g.player.hp, full);
        }
        while g.player.guard.up {
            g.wound(worst);
        }
        assert!(g.player.hp < full, "the guard broke, and that blow landed");
        let left = g.player.hp;
        g.wound(5.0);
        assert!(g.player.hp < left, "nothing is held off without a guard");
    }

    #[test]
    fn an_acolyte_mends_its_own_but_never_a_guardian() {
        let mut g = Game::new(crate::player::Class::Barbarian);
        g.enter_rift(crate::story::Door::Map(crate::sites::Site::Coast));
        g.enemies.clear();
        let at = g.player.pos;
        let set = [(Foe::Acolyte, false), (Foe::Skeleton, false), (Foe::Vesskar, true)].map(|(kind, boss)| {
            let i = g.spawn_at(at + vec2(120.0, 0.0), boss, false, crate::enemy::LONE);
            let e = &mut g.enemies[i];
            (e.kind, e.awake, e.pattern) = (kind, true, 0);
            e.hp = e.max_hp * 0.5;
            i
        });
        // Its next turn is the lantern's.
        g.enemies[set[0]].special_cd = 0.0;
        for i in [1, 2] {
            g.enemies[set[i]].special_cd = 99.0;
        }
        for _ in 0..90 {
            g.update_foes(1.0 / 60.0);
        }
        let share = |i: usize| g.enemies[set[i]].hp / g.enemies[set[i]].max_hp;
        assert!(share(1) > 0.6, "{}", share(1));
        assert!((share(2) - 0.5).abs() < 0.001, "{}", share(2));
    }

    #[test]
    fn a_bottle_over_the_head_leaves_a_hero_unsteady_unless_it_is_dodged() {
        for dodged in [false, true] {
            let mut g = Game::new(crate::player::Class::Barbarian);
            g.enter_rift(crate::story::Door::Map(crate::sites::Site::Coast));
            g.enemies.clear();
            let i = g.spawn_at(g.player.pos + vec2(60.0, 0.0), false, false, crate::enemy::LONE);
            let e = &mut g.enemies[i];
            (e.kind, e.awake, e.pattern, e.special_cd, e.attack_cd) = (Foe::Orc, true, 0, 0.0, 99.0);
            let full = g.player.hp;
            g.update_foes(1.0 / 60.0);
            assert!(g.dangers.len() == 1 && g.dangers[0].tint == Some(BEER));
            for _ in 0..50 {
                g.player.roll = if dodged { 0.3 } else { 0.0 };
                g.update_foes(1.0 / 60.0);
            }
            assert!(g.dangers.is_empty());
            assert_eq!((g.player.hp < full, g.player.woozy > 0.0), (!dodged, !dodged));
            assert!(full - g.player.hp <= g.player.max_hp * WORST_HIT + 0.01);
        }
    }

    #[test]
    fn a_lane_only_covers_its_own_length_and_width() {
        let d = Danger { pos: vec2(0.0, 0.0), to: Some(vec2(100.0, 0.0)), radius: 10.0, age: 0.0, delay: 1.0, damage: 1.0, bolt: false, tint: None, venom: false };
        assert!(d.covers(vec2(50.0, 9.0)) && d.covers(vec2(105.0, 0.0)));
        assert!(!d.covers(vec2(50.0, 11.0)) && !d.covers(vec2(115.0, 0.0)) && !d.covers(vec2(-11.0, 0.0)));
    }
}
