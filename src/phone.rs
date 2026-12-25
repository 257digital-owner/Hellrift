//! Things only a phone's browser can do. On a computer they do nothing.

use crate::sound::Sfx;

#[cfg(target_arch = "wasm32")]
mod page {
    // Provided by web/index.html.
    extern "C" {
        fn hellrift_buzz(millis: u32);
        fn hellrift_film(which: u32, words: *const u8, len: u32);
        fn hellrift_filming() -> i32;
        fn hellrift_loading(share: f32);
        fn hellrift_bot(which: u32) -> i32;
        fn hellrift_ease(level: i32) -> i32;
        fn hellrift_log(text: *const u8, len: u32);
        fn hellrift_gate3d(level: u32, hero: *const u8, len: u32);
        fn hellrift_flat() -> i32;
        fn hellrift_spoils_len() -> u32;
        fn hellrift_spoils(into: *mut u8, len: u32);
    }
    pub fn film(which: u32, words: &str) {
        unsafe { hellrift_film(which, words.as_ptr(), words.len() as u32) };
    }
    pub fn filming() -> bool {
        unsafe { hellrift_filming() != 0 }
    }
    pub fn gate3d(level: u32, hero: &str) {
        unsafe { hellrift_gate3d(level, hero.as_ptr(), hero.len() as u32) };
    }
    pub fn flat() -> bool {
        unsafe { hellrift_flat() != 0 }
    }
    pub fn spoils() -> String {
        let mut bytes = vec![0u8; unsafe { hellrift_spoils_len() } as usize];
        // The page writes at most `len` bytes into a buffer of exactly that size, and forgets them.
        unsafe { hellrift_spoils(bytes.as_mut_ptr(), bytes.len() as u32) };
        String::from_utf8(bytes).unwrap_or_default()
    }
    pub fn bot(which: u32) -> i32 {
        unsafe { hellrift_bot(which) }
    }
    pub fn ease(level: i32) -> i32 {
        unsafe { hellrift_ease(level) }
    }
    pub fn log(text: &str) {
        unsafe { hellrift_log(text.as_ptr(), text.len() as u32) };
    }
    pub fn loading(share: f32) {
        unsafe { hellrift_loading(share) };
    }
    pub fn buzz(millis: u32) {
        unsafe { hellrift_buzz(millis) };
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod page {
    pub fn buzz(_millis: u32) {}
    pub fn film(_which: u32, _words: &str) {}
    pub fn filming() -> bool {
        false
    }
    pub fn gate3d(_level: u32, _hero: &str) {}
    pub fn flat() -> bool {
        true
    }
    pub fn spoils() -> String {
        String::new()
    }
    pub fn loading(_share: f32) {}
    /// Without a page there is no address: `HELLRIFT_BOT`, `_HERO` and `_SECS` stand in for it.
    pub fn bot(which: u32) -> i32 {
        let of = |name: &str| std::env::var(name).unwrap_or_default();
        match which {
            0 => match of("HELLRIFT_BOT").as_str() { "all" => 2, "1" => 1, _ => 0 },
            1 => of("HELLRIFT_HERO").parse().unwrap_or(-1),
            2 => of("HELLRIFT_SECS").parse().unwrap_or(0),
            _ => 0,
        }
    }
    /// `HELLRIFT_EASE` picks the graphics level to start at, 0 to 3.
    pub fn ease(_level: i32) -> i32 {
        std::env::var("HELLRIFT_EASE").ok().and_then(|v| v.parse().ok()).unwrap_or(-1)
    }
    pub fn log(text: &str) {
        println!("{text}");
    }
}

/// How long the phone shakes along with a sound, in milliseconds.
pub fn weight(sound: Sfx) -> u32 {
    match sound {
        Sfx::Hurt => 22,
        Sfx::Slam => 26,
        Sfx::Level | Sfx::Legendary => 35,
        Sfx::Roar | Sfx::Gate => 45,
        Sfx::Ultimate => 60,
        Sfx::Fallen => 140,
        _ => 0,
    }
}

/// Only the page has the painted levels in 3D beside it.
pub const HAS_3D: bool = cfg!(target_arch = "wasm32");

/// Only the page can show films.
pub const HAS_FILMS: bool = cfg!(target_arch = "wasm32");

/// Plays a film over the game, with `words` written under it: 0 joining the Oathkeepers, 1 joining
/// the Occulti Opus Dei, 2 Maera Vane at Pilgrim's Gate.
pub fn film(which: u32, words: &str) {
    page::film(which, words);
}

/// Whether a film is still on the screen.
pub fn filming() -> bool {
    page::filming()
}

/// Leaves this page for a painted level in 3D, counted from 1, with what it has to know of the hero.
pub fn gate3d(level: u32, hero: &str) {
    page::gate3d(level, hero);
}

/// Whether the painted levels are to be played here, from above: always where there is no 3D.
pub fn flat() -> bool {
    page::flat()
}

/// What has been done in 3D since this was last asked.
pub fn spoils() -> String {
    page::spoils()
}

/// A short shake of the phone.
pub fn buzz(millis: u32) {
    if millis > 0 {
        page::buzz(millis);
    }
}

/// Moves the bar of the page's loading screen.
pub fn loading(share: f32) {
    page::loading(share);
}

/// What the page's address asks of the playtest bot. 0: off, one hero or all (0, 1, 2);
/// 1: which hero, or -1 for any; 2: seconds for each, or 0 for the usual; 3: microseconds of code
/// in the last frame; 4: whether the page has been out of sight since this was last asked.
pub fn bot(which: u32) -> i32 {
    page::bot(which)
}

/// A line in the browser's console.
pub fn log(text: &str) {
    page::log(text);
}

/// Keeps the graphics level this phone settled on (0 is the best), or only reads it for -1.
/// Gives -1 when nothing is kept.
pub fn ease(level: i32) -> i32 {
    page::ease(level)
}
