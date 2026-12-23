//! Things only a phone's browser can do. On a computer they do nothing.

use crate::sound::Sfx;

#[cfg(target_arch = "wasm32")]
mod page {
    // Provided by web/index.html.
    extern "C" {
        fn hellrift_buzz(millis: u32);
        fn hellrift_loading(share: f32);
        fn hellrift_bot(which: u32) -> i32;
        fn hellrift_log(text: *const u8, len: u32);
    }
    pub fn bot(which: u32) -> i32 {
        unsafe { hellrift_bot(which) }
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
    pub fn loading(_share: f32) {}
    /// Without a page there is no address: `HELLRIFT_BOT`, `_HERO` and `_SECS` stand in for it.
    pub fn bot(which: u32) -> i32 {
        let of = |name: &str| std::env::var(name).unwrap_or_default();
        match which {
            0 => match of("HELLRIFT_BOT").as_str() { "all" => 2, "1" => 1, _ => 0 },
            1 => of("HELLRIFT_HERO").parse().unwrap_or(-1),
            _ => of("HELLRIFT_SECS").parse().unwrap_or(0),
        }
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
/// 1: which hero, or -1 for any; 2: seconds for each, or 0 for the usual.
pub fn bot(which: u32) -> i32 {
    page::bot(which)
}

/// A line in the browser's console.
pub fn log(text: &str) {
    page::log(text);
}
