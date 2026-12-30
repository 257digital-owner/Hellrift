//! Controllers: the built-in one of a handheld PC, or any other. In the field the buttons do what the
//! touch buttons do; in the menus the left stick moves a pointer that taps.
//!
//! Buttons are numbered as browsers number them; A is the lowest of the four, B the right one.

use std::cell::RefCell;

use macroquad::prelude::*;

use crate::art::{alpha, arc, glow, GOLD};
use crate::controls;
use crate::touch::{self, Thumbs};

pub const A: u32 = 0;
pub const B: u32 = 1;
pub const X: u32 = 2;
pub const Y: u32 = 3;
pub const LB: u32 = 4;
pub const RB: u32 = 5;
pub const LT: u32 = 6;
pub const RT: u32 = 7;
pub const VIEW: u32 = 8;
pub const MENU: u32 = 9;
pub const LEFT_STICK: u32 = 10;
pub const RIGHT_STICK: u32 = 11;
pub const UP: u32 = 12;
pub const DOWN: u32 = 13;
pub const LEFT: u32 = 14;
pub const RIGHT: u32 = 15;

/// What is done once with each press in the field. Which button it is on is chosen: see `controls.rs`.
const FIELD: [usize; 14] = [
    touch::DODGE, 1, 2, 3, 4, touch::POTION, touch::ULT, touch::FATAL, touch::BLESS, touch::MAP, touch::BAG, touch::PAUSE, touch::CAMERA, touch::LOCK,
];
/// How far a stick may lean by itself, and how fast it carries the pointer over a menu.
const SLACK: f32 = 0.22;
const GLIDE: f32 = 980.0;

#[derive(Default)]
struct Pad {
    /// The last thing touched was the controller, not the mouse, the keys or the screen.
    using: bool,
    there: bool,
    left: Vec2,
    right: Vec2,
    down: u32,
    was: u32,
    pointer: Option<Vec2>,
    mouse: Vec2,
    /// A menu is open: the stick moves the pointer.
    menu: bool,
}

thread_local!(static PAD: RefCell<Pad> = RefCell::new(Pad::default()));

fn with<T>(f: impl FnOnce(&mut Pad) -> T) -> T {
    PAD.with(|p| f(&mut p.borrow_mut()))
}

/// A stick without its slack, no longer than 1.
fn lean(x: f32, y: f32) -> Vec2 {
    let v = vec2(x, y);
    let far = v.length();
    if far < SLACK || !far.is_finite() { Vec2::ZERO } else { v / far * ((far - SLACK) / (1.0 - SLACK)).min(1.0) }
}

impl Pad {
    /// What the controller says now. `other` tells that something else has just been touched.
    fn step(&mut self, now: Option<([f32; 4], u32)>, menu: bool, other: bool, size: Vec2, dt: f32) {
        self.menu = menu;
        self.was = self.down;
        let Some((axes, down)) = now else {
            (self.there, self.using, self.down, self.left, self.right) = (false, false, 0, Vec2::ZERO, Vec2::ZERO);
            return;
        };
        self.there = true;
        (self.left, self.right, self.down) = (lean(axes[0], axes[1]), lean(axes[2], axes[3]), down);
        if self.down != 0 || self.left != Vec2::ZERO || self.right != Vec2::ZERO {
            self.using = true;
        } else if other {
            self.using = false;
        }
        if self.using && menu {
            let step = |b: u32| f32::from(u8::from(self.down & (1 << b) != 0));
            let way = self.left + vec2(step(RIGHT) - step(LEFT), step(DOWN) - step(UP)) * 0.6;
            // Slow near the middle, for small buttons; quick at the rim, to cross the screen.
            let at = self.pointer.unwrap_or(size / 2.0) + way * (0.35 + 0.65 * way.length().min(1.0)) * GLIDE * dt.min(0.05);
            self.pointer = Some(at.clamp(Vec2::ZERO, size - Vec2::ONE));
        }
    }

    fn pressed(&self, b: u32) -> bool {
        self.using && self.down & !self.was & (1 << b) != 0
    }
    fn held(&self, b: u32) -> bool {
        self.using && self.down & (1 << b) != 0
    }

    /// Adds what it does in the field to what the fingers do.
    fn play(&self, t: &mut Thumbs) {
        if !self.using || self.menu {
            return;
        }
        (t.active, t.pad) = (true, true);
        if self.left != Vec2::ZERO {
            t.stick = self.left;
        }
        let on = |which: usize| controls::button_of(which).map(|b| b.0);
        t.attack |= on(touch::ATTACK).is_some_and(|b| self.held(b));
        t.guard |= on(touch::GUARD).is_some_and(|b| self.held(b));
        for which in FIELD {
            if !on(which).is_some_and(|b| self.pressed(b)) {
                continue;
            }
            // Leaning on the right stick aims a skill.
            if (1..=4).contains(&which) && self.right != Vec2::ZERO {
                t.loosed = Some((which - 1, Some(self.right)));
            } else {
                t.pressed[which] = true;
            }
        }
    }
}

/// Reads the controller, once a frame. `menu` says whether something is open that is tapped.
pub fn read(menu: bool, touched: bool, dt: f32) {
    let now = machine::state(dt);
    let mouse = Vec2::from(mouse_position());
    let other = touched || is_mouse_button_pressed(MouseButton::Left) || get_last_key_pressed().is_some();
    let size = vec2(screen_width(), screen_height());
    with(|p| {
        let moved = mouse.distance(p.mouse) > 3.0;
        p.mouse = mouse;
        p.step(now, menu, other || moved, size, dt);
    });
}

/// A controller is there at all.
#[cfg(not(target_arch = "wasm32"))]
pub fn there() -> bool {
    with(|p| p.there)
}
/// It is what is being played with.
pub fn using() -> bool {
    with(|p| p.using)
}
pub fn pressed(b: u32) -> bool {
    with(|p| p.pressed(b))
}
pub fn held(b: u32) -> bool {
    with(|p| p.held(b))
}

/// Where the mouse, the finger or the controller's pointer is.
pub fn pointer() -> Vec2 {
    with(|p| p.pointer.filter(|_| p.using && p.menu)).unwrap_or_else(|| mouse_position().into())
}
/// A tap at the pointer, just now; and whether it is being held there.
pub fn click() -> bool {
    is_mouse_button_pressed(MouseButton::Left) || with(|p| p.menu) && pressed(A)
}
pub fn holding() -> bool {
    is_mouse_button_down(MouseButton::Left) || with(|p| p.menu) && held(A)
}
/// The button that has just gone down, whichever it is.
pub fn fresh() -> Option<u32> {
    (0..16).find(|&b| pressed(b))
}
/// Out of whatever is open.
pub fn back() -> bool {
    is_key_pressed(KeyCode::Escape) || with(|p| p.menu) && pressed(B)
}

/// Adds what the controller does in the field to what the fingers do.
pub fn play(t: &mut Thumbs) {
    with(|p| p.play(t));
}

/// What is written beside a touch button while a controller is in use.
pub fn sign(which: usize) -> &'static str {
    controls::button_of(which).map_or("", |b| b.1)
}

/// The pointer, over everything else.
pub fn draw_pointer(time: f32) {
    if let Some(at) = with(|p| p.pointer.filter(|_| p.using && p.menu)) {
        let beat = 0.5 + 0.5 * (time * 5.0).sin();
        glow(at, 34.0, 34.0, alpha(GOLD, 0.45 + 0.20 * beat));
        arc(at, 13.0, 17.0, 0.0, std::f32::consts::TAU, Color::new(0.03, 0.0, 0.05, 0.9));
        arc(at, 13.5, 16.0, 0.0, std::f32::consts::TAU, if held(A) { WHITE } else { GOLD });
        arc(at, 0.0, 3.5, 0.0, std::f32::consts::TAU, WHITE);
        // Nothing comes after it that would put it on the screen.
        crate::art::plain();
    }
}

/// Shakes the controller along with a heavy blow.
pub fn rumble(millis: u32) {
    if millis > 0 && using() {
        machine::rumble(millis);
    }
}

#[cfg(target_arch = "wasm32")]
mod machine {
    // Provided by web/index.html, which shakes the controller together with the phone.
    extern "C" {
        fn hellrift_pad(axes: *mut f32) -> i32;
    }
    pub fn state(_dt: f32) -> Option<([f32; 4], u32)> {
        let mut axes = [0.0f32; 4];
        // The page writes exactly four numbers.
        let down = unsafe { hellrift_pad(axes.as_mut_ptr()) };
        (down >= 0).then_some((axes, down as u32))
    }
    pub fn rumble(_millis: u32) {}
}

/// Windows has a controller library of its own, which handhelds speak. It is looked for when the game
/// starts, so the game also runs where it is missing.
#[cfg(all(windows, not(target_arch = "wasm32")))]
mod machine {
    use std::cell::RefCell;
    use std::ffi::{c_char, c_void};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct State {
        packet: u32,
        buttons: u16,
        triggers: [u8; 2],
        /// Left and right, across and up.
        sticks: [i16; 4],
    }
    type GetState = unsafe extern "system" fn(u32, *mut State) -> u32;
    type SetState = unsafe extern "system" fn(u32, *const [u16; 2]) -> u32;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    struct Library {
        get: GetState,
        set: Option<SetState>,
        /// Which of the four is being played with, or how long until they are looked for again:
        /// asking after one that is not there is slow.
        which: Option<u32>,
        wait: f32,
        shaking: f32,
    }

    fn open() -> Option<Library> {
        [c"xinput1_4.dll", c"xinput1_3.dll", c"xinput9_1_0.dll"].iter().find_map(|name| {
            // Both functions have had these signatures in every version of the library.
            unsafe {
                let library = LoadLibraryA(name.as_ptr());
                if library.is_null() {
                    return None;
                }
                let get = GetProcAddress(library, c"XInputGetState".as_ptr());
                let set = GetProcAddress(library, c"XInputSetState".as_ptr());
                (!get.is_null()).then(|| Library {
                    get: std::mem::transmute::<*mut c_void, GetState>(get),
                    set: (!set.is_null()).then(|| std::mem::transmute::<*mut c_void, SetState>(set)),
                    which: None,
                    wait: 0.0,
                    shaking: 0.0,
                })
            }
        })
    }

    thread_local!(static LIBRARY: RefCell<Option<Library>> = RefCell::new(open()));

    /// The library's buttons in a browser's order; the triggers are told apart below.
    const ORDER: [(u16, u32); 14] = [
        (0x1000, 0), (0x2000, 1), (0x4000, 2), (0x8000, 3), (0x0100, 4), (0x0200, 5), (0x0020, 8),
        (0x0010, 9), (0x0040, 10), (0x0080, 11), (0x0001, 12), (0x0002, 13), (0x0004, 14), (0x0008, 15),
    ];

    pub fn state(dt: f32) -> Option<([f32; 4], u32)> {
        LIBRARY.with(|l| {
            let mut l = l.borrow_mut();
            let l = l.as_mut()?;
            let mut s = State::default();
            let get = l.get;
            // 0 is the library's word for success; `s` has the layout it fills in.
            let mut ask = |i: u32| unsafe { get(i, &mut s) == 0 };
            if l.which.is_none_or(|i| !ask(i)) {
                l.which = None;
                l.wait -= dt;
                if l.wait > 0.0 {
                    return None;
                }
                l.wait = 2.0;
                l.which = (0..4).find(|i| ask(*i));
            }
            let which = l.which?;
            if l.shaking > 0.0 {
                l.shaking -= dt;
                if let (true, Some(set)) = (l.shaking <= 0.0, l.set) {
                    unsafe { set(which, &[0, 0]) };
                }
            }
            let mut down = ORDER.iter().filter(|(theirs, _)| s.buttons & theirs != 0).fold(0, |a, (_, ours)| a | 1 << ours);
            for (i, t) in s.triggers.iter().enumerate() {
                down |= u32::from(*t > 90) << (6 + i);
            }
            let axis = |i: usize| f32::from(s.sticks[i]) / 32768.0;
            // Up is up for the library and down for the screen.
            Some(([axis(0), -axis(1), axis(2), -axis(3)], down))
        })
    }

    pub fn rumble(millis: u32) {
        LIBRARY.with(|l| {
            if let Some(Library { which: Some(which), set: Some(set), shaking, .. }) = l.borrow_mut().as_mut() {
                // The harder the blow, the more of both motors: a handheld's are small.
                let hard = (15000 + 520 * millis.min(90)) as u16;
                unsafe { set(*which, &[hard, hard / 2]) };
                *shaking = (millis as f32 / 1000.0 * 1.6).clamp(0.06, 0.3);
            }
        });
    }
}

#[cfg(not(any(windows, target_arch = "wasm32")))]
mod machine {
    pub fn state(_dt: f32) -> Option<([f32; 4], u32)> {
        None
    }
    pub fn rumble(_millis: u32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = vec2(1280.0, 800.0);

    impl Pad {
        fn hold(&mut self, axes: [f32; 4], buttons: &[u32], menu: bool) -> Thumbs {
            self.step(Some((axes, buttons.iter().fold(0, |a, b| a | 1 << b))), menu, false, SCREEN, 1.0 / 60.0);
            let mut t = Thumbs::default();
            self.play(&mut t);
            t
        }
    }

    #[test]
    fn in_the_field_it_does_what_the_thumbs_do() {
        let mut p = Pad::default();
        assert!(!p.hold([0.0; 4], &[], false).pad, "nothing has been touched");
        let t = p.hold([1.0, 0.0, 0.0, 0.0], &[A, B, LT, UP], false);
        assert!(t.active && t.pad && t.attack && t.guard && t.stick.x > 0.99 && t.stick.y == 0.0);
        assert!(t.pressed[touch::DODGE] && t.pressed[touch::ULT] && !t.pressed[touch::PAUSE]);
        // Held down, a button is pressed only once; a stick at rest leans nowhere.
        let t = p.hold([0.1, -0.12, 0.0, 0.0], &[A, B], false);
        assert!(t.attack && !t.pressed[touch::DODGE] && t.stick == Vec2::ZERO);
        // The right stick aims.
        let t = p.hold([0.0, 0.0, 0.0, -1.0], &[Y], false);
        assert!(!t.pressed[2] && t.loosed.is_some_and(|(slot, aim)| slot == 1 && aim.unwrap().y < -0.9));
        // Whoever takes up the mouse again has the mouse, and a controller pulled out is gone.
        p.step(Some(([0.0; 4], 0)), false, true, SCREEN, 0.016);
        assert!(!p.using && p.there);
        p.step(None, false, false, SCREEN, 0.016);
        assert!(!p.there);
    }

    #[test]
    fn in_a_menu_the_stick_moves_the_pointer_and_a_taps() {
        let mut p = Pad::default();
        p.hold([0.0; 4], &[X], true);
        assert_eq!(p.pointer, Some(SCREEN / 2.0));
        for _ in 0..200 {
            p.hold([1.0, 1.0, 0.0, 0.0], &[], true);
        }
        assert_eq!(p.pointer, Some(SCREEN - Vec2::ONE), "it stays on the screen");
        let t = p.hold([0.0; 4], &[A], true);
        assert!(p.pressed(A) && !t.attack, "a tap in a menu is not a blow");
        p.hold([0.0; 4], &[A], true);
        assert!(!p.pressed(A) && p.held(A));
    }

    #[test]
    fn every_button_of_the_field_is_there_once() {
        let on: Vec<u32> = FIELD.iter().chain(&[touch::ATTACK, touch::GUARD]).map(|&w| controls::button_of(w).expect("it has a button").0).collect();
        assert!(on.iter().enumerate().all(|(i, b)| !on[..i].contains(b)), "{on:?}");
        assert!(sign(touch::ATTACK) == "A" && sign(touch::GUARD) == "LT" && sign(touch::HOME).is_empty());
    }
}
