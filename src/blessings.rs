//! Blessings kept for later. Sister Ysolde sells them, a hero carries a few, and the button beside
//! the Fatal Blow calls one down in the middle of a fight.

use macroquad::prelude::*;

use crate::art::{alpha, arc, decal, glow, mix, stamp, unit, EMBER, GLOW, GOLD, RAYS, RUNE, STAR, WISP};
use crate::boons::Blessing;
use crate::fx::{burst, Effect, FloatText, Shape};
use crate::game::{Game, TAU};
use crate::player::Player;
use crate::sound::Sfx;
use crate::touch;

/// How many a hero may carry at once, of all kinds together.
pub const CARRY: usize = 3;
/// How long one that was kept lasts, and the most that can be laid by of one kind.
pub const KEPT_SECS: f32 = 45.0;
const MOST_SECS: f32 = 90.0;
/// How long the choice stays open, and how long the calling takes to watch.
const OPEN: f32 = 4.0;
const SHOW: f32 = 1.5;
/// How far around the hero its coming throws the monsters back.
const REACH: f32 = 210.0;

/// What the hero has at the ready.
#[derive(Default)]
pub struct Called {
    /// Seconds left to choose between the kinds, once the button has been touched.
    pub open: f32,
    /// Which kind a controller has just chosen.
    pub pick: Option<usize>,
    /// The one coming down now, and for how long it has been.
    pub show: Option<(Blessing, f32)>,
}

impl Player {
    pub fn blessed(&self, b: Blessing) -> bool {
        self.blessings[b as usize] > 0.0
    }
    /// Lays a blessing on the hero, on top of whatever is left of it.
    pub fn bless(&mut self, b: Blessing, secs: f32) {
        let secs = secs * if self.has(crate::evolve::Perk::Devout) { 1.5 } else { 1.0 };
        let left = &mut self.blessings[b as usize];
        *left = (*left + secs).min(MOST_SECS.max(secs));
    }
    /// The kinds carried, each once, with how many of it.
    pub fn kept(&self) -> Vec<(Blessing, usize)> {
        Blessing::ALL.into_iter().map(|b| (b, self.held.iter().filter(|h| **h == b).count())).filter(|k| k.1 > 0).collect()
    }
    /// Takes one to carry, if there is room.
    pub fn keep(&mut self, b: Blessing) -> bool {
        let room = self.held.len() < CARRY;
        if room {
            self.held.push(b);
        }
        room
    }
}

/// Where the kinds stand while one is being chosen: over the button, one above the other.
pub fn choice(i: usize, sw: f32, sh: f32) -> (Vec2, f32) {
    let (at, r) = touch::button(touch::BLESS, sw, sh);
    (at - vec2(0.0, 90.0 + 82.0 * i as f32), r)
}

impl Game {
    /// The button, the keys and the choice between kinds.
    pub fn update_blessings(&mut self, dt: f32) {
        let size = vec2(screen_width(), screen_height());
        let chosen = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3].into_iter().position(is_key_pressed);
        self.tend_blessings(dt, size, is_key_pressed(crate::controls::key(crate::controls::Act::Blessing)), chosen);
    }

    /// The same for a key that asks for a blessing or chooses one, on a screen of this size.
    fn tend_blessings(&mut self, dt: f32, size: Vec2, key: bool, chosen: Option<usize>) {
        for left in &mut self.player.blessings {
            *left = (*left - dt).max(0.0);
        }
        if let Some((_, age)) = &mut self.bless.show {
            *age += dt;
            if *age > SHOW {
                self.bless.show = None;
            }
        }
        let kept = self.player.kept();
        let pick = self.bless.pick.take().or(chosen);
        let was_open = self.bless.open > 0.0 && !kept.is_empty();
        self.bless.open = if was_open { self.bless.open - dt } else { 0.0 };
        if was_open {
            let tap = self.thumbs.tap;
            let chosen = (0..kept.len()).find(|&i| {
                let (at, r) = choice(i, size.x, size.y);
                pick == Some(i) || tap.is_some_and(|t| t.distance(at) <= r + 8.0)
            });
            if let Some(i) = chosen {
                self.call_blessing(kept[i].0);
                return;
            }
        }
        if key || self.thumbs.pressed[touch::BLESS] {
            match kept.len() {
                0 if self.thumbs.pressed[touch::BLESS] => {}
                0 => self.called = ("No blessings. Sister Ysolde sells them in Lastlight", 1.8),
                1 => self.call_blessing(kept[0].0),
                _ if was_open => self.bless.open = 0.0,
                _ => {
                    self.bless.open = OPEN;
                    self.sfx.push(Sfx::Click);
                }
            }
        }
    }

    /// Spends one that was kept.
    pub fn call_blessing(&mut self, b: Blessing) {
        let Some(i) = self.player.held.iter().position(|h| *h == b).filter(|_| !self.dead) else { return };
        self.player.held.remove(i);
        self.player.bless(b, KEPT_SECS);
        if self.player.has(crate::evolve::Perk::Devout) {
            self.player.heal(20.0);
        }
        self.save_wanted = true;
        self.bless.open = 0.0;
        self.bless.show = Some((b, 0.0));
        let (at, c) = (self.player.pos, b.color());
        self.player.ward = self.player.ward.max(0.6);
        self.effects.push(Effect::new(Shape::Pillar, at, c));
        self.effects.push(Effect::new(Shape::Pillar, at, WHITE));
        self.effects.push(Effect::new(Shape::Nova { radius: REACH }, at, c));
        burst(&mut self.particles, at, c, 60, 420.0);
        self.texts.push(FloatText { pos: at + vec2(0.0, -92.0), text: b.title().to_uppercase(), life: 1.1, color: mix(c, WHITE, 0.35) });
        self.sfx.push(Sfx::Bless);
        self.sfx.push(Sfx::Nova);
        self.feel.slow(0.30);
        self.feel.quake(7.0);
        // Its light throws them back; a Guardian stands.
        for e in self.enemies.iter_mut().filter(|e| !e.boss && e.pos.distance(at) < REACH + e.radius) {
            e.knockback += (e.pos - at).normalize_or_zero() * 520.0;
            e.stagger = e.stagger.max(0.45);
        }
    }

    /// The light around whoever is blessed, under and behind them or before them, and the moment it
    /// comes down. `feet` is where they stand on the screen.
    pub fn draw_blessed(&self, feet: Vec2, front: bool) {
        if self.dead {
            return;
        }
        let t = self.time;
        for (n, b) in Blessing::ALL.into_iter().filter(|b| self.player.blessed(*b)).enumerate() {
            // It gutters before it goes out.
            let left = self.player.blessings[b as usize];
            let k = if left < 4.0 { 0.45 + 0.55 * (left * 7.0).sin().abs() } else { 1.0 };
            let c = b.color();
            if !front {
                decal(GLOW, feet, vec2(112.0, 112.0), 0.0, alpha(c, 0.20 * k), 1.0, 0.1);
                decal(RUNE, feet, vec2(1.0, 1.0) * (62.0 + 13.0 * n as f32), if n % 2 == 0 { t } else { -t } * 0.8, alpha(c, 0.55 * k), 1.0, 0.3);
            }
            // Three lights go round, behind and then before.
            for i in 0..3 {
                let a = t * 2.4 + i as f32 * TAU / 3.0 + n as f32 * 0.7;
                if (a.sin() > 0.0) == front {
                    let p = feet + vec2(a.cos() * 46.0, a.sin() * 17.0 - 48.0 - 15.0 * n as f32);
                    glow(p, 16.0, 16.0, alpha(c, 0.55 * k));
                    stamp(STAR, p, vec2(9.0, 9.0), t, alpha(mix(c, WHITE, 0.4), k), 1.0, 0.8);
                }
            }
        }
        let Some((b, age)) = self.bless.show else { return };
        let c = b.color();
        let fade = ((SHOW - age) / 0.5).clamp(0.0, 1.0);
        if !front {
            // A great seal is drawn on the floor, spinning up as it opens.
            let grow = 1.0 - (1.0 - (age / 0.45).min(1.0)).powi(3);
            decal(GLOW, feet, vec2(1.0, 1.0) * 220.0 * grow, 0.0, alpha(c, 0.40 * fade), 1.0, 0.2);
            decal(RUNE, feet, vec2(1.0, 1.0) * 165.0 * grow, age * 3.0, alpha(c, 0.85 * fade), 1.0, 0.35);
            decal(RUNE, feet, vec2(1.0, 1.0) * 100.0 * grow, -age * 4.2, alpha(mix(c, WHITE, 0.25), 0.70 * fade), 1.0, 0.35);
            decal(RAYS, feet, vec2(1.0, 1.0) * 190.0 * grow, age, alpha(c, 0.55 * fade), 1.0, 0.3);
            // Wings of light at the hero's back.
            let spread = (age * 3.0).min(1.0) * (0.92 + 0.08 * (age * 9.0).sin());
            for side in [-1.0f32, 1.0] {
                for i in 0..6 {
                    let up = i as f32 / 5.0;
                    let way = vec2(side * (0.95 - 0.55 * up), -0.25 - 0.80 * up).normalize();
                    let from = feet + vec2(side * 9.0, -70.0);
                    for j in 1..7 {
                        let p = from + way * (112.0 - 24.0 * (up - 0.6).abs()) * spread * j as f32 / 6.0;
                        let size = 19.0 - 2.0 * j as f32;
                        glow(p, size, size, alpha(mix(c, WHITE, 0.25), 0.36 * fade));
                    }
                }
            }
        } else {
            // It gathers from all round into the hero, then its sign burns over their head.
            for i in 0..18i32 {
                let u = |s: u32| unit(crate::art::hash(i, 41), s);
                let k = (age * 1.7 - u(1) * 0.5).clamp(0.0, 1.0);
                if k > 0.0 && k < 1.0 {
                    let a = u(2) * TAU + k * 4.2;
                    let r = 190.0 * (1.0 - k);
                    let p = feet + vec2(a.cos() * r, a.sin() * r * 0.45 - 54.0 - 60.0 * u(3) * (1.0 - k));
                    stamp(if i % 3 == 0 { WISP } else { EMBER }, p, vec2(1.0, 1.0) * (6.0 + 8.0 * k), a, alpha(c, k), 1.0, 1.0);
                }
            }
            let k = ((age - 0.25) / 0.35).clamp(0.0, 1.0);
            let pop = k * (1.0 + 0.35 * (1.0 - ((age - 0.60) / 0.25).clamp(0.0, 1.0)));
            let at = feet - vec2(0.0, 168.0 + 10.0 * (age * 3.0).sin());
            glow(at, 74.0 * pop, 74.0 * pop, alpha(c, 0.75 * fade));
            stamp(RAYS, at, vec2(1.0, 1.0) * 72.0 * pop, age * 1.4, alpha(c, 0.9 * fade), 1.0, 0.6);
            sign(b, at, 27.0 * pop, alpha(mix(c, WHITE, 0.55), fade));
            if b == Blessing::Storms && age < 0.8 {
                crate::fx::arc_of_lightning(at - vec2(60.0 * (age * 20.0).sin(), 260.0), at, c, fade, (age * 24.0) as u32);
            }
        }
    }

    /// The button beside the Fatal Blow, and the choice over it.
    pub fn draw_bless_button(&self, sw: f32, sh: f32, touching: bool) {
        let kept = self.player.kept();
        if kept.is_empty() {
            return;
        }
        let (at, r) = touch::button(touch::BLESS, sw, sh);
        let open = self.bless.open > 0.0;
        let first = kept[(self.time * 0.8) as usize % kept.len()].0;
        let beat = 0.5 + 0.5 * (self.time * 3.0).sin();
        glow(at, r * 1.8, r * 1.8, alpha(first.color(), 0.30 + 0.18 * beat));
        crate::hud::round(at, r, first.color(), true);
        sign(first, at - vec2(0.0, 3.0), r * 0.52, mix(first.color(), WHITE, 0.45));
        crate::hud::label(if touching { "BLESSING" } else { "B: BLESSING" }, at + vec2(0.0, r - 1.0), 14.0, mix(GOLD, WHITE, 0.4));
        crate::hud::label(&format!("{}/{CARRY}", self.player.held.len()), at + vec2(r * 0.78, -r * 0.78), 17.0, WHITE);
        if !open {
            return;
        }
        for (i, (b, n)) in kept.iter().enumerate() {
            let (p, r) = choice(i, sw, sh);
            glow(p, r * 1.7, r * 1.7, alpha(b.color(), 0.45));
            crate::hud::round(p, r, b.color(), true);
            sign(*b, p, r * 0.52, mix(b.color(), WHITE, 0.45));
            let key = if self.thumbs.pad { format!("{}: ", crate::pad::sign(i + 1)) } else if touching { String::new() } else { format!("{}: ", i + 1) };
            let much = if *n > 1 { format!("  x{n}") } else { String::new() };
            let text = format!("{key}{}{much}", b.title());
            let w = crate::art::text_width(&text, 18.0);
            crate::art::shadow_text(&text, p.x - r - 12.0 - w, p.y - 2.0, 18.0, mix(b.color(), WHITE, 0.4));
            let w = crate::art::text_width(b.effect(), 14.0);
            crate::art::shadow_text(b.effect(), p.x - r - 12.0 - w, p.y + 16.0, 14.0, LIGHTGRAY);
        }
    }
}

/// The sign of a blessing: a blade, a wind, a shield, a coin or a bolt.
pub fn sign(b: Blessing, at: Vec2, r: f32, c: Color) {
    // Still opening: a line without length has no direction to be drawn in.
    if r < 1.0 {
        return;
    }
    // Whatever it stands on has to be on the screen before it.
    crate::art::plain();
    let p = |x: f32, y: f32| at + vec2(x, y) * r;
    let dark = Color::new(0.02, 0.0, 0.04, c.a * 0.75);
    let line = |a: Vec2, z: Vec2, w: f32| {
        draw_line(a.x, a.y, z.x, z.y, w * r + 3.0, dark);
        draw_line(a.x, a.y, z.x, z.y, w * r, c);
    };
    match b {
        Blessing::Wrath => {
            draw_triangle(p(-0.20, -0.55), p(0.0, -1.05), p(0.20, -0.55), c);
            line(p(0.0, -0.62), p(0.0, 0.45), 0.30);
            line(p(-0.48, 0.45), p(0.48, 0.45), 0.17);
            line(p(0.0, 0.50), p(0.0, 0.95), 0.18);
        }
        Blessing::Gales => {
            for (y, long, up) in [(-0.45, 0.75, 1.0f32), (0.05, 1.0, 1.0), (0.50, 0.55, -1.0)] {
                line(p(-0.95, y), p(long - 0.35, y), 0.15);
                let mid = p(long - 0.35, y - 0.24 * up);
                let from = if up > 0.0 { -2.2 } else { -1.57 };
                arc(mid, r * 0.17, r * 0.32, from, from + 3.77, c);
            }
        }
        Blessing::Stone => {
            for (k, ink) in [(1.10, dark), (1.0, c), (0.62, dark)] {
                let q = |x: f32, y: f32| at + vec2(x, y) * r * k;
                draw_triangle(q(-0.78, -0.75), q(0.78, -0.75), q(0.72, 0.10), ink);
                draw_triangle(q(-0.78, -0.75), q(0.72, 0.10), q(-0.72, 0.10), ink);
                draw_triangle(q(-0.72, 0.10), q(0.72, 0.10), q(0.0, 0.98), ink);
            }
        }
        Blessing::Fortune => {
            draw_circle(at.x, at.y, r * 0.92, dark);
            arc(at, r * 0.68, r * 0.86, 0.0, TAU, c);
            for i in 0..4 {
                let a = i as f32 * TAU / 4.0 - TAU / 4.0;
                let (tip, side) = (vec2(a.cos(), a.sin()), vec2(-a.sin(), a.cos()));
                draw_triangle(at + tip * r * 0.60, at + side * r * 0.19, at - side * r * 0.19, c);
            }
        }
        Blessing::Storms => {
            for (k, ink) in [(1.14, dark), (1.0, c)] {
                let q = |x: f32, y: f32| at + vec2(x, y) * r * k;
                draw_triangle(q(0.28, -1.0), q(-0.58, 0.16), q(0.10, 0.12), ink);
                draw_triangle(q(-0.28, 1.0), q(0.58, -0.16), q(-0.10, -0.12), ink);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    const SCREEN: Vec2 = vec2(1332.0, 600.0);
    fn wait(g: &mut Game, dt: f32) {
        g.tend_blessings(dt, SCREEN, false, None);
    }

    #[test]
    fn three_are_carried_and_each_is_spent_once() {
        let mut g = Game::new(Class::Monk);
        assert!(g.player.keep(Blessing::Wrath) && g.player.keep(Blessing::Wrath) && g.player.keep(Blessing::Stone));
        assert!(!g.player.keep(Blessing::Gales), "no more than {CARRY}");
        assert_eq!(g.player.kept(), [(Blessing::Wrath, 2), (Blessing::Stone, 1)]);
        let plain = g.player.damage();
        g.call_blessing(Blessing::Gales);
        assert!(!g.player.blessed(Blessing::Gales), "it was not carried");
        g.call_blessing(Blessing::Wrath);
        assert!(g.player.damage() > plain * 1.3 && g.player.held.len() == 2 && g.bless.show.is_some());
        // Two of a kind run on one after the other, and two kinds together.
        g.call_blessing(Blessing::Wrath);
        g.call_blessing(Blessing::Stone);
        assert_eq!(g.player.blessings, [KEPT_SECS * 2.0, 0.0, KEPT_SECS, 0.0, 0.0]);
        for _ in 0..(KEPT_SECS * 30.0) as usize + 5 {
            wait(&mut g, 1.0 / 30.0);
        }
        assert!(g.player.blessed(Blessing::Wrath) && !g.player.blessed(Blessing::Stone) && g.bless.show.is_none());
    }

    #[test]
    fn the_button_calls_the_only_kind_and_asks_between_several() {
        let mut g = Game::new(Class::Druid);
        g.player.keep(Blessing::Storms);
        g.thumbs.pressed[touch::BLESS] = true;
        wait(&mut g, 0.016);
        assert!(g.player.blessed(Blessing::Storms) && g.player.held.is_empty());
        wait(&mut g, 0.016);
        assert_eq!(g.bless.open, 0.0, "nothing to choose from");
        g.player.keep(Blessing::Storms);
        g.player.keep(Blessing::Fortune);
        wait(&mut g, 0.016);
        assert!(g.bless.open > 0.0 && g.player.held.len() == 2);
        g.thumbs.once();
        let (at, _) = choice(0, SCREEN.x, SCREEN.y);
        g.thumbs.tap = Some(at);
        wait(&mut g, 0.016);
        assert!(g.player.blessed(Blessing::Fortune) && g.player.held == [Blessing::Storms] && g.bless.open == 0.0);
    }

    #[test]
    fn ysolde_sells_no_more_than_can_be_carried() {
        let mut g = Game::new(Class::Wizard);
        g.enter_reach(None);
        g.player.gold = 100_000;
        g.shop = Some(crate::realm::Shop { who: crate::story::Who::Ysolde, age: 1.0, said: String::new() });
        for _ in 0..CARRY {
            g.buy(1 + Blessing::Gales as usize);
        }
        assert_eq!(g.player.kept(), [(Blessing::Gales, CARRY)]);
        assert!(!g.player.blessed(Blessing::Gales), "kept, not spent");
        let gold = g.player.gold;
        g.buy(1);
        assert_eq!((g.player.gold, g.player.held.len()), (gold, CARRY), "nothing is paid for what cannot be taken");
    }
}
