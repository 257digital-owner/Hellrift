//! The Painted Gate's levels in 3D, an early look: the same square with a level's own floor painted
//! across the middle of it, lit in its colour, and its Guardian at the end of the five waves. The
//! page's address says which (`?gate=1` to `6`); without one, this is Lastlight.

use std::sync::OnceLock;

pub struct Gate {
    pub name: &'static str,
    /// Who is waiting, as it is written large.
    pub guardian: &'static str,
    pub model: &'static str,
    /// The painting of its arena floor.
    pub floor: &'static [u8],
    /// The colour of its sky and of the light from behind.
    pub tint: (f32, f32, f32),
}

macro_rules! floor {
    ($n:literal) => {
        include_bytes!(concat!("../../assets/maps/", $n, "_floor.jpg"))
    };
}

pub const GATES: [Gate; 6] = [
    Gate { name: "Frozen Helheim Cathedral", guardian: "THE HELHEIM WARDEN", model: "valkyrie", floor: floor!("cathedral"), tint: (0.55, 0.75, 1.0) },
    Gate { name: "Ashen Muspelheim Forge", guardian: "THE FORGE WARDEN", model: "furnace", floor: floor!("forge"), tint: (1.0, 0.55, 0.30) },
    Gate { name: "Sunken Temple of the Drowned Gods", guardian: "THE DROWNED CHOIR", model: "maw", floor: floor!("temple"), tint: (0.40, 0.90, 0.85) },
    Gate { name: "Bloodroot Alfheim Ruins", guardian: "THE ROOT WARDEN", model: "hag", floor: floor!("ruins"), tint: (1.0, 0.45, 0.45) },
    Gate { name: "Cinderlands Crater", guardian: "VHARGHUL, THE WORLDBREAKER", model: "vharghul", floor: floor!("crater"), tint: (0.75, 0.45, 1.0) },
    Gate { name: "Rift Throne Arena", guardian: "MALACHOR, PRINCE OF THE RIFT", model: "malachor", floor: floor!("throne"), tint: (1.0, 0.40, 0.22) },
];

/// The level asked for, if any.
pub fn current() -> Option<&'static Gate> {
    static ASKED: OnceLock<u32> = OnceLock::new();
    let n = *ASKED.get_or_init(crate::web::gate);
    (n as usize).checked_sub(1).and_then(|i| GATES.get(i))
}
