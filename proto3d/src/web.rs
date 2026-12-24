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
        /// Whether the page has had to draw fewer dots to keep up.
        #[wasm_bindgen(js_name = hr3dHurried)]
        pub fn hurried() -> bool;
        /// How long the game itself takes over a picture, and how large the picture is.
        #[wasm_bindgen(js_name = hr3dCost)]
        pub fn cost() -> String;
        /// Plays a sound by the name of its file.
        #[wasm_bindgen(js_name = hr3dSound)]
        pub fn sound(name: &str, loud: f32);
        /// Changes the music.
        #[wasm_bindgen(js_name = hr3dMusic)]
        pub fn music(name: &str);
        /// The wave the game is to play by itself from, for a test; 0 if somebody is playing.
        #[wasm_bindgen(js_name = hr3dPilot)]
        pub fn pilot() -> u32;
        /// The Painted Gate level the address asks for; 0 for the town.
        #[wasm_bindgen(js_name = hr3dGate)]
        pub fn gate() -> u32;
        /// Who has come from the 2D game: `class might vigour`, or nothing.
        #[wasm_bindgen(js_name = hr3dHero)]
        pub fn hero() -> String;
        /// What has been done here, for the 2D game to pay for: so many fallen, and whether the
        /// Guardian is among them.
        #[wasm_bindgen(js_name = hr3dDone)]
        pub fn done(kills: u32, won: bool);
        /// A blessing that came along has been spent, by its place in the 2D game's list.
        #[wasm_bindgen(js_name = hr3dSpent)]
        pub fn spent(which: u32);
        /// On to the next level, or back to the 2D game after the last.
        #[wasm_bindgen(js_name = hr3dNext)]
        pub fn next();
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
    pub fn hurried() -> bool {
        false
    }
    pub fn cost() -> String {
        String::new()
    }
    pub fn sound(_: &str, _: f32) {}
    pub fn music(_: &str) {}
    pub fn pilot() -> u32 {
        0
    }
    pub fn gate() -> u32 {
        0
    }
    pub fn hero() -> String {
        String::new()
    }
    pub fn done(_: u32, _: bool) {}
    pub fn spent(_: u32) {}
    pub fn next() {}
}

pub use page::*;
