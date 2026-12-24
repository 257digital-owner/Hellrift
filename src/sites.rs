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
}

/// A Guardian as it is spoken of: "the Root Warden", but simply "Malachor, Prince of the Rift".
pub fn called(name: &str) -> String {
    if name.contains(',') { name.to_owned() } else { format!("the {name}") }
}

impl Site {
    pub const ALL: &'static [Site] = &[Site::Cathedral, Site::Forge, Site::Temple, Site::Ruins, Site::Crater, Site::Throne];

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
        }
    }
    /// The place in the middle.
    pub fn circle(self) -> &'static str {
        match self {
            Site::Crater => "Crater of the Worldbreaker",
            Site::Throne => "Boss Arena",
            _ => "The Guardian's Circle",
        }
    }

    pub fn warden(self) -> &'static str {
        match self {
            Site::Cathedral => "Helheim Warden",
            Site::Forge => "Forge Warden",
            Site::Temple => "Drowned Choir",
            Site::Ruins => "Root Warden",
            Site::Crater => "Vharghul, the Worldbreaker",
            Site::Throne => "Malachor, Prince of the Rift",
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
            Site::Throne => Foe::Malachor,
        }
    }
    /// How broad its Guardian stands, as a radius in world units.
    pub fn girth(self) -> f32 {
        match self {
            Site::Crater => 76.0,
            Site::Throne => 74.0,
            _ => 66.0,
        }
    }

    /// The great beasts of its halls: which side each keeps to, west or not, what it is, and its name.
    pub fn beasts(self) -> &'static [(bool, Foe, &'static str)] {
        match self {
            Site::Crater => &[(true, Foe::Broodmother, "Crystal Broodmother"), (false, Foe::Broodmother, "Crystal Broodmother")],
            Site::Throne => &[(true, Foe::Furnace, "Furnace Titan"), (false, Foe::Chained, "Chained Titan"), (false, Foe::Priest, "Faceless Candlekeeper")],
            _ => &[],
        }
    }

    /// The painting of its ice, water or thorns, if it has any.
    pub fn underfoot(self) -> Option<&'static [u8]> {
        match self {
            Site::Cathedral => Some(include_bytes!("../assets/maps/ground_ice.png")),
            Site::Forge => None,
            Site::Temple => Some(include_bytes!("../assets/maps/ground_shallows.png")),
            Site::Ruins => Some(include_bytes!("../assets/maps/ground_thorns.png")),
            Site::Crater => Some(include_bytes!("../assets/maps/ground_rift.png")),
            Site::Throne => Some(include_bytes!("../assets/maps/ground_embers.png")),
        }
    }

    /// What stands along its walls, how wide in world units, and the colour of its light.
    pub fn mark(self) -> Option<(&'static [u8], f32, Color)> {
        match self {
            Site::Crater => Some((include_bytes!("../assets/maps/crater_crystal.png"), 190.0, Color::new(1.00, 0.36, 1.80, 1.0))),
            Site::Throne => Some((include_bytes!("../assets/maps/throne_portal.png"), 165.0, Color::new(1.90, 0.52, 0.22, 1.0))),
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
        }
    }
}
