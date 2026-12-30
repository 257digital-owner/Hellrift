//! Saving heroes as JSON: `save.json` beside the game, or the browser's own storage.

use serde::{Deserialize, Serialize};

use crate::boons::Boon;
use crate::evolve::Perk;
use crate::gear::Item;
use crate::look::Look;
use crate::player::Class;
use crate::stones::{Peril, Stone};
use crate::story::Story;

/// One hero as saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hero {
    pub class: Class,
    pub level: u32,
    pub xp: f32,
    pub gold: u32,
    pub rift: u32,
    pub kills: u32,
    pub gear: [Option<Item>; 6],
    pub bag: Vec<Item>,
    // Added later: heroes saved before these existed load with the defaults.
    #[serde(default)]
    pub look: Look,
    /// Looks put by to be worn again.
    #[serde(default)]
    pub wardrobe: [Option<Look>; 3],
    #[serde(default)]
    pub attrs: [u32; 4],
    #[serde(default)]
    pub perks: Vec<Perk>,
    #[serde(default)]
    pub boons: Vec<Boon>,
    #[serde(default)]
    pub story: Story,
    #[serde(default)]
    pub stones: [u16; Stone::KINDS],
    #[serde(default)]
    pub sockets: [Option<Stone>; 6],
    #[serde(default)]
    pub peril: Peril,
    #[serde(default)]
    pub mark: Option<crate::checkpoint::Mark>,
    /// How often each painted place has been won.
    #[serde(default)]
    pub sites: Vec<u32>,
    /// The level the Painted Gate leads to, counting from 0.
    #[serde(default)]
    pub painted: usize,
    /// Which cut scenes have been shown.
    #[serde(default)]
    pub seen: u32,
    /// Blessings carried for later.
    #[serde(default)]
    pub held: Vec<crate::boons::Blessing>,
}

/// At most one hero of each class.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Save {
    pub heroes: Vec<Hero>,
    /// Graphics setting: 0 chooses by itself, then high, medium and low.
    #[serde(default)]
    pub graphics: u8,
    /// The phone is not to shake.
    #[serde(default)]
    pub still: bool,
    /// What is heard: 0 everything, 1 no music, 2 nothing.
    #[serde(default)]
    pub sound: u8,
    /// The fixed, wide camera is in use, not the close one.
    #[serde(default)]
    pub wide_camera: bool,
    /// Which keys and buttons do what, if not as at first: see `controls.rs`.
    #[serde(default)]
    pub controls: Vec<u8>,
    /// Story scenes are shown without their words.
    #[serde(default)]
    pub no_subtitles: bool,
    /// What this player proves to the online server that they are, and their friends there.
    #[serde(default)]
    pub soul: String,
    #[serde(default)]
    pub friends: Vec<crate::square::Friend>,
    /// What they go by on Discord, for their friends to see; and whether they speak when they are online.
    #[serde(default)]
    pub discord: String,
    #[serde(default)]
    pub voice: bool,
    /// What the others call this player, whether they have been asked for it, and whom they never want to meet again.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub named: bool,
    #[serde(default)]
    pub blocked: Vec<crate::square::Friend>,
    /// The line over their head in the lobby.
    #[serde(default)]
    pub status: String,
}

impl Save {
    /// The saved heroes, or none if there is no save or it cannot be read.
    pub fn load() -> Self {
        store::read().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }

    pub fn hero(&self, class: Class) -> Option<&Hero> {
        self.heroes.iter().find(|h| h.class == class)
    }

    /// The hero played last: `put` moves whoever it saves to the end. The loading screen is theirs.
    /// (The web page reads the same thing out of the save for itself.)
    pub fn latest(&self) -> Option<Class> {
        self.heroes.last().map(|h| h.class)
    }

    pub fn put(&mut self, hero: Hero) {
        self.heroes.retain(|h| h.class != hero.class);
        self.heroes.push(hero);
        self.write();
    }

    pub fn erase(&mut self, class: Class) {
        self.heroes.retain(|h| h.class != class);
        self.write();
    }

    pub fn write(&self) {
        if let Ok(text) = serde_json::to_string(self) {
            store::write(&text);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod store {
    use std::path::PathBuf;

    const FILE: &str = "save.json";

    /// In the folder the game was started from if there is a save there, and otherwise beside the
    /// program, wherever another game may have started it from.
    fn place() -> PathBuf {
        let here = PathBuf::from(FILE);
        if here.exists() {
            return here;
        }
        std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(FILE))).unwrap_or(here)
    }

    pub fn read() -> Option<String> {
        std::fs::read_to_string(place()).ok()
    }
    /// Writes a new file first, so a crash half way cannot spoil the old save.
    pub fn write(text: &str) {
        let (at, fresh) = (place(), place().with_extension("json.new"));
        let done = std::fs::write(&fresh, text).and_then(|()| std::fs::rename(&fresh, at));
        if let Err(e) = done {
            eprintln!("could not save the game: {e}");
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod store {
    // Provided by web/index.html, on top of the browser's localStorage.
    extern "C" {
        fn hellrift_save(text: *const u8, len: u32);
        fn hellrift_saved_len() -> u32;
        fn hellrift_load(into: *mut u8, len: u32);
    }

    pub fn read() -> Option<String> {
        let len = unsafe { hellrift_saved_len() };
        if len == 0 {
            return None;
        }
        let mut bytes = vec![0u8; len as usize];
        // The page writes at most `len` bytes into a buffer of exactly that size.
        unsafe { hellrift_load(bytes.as_mut_ptr(), len) };
        String::from_utf8(bytes).ok()
    }
    pub fn write(text: &str) {
        unsafe { hellrift_save(text.as_ptr(), text.len() as u32) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{loot::Rarity, rng::Rng};

    #[test]
    fn a_hero_survives_the_trip_through_json() {
        let mut rng = Rng::new(4);
        let mut item = || Item::roll(&mut rng, Rarity::Legendary, 31.0);
        let hero = Hero {
            class: Class::Necromancer, level: 12, xp: 87.5, gold: 4321, rift: 9, kills: 700,
            gear: [Some(item()), None, Some(item()), None, None, Some(item())],
            bag: vec![item(), item()],
            look: Look { name: 3, outfit: 2, magic: 5, ..Default::default() },
            wardrobe: [None, Some(Look { wings: 4, ..Default::default() }), None],
            attrs: [4, 3, 2, 1],
            perks: vec![Perk::Bloodthirst, Perk::IronWill],
            boons: vec![Boon::ArcSpark, Boon::ArcSpark, Boon::ThickHide],
            story: Story { seed: 77, chapter: 6, count: 2, done: 5, found: 1 << 20, ..Default::default() },
            stones: [3, 0, 1, 0, 0, 15, 0, 6],
            sockets: [Some(Stone::Oathstone), None, None, Some(Stone::Cinderheart), None, None],
            peril: Peril::Merciless,
            mark: None,
            sites: vec![0, 2, 0, 1],
            painted: 2,
            seen: 0,
            held: vec![crate::boons::Blessing::Wrath, crate::boons::Blessing::Storms],
        };
        let save = Save { heroes: vec![hero], graphics: 2, still: true, sound: 1, wide_camera: true, controls: vec![1], no_subtitles: true, soul: "0f".to_owned(), friends: vec![crate::square::Friend { soul: "ab".to_owned(), name: "Joe".to_owned() }], discord: "bobby".to_owned(), voice: true, name: "Bobby".to_owned(), named: true, blocked: Vec::new(), status: "ready".to_owned() };
        let text = serde_json::to_string(&save).unwrap();
        assert_eq!(serde_json::from_str::<Save>(&text).unwrap(), save);
    }

    #[test]
    fn the_loading_screen_belongs_to_whoever_was_saved_last() {
        let hero = |class| Hero {
            class,
            level: 1,
            xp: 0.0,
            gold: 0,
            rift: 1,
            kills: 0,
            gear: Default::default(),
            bag: Vec::new(),
            look: Look::default(),
            attrs: [0; 4],
            perks: Vec::new(),
            boons: Vec::new(),
            story: Story::default(),
            stones: Default::default(),
            sockets: Default::default(),
            peril: Peril::default(),
            mark: None,
            sites: Vec::new(),
            painted: 0, wardrobe: [None; 3], seen: 0, held: Vec::new(),
        };
        assert_eq!(Save::default().latest(), None);
        let save = Save { heroes: vec![hero(Class::Monk), hero(Class::Hexer)], ..Save::default() };
        assert_eq!(save.latest(), Some(Class::Hexer));
    }

    #[test]
    fn heroes_saved_by_the_last_version_still_load() {
        let old = r#"{"heroes":[{"class":"Monk","level":7,"xp":3.0,"gold":50,"rift":4,"kills":90,
            "gear":[null,null,null,null,null,null],"bag":[]}]}"#;
        let save: Save = serde_json::from_str(old).unwrap();
        assert_eq!((save.heroes[0].level, save.heroes[0].attrs, save.heroes[0].look), (7, [0; 4], Look::default()));
        assert_eq!(save.heroes[0].story, Story::default());
        assert_eq!((save.heroes[0].peril, save.heroes[0].stones, save.sound), (Peril::Ashen, [0; 8], 0));
    }

    #[test]
    fn a_damaged_save_is_ignored() {
        assert!(serde_json::from_str::<Save>("{\"heroes\":[{\"class\":\"Plumber\"}]}").is_err());
    }
}
