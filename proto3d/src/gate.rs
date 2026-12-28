//! The Painted Gate's six levels. The page's address says which (`?gate=1` to `6`); without one, this
//! is Lastlight. What they look like is in `place.rs`.

use std::sync::OnceLock;

use crate::battle::Kind;

pub struct Gate {
    /// Who is waiting at the end, as it is written large, and its shape.
    pub guardian: &'static str,
    pub model: &'static str,
    /// Those that wear another shape here than they do elsewhere.
    others: &'static [(Kind, &'static str)],
    /// The paintings of its paving, its great circle and its sea.
    pub ground: &'static [u8],
    pub circle: &'static [u8],
    pub sea: &'static [u8],
}

macro_rules! art {
    ($n:literal) => {
        include_bytes!(concat!("../art/maps/", $n, ".jpg"))
    };
}

/// The candle bearers stand in for the bog hexers here: one of the heroes looks just like those.
const CANDLES: (Kind, &str) = (Kind::Hexer, "priest");

pub const GATES: [Gate; crate::place::LEVELS] = [
    Gate { guardian: "THE HELHEIM WARDEN", model: "valkyrie", others: &[CANDLES], ground: art!("cathedral"), circle: art!("cathedral_circle"), sea: art!("ice") },
    Gate { guardian: "KHARZUUL, THE FURNACE KING", model: "furnace", others: &[CANDLES], ground: art!("forge"), circle: art!("forge_circle"), sea: art!("lava") },
    Gate { guardian: "THE DROWNED CHOIR", model: "maw", others: &[CANDLES], ground: art!("temple"), circle: art!("temple_circle"), sea: art!("water") },
    Gate { guardian: "THE ROOT WARDEN", model: "hag", others: &[CANDLES], ground: art!("ruins"), circle: art!("ruins_circle"), sea: art!("thicket") },
    Gate { guardian: "VHARGHUL, THE WORLDBREAKER", model: "vharghul", others: &[CANDLES, (Kind::Maw, "broodmother")], ground: art!("crater"), circle: art!("crater_circle"), sea: art!("void") },
    Gate { guardian: "MALACHOR, PRINCE OF THE RIFT", model: "malachor", others: &[CANDLES, (Kind::Brute, "chain")], ground: art!("throne"), circle: art!("throne_circle"), sea: art!("lava") },
];

/// The level asked for, counted from 0.
pub fn level() -> Option<usize> {
    static ASKED: OnceLock<u32> = OnceLock::new();
    let n = *ASKED.get_or_init(crate::web::gate) as usize;
    n.checked_sub(1).filter(|&i| i < GATES.len())
}

pub fn current() -> Option<&'static Gate> {
    level().map(|i| &GATES[i])
}

/// The shape a creature wears here.
pub fn model(kind: Kind) -> &'static str {
    let own = kind.nature().model;
    current().map_or(own, |g| if kind == Kind::Warden { g.model } else { g.others.iter().find(|o| o.0 == kind).map_or(own, |o| o.1) })
}
