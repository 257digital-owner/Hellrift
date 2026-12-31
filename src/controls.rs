//! What the keys and the controller's buttons do, how large the touch buttons are and which hand they are for, and the page
//! of the game menu where all of it is chosen.

use std::cell::RefCell;

use macroquad::prelude::*;

use crate::art::{alpha, centered_text, shadow_text, GOLD};
use crate::bag::DIM;
use crate::chat_box::{filigree, slate, tile, Kind, LEAF};
use crate::game::Game;
use crate::pad;
use crate::sound::Sfx;
use crate::touch;

/// Everything that can be put on another key or button, in the order of the page and of the save.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { Up, Left, Down, Right, Attack, Skill1, Skill2, Skill3, Skill4, Ultimate, Dodge, Block, Fatal, Potion, Blessing, Bag, Map, Pause, Camera, Recall, Lock }

use Act::*;
const ACTS: usize = 21;
const ALL: [Act; ACTS] = [Up, Left, Down, Right, Attack, Skill1, Skill2, Skill3, Skill4, Ultimate, Dodge, Block, Fatal, Potion, Blessing, Bag, Map, Pause, Camera, Recall, Lock];
const NAMES: [&str; ACTS] = [
    "Walk up", "Walk left", "Walk down", "Walk right", "Attack", "Skill 1", "Skill 2", "Skill 3", "Skill 4", "Ultimate",
    "Roll", "Block", "Fatal Blow", "Potion", "Blessing", "Hero and bag", "Map", "Pause", "Camera", "Recall to town", "Lock on",
];
/// The touch button each of them is, where there is one, by which the controller knows them. Walking is the stick's.
const TOUCH: [Option<usize>; ACTS] = [
    None, None, None, None, Some(touch::ATTACK), Some(1), Some(2), Some(3), Some(4), Some(touch::ULT),
    Some(touch::DODGE), Some(touch::GUARD), Some(touch::FATAL), Some(touch::POTION), Some(touch::BLESS), Some(touch::BAG), Some(touch::MAP), Some(touch::PAUSE), Some(touch::CAMERA), None, Some(touch::LOCK),
];

/// The keys that may be chosen. Those the game keeps for itself, such as Escape, the numbers and the lobby's, are not here.
/// New ones go at the end: a save knows them by their place.
const KEYS: [(KeyCode, &str); 48] = [
    (KeyCode::W, "W"), (KeyCode::A, "A"), (KeyCode::S, "S"), (KeyCode::D, "D"), (KeyCode::J, "J"), (KeyCode::Q, "Q"), (KeyCode::E, "E"), (KeyCode::R, "R"),
    (KeyCode::F, "F"), (KeyCode::Space, "SPACE"), (KeyCode::LeftShift, "SHIFT"), (KeyCode::G, "G"), (KeyCode::X, "X"), (KeyCode::H, "H"), (KeyCode::B, "B"), (KeyCode::Tab, "TAB"),
    (KeyCode::M, "M"), (KeyCode::P, "P"), (KeyCode::V, "V"), (KeyCode::T, "T"), (KeyCode::C, "C"), (KeyCode::Y, "Y"), (KeyCode::U, "U"), (KeyCode::I, "I"),
    (KeyCode::Z, "Z"), (KeyCode::RightShift, "R SHIFT"), (KeyCode::LeftControl, "CTRL"), (KeyCode::RightControl, "R CTRL"), (KeyCode::LeftAlt, "ALT"), (KeyCode::RightAlt, "R ALT"),
    (KeyCode::Up, "UP"), (KeyCode::Left, "LEFT"), (KeyCode::Down, "DOWN"), (KeyCode::Right, "RIGHT"), (KeyCode::Comma, ","), (KeyCode::Period, "."), (KeyCode::Slash, "/"),
    (KeyCode::Semicolon, ";"), (KeyCode::Apostrophe, "'"), (KeyCode::LeftBracket, "["), (KeyCode::RightBracket, "]"), (KeyCode::Backslash, "\\"), (KeyCode::Minus, "-"), (KeyCode::Equal, "="),
    (KeyCode::Insert, "INS"), (KeyCode::Delete, "DEL"), (KeyCode::PageUp, "PG UP"), (KeyCode::PageDown, "PG DN"),
];
/// The controller's buttons, by their numbers.
/// The names of the sixteen buttons on each kind of controller, in the order the browser numbers them.
/// Browsers number the buttons of every pad the same way, so only the names change from one to the next.
const XBOX: [&str; 16] = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "VIEW", "MENU", "L3", "R3", "UP", "DOWN", "LEFT", "RIGHT"];
const PLAYSTATION: [&str; 16] = ["CROSS", "CIRCLE", "SQUARE", "TRIANGLE", "L1", "R1", "L2", "R2", "SHARE", "OPTIONS", "L3", "R3", "UP", "DOWN", "LEFT", "RIGHT"];
const NUMBERED: [&str; 16] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16"];
/// The devices the page can be set for, with the names their buttons go by and a line on what to know.
const DEVICES: [(&str, [&str; 16], &str); 6] = [
    ("XBOX", XBOX, "Xbox names: A is the bottom button."),
    ("PS", PLAYSTATION, "PlayStation names: Cross is the bottom button."),
    ("STEAM DECK", XBOX, "Steam Deck buttons use the Xbox names by default."),
    ("LEGION GO", XBOX, "Xbox names. Set the back paddles in Lenovo Legion Space."),
    ("MOBILE", XBOX, "A phone uses the screen buttons. A paired controller uses these names."),
    ("OTHER", NUMBERED, "Buttons are numbered as the browser numbers them."),
];
const NONE: u8 = 255;

const SIZES: [(&str, f32); 3] = [("NORMAL", 1.0), ("LARGE", 1.09), ("SMALL", 0.88)];

#[derive(Clone, PartialEq, Debug)]
struct Choice {
    /// Places in `KEYS`, and numbers of buttons, for each act.
    keys: [u8; ACTS],
    pads: [u8; ACTS],
    size: u8,
    left_handed: bool,
    /// Places in `DEVICES`: whose names the buttons are shown by.
    device: u8,
}

impl Default for Choice {
    fn default() -> Self {
        let mut keys = [0; ACTS];
        (0..ACTS).for_each(|i| keys[i] = i as u8);
        let mut pads = [NONE; ACTS];
        for (a, b) in [(Attack, pad::A), (Dodge, pad::B), (Skill1, pad::X), (Skill2, pad::Y), (Skill3, pad::RB), (Skill4, pad::RT), (Potion, pad::LB), (Block, pad::LT), (Ultimate, pad::UP),
            (Fatal, pad::RIGHT), (Blessing, pad::LEFT), (Map, pad::DOWN), (Bag, pad::VIEW), (Pause, pad::MENU), (Camera, pad::RIGHT_STICK), (Lock, pad::LEFT_STICK)] {
            pads[a as usize] = b as u8;
        }
        Self { keys, pads, size: 0, left_handed: false, device: 0 }
    }
}

impl Choice {
    /// Puts an act on a key or button. Whatever had it takes the old one, so nothing is ever left without.
    fn put(&mut self, on_pad: bool, act: usize, to: u8) {
        let all = if on_pad { &mut self.pads } else { &mut self.keys };
        let was = all[act];
        if let Some(other) = all.iter().position(|&k| k == to) {
            all[other] = was;
        }
        all[act] = to;
    }
    fn written(&self) -> Vec<u8> {
        if *self == Self::default() {
            return Vec::new();
        }
        let mut out: Vec<u8> = [self.size, u8::from(self.left_handed)].into_iter().chain(self.keys).chain(self.pads).collect();
        // The device comes last, and only when it is not the first one, so an older save reads as it always did.
        if self.device != 0 {
            out.push(self.device);
        }
        out
    }
    /// Read back from a save; anything that makes no sense is as it was at first.
    fn read(from: &[u8]) -> Self {
        let first = Self::default();
        let (full, older_len) = (2 + 2 * ACTS, 2 + 2 * (ACTS - 1));
        let (from, device) = if from.len() == full + 1 || from.len() == older_len + 1 { (&from[..from.len() - 1], from[from.len() - 1]) } else { (from, 0) };
        // Written before one could lock on: that goes on a key and a button nothing else has.
        let older = from.len() == 2 + 2 * (ACTS - 1);
        if from.len() != 2 + 2 * ACTS && !older {
            return first;
        }
        let many = if older { ACTS - 1 } else { ACTS };
        let part = |at: usize| -> [u8; ACTS] {
            let had = &from[at..at + many];
            std::array::from_fn(|i| had.get(i).copied().unwrap_or_else(|| (0..KEYS.len() as u8).map(|k| if at == 2 { (k + i as u8) % KEYS.len() as u8 } else { k }).find(|k| !had.contains(k)).unwrap_or(NONE)))
        };
        let (keys, pads) = (part(2), part(2 + many));
        let twice = |all: &[u8; ACTS]| all.iter().enumerate().any(|(i, k)| *k != NONE && all[..i].contains(k));
        let sound = keys.iter().all(|&k| usize::from(k) < KEYS.len()) && !twice(&keys) && !twice(&pads)
            && pads.iter().zip(&first.pads).all(|(&b, &f)| if f == NONE { b == NONE } else { b < 16 });
        if sound { Self { keys, pads, size: from[0] % 3, left_handed: from[1] == 1, device: if usize::from(device) < DEVICES.len() { device } else { 0 } } } else { first }
    }
}

thread_local!(static CHOSEN: RefCell<Choice> = RefCell::new(Choice::default()));

fn chosen<T>(f: impl FnOnce(&mut Choice) -> T) -> T {
    CHOSEN.with(|c| f(&mut c.borrow_mut()))
}
pub fn restore(from: &[u8]) {
    chosen(|c| *c = Choice::read(from));
}

pub fn key(act: Act) -> KeyCode {
    KEYS[usize::from(chosen(|c| c.keys[act as usize]))].0
}
/// What is written on the key an act is on.
pub fn sign(act: Act) -> &'static str {
    KEYS[usize::from(chosen(|c| c.keys[act as usize]))].1
}
/// The controller's button for one of the touch buttons, and what is written on it.
pub fn button_of(which: usize) -> Option<(u32, &'static str)> {
    let act = TOUCH.iter().position(|t| *t == Some(which))?;
    let (b, device) = chosen(|c| (c.pads[act], c.device));
    DEVICES[usize::from(device)].1.get(usize::from(b)).map(|s| (u32::from(b), *s))
}
/// How much larger the touch buttons are, and whether they are on the left.
pub fn hand() -> (f32, bool) {
    chosen(|c| (SIZES[usize::from(c.size)].1, c.left_handed))
}

/// The page while it is open: what is waiting for its new key or button.
#[derive(Default)]
pub struct Page {
    waiting: Option<(bool, usize)>,
    /// The press that chose what to change has to be over first.
    rest: bool,
}

/// The way in, beside the name of the game menu.
pub fn way_in(lift: f32) -> Rect {
    Rect::new(screen_width() / 2.0 + 124.0, screen_height() / 2.0 - 200.0 - lift, 152.0, 42.0)
}
fn foot(i: usize) -> Rect {
    Rect::new(screen_width() / 2.0 - 402.0 + 163.0 * i as f32, screen_height() / 2.0 + 214.0, 152.0, 46.0)
}
const ROWS: usize = ACTS.div_ceil(2);
/// The two things that can be tapped in a row: the key, then the button.
fn cell(act: usize, on_pad: bool) -> Rect {
    let (x, y) = (screen_width() / 2.0 - 402.0 + 410.0 * (act / ROWS) as f32, screen_height() / 2.0 - 172.0);
    Rect::new(x + if on_pad { 278.0 } else { 162.0 }, y + 33.5 * (act % ROWS) as f32, 110.0, 30.0)
}

impl Game {
    /// What is tapped or pressed on the page. Returns what is to be saved, if something was changed.
    pub fn controls_input(&mut self, tap: Option<Vec2>) -> Option<Vec<u8>> {
        let page = self.controls.as_mut()?;
        if let Some((on_pad, act)) = page.waiting {
            if std::mem::take(&mut page.rest) {
                return None;
            }
            let to = if on_pad { pad::fresh().map(|b| b as u8) } else { KEYS.iter().position(|k| is_key_pressed(k.0)).map(|i| i as u8) };
            if let Some(to) = to {
                chosen(|c| c.put(on_pad, act, to));
                page.waiting = None;
                self.sfx.push(Sfx::Quest);
                return Some(chosen(|c| c.written()));
            }
            if is_key_pressed(KeyCode::Escape) || tap.is_some() {
                page.waiting = None;
            }
            return None;
        }
        let Some(at) = tap else {
            if pad::back() || is_key_pressed(key(Pause)) || pad::pressed(pad::MENU) {
                self.controls = None;
            }
            return None;
        };
        self.sfx.push(Sfx::Click);
        for act in 0..ALL.len() {
            for on_pad in [false, true] {
                if cell(act, on_pad).contains(at) && !(on_pad && TOUCH[act].is_none()) {
                    (page.waiting, page.rest) = (Some((on_pad, act)), true);
                    return None;
                }
            }
        }
        match (0..5).find(|&i| foot(i).contains(at)) {
            Some(0) => chosen(|c| c.size = (c.size + 1) % 3),
            Some(1) => chosen(|c| c.left_handed = !c.left_handed),
            Some(2) => chosen(|c| c.device = (c.device + 1) % DEVICES.len() as u8),
            Some(3) => chosen(|c| *c = Choice::default()),
            Some(_) => {
                self.controls = None;
                return None;
            }
            None => return None,
        }
        Some(chosen(|c| c.written()))
    }

    pub fn draw_controls(&self) {
        let Some(page) = &self.controls else { return };
        let (sw, sh) = (screen_width(), screen_height());
        slate(Rect::new(sw / 2.0 - 424.0, sh / 2.0 - 272.0, 848.0, 548.0));
        centered_text("CONTROLS", sw / 2.0, sh / 2.0 - 228.0, 38.0, LEAF);
        filigree(vec2(sw / 2.0, sh / 2.0 - 212.0), 240.0);
        for half in 0..2 {
            let r = cell(half * ROWS, false);
            centered_text("KEY", r.x + 55.0, r.y - 8.0, 16.0, DIM);
            centered_text("CONTROLLER", r.x + 171.0, r.y - 8.0, 16.0, DIM);
        }
        let now = chosen(|c| c.clone());
        for (act, name) in NAMES.iter().enumerate() {
            let r = cell(act, false);
            shadow_text(name, r.x - 158.0, r.y + 21.0, 20.0, WHITE);
            for on_pad in [false, true] {
                let r = cell(act, on_pad);
                if on_pad && TOUCH[act].is_none() {
                    centered_text(if act < 4 { "LEFT STICK" } else { "MENU" }, r.x + r.w / 2.0, r.y + 20.0, 16.0, DIM);
                    continue;
                }
                let waits = page.waiting == Some((on_pad, act));
                let text = if waits { "PRESS..." } else if on_pad { DEVICES[usize::from(now.device)].1[usize::from(now.pads[act]) % 16] } else { KEYS[usize::from(now.keys[act])].1 };
                tile(r, None, text, if waits { Kind::First } else { Kind::Plain });
            }
        }
        let size = format!("BUTTONS: {}", SIZES[usize::from(now.size)].0);
        let hand = if now.left_handed { "LEFT-HANDED: ON" } else { "LEFT-HANDED: OFF" };
        let pad = format!("PAD: {}", DEVICES[usize::from(now.device)].0);
        for (i, text) in [&size, hand, &pad, "RESET ALL", "BACK"].into_iter().enumerate() {
            tile(foot(i), None, text, if i == 4 { Kind::First } else { Kind::Plain });
        }
        centered_text(DEVICES[usize::from(now.device)].2, sw / 2.0, sh / 2.0 + 204.0, 15.0, DIM);
        let line = match page.waiting {
            Some((true, _)) => "Press the button on the controller. Tap anywhere to leave it as it is.",
            Some(_) => "Press the new key. Escape leaves it as it is.",
            None => "Tap a key or a button to change it. The two on the lower left are for touch screens.",
        };
        centered_text(line, sw / 2.0, sh / 2.0 + 206.0, 16.0, if page.waiting.is_some() { GOLD } else { alpha(WHITE, 0.75) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_a_key_of_its_own_whatever_is_chosen() {
        let mut c = Choice::default();
        assert!(c.written().is_empty() && Choice::read(&[]) == c);
        assert_eq!(KEYS[usize::from(c.keys[Attack as usize])].1, "J");
        assert_eq!(KEYS[usize::from(c.keys[Recall as usize])].1, "T");
        // Taking somebody else's key hands them the old one.
        c.put(false, Skill1 as usize, c.keys[Potion as usize]);
        assert_eq!((KEYS[usize::from(c.keys[Skill1 as usize])].1, KEYS[usize::from(c.keys[Potion as usize])].1), ("H", "Q"));
        c.put(true, Attack as usize, pad::RT as u8);
        assert_eq!((c.pads[Attack as usize], c.pads[Skill4 as usize]), (pad::RT as u8, pad::A as u8));
        (c.size, c.left_handed) = (1, true);
        assert_eq!(Choice::read(&c.written()), c);
        // One from before there was a lock keeps what was chosen, and gets a key and a button for it.
        let new = c.written();
        let old: Vec<u8> = new[..22].iter().chain(&new[23..43]).copied().collect();
        let read = Choice::read(&old);
        assert_eq!((&read.keys[..20], &read.pads[..20]), (&c.keys[..20], &c.pads[..20]));
        assert!(KEYS[usize::from(read.keys[Lock as usize])].1 == "C" && u32::from(read.pads[Lock as usize]) == pad::LEFT_STICK);
        // A spoilt save does not leave anybody without controls.
        let mut bad = c.written();
        bad[5] = bad[6];
        assert_eq!(Choice::read(&bad), Choice::default());
        bad[5] = 200;
        assert_eq!(Choice::read(&bad), Choice::default());
    }

    #[test]
    fn every_button_stays_on_the_screen_and_clear_of_the_others() {
        for (sw, sh) in [(1280.0, 720.0), (1330.0, 600.0), (960.0, 720.0)] {
            for size in 0..3 {
                for left in [false, true] {
                    chosen(|c| (c.size, c.left_handed) = (size, left));
                    let all: Vec<(Vec2, f32)> = (0..touch::BUTTONS).map(|i| touch::button(i, sw, sh)).collect();
                    for (i, (at, r)) in all.iter().enumerate().filter(|b| b.0 != touch::MAP) {
                        assert!(at.x - r > 0.0 && at.x + r < sw && at.y - r > 0.0 && at.y + r < sh, "{i} on {sw}x{sh}");
                        for (j, (to, s)) in all.iter().enumerate().skip(i + 1).filter(|b| b.0 != touch::MAP) {
                            assert!(at.distance(*to) > r + s - 1.0, "{i} and {j}, size {size}, {sw}x{sh}: {} {}", at.distance(*to), r + s);
                        }
                    }
                }
            }
        }
        chosen(|c| *c = Choice::default());
    }
}
