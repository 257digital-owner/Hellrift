//! The last map of the Oblivion Gate: a fortress over a sea of lava. A gallery and a bridge above, an undercroft below, and
//! at the end of the stairs the circle where the giant stands. Laid out as it is painted; `tools/maps/fortress.py` makes
//! its plan from the numbers here.

use super::*;

pub static FORTRESS: Canvas = Canvas {
        land: 11,
        walk: include_bytes!("../assets/maps/oblivion_fortress.plan.png"),
        size: (2048.0, 1152.0),
        // Half as large again as the others.
        dot: 8.0,
        halls: &[
            (Role::Start, 1013.0, 571.0, 60.0, 40.0, Zone::Cinder),
            (Role::Fight, 806.0, 462.0, 88.0, 60.0, Zone::Forge),
            (Role::Fight, 610.0, 505.0, 88.0, 60.0, Zone::Forge),
            (Role::Vault, 430.0, 590.0, 88.0, 60.0, Zone::Forge),
            (Role::Fight, 1420.0, 750.0, 110.0, 70.0, Zone::Cinder),
            (Role::Fight, 1245.0, 975.0, 90.0, 60.0, Zone::Cinder),
            (Role::Fight, 990.0, 985.0, 100.0, 64.0, Zone::Forge),
            (Role::Fight, 760.0, 1010.0, 100.0, 64.0, Zone::Forge),
            (Role::Fight, 560.0, 890.0, 90.0, 60.0, Zone::Forge),
            (Role::Shrine, 300.0, 880.0, 100.0, 64.0, Zone::Forge),
            (Role::Way, 1560.0, 590.0, 50.0, 50.0, Zone::Cinder),
            (Role::Fight, 1640.0, 400.0, 96.0, 70.0, Zone::Cinder),
            (Role::Arena, 1303.0, 235.0, 175.0, 120.0, Zone::Cinder),
            (Role::Fight, 1720.0, 790.0, 100.0, 70.0, Zone::Cinder),
            (Role::Way, 1520.0, 270.0, 40.0, 40.0, Zone::Cinder),
        ],
        roads: &[(0, 1), (1, 2), (2, 3), (0, 4), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (3, 8), (4, 10), (10, 11), (11, 14), (14, 12), (4, 13)],
        gates: &[(Door::Region(9), 800.0, 330.0), (Door::Oblivion, 1500.0, 905.0)],
        wonders: &[(Wonder::Spires, 1303.0, 120.0), (Wonder::Spires, 1810.0, 330.0), (Wonder::Spires, 180.0, 800.0)],
        start: None,
        circle: (1303.0, 235.0),
        folk: None,
        fires: &[(660.0, 420.0), (900.0, 410.0), (520.0, 470.0), (1290.0, 640.0), (1330.0, 830.0), (1240.0, 925.0), (1045.0, 900.0), (670.0, 940.0), (210.0, 870.0), (375.0, 790.0), (1500.0, 690.0), (610.0, 1000.0)],
};
/// The lava below the bridge and the circle: the middle of each lake, and half its width and height, in dots.
pub static LAKES: [(f32, f32, f32, f32); 11] = [
    (1040.0, 395.0, 150.0, 78.0), (1230.0, 520.0, 120.0, 78.0), (1390.0, 450.0, 100.0, 90.0),
    (770.0, 690.0, 110.0, 74.0), (905.0, 640.0, 96.0, 62.0), (930.0, 760.0, 130.0, 78.0), (1080.0, 740.0, 110.0, 62.0),
    (1110.0, 850.0, 110.0, 50.0), (1200.0, 805.0, 70.0, 48.0), (1590.0, 1000.0, 110.0, 50.0), (1790.0, 640.0, 80.0, 66.0),
];
