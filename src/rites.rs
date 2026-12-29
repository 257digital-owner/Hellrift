//! The Guardians of the painted places: they sleep until enough of their halls lie empty, and each
//! has a rite of its own that nobody else in the game performs.

use macroquad::prelude::*;

use crate::enemy::LONE;
use crate::foes::{Danger, WORST_HIT};
use crate::game::{Game, TAU};
use crate::map::painted::ARENA;
use crate::sites::Site;
use crate::story::Place;
use crate::combat::turned;
use crate::sound::Sfx;

/// Seconds from one rite to the next, and from one to the next once the Guardian is half dead.
const REST: (f32, f32) = (9.0, 6.5);

impl Site {
    /// The colour of its rites.
    fn hue(self) -> Color {
        match self {
            Site::Cathedral => Color::new(0.50, 0.82, 1.0, 1.0),
            Site::Forge => Color::new(1.0, 0.48, 0.08, 1.0),
            Site::Temple => Color::new(0.16, 0.92, 0.80, 1.0),
            Site::Ruins => Color::new(1.0, 0.20, 0.38, 1.0),
            Site::Crater => Color::new(0.66, 0.26, 1.0, 1.0),
            Site::Throne => Color::new(1.0, 0.30, 0.08, 1.0),
            Site::Catacombs => Color::new(1.0, 0.12, 0.14, 1.0),
            Site::Coast => Color::new(0.10, 0.86, 1.0, 1.0),
            Site::Glass => Color::new(1.0, 0.72, 0.20, 1.0),
            Site::Sky => Color::new(0.76, 0.36, 1.0, 1.0),
            Site::Maw => Color::new(0.55, 1.0, 0.10, 1.0),
            Site::Foundry => Color::new(1.0, 0.55, 0.10, 1.0),
            Site::Ashfall => Color::new(1.0, 0.36, 0.10, 1.0),
            Site::Below => Color::new(0.70, 0.22, 1.0, 1.0),
            Site::Dock => Color::new(0.14, 0.92, 0.90, 1.0),
            Site::Observatory => Color::new(0.64, 0.30, 1.0, 1.0),
            Site::Ironroot => Color::new(1.0, 0.20, 0.16, 1.0),
            Site::Chapel => Color::new(0.72, 0.30, 1.0, 1.0),
            Site::Nest => Color::new(0.55, 1.0, 0.20, 1.0),
            Site::Moor => Color::new(1.0, 0.24, 0.14, 1.0),
            Site::Fen => Color::new(0.40, 0.90, 1.0, 1.0),
            Site::Gallows => Color::new(0.95, 0.55, 0.18, 1.0),
            Site::Candlewax => Color::new(1.0, 0.74, 0.20, 1.0),
        }
    }
}

impl Game {
    /// How many halls of this floor still have anyone alive in them. A thief who runs is not counted,
    /// nor is a Guardian.
    pub fn halls_left(&self) -> usize {
        let mut halls: Vec<usize> = self.enemies.iter().filter(|e| !e.boss && e.thief.is_none() && e.hp > 0.0)
            // Those who chased the hero elsewhere still count for the hall they came from.
            .map(|e| self.map.packs.get(e.pack).map_or_else(|| self.map.room_at(e.pos), |p| p.room))
            .collect();
        halls.sort_unstable();
        halls.dedup();
        halls.len()
    }

    /// How near a floor's Guardian is to waking, 0 to 1, while it still sleeps. Nothing short of
    /// clearing every hall is enough.
    pub fn waking(&self) -> Option<f32> {
        if self.place == Place::Reach || !self.quest.boss || self.quest.open.is_some() || self.enemies.iter().any(|e| e.boss) {
            return None;
        }
        Some(if self.halls_left() == 0 { 1.0 } else { (self.quest.toll / self.quest.whole().max(1.0)).clamp(0.0, 0.99) })
    }

    /// Brings the Guardian in, alone, once every hall has been cleared.
    pub fn raise_warden(&mut self) {
        if self.waking().is_none_or(|k| k < 1.0) {
            return;
        }
        let at = if self.map.site.is_some() || self.map.region().is_some() { self.map.arena - vec2(0.0, 170.0) } else { self.map.gate + vec2(0.0, 190.0) };
        let i = self.spawn_at(at, true, false, LONE);
        let e = &mut self.enemies[i];
        e.awake = false;
        e.rest = vec2(0.0, 1.0);
        if let Some(site) = self.map.site {
            e.name = Some(site.warden());
            e.kind = site.guardian();
            e.radius = site.girth();
            e.gait.solid = e.kind.modelled();
        }
        if let Some(region) = self.map.region() {
            e.kind = crate::map::lands::guardian(region);
            e.radius = 70.0;
            e.gait.solid = e.kind.modelled();
        }
        let called = e.name.map_or_else(|| format!("the {}", e.kind.title()), crate::sites::called);
        self.rite = REST.0 * 0.5;
        // A breath before the fight.
        self.player.potions = (self.player.potions + 1).min(5);
        self.player.heal(35.0);
        if self.map.site == Some(Site::Throne) {
            // The words of his own scene, which the first time gives way to Maera's.
            self.whispered = ("MALACHOR: Eight nails. One hammer. Choose, pilgrim.".to_owned(), 5.0);
        }
        self.banner = format!("THE HALLS ARE CLEAR - {} WAKES", called.to_uppercase());
        self.banner_timer = 3.5;
        self.sfx.push(Sfx::Roar);
        self.feel.quake(9.0);
    }

    /// The rite of the place, every few seconds while the circle is shut.
    pub fn rites(&mut self, dt: f32) {
        let Some(site) = self.map.site.filter(|_| self.sealed) else { return };
        let Some((at, harm, life)) = self.enemies.iter().find(|e| e.boss && e.hp > 0.0).map(|e| (e.pos, e.damage, e.hp / e.max_hp)) else { return };
        self.rite -= dt;
        if self.rite > 0.0 {
            return;
        }
        self.rite = if life > 0.5 { REST.0 } else { REST.1 };
        self.sfx.push(Sfx::Gate);
        let (hero, middle) = (self.player.pos, self.map.arena);
        let damage = (harm * 1.5).min(self.player.max_hp * WORST_HIT);
        let a = self.rng.range(0.0, TAU);
        let mark = |pos: Vec2, radius: f32, delay: f32| Danger { pos, radius, delay, damage, tint: Some(site.hue()), ..Default::default() };
        let within = |p: Vec2| middle + (p - middle).clamp_length_max(ARENA - 70.0);
        match site {
            // Icicles, one after another: the first where the hero stands, the rest about them.
            Site::Chapel | Site::Candlewax | Site::Cathedral | Site::Ashfall => {
                self.dangers.push(mark(hero, 82.0, 1.0));
                for k in 0..6 {
                    let d = turned(vec2(self.rng.range(150.0, 250.0), 0.0), a + k as f32 * TAU / 6.0);
                    self.dangers.push(mark(within(hero + d), 74.0, 1.15 + 0.14 * k as f32));
                }
            }
            // The floor splits outward from the Guardian in five cracks.
            Site::Forge | Site::Foundry => {
                for k in 0..5 {
                    let way = turned(vec2(1.0, 0.0), a + k as f32 * TAU / 5.0);
                    let to = within(at + way * ARENA * 1.4);
                    self.dangers.push(Danger { to: Some(to), ..mark(at, 42.0, 1.25) });
                }
            }
            // Three waves cross the whole circle, one after another, with dry floor between them.
            Site::Temple => {
                let (way, side) = (turned(vec2(1.0, 0.0), a), turned(vec2(0.0, 1.0), a));
                for k in 0..3 {
                    let off = -230.0 + 230.0 * k as f32;
                    let from = middle + side * off;
                    self.dangers.push(Danger { to: Some(from + way * ARENA * 0.9), ..mark(from - way * ARENA * 0.9, 66.0, 1.15 + 0.45 * k as f32) });
                }
            }
            // Roots close round the hero, but for one gap; then the middle goes.
            // Webs close round the hero.
            Site::Nest | Site::Ironroot | Site::Ruins => {
                for k in 0..7 {
                    let d = turned(vec2(152.0, 0.0), a + k as f32 * TAU / 9.0);
                    self.dangers.push(mark(within(hero + d), 60.0, 1.10));
                }
                self.dangers.push(mark(hero, 105.0, 1.9));
            }
            // Both fists: the ground splits all the way to the hero, breaks there, and then on both sides.
            Site::Moor | Site::Crater => {
                let way = (hero - at + vec2(0.0, 1.0)).normalize_or_zero();
                self.dangers.push(Danger { to: Some(within(hero + way * 200.0)), ..mark(at, 44.0, 1.05) });
                self.dangers.push(mark(hero, 120.0, 1.45));
                for side in [-1.0, 1.0] {
                    self.dangers.push(mark(within(hero + way.perp() * side * 265.0), 112.0, 1.95));
                }
            }
            // Roots burst up in a cross through the hero, then the great cleaver comes down in the middle of it.
            Site::Gallows | Site::Catacombs => {
                for k in 0..2 {
                    let way = turned(vec2(230.0, 0.0), a + k as f32 * TAU / 4.0);
                    self.dangers.push(Danger { to: Some(within(hero + way)), ..mark(within(hero - way), 40.0, 1.10 + 0.25 * k as f32) });
                }
                self.dangers.push(mark(hero, 118.0, 1.90));
            }
            // The tide draws in: rings of water close on the hero from outside, with a gap left in each.
            Site::Fen | Site::Coast | Site::Dock => {
                for (ring, far) in [(0, 250.0), (1, 140.0)] {
                    let turn = a + ring as f32 * 2.1;
                    let n = if ring == 0 { 9 } else { 5 };
                    for k in 0..n - 2 {
                        let d = turned(vec2(far, 0.0), turn + k as f32 * TAU / n as f32);
                        self.dangers.push(mark(within(hero + d), 66.0, 1.10 + 0.55 * ring as f32));
                    }
                }
            }
            // A pane of glass breaks under the hero and its splinters fly out in a star.
            Site::Glass => {
                self.dangers.push(mark(hero, 78.0, 1.05));
                for k in 0..5 {
                    let way = turned(vec2(1.0, 0.0), a + k as f32 * TAU / 5.0);
                    self.dangers.push(Danger { to: Some(within(hero + way * 360.0)), ..mark(within(hero + way * 90.0), 34.0, 1.60) });
                }
            }
            // It breathes along three lines, sweeping across where the hero stands.
            Site::Sky | Site::Below | Site::Observatory => {
                let way = (hero - at + vec2(0.0, 1.0)).normalize_or_zero();
                let sweep = if a > TAU / 2.0 { 0.42 } else { -0.42 };
                for k in 0..3 {
                    let to = within(at + turned(way, sweep * (k as f32 - 1.0)) * ARENA * 1.5);
                    self.dangers.push(Danger { to: Some(to), ..mark(at, 58.0, 1.05 + 0.42 * k as f32) });
                }
            }
            // Acid is spat where the hero stands, then its tongue lashes out to them.
            Site::Maw => {
                self.dangers.push(mark(hero, 82.0, 1.05));
                for k in 0..3 {
                    let at_side = hero + turned(vec2(150.0, 0.0), a + k as f32 * TAU / 3.0);
                    self.dangers.push(mark(within(at_side), 58.0, 1.45));
                }
                self.dangers.push(Danger { to: Some(within(hero + (hero - at).normalize_or_zero() * 120.0)), ..mark(at, 40.0, 1.90) });
            }
            // Four portals open round the circle, and each in turn looses its fire through where the hero stands.
            Site::Throne => {
                for k in 0..4 {
                    let from = middle + turned(vec2(ARENA * 0.92, 0.0), a + k as f32 * TAU / 4.0);
                    let through = hero + (hero - from).normalize_or_zero() * 230.0;
                    self.dangers.push(Danger { to: Some(within(through)), ..mark(from, 40.0, 1.10 + 0.40 * k as f32) });
                }
            }
        }
    }

    /// A painted place's Guardian has fallen. The first time, a second gem is left behind.
    pub fn warden_fell(&mut self, pos: Vec2) {
        let Some(site) = self.map.site else { return };
        if self.site_won(site) {
            self.drop_stone(pos + vec2(46.0, 0.0));
            self.claim_shard(site);
        }
        // His one line as he goes, from the script.
        if site == Site::Moor {
            self.banner = "GORATH: \"Quiet... at last.\"".to_owned();
            self.banner_timer = 5.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;
    use crate::story::Door;

    fn inside(site: Site) -> Game {
        let mut g = Game::new(Class::Barbarian);
        g.enter_reach(None);
        g.enter_rift(Door::Map(site));
        g
    }

    #[test]
    fn the_guardian_sleeps_until_the_halls_are_cleared_and_can_be_walked_past() {
        for &site in Site::ALL {
            let mut g = inside(site);
            assert_eq!(g.waking(), Some(0.0), "{site:?}");
            g.player.pos = g.map.arena;
            g.site_hazards(0.016);
            assert!(!g.sealed && !g.enemies.iter().any(|e| e.boss), "{site:?}: awake too soon");
            // All but one of them is not enough, wherever the hero stands.
            g.quest.toll = g.quest.whole();
            let last = g.enemies.iter().position(|e| e.thief.is_none()).unwrap_or(0);
            g.enemies.swap(0, last);
            g.enemies.truncate(1);
            g.site_hazards(0.016);
            assert!(g.halls_left() == 1 && !g.sealed && !g.enemies.iter().any(|e| e.boss), "{site:?}: skipped the last of them");
            g.enemies.clear();
            g.site_hazards(0.016);
            assert_eq!(g.enemies.iter().filter(|e| e.boss).count(), 1, "{site:?}");
            assert_eq!(g.waking(), None);
            g.site_hazards(0.016);
            assert!(g.sealed, "{site:?}");
        }
    }

    #[test]
    fn the_painted_gate_begins_at_the_first_level_and_each_leads_to_the_next() {
        use crate::story::Place;
        let mut g = Game::new(Class::Barbarian);
        g.enter_reach(None);
        g.story.side = crate::story::OATHKEEPER;
        let mut waves = Vec::new();
        for &site in Site::ALL {
            if site.level() == 0 {
                assert_eq!(g.next_site(), site, "a new hero begins at the first");
                g.enter_rift(Door::Map(g.next_site()));
            }
            assert_eq!(g.place, Place::Rift(Door::Map(site)));
            waves.push(g.wave);
            g.warden_fell(g.map.arena);
            // Whoever goes home now finds the gate leading on.
            assert_eq!(g.next_site(), site.next().unwrap_or(Site::ALL[0]));
            g.quest.depart = Some(0.1);
            g.departing(0.2);
        }
        assert_eq!(g.place, Place::Reach, "the last leads home");
        assert_eq!(g.sites_won, vec![1; Site::ALL.len()]);
        assert!(waves.windows(2).all(|w| w[1] == w[0] + 1), "{waves:?}");
    }

    #[test]
    fn every_rite_leaves_somewhere_to_stand_and_never_hits_too_hard() {
        for &site in Site::ALL {
            let mut g = inside(site);
            g.enemies.clear();
            g.raise_warden();
            g.sealed = true;
            for turn in 0..60 {
                let a = turn as f32 * 0.7;
                g.player.pos = g.map.arena + vec2(a.cos(), a.sin()) * (ARENA - 60.0) * (turn % 5) as f32 / 4.0;
                g.dangers.clear();
                g.rites(20.0);
                assert!(g.dangers.len() >= 3, "{site:?}");
                assert!(g.dangers.iter().all(|d| d.damage <= g.player.max_hp * WORST_HIT + 0.01 && d.delay >= 1.0), "{site:?}");
                // Within a second at a hero's pace, there is floor that nothing strikes.
                let safe = (0..720).any(|k| {
                    let p = g.player.pos + turned(vec2(20.0 + (k / 36) as f32 * 10.0, 0.0), (k % 36) as f32 * TAU / 36.0);
                    p.distance(g.map.arena) < ARENA - 30.0 && !g.dangers.iter().any(|d| d.covers(p))
                });
                assert!(safe, "{site:?} {turn}: nowhere to go");
            }
        }
    }
}
