//! The painted places below Lastlight: what each is called, what it wears and its paintings.
//! They are played in the order of `Site::ALL`, one leading to the next. To add a level, add it to
//! the list and answer for it in each `match` here and in `map_sites.rs` and `rites.rs`.

use serde::{Deserialize, Serialize};

use macroquad::prelude::Color;

use crate::actors::Foe;
use crate::zones::Zone;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Site {
    Cathedral,
    Forge,
    Temple,
    Ruins,
    Crater,
    Throne,
    Catacombs,
    Coast,
    Glass,
    Sky,
    Maw,
    Foundry,
    Ashfall,
    Below,
    Dock,
    Observatory,
    Candlewax,
    Gallows,
    Fen,
    Ironroot,
    Chapel,
    Nest,
    Moor,
}

/// A Guardian as it is spoken of: "the Root Warden", but simply "Malachor, Prince of the Rift".
pub fn called(name: &str) -> String {
    // Those with names of their own, and those spoken of by what they are.
    let named = (crate::map::lands::MAPS..crate::map::lands::ISLE).chain(crate::map::lands::SHARED..crate::map::lands::EVERY).any(|n| crate::map::lands::keeper(n) == Some(name));
    if named || name.contains(',') { name.to_owned() } else { format!("the {name}") }
}

impl Site {
    /// In the order they are played. A save counts them by `slot`, so the order here may change.
    pub const ALL: &'static [Site] = &[
        Site::Cathedral, Site::Forge, Site::Temple, Site::Ruins, Site::Catacombs, Site::Nest, Site::Coast,
        Site::Crater, Site::Moor, Site::Glass, Site::Sky, Site::Candlewax, Site::Gallows, Site::Foundry, Site::Maw, Site::Fen,
        Site::Ironroot, Site::Ashfall, Site::Dock, Site::Observatory, Site::Below,
        // After the choice of lodges, and before the throne.
        Site::Chapel, Site::Throne,
    ];

    /// Its place in a save, and in the 3D page's levels, which are the first six: never to change.
    pub fn slot(self) -> usize {
        self as usize
    }
    /// Its number on the 3D page, counted from 1, if it has been built there.
    pub fn in_3d(self) -> Option<u32> {
        (self.slot() < 6).then_some(self.slot() as u32 + 1)
    }
    pub fn from_3d(level: usize) -> Option<Site> {
        Self::ALL.iter().copied().find(|s| s.in_3d() == Some(level as u32))
    }

    /// Which level it is, counting from 0.
    pub fn level(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }
    /// The level its gate leads on to, if it is not the last.
    pub fn next(self) -> Option<Site> {
        Self::ALL.get(self.level() + 1).copied()
    }

    pub fn title(self) -> &'static str {
        match self {
            Site::Cathedral => "Frozen Helheim Cathedral",
            Site::Forge => "Ashen Muspelheim Forge",
            Site::Temple => "Sunken Temple of the Drowned Gods",
            Site::Ruins => "Bloodroot Alfheim Ruins",
            Site::Crater => "Cinderlands Crater",
            Site::Throne => "Rift Throne Arena",
            Site::Catacombs => "Bloodroot Catacombs",
            Site::Coast => "Obsidian Coast",
            Site::Glass => "Glasswaste Expanse",
            Site::Sky => "Shattered Sky Bridges",
            Site::Maw => "Maw of the World",
            Site::Foundry => "Sunken Bell Foundry",
            Site::Ashfall => "Ashfall Capital",
            Site::Below => "The Throne Below",
            Site::Dock => "Ferryman's Dock",
            Site::Observatory => "Fallen Observatory",
            Site::Candlewax => "Candlewax Shrine",
            Site::Gallows => "Weeping Gallows",
            Site::Fen => "Mirror Fen",
            Site::Ironroot => "Ironroot Prison",
            Site::Chapel => "Ashen Chapel",
            Site::Nest => "Rotwood Nest",
            Site::Moor => "Red Moor",
        }
    }

    /// Whose floor, walls and light it wears.
    pub fn zone(self) -> Zone {
        match self {
            Site::Cathedral => Zone::Frost,
            Site::Forge => Zone::Forge,
            Site::Temple => Zone::Crypt,
            Site::Ruins => Zone::Shrine,
            Site::Crater => Zone::Crater,
            Site::Throne => Zone::Throne,
            Site::Catacombs => Zone::Bone,
            Site::Coast => Zone::Coast,
            Site::Glass => Zone::Glass,
            Site::Sky => Zone::Sky,
            Site::Maw => Zone::Shrine,
            Site::Foundry => Zone::Forge,
            Site::Ashfall => Zone::Bone,
            Site::Below => Zone::Sky,
            Site::Dock => Zone::Coast,
            Site::Observatory => Zone::Sky,
            Site::Candlewax => Zone::Forge,
            Site::Gallows => Zone::Bone,
            Site::Fen => Zone::Coast,
            Site::Ironroot => Zone::Bone,
            Site::Chapel => Zone::Bone,
            Site::Nest => Zone::Grotto,
            Site::Moor => Zone::Shrine,
        }
    }

    /// The entry, west, east and north places.
    pub fn places(self) -> [&'static str; 4] {
        match self {
            Site::Cathedral => ["Frozen River of Souls", "Cathedral Nave", "Crypt of Chains", "Statue Court"],
            Site::Forge => ["Gates of Ash", "Chained Anvil Hall", "Ember Prison", "Vault of Embers"],
            Site::Temple => ["Drowned Stair", "Chapel of Tides", "Sunken Crypts", "Sealed Sanctum"],
            Site::Ruins => ["Shattered Descent", "Elven Ruins", "Rift Shrine", "Crystal Hollow"],
            Site::Crater => ["Shrine of Embers", "Ashen Trail", "Fractured Crossroads", "The Stone Fist"],
            Site::Throne => ["Sealed Arena Gate", "Western Rift Portals", "Eastern Rift Portals", "Rift Throne"],
            Site::Catacombs => ["Stair of Coffins", "Thorn Galleries", "Hall of Ribs", "The Root Heart"],
            Site::Coast => ["Wreckers' Landing", "Black Sand Shore", "Tide Caves", "The Leaning Light"],
            Site::Glass => ["Caravan Camp", "Bones of the Colossus", "The Mirror Lake", "The Glass Crown"],
            Site::Sky => ["The First Span", "The Gilded Isle", "The Crystal Isle", "The Sky Perch"],
            Site::Maw => ["The Tooth Rim", "The Bone Village", "The Rib Camps", "The Open Throat"],
            Site::Foundry => ["The Flooded Docks", "The Casting Pits", "The Vault", "The Furnace Line"],
            Site::Ashfall => ["The Outer Market", "The Burned Hall", "The Drowned Aqueduct", "The Black Palace"],
            Site::Below => ["The Crystal Stair", "The Cage Pits", "The Shrine Isles", "The Waiting Throne"],
            Site::Dock => ["The Black Jetties", "The Lantern Market", "The Toll Arch", "The Chained Gate"],
            Site::Observatory => ["The Broken Arch", "The Great Lens", "The Crystal Dome", "The Upper Span"],
            Site::Candlewax => ["The Candle Stair", "The Wax Falls", "The Gilded Vault", "The High Tapers"],
            Site::Gallows => ["The Rope Walk", "The Black Pool", "The Hanging Tree", "The Willow Bridges"],
            Site::Fen => ["The Reed Walks", "The Glass Spires", "The Still Water", "The Broken Causeway"],
            Site::Ironroot => ["The Cell Blocks", "The Root Chapel", "The Chain Court", "The Iron Gate"],
            Site::Chapel => ["The Chapel Stair", "The West Chapels", "The East Chapels", "The Altar"],
            Site::Nest => ["The Root Road", "The Green Pools", "The Egg Hollows", "The Great Root"],
            Site::Moor => ["The Moor Road", "The Standing Stones", "The Broken Towers", "The Far Ridge"],
        }
    }
    /// The place in the middle.
    pub fn circle(self) -> &'static str {
        match self {
            Site::Crater => "Crater of the Worldbreaker",
            Site::Throne => "Boss Arena",
            Site::Catacombs => "The Burial Ring",
            Site::Coast => "The Drowned Dial",
            Site::Glass => "The Fused Sands",
            Site::Sky => "The Rune Court",
            Site::Maw => "The Tongue Seal",
            Site::Foundry => "The Bell Pit",
            Site::Ashfall => "The Seal Plaza",
            Site::Below => "The Crossing",
            Site::Dock => "The Toll Ring",
            Site::Observatory => "The Star Crater",
            Site::Candlewax => "The Wax Altar",
            Site::Gallows => "The Gallows Ring",
            Site::Fen => "The Mirror Isle",
            Site::Ironroot => "The Root Ring",
            Site::Chapel => "The Nave",
            Site::Nest => "The Nest",
            Site::Moor => "The Chain Ring",
            _ => "The Guardian's Circle",
        }
    }

    pub fn warden(self) -> &'static str {
        match self {
            Site::Cathedral => "Helheim Warden",
            Site::Forge => "Kharzuul, the Furnace King",
            Site::Temple => "Drowned Choir",
            Site::Ruins => "Root Warden",
            Site::Crater => "Vharghul, the Worldbreaker",
            Site::Throne => "Oblivion Giant",
            Site::Catacombs => "Thornbound Executioner",
            Site::Coast => "Vesskar, the Drowned God",
            Site::Glass => "Shard-Crowned Revenant",
            Site::Sky => "Azh'Gorath, the Rift Dragon",
            Site::Maw => "Gullet Stalker",
            Site::Foundry => "Bellfounder Husk",
            Site::Ashfall => "Ashfall Usurper Knight",
            Site::Below => "Herald of the Throne Below",
            Site::Dock => "Toll Collector",
            Site::Observatory => "Starfall Oracle Husk",
            Site::Candlewax => "Waxbound Penitent",
            Site::Gallows => "Gallows Widow",
            Site::Fen => "Fen Reflection",
            Site::Ironroot => "Ironroot Jailer",
            Site::Chapel => "Hollow Saint",
            Site::Nest => "Sythra, Mother of the Deep",
            Site::Moor => "Gorath, Chain Titan",
        }
    }

    /// The nail its Guardian grew out of, if one is buried here: there are eight.
    pub fn nail(self) -> Option<&'static str> {
        match self {
            Site::Forge => Some("Furnace"),
            Site::Nest => Some("Root"),
            Site::Coast => Some("Tide"),
            Site::Crater => Some("Stone"),
            Site::Moor => Some("Chain"),
            Site::Sky => Some("Sky"),
            Site::Chapel => Some("Candle"),
            Site::Throne => Some("Throne"),
            _ => None,
        }
    }

    /// The first nail on the way from here, this place's own included.
    pub fn nail_ahead(self) -> &'static str {
        Self::ALL.iter().skip(self.level()).find_map(|s| s.nail()).unwrap_or("Throne")
    }

    /// What the tale says of the place, after STORYLINE.md and the notes on the maps.
    pub fn lore(self) -> &'static str {
        match self {
            Site::Cathedral => "PILGRIM GHOST: Eight nails, pilgrim. Pull them out... or become the hammer.",
            Site::Forge => "The furnace nail fed on the fire it was buried in. It became Kharzuul.",
            Site::Temple => "A drowned choir still sings here, for the god who sleeps under the tide.",
            Site::Ruins => "The roots of the mother tree reach this far.",
            Site::Catacombs => "The murals show it: the Church knew what the nails would become. They buried them anyway, where poor people lived.",
            Site::Nest => "The Church buried the root nail in a mother tree. Sythra is what hatched.",
            Site::Coast => "The tide nail sank a temple. The god who slept under it woke wearing the temple as a skull.",
            Site::Crater => "This land was already burning, so the Church split one nail in two here. The stone half became Vharghul.",
            Site::Moor => "The moor villages chained the nail into a giant they had caught. Gorath begs between his roars.",
            Site::Glass => "No nail is buried here. This is what is left of a land after one dies wrong.",
            Site::Sky => "The sky nail grew wings, to escape being buried.",
            Site::Candlewax => "Wax pilgrims, frozen in the middle of their prayers.",
            Site::Gallows => "A hanging forest, at the edge of the Red Moor.",
            Site::Foundry => "A flooded bell foundry under the Drowned March. Its fires never went out.",
            Site::Maw => "A demon's mouth, open in the Glasswaste.",
            Site::Fen => "The pools of the Drowned March keep the reflection of whoever looks in.",
            Site::Ironroot => "A prison of root and iron, under the Bloodroot.",
            Site::Ashfall => "The ruined city of the Ashen Reach. Someone still wears its broken crown.",
            Site::Dock => "The Ferryman's boats. The Rift already paid your toll, so they will not carry you.",
            Site::Observatory => "Broken telescopes and meteor glass, fallen from the height of the Sky Bridges.",
            Site::Below => "Malachor's court, at the bottom of the river of souls.",
            Site::Chapel => "The Saint drove the first nail. The candle hollowed him, and he has preached to an empty chapel for a century.",
            Site::Throne => "The throne nail was meant to rule the others. The Oblivion Giant was set over it in the fire, to hold it down. What lies behind it is Malachor.",
        }
    }

    /// What to watch underfoot.
    pub fn hazard(self) -> &'static str {
        match self {
            Site::Cathedral => "Slick ice",
            Site::Forge => "Lava channels",
            Site::Temple => "Flooded floors slow you",
            Site::Ruins => "Bloodroot thorns cut",
            Site::Crater => "Rift fissures burn",
            Site::Throne => "Ember fissures burn",
            Site::Catacombs => "Bloodroot thorns cut",
            Site::Coast => "Tide pools slow you",
            Site::Glass => "Molten glass burns",
            Site::Sky => "Rift fissures burn",
            Site::Maw => "Acid pools burn",
            Site::Foundry => "Lava channels",
            Site::Ashfall => "Ember fissures burn",
            Site::Below => "Rift fissures burn",
            Site::Dock => "Tide pools slow you",
            Site::Observatory => "Rift fissures burn",
            Site::Candlewax => "Ember fissures burn",
            Site::Gallows => "Bloodroot thorns cut",
            Site::Fen => "Flooded floors slow you",
            Site::Ironroot => "Bloodroot thorns cut",
            Site::Chapel => "Rift fissures burn",
            Site::Nest => "Acid pools burn",
            Site::Moor => "Bloodroot thorns cut",
        }
    }

    /// What its Guardian is: a different one in each.
    pub fn guardian(self) -> Foe {
        match self {
            Site::Cathedral => Foe::Valkyrie,
            Site::Forge => Foe::Guardian,
            Site::Temple => Foe::Maw,
            Site::Ruins => Foe::Hag,
            Site::Crater => Foe::Vharghul,
            Site::Throne => Foe::Giant,
            Site::Catacombs => Foe::Executioner,
            Site::Coast => Foe::Vesskar,
            Site::Glass => Foe::Revenant,
            Site::Sky => Foe::Azhgorath,
            Site::Maw => Foe::Stalker,
            Site::Foundry => Foe::Husk,
            Site::Ashfall => Foe::Usurper,
            Site::Below => Foe::Herald,
            Site::Dock => Foe::Toll,
            Site::Observatory => Foe::Oracle,
            Site::Candlewax => Foe::Penitent,
            Site::Gallows => Foe::Widow,
            Site::Fen => Foe::Reflection,
            Site::Ironroot => Foe::Jailer,
            Site::Chapel => Foe::Saint,
            Site::Nest => Foe::Sythra,
            Site::Moor => Foe::Gorath,
        }
    }
    /// How broad its Guardian stands, as a radius in world units.
    pub fn girth(self) -> f32 {
        match self {
            Site::Crater => 76.0,
            Site::Throne => 90.0,
            Site::Coast | Site::Sky => 78.0,
            Site::Maw => 74.0,
            Site::Foundry => 74.0,
            Site::Ashfall => 74.0,
            Site::Below => 74.0,
            Site::Dock => 74.0,
            Site::Observatory => 74.0,
            Site::Candlewax => 74.0,
            Site::Gallows => 74.0,
            Site::Fen => 74.0,
            Site::Ironroot => 74.0,
            Site::Chapel => 78.0,
            Site::Nest => 80.0,
            Site::Moor => 80.0,
            Site::Catacombs => 72.0,
            _ => 66.0,
        }
    }

    /// Who haunts its halls, and how often each: every level has its own crowd. None where its
    /// land's own will do.
    pub fn roster(self) -> Option<&'static [(Foe, f32)]> {
        use Foe::{Brute, Cultist, Goatman, Imp, Orc, Skeleton, Spider};
        Some(match self {
            Site::Cathedral => &[(Skeleton, 0.60), (Cultist, 0.20), (Goatman, 0.20)],
            Site::Forge => &[(Imp, 0.45), (Brute, 0.15), (Goatman, 0.25), (Orc, 0.15)],
            Site::Temple => &[(Cultist, 0.35), (Spider, 0.25), (Skeleton, 0.40)],
            Site::Ruins => &[(Spider, 0.55), (Goatman, 0.30), (Imp, 0.15)],
            Site::Catacombs => &[(Skeleton, 0.70), (Spider, 0.20), (Brute, 0.10)],
            Site::Coast => &[(Goatman, 0.40), (Imp, 0.35), (Cultist, 0.25)],
            Site::Gallows => &[(Skeleton, 0.35), (Cultist, 0.45), (Imp, 0.20)],
            Site::Foundry => &[(Brute, 0.15), (Skeleton, 0.40), (Imp, 0.30), (Orc, 0.15)],
            Site::Maw => &[(Spider, 0.45), (Imp, 0.45), (Brute, 0.10)],
            Site::Fen => &[(Spider, 0.35), (Cultist, 0.25), (Goatman, 0.20), (Orc, 0.20)],
            Site::Ironroot => &[(Brute, 0.15), (Goatman, 0.35), (Skeleton, 0.25), (Orc, 0.25)],
            Site::Dock => &[(Imp, 0.45), (Skeleton, 0.35), (Cultist, 0.20)],
            Site::Chapel => &[(Skeleton, 0.50), (Cultist, 0.35), (Imp, 0.15)],
            Site::Nest => &[(Spider, 0.70), (Skeleton, 0.20), (Cultist, 0.10)],
            Site::Moor => &[(Goatman, 0.35), (Skeleton, 0.35), (Brute, 0.10), (Orc, 0.20)],
            _ => return None,
        })
    }

    /// The great beasts of its halls: which side each keeps to, west or not, what it is, and its name.
    pub fn beasts(self) -> &'static [(bool, Foe, &'static str)] {
        match self {
            Site::Crater => &[(true, Foe::Broodmother, "Crystal Broodmother"), (false, Foe::Broodmother, "Crystal Broodmother")],
            Site::Throne => &[(true, Foe::Furnace, "Furnace Titan"), (false, Foe::Chained, "Chained Titan"), (false, Foe::Priest, "Faceless Candlekeeper")],
            Site::Catacombs => &[(true, Foe::Broodmother, "Bloodroot Broodmother"), (false, Foe::RiftBrute, "Thornhide Ogre")],
            Site::Coast => &[(true, Foe::Acolyte, "Drowned Choir Acolyte"), (false, Foe::Acolyte, "Drowned Choir Acolyte")],
            Site::Glass => &[(true, Foe::Revenant, "Glass Revenant"), (false, Foe::Revenant, "Glass Revenant")],
            Site::Sky => &[(true, Foe::Valkyrie, "Rift Valkyrie"), (false, Foe::Priest, "Faceless Candlekeeper")],
            Site::Chapel => &[(true, Foe::Priest, "Faceless Candlekeeper"), (false, Foe::Priest, "Faceless Candlekeeper")],
            Site::Nest => &[(true, Foe::Broodmother, "Bloodroot Broodmother"), (false, Foe::Broodmother, "Bloodroot Broodmother")],
            Site::Moor => &[(true, Foe::Chained, "Chained Titan"), (false, Foe::Chained, "Chained Titan")],
            _ => &[],
        }
    }

    /// The painting of its ice, water or thorns, if it has any.
    pub fn underfoot(self) -> Option<&'static [u8]> {
        match self {
            Site::Cathedral => Some(include_bytes!("../assets/maps/ground_ice.png")),
            Site::Forge | Site::Foundry => None,
            Site::Ashfall => Some(include_bytes!("../assets/maps/ground_embers.png")),
            Site::Below => Some(include_bytes!("../assets/maps/ground_rift.png")),
            Site::Dock => Some(include_bytes!("../assets/maps/ground_shallows.png")),
            Site::Observatory => Some(include_bytes!("../assets/maps/ground_rift.png")),
            Site::Candlewax => Some(include_bytes!("../assets/maps/ground_embers.png")),
            Site::Gallows => Some(include_bytes!("../assets/maps/ground_thorns.png")),
            Site::Fen => Some(include_bytes!("../assets/maps/ground_shallows.png")),
            Site::Ironroot => Some(include_bytes!("../assets/maps/ground_thorns.png")),
            Site::Chapel => Some(include_bytes!("../assets/maps/ground_rift.png")),
            Site::Nest => Some(include_bytes!("../assets/maps/ground_acid.png")),
            Site::Moor => Some(include_bytes!("../assets/maps/ground_thorns.png")),
            Site::Temple | Site::Coast => Some(include_bytes!("../assets/maps/ground_shallows.png")),
            Site::Ruins | Site::Catacombs => Some(include_bytes!("../assets/maps/ground_thorns.png")),
            Site::Crater | Site::Sky => Some(include_bytes!("../assets/maps/ground_rift.png")),
            Site::Glass => Some(include_bytes!("../assets/maps/ground_glass.png")),
            Site::Throne => Some(include_bytes!("../assets/maps/ground_embers.png")),
            Site::Maw => Some(include_bytes!("../assets/maps/ground_acid.png")),
        }
    }

    /// What stands along its walls, how wide in world units, and the colour of its light.
    pub fn mark(self) -> Option<(&'static [u8], f32, Color)> {
        match self {
            Site::Crater => Some((include_bytes!("../assets/maps/crater_crystal.png"), 190.0, Color::new(1.00, 0.36, 1.80, 1.0))),
            Site::Throne => Some((include_bytes!("../assets/maps/throne_portal.png"), 165.0, Color::new(1.90, 0.52, 0.22, 1.0))),
            Site::Coast => Some((include_bytes!("../assets/maps/coast_mark.png"), 175.0, Color::new(0.20, 1.20, 1.30, 1.0))),
            Site::Glass => Some((include_bytes!("../assets/maps/glass_mark.png"), 190.0, Color::new(1.90, 1.05, 0.30, 1.0))),
            Site::Sky => Some((include_bytes!("../assets/maps/sky_mark.png"), 200.0, Color::new(1.10, 0.45, 1.80, 1.0))),
            Site::Maw => Some((include_bytes!("../assets/maps/maw_mark.png"), 140.0, Color::new(0.75, 1.50, 0.20, 1.0))),
            Site::Foundry => Some((include_bytes!("../assets/maps/foundry_mark.png"), 160.0, Color::new(1.70, 0.80, 0.25, 1.0))),
            Site::Ashfall => Some((include_bytes!("../assets/maps/ashfall_mark.png"), 160.0, Color::new(1.40, 0.70, 0.35, 1.0))),
            Site::Below => Some((include_bytes!("../assets/maps/below_mark.png"), 160.0, Color::new(1.10, 0.40, 1.80, 1.0))),
            Site::Dock => Some((include_bytes!("../assets/maps/dock_mark.png"), 170.0, Color::new(0.25, 1.30, 1.40, 1.0))),
            Site::Observatory => Some((include_bytes!("../assets/maps/observatory_mark.png"), 180.0, Color::new(1.10, 0.42, 1.80, 1.0))),
            Site::Candlewax => Some((include_bytes!("../assets/maps/candlewax_mark.png"), 170.0, Color::new(1.70, 1.05, 0.30, 1.0))),
            Site::Gallows => Some((include_bytes!("../assets/maps/gallows_mark.png"), 170.0, Color::new(1.60, 0.80, 0.25, 1.0))),
            Site::Fen => Some((include_bytes!("../assets/maps/fen_mark.png"), 170.0, Color::new(0.35, 1.40, 1.60, 1.0))),
            Site::Ironroot => Some((include_bytes!("../assets/maps/ironroot_mark.png"), 170.0, Color::new(1.70, 0.22, 0.18, 1.0))),
            Site::Chapel => Some((include_bytes!("../assets/maps/chapel_mark.png"), 190.0, Color::new(1.70, 1.00, 0.45, 1.0))),
            Site::Nest => Some((include_bytes!("../assets/maps/nest_mark.png"), 170.0, Color::new(0.75, 1.50, 0.20, 1.0))),
            Site::Moor => Some((include_bytes!("../assets/maps/moor_mark.png"), 110.0, Color::new(1.70, 0.35, 0.20, 1.0))),
            _ => None,
        }
    }

    /// The whole painting, the circle on its arena floor and its colossus.
    pub fn paintings(self) -> [&'static [u8]; 3] {
        macro_rules! set {
            ($n:literal) => {
                [
                    include_bytes!(concat!("../assets/maps/", $n, ".jpg")) as &[u8],
                    include_bytes!(concat!("../assets/maps/", $n, "_floor.jpg")),
                    include_bytes!(concat!("../assets/maps/", $n, "_statue.png")),
                ]
            };
        }
        match self {
            Site::Cathedral => set!("cathedral"),
            Site::Forge => set!("forge"),
            Site::Temple => set!("temple"),
            Site::Ruins => set!("ruins"),
            Site::Crater => set!("crater"),
            Site::Throne => set!("throne"),
            Site::Catacombs => set!("catacombs"),
            Site::Coast => set!("coast"),
            Site::Glass => set!("glass"),
            Site::Sky => set!("sky"),
            Site::Maw => set!("maw"),
            Site::Foundry => set!("foundry"),
            Site::Ashfall => set!("ashfall"),
            Site::Below => set!("below"),
            Site::Dock => set!("dock"),
            Site::Observatory => set!("observatory"),
            Site::Candlewax => set!("candlewax"),
            Site::Gallows => set!("gallows"),
            Site::Fen => set!("fen"),
            Site::Ironroot => set!("ironroot"),
            Site::Chapel => set!("chapel"),
            Site::Nest => set!("nest"),
            Site::Moor => set!("moor"),
        }
    }

    /// How wide the colossus stands, in world units.
    pub fn colossus_width(self) -> f32 {
        match self {
            Site::Cathedral => 105.0,
            Site::Forge => 280.0,
            Site::Temple => 330.0,
            Site::Ruins => 290.0,
            Site::Crater => 230.0,
            Site::Throne => 380.0,
            Site::Catacombs => 340.0,
            Site::Coast => 330.0,
            Site::Glass => 420.0,
            Site::Sky => 400.0,
            Site::Maw => 420.0,
            Site::Foundry => 300.0,
            Site::Ashfall => 420.0,
            Site::Below => 420.0,
            Site::Dock => 330.0,
            Site::Observatory => 380.0,
            Site::Candlewax => 320.0,
            Site::Gallows => 360.0,
            Site::Fen => 380.0,
            Site::Ironroot => 380.0,
            Site::Chapel => 380.0,
            Site::Nest => 320.0,
            Site::Moor => 340.0,
        }
    }
}
