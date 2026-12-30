//! Locking on. The hero keeps facing one enemy, and every blow, skill and guard goes that way, until the enemy falls, gets
//! away or is let go. Raising the guard locks on to whoever stands before the hero for as long as it is up.

use macroquad::prelude::*;

use crate::art::{alpha, decal, glow, mix, patch, GOLD, RING, SOLID, TARGET};
use crate::dungeon::View;
use crate::game::Game;
use crate::sound::Sfx;

/// How far off somebody can be locked on to, how far they may get before they are lost, and how long they may be out of
/// reach or out of sight first.
const REACH: f32 = 640.0;
const LEAVES: f32 = 820.0;
const LOST: f32 = 1.5;
/// The next one is taken on only if they are this near when the last falls.
const NEXT: f32 = 430.0;
/// How long a lock made by the guard outlasts it.
const LINGERS: f32 = 0.6;
const HUE: Color = Color::new(1.0, 0.36, 0.20, 1.0);

/// Who it is stands on the enemy itself, so that nothing goes wrong when others come and go around it.
#[derive(Default)]
pub struct Lock {
    /// Somebody was locked on to a moment ago.
    on: bool,
    /// The guard did it, and not the player.
    guard: bool,
    /// Seconds since the guard went down, and seconds out of reach.
    down: f32,
    away: f32,
    /// Seconds since it was made, for the mark to close in.
    age: f32,
    braced: bool,
}

/// What the player asks for in one step of the game.
pub struct Asked {
    pub button: bool,
    /// A place in the world that was tapped.
    pub tap: Option<Vec2>,
    /// Where the mouse is, if it is a mouse that is played with.
    pub cursor: Option<Vec2>,
    /// Which way the hero is being pushed.
    pub push: Vec2,
}

/// An enemy this near, and awake, means there is a fight on.
const FIGHT_REACH: f32 = 520.0;
/// How long a fight is remembered after the last of them, and how much of that is spent fading.
const FIGHT_LINGERS: f32 = 2.5;
pub const FIGHT_FADES: f32 = 0.8;

impl Game {
    pub fn keep_fight(&mut self, dt: f32) {
        self.fight = if self.foe_near(self.player.pos) { FIGHT_LINGERS } else { (self.fight - dt).max(0.0) };
    }

    pub fn foe_near(&self, at: Vec2) -> bool {
        self.enemies.iter().any(|e| e.awake && e.hp > 0.0 && e.pos.distance(at) < FIGHT_REACH + e.radius)
    }

    /// Whoever is locked on to, by their place in the list.
    pub fn locked(&self) -> Option<usize> {
        self.enemies.iter().position(|e| e.locked && e.hp > 0.0)
    }
    pub fn locked_at(&self) -> Option<Vec2> {
        self.locked().map(|i| self.enemies[i].pos)
    }

    fn gap(&self, i: usize) -> f32 {
        // Giants are as near as their edge is.
        let e = &self.enemies[i];
        e.pos.distance(self.player.pos) - (e.radius - 28.0).max(0.0)
    }

    /// The one best meant by looking along `way`: near counts, and so does being straight ahead.
    fn before(&self, way: Vec2, reach: f32, but: Option<usize>) -> Option<usize> {
        let (from, way) = (self.player.pos, way.normalize_or_zero());
        let score = |i: usize| self.gap(i) - 260.0 * way.dot((self.enemies[i].pos - from).normalize_or_zero());
        let mut all: Vec<usize> = (0..self.enemies.len()).filter(|&i| Some(i) != but && self.enemies[i].hp > 0.0 && self.gap(i) < reach).collect();
        all.sort_by(|&a, &b| score(a).total_cmp(&score(b)));
        all.into_iter().find(|&i| self.map.sight(from, self.enemies[i].pos))
    }
    /// The one under a finger or the mouse.
    fn under(&self, at: Vec2, slack: f32) -> Option<usize> {
        // A body stands up the screen from its feet, and it is the body that is pointed at.
        let far = |i: usize| self.enemies[i].pos.distance(at + vec2(0.0, 34.0)) - self.enemies[i].radius;
        (0..self.enemies.len()).filter(|&i| self.enemies[i].hp > 0.0 && far(i) < slack && self.gap(i) < REACH && self.map.sight(self.player.pos, self.enemies[i].pos))
            .min_by(|&a, &b| far(a).total_cmp(&far(b)))
    }

    fn lock_on(&mut self, i: usize, guard: bool) {
        self.enemies.iter_mut().enumerate().for_each(|(n, e)| e.locked = n == i);
        self.lock = Lock { on: true, guard, braced: self.lock.braced, ..Lock::default() };
        if !guard {
            self.sfx.push(Sfx::Click);
        }
    }
    pub fn let_go(&mut self) {
        self.enemies.iter_mut().for_each(|e| e.locked = false);
        self.lock = Lock { braced: self.lock.braced, ..Lock::default() };
    }

    pub fn update_lock(&mut self, ask: &Asked, dt: f32) {
        self.lock.age += dt;
        let up = self.player.guard.up;
        let raised = up && !std::mem::replace(&mut self.lock.braced, up);
        let ahead = if ask.push != Vec2::ZERO { ask.push } else { self.player.facing };

        // Who was held has fallen: on to the next, if there is one close by.
        if self.lock.on && self.locked().is_none() {
            let guard = self.lock.guard;
            match self.before(self.player.facing, NEXT, None) {
                Some(i) => self.lock_on(i, guard),
                None => self.let_go(),
            }
        }
        let now = self.locked();
        if let Some(i) = ask.tap.and_then(|at| self.under(at, 40.0)) {
            // Tapping an enemy locks on to them, and tapping them again lets go.
            if now == Some(i) && !self.lock.guard { self.let_go() } else { self.lock_on(i, false) }
        } else if ask.button {
            let pointed = ask.cursor.and_then(|at| self.under(at, 90.0));
            match now {
                // The guard's becomes the player's own.
                Some(i) if self.lock.guard => self.lock_on(i, false),
                Some(i) => {
                    // Towards somebody else, it goes over to them; otherwise it is given up.
                    let other = pointed.filter(|&p| p != i).or_else(|| {
                        let to = |n: usize| (self.enemies[n].pos - self.player.pos).normalize_or_zero();
                        self.before(ask.push, REACH, Some(i)).filter(|&n| ask.push != Vec2::ZERO && ask.push.normalize_or_zero().dot(to(n)) > 0.7 && ask.push.normalize_or_zero().dot(to(i)) < 0.7)
                    });
                    match other {
                        Some(n) => self.lock_on(n, false),
                        None => {
                            self.let_go();
                            self.sfx.push(Sfx::Click);
                        }
                    }
                }
                None => match pointed.or_else(|| self.before(ahead, REACH, None)) {
                    Some(i) => self.lock_on(i, false),
                    None => self.called = ("Nobody near to lock on to", 1.4),
                },
            }
        } else if raised && now.is_none() {
            if let Some(i) = self.before(ahead, REACH, None) {
                self.lock_on(i, true);
            }
        }

        let Some(i) = self.locked() else { return };
        self.lock.down = if up { 0.0 } else { self.lock.down + dt };
        let near = self.gap(i) < LEAVES && self.map.sight(self.player.pos, self.enemies[i].pos);
        self.lock.away = if near { 0.0 } else { self.lock.away + dt };
        if self.lock.away > LOST || self.lock.guard && self.lock.down > LINGERS {
            self.let_go();
        }
    }

    /// The mark on the floor under them.
    pub fn draw_lock_ring(&self, feet: Vec2, r: f32) {
        let close = (1.0 - self.lock.age * 5.0).max(0.0);
        let r = r * (1.25 + 0.9 * close);
        decal(RING, feet, vec2(r, r) * 1.15, 0.0, alpha(HUE, 0.95), 1.0, 0.4);
        decal(TARGET, feet, vec2(r, r), self.time * 1.1, alpha(mix(GOLD, WHITE, 0.2), 0.95), 1.0, 0.5);
        decal(crate::art::GLOW, feet, vec2(r, r) * 1.5, 0.0, alpha(HUE, 0.38), 1.0, 0.0);
    }

    /// Four corners that close about whoever is locked on to, over everything else.
    pub fn draw_lock(&self, view: &View) {
        let Some(i) = self.locked() else { return };
        let e = &self.enemies[i];
        let size = view.depth().size(self.feet(view, e).y);
        let high = e.kind.height(e.radius) * size;
        let close = (1.0 - self.lock.age * 5.0).max(0.0);
        let mid = self.feet(view, e) - vec2(0.0, high * 0.48 + e.air * 0.5);
        let beat = 1.0 + 0.03 * (self.time * 5.0).sin() + 0.8 * close;
        let half = vec2((high * 0.36).clamp(26.0, 120.0), (high * 0.56).clamp(34.0, 190.0)) * beat;
        let c = alpha(mix(HUE, GOLD, 0.45), 0.95 * (1.0 - close));
        let (long, thick) = ((half.x * 0.42).min(26.0), 3.4);
        let bar = |a: Vec2, b: Vec2| {
            let (l, t) = (a.min(b), a.max(b));
            patch(SOLID, [l, vec2(t.x, l.y), t, vec2(l.x, t.y)], [c; 4], 0.55, 0.3);
        };
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = mid + vec2(x, y) * half;
            bar(p, p + vec2(-x * long, -y * thick));
            bar(p, p + vec2(-x * thick, -y * long));
            glow(p, 9.0, 9.0, alpha(c, 0.5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;
    use crate::story::Door;

    const STILL: Asked = Asked { button: false, tap: None, cursor: None, push: Vec2::ZERO };

    /// A hero in the open with one enemy to the right and a nearer one to the left.
    fn between() -> Game {
        let mut g = Game::new(Class::Monk);
        g.enter_rift(Door::Region(0));
        let at = g.map.start;
        (g.player.pos, g.player.facing) = (at, vec2(1.0, 0.0));
        g.enemies.clear();
        for x in [150.0, -110.0] {
            let i = g.spawn_at(at + vec2(x, 0.0), false, false, 900);
            g.enemies[i].pos = at + vec2(x, 0.0);
        }
        g
    }
    fn press(g: &mut Game, push: Vec2) {
        g.update_lock(&Asked { button: true, push, ..STILL }, 0.02);
    }

    #[test]
    fn it_takes_the_one_looked_at_and_not_only_the_nearest() {
        let mut g = between();
        press(&mut g, Vec2::ZERO);
        assert_eq!(g.locked(), Some(0));
        // Pushed towards the other it goes over to them, and pressed again it lets go.
        press(&mut g, vec2(-1.0, 0.0));
        assert_eq!(g.locked(), Some(1));
        press(&mut g, Vec2::ZERO);
        assert_eq!(g.locked(), None);
    }

    #[test]
    fn the_guard_locks_on_for_as_long_as_it_is_up() {
        let mut g = between();
        g.player.guard.tick(true, true, 0.02);
        g.update_lock(&STILL, 0.02);
        assert_eq!(g.locked(), Some(0));
        g.player.guard.tick(false, true, 0.02);
        g.update_lock(&STILL, 0.3);
        assert!(g.locked().is_some(), "for a moment longer");
        g.update_lock(&STILL, 0.4);
        assert!(g.locked().is_none());
        // One the player asked for stays.
        g.player.guard = crate::guard::Guard::fresh();
        press(&mut g, Vec2::ZERO);
        g.player.guard.tick(true, true, 0.02);
        g.update_lock(&STILL, 0.02);
        g.player.guard.tick(false, true, 0.02);
        g.update_lock(&STILL, 1.0);
        assert!(g.locked().is_some());
    }

    #[test]
    fn it_goes_on_to_the_next_when_one_falls_and_lets_go_of_who_gets_away() {
        let mut g = between();
        press(&mut g, Vec2::ZERO);
        g.enemies.remove(0);
        g.update_lock(&STILL, 0.02);
        assert_eq!(g.locked(), Some(0), "the other one");
        g.enemies[0].pos.x -= 4000.0;
        g.update_lock(&STILL, 1.0);
        assert!(g.locked().is_some());
        g.update_lock(&STILL, 1.0);
        assert!(g.locked().is_none());
        press(&mut g, Vec2::ZERO);
        assert!(g.locked().is_none() && g.called.0.contains("Nobody"));
    }

    #[test]
    fn a_tap_on_an_enemy_locks_on_and_skills_go_to_them() {
        let mut g = between();
        let at = g.enemies[1].pos;
        g.update_lock(&Asked { tap: Some(at), ..STILL }, 0.02);
        assert_eq!(g.locked(), Some(1));
        assert_eq!(g.locked_at(), Some(at));
        g.update_lock(&Asked { tap: Some(at + vec2(0.0, 900.0)), ..STILL }, 0.02);
        assert_eq!(g.locked(), Some(1), "the floor means nothing");
    }

    #[test]
    fn a_fight_is_on_only_while_an_awake_enemy_is_close_and_a_moment_after() {
        let mut g = between();
        g.keep_fight(0.016);
        assert!(g.fight > FIGHT_FADES, "enemies at his side");
        for e in g.enemies.iter_mut() {
            e.awake = false;
        }
        assert!(!g.foe_near(g.player.pos), "sleepers are no fight");
        g.enemies.clear();
        g.keep_fight(1.0);
        assert!(g.fight > 0.0, "it lingers");
        for _ in 0..4 {
            g.keep_fight(1.0);
        }
        assert_eq!(g.fight, 0.0);
    }
}
