//! Talking to the page the game runs in. Elsewhere there is nobody to talk to.

#[cfg(target_arch = "wasm32")]
mod page {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        /// Everything is there: take the loading screen away.
        #[wasm_bindgen(js_name = hr3dReady)]
        pub fn ready();
        /// How much smaller the picture is drawn than it is shown.
        #[wasm_bindgen(js_name = hr3dShrink)]
        pub fn shrink() -> f32;
        /// Whether a test is watching.
        #[wasm_bindgen(js_name = hr3dWatched)]
        pub fn watched() -> bool;
        /// One frame's numbers, for the test.
        #[wasm_bindgen(js_name = hr3dTrace)]
        pub fn trace(line: &str);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod page {
    pub fn ready() {}
    pub fn shrink() -> f32 {
        1.0
    }
    pub fn watched() -> bool {
        false
    }
    pub fn trace(_: &str) {}
}

pub use page::*;
