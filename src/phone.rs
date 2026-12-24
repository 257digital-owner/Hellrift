//! Things only a phone's browser can do. On a computer they do nothing.

use crate::sound::Sfx;

#[cfg(target_arch = "wasm32")]
mod page {
    // Provided by web/index.html.
    extern "C" {
        fn hellrift_buzz(millis: u32);
        fn hellrift_loading(share: f32);
        fn hellrift_bot(which: u32) -> i32;
        fn hellrift_ease(level: i32) -> i32;
        fn hellrift_log(text: *const u8, len: u32);
        fn hellrift_gate3d(level: u32);
    }
    pub fn gate3d(level: u32) {
        unsafe { hellrift_gate3d(level) };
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
    pub fn gate3d(_level: u32) {}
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

/// Only the page has the 3D look at the painted levels beside it.
pub const HAS_3D: bool = cfg!(target_arch = "wasm32");

/// Leaves this page for the 3D look at a painted level, counted from 1.
pub fn gate3d(level: u32) {
    page::gate3d(level);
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
