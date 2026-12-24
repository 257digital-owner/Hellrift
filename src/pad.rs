//! Controllers: the built-in one of a handheld PC, or any other. In the field the buttons do what the
//! touch buttons do; in the menus the left stick moves a pointer that taps.
//!
//! Buttons are numbered as browsers number them; A is the lowest of the four, B the right one.

use std::cell::RefCell;

use macroquad::prelude::*;

use crate::art::{alpha, arc, glow, GOLD};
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
pub const RIGHT_STICK: u32 = 11;
pub const UP: u32 = 12;
pub const DOWN: u32 = 13;
pub const LEFT: u32 = 14;
pub const RIGHT: u32 = 15;

/// What each button does in the field, and what is written beside it on the screen.
const FIELD: [(u32, usize, &str); 13] = [
    (B, touch::DODGE, "B"), (X, 1, "X"), (Y, 2, "Y"), (RB, 3, "RB"), (RT, 4, "RT"), (LB, touch::POTION, "LB"),
    (UP, touch::ULT, "UP"), (RIGHT, touch::FATAL, "RIGHT"), (LEFT, touch::BLESS, "LEFT"), (DOWN, touch::MAP, "DOWN"),
    (VIEW, touch::BAG, "VIEW"), (MENU, touch::PAUSE, "MENU"), (RIGHT_STICK, touch::CAMERA, "R3"),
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
    /// Set by a test in place of a controller.
    #[cfg(test)]
    fake: Option<([f32; 4], u32)>,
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

/// Reads the controller, once a frame. `menu` says whether something is open that is tapped.
pub fn read(menu: bool, touched: bool, dt: f32) {
    let now = machine::state(dt);
    with(|p| {
        #[cfg(test)]
        let now = p.fake.or(now);
        p.menu = menu;
        p.was = p.down;
        let Some((axes, down)) = now else {
            (p.there, p.using, p.down, p.left, p.right) = (false, false, 0, Vec2::ZERO, Vec2::ZERO);
            return;
        };
        p.there = true;
        (p.left, p.right, p.down) = (lean(axes[0], axes[1]), lean(axes[2], axes[3]), down);
        let mouse = Vec2::from(mouse_position());
        let other = touched || mouse.distance(p.mouse) > 3.0 || is_mouse_button_pressed(MouseButton::Left) || get_last_key_pressed().is_some();
        p.mouse = mouse;
        if p.down != 0 || p.left != Vec2::ZERO || p.right != Vec2::ZERO {
            p.using = true;
        } else if other {
            p.using = false;
        }
        if p.using && menu {
            let (w, h) = (screen_width(), screen_height());
            let step = |b: u32| f32::from(u8::from(p.down & (1 << b) != 0));
            let way = p.left + vec2(step(RIGHT) - step(LEFT), step(DOWN) - step(UP)) * 0.6;
            // Slow near the middle, for small buttons; quick at the rim, to cross the screen.
            let at = p.pointer.unwrap_or(vec2(w, h) / 2.0) + way * (0.35 + 0.65 * way.length().min(1.0)) * GLIDE * dt.min(0.05);
            p.pointer = Some(at.clamp(Vec2::ZERO, vec2(w - 1.0, h - 1.0)));
        }
    });
}

/// A controller is there at all, and is what is being played with.
pub fn there() -> bool {
    with(|p| p.there)
}
pub fn using() -> bool {
    with(|p| p.using)
}
pub fn pressed(b: u32) -> bool {
    with(|p| p.using && p.down & !p.was & (1 << b) != 0)
}
pub fn held(b: u32) -> bool {
    with(|p| p.using && p.down & (1 << b) != 0)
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
/// Out of whatever is open.
pub fn back() -> bool {
    is_key_pressed(KeyCode::Escape) || with(|p| p.menu) && pressed(B)
}

/// Adds what the controller does in the field to what the fingers do.
pub fn play(t: &mut Thumbs) {
    with(|p| {
        if !p.using || p.menu {
            return;
        }
        let new = p.down & !p.was;
        (t.active, t.pad) = (true, true);
        if p.left != Vec2::ZERO {
            t.stick = p.left;
        }
        t.attack |= p.down & (1 << A) != 0;
        t.guard |= p.down & (1 << LT) != 0;
        for (b, which, _) in FIELD {
            if new & (1 << b) == 0 {
                continue;
            }
            // Leaning on the right stick aims a skill.
            if (1..=4).contains(&which) && p.right != Vec2::ZERO {
                t.loosed = Some((which - 1, Some(p.right)));
            } else {
                t.pressed[which] = true;
            }
        }
    });
}

/// What is written beside a touch button while a controller is in use.
pub fn sign(which: usize) -> &'static str {
    match which {
        touch::ATTACK => "A",
        touch::GUARD => "LT",
        _ => FIELD.iter().find(|f| f.1 == which).map_or("", |f| f.2),
    }
}

/// The pointer, over everything else.
pub fn draw_pointer(time: f32) {
    if let Some(at) = with(|p| p.pointer.filter(|_| p.using && p.menu)) {
        let beat = 0.5 + 0.5 * (time * 5.0).sin();
        glow(at, 34.0, 34.0, alpha(GOLD, 0.45 + 0.20 * beat));
        arc(at, 13.0, 17.0, 0.0, std::f32::consts::TAU, Color::new(0.03, 0.0, 0.05, 0.9));
        arc(at, 13.5, 16.0, 0.0, std::f32::consts::TAU, if held(A) { WHITE } else { GOLD });
        arc(at, 0.0, 3.5, 0.0, std::f32::consts::TAU, WHITE);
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
                let hard = if millis > 40 { 42000 } else { 22000 };
                unsafe { set(*which, &[hard, hard / 2]) };
                *shaking = (millis as f32 / 1000.0).max(0.06);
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

    fn hold(axes: [f32; 4], buttons: &[u32], menu: bool) {
        with(|p| p.fake = Some((axes, buttons.iter().fold(0, |a, b| a | 1 << b))));
        read(menu, false, 1.0 / 60.0);
    }

    #[test]
    fn in_the_field_it_does_what_the_thumbs_do() {
        hold([0.0; 4], &[], false);
        hold([1.0, 0.0, 0.0, 0.0], &[A, B, LT, UP], false);
        let mut t = Thumbs::default();
        play(&mut t);
        assert!(t.active && t.pad && t.attack && t.guard && t.stick.x > 0.99 && t.stick.y == 0.0);
        assert!(t.pressed[touch::DODGE] && t.pressed[touch::ULT] && !t.pressed[touch::PAUSE]);
        // Held down, a button is pressed only once; a stick at rest leans nowhere.
        hold([0.1, -0.12, 0.0, 0.0], &[A, B], false);
        let mut t = Thumbs::default();
        play(&mut t);
        assert!(t.attack && !t.pressed[touch::DODGE] && t.stick == Vec2::ZERO);
        // The right stick aims.
        hold([0.0, 0.0, 0.0, -1.0], &[Y], false);
        let mut t = Thumbs::default();
        play(&mut t);
        assert!(!t.pressed[2] && t.loosed.is_some_and(|(slot, aim)| slot == 1 && aim.unwrap().y < -0.9));
    }

    #[test]
    fn in_a_menu_the_stick_moves_the_pointer_and_a_taps() {
        hold([0.0; 4], &[], true);
        hold([0.0, 0.0, 0.0, 0.0], &[X], true);
        let from = pointer();
        for _ in 0..200 {
            hold([1.0, 1.0, 0.0, 0.0], &[], true);
        }
        let at = pointer();
        assert!(at.x > from.x && at.y > from.y && at.x < screen_width() && at.y < screen_height());
        hold([0.0; 4], &[A], true);
        assert!(click() && holding() && !back());
        let mut t = Thumbs::default();
        play(&mut t);
        assert!(!t.attack, "a tap in a menu is not a blow");
        hold([0.0; 4], &[B], true);
        assert!(back() && !click());
    }

    #[test]
    fn every_button_of_the_field_is_there_once() {
        for (i, a) in FIELD.iter().enumerate() {
            assert!(FIELD[..i].iter().all(|b| b.0 != a.0 && b.1 != a.1), "{a:?}");
            assert_eq!(sign(a.1), a.2);
        }
        assert!(FIELD.iter().all(|f| f.0 != A && f.0 != LT));
    }
}
