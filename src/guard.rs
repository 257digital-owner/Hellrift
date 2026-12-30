//! Holding a block, and the counter that answers a blow caught at the last moment.
use crate::art::{alpha, glow, patch, SOLID};
use crate::dungeon::{View, SQUASH};
use crate::fx::{burst, Effect, FloatText, Shape};
use crate::game::Game;
use crate::sound::Sfx;
use macroquad::prelude::*;

/// Longest a block can be held, in seconds, before the arm gives way.
pub const STRENGTH: f32 = 2.0;
/// A blow that lands this soon after the block goes up is turned back on whoever struck.
pub const PARRY: f32 = 0.22;
/// What each blow taken on the guard costs of its strength, in seconds of holding.
const TOLL: f32 = 0.25;

#[derive(Default)]
pub struct Guard {
    pub up: bool,
    /// Seconds since it was raised.
    age: f32,
    /// Seconds of holding left.
    pub left: f32,
    /// Cannot be raised again until this runs out, so tapping wildly does not parry everything.
    pub lock: f32,
}

impl Guard {
    pub fn fresh() -> Self {
        Self { left: STRENGTH, ..Self::default() }
    }

    /// `want` is whether the button is held and `free` whether the hero is able to.
    pub fn tick(&mut self, want: bool, free: bool, dt: f32) {
        self.lock = (self.lock - dt).max(0.0);
        if self.up {
            self.age += dt;
            self.left -= dt;
            if self.left <= 0.0 {
                (self.up, self.left, self.lock) = (false, 0.0, 1.5);
            } else if !want || !free {
                (self.up, self.lock) = (false, 0.8);
            }
        } else {
            self.left = (self.left + dt * 1.2).min(STRENGTH);
            if want && free && self.lock <= 0.0 && self.left > 0.3 {
                (self.up, self.age) = (true, 0.0);
            }
        }
    }
}

impl Game {
    /// What is left of a blow after the block: nothing at all while the guard holds. A guard with too
    /// little strength left breaks, and that blow lands whole.
    pub fn blocked(&mut self, damage: f32) -> Option<f32> {
        if !self.player.guard.up {
            return Some(damage);
        }
        if self.player.guard.age <= PARRY {
            self.counter();
            return None;
        }
        let p = &mut self.player;
        let front = p.pos + p.facing.normalize_or_zero() * 40.0 + vec2(0.0, -20.0);
        let above = p.pos + vec2(0.0, -84.0);
        if p.guard.left <= TOLL {
            (p.guard.up, p.guard.left, p.guard.lock) = (false, 0.0, 1.5);
            self.sfx.push(Sfx::Smash);
            self.feel.quake(5.0);
            burst(&mut self.particles, front, RED, 18, 260.0);
            self.texts.push(FloatText { pos: above, text: "GUARD BROKEN".to_owned(), life: 1.1, color: RED });
            return Some(damage);
        }
        p.guard.left -= TOLL;
        // Pushed back a step.
        p.pos = self.map.slide(p.pos - p.facing.normalize_or_zero() * 7.0, 18.0);
        self.sfx.push(Sfx::Slam);
        self.feel.quake(1.5);
        burst(&mut self.particles, front, SKYBLUE, 14, 260.0);
        self.effects.push(Effect::new(Shape::Nova { radius: 46.0 }, front, WHITE));
        self.feel.touch(26);
        self.texts.push(FloatText { pos: above, text: "BLOCKED".to_owned(), life: 0.7, color: SKYBLUE });
        None
    }

    /// Turns a parried blow back on everything close by.
    fn counter(&mut self) {
        let p = &mut self.player;
        // Once for each time the block goes up.
        p.guard.age = PARRY + 0.01;
        p.guard.left = STRENGTH;
        p.swing_len = crate::player::SWING_HEAVY;
        p.swing = p.swing_len;
        p.step = 2;
        p.ward = p.ward.max(0.4);
        p.charge_ult(10.0);
        let (at, power) = (p.pos, p.damage() * 2.5);
        let hue = SKYBLUE;
        for e in self.enemies.iter_mut().filter(|e| e.pos.distance(at) < 170.0 + e.radius) {
            e.stagger = e.stagger.max(if e.boss { 0.35 } else { 0.9 });
        }
        self.blast(at, 170.0, power, hue);
        self.feel.slow(0.3);
        self.sfx.push(Sfx::Bless);
        self.texts.push(FloatText { pos: at + vec2(0.0, -96.0), text: "COUNTER!".to_owned(), life: 1.1, color: hue });
        self.effects.push(Effect::new(Shape::Nova { radius: 170.0 }, at, hue));
    }

    /// The shield of light held out before a blocking hero.
    pub fn draw_guard(&self, view: &View) {
        if !self.player.guard.up {
            return;
        }
        let way = self.player.facing.normalize_or_zero();
        let middle = way.y.atan2(way.x);
        let mid = view.screen(self.player.pos) + vec2(0.0, -26.0);
        let fresh = self.player.guard.age <= PARRY;
        let c = if fresh { WHITE } else { Color::new(0.45, 0.75, 1.0, 1.0) };
        let worn = (self.player.guard.left / STRENGTH).clamp(0.25, 1.0);
        let at = |a: f32, r: f32| mid + vec2(a.cos(), a.sin() * SQUASH) * r;
        for i in 0..10 {
            let a = middle - 1.1 + i as f32 * 0.22;
            let b = a + 0.22;
            patch(SOLID, [at(a, 62.0), at(b, 62.0), at(b, 50.0), at(a, 50.0)], [alpha(c, 0.85 * worn); 4], 0.7, 0.2);
        }
        glow(at(middle, 56.0), 44.0, 52.0, alpha(c, if fresh { 0.6 } else { 0.3 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    #[test]
    fn a_block_stops_every_blow_until_the_guard_breaks() {
        let mut g = Game::new(Class::Barbarian);
        assert_eq!(g.blocked(100.0), Some(100.0));
        g.player.guard.tick(true, true, 0.016);
        assert_eq!(g.blocked(100.0), None, "raised just in time");
        // After the counter it holds, and nothing gets through, until its strength is gone.
        let mut held = 0;
        while g.player.guard.up {
            let through = g.blocked(100.0);
            assert_eq!(through, (!g.player.guard.up).then_some(100.0), "all or nothing");
            held += 1;
        }
        assert_eq!(held, 8);
        assert_eq!(g.blocked(100.0), Some(100.0), "a broken guard stops nothing");
    }

    #[test]
    fn a_block_gives_way_and_cannot_be_tapped_back_up_at_once() {
        let mut g = Guard::fresh();
        for _ in 0..180 {
            g.tick(true, true, 1.0 / 60.0);
        }
        assert!(!g.up, "held too long");
        g.tick(false, true, 0.1);
        g.tick(true, true, 0.1);
        assert!(!g.up, "still locked");
    }
}
