//! Things only a phone's browser can do. On a computer they do nothing.

use crate::sound::Sfx;

#[cfg(target_arch = "wasm32")]
mod page {
    // Provided by web/index.html.
    extern "C" {
        fn hellrift_buzz(millis: u32);
        fn hellrift_loading(share: f32);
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
