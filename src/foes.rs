//! What monsters do besides walk: thrown fire, pounces, ground slams and the
//! boss's patterns. Everything heavy is shown on the floor before it lands.

use macroquad::prelude::*;

use crate::actors::Foe;
use crate::art::{alpha, glow, ring, Batch};
use crate::combat::turned;
use crate::dungeon::View;
use crate::enemy::Enemy;
use crate::fx::{burst, Effect, FloatText, Shape};
use crate::game::{clamp_world, Game, TAU};
use crate::sound::Sfx;

/// No single blow may take more than this share of the hero's life.
const WORST_HIT: f32 = 0.18;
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

/// A patch of floor about to be struck.
pub struct Danger {
    pub pos: Vec2,
    /// For a charge, where the lane ends.
    pub to: Option<Vec2>,
    pub radius: f32,
    pub age: f32,
    pub delay: f32,
    pub damage: f32,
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

    pub fn draw(&self, view: &View) {
        let t = (self.age / self.delay).clamp(0.0, 1.0);
        let beat = 0.75 + 0.25 * (self.age * 16.0).sin();
        let mut b = Batch::new(None);
        match self.to {
            None => {
                let s = view.screen(self.pos);
                let r = vec2(self.radius, self.radius * 0.82);
                ring(&mut b, s, Vec2::ZERO, r, alpha(RED_HOT, 0.10), alpha(RED_HOT, 0.26));
                ring(&mut b, s, Vec2::ZERO, r * t, alpha(RED_HOT, 0.10), alpha(RED_HOT, 0.42));
                ring(&mut b, s, r * 0.96, r * 1.02, alpha(ORANGE, 0.95 * beat), alpha(RED_HOT, 0.4));
            }
            Some(to) => {
                let side = (to - self.pos).normalize_or_zero().perp() * self.radius;
                let near = self.pos.lerp(to, t);
                let lane = |a: Vec2, z: Vec2, k: f32, b: &mut Batch| {
                    let c = alpha(RED_HOT, k);
                    b.quad([a + side, z + side, z - side, a - side].map(|p| view.screen(p)), [c; 4], (0.0, 0.0, 0.1, 0.1));
                };
                lane(self.pos, to, 0.20, &mut b);
                lane(self.pos, near, 0.26, &mut b);
            }
        }
        b.flush();
        if let Some(to) = self.to {
            let side = (to - self.pos).normalize_or_zero().perp() * self.radius;
            for k in [-1.0, 1.0] {
                let (a, z) = (view.screen(self.pos + side * k), view.screen(to + side * k));
                draw_line(a.x, a.y, z.x, z.y, 3.0, alpha(ORANGE, 0.9 * beat));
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
}

impl Shot {
    pub fn draw(&self, view: &View) {
        let floor = view.screen(self.pos);
        let s = floor + vec2(0.0, -20.0);
        let d = vec2(self.vel.x, self.vel.y * 0.82).normalize_or_zero();
        let n = d.perp();
        draw_ellipse(floor.x, floor.y + 5.0, 9.0, 4.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.35));
        glow(s, 30.0, 30.0, Color::new(1.0, 0.40, 0.08, 0.75));
        let lick = (view.time * 31.0 + self.pos.x).sin() * 5.0;
        draw_triangle(s + n * 8.0, s - n * 8.0, s - d * (30.0 + lick), Color::new(1.0, 0.36, 0.05, 0.85));
        draw_circle(s.x, s.y, 8.5, Color::new(1.0, 0.50, 0.10, 1.0));
        draw_circle(s.x, s.y, 5.0, Color::new(1.0, 0.92, 0.60, 1.0));
    }
}

impl Enemy {
    fn foe(&self) -> Foe {
        Foe::of(self.boss, self.elite, self.speed)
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
        for e in self.enemies.iter_mut() {
            e.attack_cd = (e.attack_cd - dt).max(0.0);
            e.special_cd = (e.special_cd - dt).max(0.0);
            e.slow = (e.slow - dt).max(0.0);
            e.flash = (e.flash - dt).max(0.0);
            e.stagger = (e.stagger - dt).max(0.0);
            e.pos = clamp_world(e.pos + e.knockback * dt);
            e.knockback *= (1.0 - dt * 8.0).max(0.0);
            if e.stagger > 0.0 {
                // A solid hit interrupts whatever a lesser monster was about to do.
                e.mood = Mood::Chase;
                continue;
            }
            let to = ppos - e.pos;
            let dist = to.length();
            let dir = to.normalize_or_zero();
            let kind = e.foe();
            match e.mood {
                Mood::Wind(left) if left > dt => {
                    e.mood = Mood::Wind(left - dt);
                    continue;
                }
                Mood::Wind(_) => {
                    e.mood = Mood::Chase;
                    match kind {
                        Foe::Imp => {
                            self.shots.push(Shot { pos: e.pos + dir * 20.0, vel: dir * 330.0, life: 1.7, damage: e.damage * 0.8 });
                            self.sfx.push(Sfx::Bolt);
                        }
                        Foe::Ghoul => e.mood = Mood::Rush { left: 0.42, dir, speed: 470.0, hit: false },
                        Foe::Guardian if e.pattern % 3 == 1 => {
                            e.mood = Mood::Rush { left: 0.60, dir: e.aim, speed: 860.0, hit: false };
                            self.sfx.push(Sfx::Dash);
                        }
                        Foe::Guardian if e.pattern % 3 == 2 => {
                            for i in 0..16 {
                                let a = TAU * i as f32 / 16.0 + e.pattern as f32 * 0.2;
                                let d = vec2(a.cos(), a.sin());
                                self.shots.push(Shot { pos: e.pos + d * 40.0, vel: d * 260.0, life: 2.6, damage: e.damage * 0.9 });
                            }
                            self.sfx.push(Sfx::Volley);
                        }
                        _ => {}
                    }
                    continue;
                }
                Mood::Rush { left, dir, speed, hit } => {
                    e.pos = clamp_world(e.pos + dir * speed * dt);
                    let touching = dist < e.radius + 24.0;
                    if touching && !hit && !e.boss {
                        hurt += (e.damage * 0.9).min(worst);
                        blows += 1;
                    }
                    e.mood = if left > dt { Mood::Rush { left: left - dt, dir, speed, hit: hit || touching } } else { Mood::Chase };
                    continue;
                }
                Mood::Chase => {}
            }
            if e.special_cd <= 0.0 {
                let ready = match kind {
                    Foe::Imp => (110.0..340.0).contains(&dist).then_some((0.45, 2.8)),
                    Foe::Ghoul => (90.0..240.0).contains(&dist).then_some((0.40, 3.4)),
                    Foe::Skeleton => None,
                    Foe::Brute => (dist < 170.0).then_some((0.95, 4.2)),
                    Foe::Guardian => (dist < 460.0).then_some((0.95, if e.hp < e.max_hp * 0.4 { 2.7 } else { 3.8 })),
                };
                if let Some((wind, rest)) = ready {
                    // Monsters of a pack should not all act on the same beat.
                    e.special_cd = rest * (0.85 + (e.speed * 7.31).fract() * 0.4) + wind;
                    e.mood = Mood::Wind(wind);
                    e.pattern = e.pattern.wrapping_add(1);
                    let blow = |pos: Vec2, radius: f32, delay: f32, k: f32| Danger {
                        pos: clamp_world(pos), to: None, radius, age: 0.0, delay, damage: (e.damage * k).min(worst),
                    };
                    if kind == Foe::Brute {
                        self.dangers.push(blow(e.pos + dir * dist.min(80.0), 105.0, wind, 1.7));
                    } else if kind == Foe::Guardian {
                        match e.pattern % 3 {
                            0 => {
                                for (i, delay) in [0.95, 1.30, 1.65].into_iter().enumerate() {
                                    self.dangers.push(blow(ppos + pvel * (0.35 * i as f32), 100.0, delay, 2.0));
                                }
                            }
                            1 => {
                                e.aim = dir;
                                let to = clamp_world(e.pos + dir * 520.0);
                                self.dangers.push(Danger { to: Some(to), ..blow(e.pos, 62.0, wind + 0.12, 2.4) });
                            }
                            _ => {}
                        }
                    }
                    continue;
                }
            }
            if dist > e.radius + 22.0 {
                let k = if e.slow > 0.0 { 0.45 } else { 1.0 };
                // Ease into a run instead of snapping to full speed.
                e.vel += (dir * e.speed * k - e.vel) * (dt * 7.0).min(1.0);
                e.pos = clamp_world(e.pos + e.vel * dt);
            } else {
                e.vel = Vec2::ZERO;
                if e.attack_cd <= 0.0 {
                    // The boss hits harder than the pack, but less often.
                    e.attack_cd = if e.boss { 1.8 } else { 0.85 };
                    hurt += e.damage;
                    blows += 1;
                }
            }
        }

        for d in self.dangers.iter_mut() {
            d.age += dt;
        }
        let landed: Vec<Danger> = {
            let (done, waiting) = std::mem::take(&mut self.dangers).into_iter().partition(|d| d.age >= d.delay);
            self.dangers = waiting;
            done
        };
        for d in landed {
            if d.covers(ppos) {
                hurt += d.damage;
                blows += 1;
            }
            self.sfx.push(Sfx::Slam);
            self.feel.quake(7.0);
            if d.to.is_none() {
                self.effects.push(Effect::new(Shape::Slam { radius: d.radius }, d.pos, RED_HOT));
                burst(&mut self.particles, d.pos, RED_HOT, 18, 260.0);
            }
        }

        for s in self.shots.iter_mut() {
            s.pos += s.vel * dt;
            s.life -= dt;
            if s.pos.distance(ppos) < 22.0 && self.player.roll <= 0.0 {
                s.life = 0.0;
                hurt += s.damage.min(worst);
                blows += 1;
                burst(&mut self.particles, s.pos, RED_HOT, 10, 200.0);
            }
        }
        self.shots.retain(|s| s.life > 0.0);
        if blows > 0 {
            self.wound(hurt);
        }
    }

    /// The hero takes damage, unless mid-dodge.
    fn wound(&mut self, mut damage: f32) {
        use crate::evolve::Perk;
        let p = &mut self.player;
        if p.roll > 0.0 {
            return;
        }
        if p.ward > 0.0 {
            damage *= 0.5;
        }
        if p.has(Perk::IronWill) {
            damage *= 0.85;
        }
        p.hp -= damage;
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
    }

    /// Starts a dodge: a quick roll that nothing can hit.
    pub fn dodge(&mut self, want: Vec2) {
        use crate::evolve::Perk;
        let p = &mut self.player;
        if p.roll > 0.0 || p.roll_cd > 0.0 {
            return;
        }
        let dir = if want == Vec2::ZERO { p.facing } else { want };
        p.roll = crate::player::ROLL;
        p.roll_dir = dir.normalize_or_zero();
        p.roll_cd = if p.has(Perk::QuickFeet) { 0.95 } else { 1.4 };
        p.move_target = None;
        p.swing = 0.0;
        self.sfx.push(Sfx::Dash);
        let (at, back) = (p.pos, p.roll_dir * -1.0);
        for i in 0..8 {
            self.puff(at + turned(back, (i as f32 - 3.5) * 0.35) * 14.0, back * 60.0);
        }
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
    fn a_lane_only_covers_its_own_length_and_width() {
        let d = Danger { pos: vec2(0.0, 0.0), to: Some(vec2(100.0, 0.0)), radius: 10.0, age: 0.0, delay: 1.0, damage: 1.0 };
        assert!(d.covers(vec2(50.0, 9.0)) && d.covers(vec2(105.0, 0.0)));
        assert!(!d.covers(vec2(50.0, 11.0)) && !d.covers(vec2(115.0, 0.0)) && !d.covers(vec2(-11.0, 0.0)));
    }
}
