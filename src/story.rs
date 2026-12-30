//! The tale of the Ashen Reach: its people, its chapters and every line they speak.

use serde::{Deserialize, Serialize};

use crate::sites::Site;
use crate::zones::Zone;

/// A gate that leads down into a Rift.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Door {
    /// The endless Rifts under the old Hall.
    Deep,
    /// Under the Cinderlands.
    Furnace,
    /// A gate that is gone, still named in old saves.
    Throne,
    /// The gate in town that leads to the painted places, one after another.
    Maps,
    /// The hidden gate of the Occulti Opus Dei, to the same places under another banner.
    Shadow,
    /// Pilgrim's Gate, which Maera opens: the story's own way down.
    Pilgrim,
    /// The Golden Gate, west of town, at the end of the Golden Mask's riddles.
    Golden,
    /// The Companion's Gate in town, to its five maps. A floor under this name is the lobby, behind the Golden Gate.
    Companions,
    /// The gates of the lobby: one for each way of playing with others, and one back to town.
    Match(crate::online::Mode),
    /// The Oblivion Gate, in the north-east of the town, to a world of its own.
    Oblivion,
    /// One of the maps beyond the lobby or the Oblivion Gate, from 0.
    Region(u8),
    Home,
    /// One of those places.
    Map(Site),
}

/// Where the hero is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Reach,
    Rift(Door),
}

/// How far a hero has come in the tale.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Story {
    /// The Reach grows from this, so it is the same land every time. Zero until first chosen.
    pub seed: u64,
    pub chapter: u8,
    /// Progress through a chapter that counts something.
    pub count: u32,
    /// Altars cleansed, chests opened and waystones woken, one bit each.
    pub done: u32,
    /// Places of the Reach that have been walked, one bit each.
    pub found: u64,
    /// The lodge the hero has sworn to, for good: none, the Oathkeepers or the Occulti Opus Dei.
    /// The script calls this `lodge_chosen`.
    pub side: u8,
    /// The tale's flags, under the script's names.
    pub name_heard: bool,
    pub toll_paid: bool,
    pub hollow_saint_met: bool,
    pub nail_refused: bool,
    pub maera_name_given: bool,
    /// The last level of Pilgrim's Gate has been won, which opens the levels in 3D.
    pub pilgrims_gate_defeated: bool,
    /// Whether the fifth level's Guardian has fallen, which opens the Oblivion Gate.
    pub fifth_defeated: bool,
    pub story_complete: bool,
    /// How many times their name has been whispered; 0 until the first nail shrine.
    pub whisper: u8,
    /// How far the hero has come with the Golden Mask: see `gold.rs`.
    pub golden: u8,
    /// The hidden ways of Lastlight: the low bits are doors opened, the high ones what was heard behind them.
    pub secrets: u8,
    /// The maps behind the two gates that have been cleared, one bit each.
    pub roads: u16,
    /// His arrow is set aside, and the tale's own is shown.
    pub golden_aside: bool,
    /// A riddle was answered wrong: the quest begins over once the hero has gone back to him.
    pub golden_again: bool,
    /// The Guardian of the fifth floor of the Rift has fallen.
    pub fifth_rift: bool,
    /// How many of his side quests are done, and whether the next one has been taken up: see `errands.rs`.
    pub errand: u8,
    pub errand_on: bool,
    /// The same of Dea O'Duble's storm quests.
    pub storm: u8,
    pub storm_on: bool,
    pub storm_met: bool,
}

pub const OATHKEEPER: u8 = 1;
pub const OCCULTI: u8 = 2;

const ALTAR: u32 = 0;
const CHEST: u32 = 8;
const STONE: u32 = 16;

impl Story {
    fn bit(&self, at: u32) -> bool {
        self.done & (1 << at) != 0
    }
    fn set(&mut self, at: u32) {
        self.done |= 1 << at;
    }
    pub fn altar_done(&self, i: usize) -> bool {
        self.bit(ALTAR + i as u32)
    }
    pub fn cleanse(&mut self, i: usize) {
        self.set(ALTAR + i as u32);
    }
    pub fn chest_open(&self, i: usize) -> bool {
        self.bit(CHEST + i as u32)
    }
    pub fn open_chest(&mut self, i: usize) {
        self.set(CHEST + i as u32);
    }
    /// The town's own waystone, number 0, is always awake.
    pub fn stone_woken(&self, i: usize) -> bool {
        i == 0 || self.bit(STONE + i as u32)
    }
    pub fn wake_stone(&mut self, i: usize) {
        self.set(STONE + i as u32);
    }

    pub fn now(&self) -> &'static Chapter {
        &CHAPTERS[(self.chapter as usize).min(CHAPTERS.len() - 1)]
    }
    /// Moves on, and hands back what is said about it.
    pub fn advance(&mut self) -> &'static [Line] {
        let said = self.now().after;
        if (self.chapter as usize) < CHAPTERS.len() - 1 {
            self.chapter += 1;
            self.count = 0;
        }
        said
    }
    /// Whether a gate will let the hero through yet.
    pub fn open(&self, door: Door) -> bool {
        match door {
            // An oath to either lodge shuts the other's gate for good.
            Door::Maps => self.side != OCCULTI,
            Door::Shadow => self.side != OATHKEEPER,
            Door::Deep | Door::Pilgrim | Door::Golden | Door::Companions | Door::Match(_) | Door::Region(_) | Door::Home | Door::Map(_) => true,
            Door::Oblivion => self.fifth_defeated,
            Door::Furnace => self.chapter >= FURNACE_CHAPTER,
            Door::Throne => false,
        }
    }
    /// Takes a side by walking through its gate, and says so the first time. Neither lodge lets go.
    pub fn swear(&mut self, door: Door) -> Option<&'static str> {
        let side = match door {
            Door::Maps => OATHKEEPER,
            Door::Shadow => OCCULTI,
            _ => return None,
        };
        if self.side != 0 {
            return None;
        }
        self.side = side;
        Some(if side == OCCULTI { "YOU ARE OCCULTI OPUS DEI - THERE IS NO TURNING BACK" } else { "YOU STAND WITH THE OATHKEEPERS - THERE IS NO TURNING BACK" })
    }
    /// The seals in hand, of four.
    pub fn seals(&self) -> u32 {
        SEALED_AFTER.iter().filter(|&&c| self.chapter > c).count() as u32
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    /// Nobody speaks: what the hero sees.
    Tale,
    Maren,
    Tovin,
    Ysolde,
    Fizz,
    Silas,
    Maera,
    Mort,
    /// The Golden Mask.
    Mask,
    /// The Great Stormcaller, by the Oblivion Gate.
    Dea,
}

impl Who {
    pub fn name(self) -> &'static str {
        match self {
            Who::Tale => "",
            Who::Maren => "Captain Maren",
            Who::Tovin => "Tovin the Smith",
            Who::Ysolde => "Sister Ysolde",
            Who::Fizz => "Fizzwick the Alchemist",
            Who::Silas => "Silas the Peddler",
            Who::Maera => "Maera Vane",
            Who::Mort => "Mort the Gravekeeper",
            Who::Mask => "The Golden Mask",
            Who::Dea => "Dea O'Duble, Great Stormcaller",
        }
    }
}

pub type Line = (Who, &'static str);

/// What the old ones tell anyone who stops to listen.
pub const MORT_TALE: &[Line] = &[
    (Who::Mort, "I bury what comes back. It is steady work."),
    (Who::Mort, "Lift your guard just as the blow comes and you will turn it on them. Hold it too long and your arm gives."),
    (Who::Mort, "When the ground glows under you, do not argue with it. Roll."),
];

/// What Dea O'Duble says to a hero he has not met.
pub const DEA_GREETS: &[Line] = &[
    (Who::Dea, "Mind the staff, friend. It bites. Dea O'Duble, Great Stormcaller, at your service."),
    (Who::Dea, "That gate behind me spits out more than fire. I hold the sky off this town, and I cannot do it from everywhere at once."),
    (Who::Dea, "I have storm quests, if you have the nerve. Come back to me when you are ready, and I will send you by lightning."),
];

/// What is said when the giant at the end of the Oblivion Gate has fallen for the first time.
pub const GIANT_FELL: &[Line] = &[
    (Who::Tale, "The fire goes out of him from the horns down. What the nails were holding is a hill of cold stone."),
    (Who::Tale, "Far above, the sky over Lastlight clears for the first time since the Warden left."),
    (Who::Tale, "Only the Golden Mask knows what is left to finish. Ask him."),
];

/// The named foes that hold the seals.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Champ {
    Collector,
    Skitter,
    Prophet,
}

impl Champ {
    pub fn name(self) -> &'static str {
        match self {
            Champ::Collector => "The Toll Collector",
            Champ::Skitter => "Mother Skitter",
            Champ::Prophet => "The Red Prophet",
        }
    }
    pub fn zone(self) -> Zone {
        match self {
            Champ::Collector => Zone::Crypt,
            Champ::Skitter => Zone::Grotto,
            Champ::Prophet => Zone::Shrine,
        }
    }
}

/// What has to happen for a chapter to end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    /// Talk to the captain.
    Speak,
    /// Kill this many in a land.
    Slay(Zone, u32),
    /// Bring this many venom sacs out of a land.
    Gather(Zone, u32),
    Champion(Champ),
    /// Kill the Guardian behind a gate.
    Delve(Door),
    /// Cleanse this many altars.
    Cleanse(u32),
    /// The tale is told.
    Free,
}

pub struct Chapter {
    pub title: &'static str,
    pub task: &'static str,
    pub goal: Goal,
    /// Said as the chapter ends.
    pub after: &'static [Line],
    /// What the captain says if asked before then.
    pub hint: &'static str,
}

/// The region a land is, by the colours it wears.
pub fn land(zone: Zone) -> &'static str {
    match zone {
        Zone::Hall => "LASTLIGHT",
        Zone::Crypt => "THE DROWNED MARCH",
        Zone::Forge => "THE CINDERLANDS",
        Zone::Grotto => "THE ROTWOOD",
        Zone::Shrine => "THE RED MOOR",
        // Only ever below ground.
        Zone::Frost => "HELHEIM",
        Zone::Crater => "THE CRATER",
        Zone::Throne => "THE RIFT THRONE",
        Zone::Bone => "THE CATACOMBS",
        Zone::Coast => "THE OBSIDIAN COAST",
        Zone::Glass => "THE GLASSWASTE",
        Zone::Sky => "THE SHATTERED SKY",
        Zone::Heath | Zone::Mire | Zone::Chalk | Zone::Cinder => "",
    }
}

const FURNACE_CHAPTER: u8 = 5;
/// The chapters whose end puts a seal in the hero's hand.
const SEALED_AFTER: [u8; 4] = [2, 4, 5, 7];

pub static CHAPTERS: [Chapter; 10] = [
    Chapter {
        title: "The Last Lit Town",
        task: "Speak with Captain Maren",
        goal: Goal::Speak,
        after: &[
            (Who::Maren, "Another stranger, and still breathing. Good. This is Lastlight, the last town in the Ashen Reach with its lamps still burning."),
            (Who::Maren, "Our Warden held the Rift shut with four seals. Last winter he broke them himself, and walked out wearing red."),
            (Who::Maren, "The seals are scattered through the four lands. Bring them home and we can shut that door for good."),
            (Who::Maren, "The gate bell has been tolling by itself. Maera Vane keeps it, there above the circle. Hear her out when you are ready."),
            (Who::Maren, "For the seals, start in the Drowned March, north-west. The dead there have stopped lying down. Thin them out, and see what is driving them."),
        ],
        hint: "Listen first. Then you can swing that thing.",
    },
    Chapter {
        title: "The Restless Dead",
        task: "Put down the restless in the Drowned March",
        goal: Goal::Slay(Zone::Crypt, 24),
        after: &[
            (Who::Tale, "The black water goes still. Far off a bell tolls once, and something large answers it."),
            (Who::Ysolde, "That is a toll bell, but it is not the Ferryman who rings it. He is not our enemy. Something is taking his toll, and will not let our dead cross."),
        ],
        hint: "North-west, past the walls. Thin them out and whatever leads them will have to show itself.",
    },
    Chapter {
        title: "The Toll Collector",
        task: "Slay the Toll Collector at the far end of the March",
        goal: Goal::Champion(Champ::Collector),
        after: &[
            (Who::Tale, "The Toll Collector sinks to his knees. In the mud beside him lies a disc of cold iron: the First Seal."),
            (Who::Tovin, "One of four! Next the Rotwood, south-west. Ysolde needs venom to bait out whatever swallowed the second."),
        ],
        hint: "That bell came from the furthest corner of the March.",
    },
    Chapter {
        title: "Bitter Harvest",
        task: "Bring venom sacs out of the Rotwood",
        goal: Goal::Gather(Zone::Grotto, 6),
        after: &[
            (Who::Ysolde, "Six sacs. I will burn them on the wind, and their mother will come out to see who is robbing her nest."),
        ],
        hint: "South-west. Kill what lives there and pick up what it was carrying.",
    },
    Chapter {
        title: "Mother Skitter",
        task: "Slay Mother Skitter deep in the Rotwood",
        goal: Goal::Champion(Champ::Skitter),
        after: &[
            (Who::Tale, "Among the burst egg sacs, wrapped in silk, lies the Second Seal."),
            (Who::Maren, "The third is worse. It went down into the furnaces under the Cinderlands, north-east. Find the furnace gate."),
        ],
        hint: "Her nest is in the far south-western corner.",
    },
    Chapter {
        title: "Under the Cinderlands",
        task: "Enter the Furnace Gate and slay its Guardian",
        goal: Goal::Delve(Door::Furnace),
        after: &[
            (Who::Tale, "The Third Seal is still warm from the forge."),
            (Who::Tovin, "My grandfather made that. He made all four. The last is on the Red Moor, south-east, behind three altars."),
        ],
        hint: "The gate is in the Cinderlands, north-east. Bring potions.",
    },
    Chapter {
        title: "Three Altars",
        task: "Cleanse the altars of the Red Moor",
        goal: Goal::Cleanse(3),
        after: &[
            (Who::Tale, "The third altar cracks. Out on the moor a voice stops chanting, and starts to scream."),
        ],
        hint: "Touch each altar and be ready for what guards it.",
    },
    Chapter {
        title: "The Red Prophet",
        task: "Slay the Red Prophet",
        goal: Goal::Champion(Champ::Prophet),
        after: &[
            (Who::Tale, "The Prophet folds like an empty robe. The Fourth Seal is yours."),
            (Who::Maren, "All four. Come home. Quickly."),
        ],
        hint: "He preaches from the far south-eastern corner of the moor.",
    },
    Chapter {
        title: "Come Home",
        task: "Return to Captain Maren in Lastlight",
        goal: Goal::Speak,
        after: &[
            (Who::Maren, "Four seals, and our door is shut. Shut, not gone. The deep gate still goes down as far as anyone dares."),
            (Who::Maren, "I know now why our Warden broke them. Something on the other side learned his name."),
            (Who::Maren, "The seals only ever held a door. It is the eight nails that hold the Rift. Speak with Maera Vane."),
        ],
        hint: "You have them. Come here and let me see.",
    },
    Chapter {
        title: "The Reach Endures",
        task: "Hunt the four lands, or go deeper through the western gate",
        goal: Goal::Free,
        after: &[],
        hint: "Lastlight will keep its lamps burning for you.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tale_runs_to_its_end_and_stops() {
        let mut s = Story::default();
        assert!(!s.open(Door::Furnace) && s.open(Door::Deep));
        for _ in 0..20 {
            s.advance();
        }
        assert_eq!(s.now().goal, Goal::Free);
        assert_eq!(s.seals(), 4);
        assert!(s.open(Door::Furnace));
    }

    #[test]
    fn the_gates_open_on_the_chapters_that_need_them() {
        assert_eq!(CHAPTERS[FURNACE_CHAPTER as usize].goal, Goal::Delve(Door::Furnace));
    }

    #[test]
    fn marks_do_not_run_into_each_other() {
        let mut s = Story::default();
        s.cleanse(2);
        s.open_chest(1);
        s.wake_stone(4);
        assert!(s.altar_done(2) && !s.altar_done(1) && s.chest_open(1) && !s.chest_open(2) && s.stone_woken(4) && !s.stone_woken(1) && s.stone_woken(0));
    }
}

#[cfg(test)]
mod sides {
    use super::*;

    #[test]
    fn the_shadow_keeps_whoever_swears_to_it() {
        let mut story = Story::default();
        assert!(story.swear(Door::Maps).is_some());
        assert_eq!(story.side, OATHKEEPER);
        // Neither lodge lets go.
        assert!(story.swear(Door::Shadow).is_none());
        assert!(!story.open(Door::Shadow));
        assert_eq!(story.side, OATHKEEPER);
        let mut story = Story::default();
        assert!(story.swear(Door::Shadow).is_some());
        assert!(!story.open(Door::Maps));
        assert!(story.swear(Door::Maps).is_none());
        assert_eq!(story.side, OCCULTI);
    }
}
