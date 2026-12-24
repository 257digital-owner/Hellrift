//! Talking to the page the game runs in. Elsewhere there is nobody to talk to.

#[cfg(target_arch = "wasm32")]
mod page {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        /// Everything is there: take the loading screen away.
        #[wasm_bindgen(js_name = hr3dReady)]
        pub fn ready();
        /// The fingers on the page: `id x y new`, one after another with `;` between.
        #[wasm_bindgen(js_name = hr3dFingers)]
        pub fn fingers() -> String;
        /// Whether the game is being filmed, a picture at a time.
        #[wasm_bindgen(js_name = hr3dFilmed)]
        pub fn filmed() -> bool;
        /// Whether the film is waiting for the next picture.
        #[wasm_bindgen(js_name = hr3dStep)]
        pub fn step() -> bool;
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
    pub fn fingers() -> String {
        String::new()
    }
    pub fn filmed() -> bool {
        false
    }
    pub fn step() -> bool {
        false
    }
    pub fn watched() -> bool {
        false
    }
    pub fn trace(_: &str) {}
}

pub use page::*;
