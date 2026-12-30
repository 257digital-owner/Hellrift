//! The Painted Gate is played in 3D, on a page of its own (`proto3d/`). This is what goes over to it
//! with a hero, and what they bring back: the page keeps a line for every visit.

use macroquad::prelude::*;

use crate::boons::Blessing;
use crate::game::Game;
use crate::player::{class_def, Class, CLASSES};
use crate::sites::Site;
use crate::sound::Sfx;
use crate::story::Door;

/// One visit to a level in 3D.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Visit {
    pub class: Class,
    pub site: Site,
    pub kills: u32,
    pub won: bool,
    /// They would rather play it here.
    pub flat: bool,
    /// A blessing was called down there, and is no longer carried.
    pub spent: Option<Blessing>,
}

/// Reads what the page kept: `Class level kills won|left|flat`, or `Class level blessing spent`, one
/// after another with `;` between.
/// Anything else is passed over.
pub fn read(text: &str) -> Vec<Visit> {
    text.split(';')
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?;
            let class = CLASSES.into_iter().find(|c| format!("{c:?}") == name)?;
            let level: usize = words.next()?.parse().ok()?;
            let site = Site::from_3d(level)?;
            // Nobody fells more than this in one go.
            let kills = words.next()?.parse::<u32>().ok()?.min(300);
            let how = words.next()?;
            let spent = if how == "spent" { Some(*Blessing::ALL.get(kills as usize)?) } else { None };
            Some(Visit { class, site, kills: if spent.is_some() { 0 } else { kills }, won: how == "won", flat: how == "flat", spent })
        })
        .take(40)
        .collect()
}

/// The level whose Guardian holds the Oblivion Gate shut, counted from 0.
pub const FIFTH: usize = 4;

impl Game {
    /// What the 3D game has to know of a hero: `Class might vigour blessings`, the first two beside a
    /// hero of the same level who has nothing. It draws them in a little, so that no level there plays
    /// itself. The blessings are a figure for each one carried.
    pub fn for_3d(&self) -> String {
        let p = &self.player;
        let (def, over) = (class_def(p.class), p.level as f32 - 1.0);
        let might = p.damage() / (def.damage * (1.0 + over * 0.12));
        let vigour = p.max_hp / (def.hp + over * 14.0);
        let held: String = p.held.iter().map(|b| char::from(b'0' + *b as u8)).collect();
        format!("{:?} {:.3} {:.3} {}", p.class, might.max(0.0).sqrt(), vigour.max(0.0).sqrt(), if held.is_empty() { "-" } else { &held })
    }

    /// Pays a hero for what they did in 3D, as it would have been paid for here, and stands them
    /// before the gate again. Returns whether they are off into a level at once instead.
    pub fn bring_back(&mut self, visits: &[Visit]) -> bool {
        let Some(last) = visits.last() else { return false };
        self.enter_reach(Some(if self.story.deep_open() { Door::Between } else { Door::Map(last.site) }));
        let (mut xp, mut gold, mut won) = (0.0, 0u32, 0);
        let here = self.wave;
        for v in visits {
            if let Some(i) = v.spent.and_then(|b| self.player.held.iter().position(|h| *h == b)) {
                self.player.held.remove(i);
            }
            self.wave = self.depth.max(1) + v.site.level() as u32;
            let (depth, pay) = (1.0 + 0.22 * (self.wave as f32 - 1.0), self.peril.pay());
            // There are fewer of them there than here, and each takes more felling.
            xp += pay * depth * (7.0 * v.kills as f32 + if v.won { 170.0 } else { 0.0 });
            gold += (pay * (v.kills * (3 + self.wave) / 2 + if v.won { 90 + 30 * self.wave } else { 0 }) as f32) as u32;
            self.kills += v.kills;
            if v.won {
                won += 1;
                let at = self.player.pos + vec2(0.0, 70.0) + crate::combat::turned(vec2(46.0, 0.0), won as f32);
                self.drop_loot(at, false, true, self.peril);
                self.drop_stone(at + vec2(40.0, 20.0));
                self.site_won(v.site);
                self.story.plane = v.site.in_3d().unwrap_or(0) as u8 % 6;
            }
        }
        self.wave = here;
        self.player.gold += gold;
        self.gain_xp(xp);
        self.save_wanted = true;
        if last.flat {
            self.enter_rift(Door::Map(last.site));
            return true;
        }
        if xp > 0.0 {
            self.banner = if won > 0 { format!("LEVELS WON: {won}   +{xp:.0} XP   +{gold} GOLD") } else { format!("+{xp:.0} XP   +{gold} GOLD") };
            self.banner_timer = 5.0;
            self.sfx.push(Sfx::Quest);
        }
        false
    }

    /// A level's Guardian has fallen: the gate in town leads to the first one not yet won now, or after
    /// the last to the first again. Returns whether it was the first time.
    pub fn site_won(&mut self, site: Site) -> bool {
        if self.sites_won.len() < Site::ALL.len() {
            self.sites_won.resize(Site::ALL.len(), 0);
        }
        let won = &mut self.sites_won[site.slot()];
        *won += 1;
        let first = *won == 1;
        self.story.pilgrims_gate_defeated |= site.next().is_none();
        if site.level() == FIFTH && !self.story.fifth_defeated {
            self.story.fifth_defeated = true;
            self.whispered = ("The Oblivion Gate is open, in the north-east of Lastlight.".to_owned(), 7.0);
        }
        if first {
            // The first time teaches more than any other: a good part of a level, whatever the level.
            self.gain_xp(self.player.xp_next * 0.30);
        }
        self.painted = self.unwon().unwrap_or(site.next().map_or(0, Site::level));
        first
    }

    /// The first painted level nobody has won yet, as a place in `Site::ALL`.
    pub fn unwon(&self) -> Option<usize> {
        Site::ALL.iter().position(|s| self.sites_won.get(s.slot()).is_none_or(|&w| w == 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::Place;

    #[test]
    fn what_the_page_kept_is_read_and_nonsense_is_not() {
        let v = read("Monk 2 31 won;Monk 3 9 left;;Monk 9 1 won;Nobody 1 1 won;Monk 1;Wizard 6 99999 flat");
        assert_eq!(v.len(), 3);
        assert_eq!(v[0], Visit { class: Class::Monk, site: Site::Forge, kills: 31, won: true, flat: false, spent: None });
        assert!(!v[1].won && v[2].flat && v[2].kills == 300 && v[2].class == Class::Wizard);
        assert!(read("").is_empty());
        let v = read("Monk 2 4 spent;Monk 2 7 spent;Monk 2 3 left");
        assert!(v.len() == 2 && v[0].spent == Some(Blessing::Storms) && v[0].kills == 0 && v[1].spent.is_none());
    }

    #[test]
    fn a_hero_is_paid_once_for_each_level_and_the_gate_moves_on() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        let (level, gold) = (g.player.level, g.player.gold);
        assert!(!g.bring_back(&read("Monk 1 30 won;Monk 2 30 won;Monk 3 12 left")));
        assert!(g.player.level > level && g.player.gold > gold + 200 && g.kills == 72);
        assert_eq!((g.painted, g.sites_won[0], g.sites_won[1], g.sites_won[2]), (2, 1, 1, 0));
        assert_eq!(g.loot.iter().filter(|l| l.item.rarity == crate::loot::Rarity::Legendary).count(), 2);
        assert_eq!(g.place, Place::Reach);
        assert!(!g.bring_back(&[]));
        // What was called down there is gone here.
        g.player.held = vec![Blessing::Wrath, Blessing::Stone];
        assert!(g.for_3d().ends_with(" 02"));
        g.bring_back(&read("Monk 3 2 spent;Monk 3 4 left"));
        assert!(g.player.held == [Blessing::Wrath] && g.for_3d().ends_with(" 0"));
        // Rather here than there.
        assert!(g.bring_back(&read("Monk 3 0 flat")));
        assert_eq!(g.place, Place::Rift(Door::Map(Site::Temple)));
    }

    #[test]
    fn levels_added_since_are_come_to_and_what_was_won_is_kept() {
        let mut g = Game::new(Class::Monk);
        // Saved when there were six: all but the Throne won.
        g.sites_won = vec![1, 1, 1, 1, 1, 0];
        assert_eq!(g.unwon().map(|i| Site::ALL[i]), Some(Site::Catacombs));
        g.site_won(Site::Catacombs);
        assert_eq!(g.next_site(), Site::Nest);
        assert_eq!(g.sites_won[..6], [1, 1, 1, 1, 1, 0], "the old ones are where they were");
        // The Crater leads straight on for whoever is walking; the gate in town goes back for what was missed.
        assert_eq!(Site::Crater.next(), Some(Site::Moor));
        for s in Site::ALL {
            assert_eq!(s.in_3d().and_then(|n| Site::from_3d(n as usize)), s.in_3d().map(|_| *s));
        }
        assert_eq!(Site::ALL.iter().filter(|s| s.in_3d().is_some()).count(), 6);
    }

    #[test]
    fn the_inter_dimensional_gate_stands_when_the_tale_is_told() {
        let mut g = Game::new(Class::Druid);
        let stands = |g: &Game| g.map.portals.iter().any(|p| p.1 == Door::Between);
        g.story.chapter = 36;
        g.enter_reach(None);
        assert!(!stands(&g));
        g.story.chapter = 37;
        g.enter_reach(None);
        assert!(stands(&g) && g.story.open(Door::Between));
        // Won there, the next time leads one further; coming home one stands before the gate.
        g.bring_back(&read("Druid 2 20 won"));
        assert_eq!(g.story.plane, 2);
        let gate = g.map.portals.iter().find(|p| p.1 == Door::Between).expect("it stands").0;
        assert!(g.player.pos.distance(gate) < 260.0);
    }

    #[test]
    fn a_new_hero_goes_over_as_they_are() {
        for class in Class::ALL {
            let g = Game::new(class);
            let text = g.for_3d();
            let words: Vec<&str> = text.split(' ').collect();
            assert_eq!(words[0], format!("{class:?}"));
            assert!(words[1..3].iter().all(|w| (0.95..1.3).contains(&w.parse::<f32>().unwrap())), "{text}");
        }
    }
}
