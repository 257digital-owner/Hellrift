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
    /// The Inter-Dimensional Gate, which the tale opens last of all, to the Inter-Dimensional Plane: the levels in 3D.
    Between,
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
    /// The maps behind the two gates, and then the lands of the tale, that have been cleared, one bit each.
    pub roads: u32,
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
    /// Whether El Figre has been seen to step out of the Star Rift.
    pub figre_came: bool,
    /// The same of Duce The Maker's quests, given in the lobby once he has shown the hero round it.
    pub duce: u8,
    pub duce_on: bool,
    pub duce_met: bool,
    /// The land of the tale the hero was last in, from 0.
    pub trod: u8,
    /// How many levels of the Inter-Dimensional Plane have been won in a row, round and round.
    pub plane: u8,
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
            Door::Between => self.deep_open(),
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
    /// Where the gate of the tale leads: to the land the tale is at, and once that is won, round the ones already won.
    pub fn tale_land(&self) -> Option<u8> {
        use crate::map::lands::{ISLE, MAPS};
        let won = |n: u8| self.roads & (1 << n) != 0;
        match self.now().goal {
            Goal::Road(n) if (MAPS..ISLE).contains(&n) && !won(n) => Some(n),
            _ => {
                let lands = ISLE - MAPS;
                (1..=lands).map(|k| MAPS + (self.trod + k) % lands).find(|&n| won(n))
            }
        }
    }
    /// Whether the Inter-Dimensional Gate stands: the last thing the tale gives, by the Golden Mask and Dea O'Duble.
    pub fn deep_open(&self) -> bool {
        usize::from(self.chapter) >= CHAPTERS.len() - 1
    }
    /// Whether the gate to the Isle Of Ruins stands: once Malachor has fallen.
    pub fn isle_open(&self) -> bool {
        self.roads & (1 << crate::map::lands::FORTRESS) != 0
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
    Duce,
    /// El Figre The Annunaki, who steps out of the Star Rift once the Golden Gate has been entered.
    Figre,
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
            Who::Duce => "Duce The Maker",
            Who::Figre => "Father Annunaki (The God)",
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

/// Duce The Maker's lesson, the first time a hero comes up to him in the lobby and whenever it is asked for again.
pub const DUCE_LESSON: &[Line] = &[
    (Who::Duce, "First time here? I am Duce The Maker. This is the lobby, where you meet other players. Let me show you round."),
    (Who::Duce, "The people walking about are real players. To make a friend, tap one, or press FRIENDS at the top and open HERE NOW. Then press ADD FRIEND."),
    (Who::Duce, "They have to accept. After that they are in your FRIENDS list, and you can press INVITE to call them into a match."),
    (Who::Duce, "In that list you can also choose the name others see. If somebody bothers you, press BLOCK and you will not see each other."),
    (Who::Duce, "Press CHAT to talk. The ready-made phrases go to everybody here. What you type yourself goes to your friends only."),
    (Who::Duce, "Press VOICE to speak out loud. Only your friends hear you. Press it again to mute yourself, and once more to turn it off."),
    (Who::Duce, "Now the gates. Each one has its name under it. Walk in and stand still until the bar fills."),
    (Who::Duce, "Three are for playing online: Co-op for up to four together, Battle Royale for up to four, and Versus, one against one."),
    (Who::Duce, "There, QUICK MATCH finds anybody. OPEN A ROOM FOR FRIENDS gives you a code to share, and ENTER A FRIEND'S CODE takes you to theirs."),
    (Who::Duce, "The gate marked Map 1 starts the road through the gate maps. The one marked Lastlight takes you back to town."),
    (Who::Duce, "That is all of it. I have five quests for you as well. Finish them and I will fight beside your other heroes. Come back when you are ready."),
];

/// What is said when the last of his quests is done.
pub const DUCE_JOINS: &[Line] = &[
    (Who::Duce, "Three out of three. You did everything I asked."),
    (Who::Duce, "I am with you now. You can play as me: DUCE THE MAKER is on the last page of the hero screen."),
];

/// What Dea O'Duble says when the last of his storm quests is done.
pub const DEA_JOINS: &[Line] = &[
    (Who::Dea, "Every storm stilled. You did everything I asked."),
    (Who::Dea, "I am with you now. You can play as me: DEA O'DUBLE is on the last page of the hero screen."),
];

/// What is said the first time El Figre steps out of the Star Rift.
pub const FIGRE_ARRIVES: &[Line] = &[
    (Who::Tale, "Over Lastlight the air tears open, full of stars. Wings come through it first."),
    (Who::Figre, "I am Father Annunaki, of the Annunaki. You went through the Golden Gate, and the Star Rift opened behind you."),
];

/// What El Figre says while the Oblivion Gate is not yet finished.
pub const FIGRE_WAITS: &[Line] = &[(Who::Figre, "Finish what waits behind the Oblivion Gate. When Malachor falls, I will fight as one of your own.")];

/// What El Figre says once it is.
pub const FIGRE_JOINS: &[Line] = &[
    (Who::Figre, "Malachor has fallen. You have finished the Oblivion."),
    (Who::Figre, "I am with you now. You can play as me: FATHER ANNUNAKI is on the last page of the hero screen."),
];

/// What is said when Malachor, at the end of the Oblivion Gate, has fallen for the first time.
pub const MALACHOR_FELL: &[Line] = &[
    (Who::Tale, "The fire goes out of Malachor from the horns down. There is nothing left behind the eight nails to hold."),
    (Who::Tale, "Far above, the sky over Lastlight clears for the first time since the Warden left."),
    (Who::Tale, "In Lastlight a gold face with nothing written on it is waiting. You may wear it now: THE GOLDEN MASK is yours to play."),
    (Who::Tale, "And FATHER ANNUNAKI will fight as you: both wait on the hero screen."),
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
    /// Hear Maera out.
    Named,
    /// Win a painted level.
    Win(Site),
    /// Clear a map, by its number among all of them.
    Road(u8),
    /// Talk to somebody.
    Meet(Who),
    /// Swear to a lodge.
    Sworn,
    /// Finish this many of Dea O'Duble's quests, or of the Golden Mask's.
    Storms(u8),
    Quests(u8),
    /// Answer the Golden Mask's riddles.
    Golden,
    /// Find a hidden room.
    Secret(u8),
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
        Zone::Sand | Zone::Storm | Zone::Marrow | Zone::Library | Zone::Mine | Zone::Isle => "",
    }
}

/// The chapter the tale of the nails begins with.
pub const NAILS: u8 = 9;
const FURNACE_CHAPTER: u8 = 5;
/// The chapters whose end puts a seal in the hero's hand.
const SEALED_AFTER: [u8; 4] = [2, 4, 5, 7];

pub static CHAPTERS: [Chapter; 38] = [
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
        title: "The Keeper of Bells",
        task: "Speak with Maera Vane, above the circle",
        goal: Goal::Named,
        after: &[
            (Who::Maera, "The Church drove eight nails into the Reach, and told everyone they were holding something shut."),
            (Who::Maera, "Each nail lay so long in the dark that it grew a body to defend itself. Those are the Guardians. Kill the body, take the shard."),
            (Who::Maera, "Begin behind my gate. The furnace nail burns nearest."),
        ],
        hint: "Maera Vane keeps the bell above the circle in Lastlight. It has been ringing by itself. Speak with her.",
    },
    Chapter {
        title: "The Furnace Nail",
        task: "Win the Ashen Muspelheim Forge",
        goal: Goal::Win(Site::Forge),
        after: &[
            (Who::Tovin, "That shard is Church iron. I know the stamp. My grandfather had the same one on his hammer."),
            (Who::Tovin, "He made four seals for the door, and never said a word about nails. Now I know why he drank."),
        ],
        hint: "The furnace nail is buried in the Ashen Muspelheim Forge, behind the Pilgrim's Gate.",
    },
    Chapter {
        title: "The Root Nail",
        task: "Win the Rotwood Nest",
        goal: Goal::Win(Site::Nest),
        after: &[
            (Who::Ysolde, "The trees are quieter. I had taken that sound for wind all my life."),
            (Who::Ysolde, "It was breathing. Not the tree. Something much further down, and it has only now noticed us."),
        ],
        hint: "The root nail hatched in the Rotwood Nest. The Pilgrim's Gate leads there, one level after another.",
    },
    Chapter {
        title: "The Tide Nail",
        task: "Win the Obsidian Coast",
        goal: Goal::Win(Site::Coast),
        after: &[
            (Who::Maera, "Three shards. Put them side by side and they point the same way, to a road nobody has walked since the nails were driven."),
            (Who::Maera, "The Church built five places along that road. A city, a harbour, a grave, a library and a mine. I can open the way to the first."),
            (Who::Tale, "South of the circle, a gate stands where there was only grass. Sand is running out of it."),
        ],
        hint: "The tide nail sank a temple on the Obsidian Coast. Keep on through the Pilgrim's Gate.",
    },
    Chapter {
        title: "The Buried Desert City",
        task: "Cross the Buried Desert City and fell its Guardian",
        goal: Goal::Road(11),
        after: &[
            (Who::Tale, "Under the sand of the great circle there are names, thousands of them, cut small. All but one have been scraped away."),
            (Who::Maera, "Those were the people who paid for the nails. And the one name left?"),
            (Who::Tale, "It is yours."),
        ],
        hint: "Take the story gate, south-east of the circle. It opens on the Buried Desert City. Clear the halls and its Guardian will wake.",
    },
    Chapter {
        title: "The Stone Nail",
        task: "Win the Cinderlands Crater",
        goal: Goal::Win(Site::Crater),
        after: &[
            (Who::Tovin, "This one was broken before it was buried. Somebody hit it from below."),
            (Who::Maren, "From below. I would like to go back to not knowing that."),
        ],
        hint: "The stone nail was split in the Cinderlands Crater. The Pilgrim's Gate leads there.",
    },
    Chapter {
        title: "The Chain Nail",
        task: "Win the Red Moor behind the Pilgrim's Gate",
        goal: Goal::Win(Site::Moor),
        after: &[
            (Who::Ysolde, "He begged, between the roars. The moor villages chained that nail to a living man, and called him a giant so they could sleep."),
            (Who::Ysolde, "Leave him to me. Even Mort will not make a joke of this one."),
        ],
        hint: "A giant is chained to the next nail on the Red Moor, behind the Pilgrim's Gate.",
    },
    Chapter {
        title: "The Sky Nail",
        task: "Win the Shattered Sky Bridges",
        goal: Goal::Win(Site::Sky),
        after: &[
            (Who::Fizz, "You brought a piece of the sky into my shop. Do not put it near the blue bottles."),
            (Who::Maera, "Six shards. The road has moved on to the sea. The gate will take you to the Storm Coast."),
        ],
        hint: "The sky nail holds up the Shattered Sky Bridges. Keep on through the Pilgrim's Gate.",
    },
    Chapter {
        title: "The Storm Coast",
        task: "Cross the Storm Coast and fell its Guardian",
        goal: Goal::Road(12),
        after: &[
            (Who::Tale, "In the lamp room of the lighthouse lies the harbour book. Eight ships came in, each with one nail aboard and forty men to carry it."),
            (Who::Tale, "Eight ships went out again. Nobody was aboard any of them."),
        ],
        hint: "The story gate south-east of the circle opens on the Storm Coast now. The great circle lies past the last broken bridge.",
    },
    Chapter {
        title: "The Valley of the Dead Giant",
        task: "Climb the Valley of the Dead Giant and fell its Guardian",
        goal: Goal::Road(13),
        after: &[
            (Who::Tale, "The bones are older than the Church. A hammer lies in the ribs, and the hole it made is the size of a nail."),
            (Who::Maera, "So they had practice. This one they killed. The other would not die, so they nailed him down."),
            (Who::Mort, "Two giants. I am going to need a bigger spade."),
        ],
        hint: "The story gate leads to the Valley of the Dead Giant. Climb the long stair, and mind the tar.",
    },
    Chapter {
        title: "The Drowned Library",
        task: "Search the Drowned Library and fell its Guardian",
        goal: Goal::Road(14),
        after: &[
            (Who::Tale, "One book is dry. It lists the lodge that was sworn to guard the nails, and everyone in it who asked to stop."),
            (Who::Tale, "The last entry is a pilgrim with no name written, only a drawing: a face, and beside it, a mask."),
        ],
        hint: "The story gate leads to the Drowned Library. The great circle is at the far end, across the flooded courts.",
    },
    Chapter {
        title: "The Crystal Mine",
        task: "Go down the Crystal Mine and fell its Guardian",
        goal: Goal::Road(15),
        after: &[
            (Who::Tale, "The crystal hums when you stand near it. It has the same beat as the breathing under the Rift."),
            (Who::Tovin, "They dug the iron for the nails out of him. His own blood, set hard. No wonder it kept a grudge."),
            (Who::Maera, "Then there is only the chapel and the throne. Nobody may walk into that chapel alone. You will need a lodge."),
        ],
        hint: "The story gate leads to the Crystal Mine, the last of the five. Follow the old rails.",
    },
    Chapter {
        title: "Two Lodges",
        task: "Swear to a lodge: The Oathkeepers, or The Hidden Gate",
        goal: Goal::Sworn,
        after: &[
            (Who::Maera, "It is done. When the Prince calls your name, somebody else is holding it."),
        ],
        hint: "You must swear to a lodge before the Ashen Chapel lets you in. Maera Vane will tell you of both. Choose well, for neither lets go.",
    },
    Chapter {
        title: "The Candle Nail",
        task: "Win the Ashen Chapel",
        goal: Goal::Win(Site::Chapel),
        after: &[
            (Who::Maera, "Seven. He drove the first of them himself, the Hollow Saint, and he has been sorry ever since."),
            (Who::Maera, "One is left, and it is the last thing holding Malachor. Do not give him your name. If he has to have one, give him mine."),
        ],
        hint: "The candle nail burns in the Ashen Chapel, close to the end of the Pilgrim's Gate.",
    },
    Chapter {
        title: "The Throne Nail",
        task: "Win the Rift Throne Arena",
        goal: Goal::Win(Site::Throne),
        after: &[
            (Who::Tale, "Eight shards lie on Maera's table, and the bell above the circle stops in the middle of a stroke."),
            (Who::Maera, "Listen. You can hear it plainly now. That is not the bell. That is him, waking up."),
            (Who::Maren, "There is a man with a staff shouting at the north-east gate. He says he knows what it is."),
        ],
        hint: "The Oblivion Giant stands over the throne nail, in the Rift Throne Arena, at the end of the Pilgrim's Gate.",
    },
    Chapter {
        title: "The Great Stormcaller",
        task: "Speak with Dea O'Duble, by the Oblivion Gate",
        goal: Goal::Meet(Who::Dea),
        after: &[
            (Who::Dea, "You drew all eight? Good. Terrible, but good. While they held him nobody could reach him, and he was never going to stop breathing."),
            (Who::Dea, "Malachor is at the end of the road behind this gate. The nails kept him asleep. Now he can wake, and what can wake can die."),
            (Who::Dea, "But not today. You have never been hit by lightning on purpose. Take two of my storm quests, and we will fix that."),
        ],
        hint: "Dea O'Duble stands before the Oblivion Gate, north-east of the circle in Lastlight.",
    },
    Chapter {
        title: "Hold the Sky",
        task: "Finish two of Dea O'Duble's storm quests",
        goal: Goal::Storms(2),
        after: &[
            (Who::Dea, "You are getting used to it. Your hair is not, but you are."),
            (Who::Dea, "Now the road. Through the Oblivion Gate, and clear the first land you come to."),
        ],
        hint: "Dea O'Duble gives out storm quests, before the Oblivion Gate. Two of them will do for now.",
    },
    Chapter {
        title: "Behind the Oblivion Gate",
        task: "Clear the first land behind the Oblivion Gate",
        goal: Goal::Road(5),
        after: &[
            (Who::Tale, "There are footprints in the ash ahead of you, a pair of heavy boots, all going one way."),
            (Who::Maren, "Those are a Warden's boots. Ours. He did not go over to them. He went in after it, alone."),
        ],
        hint: "The Oblivion Gate stands north-east of the circle. Clear the halls of its first land, and slay the Guardian.",
    },
    Chapter {
        title: "The Warden's Road",
        task: "Clear the third land behind the Oblivion Gate",
        goal: Goal::Road(7),
        after: &[
            (Who::Tale, "A red coat hangs from a thorn tree, folded over neatly. It was never red. It was only burning."),
            (Who::Tale, "The boots go on without it."),
        ],
        hint: "Follow the Warden through the Oblivion Gate, to the third land and past it.",
    },
    Chapter {
        title: "The Second Storm",
        task: "Finish four of Dea O'Duble's storm quests",
        goal: Goal::Storms(4),
        after: &[
            (Who::Dea, "I will tell you something for that. I stood at that fortress once. I threw everything I had, and he looked up. That was all. He looked up."),
            (Who::Dea, "He had no name to call me by, or I would still be there. Guard yours."),
        ],
        hint: "Go back to Dea O'Duble, before the Oblivion Gate. He wants four storm quests done in all.",
    },
    Chapter {
        title: "The Last Camp",
        task: "Clear the fifth land behind the Oblivion Gate",
        goal: Goal::Road(9),
        after: &[
            (Who::Tale, "A camp, long cold. Filings of seal iron lie round the fire, where the Warden sat and made himself a blade."),
            (Who::Tale, "The blade is not here. Neither is he. The next gate is already hot to the touch."),
        ],
        hint: "One more land lies before the fortress behind the Oblivion Gate. Its Guardian holds the bridge.",
    },
    Chapter {
        title: "What Was Nailed Down",
        task: "Slay Malachor in the last fortress of the Oblivion Gate",
        goal: Goal::Road(10),
        after: &[
            (Who::Tale, "In the ash where he stood there is a blade of seal iron, driven in to the hilt. The Warden got that far."),
            (Who::Maren, "Then he held it as long as he could, and we called him a traitor for it. I will see that it is put right."),
            (Who::Dea, "It is quiet. Do you hear how quiet it is? Now go and ask your golden friend how he knew the way."),
        ],
        hint: "Malachor stands in the last fortress behind the Oblivion Gate. Bring potions, and never stop moving.",
    },
    Chapter {
        title: "What Is Golden",
        task: "Answer the three riddles of The Golden Mask",
        goal: Goal::Golden,
        after: &[
            (Who::Mask, "Silence, dawn and friendship. Three things that cannot be taken from you by calling your name."),
            (Who::Mask, "You want to know who I am. I would like that too. Do some golden things with me, and I may remember."),
        ],
        hint: "The Golden Mask asks three riddles. Speak to him and follow his arrow.",
    },
    Chapter {
        title: "A Face to Remember",
        task: "Finish five Golden Quests",
        goal: Goal::Quests(5),
        after: &[
            (Who::Mask, "I had boots like yours. I had a town with its lamps lit, and a gate, and a friend who kept the bell."),
            (Who::Mask, "And I turned back. I remember that now. I saw him look up, and I turned back."),
        ],
        hint: "The Golden Mask stands beyond the Golden Gate. Finish five of his Golden Quests.",
    },
    Chapter {
        title: "Everything Golden",
        task: "Finish all ten Golden Quests",
        goal: Goal::Quests(10),
        after: &[
            (Who::Mask, "He had begun to say my name. If he had finished it, he would have had me, and every lamp in Lastlight after me."),
            (Who::Mask, "So my friends hid it. They took my name out of every book, and gave me a face with nothing written on it. There is a room in Lastlight where they did it."),
        ],
        hint: "The Golden Mask has ten Golden Quests in all. Finish every one of them.",
    },
    Chapter {
        title: "Where He Was Made",
        task: "Find the last hidden room behind the shelves of Lastlight",
        goal: Goal::Secret(2),
        after: &[
            (Who::Tale, "On the back of the mould, very small, someone has scratched a line: he may have it back when it is safe."),
            (Who::Tale, "It is safe."),
        ],
        hint: "One shelf on the north wall of Lastlight has stayed shut until now. Stand before it, east of the middle, where the thin blue light is.",
    },
    Chapter {
        title: "Somebody Again",
        task: "Go back to The Golden Mask",
        goal: Goal::Meet(Who::Mask),
        after: &[
            (Who::Mask, "You read it, then. Do not say it. Not yet. I have waited a long time, and I should like to hear it from somebody who has done all of it."),
            (Who::Mask, "I was the first pilgrim to walk that road, and you are the first to come back from the end of it."),
            (Who::Mask, "When there is nothing left undone in the Reach, my face is yours. Wear it, walk in the sun, and tell them who I was."),
            (Who::Mask, "One thing more. Dea O'Duble and I have made you a present. He is waiting where the sky is loudest."),
        ],
        hint: "The Golden Mask is waiting for you beyond the Golden Gate.",
    },
    Chapter {
        title: "The Inter-Dimensional Gate",
        task: "Go with the Golden Mask's word to Dea O'Duble",
        goal: Goal::Meet(Who::Dea),
        after: &[
            (Who::Dea, "He sent you? Then it is ready. The Mask and I have been at this for weeks. He knew where the seams are, and I had the lightning."),
            (Who::Mask, "Every level behind the Pilgrim's Gate is a painting somebody once stood in. We have opened six of them all the way, and called what lies there the Inter-Dimensional Plane."),
            (Who::Dea, "Walk through that gate, and every wall will have a far side. You will see the towers over your head, and he will see you coming. That is all I have left to teach you."),
            (Who::Tale, "North-east of the circle the air folds over on itself, and a gate stands in the fold. The Inter-Dimensional Gate is open."),
        ],
        hint: "Dea O'Duble stands north-east of the circle in Lastlight. He and the Golden Mask have opened a gate together.",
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
        for _ in 0..60 {
            s.advance();
        }
        assert_eq!(s.now().goal, Goal::Free);
        assert_eq!(s.seals(), 4);
        assert!(s.open(Door::Furnace));
    }

    #[test]
    fn the_gate_of_the_tale_leads_where_the_tale_is() {
        let at = |n: u8| CHAPTERS.iter().position(|c| c.goal == Goal::Road(n)).expect("a chapter for every land") as u8;
        let mut s = Story::default();
        assert_eq!(s.tale_land(), None);
        for n in 11..16 {
            s.chapter = at(n);
            assert_eq!(s.tale_land(), Some(n));
            s.roads |= 1 << n;
        }
        // Afterwards it goes round all five.
        s.chapter = 37;
        s.trod = 4;
        assert_eq!(s.tale_land(), Some(11));
        s.trod = 0;
        assert_eq!(s.tale_land(), Some(12));
    }

    #[test]
    fn every_nail_has_its_chapter_in_the_order_of_the_levels() {
        let won: Vec<Site> = CHAPTERS.iter().filter_map(|c| if let Goal::Win(s) = c.goal { Some(s) } else { None }).collect();
        assert_eq!(won, Site::ALL.iter().copied().filter(|s| s.nail().is_some()).collect::<Vec<_>>());
        assert!(CHAPTERS.iter().all(|c| !c.hint.is_empty() && (c.goal == Goal::Free || !c.after.is_empty())));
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
