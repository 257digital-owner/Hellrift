//! The character screen: what is worn, what is in the bag, and how they compare.
//! Everything here works with a mouse click or a tap.

use macroquad::prelude::*;

use crate::art::{GOLD, self, alpha, centered_text, mix, shadow_text, Art};
use crate::art::{draw_circle, draw_rectangle, draw_rectangle_lines, draw_triangle};
use crate::game::Game;
use crate::gear::{Item, Slot};
use crate::evolve::title;
use crate::hud::panel;
use crate::fx::burst;
use crate::loot::item_icon;
use crate::mirror;
use crate::panes::{tab_rect, Tab};
use crate::player::class_def;
use crate::sound::Sfx;
use crate::stones::{gem_icon, Stone};

pub const BAG_SIZE: usize = 12;
pub const EDGE: Color = Color::new(0.62, 0.43, 0.18, 1.0);
pub const LIT: Color = Color::new(1.0, 0.82, 0.42, 1.0);
pub const DIM: Color = Color::new(0.72, 0.70, 0.80, 1.0);

/// What the player last tapped.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Worn(usize),
    Bag(usize),
    /// Every spare piece, waiting for a second tap to be salvaged.
    Spares,
}

pub fn frame() -> Rect {
    Rect::new(screen_width() / 2.0 - 480.0, 62.0_f32.max(screen_height() / 2.0 - 262.0), 960.0, 524.0)
}
fn worn_rect(i: usize) -> Rect {
    let f = frame();
    Rect::new(f.x + 20.0, f.y + 58.0 + i as f32 * 48.0, 300.0, 42.0)
}
fn bag_rect(i: usize) -> Rect {
    let f = frame();
    Rect::new(f.x + 344.0 + (i % 4) as f32 * 68.0, f.y + 84.0 + (i / 4) as f32 * 68.0, 60.0, 60.0)
}
fn close_rect() -> Rect {
    let f = frame();
    Rect::new(f.x + f.w - 60.0, f.y + 8.0, 50.0, 44.0)
}
fn equip_rect() -> Rect {
    let f = frame();
    Rect::new(f.x + 344.0, f.y + 288.0, 128.0, 46.0)
}
fn salvage_rect() -> Rect {
    let e = equip_rect();
    Rect::new(e.x + 136.0, e.y, 128.0, 46.0)
}
fn salvage_all_rect() -> Rect {
    let e = equip_rect();
    Rect::new(e.x, e.y + 52.0, 264.0, 46.0)
}

fn temper_rect() -> Rect {
    let f = frame();
    Rect::new(f.x + 640.0, f.y + f.h - 66.0, 296.0, 50.0)
}

fn stone_rect(i: usize) -> Rect {
    let f = frame();
    Rect::new(f.x + 344.0 + (i % 4) as f32 * 68.0, f.y + 402.0 + (i / 4) as f32 * 58.0, 60.0, 52.0)
}

/// A plain frame for a slot; the riveted `panel` is too busy at this size.
pub fn plate(r: Rect, edge: Color) {
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.05, 0.04, 0.08, 0.9));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 4.0, edge);
}

pub fn button(r: Rect, text: &str, on: bool) {
    panel(r.x, r.y, r.w, r.h, if on { LIT } else { Color::new(0.34, 0.28, 0.30, 1.0) });
    let size = crate::world_map::fitting(text, 22.0, r.w - 20.0);
    centered_text(text, r.x + r.w / 2.0, r.y + r.h / 2.0 + 7.0, size, if on { WHITE } else { DIM });
}

impl Game {
    /// Puts an item on if it beats what is worn, otherwise keeps or sells it.
    /// Returns what to tell the player.
    pub fn take_item(&mut self, item: Item) -> (String, Color) {
        let color = item.rarity.color();
        let slot = item.slot as usize;
        if self.player.gear[slot].as_ref().is_none_or(|worn| item.score() > worn.score()) {
            let text = format!("EQUIPPED {}", item.name);
            if let Some(old) = self.player.gear[slot].replace(item) {
                self.stow(old);
            }
            self.player.refresh();
            (text, color)
        } else {
            let name = item.name.clone();
            match self.stow(item) {
                0 => (format!("Bag: {name}"), color),
                gold => (format!("Salvaged +{gold} gold"), GOLD),
            }
        }
    }

    /// Into the bag. Plain items, or the worst one when it is full, turn into gold.
    fn stow(&mut self, item: Item) -> u32 {
        let mut sold = None;
        if item.bonuses.is_empty() {
            sold = Some(item);
        } else {
            self.player.bag.push(item);
            if self.player.bag.len() > BAG_SIZE {
                let worst = (0..self.player.bag.len())
                    .min_by(|&a, &b| self.player.bag[a].score().total_cmp(&self.player.bag[b].score()));
                sold = worst.map(|i| self.player.bag.remove(i));
            }
        }
        let gold = sold.map_or(0, |i| i.gold());
        self.player.gold += gold;
        gold
    }

    /// Whether something in the bag is no better than what is worn in its place.
    fn spare(&self, item: &Item) -> bool {
        self.player.gear[item.slot as usize].as_ref().is_some_and(|worn| item.score() <= worn.score())
    }

    /// How many spare pieces the bag holds, and what they would fetch.
    pub fn spares(&self) -> (usize, u32) {
        self.player.bag.iter().filter(|i| self.spare(i)).fold((0, 0), |(n, gold), i| (n + 1, gold + i.gold()))
    }

    /// Turns every spare piece into gold at once. Whatever is better than what is worn stays.
    pub fn salvage_all(&mut self) {
        let (n, gold) = self.spares();
        if n == 0 {
            return;
        }
        let bag = std::mem::take(&mut self.player.bag);
        self.player.bag = bag.into_iter().filter(|i| !self.spare(i)).collect();
        self.player.gold += gold;
        self.pick = None;
        self.sfx.push(Sfx::Gold);
        self.sfx.push(Sfx::Crunch);
        self.save_wanted = true;
    }

    /// Handles a click or tap while the character screen is open.
    pub fn click_bag(&mut self, at: Vec2) {
        let done = if self.fresh { self.begin_tapped(at) } else { close_rect().contains(at) };
        if done {
            self.fresh = false;
            self.bag_open = false;
            self.sfx.push(Sfx::Click);
            return;
        }
        for (i, tab) in [Tab::Gear, Tab::Growth, Tab::Powers, Tab::Look].into_iter().enumerate().filter(|t| t.1 != Tab::Look || !self.player.class.earned()) {
            if tab_rect(i).contains(at) {
                self.tab = tab;
                self.sfx.push(Sfx::Click);
                return;
            }
        }
        match self.tab {
            Tab::Gear => self.click_gear(at),
            Tab::Growth => self.click_growth(at),
            Tab::Powers => {}
            Tab::Look => self.click_look(at),
        }
    }

    fn click_gear(&mut self, at: Vec2) {
        if salvage_all_rect().contains(at) {
            // The first tap shows what would go, the second does it.
            if self.pick == Some(Pick::Spares) {
                self.salvage_all();
            } else if self.spares().0 > 0 {
                self.pick = Some(Pick::Spares);
                self.sfx.push(Sfx::Click);
            }
            return;
        }
        if self.pick == Some(Pick::Spares) {
            self.pick = None;
        }
        for i in 0..6 {
            if worn_rect(i).contains(at) {
                self.pick = Some(Pick::Worn(i));
                self.gem_look = None;
                self.sfx.push(Sfx::Click);
            }
        }
        for i in 0..self.player.bag.len() {
            if bag_rect(i).contains(at) {
                self.pick = Some(Pick::Bag(i));
                self.sfx.push(Sfx::Click);
            }
        }
        if temper_rect().contains(at) {
            self.temper();
            return;
        }
        if let (Some(Pick::Worn(slot)), Some(i)) = (self.pick, (0..Stone::KINDS).find(|&i| stone_rect(i).contains(at))) {
            let s = Stone::ALL[i];
            self.gem_look = Some(s);
            if self.player.stones[i] > 0 {
                self.player.set_stone(slot, s);
                self.save_wanted = true;
                self.sfx.push(Sfx::Gem);
            } else {
                self.sfx.push(Sfx::Click);
            }
            return;
        }
        let Some(Pick::Bag(i)) = self.pick.filter(|_| equip_rect().contains(at) || salvage_rect().contains(at)) else {
            return;
        };
        if i >= self.player.bag.len() {
            return;
        }
        let item = self.player.bag.remove(i);
        if equip_rect().contains(at) {
            let slot = item.slot as usize;
            if let Some(old) = self.player.gear[slot].replace(item) {
                self.player.bag.insert(i, old);
            }
            self.player.refresh();
            self.pick = Some(Pick::Worn(slot));
            self.sfx.push(Sfx::Equip);
        } else {
            self.player.gold += item.gold();
            self.pick = None;
            self.sfx.push(Sfx::Gold);
        }
        self.save_wanted = true;
    }

    /// The chosen item, wherever it is.
    fn chosen(&self) -> Option<&Item> {
        match self.pick? {
            Pick::Worn(i) => self.player.gear[i].as_ref(),
            Pick::Bag(i) => self.player.bag.get(i),
            Pick::Spares => None,
        }
    }

    /// Spends gold to improve the chosen item.
    fn temper(&mut self) {
        let Some(cost) = self.chosen().and_then(Item::temper_cost).filter(|&c| c <= self.player.gold) else { return };
        let item = match self.pick {
            Some(Pick::Worn(i)) => self.player.gear[i].as_mut(),
            Some(Pick::Bag(i)) => self.player.bag.get_mut(i),
            Some(Pick::Spares) | None => None,
        };
        if let Some(item) = item {
            item.plus += 1;
            self.player.gold -= cost;
            self.player.refresh();
            self.sfx.push(Sfx::Equip);
            self.sfx.push(Sfx::Crunch);
            self.save_wanted = true;
            burst(&mut self.particles, self.player.pos, GOLD, 30, 260.0);
        }
    }

    pub fn draw_bag(&self, art: &Art) {
        art::layer();
        let f = frame();
        let p = &self.player;
        if self.tab == Tab::Look {
            self.draw_mirror(art);
        } else {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.0, 0.05, 0.66));
            panel(f.x, f.y, f.w, f.h, EDGE);
            shadow_text(if p.class.earned() { crate::player::class_def(p.class).name } else { p.look.name() }, f.x + 22.0, f.y + 27.0, 27.0, GOLD);
            shadow_text(&format!("{}, level {}", title(p.class, p.form()), p.level), f.x + 22.0, f.y + 47.0, 18.0, DIM);
        }
        if !self.fresh {
            button(close_rect(), "X", true);
        }
        for (i, (tab, text)) in [(Tab::Gear, "GEAR"), (Tab::Growth, "GROWTH"), (Tab::Powers, "POWERS"), (Tab::Look, "LOOK")].into_iter().enumerate() {
            if tab == Tab::Look && p.class.earned() {
                continue;
            }
            let r = tab_rect(i);
            button(r, text, self.tab == tab);
            if tab == Tab::Growth && p.points_left() > 0 {
                draw_circle(r.x + r.w - 8.0, r.y + 6.0, 8.0, Color::new(1.0, 0.30, 0.20, 1.0));
            }
        }
        match self.tab {
            Tab::Gear => self.draw_gear(),
            Tab::Growth => self.draw_growth(),
            Tab::Powers => self.draw_earned(),
            Tab::Look => {}
        }
    }

    fn draw_gear(&self) {
        let f = frame();
        let p = &self.player;

        for (i, slot) in Slot::ALL.into_iter().enumerate() {
            let r = worn_rect(i);
            plate(r, if self.pick == Some(Pick::Worn(i)) { LIT } else { alpha(EDGE, 0.7) });
            match &p.gear[i] {
                Some(item) => {
                    item_icon(slot, vec2(r.x + 24.0, r.y + 20.0), item.rarity.color());
                    shadow_text(&item.label(), r.x + 46.0, r.y + 19.0, 16.0, item.rarity.color());
                    shadow_text(&format!("{}   power {:.0}", slot.name(), item.power), r.x + 46.0, r.y + 35.0, 14.0, DIM);
                }
                None => shadow_text(&format!("{} - empty", slot.name()), r.x + 46.0, r.y + 27.0, 16.0, alpha(DIM, 0.6)),
            }
            match p.sockets[i] {
                Some(s) => gem_icon(s, vec2(r.x + r.w - 17.0, r.y + r.h - 14.0), 9.0, 1.0),
                None => draw_circle(r.x + r.w - 17.0, r.y + r.h - 14.0, 5.0, Color::new(0.16, 0.13, 0.20, 1.0)),
            }
        }

        let lines = [
            format!("Damage {:.0}   Life {:.0}", p.damage(), p.max_hp),
            format!("Crit {:.0}%   Speed {:+.0}%   Cooldowns {:.0}%", p.crit() * 100.0, (p.speed() / class_def(p.class).speed - 1.0) * 100.0, (p.cooldown(1.0) - 1.0) * 100.0),
        ];
        for (i, line) in lines.iter().enumerate() {
            shadow_text(line, f.x + 22.0, f.y + 372.0 + i as f32 * 24.0, 18.0, WHITE);
        }

        if !matches!(self.pick, Some(Pick::Worn(_))) {
            mirror::hint(vec2(f.x + 22.0, f.y + f.h - 44.0));
        }
        shadow_text(&format!("Bag {}/{}     Gold {}", p.bag.len(), BAG_SIZE, p.gold), f.x + 344.0, f.y + 74.0, 18.0, DIM);
        for i in 0..BAG_SIZE {
            let r = bag_rect(i);
            let going = self.pick == Some(Pick::Spares) && p.bag.get(i).is_some_and(|item| self.spare(item));
            let chosen = going || self.pick == Some(Pick::Bag(i)) && i < p.bag.len();
            plate(r, if chosen { LIT } else { alpha(EDGE, 0.7) });
            if let Some(item) = p.bag.get(i) {
                draw_rectangle(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0, alpha(item.rarity.color(), 0.16));
                item_icon(item.slot, vec2(r.x + 30.0, r.y + 28.0), item.rarity.color());
                let worn = p.gear[item.slot as usize].as_ref().map_or(0.0, Item::score);
                if item.score() > worn {
                    draw_triangle(vec2(r.x + 50.0, r.y + 8.0), vec2(r.x + 44.0, r.y + 18.0), vec2(r.x + 56.0, r.y + 18.0), GREEN);
                }
            }
        }
        let bagged = matches!(self.pick, Some(Pick::Bag(i)) if i < p.bag.len());
        button(equip_rect(), "EQUIP", bagged);
        button(salvage_rect(), "SALVAGE", bagged);
        let (n, gold) = self.spares();
        let all = match (n, self.pick) {
            (0, _) => "NO SPARES TO SALVAGE".to_owned(),
            (_, Some(Pick::Spares)) => format!("TAP AGAIN: {n} FOR {gold} GOLD"),
            _ => format!("SALVAGE ALL {n} SPARES"),
        };
        button(salvage_all_rect(), &all, n > 0);

        // The chosen item, and what is worn in its place.
        let x = f.x + 640.0;
        match self.pick {
            Some(Pick::Bag(i)) if i < p.bag.len() => {
                let item = &p.bag[i];
                let y = self.describe(item, "In the bag", x, f.y + 74.0);
                match &p.gear[item.slot as usize] {
                    Some(worn) => {
                        self.describe(worn, "Worn now", x, y + 22.0);
                    }
                    None => shadow_text("Nothing worn there yet", x, y + 30.0, 17.0, DIM),
                }
                self.difference(item, f.x + 344.0, f.y + 410.0);
            }
            Some(Pick::Worn(i)) => {
                let y = p.gear[i].as_ref().map_or(f.y + 74.0, |item| self.describe(item, "Worn", x, f.y + 74.0));
                self.draw_stones(i, vec2(x, y + 24.0));
            }
            Some(Pick::Spares) => {
                shadow_text(&format!("{n} spare pieces will turn into {gold} gold."), x, f.y + 92.0, 18.0, WHITE);
                shadow_text("Anything better than what you wear stays.", x, f.y + 118.0, 17.0, DIM);
            }
            _ => shadow_text("Tap an item to compare it", x, f.y + 92.0, 18.0, DIM),
        }
        if let Some(item) = self.chosen() {
            match item.temper_cost() {
                Some(cost) => button(temper_rect(), &format!("TEMPER TO +{}   {cost} gold", item.plus + 1), cost <= p.gold),
                None => centered_text("Tempered as far as it goes", temper_rect().x + 148.0, temper_rect().y + 30.0, 18.0, GOLD),
            }
        }
        if !matches!(self.pick, Some(Pick::Worn(_))) {
            shadow_text("Better finds are put on for you. The bag holds the rest.", f.x + 22.0, f.y + f.h - 20.0, 16.0, DIM);
        }
    }

    /// The gems found so far, and what the one set in this place does, written at `at`.
    fn draw_stones(&self, slot: usize, at: Vec2) {
        let p = &self.player;
        let r = stone_rect(0);
        shadow_text(&format!("Gems: tap one to set it with your {}", Slot::ALL[slot].name().to_lowercase()), r.x, r.y - 10.0, 16.0, DIM);
        for (i, s) in Stone::ALL.into_iter().enumerate() {
            let r = stone_rect(i);
            let (rank, _) = Stone::rank(p.stones[i]);
            let here = p.sockets[slot] == Some(s);
            plate(r, if here { LIT } else if p.sockets.contains(&Some(s)) { s.color() } else { alpha(EDGE, 0.6) });
            gem_icon(s, vec2(r.x + 30.0, r.y + 23.0), 13.0, if rank > 0 { 1.0 } else { 0.24 });
            for k in 0..rank {
                draw_circle(r.x + 30.0 + (f32::from(k) - f32::from(rank - 1) / 2.0) * 8.0, r.y + 44.0, 2.6, GOLD);
            }
        }
        let Some(s) = self.gem_look.or(p.sockets[slot]) else {
            let words = if p.stones.iter().all(|&n| n == 0) { "Guardians always drop a gem," } else { "No gem is set here." };
            shadow_text(words, at.x, at.y, 17.0, DIM);
            if p.stones.iter().all(|&n| n == 0) {
                shadow_text("and Brutes sometimes do.", at.x, at.y + 21.0, 17.0, DIM);
            }
            return;
        };
        let count = p.stones[s as usize];
        let (rank, next) = Stone::rank(count);
        shadow_text(&if rank > 0 { format!("{}, rank {rank}", s.name()) } else { format!("{} (not found yet)", s.name()) }, at.x, at.y, 19.0, s.color());
        for (n, line) in s.effect(rank.max(1)).into_iter().enumerate() {
            shadow_text(&line, at.x, at.y + 23.0 + n as f32 * 21.0, 17.0, WHITE);
        }
        if let (Some(next), true) = (next, rank > 0) {
            shadow_text(&format!("{count} of {next} found for rank {}", rank + 1), at.x, at.y + 66.0, 16.0, DIM);
        }
    }

    /// Writes an item's details and returns the y below them.
    fn describe(&self, item: &Item, title: &str, x: f32, y: f32) -> f32 {
        let c = item.rarity.color();
        shadow_text(title, x, y, 16.0, DIM);
        shadow_text(&item.label(), x, y + 24.0, 19.0, c);
        shadow_text(&format!("{} {}   power {:.0}", item.rarity.name(), item.slot.name(), item.power), x, y + 46.0, 16.0, mix(c, WHITE, 0.6));
        shadow_text(&format!("+{:.0} damage", item.damage()), x, y + 70.0, 17.0, WHITE);
        let mut y = y + 70.0;
        for &(kind, v) in &item.bonuses {
            y += 22.0;
            shadow_text(&kind.describe(item.bonus(v)), x, y, 17.0, Color::new(0.60, 0.80, 1.0, 1.0));
        }
        y + 14.0
    }

    /// What wearing `item` would change, in green or red.
    fn difference(&self, item: &Item, x: f32, y: f32) {
        let mut gear = self.player.gear.clone();
        gear[item.slot as usize] = Some(item.clone());
        let (now, then) = (self.player.stats, crate::gear::Stats::of(&gear));
        let changes = [
            ("damage", then.damage - now.damage, ""),
            ("damage", then.more_damage - now.more_damage, "%"),
            ("life", then.life - now.life, ""),
            ("critical chance", then.crit - now.crit, "%"),
            ("move speed", then.speed - now.speed, "%"),
            ("cooldown reduction", then.cooldown - now.cooldown, "%"),
        ];
        shadow_text("If you wear it:", x, y, 16.0, DIM);
        let mut row = 0;
        for (what, by, unit) in changes {
            if by.abs() >= 0.5 {
                let c = if by > 0.0 { GREEN } else { Color::new(1.0, 0.35, 0.30, 1.0) };
                shadow_text(&format!("{by:+.0}{unit} {what}"), x + (row % 2) as f32 * 150.0, y + 22.0 + (row / 2) as f32 * 21.0, 16.0, c);
                row += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loot::Rarity;
    use crate::player::Class;
    use crate::rng::Rng;

    #[test]
    fn every_spare_piece_goes_at_once_and_nothing_better_does() {
        let mut g = Game::new(Class::Barbarian);
        let mut rng = Rng::new(9);
        g.player.gear = Default::default();
        g.player.bag.clear();
        let mut piece = |power: f32| Item::roll(&mut rng, Rarity::Rare, power);
        let worn = piece(50.0);
        let slot = worn.slot as usize;
        let like = |mut i: Item| {
            i.slot = Slot::ALL[slot];
            i
        };
        let (poor, poorer, better) = (like(piece(10.0)), like(piece(8.0)), like(piece(200.0)));
        let mut empty = piece(5.0);
        empty.slot = Slot::ALL[(slot + 1) % 6];
        g.player.gear[slot] = Some(worn);
        let gold = poor.gold() + poorer.gold();
        g.player.bag = vec![poor, better.clone(), poorer, empty.clone()];
        let had = g.player.gold;
        assert_eq!(g.spares(), (2, gold));
        g.salvage_all();
        assert_eq!(g.player.gold, had + gold);
        assert!(g.player.bag == [better, empty], "what is better, and what nothing is worn in place of, stays");
        g.salvage_all();
        assert_eq!(g.player.gold, had + gold, "and once is enough");
    }
}
