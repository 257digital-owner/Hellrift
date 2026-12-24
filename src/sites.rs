//! The four painted places below Lastlight: what each is called, what it wears and its paintings.

use serde::{Deserialize, Serialize};

use crate::zones::Zone;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Site {
    Cathedral,
    Forge,
    Temple,
    Ruins,
}

impl Site {
    pub const ALL: [Site; 4] = [Site::Cathedral, Site::Forge, Site::Temple, Site::Ruins];

    pub fn title(self) -> &'static str {
        match self {
            Site::Cathedral => "Frozen Helheim Cathedral",
            Site::Forge => "Ashen Muspelheim Forge",
            Site::Temple => "Sunken Temple of the Drowned Gods",
            Site::Ruins => "Bloodroot Alfheim Ruins",
        }
    }

    /// Whose floor, walls and light it wears.
    pub fn zone(self) -> Zone {
        match self {
            Site::Cathedral => Zone::Frost,
            Site::Forge => Zone::Forge,
            Site::Temple => Zone::Crypt,
            Site::Ruins => Zone::Shrine,
        }
    }

    /// The entry, west, east and north places.
    pub fn places(self) -> [&'static str; 4] {
        match self {
            Site::Cathedral => ["Frozen River of Souls", "Cathedral Nave", "Crypt of Chains", "Statue Court"],
            Site::Forge => ["Gates of Ash", "Chained Anvil Hall", "Ember Prison", "Vault of Embers"],
            Site::Temple => ["Drowned Stair", "Chapel of Tides", "Sunken Crypts", "Sealed Sanctum"],
            Site::Ruins => ["Shattered Descent", "Elven Ruins", "Rift Shrine", "Crystal Hollow"],
        }
    }

    pub fn warden(self) -> &'static str {
        match self {
            Site::Cathedral => "Helheim Warden",
            Site::Forge => "Forge Warden",
            Site::Temple => "Drowned Choir",
            Site::Ruins => "Root Warden",
        }
    }

    /// What to watch underfoot.
    pub fn hazard(self) -> &'static str {
        match self {
            Site::Cathedral => "Slick ice",
            Site::Forge => "Lava channels",
            Site::Temple => "Flooded floors slow you",
            Site::Ruins => "Bloodroot thorns cut",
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
        }
    }

    /// How wide the colossus stands, in world units.
    pub fn colossus_width(self) -> f32 {
        match self {
            Site::Cathedral => 105.0,
            Site::Forge => 280.0,
            Site::Temple => 330.0,
            Site::Ruins => 290.0,
        }
    }
}
