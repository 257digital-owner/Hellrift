//! The tale of "The Breathing Nail": the script's scenes, their triggers, the Codex and the
//! backwards whispers. Every line here is the script's own.

use macroquad::prelude::*;

use crate::art::{alpha, centered_text, draw_rectangle, shadow_text, text_width, GOLD};
use crate::bag::{button, DIM, EDGE};
use crate::cutscene::{wrap, Cut};
use crate::game::Game;
use crate::hud::panel;
use crate::sites::Site;
use crate::sound::Sfx;
use crate::story::{Door, Line, Place, Who, OATHKEEPER, OCCULTI};

/// The film of each numbered scene, for those that have one. A number without a film shows its
/// words alone.
const FILMS: [Option<&str>; 8] =
    [None, Some("01_dont_turn_around"), None, Some("03_ferryman_refuses"), Some("04_hollow_saint_preaches"), Some("05_two_lodges"), None, Some("07_give_it_mine")];

/// The words of a scene, for a hero called `name`.
pub fn lines(scene: u8, name: &str) -> Vec<String> {
    let said = |all: &[&str]| all.iter().map(|&s| s.to_owned()).collect();
    match scene {
        1 => said(&["MAERA: Don't turn around. Something on the other side just said your name... backwards. Eight nails hold it shut. One of them is breathing.", "The gate bell tolls by itself. Chains drop. Doors crack open on purple light."]),
        2 => vec![format!("WHISPER: {}", whisper(name, 0)), "MAERA: Hear that? Closer than last time. Don't answer it. Not even in your head.".to_owned()],
        3 => said(&["FERRYMAN: No. Not you. The Rift already paid your toll.", "Coins fall upward from the water. A boat bell rings once. The fog closes."]),
        4 => said(&["HOLLOW SAINT: She told you not to turn around. Saints turn around. That is how we got hollow."]),
        5 => said(&["MAERA: Two lodges. Two locks for the same door. Choose who holds your name when you cannot."]),
        6 => said(&["MALACHOR: Pull the breathing nail, and I will say your name forwards. Once. Correctly.", "Leave the nail."]),
        _ => said(&["MAERA: It knows your name now. So give it a new one. Mine."]),
    }
}

/// A name said backwards, with the first `right` letters already in their places. At least the
/// last two are never right: it has not yet been said forwards.
pub fn whisper(name: &str, right: usize) -> String {
    let letters: Vec<char> = name.chars().flat_map(char::to_lowercase).collect();
    let right = right.min(letters.len().saturating_sub(2));
    let said: String = letters[..right].iter().chain(letters[right..].iter().rev()).collect();
    let mut rest = said.chars();
    rest.next().map(|first| first.to_uppercase().chain(rest).collect()).unwrap_or_default()
}

/// What the Codex holds, in the order it is unlocked.
const CODEX: [(&str, &str); 8] = [
    ("THE BREATHING NAIL", "Eight nails hold the Rift shut. Nobody alive drove them. Maera Vane keeps their keys, their bells, and their names, and she can hear both sides of the Rift at once, which is why she pauses in the wrong places and sometimes whispers over herself. One nail has started breathing. Through it, something on the other side is learning names backwards. A name said backwards is a door said backwards. If it ever says yours forwards, correctly, it can walk through wearing you. Every anchor boss guards a nail, and every one of them has heard the whisper. Each boss says your name a little closer to right."),
    ("THE EIGHT NAILS", "Eight nails hold it shut. One of them is breathing."),
    ("MAERA VANE", "Keeper of keys and toll bells. She listens to both sides. Do not ask her what she hears. She will tell you, backwards."),
    ("THE FERRYMAN'S TOLL", "The Ferryman takes no coin from the already-paid."),
    ("THE HOLLOW SAINT", "He turned around. That is how saints get hollow."),
    ("TWO LODGES", "Two locks for the same door. The Oathkeepers hold your name in the open. Occulti Opus Dei bury it where nothing can say it. Choose once. Choose forever."),
    ("MALACHOR'S OFFER", "He does not want the nail pulled. He wants you to want it pulled."),
    ("WHAT THE NAILS BECAME", "The Pilgrim Church drove eight nails into the land: stone, root, chain, candle, tide, furnace, sky and throne. For a hundred years they held. Then they began to feed on what they were buried in. Stone became Vharghul. Root became Sythra. Chain became Gorath. Candle became the Hollow Saint. Tide became Vesskar. Furnace became Kharzuul. Sky became Azh'Gorath. The throne nail was meant to rule the others, and the Oblivion Giant was set over it. What all eight held down is Malachor."),
];

fn entry_rect(i: usize) -> Rect {
    Rect::new(screen_width() / 2.0 - 470.0, screen_height() / 2.0 - 200.0 + i as f32 * 58.0, 300.0, 50.0)
}

fn close_rect() -> Rect {
    Rect::new(screen_width() / 2.0 + 330.0, screen_height() / 2.0 - 262.0, 140.0, 46.0)
}

/// Lines said by one person, kept for as long as the game runs, as a talk asks.
fn kept(who: Who, words: String) -> &'static [Line] {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static KEPT: OnceLock<Mutex<HashMap<String, &'static [Line]>>> = OnceLock::new();
    let mut all = KEPT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    all.entry(words.clone()).or_insert_with(|| {
        let line: &'static str = Box::leak(words.into_boxed_str());
        Box::leak(Box::new([(who, line)]))
    })
}

impl Game {
    /// Shows a numbered scene: its film where there is one and the page can play it.
    pub fn play_scene(&mut self, scene: u8) {
        let name = self.player.look.name();
        self.save_wanted = true;
        self.player.move_target = None;
        self.player.vel = Vec2::ZERO;
        match FILMS.get(scene as usize).copied().flatten() {
            Some(film) if crate::phone::HAS_FILMS => {
                let words = if self.subtitles { lines(scene, name).join("  ") } else { String::new() };
                crate::phone::film(film, &words);
            }
            _ => {
                self.pending_cut = Some((0.0, Cut::Tale(scene, name)));
                self.sfx.push(Sfx::Gate);
            }
        }
    }

    /// Maera greets the hero by name; later, she says what the last scene of theirs had her say.
    pub fn meet_maera(&mut self) {
        let name = self.player.look.name();
        let greeting = format!("{name}. The bell rang your name before you reached my gate. Eight nails hold the Rift shut. Tonight, they are listening.");
        if !self.story.name_heard {
            self.story.name_heard = true;
            crate::realm::raise_town_gates(&mut self.map, &self.story);
            self.banner = "THE PILGRIM'S GATE IS OPEN".to_owned();
            self.banner_timer = 6.0;
            self.play_scene(1);
            self.pending_talk = Some((0.6, kept(Who::Maera, greeting)));
            return;
        }
        let words = if self.story.maera_name_given {
            "It knows your name now. So give it a new one. Mine.".to_owned()
        // Her own words from the script, until she is given new ones for these.
        } else if self.story.nail_refused {
            "Don't answer it. Not even in your head.".to_owned()
        } else if self.story.hollow_saint_met {
            "Don't turn around.".to_owned()
        } else if self.story.side != 0 {
            "Two lodges. Two locks for the same door. Choose who holds your name when you cannot.".to_owned()
        } else if self.story.whisper > 0 {
            "Hear that? Closer than last time. Don't answer it. Not even in your head.".to_owned()
        } else {
            greeting
        };
        self.open_talk(kept(Who::Maera, words), false);
    }

    /// The scene a painted level opens with, if the script gives it one not yet seen.
    pub fn scripted_arrival(&mut self, site: Site) -> bool {
        if !self.story.name_heard {
            return false;
        }
        match site {
            Site::Dock if !self.story.toll_paid => {
                self.story.toll_paid = true;
                self.play_scene(3);
                true
            }
            Site::Throne if !self.story.maera_name_given => {
                self.story.maera_name_given = true;
                self.play_scene(7);
                true
            }
            _ => false,
        }
    }

    /// The Hollow Saint fights alone, and preaches the first time before he does.
    pub fn saint_alone(&mut self) {
        self.enemies.retain(|e| e.boss);
        // He always knows the name.
        self.story.whisper = self.story.whisper.max(1);
        if !self.story.hollow_saint_met {
            self.story.hollow_saint_met = true;
            self.play_scene(4);
        }
    }

    /// Coming up to the breathing nail, once its keeper has fallen: Malachor's offer, refused.
    fn altar_nail(&mut self) {
        let chapel = self.place == Place::Rift(Door::Map(Site::Chapel));
        let fallen = self.sites_won.get(Site::Chapel.slot()).is_some_and(|&won| won > 0);
        let guarded = self.enemies.iter().any(|e| e.boss && e.hp > 0.0) || self.waking().is_some();
        let near = self.map.colossus.is_some_and(|c| c.distance(self.player.pos) < 170.0);
        if chapel && fallen && !guarded && near && !self.story.nail_refused {
            self.story.nail_refused = true;
            self.play_scene(6);
        }
    }

    /// The nail shrine and the whispers, and the whisper's banner fading.
    pub fn update_story(&mut self, dt: f32) {
        self.whispered.1 = (self.whispered.1 - dt).max(0.0);
        self.altar_nail();
        let at = self.player.pos;
        if self.story.name_heard && self.story.whisper == 0 && self.quest.shrines.iter().any(|s| s.pos.distance(at) < 110.0) {
            self.story.whisper = 1;
            self.play_scene(2);
        }
        let name = self.player.look.name();
        let throne = self.place == Place::Rift(Door::Map(Site::Throne)) && self.story.maera_name_given;
        let Some(boss) = self.enemies.iter_mut().find(|e| e.boss && e.awake && e.hp > 0.0) else {
            self.hailed = false;
            return;
        };
        if self.hailed || self.story.whisper == 0 {
            return;
        }
        self.hailed = true;
        let words = if throne {
            // He calls her name in place of theirs, and the mistake is the hero's opening.
            boss.stagger = boss.stagger.max(4.0);
            format!("MALACHOR: {}...", whisper("Maera", 0))
        } else {
            let right = self.story.whisper as usize - 1;
            self.story.whisper = self.story.whisper.saturating_add(1);
            format!("\"{}...\"", whisper(name, right))
        };
        self.whispered = (words, 4.0);
    }

    /// The shard a nail's keeper leaves, the first time they fall. The last one's belongs to the ending.
    pub fn claim_shard(&mut self, site: Site) {
        const COUNT: [&str; 9] = ["None", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "All eight"];
        let Some(nail) = site.nail().filter(|_| site != Site::Throne) else { return };
        let words = format!("The {nail} Shard is yours, and the scar in your chest burns. {} of the eight nails.", COUNT[self.shards().min(8)]);
        self.pending_talk = Some((2.2, kept(Who::Tale, words)));
    }

    /// Ends the tale when the last Guardian falls, with the line of the hero's lodge.
    pub fn story_ends(&mut self) {
        if !self.story.maera_name_given || self.story.story_complete {
            return;
        }
        self.story.story_complete = true;
        self.save_wanted = true;
        let line = match self.story.side {
            OATHKEEPER => "Maera's name is spoken forwards at dawn, and the gate stays shut.",
            OCCULTI => "Maera's name is buried with the eighth nail, and no one says it again.",
            _ => return,
        };
        self.pending_talk = Some((1.8, kept(Who::Tale, line.to_owned())));
    }

    fn codex_open_to(&self, i: usize) -> bool {
        match i {
            0..=2 => self.story.name_heard,
            3 => self.story.toll_paid,
            4 => self.story.hollow_saint_met,
            5 => self.story.side != 0,
            7 => self.shards() > 0,
            _ => self.story.nail_refused,
        }
    }

    pub fn codex_click(&mut self, at: Vec2) {
        if close_rect().contains(at) {
            self.codex = None;
        } else if let Some(i) = (0..CODEX.len()).find(|&i| entry_rect(i).contains(at)) {
            self.codex = Some(i);
        }
    }

    pub fn draw_codex(&self, chosen: usize) {
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.0, 0.06, 0.85));
        panel(sw / 2.0 - 490.0, sh / 2.0 - 278.0, 980.0, 556.0, EDGE);
        centered_text("CODEX", sw / 2.0, sh / 2.0 - 228.0, 40.0, GOLD);
        button(close_rect(), "CLOSE", true);
        for (i, (title, _)) in CODEX.iter().enumerate() {
            let open = self.codex_open_to(i);
            button(entry_rect(i), if open { title } else { "- - -" }, open);
        }
        let (title, words) = CODEX[chosen.min(CODEX.len() - 1)];
        let (x, y) = (sw / 2.0 - 140.0, sh / 2.0 - 176.0);
        if !self.codex_open_to(chosen) {
            shadow_text("Not yet written.", x, y, 24.0, DIM);
            return;
        }
        shadow_text(title, x, y, 28.0, GOLD);
        for (n, line) in wrap(words, |line| text_width(line, 20.0) <= 600.0).iter().enumerate() {
            shadow_text(line, x, y + 40.0 + n as f32 * 25.0, 20.0, alpha(WHITE, 0.92));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    #[test]
    fn the_whisper_comes_closer_and_is_never_right() {
        assert_eq!(whisper("Torvek", 0), "Kevrot");
        assert_eq!(whisper("Torvek", 1), "Tkevro");
        assert_eq!(whisper("Torvek", 99), "Torvke");
        assert_ne!(whisper("Bram", 99), "Bram");
        assert_eq!(whisper("Maera", 0), "Aream");
    }

    #[test]
    fn the_hollow_saint_fights_alone_and_the_nail_is_refused_once() {
        let mut g = Game::new(Class::Barbarian);
        g.enter_reach(None);
        g.enter_rift(Door::Map(Site::Chapel));
        assert!(!g.enemies.is_empty() && g.map.colossus.is_some());
        g.saint_alone();
        assert!(g.enemies.is_empty() && g.story.hollow_saint_met && g.story.whisper == 1);
        g.player.pos = g.map.colossus.unwrap_or_default() + vec2(0.0, 100.0);
        g.pending_cut = None;
        g.altar_nail();
        assert!(!g.story.nail_refused, "not while he guards it");
        g.site_won(Site::Chapel);
        g.quest.boss = false;
        g.altar_nail();
        assert!(g.story.nail_refused && g.pending_cut.is_some());
        assert_eq!(Site::Chapel.next(), Some(Site::Throne));
    }

    #[test]
    fn walking_into_the_gate_maera_opens_begins_the_story() {
        let mut g = Game::new(Class::Barbarian);
        g.enter_reach(None);
        assert!(!g.map.portals.iter().any(|p| p.1 == Door::Pilgrim), "shut until she opens it");
        g.meet_maera();
        let gate = g.map.portals.iter().find(|p| p.1 == Door::Pilgrim).expect("she opens it").0;
        let stand = gate + vec2(0.0, 44.0);
        assert!(g.map.free(stand) > 20.0, "the hero can stand in it");
        (g.pending_cut, g.pending_talk) = (None, None);
        // The gates and the fade, without the rest of a frame, which wants a window.
        for _ in 0..600 {
            (g.player.pos, g.talk) = (stand, None);
            g.update_tale(1.0 / 30.0);
            if g.departing(1.0 / 30.0) && g.place != Place::Reach {
                break;
            }
        }
        assert_eq!(g.place, Place::Rift(Door::Map(g.next_site())));
        g.enter_reach(None);
        assert!(g.map.portals.iter().any(|p| p.1 == Door::Pilgrim), "it stays open");
    }

    #[test]
    fn eight_places_keep_a_nail_and_the_tale_always_knows_the_next_step() {
        assert_eq!(Site::ALL.iter().filter(|s| s.nail().is_some()).count(), 8);
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        g.story.chapter = 200;
        assert!(g.task().contains("Maera") && g.tale_goal().is_some());
        g.story.name_heard = true;
        g.enter_reach(None);
        for &site in Site::ALL {
            if site == Site::Chapel {
                // No way in without an oath, by the gate or from the level before.
                assert!(g.task().contains("Choose"));
                g.enter_rift(Door::Map(Site::Below));
                g.quest.depart = Some(0.1);
                g.departing(0.2);
                assert_eq!(g.place, Place::Reach);
                g.story.side = OCCULTI;
            }
            assert!(g.task().contains(site.title()) && g.tale_goal().is_some(), "{site:?}: {}", g.task());
            let had = g.shards();
            g.enter_rift(Door::Map(site));
            g.pending_talk = None;
            g.warden_fell(g.map.arena);
            assert_eq!(g.shards(), had + usize::from(site.nail().is_some()));
            assert_eq!(g.pending_talk.is_some(), site.nail().is_some() && site != Site::Throne);
            g.enter_reach(None);
        }
        assert_eq!(g.shards(), 8);
        g.story.story_complete = true;
        assert_eq!(g.chapter_title(), "The Reach Endures");
    }

    #[test]
    fn a_heros_scenes_each_play_once() {
        let mut g = Game::new(Class::Barbarian);
        assert!(!g.scripted_arrival(Site::Dock), "before the tale has begun");
        g.meet_maera();
        assert!(g.story.name_heard && g.pending_cut.is_some() && g.pending_talk.is_some());
        assert!(g.scripted_arrival(Site::Dock) && g.story.toll_paid);
        assert!(!g.scripted_arrival(Site::Dock));
        assert!(g.scripted_arrival(Site::Throne) && g.story.maera_name_given);
        g.story.side = OCCULTI;
        g.story_ends();
        assert!(g.story.story_complete);
    }
}
